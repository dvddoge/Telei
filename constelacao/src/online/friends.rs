//! Friends, requests and search in one place.
use super::*;
use crate::shell::{Plan, presence_color};

#[derive(Default)]
pub(crate) struct People {
    /// 0 todos, 1 online, 2 pedidos, 3 adicionar.
    pub tab: usize,
    pub featured: Option<u64>,
}

fn presence(u: &hub::User) -> &'static str {
    match u.presence {
        Presence::Online => "Online",
        Presence::Away => "Ausente",
        Presence::Offline => "Offline",
    }
}

impl App {
    pub(crate) fn show_friend(&mut self, id: u64) {
        self.online.search.clear();
        self.online.people = People {
            tab: 0,
            featured: Some(id),
        };
        self.act(Action::Go(Page::Friends));
    }

    pub(crate) fn friends(&mut self, ui: &mut Ui, l: &Plan) {
        let Some(v) = self.online.view() else { return };
        let world = person(&v, v.me).map_or(0, |u| u.avatar);
        self.backdrop(&ui.painter().clone(), l.full, world, 0.5);
        self.column(ui, l, "friends", 820., |app, ui, w| {
            let (_, head) = ui.allocate_space(vec2(w, 66.));
            text(
                ui.painter(),
                head.left(),
                head.top() + 24.,
                "Amigos",
                bold(if w < 520. { 28. } else { 34. }),
                FG,
            );
            let tab = app.online.people.tab;
            let pending = v.incoming.len();
            let requests = if pending > 0 {
                format!("Pedidos ({pending})")
            } else {
                "Pedidos".into()
            };
            let (_, row) = ui.allocate_space(vec2(w, 58.));
            let track = row.with_max_y(row.top() + 46.);
            // Over the picture, so it needs a floor of its own.
            ui.painter().rect_filled(track, 14, alpha(SIDE, 0.9));
            if let Some(i) = seg(
                ui,
                track,
                "people",
                &[
                    ("", "Todos"),
                    ("", "Online"),
                    ("", &requests),
                    ("", "Adicionar"),
                ],
                tab,
            ) {
                app.online.people = People {
                    tab: i,
                    featured: None,
                };
                app.online.search.clear();
            }
            let tab = app.online.people.tab;
            if tab != 2 {
                let (_, row) = ui.allocate_space(vec2(w, 62.));
                let b = row.with_max_y(row.top() + 48.);
                ui.painter().rect_filled(b, 14, alpha(SIDE, 0.9));
                input(
                    ui,
                    b,
                    "find-people",
                    &mut app.online.search,
                    if tab == 3 {
                        "Nome da pessoa no Telei"
                    } else {
                        "Procurar entre seus amigos"
                    },
                    24,
                );
            }
            if let Some(c) = &app.online.client {
                c.search(if tab == 3 { &app.online.search } else { "" });
            }
            app.people_rows(ui, &v, w, tab);
        });
    }

    fn people_rows(&mut self, ui: &mut Ui, v: &View, w: f32, tab: usize) {
        let term = if tab == 2 {
            String::new()
        } else {
            self.online.search.trim().to_lowercase()
        };
        let mut people: Vec<_> = v
            .users
            .iter()
            .filter(|u| {
                u.id != v.me
                    && u.name.to_lowercase().contains(&term)
                    && match tab {
                        0 => v.friends.contains(&u.id),
                        1 => v.friends.contains(&u.id) && u.presence != Presence::Offline,
                        2 => v.incoming.contains(&u.id) || v.outgoing.contains(&u.id),
                        _ => !v.friends.contains(&u.id),
                    }
            })
            .collect();
        // Who can answer now comes first, and received requests before sent.
        people.sort_by_key(|u| {
            (
                !v.incoming.contains(&u.id),
                match u.presence {
                    Presence::Online => 0,
                    Presence::Away => 1,
                    Presence::Offline => 2,
                },
            )
        });
        if people.is_empty() {
            self.nobody(ui, w, tab, !term.is_empty());
            return;
        }
        let (_, area) = ui.allocate_space(vec2(w, people.len() as f32 * 70. + 14.));
        let p = ui.painter().clone();
        card(&p, area, 26, alpha(SIDE, 0.94), white(0.09));
        for (k, u) in people.iter().enumerate() {
            let id = u.id;
            let row = r(
                area.left() + 8.,
                area.top() + 8. + k as f32 * 70.,
                w - 16.,
                68.,
            );
            if !ui.is_rect_visible(row) {
                continue;
            }
            let cy = row.center().y;
            let over = ui.rect_contains_pointer(row);
            let t = ease(ui.ctx(), Id::new(("person-row", id)), over, 0.12);
            let chosen = self.online.people.featured == Some(id);
            p.rect_filled(row, 18, white(if chosen { 0.1 } else { 0.05 * t }));
            if k > 0 && !chosen {
                line(&p, row.left() + 74., row.top() - 1., row.width() - 90.);
            }
            self.art.face(
                &p,
                row.left() + 38.,
                cy,
                46.,
                u.avatar,
                Some(presence_color(u)),
            );
            let friend = v.friends.contains(&id);
            let incoming = v.incoming.contains(&id);
            let outgoing = v.outgoing.contains(&id);
            let place = friend.then(|| self.whereabouts(v, id)).flatten();
            let mut end = row.right() - 14.;
            let mut act = |ui: &mut Ui, key: &str, label: &str, kind: Kind| {
                let bw = btn_width(&p, "", label);
                end -= bw;
                let hit = btn(ui, r(end, cy - 20., bw, 40.), (key, id), "", label, kind);
                end -= 8.;
                hit
            };
            if incoming {
                if act(ui, "accept", "Aceitar", Primary) {
                    self.online.send(Command::Accept(id));
                }
                if act(ui, "decline", "Recusar", Ghost) {
                    self.online.send(Command::Decline(id));
                }
            } else if outgoing {
                if act(ui, "cancel", "Cancelar pedido", Quiet) {
                    self.online.send(Command::Cancel(id));
                }
            } else if !friend {
                if act(ui, "request", "Adicionar", Primary) {
                    self.online.send(Command::Request(id));
                    self.m.notify(format!("Pedido enviado para {}", u.name));
                }
            } else if let Some((_, _, room)) = place {
                let here = self.online.room == Some(Conversation::Channel(room));
                if act(
                    ui,
                    "follow",
                    if here { "Voltar" } else { "Entrar na sala" },
                    if here { Quiet } else { Primary },
                ) {
                    self.enter_voice(room);
                }
            } else if let Some(g) = v.chat.groups.iter().find(|g| g.members.contains(&id))
                && w > 520.
                && act(ui, "shared", "Ver servidor", Ghost)
            {
                self.open_server(g.id);
            }
            let x = row.left() + 76.;
            let room = end - x - 6.;
            fit(&p, x, cy - 11., room, &u.name, bold(16.), FG);
            let detail = if incoming {
                "Quer ser seu amigo".to_string()
            } else if outgoing {
                "Pedido enviado".into()
            } else if let Some((g, name, _)) = place {
                format!("Em {name}, {}", g.name)
            } else if u.status.is_empty() || u.presence == Presence::Offline {
                presence(u).into()
            } else {
                u.status.clone()
            };
            fit(
                &p,
                x,
                cy + 12.,
                room,
                &detail,
                normal(14.),
                if place.is_some() { MINT } else { DIM },
            );
        }
    }

    fn nobody(&mut self, ui: &mut Ui, w: f32, tab: usize, searching: bool) {
        let (_, b) = ui.allocate_space(vec2(w, 264.));
        let p = ui.painter().clone();
        card(&p, b, 26, alpha(SIDE, 0.94), white(0.09));
        let c = b.center_top() + vec2(0., 82.);
        let bob = 2.5 * (self.clock * 1.5).sin();
        light(&p, c + vec2(0., 44.), vec2(44., 10.), COLORS[2], 0.5);
        self.art.pilot(&p, c.x, c.y + bob, 82., 2);
        let (title, detail) = if searching {
            (
                "Ninguém com esse nome",
                "Confira a escrita ou tente só o começo.",
            )
        } else {
            match tab {
                1 => ("Ninguém online agora", "Quem chegar aparece aqui."),
                2 => (
                    "Nenhum pedido pendente",
                    "Pedidos recebidos e enviados ficam aqui.",
                ),
                3 => (
                    "Procure pelo nome",
                    "Use o nome que a pessoa escolheu no Telei.",
                ),
                _ => (
                    "Sua lista está vazia",
                    "Adicione alguém para conversar e assistir junto.",
                ),
            }
        };
        mid(&p, c.x, c.y + 78., title, bold(18.), FG);
        let f = normal(14.5);
        let dw = width(&p, detail, f.clone()).min(w - 40.);
        fit(&p, c.x - dw / 2., c.y + 104., w - 40., detail, f, DIM);
        if tab == 0
            && !searching
            && btn(
                ui,
                center(c.x, c.y + 146., 160., 42.),
                "add-first",
                ic::USER_PLUS,
                "Adicionar amigo",
                Primary,
            )
        {
            self.online.people.tab = 3;
        }
    }
}
