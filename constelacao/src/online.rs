//! People, servers and rooms always use the IDs issued by the server. The
//! demonstration answers the same commands locally and never opens a connection.
use super::*;
use comms::{Command as Chat, Room as Conversation};
use hub::{Command, Presence, Status, View};
mod access;
mod cloud;
mod fixtures;
pub mod friends;
pub mod home;
pub mod servers;
mod settings;

#[derive(Default)]
pub(super) struct Online {
    cloud: cloud::Cloud,
    email: String,
    password: String,
    remember: bool,
    restoring: bool,
    saved_available: bool,
    /// The saved session did not open and waits for another try.
    stalled: bool,
    /// This account was already inside. A wait now is a reconnection.
    entered: bool,
    /// The first field of a new page is ready for typing.
    aim: bool,
    /// The name and the character were already chosen.
    pub(crate) named: bool,
    pub(crate) signup: bool,
    pub(crate) verifying: bool,
    code: String,
    last_request: Option<(String, Instant)>,
    server: Option<hub::Server>,
    hosted: String,
    ticket: String,
    account: String,
    client: Option<hub::Client>,
    view: Option<Arc<View>>,
    voice: comms::Voice,
    pub mic: bool,
    pub muted: bool,
    pub(crate) room: Option<Conversation>,
    pub(crate) joining: Option<Conversation>,
    /// Room chosen while a broadcast was running, waiting for confirmation.
    pub(crate) switching: Option<u64>,
    pub(crate) current_server: Option<u64>,
    pub(crate) roster: Vec<u64>,
    streams: Vec<Option<String>>,
    microphones: Vec<bool>,
    pub levels: [[f32; 4]; 8],
    advertised: Option<(Instant, bool, bool)>,
    pub(crate) show_password: bool,
    pub(crate) private: bool,
    pub(crate) people: friends::People,
    pub(crate) pending_remove: Option<u64>,
    pub(crate) pending_group: Option<String>,
    pub(crate) pending_channel: Option<(u64, String)>,
    name: String,
    bio: String,
    avatar: usize,
    search: String,
    pub(crate) error: String,
    /// The demonstration outside an account, and the answer it will give.
    pub(crate) staged: bool,
    script: Option<(Instant, fixtures::Reply)>,
    /// Present only in the demonstration.
    pub(crate) demo: Option<fixtures::Demo>,
}

pub(crate) fn person(view: &View, id: u64) -> Option<&hub::User> {
    view.users.iter().find(|u| u.id == id)
}

pub(crate) fn channel(v: &View, room: Conversation) -> Option<(&comms::Group, &str)> {
    let Conversation::Channel(id) = room else {
        return None;
    };
    v.chat.groups.iter().find_map(|g| {
        g.channels
            .iter()
            .find(|c| c.0 == id)
            .map(|c| (g, c.1.as_str()))
    })
}

fn call(view: &View) -> Option<Conversation> {
    view.chat
        .calls
        .iter()
        .find(|c| c.0 == view.me && channel(view, c.1).is_some())
        .map(|c| c.1)
}

impl Online {
    pub(super) fn restore(&mut self) {
        self.stalled = false;
        if self.has_session() {
            self.saved_available = true;
            self.remember = true;
            self.authenticate(hub::LoginAction::Restore);
        } else {
            self.aim = true;
        }
    }

    fn has_session(&self) -> bool {
        if self.staged {
            return self.remember;
        }
        hub::Client::has_saved_session()
    }

    fn logout(&mut self, bridge: &mut bridge::Bridge) {
        if let Some(client) = &self.client
            && let Err(e) = client.forget_saved()
        {
            self.reset(bridge);
            self.saved_available = true;
            self.error = e.to_string();
            return;
        }
        self.reset(bridge);
    }

    fn reset(&mut self, bridge: &mut bridge::Bridge) {
        self.voice.stop();
        *self = Self {
            server: self.server.take(),
            private: self.private,
            hosted: std::mem::take(&mut self.hosted),
            account: std::mem::take(&mut self.account),
            email: std::mem::take(&mut self.email),
            last_request: self.last_request.take(),
            ticket: std::mem::take(&mut self.ticket),
            ..Default::default()
        };
        bridge.name = "Visitante".into();
    }

    fn send(&mut self, cmd: Command) -> bool {
        if matches!(
            cmd,
            Command::Chat(
                Chat::Send(..)
                    | Chat::Read(_)
                    | Chat::Invite(..)
                    | Chat::RevokeInvites
                    | Chat::Join(Conversation::Direct(_))
            )
        ) {
            return false;
        }
        if self.demo.is_some() {
            self.simulate(cmd);
            return true;
        }
        let Some(client) = &self.client else {
            return false;
        };
        match client.send(cmd) {
            Ok(()) => {
                self.error.clear();
                true
            }
            Err(err) => {
                self.error = err;
                false
            }
        }
    }

    fn chat(&mut self, command: Chat) -> bool {
        self.send(Command::Chat(command))
    }

    pub fn in_call(&self) -> bool {
        self.room.is_some()
    }
    pub fn mic_on(&self, i: usize) -> bool {
        if i == 0 {
            self.mic
        } else {
            self.microphones.get(i) == Some(&true)
        }
    }
    pub fn slot(&self, id: u64) -> Option<usize> {
        self.roster.iter().position(|&a| a == id)
    }
    /// How loud someone is now, from zero to one.
    pub fn level(&self, id: u64) -> f32 {
        self.slot(id).map_or(0., |i| self.levels[i][1])
    }
    /// The strength of that voice, without the boost that detects speech.
    pub fn loudness(&self, id: u64) -> f32 {
        self.slot(id).map_or(0., |i| self.levels[i][0])
    }
    /// Who is on air and where each screen can be received.
    pub fn routes(&self) -> Vec<(u64, String)> {
        self.roster
            .iter()
            .zip(&self.streams)
            .filter_map(|(&id, key)| Some((id, key.clone()?)))
            .collect()
    }
    pub(crate) fn view(&self) -> Option<Arc<View>> {
        self.view.clone()
    }
    pub fn leave(&mut self, m: &mut Model, bridge: &mut bridge::Bridge) {
        self.mic = false;
        self.voice.stop();
        bridge.end_channel(m);
        self.chat(Chat::Leave);
        self.joining = None;
        self.room = None;
        self.roster.clear();
        self.streams.clear();
        self.advertised = None;
    }
    fn received(&mut self, mut view: View, m: &mut Model, bridge: &mut bridge::Bridge) {
        // Old servers can include conversations in their snapshots. Keep only
        // channel state in the account and never start audio for a direct call.
        view.chat.messages.clear();
        view.chat.unread.clear();
        view.chat
            .calls
            .retain(|(_, r)| matches!(r, Conversation::Channel(_)));
        self.restoring = false;
        self.verifying = false;
        self.code.clear();
        let prev = self.view.as_deref();
        if let Some(user) = person(&view, view.me) {
            if prev.is_none() {
                self.name = user.name.clone();
                self.avatar = user.avatar;
                self.bio = user.status.clone();
            }
            bridge.name = user.name.clone();
        }
        if let Some(old) = prev {
            if let (Some(before), Some(after)) = (person(old, old.me), person(&view, view.me))
                && (before.avatar != after.avatar
                    || before.name != after.name
                    || before.status != after.status)
            {
                m.notify("Perfil atualizado");
            }
            if view.incoming.len() > old.incoming.len() {
                m.notify("Novo pedido de amizade");
            }
            for g in &view.chat.groups {
                if old.chat.groups.iter().all(|a| a.id != g.id) {
                    if g.owner != view.me {
                        m.notify(format!("Você entrou no servidor {}", g.name));
                    } else if self.pending_group.as_ref() == Some(&g.name) {
                        self.current_server = Some(g.id);
                        self.pending_group = None;
                        m.act(Action::Go(Page::Server));
                    }
                }
            }
        }
        if self
            .current_server
            .is_some_and(|id| !view.chat.groups.iter().any(|g| g.id == id))
        {
            self.current_server = None;
            self.pending_remove = None;
            m.panel = None;
            if m.page == Page::Server {
                m.act(Action::Go(Page::Home));
            }
        }
        if let Some((id, name)) = &self.pending_channel
            && view
                .chat
                .groups
                .iter()
                .any(|g| g.id == *id && g.channels.iter().any(|c| c.1 == *name))
        {
            self.pending_channel = None;
            m.notify("Sala criada");
        }
        let next = call(&view);
        if self.room != next {
            self.mic = false;
            self.voice.stop();
            self.advertised = None;
            self.levels = Default::default();
            bridge.end_channel(m);
            self.room = next;
            if let Some(r) = next
                && let Some((g, _)) = channel(&view, r)
            {
                self.current_server = Some(g.id);
                m.voice = true;
                m.started = m.time;
                m.act(Action::Go(Page::Call));
            } else {
                m.notify("Você saiu da sala");
            }
        }
        if self.joining == next {
            self.joining = None;
        }
        // The local participant always comes first.
        self.roster.clear();
        self.roster.push(view.me);
        if let Some(room) = next
            && let Some((_, name)) = channel(&view, room)
        {
            m.room = name.into();
            self.roster.extend(
                view.chat
                    .calls
                    .iter()
                    .filter(|(id, c)| *c == room && *id != view.me && person(&view, *id).is_some())
                    .take(7)
                    .map(|(id, _)| *id),
            );
        }
        m.people = self
            .roster
            .iter()
            .filter_map(|&id| person(&view, id))
            .map(|u| Person {
                id: u.id,
                name: u.name.clone(),
                avatar: u.avatar,
            })
            .collect();
        self.microphones = vec![false; self.roster.len()];
        self.streams = vec![None; self.roster.len()];
        self.view = Some(Arc::new(view));
    }

    fn sync_stage(&mut self, m: &mut Model, bridge: &bridge::Bridge) {
        let (Some(client), Some(v), Some(_)) = (&self.client, &self.view, self.room) else {
            return;
        };
        let Some(&token) = v.chat.speakers.get(&v.me) else {
            return;
        };
        let bus = client.audio();
        let live = m.live.is_some() && bridge.invite_ready;
        if self.advertised.is_none_or(|(t, mic, on)| {
            mic != self.mic || on != live || t.elapsed() >= Duration::from_millis(800)
        }) {
            let key = if live { bridge.invitation() } else { None };
            if let Some(data) = comms::stage::packet(token, self.mic, key.as_deref()) {
                bus.send(data);
            } else if self.advertised.is_none_or(|(_, _, on)| !on) {
                m.notify("Não foi possível anunciar sua tela na sala");
            }
            self.advertised = Some((Instant::now(), self.mic, live));
        }
        for (i, &id) in self.roster.iter().enumerate() {
            let Some(&generation) = v.chat.speakers.get(&id) else {
                continue;
            };
            let (mic, key, peak) = bus.stage.snapshot(id, generation);
            self.microphones[i] = mic;
            if i != 0 {
                self.streams[i] = key;
            }
            let value = if m.reduced {
                if peak > 0.05 { 1. } else { 0. }
            } else {
                peak.max(self.levels[i][0] * 0.83)
            };
            self.levels[i] = [value, (value * 3.).min(1.), value, value];
        }
    }
    pub fn sync(&mut self, m: &mut Model, bridge: &mut bridge::Bridge) {
        if self.demo.is_some() {
            self.play(m, bridge);
            return;
        }
        if self.staged {
            self.answer(m, bridge);
            return;
        }
        self.cloud.poll(matches!(m.panel, Some(Panel::Settings(_))));
        if let Some(result) = self.server.as_mut().and_then(hub::Server::poll) {
            match result {
                Ok(code) => {
                    if self.ticket.is_empty() || self.ticket == self.hosted {
                        self.ticket = code.clone();
                    }
                    self.hosted = code;
                }
                Err(e) => {
                    self.error = e;
                    self.server = None;
                    self.hosted.clear();
                }
            }
        }
        while let Some(result) = self.client.as_mut().and_then(hub::Client::poll) {
            match result {
                Ok(view) => self.received(view, m, bridge),
                Err(e) => {
                    if self.view.is_some() {
                        m.notify(e.clone());
                    }
                    self.joining = None;
                    self.switching = None;
                    self.pending_group = None;
                    self.pending_channel = None;
                    self.error = e;
                }
            }
        }
        let status = self.client.as_ref().map(hub::Client::status);
        if status == Some(Status::ConfirmEmail) {
            self.client = None;
            self.verifying = true;
            self.signup = false;
            self.code.clear();
            self.error.clear();
            self.last_request = Some((self.email.trim().to_lowercase(), Instant::now()));
            return;
        }
        if status == Some(Status::Closed) {
            let msg = std::mem::take(&mut self.error);
            let retry = self.verifying && self.view.is_none();
            let signup = self.signup && self.view.is_none();
            let draft = signup.then(|| (self.name.clone(), self.avatar));
            bridge.end_channel(m);
            let remember = self.remember;
            let restoring = self.restoring && self.view.is_none();
            self.reset(bridge);
            self.saved_available = hub::Client::has_saved_session();
            self.remember = remember;
            self.stalled = restoring && self.saved_available;
            self.signup = signup;
            self.named = signup;
            if let Some((name, avatar)) = draft {
                self.name = name;
                self.avatar = avatar;
            }
            self.verifying = retry;
            self.error = if msg.is_empty() {
                "Sessão encerrada".into()
            } else {
                msg
            };
        }
        if status == Some(Status::Retrying) {
            self.entered |= self.view.is_some();
            self.view = None;
            self.room = None;
            self.joining = None;
            self.advertised = None;
            bridge.end_channel(m);
        }
        if status != Some(Status::Online) || self.room.is_none() {
            self.mic = false;
            if self.client.is_some() {
                self.voice.stop();
            }
            return;
        }
        self.sync_stage(m, bridge);
        if let (Some(client), Some(view)) = (&mut self.client, &self.view)
            && let Some(e) = self
                .voice
                .tick(client, view.me, &view.chat, self.mic, !self.muted)
        {
            self.mic = false;
            self.muted = !self.voice.listening();
            m.notify(e);
        }
    }

    fn connect(&mut self, register: bool) {
        if self.staged {
            self.error = "A demonstração não abre servidores privados.".into();
            return;
        }
        let profile = register.then(|| (self.name.trim().to_string(), self.avatar));
        match hub::Client::connect(
            self.ticket.trim().to_string(),
            self.account.trim().to_string(),
            profile,
        ) {
            Ok(c) => {
                self.client = Some(c);
                self.error.clear();
            }
            Err(e) => self.error = e.to_string(),
        }
    }

    fn hosted(&self) -> bool {
        self.client.as_ref().is_some_and(hub::Client::is_hosted)
    }

    /// Hosting for friends without the shared service.
    fn server(&mut self, ui: &mut Ui) {
        if self.staged || (self.hosted() || !self.private) && self.server.is_none() {
            return;
        }
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10., 10.);
            if self.server.is_none() {
                if plain(ui, "Hospedar neste PC") {
                    match hub::Server::start() {
                        Ok(s) => {
                            self.server = Some(s);
                            self.error.clear();
                        }
                        Err(e) => self.error = e.to_string(),
                    }
                }
            } else {
                if self.hosted.is_empty() {
                    ui.spinner();
                    ui.label("Preparando o servidor");
                } else {
                    if plain(ui, "Copiar código") {
                        ui.ctx().copy_text(self.hosted.clone());
                    }
                    if self.client.is_none() && plain(ui, "Usar neste PC") {
                        self.ticket = self.hosted.clone();
                    }
                }
                if self.client.is_none() && plain(ui, "Parar servidor") {
                    self.server = None;
                    if self.ticket == self.hosted {
                        self.ticket.clear();
                    }
                    self.hosted.clear();
                }
            }
        });
    }

    fn authenticate(&mut self, action: hub::LoginAction) {
        self.restoring = matches!(action, hub::LoginAction::Restore);
        if self.staged {
            self.rehearse_answer(action);
            return;
        }
        match hub::Client::hosted(self.email.trim().to_owned(), action, self.remember) {
            Ok(client) => {
                self.client = Some(client);
                self.error.clear();
            }
            Err(e) => {
                self.stalled = self.restoring;
                self.restoring = false;
                self.error = e.to_string();
            }
        }
    }

    fn cooldown(&self, now: Instant) -> u64 {
        self.last_request
            .as_ref()
            .filter(|(address, _)| address == &self.email.trim().to_lowercase())
            .map_or(0, |(_, at)| {
                60u64.saturating_sub(now.saturating_duration_since(*at).as_secs())
            })
    }

    fn private_login(&mut self, ui: &mut Ui, art: &Art) {
        let w = ui.available_width();
        let busy = self.busy();
        ui.add_enabled_ui(!busy, |ui| {
            let (_, row) = ui.allocate_space(vec2(w, 44.));
            if let Some(i) = seg(
                ui,
                row,
                "private-mode",
                &[("", "Já tenho perfil"), ("", "Primeiro acesso")],
                self.signup as usize,
            ) {
                self.signup = i == 1;
                self.error.clear();
            }
            ui.add_space(18.);
            access::entry(
                ui,
                "Código do servidor",
                "social1-…",
                &mut self.ticket,
                2060,
                true,
            );
            access::entry(
                ui,
                "Perfil neste Windows",
                "Um nome para entrar de novo",
                &mut self.account,
                24,
                false,
            );
            if self.signup {
                access::entry(ui, "Nome público", "Seu nome", &mut self.name, 24, false);
                access::characters(ui, art, &mut self.avatar);
            }
        });
        let label = if self.signup {
            "Cadastrar e entrar"
        } else {
            "Entrar no servidor"
        };
        if access::go(ui, label, busy.then_some("Entrando")) {
            self.connect(self.signup);
        }
        if busy && access::link(ui, "", "Cancelar", "cancel") {
            self.cancel();
        }
        ui.add_space(12.);
        ui.label(soft(
            "O código dá acesso ao servidor. Compartilhe só com quem você confia.",
        ));
        self.server(ui);
    }

    fn save_profile(&mut self) {
        match hub::validate_profile(&self.name, &self.bio, self.avatar) {
            Ok(()) => {
                self.send(Command::Profile(
                    self.name.trim().to_owned(),
                    self.bio.clone(),
                    self.avatar,
                ));
            }
            Err(e) => self.error = e.to_string(),
        }
    }

    fn profile(&mut self, ui: &mut Ui, art: &Art, v: &View) {
        let w = ui.available_width();
        avatars(ui, art, &mut self.avatar);
        ui.add_space(14.);
        access::entry(ui, "Nome público", "Seu nome", &mut self.name, 24, false);
        access::entry(
            ui,
            "O que você está fazendo",
            "Conte aos amigos",
            &mut self.bio,
            96,
            false,
        );
        let (_, row) = ui.allocate_space(vec2(w, 44.));
        let me = person(v, v.me);
        let changed = me.is_none_or(|p| {
            p.name != self.name.trim() || p.status != self.bio || p.avatar != self.avatar
        });
        if changed {
            if btn(
                ui,
                r(row.left(), row.top(), 150., 44.),
                "save-profile",
                "",
                "Salvar perfil",
                Primary,
            ) {
                self.save_profile();
            }
        } else {
            text(
                ui.painter(),
                row.left(),
                row.center().y,
                "Seu perfil está salvo",
                normal(14.),
                DIM,
            );
        }
    }
}

fn soft(text: impl Into<String>) -> RichText {
    RichText::new(text).color(DIM)
}
fn heading(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).font(bold(17.)));
}
fn inline(ui: &mut Ui, t: &str, k: Kind) -> bool {
    let width = btn_width(ui.painter(), "", t);
    let (id, rect) = ui.allocate_space(vec2(width, 40.));
    btn(ui, rect, id, "", t, k)
}
fn primary(ui: &mut Ui, t: &str) -> bool {
    inline(ui, t, Primary)
}
fn plain(ui: &mut Ui, t: &str) -> bool {
    inline(ui, t, Quiet)
}
fn field(ui: &mut Ui, buf: &mut String, hint: &str, limit: usize, password: bool) {
    ui.add(
        text_field(buf, hint)
            .password(password)
            .char_limit(limit)
            .desired_width(ui.available_width().min(350.))
            .margin(Margin::symmetric(14, 10)),
    );
}

/// Six characters. The chosen one stands on its own light.
fn avatars(ui: &mut Ui, art: &Art, selected: &mut usize) {
    let (_, row) = ui.allocate_space(vec2(ui.available_width(), 74.));
    let step = (row.width() / 6.).min(82.);
    for (i, color) in COLORS.into_iter().enumerate() {
        let x = row.left() + step * (i as f32 + 0.5);
        let y = row.center().y - 4.;
        let res = hit_round(
            ui,
            center(x, y, step.min(66.), 66.),
            ("avatar", i),
            &format!("Personagem {}", i + 1),
            16,
        );
        if res.clicked() {
            *selected = i;
        }
        let t = ease(ui.ctx(), res.id.with("chosen"), *selected == i, 0.2);
        let p = ui.painter();
        light(p, pos2(x, y + 31.), vec2(27., 7.), color, 0.2 + 0.5 * t);
        let size = (step * 0.68).min(48.) * (1. + 0.05 * hover(&res) + 0.2 * t);
        art.pilot(p, x, y - 3. * t, size, i);
        if *selected == i {
            p.circle_filled(pos2(x + 20., y + 15.), 9., FG);
            icon(p, x + 20., y + 15., ic::CHECK, 12., DARK);
        }
    }
}
#[cfg(test)]
#[path = "online_tests.rs"]
pub(crate) mod tests;
