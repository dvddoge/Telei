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
mod recovery;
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
        crate::session::Profile::default(),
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
    assert_eq!(host.main.video.receiver_count(), 2);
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
            frames.push(crate::session::Packet {
                idr: codec::is_idr(&bytes),
                data: bytes.into(),
                at: Instant::now(),
                format: f,
                kind: codec::Kind::H264,
            });
        }
    }
    assert!(frames.iter().any(|p| p.idr));
    let ctx = egui::Context::default();
    // Real QUIC transport, synthetic frames. No desktop, microphone or OS input.
    let host = Live::new(&ctx, vec![]);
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
        until(|| host.main.video.receiver_count() == 1, &active);
        for frame in &frames {
            host.main.video.send(frame.clone()).unwrap();
            thread::sleep(Duration::from_millis(34));
        }
        until(|| viewer.frame.lock().unwrap().is_some(), &active);
    };
    let first = peer();
    send_frames();
    // One 10 ms pair, as the mixer sends it: even half then its odd match.
    for seq in 0u32..2 {
        let mut packet = seq.to_le_bytes().to_vec();
        packet.resize(964, 0);
        host.sound.send(packet.into())?;
    }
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

/// A high-rate mouse used to overflow the host's command budget or the viewer
/// send queue, ending the session. The coalescing outbox must keep it alive.
#[test]
fn rapid_mouse_never_disconnects_the_viewer() -> anyhow::Result<()> {
    use super::control::Action;
    use crate::net;
    let ctx = egui::Context::default();
    let host = Live::new(&ctx, vec![]);
    net::run(
        host.clone(),
        net::Role::Host(
            Some(capture::Display {
                handle: 0,
                x: 0,
                y: 0,
                w: 1280,
                h: 720,
            }),
            Format {
                w: 1280,
                h: 720,
                fps: 30,
                mbps: 4,
            },
        ),
    );
    until(|| !host.invite.lock().unwrap().is_empty(), &[&host]);
    let guest = Live::join(&ctx, &host.invite.lock().unwrap(), "Mouse".into())?;
    let active = [&*host, &*guest];
    // watch_guest clears stale commands before publishing approval.
    until(
        || matches!(*guest.status.lock().unwrap(), Access::Allowed(_)),
        &active,
    );
    let id = host.room.lock().unwrap().peers[0].id;
    guest.send(Command::Request);
    until(|| host.room.lock().unwrap().peers[0].request, &active);
    host.room.lock().unwrap().decide(
        id,
        Access::Allowed(Grant {
            mouse: true,
            ..Default::default()
        }),
    );
    let epoch = until_grant(&guest, &active);

    {
        let mut room = host.room.lock().unwrap();
        room.device.simulate_local_input();
        assert!(!room.remote_turn(id));
        assert_eq!(room.controller(), Some(id));
    }
    until(
        || matches!(*guest.status.lock().unwrap(), Access::Allowed(g) if g.mouse && g.epoch != epoch),
        &active,
    );
    let epoch = until_grant(&guest, &active);

    // Far more than 800 events a second, with clicks mixed in, for 1.5 s.
    let start = Instant::now();
    let mut sent = 0u64;
    while start.elapsed() < Duration::from_millis(1500) {
        for i in 0..200u16 {
            guest.send(Command::Input(epoch, Action::Move(i * 300, i * 300)));
            sent += 1;
        }
        guest.send(Command::Input(epoch, Action::Button(0, true, 1, 1)));
        guest.send(Command::Input(epoch, Action::Button(0, false, 1, 1)));
        thread::sleep(Duration::from_millis(5));
    }
    // The viewer stayed connected and still holds its grant.
    for l in &active {
        assert!(!l.done(), "sessão caiu: {:?}", l.failure.lock().unwrap());
    }
    assert_eq!(host.room.lock().unwrap().peers.len(), 1);
    assert!(matches!(*guest.status.lock().unwrap(), Access::Allowed(g) if g.mouse));
    eprintln!("{sent} eventos enviados em 1,5 s sem derrubar a sessão");
    host.end();
    Ok(())
}

fn until_grant(guest: &Live, active: &[&Live]) -> u64 {
    until(
        || matches!(*guest.status.lock().unwrap(), Access::Allowed(g) if g.mouse),
        active,
    );
    match *guest.status.lock().unwrap() {
        Access::Allowed(g) => g.epoch,
        _ => unreachable!(),
    }
}

/// The second quality: a capable room gets a full 1080p stream and a reduced
/// 720p one at the same time, both decodable, the light one much smaller.
/// (Per-viewer assignment of five fast and one slow needs two machines or a
/// per-connection bandwidth cap; the choice logic is covered in net::ladder.)
#[test]
fn two_qualities_are_produced_and_decode() -> anyhow::Result<()> {
    use crate::{
        broadcaster::Broadcaster,
        codec::{Codec, Media},
    };
    let _media = Media::start()?;
    let ctx = egui::Context::default();
    let f = Format {
        w: 1920,
        h: 1080,
        fps: 60,
        mbps: 18,
    };
    let host = Live::new(&ctx, vec![]);
    let mut out = Broadcaster::new(&host, f);
    let mut main_rx = host.main.video.subscribe();
    let mut light_rx = host.light.video.subscribe();

    let mut decoders: [Option<(Format, Codec)>; 2] = [None, None];
    let mut seen = [(0u32, 0usize), (0, 0)]; // (frames at expected height, bytes)
    let mut pixels = vec![0u8; (f.w * f.h * 4) as usize];
    let start = Instant::now();
    let mut n = 0usize;
    while start.elapsed() < Duration::from_secs(3) {
        n += 1;
        // A moving bar keeps the scene non-static so both encoders emit.
        for (y, row) in pixels.chunks_exact_mut(f.w as usize * 4).enumerate() {
            let bar = (n * 11 + y / 4) % f.w as usize;
            for (x, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let v = if x.abs_diff(bar) < 40 {
                    230
                } else {
                    (x + y) as u8
                };
                *p = [v, v / 2, 255 - v, 255];
            }
        }
        out.sync(&host)?;
        out.push(&host, &pixels, true)?;
        for (i, rx) in [&mut main_rx, &mut light_rx].into_iter().enumerate() {
            while let Ok(p) = rx.try_recv() {
                let same = matches!(&decoders[i], Some((g, _)) if *g == p.format);
                if !same {
                    if !p.idr {
                        continue;
                    }
                    decoders[i] = Some((p.format, Codec::decoder_of(p.format, p.kind)?));
                }
                let (_, dec) = decoders[i].as_mut().unwrap();
                if let Some(image) = dec.decode(&p.data, true)? {
                    let expected = if i == 0 { 1080 } else { 720 };
                    if image.size[1] == expected {
                        seen[i].0 += 1;
                    }
                    seen[i].1 += p.data.len();
                }
            }
        }
        thread::sleep(Duration::from_millis(5));
    }
    host.end();
    eprintln!(
        "principal: {} quadros 1080p, {} KiB · leve: {} quadros 720p, {} KiB",
        seen[0].0,
        seen[0].1 / 1024,
        seen[1].0,
        seen[1].1 / 1024
    );
    assert!(seen[0].0 >= 30, "principal entregou {} quadros", seen[0].0);
    assert!(seen[1].0 >= 15, "leve entregou {} quadros", seen[1].0);
    // The light stream carries far fewer bytes per frame.
    assert!(seen[1].1 * seen[0].0 as usize <= seen[0].1 * seen[1].0 as usize);
    Ok(())
}
