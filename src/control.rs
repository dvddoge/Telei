//! Host-side enforcement. Permissions expire with a peer and are checked for every event.
use crate::capture::Display;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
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
fn move_to(d: Display, x: u16, y: u16) -> bool {
    let project = |v: u16, n: u32| (v as u64 * (n - 1) as u64 / 65535) as i32;
    let point = POINT {
        x: d.x + project(x, d.w),
        y: d.y + project(y, d.h),
    };
    unsafe {
        if own_window(WindowFromPoint(point)) {
            return false;
        }
        SetCursorPos(point.x, point.y).is_ok()
    }
}
impl Device {
    pub fn release(&mut self) {
        for k in std::mem::take(&mut self.keys) {
            key(k, false);
        }
        for b in std::mem::take(&mut self.buttons) {
            button(b, false);
        }
    }
    pub fn apply(&mut self, screen: Display, grant: Grant, epoch: u64, action: Action) {
        if epoch != grant.epoch || !grant.allows(&action) {
            return;
        }
        match action {
            Action::Reset => self.release(),
            Action::Move(x, y) => {
                move_to(screen, x, y);
            }
            Action::Button(b, down, x, y) => {
                if down {
                    if move_to(screen, x, y) && !self.buttons.contains(&b) && button(b, true) {
                        self.buttons.insert(b);
                    }
                } else if self.buttons.remove(&b) {
                    move_to(screen, x, y);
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
