//! Failures that used to freeze, disconnect or degrade a healthy viewer.
//! Real QUIC on localhost with synthetic frames. No desktop, sound or OS input.
use super::*;
use crate::{
    broadcaster::Broadcaster,
    codec::{self, Codec, Media},
    control::Action,
    net,
    session::{Layer, Packet},
};
use std::sync::{Arc, atomic::Ordering::*};

const MAIN: Format = Format {
    w: 640,
    h: 360,
    fps: 30,
    mbps: 18,
};
const LIGHT: Format = Format {
    w: 320,
    h: 180,
    fps: 30,
    mbps: 4,
};
const TICK: Duration = Duration::from_millis(33);

// Run alone: the test shaper is configured per process, not per connection.
#[test]
#[ignore = "Set TELEI_TEST_RELAY_KBPS=400 and TELEI_TEST_RELAY_SECONDS=12"]
fn constrained_relay_keeps_moving() -> anyhow::Result<()> {
    assert_eq!(std::env::var("TELEI_TEST_RELAY_KBPS").as_deref(), Ok("400"));
    assert_eq!(
        std::env::var("TELEI_TEST_RELAY_SECONDS").as_deref(),
        Ok("12")
    );
    let _media = Media::start()?;
    let f = Format {
        w: 1920,
        h: 1080,
        fps: 60,
        mbps: 18,
    };
    let (host, guests) = room(f, 1)?;
    let guest = &guests[0];
    host.main.rate_hint.store(4, Relaxed);
    let mut out = Broadcaster::new(&host, f);
    let mut image = vec![0u8; (f.w * f.h * 4) as usize];
    let start = Instant::now();
    let mut tick = start;
    let mut shown = 0;
    let mut n = 0usize;
    let mut recovered = false;
    while start.elapsed() < Duration::from_secs(56) {
        n += 1;
        for (y, row) in image.chunks_exact_mut(f.w as usize * 4).enumerate() {
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let shift = x + n * 7;
                let v = (shift / 3 + y / 4 + (shift / 41 + y / 37) % 2 * 92) as u8;
                *pixel = [v, v / 2, 255 - v, 255];
            }
        }
        out.sync(&host)?;
        out.push(&host, &image, true)?;
        if let Some(frame) = guest.take_frame() {
            match start.elapsed().as_secs() {
                4..=11 => shown += 1,
                12.. if frame.size[1] == 1080 => {
                    recovered = true;
                    break;
                }
                _ => {}
            }
        }
        tick = (tick + Duration::from_micros(16667)).max(Instant::now());
        thread::sleep(tick.saturating_duration_since(Instant::now()));
    }
    eprintln!(
        "400 kb/s: {:.1} fps após aquecimento. Voltou a 1080p: {recovered} em {:.1}s de teste",
        shown as f32 / 8.,
        start.elapsed().as_secs_f32()
    );
    let connected = !guest.done();
    host.end();
    guest.end();
    assert!(connected && shown >= 8 * 8, "{shown} frames em 8 segundos");
    assert!(recovered);
    Ok(())
}

struct Source {
    encoder: Codec,
    format: Format,
    pixels: Vec<u8>,
}
impl Source {
    fn new(format: Format) -> anyhow::Result<Self> {
        Ok(Self {
            encoder: Codec::new(format, true)?,
            format,
            pixels: [12, 35, 90, 255].repeat((format.w * format.h) as usize),
        })
    }
    /// `age` is the time the frame already spent waiting for the network.
    fn send(&mut self, layer: &Layer, age: Duration) -> anyhow::Result<()> {
        let force = layer.refresh.swap(false, AcqRel);
        for data in self.encoder.compress(&self.pixels, force)? {
            let _ = layer.video.send(Packet {
                idr: codec::is_idr(&data),
                data: data.into(),
                at: Instant::now() - age,
                format: self.format,
                kind: codec::Kind::H264,
            });
        }
        thread::sleep(TICK);
        Ok(())
    }
}

fn room(format: Format, guests: usize) -> anyhow::Result<(Arc<Live>, Vec<Arc<Live>>)> {
    let ctx = egui::Context::default();
    let host = Live::new(&ctx, vec![]);
    net::run(host.clone(), net::Role::Host(None, format));
    until(|| !host.invite.lock().unwrap().is_empty(), &[&host]);
    let ticket = host.invite.lock().unwrap().clone();
    let guests = (0..guests)
        .map(|i| Live::join(&ctx, &ticket, format!("Teste {i}")))
        .collect::<anyhow::Result<Vec<_>>>()?;
    until(
        || host.main.video.receiver_count() == guests.len(),
        &[&host],
    );
    host.main.rate_hint.store(u32::MAX, Relaxed);
    Ok((host, guests))
}

#[test]
fn failed_light_stream_returns_the_viewer_to_the_full_one() -> anyhow::Result<()> {
    let _media = Media::start()?;
    let (host, guests) = room(MAIN, 1)?;
    let guest = &guests[0];
    let (mut main, mut light) = (Source::new(MAIN)?, Source::new(LIGHT)?);
    host.light_rate.store(LIGHT.mbps, Release);
    let start = Instant::now();
    let mut asked = start;
    let width = || guest.frame.lock().unwrap().take().map(|f| f.size[0]);
    while width() != Some(LIGHT.w as usize) {
        assert!(start.elapsed().as_secs() < 9, "Não trocou para a leve");
        if asked.elapsed() > Duration::from_millis(600) {
            asked = Instant::now();
            guest.send(Command::Refresh);
        }
        main.send(&host.main, Duration::ZERO)?;
        light.send(&host.light, Duration::ZERO)?;
    }
    until(|| host.main.video.receiver_count() == 0, &[&host, guest]);
    // What the broadcaster does when the second encoder fails.
    host.light_rate.store(0, Release);
    let failed = Instant::now();
    while width() != Some(MAIN.w as usize) {
        assert!(failed.elapsed().as_secs() < 4, "Sem imagem após a falha");
        assert_ne!(*guest.status.lock().unwrap(), Access::Pending);
        main.send(&host.main, Duration::ZERO)?;
    }
    eprintln!("Imagem de volta em {:?}", failed.elapsed());
    guest.end();
    host.end();
    Ok(())
}

#[test]
fn failed_switch_keeps_adapting_the_full_stream() -> anyhow::Result<()> {
    let _media = Media::start()?;
    let (host, guests) = room(MAIN, 1)?;
    let mut main = Source::new(MAIN)?;
    let mut congest = |until: &dyn Fn() -> bool| -> anyhow::Result<bool> {
        let start = Instant::now();
        for i in 1.. {
            if until() || start.elapsed().as_secs() >= 6 {
                break;
            }
            let age = if i % 13 == 0 { 300 } else { 0 };
            main.send(&host.main, Duration::from_millis(age))?;
        }
        Ok(until())
    };
    host.light_rate.store(LIGHT.mbps, Release);
    assert!(congest(&|| host.light.video.receiver_count() == 1)?);
    // The light stream fails before its first keyframe.
    host.light_rate.store(0, Release);
    assert!(congest(&|| host.light.video.receiver_count() == 0)?);
    host.main.rate_hint.store(u32::MAX, Relaxed);
    assert!(congest(&|| host.main.rate_hint.load(Relaxed) != u32::MAX)?);
    assert_eq!(host.main.video.receiver_count(), 1);
    guests[0].end();
    host.end();
    Ok(())
}

/// Every host worker blocks on the room, so the network goes silent as in a
/// real outage while the mouse keeps moving.
#[test]
fn moving_the_mouse_through_an_outage_keeps_the_session() -> anyhow::Result<()> {
    let _media = Media::start()?;
    let (host, guests) = room(MAIN, 4)?;
    let mut main = Source::new(MAIN)?;
    let lives: Vec<_> = [&host].into_iter().chain(&guests).map(|l| &**l).collect();
    for _ in 0..15 {
        main.send(&host.main, Duration::ZERO)?;
    }
    until(
        || {
            guests
                .iter()
                .all(|g| *g.status.lock().unwrap() != Access::Pending)
        },
        &lives,
    );
    let guest = &guests[0];
    let stop = std::sync::atomic::AtomicBool::new(false);
    thread::scope(|scope| {
        scope.spawn(|| {
            let mut i = 0u16;
            while !stop.load(Relaxed) {
                i = i.wrapping_add(1);
                guest.outbox.push(Command::Input(0, Action::Move(i, 0)));
                thread::sleep(Duration::from_millis(1));
            }
        });
        let room = host.room.lock().unwrap();
        thread::sleep(Duration::from_millis(7500));
        drop(room);
        thread::sleep(Duration::from_millis(1500));
        stop.store(true, Relaxed);
    });
    assert!(!guest.done(), "{:?}", guest.failure.lock().unwrap());
    assert_ne!(*guest.status.lock().unwrap(), Access::Pending);
    for l in lives {
        l.end();
    }
    Ok(())
}

#[test]
fn a_busy_host_is_not_a_slow_path() -> anyhow::Result<()> {
    let _media = Media::start()?;
    let format = Format {
        w: 1280,
        h: 720,
        fps: 60,
        mbps: 8,
    };
    let (host, guests) = room(format, 1)?;
    let mut out = Broadcaster::new(&host, format);
    let pixels = [12, 35, 90, 255].repeat((format.w * format.h) as usize);
    for i in 1..=150 {
        out.sync(&host)?;
        if i % 15 == 0 {
            out.main.stall = Duration::from_millis(350);
        }
        out.push(&host, &pixels, true)?;
        assert_eq!(host.light.video.receiver_count(), 0, "Foi para a leve");
        assert_eq!(out.main.rate.target, format.mbps, "Taxa reduzida");
        thread::sleep(Duration::from_millis(16));
    }
    guests[0].end();
    host.end();
    Ok(())
}
