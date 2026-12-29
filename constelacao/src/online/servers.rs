use super::*;
use crate::shell::nav;

fn population(v: &View, g: &comms::Group) -> usize {
    g.members
        .iter()
        .filter(|&&id| person(v, id).is_some_and(|u| u.presence != Presence::Offline))
        .count()
}

impl Online {
    pub(crate) fn can_invite(&self, page: Page) -> bool {
        matches!(page, Page::Call | Page::Explore)
            && self.view.as_ref().is_some_and(|v| {
                v.chat
                    .groups
                    .iter()
                    .any(|g| Some(g.id) == self.current_server && g.owner == v.me)
            })
    }
}

impl App {
    pub(crate) fn online_action(&mut self, ctx: &Context, a: &Action) -> bool {
        match *a {
            Action::Mic if self.online.in_call() => {
                self.online.mic ^= true;
            }
            Action::Mute if self.online.in_call() => {
                self.online.muted ^= true;
            }
            Action::Disconnect => {
                self.online.leave(&mut self.m, &mut self.bridge);
                self.m.act(Action::Go(Page::Explore));
                self.m.notify("Você saiu da chamada");
            }
            Action::Go(Page::Call) if !self.online.in_call() => {
                self.dispatch(ctx, Action::Go(Page::Home));
            }
            Action::Go(Page::Call) | Action::ExitViewer => {
                if let Some(v) = self.online.view.as_deref()
                    && let Some((g, _)) = self.online.room.and_then(|room| channel(v, room))
                {
                    self.online.current_server = Some(g.id);
                }
                return false;
            }
            Action::Go(Page::Chat(_))
            | Action::Open(Panel::Join)
            | Action::Watch
            | Action::Voice(_)
            | Action::CreateChannel(false) => return true,
            Action::Open(Panel::Invite) if !self.online.can_invite(self.m.page) => return true,
            Action::Open(Panel::Source) | Action::Publish | Action::PublishPreset
                if !self.online.in_call() || self.online.joining.is_some() =>
            {
                self.m.notify("Entre em um canal de voz primeiro.");
            }
            Action::CreateGroup | Action::CreateChannel(true) => {
                let name = self.m.field.trim().to_owned();
                if name.is_empty()
                    || name.chars().count() > 24
                    || name.chars().any(char::is_control)
                {
                    self.m.error = "Digite um nome de até 24 caracteres.".into();
                    return true;
                }
                let success = if matches!(a, Action::CreateGroup) {
                    if self.online.chat(Chat::CreateGroup(name.clone())) {
                        self.online.pending_group = Some(name);
                        true
                    } else {
                        false
                    }
                } else if let Some(id) = self.online.current_server
                    && self.online.chat(Chat::AddChannel(id, name.clone()))
                {
                    self.online.pending_channel = Some((id, name));
                    true
                } else {
                    false
                };
                if success {
                    self.dispatch(ctx, Action::Close);
                } else {
                    self.m.error = self.online.error.clone();
                }
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn request_screen(&mut self, i: usize) {
        if self.bridge.active() || !self.online.in_call() {
            return;
        }
        if let Some(key) = self.online.watch(i) {
            self.online.watch_request = Some(key);
        }
    }
    pub(crate) fn open_active_server(&mut self) {
        if let Some(v) = self.online.view.as_deref()
            && let Some((g, _)) = self.online.room.and_then(|r| channel(v, r))
        {
            self.open_server(g.id);
        }
    }
    pub(super) fn open_server(&mut self, id: u64) {
        self.online.current_server = Some(id);
        self.online.pending_remove = None;
        self.act(Action::Go(Page::Explore));
    }
    pub(crate) fn return_to_call(&mut self) {
        self.act(Action::Go(Page::Call));
    }
    fn enter_voice(&mut self, id: u64) {
        let room = Conversation::Channel(id);
        if self.online.room == Some(room) {
            self.return_to_call();
            return;
        }
        if self.online.joining.is_some() {
            return;
        }
        if self.bridge.active() {
            self.m
                .notify("Encerre a transmissão antes de trocar de canal.");
            return;
        }
        if self
            .online
            .view
            .as_ref()
            .is_some_and(|v| channel(v, room).is_some())
            && self.online.chat(Chat::Join(room))
        {
            self.online.mic = false;
            self.online.joining = Some(room);
            self.m.notify("Conectando ao canal de voz…");
        }
    }

    pub(crate) fn online_channels(&mut self, ui: &mut Ui, b: Rect) {
        let Some(v) = self.online.view.clone() else {
            return;
        };
        let p = ui.painter().clone();
        let x = b.left();
        let w = b.width();
        let bottom = b.bottom() - if b.height() < 620. { 64. } else { 78. };
        let cy = (bottom + b.bottom()) / 2.;
        let active = self.online.in_call();
        let (name, pic) = self.online.identity();
        let (label, color) = self.online.connection_label();
        let actions = if active { 112. } else { 44. };
        p.rect_filled(b.with_min_y(bottom), 0, rgb(0x13111e));
        line(&p, x, bottom, w);
        let me = hit(
            ui,
            r(x + 6., cy - 25., w - actions - 6., 50.),
            "self",
            "Meu perfil",
        );
        light(&me);
        self.art.avatar(&p, x + 34., cy, 38., pic, 0.);
        p.circle(pos2(x + 47., cy + 14.), 6., color, Stroke::new(2_f32, SIDE));
        fit(
            &p,
            x + 61.,
            cy - 10.,
            w - actions - 62.,
            name,
            bold(15.),
            FG,
        );
        fit(
            &p,
            x + 61.,
            cy + 12.,
            w - actions - 62.,
            label,
            normal(12.),
            SOFT,
        );
        if me.clicked()
            || tool(
                ui,
                center(b.right() - 24., cy, 34., 36.),
                "Configurações",
                ic::GEAR_SIX,
                SOFT,
            )
        {
            self.act(Action::Go(Page::Settings));
        }
        let mut end = bottom;
        if active {
            let mic = self.online.mic;
            let muted = self.online.muted;
            if tool(
                ui,
                center(b.right() - 92., cy, 32., 36.),
                if mic {
                    "Desligar microfone"
                } else {
                    "Ativar microfone"
                },
                if mic {
                    ic::MICROPHONE
                } else {
                    ic::MICROPHONE_SLASH
                },
                if mic { MINT } else { ROSE },
            ) {
                self.act(Action::Mic);
            }
            if tool(
                ui,
                center(b.right() - 58., cy, 32., 36.),
                if muted { "Ouvir" } else { "Silenciar" },
                if muted {
                    ic::SPEAKER_SLASH
                } else {
                    ic::HEADPHONES
                },
                SOFT,
            ) {
                self.act(Action::Mute);
            }
            end -= 70.;
            line(&p, x + 16., end, w - 32.);
            let r = hit(
                ui,
                r(x + 7., end + 5., w - 52., 60.),
                "voice-return",
                "Voltar à chamada",
            );
            light(&r);
            icon(&p, x + 29., end + 24., ic::CELL_SIGNAL_FULL, 20., MINT);
            text(
                &p,
                x + 47.,
                end + 24.,
                if self.m.live.is_some() {
                    "Transmitindo"
                } else {
                    "Voz conectada"
                },
                bold(14.),
                MINT,
            );
            fit(
                &p,
                x + 47.,
                end + 46.,
                w - 94.,
                &format!(
                    "{}  /  {}",
                    self.m.groups[0].voice[0], self.m.groups[0].name
                ),
                normal(12.5),
                SOFT,
            );
            if r.clicked() {
                self.return_to_call();
            }
            if tool(
                ui,
                center(b.right() - 27., end + 35., 36., 36.),
                "Desconectar",
                ic::PHONE_DISCONNECT,
                SOFT,
            ) {
                self.leave_call();
            }
        }
        if let Some(g) = v
            .chat
            .groups
            .iter()
            .find(|g| Some(g.id) == self.online.current_server)
            && matches!(self.m.page, Page::Call | Page::Explore)
        {
            let banner = b.with_max_y(b.top() + 98.);
            self.sky.panorama(&p, banner, 0, 0., true);
            gradient(&p, banner, 0., rgb(0x141022), CLEAR, true);
            let open = hit(ui, banner, "server", "Ver servidor");
            title(&p, x + 20., b.top() + 35., w - 65., &g.name, 25., FG);
            icon(&p, b.right() - 28., b.top() + 35., ic::CARET_DOWN, 16., FG);
            p.circle_filled(pos2(x + 26., b.top() + 69.), 4., MINT);
            text(
                &p,
                x + 39.,
                b.top() + 69.,
                format!("{} online", population(&v, g)),
                normal(13.5),
                FG,
            );
            if open.clicked() {
                self.open_server(g.id);
            }
            let participants = v
                .chat
                .calls
                .iter()
                .filter(|c| g.channels.iter().any(|a| c.1 == Conversation::Channel(a.0)))
                .count();
            let h = 68. + g.channels.len() as f32 * 48. + participants as f32 * 37.;
            scroll(
                ui,
                b.with_min_y(banner.bottom()).with_max_y(end),
                ("channels", g.id),
                h,
                |ui, a| {
                    let p = ui.painter().clone();
                    let mut y = a.top() + 30.;
                    icon(&p, x + 27., y, ic::CARET_DOWN, 13., DIM);
                    eyebrow(&p, x + 44., y, "CANAIS DE VOZ", DIM);
                    if g.owner == v.me
                        && tool(
                            ui,
                            center(b.right() - 29., y, 33., 33.),
                            "Novo canal de voz",
                            ic::PLUS,
                            SOFT,
                        )
                    {
                        self.act(Action::Open(Panel::Channel(true)));
                    }
                    y += 24.;
                    for (id, name) in &g.channels {
                        let room = Conversation::Channel(*id);
                        let sel = self.online.room == Some(room);
                        if nav(
                            ui,
                            r(x + 12., y, w - 24., 42.),
                            ("voice", id),
                            ic::SPEAKER_HIGH,
                            name,
                            sel,
                        ) {
                            self.enter_voice(*id);
                        }
                        if sel {
                            pulse(&p, b.right() - 35., y + 21., IRIS, self.clock, 0.68);
                        } else if self.online.joining == Some(room) {
                            icon(&p, b.right() - 35., y + 21., ic::HOURGLASS, 19., IRIS);
                        }
                        y += 48.;
                        for u in v
                            .chat
                            .calls
                            .iter()
                            .filter(|c| c.1 == room)
                            .filter_map(|c| person(&v, c.0))
                        {
                            let cy = y + 15.;
                            let slot = self.online.roster.iter().position(|&i| i == u.id);
                            let level = slot
                                .filter(|_| sel)
                                .map_or(0., |i| self.online.levels[i][1]);
                            self.art.avatar(&p, x + 58., cy, 25., u.avatar, level);
                            fit(
                                &p,
                                x + 80.,
                                cy,
                                w - 136.,
                                &u.name,
                                bold(14.),
                                if u.id == v.me { FG } else { SOFT },
                            );
                            if u.id == g.owner {
                                solid(
                                    &p,
                                    x + 80.
                                        + (p.layout_no_wrap(u.name.clone(), bold(14.), FG)
                                            .size()
                                            .x
                                            + 14.)
                                            .min(w - 128.),
                                    cy,
                                    ic::CROWN_SIMPLE,
                                    14.,
                                    rgb(0xffce8c),
                                );
                            }
                            if let Some(i) = slot.filter(|_| sel) {
                                if self.online.on_air(i) || (i == 0 && self.m.live.is_some()) {
                                    icon(&p, b.right() - 32., cy, ic::SCREENCAST, 18., ROSE);
                                } else if level > 0.22 {
                                    pulse(
                                        &p,
                                        b.right() - 32.,
                                        cy,
                                        COLORS[u.avatar],
                                        self.clock,
                                        level,
                                    );
                                } else if !self.online.mic_on(i) {
                                    icon(&p, b.right() - 32., cy, ic::MICROPHONE_SLASH, 16., DIM);
                                }
                            }
                            y += 37.;
                        }
                    }
                },
            );
        } else {
            scroll(
                ui,
                b.with_max_y(end),
                "navigation",
                251. + v.friends.len() as f32 * 47.,
                |ui, a| {
                    let p = ui.painter().clone();
                    let mut y = a.top() + 18.;
                    for (page, label, glyph) in [
                        (Page::Home, "Início", ic::HOUSE),
                        (Page::Friends, "Amigos", ic::USERS),
                        (Page::Invites, "Pedidos", ic::USER_PLUS),
                        (Page::Explore, "Servidores", ic::COMPASS),
                    ] {
                        if nav(
                            ui,
                            r(x + 12., y, w - 24., 42.),
                            ("menu", page),
                            glyph,
                            label,
                            self.m.page == page,
                        ) {
                            self.online.directory = false;
                            self.online_page(page);
                        }
                        if page == Page::Invites && !v.incoming.is_empty() {
                            tag(
                                &p,
                                center(b.right() - 37., y + 21., 28., 21.),
                                &v.incoming.len().to_string(),
                                IRIS,
                            );
                        }
                        y += 46.;
                    }
                    eyebrow(&p, x + 23., y + 25., "AMIGOS", DIM);
                    y += 48.;
                    for u in v.friends.iter().filter_map(|&id| person(&v, id)) {
                        let res = hit(ui, r(x + 12., y, w - 24., 43.), ("friend", u.id), &u.name);
                        light(&res);
                        self.art
                            .avatar(&p, x + 37., y + 21., 29., u.avatar, hover(&res));
                        fit(&p, x + 62., y + 21., w - 113., &u.name, bold(14.), SOFT);
                        p.circle_filled(
                            pos2(b.right() - 32., y + 21.),
                            4.,
                            super::friends::presence(u).1,
                        );
                        if res.clicked() {
                            self.show_friend(u.id);
                        }
                        y += 47.;
                    }
                },
            );
        }
    }

    pub(crate) fn invite_height(&self) -> f32 {
        self.online
            .view
            .as_ref()
            .map_or(140., |v| 86. + v.friends.len().max(1) as f32 * 63.)
    }
    pub(crate) fn invite_friends(&mut self, ui: &mut Ui, b: Rect) {
        let Some(v) = self.online.view.clone() else {
            return;
        };
        let Some(g) = v
            .chat
            .groups
            .iter()
            .find(|g| g.owner == v.me && Some(g.id) == self.online.current_server)
        else {
            return;
        };
        let p = ui.painter().clone();
        let x = b.left() + 2.;
        let y = b.top() + 15.;
        title(&p, x, y, b.width() - 4., &g.name, 21., FG);
        fit(
            &p,
            x,
            y + 28.,
            b.width() - 4.,
            "O convite libera acesso ao servidor. Cada amigo escolhe quando entrar.",
            normal(13.),
            SOFT,
        );
        if v.friends.is_empty() {
            if btn(
                ui,
                r(x, y + 65., 196., 42.),
                "friends",
                ic::USER_PLUS,
                "Adicionar amigo",
                Primary,
            ) {
                self.online.directory = true;
                self.online_page(Page::Friends);
            }
        }
        for (i, u) in v
            .friends
            .iter()
            .filter_map(|&id| person(&v, id))
            .enumerate()
        {
            let cy = y + 85. + i as f32 * 63.;
            self.art.avatar(&p, x + 23., cy, 38., u.avatar, 0.);
            fit(&p, x + 57., cy, b.width() - 202., &u.name, bold(15.), FG);
            if g.members.contains(&u.id) {
                icon(&p, b.right() - 105., cy, ic::CHECK, 18., MINT);
                text(&p, b.right() - 87., cy, "Com acesso", normal(13.), MINT);
            } else if btn(
                ui,
                center(b.right() - 62., cy, 119., 37.),
                ("invite", u.id),
                ic::USER_PLUS,
                "Convidar",
                Selected,
            ) {
                self.online.chat(Chat::AddMember(g.id, u.id));
            }
        }
    }

    pub(super) fn servers(&mut self, ui: &mut Ui, v: &View) {
        let w = ui.available_width();
        let p = ui.painter().clone();
        let Some(g) = v
            .chat
            .groups
            .iter()
            .find(|g| Some(g.id) == self.online.current_server)
        else {
            let (_, a) = ui.allocate_space(vec2(w, 202.));
            self.community_scene(&p, a);
            title(
                &p,
                a.left() + 28.,
                a.top() + 53.,
                w * 0.6,
                "Seus servidores",
                31.,
                FG,
            );
            text(
                &p,
                a.left() + 29.,
                a.top() + 92.,
                if v.chat.groups.is_empty() {
                    "Crie um servidor para sua turma."
                } else {
                    "Escolha um servidor para entrar."
                },
                normal(14.),
                SOFT,
            );
            if btn(
                ui,
                r(a.left() + 28., a.top() + 128., 175., 44.),
                "new",
                ic::PLUS,
                "Criar servidor",
                Primary,
            ) {
                self.act(Action::Open(Panel::NewGroup));
            }
            ui.add_space(10.);
            for (i, g) in v.chat.groups.iter().enumerate() {
                self.server_row(ui, v, g, i);
            }
            return;
        };
        let (_, banner) = ui.allocate_space(vec2(w, 165.));
        self.community_scene(&p, banner);
        let x = banner.left();
        title(&p, x + 25., banner.top() + 69., w * 0.63, &g.name, 34., FG);
        text(
            &p,
            x + 27.,
            banner.top() + 109.,
            format!(
                "{} online   ·   {} membros",
                population(v, g),
                g.members.len()
            ),
            normal(15.),
            SOFT,
        );
        let (_, head) = ui.allocate_space(vec2(w, 56.));
        title(&p, x, head.center().y, w - 180., "Canais de voz", 23., FG);
        if g.owner == v.me
            && btn(
                ui,
                center(head.right() - 73., head.center().y, 145., 39.),
                "create-voice",
                ic::PLUS,
                "Novo canal",
                Quiet,
            )
        {
            self.act(Action::Open(Panel::Channel(true)));
        }
        for &(id, ref name) in &g.channels {
            let (_, row) = ui.allocate_space(vec2(w, 73.));
            let cy = row.center().y;
            let room = Conversation::Channel(id);
            let here = self.online.room == Some(room);
            let count = v.chat.calls.iter().filter(|p| p.1 == room).count();
            let res = hit(ui, row, ("join", id), name);
            card(
                &p,
                row,
                15,
                mix(
                    if here { rgb(0x30244c) } else { SIDE },
                    rgb(0x382953),
                    hover(&res),
                ),
                if here { IRIS } else { LINE },
            );
            lamp(&p, x + 37., cy, 42., ic::SPEAKER_HIGH, IRIS);
            fit(&p, x + 72., cy - 11., w - 225., name, bold(16.), FG);
            text(
                &p,
                x + 72.,
                cy + 12.,
                if count == 0 {
                    "Canal livre".to_owned()
                } else {
                    format!("{count} de 8 na chamada")
                },
                normal(13.),
                if count == 0 { DIM } else { MINT },
            );
            let label = if here {
                "Voltar"
            } else if self.online.joining == Some(room) {
                "Conectando…"
            } else if self.online.in_call() {
                "Trocar canal"
            } else {
                "Entrar"
            };
            text(&p, row.right() - 130., cy, label, bold(14.), IRIS);
            icon(
                &p,
                row.right() - 28. + hover(&res) * 2.,
                cy,
                ic::ARROW_RIGHT,
                18.,
                IRIS,
            );
            if res.clicked() {
                self.enter_voice(id);
            }
        }
        let (_, head) = ui.allocate_space(vec2(w, 56.));
        title(&p, x, head.center().y, w - 165., "Membros", 23., FG);
        for u in g.members.iter().filter_map(|&id| person(v, id)) {
            let (_, a) = ui.allocate_space(vec2(w, 54.));
            let cy = a.center().y;
            self.art.avatar(&p, x + 26., cy, 39., u.avatar, 0.);
            fit(&p, x + 60., cy - 10., w - 252., &u.name, bold(15.), FG);
            let (label, col) = super::friends::presence(u);
            text(&p, x + 60., cy + 12., label, normal(13.), col);
            if u.id == g.owner {
                tag(
                    &p,
                    center(a.right() - 52., cy, 102., 25.),
                    "Proprietário",
                    IRIS,
                );
            } else if g.owner == v.me {
                if self.online.pending_remove == Some(u.id) {
                    if btn(
                        ui,
                        center(a.right() - 133., cy, 96., 36.),
                        ("yes", u.id),
                        "",
                        "Confirmar",
                        Danger,
                    ) {
                        self.online.chat(Chat::RemoveMember(g.id, u.id));
                        self.online.pending_remove = None;
                    }
                    if btn(
                        ui,
                        center(a.right() - 40., cy, 80., 36.),
                        ("no", u.id),
                        "",
                        "Cancelar",
                        Ghost,
                    ) {
                        self.online.pending_remove = None;
                    }
                } else if btn(
                    ui,
                    center(a.right() - 51., cy, 101., 36.),
                    ("remove", u.id),
                    "",
                    "Remover",
                    Ghost,
                ) {
                    self.online.pending_remove = Some(u.id);
                }
            }
        }
    }
    pub(super) fn server_row(&mut self, ui: &mut Ui, v: &View, g: &comms::Group, i: usize) {
        let (_, row) = ui.allocate_space(vec2(ui.available_width(), 71.));
        let res = hit(ui, row, ("server", g.id), &g.name);
        let p = ui.painter();
        let cy = row.center().y;
        light(&res);
        lamp(p, row.left() + 31., cy, 45., ic::PLANET, COLORS[i % 6]);
        fit(
            p,
            row.left() + 67.,
            cy - 12.,
            row.width() - 123.,
            &g.name,
            bold(16.),
            FG,
        );
        text(
            p,
            row.left() + 67.,
            cy + 12.,
            format!(
                "{} online   ·   {} membros",
                population(v, g),
                g.members.len()
            ),
            normal(13.),
            SOFT,
        );
        icon(
            p,
            row.right() - 22. + hover(&res) * 3.,
            cy,
            ic::ARROW_UP_RIGHT,
            19.,
            IRIS,
        );
        if res.clicked() {
            self.open_server(g.id);
        }
    }
}
