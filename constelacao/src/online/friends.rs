use super::*;

pub(super) fn presence(u: &hub::User) -> (&'static str, Color32) {
    match u.presence {
        Presence::Online => ("Online", MINT),
        Presence::Away => ("Ausente", rgb(0xffc177)),
        Presence::Offline => ("Offline", DIM),
    }
}
impl App {
    pub(super) fn show_friend(&mut self, id: u64) {
        self.online.featured = Some(id);
        self.online.search.clear();
        self.online.people_tab = 0;
        self.online.directory = false;
        self.online_page(Page::Friends);
    }
    pub(super) fn online_friends(&mut self, ui: &mut Ui, v: &View) {
        let p = ui.painter().clone();
        let w = ui.available_width();
        let slim = w < 760.;
        let requests = self.m.page == Page::Invites;
        let directory = !requests && self.online.directory;
        let (_, head) = ui.allocate_space(vec2(w, 51.));
        let x = head.left();
        let end = head.right();
        title(
            &p,
            x,
            head.center().y,
            w - 190.,
            if requests {
                "Pedidos"
            } else if directory {
                "Adicionar amigo"
            } else {
                "Amigos"
            },
            30.,
            FG,
        );
        if btn(
            ui,
            center(end - 93., head.center().y, 186., 43.),
            "directory",
            if directory || requests {
                ic::ARROW_LEFT
            } else {
                ic::USER_PLUS
            },
            if directory || requests {
                "Meus amigos"
            } else {
                "Adicionar amigo"
            },
            if directory || requests {
                Quiet
            } else {
                Primary
            },
        ) {
            self.online.directory = !directory && !requests;
            self.online.search.clear();
            self.online.people_tab = 0;
            self.online_page(Page::Friends);
        }
        let split = (w * 0.367).clamp(277., 356.);
        let list_w = if slim { w } else { w - split - 25. };
        let (_, top) = ui.allocate_space(vec2(
            w,
            if slim || requests || directory {
                47.
            } else {
                105.
            },
        ));
        if !requests && !directory {
            let online = v
                .friends
                .iter()
                .filter(|&&id| person(v, id).is_some_and(|u| u.presence == Presence::Online))
                .count();
            crate::social::friend_tabs(
                ui,
                x,
                top.top(),
                v.friends.len(),
                online,
                &mut self.online.people_tab,
            );
        }
        if !requests {
            let field = if directory {
                r(x, top.top(), w, 43.)
            } else if slim {
                r(end - w * 0.49, top.top(), w * 0.49, 41.)
            } else {
                r(x, top.top() + 58., list_w, 44.)
            };
            let res = input(
                ui,
                field,
                "find-people",
                &mut self.online.search,
                if directory {
                    "Buscar pessoas no Telei"
                } else {
                    "Buscar por nome"
                },
                24,
            );
            if !res.has_focus() && self.online.search.is_empty() {
                icon(
                    &p,
                    field.right() - 25.,
                    field.center().y,
                    ic::MAGNIFYING_GLASS,
                    19.,
                    DIM,
                );
            }
        } else {
            text(
                &p,
                x,
                top.center().y,
                format!(
                    "Recebidos   {}     ·     Enviados   {}",
                    v.incoming.len(),
                    v.outgoing.len()
                ),
                normal(15.),
                SOFT,
            );
        }
        if let Some(c) = &self.online.client {
            c.search(if directory { &self.online.search } else { "" });
        }
        let term = if requests {
            String::new()
        } else {
            self.online.search.trim().to_lowercase()
        };
        let people: Vec<_> = v
            .users
            .iter()
            .filter(|u| {
                u.id != v.me
                    && u.name.to_lowercase().contains(&term)
                    && if requests {
                        v.incoming.contains(&u.id) || v.outgoing.contains(&u.id)
                    } else if directory {
                        !v.friends.contains(&u.id)
                    } else {
                        v.friends.contains(&u.id)
                            && (self.online.people_tab == 0 || u.presence == Presence::Online)
                    }
            })
            .collect();
        if people.is_empty() {
            let (_, scene) = ui.allocate_space(vec2(w, 252.));
            self.sky
                .scene(&p, scene, 4, 18., Scene::Dust, [0.75, 0.5], 0.3);
            satellite(&p, scene.center() - vec2(0., 49.), 138., self.clock, IRIS);
            let msg = if requests {
                "Nenhum pedido pendente"
            } else if !term.is_empty() {
                "Nenhum resultado"
            } else if directory {
                "Ninguém novo por aqui"
            } else if self.online.people_tab == 1 {
                "Nenhum amigo online"
            } else {
                "Sua lista de amigos está vazia"
            };
            mid(
                &p,
                scene.center().x,
                scene.center().y + 36.,
                msg,
                head_font(),
                FG,
            );
            if btn(
                ui,
                center(scene.center().x, scene.center().y + 89., 188., 39.),
                "empty-action",
                "",
                if !term.is_empty() {
                    "Limpar busca"
                } else if requests || directory || self.online.people_tab == 1 {
                    "Ver amigos"
                } else {
                    "Adicionar amigo"
                },
                Quiet,
            ) {
                self.online.directory =
                    !requests && !directory && term.is_empty() && self.online.people_tab == 0
                        || directory && !term.is_empty();
                self.online.search.clear();
                self.online.people_tab = 0;
                self.online_page(Page::Friends);
            }
            return;
        }
        let prev = self.online.featured;
        if !people.iter().any(|u| Some(u.id) == prev) {
            self.online.featured = Some(people[0].id);
        }
        let (_, area) = ui.allocate_space(vec2(
            w,
            (people.len() as f32 * 76. + if slim { 122. } else { 0. }).max(if slim {
                0.
            } else {
                446.
            }),
        ));
        for (k, u) in people.iter().enumerate() {
            let id = u.id;
            let row = r(
                x,
                area.top() + if slim { 122. } else { 0. } + k as f32 * 76.,
                list_w,
                68.,
            );
            if !ui.is_rect_visible(row) {
                continue;
            }
            let incoming = v.incoming.contains(&id);
            let outgoing = v.outgoing.contains(&id);
            let friend = v.friends.contains(&id);
            let reserve = if incoming {
                151.
            } else if friend {
                52.
            } else {
                118.
            };
            let res = hit(
                ui,
                row.with_max_x(row.right() - reserve),
                ("person", id),
                &u.name,
            );
            if res.clicked() || res.hovered() || res.has_focus() {
                self.online.featured = Some(id);
            }
            let t = ui.ctx().animate_bool_with_time(
                res.id.with("feature"),
                self.online.featured == Some(id),
                ui.style().animation_time,
            );
            let a = u.avatar;
            let cy = row.center().y;
            gradient(
                &p,
                row,
                13.,
                alpha(COLORS[a], 0.13 * t),
                alpha(COLORS[a], 0.015 * t),
                true,
            );
            self.art.avatar(&p, x + 31., cy, 43., a, 0.);
            let (state, col) = presence(u);
            p.circle(pos2(x + 47., cy + 15.), 6.2, col, Stroke::new(2_f32, SIDE));
            fit(
                &p,
                x + 69.,
                cy - 11.,
                list_w - reserve - 78.,
                &u.name,
                bold(16.),
                FG,
            );
            fit(
                &p,
                x + 69.,
                cy + 13.,
                list_w - reserve - 78.,
                if incoming {
                    "Pedido recebido"
                } else if outgoing {
                    "Pedido enviado"
                } else if !u.status.is_empty() {
                    &u.status
                } else {
                    state
                },
                normal(13.),
                SOFT,
            );
            if incoming {
                if btn(
                    ui,
                    center(row.right() - 97., cy, 90., 37.),
                    ("accept", id),
                    "",
                    "Aceitar",
                    Primary,
                ) {
                    self.online.send(Command::Accept(id));
                }
                let decline = hit(
                    ui,
                    center(row.right() - 26., cy, 40., 37.),
                    ("decline", id),
                    "Recusar pedido",
                );
                light(&decline);
                icon(&p, row.right() - 26., cy, ic::X, 18., ROSE);
                if decline.on_hover_text("Recusar pedido").clicked() {
                    self.online.send(Command::Decline(id));
                }
            } else if !friend {
                if btn(
                    ui,
                    center(row.right() - 59., cy, 109., 37.),
                    ("request", id),
                    "",
                    if outgoing { "Cancelar" } else { "Adicionar" },
                    Quiet,
                ) {
                    self.online.send(if outgoing {
                        Command::Cancel(id)
                    } else {
                        Command::Request(id)
                    });
                }
            } else {
                let open = hit(
                    ui,
                    center(row.right() - 26., cy, 37., 37.),
                    ("feature", id),
                    "Ver perfil",
                );
                card(&p, open.rect, 11, mix(PANEL, LINE, hover(&open)), LINE);
                icon(&p, row.right() - 26., cy, ic::USER_CIRCLE, 19., SOFT);
                if open.clicked() || open.has_focus() {
                    self.online.featured = Some(id);
                }
            }
            if k + 1 < people.len() {
                line(&p, x + 65., row.bottom() + 4., list_w - 65.);
            }
        }
        if prev != self.online.featured {
            self.motion.friend_in(self.previous);
        }
        let drop = if self.m.reduced {
            0.
        } else {
            self.motion.friend_offset(self.previous)
        };
        let u = person(v, self.online.featured.unwrap()).unwrap();
        let a = u.avatar;
        let c = COLORS[a];
        let banner = if slim {
            r(x, area.top(), w, 111.)
        } else {
            r(
                end - split,
                if requests || directory {
                    area.top()
                } else {
                    top.top() + 9.
                },
                split,
                445.,
            )
        };
        let at = if slim {
            pos2(banner.right() - 81., banner.center().y)
        } else {
            banner.center_top() + vec2(0., 115.)
        };
        self.sky.scene(
            &p,
            banner,
            a,
            20.,
            Scene::Planet,
            if slim { [0.89, 1.39] } else { [0.9, 1.08] },
            if slim { 1. } else { 0.59 },
        );
        gradient(
            &p,
            banner,
            20.,
            if slim { rgb(0x181122) } else { CLEAR },
            if slim { CLEAR } else { rgb(0x161221) },
            slim,
        );
        let size = if slim { 105. } else { 192. };
        orbit(
            &p,
            at,
            vec2(size * 0.617, size * 0.435),
            -0.47,
            self.clock * 0.28,
            c,
        );
        self.sky.paint(
            &p,
            center(
                at.x,
                at.y + drop * 0.86,
                size - drop * 0.82,
                size - drop * 0.82,
            ),
            a,
            0.,
            0.,
            [0.; 4],
            [0., 1., 0., 2.],
        );
        if !slim {
            route(
                &p,
                r(banner.left() + 24., banner.top() + 82., split - 48., 249.),
                self.clock,
                alpha(c, 0.51),
            );
        }
        card(&p, banner, 20, CLEAR, alpha(c, 0.38));
        let left = banner.left() + 22.;
        let yy = banner.top() + if slim { 28. } else { 243. };
        let width = if slim { w - 330. } else { split - 44. };
        let (label, col) = presence(u);
        title(
            &p,
            left,
            yy + drop * 0.5,
            width,
            &u.name,
            if slim { 21. } else { 28. },
            FG,
        );
        p.circle_filled(pos2(left + 5., yy + 30.), 4., col);
        text(&p, left + 18., yy + 30., label, normal(14.), col);
        if !u.status.is_empty() {
            fit(&p, left, yy + 55., width, &u.status, normal(13.5), SOFT);
        }
        let common = v.chat.groups.iter().find(|g| g.members.contains(&u.id));
        if let Some(g) = common {
            let target = if slim {
                center(banner.right() - 229., banner.center().y, 132., 38.)
            } else {
                center(banner.center().x, banner.bottom() - 54., width, 46.)
            };
            if !slim {
                fit(
                    &p,
                    left,
                    yy + 90.,
                    width,
                    &format!("Em comum   ·   {}", g.name),
                    normal(13.),
                    DIM,
                );
            }
            if btn(
                ui,
                target,
                "shared",
                ic::PLANET,
                "Ver servidor",
                if slim { Quiet } else { Primary },
            ) {
                self.open_server(g.id);
            }
        } else if !slim {
            fit(
                &p,
                left,
                yy + 99.,
                width,
                "Nenhum servidor em comum",
                normal(13.),
                DIM,
            );
        }
    }
}
fn head_font() -> FontId {
    head(21.)
}
