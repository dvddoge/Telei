//! Windows Media Foundation transforms. Each instance stays on its MTA worker.
use anyhow::{Context, Result, bail, ensure};
use eframe::egui::{Color32, ColorImage};
use serde::{Deserialize, Serialize};
use std::{
    mem::ManuallyDrop,
    sync::Arc,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Media::MediaFoundation::*,
        System::{Com::*, Variant::VARIANT},
    },
    core::{GUID, Interface},
};
use yuv::*;
mod av1;
mod hardware;
mod surface;
pub(crate) use av1::can_decode as can_decode_av1;
use hardware::Hardware;
use surface::{Pace, Readback};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    H264,
    Av1,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::H264 => "H.264",
            Self::Av1 => "AV1",
        }
    }
    fn subtype(self) -> GUID {
        match self {
            Self::H264 => MFVideoFormat_H264,
            Self::Av1 => MFVideoFormat_AV1,
        }
    }
    pub(crate) fn is_key(self, data: &[u8]) -> bool {
        match self {
            Self::H264 => is_idr(data),
            Self::Av1 => av1::is_key(data),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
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

/// Tightly packed BT.709 limited-range NV12 frame (62.5% smaller than RGBA).
/// Consumed directly by the viewer's wgpu fragment shader without CPU YUV→RGB.
pub struct Nv12Frame {
    pub w: u32,
    pub h: u32,
    pub y: Vec<u8>,
    pub uv: Vec<u8>,
}
impl Nv12Frame {
    pub fn size(&self) -> [usize; 2] {
        [self.w as usize, self.h as usize]
    }
}

pub struct Codec {
    mft: IMFTransform,
    kind: Kind,
    hardware: Option<Hardware>,
    d3d_input: Option<crate::capture::D3dManager>,
    dxva: Option<IMFDXGIDeviceManager>,
    readback: Option<Readback>,
    pace: Pace,
    require_key: bool,
    force_key: bool,
    static_rate: bool,
    rate_check: Option<(Instant, usize, u32)>,
    parameter_sets: Vec<u8>,
    fmt: Format,
    encode: bool,
    timestamp: i64,
    stride: u32,
    rows: u32,
    nv12: Vec<u8>,
    output: Option<(u32, IMFSample)>,
    images: Vec<Arc<ColorImage>>,
    nv12_frames: Vec<Arc<Nv12Frame>>,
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
        t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        Ok(t)
    }
}
fn rate_limits(bps: u32) -> (u32, u32) {
    // 0.5 s VBV buffer and 1.25x peak headroom keep motion sharp without inflating latency.
    let buffer = (bps / 16).max(64_000);
    let max = bps.saturating_add(bps / 4).min(60_000_000);
    (buffer, max)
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
fn surface_sample(
    texture: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D,
) -> Result<IMFSample> {
    unsafe {
        let s = MFCreateSample()?;
        let b = MFCreateDXGISurfaceBuffer(
            &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D::IID,
            texture,
            0,
            false,
        )?;
        let len = b.cast::<IMF2DBuffer>()?.GetContiguousLength()?;
        b.SetCurrentLength(len)?;
        s.AddBuffer(&b)?;
        Ok(s)
    }
}

impl Codec {
    pub fn new(f: Format, encode: bool) -> Result<Self> {
        Self::software(f, encode, f.mbps.saturating_mul(1_000_000))
    }

    pub(crate) fn software(f: Format, encode: bool, bps: u32) -> Result<Self> {
        f.validate()?;
        unsafe {
            let class = if encode {
                CLSID_MSH264EncoderMFT
            } else {
                CLSID_MSH264DecoderMFT
            };
            let mft: IMFTransform = CoCreateInstance(&class, None, CLSCTX_INPROC_SERVER)?;
            Self::configure_at(f, Kind::H264, encode, mft, None, bps)
        }
    }

    fn configure(
        f: Format,
        kind: Kind,
        encode: bool,
        mft: IMFTransform,
        hardware: Option<Hardware>,
    ) -> Result<Self> {
        Self::configure_at(f, kind, encode, mft, hardware, f.mbps * 1_000_000)
    }

    fn configure_at(
        f: Format,
        kind: Kind,
        encode: bool,
        mft: IMFTransform,
        hardware: Option<Hardware>,
        bps: u32,
    ) -> Result<Self> {
        unsafe {
            let mut this = Self {
                mft,
                kind,
                hardware,
                d3d_input: None,
                dxva: None,
                readback: None,
                pace: Pace::default(),
                require_key: false,
                force_key: false,
                static_rate: false,
                rate_check: None,
                parameter_sets: Vec::new(),
                fmt: f,
                encode,
                timestamp: 0,
                stride: f.w,
                rows: f.h,
                nv12: Vec::new(),
                output: None,
                images: Vec::new(),
                nv12_frames: Vec::new(),
            };
            let t = &this.mft;
            if let Ok(attrs) = t.GetAttributes() {
                let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
            }
            this.set(CODECAPI_AVLowLatencyMode, true.into());
            let compressed = media_type(f, kind.subtype())?;
            if encode {
                this.set(
                    CODECAPI_AVEncCommonQualityVsSpeed,
                    if this.hardware.is_some() {
                        50u32
                    } else {
                        20u32
                    }
                    .into(),
                );
                if this.hardware.is_some() {
                    let (buffer, max) = rate_limits(bps);
                    this.set(
                        CODECAPI_AVEncCommonRateControlMode,
                        (eAVEncCommonRateControlMode_LowDelayVBR.0 as u32).into(),
                    );
                    this.set(CODECAPI_AVEncCommonBufferSize, buffer.into());
                    this.set(CODECAPI_AVEncCommonMaxBitRate, max.into());
                    this.set(CODECAPI_AVEncCommonMeanBitRate, bps.into());
                }
                this.set(CODECAPI_AVEncCommonLowLatency, true.into());
                // Long GOP; viewers and loss recovery request IDRs on demand.
                this.set(CODECAPI_AVEncMPVGOPSize, (f.fps * 30).into());
                this.set(CODECAPI_AVEncMPVDefaultBPictureCount, 0u32.into());
                compressed.SetUINT32(&MF_MT_AVG_BITRATE, bps)?;
                match kind {
                    Kind::H264 => {
                        compressed.SetUINT32(&MF_MT_MPEG2_PROFILE, 100)?;
                        if t.SetOutputType(0, &compressed, 0).is_err() {
                            compressed.SetUINT32(&MF_MT_MPEG2_PROFILE, 77)?;
                            t.SetOutputType(0, &compressed, 0)?;
                        }
                    }
                    Kind::Av1 => {
                        compressed.SetUINT32(
                            &MF_MT_VIDEO_PROFILE,
                            eAVEncAV1VProfile_Main_420_8.0 as u32,
                        )?;
                        t.SetOutputType(0, &compressed, 0)?;
                    }
                }
                t.SetInputType(0, &media_type(f, MFVideoFormat_NV12)?, 0)?;
            } else {
                this.set(CODECAPI_AVDecNumWorkerThreads, 2u32.into());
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
        let _ = self.try_set(key, value);
    }

    fn try_set(&self, key: GUID, value: VARIANT) -> Result<()> {
        let api = self.mft.cast::<ICodecAPI>()?;
        unsafe { api.SetValue(&key, &value)? };
        Ok(())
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

    fn submit(
        &mut self,
        s: IMFSample,
        present: bool,
        mut emit: impl FnMut(&mut Self, &[u8]) -> Result<()>,
    ) -> Result<()> {
        unsafe {
            let delta = 10_000_000 / self.fmt.fps as i64;
            s.SetSampleTime(self.timestamp)?;
            s.SetSampleDuration(delta)?;
            self.timestamp += delta;
            if let Some(hw) = self.hardware.as_mut() {
                hw.wait(true)?;
            }
            self.mft
                .ProcessInput(0, &s, 0)
                .context("Entrada de vídeo")?;
            if let Some(hw) = self.hardware.as_mut() {
                hw.wait(false)?;
            }
            for _ in 0..16 {
                let info = self.mft.GetOutputStreamInfo(0)?;
                let dest = if info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 == 0 {
                    // Synchronous MFT output belongs to the caller. Reuse its aligned
                    // buffer once the previous output has been consumed and unlocked.
                    let size = info.cbSize.max(self.fmt.w * self.fmt.h * 2);
                    if self.output.as_ref().is_none_or(|(old, _)| *old != size) {
                        self.output = Some((size, sample(size, None)?));
                    }
                    let scratch = &self.output.as_ref().unwrap().1;
                    scratch.GetBufferByIndex(0)?.SetCurrentLength(0)?;
                    scratch.DeleteAllItems()?;
                    Some(scratch.clone())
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
                        self.output = None;
                        self.decoder_type()?;
                        continue;
                    }
                    other => other.context("Saída de vídeo")?,
                }
                let Some(s) = s else { break };
                if !present {
                    continue;
                }
                if self.dxva.is_some() && self.read_surface(&s, &mut emit)? {
                    continue;
                }
                let buf = s.ConvertToContiguousBuffer()?;
                // Lock the D3D surface read-only. A general Lock can copy back
                // unchanged pixels on Unlock and serialise all six decoders.
                if self.dxva.is_some()
                    && let Ok(surface) = buf.cast::<IMF2DBuffer2>()
                {
                    let mut ptr = std::ptr::null_mut();
                    let mut base = std::ptr::null_mut();
                    let mut pitch = 0i32;
                    let mut size = 0;
                    if surface
                        .Lock2DSize(
                            MF2DBuffer_LockFlags_Read,
                            &mut ptr,
                            &mut pitch,
                            &mut base,
                            &mut size,
                        )
                        .is_ok()
                    {
                        let bytes = size as usize;
                        let valid = ptr == base
                            && !base.is_null()
                            && pitch >= self.fmt.w as i32
                            && pitch <= 16384
                            && bytes >= pitch as usize * self.rows as usize * 3 / 2;
                        if valid {
                            let stride = self.stride;
                            self.stride = pitch as u32;
                            let result = emit(self, std::slice::from_raw_parts(base, bytes));
                            self.stride = stride;
                            surface.Unlock2D()?;
                            result?;
                            continue;
                        }
                        surface.Unlock2D()?;
                    }
                }
                let mut p = std::ptr::null_mut();
                let mut len = 0;
                buf.Lock(&mut p, None, Some(&mut len))?;
                // Only borrow the MF memory until Unlock. Never copy a full NV12
                // frame into an intermediate vector just to read it back.
                let result = if len > 0 {
                    emit(self, std::slice::from_raw_parts(p, len as usize))
                } else {
                    Ok(())
                };
                buf.Unlock()?;
                result?;
                if self.hardware.is_some() {
                    break;
                }
            }
        }
        Ok(())
    }
    pub(crate) fn set_rate(&mut self, mbps: u32) -> Result<()> {
        let format = Format { mbps, ..self.fmt };
        format.validate()?;
        if self.using_gpu() && !self.static_rate {
            let bps = mbps.saturating_mul(1_000_000);
            let (buffer, max) = rate_limits(bps);
            if self.try_set(CODECAPI_AVEncCommonMeanBitRate, bps.into()).is_ok() {
                self.set(CODECAPI_AVEncCommonMaxBitRate, max.into());
                self.set(CODECAPI_AVEncCommonBufferSize, buffer.into());
                let lowered = mbps < self.fmt.mbps;
                self.fmt = format;
                self.force_key = true;
                self.rate_check = lowered.then_some((Instant::now(), 0, mbps));
                return Ok(());
            }
            self.static_rate = true;
        }
        // Fallback for software MFTs or drivers that ignore live MeanBitRate updates.
        self.recreate_encoder(format)
    }

    fn recreate_encoder(&mut self, format: Format) -> Result<()> {
        let static_rate = self.static_rate;
        let d3d = self.d3d_input.clone();
        *self = if let Some(manager) = d3d {
            Self::encoder_d3d11(format, self.kind, &manager)
                .or_else(|_| Self::encoder_of(format, self.kind))?
        } else if self.using_gpu() {
            Self::encoder_of(format, self.kind)?
        } else {
            Self::new(format, true)?
        };
        self.static_rate = static_rate;
        Ok(())
    }

    fn finish_encoded(&mut self, first: bool, output: &mut Result<Vec<Vec<u8>>>) -> bool {
        if output.as_mut().map_or(true, |batch| {
            let mut key = false;
            for data in batch.iter_mut().filter(|data| self.kind.is_key(data)) {
                key = true;
                let ready = match self.kind {
                    Kind::H264 => prepare_keyframe(data, &mut self.parameter_sets),
                    Kind::Av1 => av1::prepare_key(data, &mut self.parameter_sets),
                };
                if !ready {
                    return true;
                }
            }
            batch.is_empty() || (first && !key)
        }) {
            return false;
        }
        if let (Ok(batch), Some((since, bytes, target))) = (output, self.rate_check.as_mut()) {
            *bytes += batch.iter().map(Vec::len).sum::<usize>();
            let elapsed = since.elapsed();
            if elapsed >= Duration::from_millis(1500) {
                let actual = *bytes as f64 * 8e-6 / elapsed.as_secs_f64();
                let ignored = actual > f64::from(*target) * 1.65;
                self.rate_check = None;
                if ignored {
                    self.static_rate = true;
                    let _ = self.recreate_encoder(self.fmt);
                }
            }
        }
        true
    }

    /// Zero-copy hardware encode directly from a D3D11 NV12 texture in VRAM.
    pub(crate) fn compress_surface(
        &mut self,
        texture: &crate::capture::GpuTexture,
        force: bool,
    ) -> Result<Vec<Vec<u8>>> {
        ensure!(self.d3d_input.is_some(), "Codificador sem entrada D3D11");
        let force = force || std::mem::take(&mut self.force_key);
        let first = self.timestamp == 0;
        if force {
            self.set(CODECAPI_AVEncVideoForceKeyFrame, 1u32.into());
        }
        let input = surface_sample(texture.texture())?;
        let mut encoded = Vec::new();
        let mut output = self
            .submit(input, true, |this, bytes| {
                encoded.push(match this.kind {
                    Kind::H264 => without_padding(bytes).to_vec(),
                    Kind::Av1 => av1::without_padding(bytes),
                });
                Ok(())
            })
            .map(|_| encoded);
        ensure!(
            self.finish_encoded(first, &mut output),
            "Codificador D3D11 sem saída válida"
        );
        output
    }

    pub fn compress(&mut self, bgra: &[u8], force: bool) -> Result<Vec<Vec<u8>>> {
        let force = force || std::mem::take(&mut self.force_key);
        let first = self.timestamp == 0;
        let mut output = self.encode_frame(bgra, force);
        if self.hardware.is_none() {
            return output;
        }
        if !self.finish_encoded(first, &mut output) {
            #[cfg(test)]
            eprintln!(
                "GPU indisponível, alternando para CPU: {:?}",
                output.as_ref().err()
            );
            // There is no software AV1 here. The caller goes back to H.264.
            ensure!(self.kind == Kind::H264, "Codificador AV1 indisponível");
            *self = Self::new(self.fmt, true)?;
            return self.encode_frame(bgra, true);
        }
        output
    }
    fn encode_frame(&mut self, bgra: &[u8], force: bool) -> Result<Vec<Vec<u8>>> {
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
        let input = sample(len, Some(&self.nv12))?;
        let mut encoded = Vec::new();
        self.submit(input, true, |this, bytes| {
            encoded.push(match this.kind {
                Kind::H264 => without_padding(bytes).to_vec(),
                Kind::Av1 => av1::without_padding(bytes),
            });
            Ok(())
        })?;
        Ok(encoded)
    }
    pub fn decompress(&mut self, data: &[u8]) -> Result<Option<Vec<u8>>> {
        Ok(self
            .decode(data, true)?
            .map(|image| image.as_raw().to_vec()))
    }
    pub(crate) fn decode(&mut self, data: &[u8], present: bool) -> Result<Option<Arc<ColorImage>>> {
        if self.require_key && !self.kind.is_key(data) {
            return Ok(None);
        }
        self.require_key = false;
        if self.pace.behind && self.kind.is_key(data) {
            self.leave_gpu();
        }
        let started = Instant::now();
        let mut image = None;
        let result = self.submit(
            sample(data.len().try_into()?, Some(data))?,
            present,
            |decoder, bytes| {
                image = Some(decoder.convert(bytes)?);
                Ok(())
            },
        );
        if result.is_err() && self.dxva.is_some() {
            #[cfg(test)]
            eprintln!("DXVA fallback: {result:?}");
            *self = Self::software_decoder(self.fmt, self.kind)?;
            self.require_key = true;
            return self.decode(data, present);
        }
        result?;
        if self.dxva.is_some() && image.is_some() {
            let period = Duration::from_secs(1) / self.fmt.fps;
            self.pace.record(started.elapsed(), period);
        }
        Ok(image)
    }
    /// Decodes directly into pooled Y + UV planes, skipping CPU YUV→RGBA conversion.
    pub(crate) fn decode_nv12(&mut self, data: &[u8], present: bool) -> Result<Option<Arc<Nv12Frame>>> {
        if self.require_key && !self.kind.is_key(data) {
            return Ok(None);
        }
        self.require_key = false;
        if self.pace.behind && self.kind.is_key(data) {
            self.leave_gpu();
        }
        let started = Instant::now();
        let mut out = None;
        let result = self.submit(
            sample(data.len().try_into()?, Some(data))?,
            present,
            |decoder, bytes| {
                out = Some(decoder.extract_nv12(bytes)?);
                Ok(())
            },
        );
        if result.is_err() && self.dxva.is_some() {
            #[cfg(test)]
            eprintln!("DXVA fallback: {result:?}");
            *self = Self::software_decoder(self.fmt, self.kind)?;
            self.require_key = true;
            return self.decode_nv12(data, present);
        }
        result?;
        if self.dxva.is_some() && out.is_some() {
            let period = Duration::from_secs(1) / self.fmt.fps;
            self.pace.record(started.elapsed(), period);
        }
        Ok(out)
    }

    fn extract_nv12(&mut self, frame: &[u8]) -> Result<Arc<Nv12Frame>> {
        let Format { w, h, .. } = self.fmt;
        let stride = self.stride as usize;
        let w_us = w as usize;
        let h_us = h as usize;
        let uv_h = h_us / 2;
        let offset = stride * self.rows as usize;
        ensure!(
            stride >= w_us && offset + stride * uv_h <= frame.len(),
            "Quadro NV12 incompleto"
        );
        let (y_src, uv_src) = frame.split_at(offset);
        let slot = self
            .nv12_frames
            .iter_mut()
            .position(|img| Arc::get_mut(img).is_some());
        let mut buf = match slot {
            Some(i) => self.nv12_frames.swap_remove(i),
            None => Arc::new(Nv12Frame {
                w,
                h,
                y: vec![0; w_us * h_us],
                uv: vec![0; w_us * uv_h],
            }),
        };
        let dst = Arc::get_mut(&mut buf).unwrap();
        dst.w = w;
        dst.h = h;
        dst.y.resize(w_us * h_us, 0);
        dst.uv.resize(w_us * uv_h, 0);
        if stride == w_us {
            dst.y.copy_from_slice(&y_src[..w_us * h_us]);
            dst.uv.copy_from_slice(&uv_src[..w_us * uv_h]);
        } else {
            for (src_row, dst_row) in y_src
                .chunks_exact(stride)
                .take(h_us)
                .zip(dst.y.chunks_exact_mut(w_us))
            {
                dst_row.copy_from_slice(&src_row[..w_us]);
            }
            for (src_row, dst_row) in uv_src
                .chunks_exact(stride)
                .take(uv_h)
                .zip(dst.uv.chunks_exact_mut(w_us))
            {
                dst_row.copy_from_slice(&src_row[..w_us]);
            }
        }
        if self.nv12_frames.len() < 3 {
            self.nv12_frames.push(buf.clone());
        }
        Ok(buf)
    }

    fn convert(&mut self, frame: &[u8]) -> Result<Arc<ColorImage>> {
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
        // Decode into the texture upload itself. The renderer may still own
        // older frames. Never mutate an image until our Arc is unique.
        let slot = self
            .images
            .iter_mut()
            .position(|img| Arc::get_mut(img).is_some());
        let mut rgba = match slot {
            Some(i) => self.images.swap_remove(i),
            None => Arc::new(ColorImage::filled([w as usize, h as usize], Color32::BLACK)),
        };
        yuv_nv12_to_rgba(
            &nv,
            Arc::get_mut(&mut rgba).unwrap().as_raw_mut(),
            w * 4,
            YuvRange::Limited,
            YuvStandardMatrix::Bt709,
            YuvConversionMode::Balanced,
        )?;
        if self.images.len() < 3 {
            self.images.push(rgba.clone());
        }
        Ok(rgba)
    }
}
// Some Windows drivers pad each access unit to the configured constant rate.
// Remove only a final Annex B filler_data NAL (0x0c FF* 80). All picture,
// parameter-set, and metadata bytes remain as encoded.
fn without_padding(bytes: &[u8]) -> &[u8] {
    // Drivers differ on whether they include the optional trailing stop byte.
    let body = bytes.strip_suffix(&[0x80]).unwrap_or(bytes);
    if body.len() == bytes.len() && !body.ends_with(&[255]) {
        return bytes;
    }
    let Some(pos) = body.iter().rposition(|&b| b != 0xff) else {
        return bytes;
    };
    let Some(prefix) = body[..=pos].strip_suffix(&[0, 0, 1, 12]) else {
        return bytes;
    };
    let clean = prefix.strip_suffix(&[0]).unwrap_or(prefix);
    if clean.is_empty() { bytes } else { clean }
}
// Some hardware encoders only send SPS/PPS at startup. New viewers start
// at the next IDR and need those headers from this same encoder instance.
fn prepare_keyframe(data: &mut Vec<u8>, headers: &mut Vec<u8>) -> bool {
    let mut starts = data
        .windows(4)
        .enumerate()
        .filter(|(_, s)| s[..3] == [0, 0, 1])
        .map(|(i, s)| (i, s[3] & 31))
        .peekable();
    let mut sets = [None, None];
    while let Some((start, kind)) = starts.next() {
        if kind == 5 {
            break;
        }
        if matches!(kind, 7 | 8) {
            let end = starts.peek().map_or(data.len(), |&(i, _)| i);
            sets[(kind - 7) as usize] = Some(&data[start + 3..end]);
        }
    }
    match sets {
        [Some(sps), Some(pps)] => {
            headers.clear();
            for set in [sps, pps] {
                headers.extend_from_slice(&[0, 0, 0, 1]);
                headers.extend_from_slice(set);
            }
        }
        [None, None] if !headers.is_empty() => {
            data.splice(..0, headers.iter().copied());
        }
        _ => return false,
    }
    true
}

pub fn is_idr(data: &[u8]) -> bool {
    has_nal(data, 5)
}
fn has_nal(data: &[u8], kind: u8) -> bool {
    data.windows(4)
        .any(|s| s[0..3] == [0, 0, 1] && s[3] & 31 == kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn joining_viewer_gets_headers_from_this_encoder() {
        let mut headers = Vec::new();
        let mut key = vec![0, 0, 1, 0x65, 42];
        assert!(!prepare_keyframe(&mut key, &mut headers));
        let mut first = vec![0, 0, 0, 1, 0x67, 10, 0, 0, 1, 0x68, 20, 0, 0, 1, 0x65, 41];
        assert!(prepare_keyframe(&mut first, &mut headers));
        assert!(prepare_keyframe(&mut key, &mut headers));
        assert_eq!(
            key,
            vec![
                0, 0, 0, 1, 0x67, 10, 0, 0, 0, 1, 0x68, 20, 0, 0, 1, 0x65, 42
            ]
        );
    }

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
    fn trim_only_filler_data() {
        let frame = [0, 0, 1, 0x65, 42, 128];
        for extra in [
            &[0, 0, 1, 12, 255, 255, 128][..],
            &[0, 0, 0, 1, 12, 128],
            &[0, 0, 1, 12, 255, 255],
        ] {
            assert_eq!(without_padding(&[&frame[..], extra].concat()), frame);
        }
        for extra in [
            &[0, 0, 1, 6, 255, 128][..],
            &[0, 0, 1, 12, 0, 128],
            &[0, 0, 1, 12, 255, 1],
        ] {
            let whole = [&frame[..], extra].concat();
            assert_eq!(without_padding(&whole), whole);
        }
    }

    #[test]
    fn live_encoder_decodes_after_join_and_rate_change() -> Result<()> {
        let _media = Media::start()?;
        let f = Format {
            w: 1280,
            h: 720,
            fps: 60,
            mbps: 12,
        };
        let mut enc = Codec::encoder(f)?;
        let mut dec = Codec::decoder(f)?;
        let pixels = [35, 65, 210, 255].repeat((f.w * f.h) as usize);
        let mut decoded = 0;
        let mut keyframes = 0;
        let mut early = None;
        for i in 0..48 {
            if i == 27 {
                enc.set_rate(4)?;
            }
            for data in enc.compress(&pixels, i == 10)? {
                if i < 10 {
                    continue;
                }
                if is_idr(&data) {
                    keyframes += 1;
                    assert!(
                        has_nal(&data, 7) && has_nal(&data, 8),
                        "Keyframe sem parâmetros"
                    );
                }
                if keyframes == 0 {
                    continue;
                }
                if let Some(image) = dec.decode(&data, true)? {
                    let color = image[(f.w as usize / 2, f.h as usize / 2)];
                    assert!(
                        (color.r() as i32 - 210).abs() < 9 && color.b() < 45,
                        "{color:?}"
                    );
                    decoded += 1;
                    if early.is_none() {
                        early = Some(image);
                    }
                }
            }
        }
        assert!(
            keyframes >= 2 && decoded >= 31,
            "{keyframes} IDR, {decoded} imagens"
        );
        Ok(())
    }

    /// Same picture, rate and code path. Prints the comparison and checks that
    /// AV1 is decodable from any keyframe.
    #[test]
    fn av1_and_h264_side_by_side() -> Result<()> {
        let _media = Media::start()?;
        let (w, h) = (1280usize, 720usize);
        let scene: Vec<u8> = (0..h)
            .flat_map(|y| (0..w * 2).map(move |x| (x % w, y)))
            .flat_map(|(x, y)| {
                let light = if (x / 53 + y / 29) % 2 == 0 { 40 } else { 0 };
                let p = light + (x * 7 + y * 3 + x * y / 53) % 13;
                [
                    (35 + p + (x / 7 + y / 5) % 120) as u8,
                    (48 + p + (x / 12 + y / 3) % 140) as u8,
                    (27 + p + (x / 6 + y / 3) % 165) as u8,
                    255,
                ]
            })
            .collect();
        for (mbps, shear) in [(2, false), (2, true), (4, true)] {
            for kind in [Kind::H264, Kind::Av1] {
                let f = Format {
                    w: w as u32,
                    h: h as u32,
                    fps: 30,
                    mbps,
                };
                let (Ok(mut enc), Ok(mut dec)) =
                    (Codec::encoder_of(f, kind), Codec::decoder_of(f, kind))
                else {
                    eprintln!("{} indisponível nesta máquina", kind.name());
                    continue;
                };
                let (mut bytes, mut shown, mut keys) = (0, 0, 0);
                let (mut error, mut count) = (0u64, 0u64);
                let (mut encode, mut decode) = (Duration::ZERO, Duration::ZERO);
                for i in 0..90usize {
                    // Rows at different speeds defeat plain motion vectors,
                    // like a turning game camera.
                    let pixels: Vec<u8> = scene
                        .chunks_exact(w * 8)
                        .enumerate()
                        .flat_map(|(y, row)| {
                            let speed = if shear { 3 + y * 24 / h } else { 6 };
                            let left = i * speed % w * 4;
                            &row[left..left + w * 4]
                        })
                        .copied()
                        .collect();
                    let start = Instant::now();
                    let batch = enc.compress(&pixels, i == 0 || i == 45)?;
                    encode += start.elapsed();
                    for data in batch {
                        bytes += data.len();
                        if kind.is_key(&data) {
                            keys += 1;
                            // A viewer that joins here has no earlier state.
                            if i == 45 {
                                dec = Codec::decoder_of(f, kind)?;
                            }
                        }
                        let start = Instant::now();
                        let image = dec.decode(&data, true)?;
                        decode += start.elapsed();
                        let Some(image) = image else { continue };
                        shown += 1;
                        for (a, b) in image
                            .pixels
                            .iter()
                            .zip(pixels.as_chunks::<4>().0)
                            .step_by(97)
                        {
                            for (a, b) in [(a.b(), b[0]), (a.g(), b[1]), (a.r(), b[2])] {
                                error += (a as i64 - b as i64).pow(2) as u64;
                                count += 1;
                            }
                        }
                    }
                }
                let psnr = 10. * (65025. * count as f64 / error.max(1) as f64).log10();
                eprintln!(
                    "{} alvo {mbps}, camadas {shear} | {:.2} Mb/s | {psnr:.2} dB | {shown} imagens, {keys} chaves | codificar {:.1} ms, decodificar {:.1} ms",
                    kind.name(),
                    bytes as f64 * 8e-6 / 3.,
                    encode.as_secs_f64() * 1e3 / 90.,
                    decode.as_secs_f64() * 1e3 / 90.
                );
                assert!(keys >= 2 && shown >= 88, "{keys} chaves, {shown} imagens");
                assert!(psnr > 20., "Imagem corrompida");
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
