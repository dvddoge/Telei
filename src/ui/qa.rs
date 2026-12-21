//! Development-only screenshot harness for the native renderer.
use super::*;
pub struct Review {
    step: usize,
    count: usize,
    save: bool,
}
const SHOTS: [(&str, f32, f32); 10] = [
    ("studio", 1220., 792.),
    ("medium", 954., 740.),
    ("narrow", 740., 820.),
    ("below", 740., 820.),
    ("watch", 1220., 792.),
    ("error", 1220., 792.),
    ("control", 1220., 792.),
    ("size", 1220., 792.),
    ("apps", 1220., 792.),
    ("help", 1220., 792.),
];
impl Review {
    pub fn input(&self, raw: &mut RawInput) {
        let Some(&(name, ..)) = SHOTS.get(self.step) else {
            return;
        };
        let (x, y) = match name {
            "watch" => (674., 36.),
            "error" => (980., 613.),
            "control" => (1012., 555.),
            "size" => (449., 666.),
            "apps" => (927., 460.),
            "help" => (90., 756.),
            "below" => {
                if self.count == 1 {
                    raw.events.push(Event::PointerMoved(pos2(303., 529.)));
                    raw.events.push(Event::MouseWheel {
                        unit: MouseWheelUnit::Point,
                        delta: vec2(0., -780.),
                        modifiers: Modifiers::default(),
                    });
                }
                return;
            }
            _ => return,
        };
        if (3..=5).contains(&self.count) {
            let pos = pos2(x, y);
            raw.events.push(Event::PointerMoved(pos));
            if self.count != 3 {
                raw.events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: self.count == 4,
                    modifiers: Modifiers::default(),
                });
            }
        }
    }
    pub fn new(ctx: &Context) -> Self {
        ctx.set_pixels_per_point(1.);
        Self {
            step: 0,
            count: 0,
            save: false,
        }
    }
}
impl Studio {
    pub(super) fn inspect(&mut self, ctx: &Context) {
        let Some(&(name, w, h)) = SHOTS.get(self.qa.step) else {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        };
        if self.qa.count == 0 {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w, h)));
            self.page = if name == "error" {
                Page::Watch
            } else {
                Page::Studio
            };
            self.dialog = None;
            if name == "error" {
                self.name = "Telei".into();
                self.ticket = "inválido".into();
            }
        }
        self.qa.count += 1;
        if self.qa.count == 32 {
            match name {
                "watch" => assert!(self.page == Page::Watch),
                "control" => assert!(self.dialog == Some(Dialog::Remote)),
                "size" => assert!(self.dialog == Some(Dialog::Size)),
                "error" => assert!(self.dialog == Some(Dialog::Error)),
                "apps" => assert!(self.dialog == Some(Dialog::Apps)),
                "help" => assert!(self.dialog == Some(Dialog::Help)),
                _ => {}
            }
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            self.qa.save = true;
        }
        if self.qa.save
            && let Some(pic) = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            })
        {
            std::fs::create_dir_all("qa").unwrap();
            let buf: Vec<_> = pic.pixels.iter().flat_map(|c| c.to_array()).collect();
            image::save_buffer(
                format!("qa/{name}.png"),
                &buf,
                pic.width() as u32,
                pic.height() as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
            self.qa.step += 1;
            self.qa.count = 0;
            self.qa.save = false;
        }
        ctx.request_repaint();
    }
}
