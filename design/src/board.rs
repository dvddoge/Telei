//! Design-only drawing surface. Glyphs are outlined to keep exports portable.
use base64::{Engine, engine::general_purpose::STANDARD};
use egui_phosphor::regular as ic;
use resvg::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
use std::fmt::Write;
use ttf_parser::{Face, OutlineBuilder};

pub const W: &str = "#f8f7ff";
pub const DIM: &str = "#aaa6c0";
pub const MUTED: &str = "#9892af";
pub const IRIS: &str = "#bdabff";
pub const MINT: &str = "#69e2c4";
pub const GRAY: &str = "#373347";
pub const DEEP: &str = "#151321";
pub const CTA: &str = "url(#cta)";
pub const B: usize = 0;
pub const R: usize = 1;
pub const M: usize = 2;
pub const H: usize = 3;
pub const MONO: usize = 4;
const ICO: usize = 5;
const FILL: usize = 6;
pub struct Board {
    pub s: String,
    pub fonts: Vec<Face<'static>>,
    pub name: String,
}
struct Outline(String);
impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        write!(self.0, "M{x} {y}").unwrap();
    }
    fn line_to(&mut self, x: f32, y: f32) {
        write!(self.0, "L{x} {y}").unwrap();
    }
    fn quad_to(&mut self, x: f32, y: f32, x2: f32, y2: f32) {
        write!(self.0, "Q{x} {y} {x2} {y2}").unwrap();
    }
    fn curve_to(&mut self, x: f32, y: f32, x1: f32, y1: f32, x2: f32, y2: f32) {
        write!(self.0, "C{x} {y} {x1} {y1} {x2} {y2}").unwrap();
    }
    fn close(&mut self) {
        self.0.push('Z');
    }
}
fn face(file: &str, backup: &str) -> Face<'static> {
    let buf = std::fs::read(file)
        .or_else(|_| std::fs::read(backup))
        .unwrap();
    Face::parse(buf.leak(), 0).unwrap()
}
impl Board {
    pub fn new(name: &str) -> Self {
        let fonts = vec![
            face(
                "C:/Windows/Fonts/Inter-SemiBold.ttf",
                "C:/Windows/Fonts/seguisb.ttf",
            ),
            face(
                "C:/Windows/Fonts/Inter-Regular.ttf",
                "C:/Windows/Fonts/segoeui.ttf",
            ),
            face(
                "C:/Windows/Fonts/Inter-Medium.ttf",
                "C:/Windows/Fonts/seguisb.ttf",
            ),
            face(
                "../../fonts/AlbertSans-Bold.ttf",
                "C:/Windows/Fonts/segoeuib.ttf",
            ),
            face(
                "C:/Windows/Fonts/consola.ttf",
                "C:/Windows/Fonts/CascadiaMono.ttf",
            ),
            Face::parse(egui_phosphor::Variant::Regular.font_bytes(), 0).unwrap(),
            Face::parse(egui_phosphor::Variant::Fill.font_bytes(), 0).unwrap(),
        ];
        let mut b = Self {
            s: String::new(),
            fonts,
            name: name.into(),
        };
        b.raw(r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1440" height="900" viewBox="0 0 1440 900">
    <defs>
    <linearGradient id="cta" x1="0" y1="0" x2=".92" y2=".4"><stop stop-color="#976bff"/><stop offset=".44" stop-color="#7c4bea"/><stop offset="1" stop-color="#6731de"/></linearGradient>
    <linearGradient id="border" x1=".1" y1="0" x2=".55" y2="1"><stop stop-color="#ffffff" stop-opacity=".27"/><stop offset=".45" stop-color="#d6c6ff" stop-opacity=".1"/><stop offset="1" stop-color="#c5b9ff" stop-opacity=".14"/></linearGradient>
    <linearGradient id="panel" x1="0" y1="0" x2=".32" y2="1"><stop stop-color="#252139"/><stop offset="1" stop-color="#171422"/></linearGradient>
    <linearGradient id="violet" x1="0" y1="1" x2=".55" y2="0"><stop stop-color="#6836df"/><stop offset=".58" stop-color="#a27bff"/><stop offset="1" stop-color="#e7dbff"/></linearGradient>
    <linearGradient id="keys" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#393449"/><stop offset="1" stop-color="#242130"/></linearGradient>
    <radialGradient id="lit"><stop stop-color="#8857ff" stop-opacity=".48"/><stop offset="1" stop-color="#641bff" stop-opacity="0"/></radialGradient>
    <radialGradient id="sh"><stop stop-color="#04020a" stop-opacity=".9"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient>
    <linearGradient id="meter"><stop stop-color="#784bff"/><stop offset=".68" stop-color="#bd9bff"/><stop offset="1" stop-color="#f9c6ff"/></linearGradient>
    <linearGradient id="darken" x1="0" x2="0" y1="0" y2="1"><stop stop-color="#080713" stop-opacity="0"/><stop offset="1" stop-color="#07060e" stop-opacity=".8"/></linearGradient>
    </defs>"##);
        b
    }
    pub fn raw(&mut self, v: &str) {
        self.s.push_str(v);
    }
    pub fn group(&mut self, attrs: &str) {
        self.raw(&format!("<g {attrs}>"));
    }
    pub fn end(&mut self) {
        self.raw("</g>");
    }
    pub fn fade(&mut self, a: f32) {
        self.group(&format!("opacity='{a}'"));
    }
    pub fn clip(&mut self, id: &str, x: i32, y: i32, w: i32, h: i32, r: i32) {
        self.raw(&format!("<defs><clipPath id='{id}'><rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{r}'/></clipPath></defs><g clip-path='url(#{id})'>"));
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: &str) {
        self.raw(&format!(
            "<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{r}' fill='{c}'/>"
        ))
    }
    pub fn stroke(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: &str, s: f32) {
        self.raw(&format!("<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{r}' stroke-width='{s}' stroke='{c}' fill='none'/>"))
    }
    pub fn boxy(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: &str, border: &str) {
        self.rect(x, y, w, h, r, c);
        self.stroke(x, y, w, h, r, border, 1.);
    }
    pub fn dot(&mut self, x: i32, y: i32, r: i32, c: &str) {
        self.ellipse(x, y, r, r, c);
    }
    pub fn ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, c: &str) {
        self.raw(&format!(
            "<ellipse cx='{x}' cy='{y}' rx='{rx}' ry='{ry}' fill='{c}'/>"
        ))
    }
    pub fn line(&mut self, x: i32, y: i32, x1: i32, y1: i32, c: &str, w: f32) {
        self.raw(&format!(
            "<path d='M{x} {y} L{x1} {y1}' stroke='{c}' stroke-width='{w}' stroke-linecap='round'/>"
        ));
    }
    pub fn path(&mut self, d: &str, c: &str) {
        self.raw(&format!("<path d='{d}' fill='{c}'/>"));
    }
    pub fn art(&mut self, file: &str, x: i32, y: i32, w: i32, h: i32) {
        let data = STANDARD.encode(std::fs::read(format!("cache/{file}.png")).unwrap());
        write!(self.s,"<image x='{x}' y='{y}' width='{w}' height='{h}' xlink:href='data:image/png;base64,{data}' preserveAspectRatio='xMidYMid slice'/>").unwrap();
    }
    pub fn label(
        &mut self,
        x: i32,
        y: i32,
        sz: i32,
        font: usize,
        t: &str,
        c: &str,
        track: f32,
        anchor: f32,
    ) -> i32 {
        let f = &self.fonts[font];
        let scale = sz as f32 / f.units_per_em() as f32;
        let mut parts = String::new();
        let mut w = 0.;
        for ch in t.chars() {
            let g = f
                .glyph_index(ch)
                .unwrap_or_else(|| panic!("font {font}: missing '{ch}'"));
            let mut d = Outline(String::new());
            if f.outline_glyph(g, &mut d).is_some() {
                write!(parts, "<path transform='translate({w} 0)' d='{}'/>", d.0).unwrap();
            }
            w += f.glyph_hor_advance(g).unwrap() as f32 + track / scale;
        }
        let width = w * scale - track;
        let left = x as f32 - width * anchor;
        let base = y as f32
            + f.capital_height()
                .unwrap_or((f.units_per_em() as f32 * 0.7) as i16) as f32
                * scale
                * 0.5;
        write!(
            self.s,
            "<g fill='{c}' transform='translate({left} {base}) scale({scale} -{scale})'>{parts}</g>"
        )
        .unwrap();
        width.round() as i32
    }
    pub fn txt(&mut self, x: i32, y: i32, sz: i32, f: usize, t: &str, c: &str) {
        self.label(x, y, sz, f, t, c, if sz > 24 { -1.2 } else { -0.23 }, 0.);
    }
    pub fn mid(&mut self, x: i32, y: i32, sz: i32, f: usize, t: &str, c: &str) {
        self.label(x, y, sz, f, t, c, -0.28, 0.5);
    }
    pub fn right(&mut self, x: i32, y: i32, sz: i32, f: usize, t: &str, c: &str) {
        self.label(x, y, sz, f, t, c, -0.2, 1.);
    }
    pub fn cap(&mut self, x: i32, y: i32, sz: i32, t: &str, c: &str) {
        self.label(x, y, sz, B, t, c, 1.55, 0.);
    }
    pub fn icon(&mut self, x: i32, y: i32, sz: i32, s: &str, c: &str) {
        self.symbol(x, y, sz, s, c, ICO);
    }
    pub fn filled(&mut self, x: i32, y: i32, sz: i32, s: &str, c: &str) {
        self.symbol(x, y, sz, s, c, FILL);
    }
    fn symbol(&mut self, x: i32, y: i32, sz: i32, s: &str, c: &str, font: usize) {
        let f = &self.fonts[font];
        let scale = sz as f32 / f.units_per_em() as f32;
        let g = f.glyph_index(s.chars().next().unwrap()).unwrap();
        let mut d = Outline(String::new());
        let bb = f.outline_glyph(g, &mut d).unwrap();
        let lx = x as f32 - (bb.x_max + bb.x_min) as f32 * 0.5 * scale;
        let ly = y as f32 + (bb.y_max + bb.y_min) as f32 * 0.5 * scale;
        write!(
            self.s,
            "<path fill='{c}' transform='translate({lx} {ly}) scale({scale} -{scale})' d='{}'/>",
            d.0
        )
        .unwrap();
    }
    pub fn mark(&mut self, x: i32, y: i32, scale: f32) {
        self.group(&format!("transform='translate({x} {y}) scale({scale})'"));
        self.path("M0 -6 L12 -6 L7 8 L-1 8 Q-5 8 -4 4Z", "#9062ff");
        self.path(
            "M15 -12 Q16 -16 21 -16 H29 L19 12 Q18 16 13 16 H5Z",
            "url(#violet)",
        );
        self.path("M31 -12 H39 Q43 -12 41 -8 L37 3 H26Z", "#d7c9ff");
        self.end();
    }
    pub fn logo(&mut self, x: i32, y: i32) {
        self.mark(x + 3, y, 0.94);
        self.label(x + 53, y - 1, 36, H, "telei", W, -1.95, 0.);
    }
    pub fn toggle(&mut self, x: i32, y: i32, on: bool) {
        self.boxy(
            x - 21,
            y - 12,
            42,
            24,
            12,
            if on { "#8856fa" } else { "#383449" },
            if on { "#b191ff" } else { "#504961" },
        );
        self.dot(
            x + if on { 9 } else { -9 },
            y,
            8,
            if on { W } else { "#aaa5bc" },
        );
    }
    pub fn launch(&mut self, x: i32, y: i32, w: i32, h: i32, round: i32) {
        self.ellipse(x + w / 2, y + h - 5, w * 2 / 3, 55, "url(#lit)");
        self.boxy(x, y, w, h, round, CTA, "#ad90ff");
        self.fade(0.55);
        self.line(x + round, y + 1, x + w - round, y + 1, "#ddccff", 1.);
        self.end();
        self.icon(x + w / 2 - 89, y + h / 2, 26, ic::BROADCAST, W);
        self.mid(x + w / 2 + 19, y + h / 2, 18, B, "Iniciar transmissão", W);
    }
    pub fn avatar(&mut self, x: i32, y: i32, size: i32, id: usize) {
        let (light, dark, eyes) = [
            ("#e0ccff", "#764add", "#cabeff"),
            ("#ffd9c3", "#e66572", "#ffbf88"),
            ("#9af6fa", "#267fba", "#99f6ff"),
            ("#ffefd5", "#f29c41", "#fdd486"),
            ("#ffbdeb", "#bf54b5", "#e2e5ff"),
        ][id % 5];
        let k = format!("av{x}_{y}_{id}");
        self.raw(&format!("<defs><linearGradient id='{k}' x1='.22' y1='0' x2='.65' y2='1'><stop stop-color='{light}'/><stop offset='1' stop-color='{dark}'/></linearGradient><clipPath id='c{k}'><circle r='50'/></clipPath></defs>"));
        self.group(&format!(
            "transform='translate({x} {y}) scale({})'",
            size as f32 / 100.
        ));
        self.group(&format!("clip-path='url(#c{k})'"));
        self.dot(0, 0, 50, &format!("url(#{k})"));
        self.group(&format!(
            "transform='rotate({})'",
            [10, -9, 7, -12, 0][id % 5]
        ));
        self.ellipse(0, 50, 35, 24, "#1b142e");
        self.ellipse(3, 49, 22, 18, light);
        if id % 2 == 1 {
            self.path("M-27 -9Q-45 -56 -7 -24 L11 -22 Q45 -58 27 -1Z", "#221735");
            self.path("M-26 -13L-29 -32 L-12 -20 M15 -22L29 -34 L25 -13", light);
        } else {
            self.line(12, -24, 17, -36, "#37235b", 4.);
            self.dot(17, -37, 5, light);
        }
        self.dot(0, 4, 35, "#221934");
        self.dot(1, 3, 32, &format!("url(#{k})"));
        self.path("M-22 -14 Q-2 -36 21 -15 Q-2 -27 -22 -14", W);
        self.boxy(-23, -9, 54, 36, 17, "#1b112c", "#59437a");
        self.rect(-9, 2, 7, 14, 4, eyes);
        self.rect(14, 2, 7, 14, 4, eyes);
        self.path("M-17 -2Q0 -10 20 -5 Q-4 -3 -16 8Z", "#59477e");
        self.ellipse(-30, 8, 8, 13, dark);
        self.line(-31, 2, -31, 11, light, 4.);
        self.end();
        self.end();
        self.end();
    }
    pub fn export(mut self) {
        self.raw("</svg>");
        let tree = resvg::usvg::Tree::from_str(&self.s, &resvg::usvg::Options::default()).unwrap();
        let mut pix = Pixmap::new(2880, 1800).unwrap();
        resvg::render(&tree, Transform::from_scale(2., 2.), &mut pix.as_mut());
        pix.save_png(format!("{}.png", self.name)).unwrap();
        pixmap_down(&pix, &format!("cache/{}.png", self.name), 1440);
        std::fs::write(format!("{}.svg", self.name), self.s).unwrap();
    }
}
pub fn pixmap_down(pic: &Pixmap, file: &str, w: u32) {
    let scale = w as f32 / pic.width() as f32;
    let mut small = Pixmap::new(w, (pic.height() as f32 * scale).round() as u32).unwrap();
    small.draw_pixmap(
        0,
        0,
        pic.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bicubic,
            ..Default::default()
        },
        Transform::from_scale(scale, scale),
        None,
    );
    small.save_png(file).unwrap();
}
