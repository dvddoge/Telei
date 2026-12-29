//! Host side of one connection: which stream it gets, how stale a frame may
//! be, how much audio fits and when its silence must release held keys.
use super::{
    ladder::{Ladder, Sample, Step},
    pacing::PathBudget,
    *,
};
use crate::{
    diagnostics::{Link, Loss},
    opus,
};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU32, AtomicU64},
};

/// A predicted frame older than this is dropped with the rest of its group.
const STALE: Duration = Duration::from_millis(250);
/// The host sends at least one frame per second, so a live viewer always
/// acknowledges something within this time.
const SILENCE: Duration = Duration::from_millis(2500);
/// How often a viewer without frames checks that its stream still exists.
const WATCH: Duration = Duration::from_millis(250);
const AUDIO: [u32; 4] = [128, 96, 64, 48];
pub(super) const PCM_KBPS: u32 = 1536;

pub(super) struct Viewer {
    pub caps: u32,
    pub audio_bytes: AtomicU64,
    audio_kbps: AtomicU32,
    strained: AtomicBool,
    light: AtomicBool,
    behind: AtomicU32,
    drops: AtomicU64,
    queue_ms: AtomicU32,
    sent: Mutex<Option<(Format, Kind)>>,
}
impl Viewer {
    pub fn new(caps: u32) -> Self {
        Self {
            caps,
            audio_bytes: 0.into(),
            audio_kbps: 0.into(),
            strained: false.into(),
            light: false.into(),
            behind: 0.into(),
            drops: 0.into(),
            queue_ms: 0.into(),
            sent: Default::default(),
        }
    }
    pub fn has(&self, cap: u32) -> bool {
        self.caps & cap != 0
    }

    /// The viewer's decoder fell behind. Bounded by the caller.
    pub fn refresh(&self, l: &Live) {
        self.behind.fetch_add(1, Relaxed);
        let layer = if self.light.load(Relaxed) {
            &l.light
        } else {
            &l.main
        };
        layer.refresh.store(true, Release);
    }

    pub fn report(&self, c: &Connection, loss: f32, before: &mut u64) -> Link {
        let path = c.paths();
        let path = path.iter().find(|p| p.is_selected());
        let total = self.drops.load(Relaxed);
        let sent = *self.sent.lock().unwrap();
        let drops = total.saturating_sub(std::mem::replace(before, total)) as u32;
        Link {
            relay: path.as_ref().is_some_and(|p| !p.is_ip()),
            rtt_ms: path.map_or(0, |p| p.rtt().as_millis() as u32),
            loss,
            queue_ms: self.queue_ms.load(Relaxed),
            drops,
            total_drops: total,
            size: sent.map_or((0, 0), |(f, _)| (f.w, f.h)),
            codec: sent.map_or("", |(_, k)| k.name()),
            hardware: false,
            light: self.light.load(Relaxed),
            audio_kbps: self.audio_kbps.load(Relaxed),
        }
    }
}

/// Counts this viewer on a stream for as long as it is subscribed.
struct Seat<'a> {
    layer: &'a Layer,
    frames: broadcast::Receiver<Packet>,
    legacy: bool,
}
impl<'a> Seat<'a> {
    fn new(layer: &'a Layer, v: &Viewer) -> Self {
        let legacy = !v.has(caps::AV1);
        if legacy {
            layer.legacy.fetch_add(1, AcqRel);
        }
        let frames = layer.video.subscribe();
        layer.refresh.store(true, Release);
        Self {
            layer,
            frames,
            legacy,
        }
    }
}
impl Drop for Seat<'_> {
    fn drop(&mut self) {
        if self.legacy {
            self.layer.legacy.fetch_sub(1, AcqRel);
        }
    }
}

fn header(packet: &Packet) -> Result<Vec<u8>> {
    let body = postcard::to_allocvec(&(packet.format, packet.kind))?;
    let mut data = GROUP.to_be_bytes().to_vec();
    data.push(body.len() as u8);
    data.extend(body);
    Ok(data)
}

/// First rate for a viewer that is alone. A room keeps the rate it has.
fn opening(relay: bool, rtt: Duration) -> u32 {
    if relay {
        4
    } else if rtt > Duration::from_millis(8) {
        10
    } else {
        u32::MAX
    }
}

// Each GOP is independent. Reset an obsolete stream instead of replaying a backlog.
pub(super) async fn send_video(c: &Connection, l: &Live, v: &Viewer) -> Result<()> {
    let mut path = PathBudget::new(c, v);
    let layered = v.has(caps::LAYERS);
    let offered = || layered && l.light_rate.load(Acquire) > 0;
    let company = |light: bool| {
        l.main
            .video
            .receiver_count()
            .saturating_sub(usize::from(!light))
    };
    let shared = || l.main.video.receiver_count() + l.light.video.receiver_count() > 1;
    let distant = path.relay && path.rtt() >= pacing::SEVERE_RELAY_RTT;
    let start_light =
        offered() && path.relay && (company(true) + l.light.video.receiver_count() > 0 || distant);
    if start_light && distant {
        l.light.rate_hint.fetch_min(1, Relaxed);
    }
    let mut ladder = Ladder::new(start_light, Instant::now());
    let pick = |light: bool| if light { &l.light } else { &l.main };
    if company(true) == 0 || (path.relay && !start_light) {
        l.main
            .rate_hint
            .fetch_min(opening(path.relay, path.rtt()), Relaxed);
    }
    v.light.store(ladder.light, Relaxed);
    let mut seat = Seat::new(pick(ladder.light), v);
    // The current picture stays until the other stream has a keyframe ready.
    let mut next: Option<Seat> = None;
    let mut current: Option<SendStream> = None;
    let mut behind_since = Instant::now();
    while !l.done() {
        // A light stream that failed never sends again. Do not wait for it,
        // neither as the current picture nor as the next one.
        if ladder.light && !offered() {
            ladder.go(false, Instant::now());
            next = v.light.load(Relaxed).then(|| {
                if company(true) == 0 {
                    let rate = l.light.rate.load(Relaxed) + 2;
                    l.main.rate_hint.fetch_min(rate, Relaxed);
                }
                Seat::new(&l.main, v)
            });
        }
        let received = tokio::select! {
            biased;
            frame = async { next.as_mut().unwrap().frames.recv().await }, if next.is_some() => {
                match frame {
                    Ok(p) if p.idr => {
                        seat = next.take().unwrap();
                        v.light.store(ladder.light, Relaxed);
                        Ok(p)
                    }
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(e) => Err(e),
                }
            }
            frame = seat.frames.recv() => frame,
            _ = tokio::time::sleep(WATCH) => continue,
        };
        let mut strain = false;
        match received {
            Ok(p) => {
                let len = p.data.len();
                ensure!(len <= VIDEO_LIMIT);
                v.queue_ms.store(p.at.elapsed().as_millis() as u32, Relaxed);
                // Never show a codec this viewer did not announce.
                let foreign = p.kind == Kind::Av1 && !v.has(caps::AV1);
                let late = !p.idr && p.at.elapsed() > STALE;
                if foreign || (late && current.is_some()) {
                    if let Some(mut s) = current.take() {
                        let _ = s.reset(1u32.into());
                        v.drops.fetch_add(1, Relaxed);
                        strain = late;
                    }
                    seat.layer.refresh.store(true, Release);
                } else {
                    if p.idr {
                        if let Some(mut s) = current.take() {
                            s.finish()?;
                        }
                        let mut s = c.open_uni().await?;
                        if layered {
                            s.write_all(&header(&p)?).await?;
                        }
                        current = Some(s);
                        *v.sent.lock().unwrap() = Some((p.format, p.kind));
                    }
                    if let Some(s) = current.as_mut() {
                        let start = Instant::now();
                        let limit = Duration::from_millis(if p.idr { 900 } else { 300 });
                        let sent = timeout(limit, async {
                            #[cfg(test)]
                            path.shape(len).await;
                            let size = bytes::Bytes::copy_from_slice(&(len as u32).to_be_bytes());
                            s.write_all_chunks(&mut [size, p.data]).await
                        })
                        .await;
                        path.wrote(len, start.elapsed());
                        match sent {
                            Ok(done) => done?,
                            Err(_) => {
                                let _ = s.reset(1u32.into());
                                current = None;
                                v.drops.fetch_add(1, Relaxed);
                                seat.layer.refresh.store(true, Release);
                                strain = true;
                            }
                        }
                    } else {
                        v.drops.fetch_add(1, Relaxed);
                    }
                }
            }
            Err(broadcast::error::RecvError::Lagged(n)) => {
                if let Some(mut s) = current.take() {
                    let _ = s.reset(1u32.into());
                }
                v.drops.fetch_add(n, Relaxed);
                seat.layer.refresh.store(true, Release);
                strain = true;
            }
            Err(_) => break,
        }
        let Some(mut congested) = path.sample(c, v, strain) else {
            continue;
        };
        if congested.is_some() {
            v.strained.store(true, Relaxed);
        }
        let floor = l.light_rate.load(Acquire);
        // Three calls for help in ten seconds: the computer, not the path.
        if behind_since.elapsed() > Duration::from_secs(10) {
            behind_since = Instant::now();
            v.behind.store(0, Relaxed);
        } else if !ladder.light && v.behind.load(Relaxed) >= 3 && offered() {
            v.behind.store(0, Relaxed);
            congested = Some(congested.map_or(floor, |rate| rate.min(floor)));
        }
        if next.is_some() {
            continue;
        }
        // Also isolate a viewer that arrived first on relay, or migrated
        // from direct while other viewers were already connected.
        let shared_relay = path.relay && shared();
        if shared_relay && !ladder.light && offered() {
            congested = Some(congested.unwrap_or(floor).min(floor));
        }
        let step = ladder.update(
            Sample {
                congested,
                full: l.main.rate.load(Relaxed),
                company: company(ladder.light),
                floor,
                available: offered(),
                shared_relay,
            },
            Instant::now(),
        );
        match step {
            Step::Stay => (),
            Step::Lower(rate) => {
                seat.layer.rate_hint.fetch_min(rate.max(1), Relaxed);
                seat.layer.congested.store(true, Relaxed);
            }
            Step::Light => {
                if let Some(rate) = congested {
                    l.light.rate_hint.fetch_min(rate, Relaxed);
                }
                next = Some(Seat::new(&l.light, v));
            }
            Step::Full => {
                if company(true) == 0 {
                    // Nobody else depends on it. Climb instead of jumping.
                    l.main.rate_hint.fetch_min(floor + 2, Relaxed);
                }
                next = Some(Seat::new(&l.main, v));
            }
        }
    }
    Ok(())
}

/// The mixer publishes 5 ms of PCM. Older viewers get it untouched.
pub(super) async fn send_audio(c: &Connection, l: &Live, v: &Viewer) -> Result<()> {
    let mut sound = l.sound.subscribe();
    let mut encoder = if v.has(caps::OPUS) {
        opus::Encoder::new(48_000, 2, AUDIO[0]).ok()
    } else {
        None
    };
    let (mut tier, mut calm) = (0, Instant::now());
    let mut loss = Loss::default();
    let mut tick = Instant::now();
    let mut half: Option<(u32, Bytes)> = None;
    let mut pcm = Vec::with_capacity(960);
    while !l.done() {
        let packet = match sound.recv().await {
            Ok(p) => p,
            Err(broadcast::error::RecvError::Lagged(_)) => {
                half = None;
                continue;
            }
            _ => break,
        };
        let Some(enc) = encoder.as_mut() else {
            v.audio_kbps.store(PCM_KBPS, Relaxed);
            v.audio_bytes.fetch_add(packet.len() as u64, Relaxed);
            c.send_datagram(packet)?;
            continue;
        };
        if tick.elapsed() >= Duration::from_secs(1) {
            tick = Instant::now();
            let s = c.stats();
            let lost = loss.sample(s.sent_packets, s.lost_packets);
            let bad = v.strained.swap(false, Relaxed) || lost >= 3.;
            if bad {
                calm = Instant::now();
                tier = (tier + 1).min(AUDIO.len() - 1);
            } else if tier > 0 && calm.elapsed() >= Duration::from_secs(8) {
                calm = Instant::now();
                tier -= 1;
            }
            enc.tune(AUDIO[tier], lost as u32)?;
        }
        v.audio_kbps.store(AUDIO[tier], Relaxed);
        let seq = u32::from_le_bytes(packet[..4].try_into()?);
        if seq & 1 == 0 {
            half = Some((seq, packet));
            continue;
        }
        let Some((first, start)) = half.take() else {
            continue;
        };
        if first.wrapping_add(1) != seq {
            continue;
        }
        pcm.clear();
        for part in [&start[4..], &packet[4..]] {
            pcm.extend(
                part.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|s| i16::from_le_bytes(*s)),
            );
        }
        let mut data = audio::OPUS_TAG.to_vec();
        data.extend((seq >> 1).to_le_bytes());
        enc.encode(&pcm, &mut data)?;
        v.audio_bytes.fetch_add(data.len() as u64, Relaxed);
        c.send_datagram(data.into())?;
    }
    Ok(())
}

/// True once when nothing arrived for too long, until the path speaks again.
struct Silence {
    count: u64,
    since: Instant,
    told: bool,
}
impl Silence {
    fn check(&mut self, count: u64, now: Instant) -> bool {
        if count != self.count {
            *self = Self {
                count,
                since: now,
                told: false,
            };
        }
        let quiet = !self.told && now - self.since >= SILENCE;
        self.told |= quiet;
        quiet
    }
}
pub(super) async fn guard_input(c: &Connection, l: &Live, id: u64) -> Result<()> {
    let mut silence = Silence {
        count: 0,
        since: Instant::now(),
        told: false,
    };
    while !l.done() {
        let controlling = {
            let mut room = l.room.lock().unwrap();
            let active = room.controller() == Some(id);
            if active {
                room.remote_turn(id);
            }
            active
        };
        tokio::time::sleep(Duration::from_millis(if controlling { 25 } else { 250 })).await;
        if silence.check(c.stats().udp_rx.datagrams, Instant::now()) {
            l.room.lock().unwrap().silence(id);
        }
    }
    Ok(())
}

#[test]
fn silence_is_reported_once_and_rearms() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut s = Silence {
        count: 0,
        since: start,
        told: false,
    };
    // One frame per second on a static screen is not silence.
    for i in 1..10 {
        assert!(!s.check(i, at(i * 1000)));
    }
    assert!(!s.check(9, at(11_000)));
    assert!(s.check(9, at(11_600)));
    assert!(!s.check(9, at(20_000)));
    assert!(!s.check(10, at(20_100)));
    assert!(s.check(10, at(22_700)));
}
