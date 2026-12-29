//! Owns the Windows session. The social demo never opens a transport.
use super::*;
use telei::{
    audio::{self as media, Source, Track as Channel},
    capture::{self, Target},
    codec::Format,
    control::{Action as Input, Grant},
    session::{Access as Permission, Command, Live, Profile},
};

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Preview,
    Host,
    Viewer,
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
    pub request: bool,
    pub route: String,
}

#[derive(Default)]
pub struct Bridge {
    permission: telei::permission_toast::PermissionToast,
    session: Option<Session>,
    pub targets: Vec<Target>,
    pub view_only: bool,
    pub stats: String,
    pub diag: String,
    pub invite_ready: bool,
    sources: Vec<Source>,
    pub viewers: [Viewer; 6],
    pub peaks: Vec<f32>,
    frame: Option<TextureHandle>,
    pub grant: Grant,
    modifiers: Modifiers,
    pub link: String,
    pub code: String,
    pub failure: String,
    pub name: String,
}

impl Bridge {
    pub fn configure(&mut self, m: &mut Model) {
        m.real = true;
        m.voice = None;
        m.people.truncate(1);
        m.people[0].name = "Visitante".into();
        m.groups.truncate(1);
        m.groups[0].voice = vec!["Estúdio privado".into()];
        m.messages.clear();
        m.unread.clear();
        m.pending.clear();
        m.inbox = false;
        self.name = m.name(0).into();
        m.studio.tracks.truncate(2);
        self.sources = vec![Source::System, Source::Mic];
    }

    pub fn programs(&mut self, m: &mut Model) {
        // Preserve selections by process identity, never by position in the new list.
        // WASAPI needs an MTA thread, while the window can already be in an STA.
        let Ok(Ok(apps)) = std::thread::spawn(media::programs).join() else {
            m.notify("Não foi possível listar os aplicativos de áudio.");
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

    fn clear(&mut self) {
        self.permission = Default::default();
        self.session = None;
        self.frame = None;
        self.viewers = Default::default();
        self.grant = Grant::default();
        self.modifiers = Modifiers::default();
        self.peaks.clear();
        self.link.clear();
        self.code.clear();
        self.stats.clear();
        self.diag.clear();
        self.view_only = false;
        self.invite_ready = false;
    }

    pub fn permission_toast(&mut self, ctx: &Context) {
        if let Some(s) = &self.session
            && s.role == Role::Host
        {
            self.permission.show(ctx, &s.live);
        }
    }

    pub fn ready(&self) -> bool {
        self.frame.is_some()
    }
    pub fn active(&self) -> bool {
        self.session.is_some()
    }

    fn preview(&mut self, ctx: &Context, m: &mut Model) {
        let s = &m.studio;
        let Some(format) = self.format(s) else {
            self.failure = "Nenhuma fonte disponível".into();
            return;
        };
        let screen = self.targets[s.source].clone();
        if let Err(e) = screen.check().and_then(|_| format.validate()) {
            self.clear();
            self.failure = e.to_string();
            m.notify(self.failure.clone());
            return;
        }
        self.clear();
        self.failure.clear();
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

    pub fn request(&mut self, ctx: &Context, m: &mut Model, route: String) {
        if self.active() || m.voice.is_none() {
            return;
        }
        let name = self.name.trim();
        if name.is_empty()
            || name.chars().count() > 24
            || !name
                .chars()
                .all(|c| c.is_alphanumeric() || " ._-".contains(c))
        {
            m.notify("Use um nome de 1 a 24 letras ou números.");
            return;
        }
        match Live::join(ctx, &route, name.to_owned()) {
            Err(_) => m.notify("Não foi possível conectar a essa tela."),
            Ok(live) => {
                self.clear();
                self.failure.clear();
                live.volume.store(m.volume, Release);
                self.session = Some(Session {
                    role: Role::Viewer,
                    live,
                });
                m.connection = Connection::Ready;
                m.guest = Guest::Idle;
                m.act(Action::Go(Page::Watch));
            }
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
        if self.active() {
            self.clear();
        }
        if m.live.is_some() {
            m.act(Action::Stop);
        }
        if m.page == Page::Watch || m.page == Page::Call {
            m.act(Action::Go(Page::Home));
        }
        m.panel = None;
        m.focus = None;
        m.voice = None;
        m.guest = Guest::Idle;
        for t in &mut m.studio.tracks {
            t.on = false;
        }
    }

    fn decide(&self, m: &mut Model, i: usize, permission: Permission) {
        let Some(session) = &self.session else { return };
        let id = self.viewers[i].id;
        let mut room = session.live.room.lock().unwrap();
        if matches!(permission, Permission::Allowed(g) if g.any())
            && room.controller().is_some_and(|c| c != id)
        {
            m.error = "Antes, revogue o controle atual com F8.".into();
            return;
        }
        room.decide(id, permission);
        m.act(Action::Open(Panel::Controls));
    }

    fn pause(&mut self, m: &mut Model) {
        if m.guest == Guest::Using
            && let Some(s) = &self.session
        {
            s.live.send(Command::Input(self.grant.epoch, Input::Reset));
            self.modifiers = Default::default();
            m.guest = Guest::Granted;
        }
    }

    pub fn dispatch(&mut self, ctx: &Context, m: &mut Model, a: Action) {
        if !m.real {
            m.act(a);
            return;
        }
        let panel = m.panel;
        let mix = matches!(a, Action::Track(_) | Action::Gain(..));
        let role = self.session.as_ref().map(|s| s.role);
        match a {
            Action::PublishPreset => {
                if panel != Some(Panel::Source)
                    || self.active()
                    || m.live.is_some()
                    || m.voice.is_none()
                    || !m.connected()
                {
                    return;
                }
                // Validate the saved target through the same capture path as a
                // manual preview, then publish without opening the preview UI.
                self.preview(ctx, m);
                if let Some(s) = self.session.as_mut()
                    && s.live.publish()
                {
                    s.role = Role::Host;
                    m.act(Action::Publish);
                    m.notify("Transmissão iniciada no canal");
                }
                return;
            }
            Action::Publish => {
                if role == Some(Role::Preview)
                    && self.ready()
                    && m.voice.is_some()
                    && m.connected()
                    && m.panel == Some(Panel::Preview)
                {
                    if let Some(s) = self.session.as_mut()
                        && s.live.publish()
                    {
                        s.role = Role::Host;
                        m.act(Action::Publish);
                        m.notify("Transmissão iniciada no canal");
                    }
                } else {
                    m.notify("Aguarde a prévia da fonte.")
                }
                return;
            }
            Action::Watch | Action::Open(Panel::Join) => return,
            Action::Open(Panel::Source) if self.active() && role != Some(Role::Preview) => return,
            Action::Open(Panel::Source) if m.voice.is_none() || !m.connected() => return,
            Action::ChooseSource(i) if i >= self.targets.len() => return,
            Action::ChooseSource(i) if m.live.is_none() => {
                if i != m.studio.source && matches!(self.targets[i], Target::Window(_)) {
                    for track in &mut m.studio.tracks {
                        track.on = false;
                    }
                }
                m.act(a);
            }
            Action::Open(Panel::Access(_)) | Action::Apply(_) | Action::Ask | Action::Use
                if self.view_only =>
            {
                return;
            }
            Action::Admit(i) => self.decide(m, i, Permission::Allowed(Grant::default())),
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
            Action::Revoke if role == Some(Role::Host) => {
                if let Some(s) = &self.session {
                    s.live.room.lock().unwrap().revoke();
                }
                m.act(Action::Revoke);
            }
            Action::Revoke if role == Some(Role::Viewer) => self.pause(m),
            Action::Ask => {
                if let Some(s) = &self.session
                    && s.role == Role::Viewer
                    && self.ready()
                    && m.guest == Guest::Idle
                {
                    s.live.send(Command::Request);
                    m.act(a);
                }
            }
            Action::Save => {
                m.act(a);
                if m.panel.is_none() {
                    self.name = m.name(0).to_owned();
                }
            }
            Action::Use if m.guest == Guest::Using => self.pause(m),
            Action::Use if !self.grant.any() || !self.ready() => return,
            Action::Interrupt | Action::Retry if self.active() => return,
            _ => m.act(a),
        }
        if let Some(session) = &self.session {
            match session.role {
                Role::Preview if m.panel != Some(Panel::Preview) => self.clear(),
                Role::Host if m.live.is_none() => self.clear(),
                Role::Viewer if m.page != Page::Watch => self.clear(),
                Role::Viewer => {
                    session.live.volume.store(m.volume, Release);
                    if m.panel.is_some() {
                        self.pause(m)
                    }
                }
                Role::Host if mix => {
                    *session.live.tracks.lock().unwrap() = self.channels(&m.studio)
                }
                _ => {}
            }
        }
        if panel != m.panel && !self.active() {
            match m.panel {
                Some(Panel::Source) => {
                    self.refresh(m);
                }
                Some(Panel::Mixer | Panel::MixSettings) => self.programs(m),
                Some(Panel::Preview) => self.preview(ctx, m),
                _ => {}
            }
        }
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
                Permission::Pending => Access::Pending,
                Permission::ViewOnly => Access::Watching(Rights::default()),
                Permission::Allowed(g) => Access::Watching(Rights {
                    mouse: g.mouse,
                    keys: g.keys,
                }),
                Permission::Denied => continue,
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
                request: p.request,
                route: p.link.clone(),
            };
            m.access[i] = access;
        }
    }

    pub fn poll(&mut self, ctx: &Context, m: &mut Model) {
        let Some(session) = &self.session else { return };
        let role = session.role;
        let live = session.live.clone();
        ctx.request_repaint_after(Duration::from_millis(80));
        if live.done() {
            self.failure = live
                .failure
                .lock()
                .unwrap()
                .take()
                .unwrap_or_else(|| "Sessão encerrada".into());
            self.clear();
            match role {
                Role::Host => m.act(Action::Stop),
                Role::Viewer => m.act(Action::ExitViewer),
                Role::Preview => {}
            }
            m.notify(self.failure.clone());
            return;
        }
        if let Some(msg) = live.notice.lock().unwrap().take() {
            m.notify(msg)
        }
        if let Some(frame) = live.frame.lock().unwrap().take() {
            if let Some(tex) = &mut self.frame {
                tex.set(frame, TextureOptions::LINEAR)
            } else {
                self.frame = Some(ctx.load_texture("Telei", frame, TextureOptions::LINEAR))
            }
        }
        self.link = live.link.lock().unwrap().clone();
        self.stats = live.stats.lock().unwrap().clone();
        self.diag = diagnostics(&live, role);
        self.invite_ready = role == Role::Host && !live.invite.lock().unwrap().is_empty();
        match role {
            Role::Preview => {}
            Role::Host => {
                self.sync_room(&live, m);
                let tracks = live.tracks.lock().unwrap();
                self.peaks = tracks.iter().map(|t| t.peak).collect();
                for (t, channel) in m.studio.tracks.iter_mut().zip(tracks.iter()) {
                    t.on = channel.on;
                }
            }
            Role::Viewer => {
                self.code = live.fingerprint.lock().unwrap().clone();
                let status = *live.status.lock().unwrap();
                if status == Permission::Pending {
                    self.frame = None;
                    self.modifiers = Default::default();
                    self.grant = Grant::default();
                    m.guest = Guest::Idle;
                    if matches!(m.panel, Some(Panel::Controls | Panel::Access(_))) {
                        m.panel = None;
                    }
                }
                self.view_only = status == Permission::ViewOnly;
                let grant = match status {
                    Permission::Allowed(g) => g,
                    _ => Grant::default(),
                };
                if grant != self.grant {
                    if grant.any() {
                        m.notify("Controle autorizado. Use o botão de controle para começar.");
                    } else if self.grant.any() {
                        m.notify("Controle revogado.");
                    } else if matches!(m.guest, Guest::Asked(_)) {
                        m.notify("Pedido de controle recusado.");
                    }
                    self.grant = grant;
                    self.modifiers = Default::default();
                    m.guest = if grant.any() {
                        Guest::Granted
                    } else {
                        Guest::Idle
                    };
                }
                if !ctx.input(|i| i.focused) {
                    self.pause(m)
                }
            }
        }
    }

    pub fn picture(&self, p: &Painter, b: Rect) -> Rect {
        card(p, b, 12, Color32::BLACK, LINE);
        if let Some(frame) = &self.frame {
            let size = frame.size_vec2();
            let rect = Rect::from_center_size(
                b.center(),
                size * (b.width() / size.x).min(b.height() / size.y),
            );
            p.image(
                frame.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
            rect
        } else {
            let label = if !self.failure.is_empty() {
                self.failure.clone()
            } else if !self.code.is_empty() {
                format!("{}  ·  Código {}", self.link, self.code)
            } else {
                "Preparando imagem…".into()
            };
            fit(
                p,
                b.left() + 14.,
                b.center().y,
                b.width() - 28.,
                &label,
                bold(14.),
                SOFT,
            );
            b
        }
    }
    pub fn forward(&mut self, ui: &Ui, frame: Rect) {
        if let Some(session) = &self.session
            && session.role == Role::Viewer
            && self.grant.any()
            && self.ready()
            && ui.input(|i| i.focused)
        {
            telei::input::forward(ui, frame, &session.live, self.grant, &mut self.modifiers);
        }
    }
}

#[cfg(test)]
#[path = "window_test.rs"]
mod window_test;

/// A compact line for the "Conexão" dialog. On the viewer it reports the real
/// decoded stream; on the host, the local encoder. No data leaves the machine.
fn diagnostics(live: &Live, role: Role) -> String {
    use telei::diagnostics::Health::*;
    let d = &live.diagnostics;
    let p95 = |t: &telei::diagnostics::Timing| t.summary().map(|(_, p)| p);
    if role == Role::Viewer {
        let l = d.link.lock().unwrap();
        if l.codec.is_empty() {
            return String::new();
        }
        let verdict = match l.health() {
            Good => "Boa".to_string(),
            Fair(why) | Poor(why) => why.to_string(),
        };
        let mut line = format!(
            "{verdict}  ·  {} {}  ·  {} × {}",
            l.codec,
            if l.hardware { "GPU" } else { "CPU" },
            l.size.0,
            l.size.1
        );
        if l.light {
            line.push_str("  ·  qualidade reduzida");
        }
        line.push_str(&format!(
            "  ·  {} ms RTT  ·  {:.1}% perda  ·  fila {} ms",
            l.rtt_ms, l.loss, l.queue_ms
        ));
        if l.total_drops > 0 {
            line.push_str(&format!("  ·  {} descartes", l.total_drops));
        }
        if let Some(ms) = p95(&d.decode) {
            line.push_str(&format!("  ·  decodificação p95 {ms:.1} ms",));
        }
        if l.audio_kbps > 0 {
            line.push_str(&format!("  ·  áudio {} kb/s", l.audio_kbps));
        }
        line
    } else {
        let mut line = String::new();
        if let Some(ms) = p95(&d.encode) {
            line.push_str(&format!("Codificação p95 {ms:.1} ms",));
        }
        if let Some(ms) = p95(&d.encode_light) {
            line.push_str(&format!("  ·  leve p95 {ms:.1} ms",));
        }
        if let Some(ms) = p95(&d.capture) {
            line.push_str(&format!("  ·  captura p95 {ms:.1} ms",));
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use telei::session::Peer;

    fn peer(id: u64, permission: Permission) -> Peer {
        let (access, _) = tokio::sync::watch::channel(permission);
        Peer {
            id,
            name: format!("Visitante {id}"),
            fingerprint: format!("ABC{id}"),
            request: false,
            link: String::new(),
            report: Default::default(),
            access,
        }
    }

    #[test]
    fn host_confirms_and_revokes_by_identity() {
        let ctx = Context::default();
        let mut m = Model::demo();
        let mut b = Bridge::default();
        b.configure(&mut m);
        m.voice = Some((0, 0));
        m.act(Action::Publish);
        let live = Live::new(&ctx, b.channels(&m.studio));
        b.session = Some(Session {
            role: Role::Host,
            live: live.clone(),
        });
        live.room
            .lock()
            .unwrap()
            .peers
            .push(peer(50, Permission::Allowed(Grant::default())));
        {
            let mut room = live.room.lock().unwrap();
            room.decide(
                50,
                Permission::Allowed(Grant {
                    mouse: true,
                    keys: true,
                    epoch: 0,
                }),
            );
            assert!(room.controller().is_none());
            room.peers[0].request = true;
            room.decide(50, Permission::Allowed(Grant::default()));
            assert!(!room.peers[0].request && !room.peers[0].rights().any());
            room.peers[0].request = true;
        }
        b.poll(&ctx, &mut m);
        assert_eq!(m.access[0], Access::Watching(Rights::default()));
        b.dispatch(&ctx, &mut m, Action::Open(Panel::Access(0)));
        b.dispatch(&ctx, &mut m, Action::Mouse);
        b.dispatch(&ctx, &mut m, Action::Apply(0));
        let controller = live.room.lock().unwrap().controller();
        assert_eq!(controller, Some(50));
        live.room
            .lock()
            .unwrap()
            .peers
            .push(peer(52, Permission::Allowed(Grant::default())));
        live.room.lock().unwrap().peers[1].request = true;
        b.poll(&ctx, &mut m);
        assert_eq!(m.access[1], Access::Watching(Rights::default()));
        b.dispatch(&ctx, &mut m, Action::Open(Panel::Access(1)));
        b.dispatch(&ctx, &mut m, Action::Keyboard);
        b.dispatch(&ctx, &mut m, Action::Apply(1));
        {
            let mut room = live.room.lock().unwrap();
            assert_eq!(room.controller(), Some(50));
            assert!(!room.peers[1].rights().any());
            room.remove(52);
        }
        b.poll(&ctx, &mut m);
        b.dispatch(&ctx, &mut m, Action::Revoke);
        let controller = live.room.lock().unwrap().controller();
        assert_eq!(controller, None);
        b.dispatch(&ctx, &mut m, Action::Open(Panel::Access(0)));
        b.dispatch(&ctx, &mut m, Action::Keyboard);
        {
            let mut room = live.room.lock().unwrap();
            room.remove(50);
            room.peers
                .push(peer(51, Permission::Allowed(Grant::default())));
        }
        b.poll(&ctx, &mut m);
        assert_eq!(m.panel, Some(Panel::Controls));
        b.dispatch(&ctx, &mut m, Action::Apply(0));
        let controller = live.room.lock().unwrap().controller();
        assert_eq!(controller, None);
        b.dispatch(&ctx, &mut m, Action::Track(0));
        b.dispatch(&ctx, &mut m, Action::Gain(0, 42));
        let track = live.tracks.lock().unwrap()[0].clone();
        assert!(track.on && track.gain == 42 && track.source == Source::System);
        b.dispatch(&ctx, &mut m, Action::Stop);
        assert!(live.done() && !b.active() && m.live.is_none());
        assert!(m.studio.tracks.iter().all(|t| !t.on));
        assert_eq!(m.studio.tracks[0].gain, 42);
    }

    #[test]
    fn viewer_waits_for_grant_and_resets_input_on_pause() {
        let ctx = Context::default();
        let mut m = Model::demo();
        let mut b = Bridge::default();
        b.configure(&mut m);
        m.voice = Some((0, 0));
        b.dispatch(&ctx, &mut m, Action::Open(Panel::Join));
        assert!(m.panel.is_none());
        b.request(&ctx, &mut m, CODE.into());
        assert!(m.toast.is_some() && !b.active());
        m.act(Action::Go(Page::Watch));
        let live = Live::new(&ctx, vec![]);
        b.session = Some(Session {
            role: Role::Viewer,
            live: live.clone(),
        });
        // Joining gives video but no input rights.
        *live.status.lock().unwrap() = Permission::Allowed(Grant::default());
        live.show(1, 1, &[1, 2, 3, 255]);
        b.poll(&ctx, &mut m);
        b.dispatch(&ctx, &mut m, Action::Ask);
        assert!(matches!(live.outbox.try_next(), Some(Command::Request)));
        m.step(40.);
        b.poll(&ctx, &mut m);
        assert!(matches!(m.guest, Guest::Asked(_)));
        *live.status.lock().unwrap() = Permission::Allowed(Grant {
            epoch: 1,
            ..Default::default()
        });
        b.poll(&ctx, &mut m);
        assert_eq!(m.guest, Guest::Idle);
        b.dispatch(&ctx, &mut m, Action::Ask);
        assert!(matches!(live.outbox.try_next(), Some(Command::Request)));
        *live.status.lock().unwrap() = Permission::Allowed(Grant {
            keys: true,
            mouse: false,
            epoch: 42,
        });
        b.poll(&ctx, &mut m);
        assert_eq!(m.guest, Guest::Granted);
        b.dispatch(&ctx, &mut m, Action::Use);
        assert_eq!(m.guest, Guest::Using);
        b.dispatch(&ctx, &mut m, Action::Use);
        assert!(matches!(
            live.outbox.try_next(),
            Some(Command::Input(42, Input::Reset))
        ));
        b.dispatch(&ctx, &mut m, Action::Volume(26));
        assert_eq!(live.volume.load(Acquire), 26);
        b.dispatch(&ctx, &mut m, Action::Use);
        assert_eq!(m.guest, Guest::Using);
        *live.status.lock().unwrap() = Permission::Pending;
        b.poll(&ctx, &mut m);
        assert!(!b.ready() && !b.grant.any());
        assert_eq!(m.guest, Guest::Idle);
        b.dispatch(&ctx, &mut m, Action::Ask);
        assert!(live.outbox.try_next().is_none());
        b.dispatch(&ctx, &mut m, Action::ExitViewer);
        assert!(live.done() && !b.ready() && !b.active());
    }

    #[test]
    #[ignore = "Sessão interativa do Windows. Captura local, sem gravação, relay ou reprodução de áudio."]
    fn broadcast_between_two_bridges() {
        const { assert!(telei::LOCAL_TEST) };
        let ctx = Context::default();
        let (mut host, mut viewer) = (Bridge::default(), Bridge::default());
        let (mut h, mut v) = (Model::demo(), Model::demo());
        host.configure(&mut h);
        h.voice = Some((0, 0));
        viewer.configure(&mut v);
        macro_rules! until {
            ($condition:expr) => {{
                let start = Instant::now();
                loop {
                    host.poll(&ctx, &mut h);
                    viewer.poll(&ctx, &mut v);
                    assert!(
                        host.failure.is_empty() && viewer.failure.is_empty(),
                        "{} {}",
                        host.failure,
                        viewer.failure
                    );
                    if $condition {
                        break;
                    }
                    assert!(
                        start.elapsed() < Duration::from_secs(15),
                        "{}",
                        stringify!($condition)
                    );
                    std::thread::sleep(Duration::from_millis(20));
                }
            }};
        }
        host.dispatch(&ctx, &mut h, Action::Open(Panel::Source));
        host.dispatch(&ctx, &mut h, Action::Resolution(720));
        host.dispatch(&ctx, &mut h, Action::FrameRate(30));
        host.dispatch(&ctx, &mut h, Action::Open(Panel::Mixer));
        host.dispatch(&ctx, &mut h, Action::Track(0));
        host.dispatch(&ctx, &mut h, Action::Open(Panel::Preview));
        until!(host.ready());
        host.dispatch(&ctx, &mut h, Action::Publish);
        assert_eq!(h.panel, None);
        assert_eq!(h.page, Page::Call);
        until!(host.invite_ready);
        crate::hub::tests::during_call(host.invitation().unwrap(), |ticket| {
            v.voice = Some((0, 0));
            viewer.request(&ctx, &mut v, ticket);
            assert_eq!(v.page, Page::Watch);
            until!(viewer.ready());
            assert_eq!(h.access[0], Access::Watching(Rights::default()));
            assert!(!viewer.grant.any());
            assert_eq!(host.viewers[0].fingerprint, viewer.code);
            viewer.dispatch(&ctx, &mut v, Action::Ask);
            until!(host.viewers[0].request);
            host.dispatch(&ctx, &mut h, Action::Open(Panel::Access(0)));
            host.dispatch(&ctx, &mut h, Action::Mouse);
            host.dispatch(&ctx, &mut h, Action::Apply(0));
            until!(v.guest == Guest::Granted);
            assert!(viewer.grant.mouse && !viewer.grant.keys);
            host.dispatch(&ctx, &mut h, Action::Revoke);
            until!(v.guest == Guest::Idle);
            viewer.dispatch(&ctx, &mut v, Action::ExitViewer);
            until!(h.access[0] == Access::Outside);
            host.dispatch(&ctx, &mut h, Action::Stop);
            assert!(!host.active() && !viewer.active());
        });
    }

    #[test]
    #[ignore = "Requer monitor e sessão interativa do Windows. Prévia local, sem transmissão."]
    fn monitor_preview_closes_without_network() {
        let ctx = Context::default();
        let mut m = Model::demo();
        let mut b = Bridge::default();
        b.configure(&mut m);
        m.voice = Some((0, 0));
        b.dispatch(&ctx, &mut m, Action::Open(Panel::Source));
        assert!(!b.targets.is_empty());
        b.dispatch(&ctx, &mut m, Action::Open(Panel::Preview));
        let live = b.session.as_ref().unwrap().live.clone();
        let begin = Instant::now();
        while !b.ready() {
            b.poll(&ctx, &mut m);
            assert!(
                b.active() && begin.elapsed().as_secs() < 12,
                "{}",
                b.failure
            );
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(live.invite.lock().unwrap().is_empty() && m.live.is_none());
        b.dispatch(&ctx, &mut m, Action::Close);
        assert!(live.done() && !b.active() && !b.ready());
    }
}
