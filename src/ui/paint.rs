use eframe::egui::*;
use egui_phosphor::regular as ic;

pub const BG: Color32 = Color32::from_rgb(16, 16, 20);
pub const PANEL: Color32 = Color32::from_rgb(26, 26, 32);
pub const FIELD: Color32 = Color32::from_rgb(35, 35, 42);
pub const EDGE: Color32 = Color32::from_rgb(53, 53, 61);
pub const WHITE: Color32 = Color32::from_rgb(246, 245, 247);
pub const SOFT: Color32 = Color32::from_rgb(174, 173, 185);
pub const DIM: Color32 = Color32::from_rgb(143, 142, 157);
pub const AMBER: Color32 = Color32::from_rgb(255, 119, 79);
pub const CORAL: Color32 = Color32::from_rgb(255, 94, 59);
pub const MINT: Color32 = Color32::from_rgb(111, 226, 174);
pub const DANGER: Color32 = Color32::from_rgb(255, 96, 105);
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn center(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_center_size(pos2(x, y), vec2(w, h))
}
pub fn face(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name("bold".into()))
}
pub fn normal(sz: f32) -> FontId {
    FontId::proportional(sz)
}
pub fn typeface(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    fonts
        .families
        .insert(FontFamily::Name("icons".into()), vec!["phosphor".into()]);
    let std = FontFamily::Proportional;
    let bold = FontFamily::Name("bold".into());
    fonts
        .families
        .insert(bold.clone(), fonts.families[&std].clone());
    let root = std::env::var("WINDIR").unwrap_or_else(|_| "C:/Windows".into());
    for (names, family, key) in [
        (["Inter-Regular", "segoeui"], std, "regular"),
        (["Inter-SemiBold", "seguisb"], bold, "bold"),
    ] {
        if let Some(data) = names
            .iter()
            .find_map(|n| std::fs::read(format!("{root}/Fonts/{n}.ttf")).ok())
        {
            fonts
                .font_data
                .insert(key.into(), FontData::from_owned(data).into());
            fonts
                .families
                .get_mut(&family)
                .unwrap()
                .insert(0, key.into());
        }
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Dark);
    let mut style = Style {
        visuals: Visuals::dark(),
        ..Default::default()
    };
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = PANEL;
    style.visuals.override_text_color = Some(WHITE);
    style.visuals.weak_text_color = Some(Color32::from_rgb(195, 182, 232));
    style.visuals.selection.bg_fill = Color32::from_rgb(146, 62, 40);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0f32, AMBER);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0f32, AMBER);
    style.visuals.widgets.inactive.weak_bg_fill = FIELD;
    style.visuals.extreme_bg_color = BG;
    style.visuals.window_corner_radius = CornerRadius::same(16);
    style.spacing.item_spacing = vec2(8., 10.);
    style.spacing.button_padding = vec2(14., 9.);
    style.spacing.interact_size.y = 34.;
    style.text_styles.insert(TextStyle::Body, normal(15.));
    style.text_styles.insert(TextStyle::Button, face(14.));
    ctx.set_style(style);
}
pub fn card(p: &Painter, r: Rect, radius: u8, bg: Color32, border: Color32) {
    p.rect(
        r,
        radius,
        bg,
        Stroke::new(1.0f32, border),
        StrokeKind::Inside,
    );
}
pub fn line(p: &Painter, x: f32, y: f32, width: f32) {
    p.hline(x..=x + width, y, Stroke::new(1.0f32, EDGE));
}
pub fn text(p: &Painter, x: f32, y: f32, s: impl ToString, font: FontId, col: Color32) -> Rect {
    p.text(pos2(x, y), Align2::LEFT_CENTER, s.to_string(), font, col)
}
pub fn right(p: &Painter, x: f32, y: f32, s: impl ToString, font: FontId, col: Color32) -> Rect {
    p.text(pos2(x, y), Align2::RIGHT_CENTER, s.to_string(), font, col)
}
pub fn glyph(p: &Painter, x: f32, y: f32, s: &str, size: f32, col: Color32) {
    p.text(
        pos2(x, y),
        Align2::CENTER_CENTER,
        s,
        FontId::new(size, FontFamily::Name("icons".into())),
        col,
    );
}
pub fn fitted(p: &Painter, x: f32, y: f32, s: &str, w: f32, font: FontId, color: Color32) {
    let mut layout = text::LayoutJob::simple_singleline(s.to_owned(), font, color);
    layout.wrap = egui_wrap(w);
    let galley = p.layout_job(layout);
    p.galley(pos2(x, y - galley.size().y / 2.), galley, color);
}
fn egui_wrap(w: f32) -> text::TextWrapping {
    text::TextWrapping {
        max_width: w.max(1.),
        max_rows: 1,
        break_anywhere: true,
        ..Default::default()
    }
}
pub fn hit(ui: &mut Ui, r: Rect, id: impl std::hash::Hash, label: &str) -> Response {
    let resp = ui
        .interact(r, ui.make_persistent_id(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    if resp.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.),
            9,
            Stroke::new(1.5f32, AMBER),
            StrokeKind::Outside,
        );
    }
    resp
}
pub fn action(ui: &mut Ui, r: Rect, id: &str, icon: &str, title: &str, primary: bool) -> bool {
    let b = hit(ui, r, id, title);
    let p = ui.painter();
    let col = if primary {
        if b.is_pointer_button_down_on() {
            CORAL
        } else if b.hovered() {
            Color32::from_rgb(255, 144, 98)
        } else {
            AMBER
        }
    } else if b.hovered() {
        Color32::from_rgb(55, 54, 64)
    } else {
        FIELD
    };
    let fg = if primary {
        Color32::from_rgb(32, 15, 14)
    } else {
        WHITE
    };
    card(
        p,
        r,
        12,
        col,
        if primary {
            Color32::from_white_alpha(42)
        } else {
            EDGE
        },
    );
    let font = face(if primary { 16. } else { 14. });
    let galley = p.layout_no_wrap(title.into(), font, fg);
    let gap = if icon.is_empty() { 0. } else { 31. };
    let x = r.center().x - (galley.size().x + gap) * 0.5;
    glyph(
        p,
        x + 10.,
        r.center().y,
        icon,
        if primary { 24. } else { 20. },
        fg,
    );
    p.galley(
        pos2(x + gap, r.center().y - galley.size().y / 2.),
        galley,
        fg,
    );
    b.clicked()
}
pub fn toggle(
    ui: &mut Ui,
    r: Rect,
    id: impl std::hash::Hash,
    title: &str,
    value: &mut bool,
) -> bool {
    let resp = hit(ui, r.expand(3.), id, title);
    if resp.clicked() {
        *value = !*value;
    }
    let p = ui.painter();
    p.rect_filled(
        r,
        14,
        if *value {
            AMBER
        } else if resp.hovered() {
            DIM
        } else {
            Color32::from_rgb(71, 71, 83)
        },
    );
    p.circle_filled(
        pos2(
            if *value {
                r.right() - 11.
            } else {
                r.left() + 11.
            },
            r.center().y,
        ),
        7.5,
        if *value { BG } else { WHITE },
    );
    resp.clicked()
}
pub fn gain(
    ui: &mut Ui,
    r: Rect,
    id: impl std::hash::Hash,
    value: &mut u8,
    peak: f32,
    active: bool,
) {
    let resp = ui
        .interact(r, ui.make_persistent_id(id), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    if (resp.dragged() || resp.clicked())
        && let Some(p) = resp.interact_pointer_pos()
    {
        *value = ((p.x - r.left()) / r.width() * 100.)
            .round()
            .clamp(0., 100.) as u8;
    }
    if resp.has_focus() {
        if ui.input(|i| i.key_pressed(Key::ArrowRight)) {
            *value = (*value + 5).min(100);
        }
        if ui.input(|i| i.key_pressed(Key::ArrowLeft)) {
            *value = value.saturating_sub(5);
        }
    }
    resp.widget_info(|| WidgetInfo::slider(true, *value as f64, "Volume"));
    let p = ui.painter();
    let y = r.center().y;
    let x = r.left() + r.width() * (*value as f32 / 100.);
    p.rect_filled(rect(r.left(), y - 2., r.width(), 4.), 3, EDGE);
    let tint = if active {
        AMBER
    } else {
        Color32::from_gray(93)
    };
    p.rect_filled(rect(r.left(), y - 2., x - r.left(), 4.), 3, tint);
    if peak > 0.001 {
        p.rect_filled(rect(r.left(), y - 2., r.width() * peak.sqrt(), 4.), 3, MINT);
    }
    p.circle_filled(
        pos2(x, y),
        if resp.hovered() || resp.has_focus() {
            7.
        } else {
            5.
        },
        if active { WHITE } else { SOFT },
    );
}
pub fn dropdown(ui: &mut Ui, r: Rect, label: &str, value: &str, icon: &str, enabled: bool) -> bool {
    let resp = enabled.then(|| hit(ui, r, label, label));
    let p = ui.painter();
    let y = r.center().y;
    text(p, r.left(), r.top() - 20., label, normal(14.), SOFT);
    let hover = resp.as_ref().is_some_and(|v| v.hovered());
    card(
        p,
        r,
        11,
        if hover { FIELD } else { PANEL },
        if hover { DIM } else { EDGE },
    );
    glyph(
        p,
        r.left() + 25.,
        y,
        icon,
        21.,
        if enabled { SOFT } else { DIM },
    );
    fitted(
        p,
        r.left() + 46.,
        y,
        value,
        r.width() - 79.,
        face(14.),
        WHITE,
    );
    glyph(
        p,
        r.right() - 21.,
        y,
        if enabled {
            ic::CARET_DOWN
        } else {
            ic::LOCK_SIMPLE
        },
        16.,
        SOFT,
    );
    resp.is_some_and(|r| r.clicked())
}
pub fn mark(p: &Painter, x: f32, y: f32, scale: f32) {
    for (i, c) in [CORAL, AMBER, Color32::from_rgb(255, 192, 113)]
        .into_iter()
        .enumerate()
    {
        let h = [14., 26., 20.][i] * scale;
        let x = x + i as f32 * 10. * scale;
        p.line_segment(
            [pos2(x, y + h * 0.5), pos2(x + 0.32 * h, y - h * 0.5)],
            Stroke::new(6.6 * scale, c),
        );
    }
}
pub fn icon() -> IconData {
    let mut data = Vec::new();
    for j in 0..128 {
        for i in 0..128 {
            let (x, y) = ((i as f32 - 64.) / 3., (j as f32 - 64.) / 3.);
            let mut color = if (x.abs() - 14.).max(0.).hypot((y.abs() - 14.).max(0.)) < 7. {
                BG
            } else {
                Color32::TRANSPARENT
            };
            for (k, c) in [CORAL, AMBER, Color32::from_rgb(255, 192, 113)]
                .into_iter()
                .enumerate()
            {
                let h = [7., 13., 10.][k];
                let v = y.clamp(-h, h);
                if (x + 10. - k as f32 * 10. + v * 0.32).hypot(y - v) < 3.4 {
                    color = c;
                }
            }
            data.extend(color.to_array());
        }
    }
    IconData {
        rgba: data,
        width: 128,
        height: 128,
    }
}
