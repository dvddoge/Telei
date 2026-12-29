use super::home::section;
use super::*;
use crate::shell::{EMBLEMS, Plan, presence_color};

pub(super) fn population(v: &View, g: &comms::Group) -> usize {
    g.members
        .iter()
        .filter(|&&id| person(v, id).is_some_and(|u| u.presence != Presence::Offline))
        .count()
}

impl Online {
    pub(crate) fn can_invite(&self, page: Page) -> bool {
        matches!(page, Page::Call | Page::Server)
            && self.view.as_ref().is_some_and(|v| {
                v.chat
                    .groups
                    .iter()
                    .any(|g| Some(g.id) == self.current_server && g.owner == v.me)
            })
    }
}

impl App {
    /// Actions that depend on the account. The rest belongs to the bridge.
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
                let next = if self.online.current_server.is_some() {
                    Page::Server
                } else {
                    Page::Home
                };
                self.m.act(Action::Go(next));
                self.m.notify("Você saiu da sala");
            }
            Action::Go(Page::Call) if !self.online.in_call() => {
                self.dispatch(ctx, Action::Go(Page::Home));
            }
            Action::Go(Page::Call) | Action::Watch(_) => {
                // The sidebar follows the room that is open.
                if let Some(v) = self.online.view.as_deref()
                    && let Some((g, _)) = self.online.room.and_then(|room| channel(v, room))
                {
                    self.online.current_server = Some(g.id);
                }
                return false;
            }
            Action::Open(Panel::Invite) if !self.online.can_invite(self.m.page) => return true,
            Action::Open(Panel::Source) | Action::Publish | Action::PublishPreset
                if !self.online.in_call() || self.online.joining.is_some() =>
            {
                self.m.notify("Entre em uma sala primeiro.");
            }
            Action::CreateGroup | Action::CreateChannel => {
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

    pub(crate) fn open_server(&mut self, id: u64) {
        self.online.current_server = Some(id);
        self.online.pending_remove = None;
        self.act(Action::Go(Page::Server));
    }
    pub(crate) fn enter_voice(&mut self, id: u64) {
        if self.online.room == Some(Conversation::Channel(id)) {
            self.act(Action::Go(Page::Call));
        } else if self.online.joining.is_some() {
            // One at a time. The answer decides what happens next.
        } else if self.m.live.is_some() {
            self.online.switching = Some(id);
            self.act(Action::Open(Panel::Switch));
        } else {
            self.join(id);
        }
    }
    pub(crate) fn join(&mut self, id: u64) {
        let room = Conversation::Channel(id);
        if self
            .online
            .view
            .as_ref()
            .is_some_and(|v| channel(v, room).is_some())
            && self.online.chat(Chat::Join(room))
        {
            self.online.mic = false;
            self.online.joining = Some(room);
        }
    }

    pub(crate) fn invite(&mut self, ui: &mut Ui, b: Rect) {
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
        if v.friends.is_empty() {
            para(
                &p,
                b.left(),
                b.top() - 6.,
                b.width(),
                "Sua lista de amigos está vazia. Adicione alguém primeiro.",
                15.,
                DIM,
            );
            if btn(
                ui,
                r(b.right() - 170., b.bottom() - 46., 170., 46.),
                "friends",
                "",
                "Adicionar amigo",
                Primary,
            ) {
                self.online.people.tab = 3;
                self.act(Action::Go(Page::Friends));
            }
            return;
        }
        fit(
            &p,
            b.left(),
            b.top() + 4.,
            b.width(),
            &format!(
                "Quem você convidar pode entrar em {} quando quiser.",
                g.name
            ),
            normal(14.),
            DIM,
        );
        let list: Vec<_> = v.friends.iter().filter_map(|&id| person(&v, id)).collect();
        scroll(
            ui,
            b.with_min_y(b.top() + 30.),
            "invite",
            list.len() as f32 * 58.,
            |ui, a| {
                let p = ui.painter().clone();
                for (k, u) in list.iter().enumerate() {
                    let y = a.top() + k as f32 * 58. + 27.;
                    self.art.face(
                        &p,
                        a.left() + 22.,
                        y,
                        38.,
                        u.avatar,
                        Some(presence_color(u)),
                    );
                    fit(
                        &p,
                        a.left() + 56.,
                        y,
                        a.width() - 200.,
                        &u.name,
                        bold(15.),
                        FG,
                    );
                    if g.members.contains(&u.id) {
                        let at = right(&p, a.right() - 8., y, "No servidor", normal(14.), DIM);
                        icon(&p, at.left() - 14., y, ic::CHECK, 17., MINT);
                    } else if btn(
                        ui,
                        r(a.right() - 104., y - 19., 96., 38.),
                        ("invite", u.id),
                        "",
                        "Convidar",
                        Primary,
                    ) {
                        self.online.chat(Chat::AddMember(g.id, u.id));
                    }
                }
            },
        );
    }

    pub(crate) fn server_page(&mut self, ui: &mut Ui, l: &Plan) {
        let Some(v) = self.online.view() else { return };
        let Some((i, g)) = v
            .chat
            .groups
            .iter()
            .enumerate()
            .find(|(_, g)| Some(g.id) == self.online.current_server)
        else {
            self.act(Action::Go(Page::Home));
            return;
        };
        let (sym, world) = EMBLEMS[i % 6];
        self.backdrop(&ui.painter().clone(), l.full, world, 0.62);
        let owner = g.owner == v.me;
        self.column(ui, l, ("server", g.id), 960., |app, ui, w| {
            let p = ui.painter().clone();
            let slim = w < 560.;
            let (_, head) = ui.allocate_space(vec2(w, if slim { 122. } else { 112. }));
            let tools = if owner && !slim { 330. } else { 0. };
            fit(
                &p,
                head.left(),
                head.top() + 26.,
                w - tools,
                &g.name,
                bold(if slim { 28. } else { 40. }),
                FG,
            );
            let n = g.members.len();
            let near = population(&v, g);
            text(
                &p,
                head.left(),
                head.top() + 64.,
                format!(
                    "{n} {}, {near} online",
                    if n == 1 { "membro" } else { "membros" }
                ),
                normal(16.),
                rgb(0xe6dcda),
            );
            if owner {
                let y = if slim {
                    head.top() + 80.
                } else {
                    head.top() + 20.
                };
                let (a, b) = (164., 122.);
                let x = if slim {
                    head.left()
                } else {
                    head.right() - a - b - 8.
                };
                // Translucent buttons need a floor over the picture.
                p.rect_filled(r(x, y, b, 42.), 14, alpha(SIDE, 0.8));
                if btn(
                    ui,
                    r(x, y, b, 42.),
                    "new-room",
                    ic::PLUS,
                    "Nova sala",
                    Quiet,
                ) {
                    app.act(Action::Open(Panel::Channel));
                }
                if btn(
                    ui,
                    r(x + b + 8., y, a, 42.),
                    "invite-friends",
                    ic::USER_PLUS,
                    "Convidar amigos",
                    Primary,
                ) {
                    app.act(Action::Open(Panel::Invite));
                }
            }
            app.room_cards(ui, &v, g, w, sym);
            app.members(ui, &v, g, w);
        });
    }

    fn room_cards(&mut self, ui: &mut Ui, v: &View, g: &comms::Group, w: f32, _sym: &str) {
        section(ui, "Salas", w);
        for (id, name) in &g.channels {
            let (_, row) = ui.allocate_space(vec2(w, 90.));
            let b = row.with_max_y(row.top() + 80.);
            let room = Conversation::Channel(*id);
            let here = self.online.room == Some(room);
            let inside: Vec<_> = v
                .chat
                .calls
                .iter()
                .filter(|c| c.1 == room)
                .filter_map(|c| person(v, c.0))
                .collect();
            let res = hit_round(ui, b, ("room-card", id), &format!("Entrar em {name}"), 24);
            let p = ui.painter().clone();
            let t = hover(&res);
            let b = press(&res, b);
            card(
                &p,
                b,
                24,
                mix(alpha(SIDE, 0.94), rgb(0x332a2f), t),
                white(if here { 0.3 } else { 0.09 }),
            );
            let y = b.center().y;
            let c = pos2(b.left() + 42., y);
            p.circle_filled(c, 23., white(if here { 0.95 } else { 0.1 }));
            solid(
                &p,
                c.x,
                c.y,
                ic::SPEAKER_HIGH,
                22.,
                if here { DARK } else { FG },
            );
            let n = inside.len();
            let full = n >= 8 && !here;
            let label = if here {
                "Voltar"
            } else if self.online.joining == Some(room) {
                "Entrando"
            } else if full {
                "Cheia"
            } else {
                "Entrar"
            };
            let bw = btn_width(&p, "", label).max(92.);
            let mut end = b.right() - 18. - bw;
            let go = ui
                .add_enabled_ui(!full, |ui| {
                    btn(
                        ui,
                        r(end, y - 21., bw, 42.),
                        ("enter", id),
                        "",
                        label,
                        if n > 0 || here { Primary } else { Quiet },
                    )
                })
                .inner;
            let shown = if w < 560. { n.min(3) } else { n };
            for u in inside[..shown].iter().rev() {
                end -= 32.;
                self.art.pilot(&p, end + 8., y, 42., u.avatar);
            }
            let x = b.left() + 80.;
            fit(&p, x, y - 11., end - x - 16., name, bold(17.), FG);
            fit(
                &p,
                x,
                y + 13.,
                end - x - 16.,
                &match n {
                    0 => "Vazia".to_string(),
                    1 => format!("{} está aqui", inside[0].name),
                    n => format!("{n} de 8 pessoas"),
                },
                normal(14.),
                DIM,
            );
            if (go || res.clicked()) && !full {
                self.enter_voice(*id);
            }
        }
    }

    fn members(&mut self, ui: &mut Ui, v: &View, g: &comms::Group, w: f32) {
        section(ui, "Membros", w);
        let cols = if w < 640. { 1 } else { 2 };
        let mut list: Vec<_> = g.members.iter().filter_map(|&id| person(v, id)).collect();
        list.sort_by_key(|u| (u.id != g.owner, u.presence == Presence::Offline));
        let rows = list.len().div_ceil(cols);
        let (_, area) = ui.allocate_space(vec2(w, rows as f32 * 62. + 16.));
        let p = ui.painter().clone();
        card(&p, area, 24, alpha(SIDE, 0.94), white(0.09));
        let cw = (w - 16.) / cols as f32;
        for (k, u) in list.iter().enumerate() {
            let b = r(
                area.left() + 8. + (k % cols) as f32 * cw,
                area.top() + 8. + (k / cols) as f32 * 62.,
                cw,
                62.,
            );
            if !ui.is_rect_visible(b) {
                continue;
            }
            let y = b.center().y;
            self.art.face(
                &p,
                b.left() + 34.,
                y,
                40.,
                u.avatar,
                Some(presence_color(u)),
            );
            let mut end = b.right() - 12.;
            let asking = self.online.pending_remove == Some(u.id);
            if g.owner == v.me && u.id != v.me {
                if asking {
                    if btn(
                        ui,
                        r(end - 92., y - 19., 92., 38.),
                        ("yes", u.id),
                        "",
                        "Remover",
                        Danger,
                    ) {
                        self.online.chat(Chat::RemoveMember(g.id, u.id));
                        self.online.pending_remove = None;
                    }
                    if btn(
                        ui,
                        r(end - 190., y - 19., 92., 38.),
                        ("no", u.id),
                        "",
                        "Cancelar",
                        Ghost,
                    ) {
                        self.online.pending_remove = None;
                    }
                    end -= 194.;
                } else {
                    let at = center(end - 18., y, 38., 38.);
                    let res = hit(ui, at, ("remove", u.id), "Remover do servidor");
                    let spot = wash(&p, &res, 12).center();
                    icon(
                        &p,
                        spot.x,
                        spot.y,
                        ic::USER_MINUS,
                        19.,
                        mix(HINT, FG, hover(&res)),
                    );
                    tip(&res, "Remover do servidor");
                    if res.clicked() {
                        self.online.pending_remove = Some(u.id);
                    }
                    end -= 44.;
                }
            }
            let x = b.left() + 66.;
            let nw = fit(&p, x, y - 10., end - x - 26., &u.name, bold(15.), FG);
            if u.id == g.owner {
                solid(&p, x + nw + 14., y - 11., ic::CROWN_SIMPLE, 15., SUN);
            }
            let detail = if asking {
                "Remover?".to_string()
            } else if u.id == v.me {
                "Você".into()
            } else if let Some((h, room, _)) = self.whereabouts(v, u.id)
                && h.id == g.id
            {
                format!("Em {room}")
            } else {
                match u.presence {
                    Presence::Online => "Online",
                    Presence::Away => "Ausente",
                    Presence::Offline => "Offline",
                }
                .into()
            };
            fit(&p, x, y + 11., end - x, &detail, normal(13.5), DIM);
        }
    }
}
