use crate::{
    control::{Action, Grant},
    session::{Command, Live},
};
use eframe::egui::*;

/// Forward events only while the viewer has explicitly activated an approved grant.
pub fn forward(ui: &Ui, frame: Rect, l: &Live, g: Grant, modifiers: &mut Modifiers) {
    let send = |a: Action| l.send(Command::Input(g.epoch, a));
    let coords = |p: Pos2| {
        let v = (p - frame.min) / frame.size();
        (
            (v.x.clamp(0., 1.) * 65535.) as u16,
            (v.y.clamp(0., 1.) * 65535.) as u16,
        )
    };
    let (events, mods, over) = ui.input(|i| {
        (
            i.events.clone(),
            i.modifiers,
            i.pointer.hover_pos().is_some_and(|p| frame.contains(p)),
        )
    });
    if g.keys {
        for (k, old, now) in [
            (16, modifiers.shift, mods.shift),
            (17, modifiers.ctrl, mods.ctrl),
            (18, modifiers.alt, mods.alt),
        ] {
            if old != now {
                send(Action::Key(k, now));
            }
        }
        *modifiers = mods;
    }
    for e in events {
        match e {
            Event::PointerMoved(pos) if g.mouse && frame.contains(pos) => {
                let (x, y) = coords(pos);
                send(Action::Move(x, y));
            }
            Event::PointerButton {
                pos,
                pressed,
                button,
                ..
            } if g.mouse && (!pressed || frame.contains(pos)) => {
                let (x, y) = coords(pos);
                let id = match button {
                    PointerButton::Primary => 0,
                    PointerButton::Secondary => 1,
                    PointerButton::Middle => 2,
                    _ => continue,
                };
                send(Action::Button(id, pressed, x, y));
            }
            Event::MouseWheel { delta, .. } if over && g.mouse => {
                send(Action::Scroll((delta.y.signum() * 120.) as i16))
            }
            Event::Key { key, pressed, .. } if g.keys && key != Key::Escape => {
                if let Some(k) = crate::control::virtual_key(key) {
                    send(Action::Key(k, pressed));
                }
            }
            _ => (),
        }
    }
}
