//! Opens on what is happening now, one click away from joining it.
use super::*;
use crate::shell::{EMBLEMS, Plan};

impl Online {
    pub(crate) fn connection_label(&self) -> (&'static str, Color32) {
        match self.client.as_ref().map(hub::Client::status) {
            Some(Status::Connecting) => ("Conectando", SUN),
            Some(Status::Retrying) => ("Reconectando", SUN),
            Some(Status::Online) => {
                if self
                    .view
                    .as_ref()
                    .and_then(|v| person(v, v.me))
                    .is_some_and(|u| u.presence == Presence::Away)
                {
                    ("Ausente", SUN)
                } else {
                    ("Online", MINT)
                }
            }
            _ if self.demo.is_some() => ("Demonstração", MINT),
            _ => ("Sem conexão", DIM),
        }
    }
}

/// People of a room, overlapping, the first ones on top.
fn crowd(p: &Painter, art: &Art, x: f32, y: f32, size: f32, people: &[&hub::User]) -> f32 {
    let step = size * 0.74;
    let shown = people.len().min(5);
    for (k, u) in people[..shown].iter().enumerate().rev() {
        art.pilot(p, x + size / 2. + step * k as f32, y, size, u.avatar);
    }
    let mut w = size + step * shown.saturating_sub(1) as f32;
    if people.len() > shown {
        let more = format!("+{}", people.len() - shown);
        w += 6. + text(p, x + w + 6., y, more, bold(13.), FG).width();
    }
    w
}

impl App {
    pub(crate) fn home(&mut self, ui: &mut Ui, l: &Plan) {
        let Some(v) = self.online.view() else { return };
        let Some(me) = person(&v, v.me) else { return };
        let busy = v.chat.groups.iter().enumerate().find(|(_, g)| {
            g.channels.iter().any(|c| {
                v.chat
                    .calls
                    .iter()
                    .any(|x| x.1 == Conversation::Channel(c.0))
            })
        });
        let world = busy.map_or(me.avatar, |(i, _)| EMBLEMS[i % 6].1);
        self.backdrop(&ui.painter().clone(), l.full, world, 0.72);
        self.column(ui, l, "home", 1080., |app, ui, w| {
            let (_, head) =
                ui.allocate_space(vec2(w, if l.full.height() < 640. { 74. } else { 104. }));
            let p = ui.painter().clone();
            let size = if w < 520. { 28. } else { 38. };
            fit(
                &p,
                head.left(),
                head.top() + 26.,
                w,
                &format!("Oi, {}", me.name),
                bold(size),
                FG,
            );
            let near = v
                .friends
                .iter()
                .filter_map(|&id| person(&v, id))
                .filter(|u| u.presence != Presence::Offline)
                .count();
            text(
                &p,
                head.left(),
                head.top() + 62.,
                match near {
                    0 => "Nenhum amigo online agora".to_string(),
                    1 => "1 amigo online agora".into(),
                    n => format!("{n} amigos online agora"),
                },
                normal(16.),
                rgb(0xe6dcda),
            );
            if v.friends.is_empty() && v.chat.groups.is_empty() {
                app.first_steps(ui, w);
                return;
            }
            app.happening(ui, &v, w);
            app.my_servers(ui, &v, w);
        });
    }

    fn first_steps(&mut self, ui: &mut Ui, w: f32) {
        let two = w > 620.;
        let cw = if two { (w - 16.) / 2. } else { w };
        let (_, a) = ui.allocate_space(vec2(w, if two { 230. } else { 476. }));
        for (k, (who, title, detail, label)) in [
            (
                2,
                "Encontre seus amigos",
                "Procure pelo nome que a pessoa usa no Telei.",
                "Adicionar amigo",
            ),
            (
                3,
                "Crie um servidor",
                "Um lugar para sua turma conversar por voz e assistir junto.",
                "Criar servidor",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let at = if two {
                vec2(k as f32 * (cw + 16.), 0.)
            } else {
                vec2(0., k as f32 * 246.)
            };
            let b = Rect::from_min_size(a.min + at, vec2(cw, 230.));
            let p = ui.painter().clone();
            card(&p, b, 26, alpha(SIDE, 0.94), white(0.09));
            light(
                &p,
                pos2(b.left() + 60., b.top() + 88.),
                vec2(38., 9.),
                COLORS[who],
                0.5,
            );
            self.art.pilot(&p, b.left() + 60., b.top() + 52., 68., who);
            text(&p, b.left() + 24., b.top() + 122., title, bold(18.), FG);
            fit(
                &p,
                b.left() + 24.,
                b.top() + 148.,
                cw - 48.,
                detail,
                normal(14.),
                DIM,
            );
            let bw = btn_width(&p, "", label) + 10.;
            if btn(
                ui,
                r(b.left() + 24., b.bottom() - 60., bw, 42.),
                ("first", k),
                "",
                label,
                if k == 0 { Primary } else { Quiet },
            ) {
                if k == 0 {
                    self.online.people.tab = 3;
                    self.act(Action::Go(Page::Friends));
                } else {
                    self.act(Action::Open(Panel::NewGroup));
                }
            }
        }
    }

    /// Rooms with someone inside. The picture is the button.
    fn happening(&mut self, ui: &mut Ui, v: &View, w: f32) {
        let mut rooms = vec![];
        for (i, g) in v.chat.groups.iter().enumerate() {
            for (id, name) in &g.channels {
                let room = Conversation::Channel(*id);
                let inside: Vec<_> = v
                    .chat
                    .calls
                    .iter()
                    .filter(|c| c.1 == room)
                    .filter_map(|c| person(v, c.0))
                    .collect();
                if !inside.is_empty() {
                    rooms.push((i, g, *id, name, inside));
                }
            }
        }
        if rooms.is_empty() {
            return;
        }
        section(ui, "Conversando agora", w);
        let cols = if rooms.len() == 1 || w < 640. { 1 } else { 2 };
        let cw = (w - 16. * (cols - 1) as f32) / cols as f32;
        let h = if cols == 1 { 212f32.min(w * 0.5) } else { 188. };
        for line in rooms.chunks(cols) {
            let (_, row) = ui.allocate_space(vec2(w, h + 16.));
            for (k, (i, g, id, name, inside)) in line.iter().enumerate() {
                let b = r(row.left() + k as f32 * (cw + 16.), row.top(), cw, h);
                if !ui.is_rect_visible(b) {
                    continue;
                }
                let here = self.online.room == Some(Conversation::Channel(*id));
                let res = hit_round(ui, b, ("happening", id), &format!("Entrar em {name}"), 26);
                let b = press(&res, b);
                let p = ui.painter().clone();
                let world = (EMBLEMS[i % 6].1 + 1) % 6;
                self.sky.panorama(&p, b, world, 26., k % 2 == 1);
                shade(&p, b, 26., |y| {
                    black(0.12 + 0.72 * ((y - 0.25) / 0.75).clamp(0., 1.))
                });
                card(&p, b, 26, CLEAR, white(0.12 + 0.2 * hover(&res)));
                let x = b.left() + 24.;
                crowd(&p, &self.art, x - 4., b.top() + 48., 58., inside);
                let y = b.bottom() - 48.;
                fit(&p, x, y, cw - 180., name, bold(21.), FG);
                let n = inside.len();
                fit(
                    &p,
                    x,
                    y + 24.,
                    cw - 180.,
                    &format!(
                        "{}, {n} {}",
                        g.name,
                        if n == 1 { "pessoa" } else { "pessoas" }
                    ),
                    normal(14.),
                    rgb(0xe0d5d3),
                );
                let label = if here { "Voltar" } else { "Entrar" };
                let go = btn(
                    ui,
                    r(b.right() - 126., b.bottom() - 62., 102., 42.),
                    ("enter", id),
                    "",
                    label,
                    Primary,
                );
                if go || res.clicked() {
                    self.enter_voice(*id);
                }
            }
        }
    }

    fn my_servers(&mut self, ui: &mut Ui, v: &View, w: f32) {
        section(ui, "Seus servidores", w);
        let n = v.chat.groups.len() + 1;
        let cols = (w / 236.).floor().clamp(1., 4.) as usize;
        let cw = (w - 12. * (cols - 1) as f32) / cols as f32;
        for start in (0..n).step_by(cols) {
            let (_, row) = ui.allocate_space(vec2(w, 90.));
            for k in start..(start + cols).min(n) {
                let b = r(
                    row.left() + (k - start) as f32 * (cw + 12.),
                    row.top(),
                    cw,
                    78.,
                );
                let group = v.chat.groups.get(k);
                let label = group.map_or("Criar servidor", |g| g.name.as_str());
                let res = hit_round(ui, b, ("home-server", k), label, 20);
                let p = ui.painter().clone();
                let t = hover(&res);
                let b = press(&res, b);
                card(
                    &p,
                    b,
                    20,
                    mix(alpha(SIDE, 0.94), rgb(0x332a2f), t),
                    white(0.09),
                );
                let tile = r(b.left() + 13., b.top() + 13., 52., 52.);
                let c = tile.center();
                let x = tile.right() + 14.;
                let room = b.right() - x - 14.;
                if let Some(g) = group {
                    let (sym, world) = EMBLEMS[k % 6];
                    self.sky.panorama(&p, tile, world, 15., false);
                    solid(&p, c.x, c.y, sym, 25., FG);
                    fit(&p, x, c.y - 10., room, label, bold(15.5), FG);
                    fit(
                        &p,
                        x,
                        c.y + 12.,
                        room,
                        &format!("{} online", super::servers::population(v, g)),
                        normal(13.5),
                        DIM,
                    );
                } else {
                    p.rect_filled(tile, 15, white(0.1));
                    icon(&p, c.x, c.y, ic::PLUS, 22., FG);
                    fit(&p, x, c.y, room, label, bold(15.5), FG);
                }
                if res.clicked() {
                    match group {
                        Some(g) => self.open_server(g.id),
                        None => self.act(Action::Open(Panel::NewGroup)),
                    }
                }
            }
        }
    }
}

pub(super) fn section(ui: &mut Ui, label: &str, w: f32) -> Rect {
    let (_, a) = ui.allocate_space(vec2(w, 50.));
    text(
        ui.painter(),
        a.left(),
        a.bottom() - 24.,
        label,
        bold(18.),
        FG,
    );
    a
}
