//! Turns captured pictures into up to two live streams. The light one runs on
//! its own thread and only exists while somebody is watching it.
use crate::{
    capture,
    codec::{Codec, Format, Kind, Media},
    diagnostics::Timing,
    session::{Bitrate, Layer, Live, Packet, Profile, spawn_media},
};
use anyhow::{Context, Result};
use std::{
    sync::{Arc, Condvar, Mutex, atomic::Ordering::*},
    time::{Duration, Instant},
};

const KEY_GAP: Duration = Duration::from_millis(250);
/// Viewers and loss recovery request IDRs on demand; periodic keys stay rare.
const MAX_KEY_GAP: Duration = Duration::from_secs(30);

pub(crate) struct Stream {
    format: Format,
    pub rate: Bitrate,
    encoder: Option<Codec>,
    d3d: Option<capture::D3dManager>,
    d3d_failed: bool,
    av1_failed: bool,
    last_key: Instant,
    last_sent: Instant,
    pub frames: u32,
    pub bytes: usize,
    /// Simulates a busy host before the next frame.
    #[cfg(test)]
    pub stall: Duration,
}
impl Stream {
    pub fn new(format: Format) -> Self {
        Self::with_d3d(format, None)
    }

    pub fn with_d3d(format: Format, d3d: Option<capture::D3dManager>) -> Self {
        let now = Instant::now();
        Self {
            format,
            rate: Bitrate::new(format.mbps),
            encoder: None,
            d3d,
            d3d_failed: false,
            av1_failed: false,
            last_key: now - MAX_KEY_GAP,
            last_sent: now,
            frames: 0,
            bytes: 0,
            #[cfg(test)]
            stall: Duration::ZERO,
        }
    }

    pub fn accepts_surface(&self) -> bool {
        self.d3d.is_some()
            && !self.d3d_failed
            && self
                .encoder
                .as_ref()
                .is_none_or(Codec::accepts_surface)
    }

    pub fn using_gpu(&self) -> bool {
        self.encoder.as_ref().is_some_and(Codec::using_gpu)
    }
    pub fn kind(&self) -> Kind {
        self.encoder.as_ref().map(Codec::kind).unwrap_or_default()
    }

    /// Follows demand, codec support and path feedback. False when idle.
    pub fn sync(&mut self, l: &Live, layer: &Layer) -> Result<bool> {
        if layer.video.receiver_count() == 0 {
            if self.encoder.take().is_some() {
                layer.congested.store(false, Relaxed);
            }
            return Ok(false);
        }
        let av1 = l.av1.load(Relaxed) && !self.av1_failed && layer.legacy.load(Acquire) == 0;
        let kind = if av1 { Kind::Av1 } else { Kind::H264 };
        match self.encoder.as_mut() {
            Some(enc) if enc.kind() == kind => self.rate.adjust(layer, enc)?,
            Some(_) => self.open(kind)?,
            None => {
                self.rate.start(layer);
                self.open(kind)?;
            }
        }
        layer.rate.store(self.rate.target, Relaxed);
        Ok(true)
    }

    fn open(&mut self, kind: Kind) -> Result<()> {
        // Release the hardware session before asking for another one.
        self.encoder = None;
        let format = Format {
            mbps: self.rate.target,
            ..self.format
        };
        if let Some(manager) = self.d3d.as_ref().filter(|_| !self.d3d_failed) {
            if let Ok(enc) = Codec::encoder_d3d11(format, kind, manager) {
                self.encoder = Some(enc);
                return Ok(());
            }
            if kind == Kind::Av1 {
                self.av1_failed = true;
                if let Ok(enc) = Codec::encoder_d3d11(format, Kind::H264, manager) {
                    self.encoder = Some(enc);
                    return Ok(());
                }
            }
            self.d3d_failed = true;
        }
        self.encoder = Some(match Codec::encoder_of(format, kind) {
            Ok(enc) => enc,
            Err(_) if kind == Kind::Av1 => {
                self.av1_failed = true;
                Codec::encoder(format)?
            }
            Err(e) => return Err(e.context("Codificador H.264 do Windows")),
        });
        Ok(())
    }

    /// An unchanged picture is still repeated for new viewers and once a second.
    pub fn due(&self, layer: &Layer) -> bool {
        self.encoder.is_some()
            && ((layer.refresh.load(Relaxed) && self.last_key.elapsed() >= KEY_GAP)
                || self.last_sent.elapsed() >= Duration::from_secs(1))
    }

    fn emit(&mut self, layer: &Layer, batch: Vec<Vec<u8>>) {
        let kind = self.kind();
        for data in batch {
            let key = kind.is_key(&data);
            let now = Instant::now();
            if key {
                self.last_key = now;
            }
            self.last_sent = now;
            self.bytes += data.len();
            self.frames += 1;
            let _ = layer.video.send(Packet {
                idr: key,
                data: data.into(),
                at: now,
                format: self.format,
                kind,
            });
        }
    }

    /// Zero-copy encode from a D3D11 NV12 texture. Returns `Ok(false)` if the
    /// driver rejects D3D11 input, allowing the caller to switch to CPU readback.
    pub fn push_surface(
        &mut self,
        layer: &Layer,
        surface: &capture::GpuTexture,
        time: &Timing,
    ) -> Result<bool> {
        let Some(enc) = self.encoder.as_mut() else {
            return Ok(self.accepts_surface());
        };
        if !enc.accepts_surface() {
            return Ok(false);
        }
        let force = (self.last_key.elapsed() >= KEY_GAP && layer.refresh.swap(false, AcqRel))
            || self.last_key.elapsed() >= MAX_KEY_GAP;
        #[cfg(test)]
        std::thread::sleep(std::mem::take(&mut self.stall));
        let start = Instant::now();
        let batch = match enc.compress_surface(surface, force) {
            Ok(batch) => batch,
            Err(_) if enc.kind() == Kind::Av1 => {
                self.av1_failed = true;
                self.open(Kind::H264)?;
                let next = self.encoder.as_mut().unwrap();
                if !next.accepts_surface() {
                    return Ok(false);
                }
                match next.compress_surface(surface, true) {
                    Ok(batch) => batch,
                    Err(_) => {
                        self.d3d_failed = true;
                        self.open(Kind::H264)?;
                        return Ok(false);
                    }
                }
            }
            Err(_) => {
                let kind = enc.kind();
                self.d3d_failed = true;
                self.open(kind)?;
                return Ok(false);
            }
        };
        time.record(start.elapsed());
        self.emit(layer, batch);
        Ok(true)
    }

    pub fn push(&mut self, layer: &Layer, bgra: &[u8], time: &Timing) -> Result<()> {
        let Some(enc) = self.encoder.as_mut() else {
            return Ok(());
        };
        // Simultaneous viewers and slow links must not trigger a storm of
        // large keyframes on the shared encoder.
        let force = (self.last_key.elapsed() >= KEY_GAP && layer.refresh.swap(false, AcqRel))
            || self.last_key.elapsed() >= MAX_KEY_GAP;
        #[cfg(test)]
        std::thread::sleep(std::mem::take(&mut self.stall));
        let start = Instant::now();
        let batch = match enc.compress(bgra, force) {
            Err(_) if enc.kind() == Kind::Av1 => {
                self.av1_failed = true;
                self.open(Kind::H264)?;
                self.encoder.as_mut().unwrap().compress(bgra, true)?
            }
            other => other?,
        };
        time.record(start.elapsed());
        self.emit(layer, batch);
        Ok(())
    }
}

/// What the light stream gives up depends on what is being watched.
pub(crate) fn light_plan(f: Format, profile: Profile) -> Option<(Format, Duration)> {
    if profile == Profile::Reading {
        // Text needs every pixel, not every frame.
        let format = Format {
            fps: 30,
            mbps: f.mbps.min(4),
            ..f
        };
        return Some((format, Duration::from_millis(100)));
    }
    let short = f.w.min(f.h);
    let (target, mbps) = match short {
        900.. => (720, 4),
        600.. => (480, 2),
        _ => return None,
    };
    let scale = |v: u32| (v * target / short) & !1;
    let format = Format {
        w: scale(f.w),
        h: scale(f.h),
        fps: 30,
        mbps: f.mbps.min(mbps),
    };
    format.validate().ok()?;
    // Slightly under one period, so 60 Hz jitter never costs a frame.
    Some((format, Duration::from_millis(29)))
}

struct Picture {
    pixels: Vec<u8>,
    size: (u32, u32),
    fresh: bool,
    stop: bool,
}
type Slot = Arc<(Mutex<Picture>, Condvar)>;

pub(crate) struct Broadcaster {
    format: Format,
    pub main: Stream,
    light: Option<(Format, Duration)>,
    slot: Option<Slot>,
    submitted: Instant,
}
impl Drop for Broadcaster {
    fn drop(&mut self) {
        self.stop_light();
    }
}
impl Broadcaster {
    pub fn new(l: &Live, format: Format) -> Self {
        Self::with_d3d(l, format, None)
    }

    pub fn with_d3d(l: &Live, format: Format, d3d: Option<capture::D3dManager>) -> Self {
        let light = light_plan(format, l.profile());
        l.light_rate
            .store(light.map_or(0, |(f, _)| f.mbps), Release);
        Self {
            format,
            main: Stream::with_d3d(format, d3d),
            light,
            slot: None,
            submitted: Instant::now(),
        }
    }

    fn stop_light(&mut self) {
        if let Some(slot) = self.slot.take() {
            slot.0.lock().unwrap().stop = true;
            slot.1.notify_one();
        }
    }

    /// True while anybody is watching either stream.
    pub fn sync(&mut self, l: &Arc<Live>) -> Result<bool> {
        let main = self.main.sync(l, &l.main)?;
        let wanted = l.light.video.receiver_count() > 0 && l.light_rate.load(Acquire) > 0;
        match (wanted, &self.slot, self.light) {
            (true, None, Some((format, _))) => {
                let slot: Slot = Arc::new((
                    Mutex::new(Picture {
                        pixels: Vec::new(),
                        size: (self.format.w, self.format.h),
                        fresh: false,
                        stop: false,
                    }),
                    Condvar::new(),
                ));
                self.slot = Some(slot.clone());
                self.submitted = Instant::now() - Duration::from_secs(1);
                let (l, source) = (l.clone(), (self.format.w, self.format.h));
                spawn_media(move || {
                    if run_light(&l, &slot, source, format).is_err() {
                        // Viewers go back to the full stream on their own.
                        l.light_rate.store(0, Release);
                    }
                });
            }
            (false, Some(_), _) => self.stop_light(),
            _ => (),
        }
        Ok(main || wanted)
    }

    fn light_due(&self, l: &Live) -> bool {
        self.slot.is_some()
            && (self.submitted.elapsed() >= Duration::from_secs(1)
                || (l.light.refresh.load(Relaxed) && self.submitted.elapsed() >= KEY_GAP))
    }
    pub fn due(&self, l: &Live) -> bool {
        self.main.due(&l.main) || self.light_due(l)
    }

    pub fn push_surface(
        &mut self,
        l: &Live,
        surface: &capture::GpuTexture,
        light_bgra: Option<Vec<u8>>,
        new: bool,
    ) -> Result<bool> {
        if let (Some(slot), Some((light_fmt, _)), Some(mut pixels)) =
            (&self.slot, self.light, light_bgra)
            && pixels.len() == (light_fmt.w * light_fmt.h * 4) as usize
        {
            self.submitted = Instant::now();
            let mut p = slot.0.lock().unwrap();
            std::mem::swap(&mut p.pixels, &mut pixels);
            p.size = (light_fmt.w, light_fmt.h);
            p.fresh = true;
            slot.1.notify_one();
        }
        if new || self.main.due(&l.main) {
            return self
                .main
                .push_surface(&l.main, surface, &l.diagnostics.encode);
        }
        Ok(self.main.accepts_surface())
    }

    pub fn push(&mut self, l: &Live, bgra: &[u8], new: bool) -> Result<()> {
        if let (Some(slot), Some((_, gap))) = (&self.slot, self.light)
            && ((new && self.submitted.elapsed() >= gap) || self.light_due(l))
        {
            self.submitted = Instant::now();
            let mut p = slot.0.lock().unwrap();
            p.pixels.clear();
            p.pixels.extend_from_slice(bgra);
            p.size = (self.format.w, self.format.h);
            p.fresh = true;
            slot.1.notify_one();
        }
        if new || self.main.due(&l.main) {
            self.main.push(&l.main, bgra, &l.diagnostics.encode)?;
        }
        Ok(())
    }
}

fn fit_light<'a>(
    pixels: &'a [u8],
    (sw, sh): (u32, u32),
    target: Format,
    small: &'a mut Vec<u8>,
) -> &'a [u8] {
    let expected = (target.w * target.h * 4) as usize;
    if (sw, sh) == (target.w, target.h) && pixels.len() == expected {
        return pixels;
    }
    small.resize(expected, 0);
    capture::resize(pixels, sw, sh, sw as usize * 4, small, target.w, target.h);
    small
}

fn run_light(l: &Live, slot: &Slot, source: (u32, u32), format: Format) -> Result<()> {
    let _media = Media::start()?;
    let mut stream = Stream::new(format);
    let mut rescue_since: Option<Instant> = None;
    let mut stats_since = Instant::now();
    let (mut pixels, mut small) = (Vec::new(), Vec::new());
    let mut src_size = source;
    loop {
        let fresh = {
            let (mut p, _) = slot
                .1
                .wait_timeout_while(slot.0.lock().unwrap(), Duration::from_millis(100), |p| {
                    !p.fresh && !p.stop
                })
                .unwrap();
            if p.stop || l.done() {
                return Ok(());
            }
            let fresh = std::mem::take(&mut p.fresh);
            if fresh {
                std::mem::swap(&mut p.pixels, &mut pixels);
                src_size = p.size;
            }
            fresh
        };
        if l.light.video.receiver_count() == 0 {
            continue;
        }
        // The normal controller works in whole Mb/s. At its floor use a
        // smaller independent H.264 stream, never drop predicted packets.
        if l.light
            .rate_hint
            .compare_exchange(1, u32::MAX, AcqRel, Relaxed)
            .is_ok()
        {
            if rescue_since.is_none() {
                let short = format.w.min(format.h);
                let scaled = |v: u32| (v * short.min(180) / short) & !1;
                let small = Format {
                    w: scaled(format.w),
                    h: scaled(format.h),
                    fps: 30,
                    mbps: 1,
                };
                stream = Stream::new(small);
                // Keep the negotiated 30 Hz time base but submit fewer frames
                // to leave room for QUIC and audio on a saturated relay.
                stream.encoder = Some(Codec::software(small, true, 300_000)?);
                l.light.refresh.store(true, Release);
            }
            rescue_since = Some(Instant::now());
        }
        if rescue_since.is_some_and(|t| t.elapsed() >= Duration::from_secs(12)) {
            stream = Stream::new(format);
            rescue_since = None;
            l.light.rate_hint.fetch_min(1, Relaxed);
            l.light.refresh.store(true, Release);
        }
        if rescue_since.is_some() {
            if stream.encoder.is_some() && stream.last_sent.elapsed() < Duration::from_millis(78) {
                continue;
            }
        } else if !stream.sync(l, &l.light).context("Segunda qualidade")? {
            continue;
        }
        if !fresh {
            continue;
        }
        let format = stream.format;
        if pixels.len() != (src_size.0 * src_size.1 * 4) as usize {
            continue;
        }
        let picture = fit_light(&pixels, src_size, format, &mut small);
        stream.push(&l.light, picture, &l.diagnostics.encode_light)?;
        if stats_since.elapsed() >= Duration::from_secs(1) {
            let seconds = stats_since.elapsed().as_secs_f32();
            if l.main.video.receiver_count() == 0 {
                *l.stats.lock().unwrap() = format!(
                    "{}p leve · {:.0} fps · {:.2} Mb/s · {} {}",
                    format.h,
                    stream.frames as f32 / seconds,
                    stream.bytes as f32 * 8e-6 / seconds,
                    stream.kind().name(),
                    if stream.using_gpu() { "GPU" } else { "CPU" }
                );
            }
            stream.frames = 0;
            stream.bytes = 0;
            stats_since = Instant::now();
        }
    }
}

#[test]
fn light_plan_keeps_proportions_and_text_resolution() {
    let f = |w, h, mbps| Format {
        w,
        h,
        fps: 60,
        mbps,
    };
    let plan = |f, p| light_plan(f, p).map(|(f, _)| (f.w, f.h, f.fps, f.mbps));
    assert_eq!(
        plan(f(1920, 1080, 18), Profile::Game),
        Some((1280, 720, 30, 4))
    );
    assert_eq!(
        plan(f(2560, 1080, 18), Profile::Movie),
        Some((1706, 720, 30, 4))
    );
    assert_eq!(
        plan(f(1280, 720, 8), Profile::Game),
        Some((852, 480, 30, 2))
    );
    assert_eq!(plan(f(640, 360, 4), Profile::Game), None);
    assert_eq!(
        plan(f(1920, 1080, 18), Profile::Reading),
        Some((1920, 1080, 30, 4))
    );
}

#[test]
fn rescue_downscale_keeps_full_aspect_from_gpu_scaled_light_frame() {
    let src_w = 1280u32;
    let src_h = 720u32;
    let src = [40u8, 120, 220, 255].repeat((src_w * src_h) as usize);
    let rescue = Format {
        w: 320,
        h: 180,
        fps: 30,
        mbps: 1,
    };
    let mut small = Vec::new();
    let out = fit_light(&src, (src_w, src_h), rescue, &mut small);
    assert_eq!(out.len(), (320 * 180 * 4) as usize);
    // Left and right edges must carry the picture color, never black pillar bars.
    assert_eq!(&out[0..4], &[40, 120, 220, 255]);
    assert_eq!(&out[(319 * 4)..(320 * 4)], &[40, 120, 220, 255]);
}
