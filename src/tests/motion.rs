//! End-to-end WGC test. Only capture the window owned by the child test,
//! never the desktop, audio or other applications.
use super::*;
use std::{
    io::Read,
    process::{Command as Process, Stdio},
};

fn fixture() -> anyhow::Result<()> {
    use windows::{
        Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
        core::{PCWSTR, w},
    };
    let title: Vec<u16> = format!("Telei Motion {}\0", std::process::id())
        .encode_utf16()
        .collect();
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let _ = std::io::stdin().read_exact(&mut [0]);
        let _ = tx.send(());
    });
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            w!("STATIC"),
            PCWSTR(title.as_ptr()),
            WS_POPUP | WINDOW_STYLE(4),
            0,
            0,
            1920,
            1080,
            None,
            None,
            None,
            None,
        )?;
        SetWindowPos(
            hwnd,
            Some(HWND_BOTTOM),
            0,
            0,
            1920,
            1080,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )?;
        let dc = GetDC(Some(hwnd));
        let dark = CreateSolidBrush(COLORREF(0x301814));
        let light = CreateSolidBrush(COLORREF(0xf0c0b0));
        let start = Instant::now();
        let mut msg = MSG::default();
        let mut sequence = 0;
        while start.elapsed() < Duration::from_secs(45) && rx.try_recv().is_err() {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            let x = sequence * 5 % 1760;
            FillRect(
                dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                },
                dark,
            );
            FillRect(
                dc,
                &RECT {
                    left: x,
                    top: 80,
                    right: x + 160,
                    bottom: 1020,
                },
                light,
            );
            for bit in 0..16 {
                let left = 32 + bit * 32;
                FillRect(
                    dc,
                    &RECT {
                        left,
                        top: 16,
                        right: left + 32,
                        bottom: 48,
                    },
                    if sequence & (1 << bit) != 0 {
                        light
                    } else {
                        dark
                    },
                );
            }
            let _ = GdiFlush();
            sequence += 1;
            thread::sleep(Duration::from_millis(7));
        }
        let _ = ReleaseDC(Some(hwnd), dc);
        let _ = DeleteObject(dark.into());
        let _ = DeleteObject(light.into());
        DestroyWindow(hwnd)?;
    }
    Ok(())
}

#[test]
#[ignore = "Interactive Windows, moving test window only, localhost without audio"]
fn moving_window() -> anyhow::Result<()> {
    assert!(crate::LOCAL_TEST);
    if std::env::var_os("TELEI_MOTION_WINDOW").is_some() {
        return fixture();
    }
    let mut child = Process::new(std::env::current_exe()?)
        .args(["--ignored", "--exact", "tests::motion::moving_window"])
        .env("TELEI_MOTION_WINDOW", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    let title = format!("Telei Motion {}", child.id());
    let target = || {
        capture::targets()
            .into_iter()
            .find(|t| matches!(t,capture::Target::Window(w) if w.title==title))
    };
    until(|| target().is_some(), &[]);
    let source = target().unwrap();
    // Below 1080 the capture has to scale the window.
    let limit = std::env::var("TELEI_ALTURA")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1080);
    let (w, h) = source.dimensions(limit);
    assert_eq!((w, h), (limit * 16 / 9, limit));
    let ctx = egui::Context::default();
    let host = Live::host(
        &ctx,
        source,
        Format {
            w,
            h,
            fps: 60,
            mbps: 18,
        },
        vec![],
        false,
        crate::session::Profile::default(),
    );
    until(|| !host.invite.lock().unwrap().is_empty(), &[&host]);
    let mut guests = Vec::new();
    let count = std::env::var("TELEI_VIEWERS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(6usize)
        .clamp(1, 6);
    let ticket = host.invite.lock().unwrap().clone();
    for i in 0..count {
        guests.push(Live::join(&ctx, &ticket, format!("Local {i}"))?);
    }
    until(|| host.room.lock().unwrap().peers.len() == count, &[&host]);
    assert!(
        host.room
            .lock()
            .unwrap()
            .peers
            .iter()
            .all(|p| !p.rights().any())
    );
    until(
        || guests.iter().all(|g| g.frame.lock().unwrap().is_some()),
        &[&host],
    );
    thread::sleep(Duration::from_secs(2));
    let mut last = vec![None; count];
    let mut frames = vec![0; count];
    // Discard the sample already queued before starting the timer.
    for g in &guests {
        g.frame.lock().unwrap().take();
    }
    let preview_start = host
        .diagnostics
        .shown
        .load(std::sync::atomic::Ordering::Relaxed);
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(6) {
        for (i, g) in guests.iter().enumerate() {
            if let Some(frame) = g.frame.lock().unwrap().take() {
                let mut n = 0;
                for bit in 0..16 {
                    let at = |v: usize| v * h as usize / 1080;
                    if frame[(at(48 + bit * 32), at(32))].r() > 100 {
                        n |= 1 << bit;
                    }
                }
                if last[i] != Some(n) {
                    last[i] = Some(n);
                    frames[i] += 1;
                }
            }
        }
        thread::sleep(Duration::from_millis(1));
    }
    let elapsed = started.elapsed().as_secs_f64();
    let preview = host
        .diagnostics
        .shown
        .load(std::sync::atomic::Ordering::Relaxed)
        - preview_start;
    eprintln!(
        "Prévia {:.1} fps | captura p50/p95 {:?} ms | codificação p50/p95 {:?} ms",
        preview as f64 / elapsed,
        host.diagnostics.capture.summary(),
        host.diagnostics.encode.summary()
    );
    let fps: Vec<_> = frames.iter().map(|&n| n as f64 / elapsed).collect();
    eprintln!(
        "WGC {h}p: {} | FPS distintos {fps:.1?}",
        host.stats.lock().unwrap()
    );
    host.end();
    for g in &guests {
        g.end();
    }
    let _ = drain_workers(Duration::from_secs(5));
    child.stdin.take();
    assert!(child.wait()?.success());
    assert!(fps.iter().all(|&f| f >= 30.));
    assert!(preview as f64 / elapsed >= 20., "Prévia abaixo de 20 FPS");
    Ok(())
}
