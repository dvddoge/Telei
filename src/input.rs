use crate::{
    control::{Action, Grant},
    session::{Command, Live},
};
use eframe::egui::*;

// The frame can start between two physical pixels. Snap the outermost
// reachable pixels to the endpoints, even at fractional Windows scaling.
fn coords(frame: Rect, p: Pos2, pixel: f32) -> (u16, u16) {
    let axis = |offset: f32, length: f32| {
        if offset <= pixel {
            0
        } else if offset >= length - pixel {
            u16::MAX
        } else {
            (offset / length * u16::MAX as f32).round() as u16
        }
    };
    (
        axis(p.x - frame.left(), frame.width()),
        axis(p.y - frame.top(), frame.height()),
    )
}

#[test]
fn fractional_frame_reaches_every_corner() {
    let frame = Rect::from_min_size(pos2(40.2, 65.3), vec2(823.5, 463.2));
    for scale in [1., 1.25, 1.5, 2.] {
        let pixel = 1. / scale;
        for (x, u) in [
            (frame.left() + pixel * 0.9, 0),
            (frame.right() - pixel * 0.9, u16::MAX),
        ] {
            for (y, v) in [
                (frame.top() + pixel * 0.9, 0),
                (frame.bottom() - pixel * 0.9, u16::MAX),
            ] {
                assert_eq!(coords(frame, pos2(x, y), pixel), (u, v));
            }
        }
    }
}

/// Forward events only while the viewer has explicitly activated an approved grant.
pub fn forward(ui: &Ui, frame: Rect, l: &Live, g: Grant, modifiers: &mut Modifiers) {
    let send = |a: Action| l.send(Command::Input(g.epoch, a));
    let pixel = 1. / ui.ctx().pixels_per_point();
    let coords = |p| coords(frame, p, pixel);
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
