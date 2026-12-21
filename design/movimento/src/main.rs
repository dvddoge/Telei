#![windows_subsystem = "windows"]
mod audio;
mod gpu;
mod shader;

use anyhow::{Result, ensure};
use audio::{Dialogue, Mic, RATE, Sound};
use gpu::{Frame, Gpu};
use std::{
    sync::{
        Arc,
        atomic::Ordering::{AcqRel, Acquire, Release},
    },
    time::Instant,
};
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorIcon, Fullscreen, Icon, Window, WindowId},
};

fn hit(size: PhysicalSize<u32>, cursor: PhysicalPosition<f64>) -> u8 {
    let (w, h) = (size.width as f64, size.height as f64);
    let scale = (w / 1440.).min(h / 900.);
    let x = (cursor.x - w * 0.5) / scale + 720.;
    let y = (cursor.y - h * 0.5) / scale + 450.;
    if (811.0..863.0).contains(&y) {
        for (l, r, id) in [
            (592., 644., 1),
            (654., 706., 2),
            (738., 938., 3),
            (1143., 1195., 4),
            (953., 1118., 5),
        ] {
            if (l..r).contains(&x) {
                return id;
            }
        }
    }
    if (x - 1394.).abs() < 19. && (y - 35.).abs() < 19. {
        return 4;
    }
    for i in 0..6 {
        let a = 382. + 518. * (i % 2) as f64;
        let b = 94. + 230. * (i / 2) as f64;
        if ((a..a + 504.).contains(&x) && (b..b + 216.).contains(&y))
            || ((119.0..332.0).contains(&x) && (y - 425. - 36. * i as f64).abs() < 18.)
        {
            return 10 + i;
        }
    }
    0
}
fn app_icon() -> Option<Icon> {
    let mut reader = png::Decoder::new(&include_bytes!("../assets/ui.png")[..])
        .read_info()
        .ok()?;
    let mut data = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut data).ok()?;
    let mut icon = Vec::new();
    for y in 22..118 {
        let offset = (y * 2880 + 33) * 4;
        icon.extend_from_slice(&data[offset..offset + 96 * 4]);
    }
    Icon::from_rgba(icon, 96, 96).ok()
}
struct Stage {
    window: Arc<Window>,
    gpu: Gpu,
    sound: Sound,
    dialogue: Arc<Dialogue>,
    mic: Option<Mic>,
    selected: Option<usize>,
    mic_error: bool,
    hover: u8,
    last: Instant,
    elapsed: f64,
    fallback: f64,
    frames: u32,
    benchmark: Option<Instant>,
    smoke: bool,
    preview: bool,
}
impl Stage {
    fn new(event_loop: &ActiveEventLoop, smoke: bool) -> Result<Self> {
        let size = event_loop
            .primary_monitor()
            .map(|m| m.size())
            .unwrap_or(PhysicalSize::new(1600, 1000));
        let scale =
            ((size.width as f32 * 0.94 / 1440.).min(size.height as f32 * 0.85 / 900.)).min(1.5);
        let attrs = Window::default_attributes()
            .with_title("Telei   ·   Constelação")
            .with_inner_size(PhysicalSize::new(
                (1440. * scale) as u32,
                (900. * scale) as u32,
            ))
            .with_min_inner_size(PhysicalSize::new(720, 450))
            .with_window_icon(app_icon())
            .with_visible(false);
        let window = Arc::new(event_loop.create_window(attrs)?);
        let gpu = pollster::block_on(Gpu::new(Some(window.clone())))?;
        let dialogue = Arc::new(Dialogue::new());
        let mut start = [[0.; 4]; 8];
        start[0][3] = -1.;
        gpu.show(start)?;
        if !smoke {
            window.set_visible(true);
        }
        let preview = std::env::args().any(|s| s == "--preview");
        let sound = Sound::start(dialogue.clone(), smoke || preview);
        let mut stage = Self {
            window,
            gpu,
            sound,
            dialogue,
            mic: None,
            selected: None,
            mic_error: false,
            hover: 0,
            last: Instant::now(),
            elapsed: 0.,
            fallback: 0.,
            frames: 0,
            benchmark: None,
            smoke,
            preview,
        };
        if smoke {
            stage.action(1);
            ensure!(stage.sound.state.pause.load(Acquire));
            stage.action(1);
            stage.action(14);
            ensure!(stage.selected == Some(4) && stage.mic.is_none());
            stage.selected = None;
        }
        Ok(stage)
    }
    fn disconnect(&mut self) {
        self.mic = None;
        self.sound.state.local.store(false, Release);
    }
    fn action(&mut self, id: u8) {
        match id {
            1 => {
                if self.mic.is_some() {
                    self.disconnect();
                }
                self.sound.state.pause.fetch_xor(true, AcqRel);
            }
            2 => {
                self.sound.state.mute.fetch_xor(true, AcqRel);
            }
            3 => {
                self.mic_error = false;
                if self.mic.is_some() {
                    self.disconnect();
                } else {
                    self.sound.state.local.store(true, Release);
                    self.sound.state.pause.store(false, Release);
                    self.mic = Some(Mic::open());
                }
            }
            4 => {
                let fullscreen = self
                    .window
                    .fullscreen()
                    .is_none()
                    .then_some(Fullscreen::Borderless(None));
                self.window.set_fullscreen(fullscreen);
            }
            5 => self.selected = Some((self.selected.unwrap_or(0) + 1) % 6),
            10..=15 => self.selected = Some((id - 10) as usize),
            _ => {}
        }
        self.window.request_redraw();
    }
    fn key(&mut self, key: KeyCode) {
        use KeyCode::*;
        match key {
            Space => self.action(1),
            KeyM => self.action(2),
            KeyV => self.action(3),
            F11 => self.action(4),
            Escape => {
                if self.mic.is_some() {
                    self.disconnect();
                } else if self.window.fullscreen().is_some() {
                    self.window.set_fullscreen(None);
                } else {
                    self.selected = None;
                }
            }
            _ => {
                if let Some(i) = [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6]
                    .iter()
                    .position(|&k| k == key)
                {
                    self.action(10 + i as u8);
                }
            }
        }
    }
    fn frame(&mut self) -> Frame {
        if self.mic.as_ref().is_some_and(Mic::failed) {
            self.disconnect();
            self.mic_error = true;
        }
        let s = &self.sound.state;
        let paused = s.pause.load(Acquire);
        let failed = s.failed.load(Acquire);
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f64();
        self.last = now;
        if !paused {
            self.elapsed += dt;
        }
        if !failed {
            self.fallback = s.sample.load(Acquire) as f64;
        } else if !paused && self.mic.is_none() {
            self.fallback += dt * RATE as f64;
        }
        let mut p = [[0.; 4]; 8];
        let slot = self.selected.unwrap_or(0);
        let id = if self.mic.is_some() {
            slot as f32
        } else if self.selected.is_some() {
            -2. - slot as f32
        } else {
            -1.
        };
        p[0] = [0., 0., self.elapsed as f32, id];
        let error = if self.mic_error {
            1.
        } else if failed && self.mic.is_none() {
            2.
        } else {
            0.
        };
        p[1] = [
            paused as u8 as f32,
            s.mute.load(Acquire) as u8 as f32,
            self.hover as f32,
            error,
        ];
        if let Some(mic) = &self.mic {
            p[2 + slot] = mic.level();
        } else {
            p[2..].copy_from_slice(
                &self
                    .dialogue
                    .levels(self.fallback as usize % self.dialogue.mix.len()),
            );
        }
        p
    }
    fn draw(&mut self) -> Result<bool> {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(false);
        }
        let data = self.frame();
        self.window.pre_present_notify();
        self.gpu.show(data)?;
        self.frames = self.frames.saturating_add(1);
        if self.smoke || self.preview {
            if self.frames == 15 {
                self.benchmark = Some(Instant::now());
            }
            if self.frames == 195 {
                let time = self.benchmark.unwrap().elapsed().as_secs_f64();
                let s = &self.sound.state;
                let count = s.sample.load(Acquire);
                let report = std::fs::write(
                    if self.smoke {
                        "qa/smoke.log"
                    } else {
                        "qa/preview-window.log"
                    },
                    format!(
                        "{}x{} | 180 frames em {:.3}s | {:.1} FPS | WASAPI {} amostras | falha={}\n",
                        size.width,
                        size.height,
                        time,
                        180. / time,
                        count,
                        s.failed.load(Acquire)
                    ),
                );
                if !self.smoke {
                    return Ok(false);
                }
                report?;
                ensure!(
                    count > 0 && !s.failed.load(Acquire),
                    "Saída WASAPI indisponível"
                );
                return Ok(true);
            }
        }
        Ok(false)
    }
}
#[derive(Default)]
struct App {
    stage: Option<Stage>,
    error: Option<anyhow::Error>,
    smoke: bool,
}
impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.stage.is_some() {
            return;
        }
        match Stage::new(event_loop, self.smoke) {
            Ok(mut stage) if self.smoke => {
                // A hidden window doesn't receive regular WM_PAINT events.
                loop {
                    match stage.draw() {
                        Ok(false) => continue,
                        Ok(true) => break,
                        Err(e) => {
                            self.error = Some(e);
                            break;
                        }
                    }
                }
                event_loop.exit();
            }
            Ok(stage) => {
                stage.window.request_redraw();
                self.stage = Some(stage);
            }
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(st) = &mut self.stage else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(sz) => {
                if sz.width != 0 && sz.height != 0 {
                    st.gpu.resize(sz.width, sz.height);
                    st.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                st.hover = hit(st.window.inner_size(), position);
                st.window.set_cursor(if st.hover == 0 {
                    CursorIcon::Default
                } else {
                    CursorIcon::Pointer
                });
                st.window.request_redraw();
            }
            WindowEvent::CursorLeft { .. } => {
                st.hover = 0;
                st.window.request_redraw();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => st.action(st.hover),
            WindowEvent::KeyboardInput { event, .. }
                if !event.repeat && event.state == ElementState::Pressed =>
            {
                if let PhysicalKey::Code(k) = event.physical_key {
                    st.key(k);
                }
            }
            WindowEvent::RedrawRequested => match st.draw() {
                Ok(true) => event_loop.exit(),
                Ok(false) => {}
                Err(e) => {
                    self.error = Some(e);
                    event_loop.exit();
                }
            },
            _ => {}
        }
    }
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(st) = &self.stage
            && !st.sound.state.pause.load(Acquire)
            && !st.window.is_minimized().unwrap_or(false)
        {
            st.window.request_redraw();
        }
    }
}
fn run() -> Result<()> {
    let smoke = std::env::args().any(|s| s == "--smoke");
    if smoke || std::env::args().any(|s| s == "--preview") {
        std::fs::create_dir_all("qa")?;
    }
    let mut app = App {
        smoke,
        ..Default::default()
    };
    EventLoop::new()?.run_app(&mut app)?;
    if let Some(e) = app.error {
        return Err(e);
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        let _ = std::fs::write(
            std::env::temp_dir().join("Telei-Constelacao.log"),
            format!("{e:#}"),
        );
        std::process::exit(1);
    }
}
#[test]
fn clicks_follow_letterboxing() {
    for (w, h) in [(1440, 900), (1920, 1080), (900, 1200)] {
        let size = PhysicalSize::new(w, h);
        let k = (w as f64 / 1440.).min(h as f64 / 900.);
        for (x, y, id) in [
            (838., 837., 3),
            (1169., 837., 4),
            (634., 197., 10),
            (1152., 657., 15),
            (141., 497., 12),
            (345., 65., 0),
        ] {
            let cursor = PhysicalPosition::new(
                w as f64 / 2. + (x - 720.) * k,
                h as f64 / 2. + (y - 450.) * k,
            );
            assert_eq!(hit(size, cursor), id);
        }
    }
}
