//! Scales captured textures with the D3D11 video processor, keeping BGRA.
use super::*;
use std::mem::ManuallyDrop;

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
}
