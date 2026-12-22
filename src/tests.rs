use super::{
    audio::{Source, Track},
    capture,
    codec::Format,
    control::Grant,
    session::*,
};
use eframe::egui;
mod load;
mod motion;
use std::{
    thread,
    time::{Duration, Instant},
};
#[track_caller]
fn until(mut check: impl FnMut() -> bool, lives: &[&Live]) {
    let now = Instant::now();
    loop {
        for l in lives {
            assert!(!l.done(), "falha: {:?}", l.failure.lock().unwrap());
        }
        if check() {
            return;
        }
        assert!(
            now.elapsed() < Duration::from_secs(12),
            "timeout · {:?}",
            lives
                .iter()
                .map(|l| (
                    l.link.lock().unwrap().clone(),
                    l.notice.lock().unwrap().clone()
                ))
                .collect::<Vec<_>>()
        );
        thread::sleep(Duration::from_millis(12));
    }
}
#[test]
#[ignore = "Requer uma sessão interativa do Windows. Não salva nem envia mídia para fora da máquina."]
fn loopback() {
    let ctx = egui::Context::default();
    let d = capture::displays()[0];
    let (w, h) = d.dimensions(1080);
    let host = Live::host(
        &ctx,
        d,
        Format {
            w,
            h,
            fps: 60,
            mbps: 18,
        },
        vec![Track::new(Source::System, true)],
        false,
    );
    until(
        || !host.invite.lock().unwrap().is_empty() && host.frame.lock().unwrap().is_some(),
        &[&host],
    );
    let join = || Live::join(&ctx, &host.invite.lock().unwrap(), "Teste".into()).unwrap();
    let guest = join();
    until(
        || host.room.lock().unwrap().peers.len() == 1,
        &[&host, &guest],
    );
    let first = host.room.lock().unwrap().peers[0].id;
    until(|| guest.frame.lock().unwrap().is_some(), &[&host, &guest]);
    host.room.lock().unwrap().decide(first, Access::Denied);
    until(
        || guest.done() && host.room.lock().unwrap().peers.is_empty(),
        &[&host],
    );
    let guest = join();
    until(
        || host.room.lock().unwrap().peers.len() == 1,
        &[&host, &guest],
    );
    let id = host.room.lock().unwrap().peers[0].id;
    let grant = Grant {
        mouse: true,
        ..Default::default()
    };
    let decide = |g| host.room.lock().unwrap().decide(id, Access::Allowed(g));
    decide(grant);
    assert!(!host.room.lock().unwrap().peers[0].rights().any());
    let start = Instant::now();
    until(|| guest.frame.lock().unwrap().is_some(), &[&host, &guest]);
    eprintln!(
        "Primeiro quadro {w}×{h} após a entrada: {:?} · {}",
        start.elapsed(),
        guest.link.lock().unwrap()
    );
    assert!(guest.audio.lock().unwrap().received() || host.sound.receiver_count() == 1);
    guest.send(Command::Request);
    until(
        || host.room.lock().unwrap().peers[0].request,
        &[&host, &guest],
    );
    decide(grant);
    until(
        || matches!(*guest.status.lock().unwrap(),Access::Allowed(g) if g.mouse && !g.keys),
        &[&host, &guest],
    );
    assert!(host.room.lock().unwrap().revoke());
    until(
        || matches!(*guest.status.lock().unwrap(),Access::Allowed(g) if !g.any()),
        &[&host, &guest],
    );
    until(|| guest.audio.lock().unwrap().received(), &[&host, &guest]);
    assert!(host.notice.lock().unwrap().is_none());
    guest.send(Command::Request);
    until(
        || host.room.lock().unwrap().peers[0].request,
        &[&host, &guest],
    );
    decide(grant);
    let guest2 = join();
    until(
        || host.room.lock().unwrap().peers.len() == 2,
        &[&host, &guest, &guest2],
    );
    let second = host.room.lock().unwrap().peers[1].id;
    host.room
        .lock()
        .unwrap()
        .decide(second, Access::Allowed(Default::default()));
    until(
        || guest2.frame.lock().unwrap().is_some(),
        &[&host, &guest, &guest2],
    );
    assert_eq!(host.video.receiver_count(), 2);
    host.room
        .lock()
        .unwrap()
        .decide(second, Access::Allowed(grant));
    assert_eq!(host.room.lock().unwrap().controller(), Some(id));
    assert!(!host.room.lock().unwrap().peers[1].rights().any());
    guest.end();
    until(
        || host.room.lock().unwrap().controller().is_none(),
        &[&host, &guest2],
    );
    guest2.end();
    host.end();
    assert!(host.done());
}
#[test]
fn bogus_dimensions() {
    for w in [0, 1, 65, 2559, 2562, u32::MAX] {
        assert!(
            Format {
                w,
                h: 1080,
                fps: 60,
                mbps: 18
            }
            .validate()
            .is_err()
        );
    }
}

#[test]
fn stalled_video_rejoins_without_control() -> anyhow::Result<()> {
    use super::{
        codec::{self, Codec, Media},
        net,
    };
    let _media = Media::start()?;
    let f = Format {
        w: 640,
        h: 360,
        fps: 30,
        mbps: 4,
    };
    let mut encoder = Codec::new(f, true)?;
    let pixels = [12, 35, 90, 255].repeat((f.w * f.h) as usize);
    let mut frames = Vec::new();
    for i in 0..8 {
        for bytes in encoder.compress(&pixels, i == 0)? {
            frames.push((codec::is_idr(&bytes), bytes::Bytes::from(bytes)));
        }
    }
    assert!(frames.iter().any(|(idr, _)| *idr));
    let ctx = egui::Context::default();
    // Real QUIC transport, synthetic frames. No desktop, microphone or OS input.
    let (host, _) = Live::new(&ctx, vec![]);
    net::run(
        host.clone(),
        net::Role::Host(
            Some(capture::Display {
                handle: 0,
                x: 0,
                y: 0,
                w: f.w,
                h: f.h,
            }),
            f,
        ),
    );
    until(|| !host.invite.lock().unwrap().is_empty(), &[&host]);
    let viewer = Live::join(&ctx, &host.invite.lock().unwrap(), "Teste".into())?;
    let active = [&*host, &*viewer];
    let peer = || {
        until(|| host.room.lock().unwrap().peers.len() == 1, &active);
        let room = host.room.lock().unwrap();
        assert!(matches!(
            room.peers[0].status(),
            Access::ViewOnly | Access::Allowed(_)
        ));
        assert!(room.controller().is_none());
        room.peers[0].id
    };
    let send_frames = || {
        until(|| host.video.receiver_count() == 1, &active);
        for frame in &frames {
            host.video.send(frame.clone()).unwrap();
            thread::sleep(Duration::from_millis(34));
        }
        until(|| viewer.frame.lock().unwrap().is_some(), &active);
    };
    let first = peer();
    send_frames();
    host.sound.send(bytes::Bytes::from_static(&[0; 964]))?;
    until(|| viewer.audio.lock().unwrap().received(), &active);
    viewer.send(Command::Request);
    until(|| host.room.lock().unwrap().peers[0].request, &active);
    host.room.lock().unwrap().decide(
        first,
        Access::Allowed(Grant {
            mouse: true,
            ..Default::default()
        }),
    );
    until(
        || matches!(*viewer.status.lock().unwrap(), Access::Allowed(g) if g.mouse),
        &active,
    );

    // No further frames arrive despite the open control stream.
    until(
        || *viewer.status.lock().unwrap() == Access::Pending,
        &active,
    );
    until(
        || {
            host.room
                .lock()
                .unwrap()
                .peers
                .iter()
                .all(|p| p.id != first)
        },
        &active,
    );
    let second = peer();
    assert_ne!(first, second);
    assert!(viewer.frame.lock().unwrap().is_none());
    assert!(!viewer.audio.lock().unwrap().received());
    send_frames();
    assert!(matches!(*viewer.status.lock().unwrap(), Access::Allowed(g) if !g.any()));
    host.room.lock().unwrap().decide(second, Access::Denied);
    until(|| viewer.done(), &[&host]);
    host.end();
    Ok(())
}
