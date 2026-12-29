//! Real sessions use server-issued IDs. Demonstration indexes never address the hub.
use super::*;
use comms::{Command as Chat, Room as Conversation};
use hub::{Command, Presence, Status, View};
mod access;
mod cloud;
mod constellation;
mod friends;
mod servers;

#[derive(Default)]
pub(super) struct Online {
    cloud: cloud::Cloud,
    email: String,
    password: String,
    remember: bool,
    restoring: bool,
    saved_available: bool,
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
    room: Option<Conversation>,
    pub watch_request: Option<String>,
    joining: Option<Conversation>,
    current_server: Option<u64>,
    roster: Vec<u64>,
    streams: Vec<Option<String>>,
    microphones: Vec<bool>,
    pub levels: [[f32; 4]; 8],
    advertised: Option<(Instant, bool, bool)>,
    pub(crate) show_password: bool,
    pub(crate) private: bool,
    pub(crate) directory: bool,
    pub(crate) featured: Option<u64>,
    pub(crate) pending_remove: Option<u64>,
    pub(crate) pending_group: Option<String>,
    pub(crate) pending_channel: Option<(u64, String)>,
    name: String,
    bio: String,
    avatar: usize,
    search: String,
    people_tab: usize,
    error: String,
}

fn person(view: &View, id: u64) -> Option<&hub::User> {
    view.users.iter().find(|u| u.id == id)
}

fn channel(v: &View, room: Conversation) -> Option<(&comms::Group, &str)> {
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
        if hub::Client::has_saved_session() {
            self.saved_available = true;
            self.remember = true;
            self.authenticate(hub::LoginAction::Restore);
        }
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

    pub(super) fn close_room(&mut self) {
        self.current_server = None;
    }
    pub fn in_call(&self) -> bool {
        self.room.is_some()
    }
    pub fn on_air(&self, i: usize) -> bool {
        self.streams.get(i).is_some_and(Option::is_some)
    }
    pub fn mic_on(&self, i: usize) -> bool {
        if i == 0 {
            self.mic
        } else {
            self.microphones.get(i) == Some(&true)
        }
    }
    pub fn watch(&self, i: usize) -> Option<String> {
        self.streams.get(i)?.clone()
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
        self.watch_request = None;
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
                m.notify("Perfil conectado");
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
                        m.notify(format!("Convite para o servidor {}", g.name));
                    } else if self.pending_group.as_ref() == Some(&g.name) {
                        self.current_server = Some(g.id);
                        self.pending_group = None;
                        m.act(Action::Go(Page::Explore));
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
        }
        if let Some((id, name)) = &self.pending_channel
            && view
                .chat
                .groups
                .iter()
                .any(|g| g.id == *id && g.channels.iter().any(|c| c.1 == *name))
        {
            self.pending_channel = None;
            m.notify("Canal de voz criado");
        }
        let next = call(&view);
        if self.room != next {
            self.watch_request = None;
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
                m.voice = Some((0, 0));
                m.started = m.time;
                m.act(Action::Go(Page::Call));
            } else {
                m.notify("Você saiu do canal de voz");
            }
        }
        if self.joining == next {
            self.joining = None;
        }
        // The prototype renders a compact list, but the transport always uses
        // server IDs. Keep the local participant first and preserve focus by ID.
        let focused = m.focus.and_then(|i| self.roster.get(i).copied());
        self.roster.clear();
        self.roster.push(view.me);
        if let Some(room) = next
            && let Some((g, name)) = channel(&view, room)
        {
            m.groups[0].voice[0] = name.into();
            m.groups[0].name = g.name.clone();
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
                name: u.name.clone(),
                avatar: u.avatar,
                status: u.status.clone(),
                friend: view.friends.contains(&u.id),
            })
            .collect();
        m.focus = focused.and_then(|id| self.roster.iter().position(|&a| a == id));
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
                m.notify("Não foi possível anunciar a tela ao canal.");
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
        self.cloud.poll(m.page == Page::Settings);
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
            self.reset(bridge);
            self.saved_available = hub::Client::has_saved_session();
            self.remember = remember;
            self.signup = signup;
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

    fn server(&mut self, ui: &mut Ui) {
        if (self.hosted() || !self.private) && self.server.is_none() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if self.server.is_none() {
                if primary(ui, "Hospedar servidor") {
                    match hub::Server::start() {
                        Ok(s) => {
                            self.server = Some(s);
                            self.error.clear();
                        }
                        Err(e) => self.error = e.to_string(),
                    }
                }
                ui.label(soft("Ou use o código de um amigo."));
            } else {
                if self.hosted.is_empty() {
                    ui.spinner();
                    ui.label("Preparando servidor…");
                } else {
                    ui.label(RichText::new("Servidor ativo").color(MINT));
                    if primary(ui, "Copiar código") {
                        ui.ctx().copy_text(self.hosted.clone());
                    }
                    if self.client.is_none() && primary(ui, "Usar neste PC") {
                        self.ticket = self.hosted.clone();
                    }
                }
                if self.client.is_none() && primary(ui, "Parar servidor") {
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
        match hub::Client::hosted(self.email.trim().to_owned(), action, self.remember) {
            Ok(client) => {
                self.client = Some(client);
                self.error.clear();
            }
            Err(e) => self.error = e.to_string(),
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
        let (_, row) = ui.allocate_space(vec2(w, 41.));
        for (i, label) in [(0, "Entrar"), (1, "Primeiro acesso")] {
            if btn(
                ui,
                r(
                    row.left() + i as f32 * (w + 8.) / 2.,
                    row.top(),
                    (w - 8.) / 2.,
                    41.,
                ),
                ("private-mode", i),
                "",
                label,
                if self.signup == (i == 1) {
                    Selected
                } else {
                    Quiet
                },
            ) {
                self.signup = i == 1;
                self.error.clear();
            }
        }
        ui.add_space(7.);
        access::entry(
            ui,
            "Código do servidor",
            "social1-…",
            ic::HARD_DRIVES,
            &mut self.ticket,
            2060,
            true,
        );
        access::entry(
            ui,
            "Perfil local",
            "Identificador neste Windows",
            ic::USER,
            &mut self.account,
            24,
            false,
        );
        if self.signup {
            access::entry(
                ui,
                "Nome público",
                "Seu nome",
                ic::IDENTIFICATION_CARD,
                &mut self.name,
                24,
                false,
            );
            avatars(ui, art, &mut self.avatar);
        }
        let (_, a) = ui.allocate_space(vec2(w, 46.));
        if btn(
            ui,
            a,
            "connect-private",
            ic::ARROW_RIGHT,
            if self.signup {
                "Cadastrar e entrar"
            } else {
                "Entrar no servidor"
            },
            Primary,
        ) {
            self.connect(self.signup);
        }
        ui.add_space(5.);
        ui.label(soft("Use o mesmo perfil do Windows para voltar. Compartilhe o código só com pessoas de confiança."));
        self.server(ui);
    }

    fn profile(&mut self, ui: &mut Ui, art: &Art, v: &View) {
        let w = ui.available_width();
        let (_, hdr) = ui.allocate_space(vec2(w, 35.));
        title(
            ui.painter(),
            hdr.left(),
            hdr.center().y,
            w * 0.44,
            "Meu perfil",
            22.,
            FG,
        );
        if self.hosted() {
            fit(
                ui.painter(),
                hdr.left() + w * 0.46,
                hdr.center().y,
                w * 0.53,
                &self.email,
                normal(13.),
                SOFT,
            );
        }
        let (_, row) = ui.allocate_space(vec2(w, 69.));
        let p = ui.painter().clone();
        let split = (w * 0.42).max(174.);
        text(
            &p,
            row.left(),
            row.top() + 9.,
            "Nome público",
            bold(13.5),
            SOFT,
        );
        text(
            &p,
            row.left() + split,
            row.top() + 9.,
            "Sobre mim",
            bold(13.5),
            SOFT,
        );
        input(
            ui,
            r(row.left(), row.top() + 25., split - 14., 43.),
            "nickname",
            &mut self.name,
            "Seu nome",
            24,
        );
        input(
            ui,
            r(row.left() + split, row.top() + 25., w - split, 43.),
            "bio",
            &mut self.bio,
            "O que você está fazendo?",
            96,
        );
        ui.add_space(3.);
        avatars(ui, art, &mut self.avatar);
        ui.add_space(2.);
        let (_, row) = ui.allocate_space(vec2(w, 44.));
        let away = person(v, v.me).is_some_and(|p| p.presence == Presence::Away);
        if btn(
            ui,
            r(row.left(), row.top(), 167., 44.),
            "save-profile",
            ic::CHECK,
            "Salvar perfil",
            Primary,
        ) {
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
        if btn(
            ui,
            r(row.left() + 179., row.top(), 165., 44.),
            "presence",
            if away { ic::SUN } else { ic::MOON },
            if away {
                "Ficar online"
            } else {
                "Ficar ausente"
            },
            Quiet,
        ) {
            self.send(Command::Away(!away));
        }
    }
}

fn soft(text: impl Into<String>) -> RichText {
    RichText::new(text).color(SOFT)
}
fn heading(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).font(head(23.)));
}
fn primary(ui: &mut Ui, t: &str) -> bool {
    let width = ui
        .painter()
        .layout_no_wrap(t.to_owned(), bold(13.5), FG)
        .size()
        .x
        + 36.;
    let (id, rect) = ui.allocate_space(vec2(width, 39.));
    btn(ui, rect, id, "", t, Primary)
}
fn field(ui: &mut Ui, buf: &mut String, hint: &str, limit: usize, password: bool) {
    ui.add(
        text_field(buf, hint)
            .password(password)
            .char_limit(limit)
            .desired_width(ui.available_width().min(350.))
            .margin(Margin::symmetric(11, 8)),
    );
}

fn avatars(ui: &mut Ui, art: &Art, selected: &mut usize) {
    let (_, row) = ui.allocate_space(vec2(ui.available_width(), 56.));
    for i in 0..6 {
        let x = row.left() + 27. + i as f32 * ((row.width() - 54.) / 5.).min(63.);
        let y = row.center().y;
        let res = hit(
            ui,
            center(x, y, 51., 51.),
            ("avatar", i),
            &format!("Personagem {}", i + 1),
        );
        if res.clicked() {
            *selected = i;
        }
        let level = ui.ctx().animate_bool_with_time(
            res.id.with("chosen"),
            *selected == i,
            ui.style().animation_time,
        );
        art.avatar(
            ui.painter(),
            x,
            y,
            40. + hover(&res) * 3. + level * 3.,
            i,
            level,
        );
        if *selected == i {
            ui.painter().circle_filled(pos2(x + 17., y + 16.), 9., BG);
            solid(ui.painter(), x + 17., y + 16., ic::CHECK_CIRCLE, 18., MINT);
        }
    }
}
#[cfg(test)]
#[path = "online_tests.rs"]
mod tests;

impl App {
    pub fn online_watch(&mut self, ui: &mut Ui) {
        let b = ui.max_rect();
        let p = ui.painter().clone();
        let w = b.width();
        let top = 66.;
        gradient(&p, b, 0., rgb(0x1c162e), BG, false);
        card(&p, r(0., 0., w, top), 0, SIDE, CLEAR);
        line(&p, 0., top, w);
        if self.m.panel.is_some() {
            ui.disable();
        }
        mark(&p, 20., top / 2., 0.88);
        text(&p, 65., top / 2. - 2., "telei", head(31.), FG);
        if tool(
            ui,
            center(w - 34., 33., 38., 38.),
            "Tela cheia  ·  F11",
            ic::CORNERS_OUT,
            SOFT,
        ) {
            self.fullscreen(ui.ctx());
        }
        if btn(
            ui,
            r(w - 207., 13., 142., 40.),
            "network",
            ic::CELL_SIGNAL_FULL,
            "Conexão",
            Quiet,
        ) {
            self.act(Action::Open(Panel::Link));
        }
        if self.online.mic
            && btn(
                ui,
                r(156., 13., 176., 40.),
                "mic-off",
                ic::MICROPHONE,
                "Desligar microfone",
                Danger,
            )
        {
            self.online.mic = false;
        }
        self.watch(ui, r(0., top, w, b.height() - top));
    }
}

// Visual fixtures are installed only by the native screenshot harness. No
// connection, microphone, capture or account credentials are used here.
impl Online {
    pub(crate) fn preview(&mut self, s: &str, m: &mut Model, bridge: &mut bridge::Bridge) {
        self.private = s == "login-privado";
        self.signup = s.starts_with("cadastro");
        self.verifying = s == "confirmacao";
        if s == "login-erro" {
            self.error = "Digite um e-mail válido.".into();
        }
        if !s.starts_with("conta-") {
            return;
        }
        let example = Model::demo();
        let mut v = View {
            me: 1,
            users: example
                .people
                .iter()
                .enumerate()
                .map(|(i, u)| hub::User {
                    id: i as u64 + 1,
                    name: u.name.clone(),
                    status: match i {
                        1 => "Jogando Horizonte",
                        2 => "Ouvindo Nebulosa",
                        3 => "Noite de cinema",
                        _ => "",
                    }
                    .to_owned(),
                    presence: match i {
                        5 => Presence::Away,
                        6 => Presence::Offline,
                        _ => Presence::Online,
                    },
                    avatar: u.avatar,
                })
                .collect(),
            incoming: vec![7],
            outgoing: vec![8],
            friends: vec![2, 3, 4, 5, 6],
            chat: Default::default(),
        };
        for (i, g) in example.groups.iter().take(6).enumerate() {
            v.chat.groups.push(comms::Group {
                id: i as u64 + 1,
                name: g.name.clone(),
                owner: 1,
                members: if s == "conta-convite" {
                    vec![1, 2]
                } else {
                    (1..=6).collect()
                },
                channels: g
                    .voice
                    .iter()
                    .enumerate()
                    .map(|(j, name)| ((1 + i * 10 + j) as u64, name.clone()))
                    .collect(),
            });
        }
        if s == "conta-vazia" {
            v.chat.groups.clear();
            v.friends.clear();
            v.incoming.clear();
            v.outgoing.clear();
        }
        if s == "conta-oito" {
            v.users[2].name = "Nicolas de Oliveira Lima".into();
            v.chat.groups[0].members.extend([7, 8]);
        }
        if matches!(
            s,
            "conta-voz" | "conta-oito" | "conta-ao-vivo" | "conta-aguardando" | "conta-solo"
        ) {
            for id in 1..=if s == "conta-oito" {
                8
            } else if s == "conta-solo" {
                1
            } else {
                6
            } {
                v.chat.calls.push((id, Conversation::Channel(1)));
                v.chat.speakers.insert(id, id);
            }
        }
        self.received(v, m, bridge);
        m.toast = None;
        match s {
            "conta-pedidos" => m.act(Action::Go(Page::Invites)),
            "conta-servidores" => m.act(Action::Go(Page::Explore)),
            "conta-servidor" | "conta-convite" => {
                self.current_server = Some(1);
                m.act(Action::Go(Page::Explore));
                if s == "conta-convite" {
                    m.act(Action::Open(Panel::Invite));
                }
            }
            "conta-aguardando" => m.act(Action::Go(Page::Watch)),
            "conta-ajustes" => m.act(Action::Go(Page::Settings)),
            s if s.starts_with("conta-amigos") || s == "conta-busca" => {
                self.directory = s == "conta-busca";
                m.act(Action::Go(Page::Friends));
            }
            "conta-voz" | "conta-oito" | "conta-ao-vivo" => {
                self.levels[1] = [0.73, 1., 0.6, 0.8];
                self.microphones[1] = true;
                self.microphones[3] = true;
                if s == "conta-ao-vivo" {
                    self.streams[2] = Some(String::new());
                }
            }
            _ => {}
        }
    }
}
