//! Offline recording tool. FFmpeg is used only to encode the preview, never in the app.
#![allow(dead_code)]
#[path = "../audio.rs"]
mod audio;
#[path = "../gpu.rs"]
mod gpu;
#[path = "../shader.rs"]
mod shader;
use anyhow::{Result, ensure};
use std::{
    fs::{self, File},
    io::Write,
    process::{Command, Stdio},
    time::Instant,
};
const W: u32 = 1920;
const H: u32 = 1200;
const FPS: usize = 60;

fn save(name: &str, frame: &[u8]) -> Result<()> {
    let mut e = png::Encoder::new(File::create(format!("qa/{name}.png"))?, W, H);
    e.set_color(png::ColorType::Rgba);
    e.write_header()?.write_image_data(frame)?;
    Ok(())
}
fn main() -> Result<()> {
    fs::create_dir_all("qa")?;
    let g = pollster::block_on(gpu::Gpu::new(None))?;
    let read = Readback::new(&g, W, H);
    let d = audio::Dialogue::new();
    let count = (d.mix.len() * FPS).div_ceil(audio::RATE);
    let frame = |n: usize| {
        let mut p = [[0.; 4]; 8];
        p[0] = [0., 0., n as f32 / FPS as f32, -1.];
        p[2..].copy_from_slice(&d.levels(n * audio::RATE / FPS));
        p
    };
    eprintln!("{} frames / {:.2} s", count, count as f32 / FPS as f32);
    if !std::env::args().any(|s| s == "--gravar") {
        for i in 0..6 {
            let n = (0..count)
                .find(|n| frame(*n)[i + 2][1] > 0.97 && frame(*n)[i + 2][0] > 0.68)
                .unwrap();
            let p = frame(n);
            eprintln!("avatar {i} frame {n}: {:?}", p[i + 2]);
            save(&format!("voz{i}"), &read.frame(&g, p)?)?;
        }
        let mut p = frame(90);
        p[0][3] = 2.;
        p[1] = [0., 1., 3., 0.];
        p[2..].fill([0.; 4]);
        p[4] = [0.8, 1., 0.52, 0.5];
        save("local", &read.frame(&g, p)?)?;
        return Ok(());
    }
    fs::write("qa/dialogo.pcm", bytemuck::cast_slice(&d.mix))?;
    let mut proc = Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            "1920x1200",
            "-r",
            "60",
            "-i",
            "pipe:0",
            "-f",
            "s16le",
            "-ar",
            "48000",
            "-ac",
            "1",
            "-i",
            "qa/dialogo.pcm",
            "-vf",
            "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-c:v",
            "libx264",
            "-threads",
            "6",
            "-preset",
            "veryfast",
            "-crf",
            "15",
            "-c:a",
            "aac",
            "-b:a",
            "160k",
            "-movflags",
            "+faststart",
            "Constelacao.mp4",
        ])
        .stdin(Stdio::piped())
        .spawn()?;
    let mut writer = proc.stdin.take().unwrap();
    let start = Instant::now();
    for n in 0..count {
        let pixels = read.frame(&g, frame(n))?;
        if n % 120 == 0 {
            eprintln!("{} / {} {:.1} s", n, count, start.elapsed().as_secs_f32());
        }
        writer.write_all(&pixels)?;
    }
    drop(writer);
    ensure!(proc.wait()?.success(), "Falha na gravação");
    Ok(())
}

use gpu::{Frame, Gpu};
use wgpu::*;
pub struct Readback {
    tex: Texture,
    buf: Buffer,
}
impl Readback {
    pub fn new(g: &Gpu, w: u32, h: u32) -> Self {
        assert_eq!(w % 64, 0);
        let tex = g.device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let buf = g.device.create_buffer(&BufferDescriptor {
            label: None,
            size: (w * h * 4) as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self { tex, buf }
    }
    pub fn frame(&self, g: &Gpu, mut data: Frame) -> Result<Vec<u8>> {
        let size = self.tex.size();
        data[0][0] = size.width as f32;
        data[0][1] = size.height as f32;
        let mut enc = g.encode(&self.tex.create_view(&Default::default()), &data);
        enc.copy_texture_to_buffer(
            self.tex.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &self.buf,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size.width * 4),
                    rows_per_image: None,
                },
            },
            size,
        );
        g.queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.buf.slice(..).map_async(MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        g.device.poll(PollType::wait_indefinitely())?;
        rx.recv()??;
        let bytes = self.buf.slice(..).get_mapped_range().to_vec();
        self.buf.unmap();
        Ok(bytes)
    }
}
