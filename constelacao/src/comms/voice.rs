//! Independent WASAPI endpoints, 20 ms mono PCM datagrams. No device opens
//! until the user joins. Mic capture additionally requires explicit unmute.
use super::View;
use crate::hub;
use anyhow::{Result, ensure};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering::*},
        mpsc,
    },
    thread,
};
use wasapi::*;

const RATE: usize = 16_000;
const SAMPLES: usize = RATE / 50;
const HEADER: usize = 12;
const PACKET: usize = HEADER + 2 * SAMPLES;
type Participants = Arc<Mutex<BTreeMap<u64, u64>>>;

pub(super) fn generation(packet: &[u8]) -> Option<u64> {
    (packet.len() == PACKET).then(|| u64::from_le_bytes(packet[..8].try_into().unwrap()))
}

#[cfg(test)]
impl View {
    pub(crate) fn test_packet(&self, id: u64) -> Vec<u8> {
        let mut data = vec![0; PACKET];
        data[..8].copy_from_slice(&self.speakers[&id].to_le_bytes());
        data
    }
}

#[derive(Default)]
struct Playback {
    samples: VecDeque<i16>,
    last: Option<u32>,
    missing: Vec<u32>,
    primed: bool,
}

impl Playback {
    fn push(&mut self, packet: &[u8]) {
        let seq = u32::from_le_bytes(packet[8..HEADER].try_into().unwrap());
        if let Some(previous) = self.last {
            let gap = seq.wrapping_sub(previous);
            if gap > i32::MAX as u32 {
                // Repair a reordered packet only while its entire slot is queued.
                let age = previous.wrapping_sub(seq) as usize;
                if let Some(index) = self.missing.iter().position(|&n| n == seq)
                    && let Some(start) = self.samples.len().checked_sub((age + 1) * SAMPLES)
                {
                    self.missing.swap_remove(index);
                    for (dst, bytes) in self
                        .samples
                        .iter_mut()
                        .skip(start)
                        .zip(packet[HEADER..].as_chunks::<2>().0)
                    {
                        *dst = i16::from_le_bytes(*bytes);
                    }
                }
                return;
            }
            if gap == 0 {
                return;
            }
            if gap > 3 {
                self.missing.clear();
            } else {
                self.missing.retain(|&n| seq.wrapping_sub(n) < 5);
                self.missing
                    .extend((1..gap).map(|d| previous.wrapping_add(d)));
                self.samples
                    .extend(std::iter::repeat_n(0, (gap - 1) as usize * SAMPLES));
            }
        }
        self.last = Some(seq);
        self.samples.extend(
            packet[HEADER..]
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(i16::from_le_bytes),
        );
        let excess = self.samples.len().saturating_sub(5 * SAMPLES);
        self.samples.drain(..excess);
    }

    fn mix(&mut self, output: &mut [i32]) {
        if !self.primed && self.samples.len() < SAMPLES * 2 {
            return;
        }
        self.primed = self.samples.len() >= output.len();
        let n = output.len().min(self.samples.len());
        for (sum, sample) in output.iter_mut().zip(self.samples.drain(..n)) {
            *sum += i32::from(sample);
        }
    }
}

fn open(direction: Direction) -> Result<AudioClient> {
    let mut client = DeviceEnumerator::new()?
        .get_default_device(direction)?
        .get_iaudioclient()?;
    let channels = if matches!(direction, Direction::Render) {
        2
    } else {
        1
    };
    let format = WaveFormat::new(16, 16, SampleType::Int, RATE, channels, None);
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: client.get_device_period()?.0,
    };
    client.initialize_client(&format, direction, mode, None)?;
    Ok(client)
}

fn capture(
    bus: hub::Voice,
    me: u64,
    token: u64,
    sequence: Arc<AtomicU32>,
    stop: &AtomicBool,
) -> Result<()> {
    let client = open(Direction::Capture)?;
    let event = client.set_get_eventhandle()?;
    let reader = client.get_audiocaptureclient()?;
    client.start_stream()?;
    let mut samples = VecDeque::new();
    let mut buf = Vec::new();
    while !stop.load(Acquire) {
        let _ = event.wait_for_event(40);
        while let Some(n @ 1..) = reader.get_next_packet_size()? {
            ensure!(n as usize <= RATE);
            buf.resize(n as usize * 2, 0);
            let (got, info) = reader.read_from_device(&mut buf)?;
            if got == 0 || stop.load(Acquire) {
                break;
            }
            let data = &mut buf[..got as usize * 2];
            if info.flags.silent {
                data.fill(0);
            }
            samples.extend(data.iter().copied());
            while samples.len() >= 2 * SAMPLES && !stop.load(Acquire) {
                let mut packet = Vec::with_capacity(PACKET);
                packet.extend(token.to_le_bytes());
                packet.extend(sequence.fetch_add(1, Relaxed).to_le_bytes());
                packet.extend(samples.drain(..2 * SAMPLES));
                bus.stage.observe(me, &packet);
                bus.send(packet);
            }
        }
    }
    client.stop_stream()?;
    Ok(())
}

fn stereo(output: &[i32], pcm: &mut Vec<u8>) {
    pcm.clear();
    for &sample in output {
        let bytes = (sample.clamp(-32768, 32767) as i16).to_le_bytes();
        pcm.extend([bytes[0], bytes[1], bytes[0], bytes[1]]);
    }
}

fn render(bus: hub::Voice, speakers: Participants, stop: &AtomicBool) -> Result<()> {
    let client = open(Direction::Render)?;
    let event = client.set_get_eventhandle()?;
    let writer = client.get_audiorenderclient()?;
    client.start_stream()?;
    let mut sources = BTreeMap::<(u64, u64), Playback>::new();
    let mut output = Vec::new();
    let mut pcm = Vec::new();
    while !stop.load(Acquire) {
        let _ = event.wait_for_event(40);
        {
            let speakers = speakers.lock().unwrap();
            sources.retain(|(id, token), _| speakers.get(id) == Some(token));
            for _ in 0..64 {
                let Some((id, data)) = bus.recv() else { break };
                if let Some(token) = generation(&data)
                    && speakers.get(&id) == Some(&token)
                {
                    sources.entry((id, token)).or_default().push(&data);
                }
            }
        }
        let n = client.get_available_space_in_frames()? as usize;
        if n == 0 {
            continue;
        }
        ensure!(n <= RATE);
        output.clear();
        output.resize(n, 0);
        for source in sources.values_mut() {
            source.mix(&mut output);
        }
        stereo(&output, &mut pcm);
        writer.write_to_device(&pcm, None)?;
    }
    client.stop_stream()?;
    Ok(())
}

struct Device {
    stop: Arc<AtomicBool>,
    failure: mpsc::Receiver<String>,
}

impl Device {
    fn start(
        name: &'static str,
        run: impl FnOnce(&AtomicBool) -> Result<()> + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (errors, failure) = mpsc::channel();
        let signal = stop.clone();
        let worker = thread::spawn(move || {
            let result = initialize_mta()
                .ok()
                .map_err(anyhow::Error::from)
                .and_then(|_| {
                    let result = run(&signal);
                    // Each successful CoInitializeEx on this worker must be balanced.
                    unsafe { deinitialize() };
                    result
                });
            if result.is_err() && !signal.load(Acquire) {
                let _ = errors.send(format!(
                    "{name} indisponível. Confira o dispositivo e reative na chamada."
                ));
            }
        });
        telei::session::track_worker(worker);
        Self { stop, failure }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        self.stop.store(true, Release);
    }
}

#[derive(Default)]
pub struct Voice {
    token: Option<u64>,
    mic: Option<Device>,
    output: Option<Device>,
    sequence: Arc<AtomicU32>,
    speakers: Participants,
}

impl Voice {
    pub fn stop(&mut self) {
        self.mic = None;
        self.output = None;
        self.token = None;
        self.speakers.lock().unwrap().clear();
    }

    pub fn tick(
        &mut self,
        client: &mut hub::Client,
        me: u64,
        view: &View,
        mic_on: bool,
        sound_on: bool,
    ) -> Option<String> {
        let next = view.speakers.get(&me).copied();
        if next != self.token {
            self.stop();
            self.token = next;
        }
        let token = next?;
        {
            let mut speakers = self.speakers.lock().unwrap();
            if *speakers != view.speakers {
                speakers.clone_from(&view.speakers);
            }
        }
        if !mic_on {
            self.mic = None;
        } else if self.mic.is_none() {
            let bus = client.audio();
            let seq = self.sequence.clone();
            self.mic = Some(Device::start("Microfone", move |stop| {
                capture(bus, me, token, seq, stop)
            }));
        }
        if !sound_on {
            self.output = None;
        } else if self.output.is_none() {
            let bus = client.audio();
            // Never play buffered speech from before unmuting or switching calls.
            bus.discard_pending();
            let speakers = self.speakers.clone();
            self.output = Some(Device::start("Saída de áudio", move |stop| {
                render(bus, speakers, stop)
            }));
        }
        self.device_error()
    }

    fn device_error(&mut self) -> Option<String> {
        let mut errors = Vec::new();
        for device in [&mut self.mic, &mut self.output] {
            if let Some(error) = device.as_ref().and_then(|d| d.failure.try_recv().ok()) {
                *device = None;
                errors.push(error);
            }
        }
        if errors.is_empty() {
            return None;
        }
        // A caller unable to hear feedback should not keep transmitting.
        self.mic = None;
        Some(errors.join(" "))
    }

    pub fn listening(&self) -> bool {
        self.output.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_output_stops_capture_and_can_be_reopened() {
        let (lost, failure) = mpsc::channel();
        let mut voice = Voice {
            mic: Some(Device {
                stop: Default::default(),
                failure: mpsc::channel().1,
            }),
            output: Some(Device {
                stop: Default::default(),
                failure,
            }),
            ..Default::default()
        };
        let stop = voice.mic.as_ref().unwrap().stop.clone();
        lost.send("Saída desconectada".into()).unwrap();
        assert!(voice.device_error().is_some());
        assert!(stop.load(Acquire) && !voice.listening());
        assert!(voice.device_error().is_none());
    }

    #[test]
    fn reordered_voice_is_repaired_and_centered() {
        let mut src = Playback::default();
        for (seq, value) in [(4u32, 10i16), (6, 30), (5, 20), (5, 99)] {
            let mut packet = [0; PACKET];
            packet[8..12].copy_from_slice(&seq.to_le_bytes());
            for sample in packet[HEADER..].chunks_exact_mut(2) {
                sample.copy_from_slice(&value.to_le_bytes());
            }
            src.push(&packet);
        }
        let mut sum = [0; 3 * SAMPLES];
        src.mix(&mut sum);
        let mut pcm = vec![];
        stereo(&sum, &mut pcm);
        assert_eq!(pcm.len(), 12 * SAMPLES);
        for (i, frame) in pcm.chunks_exact(4).enumerate() {
            let value = [10, 20, 30][i / SAMPLES];
            assert_eq!(frame, [value, 0, value, 0]);
        }
    }

    #[test]
    fn jitter_mixes_separate_speakers_and_drops_stale_packets() {
        let mut sources = [Playback::default(), Playback::default()];
        for (speaker, src) in sources.iter_mut().enumerate() {
            for seq in [u32::MAX, 0, 0, u32::MAX] {
                let mut packet = [0_u8; PACKET];
                packet[8..12].copy_from_slice(&seq.to_le_bytes());
                for sample in packet[12..].as_chunks_mut::<2>().0 {
                    sample.copy_from_slice(&(speaker as i16 + 1).to_le_bytes());
                }
                src.push(&packet);
            }
            assert_eq!(src.samples.len(), SAMPLES * 2);
        }
        let mut sum = [0; SAMPLES];
        for src in &mut sources {
            src.mix(&mut sum);
            for seq in 1_u32..100 {
                let mut packet = [0_u8; PACKET];
                packet[8..12].copy_from_slice(&seq.to_le_bytes());
                src.push(&packet);
            }
            assert_eq!(src.samples.len(), SAMPLES * 5);
        }
        assert!(sum.iter().all(|&s| s == 3));
    }
}
