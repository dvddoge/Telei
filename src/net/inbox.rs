//! Compressed frames between the network and the decoder. The network side
//! always keeps reading, so a slow decoder shows up here as frame age instead
//! of hiding seconds of video inside QUIC flow control.
use super::*;
use crate::codec::Kind;
use std::{
    collections::VecDeque,
    sync::{Condvar, Mutex},
};

pub(super) struct Incoming {
    pub data: Vec<u8>,
    pub idr: bool,
    pub at: Instant,
    pub format: Format,
    pub kind: Kind,
}

/// A frame older than this asks the host for a fresh keyframe.
const STALE: Duration = Duration::from_millis(250);
/// Older hosts cannot be asked. Stop reading before memory grows further.
const LIMIT: usize = 240;

#[derive(Default)]
struct State {
    frames: VecDeque<Incoming>,
    closed: bool,
}
#[derive(Default)]
pub(super) struct Inbox {
    state: Mutex<State>,
    ready: Condvar,
    space: tokio::sync::Notify,
}

impl Inbox {
    /// Returns how many obsolete frames a keyframe replaced.
    pub async fn push(&self, frame: Incoming) -> usize {
        loop {
            {
                let mut s = self.state.lock().unwrap();
                if s.closed {
                    return 0;
                }
                if s.frames.len() < LIMIT || frame.idr {
                    // Everything before a keyframe is safe to abandon.
                    let skipped = if frame.idr && s.frames.len() > 3 {
                        std::mem::take(&mut s.frames).len()
                    } else {
                        0
                    };
                    s.frames.push_back(frame);
                    self.ready.notify_one();
                    return skipped;
                }
            }
            self.space.notified().await;
        }
    }

    pub fn pop(&self) -> Option<(Incoming, usize)> {
        let mut s = self
            .ready
            .wait_while(self.state.lock().unwrap(), |s| {
                s.frames.is_empty() && !s.closed
            })
            .unwrap();
        if s.closed {
            return None;
        }
        let frame = s.frames.pop_front()?;
        let left = s.frames.len();
        drop(s);
        self.space.notify_one();
        Some((frame, left))
    }

    pub fn close(&self) {
        let mut s = self.state.lock().unwrap();
        s.closed = true;
        s.frames.clear();
        self.ready.notify_all();
        self.space.notify_one();
    }

    pub fn age(&self) -> Duration {
        let s = self.state.lock().unwrap();
        s.frames.front().map_or(Duration::ZERO, |f| f.at.elapsed())
    }

    pub fn stale(&self) -> bool {
        self.age() > STALE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(idr: bool, id: u8) -> Incoming {
        Incoming {
            data: vec![id],
            idr,
            at: Instant::now(),
            format: Format {
                w: 640,
                h: 360,
                fps: 30,
                mbps: 4,
            },
            kind: Kind::H264,
        }
    }

    #[tokio::test]
    async fn a_keyframe_replaces_only_a_real_backlog() {
        let inbox = Inbox::default();
        inbox.push(frame(true, 0)).await;
        inbox.push(frame(false, 1)).await;
        assert_eq!(inbox.push(frame(true, 2)).await, 0);
        assert_eq!(inbox.pop().unwrap().0.data, [0]);
        for i in 3..40 {
            inbox.push(frame(false, i)).await;
        }
        std::thread::sleep(STALE + Duration::from_millis(5));
        assert!(inbox.stale());
        assert_eq!(inbox.push(frame(true, 99)).await, 39);
        assert!(!inbox.stale());
        assert_eq!(inbox.pop().unwrap().0.data, [99]);
        inbox.close();
        assert!(inbox.pop().is_none());
    }
}
