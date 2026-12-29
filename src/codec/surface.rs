//! Reads decoded D3D11 surfaces back to RAM. Some drivers intermittently take
//! tens of milliseconds to lock a decoder surface through Media Foundation.
//! An explicit copy to a staging texture is cheaper, and a decoder that still
//! falls behind the stream hands over to software at the next keyframe.
use super::*;
use windows::Win32::Graphics::{Direct3D11::*, Dxgi::Common::DXGI_FORMAT_NV12};

pub(super) struct Readback {
    staging: ID3D11Texture2D,
    ctx: ID3D11DeviceContext,
    size: (u32, u32),
    #[cfg(test)]
    delay: Duration,
}

/// Judges the average over a window, so a single hiccup never counts.
#[derive(Default)]
pub(super) struct Pace {
    total: Duration,
    frames: u32,
    pub(super) behind: bool,
}
impl Pace {
    const WINDOW: u32 = 30;
    pub(super) fn record(&mut self, took: Duration, period: Duration) {
        self.total += took;
        self.frames += 1;
        if self.frames == Self::WINDOW {
            self.behind = self.total > period * Self::WINDOW;
            self.total = Duration::ZERO;
            self.frames = 0;
        }
    }
}

impl Codec {
    /// Returns false when the sample has no usable D3D11 texture. The caller
    /// then locks the Media Foundation buffer instead.
    pub(super) fn read_surface(
        &mut self,
        sample: &IMFSample,
        emit: &mut impl FnMut(&mut Self, &[u8]) -> Result<()>,
    ) -> Result<bool> {
        let Ok((texture, index)) = decoded_texture(sample) else {
            return Ok(false);
        };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        let size = (desc.Width, desc.Height);
        if desc.Format != DXGI_FORMAT_NV12 || size.0 < self.fmt.w || size.1 < self.fmt.h {
            return Ok(false);
        }
        let read = match self.readback.take() {
            Some(read) if read.size == size => read,
            _ => match Readback::new(&texture, desc) {
                Ok(read) => read,
                Err(_) => return Ok(false),
            },
        };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        let result = unsafe {
            read.ctx
                .CopySubresourceRegion(&read.staging, 0, 0, 0, 0, &texture, index, None);
            // Submit now. Otherwise the copy may only start once Map blocks.
            read.ctx.Flush();
            if read
                .ctx
                .Map(&read.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .is_err()
            {
                return Ok(false);
            }
            #[cfg(test)]
            std::thread::sleep(read.delay);
            let layout = (self.stride, self.rows);
            (self.stride, self.rows) = (mapped.RowPitch, size.1);
            let len = mapped.RowPitch as usize * size.1 as usize * 3 / 2;
            // Exclusively mapped until the matching Unmap below.
            let result = emit(self, std::slice::from_raw_parts(mapped.pData.cast(), len));
            (self.stride, self.rows) = layout;
            read.ctx.Unmap(&read.staging, 0);
            result
        };
        self.readback = Some(read);
        result.map(|_| true)
    }

    /// Only call right before a keyframe, which needs no earlier reference.
    pub(super) fn leave_gpu(&mut self) {
        self.pace = Pace::default();
        if let Ok(software) = Self::software_decoder(self.fmt, self.kind) {
            #[cfg(test)]
            eprintln!("DXVA abaixo do ritmo do vídeo, alternando para CPU");
            *self = software;
        }
    }
}

fn decoded_texture(sample: &IMFSample) -> Result<(ID3D11Texture2D, u32)> {
    unsafe {
        let buffer: IMFDXGIBuffer = sample.GetBufferByIndex(0)?.cast()?;
        let mut raw = std::ptr::null_mut();
        buffer.GetResource(&ID3D11Texture2D::IID, &mut raw)?;
        ensure!(!raw.is_null(), "Quadro sem textura");
        // GetResource hands over one reference of the requested interface.
        Ok((
            ID3D11Texture2D::from_raw(raw),
            buffer.GetSubresourceIndex()?,
        ))
    }
}

impl Readback {
    fn new(texture: &ID3D11Texture2D, desc: D3D11_TEXTURE2D_DESC) -> Result<Self> {
        unsafe {
            let device = texture.GetDevice()?;
            let mut staging = None;
            device.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    MipLevels: 1,
                    ArraySize: 1,
                    Usage: D3D11_USAGE_STAGING,
                    BindFlags: 0,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    MiscFlags: 0,
                    ..desc
                },
                None,
                Some(&mut staging),
            )?;
            Ok(Self {
                staging: staging.context("Sem textura de leitura")?,
                ctx: device.GetImmediateContext()?,
                size: (desc.Width, desc.Height),
                #[cfg(test)]
                delay: Duration::ZERO,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pace_ignores_hiccups_and_flags_sustained_delay() {
        let period = Duration::from_micros(16_667);
        let mut pace = Pace::default();
        for i in 0..Pace::WINDOW {
            pace.record(Duration::from_millis(if i == 3 { 200 } else { 5 }), period);
        }
        assert!(!pace.behind);
        for _ in 0..Pace::WINDOW {
            pace.record(Duration::from_millis(20), period);
        }
        assert!(pace.behind);
        for _ in 0..Pace::WINDOW {
            pace.record(Duration::from_millis(5), period);
        }
        assert!(!pace.behind);
    }

    #[test]
    fn slow_gpu_hands_over_at_a_keyframe_without_losing_frames() -> Result<()> {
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
        let (mut sent, mut shown, mut switched) = (0, 0, None);
        for i in 0..60 {
            for data in enc.compress(&pixels, i == 0 || i == 45)? {
                sent += 1;
                let image = dec.decode(&data, true)?;
                if i == 0 && dec.readback.is_none() {
                    eprintln!("Sem DXVA nesta máquina");
                    return Ok(());
                }
                if let Some(read) = dec.readback.as_mut() {
                    read.delay = Duration::from_millis(25);
                }
                if dec.dxva.is_none() && switched.is_none() {
                    assert!(is_idr(&data));
                    switched = Some(i);
                }
                if let Some(image) = image {
                    let color = image[(640, 360)];
                    assert!((color.r() as i32 - 210).abs() < 9 && color.b() < 45);
                    shown += 1;
                }
            }
        }
        assert_eq!(switched, Some(45));
        assert_eq!(shown, sent);
        Ok(())
    }
}
