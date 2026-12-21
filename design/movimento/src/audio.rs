use anyhow::{Result, ensure};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering::*},
    },
    thread,
};
use wasapi::*;

pub const RATE: usize = 48000;
const HOP: usize = RATE / 100;
pub type Voices = [[f32; 4]; 6];
const STEMS: [&[u8]; 6] = [
    include_bytes!("../assets/0.wav"),
    include_bytes!("../assets/1.wav"),
    include_bytes!("../assets/2.wav"),
    include_bytes!("../assets/3.wav"),
    include_bytes!("../assets/4.wav"),
    include_bytes!("../assets/5.wav"),
];

// Only the baked stems use this decoder. Each has its own PCM16 mono track.
fn wave(bytes: &[u8]) -> Vec<f32> {
    assert_eq!(&bytes[0..4], b"RIFF");
    let mut pos = 12;
    let mut rate = 0;
    while pos + 8 <= bytes.len() {
        let data = &bytes[pos..];
        let n = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
        match &data[..4] {
            b"fmt " => {
                assert_eq!(&data[8..12], &[1, 0, 1, 0]);
                assert_eq!(data[22], 16);
                rate = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
            }
            b"data" => {
                let v = data[8..8 + n]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&v| i16::from_le_bytes(v) as f32 / 32768.0)
                    .collect::<Vec<_>>();
                let start = v
                    .iter()
                    .position(|s| s.abs() > 0.004)
                    .unwrap()
                    .saturating_sub(rate / 30);
                let end =
                    (v.iter().rposition(|s| s.abs() > 0.004).unwrap() + rate / 16).min(v.len() - 1);
                let gain = 0.82 / v.iter().fold(0.1_f32, |a, x| a.max(x.abs()));
                return (0..(end - start) * RATE / rate)
                    .map(|j| {
                        let a = start + j * rate / RATE;
                        let f = (j * rate % RATE) as f32 / RATE as f32;
                        (v[a] + f * (v[a + 1] - v[a])) * gain
                    })
                    .collect();
            }
            _ => {}
        }
        pos += 8 + n + (n & 1);
    }
    panic!("Faixa de voz inválida")
}

#[derive(Default, Clone, Copy)]
struct Follower {
    fast: f32,
    slow: f32,
    hold: u8,
    activity: f32,
    prev: f32,
    floor: f32,
}
impl Follower {
    // One analysis block is 10 ms. The short envelope drives the mouth and the
    // long envelope moves the head. A hold keeps the border lit between syllables.
    fn tick(&mut self, samples: &[f32]) -> [f32; 4] {
        let mut energy = 0.0;
        let mut high = 0.0;
        for &s in samples {
            energy += s * s;
            high += (s - self.prev).powi(2);
            self.prev = s;
        }
        let rms = (energy / samples.len() as f32).sqrt();
        let gate = (self.floor * 2.6).clamp(0.004, 0.032);
        if rms < gate || self.hold == 0 {
            self.floor += (rms - self.floor) * 0.018;
        }
        let val = ((rms - gate * 0.65).max(0.0) * 8.0).sqrt().min(1.0);
        self.fast += (val - self.fast) * if val > self.fast { 0.67 } else { 0.235 };
        self.slow += (self.fast - self.slow) * 0.096;
        if rms > gate {
            self.hold = 15;
        } else {
            self.hold = self.hold.saturating_sub(1);
        }
        let goal = if self.hold > 0 { 1.0 } else { 0.0 };
        self.activity += (goal - self.activity) * if goal > 0.0 { 0.46 } else { 0.149 };
        [
            self.fast,
            self.activity,
            (high / (energy + 0.0001)).sqrt().min(1.0) * self.fast,
            self.slow,
        ]
    }
}
pub struct Dialogue {
    pub mix: Vec<i16>,
    levels: Vec<Voices>,
}
impl Dialogue {
    pub fn new() -> Self {
        let mut start = RATE / 4;
        let tracks = STEMS.map(|data| {
            let v = wave(data);
            let offset = start;
            start += v.len() + RATE / 5;
            (offset, v)
        });
        let count = (start + RATE / 2).div_ceil(HOP) * HOP;
        let mut mix = vec![0i16; count];
        let mut levels = vec![[[0.0; 4]; 6]; count / HOP];
        for (i, (offset, track)) in tracks.iter().enumerate() {
            let mut model = Follower::default();
            let mut pcm = vec![0.0; count];
            pcm[*offset..*offset + track.len()].copy_from_slice(track);
            for (block, samples) in pcm.chunks(HOP).enumerate() {
                levels[block][i] = model.tick(samples);
            }
            for (s, x) in mix.iter_mut().zip(pcm) {
                *s = s.saturating_add((x * 32767.) as i16);
            }
        }
        Self { mix, levels }
    }
    pub fn levels(&self, n: usize) -> Voices {
        let j = n / HOP % self.levels.len();
        let k = (j + 1) % self.levels.len();
        let f = (n % HOP) as f32 / HOP as f32;
        std::array::from_fn(|i| {
            std::array::from_fn(|a| self.levels[j][i][a] * (1.0 - f) + self.levels[k][i][a] * f)
        })
    }
}

#[derive(Default)]
pub struct State {
    pub pause: AtomicBool,
    pub mute: AtomicBool,
    pub local: AtomicBool,
    pub failed: AtomicBool,
    pub sample: AtomicUsize,
    stop: AtomicBool,
}
pub struct Sound {
    pub state: Arc<State>,
    join: Option<thread::JoinHandle<()>>,
}
impl Sound {
    pub fn start(dialogue: Arc<Dialogue>, muted: bool) -> Self {
        let state = Arc::new(State::default());
        state.mute.store(muted, Release);
        let s = state.clone();
        let join = thread::spawn(move || {
            if let Err(e) = play(&s, &dialogue) {
                eprintln!("Falha na saída de áudio: {e}");
                s.failed.store(true, Release);
            }
        });
        Self {
            state,
            join: Some(join),
        }
    }
}
impl Drop for Sound {
    fn drop(&mut self) {
        self.state.stop.store(true, Release);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}
fn play(s: &State, d: &Dialogue) -> Result<()> {
    initialize_mta().ok()?;
    let mut out = DeviceEnumerator::new()?
        .get_default_device(Direction::Render)?
        .get_iaudioclient()?;
    let format = WaveFormat::new(16, 16, SampleType::Int, RATE, 2, None);
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: out.get_device_period()?.0,
    };
    out.initialize_client(&format, Direction::Render, mode, None)?;
    let event = out.set_get_eventhandle()?;
    let render = out.get_audiorenderclient()?;
    let mut samples = Vec::new();
    let mut pos = 0;
    out.start_stream()?;
    while !s.stop.load(Acquire) {
        let _ = event.wait_for_event(40);
        let n = out.get_available_space_in_frames()? as usize;
        if n == 0 {
            continue;
        }
        samples.resize(n * 4, 0u8);
        let hold = s.pause.load(Acquire) || s.local.load(Acquire);
        let mute = s.mute.load(Acquire);
        s.sample.store(pos, Release);
        for pair in samples.as_chunks_mut::<4>().0 {
            let x = if hold || mute { 0 } else { d.mix[pos] };
            pair[..2].copy_from_slice(&x.to_le_bytes());
            pair[2..].copy_from_slice(&x.to_le_bytes());
            if !hold {
                pos = (pos + 1) % d.mix.len();
            }
        }
        render.write_to_device(&samples, None)?;
    }
    out.stop_stream()?;
    Ok(())
}

#[derive(Default)]
struct Tap {
    level: Mutex<[f32; 4]>,
    stop: AtomicBool,
    failed: AtomicBool,
}
pub struct Mic {
    data: Arc<Tap>,
    join: Option<thread::JoinHandle<()>>,
}
impl Mic {
    pub fn open() -> Self {
        let data = Arc::new(Tap::default());
        let tap = data.clone();
        let join = thread::spawn(move || {
            if let Err(e) = capture(&tap) {
                eprintln!("Falha no microfone: {e}");
                tap.failed.store(true, Release);
            }
        });
        Self {
            data,
            join: Some(join),
        }
    }
    pub fn failed(&self) -> bool {
        self.data.failed.load(Acquire)
    }
    pub fn level(&self) -> [f32; 4] {
        *self.data.level.lock().unwrap()
    }
}
impl Drop for Mic {
    fn drop(&mut self) {
        self.data.stop.store(true, Release);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}
fn capture(tap: &Tap) -> Result<()> {
    initialize_mta().ok()?;
    let mut client = DeviceEnumerator::new()?
        .get_default_device(Direction::Capture)?
        .get_iaudioclient()?;
    let format = WaveFormat::new(32, 32, SampleType::Float, RATE, 1, None);
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: 0,
    };
    client.initialize_client(&format, Direction::Capture, mode, None)?;
    let event = client.set_get_eventhandle()?;
    let reader = client.get_audiocaptureclient()?;
    let mut bytes = Vec::new();
    let mut block = Vec::with_capacity(HOP);
    let mut follower = Follower::default();
    client.start_stream()?;
    while !tap.stop.load(Acquire) {
        let _ = event.wait_for_event(40);
        while let Some(n @ 1..) = reader.get_next_packet_size()? {
            ensure!(n <= 48000);
            if tap.stop.load(Acquire) {
                break;
            }
            bytes.resize(n as usize * 4, 0u8);
            let (got, info) = reader.read_from_device(&mut bytes)?;
            if got == 0 {
                break;
            }
            for &sample in bytes[..got as usize * 4].as_chunks::<4>().0 {
                let value = if info.flags.silent {
                    0.0
                } else {
                    f32::from_le_bytes(sample)
                };
                block.push(value);
                if block.len() == HOP {
                    *tap.level.lock().unwrap() = follower.tick(&block);
                    block.clear();
                }
            }
        }
    }
    client.stop_stream()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silence_and_overlap() {
        let mut a = Follower::default();
        let mut b = Follower::default();
        let silent = [0.; HOP];
        let tone = std::array::from_fn::<_, HOP, _>(|j| (j as f32 * 0.17).sin() * 0.17);
        assert_eq!(a.tick(&silent), [0.; 4]);
        for _ in 0..6 {
            a.tick(&tone);
        }
        assert!(a.activity > 0.95 && b.activity == 0.);
        for _ in 0..6 {
            b.tick(&tone);
        }
        assert!(b.activity > 0.95 && a.activity > 0.95);
        for _ in 0..56 {
            a.tick(&silent);
        }
        assert!(a.activity < 0.01 && a.fast < 0.001 && b.activity > 0.95);
    }
    #[test]
    fn all_six_stems_drive_individual_avatars() {
        let d = Dialogue::new();
        for i in 0..6 {
            assert!(
                d.levels
                    .iter()
                    .filter(|row| row[i][0] > 0.28 && row[i][1] > 0.96)
                    .count()
                    > 40
            );
        }
        assert_eq!(d.levels(0), d.levels(d.mix.len()));
    }
}
