//! Host-side enforcement. Permissions expire with a peer and are checked for every event.
use crate::capture::Display;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HWND, POINT},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Grant {
    pub mouse: bool,
    pub keys: bool,
    pub epoch: u64,
}
impl Grant {
    pub fn any(self) -> bool {
        self.mouse || self.keys
    }
    pub fn allows(self, action: &Action) -> bool {
        match action {
            Action::Key(k, _) => self.keys && allowed_key(*k),
            Action::Move(..) | Action::Button(0..=2, _, _, _) | Action::Scroll(_) => self.mouse,
            Action::Reset => true,
            _ => false,
        }
    }
}
#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub enum Action {
    Move(u16, u16),
    Button(u8, bool, u16, u16),
    Scroll(i16),
    Key(u16, bool),
    Reset,
}
fn allowed_key(k: u16) -> bool {
    matches!(k,8|9|13|16..=18|27|32..=40|45..=46|48..=57|65..=90|112..=118|120..=123|186..=192|219..=222)
}
pub fn emergency() -> bool {
    unsafe { GetAsyncKeyState(VK_F8.0 as i32) < 0 }
}
fn own_window(window: HWND) -> bool {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut pid));
    }
    pid == 0 || pid == std::process::id()
}
#[derive(Default)]
pub struct Device {
    keys: BTreeSet<u16>,
    buttons: BTreeSet<u8>,
    priority: Priority,
}

#[derive(Default)]
struct Priority {
    stamp: Option<u32>,
    until: Option<Instant>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Turn {
    Remote,
    Local,
    Resume,
}

impl Priority {
    fn observe(&mut self, stamp: Option<u32>, held: bool, now: Instant) -> Turn {
        if stamp.is_none() || stamp != self.stamp || held {
            self.until = Some(now + Duration::from_secs(2));
        }
        self.stamp = stamp;
        match self.until {
            Some(t) if now < t => Turn::Local,
            Some(_) => {
                self.until = None;
                Turn::Resume
            }
            None => Turn::Remote,
        }
    }
}

// Read only the session activity timestamp, never local keystrokes.
fn activity() -> Option<u32> {
    if cfg!(test) {
        return Some(0);
    }
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe { GetLastInputInfo(&mut info).as_bool().then_some(info.dwTime) }
}

#[test]
fn local_activity_extends_pause_and_resumes_once() {
    let mut p = Priority {
        stamp: Some(10),
        until: None,
    };
    let now = Instant::now();
    let at = |s| now + Duration::from_secs(s);
    assert_eq!(p.observe(Some(10), false, now), Turn::Remote);
    assert_eq!(p.observe(Some(11), false, now), Turn::Local);
    assert_eq!(p.observe(Some(12), false, at(1)), Turn::Local);
    assert_eq!(p.observe(Some(12), true, at(3)), Turn::Local);
    assert_eq!(p.observe(Some(12), false, at(4)), Turn::Local);
    assert_eq!(p.observe(Some(12), false, at(5)), Turn::Resume);
    assert_eq!(p.observe(Some(12), false, at(5)), Turn::Remote);
    assert_eq!(p.observe(None, false, at(6)), Turn::Local);
}
fn send(input: INPUT) -> bool {
    // Unit tests check bookkeeping and never touch the real desktop.
    if cfg!(test) {
        return true;
    }
    unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) == 1 }
}
fn key(code: u16, down: bool) -> bool {
    let mut flags = if down {
        KEYBD_EVENT_FLAGS(0)
    } else {
        KEYEVENTF_KEYUP
    };
    if matches!(code, 33..=40 | 45 | 46) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    send(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(code),
                dwFlags: flags,
                ..Default::default()
            },
        },
    })
}
fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32) -> bool {
    send(INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                mouseData: data as u32,
                ..Default::default()
            },
        },
    })
}
fn button(id: u8, down: bool) -> bool {
    let flags = match (id, down) {
        (0, true) => MOUSEEVENTF_LEFTDOWN,
        (0, false) => MOUSEEVENTF_LEFTUP,
        (1, true) => MOUSEEVENTF_RIGHTDOWN,
        (1, false) => MOUSEEVENTF_RIGHTUP,
        (_, true) => MOUSEEVENTF_MIDDLEDOWN,
        (_, false) => MOUSEEVENTF_MIDDLEUP,
    };
    mouse(flags, 0)
}
fn display_point(d: Display, x: u16, y: u16) -> POINT {
    let project = |v: u16, n: u32| ((v as u64 * (n - 1) as u64 + 32767) / 65535) as i32;
    POINT {
        x: d.x + project(x, d.w),
        y: d.y + project(y, d.h),
    }
}

#[test]
fn remote_mouse_reaches_secondary_monitor_edges() {
    let d = Display {
        handle: 0,
        x: -2560,
        y: -100,
        w: 2560,
        h: 1440,
    };
    for (x, px) in [(0, -2560), (32768, -1280), (u16::MAX, -1)] {
        for (y, py) in [(0, -100), (32768, 620), (u16::MAX, 1339)] {
            let p = display_point(d, x, y);
            assert_eq!((p.x, p.y), (px, py));
        }
    }
}

fn move_to(d: Display, x: u16, y: u16, hover_only: bool) -> bool {
    let point = display_point(d, x, y);
    unsafe {
        // Telei may cover most of the monitor while excluded from capture.
        // Only an unpressed pointer may cross it, never clicks or drags.
        if !hover_only && own_window(WindowFromPoint(point)) {
            return false;
        }
        SetCursorPos(point.x, point.y).is_ok()
    }
}
impl Device {
    #[cfg(test)]
    pub(crate) fn simulate_local_input(&mut self) {
        self.priority.observe(Some(1), false, Instant::now());
    }

    pub(crate) fn begin(&mut self) {
        self.priority = Priority {
            stamp: activity(),
            until: None,
        };
    }

    pub(crate) fn turn(&mut self) -> Turn {
        let held = !cfg!(test)
            && self.priority.until.is_some()
            && [
                VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN,
            ]
            .iter()
            .any(|v| unsafe { GetAsyncKeyState(v.0 as i32) < 0 });
        let turn = self.priority.observe(activity(), held, Instant::now());
        if turn == Turn::Local && (!self.keys.is_empty() || !self.buttons.is_empty()) {
            self.release();
        }
        turn
    }

    pub fn release(&mut self) {
        for k in std::mem::take(&mut self.keys) {
            key(k, false);
        }
        for b in std::mem::take(&mut self.buttons) {
            button(b, false);
        }
    }
    pub(crate) fn apply(&mut self, screen: Display, grant: Grant, epoch: u64, action: Action) {
        if epoch != grant.epoch || !grant.allows(&action) {
            return;
        }
        match action {
            Action::Reset => self.release(),
            Action::Move(x, y) => {
                move_to(screen, x, y, self.buttons.is_empty());
            }
            Action::Button(b, down, x, y) => {
                if down {
                    if move_to(screen, x, y, false) && !self.buttons.contains(&b) && button(b, true)
                    {
                        self.buttons.insert(b);
                    }
                } else if self.buttons.remove(&b) {
                    move_to(screen, x, y, false);
                    button(b, false);
                }
            }
            Action::Scroll(delta) => {
                let mut p = POINT::default();
                unsafe {
                    if GetCursorPos(&mut p).is_ok()
                        && !own_window(WindowFromPoint(p))
                        && p.x >= screen.x
                        && p.y >= screen.y
                        && p.x < screen.x + screen.w as i32
                        && p.y < screen.y + screen.h as i32
                    {
                        mouse(MOUSEEVENTF_WHEEL, delta.clamp(-600, 600) as i32);
                    }
                }
            }
            Action::Key(k, down) => {
                if down {
                    if !own_window(unsafe { GetForegroundWindow() }) && key(k, true) {
                        self.keys.insert(k);
                    }
                } else if self.keys.remove(&k) {
                    key(k, false);
                }
            }
        }
        // SendInput also changes the Windows session timestamp.
        self.priority.stamp = activity();
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        self.release();
    }
}
#[test]
fn separate_capabilities() {
    let mouse = Grant {
        mouse: true,
        ..Default::default()
    };
    let keys = Grant {
        keys: true,
        ..Default::default()
    };
    assert!(!mouse.allows(&Action::Key(65, true)) && !keys.allows(&Action::Move(10, 10)));
    assert!(!keys.allows(&Action::Key(VK_F8.0, true)));
    assert!(!mouse.allows(&Action::Button(3, true, 0, 0)));
    assert!(keys.allows(&Action::Key(65, true)) && mouse.allows(&Action::Move(0, 65535)));
}

pub fn virtual_key(k: eframe::egui::Key) -> Option<u16> {
    use eframe::egui::Key::*;
    Some(match k {
        ArrowLeft => 37,
        ArrowRight => 39,
        ArrowUp => 38,
        ArrowDown => 40,
        Escape => 27,
        Tab => 9,
        Backspace => 8,
        Enter => 13,
        Space => 32,
        Insert => 45,
        Delete => 46,
        Home => 36,
        End => 35,
        PageUp => 33,
        PageDown => 34,
        Minus => 189,
        Equals => 187,
        Comma => 188,
        Period => 190,
        Semicolon => 186,
        Slash => 191,
        Backtick => 192,
        OpenBracket => 219,
        Backslash => 220,
        CloseBracket => 221,
        Quote => 222,
        _ => {
            let s = k.name();
            if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() {
                s.as_bytes()[0].to_ascii_uppercase() as u16
            } else {
                let n = s
                    .strip_prefix('F')
                    .and_then(|s| s.parse::<u16>().ok())
                    .filter(|n| *n <= 12 && *n != 8)?;
                111 + n
            }
        }
    })
}
