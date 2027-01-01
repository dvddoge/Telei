//! Scales captured textures with the D3D11 video processor, keeping BGRA or
//! emitting NV12 directly in VRAM for zero-copy hardware encoding.
use super::*;
use std::mem::ManuallyDrop;
use windows::Win32::Media::MediaFoundation::{IMFDXGIDeviceManager, MFCreateDXGIDeviceManager};

/// Owned D3D11 texture shared between capture and encode on a multithread-protected device.
pub(crate) struct GpuTexture(ID3D11Texture2D);
unsafe impl Send for GpuTexture {}
unsafe impl Sync for GpuTexture {}
impl GpuTexture {
    pub(crate) fn texture(&self) -> &ID3D11Texture2D {
        &self.0
    }
}

/// Free-threaded Media Foundation DXGI device manager bound to the capture D3D11 device.
#[derive(Clone)]
pub(crate) struct D3dManager(IMFDXGIDeviceManager);
unsafe impl Send for D3dManager {}
unsafe impl Sync for D3dManager {}
impl D3dManager {
    pub(crate) fn new(device: &ID3D11Device) -> Result<Self> {
        unsafe {
            let mut token = 0;
            let mut manager = None;
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.context("Sem gerenciador DXGI")?;
            manager.ResetDevice(device, token)?;
            Ok(Self(manager))
        }
    }
    pub(crate) fn raw(&self) -> &IMFDXGIDeviceManager {
        &self.0
    }
}

pub(super) struct Nv12Converter {
    device: ID3D11Device,
    video: ID3D11VideoDevice,
    ctx: ID3D11DeviceContext,
    blitter: ID3D11VideoContext1,
    formats: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    slots: Vec<(Arc<GpuTexture>, ID3D11VideoProcessorOutputView)>,
    from: (u32, u32),
    to: (u32, u32),
}

impl Nv12Converter {
    const INITIAL_SLOTS: usize = 4;
    const MAX_SLOTS: usize = 6;

    pub(super) fn fits(&self, from: (u32, u32), to: (u32, u32)) -> bool {
        (self.from, self.to) == (from, to)
    }

    pub(super) fn new(
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        from: (u32, u32),
        to: (u32, u32),
    ) -> Result<Self> {
        let rate = DXGI_RATIONAL {
            Numerator: 60,
            Denominator: 1,
        };
        unsafe {
            let video: ID3D11VideoDevice = device.cast()?;
            let blitter: ID3D11VideoContext1 = ctx.cast()?;
            let formats =
                video.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                    InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                    InputFrameRate: rate,
                    InputWidth: from.0,
                    InputHeight: from.1,
                    OutputFrameRate: rate,
                    OutputWidth: to.0,
                    OutputHeight: to.1,
                    Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
                })?;
            let in_ok = formats.CheckVideoProcessorFormat(DXGI_FORMAT_B8G8R8A8_UNORM)? as i32
                & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT.0
                != 0;
            let out_ok = formats.CheckVideoProcessorFormat(DXGI_FORMAT_NV12)? as i32
                & D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT.0
                != 0;
            ensure!(in_ok && out_ok, "Conversão BGRA→NV12 indisponível na GPU");
            let processor = video.CreateVideoProcessor(&formats, 0)?;
            blitter.VideoProcessorSetStreamColorSpace1(
                &processor,
                0,
                DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
            );
            blitter.VideoProcessorSetOutputColorSpace1(
                &processor,
                DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709,
            );
            blitter.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
            let (x, y, w, h) = fit(from.0, from.1, to.0, to.1);
            let area = RECT {
                left: x as i32,
                top: y as i32,
                right: (x + w) as i32,
                bottom: (y + h) as i32,
            };
            blitter.VideoProcessorSetStreamDestRect(&processor, 0, true, Some(&area));
            let mut black = D3D11_VIDEO_COLOR::default();
            black.Anonymous.RGBA.A = 1.;
            blitter.VideoProcessorSetOutputBackgroundColor(&processor, false, &black);
            let mut this = Self {
                device: device.clone(),
                video,
                ctx: ctx.clone(),
                blitter,
                formats,
                processor,
                slots: Vec::with_capacity(Self::INITIAL_SLOTS),
                from,
                to,
            };
            for _ in 0..Self::INITIAL_SLOTS {
                this.slots.push(this.allocate_slot()?);
            }
            Ok(this)
        }
    }

    fn allocate_slot(&self) -> Result<(Arc<GpuTexture>, ID3D11VideoProcessorOutputView)> {
        unsafe {
            let mut target = None;
            self.device.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: self.to.0,
                    Height: self.to.1,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_NV12,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut target),
            )?;
            let target = target.context("Sem textura NV12")?;
            let mut view = None;
            self.video.CreateVideoProcessorOutputView(
                &target,
                &self.formats,
                &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                    ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                    ..Default::default()
                },
                Some(&mut view),
            )?;
            Ok((
                Arc::new(GpuTexture(target)),
                view.context("Sem saída NV12")?,
            ))
        }
    }

    pub(super) fn convert(&mut self, frame: &ID3D11Texture2D) -> Result<Arc<GpuTexture>> {
        let index = match self
            .slots
            .iter()
            .position(|(tex, _)| Arc::strong_count(tex) == 1)
        {
            Some(i) => i,
            None => {
                ensure!(self.slots.len() < Self::MAX_SLOTS, "Fila NV12 cheia");
                self.slots.push(self.allocate_slot()?);
                self.slots.len() - 1
            }
        };
        let (tex, view) = &self.slots[index];
        unsafe {
            let mut input = None;
            self.video.CreateVideoProcessorInputView(
                frame,
                &self.formats,
                &D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                    ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                    ..Default::default()
                },
                Some(&mut input),
            )?;
            let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: true.into(),
                pInputSurface: ManuallyDrop::new(input),
                ..Default::default()
            };
            let result = self.blitter.VideoProcessorBlt(
                &self.processor,
                view,
                0,
                std::slice::from_ref(&stream),
            );
            ManuallyDrop::drop(&mut stream.pInputSurface);
            result?;
            // Kick off the fixed-function blit immediately so the encoder thread finds it ready.
            self.ctx.Flush();
        }
        Ok(tex.clone())
    }
}

pub(super) struct Scaler {
    video: ID3D11VideoDevice,
    ctx: ID3D11DeviceContext,
    blitter: ID3D11VideoContext1,
    formats: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    target: ID3D11Texture2D,
    view: ID3D11VideoProcessorOutputView,
    staging: ID3D11Texture2D,
    from: (u32, u32),
    to: (u32, u32),
}

impl Scaler {
    pub(super) fn fits(&self, from: (u32, u32), to: (u32, u32)) -> bool {
        (self.from, self.to) == (from, to)
    }

    pub(super) fn new(
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        from: (u32, u32),
        to: (u32, u32),
    ) -> Result<Self> {
        let rate = DXGI_RATIONAL {
            Numerator: 60,
            Denominator: 1,
        };
        unsafe {
            let video: ID3D11VideoDevice = device.cast()?;
            let blitter: ID3D11VideoContext1 = ctx.cast()?;
            let formats =
                video.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                    InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                    InputFrameRate: rate,
                    InputWidth: from.0,
                    InputHeight: from.1,
                    OutputFrameRate: rate,
                    OutputWidth: to.0,
                    OutputHeight: to.1,
                    Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
                })?;
            let needed = D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT.0
                | D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT.0;
            ensure!(
                formats.CheckVideoProcessorFormat(DXGI_FORMAT_B8G8R8A8_UNORM)? as i32 & needed
                    == needed,
                "Escala BGRA não oferecida pela GPU"
            );
            let processor = video.CreateVideoProcessor(&formats, 0)?;
            // Full-range RGB on both sides, no driver enhancement of colors.
            let rgb = DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709;
            blitter.VideoProcessorSetStreamColorSpace1(&processor, 0, rgb);
            blitter.VideoProcessorSetOutputColorSpace1(&processor, rgb);
            blitter.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
            // Black bars around a window whose proportions changed.
            let (x, y, w, h) = fit(from.0, from.1, to.0, to.1);
            let area = RECT {
                left: x as i32,
                top: y as i32,
                right: (x + w) as i32,
                bottom: (y + h) as i32,
            };
            blitter.VideoProcessorSetStreamDestRect(&processor, 0, true, Some(&area));
            let mut black = D3D11_VIDEO_COLOR::default();
            black.Anonymous.RGBA.A = 1.;
            blitter.VideoProcessorSetOutputBackgroundColor(&processor, false, &black);

            let mut target = None;
            device.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: to.0,
                    Height: to.1,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut target),
            )?;
            let target = target.context("Sem textura de escala")?;
            let mut view = None;
            video.CreateVideoProcessorOutputView(
                &target,
                &formats,
                &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                    ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                    ..Default::default()
                },
                Some(&mut view),
            )?;
            Ok(Self {
                video,
                ctx: ctx.clone(),
                blitter,
                formats,
                processor,
                view: view.context("Sem saída de escala")?,
                staging: Capture::staging_texture(device, to)?,
                target,
                from,
                to,
            })
        }
    }

    pub(super) fn run(&self, frame: &ID3D11Texture2D, out: &mut [u8]) -> Result<()> {
        let row = self.to.0 as usize * 4;
        ensure!(out.len() == row * self.to.1 as usize);
        unsafe {
            let mut input = None;
            self.video.CreateVideoProcessorInputView(
                frame,
                &self.formats,
                &D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                    ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                    ..Default::default()
                },
                Some(&mut input),
            )?;
            let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: true.into(),
                pInputSurface: ManuallyDrop::new(input),
                ..Default::default()
            };
            let result = self.blitter.VideoProcessorBlt(
                &self.processor,
                &self.view,
                0,
                std::slice::from_ref(&stream),
            );
            // The stream descriptor does not release its view by itself.
            ManuallyDrop::drop(&mut stream.pInputSurface);
            result?;
            self.ctx.CopyResource(&self.staging, &self.target);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx
                .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let pitch = mapped.RowPitch as usize;
            // Exclusively mapped until the matching Unmap below.
            let src =
                std::slice::from_raw_parts(mapped.pData.cast::<u8>(), pitch * self.to.1 as usize);
            for (line, out) in src.chunks_exact(pitch).zip(out.chunks_exact_mut(row)) {
                out.copy_from_slice(&line[..row]);
            }
            self.ctx.Unmap(&self.staging, 0);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn upload(device: &ID3D11Device, (w, h): (u32, u32), pixels: &[u8]) -> Result<ID3D11Texture2D> {
        let mut texture = None;
        unsafe {
            device.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: w,
                    Height: h,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                    ..Default::default()
                },
                Some(&D3D11_SUBRESOURCE_DATA {
                    pSysMem: pixels.as_ptr().cast(),
                    SysMemPitch: w * 4,
                    SysMemSlicePitch: 0,
                }),
                Some(&mut texture),
            )?;
        }
        texture.context("textura de teste")
    }

    /// Smooth color ramps plus thin dark strokes, similar to text.
    fn picture((w, h): (u32, u32)) -> Vec<u8> {
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let ink = x * 1920 / w % 23 < 3 && y * 1080 / h % 31 < 19;
                pixels.extend(if ink {
                    [20, 20, 20, 255]
                } else {
                    [(x * 255 / w) as u8, (y * 255 / h) as u8, 210, 255]
                });
            }
        }
        pixels
    }

    #[test]
    fn gpu_scaling_matches_the_cpu_picture() -> Result<()> {
        // Build servers have no GPU.
        let Ok((device, ctx)) = graphics_device() else {
            eprintln!("Sem Direct3D 11 por hardware nesta máquina");
            return Ok(());
        };
        for (from, to) in [
            ((2560, 1440), (1920, 1080)),
            ((3840, 2160), (1920, 1080)),
            ((3840, 2160), (2560, 1440)),
            ((1920, 1080), (1280, 720)),
            // Window that became taller or wider than the negotiated canvas.
            ((900, 1300), (1280, 720)),
            ((1700, 500), (1280, 720)),
        ] {
            let source = picture(from);
            let texture = upload(&device, from, &source)?;
            let Ok(scaler) = Scaler::new(&device, &ctx, from, to) else {
                eprintln!("GPU sem escala BGRA nesta máquina");
                return Ok(());
            };
            let mut gpu = vec![99; (to.0 * to.1 * 4) as usize];
            let mut cpu = gpu.clone();
            scaler.run(&texture, &mut gpu)?;
            let mut times = Vec::new();
            for _ in 0..40 {
                let start = Instant::now();
                scaler.run(&texture, &mut gpu)?;
                times.push(start.elapsed().as_secs_f64() * 1e3);
            }
            times.sort_by(f64::total_cmp);
            let start = Instant::now();
            resize(
                &source,
                from.0,
                from.1,
                from.0 as usize * 4,
                &mut cpu,
                to.0,
                to.1,
            );
            let cpu_time = start.elapsed().as_secs_f64() * 1e3;
            let (mut error, mut bias) = (0u64, [0i64; 3]);
            for (a, b) in gpu.as_chunks::<4>().0.iter().zip(cpu.as_chunks::<4>().0) {
                for i in 0..3 {
                    let d = a[i] as i64 - b[i] as i64;
                    error += (d * d) as u64;
                    bias[i] += d;
                }
            }
            let count = (to.0 * to.1) as f64;
            let psnr = 10. * (65025. * count * 3. / error.max(1) as f64).log10();
            let bias = bias.map(|b| b as f64 / count);
            eprintln!(
                "{from:?} → {to:?} | GPU {:.2} ms, p95 {:.2} | CPU {cpu_time:.2} ms | PSNR {psnr:.1} dB | desvio {bias:.2?}",
                times[20], times[38]
            );
            assert!(psnr > 28., "Imagem diferente da CPU: {psnr:.1} dB");
            assert!(bias.iter().all(|b| b.abs() < 1.5), "Cor deslocada {bias:?}");
            let (x, y, _, _) = fit(from.0, from.1, to.0, to.1);
            if x + y > 2 {
                assert!(gpu[..3].iter().all(|&v| v < 3), "Barras {:?}", &gpu[..3]);
            }
        }
        Ok(())
    }

    #[test]
    fn gpu_nv12_zero_copy_encodes_and_decodes() -> Result<()> {
        let _media = crate::codec::Media::start()?;
        let Ok((device, ctx)) = graphics_device() else {
            eprintln!("Sem Direct3D 11 por hardware nesta máquina");
            return Ok(());
        };
        let manager = D3dManager::new(&device)?;
        let from = (1920, 1080);
        let to = (1280, 720);
        let Ok(mut conv) = Nv12Converter::new(&device, &ctx, from, to) else {
            eprintln!("GPU sem conversão BGRA→NV12 nesta máquina");
            return Ok(());
        };
        let f = crate::codec::Format {
            w: to.0,
            h: to.1,
            fps: 60,
            mbps: 12,
        };
        let Ok(mut enc) = crate::codec::Codec::encoder_d3d11(f, crate::codec::Kind::H264, &manager)
        else {
            eprintln!("Sem encoder D3D11 zero-copy nesta máquina");
            return Ok(());
        };
        let mut dec = crate::codec::Codec::decoder(f)?;
        // Solid coral-red BGRA texture [B=35, G=65, R=210, A=255]
        let bgra = [35u8, 65, 210, 255].repeat((from.0 * from.1) as usize);
        let src_tex = upload(&device, from, &bgra)?;
        let mut decoded = 0;
        let start = Instant::now();
        for i in 0..30 {
            let nv12 = conv.convert(&src_tex)?;
            for packet in enc.compress_surface(&nv12, i == 0)? {
                if let Some(img) = dec.decode(&packet, true)? {
                    let c = img[(to.0 as usize / 2, to.1 as usize / 2)];
                    assert!(
                        (c.r() as i32 - 210).abs() < 12
                            && (c.g() as i32 - 65).abs() < 12
                            && (c.b() as i32 - 35).abs() < 12,
                        "Cor divergente no zero-copy: {c:?}"
                    );
                    decoded += 1;
                }
            }
        }
        eprintln!(
            "Zero-Copy D3D11 1080p→720p: {decoded} quadros em {:.1} ms ({:.2} ms/quadro)",
            start.elapsed().as_secs_f64() * 1e3,
            start.elapsed().as_secs_f64() * 1e3 / 30.
        );
        assert!(decoded >= 25, "Poucos quadros decodificados: {decoded}");
        Ok(())
    }
}
