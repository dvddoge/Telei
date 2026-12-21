//! Video-specific backpressure. Samples are per recipient; no extra wire
//! protocol or request/response roundtrip is required.
use super::*;

pub(super) struct PathBudget {
    pub relay: bool,
    since: Instant,
    rtt_floor: Duration,
    written: u64,
    sent: u64,
    blocked: Duration,
    slow_samples: u8,
    #[cfg(test)]
    cap: u64,
    #[cfg(test)]
    due: Instant,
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
    pub(super) fn new(c: &Connection) -> Self {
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
            written: 0,
            sent: tx(c),
            blocked: Duration::ZERO,
            #[cfg(test)]
            cap,
            #[cfg(test)]
            due: Instant::now(),
        }
    }
    pub(super) fn record(&mut self, c: &Connection, l: &Live, len: usize, wait: Duration) {
        self.written += len as u64;
        self.blocked += wait;
        let elapsed = self.since.elapsed();
        if elapsed < Duration::from_millis(500) {
            return;
        }
        let (relay, rtt) = route(c);
        #[cfg(test)]
        let relay = relay || self.cap > 0;
        if relay != self.relay || self.rtt_floor.is_zero() {
            self.rtt_floor = rtt;
            if relay {
                l.rate_hint.fetch_min(4, Relaxed);
            }
            self.relay = relay;
        }
        self.rtt_floor = self.rtt_floor.min(rtt);
        let now = tx(c);
        let sent = now.saturating_sub(self.sent);
        // The path counters include audio and headers. Estimate conservatively,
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
        if self.slow_samples >= 2 || backlog > 256 * 1024 {
            self.slow_samples = 0;
            let mbps = (sent.min(self.written) as f64 * 8e-6 * 0.85 / elapsed.as_secs_f64()) as u32;
            l.rate_hint.fetch_min(mbps.max(1), Relaxed);
            l.congested.store(true, Relaxed);
        }
        self.since = Instant::now();
        self.written = 0;
        self.blocked = Duration::ZERO;
        self.sent = now;
    }
    // Local tests can put a bandwidth cap in front of the real QUIC stream.
    #[cfg(test)]
    pub(super) async fn shape(&mut self, len: usize) {
        if self.cap == 0 {
            return;
        }
        self.due = self.due.max(Instant::now() - Duration::from_millis(24))
            + Duration::from_secs_f64(len as f64 * 0.008 / self.cap as f64);
        if self.due > Instant::now() {
            tokio::time::sleep_until(self.due.into()).await;
        }
    }
}
