//! Video-specific backpressure. Samples are per recipient; no extra wire
//! protocol or request/response roundtrip is required.
use super::{viewer::Viewer, *};

pub(super) const SEVERE_RELAY_RTT: Duration = Duration::from_millis(650);

pub(super) struct PathBudget {
    pub relay: bool,
    since: Instant,
    rtt_floor: Duration,
    written: u64,
    sent: u64,
    blocked: Duration,
    slow_samples: u8,
    audio: u64,
    #[cfg(test)]
    cap: u64,
    #[cfg(test)]
    due: Instant,
    #[cfg(test)]
    cap_until: Option<Instant>,
}

fn route(c: &Connection) -> (bool, Duration) {
    c.paths()
        .iter()
        .find(|p| p.is_selected())
        .map(|p| (!p.is_ip(), p.rtt()))
        .unwrap_or((false, Duration::ZERO))
}
fn tx(c: &Connection) -> u64 {
    let stats = c.stats();
    stats.sent_bytes.saturating_sub(stats.lost_bytes)
}
impl PathBudget {
    pub(super) fn new(c: &Connection, v: &Viewer) -> Self {
        let (relay, rtt_floor) = route(c);
        #[cfg(test)]
        let cap = std::env::var("TELEI_TEST_RELAY_KBPS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        #[cfg(test)]
        let relay = relay || cap > 0;
        Self {
            relay,
            rtt_floor,
            since: Instant::now(),
            slow_samples: 0,
            audio: v.audio_bytes.load(Relaxed),
            written: 0,
            sent: tx(c),
            blocked: Duration::ZERO,
            #[cfg(test)]
            cap,
            #[cfg(test)]
            due: Instant::now(),
            #[cfg(test)]
            cap_until: std::env::var("TELEI_TEST_RELAY_SECONDS")
                .ok()
                .and_then(|s| s.parse::<u32>().ok())
                .map(|secs| Instant::now() + Duration::from_secs(secs.into())),
        }
    }
    pub(super) fn rtt(&self) -> Duration {
        self.rtt_floor
    }
    pub(super) fn wrote(&mut self, len: usize, wait: Duration) {
        self.written += len as u64;
        self.blocked += wait;
    }
    /// None until the interval ends. Then the sustained rate in Mb/s, if the
    /// path was congested. `strain` means frames were already being dropped.
    pub(super) fn sample(
        &mut self,
        c: &Connection,
        v: &Viewer,
        strain: bool,
    ) -> Option<Option<u32>> {
        let elapsed = self.since.elapsed();
        if elapsed < Duration::from_millis(if strain { 150 } else { 500 }) {
            if strain {
                self.slow_samples = 2;
            }
            return None;
        }
        let (relay, rtt) = route(c);
        #[cfg(test)]
        let relay = relay || self.cap > 0;
        if relay != self.relay || self.rtt_floor.is_zero() {
            self.rtt_floor = rtt;
            self.relay = relay;
        }
        self.rtt_floor = self.rtt_floor.min(rtt);
        let now = tx(c);
        let audio = v.audio_bytes.load(Relaxed);
        // Sound shares the path. What is left is the budget for video.
        let sent = now
            .saturating_sub(self.sent)
            .saturating_sub(audio - self.audio);
        // The path counters include headers. Estimate conservatively,
        // only while the queue is growing or the stream is actually blocked.
        let backlog = self.written.saturating_sub(sent);
        let slow = self.blocked > elapsed.mul_f32(0.92)
            || (backlog > 64 * 1024 && backlog > self.written / 4)
            || (rtt > self.rtt_floor * 2 + Duration::from_millis(65) && self.written > 96 * 1024);
        // An isolated large keyframe is not persistent congestion.
        self.slow_samples = if slow {
            self.slow_samples.saturating_add(1)
        } else {
            0
        };
        // An already bloated relay path can have a high RTT floor. A
        // relative increase alone would call it healthy and probe full HD.
        let mut result = None;
        if relay && rtt >= SEVERE_RELAY_RTT {
            result = Some(1);
        } else if strain || self.slow_samples >= 2 || backlog > 256 * 1024 {
            self.slow_samples = 0;
            let mbps = (sent.min(self.written) as f64 * 8e-6 * 0.85 / elapsed.as_secs_f64()) as u32;
            result = Some(mbps.max(1));
        }
        self.since = Instant::now();
        self.written = 0;
        self.blocked = Duration::ZERO;
        self.sent = now;
        self.audio = audio;
        Some(result)
    }
    // Local tests can put a bandwidth cap in front of the real QUIC stream.
    #[cfg(test)]
    pub(super) async fn shape(&mut self, len: usize) {
        if self.cap_until.is_some_and(|until| Instant::now() >= until) {
            self.cap = 0;
        }
        if self.cap == 0 {
            return;
        }
        let due = self.due.max(Instant::now() - Duration::from_millis(24))
            + Duration::from_secs_f64(len as f64 * 0.008 / self.cap as f64);
        if due > Instant::now() {
            tokio::time::sleep_until(due.into()).await;
        }
        // A cancelled write never enqueued the remaining bytes.
        self.due = due;
    }
}
