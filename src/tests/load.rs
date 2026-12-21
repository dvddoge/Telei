//! Real encoder, QUIC and decoders. The marker survives H.264 quantization.
//! No system audio, desktop capture, relay, or remote input.
use super::*;
use crate::{
    codec::{self, Codec, Media},
    net,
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
    let mut enc = Codec::new(f, true)?;
    let ctx = egui::Context::default();
    let (host, _) = Live::new(&ctx, vec![]);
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
    assert_eq!(host.video.receiver_count(), 0);
    if count == 6 {
        let extra = Live::join(&ctx, &ticket, "Excedente".into())?;
        until(|| extra.done(), &lives);
        assert!(extra.frame.lock().unwrap().is_none());
    }
    {
        let mut room = host.room.lock().unwrap();
        for i in 0..count {
            let id = room.peers[i].id;
            room.decide(id, Access::Allowed(Grant::default()));
        }
    }
    until(|| host.video.receiver_count() == count, &lives);
    let viewers = &lives[1..];
    let width = f.w as usize;
    let mut pixels = [30, 53, 98, 255].repeat((f.w * f.h) as usize);
    let mut times = Vec::new();
    let mut latencies = Vec::new();
    let mut received = vec![0; count];
    let mut bytes = 0usize;
    let mut observe = |times: &[Instant]| {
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
            latencies.push(times[id - 1].elapsed().as_micros() as u64);
            received[i] += 1;
        }
    };
    let cpu = cpu_seconds()?;
    let start = Instant::now();
    let period = Duration::from_secs_f64(1. / f.fps as f64);
    let mut due = start;
    while start.elapsed() < Duration::from_secs(seconds) {
        let id = times.len() + 1;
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
        times.push(Instant::now());
        let force = host
            .refresh
            .swap(false, std::sync::atomic::Ordering::AcqRel)
            || (id - 1).is_multiple_of(f.fps as usize);
        for data in enc.compress(&pixels, force)? {
            bytes += data.len();
            host.video.send((codec::is_idr(&data), data.into()))?;
        }
        due = (due + period).max(Instant::now());
        loop {
            observe(&times);
            if Instant::now() >= due {
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    let usage =
        100. * (cpu_seconds()? - cpu) / (elapsed * thread::available_parallelism()?.get() as f64);
    for _ in 0..100 {
        observe(&times);
        thread::sleep(Duration::from_millis(2));
    }
    assert!(
        received.iter().all(|n| *n > 0),
        "Quadros por cliente {received:?}"
    );
    assert!(
        viewers
            .iter()
            .all(|v| !v.done()
                && matches!(*v.status.lock().unwrap(), Access::Allowed(g) if !g.any()))
    );
    latencies.sort_unstable();
    let pct = |n: usize| latencies[(latencies.len() * n).div_ceil(100) - 1] as f64 / 1000.;
    eprintln!(
        "{}p{} x{} | {:.1} fps enviados | {:.1} fps mínimo observado | {:.2} Mb/s de vídeo por pessoa | p50 {:.1} ms | p95 {:.1} ms | CPU {:.1}%",
        f.h,
        f.fps,
        count,
        times.len() as f64 / elapsed,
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
        for (w, h, fps, mbps) in [(1280, 720, 30, 4), (1920, 1080, 60, 12)] {
            for count in [1, 3, 6] {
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
