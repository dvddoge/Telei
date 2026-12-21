use crate::{
    audio::{self, Track},
    capture::{Capture, Display, Target},
    codec::{self, Codec, Format, Media},
    control::{self, Action, Device, Grant},
    net,
};
use anyhow::{Context, Result, ensure};
use bytes::Bytes;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering::*},
    },
    thread,
    time::{Duration, Instant},
};
use tokio::sync::{broadcast, mpsc, watch};
// Windows can unload the media DLLs while a detached decoder is still
// releasing COM objects. Track workers until app shutdown, never blocking
// the render thread when switching between sources or calls.
static WORKERS: Mutex<Vec<thread::JoinHandle<()>>> = Mutex::new(Vec::new());

pub fn track_worker(handle: thread::JoinHandle<()>) {
    let mut workers = WORKERS.lock().unwrap();
    workers.retain(|t| !t.is_finished());
    workers.push(handle);
}
pub(crate) fn spawn_media(run: impl FnOnce() + Send + 'static) {
    track_worker(thread::spawn(run));
}
pub fn drain_workers(timeout: Duration) -> bool {
    let started = Instant::now();
    loop {
        {
            let mut workers = WORKERS.lock().unwrap();
            workers.retain(|t| !t.is_finished());
            if workers.is_empty() {
                return true;
            }
        }
        if started.elapsed() >= timeout {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Access {
    Pending,
    Allowed(Grant),
    Denied,
    ViewOnly,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Command {
    Request,
    Input(u64, Action),
}
pub struct Peer {
    pub id: u64,
    pub name: String,
    pub fingerprint: String,
    pub access: watch::Sender<Access>,
    pub request: bool,
    pub link: String,
}
impl Peer {
    pub fn status(&self) -> Access {
        *self.access.borrow()
    }
    pub fn rights(&self) -> Grant {
        match self.status() {
            Access::Allowed(g) => g,
            _ => Grant::default(),
        }
    }
}
#[derive(Default)]
pub struct Room {
    pub peers: Vec<Peer>,
    pub device: Device,
    epoch: u64,
    view_only: bool,
    // Match the full endpoint ID, never the abbreviated code shown by the UI.
    endpoints: std::collections::HashMap<iroh::EndpointId, u64>,
}
impl Room {
    pub(crate) fn admit_request(&mut self, endpoint: iroh::EndpointId, peer: Peer) -> Result<()> {
        // A half-open connection might still occupy a slot after a network change.
        if let Some(&old) = self.endpoints.get(&endpoint) {
            self.remove(old);
        }
        ensure!(self.peers.len() < 6, "Sala cheia");
        self.endpoints.insert(endpoint, peer.id);
        self.peers.push(peer);
        Ok(())
    }
    pub fn controller(&self) -> Option<u64> {
        self.peers.iter().find(|p| p.rights().any()).map(|p| p.id)
    }
    pub fn decide(&mut self, id: u64, access: Access) {
        if matches!(access, Access::Allowed(g) if g.any())
            && self.controller().is_some_and(|p| p != id)
        {
            return;
        }
        let Some(p) = self.peers.iter_mut().find(|p| p.id == id) else {
            return;
        };
        if p.status() == Access::Denied {
            return;
        }
        if p.rights().any() {
            self.device.release();
        }
        self.epoch += 1;
        let next = if self.view_only && matches!(access, Access::Allowed(_)) {
            Access::ViewOnly
        } else if let Access::Allowed(mut grant) = access {
            if p.status() == Access::Pending && grant.any() {
                return;
            }
            grant.epoch = self.epoch;
            Access::Allowed(grant)
        } else {
            access
        };
        p.request = false;
        p.access.send_replace(next);
    }
    pub fn remove(&mut self, id: u64) {
        if self.controller() == Some(id) {
            self.device.release();
        }
        self.peers.retain(|p| p.id != id);
        self.endpoints.retain(|_, v| *v != id);
    }
    pub fn revoke(&mut self) -> bool {
        if let Some(id) = self.controller() {
            self.decide(id, Access::Allowed(Grant::default()));
            true
        } else {
            false
        }
    }
    pub fn command(&mut self, id: u64, display: Display, cmd: Command) {
        let Some(p) = self.peers.iter_mut().find(|p| p.id == id) else {
            return;
        };
        if let Access::Allowed(g) = p.status() {
            match cmd {
                Command::Request => p.request = true,
                Command::Input(epoch, event) if g.any() => {
                    self.device.apply(display, g, epoch, event)
                }
                _ => (),
            }
        }
    }
}
pub struct Live {
    stop: AtomicBool,
    pending: Mutex<Option<(Option<Display>, Format)>>,
    published: AtomicBool,
    pub failure: Mutex<Option<String>>,
    pub notice: Mutex<Option<String>>,
    pub invite: Mutex<String>,
    pub room: Mutex<Room>,
    pub tracks: Mutex<Vec<Track>>,
    pub frame: Mutex<Option<egui::ColorImage>>,
    pub stats: Mutex<String>,
    pub sound: broadcast::Sender<Bytes>,
    pub video: broadcast::Sender<(bool, Bytes)>,
    pub refresh: AtomicBool,
    pub(crate) congested: AtomicBool,
    pub audio: Mutex<audio::Buffer>,
    pub volume: AtomicU8,
    pub commands: mpsc::Sender<Command>,
    pub status: Mutex<Access>,
    pub link: Mutex<String>,
    pub since: Instant,
    pub fingerprint: Mutex<String>,
    ctx: egui::Context,
}
impl Live {
    pub fn new(ctx: &egui::Context, tracks: Vec<Track>) -> (Arc<Self>, mpsc::Receiver<Command>) {
        let (commands, rx) = mpsc::channel(128);
        (
            Arc::new(Self {
                ctx: ctx.clone(),
                stop: false.into(),
                pending: Default::default(),
                published: false.into(),
                failure: Default::default(),
                notice: Default::default(),
                invite: Default::default(),
                room: Default::default(),
                tracks: Mutex::new(tracks),
                frame: Default::default(),
                stats: Default::default(),
                refresh: true.into(),
                congested: false.into(),
                sound: broadcast::channel(10).0,
                video: broadcast::channel(5).0,
                audio: Default::default(),
                volume: 100.into(),
                commands,
                status: Mutex::new(Access::Pending),
                link: Mutex::new("Conectando…".into()),
                since: Instant::now(),
                fingerprint: Default::default(),
            }),
            rx,
        )
    }
    pub fn done(&self) -> bool {
        self.stop.load(Acquire)
    }
    pub fn end(&self) {
        self.stop.store(true, Release);
        let mut room = self.room.lock().unwrap();
        room.revoke();
        room.peers.clear();
        room.endpoints.clear();
        self.ctx.request_repaint();
    }
    pub fn fail(&self, err: impl ToString) {
        if !self.done() {
            self.failure.lock().unwrap().replace(err.to_string());
            self.end();
        }
    }
    pub fn warn(&self, msg: String) {
        *self.notice.lock().unwrap() = Some(msg);
        self.ctx.request_repaint();
    }
    pub fn show(&self, w: u32, h: u32, rgba: &[u8]) {
        *self.frame.lock().unwrap() = Some(egui::ColorImage::from_rgba_premultiplied(
            [w as usize, h as usize],
            rgba,
        ));
        self.ctx.request_repaint();
    }
    pub fn send(&self, command: Command) {
        if self.commands.try_send(command).is_err() {
            self.fail("Canal de controle congestionado. A sessão foi encerrada por segurança.");
        }
    }
    pub fn host(
        ctx: &egui::Context,
        screen: impl Into<Target>,
        f: Format,
        tracks: Vec<Track>,
        preview: bool,
    ) -> Arc<Self> {
        let screen = screen.into();
        let monitor = screen.monitor();
        let (live, _) = Self::new(ctx, tracks);
        live.room.lock().unwrap().view_only = monitor.is_none();
        *live.pending.lock().unwrap() = Some((monitor, f));
        let l = live.clone();
        spawn_media(move || {
            if let Err(e) = produce(&l, screen, f) {
                l.fail(format!("Falha no vídeo · {e:#}"));
            }
        });
        if !preview {
            live.publish();
        }
        live
    }

    /// Promote the existing preview. The capture item stays on its original
    /// Windows worker and is released there before COM shuts down.
    pub fn publish(self: &Arc<Self>) -> bool {
        let Some((monitor, format)) = self.pending.lock().unwrap().take() else {
            return false;
        };
        if self.done() {
            return false;
        }
        self.published.store(true, Release);
        let l = self.clone();
        spawn_media(move || audio::mixer(l));
        net::run(self.clone(), net::Role::Host(monitor, format));
        if monitor.is_some() {
            let l = self.clone();
            spawn_media(move || {
                while !l.done() {
                    if control::emergency() && l.room.lock().unwrap().revoke() {
                        l.warn("Controle remoto revogado por F8.".into());
                    }
                    thread::sleep(Duration::from_millis(12));
                }
            });
        }
        true
    }
    pub fn join(ctx: &egui::Context, ticket: &str, name: String) -> Result<Arc<Self>> {
        let ticket = net::Ticket::read(ticket)?;
        let (live, rx) = Self::new(ctx, vec![]);
        net::run(live.clone(), net::Role::Guest(ticket, name, rx));
        Ok(live)
    }
}
// All viewers share an encoder. Downshift on sustained backpressure from any
// route, and probe upward slowly after eight stable one-second intervals.
struct Bitrate {
    ceiling: u32,
    target: u32,
    stable: u8,
    slow: u8,
}
impl Bitrate {
    fn new(ceiling: u32) -> Self {
        Self {
            ceiling,
            target: ceiling,
            stable: 0,
            slow: 0,
        }
    }

    fn sample(&mut self, congested: bool) -> bool {
        let before = self.target;
        if congested {
            self.stable = 0;
            self.slow += 1;
            if self.slow == 2 {
                self.slow = 0;
                self.target = (self.target * 3 / 4).max(1);
            }
        } else {
            self.slow = 0;
            self.stable += 1;
            if self.stable == 8 {
                self.stable = 0;
                self.target = (self.target + (self.ceiling / 10).max(1)).min(self.ceiling);
            }
        }
        self.target != before
    }
}

#[test]
fn bitrate_bounds_and_recovery_over_a_long_session() {
    for limit in [1, 4, 18, 50, 60] {
        let mut rate = Bitrate::new(limit);
        assert!(!rate.sample(true));
        assert!(!rate.sample(false));
        for _ in 0..60 {
            rate.sample(true);
        }
        assert_eq!(rate.target, 1);
        for _ in 0..7 {
            assert!(!rate.sample(false));
        }
        assert_eq!(rate.sample(false), limit > 1);
        for _ in 0..86_400 {
            rate.sample(false);
        }
        assert_eq!(rate.target, limit);
    }
}

fn produce(l: &Live, screen: Target, f: Format) -> Result<()> {
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { RoUninitialize() };
        }
    }
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    let _apartment = Apartment;
    let _media = Media::start()?;
    f.validate()?;
    let mut cap = Capture::new(screen.clone()).context("Captura do Windows")?;
    let mut encoder = None;
    let mut rate = Bitrate::new(f.mbps);
    let mut frame = Vec::new();
    let (w, h) = (f.w, f.h);
    let mut last = Instant::now();
    let mut refreshed = false;
    let mut last_view = last - Duration::from_secs(1);
    let mut last_key = last;
    let mut stats = last;
    let mut frames = 0;
    let mut bytes = 0;
    let period = Duration::from_secs_f64(1. / f.fps as f64);
    let mut due = Instant::now();
    while !l.done() {
        let preview = !l.published.load(Acquire);
        if !preview && encoder.is_none() {
            encoder = Some(Codec::new(f, true).context("Codificador H.264 do Windows")?);
            frame.clear();
            last = Instant::now();
            refreshed = false;
        }
        let watching = l.video.receiver_count() > 0;
        let had_frame = !frame.is_empty();
        let new = cap.read(w, h, &mut frame)?;
        if had_frame && frame.is_empty() {
            last = Instant::now();
            refreshed = false;
        }
        if new {
            last = Instant::now();
            refreshed = false;
        } else if !refreshed
            && last.elapsed() >= Duration::from_millis(if frame.is_empty() { 600 } else { 6000 })
        {
            cap.refresh().context("Atualização da captura")?;
            refreshed = true;
        }
        ensure!(
            last.elapsed() < Duration::from_secs(10),
            "Sem novos quadros da fonte"
        );
        if !frame.is_empty()
            && (new
                || (watching
                    && (l.refresh.load(Relaxed) || last_key.elapsed() >= Duration::from_secs(1))))
        {
            if last_view.elapsed() >= Duration::from_millis(if preview { 33 } else { 100 }) {
                let step = (w / 680).max(1) as usize;
                let (pw, ph) = (w as usize / step, h as usize / step);
                let mut rgba = Vec::with_capacity(pw * ph * 4);
                for row in frame.chunks_exact(w as usize * 4).step_by(step).take(ph) {
                    for p in row.as_chunks::<4>().0.iter().step_by(step).take(pw) {
                        rgba.extend([p[2], p[1], p[0], 255]);
                    }
                }
                l.show(pw as u32, ph as u32, &rgba);
                last_view = Instant::now();
            }
            if watching && let Some(enc) = encoder.as_mut() {
                let force =
                    l.refresh.swap(false, AcqRel) || last_key.elapsed() >= Duration::from_secs(1);
                for data in enc.compress(&frame, force)? {
                    let idr = codec::is_idr(&data);
                    if idr {
                        last_key = Instant::now();
                    }
                    bytes += data.len();
                    frames += 1;
                    let _ = l.video.send((idr, Bytes::from(data)));
                }
            }
        }
        if stats.elapsed() >= Duration::from_secs(1) {
            screen.check()?;
            let seconds = stats.elapsed().as_secs_f32();
            let congested = l.congested.swap(false, Relaxed);
            if watching && rate.sample(congested) {
                // A new transform guarantees the requested rate even when the
                // driver lacks live reconfiguration. Restart on a fresh GOP.
                let format = Format {
                    mbps: rate.target,
                    ..f
                };
                encoder = Some(Codec::new(format, true).context("Ajuste de bitrate H.264")?);
                l.refresh.store(true, Release);
            }
            *l.stats.lock().unwrap() = if watching {
                format!(
                    "{:.0} fps   ·   {:.1} Mb/s   ·   alvo {} Mb/s",
                    frames as f32 / seconds,
                    bytes as f32 * 8e-6 / seconds,
                    rate.target
                )
            } else {
                String::new()
            };
            frames = 0;
            bytes = 0;
            stats = Instant::now();
        }
        due += if watching {
            period
        } else {
            Duration::from_millis(33)
        };
        if due < Instant::now() {
            due = Instant::now();
        }
        thread::sleep(due.saturating_duration_since(Instant::now()));
    }
    Ok(())
}
