//! A second process owns a blank white window. Test only that window, never
//! select an unrelated app, and keep all frames in memory.
use super::*;
use std::{
    io::{Read, Write},
    process::{Command as Process, Stdio},
    thread,
};
use windows::{
    Win32::UI::WindowsAndMessaging::*,
    core::{PCWSTR, w},
};

fn fixture() {
    let title: Vec<u16> = format!("Telei QA {}\0", std::process::id())
        .encode_utf16()
        .collect();
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut byte = [0];
        while std::io::stdin().read_exact(&mut byte).is_ok() {
            if tx.send(byte[0]).is_err() {
                break;
            }
        }
    });
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            w!("STATIC"),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE | WINDOW_STYLE(6), // SS_WHITERECT
            40,
            40,
            640,
            360,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let start = Instant::now();
        let mut msg = MSG::default();
        while start.elapsed().as_secs() < 60 {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            match rx.try_recv() {
                Ok(b'r') => MoveWindow(hwnd, 80, 80, 320, 480, true).unwrap(),
                Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    thread::sleep(Duration::from_millis(10))
                }
            }
        }
        DestroyWindow(hwnd).unwrap();
    }
}

#[test]
#[ignore = "Windows interativo. Abre uma janela de teste branca temporária, sem rede externa."]
fn window_broadcast() {
    run_broadcast(false)
}

#[test]
#[ignore = "Windows interativo. Usa apenas a janela sintética e WebRTC local."]
fn window_preset_publish() {
    run_broadcast(true)
}

fn run_broadcast(quick: bool) {
    const { assert!(telei::LOCAL_TEST) };
    if std::env::var_os("TELEI_WINDOW_FIXTURE").is_some() {
        fixture();
        return;
    }
    let mut child = Process::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "bridge::window_test::window_broadcast",
        ])
        .env("TELEI_WINDOW_FIXTURE", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let title = format!("Telei QA {}", child.id());
    let ctx = Context::default();
    let ((mut host, mut h), (mut viewer, mut v)) = (tests::room(), tests::room());
    macro_rules! wait_for {
        ($cond:expr) => {{
            let now = Instant::now();
            while !$cond {
                assert!(
                    host.failure.is_empty()
                        && viewer.screens.iter().all(|s| s.failure.is_empty())
                        && now.elapsed() < Duration::from_secs(10),
                    "{} · {}",
                    stringify!($cond),
                    host.failure
                );
                thread::sleep(Duration::from_millis(20));
            }
        }};
    }
    host.dispatch(&ctx, &mut h, Action::Open(Panel::Source));
    let selected = |b: &Bridge| {
        b.targets
            .iter()
            .position(|t| matches!(t,Target::Window(w) if w.title==title))
    };
    wait_for!({
        host.refresh(&mut h);
        selected(&host).is_some()
    });
    host.dispatch(&ctx, &mut h, Action::Track(0));
    host.dispatch(&ctx, &mut h, Action::ChooseSource(selected(&host).unwrap()));
    assert!(h.studio.tracks.iter().all(|t| !t.on));
    host.refresh(&mut h);
    assert_eq!(selected(&host), Some(h.studio.source));
    if quick {
        host.dispatch(&ctx, &mut h, Action::PublishPreset);
        assert!(h.live.is_some() && h.panel.is_none());
    } else {
        wait_for!({
            host.poll(&ctx, &mut h);
            host.ready()
        });
        let preview = host.session.as_ref().unwrap().live.clone();
        assert!(preview.invite.lock().unwrap().is_empty());
        host.dispatch(&ctx, &mut h, Action::Publish);
        assert!(Arc::ptr_eq(&preview, &host.session.as_ref().unwrap().live));
    }
    assert!(host.view_only && host.active());
    let live = host.session.as_ref().unwrap().live.clone();
    assert!(!live.publish());
    wait_for!(!live.invite.lock().unwrap().is_empty());
    assert_eq!(h.panel, None);
    assert_eq!(h.page, Page::Call);
    // My own picture reaches the center even from a window that never
    // changes, and comes back at once after being hidden.
    for _ in 0..2 {
        assert_eq!(h.mirror(), Mirror::Large);
        host.frame = None;
        let now = Instant::now();
        wait_for!({
            host.poll(&ctx, &mut h);
            host.frame.is_some()
        });
        assert!(
            now.elapsed() < Duration::from_secs(3),
            "{:?}",
            now.elapsed()
        );
        host.dispatch(&ctx, &mut h, Action::Veil);
        host.poll(&ctx, &mut h);
        assert!(h.mirror() == Mirror::Off && host.active());
        thread::sleep(Duration::from_millis(120));
        host.dispatch(&ctx, &mut h, Action::Veil);
    }
    crate::hub::tests::during_call(host.invitation().unwrap(), |route| {
        v.tune(vec![2]);
        v.act(Action::Watch(2));
        viewer.tune(&ctx, &v, &[(2, route)]);
        wait_for!({
            host.poll(&ctx, &mut h);
            viewer.poll(&ctx, &mut v);
            viewer.screens[0].frame.is_some()
        });
        assert!(viewer.screens[0].view_only);
        viewer.dispatch(&ctx, &mut v, Action::Ask);
        assert_eq!(v.guest, Guest::Idle);
        host.dispatch(&ctx, &mut h, Action::Open(Panel::Access(0)));
        assert_ne!(h.panel, Some(Panel::Access(0)));
        let id = host.viewers[0].id;
        {
            let mut room = live.room.lock().unwrap();
            room.decide(
                id,
                Permission::Allowed(Grant {
                    keys: true,
                    mouse: true,
                    epoch: 0,
                }),
            );
        }
        let status = live.room.lock().unwrap().peers[0].status();
        assert_eq!(status, Permission::ViewOnly);
        let guest = viewer.screens[0].live.clone().unwrap();
        let matches_frame = |bars: bool| {
            let Some(frame) = guest.frame.lock().unwrap().take() else {
                return false;
            };
            let [w, h] = frame.size;
            let edge = frame[(w / 8, h / 2)].r();
            frame[(w / 2, h / 2)].r() > 220 && if bars { edge < 32 } else { edge > 220 }
        };
        wait_for!(matches_frame(false));
        // The static fixture produces no repaint events. Keep receiving IDRs
        // past the old ten-second timeout before triggering a resize.
        let quiet = Instant::now();
        while quiet.elapsed() < Duration::from_secs(11) {
            assert!(!live.done() && !guest.done());
            thread::sleep(Duration::from_millis(100));
        }
        guest.frame.lock().unwrap().take();
        wait_for!(matches_frame(false));
        child.stdin.as_mut().unwrap().write_all(b"r").unwrap();
        wait_for!(matches_frame(true));
        child.stdin.take();
        assert!(child.wait().unwrap().success());
        wait_for!(live.done());
        host.poll(&ctx, &mut h);
        assert!(h.live.is_none() && !host.ready());
        host.dispatch(&ctx, &mut h, Action::Open(Panel::Source));
        assert!(host.format(&h.studio).is_none());
        viewer.end_channel(&mut v);
        assert!(viewer.screens.is_empty() && guest.done());
    });
    assert!(telei::session::drain_workers(Duration::from_secs(5)));
}
