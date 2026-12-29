//! The normal app uses the same shell and artwork as the local presentation.
//! Keep hub IDs separate from the indexed characters and channels in the demo.
use super::*;
use crate::shell::group_button;

impl Online {
    pub(crate) fn identity(&self) -> (&str, usize) {
        self.view
            .as_deref()
            .and_then(|v| person(v, v.me))
            .map_or(("Visitante", 0), |u| (u.name.as_str(), u.avatar))
    }

    pub(crate) fn room_title(&self) -> Option<(&'static str, String)> {
        let v = self.view.as_deref()?;
        let (_, name) = channel(v, self.room?)?;
        Some((ic::SPEAKER_HIGH, name.to_owned()))
    }

    pub(crate) fn has_requests(&self) -> bool {
        self.view.as_ref().is_some_and(|v| !v.incoming.is_empty())
    }

    pub(super) fn connection_label(&self) -> (&'static str, Color32) {
        match self.client.as_ref().map(hub::Client::status) {
            Some(Status::Connecting) => ("Conectando…", IRIS),
            Some(Status::Retrying) => ("Reconectando…", IRIS),
            Some(Status::Online) => {
                if self
                    .view
                    .as_ref()
                    .and_then(|v| person(v, v.me))
                    .is_some_and(|u| u.presence == Presence::Away)
                {
                    ("Ausente", IRIS)
                } else {
                    ("Conectado", MINT)
                }
            }
            _ if self.view.is_some() => ("Online", MINT),
            _ => ("Modo local", DIM),
        }
    }
}

impl App {
    pub(super) fn online_page(&mut self, page: Page) {
        self.online.close_room();
        if page != Page::Friends {
            self.online.directory = false;
            self.online.search.clear();
            self.online.people_tab = 0;
        }
        self.act(Action::Go(page));
    }

    pub(crate) fn online_rail(&mut self, ui: &mut Ui, b: Rect, top: f32, step: f32, size: f32) {
        let x = b.center().x;
        let p = ui.painter().clone();
        let friends = center(x, top + step, size, size);
        card(
            &p,
            friends,
            14,
            if self.m.page == Page::Friends {
                rgb(0x433269)
            } else {
                SIDE
            },
            LINE,
        );
        if tool(ui, friends, "Amigos e pedidos", ic::USERS, IRIS) {
            self.online.directory = false;
            self.online_page(Page::Friends);
        }
        let bottom = b.bottom() - 111.;
        if let Some(v) = self.online.view.clone() {
            let base = top + step * 1.5 + 6.;
            let view = r(b.left(), base, b.width(), bottom - base);
            scroll(
                ui,
                view,
                "servers",
                v.chat.groups.len() as f32 * step,
                |ui, area| {
                    for (i, g) in v.chat.groups.iter().enumerate() {
                        let y = area.top() + step * (i as f32 + 0.5);
                        let selected = self.online.current_server == Some(g.id);
                        let new = g.channels.iter().any(|c| {
                            v.chat
                                .calls
                                .iter()
                                .any(|t| t.1 == Conversation::Channel(c.0))
                        });
                        let response = group_button(
                            ui,
                            b.left(),
                            x,
                            y,
                            size,
                            i,
                            g.id,
                            &g.name,
                            i % COLORS.len(),
                            selected && self.m.page != Page::Settings,
                            new,
                        );
                        if response.on_hover_text(&g.name).clicked() {
                            self.open_server(g.id);
                        }
                    }
                },
            );
        }
        line(&p, x - 18., bottom, 36.);
        for (n, label, glyph) in [
            (0, "Criar servidor", ic::PLUS),
            (1, "Servidores", ic::COMPASS),
        ] {
            let rect = center(x, bottom + 30. + n as f32 * 48., 40., 40.);
            card(&p, rect, 14, rgb(0x1c192b), LINE);
            if tool(ui, rect, label, glyph, IRIS) {
                if n == 0 {
                    self.act(Action::Open(Panel::NewGroup));
                } else {
                    self.online_page(Page::Explore);
                }
            }
        }
    }

    pub(crate) fn online_studio(&mut self, ui: &mut Ui, a: Rect, at: Pos2, radii: Vec2) {
        let Some(v) = self.online.view.clone() else {
            return;
        };
        let p = ui.painter().clone();
        let slim = a.width() < 732.;
        let current = self.online.room.and_then(|room| channel(&v, room));
        let first = v.chat.groups.first();
        let ids = if current.is_some() {
            self.online.roster.clone()
        } else {
            std::iter::once(v.me)
                .chain(v.friends.iter().copied())
                .collect()
        };
        for (n, u) in ids
            .iter()
            .filter_map(|&id| person(&v, id))
            .take(6)
            .enumerate()
        {
            if self.orbit_avatar(ui, at, radii, slim, n, u.id, &u.name, u.avatar, 0.) {
                if u.id == v.me {
                    self.act(Action::Go(Page::Settings));
                } else {
                    self.show_friend(u.id);
                }
            }
        }
        let x = a.left() + if slim { 22. } else { 38. };
        let y = a.center().y;
        card(&p, a, 23, CLEAR, rgb(0x51406c));
        let (over, name, detail, action, glyph) = if let Some((g, c)) = current {
            (
                g.name.as_str(),
                c,
                format!("{} na chamada", self.online.roster.len()),
                "Voltar à chamada",
                ic::SPEAKER_HIGH,
            )
        } else if let Some(g) = first {
            (
                "Servidor",
                g.name.as_str(),
                if g.channels.len() == 1 {
                    "1 canal de voz".into()
                } else {
                    format!("{} canais de voz", g.channels.len())
                },
                "Abrir servidor",
                ic::PLANET,
            )
        } else {
            (
                "Telei",
                "Sua órbita",
                "Reúna seus amigos por voz.".into(),
                "Encontrar amigos",
                ic::USER_PLUS,
            )
        };
        status(&p, pos2(x + 5., y - 81.), self.clock, MINT);
        fit(
            &p,
            x + 21.,
            y - 81.,
            a.width() * 0.4,
            over,
            bold(14.),
            rgb(0xd1c5f2),
        );
        title(
            &p,
            x - 2.,
            y - 34.,
            a.width() * 0.432,
            name,
            (a.width() * 0.057).min(53.),
            FG,
        );
        fit(&p, x, y + 9., a.width() * 0.435, &detail, normal(15.), SOFT);
        if btn(
            ui,
            r(x, y + 46., if slim { 193. } else { 210. }, 48.),
            "open",
            glyph,
            action,
            Primary,
        ) {
            if current.is_some() {
                self.return_to_call();
            } else if let Some(g) = first {
                self.open_server(g.id);
            } else {
                self.online.directory = true;
                self.online.search.clear();
                self.online_page(Page::Friends);
            }
        }
    }
    fn online_home(&mut self, ui: &mut Ui, v: &View) {
        let w = ui.available_width();
        let (_, hero) = ui.allocate_space(vec2(w, if w < 732. { 252. } else { 304. }));
        self.home(ui, hero);
        ui.add_space(16.);
        if w >= 730. {
            ui.columns(2, |col| {
                self.home_servers(&mut col[0], v);
                self.home_friends(&mut col[1], v);
            });
        } else {
            self.home_servers(ui, v);
            ui.add_space(14.);
            self.home_friends(ui, v);
        }
    }
    fn home_servers(&mut self, ui: &mut Ui, v: &View) {
        let w = ui.available_width();
        let (_, a) = ui.allocate_space(vec2(w, 43.));
        title(
            ui.painter(),
            a.left(),
            a.center().y,
            w - 109.,
            "Servidores",
            23.,
            FG,
        );
        if !v.chat.groups.is_empty()
            && btn(
                ui,
                center(a.right() - 56., a.center().y, 105., 36.),
                "servers",
                ic::COMPASS,
                "Ver todos",
                Ghost,
            )
        {
            self.online_page(Page::Explore);
        }
        if v.chat.groups.is_empty() {
            let (_, a) = ui.allocate_space(vec2(w, 170.));
            self.sky
                .scene(ui.painter(), a, 4, 18., Scene::Planet, [0.96, 1.4], 1.);
            gradient(ui.painter(), a, 18., rgb(0x171127), CLEAR, true);
            satellite(
                ui.painter(),
                pos2(a.right() - 80., a.center().y),
                132.,
                self.clock,
                IRIS,
            );
            text(
                ui.painter(),
                a.left() + 20.,
                a.center().y - 26.,
                "Seu primeiro servidor",
                bold(17.),
                FG,
            );
            if btn(
                ui,
                r(a.left() + 20., a.center().y + 7., 160., 42.),
                "new",
                ic::PLUS,
                "Criar servidor",
                Quiet,
            ) {
                self.act(Action::Open(Panel::NewGroup));
            }
        }
        for (i, g) in v.chat.groups.iter().take(4).enumerate() {
            self.server_row(ui, v, g, i);
        }
    }
    fn home_friends(&mut self, ui: &mut Ui, v: &View) {
        let w = ui.available_width();
        let (_, a) = ui.allocate_space(vec2(w, 43.));
        title(
            ui.painter(),
            a.left() + 12.,
            a.center().y,
            w - 125.,
            "Amigos",
            23.,
            FG,
        );
        if !v.friends.is_empty()
            && btn(
                ui,
                center(a.right() - 65., a.center().y, 126., 36.),
                "add",
                ic::USER_PLUS,
                "Adicionar",
                Ghost,
            )
        {
            self.online.directory = true;
            self.online.search.clear();
            self.online_page(Page::Friends);
        }
        if v.friends.is_empty() {
            let (_, b) = ui.allocate_space(vec2(w, 128.));
            self.sky.paint(
                ui.painter(),
                center(b.left() + 57., b.center().y, 105., 105.),
                2,
                0.,
                0.,
                [0.; 4],
                [0., 1., 0., 2.],
            );
            text(
                ui.painter(),
                b.left() + 114.,
                b.center().y - 15.,
                "Quem vai jogar hoje?",
                bold(16.),
                FG,
            );
            if btn(
                ui,
                r(b.left() + 111., b.center().y + 6., 155., 38.),
                "find",
                ic::MAGNIFYING_GLASS,
                "Buscar amigos",
                Quiet,
            ) {
                self.online.directory = true;
                self.online_page(Page::Friends);
            }
        }
        for u in v.friends.iter().filter_map(|&id| person(v, id)).take(4) {
            let (_, a) = ui.allocate_space(vec2(w, 71.));
            let res = hit(ui, a, ("friend-home", u.id), &u.name);
            light(&res);
            let p = ui.painter();
            let cy = a.center().y;
            self.art
                .avatar(p, a.left() + 38., cy, 42., u.avatar, hover(&res));
            fit(
                p,
                a.left() + 73.,
                cy - 11.,
                w - 113.,
                &u.name,
                bold(16.),
                FG,
            );
            let (label, c) = super::friends::presence(u);
            text(p, a.left() + 73., cy + 12., label, normal(13.), c);
            icon(p, a.right() - 25., cy, ic::CARET_RIGHT, 18., DIM);
            if res.clicked() {
                self.show_friend(u.id);
            }
        }
    }

    pub(crate) fn online_profile_banner(&mut self, ui: &mut Ui, a: Rect) {
        let (name, _) = self.online.identity();
        title(
            ui.painter(),
            a.left() + 141.,
            a.top() + 78.,
            a.width() - 326.,
            name,
            26.,
            FG,
        );
        let connected = self.online.signed_in();
        if btn(
            ui,
            center(a.right() - 95., a.center().y, 148., 42.),
            "account",
            if connected { ic::SIGN_OUT } else { ic::USERS },
            if connected {
                "Sair da conta"
            } else {
                "Conectar"
            },
            Quiet,
        ) {
            if connected {
                self.bridge.end_channel(&mut self.m);
                self.online.logout(&mut self.bridge);
                if !self.online.error.is_empty() {
                    self.m.notify(self.online.error.clone());
                }
                self.online_page(Page::Home);
            } else {
                self.online_page(Page::Friends);
            }
        }
    }

    fn online_settings(&mut self, ui: &mut Ui, view: Option<&View>) {
        let (_, banner) = ui.allocate_space(vec2(ui.available_width(), 194.));
        self.preferences_header(ui, banner);
        if self.cmd.is_some() {
            return;
        }
        let (_, prefs) = ui.allocate_space(vec2(ui.available_width(), 148.));
        let p = ui.painter().clone();
        let (x, w, y) = (prefs.left(), prefs.width(), prefs.top() + 37.);
        let label = "Movimento reduzido";
        let row = hit(ui, r(x, y - 37., w - 76., 74.), "motion", label);
        light(&row);
        lamp(&p, x + 27., y, 42., ic::WIND, IRIS);
        text(&p, x + 66., y - 11., label, bold(15.5), FG);
        fit(
            &p,
            x + 66.,
            y + 13.,
            w - 153.,
            "Pausar cenários, órbitas e transições",
            normal(13.5),
            SOFT,
        );
        if switch(ui, prefs.right() - 32., y, label, self.m.reduced) || row.clicked() {
            self.act(Action::Reduce);
        }
        line(&p, x, y + 37., w);
        let y = y + 74.;
        lamp(&p, x + 27., y, 42., ic::HEADPHONES, COLORS[5]);
        let label = "Volume da transmissão";
        text(&p, x + 66., y, label, bold(15.5), FG);
        range(
            ui,
            r(x + w * 0.52, y - 14., w * 0.48 - 66., 28.),
            "volume",
            label,
            &mut self.m.volume,
        );
        text(
            &p,
            prefs.right() - 52.,
            y,
            format!("{}%", self.m.volume),
            bold(14.),
            IRIS,
        );
        ui.label(soft("As configurações de vídeo e os ganhos do mixer são salvos neste PC. As fontes começam desligadas."));
        if let Some(v) = view {
            panel(ui, |ui| {
                self.online.profile(ui, &self.art, v);
                self.online.server(ui);
            });
        }
        ui.collapsing("Cópia manual de preferências e perfil", |ui| {
            panel(ui, |ui| self.online.cloud_settings(ui, &mut self.m));
        });
    }

    pub(crate) fn online_body(&mut self, ui: &mut Ui, b: Rect) {
        let width = (b.width() - if b.width() < 650. { 34. } else { 60. }).min(1090.);
        let body = r(b.center().x - width / 2., b.top(), width, b.height());
        let mut area = ui.new_child(UiBuilder::new().max_rect(body));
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
        let Some(v) = view.as_deref() else { return };
        let page = self.m.page;
        ScrollArea::vertical()
            .id_salt((
                "live-body",
                page,
                self.online.current_server,
                self.online.directory,
            ))
            .auto_shrink([false, false])
            .show(&mut area, |ui| {
                ui.set_min_width(ui.available_width());
                ui.add_space(if b.height() < 600. { 14. } else { 26. });
                if !self.online.error.is_empty() {
                    ui.horizontal_wrapped(|u| {
                        u.label(RichText::new(&self.online.error).color(ROSE));
                        if u.button("Fechar").clicked() {
                            self.online.error.clear();
                        }
                    });
                }
                match page {
                    Page::Settings => self.online_settings(ui, view.as_deref()),
                    Page::Friends | Page::Invites => self.online_friends(ui, v),
                    Page::Explore => self.servers(ui, v),
                    _ => self.online_home(ui, v),
                }
                ui.add_space(26.);
            });
    }
}

fn panel(ui: &mut Ui, draw: impl FnOnce(&mut Ui)) {
    Frame::new()
        .corner_radius(18)
        .fill(PANEL)
        .stroke(Stroke::new(1_f32, LINE))
        .inner_margin(20)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            draw(ui);
        });
}
