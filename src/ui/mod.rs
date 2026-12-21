mod dialogs;
mod paint;
#[cfg(feature = "qa")]
mod qa;
mod studio;
mod viewer;
use crate::{
    audio::{self, Source, Track},
    capture::{self, Display},
    codec::Format,
    control::{Action, Grant},
    session::{Access, Command, Live},
};
use eframe::egui::*;
use egui_phosphor::regular as ic;
pub use paint::icon;
use paint::*;
use std::{
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Studio,
    Watch,
}
#[derive(PartialEq, Clone, Copy)]
enum Dialog {
    Screens,
    Size,
    Fps,
    Apps,
    Rate,
    Help,
    Remote,
    People,
    Grant(u64),
    Error,
}
pub struct Studio {
    page: Page,
    dialog: Option<Dialog>,
    art: TextureHandle,
    texture: Option<TextureHandle>,
    displays: Vec<Display>,
    selected: usize,
    quality: u32,
    fps: u32,
    bitrate: u32,
    tracks: Vec<Track>,
    programs: Vec<Source>,
    session: Option<Arc<Live>>,
    preview: bool,
    name: String,
    ticket: String,
    error: String,
    toast: Option<(String, Instant)>,
    full: bool,
    grant: Grant,
    control: bool,
    modifiers: Modifiers,
    prev: Grant,
    asked: Option<Instant>,
    #[cfg(feature = "qa")]
    qa: qa::Review,
}
impl Drop for Studio {
    fn drop(&mut self) {
        if let Some(l) = &self.session {
            l.end();
        }
    }
}
impl Studio {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        typeface(ctx);
        let art = image::load_from_memory(include_bytes!("../../assets/horizonte.png"))
            .unwrap()
            .into_rgba8();
        let art = ctx.load_texture(
            "Horizonte",
            ColorImage::from_rgba_unmultiplied([1920, 1080], &art),
            TextureOptions::LINEAR,
        );
        // Prevent a mirror inside a mirror and keep the studio and its invites out of capture.
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
        if let Ok(handle) = cc.window_handle()
            && let RawWindowHandle::Win32(h) = handle.as_raw()
        {
            unsafe {
                let _ = SetWindowDisplayAffinity(HWND(h.hwnd.get() as _), WDA_EXCLUDEFROMCAPTURE);
            }
        }
        Self {
            page: Page::Studio,
            dialog: None,
            art,
            texture: None,
            displays: capture::displays(),
            selected: 0,
            quality: 1080,
            fps: 60,
            bitrate: 18,
            tracks: vec![
                Track::new(Source::System, true),
                Track::new(Source::Mic, false),
            ],
            programs: vec![],
            session: None,
            preview: false,
            name: String::new(),
            ticket: String::new(),
            error: String::new(),
            toast: None,
            full: false,
            grant: Default::default(),
            control: false,
            modifiers: Default::default(),
            prev: Grant::default(),
            asked: None,
            #[cfg(feature = "qa")]
            qa: qa::Review::new(ctx),
        }
    }
    fn active(&self) -> bool {
        self.session.is_some() && !self.preview
    }
    fn live(&self) -> bool {
        self.page == Page::Studio && self.active()
    }
    fn start(&mut self, ctx: &Context, preview: bool) {
        self.stop(ctx);
        let Some(&d) = self.displays.get(self.selected) else {
            self.problem("Selecione um monitor disponível.");
            return;
        };
        let (w, h) = d.dimensions(self.quality);
        let f = Format {
            w,
            h,
            fps: self.fps,
            mbps: self.bitrate,
        };
        self.preview = preview;
        self.session = Some(Live::host(ctx, d, f, self.tracks.clone(), preview));
    }
    fn stop(&mut self, ctx: &Context) {
        if let Some(l) = self.session.take() {
            l.end();
        }
        if self.full {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }
        self.full = false;
        self.control = false;
        self.prev = Default::default();
        self.asked = None;
        self.texture = None;
        self.preview = false;
        self.dialog = None;
        for t in &mut self.tracks {
            t.peak = 0.;
        }
    }
    fn problem(&mut self, msg: impl ToString) {
        self.error = msg.to_string();
        self.dialog = Some(Dialog::Error);
    }
    fn notify(&mut self, msg: impl ToString) {
        self.toast = Some((msg.to_string(), Instant::now()));
    }
    fn poll(&mut self, ctx: &Context) {
        let Some(l) = self.session.clone() else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(90));
        if l.done() {
            self.stop(ctx);
            if let Some(e) = l.failure.lock().unwrap().take() {
                self.problem(e);
            }
            return;
        }
        if let Some(msg) = l.notice.lock().unwrap().take() {
            self.notify(msg);
        }
        if self.page == Page::Watch && *l.status.lock().unwrap() == Access::Pending {
            self.texture = None;
            self.control = false;
            self.asked = None;
            self.modifiers = Default::default();
            self.prev = Default::default();
            if self.full {
                self.full = false;
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            }
            return;
        }
        if let Some(frame) = l.frame.lock().unwrap().take() {
            if let Some(t) = self.texture.as_mut() {
                t.set(frame, TextureOptions::LINEAR);
            } else {
                self.texture = Some(ctx.load_texture("Ao vivo", frame, TextureOptions::LINEAR));
            }
        }
        if self.live() {
            self.tracks = l.tracks.lock().unwrap().clone();
            let room = l.room.lock().unwrap();
            if self.dialog.is_none()
                && room.controller().is_none()
                && room
                    .peers
                    .iter()
                    .any(|p| p.status() == Access::Pending || p.request)
            {
                self.dialog = Some(Dialog::People);
                ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                    UserAttentionType::Informational,
                ));
            }
        }
    }
    fn sync_tracks(&self) {
        if self.live()
            && let Some(l) = &self.session
        {
            *l.tracks.lock().unwrap() = self.tracks.clone();
        }
    }
    fn header(&mut self, ui: &mut Ui, w: f32) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let drag = ui.interact(
            rect(5., 5., w - 155., 63.),
            Id::new("drag"),
            Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
        let pad = if w >= 970. { 40. } else { 22. };
        mark(&p, pad + 2., 36., 1.);
        text(&p, pad + 44., 35., "Telei", face(26.), WHITE);
        for (i, (page, label, icon)) in [
            (Page::Studio, "Transmitir", ic::BROADCAST),
            (Page::Watch, "Assistir", ic::MONITOR_PLAY),
        ]
        .into_iter()
        .enumerate()
        {
            let x = w / 2. + if i == 0 { -77. } else { 72. };
            let r = center(x, 36., 132., 59.);
            let b = hit(ui, r, label, label);
            let active = self.page == page;
            let tint = if active || b.hovered() { WHITE } else { SOFT };
            let x0 = x - if i == 0 { 55. } else { 43. };
            glyph(
                &p,
                x0 + 9.,
                36.,
                icon,
                22.,
                if active { AMBER } else { tint },
            );
            text(&p, x0 + 30., 36., label, face(15.), tint);
            if active {
                p.rect_filled(center(x, 70.5, 112., 3.), 2, AMBER);
            }
            if b.clicked() && !active {
                if self.active() {
                    self.notify("Encerre a sessão atual para trocar de modo.");
                } else {
                    self.stop(&ctx);
                    self.page = page;
                }
            }
        }
        line(&p, 0., 72., w);
        let actions = [
            ("Minimizar", ic::MINUS, ViewportCommand::Minimized(true)),
            (
                "Maximizar",
                if maximized {
                    ic::COPY_SIMPLE
                } else {
                    ic::SQUARE
                },
                ViewportCommand::Maximized(!maximized),
            ),
            ("Fechar", ic::X, ViewportCommand::Close),
        ];
        for (i, (label, s, cmd)) in actions.into_iter().enumerate() {
            let x = w - 112. + i as f32 * 41.;
            let r = center(x, 36., 39., 34.);
            let b = hit(ui, r, label, label);
            if b.hovered() {
                p.rect_filled(
                    r,
                    7,
                    if i == 2 {
                        Color32::from_rgb(154, 36, 41)
                    } else {
                        FIELD
                    },
                );
            }
            glyph(
                &p,
                x,
                36.,
                s,
                if i == 1 { 14. } else { 18. },
                if b.hovered() { WHITE } else { SOFT },
            );
            if b.clicked() {
                ctx.send_viewport_cmd(cmd);
            }
        }
    }
    fn resize(&self, ui: &mut Ui, w: f32, h: f32) {
        use ResizeDirection::*;
        if ui.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        for (r, dir, cursor) in [
            (rect(0., 0., w, 6.), North, CursorIcon::ResizeVertical),
            (rect(0., h - 6., w, 6.), South, CursorIcon::ResizeVertical),
            (rect(0., 0., 6., h), West, CursorIcon::ResizeHorizontal),
            (rect(w - 6., 0., 6., h), East, CursorIcon::ResizeHorizontal),
            (rect(0., 0., 12., 12.), NorthWest, CursorIcon::ResizeNwSe),
            (
                rect(w - 12., 0., 12., 12.),
                NorthEast,
                CursorIcon::ResizeNeSw,
            ),
            (
                rect(0., h - 12., 12., 12.),
                SouthWest,
                CursorIcon::ResizeNeSw,
            ),
            (
                rect(w - 12., h - 12., 12., 12.),
                SouthEast,
                CursorIcon::ResizeNwSe,
            ),
        ] {
            let b = ui
                .interact(r, Id::new(format!("{dir:?}")), Sense::drag())
                .on_hover_cursor(cursor);
            if b.drag_started() {
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }
    fn picture(&self, ui: &Ui, r: Rect) -> Rect {
        let p = ui.painter();
        let t = self.texture.as_ref().unwrap_or(&self.art);
        let size = t.size_vec2();
        let fit = Rect::from_center_size(
            r.center(),
            size * (r.width() / size.x).min(r.height() / size.y),
        );
        p.rect_filled(r, 16, Color32::BLACK);
        let radius = if self.full { 0 } else { 15 };
        Image::new(t).corner_radius(radius).paint_at(ui, fit);
        fit
    }
}
impl eframe::App for Studio {
    #[cfg(feature = "qa")]
    fn raw_input_hook(&mut self, _: &Context, input: &mut RawInput) {
        self.qa.input(input);
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        #[cfg(feature = "qa")]
        self.inspect(ctx);
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let area = ui.max_rect();
                let (w, h) = (area.width(), area.height());
                if self.full {
                    self.watch_video(ui, area);
                    return;
                }
                self.header(ui, w);
                ui.scope_builder(UiBuilder::new().max_rect(rect(0., 73., w, h - 73.)), |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                        .show(ui, |ui| {
                            let x = ui.cursor().min.x;
                            let y = ui.cursor().min.y;
                            let height = if self.page == Page::Studio {
                                self.studio(ui, x, y, w, h)
                            } else {
                                self.viewer(ui, x, y, w, h)
                            };
                            ui.set_min_height(height);
                        });
                });
                self.resize(ui, w, h);
            });
        self.dialogs(ctx);
        if let Some((msg, when)) = &self.toast
            && when.elapsed() < Duration::from_secs(5)
        {
            Area::new(Id::new("toast"))
                .anchor(Align2::CENTER_BOTTOM, [0., -24.])
                .order(Order::Tooltip)
                .show(ctx, |ui| {
                    Frame::new()
                        .corner_radius(12)
                        .fill(FIELD)
                        .stroke(Stroke::new(1.0f32, EDGE))
                        .inner_margin(15)
                        .show(ui, |ui| {
                            ui.set_max_width(450.);
                            ui.label(msg);
                        });
                });
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }
}
