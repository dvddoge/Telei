//! Viewer commands waiting for the network. Consecutive pointer moves collapse
//! into the latest one, never across a click, key or scroll.
use crate::{control::Action, session::Command};
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{Duration, Instant},
};
use tokio::sync::Notify;

const LIMIT: usize = 128;
/// 125 Hz. High-rate mice would otherwise exceed the host's command limit.
const MOVE_INTERVAL: Duration = Duration::from_millis(8);
/// Moves sent without any acknowledgment, about half a second. Past that the
/// path is stalled, and more of them would only replay old positions later.
const UNHEARD: u32 = 64;

#[derive(Default)]
struct Queue {
    items: VecDeque<Command>,
    last_move: Option<Instant>,
    acks: u64,
    unheard: u32,
}

#[derive(Default)]
pub struct Outbox {
    queue: Mutex<Queue>,
    ready: Notify,
}

fn position(c: &Command) -> Option<u64> {
    match c {
        Command::Input(epoch, Action::Move(..)) => Some(*epoch),
        _ => None,
    }
}

enum Next {
    Send(Command),
    Hold(Duration),
    Empty,
}

impl Outbox {
    /// False only when too many commands that cannot be merged are waiting.
    pub fn push(&self, command: Command) -> bool {
        let mut q = self.queue.lock().unwrap();
        let epoch = position(&command);
        let full = q.items.len() >= LIMIT;
        match q.items.back_mut() {
            Some(last) if epoch.is_some() && position(last) == epoch => *last = command,
            _ if full => return false,
            _ => q.items.push_back(command),
        }
        drop(q);
        self.ready.notify_one();
        true
    }

    pub fn clear(&self) {
        let mut q = self.queue.lock().unwrap();
        q.items.clear();
        q.unheard = 0;
    }

    pub fn try_next(&self) -> Option<Command> {
        self.queue.lock().unwrap().items.pop_front()
    }

    fn poll(&self, acks: u64) -> Next {
        let mut q = self.queue.lock().unwrap();
        let Some(front) = q.items.front() else {
            return Next::Empty;
        };
        if position(front).is_some() {
            if acks != q.acks {
                q.acks = acks;
                q.unheard = 0;
            }
            // A later click already fixed this position. Do not delay either.
            if q.items.len() == 1 {
                if q.unheard >= UNHEARD {
                    return Next::Hold(MOVE_INTERVAL);
                }
                if let Some(rest) = q
                    .last_move
                    .and_then(|t| MOVE_INTERVAL.checked_sub(t.elapsed()))
                    .filter(|d| !d.is_zero())
                {
                    return Next::Hold(rest);
                }
            }
            q.last_move = Some(Instant::now());
            q.unheard += 1;
        }
        q.items.pop_front().map_or(Next::Empty, Next::Send)
    }

    /// `acks` counts the acknowledgments received from the host so far.
    pub(crate) async fn next(&self, acks: impl Fn() -> u64) -> Command {
        loop {
            match self.poll(acks()) {
                Next::Send(command) => return command,
                Next::Empty => self.ready.notified().await,
                Next::Hold(rest) => {
                    let _ = tokio::time::timeout(rest, self.ready.notified()).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(action: Action) -> Command {
        Command::Input(7, action)
    }

    #[test]
    fn moves_collapse_but_never_cross_a_click() {
        let out = Outbox::default();
        for i in 0..5000 {
            assert!(out.push(input(Action::Move(i, i))));
        }
        assert!(out.push(input(Action::Button(0, true, 9, 9))));
        for i in 0..500 {
            assert!(out.push(input(Action::Move(i, 1))));
        }
        assert!(out.push(input(Action::Button(0, false, 9, 9))));
        // A new permission epoch must never reuse an older position.
        out.push(Command::Input(7, Action::Move(1, 1)));
        out.push(Command::Input(8, Action::Move(2, 2)));
        let list: Vec<_> = std::iter::from_fn(|| out.try_next()).collect();
        assert!(matches!(
            list[..],
            [
                Command::Input(7, Action::Move(4999, 4999)),
                Command::Input(7, Action::Button(0, true, ..)),
                Command::Input(7, Action::Move(499, 1)),
                Command::Input(7, Action::Button(0, false, ..)),
                Command::Input(7, Action::Move(1, 1)),
                Command::Input(8, Action::Move(2, 2)),
            ]
        ));
    }

    #[test]
    fn unmergeable_backlog_is_still_refused() {
        let out = Outbox::default();
        for _ in 0..LIMIT {
            assert!(out.push(input(Action::Scroll(120))));
        }
        assert!(!out.push(input(Action::Scroll(120))));
    }

    #[tokio::test]
    async fn stalled_path_keeps_only_the_latest_position() {
        let out = Outbox::default();
        for i in 0..UNHEARD as u16 {
            out.push(input(Action::Move(i, 0)));
            out.next(|| 1).await;
        }
        for i in 0..5000 {
            out.push(input(Action::Move(i, 1)));
        }
        let wait = Duration::from_millis(60);
        assert!(tokio::time::timeout(wait, out.next(|| 1)).await.is_err());
        // Clicks still leave at once, right after their position.
        out.push(input(Action::Button(0, true, 9, 9)));
        assert!(matches!(
            out.next(|| 1).await,
            Command::Input(_, Action::Move(4999, 1))
        ));
        assert!(matches!(
            out.next(|| 1).await,
            Command::Input(_, Action::Button(..))
        ));
        // The first acknowledgment releases the pointer again.
        out.push(input(Action::Move(7, 7)));
        assert!(matches!(
            out.next(|| 2).await,
            Command::Input(_, Action::Move(7, 7))
        ));
    }

    #[tokio::test]
    async fn fast_mouse_stays_below_the_host_limit_without_delaying_clicks() {
        let out = std::sync::Arc::new(Outbox::default());
        let feed = out.clone();
        let mouse = tokio::spawn(async move {
            let start = Instant::now();
            let mut i = 0u16;
            while start.elapsed() < Duration::from_millis(500) {
                for _ in 0..16 {
                    i = i.wrapping_add(1);
                    feed.push(input(Action::Move(i, 0)));
                }
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            feed.push(input(Action::Key(65, true)));
            i
        });
        let (mut moves, mut last) = (0, 0);
        loop {
            match out.next(move || moves).await {
                Command::Input(_, Action::Move(x, _)) => {
                    moves += 1;
                    last = x;
                }
                _ => break,
            }
        }
        assert_eq!(mouse.await.unwrap(), last);
        assert!((5..=70).contains(&moves), "{moves} movimentos em 0,5 s");
    }
}
