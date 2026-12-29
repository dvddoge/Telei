//! Minimal safe wrapper over libopus (Rust translation, no C toolchain).
use anyhow::{Result, ensure};
use unsafe_libopus as ffi;

/// Largest payload kept inside one datagram.
pub const MAX_PACKET: usize = 600;

pub struct Encoder {
    raw: *mut ffi::OpusEncoder,
    channels: usize,
}
// The state is exclusively owned and only touched through &mut self.
unsafe impl Send for Encoder {}
impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe { ffi::opus_encoder_destroy(self.raw) }
    }
}
impl Encoder {
    /// Stereo system audio favors delay and music. Mono favors speech and
    /// carries recovery data for the previous packet.
    pub fn new(rate: u32, channels: usize, kbps: u32) -> Result<Self> {
        ensure!(matches!(channels, 1 | 2));
        let mode = if channels == 2 {
            ffi::OPUS_APPLICATION_RESTRICTED_LOWDELAY
        } else {
            ffi::OPUS_APPLICATION_VOIP
        };
        let mut error = 0;
        let raw =
            unsafe { ffi::opus_encoder_create(rate as i32, channels as i32, mode, &mut error) };
        ensure!(error == ffi::OPUS_OK && !raw.is_null(), "Opus indisponível");
        let mut this = Self { raw, channels };
        unsafe {
            ffi::opus_encoder_ctl!(this.raw, ffi::OPUS_SET_COMPLEXITY_REQUEST, 5);
            if channels == 1 {
                ffi::opus_encoder_ctl!(this.raw, ffi::OPUS_SET_INBAND_FEC_REQUEST, 1);
                ffi::opus_encoder_ctl!(
                    this.raw,
                    ffi::OPUS_SET_SIGNAL_REQUEST,
                    ffi::OPUS_SIGNAL_VOICE
                );
            }
        }
        this.tune(kbps, 0)?;
        Ok(this)
    }

    pub fn tune(&mut self, kbps: u32, loss: u32) -> Result<()> {
        let done = unsafe {
            ffi::opus_encoder_ctl!(self.raw, ffi::OPUS_SET_BITRATE_REQUEST, kbps as i32 * 1000)
                == ffi::OPUS_OK
                && ffi::opus_encoder_ctl!(
                    self.raw,
                    ffi::OPUS_SET_PACKET_LOSS_PERC_REQUEST,
                    loss.min(30) as i32
                ) == ffi::OPUS_OK
        };
        ensure!(done, "Taxa de áudio inválida");
        Ok(())
    }

    /// Appends one packet to `out`.
    pub fn encode(&mut self, pcm: &[i16], out: &mut Vec<u8>) -> Result<()> {
        let start = out.len();
        out.resize(start + MAX_PACKET, 0);
        let size = unsafe {
            ffi::opus_encode(
                self.raw,
                pcm.as_ptr(),
                (pcm.len() / self.channels) as i32,
                out[start..].as_mut_ptr(),
                MAX_PACKET as i32,
            )
        };
        out.truncate(start + size.max(0) as usize);
        ensure!(size > 0, "Falha ao compactar o áudio");
        Ok(())
    }
}

pub struct Decoder {
    raw: *mut ffi::OpusDecoder,
    channels: usize,
}
unsafe impl Send for Decoder {}
impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe { ffi::opus_decoder_destroy(self.raw) }
    }
}
impl Decoder {
    pub fn new(rate: u32, channels: usize) -> Result<Self> {
        ensure!(matches!(channels, 1 | 2));
        let mut error = 0;
        let raw = unsafe { ffi::opus_decoder_create(rate as i32, channels as i32, &mut error) };
        ensure!(error == ffi::OPUS_OK && !raw.is_null(), "Opus indisponível");
        Ok(Self { raw, channels })
    }

    fn run(&mut self, data: Option<&[u8]>, pcm: &mut [i16], fec: bool) -> Result<()> {
        let samples = (pcm.len() / self.channels) as i32;
        let (ptr, len) = data.map_or((std::ptr::null(), 0), |d| (d.as_ptr(), d.len() as i32));
        let count =
            unsafe { ffi::opus_decode(self.raw, ptr, len, pcm.as_mut_ptr(), samples, fec as i32) };
        ensure!(count == samples, "Pacote de áudio inválido");
        Ok(())
    }
    pub fn decode(&mut self, data: &[u8], pcm: &mut [i16]) -> Result<()> {
        ensure!(!data.is_empty() && data.len() <= MAX_PACKET);
        self.run(Some(data), pcm, false)
    }
    /// Fills in a lost frame from the decoder's own history.
    pub fn conceal(&mut self, pcm: &mut [i16]) -> Result<()> {
        self.run(None, pcm, false)
    }
    /// Rebuilds the frame before `next` from the copy speech packets carry.
    pub fn recover(&mut self, next: &[u8], pcm: &mut [i16]) -> Result<()> {
        ensure!(!next.is_empty() && next.len() <= MAX_PACKET);
        self.run(Some(next), pcm, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: usize, channels: usize, frame: usize, index: usize) -> Vec<i16> {
        (0..frame * channels)
            .map(|i| {
                let t = (index * frame + i / channels) as f64 / rate as f64;
                let hz = if i % channels == 0 { 440. } else { 660. };
                ((t * hz * std::f64::consts::TAU).sin() * 9000.) as i16
            })
            .collect()
    }

    /// Codec delay is unknown to the caller, so compare at the best alignment.
    fn quality(source: &[i16], out: &[i16], channels: usize, max_delay: usize) -> f64 {
        (0..max_delay)
            .map(|d| {
                let (mut signal, mut noise) = (0., 1.);
                for (a, b) in source[4000..12000].iter().zip(&out[4000 + d * channels..]) {
                    signal += (*a as f64).powi(2);
                    noise += (*a as f64 - *b as f64).powi(2);
                }
                10. * f64::log10(signal / noise)
            })
            .fold(f64::MIN, f64::max)
    }

    #[test]
    fn music_and_speech_survive_and_shrink() -> Result<()> {
        for (rate, channels, frame, kbps, pcm_kbps) in
            [(48_000, 2, 480, 128, 1536), (16_000, 1, 320, 32, 256)]
        {
            let mut enc = Encoder::new(rate, channels, kbps)?;
            let mut dec = Decoder::new(rate, channels)?;
            let (mut source, mut out, mut bytes) = (Vec::new(), Vec::new(), 0);
            let start = std::time::Instant::now();
            for i in 0..100 {
                let pcm = tone(rate as usize, channels, frame, i);
                let mut packet = Vec::new();
                enc.encode(&pcm, &mut packet)?;
                bytes += packet.len();
                let mut back = vec![0; pcm.len()];
                dec.decode(&packet, &mut back)?;
                source.extend(pcm);
                out.extend(back);
            }
            let seconds = 100. * frame as f64 / rate as f64;
            let measured = bytes as f64 * 8e-3 / seconds;
            let snr = quality(&source, &out, channels, 400);
            eprintln!(
                "Opus {channels} canal(is): {measured:.0} kb/s no lugar de {pcm_kbps}, {snr:.1} dB, {:.0} µs por quadro",
                start.elapsed().as_micros() as f64 / 100.
            );
            assert!(measured < pcm_kbps as f64 / 5. && snr > 15.);
        }
        Ok(())
    }

    #[test]
    fn lost_packets_do_not_leave_silence_or_break_the_decoder() -> Result<()> {
        let mut enc = Encoder::new(48_000, 2, 96)?;
        let mut dec = Decoder::new(48_000, 2)?;
        let mut pcm = vec![0; 960];
        for i in 0..60 {
            let mut packet = Vec::new();
            enc.encode(&tone(48_000, 2, 480, i), &mut packet)?;
            if i > 20 && i % 10 == 0 {
                dec.conceal(&mut pcm)?;
                let peak = pcm.iter().map(|v| v.unsigned_abs()).max().unwrap();
                assert!(peak > 2000, "Falha audível: pico {peak}");
            } else {
                dec.decode(&packet, &mut pcm)?;
            }
        }
        assert!(dec.decode(&[], &mut pcm).is_err());
        Ok(())
    }
}
