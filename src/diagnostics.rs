//! Numbers for the optional connection panel. Nothing here leaves the device.
pub use crate::net::rtc::start_log as start_webrtc_log;
use std::{
    collections::VecDeque,
    sync::{
        Mutex,
        atomic::{AtomicU32, AtomicU64, Ordering::*},
    },
    time::Duration,
};

/// Median and p95 of recent samples, in milliseconds.
#[derive(Default)]
pub struct Timing(Mutex<VecDeque<f32>>);
impl Timing {
    pub fn record(&self, took: Duration) {
        let mut list = self.0.lock().unwrap();
        if list.len() == 240 {
            list.pop_front();
        }
        list.push_back(took.as_secs_f32() * 1e3);
    }
    pub fn clear(&self) {
        self.0.lock().unwrap().clear();
    }
    pub fn summary(&self) -> Option<(f32, f32)> {
        let mut list: Vec<_> = self.0.lock().unwrap().iter().copied().collect();
        if list.is_empty() {
            return None;
        }
        list.sort_by(f32::total_cmp);
        Some((list[list.len() / 2], list[list.len() * 95 / 100]))
    }
}

#[derive(Default)]
pub struct Diagnostics {
    pub capture: Timing,
    pub encode: Timing,
    pub encode_light: Timing,
    pub decode: Timing,
    /// Time from a decoded frame until the interface picked it up.
    pub present: Timing,
    pub shown: AtomicU64,
    pub replaced: AtomicU64,
    pub skipped: AtomicU64,
    pub queued: AtomicU32,
    pub queue_ms: AtomicU32,
    /// Viewer side only. The host keeps one report per person.
    pub link: Mutex<Link>,
}
impl Diagnostics {
    pub(crate) fn reset_viewer(&self) {
        for t in [&self.decode, &self.present] {
            t.clear();
        }
        self.queued.store(0, Relaxed);
        self.queue_ms.store(0, Relaxed);
        *self.link.lock().unwrap() = Link::default();
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub relay: bool,
    pub rtt_ms: u32,
    pub loss: f32,
    pub queue_ms: u32,
    /// Dropped in the last few seconds, not since the start.
    pub drops: u32,
    pub total_drops: u64,
    pub size: (u32, u32),
    pub codec: &'static str,
    pub hardware: bool,
    pub light: bool,
    pub audio_kbps: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Good,
    Fair(&'static str),
    Poor(&'static str),
}
impl Link {
    /// The worst cause first, so the panel can say what to do about it.
    pub fn health(&self) -> Health {
        use Health::*;
        match self {
            l if l.loss >= 5. => Poor("Perda de pacotes alta"),
            l if l.queue_ms >= 250 => Poor("Vídeo acumulando na fila"),
            l if l.rtt_ms >= 250 => Poor("Rota muito distante"),
            l if l.loss >= 1. => Fair("Alguma perda de pacotes"),
            l if l.drops > 0 => Fair("Quadros descartados há pouco"),
            l if l.queue_ms >= 100 => Fair("Fila de vídeo crescendo"),
            l if l.light => Fair("Qualidade reduzida para caber na banda"),
            l if l.rtt_ms >= 120 => Fair("Rota distante"),
            l if l.relay => Fair("Sem rota direta, usando relay"),
            _ => Good,
        }
    }
}

/// Packet loss between two readings of the connection counters.
#[derive(Default)]
pub(crate) struct Loss {
    sent: u64,
    lost: u64,
}
impl Loss {
    pub(crate) fn sample(&mut self, sent: u64, lost: u64) -> f32 {
        let (ds, dl) = (
            sent.saturating_sub(self.sent),
            lost.saturating_sub(self.lost),
        );
        (self.sent, self.lost) = (sent, lost);
        // A handful of packets says nothing about the path.
        if ds < 20 {
            0.
        } else {
            dl.min(ds) as f32 * 100. / ds as f32
        }
    }
}

#[test]
fn health_names_the_worst_cause() {
    assert_eq!(Link::default().health(), Health::Good);
    let l = Link {
        relay: true,
        loss: 8.,
        queue_ms: 400,
        ..Default::default()
    };
    assert_eq!(l.health(), Health::Poor("Perda de pacotes alta"));
    let mut loss = Loss::default();
    assert_eq!(loss.sample(10, 5), 0.);
    assert_eq!(loss.sample(210, 15), 5.);
}
