#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::too_many_arguments)]
#[path = "../../design/movimento/src/audio.rs"]
mod audio;
mod bridge;
mod comms;
mod demo;
mod hub;
mod illustration;
mod local;
mod model;
mod motion;
mod online;
mod paint;
mod shader;
mod sky;
use illustration::Scene;
use illustration::*;
mod call;
mod dialogs;
mod presets;
mod qa;
mod reel;
mod shell;
mod social;
mod studio;
#[cfg(test)]
mod tests;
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
    cmd: Option<Action>,
    sky: sky::Sky,
    art: Art,
    demo_audio: Option<(audio::Sound, Arc<audio::Dialogue>)>,
    levels: audio::Voices,
    mic: Option<audio::Mic>,
    begin: Instant,
    clock: f32,
    previous: f64,
    sidebar: bool,
    drawer: bool,
    fold: [bool; 2],
    full: bool,
    reel: Option<reel::Reel>,
    review: Option<qa::Review>,
    restore: Option<Id>,
    back: Page,
    spotlight: usize,
    friend_tab: usize,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>, review: bool) -> Self {
        let ctx = &cc.egui_ctx;
        setup(ctx);
        let mut m = Model::demo();
        let mut bridge = bridge::Bridge::default();
        let mut online = online::Online::default();
        if !review && !std::env::args().any(|s| s == "--demo" || s == "--filme") {
            bridge.configure(&mut m);
            online.restore();
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
            if let Ok(handle) = cc.window_handle()
                && let RawWindowHandle::Win32(h) = handle.as_raw()
            {
                unsafe {
                    let _ =
                        SetWindowDisplayAffinity(HWND(h.hwnd.get() as _), WDA_EXCLUDEFROMCAPTURE);
                }
            }
        }
        if !review {
            m.act(Action::Go(Page::Home))
        }
        let sky = sky::Sky::new(cc.wgpu_render_state.as_ref().unwrap());
        let local = local::Local::open(&mut m);
        if m.reduced {
            ctx.style_mut(|s| s.animation_time = 0.);
        }
        let art = Art::load(ctx);
        let demo_audio = (!m.real && !std::env::args().any(|s| s == "--qa-conta")).then(|| {
            let dialogue = Arc::new(audio::Dialogue::new());
            (audio::Sound::start(dialogue.clone(), true), dialogue)
        });
        Self {
            motion: Default::default(),
            presets: presets::Presets::load(local.as_ref(), &mut m),
            m,
            bridge,
            local,
            online,
            sky,
            art,
            demo_audio,
            levels: Default::default(),
            mic: None,
            begin: Instant::now(),
            clock: 0.,
            previous: 0.,
            sidebar: true,
            drawer: false,
            fold: [false; 2],
            full: false,
            reel: (!review && std::env::args().any(|s| s == "--filme"))
                .then(|| reel::Reel::new(ctx)),
            review: review.then(|| qa::Review::new(ctx)),
            cmd: None,
            restore: None,
            back: Page::Home,
            spotlight: 1,
            friend_tab: 0,
        }
    }
    fn dispatch(&mut self, ctx: &Context, a: Action) {
        let old = self.m.page;
        let dialog = self.m.panel;
        if matches!(a, Action::Go(Page::Settings | Page::Profile(_)))
            && !matches!(old, Page::Settings | Page::Profile(_))
        {
            self.back = if old == Page::Watch { Page::Home } else { old }
        }
        if self.m.real && self.online_action(ctx, &a) {
            ctx.request_repaint();
            return;
        }
        let publishing = self.m.real
            && matches!(a, Action::Publish | Action::PublishPreset)
            && self.m.live.is_none();
        self.bridge.dispatch(ctx, &mut self.m, a);
        if publishing && self.m.live.is_some() {
            self.presets.remember(&mut self.m, &self.bridge);
        }
        if self.m.panel == Some(Panel::Source) && dialog.is_none() {
            self.presets.open();
        }
        if self.m.page != old {
            self.motion.page_in(self.previous);
        }
        if self.m.panel != dialog && self.m.panel.is_some() {
            self.motion.sheet_in(self.previous);
        }
        if self.m.page != old || self.m.panel != dialog || self.m.page == Page::Call {
            self.drawer = false;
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
            if matches!(
                self.m.panel,
                Some(Panel::Edit | Panel::Add | Panel::Join | Panel::NewGroup | Panel::Channel(_))
            ) {
                ctx.memory_mut(|m| m.request_focus(Id::new("field")));
            }
        }
        if self.m.reduced {
            ctx.style_mut(|s| s.animation_time = 0.)
        } else if ctx.style().animation_time == 0. {
            ctx.style_mut(|s| s.animation_time = 0.15)
        }
        if !self.m.mic {
            self.mic = None;
        }
        ctx.request_repaint();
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
            if self.m.panel.is_some() {
                self.dispatch(ctx, Action::Back)
            } else if self.drawer {
                self.drawer = false
            } else if self.m.guest == Guest::Using {
                self.dispatch(ctx, Action::Use)
            } else if self.m.real && self.online.mic {
                self.online.mic = false;
            } else if self.m.mic {
                self.dispatch(ctx, Action::Mic)
            } else if self.full {
                self.fullscreen(ctx)
            } else if self.m.focus.is_some() && self.m.page == Page::Call {
                self.dispatch(ctx, Action::Grid)
            } else if matches!(self.m.page, Page::Settings | Page::Profile(_)) {
                self.dispatch(ctx, Action::Go(self.back))
            } else if self.m.page == Page::Watch {
                self.dispatch(ctx, Action::ExitViewer)
            }
            return;
        }
        if self.m.panel.is_some() || (self.m.real && self.m.guest == Guest::Using) {
            return;
        }
        if self.m.real && !self.online.signed_in() {
            return;
        }
        if ctx.input(|i| i.modifiers.command) {
            if key(Key::Home) {
                self.online.close_room();
                self.dispatch(ctx, Action::Go(Page::Home))
            }
            if key(Key::B) && !(self.m.real && self.m.page == Page::Watch) {
                self.toggle_side(ctx.content_rect().width())
            }
            if key(Key::Comma) {
                self.dispatch(ctx, Action::Go(Page::Settings))
            }
            if key(Key::M) {
                if self.m.real {
                    self.online.mic = false;
                } else {
                    self.dispatch(ctx, Action::Mic)
                }
            }
            if key(Key::D) {
                if self.m.real {
                    self.online.muted ^= true;
                } else {
                    self.dispatch(ctx, Action::Mute)
                }
            }
        } else if self.m.page == Page::Call && !ctx.wants_keyboard_input() && self.m.connected() {
            if key(Key::Space) && !self.m.real {
                self.dispatch(ctx, Action::Pause)
            }
            for (i, k) in [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
            ]
            .into_iter()
            .enumerate()
            {
                if key(k)
                    && let Some(&ix) = self.m.members().get(i)
                {
                    self.dispatch(ctx, Action::Focus(ix))
                }
            }
        }
    }
    fn sync(&mut self, ctx: &Context) {
        let now = self
            .reel
            .as_ref()
            .map_or_else(|| self.begin.elapsed().as_secs_f64(), reel::Reel::time);
        self.m.step(now);
        self.bridge.poll(ctx, &mut self.m);
        if self.m.real {
            let page = self.m.page;
            self.online.sync(&mut self.m, &mut self.bridge);
            if self.m.page != page {
                self.motion.page_in(now);
                self.drawer = false;
            }
        }
        if let Some(local) = &mut self.local {
            local.update(&mut self.m, !self.bridge.failure.is_empty());
        }
        if !self.m.paused && !self.m.reduced {
            self.clock += (now - self.previous).min(0.08) as f32;
        }
        self.previous = now;
        let listening =
            !self.m.real && self.m.connected() && self.m.voice.is_some() && !self.m.paused;
        if self.m.mic && self.mic.is_none() {
            self.mic = Some(audio::Mic::open())
        }
        if self.mic.as_ref().is_some_and(audio::Mic::failed) {
            self.mic = None;
            self.m.mic = false;
            self.m
                .notify("Microfone indisponível. Confira a entrada no Windows.");
        }
        if let Some((sound, dialogue)) = &self.demo_audio {
            let s = &sound.state;
            s.pause.store(!listening, Release);

            s.local.store(self.m.mic, Release);
            let sample = if self.reel.is_some() || s.failed.load(Acquire) {
                (now * audio::RATE as f64) as usize
            } else {
                s.sample.load(Acquire)
            };
            self.levels = if !listening {
                Default::default()
            } else if let Some(mic) = &self.mic {
                let mut local = audio::Voices::default();
                local[0] = mic.level();
                local
            } else {
                dialogue.levels(sample)
            };
            let members = self.m.members();
            let other_room = self
                .levels
                .iter()
                .enumerate()
                .any(|(i, v)| v[1] > 0.01 && !members.contains(&i));
            s.mute
                .store(self.m.muted || other_room || self.bridge.active(), Release);
            for (i, v) in self.levels.iter_mut().enumerate() {
                if !members.contains(&i) {
                    *v = [0.; 4]
                }
            }
            if self.m.reduced {
                for v in &mut self.levels {
                    *v = [0., if v[1] > 0.54 { 1. } else { 0. }, 0., 0.]
                }
            }
        }
        self.sky.frame(self.clock);
        // Give the animated artwork the display cadence in the foreground.
        // Incoming video has its own repaint signal.
        let moving = !self.m.reduced
            && !self.m.paused
            && (!self.m.real
                || self.m.panel.is_some()
                || !self.online.signed_in()
                || matches!(self.m.page, Page::Call | Page::Home | Page::Friends));
        let animating = !self.m.reduced
            && (self.motion.page_offset(now) > 0.01 || self.motion.sheet_offset(now) > 0.01);
        if (moving || animating) && ctx.input(|i| i.focused) {
            ctx.request_repaint()
        } else {
            ctx.request_repaint_after(Duration::from_millis(if self.m.reduced { 120 } else { 50 }));
        }
    }
    fn toast(&self, ctx: &Context) {
        if let Some((s, until)) = &self.m.toast {
            let b = ctx.content_rect();
            let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("notice")));
            let g = p.layout_no_wrap(s.clone(), bold(13.), FG);
            let dy = if self.m.reduced {
                0.
            } else {
                (1. - ((until - self.m.time) * 8.).min(1.) as f32) * 8.
            };
            let rect = center(b.center().x, b.bottom() - 40. + dy, g.size().x + 60., 42.);
            card(&p, rect, 13, rgb(0x302945), rgb(0x66577e));
            icon(&p, rect.left() + 22., rect.center().y, ic::INFO, 18., IRIS);
            p.galley(
                pos2(rect.left() + 39., rect.center().y - g.size().y / 2.),
                g,
                FG,
            );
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
    }
    fn raw_input_hook(&mut self, _: &Context, raw: &mut RawInput) {
        if let Some(rev) = &self.review {
            rev.input(raw)
        }
        if let Some(film) = &self.reel {
            film.input(raw)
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
                if self.m.real && !self.online.signed_in() {
                    self.access_page(ui);
                } else if self.m.real && self.m.page == Page::Watch {
                    self.online_watch(ui);
                } else {
                    self.shell(ui);
                }
            });
        if let Some(panel) = self.m.panel {
            self.dialog(ctx, panel);
        }
        if let Some(key) = self.online.watch_request.take() {
            self.bridge.request(ctx, &mut self.m, key);
        }
        if let Some(a) = self.cmd.take() {
            self.dispatch(ctx, a)
        }
        if self.m.panel.is_none() {
            self.bridge.permission_toast(ctx);
        }
        self.toast(ctx);
        if let Some(film) = &mut self.reel {
            film.finish_frame(ctx, &self.m);
        }
    }
}
fn main() -> eframe::Result<()> {
    let review = std::env::args().any(|s| s == "--qa" || s == "--fluxos" || s == "--qa-conta");
    let viewport = ViewportBuilder::default()
        .with_title(
            if review || std::env::args().any(|s| s == "--demo" || s == "--filme") {
                "Telei  ·  Constelação  ·  Demonstração local"
            } else {
                "Telei  ·  Constelação"
            },
        )
        .with_icon(window_icon())
        .with_inner_size(if review { [1440., 900.] } else { [1320., 820.] })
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
        "Telei Constelação",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, review)))),
    )
}
