use super::*;
impl App {
    pub fn social(&mut self, ui: &mut Ui, b: Rect) {
        let w = (b.width() - if b.width() < 650. { 34. } else { 60. }).min(1090.);
        let x = b.center().x - w * 0.5;
        let count = self.m.people.iter().filter(|v| v.friend).count();
        let h = match self.m.page {
            Page::Home => {
                if w < 732. {
                    829.
                } else {
                    685.
                }
            }
            Page::Friends => (if w < 760. { 289. } else { 188. }) + count as f32 * 76.,
            Page::Invites => {
                (if self.m.inbox { 474. } else { 254. })
                    + (self.m.pending.len() + self.m.sent.len() + self.m.invited.len()) as f32 * 73.
            }
            Page::Explore => {
                (if w > 795. { 365. } else { 322. })
                    + self
                        .m
                        .groups
                        .len()
                        .saturating_sub(1)
                        .div_ceil(if w > 795. { 3 } else { 2 }) as f32
                        * 201.
            }
            Page::Settings => 752.,
            Page::Profile(_) => 616.,
            _ => 0.,
        };
        scroll(
            ui,
            b,
            ("content", self.m.page),
            h.max(b.height()),
            |ui, area| {
                let y = area.top() + if b.height() < 600. { 16. } else { 27. };
                let a = r(x, y, w, h);
                match self.m.page {
                    Page::Home => self.home(ui, a),
                    Page::Profile(i) => self.profile(ui, a, i),
                    Page::Friends => self.friends(ui, a),
                    Page::Invites => self.invites(ui, a),
                    Page::Explore => self.explore(ui, a),
                    Page::Settings => self.settings(ui, a),
                    _ => {}
                }
            },
        );
    }
    pub(crate) fn orbit_avatar(
        &self,
        ui: &mut Ui,
        orbit_center: Pos2,
        radial: Vec2,
        slim: bool,
        n: usize,
        id: u64,
        name: &str,
        world: usize,
        level: f32,
    ) -> bool {
        let theta = [3.69, 5.14, 0.17, 1.51, 2.89, 5.82][n];
        let a = orbit_pos(
            orbit_center,
            radial,
            -0.247,
            theta + 0.024 * (0.44 * self.clock + n as f32).sin(),
        );
        let size = if slim { 31. } else { 41. };
        let res = hit(
            ui,
            center(a.x, a.y, size + 9., size + 9.),
            ("star", id),
            name,
        );
        let t = hover(&res);
        let p = ui.painter();
        gleam(p, a, size, COLORS[world], 0.24 + 0.45 * t);
        p.circle(
            a,
            size * 0.5 + 3. + t * 2.,
            BG,
            Stroke::new(1.35f32, alpha(COLORS[world], 0.77)),
        );
        self.art.avatar(p, a.x, a.y, size + t * 4., world, level);
        res.on_hover_text(name).clicked()
    }

    pub(crate) fn home(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let (x, y, w) = (b.left(), b.top(), b.width());
        let slim = w < 732.;
        let h = if slim { 252. } else { 304. };
        let a = r(x, y, w, h);
        let time = self.clock;
        let room = self.m.voice.unwrap_or((0, 0));
        let featured = room == (0, 0);
        let crew = if self.m.real {
            Vec::new()
        } else if self.m.voice.is_some() {
            self.m.members()
        } else {
            vec![1, 2, 3, 4, 5]
        };
        let world = self.m.groups[room.0].world;
        let orbit_center = pos2(x + w * 0.724, y + h * 0.49);
        let k = (w / 902.).min(1.06);
        self.sky.scene(
            &p,
            a,
            world,
            23.,
            if featured {
                Scene::BlackHole
            } else {
                Scene::Planet
            },
            [0.724, 0.49],
            if featured { 0.237 * k.sqrt() } else { 0.315 },
        );
        gradient(&p, a, 23., rgb(0x140d2b), CLEAR, true);
        let lit = IRIS;
        let radial = vec2(213. * k, (106. * k).min(106.));
        orbit(&p, orbit_center, radial, -0.247, time * 0.085 + 0.22, lit);
        orbit(
            &p,
            orbit_center,
            radial * 1.11,
            -0.247,
            2.71 - time * 0.05,
            alpha(lit, 0.48),
        );
        if self.m.real {
            self.online_studio(ui, a, orbit_center, radial);
            return;
        }
        for (n, &i) in crew.iter().enumerate() {
            if self.orbit_avatar(
                ui,
                orbit_center,
                radial,
                slim,
                n,
                i as u64,
                self.m.name(i),
                self.m.people[i].avatar,
                self.levels[i][1],
            ) {
                self.act(Action::Go(Page::Profile(i)))
            }
        }
        card(&p, a, 23, CLEAR, rgb(0x51406c));
        let off = if slim { 22. } else { 38. };
        let xx = x + off;
        let cy = y + h / 2.;
        status(&p, pos2(xx + 5., cy - 85.), time, MINT);
        fit(
            &p,
            xx + 22.,
            cy - 85.,
            w * 0.37,
            &format!("{}   /   Voz", self.m.groups[room.0].name),
            bold(14.),
            rgb(0xd1c5f2),
        );
        title(
            &p,
            xx - 2.,
            cy - 35.,
            w * 0.445,
            self.m.room_name(room),
            if slim { 36. } else { 53. },
            FG,
        );
        let descr = if self.m.live.is_some() {
            "Você está transmitindo".to_owned()
        } else if crew.len() == 1 {
            "Só você na sala".into()
        } else {
            format!("{} pessoas na sala", crew.len())
        };
        text(&p, xx, cy + 8., descr, normal(15.), SOFT);
        let label = if self.m.voice.is_some() {
            "Voltar à chamada"
        } else {
            "Entrar na chamada"
        };
        if btn(
            ui,
            r(xx, cy + 48., if slim { 198. } else { 210. }, 49.),
            "room",
            ic::SPEAKER_HIGH,
            label,
            Primary,
        ) {
            self.act(Action::Voice(room))
        }
        if !slim {
            let inv = r(xx + 222., cy + 48., 50., 49.);
            card(&p, inv, 15, alpha(PANEL, 0.75), alpha(IRIS, 0.44));
            if tool(ui, inv, "Convidar para a sala", ic::USER_PLUS, FG) {
                self.act(Action::Open(Panel::Invite))
            }
        }
        let top = a.bottom() + 42.;
        let sw = if slim { w } else { w * 0.527 };
        title(&p, x, top, sw, "Transmitindo agora", 23., FG);
        let stream = r(x, top + 30., sw, if slim { 185. } else { 227. });
        self.stream(&p, stream, 2);
        let footer = r(x, stream.bottom() - 54., sw, 54.);
        gradient(&p, footer, 13., alpha(BG, 0.80), rgb(0x131121), false);
        self.art.avatar(&p, x + 29., footer.center().y, 31., 1, 0.);
        text(&p, x + 52., footer.center().y - 9., "Luna", bold(14.), FG);
        text(
            &p,
            x + 52.,
            footer.center().y + 10.,
            "Horizonte",
            normal(12.),
            SOFT,
        );
        let res = hit(ui, stream, "luna", "Assistir à tela de Luna");
        card(&p, stream, 14, CLEAR, mix(rgb(0x514056), ROSE, hover(&res)));
        let pl = center(stream.right() - 72., footer.center().y, 114., 35.);
        card(
            &p,
            pl,
            10,
            mix(rgb(0x413349), rgb(0x614259), hover(&res)),
            rgb(0x766178),
        );
        solid(&p, pl.left() + 21., pl.center().y, ic::PLAY, 14., FG);
        text(
            &p,
            pl.left() + 38.,
            pl.center().y,
            "Assistir",
            bold(14.),
            FG,
        );
        let live = r(x + 13., stream.top() + 12., 82., 24.);
        card(&p, live, 8, alpha(BG, 0.83), alpha(ROSE, 0.32));
        p.circle_filled(live.left_center() + vec2(13., 0.), 3., ROSE);
        text(
            &p,
            x + 36.,
            live.center().y,
            if self.m.real { "DEMO" } else { "AO VIVO" },
            bold(11.),
            FG,
        );
        if res.clicked() {
            self.act(Action::Watch)
        }
        let left = if slim { x } else { x + sw + 31. };
        let top = if slim { stream.bottom() + 36. } else { top };
        let rw = b.right() - left;
        title(&p, left, top, rw, "Conversas", 23., FG);
        if btn(
            ui,
            r(b.right() - 148., top - 17., 148., 35.),
            "code",
            ic::LINK,
            "Usar convite",
            Ghost,
        ) {
            self.act(Action::Open(Panel::Join))
        }
        for i in 1..=3 {
            let cy = top + 61. + (i - 1) as f32 * 76.;
            let rect = r(left, cy - 32., rw, 66.);
            let t = Thread::Direct(i);
            let res = hit(ui, rect, ("recent", i), self.m.name(i));
            light(&res);
            self.art.avatar(
                &p,
                left + 29.,
                cy,
                43.,
                self.m.people[i].avatar,
                hover(&res),
            );
            let msg = self.m.messages[&t].last().unwrap();
            text(&p, left + 65., cy - 11., self.m.name(i), bold(15.), FG);
            fit(
                &p,
                left + 65.,
                cy + 12.,
                rw - 93.,
                &msg.body,
                normal(13.5),
                SOFT,
            );
            p.text(
                pos2(b.right() - 7., cy - 10.),
                Align2::RIGHT_CENTER,
                &msg.when,
                normal(12.),
                DIM,
            );
            if self.m.unread.contains(&t) {
                p.circle_filled(pos2(b.right() - 11., cy + 12.), 4., IRIS);
            }
            if i < 3 {
                line(&p, left + 65., cy + 38., rw - 70.)
            }
            if res.clicked() {
                self.act(Action::Go(Page::Chat(t)))
            }
        }
    }
    fn profile(&mut self, ui: &mut Ui, b: Rect, i: usize) {
        let p = ui.painter().clone();
        let (x, y, w) = (b.left(), b.top(), b.width());
        let slim = w < 642.;
        let a = self.m.people[i].avatar;
        let color = COLORS[a];
        let hero = r(x, y, w, if slim { 272. } else { 312. });
        let cy = hero.center().y;
        let xx = x + if slim { 22. } else { 41. };
        self.sky
            .scene(&p, hero, a, 23., Scene::Planet, [0.92, 1.14], 0.88);
        gradient(&p, hero, 23., rgb(0x131022), CLEAR, true);
        let at = pos2(x + w * 0.733, cy);
        let sz = (w * 0.425).min(297.);
        orbit(
            &p,
            at,
            vec2(sz * 0.56, sz * 0.416),
            -0.43,
            self.clock * 0.21,
            color,
        );
        orbit(
            &p,
            at,
            vec2(sz * 0.51, sz * 0.44),
            0.17,
            self.clock * 0.16 + 2.23,
            alpha(color, 0.57),
        );
        gleam(&p, at, sz * 0.59, color, 0.42);
        self.floating(&p, at, sz, i);
        card(&p, hero, 23, CLEAR, alpha(color, 0.34));
        status(&p, pos2(xx + 5., cy - 85.), self.clock, MINT);
        eyebrow(
            &p,
            xx + 22.,
            cy - 85.,
            if i == 0 { "MEU PERFIL" } else { "AMIGOS" },
            color,
        );
        let n = self.m.name(i);
        title(
            &p,
            xx - 1.,
            cy - 33.,
            w * 0.47,
            n,
            if n.chars().count() > 13 {
                26.
            } else if slim {
                38.
            } else {
                51.
            },
            FG,
        );
        fit(
            &p,
            xx,
            cy + 12.,
            w * 0.415,
            &self.m.people[i].status,
            normal(16.),
            SOFT,
        );
        if btn(
            ui,
            r(xx, cy + 50., 169., 46.),
            "edit",
            if i == 0 {
                ic::PENCIL_SIMPLE
            } else {
                ic::CHAT_CIRCLE
            },
            if i == 0 { "Editar perfil" } else { "Mensagem" },
            Primary,
        ) {
            self.act(if i == 0 {
                Action::Open(Panel::Edit)
            } else {
                Action::Go(Page::Chat(Thread::Direct(i)))
            })
        }
        let y = hero.bottom() + 40.;
        title(
            &p,
            x,
            y,
            w - 129.,
            if i == 0 { "Sua atividade" } else { "Atividade" },
            23.,
            FG,
        );
        if btn(
            ui,
            r(b.right() - 117., y - 19., 117., 38.),
            "back",
            ic::ARROW_LEFT,
            "Voltar",
            Ghost,
        ) {
            self.act(Action::Go(self.back))
        }
        let room = self.m.voice.unwrap_or((0, 0));
        let current = self.m.members().contains(&i);
        let watch = i == 1 || i == 2;
        let tile = r(x, y + 29., w, 96.);
        glass(&p, tile, 17, color, 0.);
        let media = r(
            x + 12.,
            tile.top() + 12.,
            if slim { 90. } else { 145. },
            72.,
        );
        if watch {
            self.stream(&p, media, 2)
        } else {
            self.sky
                .panorama(&p, media, self.m.groups[room.0].world, 12., true);
        }
        let l = media.right() + 21.;
        fit(
            &p,
            l,
            tile.center().y - 13.,
            w - 302.,
            if watch {
                "Horizonte"
            } else if current {
                self.m.room_name(room)
            } else {
                "Órbita"
            },
            bold(17.),
            FG,
        );
        fit(
            &p,
            l,
            tile.center().y + 13.,
            w - 289.,
            if i == 1 {
                "Transmitindo agora"
            } else if i == 2 {
                "Jogando agora"
            } else if current {
                "Na chamada"
            } else {
                "Comunidade"
            },
            normal(14.),
            SOFT,
        );
        if btn(
            ui,
            r(b.right() - 137., tile.center().y - 21., 121., 42.),
            "open",
            if i == 1 { ic::PLAY } else { ic::ARROW_UP_RIGHT },
            if i == 1 { "Assistir" } else { "Abrir" },
            Quiet,
        ) {
            self.act(if i == 1 {
                Action::Watch
            } else if current {
                Action::Go(Page::Call)
            } else {
                Action::JoinGroup(0)
            })
        }
        let y = tile.bottom() + 44.;
        let ids: Vec<_> = self
            .m
            .people
            .iter()
            .enumerate()
            .filter(|(j, v)| v.friend && *j != i)
            .take(5)
            .map(|v| v.0)
            .collect();
        let res = hit(ui, r(x, y - 25., w, 55.), "friends", "Ver amigos");
        light(&res);
        self.faces(&p, pos2(x + 26., y), &ids, 38.);
        text(
            &p,
            x + 43. + ids.len() as f32 * 30.4,
            y,
            if i == 0 {
                "Seus amigos"
            } else {
                "Amigos em comum"
            },
            bold(15.),
            SOFT,
        );
        icon(&p, b.right() - 22., y, ic::CARET_RIGHT, 19., IRIS);
        if res.clicked() {
            self.act(Action::Go(Page::Friends))
        }
    }
    fn friends(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let x = b.left();
        let y = b.top();
        let w = b.width();
        let slim = w < 760.;
        let old_spot = self.spotlight;
        let mut ids: Vec<_> = self
            .m
            .people
            .iter()
            .enumerate()
            .filter(|(_, v)| v.friend)
            .map(|v| v.0)
            .collect();
        let total = ids.len();
        let online = ids.iter().filter(|&&i| i != 5).count();
        let heading = r(x, y, w, if slim { 112. } else { 94. });
        title(&p, x, y + 25., w - 199., "Amigos", 30., FG);
        if btn(
            ui,
            r(b.right() - 186., y + 3., 186., 43.),
            "add",
            ic::USER_PLUS,
            "Adicionar amigo",
            Primary,
        ) {
            self.act(Action::Open(Panel::Add))
        }
        friend_tabs(ui, x, y + 61., total, online, &mut self.friend_tab);
        if self.friend_tab == 1 {
            ids.retain(|&i| i != 5)
        }
        let split = (w * 0.367).clamp(277., 356.);
        let list_w = if slim { w } else { w - split - 25. };
        let field = if slim {
            r(b.right() - w * 0.49, y + 60., w * 0.49, 40.)
        } else {
            r(x, y + 122., list_w, 44.)
        };
        let response = input(
            ui,
            field,
            "search",
            &mut self.m.query,
            "Buscar por nome",
            64,
        );
        if !response.has_focus() && self.m.query.is_empty() {
            icon(
                &p,
                field.right() - 25.,
                field.center().y,
                ic::MAGNIFYING_GLASS,
                18.,
                DIM,
            );
        }
        let term = self.m.query.trim().to_lowercase();
        ids.retain(|&i| self.m.name(i).to_lowercase().contains(&term));
        let list_y = y + if slim { 244. } else { 181. };
        if ids.is_empty() {
            let scene = r(x, heading.bottom() + if slim { 22. } else { 94. }, w, 250.);
            self.sky
                .scene(&p, scene, 4, 18., Scene::Dust, [0.75, 0.5], 0.3);
            satellite(&p, scene.center() - vec2(0., 47.), 141., self.clock, IRIS);
            mid(
                &p,
                scene.center().x,
                scene.center().y + 40.,
                "Nenhum amigo encontrado",
                head(21.),
                FG,
            );
            if btn(
                ui,
                center(scene.center().x, scene.center().y + 93., 156., 38.),
                "clear",
                ic::X,
                "Limpar busca",
                Quiet,
            ) {
                self.m.query.clear()
            }
            return;
        }
        if !ids.contains(&self.spotlight) {
            self.spotlight = ids[0]
        }
        for (k, &i) in ids.iter().enumerate() {
            let person = &self.m.people[i];
            let a = person.avatar;
            let row = r(x, list_y + k as f32 * 76., list_w, 68.);
            let cy = row.center().y;
            let res = hit(
                ui,
                row.with_max_x(row.right() - 94.),
                ("friend", i),
                &person.name,
            );
            if res.hovered() || res.has_focus() {
                self.spotlight = i;
            }
            let t = ui.ctx().animate_bool_with_time(
                res.id.with("preview"),
                self.spotlight == i,
                ui.style().animation_time,
            );
            gradient(
                &p,
                row,
                13.,
                alpha(COLORS[a], 0.119 * t),
                alpha(COLORS[a], 0.015 * t),
                true,
            );
            self.art.avatar(&p, x + 31., cy, 43., a, 0.);
            p.circle(
                pos2(x + 47., cy + 15.),
                6.2,
                if i == 5 { rgb(0xffbf70) } else { MINT },
                Stroke::new(2.0f32, SIDE),
            );
            fit(
                &p,
                x + 69.,
                cy - 11.,
                list_w - 180.,
                &person.name,
                bold(16.),
                FG,
            );
            fit(
                &p,
                x + 69.,
                cy + 13.,
                list_w - 171.,
                &person.status,
                normal(13.),
                if i == 1 { ROSE } else { SOFT },
            );
            if res.clicked() {
                self.cmd = Some(Action::Go(Page::Profile(i)))
            }
            for j in 0..2 {
                let sent = self.m.invited.contains(&i);
                let label = if j == 0 {
                    "Mensagem"
                } else if sent {
                    "Cancelar convite"
                } else {
                    "Convidar para a sala"
                };
                let a = center(row.right() - 68. + 43. * j as f32, cy, 36., 36.);
                let res = hit(ui, a, ("friend-tool", i, j), label);
                card(&p, a, 12, mix(rgb(0x242032), LINE, hover(&res)), LINE);
                icon(
                    &p,
                    a.center().x,
                    cy,
                    if j == 0 {
                        ic::CHAT_CIRCLE_TEXT
                    } else if sent {
                        ic::CHECK
                    } else {
                        ic::USER_PLUS
                    },
                    19.,
                    if j == 1 && sent { MINT } else { SOFT },
                );
                if res.on_hover_text(label).clicked() {
                    self.cmd = Some(if j == 0 {
                        Action::Go(Page::Chat(Thread::Direct(i)))
                    } else if sent {
                        Action::CancelInvite(i)
                    } else {
                        Action::Invite(i)
                    })
                }
            }
            if k + 1 < ids.len() {
                line(&p, x + 66., row.bottom() + 4., list_w - 66.);
            }
        }
        if old_spot != self.spotlight {
            self.motion.friend_in(self.previous)
        }
        let drop = if self.m.reduced {
            0.
        } else {
            self.motion.friend_offset(self.previous)
        };
        let i = self.spotlight;
        let a = self.m.people[i].avatar;
        let color = COLORS[a];
        let showcase = if slim {
            r(x, y + 121., w, 111.)
        } else {
            r(b.right() - split, y + 72., split, 448.)
        };
        let center_at = if slim {
            pos2(showcase.right() - 80., showcase.center().y)
        } else {
            showcase.center_top() + vec2(0., 116.)
        };
        self.sky.scene(
            &p,
            showcase,
            a,
            20.,
            Scene::Planet,
            if slim { [0.89, 1.39] } else { [0.9, 1.08] },
            if slim { 1. } else { 0.59 },
        );
        let g = if slim { rgb(0x181122) } else { CLEAR };
        gradient(
            &p,
            showcase,
            20.,
            g,
            if slim { CLEAR } else { rgb(0x161221) },
            slim,
        );
        let sz = if slim { 105. } else { 192. };
        orbit(
            &p,
            center_at,
            vec2(sz * 0.617, sz * 0.435),
            -0.47,
            self.clock * 0.28,
            color,
        );
        self.floating(&p, center_at + vec2(0., drop * 0.86), sz - drop * 0.82, i);
        if !slim {
            route(
                &p,
                r(
                    showcase.left() + 24.,
                    showcase.top() + 82.,
                    split - 48.,
                    249.,
                ),
                self.clock,
                alpha(color, 0.51),
            );
        }
        card(&p, showcase, 20, CLEAR, alpha(color, 0.38));
        let xx = showcase.left() + 21.;
        let yy = showcase.top() + if slim { 38. } else { 250. };
        title(
            &p,
            xx,
            yy + drop * 0.49,
            split - 37.,
            self.m.name(i),
            if slim { 21. } else { 29. },
            FG,
        );
        fit(
            &p,
            xx,
            yy + 29. + drop * 0.68,
            split - 40.,
            &self.m.people[i].status,
            normal(14.),
            SOFT,
        );
        if !slim {
            let row = r(xx, yy + 63., split - 42., 49.);
            if btn(
                ui,
                row,
                "presence",
                if i == 1 {
                    ic::PLAY
                } else {
                    ic::CHAT_CIRCLE_TEXT
                },
                if i == 1 {
                    "Assistir a Luna"
                } else {
                    "Conversar"
                },
                Primary,
            ) {
                self.act(if i == 1 {
                    Action::Watch
                } else {
                    Action::Go(Page::Chat(Thread::Direct(i)))
                })
            }
            if btn(
                ui,
                row.translate(vec2(0., 57.)),
                "friend-card",
                "",
                "Ver perfil",
                Ghost,
            ) {
                self.act(Action::Go(Page::Profile(i)))
            }
        } else if hit(ui, showcase, "see", "Abrir perfil").clicked() {
            self.act(Action::Go(Page::Profile(i)))
        }
    }
    fn invites(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let x = b.left();
        let mut y = b.top();
        let w = b.width();
        title(&p, x, y + 22., w - 194., "Recebidos", 28., FG);
        if btn(
            ui,
            r(b.right() - 180., y, 180., 42.),
            "join",
            ic::LINK,
            "Usar convite",
            Quiet,
        ) {
            self.act(Action::Open(Panel::Join))
        }
        y += 70.;
        if self.m.inbox {
            let a = r(x, y, w, 192.);
            let seam = b.right() - if w < 620. { 143. } else { 188. };
            self.sky.panorama(&p, a, 1, 19., false);
            gradient(&p, a, 19., rgb(0x221329), alpha(rgb(0x3d102a), 0.06), true);
            let t = self.clock;
            let color = COLORS[1];
            let at = pos2(seam - (w * 0.155).min(166.), a.center().y);
            let size = if w < 620. { 112. } else { 167. };
            orbit(
                &p,
                at,
                vec2(size * 0.63, size * 0.362),
                -0.53,
                0.77 + t * 0.25,
                color,
            );
            self.floating(&p, at, size, 1);
            let cut = p.with_clip_rect(a.intersect(p.clip_rect()));
            card(
                &cut,
                r(seam, a.top(), b.right() - seam, a.height()),
                18,
                alpha(rgb(0x1e0f24), 0.64),
                CLEAR,
            );
            card(&p, a, 19, CLEAR, alpha(color, 0.47));
            for j in 0..18 {
                let py = y + 10. + 10. * j as f32;
                wire(
                    &p,
                    pos2(seam, py),
                    pos2(seam, py + 4.5),
                    alpha(FG, 0.49),
                    1.25,
                );
            }
            for py in [y, a.bottom()] {
                cut.circle(
                    pos2(seam, py),
                    10.,
                    rgb(0x19142a),
                    Stroke::new(1.0f32, alpha(color, 0.43)),
                );
            }
            let px = x + 23.;
            let cx = (seam + b.right()) / 2.;
            eyebrow(&p, px, y + 37., "CONVITE DE LUNA", color);
            title(
                &p,
                px,
                y + 84.,
                w * 0.45,
                "Horizonte",
                if w < 605. { 29. } else { 37. },
                FG,
            );
            text(&p, px, y + 123., "Luna convidou você", normal(14.), FG);
            text(&p, px, y + 145., "para assistir.", normal(14.), FG);
            status(&p, pos2(cx - 30., y + 45.), self.clock, ROSE);
            eyebrow(&p, cx - 15., y + 45., "AO VIVO", FG);
            if btn(
                ui,
                center(cx, y + 95., 121., 43.),
                "watch",
                ic::PLAY,
                "Assistir",
                Primary,
            ) {
                self.act(Action::Watch)
            }
            if btn(
                ui,
                center(cx, y + 144., 106., 34.),
                "decline-watch",
                "",
                "Recusar",
                Ghost,
            ) {
                self.m.inbox = false;
            }
            y += 229.;
        } else {
            y += 9.;
        }
        title(&p, x, y, w, "Pedidos de amizade", 21., FG);
        y += 23.;
        if self.m.pending.is_empty() {
            text(&p, x, y + 20., "Nenhum pedido pendente.", normal(15.), SOFT);
            y += 55.;
        }
        for &i in &self.m.pending {
            self.art
                .avatar(&p, x + 30., y + 35., 44., self.m.people[i].avatar, 0.);
            fit(
                &p,
                x + 66.,
                y + 24.,
                w - 292.,
                self.m.name(i),
                bold(16.),
                FG,
            );
            text(
                &p,
                x + 66.,
                y + 47.,
                "Em comum  ·  Órbita",
                normal(13.),
                SOFT,
            );
            if btn(
                ui,
                r(b.right() - 219., y + 15., 94., 39.),
                ("decline", i),
                "",
                "Recusar",
                Ghost,
            ) {
                self.cmd = Some(Action::Decline(i))
            }
            if btn(
                ui,
                r(b.right() - 112., y + 15., 112., 39.),
                ("accept", i),
                ic::CHECK,
                "Aceitar",
                Selected,
            ) {
                self.cmd = Some(Action::Accept(i))
            }
            line(&p, x, y + 70., w);
            y += 73.;
        }
        y += 39.;
        title(&p, x, y, w, "Enviados", 21., FG);
        y += 23.;
        if self.m.sent.is_empty() && self.m.invited.is_empty() {
            text(
                &p,
                x,
                y + 20.,
                "Você ainda não enviou convites.",
                normal(14.),
                SOFT,
            );
        }
        for &i in self.m.sent.iter().chain(self.m.invited.iter()) {
            self.art
                .avatar(&p, x + 28., y + 28., 34., self.m.people[i].avatar, 0.);
            fit(
                &p,
                x + 62.,
                y + 28.,
                w - 203.,
                &format!(
                    "{}   ·   {}",
                    self.m.name(i),
                    if self.m.sent.contains(&i) {
                        "Amizade"
                    } else {
                        "Chamada"
                    }
                ),
                normal(15.),
                FG,
            );
            if btn(
                ui,
                r(b.right() - 127., y + 9., 127., 38.),
                ("cancel", i),
                ic::X,
                "Cancelar",
                Quiet,
            ) {
                self.cmd = Some(Action::CancelInvite(i))
            }
            y += 65.;
        }
    }
    pub(crate) fn community_scene(&mut self, p: &Painter, main: Rect) {
        let w = main.width();
        let x = main.left();
        let slim = w <= 795.;
        self.sky
            .scene(p, main, 0, 19., Scene::Planet, [0.8, 1.14], 0.95);
        gradient(p, main, 19., rgb(0x180f31), CLEAR, true);
        let at = pos2(main.left() + w * 0.758, main.center().y + 7.);
        route(
            p,
            r(
                x + w * 0.417,
                main.top() + 8.,
                w * 0.53,
                main.height() - 30.,
            ),
            self.clock,
            IRIS,
        );
        satellite(p, at, if slim { 169. } else { 235. }, self.clock, IRIS);
        card(p, main, 19, CLEAR, alpha(IRIS, 0.38));
    }

    fn explore(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let w = b.width();
        let cols = if w > 795. { 3 } else { 2 };
        let x = b.left();
        let y = b.top();
        let slim = cols == 2;
        title(&p, x, y + 21., w - 194., "Comunidades", 28., FG);
        if btn(
            ui,
            r(b.right() - 187., y, 187., 42.),
            "new",
            ic::PLUS,
            "Criar comunidade",
            Quiet,
        ) {
            self.act(Action::Open(Panel::NewGroup))
        }
        let main = r(x, y + 70., w, if slim { 176. } else { 215. });
        self.community_scene(&p, main);
        let y = main.center().y;
        solid(&p, x + 45., y - 47., ic::PLANET, 37., IRIS);
        title(&p, x + 75., y - 47., w / 2., "Órbita", 31., FG);
        let online = self.faces(&p, pos2(x + 42., y + 1.), &[1, 2, 3, 4], 27.);
        text(&p, online + 16., y + 1., "12 online", normal(14.), SOFT);
        let here = self.m.voice.is_some_and(|v| v.0 == 0);
        if btn(
            ui,
            r(x + 26., y + 32., 178., 40.),
            "main",
            if here {
                ic::SPEAKER_HIGH
            } else {
                ic::ARROW_UP_RIGHT
            },
            if here {
                "Voltar à chamada"
            } else {
                "Abrir comunidade"
            },
            Primary,
        ) {
            self.act(if here {
                Action::Go(Page::Call)
            } else {
                Action::JoinGroup(0)
            })
        }
        title(&p, x, main.bottom() + 34., w, "Outras comunidades", 20., FG);
        let cw = (w - 16. * (cols - 1) as f32) / cols as f32;
        for (i, g) in self.m.groups.iter().enumerate().skip(1) {
            let k = i - 1;
            let a = r(
                x + (k % cols) as f32 * (cw + 16.),
                main.bottom() + 64. + (k / cols) as f32 * 201.,
                cw,
                185.,
            );
            let res = hit(ui, a, ("explore", i), &g.name);
            let t = hover(&res);
            let c = COLORS[g.world];
            let banner = a.with_max_y(a.bottom() - 46.);
            if i >= 6 {
                self.sky
                    .scene(&p, banner, g.world, 16., Scene::Planet, [0.89, 1.22], 1.02)
            } else {
                self.sky.panorama(&p, banner, g.world, 16., i % 2 == 1)
            }
            gradient(&p, a, 16., CLEAR, rgb(0x141220), false);
            let badge = r(a.left() + 16., a.top() + 16. - t * 2., 47., 47.);
            card(&p, badge, 15, alpha(BG, 0.57), alpha(c, 0.45));
            let glyph = [
                ic::PLANET,
                ic::GHOST,
                ic::MOUNTAINS,
                ic::TRIANGLE,
                ic::FLOWER,
                ic::GAME_CONTROLLER,
                ic::SPARKLE,
                ic::BOOK_OPEN,
            ][i.min(7)];
            solid(&p, badge.center().x, badge.center().y, glyph, 28., c);
            fit(
                &p,
                a.left() + 18.,
                a.bottom() - 63.,
                cw - 35.,
                &g.name,
                head(21.),
                FG,
            );
            if g.member {
                text(
                    &p,
                    a.left() + 18.,
                    a.bottom() - 27.,
                    format!("{} canais", g.text.len() + g.voice.len()),
                    normal(13.),
                    SOFT,
                );
            } else {
                text(
                    &p,
                    a.left() + 18.,
                    a.bottom() - 27.,
                    "Participar",
                    bold(14.),
                    MINT,
                );
            }
            icon(
                &p,
                a.right() - 28. + t * 3.,
                a.bottom() - 27.,
                if g.member {
                    ic::ARROW_UP_RIGHT
                } else {
                    ic::PLUS
                },
                20.,
                c,
            );
            card(&p, a, 16, CLEAR, alpha(c, 0.32 + t * 0.56));
            if res.clicked() {
                self.cmd = Some(Action::JoinGroup(i))
            }
        }
    }
    pub(crate) fn preferences_header(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let w = b.width();
        let x = b.left();
        let mut y = b.top();

        title(&p, x, y + 23., w - 148., "Preferências", 28., FG);
        if btn(
            ui,
            r(b.right() - 130., y + 3., 130., 41.),
            "back",
            ic::ARROW_LEFT,
            "Voltar",
            Quiet,
        ) {
            self.act(Action::Go(self.back))
        }
        y += 66.;
        let a = r(x, y, w, 128.);
        let i = if self.m.real {
            self.online.identity().1
        } else {
            self.m.people[0].avatar
        };
        let c = COLORS[i];
        self.sky
            .scene(&p, a, i, 18., Scene::Planet, [0.71, 1.6], 1.23);
        gradient(&p, a, 18., rgb(0x201835), CLEAR, true);
        if w > 590. {
            route(&p, r(x + w * 0.38, y + 15., w * 0.34, 96.), self.clock, c)
        }
        card(&p, a, 18, CLEAR, alpha(c, 0.43));
        let at = pos2(x + 69., y + 63.);
        orbit(&p, at, vec2(58., 37.), -0.43, self.clock * 0.22, c);
        self.sky.paint(
            &p,
            center(at.x, at.y, 117., 117.),
            i,
            0.,
            0.,
            self.levels[0],
            [0., 1., 0., 2.],
        );
        eyebrow(&p, x + 142., y + 45., "MEU PERFIL", c);
        if self.m.real {
            self.online_profile_banner(ui, a);
            return;
        }
        title(&p, x + 141., y + 78., w - 326., self.m.name(0), 26., FG);
        if btn(
            ui,
            center(b.right() - 95., y + 64., 148., 42.),
            "edit",
            ic::PENCIL_SIMPLE,
            "Editar perfil",
            Quiet,
        ) {
            self.act(Action::Open(Panel::Edit))
        }
    }

    fn settings(&mut self, ui: &mut Ui, b: Rect) {
        self.preferences_header(ui, b);
        let p = ui.painter().clone();
        let w = b.width();
        let x = b.left();
        let mut y = b.top() + 215.;
        for (k, (title, detail, sym, action)) in [
            (
                "Movimento reduzido",
                "Pausar cenários, órbitas e transições",
                ic::WIND,
                Action::Reduce,
            ),
            (
                "Som da demonstração",
                "Ouvir as seis vozes gravadas",
                ic::HEADPHONES,
                Action::Mute,
            ),
            (
                "Voz e áudio",
                "Microfone local e faixas da transmissão",
                ic::MICROPHONE,
                Action::Open(Panel::Devices),
            ),
            (
                "Controle remoto",
                "Acesso por pessoa e revogação com F8",
                ic::SHIELD_CHECK,
                Action::Open(Panel::Controls),
            ),
            (
                "Conexão",
                "Testar interrupção e recuperação da sala",
                ic::CELL_SIGNAL_FULL,
                Action::Open(Panel::Link),
            ),
            (
                "Ajuda e atalhos",
                "Conheça os comandos de teclado",
                ic::KEYBOARD,
                Action::Open(Panel::Help),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let k = k + 1;
            let c = [IRIS, COLORS[5], COLORS[2], MINT, COLORS[4], COLORS[3]][k - 1];
            let row = r(x, y, w, 74.);
            let cy = row.center().y;
            let res = hit(ui, row.with_max_x(row.right() - 76.), ("pref", k), title);
            light(&res);
            lamp(&p, x + 27., cy, 42., sym, c);
            text(&p, x + 66., cy - 11., title, bold(15.5), FG);
            fit(&p, x + 66., cy + 13., w - 153., detail, normal(13.5), SOFT);
            let pressed = if k == 1 || k == 2 {
                switch(
                    ui,
                    b.right() - 32.,
                    cy,
                    title,
                    if k == 1 {
                        self.m.reduced
                    } else {
                        !self.m.muted
                    },
                )
            } else {
                tool(
                    ui,
                    center(b.right() - 32., cy, 36., 36.),
                    title,
                    ic::CARET_RIGHT,
                    DIM,
                )
            };
            if pressed || res.clicked() {
                self.act(action)
            }
            line(&p, x, y + 75., w);
            y += 78.;
        }
        text(
            &p,
            x,
            y + 25.,
            if self.m.real {
                "Telei  ·  Transmissão real  ·  Social em demonstração"
            } else {
                "Telei  ·  Constelação  ·  Demonstração local"
            },
            normal(13.),
            DIM,
        );
    }
    pub fn chat(&mut self, ui: &mut Ui, b: Rect, t: Thread) {
        let p = ui.painter().clone();
        let w = (b.width() - 48.).min(910.);
        let x = b.center().x - w / 2.;
        let top = b.top() + 13.;
        let foot = b.bottom() - 88.;
        let view = r(x, top, w, foot - top - 10.);
        let mut area = ui.new_child(
            UiBuilder::new()
                .id_salt(("history", t))
                .max_rect(view)
                .layout(Layout::top_down(Align::Min)),
        );
        area.set_clip_rect(view);
        ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(&mut area, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                let (_, banner) = ui.allocate_space(vec2(w, 112.));
                let p = ui.painter().clone();
                let (name, world) = match t {
                    Thread::Channel((g, c)) => (
                        format!("# {}", self.m.groups[g].text[c]),
                        self.m.groups[g].world,
                    ),
                    Thread::Direct(i) => (self.m.name(i).to_owned(), self.m.people[i].avatar),
                };
                let accent = COLORS[world];
                let cy = banner.center().y;
                self.sky
                    .scene(&p, banner, world, 17., Scene::Planet, [0.935, 1.67], 1.25);
                gradient(&p, banner, 17., rgb(0x19112b), CLEAR, true);
                let at = pos2(banner.right() - w.min(680.) * 0.192, cy);
                route(
                    &p,
                    r(x + w * 0.446, banner.top() + 10., w * 0.514, 99.),
                    self.clock,
                    accent,
                );
                if let Thread::Direct(i) = t {
                    self.floating(&p, at, 117., i);
                    let res = hit(
                        ui,
                        center(at.x, at.y, 112., 108.),
                        "open-profile",
                        "Abrir perfil",
                    );
                    if res.clicked() {
                        self.act(Action::Go(Page::Profile(i)))
                    }
                    orbit(&p, at, vec2(67., 41.), -0.43, self.clock * 0.35, accent);
                } else {
                    satellite(&p, at, 141., self.clock, accent);
                }
                card(&p, banner, 17, CLEAR, alpha(accent, 0.38));
                eyebrow(
                    &p,
                    x + 24.,
                    cy - 20.,
                    if matches!(t, Thread::Direct(_)) {
                        "MENSAGEM DIRETA"
                    } else {
                        "CANAL DE TEXTO"
                    },
                    accent,
                );
                title(&p, x + 23., cy + 16., w * 0.57, &name, 28., FG);
                ui.add_space(13.);
                if let Some(list) = self.m.messages.get(&t) {
                    for (j, m) in list.iter().enumerate() {
                        let g = p.layout(m.body.clone(), normal(15.), SOFT, w - 127.);
                        let (_, row) = ui.allocate_space(vec2(w, 52. + g.size().y));
                        let y = row.top();
                        let i = m.author;
                        let person = &self.m.people[i];
                        let res = hit(ui, r(x + 2., y + 8., 49., 49.), ("author", j), &person.name);
                        self.art
                            .avatar(&p, x + 26., y + 33., 41., person.avatar, hover(&res));
                        if res.clicked() {
                            self.cmd = Some(Action::Go(Page::Profile(i)))
                        }
                        let width = p
                            .layout_no_wrap(person.name.clone(), bold(15.), FG)
                            .size()
                            .x
                            .min(w - 210.);
                        fit(
                            &p,
                            x + 61.,
                            y + 21.,
                            width + 1.,
                            &person.name,
                            bold(15.),
                            COLORS[person.avatar],
                        );
                        text(&p, x + 73. + width, y + 21., &m.when, normal(12.), DIM);
                        let mut text_ui = ui.new_child(UiBuilder::new().max_rect(r(
                            x + 61.,
                            y + 36.,
                            w - 127.,
                            g.size().y,
                        )));
                        text_ui.add(Label::new(g).selectable(true));
                        let react = hit(
                            ui,
                            center(row.right() - 27., y + 31., 34., 34.),
                            ("like", j),
                            "Reagir com coração",
                        );
                        light(&react);

                        let heat = ui.ctx().animate_bool_with_time(
                            react.id.with("heart"),
                            m.heart,
                            ui.style().animation_time,
                        );
                        if m.heart {
                            gleam(&p, pos2(row.right() - 27., y + 31.), 18., ROSE, heat * 0.26);
                            solid(
                                &p,
                                row.right() - 27.,
                                y + 31.,
                                ic::HEART,
                                19. + (heat * std::f32::consts::PI).sin() * 4.,
                                ROSE,
                            )
                        } else {
                            icon(
                                &p,
                                row.right() - 27.,
                                y + 31.,
                                ic::HEART,
                                18.,
                                alpha(DIM, 0.58 + hover(&react) * 0.4),
                            )
                        }
                        if react.clicked() {
                            self.cmd = Some(Action::React(t, j))
                        }
                        if let Some(source) = m.stream {
                            let (game, _, world) = SOURCES[source];
                            let (_, space) = ui.allocate_space(vec2(w, 94.));
                            let ticket = r(x + 61., space.top(), (w - 77.).min(446.), 82.);
                            self.sky.panorama(&p, ticket, world, 13., true);
                            gradient(&p, ticket, 13., rgb(0x230e1c), alpha(BG, 0.36), true);
                            card(&p, ticket, 13, CLEAR, alpha(COLORS[world], 0.49));
                            let cx = ticket.left() + 20.;
                            let cy = ticket.center().y;
                            status(&p, pos2(cx + 4., cy - 14.), self.clock, ROSE);
                            eyebrow(
                                &p,
                                cx + 20.,
                                cy - 14.,
                                &format!("{} AO VIVO", person.name.to_uppercase()),
                                FG,
                            );
                            title(&p, cx, cy + 12., 186., game, 22., FG);
                            if btn(
                                ui,
                                center(ticket.right() - 80., cy, 127., 39.),
                                "watch",
                                ic::PLAY,
                                "Assistir",
                                Quiet,
                            ) {
                                self.cmd = Some(Action::Watch)
                            }
                        }
                    }
                } else {
                    let at = pos2(view.center().x, banner.bottom() + 78.);
                    gleam(&p, at, 94., IRIS, 0.21);
                    orbit(&p, at, vec2(57., 23.), -0.45, self.clock * 0.21, IRIS);
                    lamp(&p, at.x, at.y, 48., ic::CHAT_CIRCLE, IRIS);
                    mid(&p, at.x, at.y + 63., "Comece a conversa", head(21.), FG);
                    mid(
                        &p,
                        at.x,
                        at.y + 91.,
                        "Sua primeira mensagem vai aparecer aqui.",
                        normal(14.),
                        SOFT,
                    );
                    ui.add_space(194.);
                }
            });
        let edit = input(
            ui,
            r(x, foot + 9., w - 64., 53.),
            "message",
            self.m.drafts.entry(t).or_default(),
            "Escreva uma mensagem…",
            2000,
        );
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let send = hit(
            ui,
            r(x + w - 53., foot + 9., 53., 53.),
            "send",
            "Enviar mensagem",
        );
        if edit.has_focus() {
            glow(&p, send.rect, 15, IRIS, 0.33)
        }
        let rect = light(&send);
        gradient(
            &p,
            rect,
            15.,
            mix(rgb(0x9766ff), FG, hover(&send) * 0.18),
            rgb(0x6b37e3),
            false,
        );
        solid(
            &p,
            send.rect.center().x,
            send.rect.center().y,
            ic::PAPER_PLANE_RIGHT,
            21.,
            FG,
        );
        if enter || send.clicked() {
            edit.request_focus();
            self.act(Action::Send(t))
        }
    }
}

pub(crate) fn friend_tabs(
    ui: &mut Ui,
    x: f32,
    y: f32,
    total: usize,
    online: usize,
    selected: &mut usize,
) {
    let p = ui.painter().clone();
    let tab = |ui: &mut Ui, i: usize, count: usize, txt: &str| {
        let a = r(x + i as f32 * 120., y, 113., 38.);
        let res = hit(ui, a, ("tab", i), txt);
        let v = ui.ctx().animate_bool_with_time(
            res.id.with("on"),
            *selected == i,
            ui.style().animation_time,
        );
        let col = mix(DIM, FG, v.max(hover(&res)));
        text(&p, a.left() + 2., a.center().y, txt, bold(15.), col);
        tag(
            &p,
            center(a.right() - 32., a.center().y, 25., 21.),
            &count.to_string(),
            if *selected == i { IRIS } else { SOFT },
        );
        if v > 0.01 {
            p.rect_filled(
                r(a.left(), a.bottom() + 3., (a.width() - 17.) * v, 2.5),
                2,
                IRIS,
            );
        }
        res.clicked()
    };
    let one = tab(ui, 0, total, "Todos");
    let two = tab(ui, 1, online, "Online");
    if one {
        *selected = 0
    }
    if two {
        *selected = 1
    }
}
