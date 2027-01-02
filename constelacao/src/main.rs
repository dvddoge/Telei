#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::too_many_arguments)]
#[allow(dead_code)]
#[path = "../../design/movimento/src/audio.rs"]
mod audio;
mod bridge;
mod call;
mod comms;
mod gate;
mod hub;
mod local;
mod model;
mod motion;
mod online;
mod paint;
mod panels;
mod presets;
mod qa;
mod shell;
mod sky;
mod studio;
#[cfg(test)]
mod tests;
mod tile;
mod update;
mod video;
mod worlds;
use eframe::egui::*;
use egui_phosphor::regular as ic;
use model::*;
use paint::*;
use std::{
    sync::{
        Arc,
        atomic::Ordering::{Acquire, Release},
    },
    time::{Duration, Instant},
};

struct App {
    motion: motion::Motion,
    m: Model,
    bridge: bridge::Bridge,
    online: online::Online,
    local: Option<local::Local>,
    presets: presets::Presets,
    updates: update::Updates,
    cmd: Option<Action>,
    sky: sky::Sky,
    video: video::Video,
    art: Art,
    /// Recorded voices, only in the demonstration.
    voices: Option<(audio::Sound, Arc<audio::Dialogue>)>,
    begin: Instant,
    clock: f32,
    previous: f64,
    size: Vec2,
    side: bool,
    drawer: bool,
    menu: bool,
    anchor: Pos2,
    /// Last time someone touched the mouse or the keyboard.
    moved: f64,
    full: bool,
    /// The screen on the stage, and the one it is covering.
    shown: Option<u64>,
    under: Option<(u64, f64)>,
    heard: std::collections::HashMap<u64, f64>,
    /// The strength of each voice, already softened for the eyes.
    loud: std::collections::HashMap<u64, f32>,
    /// Which kind of source the studio lists.
    windows: bool,
    form_height: f32,
    /// The way in, before and while the app opens.
    gate: gate::Gate,
    review: Option<qa::Review>,
    restore: Option<Id>,
}
/// Windows 11 rounds a window without a frame only when asked.
fn dress(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{Foundation::HWND, Graphics::Dwm::*};
    let Ok(handle) = cc.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(h) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(h.hwnd.get() as _);
    let round = DWMWCP_ROUND;
    unsafe {
        // Older versions of Windows refuse it and keep square corners.
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const round).cast(),
            size_of_val(&round) as u32,
        );
    }
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>, review: bool) -> Self {
        let ctx = &cc.egui_ctx;
        setup(ctx);
        let mut m = Model::demo();
        let mut bridge = bridge::Bridge::default();
        let mut online = online::Online::default();
        let demo = review || std::env::args().any(|s| s == "--demo");
        if demo {
            if review {
                online.rehearse(&mut m, &mut bridge);
            } else {
                // The demonstration also shows the way in.
                online.stand_outside(!std::env::args().any(|s| s == "--entrada"));
            }
        } else {
            bridge.configure(&mut m);
            online.restore();
        }
        let updates = if demo {
            update::Updates::rehearsal()
        } else {
            let (updates, news) = update::Updates::open();
            if let Some(news) = news {
                m.notify(news);
            }
            updates
        };
        dress(cc);
        let rs = cc.wgpu_render_state.as_ref().unwrap();
        let sky = sky::Sky::new(rs);
        let mut gate = gate::Gate::new(rs, &sky.worlds, online.signed_in());
        gate.pose(online.face(), online.signed_in(), 0.);
        let video = video::Video::new(rs);
        let local = local::Local::open(&mut m);
        if m.reduced {
            ctx.style_mut(|s| s.animation_time = 0.);
        }
        let voices = (demo && !review).then(|| {
            let dialogue = Arc::new(audio::Dialogue::new());
            (audio::Sound::start(dialogue.clone(), true), dialogue)
        });
        Self {
            motion: Default::default(),
            presets: presets::Presets::load(local.as_ref(), &mut m),
            m,
            updates,
            bridge,
            local,
            online,
            sky,
            video,
            art: Art::load(ctx),
            voices,
            begin: Instant::now(),
            clock: 0.,
            previous: 0.,
            size: Vec2::ZERO,
            side: true,
            drawer: false,
            menu: false,
            anchor: Pos2::ZERO,
            moved: 0.,
            full: false,
            shown: None,
            under: None,
            heard: Default::default(),
            loud: Default::default(),
            windows: false,
            form_height: 470.,
            gate,
            review: review.then(|| qa::Review::new(ctx)),
            cmd: None,
            restore: None,
        }
    }
    fn dispatch(&mut self, ctx: &Context, a: Action) {
        let old = self.m.page;
        let dialog = self.m.panel;
        self.menu = false;
        if self.online_action(ctx, &a) {
            ctx.request_repaint();
            return;
        }
        let publishing =
            matches!(a, Action::Publish | Action::PublishPreset) && self.m.live.is_none();
        self.bridge.dispatch(ctx, &mut self.m, a);
        if publishing && self.m.live.is_some() {
            if self.m.real {
                self.presets.remember(&mut self.m, &self.bridge);
            }
            self.m.notify("Você está transmitindo");
        }
        if self.m.panel == Some(Panel::Source) && dialog.is_none() {
            self.presets.open();
            self.windows = if self.m.real {
                self.bridge.selected_window(&self.m.studio)
            } else {
                self.m.studio.source > 1
            };
        }
        self.settle(ctx, old, dialog);
        ctx.request_repaint();
    }
    /// Entrances and keyboard focus after a page or a panel changes.
    fn settle(&mut self, ctx: &Context, old: Page, dialog: Option<Panel>) {
        if self.m.page != old {
            self.motion.page_in(self.previous);
            self.drawer = false;
        }
        // Moving between tabs or steps of one surface does not reopen it.
        if dialog.is_none() && self.m.panel.is_some() {
            self.motion.sheet_in(self.previous);
        }
        if dialog != self.m.panel || old != self.m.page {
            let id = ctx.memory(|m| m.focused());
            if dialog.is_none() && self.m.panel.is_some() {
                self.restore = id
            }
            if let Some(id) = id {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
            if self.m.panel.is_none()
                && old == self.m.page
                && let Some(id) = self.restore.take()
            {
                ctx.memory_mut(|m| m.request_focus(id));
            }
            if matches!(self.m.panel, Some(Panel::NewGroup | Panel::Channel)) {
                ctx.memory_mut(|m| m.request_focus(Id::new("field")));
            }
        }
        if self.m.reduced {
            ctx.style_mut(|s| s.animation_time = 0.)
        } else if ctx.style().animation_time == 0. {
            ctx.style_mut(|s| s.animation_time = 0.15)
        }
    }
    fn act(&mut self, a: Action) {
        self.cmd = Some(a);
    }
    fn fullscreen(&mut self, ctx: &Context) {
        self.full = !self.full;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.full));
    }
    fn keys(&mut self, ctx: &Context) {
        let key = |k| ctx.input(|i| i.key_pressed(k));
        if key(Key::F8) {
            self.dispatch(ctx, Action::Revoke);
            return;
        }
        if key(Key::F11) {
            self.fullscreen(ctx)
        }
        if key(Key::Escape) {
            if self.menu {
                self.menu = false;
            } else if self.m.panel.is_some() {
                self.dispatch(ctx, Action::Back)
            } else if self.m.guest == Guest::Using {
                self.dispatch(ctx, Action::Use)
            } else if self.drawer {
                self.drawer = false
            } else if self.full {
                self.fullscreen(ctx)
            }
            return;
        }
        if self.m.panel.is_some()
            || self.menu
            || self.m.guest == Guest::Using
            || !self.online.signed_in()
        {
            return;
        }
        if ctx.input(|i| i.modifiers.command) {
            if key(Key::Home) {
                self.dispatch(ctx, Action::Go(Page::Home))
            }
            if key(Key::B) {
                self.toggle_side(ctx.content_rect().width())
            }
            if key(Key::Comma) {
                self.dispatch(ctx, Action::Open(Panel::Settings(Tab::Sound)))
            }
            if key(Key::M) {
                self.dispatch(ctx, Action::Mic)
            }
            if key(Key::D) {
                self.dispatch(ctx, Action::Mute)
            }
        } else if self.m.page == Page::Call && !ctx.wants_keyboard_input() {
            for (k, stage) in [
                (Key::Num1, Stage::Solo),
                (Key::Num2, Stage::Grid),
                (Key::Num3, Stage::People),
            ] {
                if key(k) {
                    self.dispatch(ctx, Action::Look(stage))
                }
            }
        }
    }
    fn sync(&mut self, ctx: &Context) {
        let now = self.begin.elapsed().as_secs_f64();
        self.m.step(now);
        let size = ctx.content_rect().size();
        // While the window changes size everything follows it at once.
        self.motion.still = self.m.reduced || size != self.size;
        self.size = size;
        self.motion.frame(now);
        self.updates.tick();
        self.video.frame();
        self.bridge
            .poll_with(ctx, &mut self.m, Some(&mut self.video));
        let (page, panel) = (self.m.page, self.m.panel);
        self.online.sync(&mut self.m, &mut self.bridge);
        let routes = self.online.routes();
        self.m.tune(routes.iter().map(|r| r.0).collect());
        self.bridge.tune(ctx, &self.m, &routes);
        self.video.retain(|id| {
            self.bridge
                .screen(id)
                .is_some_and(bridge::Screen::has_video)
        });
        if (self.m.page, self.m.panel) != (page, panel) {
            self.settle(ctx, page, panel);
        }
        if let Some(local) = &mut self.local {
            local.update(&mut self.m, !self.bridge.failure.is_empty());
        }
        let (focused, minimized) =
            ctx.input(|i| (i.focused, i.viewport().minimized.unwrap_or(false)));
        if !self.m.reduced && focused && !minimized {
            self.clock += (now - self.previous).min(0.08) as f32;
        }
        let dt = (now - self.previous).clamp(0., 0.1) as f32;
        self.previous = now;
        if ctx.input(|i| {
            i.pointer.is_moving() || i.pointer.any_down() || i.keys_down.len() + i.events.len() > 0
        }) || self.m.page != Page::Call
        {
            self.moved = now;
        }
        if let Some((sound, dialogue)) = &self.voices {
            let s = &sound.state;
            let listening = self.online.in_call();
            s.pause.store(!listening, Release);
            s.local.store(self.online.mic, Release);
            s.mute.store(self.online.muted, Release);
            let sample = if s.failed.load(Acquire) {
                (now * audio::RATE as f64) as usize
            } else {
                s.sample.load(Acquire)
            };
            self.online.speak(&dialogue.levels(sample), self.m.reduced);
        }
        let talking = self.listen(ctx, dt) && self.m.page == Page::Call;
        let drew_sky = self.sky.drew() | self.gate.drew();
        self.sky.frame(self.clock);
        self.gate.light(&self.sky.worlds);
        // Incoming video has its own repaint signal via Live::present(). Only run
        // continuous display-rate repaints when procedural scenery, motion or a
        // loading spinner is actually visible on a focused window.
        let waiting = self.m.page == Page::Call
            && self.m.wanted().iter().any(|id| {
                self.bridge
                    .screen(*id)
                    .is_some_and(|s| !s.has_video() && s.failure.is_empty())
            });
        let animate = !self.m.reduced && (drew_sky || waiting);
        if minimized || !focused {
            // Voices stay legible beside another window.
            let gap = if talking && !minimized { 66 } else { 250 };
            ctx.request_repaint_after(Duration::from_millis(gap));
        } else if animate || talking || self.motion.moving(now) {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
    fn toast(&mut self, ctx: &Context) {
        let Some(t) = &self.m.toast else { return };
        let (label, watch) = (t.text.clone(), t.watch);
        let screen = ctx.content_rect();
        let asking = self.bridge.ask.is_some() && self.m.panel.is_none();
        let life = (t.until - self.m.time) as f32;
        let show = if self.m.reduced {
            1.
        } else {
            (life * 6.).clamp(0., 1.)
        };
        let painter = ctx.layer_painter(LayerId::background());
        let room = screen.width() - 48. - if watch.is_some() { 100. } else { 0. };
        let w = width(&painter, &label, bold(14.)).min(room - 44.);
        let total = w + 44. + if watch.is_some() { 94. } else { 0. };
        let y = screen.top() + if asking { 274. } else { 74. };
        let b = r(
            screen.center().x - total / 2.,
            y - 8. * (1. - show),
            total,
            48.,
        );
        let mut open = false;
        Area::new(Id::new("notice"))
            .order(Order::Tooltip)
            .fixed_pos(b.min)
            .interactable(watch.is_some())
            .show(ctx, |ui| {
                ui.multiply_opacity(show);
                ui.allocate_space(b.size());
                let p = ui.painter().clone();
                shadow(&p, b, 17, 0.8);
                card(&p, b, 17, POP, white(0.12));
                fit(
                    &p,
                    b.left() + 22.,
                    b.center().y,
                    w + 1.,
                    &label,
                    bold(14.),
                    FG,
                );
                if watch.is_some() {
                    open = btn(
                        ui,
                        r(b.right() - 98., b.top() + 6., 92., 36.),
                        "notice-watch",
                        "",
                        "Assistir",
                        Primary,
                    );
                }
            });
        if open && let Some(id) = watch {
            self.dispatch(ctx, Action::Watch(id));
        }
    }
}
impl eframe::App for App {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if let Some(local) = &mut self.local {
            local.finish(&self.m);
        }
        if self.m.real {
            self.bridge.end_channel(&mut self.m);
            self.online = Default::default();
            telei::session::drain_workers(Duration::from_secs(4));
        }
        self.updates.finish();
    }
    fn raw_input_hook(&mut self, _: &Context, raw: &mut RawInput) {
        if let Some(rev) = &self.review {
            rev.input(raw)
        }
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.sync(ctx);
        self.keys(ctx);
        if let Some(mut rev) = self.review.take() {
            rev.advance(self, ctx);
            self.review = Some(rev)
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let (now, clock) = (self.previous, self.clock);
                let (face, inside) = (self.online.face(), self.online.signed_in());
                if self.gate.follow(face, inside, now, self.m.reduced) {
                    self.shell(ui);
                    let (p, b) = (ui.painter().clone(), ui.max_rect());
                    self.gate.curtain(&p, b, clock, now);
                } else {
                    self.access_page(ui);
                }
            });
        if let Some(panel) = self.m.panel {
            self.dialog(ctx, panel);
        }
        self.more(ctx);
        self.request(ctx);
        if let Some(a) = self.cmd.take() {
            self.dispatch(ctx, a)
        }
        self.toast(ctx);
        self.edges(ctx);
    }
}
fn main() -> eframe::Result<()> {
    let review = std::env::args().any(|s| s == "--qa" || s == "--fluxos" || s == "--qa-conta");
    let demo = review || std::env::args().any(|s| s == "--demo");
    let viewport = ViewportBuilder::default()
        .with_title(if demo {
            "Telei (demonstração)"
        } else {
            "Telei"
        })
        .with_icon(window_icon())
        .with_decorations(false)
        .with_inner_size([1440., 900.])
        .with_min_inner_size([560., 520.]);
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        vsync: true,
        renderer: eframe::Renderer::Wgpu,
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "Telei",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, review)))),
    )
}
