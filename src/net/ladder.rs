//! Per-viewer choice between the full stream and the light one. Pure logic,
//! driven by one sample every half second.
use std::time::{Duration, Instant};

const FIRST_RETRY: Duration = Duration::from_secs(20);
const LAST_RETRY: Duration = Duration::from_secs(300);
const PROBE: Duration = Duration::from_secs(12);

pub(crate) struct Sample {
    /// Video rate the path sustained, only while it was congested.
    pub congested: Option<u32>,
    /// Current rate of the full stream.
    pub full: u32,
    /// Other viewers on the full stream.
    pub company: usize,
    /// Rate from which the light stream looks better than a starved full one.
    pub floor: u32,
    pub available: bool,
    pub shared_relay: bool,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Step {
    Stay,
    /// Ask the encoder of the current stream for a lower rate.
    Lower(u32),
    Light,
    Full,
}

pub(crate) struct Ladder {
    pub light: bool,
    since: Instant,
    retry: Duration,
    calm: Instant,
}

impl Ladder {
    pub fn new(light: bool, now: Instant) -> Self {
        Self {
            light,
            since: now,
            retry: FIRST_RETRY,
            calm: now,
        }
    }

    pub fn go(&mut self, light: bool, now: Instant) -> Step {
        self.light = light;
        self.since = now;
        self.calm = now;
        if light { Step::Light } else { Step::Full }
    }

    pub fn update(&mut self, s: Sample, now: Instant) -> Step {
        if s.congested.is_some() {
            self.calm = now;
        }
        if self.light {
            if !s.available {
                return self.go(false, now);
            }
            return match s.congested {
                Some(rate) => Step::Lower(rate),
                // A quiet low-rate relay is not evidence it can carry the full
                // stream alongside other viewers. Reconsider on migration.
                None if s.shared_relay => Step::Stay,
                None if now - self.calm >= self.retry => self.go(false, now),
                None => Step::Stay,
            };
        }
        let settled = now - self.since;
        if settled > PROBE * 5 {
            self.retry = FIRST_RETRY;
        }
        let Some(rate) = s.congested else {
            return Step::Stay;
        };
        // One slow path must not lower the picture for the rest of the room.
        let alone = s.company == 0;
        if s.available && (rate <= s.floor || (!alone && rate < s.full * 7 / 10)) {
            if settled < PROBE {
                self.retry = (self.retry * 2).min(LAST_RETRY);
            }
            return self.go(true, now);
        }
        Step::Lower(rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(congested: Option<u32>, company: usize) -> Sample {
        Sample {
            congested,
            full: 18,
            company,
            floor: 4,
            available: true,
            shared_relay: false,
        }
    }

    #[test]
    fn slow_viewer_leaves_the_room_quality_alone() {
        let now = Instant::now();
        let mut slow = Ladder::new(false, now);
        assert_eq!(slow.update(sample(Some(8), 5), now), Step::Light);
        let mut mild = Ladder::new(false, now);
        assert_eq!(mild.update(sample(Some(14), 5), now), Step::Lower(14));
        let mut alone = Ladder::new(false, now);
        assert_eq!(alone.update(sample(Some(8), 0), now), Step::Lower(8));
        assert_eq!(alone.update(sample(Some(3), 0), now), Step::Light);
    }

    #[test]
    fn unstable_path_does_not_flip_between_streams() {
        let start = Instant::now();
        let mut ladder = Ladder::new(false, start);
        let mut changes = 0;
        // Ten minutes on a path that never carries the full stream.
        for tick in 0..1200 {
            let now = start + Duration::from_millis(500) * tick;
            let load = if ladder.light { None } else { Some(3) };
            if matches!(
                ladder.update(sample(load, 5), now),
                Step::Light | Step::Full
            ) {
                changes += 1;
            }
        }
        assert!(changes <= 11, "{changes} trocas em dez minutos");
    }

    #[test]
    fn recovered_path_returns_and_stays() {
        let start = Instant::now();
        let mut ladder = Ladder::new(true, start);
        let mut changes = 0;
        for tick in 0..600 {
            let now = start + Duration::from_millis(500) * tick;
            if ladder.update(sample(None, 5), now) != Step::Stay {
                changes += 1;
            }
        }
        assert!(!ladder.light && changes == 1);
    }

    #[test]
    fn shared_relay_waits_for_direct_before_full_probe() {
        let start = Instant::now();
        let mut ladder = Ladder::new(true, start);
        let mut s = sample(None, 1);
        s.shared_relay = true;
        let now = start + FIRST_RETRY;
        assert_eq!(ladder.update(s, now), Step::Stay);
        assert_eq!(ladder.update(sample(None, 1), now), Step::Full);
    }

    #[test]
    fn missing_light_stream_never_strands_a_viewer() {
        let now = Instant::now();
        let mut ladder = Ladder::new(true, now);
        let mut s = sample(Some(2), 1);
        s.available = false;
        assert_eq!(ladder.update(s, now), Step::Full);
    }
}
