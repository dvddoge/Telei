use super::{
    audio::{Source, Track},
    capture,
    codec::Format,
    control::Grant,
    session::*,
};
use eframe::egui;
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
    assert_eq!(host.sound.receiver_count() + host.video.receiver_count(), 0);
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
    assert_eq!(host.room.lock().unwrap().peers[0].status(), Access::Pending);
    let start = Instant::now();
    decide(Grant::default());
    until(|| guest.frame.lock().unwrap().is_some(), &[&host, &guest]);
    eprintln!(
        "Primeiro quadro {w}×{h} depois do aceite: {:?} · {}",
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
    decide(grant);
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
