//! Real sessions use server-issued IDs. Demonstration indexes never address the hub.
use super::*;
use comms::{Command as Chat, Room as Conversation};
use hub::{Command, Presence, Status, View};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Online {
    server: Option<hub::Server>,
    hosted: String,
    ticket: String,
    account: String,
    client: Option<hub::Client>,
    view: Option<Arc<View>>,
    voice: comms::Voice,
    pub mic: bool,
    pub muted: bool,
    sharing: bool,
    room: Option<Conversation>,
    // Track the visible conversation so resuming after a modal or video session
    // fetches history and marks messages read only once it is visible again.
    visible: Option<Conversation>,
    drafts: HashMap<Conversation, String>,
    name: String,
    bio: String,
    avatar: usize,
    group: String,
    channels: HashMap<u64, String>,
    search: String,
    error: String,
    pub join: Option<String>,
}

fn person(view: &View, id: u64) -> Option<&hub::User> {
    view.users.iter().find(|u| u.id == id)
}

fn room_name(view: &View, room: Conversation) -> Option<String> {
    match room {
        Conversation::Direct(id) => person(view, id)
            .filter(|_| view.friends.contains(&id))
            .map(|u| u.name.clone()),
        Conversation::Channel(id) => view.chat.groups.iter().find_map(|g| {
            g.channels
                .iter()
                .find(|c| c.0 == id)
                .map(|c| format!("{}  /  #{}", g.name, c.1))
        }),
    }
}

fn call(view: &View) -> Option<Conversation> {
    view.chat.calls.iter().find(|c| c.0 == view.me).map(|c| c.1)
}

fn unread(v: &View, room: Conversation) -> u32 {
    v.chat
        .unread
        .iter()
        .find(|t| t.0 == room)
        .map_or(0, |t| t.1)
}

fn label(v: &View, room: Conversation) -> String {
    let mut name = room_name(v, room).unwrap_or_default();
    let count = unread(v, room);
    if count > 0 {
        name.push_str(&format!("  ·  {count} novas"));
    }
    if v.chat.calls.iter().any(|c| c.1 == room) {
        name.push_str("  ·  Em chamada");
    }
    name
}

impl Online {
    fn logout(&mut self, bridge: &mut bridge::Bridge) {
        self.voice.stop();
        *self = Self {
            server: self.server.take(),
            hosted: std::mem::take(&mut self.hosted),
            account: std::mem::take(&mut self.account),
            ticket: std::mem::take(&mut self.ticket),
            ..Default::default()
        };
        bridge.name = "Visitante".into();
    }

    fn send(&mut self, cmd: Command) -> bool {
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

    fn select(&mut self, room: Conversation) {
        if self.chat(Chat::Read(room)) {
            self.room = Some(room);
            self.visible = Some(room);
        }
    }

    fn received(&mut self, view: View, m: &mut Model, bridge: &mut bridge::Bridge) {
        let prev = self.view.as_deref();
        if prev.is_none()
            && let Some(user) = person(&view, view.me)
        {
            self.name = user.name.clone();
            self.avatar = user.avatar;
            self.bio = user.status.clone();
            m.notify("Perfil conectado");
        }
        if let Some(user) = person(&view, view.me)
            && prev
                .and_then(|v| person(v, v.me))
                .is_none_or(|old| old.name != user.name)
        {
            bridge.name = user.name.clone();
        }
        if prev.and_then(call) != call(&view) {
            self.mic = false;
            self.voice.stop();
        }
        if let Some(room) = self.room
            && room_name(&view, room).is_none()
        {
            self.room = None;
            self.drafts.remove(&room);
        }
        if let Some(old) = prev {
            if view.incoming.len() > old.incoming.len() {
                m.notify("Novo pedido de amizade");
            }
            if let Some((_, room)) = view
                .chat
                .calls
                .iter()
                .find(|c| c.0 != view.me && !old.chat.calls.contains(c))
            {
                m.notify(format!(
                    "Chamada em {}",
                    room_name(&view, *room).unwrap_or_default()
                ));
            }
            if let Some((room, _)) = view
                .chat
                .unread
                .iter()
                .find(|(room, n)| *n > unread(old, *room))
            {
                m.notify(format!(
                    "Nova mensagem em {}",
                    room_name(&view, *room).unwrap_or_default()
                ));
            }
        }
        if let Some(room) = self.room
            && (prev.is_none()
                || unread(&view, room) > 0
                    && prev.is_none_or(|v| unread(v, room) != unread(&view, room)))
        {
            self.visible = None;
        }
        self.view = Some(Arc::new(view));
    }

    pub fn sync(&mut self, m: &mut Model, bridge: &mut bridge::Bridge) {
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
                    m.notify(e.clone());
                    self.error = e;
                }
            }
        }
        let status = self.client.as_ref().map(hub::Client::status);
        if status == Some(Status::Closed) {
            let msg = std::mem::take(&mut self.error);
            self.logout(bridge);
            self.error = if msg.is_empty() {
                "Sessão encerrada".into()
            } else {
                msg
            };
        }
        if self.sharing && m.live.is_none() {
            self.chat(Chat::RevokeInvites);
        }
        self.sharing = m.live.is_some();
        if status == Some(Status::Retrying) {
            self.view = None;
        }
        if status != Some(Status::Online) {
            self.mic = false;
            self.visible = None;
            if self.client.is_some() {
                self.voice.stop();
            }
            return;
        }
        let visible = self.room.filter(|_| {
            self.view.is_some()
                && !matches!(m.page, Page::Settings | Page::Watch)
                && m.panel.is_none()
        });
        if self.visible != visible {
            self.visible = visible;
            if let Some(room) = visible {
                self.chat(Chat::Read(room));
            }
        }
        if let (Some(client), Some(view)) = (&mut self.client, &self.view)
            && let Some(e) = self
                .voice
                .tick(client, view.me, &view.chat, self.mic, !self.muted)
        {
            self.mic = false;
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

    fn server(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if self.server.is_none() {
                if ui.button("Hospedar servidor social").clicked() {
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
                    if ui.button("Copiar código social").clicked() {
                        ui.ctx().copy_text(self.hosted.clone());
                    }
                    if self.client.is_none() && ui.button("Usar neste PC").clicked() {
                        self.ticket = self.hosted.clone();
                    }
                }
                if self.client.is_none() && ui.button("Parar servidor").clicked() {
                    self.server = None;
                    if self.ticket == self.hosted {
                        self.ticket.clear();
                    }
                    self.hosted.clear();
                }
            }
        });
    }

    fn login(&mut self, ui: &mut Ui, art: &Art) {
        heading(ui, "Conectar com amigos");
        ui.label(soft("O servidor mantém os perfis e o histórico. Use um servidor de confiança e compartilhe o código em particular."));
        if self.client.is_some() {
            return;
        }
        self.server(ui);
        ui.separator();
        if ui.available_width() >= 790. {
            ui.columns(2, |columns| {
                self.credentials(&mut columns[0]);
                self.registration(&mut columns[1], art);
            });
        } else {
            self.credentials(ui);
            ui.add_space(8.);
            self.registration(ui, art);
        }
    }

    fn credentials(&mut self, ui: &mut Ui) {
        heading(ui, "Servidor e perfil local");
        field(
            ui,
            &mut self.ticket,
            "Código do servidor  ·  social1-…",
            2060,
            true,
        );
        field(
            ui,
            &mut self.account,
            "Perfil local neste Windows",
            24,
            false,
        );
        ui.label(soft("Escolha um identificador local com letras sem acentos, números, _ ou -. Para voltar, use o mesmo perfil do Windows e o mesmo identificador."));
        if primary(ui, "Entrar") {
            self.connect(false);
        }
    }

    fn registration(&mut self, ui: &mut Ui, art: &Art) {
        heading(ui, "Primeiro acesso");
        ui.label(soft(
            "Preencha o servidor e o perfil local, depois escolha seu nome e avatar.",
        ));
        field(ui, &mut self.name, "Nome público", 24, false);
        avatars(ui, art, &mut self.avatar);
        if primary(ui, "Cadastrar e entrar") {
            self.connect(true);
        }
    }

    fn profile(&mut self, ui: &mut Ui, art: &Art, v: &View) {
        heading(ui, "Meu perfil");
        field(ui, &mut self.name, "Nome público", 24, false);
        field(ui, &mut self.bio, "Sobre mim", 96, false);
        avatars(ui, art, &mut self.avatar);
        ui.horizontal_wrapped(|ui| {
            if primary(ui, "Salvar perfil") {
                self.send(Command::Profile(
                    self.name.clone(),
                    self.bio.clone(),
                    self.avatar,
                ));
            }
            let away = person(v, v.me).is_some_and(|p| p.presence == Presence::Away);
            if ui
                .button(if away {
                    "Ficar online"
                } else {
                    "Ficar ausente"
                })
                .clicked()
            {
                self.send(Command::Away(!away));
            }
        });
    }

    fn friends(&mut self, ui: &mut Ui, art: &Art, v: &View) {
        heading(ui, "Amigos e pedidos");
        field(
            ui,
            &mut self.search,
            "Buscar pessoas no servidor",
            24,
            false,
        );
        let search = self.search.trim().to_lowercase();
        for user in v
            .users
            .iter()
            .filter(|u| u.id != v.me && u.name.to_lowercase().contains(&search))
        {
            let id = user.id;
            ui.push_id(id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    avatar(ui, art, user.avatar, 36.);
                    let (name, color) = match user.presence {
                        Presence::Online => ("Online", MINT),
                        Presence::Away => ("Ausente", IRIS),
                        Presence::Offline => ("Offline", DIM),
                    };
                    ui.label(RichText::new(&user.name).font(bold(16.)));
                    ui.label(RichText::new(name).color(color));
                    if v.friends.contains(&id) {
                        let room = Conversation::Direct(id);
                        if ui
                            .button(format!("Conversar  ·  {}", label(v, room)))
                            .clicked()
                        {
                            self.select(room);
                        }
                    } else if v.incoming.contains(&id) {
                        if primary(ui, "Aceitar") {
                            self.send(Command::Accept(id));
                        }
                        if ui.button("Recusar").clicked() {
                            self.send(Command::Decline(id));
                        }
                    } else if v.outgoing.contains(&id) {
                        if ui.button("Cancelar pedido").clicked() {
                            self.send(Command::Cancel(id));
                        }
                    } else if ui.button("Adicionar").clicked() {
                        self.send(Command::Request(id));
                    }
                });
                if !user.status.is_empty() {
                    ui.label(soft(&user.status));
                }
                ui.separator();
            });
        }
        if v.users.len() == 1 {
            ui.label(soft(
                "Compartilhe o código do servidor para reunir seus amigos.",
            ));
        }
    }

    fn groups(&mut self, ui: &mut Ui, v: &View) {
        heading(ui, "Comunidades");
        ui.horizontal_wrapped(|ui| {
            field(ui, &mut self.group, "Nome da comunidade", 24, false);
            if primary(ui, "Criar comunidade") && self.chat(Chat::CreateGroup(self.group.clone())) {
                self.group.clear();
            }
        });
        for g in &v.chat.groups {
            ui.push_id(g.id, |ui| {
                ui.separator();
                heading(ui, &g.name);
                ui.horizontal_wrapped(|ui| {
                    for (id, name) in &g.channels {
                        let room = Conversation::Channel(*id);
                        let n = unread(v, room);
                        let suffix = if n > 0 {
                            format!(" · {n}")
                        } else {
                            String::new()
                        };
                        if ui.button(format!("# {name}{suffix}")).clicked() {
                            self.select(room);
                        }
                    }
                });
                if g.owner == v.me {
                    ui.horizontal_wrapped(|ui| {
                        let name = self.channels.entry(g.id).or_default();
                        field(ui, name, "Novo canal", 24, false);
                        if ui.button("Criar canal").clicked() {
                            let name = name.clone();
                            if self.chat(Chat::AddChannel(g.id, name)) {
                                self.channels.remove(&g.id);
                            }
                        }
                    });
                }
                ui.collapsing(format!("{} membros", g.members.len()), |ui| {
                    for user in &v.users {
                        let member = g.members.contains(&user.id);
                        if !member && (g.owner != v.me || !v.friends.contains(&user.id)) {
                            continue;
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.label(&user.name);
                            if g.owner == user.id {
                                ui.label(soft("Proprietário"));
                            } else if g.owner == v.me
                                && ui
                                    .button(if member { "Remover" } else { "Adicionar" })
                                    .clicked()
                            {
                                self.chat(if member {
                                    Chat::RemoveMember(g.id, user.id)
                                } else {
                                    Chat::AddMember(g.id, user.id)
                                });
                            }
                        });
                    }
                });
            });
        }
    }

    fn voice_bar(&mut self, ui: &mut Ui, v: &View, room: Conversation, cmd: &mut Option<Action>) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(RichText::new(format!("Voz  ·  {}", label(v, room))).color(MINT))
                .clicked()
            {
                self.select(room);
                *cmd = Some(Action::Go(match room {
                    Conversation::Direct(_) => Page::Home,
                    Conversation::Channel(_) => Page::Explore,
                }));
            }
            if ui
                .button(if self.mic {
                    "Desligar microfone"
                } else {
                    "Enviar microfone"
                })
                .clicked()
            {
                self.mic ^= true;
            }
            if ui
                .button(if self.muted { "Ouvir" } else { "Silenciar" })
                .clicked()
            {
                self.muted ^= true;
            }
            if ui.button("Sair da chamada").clicked() {
                self.mic = false;
                self.voice.stop();
                self.chat(Chat::Leave);
            }
        });
    }

    fn conversation(
        &mut self,
        ui: &mut Ui,
        v: &View,
        room: Conversation,
        bridge: &bridge::Bridge,
        cmd: &mut Option<Action>,
    ) {
        if ui.button("‹  Voltar").clicked() {
            self.room = None;
            return;
        }
        heading(ui, &room_name(v, room).unwrap_or_default());
        let names = v
            .chat
            .calls
            .iter()
            .filter(|(_, r)| *r == room)
            .filter_map(|(id, _)| person(v, *id))
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>();
        if !names.is_empty() {
            ui.label(soft(format!("Na chamada  ·  {}", names.join(", "))));
        }
        ui.horizontal_wrapped(|ui| {
            if call(v) != Some(room)
                && ui
                    .button(if call(v).is_some() {
                        "Trocar de chamada"
                    } else {
                        "Entrar na chamada"
                    })
                    .clicked()
            {
                self.mic = false;
                self.chat(Chat::Join(room));
            }
            if !bridge.active() && ui.button("Compartilhar tela").clicked() {
                *cmd = Some(Action::Open(Panel::Source));
            }
            if matches!(room, Conversation::Direct(_))
                && bridge.invite_ready
                && primary(ui, "Enviar convite da tela")
                && let Some(invite) = bridge.invitation()
            {
                self.chat(Chat::Invite(room, invite));
            }
        });
        ui.separator();
        ScrollArea::vertical()
            .id_salt(("messages", room))
            .stick_to_bottom(true)
            .max_height((ui.clip_rect().bottom() - ui.cursor().top() - 68.).clamp(165., 840.))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for msg in v.chat.messages.iter().filter(|m| m.room == room) {
                    ui.push_id(msg.id, |ui| {
                        let who = person(v, msg.from).map_or("Participante", |p| p.name.as_str());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(who)
                                    .font(bold(14.))
                                    .color(if msg.from == v.me { MINT } else { IRIS }),
                            );
                            ui.label(soft(format!(
                                "{:02}:{:02} UTC",
                                msg.timestamp / 3600 % 24,
                                msg.timestamp / 60 % 60
                            )));
                        });
                        ui.add(Label::new(&msg.text).wrap());
                        if let Some(code) = &msg.invite
                            && msg.from != v.me
                            && !bridge.active()
                            && primary(ui, "Abrir convite")
                        {
                            self.join = Some(code.clone());
                            *cmd = Some(Action::Open(Panel::Join));
                        }
                        ui.add_space(7.);
                    });
                }
                if !v.chat.messages.iter().any(|m| m.room == room) {
                    ui.label(soft("Comece a conversa."));
                }
            });
        let draft = self.drafts.entry(room).or_default();
        let mut send = false;
        ui.horizontal(|ui| {
            let edit = ui.add(
                TextEdit::singleline(draft)
                    .id_salt(("draft", room))
                    .desired_width((ui.available_width() - 110.).max(80.))
                    .hint_text("Escreva uma mensagem")
                    .char_limit(2048),
            );
            send = (edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                || primary(ui, "Enviar");
            if send {
                edit.request_focus();
            }
        });
        if send && !draft.trim().is_empty() {
            if draft.len() > 2048 || draft.contains("telei1-") || draft.contains("social1-") {
                self.error =
                    "Use até 2048 bytes e envie convites pelo botão da transmissão.".into();
                return;
            }
            let text = draft.clone();
            if self.chat(Chat::Send(room, text)) {
                self.drafts.remove(&room);
            }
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
    ui.add(
        Button::new(RichText::new(t).font(bold(14.)))
            .fill(rgb(0x7142cc))
            .corner_radius(10),
    )
    .clicked()
}
fn field(ui: &mut Ui, buf: &mut String, hint: &str, limit: usize, password: bool) {
    ui.add(
        TextEdit::singleline(buf)
            .hint_text(hint)
            .password(password)
            .char_limit(limit)
            .desired_width(ui.available_width().min(350.))
            .margin(Margin::symmetric(11, 8)),
    );
}

fn avatar(ui: &mut Ui, art: &Art, ix: usize, size: f32) -> Response {
    let (r, res) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    art.avatar(ui.painter(), r.center().x, r.center().y, size - 4., ix, 0.);
    res
}

fn avatars(ui: &mut Ui, art: &Art, selected: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        for i in 0..6 {
            let res = avatar(ui, art, i, 48.);
            if res.clicked() {
                *selected = i;
            }
            if *selected == i || res.hovered() {
                ui.painter()
                    .circle_stroke(res.rect.center(), 24., Stroke::new(2_f32, IRIS));
            }
        }
    });
}

#[cfg(test)]
#[path = "online_tests.rs"]
mod tests;

impl App {
    pub fn online_shell(&mut self, ui: &mut Ui) {
        let b = ui.max_rect();
        let p = ui.painter().clone();
        let w = b.width();
        let watch = self.m.page == Page::Watch;
        let top = 66.;
        gradient(&p, b, 0., rgb(0x1c162e), BG, false);
        card(&p, r(0., 0., w, top), 0, SIDE, CLEAR);
        line(&p, 0., top, w);
        if self.m.panel.is_some() {
            ui.disable();
        }
        mark(&p, 20., top / 2., 0.88);
        text(&p, 65., top / 2. - 2., "telei", head(31.), FG);
        if hit(ui, r(12., 9., 133., 48.), "start", "Início").clicked() && !watch {
            self.online.room = None;
            self.act(Action::Go(Page::Home));
        }
        if tool(
            ui,
            center(w - 34., 33., 38., 38.),
            "Tela cheia  ·  F11",
            ic::CORNERS_OUT,
            SOFT,
        ) {
            self.fullscreen(ui.ctx());
        }
        if watch {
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
            return;
        }
        if btn(
            ui,
            r(w - 205., 13., 138., 40.),
            "invite",
            ic::USER_PLUS,
            "Convidar",
            Primary,
        ) {
            self.act(Action::Open(Panel::Invite));
        }
        if tool(
            ui,
            center(w - 239., 33., 38., 38.),
            "Configurações",
            ic::GEAR_SIX,
            SOFT,
        ) {
            self.act(Action::Go(if self.m.page == Page::Settings {
                Page::Home
            } else {
                Page::Settings
            }));
        }
        if self.m.live.is_some() {
            let pending = self
                .m
                .access
                .iter()
                .filter(|v| **v == Access::Pending)
                .count();
            let title = if pending > 0 {
                format!("{pending} pedidos")
            } else {
                "Ao vivo".into()
            };
            if btn(
                ui,
                r(w - 402., 13., 132., 40.),
                "pending",
                ic::USERS,
                &title,
                Selected,
            ) {
                self.act(Action::Open(Panel::Controls));
            }
        }
        let margin = if w < 750. { 16. } else { 34. };
        let width = (w - 2. * margin).min(1040.);
        let body = r((w - width) * 0.5, top + 20., width, b.height() - top - 26.);
        let mut area = ui.new_child(UiBuilder::new().max_rect(body));
        area.set_clip_rect(body);
        let style = area.style_mut();
        style.spacing.item_spacing = vec2(10., 9.);
        style.spacing.button_padding = vec2(13., 8.);
        style.visuals.widgets.inactive.weak_bg_fill = rgb(0x352d4e);
        style.visuals.widgets.hovered.weak_bg_fill = rgb(0x463765);
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
        ] {
            widget.corner_radius = 9.into();
        }

        let view = self.online.view.clone();
        if let Some(v) = view.as_deref()
            && let Some(room) = call(v)
        {
            self.online.voice_bar(&mut area, v, room, &mut self.cmd);
        }
        if let Some(client) = self.online.client.as_ref().map(hub::Client::status) {
            area.horizontal_wrapped(|ui| {
                let name = view
                    .as_ref()
                    .and_then(|v| person(v, v.me))
                    .map_or("Perfil", |p| p.name.as_str());
                let status = match client {
                    Status::Connecting => "Conectando…",
                    Status::Online => "Conectado",
                    Status::Retrying => "Reconectando…",
                    Status::Closed => "Desconectado",
                };
                ui.label(soft(format!("{name}  ·  {status}")));
                if let Some(v) = &view {
                    for (tab, t) in [
                        (Page::Home, "Amigos"),
                        (Page::Explore, "Comunidades"),
                        (Page::Settings, "Perfil"),
                    ] {
                        let count = match tab {
                            Page::Home | Page::Explore => {
                                v.chat
                                    .unread
                                    .iter()
                                    .filter(|(r, _)| {
                                        matches!(r, Conversation::Direct(_)) == (tab == Page::Home)
                                    })
                                    .map(|x| x.1 as usize)
                                    .sum::<usize>()
                                    + if tab == Page::Home {
                                        v.incoming.len()
                                    } else {
                                        0
                                    }
                            }
                            _ => 0,
                        };
                        if ui
                            .selectable_label(
                                self.m.page == tab && self.online.room.is_none(),
                                if count > 0 {
                                    format!("{t}  ·  {count}")
                                } else {
                                    t.into()
                                },
                            )
                            .clicked()
                        {
                            self.online.room = None;
                            self.act(Action::Go(tab));
                        }
                    }
                }
                if ui.button("Sair da conta").clicked() {
                    self.online.logout(&mut self.bridge);
                    self.act(Action::Go(Page::Home));
                }
            });
            if self.online.client.is_none() {
                return;
            }
        }
        if !self.online.error.is_empty() {
            area.label(RichText::new(&self.online.error).color(ROSE));
        }
        let page = self.m.page;
        let room = self.online.room;
        ScrollArea::vertical().id_salt(("live-body",page,room)).auto_shrink([false,false]).show(&mut area,|ui|{
            if self.m.live.is_some() || (view.is_none() && page!=Page::Settings) {
                self.streaming_card(ui);
                ui.add_space(8.);
            }
            Frame::new().corner_radius(18).fill(PANEL).stroke(Stroke::new(1_f32,LINE)).inner_margin(20).show(ui,|ui| {
                ui.set_min_width(ui.available_width());
                if page==Page::Settings {
                    if ui.button("‹  Início").clicked(){self.act(Action::Go(Page::Home));}
                    heading(ui,"Configurações");
                    if ui.checkbox(&mut self.m.reduced,"Reduzir movimento").changed(){
                        ui.ctx().style_mut(|s|s.animation_time=if self.m.reduced {0.}else{0.15});
                    }
                    ui.add(Slider::new(&mut self.m.volume,0..=100).text("Volume da transmissão"));
                    ui.label(soft("As configurações de vídeo e os ganhos do mixer são salvos neste PC. As fontes começam desligadas."));
                    if let Some(v)=&view {self.online.profile(ui,&self.art,v);self.online.server(ui);}
                } else if let Some(v)=&view {
                    if let Some(room)=room {
                        self.online.conversation(ui,v,room,&self.bridge,&mut self.cmd);
                    } else if page==Page::Explore {
                        self.online.groups(ui,v);
                    } else {
                        self.online.friends(ui,&self.art,v);
                        self.online.server(ui);
                    }
                } else {
                    self.online.login(ui,&self.art);
                }
            });
        });
    }

    fn streaming_card(&mut self, ui: &mut Ui) {
        Frame::new().corner_radius(18).fill(rgb(0x2a2140)).stroke(Stroke::new(1_f32,rgb(0x52436d))).inner_margin(20).show(ui,|ui|{
            ui.set_min_width(ui.available_width());
            if self.m.live.is_some(){
                ui.horizontal_wrapped(|ui| {
                    if primary(ui,"Ver espectadores"){self.act(Action::Open(Panel::Controls));}
                    if ui.button("Mixer de áudio").clicked(){self.act(Action::Open(Panel::Mixer));}
                    if ui.button("Conexão").clicked(){self.act(Action::Open(Panel::Link));}
                    if ui.button(RichText::new("Encerrar transmissão").color(ROSE)).clicked(){self.act(Action::Open(Panel::End));}
                });
                ui.collapsing("Prévia ao vivo", |ui| {
                    let w=ui.available_width().min(620.);
                    let (_,rect)=ui.allocate_space(vec2(w,w*9./16.));
                    self.bridge.picture(ui.painter(),rect);
                });
            } else {
                heading(ui,"Compartilhar tela");
                ui.label(soft("Escolha uma janela ou um monitor. Você aprova cada espectador antes de transmitir."));
                ui.horizontal_wrapped(|ui| {
                    if primary(ui,"Transmitir tela"){self.act(Action::Open(Panel::Source));}
                    if ui.button("Usar convite").clicked(){self.act(Action::Open(Panel::Join));}
                });
            }
        });
    }
}
