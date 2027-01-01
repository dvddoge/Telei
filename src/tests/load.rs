//! Real encoder, QUIC and decoders. The marker survives H.264 quantization.
//! No system audio, desktop capture, relay, or remote input.
use super::*;
use crate::{
    codec::{self, Codec, Media},
    net,
    session::Packet,
};
use std::sync::Arc;
use windows::Win32::{
    Foundation::FILETIME,
    System::Threading::{GetCurrentProcess, GetProcessTimes},
};

fn cpu_seconds() -> anyhow::Result<f64> {
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut FILETIME::default(),
            &mut FILETIME::default(),
            &mut kernel,
            &mut user,
        )?;
    }
    let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
    Ok((ticks(kernel) + ticks(user)) as f64 / 1e7)
}

struct Sessions(Vec<Arc<Live>>);
impl Drop for Sessions {
    fn drop(&mut self) {
        for l in &self.0 {
            l.end();
        }
    }
}

fn measure(f: Format, count: usize, seconds: u64) -> anyhow::Result<()> {
    let _media = Media::start()?;

    let mut rate = Bitrate::new(f.mbps);
    let ctx = egui::Context::default();
    let host = Live::new(&ctx, vec![]);
    let mut sessions = Sessions(vec![host.clone()]);
    net::run(host.clone(), net::Role::Host(None, f));
    until(|| !host.invite.lock().unwrap().is_empty(), &[&host]);
    let ticket = host.invite.lock().unwrap().clone();
    for i in 0..count {
        sessions
            .0
            .push(Live::join(&ctx, &ticket, format!("Teste {i}"))?);
    }
    let lives: Vec<_> = sessions.0.iter().map(Arc::as_ref).collect();
    until(|| host.room.lock().unwrap().peers.len() == count, &lives);
    if count == 6 {
        let extra = Live::join(&ctx, &ticket, "Excedente".into())?;
        until(|| extra.done(), &lives);
        assert!(extra.frame.lock().unwrap().is_none());
    }
    assert!(
        host.room
            .lock()
            .unwrap()
            .peers
            .iter()
            .all(|p| !p.rights().any())
    );
    until(|| host.main.video.receiver_count() == count, &lives);
    let viewers = &lives[1..];
    let width = f.w as usize;
    let mut pixels = [30, 53, 98, 255].repeat((f.w * f.h) as usize);
    let detailed = std::env::var_os("TELEI_CENA").is_some();
    let mut background = Vec::new();
    if detailed {
        // Camera pan over a textured scene, rendered from the same image on
        // every run. No desktop content is captured.
        for y in 0..f.h as usize {
            for x in 0..width * 2 {
                let x = x % width;
                let light = if (x / 53 + y / 29) % 2 == 0 { 40 } else { 0 };
                let pattern = (x * 7 + y * 3 + x * y / 53) % 13;
                background.extend_from_slice(&[
                    (35 + light + pattern + (x / 7 + y / 5) % 120) as u8,
                    (48 + light + pattern + (x / 12 + y / 3) % 140) as u8,
                    (27 + light + pattern + (x / 6 + y / 3) % 165) as u8,
                    255,
                ]);
            }
        }
    }
    rate.start(&host.main);
    let mut enc = Codec::encoder(Format {
        mbps: rate.target,
        ..f
    })?;
    let times = std::sync::Mutex::new(Vec::<Instant>::new());
    let mut squared_error = 0u64;
    let mut samples = 0u64;
    let mut latencies = Vec::new();
    let warmup = if seconds >= 6 { 2.0 } else { 0.0 };
    let start_clock = std::sync::OnceLock::<Instant>::new();
    let mut warm_count = vec![0usize; count];
    let mut last_id = vec![0usize; count];
    let mut warm_latency = Vec::new();
    let encoding = crate::diagnostics::Timing::default();

    let mut received = vec![0; count];
    let mut bytes = 0usize;
    let done = std::sync::atomic::AtomicBool::new(false);
    let (elapsed, usage, frames) = thread::scope(|scope| -> anyhow::Result<_> {
        let observer = scope.spawn(|| {
            while !done.load(std::sync::atomic::Ordering::Acquire) {
                let times = times.lock().unwrap();
                for (i, v) in viewers.iter().enumerate() {
                    let Some(frame) = v.frame.lock().unwrap().take() else {
                        continue;
                    };
                    let mut id = 0usize;
                    for bit in 0..24 {
                        if frame.pixels[8 * width + 16 * bit + 8].r() > 128 {
                            id |= 1 << bit;
                        }
                    }
                    assert!((1..=times.len()).contains(&id), "Marcador inválido {id}");
                    assert!(
                        id > last_id[i],
                        "Out-of-order or repeated video marker: {id} after {}",
                        last_id[i]
                    );
                    last_id[i] = id;
                    let steady = times[id - 1]
                        .duration_since(*start_clock.get().unwrap())
                        .as_secs_f64()
                        >= warmup;
                    if steady {
                        warm_count[i] += 1;
                        warm_latency.push(times[id - 1].elapsed().as_micros() as u64);
                    }
                    if detailed && i == 0 && id.is_multiple_of(6) && steady {
                        for y in (32..f.h as usize).step_by(23) {
                            for x in (0..width).step_by(29) {
                                let bar = id * 8 % (width - 96) + 8;
                                if (bar.saturating_sub(9)..bar + 82).contains(&x) {
                                    continue;
                                }
                                let k = (y * width * 2 + x + (id * 6) % width) * 4;
                                let pixel = frame.pixels[y * width + x];
                                for (out, src) in [pixel.b(), pixel.g(), pixel.r()]
                                    .iter()
                                    .zip(&background[k..k + 3])
                                {
                                    squared_error +=
                                        (i64::from(*out) - i64::from(*src)).pow(2) as u64;
                                    samples += 1;
                                }
                            }
                        }
                    }
                    latencies.push(times[id - 1].elapsed().as_micros() as u64);
                    received[i] += 1;
                }
                drop(times);
                thread::sleep(Duration::from_millis(1));
            }
        });
        let result = (|| -> anyhow::Result<_> {
            let cpu = cpu_seconds()?;
            let start = *start_clock.get_or_init(Instant::now);
            let period = Duration::from_secs_f64(1. / f.fps as f64);
            let mut due = start;
            let mut last_key = start - Duration::from_secs(1);
            while start.elapsed() < Duration::from_secs(seconds) {
                let id = times.lock().unwrap().len() + 1;
                if detailed {
                    let left = (id * 6) % width * 4;
                    for (row, bg) in pixels
                        .chunks_exact_mut(4 * width)
                        .zip(background.chunks_exact(8 * width))
                    {
                        row.copy_from_slice(&bg[left..left + width * 4]);
                    }
                }
                for row in pixels.chunks_exact_mut(4 * width).take(16) {
                    for (bit, tile) in row.as_chunks_mut::<64>().0.iter_mut().take(24).enumerate() {
                        tile.fill(if id & (1 << bit) != 0 { 240 } else { 15 });
                    }
                }
                let x = id * 8 % (width - 96) + 8;
                for row in pixels.chunks_exact_mut(4 * width).skip(32) {
                    row[(x - 8) * 4..x * 4].fill(40);
                    row[x * 4..(x + 80) * 4].fill(212);
                }
                rate.adjust(&host.main, &mut enc)?;
                times.lock().unwrap().push(Instant::now());
                let force = last_key.elapsed() >= Duration::from_millis(250)
                    && host
                        .main
                        .refresh
                        .swap(false, std::sync::atomic::Ordering::AcqRel)
                    || last_key.elapsed() >= Duration::from_secs(30);
                let start_encode = Instant::now();
                let batch = enc.compress(&pixels, force)?;
                encoding.record(start_encode.elapsed());
                for data in batch {
                    if codec::is_idr(&data) {
                        last_key = Instant::now();
                    }
                    if codec::is_idr(&data) && std::env::var_os("TELEI_TRACE").is_some() {
                        eprintln!(
                            "t={:.3} s IDR {} KiB, alvo {} Mb/s, bytes totais {}",
                            start.elapsed().as_secs_f64(),
                            data.len() / 1024,
                            rate.target,
                            bytes
                        );
                    }
                    bytes += data.len();
                    let idr = codec::is_idr(&data);
                    host.main.video.send(Packet {
                        idr,
                        data: data.into(),
                        at: Instant::now(),
                        format: f,
                        kind: codec::Kind::H264,
                    })?;
                }
                due = (due + period).max(Instant::now() - period);
                thread::sleep(due.saturating_duration_since(Instant::now()));
            }
            let elapsed = start.elapsed().as_secs_f64();
            let usage = 100. * (cpu_seconds()? - cpu)
                / (elapsed * thread::available_parallelism()?.get() as f64);
            thread::sleep(Duration::from_millis(205));
            Ok((elapsed, usage, times.lock().unwrap().len()))
        })();
        done.store(true, std::sync::atomic::Ordering::Release);
        observer.join().unwrap();
        result
    })?;
    assert!(
        received.iter().all(|n| *n > 0),
        "Quadros por cliente {received:?}"
    );
    assert!(
        viewers
            .iter()
            .all(|v| !v.done() && *v.status.lock().unwrap() == Access::ViewOnly)
    );
    assert!(
        host.room
            .lock()
            .unwrap()
            .peers
            .iter()
            .all(|p| p.link.starts_with("Direta IPv"))
    );
    eprintln!("Target {} Mbps", rate.target);
    eprintln!("Encoder: {}", if enc.using_gpu() { "GPU" } else { "CPU" });
    if let Some((median, p95)) = encoding.summary() {
        eprintln!("Codificação recente: p50 {median:.1} ms, p95 {p95:.1} ms");
    }
    if samples > 0 {
        let psnr = 10.0 * (65025. * samples as f64 / squared_error.max(1) as f64).log10();
        eprintln!("PSNR RGB (amostra): {psnr:.2} dB");
    }
    if !warm_latency.is_empty() {
        warm_latency.sort_unstable();
        let p95 = warm_latency[warm_latency.len() * 95 / 100] as f64 / 1000.;
        eprintln!(
            "Depois de {warmup}s: {:.2} fps mínimo, p95 {p95:.1} ms",
            *warm_count.iter().min().unwrap() as f64 / (elapsed - warmup)
        );
    }
    latencies.sort_unstable();
    let pct = |n: usize| latencies[(latencies.len() * n).div_ceil(100) - 1] as f64 / 1000.;
    eprintln!(
        "{}p{} x{} | {:.1} fps enviados | {:.1} fps mínimo observado | {:.2} Mb/s de vídeo por pessoa | p50 {:.1} ms | p95 {:.1} ms | CPU {:.1}%",
        f.h,
        f.fps,
        count,
        frames as f64 / elapsed,
        f64::from(*received.iter().min().unwrap()) / elapsed,
        bytes as f64 * 8e-6 / elapsed,
        pct(50),
        pct(95),
        usage
    );
    Ok(())
}

#[test]
fn viewer_capacity_and_latency() -> anyhow::Result<()> {
    if let Ok(duration) = std::env::var("TELEI_CARGA_SEGUNDOS") {
        let seconds = duration.parse::<u64>()?;
        anyhow::ensure!((1..=3600).contains(&seconds));
        let viewers = std::env::var("TELEI_VIEWERS")
            .ok()
            .map(|s| s.parse::<usize>())
            .transpose()?;
        anyhow::ensure!(matches!(viewers, None | Some(1 | 3 | 6)));
        for (w, h, fps, mbps) in [(1280, 720, 30, 4), (1920, 1080, 60, 12)] {
            for count in [1, 3, 6] {
                if viewers.is_some_and(|n| count != n)
                    || (std::env::var_os("TELEI_FOCO_60").is_some()
                        && (fps != 60 || (viewers.is_none() && count == 3)))
                {
                    continue;
                }
                let mbps = if fps == 60 && std::env::var_os("TELEI_CENA").is_some() {
                    18
                } else {
                    mbps
                };
                measure(Format { w, h, fps, mbps }, count, seconds)?;
                thread::sleep(Duration::from_millis(500));
            }
        }
        Ok(())
    } else {
        measure(
            Format {
                w: 640,
                h: 360,
                fps: 30,
                mbps: 4,
            },
            6,
            2,
        )
    }
}
