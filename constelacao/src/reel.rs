//! Deterministic local walkthrough. Only the app's own GPU surface is exported.
//! The encoder is started exclusively by the optional --filme command.
use super::*;
use std::{
    io::Write,
    process::{Child, Command, Stdio},
};
const START: usize = 30;
const END: usize = 1650;
const BEATS: &[(usize, f32, f32, bool)] = &[
    (0, 833., 420., false),
    (133, 167., 157., true),
    (209, 529., 384., false),
    (260, 528., 465., false),
    (316, 528., 316., false),
    (380, 176., 203., true),
    (482, 179., 250., true),
    (597, 500., 327., true),
    (701, 790., 759., true),
    (777, 791., 491., true),
    (853, 1003., 657., true),
    (939, 1003., 657., true),
    (1006, 1082., 440., true),
    (1087, 1003., 657., true),
    (1179, 1003., 657., true),
    (1285, 744., 536., true),
    (1355, 866., 401., true),
    (1404, 866., 401., true),
    (1462, 894., 400., true),
    (1542, 812., 600., true),
    (1649, 835., 704., false),
];
pub struct Reel {
    frame: usize,
    written: usize,
    encoder: Child,
}
impl Reel {
    pub fn new(ctx: &Context) -> Self {
        ctx.set_pixels_per_point(1.);
        let mut ffmpeg = Command::new("ffmpeg");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            ffmpeg.creation_flags(0x08000000);
        }
        let encoder = ffmpeg
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-s",
                "1320x820",
                "-r",
                "60",
                "-i",
                "pipe:0",
                "-an",
                "-c:v",
                "libx264",
                "-threads",
                "6",
                "-crf",
                "16",
                "-preset",
                "veryfast",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                "-y",
                "Constelacao-02.mp4",
            ])
            .stdin(Stdio::piped())
            .spawn()
            .expect("FFmpeg para exportar --filme");
        Self {
            frame: 0,
            written: 0,
            encoder,
        }
    }
    pub fn time(&self) -> f64 {
        self.frame as f64 / 60.
    }
    fn cursor(&self) -> (Pos2, Option<usize>) {
        let n = self.frame.saturating_sub(START);
        let mut at = pos2(BEATS[0].1, BEATS[0].2);
        let mut click = None;
        for &(tick, x, y, button) in BEATS {
            if tick <= n {
                at = pos2(x, y);
                if button {
                    click = Some(n - tick);
                }
            } else {
                let f = 1. - ((tick - n) as f32 / 34.).clamp(0., 1.);
                let s = f * f * (3. - 2. * f);
                at = at.lerp(pos2(x, y), s)
                    + vec2(
                        0.,
                        -0.041 * (x - at.x).abs() * (s * std::f32::consts::PI).sin(),
                    );
                break;
            }
        }
        (at, click)
    }
    pub fn input(&self, raw: &mut RawInput) {
        raw.time = Some(self.time());
        raw.focused = true;
        raw.predicted_dt = 1. / 60.;
        raw.events.retain(|e| matches!(e, Event::Screenshot { .. }));
        let (pos, click) = self.cursor();
        raw.events.push(Event::PointerMoved(pos));
        if matches!(click, Some(0 | 5)) {
            raw.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: click == Some(0),
                modifiers: Modifiers::default(),
            });
        }
        if (START + 1600..=START + 1601).contains(&self.frame) {
            raw.events.push(Event::Key {
                key: Key::F8,
                physical_key: Some(Key::F8),
                pressed: self.frame == START + 1600,
                modifiers: Modifiers::default(),
                repeat: false,
            });
        }
    }
    pub fn finish_frame(&mut self, ctx: &Context, m: &Model) {
        let (at, click) = self.cursor();
        let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("pointer")));
        if let Some(v) = click.filter(|&v| v < 23) {
            let f = v as f32 / 23.;
            p.circle_stroke(at, 10. + 22. * f, Stroke::new(1.8f32, alpha(FG, 1. - f)));
            if v == 8 {
                eprintln!("{} {:?} {:?}", self.frame - START, m.page, m.panel);
            }
        }
        let scale = if click.is_some_and(|x| x < 5) {
            0.83
        } else {
            1.
        };
        let pt = |x, y| at + vec2(x, y) * scale;
        for (origin, c) in [
            (at + vec2(1., 2.), Color32::from_black_alpha(118)),
            (at, FG),
        ] {
            let delta = origin - at;
            p.add(Shape::convex_polygon(
                vec![
                    at + delta,
                    pt(17., 12.) + delta,
                    pt(8., 14.) + delta,
                    pt(2., 21.) + delta,
                ],
                c,
                Stroke::new(1.1f32, BG),
            ));
        }
        if self.frame == 2 {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1320., 820.)))
        }
        if (START..START + END).contains(&self.frame) {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
        }
        ctx.input(|i| {
            for e in &i.events {
                if let Event::Screenshot { image, .. } = e {
                    assert_eq!(image.size, [1320, 820]);
                    let bytes: Vec<_> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
                    self.encoder
                        .stdin
                        .as_mut()
                        .unwrap()
                        .write_all(&bytes)
                        .unwrap();
                    self.written += 1;
                }
            }
        });
        if self.written == END || self.frame > START + END + 180 {
            drop(self.encoder.stdin.take());
            assert!(self.encoder.wait().unwrap().success());
            eprintln!("{} quadros exportados", self.written);
            assert_eq!(self.written, END);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        self.frame += 1;
        ctx.request_repaint();
    }
}
