//! Stereo WASAPI capture. The sender makes one mix; a receiver never gets isolated tracks.
use crate::session::Live;
use anyhow::{Result, ensure};
use bytes::Bytes;
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::*},
    },
    thread,
    time::{Duration, Instant},
};
use wasapi::*;
use windows::Win32::{Foundation::CloseHandle, System::Diagnostics::ToolHelp::*};

struct Apartment;
impl Apartment {
    fn enter() -> Result<Self> {
        initialize_mta().ok()?;
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { deinitialize() }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    System,
    Mic,
    App(u32, String),
}
#[derive(Clone, Debug)]
pub struct Track {
    pub source: Source,
    pub on: bool,
    pub gain: u8,
    pub peak: f32,
}
impl Track {
    pub fn new(source: Source, on: bool) -> Self {
        Self {
            source,
            on,
            gain: 100,
            peak: 0.,
        }
    }
}

pub fn programs() -> Result<Vec<Source>> {
    let mut procs = HashMap::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let mut row = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snapshot, &mut row).is_ok();
        while ok {
            let name = String::from_utf16_lossy(
                &row.szExeFile[..row
                    .szExeFile
                    .iter()
                    .position(|&v| v == 0)
                    .unwrap_or(row.szExeFile.len())],
            );
            procs.insert(row.th32ProcessID, (row.th32ParentProcessID, name));
            ok = Process32NextW(snapshot, &mut row).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    let mut list = Vec::new();
    let _com = Apartment::enter()?;
    let enumerator = DeviceEnumerator::new()?;
    for dev in (&enumerator.get_device_collection(Direction::Render)?)
        .into_iter()
        .flatten()
    {
        let Ok(sessions) = dev
            .get_iaudiosessionmanager()
            .and_then(|m| m.get_audiosessionenumerator())
        else {
            continue;
        };
        for control in (&sessions).into_iter().flatten() {
            let Ok(mut pid) = control.get_process_id() else {
                continue;
            };
            if pid == 0 || pid == std::process::id() {
                continue;
            }
            let Some((_, name)) = procs.get(&pid) else {
                continue;
            };
            for _ in 0..32 {
                let Some(&(parent, _)) = procs.get(&pid) else {
                    break;
                };
                if procs.get(&parent).is_none_or(|p| p.1 != *name) {
                    break;
                }
                pid = parent;
            }
            let item = Source::App(pid, name.trim_end_matches(".exe").to_string());
            if !list.contains(&item) {
                list.push(item);
            }
        }
    }
    list.sort_by_key(|s| match s {
        Source::App(_, n) => n.to_lowercase(),
        _ => String::new(),
    });
    Ok(list)
}

const SAMPLES: usize = 960; // 10 ms, 48 kHz x 2
struct Tap {
    queue: Arc<Mutex<VecDeque<f32>>>,
    closed: Arc<AtomicBool>,
}
impl Drop for Tap {
    fn drop(&mut self) {
        self.closed.store(true, Release);
    }
}
fn device(source: &Source) -> Result<AudioClient> {
    let direction = match source {
        Source::App(pid, _) => {
            ensure!(programs()?.contains(source), "Processo encerrado");
            return Ok(AudioClient::new_application_loopback_client(*pid, true)?);
        }
        Source::System => Direction::Render,
        Source::Mic => Direction::Capture,
    };
    Ok(DeviceEnumerator::new()?
        .get_default_device(direction)?
        .get_iaudioclient()?)
}
fn capture(source: &Source, q: Arc<Mutex<VecDeque<f32>>>, stop: &AtomicBool) -> Result<()> {
    let _com = Apartment::enter()?;
    let mut client = device(source)?;
    let format = WaveFormat::new(32, 32, SampleType::Float, 48000, 2, None);
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: 0,
    };
    client.initialize_client(&format, Direction::Capture, mode, None)?;
    let event = client.set_get_eventhandle()?;
    let reader = client.get_audiocaptureclient()?;
    client.start_stream()?;
    let mut bytes = Vec::new();
    while !stop.load(Acquire) {
        let _ = event.wait_for_event(40);
        while let Some(n @ 1..) = reader.get_next_packet_size()? {
            ensure!(n <= 48000);
            bytes.resize(n as usize * 8, 0);
            let (got, info) = reader.read_from_device(&mut bytes)?;
            if got == 0 {
                break;
            }
            let mut q = q.lock().unwrap();
            q.extend(
                bytes[..got as usize * 8]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|&v| {
                        if info.flags.silent {
                            0.
                        } else {
                            f32::from_le_bytes(v)
                        }
                    }),
            );
            let extra = q.len().saturating_sub(SAMPLES * 4);
            q.drain(..extra);
        }
    }
    client.stop_stream()?;
    Ok(())
}

fn tap(live: Arc<Live>, source: Source) -> Tap {
    let tap = Tap {
        queue: Default::default(),
        closed: Default::default(),
    };
    let (q, stop) = (tap.queue.clone(), tap.closed.clone());
    crate::session::spawn_media(move || {
        if let Err(e) = capture(&source, q, &stop)
            && !stop.load(Acquire)
        {
            if let Some(t) = live
                .tracks
                .lock()
                .unwrap()
                .iter_mut()
                .find(|t| t.source == source)
            {
                t.on = false;
            }
            live.warn(format!(
                "Não foi possível capturar o áudio ({source:?}) · {e}"
            ));
        }
    });
    tap
}
pub fn mixer(live: Arc<Live>) {
    let mut taps = HashMap::<Source, Tap>::new();
    let mut seq = 0u32;
    let mut next = Instant::now();
    while !live.done() {
        let mut mix = [0f32; SAMPLES];
        let mut tracks = live.tracks.lock().unwrap();
        // An explicit application selection always overrides system-wide loopback.
        let apps = tracks
            .iter()
            .any(|t| t.on && matches!(t.source, Source::App(..)));
        let active = |t: &Track| t.on && !(apps && t.source == Source::System);
        taps.retain(|src, _| tracks.iter().any(|t| active(t) && t.source == *src));
        for t in tracks.iter_mut() {
            if !active(t) {
                t.peak = 0.;
                continue;
            }
            let tap = taps
                .entry(t.source.clone())
                .or_insert_with(|| tap(live.clone(), t.source.clone()));
            let mut q = tap.queue.lock().unwrap();
            let n = q.len().min(SAMPLES);
            t.peak *= 0.86;
            for (sum, x) in mix.iter_mut().zip(q.drain(..n)) {
                let v = x * t.gain as f32 / 100.;
                t.peak = t.peak.max(v.abs().min(1.));
                *sum += v;
            }
        }
        drop(tracks);
        if !taps.is_empty() && live.sound.receiver_count() > 0 {
            for part in mix.as_chunks::<{ SAMPLES / 2 }>().0 {
                let mut packet = Vec::with_capacity(964);
                packet.extend(seq.to_le_bytes());
                seq = seq.wrapping_add(1);
                for v in part {
                    packet.extend(((v.clamp(-1., 1.) * 32767.) as i16).to_le_bytes());
                }
                let _ = live.sound.send(Bytes::from(packet));
            }
        }
        next += Duration::from_millis(10);
        if next.elapsed() > Duration::from_millis(20) {
            next = Instant::now();
        }
        thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}

/// Compressed 10 ms packets start with this and are never 964 bytes long.
pub const OPUS_TAG: [u8; 2] = *b"TO";
const OPUS_HEAD: usize = 6;

#[derive(Default)]
pub struct Buffer {
    samples: VecDeque<u8>,
    seq: Option<u32>,
    decoder: Option<crate::opus::Decoder>,
    meter: Option<(Instant, usize, u32)>,
}
impl Buffer {
    pub fn push(&mut self, p: &[u8]) {
        let (start, bytes, _) = self.meter.get_or_insert((Instant::now(), 0, 0));
        *bytes += p.len();
        let elapsed = start.elapsed();
        if elapsed >= Duration::from_secs(1) {
            let kbps = (*bytes as f64 * 8e-3 / elapsed.as_secs_f64()) as u32;
            self.meter = Some((Instant::now(), 0, kbps));
        }
        if p.len() != 964 {
            if p.starts_with(&OPUS_TAG) && p.len() > OPUS_HEAD {
                self.push_opus(p);
            }
            return;
        }
        let seq = u32::from_le_bytes(p[..4].try_into().unwrap());
        if let Some(previous) = self.seq {
            let gap = seq.wrapping_sub(previous);
            if gap == 0 || gap > i32::MAX as u32 {
                return;
            }
            if gap < 6 {
                self.samples
                    .extend(std::iter::repeat_n(0, 960 * (gap - 1) as usize));
            }
        }
        self.seq = Some(seq);
        self.samples.extend(&p[4..]);
        self.trim();
    }
    fn trim(&mut self) {
        let extra = self.samples.len().saturating_sub(960 * 10);
        self.samples.drain(..extra);
    }
    /// Received rate, counting only the audio payload.
    pub fn kbps(&self) -> u32 {
        self.meter.map_or(0, |m| {
            if m.0.elapsed() < Duration::from_secs(3) {
                m.2
            } else {
                0
            }
        })
    }

    fn push_opus(&mut self, p: &[u8]) {
        let seq = u32::from_le_bytes(p[2..OPUS_HEAD].try_into().unwrap());
        let gap = self.seq.map_or(1, |last| seq.wrapping_sub(last));
        if gap == 0 || gap > i32::MAX as u32 {
            return;
        }
        if self.decoder.is_none() {
            self.decoder = crate::opus::Decoder::new(48_000, 2).ok();
        }
        let Some(decoder) = self.decoder.as_mut() else {
            return;
        };
        self.seq = Some(seq);
        let mut pcm = [0i16; SAMPLES];
        let mut add = |pcm: &[i16]| {
            for v in pcm {
                self.samples.extend(v.to_le_bytes());
            }
        };
        // Up to 30 ms is rebuilt from what was just playing. Longer gaps
        // would only smear, so playback resumes with fresh sound.
        if gap <= 4 {
            for _ in 1..gap {
                if decoder.conceal(&mut pcm).is_ok() {
                    add(&pcm);
                }
            }
        }
        if decoder.decode(&p[OPUS_HEAD..], &mut pcm).is_ok() {
            add(&pcm);
        }
        self.trim();
    }
}
pub fn play(live: Arc<Live>) -> Result<()> {
    let _com = Apartment::enter()?;
    // Only reopen playback. A failed microphone or loopback needs a new opt-in.
    let mut retrying = false;
    while !live.done() {
        if render(&live, &mut retrying).is_ok() || live.done() {
            break;
        }
        if !retrying {
            live.warn("Saída de áudio desconectada. Tentando reconectar…".into());
            retrying = true;
        }
        for _ in 0..20 {
            if live.done() {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(())
}

fn render(live: &Live, retrying: &mut bool) -> Result<()> {
    let mut client = DeviceEnumerator::new()?
        .get_default_device(Direction::Render)?
        .get_iaudioclient()?;
    let format = WaveFormat::new(16, 16, SampleType::Int, 48000, 2, None);
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: client.get_device_period()?.0,
    };
    client.initialize_client(&format, Direction::Render, mode, None)?;
    let event = client.set_get_eventhandle()?;
    let render = client.get_audiorenderclient()?;
    client.start_stream()?;
    if *retrying {
        live.audio.lock().unwrap().samples.clear();
        live.warn("Saída de áudio reconectada.".into());
        *retrying = false;
    }
    let mut primed = false;
    while !live.done() {
        let _ = event.wait_for_event(40);
        let n = client.get_available_space_in_frames()? as usize * 4;
        if n == 0 {
            continue;
        }
        let mut buf = vec![0u8; n];
        let mut audio = live.audio.lock().unwrap();
        let samples = &mut audio.samples;
        if samples.len() >= 2880 {
            primed = true;
        }
        if primed {
            let take = n.min(samples.len());
            for (a, b) in buf.iter_mut().zip(samples.drain(..take)) {
                *a = b;
            }
            if take < n {
                primed = false;
            }
        }
        drop(audio);
        let gain = live.volume.load(Relaxed) as i32;
        for v in buf.as_chunks_mut::<2>().0 {
            let value = i16::from_le_bytes([v[0], v[1]]) as i32;
            v.copy_from_slice(&((value * gain / 100) as i16).to_le_bytes());
        }
        render.write_to_device(&buf, None)?;
    }
    client.stop_stream()?;
    Ok(())
}

#[test]
fn audio_is_bounded_and_monotonic() {
    let mut b = Buffer::default();
    for i in 0u32..100 {
        let mut p = [0; 964];
        p[..4].copy_from_slice(&i.to_le_bytes());
        b.push(&p);
    }
    b.push(&[0; 964]);
    assert_eq!(b.seq, Some(99));
    assert_eq!(b.samples.len(), 9600);
}
#[cfg(test)]
impl Buffer {
    pub fn received(&self) -> bool {
        self.seq.is_some()
    }
}
