//! Owns the Windows sessions. One broadcast of this PC and any number of
//! independent screens from other people. The demonstration opens no transport.
use super::*;
use telei::{
    audio::{self as media, Source, Track as Channel},
    capture::{self, Target},
    codec::Format,
    control::{Action as Input, Grant},
    session::{Access as Permission, Command, Live, PREVIEW, Profile},
};

/// A screen that left the stage stays connected this long, so going back is
/// instant and forgetting it does not keep spending someone's upload.
const GRACE: Duration = Duration::from_secs(6);

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Preview,
    Host,
}

struct Session {
    role: Role,
    live: Arc<Live>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.live.end();
    }
}

#[derive(Default, Clone)]
pub struct Viewer {
    pub id: u64,
    pub name: String,
    pub fingerprint: String,
    pub route: String,
}

/// Someone asked for control. The choice belongs to that person and is
/// discarded if anyone else takes the place.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub id: u64,
    pub name: String,
    pub code: String,
    pub busy: bool,
    /// When the request appeared. A click made before that is not an answer.
    pub since: Instant,
}
impl Ask {
    pub fn armed(&self) -> bool {
        !self.busy && self.since.elapsed() > Duration::from_millis(700)
    }
}

/// The screen of one person in the room.
pub struct Screen {
    pub id: u64,
    route: String,
    live: Option<Arc<Live>>,
    pub frame: Option<TextureHandle>,
    pub video_size: Option<Vec2>,
    pub haze: Option<TextureHandle>,
    hazed: Instant,
    taken: Instant,
    idle: Option<Instant>,
    pub grant: Grant,
    pub view_only: bool,
    pub link: String,
    pub code: String,
    pub failure: String,
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.hang_up();
    }
}

impl Screen {
    fn new(id: u64, route: String, live: Option<Arc<Live>>) -> Self {
        let now = Instant::now();
        Self {
            id,
            route,
            live,
            frame: None,
            video_size: None,
            haze: None,
            hazed: now - Duration::from_secs(9),
            taken: now - Duration::from_secs(9),
            idle: None,
            grant: Grant::default(),
            view_only: false,
            link: String::new(),
            code: String::new(),
            failure: String::new(),
        }
    }
    pub fn has_video(&self) -> bool {
        self.frame.is_some() || self.video_size.is_some()
    }
    fn hang_up(&mut self) {
        if let Some(live) = self.live.take() {
            live.end();
        }
        self.video_size = None;
        self.grant = Grant::default();
        self.link.clear();
        self.code.clear();
    }
    /// A lost connection, for the visual review.
    pub fn lost(id: u64, failure: &str) -> Self {
        let mut s = Self::new(id, format!("demonstração-{id}"), None);
        s.failure = failure.into();
        s
    }
}

#[derive(Default)]
pub struct Bridge {
    session: Option<Session>,
    pub screens: Vec<Screen>,
    /// Whose computer receives the mouse and keyboard right now.
    using: Option<u64>,
    modifiers: Modifiers,
    pub targets: Vec<Target>,
    pub view_only: bool,
    pub stats: String,
    pub invite_ready: bool,
    sources: Vec<Source>,
    pub viewers: [Viewer; 6],
    pub ask: Option<Ask>,
    pub peaks: Vec<f32>,
    pub frame: Option<TextureHandle>,
    /// The light of my own picture, for what surrounds it.
    pub haze: Option<TextureHandle>,
    hazed: Option<Instant>,
    shown: bool,
    pub failure: String,
    pub name: String,
}

impl Bridge {
    pub fn configure(&mut self, m: &mut Model) {
        m.real = true;
        self.name = m.people[0].name.clone();
        m.studio.tracks.truncate(2);
        self.sources = vec![Source::System, Source::Mic];
    }

    pub fn programs(&mut self, m: &mut Model) {
        // Preserve selections by process identity, never by position in the new list.
        // WASAPI needs an MTA thread, while the window can already be in an STA.
        let Ok(Ok(apps)) = std::thread::spawn(media::programs).join() else {
            m.notify("Não foi possível listar os aplicativos com som");
            return;
        };
        let mut tracks = m.studio.tracks[..2].to_vec();
        for app in &apps {
            if let Source::App(pid, name) = app {
                let old = self.sources.iter().position(|s| s == app);
                tracks.push(
                    old.map(|i| m.studio.tracks[i].clone())
                        .unwrap_or_else(|| Track {
                            name: format!("{name} ({pid})"),
                            on: false,
                            gain: 85,
                        }),
                );
            }
        }
        self.sources.truncate(2);
        self.sources.extend(apps);
        m.studio.tracks = tracks;
    }

    fn channels(&self, studio: &Studio) -> Vec<Channel> {
        self.sources
            .iter()
            .zip(&studio.tracks)
            .map(|(src, t)| {
                let mut channel = Channel::new(src.clone(), t.on);
                channel.gain = t.gain;
                channel
            })
            .collect()
    }

    pub fn selected_window(&self, s: &Studio) -> bool {
        matches!(self.targets.get(s.source), Some(Target::Window(_)))
    }

    pub fn refresh(&mut self, m: &mut Model) {
        let next = capture::targets();
        let old = self.targets.get(m.studio.source);
        m.studio.source = if self.targets.is_empty() && m.studio.source == 0 {
            0
        } else {
            old.and_then(|t| next.iter().position(|v| v.same_source(t)))
                .unwrap_or(usize::MAX)
        };
        self.targets = next;
        self.failure.clear();
    }

    pub fn format(&self, s: &Studio) -> Option<Format> {
        let (w, h) = self.targets.get(s.source)?.dimensions(s.res);
        Some(Format {
            w,
            h,
            fps: s.fps,
            mbps: s.rate,
        })
    }

    /// Ends what this PC is sending. Screens of other people continue.
    pub fn clear(&mut self) {
        self.session = None;
        self.frame = None;
        self.haze = None;
        self.hazed = None;
        self.shown = false;
        self.viewers = Default::default();
        self.ask = None;
        self.peaks.clear();
        self.stats.clear();
        self.view_only = false;
        self.invite_ready = false;
    }

    /// The preview has a picture of the source selected now.
    pub fn ready(&self) -> bool {
        self.shown
    }
    /// Capturing, either for the preview or for the room.
    pub fn active(&self) -> bool {
        self.session.is_some()
    }
    fn role(&self) -> Option<Role> {
        self.session.as_ref().map(|s| s.role)
    }
    pub fn screen(&self, id: u64) -> Option<&Screen> {
        self.screens.iter().find(|s| s.id == id)
    }

    fn preview(&mut self, ctx: &Context, m: &mut Model) {
        let s = &m.studio;
        let Some(format) = self.format(s) else {
            self.clear();
            return;
        };
        let screen = self.targets[s.source].clone();
        // The last picture stays until the new source delivers its own.
        let old = self.frame.take();
        self.clear();
        self.failure.clear();
        if let Err(e) = screen.check().and_then(|_| format.validate()) {
            self.failure = e.to_string();
            return;
        }
        self.frame = old;
        self.view_only = screen.monitor().is_none();
        let profile = match s.profile {
            1 => Profile::Movie,
            2 => Profile::Reading,
            _ => Profile::Game,
        };
        let live = Live::host(ctx, screen, format, self.channels(s), true, profile);
        self.session = Some(Session {
            role: Role::Preview,
            live,
        });
    }

    fn join(&self, ctx: &Context, route: &str) -> Result<Arc<Live>, String> {
        let name = self.name.trim();
        if hub::validate_profile(name, "", 0).is_err() {
            return Err("Use um nome de 1 a 24 letras ou números no perfil.".into());
        }
        Live::join(ctx, route, name.to_owned())
            .map_err(|_| "Não foi possível conectar a essa tela.".into())
    }

    /// Connects the screens on the stage and lets go of the others.
    pub fn tune(&mut self, ctx: &Context, m: &Model, routes: &[(u64, String)]) {
        if !m.real {
            return;
        }
        let wanted = m.wanted();
        self.screens.retain(|s| {
            routes
                .iter()
                .any(|(id, route)| *id == s.id && *route == s.route)
        });
        for (id, route) in routes {
            if !wanted.contains(id) {
                continue;
            }
            let at = self.screens.iter().position(|s| s.id == *id);
            if at.is_some_and(|i| {
                self.screens[i].live.is_some() || !self.screens[i].failure.is_empty()
            }) {
                continue;
            }
            let (live, failure) = match self.join(ctx, route) {
                Ok(live) => (Some(live), String::new()),
                Err(e) => (None, e),
            };
            let screen = match at {
                Some(i) => &mut self.screens[i],
                None => {
                    self.screens.push(Screen::new(*id, route.clone(), None));
                    self.screens.last_mut().unwrap()
                }
            };
            screen.live = live;
            screen.failure = failure;
        }
        for s in &mut self.screens {
            let on = wanted.contains(&s.id);
            if on {
                s.idle = None;
            } else {
                s.failure.clear();
                if s.idle.get_or_insert_with(Instant::now).elapsed() > GRACE {
                    s.hang_up();
                }
            }
            if let Some(live) = &s.live {
                let volume = if on && m.sound == Some(s.id) {
                    m.volume
                } else {
                    0
                };
                live.volume.store(volume, Release);
            }
        }
    }

    pub fn retry(&mut self, id: u64) {
        if let Some(s) = self.screens.iter_mut().find(|s| s.id == id) {
            s.hang_up();
            s.failure.clear();
        }
    }

    pub fn invitation(&self) -> Option<String> {
        let session = self.session.as_ref()?;
        if session.role != Role::Host || session.live.done() {
            return None;
        }
        let invite = session.live.invite.lock().unwrap().clone();
        (!invite.is_empty()).then_some(invite)
    }

    pub fn end_channel(&mut self, m: &mut Model) {
        self.clear();
        self.release();
        self.screens.clear();
        m.leave();
    }

    fn decide(&self, m: &mut Model, i: usize, permission: Permission) {
        let Some(session) = &self.session else { return };
        let id = self.viewers[i].id;
        let mut room = session.live.room.lock().unwrap();
        if matches!(permission, Permission::Allowed(g) if g.any())
            && room.controller().is_some_and(|c| c != id)
        {
            m.error = "Outra pessoa está no controle. Retire o acesso dela antes.".into();
            return;
        }
        room.decide(id, permission);
        m.act(Action::Open(Panel::Controls));
    }

    /// Answers the request of that person. No rights means a refusal.
    pub fn answer(&mut self, m: &mut Model, id: u64, rights: Rights) {
        let Some(ask) = self.ask.take_if(|a| a.id == id) else {
            return;
        };
        if !m.real {
            if rights.any() {
                m.access[0] = Access::Watching(rights);
            }
            return;
        }
        let Some(session) = self.session.as_ref().filter(|s| s.role == Role::Host) else {
            return;
        };
        let mut room = session.live.room.lock().unwrap();
        if room.peers.iter().any(|p| p.id == ask.id && p.request) {
            room.decide(
                ask.id,
                Permission::Allowed(Grant {
                    mouse: rights.mouse,
                    keys: rights.keys,
                    epoch: 0,
                }),
            );
        }
    }

    /// Lets go of every key and button held on the other computer.
    fn release(&mut self) {
        if let Some(id) = self.using.take()
            && let Some(s) = self.screen(id)
            && let Some(live) = &s.live
        {
            live.send(Command::Input(s.grant.epoch, Input::Reset));
        }
        self.modifiers = Default::default();
    }

    fn follow_control(&mut self, m: &mut Model) {
        let next = (m.guest == Guest::Using && m.stage == Stage::Solo && m.page == Page::Call)
            .then_some(m.focus)
            .flatten();
        if self.using != next {
            self.release();
            self.using = next;
        }
        if next.is_none() && m.guest == Guest::Using {
            m.guest = Guest::Granted;
        }
    }

    pub fn dispatch(&mut self, ctx: &Context, m: &mut Model, a: Action) {
        if !m.real {
            m.act(a);
            return;
        }
        let panel = m.panel;
        let role = self.role();
        let mix = matches!(a, Action::Track(_) | Action::Gain(..));
        let recast = matches!(
            a,
            Action::ChooseSource(_)
                | Action::Resolution(_)
                | Action::FrameRate(_)
                | Action::BitRate(_)
                | Action::SetProfile(_)
        );
        match a {
            Action::Publish | Action::PublishPreset => {
                if panel != Some(Panel::Source) || role == Some(Role::Host) || !m.voice {
                    return;
                }
                if matches!(a, Action::PublishPreset) {
                    // Validate the saved target through the same capture path as
                    // a manual preview, then publish it without a second click.
                    self.preview(ctx, m);
                } else if !self.ready() || self.format(&m.studio).is_none() {
                    m.notify("Aguarde a prévia aparecer");
                    return;
                }
                if let Some(s) = self.session.as_mut()
                    && s.live.publish()
                {
                    s.role = Role::Host;
                    m.act(Action::Publish);
                } else if !self.failure.is_empty() {
                    m.notify(self.failure.clone());
                }
                return;
            }
            Action::Open(Panel::Source) if !m.voice || role == Some(Role::Host) => return,
            Action::ChooseSource(i) if i >= self.targets.len() => return,
            Action::ChooseSource(i) if m.live.is_none() => {
                // Sharing one window must not carry sound picked for a monitor.
                if i != m.studio.source && matches!(self.targets[i], Target::Window(_)) {
                    for track in &mut m.studio.tracks {
                        track.on = false;
                    }
                }
                m.act(a);
            }
            Action::Open(Panel::Access(_)) | Action::Apply(_) if self.view_only => return,
            Action::Refuse(i) => self.decide(m, i, Permission::Denied),
            Action::Apply(i) if panel != Some(Panel::Access(i)) => return,
            Action::Apply(i) => self.decide(
                m,
                i,
                Permission::Allowed(Grant {
                    keys: m.rights.keys,
                    mouse: m.rights.mouse,
                    epoch: 0,
                }),
            ),
            Action::Revoke => {
                if m.guest == Guest::Using {
                    m.guest = Guest::Granted;
                }
                if role == Some(Role::Host)
                    && let Some(s) = &self.session
                {
                    s.live.room.lock().unwrap().revoke();
                    let guest = m.guest;
                    m.act(Action::Revoke);
                    m.guest = guest;
                }
            }
            Action::Ask => {
                if m.guest == Guest::Idle
                    && let Some(s) = m.focus.and_then(|id| self.screen(id))
                    && let Some(live) = &s.live
                    && s.has_video()
                    && !s.view_only
                {
                    live.send(Command::Request);
                    m.act(a);
                }
            }
            Action::Use if m.guest != Guest::Using => {
                if m.focus
                    .and_then(|id| self.screen(id))
                    .is_some_and(|s| s.grant.any() && s.has_video())
                {
                    m.act(a);
                }
            }
            _ => m.act(a),
        }
        if let Some(session) = &self.session {
            match session.role {
                Role::Preview if m.panel != Some(Panel::Source) => self.clear(),
                Role::Host if m.live.is_none() => self.clear(),
                _ if mix => *session.live.tracks.lock().unwrap() = self.channels(&m.studio),
                _ => {}
            }
        }
        if m.live.is_none() && m.panel == Some(Panel::Source) {
            if panel != m.panel {
                self.refresh(m);
                self.programs(m);
                self.preview(ctx, m);
            } else if recast {
                self.preview(ctx, m);
            }
        } else if m.panel == Some(Panel::Mixer) && panel != m.panel && m.live.is_none() {
            self.programs(m);
        }
        self.follow_control(m);
    }

    fn sync_room(&mut self, live: &Live, m: &mut Model) {
        let room = live.room.lock().unwrap();
        // A slot can be reused. Never apply a previous occupant's pending confirmation.
        for (i, viewer) in self.viewers.iter_mut().enumerate() {
            let peer = room
                .peers
                .iter()
                .find(|p| p.id == viewer.id && p.status() != Permission::Denied);
            if peer.is_none() && viewer.id != 0 {
                if m.panel == Some(Panel::Access(i)) {
                    m.rights = Rights::default();
                    m.act(Action::Open(Panel::Controls));
                }
                *viewer = Viewer::default();
                m.access[i] = Access::Outside;
            }
        }
        for p in &room.peers {
            let access = match p.status() {
                Permission::ViewOnly => Access::Watching(Rights::default()),
                Permission::Allowed(g) => Access::Watching(Rights {
                    mouse: g.mouse,
                    keys: g.keys,
                }),
                Permission::Pending | Permission::Denied => continue,
            };
            let Some(i) = self
                .viewers
                .iter()
                .position(|v| v.id == p.id)
                .or_else(|| self.viewers.iter().position(|v| v.id == 0))
            else {
                continue;
            };
            let v = &mut self.viewers[i];
            if v.id == 0 {
                m.notify(format!("{} está assistindo", p.name));
            }
            *v = Viewer {
                id: p.id,
                name: p.name.clone(),
                fingerprint: p.fingerprint.clone(),
                route: p.link.clone(),
            };
            m.access[i] = access;
        }
        let kept = self.ask.take();
        self.ask = room.peers.iter().find(|p| p.request).map(|p| Ask {
            id: p.id,
            name: p.name.clone(),
            code: p.fingerprint.clone(),
            busy: room.controller().is_some_and(|c| c != p.id),
            since: kept
                .filter(|k| k.id == p.id)
                .map_or_else(Instant::now, |k| k.since),
        });
    }

    fn poll_session(&mut self, ctx: &Context, m: &mut Model) {
        let Some(session) = &self.session else { return };
        let role = session.role;
        let live = session.live.clone();
        let (focused, minimized) =
            ctx.input(|i| (i.focused, i.viewport().minimized.unwrap_or(false)));
        // My own picture is only drawn where I can see it, and slows down when
        // I leave this window for the game.
        let mirror = match role {
            Role::Preview => Mirror::Small,
            Role::Host => m.mirror(),
        };
        let away = role == Role::Host && !focused;
        live.set_preview(
            match mirror {
                _ if minimized => 0,
                Mirror::Off => 0,
                Mirror::Small => PREVIEW,
                Mirror::Large => 1280,
            },
            Duration::from_millis(if away { 500 } else { 33 }),
        );
        let idle = minimized || (role == Role::Host && !focused);
        ctx.request_repaint_after(Duration::from_millis(if idle { 250 } else { 80 }));
        if live.done() {
            let failure = live
                .failure
                .lock()
                .unwrap()
                .take()
                .unwrap_or_else(|| "A captura terminou".into());
            self.clear();
            self.failure = failure;
            if role == Role::Host {
                m.act(Action::Stop);
                m.notify(self.failure.clone());
            }
            return;
        }
        if let Some(msg) = live.notice.lock().unwrap().take() {
            m.notify(msg)
        }
        if let Some(frame) = live.frame.lock().unwrap().take() {
            if mirror != Mirror::Off && !minimized {
                if mirror == Mirror::Large
                    && self
                        .hazed
                        .is_none_or(|t| t.elapsed() > Duration::from_millis(600))
                {
                    self.hazed = Some(Instant::now());
                    show(ctx, &mut self.haze, Arc::new(haze(&frame)));
                }
                show(ctx, &mut self.frame, frame);
            }
            self.shown = true;
        }
        self.stats = live.stats.lock().unwrap().clone();
        self.invite_ready = role == Role::Host && !live.invite.lock().unwrap().is_empty();
        if role == Role::Host {
            let asking = self.ask.as_ref().map(|a| a.id);
            self.sync_room(&live, m);
            if self.ask.as_ref().is_some_and(|a| Some(a.id) != asking) {
                ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                    UserAttentionType::Informational,
                ));
            }
            let tracks = live.tracks.lock().unwrap();
            self.peaks = tracks.iter().map(|t| t.peak).collect();
            for (t, channel) in m.studio.tracks.iter_mut().zip(tracks.iter()) {
                t.on = channel.on;
            }
        }
    }

    #[allow(dead_code)]
    pub fn poll(&mut self, ctx: &Context, m: &mut Model) {
        self.poll_with(ctx, m, None);
    }

    pub fn poll_with(
        &mut self,
        ctx: &Context,
        m: &mut Model,
        mut video: Option<&mut crate::video::Video>,
    ) {
        if !m.real {
            return;
        }
        self.poll_session(ctx, m);
        let grid = m.stage == Stage::Grid;
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        for s in &mut self.screens {
            let Some(live) = s.live.clone() else { continue };
            live.set_nv12_output(video.is_some());
            ctx.request_repaint_after(Duration::from_millis(if minimized { 250 } else { 80 }));
            let focused = m.focus == Some(s.id);
            if live.done() {
                let failure = live.failure.lock().unwrap().take();
                s.hang_up();
                s.failure = failure.unwrap_or_else(|| "A conexão com essa tela caiu".into());
                if focused {
                    m.guest = Guest::Idle;
                }
                continue;
            }
            if let Some(msg) = live.notice.lock().unwrap().take() {
                m.notify(msg)
            }
            if minimized {
                let _ = live.frame.lock().unwrap().take();
                let _ = live.nv12_frame.lock().unwrap().take();
            } else {
                // Smaller tiles need fewer uploads than the screen in focus.
                let pace = Duration::from_millis(if focused && !grid { 0 } else { 30 });
                if s.taken.elapsed() >= pace {
                    if let Some(renderer) = video.as_deref_mut()
                        && let Some(nv12) = live.take_nv12()
                    {
                        s.taken = Instant::now();
                        s.video_size = Some(vec2(nv12.w as f32, nv12.h as f32));
                        if s.hazed.elapsed() > Duration::from_millis(600) {
                            s.hazed = s.taken;
                            show(ctx, &mut s.haze, Arc::new(haze_nv12(&nv12)));
                        }
                        renderer.upload(s.id, &nv12);
                    } else if let Some(frame) = live.frame.lock().unwrap().take() {
                        s.taken = Instant::now();
                        if s.hazed.elapsed() > Duration::from_millis(600) {
                            s.hazed = s.taken;
                            show(ctx, &mut s.haze, Arc::new(haze(&frame)));
                        }
                        show(ctx, &mut s.frame, frame);
                    }
                }
            }
            s.link = live.link.lock().unwrap().clone();
            s.code = live.fingerprint.lock().unwrap().clone();
            let status = *live.status.lock().unwrap();
            s.view_only = status == Permission::ViewOnly;
            let grant = match status {
                Permission::Allowed(g) => g,
                _ => Grant::default(),
            };
            let changed = grant != s.grant;
            s.grant = grant;
            if !focused || m.stage != Stage::Solo {
                continue;
            }
            if status == Permission::Pending {
                s.frame = None;
                s.video_size = None;
                m.guest = Guest::Idle;
            } else if grant.any() && matches!(m.guest, Guest::Idle | Guest::Asked(_)) {
                if changed {
                    m.notify("Controle liberado para você");
                }
                m.guest = Guest::Granted;
            } else if !grant.any() && matches!(m.guest, Guest::Granted | Guest::Using) {
                m.notify("O controle foi retirado");
                m.guest = Guest::Idle;
            } else if changed && matches!(m.guest, Guest::Asked(_)) {
                m.notify("O pedido de controle foi recusado");
                m.guest = Guest::Idle;
            }
        }
        if m.guest == Guest::Using && (m.panel.is_some() || !ctx.input(|i| i.focused)) {
            m.guest = Guest::Granted;
        }
        self.follow_control(m);
    }

    pub fn forward(&mut self, ui: &Ui, frame: Rect) {
        let Some(id) = self.using else { return };
        if let Some(s) = self.screens.iter().find(|s| s.id == id)
            && let Some(live) = &s.live
            && s.grant.any()
            && s.has_video()
            && ui.input(|i| i.focused)
        {
            telei::input::forward(ui, frame, live, s.grant, &mut self.modifiers);
        }
    }

    /// One plain sentence about the screen in focus.
    pub fn summary(&self, id: u64) -> String {
        use telei::diagnostics::Health::*;
        let Some(live) = self.screen(id).and_then(|s| s.live.as_ref()) else {
            return "Conectando".into();
        };
        let l = live.diagnostics.link.lock().unwrap();
        if l.codec.is_empty() || l.size.1 == 0 {
            return "Conectando".into();
        }
        let health = match l.health() {
            Good => "conexão boa".to_string(),
            Fair(why) | Poor(why) => why.to_lowercase(),
        };
        format!("{}p, {health}", l.size.1)
    }

    /// Measurements for the connection panel. No data leaves the machine.
    pub fn facts(&self, id: Option<u64>) -> Vec<(&'static str, String)> {
        let p95 = |t: &telei::diagnostics::Timing| t.summary().map(|(_, p)| format!("{p:.1} ms"));
        let mut list = vec![];
        if let Some(s) = id.and_then(|id| self.screen(id))
            && let Some(live) = &s.live
        {
            let l = live.diagnostics.link.lock().unwrap();
            list.push(("Caminho", s.link.clone()));
            if !l.codec.is_empty() {
                list.push((
                    "Imagem",
                    format!(
                        "{} × {}, {} pela {}{}",
                        l.size.0,
                        l.size.1,
                        l.codec,
                        if l.hardware { "GPU" } else { "CPU" },
                        if l.light { ", qualidade reduzida" } else { "" }
                    ),
                ));
                list.push(("Ida e volta", format!("{} ms", l.rtt_ms)));
                list.push((
                    "Perda",
                    format!("{:.1}%, {} quadros descartados", l.loss, l.total_drops),
                ));
                list.push(("Fila", format!("{} ms", l.queue_ms)));
            }
            if let Some(ms) = p95(&live.diagnostics.decode) {
                list.push(("Decodificação", ms));
            }
            if l.audio_kbps > 0 {
                list.push(("Som", format!("{} kb/s", l.audio_kbps)));
            }
            if !s.code.is_empty() {
                list.push(("Seu código", s.code.clone()));
            }
        }
        if let Some(s) = self.session.as_ref().filter(|s| s.role == Role::Host) {
            let d = &s.live.diagnostics;
            if !self.stats.is_empty() {
                list.push(("Seu envio", self.stats.replace("   ·   ", ", ")));
            }
            for (label, timing) in [
                ("Sua captura", &d.capture),
                ("Sua codificação", &d.encode),
                ("Segunda qualidade", &d.encode_light),
            ] {
                if let Some(ms) = p95(timing) {
                    list.push((label, ms));
                }
            }
        }
        list
    }
}

fn show(ctx: &Context, slot: &mut Option<TextureHandle>, image: Arc<ColorImage>) {
    if let Some(tex) = slot {
        tex.set(image, TextureOptions::LINEAR)
    } else {
        *slot = Some(ctx.load_texture("Telei", image, TextureOptions::LINEAR))
    }
}

/// A tiny blurred copy computed directly from NV12 planes without full RGBA conversion.
fn haze_nv12(frame: &telei::codec::Nv12Frame) -> ColorImage {
    const W: usize = 48;
    const H: usize = 27;
    let (w, h) = (frame.w as usize, frame.h as usize);
    let mut px = vec![[0f32; 3]; W * H];
    if w >= 2 && h >= 2 {
        for (i, out) in px.iter_mut().enumerate() {
            for k in 0..9 {
                let x = (((i % W) * 3 + k % 3) * w / (W * 3)).min(w - 1);
                let y = (((i / W) * 3 + k / 3) * h / (H * 3)).min(h - 1);
                let luma = (frame.y[y * w + x] as f32 - 16.0).max(0.0) * 1.16438356;
                let uv_i = (y / 2) * w + (x & !1);
                let cb = frame.uv[uv_i] as f32 - 128.0;
                let cr = frame.uv[uv_i + 1] as f32 - 128.0;
                let r = (luma + 1.79274107 * cr).clamp(0.0, 255.0);
                let g = (luma - 0.21324861 * cb - 0.53290933 * cr).clamp(0.0, 255.0);
                let b = (luma + 2.11240179 * cb).clamp(0.0, 255.0);
                for (v, n) in out.iter_mut().zip([r, g, b]) {
                    *v += n / 9.;
                }
            }
        }
    }
    blur_haze(px, W, H)
}

/// A tiny blurred copy. Stretched behind the picture it becomes its light.
fn haze(image: &ColorImage) -> ColorImage {
    const W: usize = 48;
    const H: usize = 27;
    let [w, h] = image.size;
    let mut px = vec![[0f32; 3]; W * H];
    for (i, out) in px.iter_mut().enumerate() {
        for k in 0..9 {
            let x = ((i % W) * 3 + k % 3) * w / (W * 3);
            let y = ((i / W) * 3 + k / 3) * h / (H * 3);
            let c = image.pixels[y.min(h - 1) * w + x.min(w - 1)];
            for (v, n) in out.iter_mut().zip([c.r(), c.g(), c.b()]) {
                *v += n as f32 / 9.;
            }
        }
    }
    blur_haze(px, W, H)
}

fn blur_haze(mut px: Vec<[f32; 3]>, w: usize, h: usize) -> ColorImage {
    for (dx, dy) in [(1i32, 0i32), (0, 1), (1, 0), (0, 1)] {
        let src = px.clone();
        for (i, out) in px.iter_mut().enumerate() {
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            *out = [0.; 3];
            for k in -4..=4 {
                let a = (x + dx * k).clamp(0, w as i32 - 1) as usize;
                let b = (y + dy * k).clamp(0, h as i32 - 1) as usize;
                for (v, n) in out.iter_mut().zip(src[b * w + a]) {
                    *v += n / 9.;
                }
            }
        }
    }
    ColorImage::new(
        [w, h],
        px.iter()
            .map(|c| Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8))
            .collect(),
    )
}

#[cfg(test)]
#[path = "window_test.rs"]
mod window_test;

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod tests;
