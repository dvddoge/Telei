use super::*;

const COLLAPSE: f32 = 1000.;
impl App {
    pub fn toggle_side(&mut self, w: f32) {
        if w < COLLAPSE {
            self.drawer ^= true
        } else {
            self.sidebar ^= true
        }
    }
    fn title(&self) -> (&'static str, String) {
        if self.m.real
            && self.m.page == Page::Call
            && let Some(title) = self.online.room_title()
        {
            return title;
        }
        match self.m.page {
            Page::Home => (ic::HOUSE, "Início".into()),
            Page::Friends => (ic::USERS, "Amigos".into()),
            Page::Invites if self.m.real => (ic::USER_PLUS, "Pedidos de amizade".into()),
            Page::Invites => (ic::ENVELOPE_SIMPLE, "Convites".into()),
            Page::Explore if self.m.real => (ic::COMPASS, "Servidores".into()),
            Page::Explore => (ic::COMPASS, "Comunidades".into()),
            Page::Call => (
                ic::SPEAKER_HIGH,
                self.m.room_name(self.m.voice.unwrap()).to_string(),
            ),
            Page::Settings => (ic::GEAR_SIX, "Configurações".into()),
            Page::Profile(i) => (
                ic::USER_CIRCLE,
                if i == 0 { "Meu perfil" } else { "Perfil" }.into(),
            ),
            Page::Watch => (
                ic::MONITOR_PLAY,
                if self.m.real {
                    "Transmissão".into()
                } else {
                    "Tela de Luna".into()
                },
            ),
            Page::Chat(Thread::Channel((g, c))) => (ic::HASH, self.m.groups[g].text[c].clone()),
            Page::Chat(Thread::Direct(i)) => (ic::CHAT_CIRCLE, self.m.name(i).to_owned()),
        }
    }
    pub fn shell(&mut self, ui: &mut Ui) {
        let b = ui.max_rect();
        let (w, h) = (b.width(), b.height());
        let p = ui.painter().clone();
        let top = if h < 690. { 58. } else { 70. };
        let narrow = w < COLLAPSE;
        if !narrow {
            self.drawer = false
        }
        let full = !narrow && self.sidebar;
        let rail = if w < 730. {
            0.
        } else if w < 1160. {
            66.
        } else {
            78.
        };
        let side = if full {
            if w < 1160. { 304. } else { 348. }
        } else {
            rail
        };
        let compact = h < 770.;
        gradient(
            &p,
            r(side, 0., w - side, h),
            0.,
            rgb(0x1c162e),
            rgb(0x0c0b13),
            false,
        );
        let mut main = ui.new_child(UiBuilder::new().id_salt("body").max_rect(b));
        if self.drawer || self.m.panel.is_some() {
            main.disable()
        }
        let ui = &mut main;
        if rail > 0. {
            self.rail(ui, r(0., top, rail, h - top), compact)
        }
        if full {
            self.channels(ui, r(rail, top, side - rail, h - top));
        }
        let hdr = if full { side } else { 80. };
        card(&p, r(0., 0., hdr, top), 0, rgb(0x151221), CLEAR);
        if full {
            let logo = hit(ui, r(12., 8., 164., top - 16.), "home-mark", "Início");
            mark(&p, 23., top / 2., 0.94 + hover(&logo) * 0.035);
            let mut job = text::LayoutJob::simple_singleline("telei".into(), head(35.), FG);
            job.sections[0].format.extra_letter_spacing = -1.6;
            let g = p.layout_job(job);
            p.galley(pos2(73., top * 0.5 - g.size().y * 0.5 - 2.), g, FG);
            if logo.on_hover_text("Início  ·  Ctrl+Home").clicked() {
                self.online.close_room();
                self.act(Action::Go(Page::Home));
            }
        }
        if tool(
            ui,
            center(hdr - if full { 35. } else { 40. }, top / 2., 40., 38.),
            "Navegação  ·  Ctrl+B",
            if full { ic::SIDEBAR_SIMPLE } else { ic::LIST },
            SOFT,
        ) {
            self.toggle_side(w)
        }
        self.header(ui, r(hdr, 0., w - hdr, top));
        line(&p, 0., top, w);
        if side > 0. {
            p.vline(side, top..=h, Stroke::new(1.0f32, LINE));
        }
        let mut bounds = r(side, top, w - side, h - top);
        if !self.m.real && !full && self.m.voice.is_some() && self.m.page != Page::Call {
            self.connection(ui, r(side, top + 1., w - side, 46.), true);
            bounds.min.y += 47.;
        }
        let dy = if self.m.reduced {
            0.
        } else {
            self.motion.page_offset(self.previous)
        };
        if self.m.page != Page::Call {
            bounds.min.y += dy;
        }
        let mut area = ui.new_child(
            UiBuilder::new()
                .id_salt(("route", self.m.page))
                .max_rect(bounds),
        );
        area.set_clip_rect(bounds);
        if self.m.real && self.m.page == Page::Call && self.online.in_call() {
            self.call(&mut area, bounds);
        } else if self.m.real {
            self.online_body(&mut area, bounds);
        } else if matches!(self.m.page, Page::Call | Page::Watch) && !self.m.connected() {
            self.connection_state(&mut area, bounds)
        } else {
            match self.m.page {
                Page::Call => self.call(&mut area, bounds),
                Page::Watch => self.watch(&mut area, bounds),
                Page::Chat(t) => self.chat(&mut area, bounds, t),
                _ => self.social(&mut area, bounds),
            }
        }
        if dy > 0.01 {
            p.rect_filled(bounds, 0, alpha(BG, dy * 0.046));
        }
        if self.drawer {
            // The drawer uses a modal layer. The current page and live GPU view stay mounted.
            let ctx = ui.ctx().clone();
            let resp = Modal::new(Id::new("nav-drawer"))
                .area(
                    Area::new(Id::new("navigation"))
                        .order(Order::Foreground)
                        .fixed_pos(Pos2::ZERO)
                        .movable(false)
                        .fade_in(false),
                )
                .frame(Frame::NONE)
                .backdrop_color(Color32::from_black_alpha(154))
                .show(&ctx, |u| {
                    let (_, b) = u.allocate_space(vec2(340., h));
                    let p = u.painter().clone();
                    p.rect_filled(b, 0, SIDE);
                    mark(&p, 21., top / 2., 0.9);
                    text(&p, 68., top / 2. - 2., "telei", head(32.), FG);
                    if close(u, 306., top / 2.) {
                        self.drawer = false
                    }
                    self.rail(u, r(0., top, 72., h - top), compact);
                    self.channels(u, r(72., top, 268., h - top));
                });
            if resp.backdrop_response.clicked() || self.cmd.is_some() {
                self.drawer = false;
            }
        }
    }
    fn header(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let x = b.left();
        let y = b.center().y;
        let w = b.width();
        let end = b.right();
        let (symbol, name) = self.title();
        let offset = if w > 760. { 35. } else { 18. };
        let call = self.m.page == Page::Call;
        let mut right = end - 18.;
        if tool(
            ui,
            center(right - 19., y, 38., 38.),
            "Tela cheia  ·  F11",
            if self.full {
                ic::CORNERS_IN
            } else {
                ic::CORNERS_OUT
            },
            SOFT,
        ) {
            self.fullscreen(ui.ctx())
        }
        right -= 46.;
        if call && self.m.real {
            if tool(
                ui,
                center(right - 19., y, 38., 38.),
                "Voltar à grade",
                ic::SQUARES_FOUR,
                IRIS,
            ) {
                self.act(Action::Grid);
            }
            right -= 46.;
            if w > 580. {
                if tool(
                    ui,
                    center(right - 19., y, 38., 38.),
                    "Abrir servidor",
                    ic::PLANET,
                    SOFT,
                ) {
                    self.open_active_server();
                }
                right -= 46.;
            }
        } else if call {
            if tool(
                ui,
                center(right - 19., y, 38., 38.),
                "Participantes",
                ic::USERS_THREE,
                IRIS,
            ) {
                self.act(Action::Open(Panel::People))
            }
            right -= 46.;
            if tool(
                ui,
                center(right - 19., y, 38., 38.),
                "Conversa do canal",
                ic::CHAT_CIRCLE_TEXT,
                SOFT,
            ) {
                self.act(Action::Go(Page::Chat(Thread::Channel((
                    self.m.group.unwrap(),
                    0,
                )))))
            }
            if self
                .m
                .unread
                .contains(&Thread::Channel((self.m.group.unwrap(), 0)))
            {
                p.circle_filled(pos2(right - 11., y - 9.), 3.7, IRIS);
            }
            right -= 52.;
        } else if self.m.page == Page::Watch {
            if tool(
                ui,
                center(right - 19., y, 38., 38.),
                "Conexão",
                ic::CELL_SIGNAL_FULL,
                IRIS,
            ) {
                self.act(Action::Open(Panel::Link))
            }
            right -= 46.;
        } else {
            if tool(
                ui,
                center(right - 19., y, 38., 38.),
                "Configurar",
                ic::GEAR_SIX,
                SOFT,
            ) {
                self.act(Action::Go(Page::Settings))
            }
            right -= 46.;
        }
        if (!self.m.real
            && matches!(
                self.m.page,
                Page::Call | Page::Home | Page::Chat(_) | Page::Friends
            ))
            || (self.m.real
                && self.online.can_invite(self.m.page)
                && (self.m.live.is_none() || w > 790.))
        {
            let label = if self.m.real {
                "Convidar ao servidor"
            } else {
                "Convidar"
            };
            let bw = if w < 620. {
                42.
            } else if self.m.real {
                201.
            } else {
                126.
            };
            if if bw < 50. {
                tool(
                    ui,
                    r(right - bw, y - 19., bw, 38.),
                    label,
                    ic::USER_PLUS,
                    IRIS,
                )
            } else {
                btn(
                    ui,
                    r(right - bw, y - 19., bw, 38.),
                    "invite",
                    ic::USER_PLUS,
                    label,
                    Quiet,
                )
            } {
                self.act(Action::Open(Panel::Invite))
            }
            right -= bw + 15.;
        }
        if call && !self.m.real && w > 835. {
            let sound = hit(
                ui,
                r(right - 150., y - 19., 150., 38.),
                "header-sound",
                "Som das vozes de demonstração",
            );
            light(&sound);
            let color = if self.m.mic { MINT } else { IRIS };
            pulse(&p, right - 132., y, color, self.clock, 0.65);
            text(
                &p,
                right - 113.,
                y,
                if self.m.mic {
                    "Microfone local"
                } else if self.m.paused {
                    "Em pausa"
                } else {
                    "Vozes demo"
                },
                bold(13.),
                color,
            );
            if sound
                .on_hover_text("Som da demonstração  ·  Ctrl+D")
                .clicked()
            {
                self.act(Action::Mute)
            }
            right -= 159.;
        } else if self.m.real && self.m.live.is_some() {
            let pending = self
                .m
                .access
                .iter()
                .filter(|a| **a == Access::Pending)
                .count();
            let title = if pending == 0 {
                "Ao vivo".into()
            } else {
                if pending == 1 {
                    "1 pedido".into()
                } else {
                    format!("{pending} pedidos")
                }
            };
            if btn(
                ui,
                r(right - 125., y - 19., 125., 38.),
                "pending",
                ic::USERS,
                &title,
                Selected,
            ) {
                if call {
                    self.act(Action::Open(Panel::Controls));
                } else {
                    self.return_to_call();
                }
            }
            right -= 134.;
        } else if self.m.real {
            if self.online.in_call() && !call {
                if btn(
                    ui,
                    r(right - 131., y - 19., 131., 38.),
                    "back-voice",
                    ic::SPEAKER_HIGH,
                    "Na chamada",
                    Selected,
                ) {
                    self.return_to_call();
                }
                right -= 142.;
            }
        } else {
            tag(
                &p,
                r(right - 55., y - 12., 55., 24.),
                if self.m.real { "P2P" } else { "DEMO" },
                IRIS,
            );
            right -= 65.;
        }
        let left = x + offset + 38.;
        solid(&p, x + offset + 11., y, symbol, 24., IRIS);
        let cap = (right - left - 6.).max(12.);
        let width = p
            .layout_no_wrap(name.clone(), bold(20.), FG)
            .size()
            .x
            .min(cap);
        fit(&p, left, y, cap, &name, bold(20.), FG);
        let info = left + width + 26.;
        if call && right - info > 143. {
            p.vline(info, y - 11.0..=y + 11., Stroke::new(1.0f32, LINE));
            icon(&p, info + 26., y, ic::USERS, 20., SOFT);
            text(&p, info + 47., y, self.m.members().len(), normal(14.), SOFT);
            let t = (self.m.time - self.m.started).max(0.) as usize;
            text(
                &p,
                info + 75.,
                y,
                format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60),
                normal(12.5),
                DIM,
            );
        }
    }
    fn rail(&mut self, ui: &mut Ui, b: Rect, small: bool) {
        let p = ui.painter().clone();
        let x = b.center().x;
        p.rect_filled(b, 0, BG);
        let step = if small { 52. } else { 63. };
        let size = if small { 41. } else { 46. };
        let home = if self.m.real {
            self.m.page == Page::Home
        } else {
            self.m.group.is_none()
        };
        let top = b.top() + if small { 31. } else { 44. };
        let res = hit(ui, center(x, top, size, size), "rail-home", "Início");
        let hot = hover(&res);
        let a = res.rect.expand(hot);
        card(
            &p,
            a,
            16,
            if home { rgb(0x433269) } else { rgb(0x211c32) },
            rgb(0x443755),
        );
        solid(&p, x, top, ic::HOUSE, 24., if home { FG } else { IRIS });
        if home {
            p.rect_filled(r(b.left(), top - 16., 4., 32.), 2, IRIS);
        }
        if self.m.inbox || !self.m.pending.is_empty() || self.online.has_requests() {
            p.circle_filled(a.right_bottom() - vec2(3., 3.), 5., ROSE);
        }
        if res.on_hover_text("Início e amigos").clicked() {
            self.online.close_room();
            self.act(Action::Go(Page::Home))
        }
        if self.m.real {
            self.online_rail(ui, b, top, step, size);
            return;
        }
        let count = self.m.groups.iter().filter(|v| v.member).count();
        let base = top + step * 0.5 + 6.;
        let bottom = if b.height() > 600. {
            b.bottom() - 147.
        } else {
            b.bottom() - 107.
        };
        let view = r(b.left(), base, b.width(), bottom - base);
        scroll(ui, view, "servers", count as f32 * step, |ui, area| {
            let mut y = area.top() + step / 2.;
            for (i, g) in self.m.groups.iter().enumerate() {
                if !g.member {
                    continue;
                }
                let sel = self.m.group == Some(i);
                let res = group_button(
                    ui,
                    b.left(),
                    x,
                    y,
                    size,
                    i,
                    i as u64,
                    &g.name,
                    g.world,
                    sel,
                    self.m.unread.contains(&Thread::Channel((i, 0))),
                );
                if res.on_hover_text(&g.name).clicked() {
                    self.cmd = Some(Action::Go(if self.m.voice.is_some_and(|k| k.0 == i) {
                        Page::Call
                    } else {
                        Page::Chat(Thread::Channel((i, 0)))
                    }));
                }
                y += step;
            }
        });
        line(&p, x - 18., bottom + 1., 36.);
        for (k, s, sym, a) in [
            (
                0,
                "Criar comunidade",
                ic::PLUS,
                Action::Open(Panel::NewGroup),
            ),
            (
                1,
                "Explorar comunidades",
                ic::COMPASS,
                Action::Go(Page::Explore),
            ),
        ] {
            let area = center(x, bottom + 29. + k as f32 * 48., 40., 40.);
            card(&p, area, 14, rgb(0x1c192b), LINE);
            if tool(ui, area, s, sym, IRIS) {
                self.act(a)
            }
        }
        if b.height() > 600.
            && tool(
                ui,
                center(x, b.bottom() - 26., 39., 39.),
                "Ajuda e atalhos",
                ic::QUESTION,
                DIM,
            )
        {
            self.act(Action::Open(Panel::Help))
        }
    }
    fn connection(&mut self, ui: &mut Ui, b: Rect, thin: bool) {
        let p = ui.painter().clone();
        let y = b.center().y;
        let room = self.m.voice.unwrap();
        let live = self.m.live.is_some();
        let access = self.m.controller().is_some();
        let color = if access || !self.m.connected() {
            ROSE
        } else {
            MINT
        };
        let name = if access {
            "Controle ativo · F8"
        } else if !self.m.connected() {
            "Ver conexão"
        } else if live {
            "Transmitindo"
        } else {
            if self.m.real {
                "Chamada demo"
            } else {
                "Voz conectada"
            }
        };
        let res = hit(
            ui,
            r(
                b.left() + 8.,
                b.top() + 4.,
                b.width() - 60.,
                b.height() - 8.,
            ),
            "voice-bar",
            "Voltar à chamada",
        );
        light(&res);
        let y1 = if thin { y } else { y - 11. };
        icon(&p, b.left() + 27., y1, ic::CELL_SIGNAL_FULL, 21., color);
        text(&p, b.left() + 47., y1, name, bold(14.), color);
        fit(
            &p,
            b.left() + if thin { 210. } else { 47. },
            if thin { y } else { y + 13. },
            b.width() - if thin { 274. } else { 69. },
            &format!(
                "{}  /  {}",
                self.m.room_name(room),
                self.m.groups[room.0].name
            ),
            normal(12.),
            SOFT,
        );
        if res.clicked() {
            self.act(Action::Go(Page::Call))
        }
        if tool(
            ui,
            center(b.right() - 32., y, 34., 34.),
            "Sair da chamada",
            ic::PHONE_DISCONNECT,
            SOFT,
        ) {
            self.leave_call()
        }
        line(&p, b.left() + 14., b.top(), b.width() - 28.);
    }
    pub fn leave_call(&mut self) {
        self.act(if self.m.live.is_some() {
            Action::Open(Panel::Leave)
        } else {
            Action::Disconnect
        });
    }
    fn channels(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let (x, y, w, h) = (b.left(), b.top(), b.width(), b.height());
        p.rect_filled(b, 0, SIDE);
        p.vline(x, y..=b.bottom(), Stroke::new(1.0f32, LINE));
        if self.m.real {
            self.online_channels(ui, b);
            return;
        }
        let short = h < 680.;
        let footer = if short { 63. } else { 78. };
        let voice = if self.m.voice.is_some() {
            if short { 62. } else { 78. }
        } else {
            0.
        };
        let start = b.bottom() - footer - voice;
        if voice > 0. {
            self.connection(ui, r(x, start, w, voice), false);
        }
        let user = r(x, b.bottom() - footer, w, footer);
        p.rect_filled(user, 0, rgb(0x13111e));
        line(&p, x, user.top(), w);
        let cy = user.center().y;
        let me = hit(
            ui,
            r(x + 7., cy - 25., w - 121., 50.),
            "profile",
            "Meu perfil",
        );
        light(&me);
        self.art.avatar(
            &p,
            x + 36.,
            cy,
            39.,
            self.m.people[0].avatar,
            self.levels[0][1],
        );
        p.circle(pos2(x + 50., cy + 14.), 6., MINT, Stroke::new(2.0f32, SIDE));
        fit(
            &p,
            x + 65.,
            cy - 10.,
            w - 182.,
            self.m.name(0),
            bold(15.),
            FG,
        );
        fit(
            &p,
            x + 65.,
            cy + 11.,
            w - 182.,
            &self.m.people[0].status,
            normal(12.),
            SOFT,
        );
        if me.clicked() {
            self.act(Action::Go(Page::Profile(0)))
        }
        for (i, name, glyph, a, col) in [
            (
                0,
                "Microfone  ·  Ctrl+M",
                if self.m.mic {
                    ic::MICROPHONE
                } else {
                    ic::MICROPHONE_SLASH
                },
                Action::Mic,
                if self.m.mic { MINT } else { ROSE },
            ),
            (
                1,
                "Fones  ·  Ctrl+D",
                if self.m.muted {
                    ic::SPEAKER_SLASH
                } else {
                    ic::HEADPHONES
                },
                Action::Mute,
                SOFT,
            ),
            (
                2,
                "Configurações  ·  Ctrl+,",
                ic::GEAR_SIX,
                Action::Go(Page::Settings),
                SOFT,
            ),
        ] {
            if tool(
                ui,
                center(b.right() - 26. - (2 - i) as f32 * 35., cy, 33., 36.),
                name,
                glyph,
                col,
            ) {
                self.act(a)
            }
        }
        if let Some(g) = self.m.group {
            let mast = if short { 74. } else { 98. };
            let hero = r(x + 1., y, w - 1., mast);
            self.sky
                .panorama(&p, hero, self.m.groups[g].world, 0., true);
            gradient(
                &p,
                hero,
                0.,
                rgb(0x141024),
                alpha(rgb(0x190e2e), 0.20),
                true,
            );
            let res = hit(ui, hero, "community", "Explorar comunidades");
            fit(
                &p,
                x + 21.,
                hero.center().y - 13.,
                w - 75.,
                &self.m.groups[g].name,
                head(25.),
                FG,
            );
            let len = p
                .layout_no_wrap(self.m.groups[g].name.clone(), head(25.), FG)
                .size()
                .x;
            icon(
                &p,
                x + 39. + len.min(w - 75.),
                hero.center().y - 13.,
                ic::CARET_DOWN,
                15.,
                FG,
            );
            p.circle_filled(pos2(x + 28., hero.center().y + 19.), 4., MINT);
            text(
                &p,
                x + 40.,
                hero.center().y + 19.,
                if g == 0 {
                    "12 online"
                } else if g < 6 {
                    "5 online"
                } else {
                    "1 online"
                },
                normal(13.),
                FG,
            );
            if res.on_hover_text("Comunidades").clicked() {
                self.act(Action::Go(Page::Explore))
            }
            self.channel_list(ui, r(x, y + mast, w, start - y - mast), g);
        } else {
            let ids: Vec<_> = self
                .m
                .people
                .iter()
                .enumerate()
                .filter(|(_, v)| v.friend)
                .map(|(i, _)| i)
                .collect();
            scroll(
                ui,
                r(x, y, w, start - y),
                "home-list",
                254. + ids.len() as f32 * 48.,
                |u, area| {
                    let mut y = area.top() + 18.;
                    for (i, (page, title, sym)) in [
                        (Page::Home, "Início", ic::HOUSE),
                        (Page::Friends, "Amigos", ic::USERS),
                        (Page::Invites, "Convites", ic::ENVELOPE_SIMPLE),
                        (Page::Explore, "Comunidades", ic::COMPASS),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if nav(
                            u,
                            r(x + 12., y, w - 24., 42.),
                            ("menu", i),
                            sym,
                            title,
                            self.m.page == page,
                        ) {
                            self.act(Action::Go(page))
                        }
                        let n = self.m.pending.len() + self.m.inbox as usize;
                        if i == 2 && n > 0 {
                            tag(
                                u.painter(),
                                r(x + w - 54., y + 9., 30., 24.),
                                &n.to_string(),
                                IRIS,
                            );
                        }
                        y += 47.;
                    }
                    text(
                        u.painter(),
                        x + 23.,
                        y + 22.,
                        "MENSAGENS DIRETAS",
                        bold(11.5),
                        DIM,
                    );
                    y += 41.;
                    for &i in &ids {
                        let t = Thread::Direct(i);
                        let row = r(x + 12., y, w - 24., 44.);
                        let name = self.m.name(i);
                        let res = hit(u, row, ("dm", i), name);
                        light(&res);
                        let p = u.painter();
                        if self.m.page == Page::Chat(t) {
                            card(p, row, 11, rgb(0x342650), rgb(0x514070));
                        }
                        self.art
                            .avatar(p, x + 37., y + 22., 28., self.m.people[i].avatar, 0.);
                        fit(p, x + 64., y + 22., w - 103., name, bold(14.), SOFT);
                        if self.m.unread.contains(&t) {
                            p.circle_filled(pos2(x + w - 30., y + 22.), 4., IRIS);
                        }
                        if res.clicked() {
                            self.act(Action::Go(Page::Chat(t)))
                        }
                        y += 48.;
                    }
                },
            );
        }
    }
    fn channel_list(&mut self, ui: &mut Ui, b: Rect, g: usize) {
        let x = b.left() + 12.;
        let w = b.width() - 24.;
        let users = if self.m.voice.is_some_and(|k| k.0 == g) {
            self.m.members()
        } else {
            vec![]
        };
        let counts = [self.m.groups[g].text.len(), self.m.groups[g].voice.len()];
        let rows =
            (if self.fold[0] { 0 } else { counts[0] }) + (if self.fold[1] { 0 } else { counts[1] });
        let people = if self.fold[1] { 0 } else { users.len() };
        let unit =
            ((b.height() - 100.) / (rows as f32 + people as f32 * 0.88).max(1.)).clamp(33., 42.);
        let total = 98. + rows as f32 * unit + people as f32 * unit * 0.88;
        scroll(ui, b, ("channels", g), total, |u, area| {
            let p = u.painter().clone();
            let mut y = area.top() + 5.;
            for (k, title) in ["CANAIS DE TEXTO", "CANAIS DE VOZ"].into_iter().enumerate() {
                let head = hit(u, r(x, y, w - 42., 42.), ("fold", k), title);
                let col = mix(DIM, FG, hover(&head));
                icon(
                    &p,
                    x + 15.,
                    y + 22.,
                    if self.fold[k] {
                        ic::CARET_RIGHT
                    } else {
                        ic::CARET_DOWN
                    },
                    13.,
                    col,
                );
                text(&p, x + 32., y + 22., title, bold(11.5), col);
                if head.clicked() {
                    self.fold[k] ^= true;
                }
                if tool(
                    u,
                    center(x + w - 20., y + 22., 34., 32.),
                    if k == 0 {
                        "Criar canal de texto"
                    } else {
                        "Criar canal de voz"
                    },
                    ic::PLUS,
                    DIM,
                ) {
                    self.act(Action::Open(Panel::Channel(k == 1)))
                }
                y += 44.;
                if self.fold[k] {
                    continue;
                }
                for j in 0..counts[k] {
                    let key = (g, j);
                    let row = r(x, y, w, unit - 1.);
                    if k == 0 {
                        let t = Thread::Channel(key);
                        let page = Page::Chat(t);
                        if nav(
                            u,
                            row,
                            ("text", j),
                            ic::HASH,
                            &self.m.groups[g].text[j],
                            self.m.page == page,
                        ) {
                            self.act(Action::Go(page))
                        }
                        if self.m.unread.contains(&t) {
                            tag(
                                &p,
                                center(x + w - 24., row.center().y, 26., 21.),
                                if g == 0 { "3" } else { "1" },
                                IRIS,
                            );
                        }
                    } else {
                        let active = self.m.voice == Some(key);
                        if nav(
                            u,
                            row,
                            ("voice", j),
                            ic::SPEAKER_HIGH,
                            &self.m.groups[g].voice[j],
                            active,
                        ) {
                            self.act(Action::Voice(key))
                        }
                        if active {
                            if tool(
                                u,
                                center(x + w - 52., row.center().y, 28., 28.),
                                "Convidar para a chamada",
                                ic::USER_PLUS,
                                SOFT,
                            ) {
                                self.act(Action::Open(Panel::Invite))
                            }
                            if tool(
                                u,
                                center(x + w - 21., row.center().y, 28., 28.),
                                "Opções de voz",
                                ic::GEAR_SIX,
                                SOFT,
                            ) {
                                self.act(Action::Open(Panel::Options))
                            }
                        }
                        y += unit;
                        if active {
                            for &i in &users {
                                let s = unit * 0.88;
                                let cy = y + s / 2.;
                                let res = hit(
                                    u,
                                    r(x + 24., y, w - 25., s),
                                    ("member", i),
                                    self.m.name(i),
                                );
                                light(&res);
                                let v = self.levels[i];
                                let avatar = self.m.people[i].avatar;
                                self.art.avatar(&p, x + 47., cy, 23., avatar, v[1]);
                                fit(
                                    &p,
                                    x + 69.,
                                    cy,
                                    w - 118.,
                                    self.m.name(i),
                                    if i == 0 { bold(14.) } else { normal(14.) },
                                    if i == 0 { FG } else { SOFT },
                                );
                                if i == 0 {
                                    let len = p
                                        .layout_no_wrap(self.m.name(0).into(), bold(14.), FG)
                                        .size()
                                        .x;
                                    if len < w - 133. {
                                        solid(
                                            &p,
                                            x + 83. + len,
                                            cy,
                                            ic::CROWN_SIMPLE,
                                            14.,
                                            rgb(0xffca85),
                                        );
                                    }
                                }
                                if v[1] > 0.25 {
                                    pulse(&p, x + w - 22., cy, COLORS[avatar], self.clock, v[0])
                                } else if i == 0 && !self.m.mic {
                                    icon(&p, x + w - 22., cy, ic::MICROPHONE_SLASH, 15., ROSE);
                                }
                                if res.clicked() {
                                    self.act(Action::Go(Page::Profile(i)))
                                }
                                y += s;
                            }
                        }
                        continue;
                    }
                    y += unit;
                }
            }
        });
    }
}
pub(crate) fn nav(
    ui: &mut Ui,
    b: Rect,
    id: impl std::hash::Hash,
    sym: &str,
    label: &str,
    selected: bool,
) -> bool {
    let res = hit(ui, b, id, label);
    let t = hover(&res);
    let p = ui.painter();
    let v =
        ui.ctx()
            .animate_bool_with_time(res.id.with("sel"), selected, ui.style().animation_time);
    card(
        p,
        b,
        12,
        mix(alpha(FG, t * 0.055), rgb(0x3a295e), v),
        alpha(rgb(0x694e99), v),
    );
    icon(p, b.left() + 22., b.center().y, sym, 20., mix(DIM, IRIS, v));
    fit(
        p,
        b.left() + 47. + t * 2.,
        b.center().y,
        b.width()
            - if selected && sym == ic::SPEAKER_HIGH {
                122.
            } else {
                90.
            },
        label,
        if selected { bold(15.) } else { normal(15.) },
        mix(SOFT, FG, t.max(v)),
    );
    res.clicked()
}
fn emblem(p: &Painter, x: f32, y: f32, k: f32, i: usize, glyph: &str, col: Color32, t: f32) {
    let at = |a: f32, b: f32| pos2(x + a * k, y + b * k);
    let path = |points: &[(f32, f32)], color: Color32| {
        p.add(Shape::convex_polygon(
            points.iter().map(|&(a, b)| at(a, b)).collect(),
            color,
            Stroke::NONE,
        ));
    };
    match i {
        1 => {
            solid(p, x, y + 1., glyph, 29. * k, col);
            p.circle_filled(at(10., -8.), 4. * k, rgb(0x955dff));
            p.circle_filled(at(12., -10.), 2. * k, FG);
        }
        2 => {
            p.circle_filled(at(8., -2. - t * 2.), 8. * k, rgb(0xffdda3));
            path(
                &[
                    (-21., 7.),
                    (-8., -7.),
                    (9., 14.),
                    (0., 21.),
                    (-12., 19.),
                    (-18., 15.),
                ],
                rgb(0x562d58),
            );
            path(
                &[
                    (-19., 12.),
                    (-10., 15.),
                    (-3., 11.),
                    (15., 1.),
                    (22., 5.),
                    (19., 14.),
                    (12., 20.),
                    (6., 23.),
                    (-6., 23.),
                    (-13., 20.),
                ],
                rgb(0x281733),
            );
        }
        3 => {
            path(&[(-16., 10.), (-2., -14.), (4., -14.), (-10., 10.)], col);
            path(&[(-7., 10.), (5., -10.), (8., -5.), (-1., 10.)], col);
            path(&[(5., -10.), (16., 10.), (9., 10.), (2., -4.)], col);
        }
        4 => {
            for a in 0..6 {
                let angle = a as f32 * std::f32::consts::PI / 3. + t * 0.29;
                p.circle_filled(
                    at(9. * angle.sin(), 9. * angle.cos()),
                    6. * k,
                    mix(rgb(0xff98ce), rgb(0xc45794), a as f32 / 7.),
                );
            }
            p.circle_filled(at(0., 0.), 5.6 * k, rgb(0xffca8a));
        }
        _ => solid(p, x, y, glyph, 30. * k, col),
    }
}

pub(crate) fn group_button(
    ui: &mut Ui,
    left: f32,
    x: f32,
    y: f32,
    size: f32,
    i: usize,
    id: u64,
    name: &str,
    world: usize,
    sel: bool,
    unread: bool,
) -> Response {
    let res = hit(ui, center(x, y, size, size), ("group", id), name);
    let t = hover(&res);
    let a = res.rect.expand(t * 1.4);
    let rad = if sel { 15 } else { 19 };
    let (fill, col, glyph) = match i {
        0 => (rgb(0x7343eb), FG, ic::PLANET),
        1 => (rgb(0x261d44), IRIS, ic::GHOST),
        2 => (rgb(0x4d2c50), rgb(0xffd49a), ic::MOUNTAINS),
        3 => (rgb(0x143133), MINT, ic::TRIANGLE),
        4 => (rgb(0x40243f), rgb(0xff9ccc), ic::FLOWER),
        5 => (rgb(0x202440), rgb(0x90acff), ic::GAME_CONTROLLER),
        _ => (rgb(0x302449), COLORS[world], ic::SPARKLE),
    };
    if i == 0 {
        gradient(
            ui.painter(),
            a,
            rad as f32,
            rgb(0x9968ff),
            rgb(0x5925d1),
            false,
        )
    }
    if i == 2 {
        gradient(
            ui.painter(),
            a,
            rad as f32,
            rgb(0x4c3875),
            rgb(0xff986b),
            false,
        )
    }
    let q = ui.painter();
    card(
        q,
        a,
        rad,
        if i == 0 || i == 2 {
            CLEAR
        } else {
            mix(fill, col, t * 0.12)
        },
        alpha(col, 0.2 + t * 0.35),
    );
    emblem(q, x, y, size / 46., i, glyph, col, t);
    if i == 0 {
        solid(q, x - 11., y - 11., ic::SPARKLE, 8., FG);
    }
    if sel {
        q.rect_filled(r(left, y - 17., 4., 34.), 2, IRIS);
    }
    if unread && !sel {
        q.circle_filled(pos2(left + 1., y), 4., FG);
    }
    res
}
