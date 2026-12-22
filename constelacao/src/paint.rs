use eframe::egui::*;
use egui_phosphor::{Variant, regular as ic};
pub const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub const BG: Color32 = rgb(0x0e0c16);
pub const SIDE: Color32 = rgb(0x181624);
pub const PANEL: Color32 = rgb(0x211e31);
pub const LINE: Color32 = rgb(0x353046);
pub const FG: Color32 = rgb(0xf8f7ff);
pub const SOFT: Color32 = rgb(0xe2dcfa);
pub const DIM: Color32 = rgb(0xc3b6e8);
pub const IRIS: Color32 = rgb(0xbca4ff);
pub const MINT: Color32 = rgb(0x69e4c6);
pub const ROSE: Color32 = rgb(0xff829e);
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
pub fn head(sz: f32) -> FontId {
    font("display", sz)
}
pub fn setup(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    let fonts = std::env::var("WINDIR").unwrap_or_else(|_| "C:/Windows".into());
    let fallback = defs.families[&FontFamily::Proportional].clone();
    for (key, files) in [
        ("regular", ["Inter-Regular", "segoeui"]),
        ("semibold", ["Inter-SemiBold", "seguisb"]),
        ("display", ["AlbertSans-Bold", "segoeuib"]),
    ] {
        let family = if key == "regular" {
            FontFamily::Proportional
        } else {
            FontFamily::Name(key.into())
        };
        let mut list = fallback.clone();
        if let Some(bytes) = files
            .iter()
            .find_map(|file| std::fs::read(format!("{fonts}/Fonts/{file}.ttf")).ok())
        {
            defs.font_data
                .insert(key.into(), FontData::from_owned(bytes).into());
            list.insert(0, key.to_owned());
        }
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
        s.visuals.hyperlink_color = IRIS;
        let widgets = &mut s.visuals.widgets;
        widgets.noninteractive.fg_stroke.color = FG;
        widgets.inactive.fg_stroke.color = FG;
        widgets.hovered.fg_stroke.color = FG;
        widgets.active.fg_stroke.color = FG;
        widgets.open.fg_stroke.color = FG;
        s.visuals.panel_fill = BG;
        s.visuals.extreme_bg_color = BG;
        s.visuals.selection.bg_fill = rgb(0x7041c8);
        s.visuals.selection.stroke = Stroke::new(1.0f32, FG);
        s.visuals.window_fill = PANEL;
        s.visuals.window_stroke = Stroke::new(1.0f32, rgb(0x49405e));
        s.visuals.window_corner_radius = 12.into();
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0f32, IRIS);
        s.visuals.widgets.active.bg_stroke = Stroke::new(1.0f32, IRIS);
        s.visuals.widgets.inactive.weak_bg_fill = LINE;
        s.spacing.item_spacing = vec2(0., 0.);
        s.spacing.scroll = style::ScrollStyle::thin();
        s.animation_time = 0.15;
        s.text_styles.insert(TextStyle::Body, normal(14.));
    });
}
pub fn text(p: &Painter, x: f32, y: f32, s: impl ToString, f: FontId, c: Color32) -> Rect {
    p.text(pos2(x, y), Align2::LEFT_CENTER, s.to_string(), f, c)
}
pub fn mid(p: &Painter, x: f32, y: f32, s: &str, f: FontId, c: Color32) {
    p.text(pos2(x, y), Align2::CENTER_CENTER, s, f, c);
}
pub fn fit(p: &Painter, x: f32, y: f32, width: f32, s: &str, f: FontId, c: Color32) {
    let mut j = text::LayoutJob::simple_singleline(s.to_owned(), f, c);
    j.wrap = text::TextWrapping::truncate_at_width(width.max(1.));
    let g = p.layout_job(j);
    p.galley(pos2(x, y - g.size().y * 0.5), g, c);
}
pub fn icon(p: &Painter, x: f32, y: f32, label: &str, sz: f32, c: Color32) {
    mid(p, x, y, label, font("line", sz), c)
}
pub fn solid(p: &Painter, x: f32, y: f32, label: &str, sz: f32, c: Color32) {
    mid(p, x, y, label, font("solid", sz), c)
}
pub fn line(p: &Painter, x: f32, y: f32, w: f32) {
    p.hline(x..=x + w, y, Stroke::new(1.0f32, LINE));
}
pub fn card(p: &Painter, rect: Rect, rad: u8, fill: Color32, stroke: Color32) {
    p.rect(
        rect,
        rad,
        fill,
        Stroke::new(1.0f32, stroke),
        StrokeKind::Inside,
    );
}
pub fn glow(p: &Painter, rect: Rect, rad: u8, color: Color32, amount: f32) {
    if amount <= 0.001 {
        return;
    }
    let penumbra = epaint::Shadow {
        offset: [0, 1],
        blur: 19,
        spread: 1,
        color: alpha(color, amount * 0.53),
    };
    p.add(penumbra.as_shape(rect, rad));
}
pub fn gradient(p: &Painter, b: Rect, rad: f32, start: Color32, end: Color32, horizontal: bool) {
    let mut m = Mesh::default();
    let rr = rad.min(b.height() * 0.5).min(b.width() * 0.5);
    let k = b.shrink(rr);
    for (j, c) in [
        k.right_top(),
        k.right_bottom(),
        k.left_bottom(),
        k.left_top(),
    ]
    .into_iter()
    .enumerate()
    {
        for n in 0..=8 {
            let a = (j as f32 - 1. + n as f32 / 8.) * std::f32::consts::FRAC_PI_2;
            let pos = c + vec2(a.cos(), a.sin()) * rr;
            let f = if horizontal {
                (pos.x - b.left()) / b.width()
            } else {
                (pos.y - b.top()) / b.height()
            };
            m.colored_vertex(pos, mix(start, end, f));
            let i = m.vertices.len() as u32 - 1;
            if i > 1 {
                m.add_triangle(0, i - 1, i)
            }
        }
    }
    p.add(Shape::mesh(m));
}
pub fn tag(p: &Painter, b: Rect, s: &str, c: Color32) {
    card(p, b, 8, alpha(c, 0.115), alpha(c, 0.19));
    mid(p, b.center().x, b.center().y, s, bold(11.5), c);
}
pub fn pulse(p: &Painter, x: f32, y: f32, color: Color32, t: f32, vol: f32) {
    for i in -2i32..=2 {
        let f = i as f32;
        let len =
            (7.8 - f.abs() * 2.) * (0.52 + vol * 0.5) * (0.85 + 0.15 * (t * 19. + f * 2.).sin());
        p.vline(x + 3.35 * f, y - len..=y + len, Stroke::new(2.15f32, color));
    }
}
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
            rgb(0x9062ff),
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
            rgb(0xd7c9ff),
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
            mix(rgb(0xf3eaff), rgb(0x7440eb), (b + 16.) / 32.),
        );
        if i >= 2 {
            m.add_triangle(0, i as u32 - 1, i as u32);
        }
    }
    p.add(Shape::mesh(m));
}
pub fn window_icon() -> IconData {
    let mut rgba = Vec::new();
    for j in 0..96 {
        for i in 0..96 {
            let y = (j as f32 - 48.) / 1.8;
            let x = (i as f32 - 48.) / 1.8 + 18. + y * 0.355;
            let c = if (10.0..23.).contains(&x) && y.abs() < 16. {
                mix(FG, rgb(0x7844f7), (y + 16.) / 32.)
            } else if (-1.0..9.).contains(&x) && (-6.0..8.).contains(&y) {
                rgb(0x9266ff)
            } else if (25.0..36.).contains(&x) && (-12.0..3.).contains(&y) {
                rgb(0xd7c9ff)
            } else {
                BG
            };
            rgba.extend(c.to_array())
        }
    }
    IconData {
        rgba,
        width: 96,
        height: 96,
    }
}
pub struct Art(pub Vec<TextureHandle>);
impl Art {
    pub fn load(ctx: &Context) -> Self {
        macro_rules! crew {
            ($n:literal) => {
                include_bytes!(concat!("../assets/crew-", $n, ".png")).as_slice()
            };
        }
        Self(
            [crew!(0), crew!(1), crew!(2), crew!(3), crew!(4), crew!(5)]
                .iter()
                .enumerate()
                .map(|(i, bytes)| {
                    let mut reader = png::Decoder::new(*bytes).read_info().unwrap();
                    let mut buf = vec![0; reader.output_buffer_size()];
                    let info = reader.next_frame(&mut buf).unwrap();
                    let im = ColorImage::from_rgba_unmultiplied(
                        [info.width as usize, info.height as usize],
                        &buf,
                    );
                    ctx.load_texture(format!("Tripulante {i}"), im, TextureOptions::LINEAR)
                })
                .collect(),
        )
    }
    pub fn pilot(&self, p: &Painter, x: f32, y: f32, size: f32, i: usize) {
        p.image(
            self.0[i].id(),
            center(x, y, size, size),
            r(0., 0., 1., 1.),
            Color32::WHITE,
        );
    }
    pub fn avatar(&self, p: &Painter, x: f32, y: f32, size: f32, i: usize, active: f32) {
        let c = COLORS[i];
        p.circle_filled(pos2(x, y), size / 2., mix(SIDE, c, 0.32));
        if active > 0.01 {
            p.circle_stroke(
                pos2(x, y),
                size / 2. + 2.,
                Stroke::new(1.65f32, alpha(c, active)),
            );
        }
        self.pilot(p, x, y, size * 1.1, i);
    }
}
pub fn hit(ui: &mut Ui, b: Rect, id: impl std::hash::Hash, label: &str) -> Response {
    let res = ui
        .interact(b, ui.make_persistent_id(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if res.has_focus() {
        ui.painter().rect_stroke(
            b.expand(2.),
            11,
            Stroke::new(2.0f32, rgb(0xdbcdff)),
            StrokeKind::Outside,
        );
        if res.gained_focus() {
            res.scroll_to_me(None)
        }
    }
    res
}
pub fn hover(res: &Response) -> f32 {
    res.ctx.animate_bool_with_time(
        res.id.with("hover"),
        res.hovered() || res.has_focus(),
        res.ctx.style().animation_time,
    )
}
pub fn light(res: &Response) -> Rect {
    let t = hover(res);
    let p = res
        .ctx
        .layer_painter(res.layer_id)
        .with_clip_rect(res.interact_rect);
    let b = res.rect.shrink(if res.is_pointer_button_down_on() {
        1.4
    } else {
        0.
    });
    p.rect_filled(b, 10, alpha(FG, t * 0.066));
    b
}
pub fn tool(ui: &mut Ui, b: Rect, s: &str, glyph: &str, c: Color32) -> bool {
    let res = hit(ui, b, ("tool", s), s);
    let t = hover(&res);
    let a = light(&res);
    icon(
        ui.painter(),
        a.center().x,
        a.center().y,
        glyph,
        20. + t,
        mix(c, FG, t),
    );
    res.on_hover_text(s).clicked()
}
#[derive(PartialEq, Copy, Clone)]
pub enum Kind {
    Primary,
    Quiet,
    Danger,
    Ghost,
    Selected,
}
pub use Kind::*;
pub fn btn(
    ui: &mut Ui,
    b: Rect,
    id: impl std::hash::Hash,
    glyph: &str,
    label: &str,
    k: Kind,
) -> bool {
    let res = hit(ui, b, id, label);
    let t = hover(&res);
    let p = ui.painter();
    let b = b.shrink(if res.is_pointer_button_down_on() {
        1.5
    } else {
        0.
    });
    let rad = if b.height() > 45. { 16 } else { 11 };
    let (a, z, edge) = match k {
        Primary => (rgb(0x996cff), rgb(0x6c36ea), rgb(0xbb9aff)),
        Danger => (rgb(0xf3607d), rgb(0xd54361), rgb(0xff869c)),
        Selected => (rgb(0x423065), rgb(0x352654), rgb(0x75579f)),
        Quiet => (rgb(0x302b42), rgb(0x29253a), rgb(0x504861)),
        Ghost => (CLEAR, CLEAR, CLEAR),
    };
    if k == Primary {
        glow(p, b, rad, rgb(0x8446ff), 0.38 + 0.62 * t);
    }
    gradient(
        p,
        b,
        rad as f32,
        mix(a, FG, t * 0.10),
        mix(z, FG, t * 0.08),
        false,
    );
    card(p, b, rad, CLEAR, mix(edge, FG, t * 0.20));
    let f = bold(if b.height() >= 46. { 15. } else { 13.5 });
    let mut x = b.center().x;
    if !glyph.is_empty() {
        let w = p.layout_no_wrap(label.to_owned(), f.clone(), FG).size().x;
        icon(
            p,
            x - w * 0.5 - if label.is_empty() { 0. } else { 5. },
            b.center().y,
            glyph,
            if b.height() > 44. { 23. } else { 18. },
            FG,
        );
        x += 14.;
    }
    if !label.is_empty() {
        mid(p, x, b.center().y, label, f, FG)
    }
    res.clicked()
}
pub fn switch(ui: &mut Ui, x: f32, y: f32, label: &str, value: bool) -> bool {
    let res = hit(ui, center(x, y, 46., 34.), ("switch", label), label);
    res.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, value, label));
    let t = ui
        .ctx()
        .animate_bool_with_time(res.id.with("state"), value, ui.style().animation_time);
    let p = ui.painter();
    card(
        p,
        center(x, y, 40., 22.),
        12,
        mix(rgb(0x39354b), rgb(0x8453f4), t),
        mix(rgb(0x534f66), IRIS, t),
    );
    p.circle_filled(
        pos2(x - 9. + t * 18., y),
        7.5 + hover(&res) * 0.7,
        mix(SOFT, FG, t),
    );
    res.clicked()
}
pub fn text_field<'a>(value: &'a mut String, hint: &str) -> TextEdit<'a> {
    TextEdit::singleline(value)
        .text_color(FG)
        .hint_text(RichText::new(hint).color(IRIS))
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
    let focus = ui.memory(|m| m.has_focus(key));
    card(
        ui.painter(),
        b,
        12,
        rgb(0x12101e),
        if focus { IRIS } else { rgb(0x423b58) },
    );
    let inner = b.shrink2(vec2(14., (b.height() - 22.) / 2.));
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
    p.hline(b.left()..=b.right(), y, Stroke::new(4.0f32, LINE));
    p.hline(b.left()..=x, y, Stroke::new(4.0f32, IRIS));
    p.circle_filled(pos2(x, y), 6. + hover(&res) * 1.5, FG);
    if res.has_focus() {
        p.circle_stroke(pos2(x, y), 10., Stroke::new(1.0f32, IRIS));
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
    tool(ui, center(x, y, 34., 34.), "Fechar  ·  Esc", ic::X, DIM)
}
