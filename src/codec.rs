//! Synchronous Media Foundation transforms. Each instance stays on its MTA worker.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::mem::ManuallyDrop;
use windows::{
    Win32::{
        Media::MediaFoundation::*,
        System::{Com::*, Variant::VARIANT},
    },
    core::{GUID, Interface},
};
use yuv::*;
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Format {
    pub w: u32,
    pub h: u32,
    pub fps: u32,
    pub mbps: u32,
}
impl Format {
    pub fn validate(self) -> Result<()> {
        ensure!(
            (64..=2560).contains(&self.w)
                && (64..=2560).contains(&self.h)
                && self.w * self.h <= 2560 * 1440
                && (self.w | self.h) & 1 == 0
                && matches!(self.fps, 30 | 60)
                && (1..=60).contains(&self.mbps),
            "Formato de vídeo inválido"
        );
        Ok(())
    }
}

pub struct Media;
impl Media {
    pub fn start() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
        }
        Ok(Self)
    }
}
impl Drop for Media {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

pub struct Codec {
    mft: IMFTransform,
    fmt: Format,
    encode: bool,
    timestamp: i64,
    stride: u32,
    rows: u32,
    nv12: Vec<u8>,
}
fn media_type(f: Format, subtype: GUID) -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, ((f.w as u64) << 32) | f.h as u64)?;
        t.SetUINT64(&MF_MT_FRAME_RATE, ((f.fps as u64) << 32) | 1)?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1 << 32) | 1)?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        Ok(t)
    }
}
fn sample(size: u32, bytes: Option<&[u8]>) -> Result<IMFSample> {
    ensure!(
        size > 0 && size <= 32 * 1024 * 1024,
        "Buffer de vídeo inválido"
    );
    unsafe {
        let s = MFCreateSample()?;
        let b = MFCreateAlignedMemoryBuffer(size, 31)?;
        if let Some(data) = bytes {
            ensure!(data.len() == size as usize);
            let mut dst = std::ptr::null_mut();
            b.Lock(&mut dst, None, None)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), dst, data.len());
            b.Unlock()?;
            b.SetCurrentLength(size)?;
        }
        s.AddBuffer(&b)?;
        Ok(s)
    }
}

impl Codec {
    pub fn new(f: Format, encode: bool) -> Result<Self> {
        f.validate()?;
        unsafe {
            let class = if encode {
                CLSID_MSH264EncoderMFT
            } else {
                CLSID_MSH264DecoderMFT
            };
            let mft: IMFTransform = CoCreateInstance(&class, None, CLSCTX_INPROC_SERVER)?;
            let mut this = Self {
                mft,
                fmt: f,
                encode,
                timestamp: 0,
                stride: f.w,
                rows: f.h,
                nv12: Vec::new(),
            };
            let t = &this.mft;
            if let Ok(attrs) = t.GetAttributes() {
                let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
            }
            this.set(CODECAPI_AVLowLatencyMode, true.into());
            let compressed = media_type(f, MFVideoFormat_H264)?;
            if encode {
                this.set(CODECAPI_AVEncCommonQualityVsSpeed, 20u32.into());
                this.set(CODECAPI_AVEncCommonLowLatency, true.into());
                this.set(CODECAPI_AVEncMPVGOPSize, f.fps.into());
                this.set(CODECAPI_AVEncMPVDefaultBPictureCount, 0u32.into());
                compressed.SetUINT32(&MF_MT_AVG_BITRATE, f.mbps * 1_000_000)?;
                compressed.SetUINT32(&MF_MT_MPEG2_PROFILE, 77)?;
                t.SetOutputType(0, &compressed, 0)?;
                t.SetInputType(0, &media_type(f, MFVideoFormat_NV12)?, 0)?;
            } else {
                t.SetInputType(0, &compressed, 0)?;
                this.decoder_type()?;
            }
            this.mft
                .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            this.mft
                .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(this)
        }
    }

    fn set(&self, key: GUID, value: VARIANT) {
        if let Ok(api) = self.mft.cast::<ICodecAPI>() {
            unsafe {
                let _ = api.SetValue(&key, &value);
            }
        }
    }

    fn decoder_type(&mut self) -> Result<()> {
        unsafe {
            for i in 0..16 {
                let t = self.mft.GetOutputAvailableType(0, i)?;
                if t.GetGUID(&MF_MT_SUBTYPE)? != MFVideoFormat_NV12 {
                    continue;
                }
                let size = t.GetUINT64(&MF_MT_FRAME_SIZE)?;
                let (w, h) = ((size >> 32) as u32, size as u32);
                let stride = t.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(w);
                ensure!(
                    (self.fmt.w..=self.fmt.w + 31).contains(&w)
                        && (self.fmt.h..=self.fmt.h + 31).contains(&h)
                        && (w..=4096).contains(&stride),
                    "Dimensões incompatíveis com a sessão"
                );
                self.mft.SetOutputType(0, &t, 0)?;
                self.stride = stride;
                self.rows = h;
                return Ok(());
            }
        }
        bail!("O decodificador não oferece NV12")
    }

    fn submit(&mut self, s: IMFSample) -> Result<Vec<Vec<u8>>> {
        let mut result = Vec::new();
        unsafe {
            let delta = 10_000_000 / self.fmt.fps as i64;
            s.SetSampleTime(self.timestamp)?;
            s.SetSampleDuration(delta)?;
            self.timestamp += delta;
            self.mft.ProcessInput(0, &s, 0).context("Entrada H.264")?;
            for _ in 0..16 {
                let info = self.mft.GetOutputStreamInfo(0)?;
                let dest = if info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 == 0 {
                    Some(sample(info.cbSize.max(self.fmt.w * self.fmt.h * 2), None)?)
                } else {
                    None
                };
                let mut out = MFT_OUTPUT_DATA_BUFFER {
                    pSample: ManuallyDrop::new(dest),
                    ..Default::default()
                };
                let status = self
                    .mft
                    .ProcessOutput(0, std::slice::from_mut(&mut out), &mut 0);
                // The bindings leave ownership of both COM output fields with the caller, even on failure.
                let s = ManuallyDrop::take(&mut out.pSample);
                drop(ManuallyDrop::take(&mut out.pEvents));
                match status {
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                    Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE && !self.encode => {
                        self.decoder_type()?;
                        continue;
                    }
                    other => other.context("Saída H.264")?,
                }
                let Some(s) = s else { break };
                let buf = s.ConvertToContiguousBuffer()?;
                let mut p = std::ptr::null_mut();
                let mut len = 0;
                buf.Lock(&mut p, None, Some(&mut len))?;
                if len > 0 {
                    result.push(std::slice::from_raw_parts(p, len as usize).to_vec());
                }
                buf.Unlock()?;
            }
        }
        Ok(result)
    }
    pub fn compress(&mut self, bgra: &[u8], force: bool) -> Result<Vec<Vec<u8>>> {
        let Format { w, h, .. } = self.fmt;
        // One contiguous allocation per encoder. Keep the planes in the
        // layout Media Foundation expects instead of concatenating each frame.
        let len = w * h * 3 / 2;
        self.nv12.resize(len as usize, 0);
        let (y, uv) = self.nv12.split_at_mut((w * h) as usize);
        let mut nv = YuvBiPlanarImageMut {
            y_plane: BufferStoreMut::Borrowed(y),
            uv_plane: BufferStoreMut::Borrowed(uv),
            y_stride: w,
            uv_stride: w,
            width: w,
            height: h,
        };
        bgra_to_yuv_nv12(
            &mut nv,
            bgra,
            w * 4,
            YuvRange::Limited,
            YuvStandardMatrix::Bt709,
            YuvConversionMode::Balanced,
        )?;
        if force {
            self.set(CODECAPI_AVEncVideoForceKeyFrame, 1u32.into());
        }
        self.submit(sample(len, Some(&self.nv12))?)
    }
    pub fn decompress(&mut self, data: &[u8]) -> Result<Option<Vec<u8>>> {
        let Some(frame) = self
            .submit(sample(data.len().try_into()?, Some(data))?)?
            .pop()
        else {
            return Ok(None);
        };
        let Format { w, h, .. } = self.fmt;
        let offset = (self.stride * self.rows) as usize;
        ensure!(offset < frame.len(), "Quadro NV12 incompleto");
        let (y_plane, uv_plane) = frame.split_at(offset);
        let nv = YuvBiPlanarImage {
            width: w,
            height: h,
            y_stride: self.stride,
            uv_stride: self.stride,
            y_plane,
            uv_plane,
        };
        let mut rgba = vec![0; (w * h * 4) as usize];
        yuv_nv12_to_rgba(
            &nv,
            &mut rgba,
            w * 4,
            YuvRange::Limited,
            YuvStandardMatrix::Bt709,
            YuvConversionMode::Balanced,
        )?;
        Ok(Some(rgba))
    }
}
pub fn is_idr(data: &[u8]) -> bool {
    data.windows(4)
        .any(|s| s[0..3] == [0, 0, 1] && s[3] & 31 == 5)
}

#[cfg(test)]
mod tests {
    use super::*;
    // Inventory only. Advertising an MFT does not prove it supports our input
    // geometry, rate, low-latency mode or the required driver.
    #[test]
    fn encoder_inventory() -> Result<()> {
        let _media = Media::start()?;
        for (label, category, flags, major, subtype) in [
            (
                "H.264 hardware",
                MFT_CATEGORY_VIDEO_ENCODER,
                MFT_ENUM_FLAG_HARDWARE,
                MFMediaType_Video,
                MFVideoFormat_H264,
            ),
            (
                "Opus",
                MFT_CATEGORY_AUDIO_ENCODER,
                MFT_ENUM_FLAG_ALL,
                MFMediaType_Audio,
                MFAudioFormat_Opus,
            ),
        ] {
            let out = MFT_REGISTER_TYPE_INFO {
                guidMajorType: major,
                guidSubtype: subtype,
            };
            let mut list = std::ptr::null_mut();
            let mut count = 0;
            unsafe {
                MFTEnumEx(category, flags, None, Some(&out), &mut list, &mut count)?;
                eprintln!("{label}: {count} MFT");
                // The enumerator transfers one COM reference per entry and
                // a CoTaskMem allocation to the caller.
                for i in 0..count {
                    let Some(item) = list.add(i as usize).read() else {
                        continue;
                    };
                    let mut buf = [0; 512];
                    let mut len = 0;
                    if item
                        .GetString(&MFT_FRIENDLY_NAME_Attribute, &mut buf, Some(&mut len))
                        .is_ok()
                    {
                        eprintln!("  {}", String::from_utf16_lossy(&buf[..len as usize]));
                    }
                }
                CoTaskMemFree(Some(list.cast()));
            }
        }
        Ok(())
    }

    #[test]
    fn video_roundtrip() -> Result<()> {
        let _media = Media::start()?;
        let f = Format {
            w: 1920,
            h: 1080,
            fps: 60,
            mbps: 18,
        };
        let mut enc = Codec::new(f, true)?;
        let mut dec = Codec::new(f, false)?;
        let pixels = [35, 65, 210, 255].repeat((f.w * f.h) as usize);
        let start = std::time::Instant::now();
        let mut decoded = 0;
        let mut keys = 0;
        for i in 0..18 {
            if i == 9 {
                // The viewer keeps the decoder across a host bitrate change.
                enc = Codec::new(Format { mbps: 8, ..f }, true)?;
            }
            for data in enc.compress(&pixels, i == 9)? {
                keys += is_idr(&data) as usize;
                if let Some(buf) = dec.decompress(&data)? {
                    assert!(
                        (buf[0] as i32 - 210).abs() < 8 && buf[2] < 45,
                        "{:?}",
                        &buf[..4]
                    );
                    decoded += 1;
                }
            }
        }
        eprintln!(
            "1080p · {decoded} frames · {keys} IDR · {:?}",
            start.elapsed()
        );
        assert!(decoded >= 14 && keys >= 2);
        Ok(())
    }
}
