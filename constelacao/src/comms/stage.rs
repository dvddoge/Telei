//! Ephemeral state on the same authenticated route as call audio. Never a post,
//! a clipboard token or permission to receive video. Silence expires stale state.
use super::voice;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const HEADER: usize = 12;
const MAGIC: &[u8] = b"TS1";
const TTL: Duration = Duration::from_secs(4);

pub fn packet(generation: u64, mic: bool, screen: Option<&str>) -> Option<Vec<u8>> {
    let ticket = screen.unwrap_or_default();
    if ticket.len() > 1024 - HEADER {
        return None;
    }
    let mut data = generation.to_le_bytes().to_vec();
    data.extend(MAGIC);
    data.push(mic as u8);
    data.extend(ticket.as_bytes());
    // A state packet must never be handed to a PCM decoder, even an older one.
    if voice::generation(&data).is_some() {
        data.push(0);
    }
    Some(data)
}

fn parse(data: &[u8]) -> Option<(u64, bool, &str)> {
    if data.len() < HEADER
        || data.len() > 1024
        || voice::generation(data).is_some()
        || &data[8..11] != MAGIC
        || data[11] > 1
    {
        return None;
    }
    let text = std::str::from_utf8(&data[HEADER..])
        .ok()?
        .trim_end_matches('\0');
    if !text.is_empty()
        && !text.strip_prefix("telei1-").is_some_and(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        })
    {
        return None;
    }
    Some((
        u64::from_le_bytes(data[..8].try_into().ok()?),
        data[11] == 1,
        text,
    ))
}

pub(super) fn generation(bytes: &[u8]) -> Option<u64> {
    parse(bytes).map(|a| a.0)
}

#[derive(Default)]
struct State {
    token: u64,
    updated: Option<Instant>,
    mic: bool,
    screen: String,
    peak: Option<(Instant, f32)>,
}

#[derive(Clone, Default)]
pub struct Stage(Arc<Mutex<BTreeMap<u64, State>>>);
impl Stage {
    pub fn observe(&self, id: u64, bytes: &[u8]) {
        let pcm = voice::generation(bytes);
        let info = parse(bytes);
        let Some(token) = pcm.or(info.map(|t| t.0)) else {
            return;
        };
        let mut entries = self.0.lock().unwrap();
        if entries.len() >= 16 && !entries.contains_key(&id) {
            entries.retain(|_, v| v.updated.is_some_and(|t| t.elapsed() < TTL));
            if entries.len() >= 16 {
                return;
            }
        }
        let s = entries.entry(id).or_default();
        if token != s.token {
            *s = State {
                token,
                ..Default::default()
            };
        }
        if let Some((_, mic, key)) = info {
            s.updated = Some(Instant::now());
            s.mic = mic;
            s.screen.clear();
            s.screen.push_str(key);
        } else {
            let peak = bytes[12..]
                .chunks_exact(2)
                .map(|a| i16::from_le_bytes([a[0], a[1]]).unsigned_abs())
                .max()
                .unwrap_or(0);
            let value = ((peak as f32 - 440.) / 4200.).clamp(0., 1.);
            if value > 0.
                || s.peak
                    .is_some_and(|(t, _)| t.elapsed() > Duration::from_millis(120))
            {
                s.peak = Some((Instant::now(), value));
            }
        }
    }
    pub fn snapshot(&self, id: u64, token: u64) -> (bool, Option<String>, f32) {
        let map = self.0.lock().unwrap();
        let Some(state) = map.get(&id).filter(|s| s.token == token) else {
            return Default::default();
        };
        let fresh = state.updated.is_some_and(|t| t.elapsed() < TTL);
        let level = state.peak.map_or(0., |(t, v)| {
            v * (1. - t.elapsed().as_secs_f32() * 6.).max(0.)
        });
        (
            fresh && state.mic,
            (fresh && !state.screen.is_empty()).then(|| state.screen.clone()),
            level,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn state_is_generation_scoped_distinct_from_pcm_and_expires() {
        let bus = Stage::default();
        for n in [20, 633, 1005] {
            let key = format!("telei1-{}", "X".repeat(n));
            let data = packet(117, true, Some(&key)).unwrap();
            assert_eq!(voice::generation(&data), None);
            bus.observe(41, &data);
            assert_eq!(bus.snapshot(41, 117), (true, Some(key), 0.));
            assert_eq!(bus.snapshot(41, 118), Default::default());
            bus.0.lock().unwrap().get_mut(&41).unwrap().updated = Some(Instant::now() - TTL);
            assert_eq!(bus.snapshot(41, 117), Default::default());
        }
        bus.observe(41, &packet(117, false, None).unwrap());
        assert_eq!(bus.snapshot(41, 117), Default::default());
        assert!(packet(1, true, Some(&"x".repeat(1024))).is_none());
        assert!(generation(&[0; 24]).is_none());
    }
}
