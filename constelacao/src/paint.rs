//! Letters, colors and the few controls shared by every screen. The picture is
//! the interface. Controls float over it and stay quiet until needed.
use eframe::egui::*;
use egui_phosphor::{Variant, regular as ic};
pub const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub const BG: Color32 = rgb(0x0f0c0f);
pub const SIDE: Color32 = rgb(0x171014);
pub const POP: Color32 = rgb(0x231c20);
pub const FG: Color32 = rgb(0xfbf6f4);
pub const DIM: Color32 = rgb(0xb9adad);
pub const HINT: Color32 = rgb(0x978b8d);
pub const DARK: Color32 = rgb(0x1c1518);
pub const FOCUS: Color32 = rgb(0xffc48f);
pub const SUN: Color32 = rgb(0xffb37a);
pub const MINT: Color32 = rgb(0x7ce7b0);
pub const ROSE: Color32 = rgb(0xff9a9a);
pub const RED: Color32 = rgb(0xe5394e);
pub const CLEAR: Color32 = Color32::TRANSPARENT;
pub const COLORS: [Color32; 6] = [
    rgb(0xc5a1ff),
    rgb(0xff97c8),
    rgb(0x69e6fa),
    rgb(0xffb273),
    rgb(0x93bfff),
    rgb(0xf094ff),
];
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn center(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_center_size(pos2(x, y), vec2(w, h))
}
pub fn alpha(color: Color32, a: f32) -> Color32 {
    color.gamma_multiply(a.clamp(0., 1.))
}
/// Neutral light over any picture.
pub fn white(a: f32) -> Color32 {
    Color32::from_white_alpha((a.clamp(0., 1.) * 255.).round() as u8)
}
pub fn black(a: f32) -> Color32 {
    Color32::from_black_alpha((a.clamp(0., 1.) * 255.).round() as u8)
}
pub fn mix(a: Color32, b: Color32, x: f32) -> Color32 {
    let u = a.to_array();
    let v = b.to_array();
    let f = |i: usize| lerp(u[i] as f32..=v[i] as f32, x.clamp(0., 1.)).round() as u8;
    Color32::from_rgba_premultiplied(f(0), f(1), f(2), f(3))
}
pub fn normal(sz: f32) -> FontId {
    FontId::proportional(sz)
}
pub fn font(name: &'static str, sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name(name.into()))
}
pub fn bold(sz: f32) -> FontId {
    font("semibold", sz)
}
pub fn setup(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    let mut fallback = defs.families[&FontFamily::Proportional].clone();
    // Names can use any alphabet, so the Windows face covers what ours lacks.
    let windows = std::env::var("WINDIR").unwrap_or_else(|_| "C:/Windows".into());
    if let Ok(bytes) = std::fs::read(format!("{windows}/Fonts/segoeui.ttf")) {
        defs.font_data
            .insert("segoe".into(), FontData::from_owned(bytes).into());
        fallback.insert(0, "segoe".into());
    }
    let ours: [(&str, &'static [u8], FontFamily); 2] = [
        (
            "regular",
            include_bytes!("../assets/tiktok-500.ttf"),
            FontFamily::Proportional,
        ),
        (
            "semibold",
            include_bytes!("../assets/tiktok-650.ttf"),
            FontFamily::Name("semibold".into()),
        ),
    ];
    for (key, bytes, family) in ours {
        defs.font_data
            .insert(key.into(), FontData::from_static(bytes).into());
        let mut list = fallback.clone();
        list.insert(0, key.into());
        defs.families.insert(family, list);
    }
    for (key, variant) in [("line", Variant::Regular), ("solid", Variant::Fill)] {
        defs.font_data
            .insert(key.into(), variant.font_data().into());
        defs.families
            .insert(FontFamily::Name(key.into()), vec![key.into()]);
    }
    ctx.set_fonts(defs);
    // The hand-painted surfaces stay dark even when Windows switches themes.
    ctx.set_theme(Theme::Dark);
    ctx.style_mut(|s| {
        s.visuals = Visuals::dark();
        s.visuals.override_text_color = Some(FG);
        s.visuals.weak_text_color = Some(DIM);
        s.visuals.hyperlink_color = FOCUS;
        let widgets = &mut s.visuals.widgets;
        for w in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            w.fg_stroke.color = FG;
            w.bg_stroke = Stroke::NONE;
            w.expansion = 0.;
            w.corner_radius = 12.into();
        }
        widgets.noninteractive.bg_stroke = Stroke::new(1f32, white(0.09));
        widgets.inactive.bg_fill = white(0.16);
        widgets.inactive.weak_bg_fill = white(0.1);
        widgets.hovered.bg_fill = white(0.26);
        widgets.hovered.weak_bg_fill = white(0.17);
        widgets.active.bg_fill = white(0.34);
        widgets.active.weak_bg_fill = white(0.22);
        s.visuals.panel_fill = BG;
        s.visuals.extreme_bg_color = white(0.08);
        s.visuals.selection.bg_fill = rgb(0x7a4a2c);
        s.visuals.selection.stroke = Stroke::new(1f32, FG);
        s.visuals.text_cursor.stroke = Stroke::new(2f32, FOCUS);
        s.visuals.window_fill = POP;
        s.visuals.window_stroke = Stroke::new(1f32, white(0.09));
        s.visuals.window_corner_radius = 20.into();
        s.spacing.item_spacing = vec2(0., 0.);
        s.spacing.button_padding = vec2(15., 9.);
        s.spacing.scroll = style::ScrollStyle::thin();
        s.animation_time = 0.15;
        s.text_styles.insert(TextStyle::Body, normal(14.));
        s.text_styles.insert(TextStyle::Button, bold(14.));
    });
}
pub fn text(p: &Painter, x: f32, y: f32, s: impl ToString, f: FontId, c: Color32) -> Rect {
    p.text(pos2(x, y), Align2::LEFT_CENTER, s.to_string(), f, c)
}
pub fn right(p: &Painter, x: f32, y: f32, s: impl ToString, f: FontId, c: Color32) -> Rect {
    p.text(pos2(x, y), Align2::RIGHT_CENTER, s.to_string(), f, c)
}
pub fn mid(p: &Painter, x: f32, y: f32, s: &str, f: FontId, c: Color32) -> Rect {
    p.text(pos2(x, y), Align2::CENTER_CENTER, s, f, c)
}
pub fn width(p: &Painter, s: &str, f: FontId) -> f32 {
    p.layout_no_wrap(s.to_owned(), f, FG).size().x
}
/// One line that ends in an ellipsis. Returns the width it used.
pub fn fit(p: &Painter, x: f32, y: f32, width: f32, s: &str, f: FontId, c: Color32) -> f32 {
    let mut j = text::LayoutJob::simple_singleline(s.to_owned(), f, c);
    j.wrap = text::TextWrapping::truncate_at_width(width.max(1.));
    let g = p.layout_job(j);
    let size = g.size();
    p.galley(pos2(x, y - size.y * 0.5), g, c);
    size.x
}
/// A paragraph from its top edge. Returns the height it used.
pub fn para(p: &Painter, x: f32, y: f32, width: f32, s: &str, sz: f32, c: Color32) -> f32 {
    let mut j = text::LayoutJob::simple(s.to_owned(), normal(sz), c, width.max(1.));
    for section in &mut j.sections {
        section.format.line_height = Some((sz * 1.45).round());
    }
    let g = p.layout_job(j);
    let h = g.size().y;
    p.galley(pos2(x, y), g, c);
    h
}
/// Icons scale as shapes, so an animation never rasterizes new glyph sizes.
fn glyph(p: &Painter, at: Pos2, label: &str, face: &'static str, sz: f32, c: Color32, scale: f32) {
    if c.a() == 0 || label.is_empty() {
        return;
    }
    // The solid drawing of these is a box around the line drawing.
    let boxed = [ic::PLUS, ic::DOTS_THREE, ic::FADERS].contains(&label);
    let face = if boxed { "line" } else { face };
    let g = p.layout_no_wrap(label.to_owned(), font(face, sz), c);
    let mut shape: Shape = epaint::TextShape::new((g.size() * -0.5).to_pos2(), g, c).into();
    shape.transform(emath::TSTransform::new(at.to_vec2(), scale));
    p.add(shape);
}
pub fn icon(p: &Painter, x: f32, y: f32, label: &str, sz: f32, c: Color32) {
    glyph(p, pos2(x, y), label, "line", sz, c, 1.);
}
pub fn solid(p: &Painter, x: f32, y: f32, label: &str, sz: f32, c: Color32) {
    glyph(p, pos2(x, y), label, "solid", sz, c, 1.);
}
/// A play sign whose weight sits exactly on `at`. Glyphs carry their own
/// margins and never land in the middle of a circle.
pub fn triangle(p: &Painter, at: Pos2, height: f32, c: Color32) {
    p.add(Shape::convex_polygon(
        play_sign(at, height),
        c,
        Stroke::NONE,
    ));
}
fn play_sign(at: Pos2, height: f32) -> Vec<Pos2> {
    let rad = height * 0.13;
    let inner = height / 2. - rad;
    // Equal sides, so the middle of the mass is also the middle of the corners.
    let far = inner / (std::f32::consts::TAU / 6.).sin();
    (0..3)
        .flat_map(|k| {
            let turn = std::f32::consts::TAU / 3. * k as f32;
            (0..=6).map(move |j| {
                let a = turn + (j as f32 / 6. - 0.5) * std::f32::consts::TAU / 3.;
                at + Vec2::angled(turn) * far + Vec2::angled(a) * rad
            })
        })
        .collect()
}
#[test]
fn play_sign_is_centered() {
    let at = pos2(40., 30.);
    let points = play_sign(at, 18.);
    let middle = points.iter().fold(Vec2::ZERO, |s, p| s + p.to_vec2()) / points.len() as f32;
    assert!((middle - at.to_vec2()).length() < 0.01);
    let (top, bottom) = points
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
    assert!((bottom - top - 18.).abs() < 0.3 && ((top + bottom) / 2. - at.y).abs() < 0.01);
}
/// Cross-fades two solid icons in the same place.
pub fn swap(p: &Painter, at: Pos2, off: &str, on: &str, t: f32, sz: f32, a: Color32, b: Color32) {
    glyph(p, at, off, "solid", sz, alpha(a, 1. - t), 1. - 0.75 * t);
    glyph(p, at, on, "solid", sz, alpha(b, t), 0.25 + 0.75 * t);
}
pub fn line(p: &Painter, x: f32, y: f32, w: f32) {
    p.hline(x..=x + w, y, Stroke::new(1f32, white(0.09)));
}
pub fn card(p: &Painter, rect: Rect, rad: u8, fill: Color32, stroke: Color32) {
    p.rect(
        rect,
        rad,
        fill,
        Stroke::new(if stroke.a() == 0 { 0f32 } else { 1f32 }, stroke),
        StrokeKind::Inside,
    );
}
pub fn shadow(p: &Painter, rect: Rect, rad: u8, amount: f32) {
    for (y, blur, a) in [(2, 8, 0.22), (18, 56, 0.44)] {
        p.add(
            epaint::Shadow {
                offset: [0, y],
                blur,
                spread: 0,
                color: black(a * amount),
            }
            .as_shape(rect, rad),
        );
    }
}
/// Vertical shading that follows the rounded corners of what it covers.
pub fn shade(p: &Painter, b: Rect, rad: f32, color: impl Fn(f32) -> Color32) {
    if !b.is_positive() {
        return;
    }
    let rad = rad.min(b.height() * 0.5).min(b.width() * 0.5);
    let mut rows = Vec::with_capacity(44);
    if rad > 0. {
        for j in 0..10 {
            let a = j as f32 / 10. * std::f32::consts::FRAC_PI_2;
            rows.push((rad * (1. - a.cos()), rad * (1. - a.sin())));
        }
    }
    let flat = b.height() - 2. * rad;
    for j in 0..=20 {
        rows.push((rad + flat * j as f32 / 20., 0.));
    }
    if rad > 0. {
        for j in 1..=10 {
            let a = j as f32 / 10. * std::f32::consts::FRAC_PI_2;
            rows.push((rad + flat + rad * a.sin(), rad * (1. - a.cos())));
        }
    }
    let mut m = Mesh::default();
    for (n, (y, inset)) in rows.into_iter().enumerate() {
        let c = color(y / b.height());
        m.colored_vertex(pos2(b.left() + inset, b.top() + y), c);
        m.colored_vertex(pos2(b.right() - inset, b.top() + y), c);
        if n > 0 {
            let i = n as u32 * 2;
            m.add_triangle(i - 2, i - 1, i);
            m.add_triangle(i - 1, i + 1, i);
        }
    }
    p.add(Shape::mesh(m));
}
/// Linear interpolation over color stops in ascending order.
pub fn stops(list: &[(f32, Color32)], x: f32) -> Color32 {
    let mut last = list[0];
    for &next in list {
        if x <= next.0 {
            let span = (next.0 - last.0).max(1e-4);
            return mix(last.1, next.1, (x - last.0) / span);
        }
        last = next;
    }
    last.1
}
/// Soft elliptical light. It ends fully transparent at the given radii.
pub fn light(p: &Painter, at: Pos2, radii: Vec2, c: Color32, amount: f32) {
    if amount <= 0.002 {
        return;
    }
    const RINGS: u32 = 12;
    const SIDES: u32 = 56;
    let mut m = Mesh::default();
    m.colored_vertex(at, alpha(c, amount));
    for ring in 1..=RINGS {
        let f = ring as f32 / RINGS as f32;
        let q = 1. - f * f * (3. - 2. * f);
        for j in 0..SIDES {
            let a = j as f32 / SIDES as f32 * std::f32::consts::TAU;
            m.colored_vertex(
                at + vec2(a.cos() * radii.x, a.sin() * radii.y) * f,
                alpha(c, amount * q),
            );
            let n = (j + 1) % SIDES;
            let row = 1 + (ring - 1) * SIDES;
            if ring == 1 {
                m.add_triangle(0, row + j, row + n);
            } else {
                m.add_triangle(row - SIDES + j, row + j, row + n);
                m.add_triangle(row - SIDES + j, row + n, row - SIDES + n);
            }
        }
    }
    p.add(Shape::mesh(m));
}
/// A texture with rounded corners. `uv` crops it.
pub fn picture(p: &Painter, id: TextureId, b: Rect, uv: Rect, rad: f32, tint: Color32) {
    p.add(
        epaint::RectShape::filled(b, CornerRadius::same(rad.clamp(0., 255.) as u8), tint)
            .with_texture(id, uv),
    );
}
/// Crop that covers a rectangle without stretching the source.
pub fn cover(size: Vec2, b: Rect) -> Rect {
    let scale = (b.width() / size.x).max(b.height() / size.y);
    let part = vec2(
        b.width() / (size.x * scale).max(1.),
        b.height() / (size.y * scale).max(1.),
    );
    Rect::from_center_size(pos2(0.5, 0.5), part.min(Vec2::splat(1.)))
}
pub fn contain(size: Vec2, b: Rect) -> Rect {
    let scale = (b.width() / size.x).min(b.height() / size.y);
    Rect::from_center_size(b.center(), size * scale)
}
pub fn wave(p: &Painter, x: f32, y: f32, color: Color32, t: f32, level: f32, scale: f32) {
    if level < 0.02 {
        return;
    }
    for j in 0..4 {
        let f = j as f32;
        let beat = 0.5 + 0.5 * (t * (6.4 + f * 1.3) + f * 1.9).sin();
        let h = (4. + 15. * beat * level.clamp(0.25, 1.)) * scale;
        p.rect_filled(
            center(x + (f - 1.5) * 5.6 * scale, y, 3. * scale, h),
            CornerRadius::same(2),
            alpha(color, level * 4.),
        );
    }
}
/// The brand, without color, so it belongs to any picture behind it.
pub fn mark(p: &Painter, x: f32, y: f32, s: f32) {
    for (points, c) in [
        (
            &[
                (0., -6.),
                (12., -6.),
                (7., 8.),
                (-2., 8.),
                (-4., 7.),
                (-4., 4.),
            ][..],
            Color32::from_gray(158),
        ),
        (
            &[
                (31., -12.),
                (39., -12.),
                (41., -11.),
                (41., -8.),
                (37., 3.),
                (26., 3.),
            ][..],
            Color32::from_gray(220),
        ),
    ] {
        p.add(Shape::convex_polygon(
            points
                .iter()
                .map(|(a, b)| pos2(x + a * s, y + b * s))
                .collect(),
            c,
            Stroke::NONE,
        ));
    }
    let mut m = Mesh::default();
    for (i, (a, b)) in [
        (15., -12.),
        (17., -15.),
        (20., -16.),
        (29., -16.),
        (19., 12.),
        (17., 15.),
        (14., 16.),
        (5., 16.),
    ]
    .into_iter()
    .enumerate()
    {
        m.colored_vertex(
            pos2(x + a * s, y + b * s),
            mix(Color32::WHITE, Color32::from_gray(178), (b + 16.) / 32.),
        );
        if i >= 2 {
            m.add_triangle(0, i as u32 - 1, i as u32);
        }
    }
    p.add(Shape::mesh(m));
}
pub fn window_icon() -> IconData {
    // Use the same multi-resolution icon embedded in the Windows executable.
    let image = image::load_from_memory_with_format(
        include_bytes!("../assets/Telei.ico"),
        image::ImageFormat::Ico,
    )
    .expect("Ícone do Telei inválido")
    .into_rgba8();
    IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    }
}

#[test]
fn windows_icon_is_neutral() {
    let icon = window_icon();
    assert_eq!((icon.width, icon.height), (256, 256));
    let pixels = icon.rgba.chunks_exact(4);
    assert!(pixels.clone().all(|p| p[0] == p[1] && p[1] == p[2]));
    assert!(pixels.clone().any(|p| p[0] >= 250));
    assert!(pixels.clone().any(|p| p[0] == 158));
}

/// The drawings were cut with a hard edge. This gives it one pixel of softness.
fn soften(image: &ColorImage) -> ColorImage {
    let [w, h] = image.size;
    let at = |x: usize, y: usize| image.pixels[y.min(h - 1) * w + x.min(w - 1)].to_array();
    let mut out = image.clone();
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            let mut edge = false;
            for dy in 0..3 {
                for dx in 0..3 {
                    let c = at((x + dx).saturating_sub(1), (y + dy).saturating_sub(1));
                    let weight = [1, 2, 1][dx] * [1, 2, 1][dy];
                    edge |= c[3] != at(x, y)[3];
                    for k in 0..4 {
                        sum[k] += c[k] as u32 * weight;
                    }
                }
            }
            if edge {
                let [r, g, b, a] = sum.map(|v| (v / 16) as u8);
                out.pixels[y * w + x] = Color32::from_rgba_premultiplied(r, g, b, a);
            }
        }
    }
    out
}
fn halve(image: &ColorImage) -> ColorImage {
    let [w, h] = image.size.map(|v| v / 2);
    let mut pixels = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let c = image.pixels[(y * 2 + dy) * image.size[0] + x * 2 + dx].to_array();
                for k in 0..4 {
                    sum[k] += c[k] as u32;
                }
            }
            let [r, g, b, a] = sum.map(|v| (v / 4) as u8);
            pixels.push(Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    ColorImage::new([w, h], pixels)
}
fn pixels(mut bytes: &[u8]) -> ColorImage {
    let mut decoder = png::Decoder::new(&mut bytes);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    let size = [info.width as usize, info.height as usize];
    if info.color_type == png::ColorType::Rgba {
        ColorImage::from_rgba_unmultiplied(size, &buf)
    } else {
        ColorImage::from_rgb(size, &buf[..size[0] * size[1] * 3])
    }
}
fn decode(ctx: &Context, name: String, bytes: &[u8]) -> TextureHandle {
    let image = pixels(bytes);
    ctx.load_texture(
        name,
        image,
        TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)),
    )
}
/// Six crew members and one still used only by the demonstration.
pub struct Art {
    /// Each one in four sizes, because the renderer does not keep smaller copies.
    crew: Vec<[TextureHandle; 4]>,
    code: Option<TextureHandle>,
}
impl Art {
    pub fn load(ctx: &Context) -> Self {
        macro_rules! crew {
            ($($n:literal),*) => {
                [$(include_bytes!(concat!("../assets/crew-", $n, ".png")).as_slice()),*]
            };
        }
        Self {
            crew: crew!(0, 1, 2, 3, 4, 5)
                .iter()
                .enumerate()
                .map(|(i, bytes)| {
                    let mut image = soften(&pixels(bytes));
                    std::array::from_fn(|k| {
                        if k > 0 {
                            image = halve(&image);
                        }
                        let name = format!("Tripulante {i}, {k}");
                        ctx.load_texture(name, image.clone(), TextureOptions::LINEAR)
                    })
                })
                .collect(),
            code: None,
        }
    }
    pub fn code(&mut self, ctx: &Context) -> &TextureHandle {
        self.code.get_or_insert_with(|| {
            decode(
                ctx,
                "Editor de demonstração".into(),
                include_bytes!("../assets/cena-codigo.png"),
            )
        })
    }
    /// The smallest copy that still covers the place where it goes.
    fn face_for(&self, p: &Painter, size: f32, i: usize) -> TextureId {
        let want = size * p.ctx().pixels_per_point() * 0.94;
        let copies = &self.crew[i % 6];
        copies
            .iter()
            .rev()
            .find(|t| t.size()[0] as f32 >= want)
            .unwrap_or(&copies[0])
            .id()
    }
    pub fn pilot(&self, p: &Painter, x: f32, y: f32, size: f32, i: usize) {
        p.image(
            self.face_for(p, size, i),
            center(x, y, size, size),
            r(0., 0., 1., 1.),
            Color32::WHITE,
        );
    }
    /// Someone lit by the window behind them.
    pub fn guest(&self, p: &Painter, at: Pos2, size: f32, i: usize, show: f32) {
        p.image(
            self.face_for(p, size, i),
            Rect::from_center_size(at, Vec2::splat(size)),
            r(0., 0., 1., 1.),
            alpha(rgb(0xfff3ea), show),
        );
    }
    /// Head with a small presence dot.
    pub fn face(&self, p: &Painter, x: f32, y: f32, size: f32, i: usize, dot: Option<Color32>) {
        self.pilot(p, x, y, size * 1.12, i);
        if let Some(c) = dot {
            let at = pos2(x + size * 0.36, y + size * 0.36);
            p.circle_filled(at, 6.5, SIDE);
            p.circle_filled(at, 4.5, c);
        }
    }
}
/// Zero when the person asked for reduced motion.
pub fn pace(ctx: &Context, seconds: f32) -> f32 {
    if ctx.style().animation_time == 0. {
        0.
    } else {
        seconds
    }
}
pub fn ease(ctx: &Context, id: Id, on: bool, seconds: f32) -> f32 {
    let t = ctx.animate_bool_with_time(id, on, pace(ctx, seconds));
    t * t * (3. - 2. * t)
}
/// The visual review finds controls by the name a screen reader would say.
pub static TRACE: std::sync::Mutex<Option<Vec<(String, Rect)>>> = std::sync::Mutex::new(None);
pub fn trace(ui: &Ui, b: Rect, label: &str) {
    if let Some(list) = TRACE.lock().unwrap().as_mut()
        && ui.is_enabled()
        && ui.clip_rect().contains(b.center())
    {
        list.push((label.to_owned(), b));
    }
}
pub fn hit(ui: &mut Ui, b: Rect, id: impl std::hash::Hash, label: &str) -> Response {
    hit_round(ui, b, id, label, 12)
}
pub fn hit_round(ui: &mut Ui, b: Rect, id: impl std::hash::Hash, label: &str, rad: u8) -> Response {
    trace(ui, b, label);
    let res = ui
        .interact(b, ui.make_persistent_id(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if res.has_focus() {
        ui.painter().rect_stroke(
            b.expand(3.),
            rad.saturating_add(3),
            Stroke::new(2f32, FOCUS),
            StrokeKind::Inside,
        );
        if res.gained_focus() {
            res.scroll_to_me(None)
        }
    }
    res
}
pub fn hover(res: &Response) -> f32 {
    ease(
        &res.ctx,
        res.id.with("hover"),
        res.enabled() && (res.hovered() || res.has_focus()),
        0.15,
    )
}
/// A pressed control answers under the finger.
pub fn press(res: &Response, b: Rect) -> Rect {
    let t = res.ctx.animate_bool_with_time(
        res.id.with("press"),
        res.is_pointer_button_down_on(),
        pace(&res.ctx, 0.09),
    );
    Rect::from_center_size(b.center(), b.size() * (1. - 0.04 * t))
}
pub fn tip(res: &Response, label: &str) {
    if label.is_empty() || !res.hovered() || res.is_pointer_button_down_on() {
        return;
    }
    let ctx = &res.ctx;
    let still = ctx.input(|i| i.pointer.time_since_last_movement());
    if still < 0.32 {
        ctx.request_repaint_after(std::time::Duration::from_millis(60));
        return;
    }
    let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("tip")));
    let g = p.layout_no_wrap(label.to_owned(), bold(12.5), DARK);
    let screen = ctx.content_rect();
    let size = g.size() + vec2(20., 12.);
    let above = res.rect.top() > 78.;
    let y = if above {
        res.rect.top() - 10. - size.y / 2.
    } else {
        res.rect.bottom() + 10. + size.y / 2.
    };
    let half = size.x / 2. + 8.;
    let x = res.rect.center().x.clamp(
        screen.left() + half,
        (screen.right() - half).max(screen.left() + half),
    );
    let b = Rect::from_center_size(pos2(x, y), size);
    shadow(&p, b, 10, 0.5);
    p.rect_filled(b, 10, FG);
    p.galley(b.min + vec2(10., 6.), g, DARK);
}
/// Highlight of a whole row.
pub fn wash(p: &Painter, res: &Response, rad: u8) -> Rect {
    let b = press(res, res.rect);
    let t = hover(res);
    if t > 0. {
        p.rect_filled(b, rad, white(0.1 * t));
    }
    b
}
/// A quiet icon with a label on hover.
pub fn tool(ui: &mut Ui, b: Rect, label: &str, sym: &str, c: Color32) -> bool {
    let res = hit(ui, b, ("tool", label), label);
    let a = wash(ui.painter(), &res, 12);
    let c = mix(c, FG, hover(&res));
    icon(ui.painter(), a.center().x, a.center().y, sym, 20., c);
    tip(&res, label);
    res.clicked()
}
#[derive(PartialEq, Copy, Clone)]
pub enum Kind {
    /// The one main action on a surface.
    Primary,
    Quiet,
    Danger,
    Ghost,
    Warm,
    Good,
}
pub use Kind::*;
pub fn btn(
    ui: &mut Ui,
    b: Rect,
    id: impl std::hash::Hash,
    sym: &str,
    label: &str,
    k: Kind,
) -> bool {
    let rad = if b.height() > 50. {
        b.height() / 2.
    } else {
        (b.height() * 0.31).round()
    };
    let res = hit_round(ui, b, id, label, rad as u8);
    let t = hover(&res);
    let p = ui.painter();
    let b = press(&res, b);
    let (fill, over, ink) = match k {
        Primary => (Color32::WHITE, rgb(0xece6e6), DARK),
        Danger => (RED, rgb(0xf04c60), Color32::WHITE),
        Warm => (SUN, rgb(0xffc08f), rgb(0x331703)),
        Good => (MINT, rgb(0x98f0c3), rgb(0x06251a)),
        Quiet => (white(0.13), white(0.21), FG),
        Ghost => (CLEAR, white(0.1), FG),
    };
    let (fill, ink) = if res.enabled() {
        (mix(fill, over, t), ink)
    } else {
        (mix(fill, white(0.1), 0.75), mix(ink, HINT, 0.9))
    };
    p.rect_filled(b, rad as u8, fill);
    let f = bold(if b.height() > 50. { 15.5 } else { 14. });
    let sz = if b.height() > 50. { 22. } else { 18. };
    let gap = if b.height() > 50. { 11. } else { 8. };
    let y = b.center().y;
    let room = b.width() - 20.;
    if sym.is_empty() {
        let w = width(p, label, f.clone()).min(room);
        fit(p, b.center().x - w / 2., y, room, label, f, ink);
    } else if label.is_empty() || b.width() <= b.height() + 2. {
        solid(p, b.center().x, y, sym, sz, ink);
    } else {
        let w = width(p, label, f.clone()).min(room - sz - gap);
        let x = b.center().x - (w + sz + gap) / 2. - 1.;
        solid(p, x + sz / 2., y, sym, sz, ink);
        fit(p, x + sz + gap, y, room - sz - gap, label, f, ink);
    }
    if b.width() <= b.height() + 2. {
        tip(&res, label);
    }
    res.clicked()
}
pub fn btn_width(p: &Painter, sym: &str, label: &str) -> f32 {
    (width(p, label, bold(14.)) + if sym.is_empty() { 34. } else { 58. }).ceil()
}
pub fn switch(ui: &mut Ui, x: f32, y: f32, label: &str, value: bool) -> bool {
    let res = hit_round(ui, center(x, y, 46., 30.), ("switch", label), label, 15);
    res.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, value, label));
    let t = ease(ui.ctx(), res.id.with("state"), value, 0.18);
    let p = ui.painter();
    p.rect_filled(
        center(x, y, 44., 26.),
        13,
        mix(white(0.16 + 0.07 * hover(&res)), FG, t),
    );
    p.circle_filled(pos2(x - 9. + t * 18., y), 10., mix(FG, DARK, t));
    res.clicked()
}
/// Choices that share one track. The white pill travels between them.
pub fn seg(
    ui: &mut Ui,
    b: Rect,
    id: &str,
    items: &[(&str, &str)],
    selected: usize,
) -> Option<usize> {
    let mut chosen = None;
    let p = ui.painter().clone();
    p.rect_filled(b, 14, white(0.08));
    let inner = b.shrink(4.);
    let step = inner.width() / items.len() as f32;
    let key = ui.make_persistent_id((id, "pill"));
    let at = ui
        .ctx()
        .animate_value_with_time(key, selected as f32, pace(ui.ctx(), 0.18));
    p.rect_filled(
        r(inner.left() + step * at, inner.top(), step, inner.height()),
        10,
        Color32::WHITE,
    );
    for (i, (sym, label)) in items.iter().enumerate() {
        let a = r(
            inner.left() + step * i as f32,
            inner.top(),
            step,
            inner.height(),
        );
        let res = hit_round(ui, a, (id, i), label, 10);
        let on = 1. - (at - i as f32).abs().min(1.);
        let ink = mix(mix(DIM, FG, hover(&res)), DARK, on);
        let w = width(&p, label, bold(13.5));
        let lead = if sym.is_empty() { 0. } else { 25. };
        let x = a.center().x - (w + lead) / 2.;
        if !sym.is_empty() {
            icon(&p, x + 9., a.center().y, sym, 18., ink);
        }
        text(&p, x + lead, a.center().y, label, bold(13.5), ink);
        if res.clicked() && i != selected {
            chosen = Some(i);
        }
    }
    chosen
}
pub fn text_field<'a>(value: &'a mut String, hint: &str) -> TextEdit<'a> {
    TextEdit::singleline(value)
        .text_color(FG)
        .hint_text(RichText::new(hint).color(HINT))
}

pub fn input(
    ui: &mut Ui,
    b: Rect,
    id: &str,
    value: &mut String,
    hint: &str,
    limit: usize,
) -> Response {
    let key = if id == "field" {
        Id::new("field")
    } else {
        ui.make_persistent_id(id)
    };
    trace(ui, b, hint);
    let focus = ui.memory(|m| m.has_focus(key));
    let t = ease(ui.ctx(), key.with("focus"), focus, 0.15);
    ui.painter().rect_filled(b, 14, white(0.08 + 0.03 * t));
    ui.painter().rect_stroke(
        b,
        14,
        Stroke::new(1.5f32, alpha(FOCUS, t)),
        StrokeKind::Inside,
    );
    let inner = b.shrink2(vec2(15., (b.height() - 22.) / 2.));
    ui.place(
        inner,
        text_field(value, hint)
            .id(key)
            .frame(false)
            .font(normal(15.))
            .char_limit(limit)
            .desired_width(inner.width())
            .vertical_align(Align::Center),
    )
}
pub fn range(ui: &mut Ui, b: Rect, id: impl std::hash::Hash, label: &str, value: &mut u8) {
    let res = ui
        .interact(b, ui.make_persistent_id(id), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    if (res.clicked() || res.dragged())
        && let Some(pos) = res.interact_pointer_pos()
    {
        *value = (100. * ((pos.x - b.left()) / b.width()).clamp(0., 1.)).round() as u8;
    }
    if res.has_focus() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                res.id,
                EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
        ui.input(|i| {
            if i.key_pressed(Key::ArrowRight) {
                *value = (*value + 5).min(100)
            } else if i.key_pressed(Key::ArrowLeft) {
                *value = value.saturating_sub(5)
            }
        });
    }
    res.widget_info(|| WidgetInfo::slider(true, *value as f64, label));
    let p = ui.painter();
    let y = b.center().y;
    let x = b.left() + b.width() * (*value as f32 / 100.);
    p.rect_filled(center(b.center().x, y, b.width(), 4.), 2, white(0.26));
    p.rect_filled(
        Rect::from_min_max(pos2(b.left(), y - 2.), pos2(x, y + 2.)),
        2,
        FG,
    );
    p.circle_filled(pos2(x, y), 6.5 + hover(&res) * 1.2, FG);
    if res.has_focus() {
        p.circle_stroke(pos2(x, y), 11., Stroke::new(2f32, FOCUS));
    }
}
pub fn scroll(
    ui: &mut Ui,
    b: Rect,
    id: impl std::hash::Hash,
    h: f32,
    mut draw: impl FnMut(&mut Ui, Rect),
) {
    let mut area = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(b)
            .layout(Layout::top_down(Align::Min)),
    );
    area.set_clip_rect(b.intersect(ui.clip_rect()));
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut area, |ui| {
            let (_, rect) = ui.allocate_space(vec2(b.width(), h));
            draw(ui, rect);
        });
}
pub fn close(ui: &mut Ui, x: f32, y: f32) -> bool {
    tool(ui, center(x, y, 38., 38.), "Fechar", ic::X, DIM)
}
