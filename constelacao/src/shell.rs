//! The frame around everything: window, floating sidebar and top controls.
use super::*;
use comms::Room as Conversation;
use online::{channel, person};

/// Symbol and world of a server, by its place in the list.
pub const EMBLEMS: [(&str, usize); 6] = [
    (ic::PLANET, 0),
    (ic::GHOST, 5),
    (ic::MOUNTAINS, 3),
    (ic::TRIANGLE, 2),
    (ic::FLOWER, 1),
    (ic::GAME_CONTROLLER, 4),
];
pub const NARROW: f32 = 820.;

/// Everything that depends on the window size, decided once per frame.
pub struct Plan {
    pub full: Rect,
    /// Where the sidebar rests when open.
    side: Rect,
    /// One when the sidebar is fully in place.
    pub open: f32,
    /// One when nobody moved for a while and only the picture matters.
    pub quiet: f32,
    /// Free of the sidebar, from edge to edge.
    pub free: Rect,
    /// Where `free` rests once the sidebar stops moving.
    pub goal: Rect,
    minis: Vec<(u64, Rect, bool)>,
    rooms: Rect,
    live: f32,
    tiles: usize,
}
impl Plan {
    /// The sidebar holds its own space, so nothing may pass under it.
    pub fn beside(&self) -> bool {
        self.goal.left() > self.full.left()
    }
}

impl App {
    pub fn side_on(&self, w: f32) -> bool {
        if w < NARROW { self.drawer } else { self.side }
    }
    pub fn toggle_side(&mut self, w: f32) {
        if w < NARROW {
            self.drawer ^= true;
        } else {
            self.side ^= true;
        }
    }
    /// The server whose rooms the sidebar shows.
    fn server_open(&self) -> Option<u64> {
        matches!(self.m.page, Page::Server | Page::Call)
            .then_some(self.online.current_server)
            .flatten()
    }

    pub fn plan(&mut self, ui: &Ui) -> Plan {
        let full = ui.max_rect();
        let (w, h) = (full.width(), full.height());
        let ctx = ui.ctx();
        let call = self.m.page == Page::Call;
        let solo = call && self.m.stage == Stage::Solo && self.m.focus.is_some();
        let hidden = solo && (self.full || self.m.guest == Guest::Using);
        let on = self.side_on(w) && !hidden;
        // Beside the sidebar nothing covers the picture, so nothing hides.
        let resting = solo
            && !(on && w >= NARROW)
            && !self.menu
            && self.m.panel.is_none()
            && self.m.guest != Guest::Using
            && self.bridge.ask.is_none()
            && self.previous - self.moved > 3.;
        let quiet = ease(ctx, Id::new("quiet"), resting, 0.5);
        let open = {
            let t = ctx.animate_bool_with_time(Id::new("side"), on, pace(ctx, 0.42));
            1. - (1. - t).powi(4)
        };
        let sw = if w < 1240. { 252. } else { 284. };
        let side = r(14., 14., sw, h - 28.);
        let docked = if w < NARROW { 0. } else { (sw + 14.) * open };
        let free = full.with_min_x(docked);
        let goal = full.with_min_x(if on && w >= NARROW { sw + 14. } else { 0. });

        // Room for live screens is what the rooms and the person strip leave.
        let v = self.online.view();
        let tiles = v.as_ref().map_or(0, |v| v.chat.groups.len()) + 2;
        let rows = tiles.div_ceil(tile_columns(sw - 20., tiles)).min(3);
        let live = side.top() + 66. + rows as f32 * 46. + 8.;
        let foot =
            64. + if self.online.in_call() && !call {
                66.
            } else {
                0.
            } + self.update_room();
        let bottom = side.bottom() - foot;
        let count = v
            .as_ref()
            .zip(self.server_open())
            .and_then(|(v, id)| v.chat.groups.iter().find(|g| g.id == id))
            .map_or(0, |g| g.channels.len());
        let rooms = (44. + count as f32 * 41.).min((bottom - live).max(0.));
        let mut minis = vec![];
        let mut end = live;
        if call && (!self.m.on_air.is_empty() || self.m.live.is_some()) {
            let x = side.left() + 10.;
            let iw = sw - 20.;
            let mut y = live + 34.;
            let own = if self.m.live.is_some() { 60. } else { 0. };
            let small: Vec<_> = self
                .m
                .on_air
                .iter()
                .copied()
                .filter(|&id| {
                    self.m.stage == Stage::People
                        || self.m.stage == Stage::Solo && self.m.focus != Some(id)
                })
                .collect();
            let lines = (self.m.on_air.len() - small.len()) as f32 * 60.;
            let space = bottom - rooms - y - own - lines - 8.;
            let n = small.len() as f32;
            let tall = iw * 9. / 16.;
            let half = (iw - 8.) / 2.;
            let columns = if n * (tall + 8.) <= space {
                1
            } else if (n / 2.).ceil() * (half * 9. / 16. + 8.) <= space {
                2
            } else {
                0
            };
            // Rows shrink before they push the rooms out.
            let step =
                ((bottom - 96. - y - own) / self.m.on_air.len().max(1) as f32).clamp(40., 60.);
            for &id in &self.m.on_air {
                if !small.contains(&id) || columns == 0 {
                    minis.push((id, r(x, y, iw, step - 8.), false));
                    y += step;
                }
            }
            if columns == 1 {
                for &id in &small {
                    minis.push((id, r(x, y, iw, tall), true));
                    y += tall + 8.;
                }
            } else if columns == 2 {
                for (k, &id) in small.iter().enumerate() {
                    let at = r(
                        x + (k % 2) as f32 * (half + 8.),
                        y + (k / 2) as f32 * (half * 9. / 16. + 8.),
                        half,
                        half * 9. / 16.,
                    );
                    minis.push((id, at, true));
                }
                y += (n / 2.).ceil() * (half * 9. / 16. + 8.);
            }
            end = y + own;
        }
        let top = if call {
            (bottom - rooms).max(end)
        } else {
            live
        };
        Plan {
            full,
            side,
            open,
            quiet,
            free,
            goal,
            minis,
            rooms: Rect::from_min_max(
                pos2(side.left(), top.min(bottom)),
                pos2(side.right(), bottom),
            ),
            live,
            tiles,
        }
    }

    pub fn shell(&mut self, ui: &mut Ui) {
        let l = self.plan(ui);
        if self.m.panel.is_some() {
            // Only the surface in front answers.
            ui.disable();
        }
        self.drag(ui, l.full);
        match self.m.page {
            Page::Call => self.call(ui, &l),
            Page::Home => self.home(ui, &l),
            Page::Friends => self.friends(ui, &l),
            Page::Server => self.server_page(ui, &l),
        }
        self.top(ui, &l);
        self.sidebar(ui, &l);
        self.frame_controls(ui, l.full, 1. - l.quiet);
    }

    pub fn drag(&mut self, ui: &mut Ui, full: Rect) {
        let bar = full.with_max_y(full.top() + 60.);
        let res = ui.interact(bar, Id::new("window-bar"), Sense::click_and_drag());
        if res.double_clicked() {
            self.maximize(ui.ctx());
        } else if res.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }
    fn maximize(&self, ctx: &Context) {
        let on = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!on));
    }
    /// The window has no system frame, so its edges resize here.
    pub fn edges(&self, ctx: &Context) {
        if self.full || ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let Some(at) = ctx.input(|i| i.pointer.latest_pos()) else {
            return;
        };
        let b = ctx.content_rect();
        const EDGE: f32 = 6.;
        let (w, e) = (at.x < b.left() + EDGE, at.x > b.right() - EDGE);
        let (n, s) = (at.y < b.top() + EDGE, at.y > b.bottom() - EDGE);
        use {CursorIcon as C, ResizeDirection as D};
        let (dir, cursor) = match (n, s, w, e) {
            (true, _, true, _) => (D::NorthWest, C::ResizeNorthWest),
            (true, _, _, true) => (D::NorthEast, C::ResizeNorthEast),
            (_, true, true, _) => (D::SouthWest, C::ResizeSouthWest),
            (_, true, _, true) => (D::SouthEast, C::ResizeSouthEast),
            (true, ..) => (D::North, C::ResizeNorth),
            (_, true, ..) => (D::South, C::ResizeSouth),
            (_, _, true, _) => (D::West, C::ResizeWest),
            (_, _, _, true) => (D::East, C::ResizeEast),
            _ => return,
        };
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
    pub fn frame_controls(&mut self, ui: &mut Ui, full: Rect, show: f32) {
        if show < 0.05 {
            return;
        }
        let ctx = ui.ctx().clone();
        let mut ui = ui.new_child(UiBuilder::new().max_rect(full).id_salt("window"));
        ui.multiply_opacity(show);
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        for (k, (label, sym)) in [
            ("Fechar janela", ic::X),
            (
                if maximized { "Restaurar" } else { "Maximizar" },
                if maximized { ic::COPY } else { ic::SQUARE },
            ),
            ("Minimizar", ic::MINUS),
        ]
        .into_iter()
        .enumerate()
        {
            let b = center(full.right() - 32. - 40. * k as f32, 30., 38., 32.);
            let res = hit_round(&mut ui, b, ("window", k), label, 10);
            let t = hover(&res);
            let fill = if k == 0 {
                alpha(rgb(0xd9364a), t)
            } else {
                white(0.14 * t)
            };
            ui.painter().rect_filled(b, 10, fill);
            icon(
                ui.painter(),
                b.center().x,
                b.center().y,
                sym,
                15.,
                mix(rgb(0xe3d9d8), FG, t),
            );
            if res.clicked() {
                match k {
                    0 => ctx.send_viewport_cmd(ViewportCommand::Close),
                    1 => self.maximize(&ctx),
                    _ => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                }
            }
        }
    }

    fn top(&mut self, ui: &mut Ui, l: &Plan) {
        let show = 1. - l.quiet;
        if show < 0.05 {
            return;
        }
        let mut ui = ui.new_child(UiBuilder::new().max_rect(l.full).id_salt("top"));
        ui.multiply_opacity(show);
        let ui = &mut ui;
        let p = ui.painter().clone();
        let y = 30. - 10. * l.quiet;
        let narrow = l.full.width() < NARROW;
        let mut x = l.free.left() + 24.;
        // The way back to a hidden sidebar stays where the sidebar was.
        if l.open < 0.5 {
            let b = center(x + 16., y, 40., 40.);
            if tool(ui, b, "Mostrar barra lateral", ic::SIDEBAR_SIMPLE, FG) {
                self.toggle_side(l.full.width());
            }
            x += 46.;
        }
        if self.m.page != Page::Call {
            return;
        }
        if self.m.guest == Guest::Using {
            let name = self.m.focus.map_or("", |id| self.m.name_of(id));
            let label = format!("Você controla o PC de {name}");
            let w = width(&p, &label, bold(14.));
            let b = center(l.full.center().x, y, w + 158., 38.);
            p.rect_filled(b, 14, MINT);
            let ink = rgb(0x06251a);
            solid(&p, b.left() + 21., y, ic::CURSOR, 17., ink);
            text(&p, b.left() + 37., y, label, bold(14.), ink);
            right(
                &p,
                b.right() - 16.,
                y,
                "Esc para pausar",
                normal(13.),
                alpha(ink, 0.8),
            );
            return;
        }
        let end = l.full.right() - 142.;
        let owner = self.online.can_invite(self.m.page);
        let tools = if owner { 44. } else { 0. };
        if owner
            && tool(
                ui,
                center(end - 20., y, 40., 40.),
                "Convidar amigos",
                ic::USER_PLUS,
                FG,
            )
        {
            self.act(Action::Open(Panel::Invite));
        }
        let modes = self.m.screens().len();
        let free = end - tools - x;
        let labels = free > 640.;
        let items = [
            (ic::RECTANGLE, "Uma tela", Stage::Solo, modes > 0),
            (ic::SQUARES_FOUR, "Lado a lado", Stage::Grid, modes > 1),
            (ic::USERS_THREE, "Pessoas", Stage::People, true),
        ];
        let widths = items.map(|(_, label, ..)| {
            if labels {
                width(&p, label, bold(14.)) + 52.
            } else {
                44.
            }
        });
        let total = widths.iter().sum::<f32>() + 8.;
        let shown = modes > 0 && free > total + 70.;
        let mut left = end - tools - 12.;
        if shown {
            let mid = if narrow {
                left - total / 2.
            } else {
                l.free.center().x
            };
            let bar = center(
                mid.min(left - total / 2.).max(x + 130. + total / 2.),
                y,
                total,
                42.,
            );
            left = bar.left() - 14.;
            p.rect_filled(bar, 16, alpha(SIDE, 0.9));
            card(&p, bar, 16, CLEAR, white(0.09));
            let on = items.iter().position(|i| i.2 == self.m.stage).unwrap_or(2);
            let mut at = bar.left() + 4.;
            let mut boxes = [Rect::NOTHING; 3];
            for (b, w) in boxes.iter_mut().zip(widths) {
                *b = r(at, bar.top() + 4., w, 34.);
                at += w;
            }
            // Measured from the bar, so the pill does not trail a resize.
            let pill = self
                .motion
                .rect(
                    Id::new("mode"),
                    boxes[on].translate(-bar.min.to_vec2()),
                    self.previous,
                )
                .translate(bar.min.to_vec2());
            p.rect_filled(pill, 12, Color32::WHITE);
            for (k, (sym, label, stage, ready)) in items.into_iter().enumerate() {
                let b = boxes[k];
                let res = ui
                    .add_enabled_ui(ready, |ui| hit_round(ui, b, ("mode", k), label, 12))
                    .inner;
                let t = hover(&res);
                let ink = if k == on {
                    DARK
                } else if ready {
                    mix(rgb(0xd2c7c6), FG, t)
                } else {
                    alpha(DIM, 0.45)
                };
                if k != on {
                    p.rect_filled(b, 12, white(0.1 * t));
                }
                icon(&p, b.left() + 22., y, sym, 18., ink);
                if labels {
                    text(&p, b.left() + 38., y, label, bold(14.), ink);
                } else {
                    tip(&res, label);
                }
                if res.clicked() {
                    self.act(Action::Look(stage));
                }
            }
        }
        let time = (self.m.time - self.m.started).max(0.) as u64;
        let clock = if time < 3600 {
            format!("{}:{:02}", time / 60, time % 60)
        } else {
            format!("{}:{:02}:{:02}", time / 3600, time / 60 % 60, time % 60)
        };
        let room = left - x - 60.;
        if room > 40. {
            let w = fit(&p, x, y, room, &self.m.room, bold(17.), FG);
            text(&p, x + w + 13., y, clock, normal(14.), DIM);
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, l: &Plan) {
        let show = l.open * (1. - l.quiet);
        if show < 0.02 {
            return;
        }
        let narrow = l.full.width() < NARROW;
        if narrow {
            let veil = ui.interact(l.full, Id::new("drawer-veil"), Sense::click());
            ui.painter().rect_filled(l.full, 0, black(0.55 * l.open));
            if veil.clicked() {
                self.drawer = false;
            }
        }
        let shift = vec2(-(l.side.width() + 24.) * (1. - l.open) - 22. * l.quiet, 0.);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(l.full).id_salt("sidebar"));
        ui.multiply_opacity(1. - l.quiet);
        let ui = &mut ui;
        let side = l.side.translate(shift);
        let p = ui.painter().clone();
        ui.interact(side, Id::new("side-surface"), Sense::click_and_drag());
        if narrow {
            shadow(&p, side, 28, l.open);
        }
        card(&p, side, 28, alpha(SIDE, 0.975), white(0.09));
        let Some(v) = self.online.view() else { return };
        let (x, iw) = (side.left() + 10., side.width() - 20.);
        let open = self.server_open();
        let group = v.chat.groups.iter().find(|g| Some(g.id) == open);
        mark(&p, x + 14., side.top() + 32., 0.62);
        fit(
            &p,
            x + 51.,
            side.top() + 32.,
            iw - 90.,
            group.map_or("Telei", |g| g.name.as_str()),
            bold(17.),
            FG,
        );
        let y = side.top() + 32.;
        if tool(
            ui,
            center(side.right() - 28., y, 36., 36.),
            "Esconder barra lateral",
            ic::SIDEBAR_SIMPLE,
            DIM,
        ) {
            self.toggle_side(l.full.width());
        }
        self.servers_row(ui, &v, r(x, side.top() + 60., iw, 46.), l.tiles);
        if self.m.page == Page::Call {
            self.live_list(ui, l, shift);
        }
        let area = l.rooms.translate(shift);
        if let Some(g) = group {
            self.rooms(ui, &v, g, area);
        } else {
            self.menu_list(ui, &v, area);
        }
        self.person_strip(ui, &v, side);
    }

    fn servers_row(&mut self, ui: &mut Ui, v: &hub::View, b: Rect, tiles: usize) {
        let columns = tile_columns(b.width(), tiles);
        let step = b.width() / columns as f32;
        let p = ui.painter().clone();
        let shown = tiles.min(columns * 3);
        for k in 0..shown {
            let at = pos2(
                b.left() + step * ((k % columns) as f32 + 0.5),
                b.top() + 21. + 46. * (k / columns) as f32,
            );
            let cell = center(at.x, at.y, step.min(42.), 42.);
            let last = k + 1 == shown;
            let group = k.checked_sub(1).and_then(|i| v.chat.groups.get(i));
            let (label, sym, on, busy) = if k == 0 {
                (
                    "Início",
                    ic::HOUSE,
                    matches!(self.m.page, Page::Home | Page::Friends),
                    !v.incoming.is_empty(),
                )
            } else if last {
                ("Criar servidor", ic::PLUS, false, false)
            } else if let Some(g) = group {
                (
                    g.name.as_str(),
                    EMBLEMS[(k - 1) % 6].0,
                    self.server_open() == Some(g.id),
                    v.chat.calls.iter().any(|c| {
                        g.channels
                            .iter()
                            .any(|room| c.1 == Conversation::Channel(room.0))
                    }),
                )
            } else {
                continue;
            };
            let res = hit_round(ui, cell, ("server-tile", k), label, 13);
            let t = hover(&res);
            let cell = press(&res, cell);
            let s = ease(ui.ctx(), res.id.with("on"), on, 0.18);
            p.rect_filled(cell, 13, mix(white(0.1 * t), Color32::WHITE, s));
            let ink = mix(mix(DIM, FG, t), DARK, s);
            if last && k > 0 {
                icon(&p, at.x, at.y, sym, 19., ink);
            } else {
                solid(&p, at.x, at.y, sym, 21., ink);
            }
            if busy && !on {
                let dot = cell.right_top() + vec2(-6., 7.);
                p.circle_filled(dot, 6., SIDE);
                p.circle_filled(dot, 4., SUN);
            }
            tip(&res, label);
            if res.clicked() {
                self.drawer = false;
                if k == 0 {
                    self.act(Action::Go(Page::Home));
                } else if last {
                    self.act(Action::Open(Panel::NewGroup));
                } else if let Some(g) = group {
                    self.open_server(g.id);
                }
            }
        }
    }

    fn section(&self, p: &Painter, x: f32, y: f32, label: &str) {
        text(p, x + 10., y, label, bold(13.), DIM);
    }

    fn live_list(&mut self, ui: &mut Ui, l: &Plan, shift: Vec2) {
        let total = self.m.on_air.len() + self.m.live.is_some() as usize;
        if total == 0 {
            return;
        }
        let p = ui.painter().clone();
        let side = l.side.translate(shift);
        let x = side.left() + 10.;
        self.section(&p, x, l.live + 16., "Ao vivo");
        right(&p, side.right() - 20., l.live + 16., total, bold(13.), DIM);
        let mut end = l.live + 34.;
        for &(id, b, picture) in &l.minis {
            end = end.max(b.bottom() + 8.);
            let b = b.translate(shift);
            let Some(who) = self.m.person(id).cloned() else {
                continue;
            };
            let subject = if b.height() < 44. {
                String::new()
            } else {
                self.subject(id)
            };
            if picture {
                self.mini(ui, id, &who, b, l.open);
                continue;
            }
            let watching = self.m.wanted().contains(&id);
            let res = hit_round(
                ui,
                b,
                ("live", id),
                &format!("Assistir à tela de {}", who.name),
                16,
            );
            let b = press(&res, b);
            p.rect_filled(
                b,
                16,
                white(if watching { 0.1 } else { 0.04 } + 0.05 * hover(&res)),
            );
            self.art.pilot(
                &p,
                b.left() + 27.,
                b.center().y,
                b.height().min(38.),
                who.avatar,
            );
            let y = b.center().y;
            let lines = !subject.is_empty();
            fit(
                &p,
                b.left() + 54.,
                if lines { y - 9. } else { y },
                b.width() - 98.,
                &who.name,
                bold(14.5),
                FG,
            );
            if lines {
                fit(
                    &p,
                    b.left() + 54.,
                    y + 10.,
                    b.width() - 98.,
                    &subject,
                    normal(13.),
                    DIM,
                );
            }
            if self.m.sound == Some(id) && watching {
                solid(&p, b.right() - 22., y, ic::SPEAKER_HIGH, 18., FG);
            }
            if res.clicked() {
                self.drawer = false;
                self.act(Action::Watch(id));
            }
        }
        if self.m.live.is_some() {
            let b = r(x, end, side.width() - 20., 52.).translate(vec2(0., shift.y));
            let me = self.m.me();
            let centered = self.m.stage == Stage::Solo && self.m.focus == Some(me);
            let res = hit_round(
                ui,
                b.with_max_x(b.right() - 48.),
                "own-screen",
                if centered {
                    "Ver quem está assistindo"
                } else {
                    "Ver sua tela"
                },
                16,
            );
            p.rect_filled(b, 16, mix(SUN, rgb(0xffc08f), hover(&res)));
            self.art.pilot(
                &p,
                b.left() + 27.,
                b.center().y,
                38.,
                self.m.people[0].avatar,
            );
            let ink = rgb(0x331703);
            text(
                &p,
                b.left() + 54.,
                b.center().y - 9.,
                "Sua tela",
                bold(14.5),
                ink,
            );
            let n = self.m.audience();
            fit(
                &p,
                b.left() + 54.,
                b.center().y + 10.,
                b.width() - 104.,
                &match n {
                    0 => "Ninguém assistindo ainda".to_string(),
                    1 => "1 pessoa assistindo".into(),
                    n => format!("{n} pessoas assistindo"),
                },
                normal(13.),
                rgb(0x5c3413),
            );
            if res.clicked() {
                self.drawer = false;
                self.act(if centered {
                    Action::Open(Panel::Controls)
                } else {
                    Action::Watch(me)
                });
            }
            let stop = hit_round(
                ui,
                center(b.right() - 26., b.center().y, 36., 36.),
                "own-stop",
                "Parar de transmitir",
                11,
            );
            p.rect_filled(stop.rect, 11, alpha(ink, 0.16 * hover(&stop)));
            solid(&p, b.right() - 26., b.center().y, ic::STOP, 18., ink);
            tip(&stop, "Parar de transmitir");
            if stop.clicked() {
                self.act(Action::Stop);
            }
        }
    }

    fn rooms(&mut self, ui: &mut Ui, v: &hub::View, g: &comms::Group, area: Rect) {
        let p = ui.painter().clone();
        let x = area.left() + 10.;
        let w = area.width() - 20.;
        self.section(&p, x, area.top() + 18., "Salas");
        if g.owner == v.me
            && tool(
                ui,
                center(area.right() - 28., area.top() + 18., 32., 32.),
                "Criar sala",
                ic::PLUS,
                DIM,
            )
        {
            self.act(Action::Open(Panel::Channel));
        }
        scroll(
            ui,
            Rect::from_min_max(pos2(x, area.top() + 38.), pos2(x + w, area.bottom())),
            ("rooms", g.id),
            g.channels.len() as f32 * 41.,
            |ui, b| {
                for (k, (id, name)) in g.channels.iter().enumerate() {
                    let room = Conversation::Channel(*id);
                    let here = self.online.room == Some(room);
                    let row = r(b.left(), b.top() + k as f32 * 41., w, 39.);
                    let res = hit(ui, row, ("room", id), name);
                    let p = ui.painter().clone();
                    let row = wash(&p, &res, 12);
                    let y = row.center().y;
                    let ink = if here { FG } else { mix(DIM, FG, hover(&res)) };
                    if here {
                        solid(&p, x + 22., y, ic::SPEAKER_HIGH, 19., ink);
                    } else {
                        icon(&p, x + 22., y, ic::SPEAKER_HIGH, 19., ink);
                    }
                    let inside: Vec<_> = v
                        .chat
                        .calls
                        .iter()
                        .filter(|c| c.1 == room)
                        .filter_map(|c| person(v, c.0))
                        .collect();
                    let shown = inside.len().min(4);
                    let mut end = row.right() - 10.;
                    if self.online.joining == Some(room) {
                        right(&p, end, y, "entrando", normal(13.), DIM);
                        end -= 62.;
                    } else {
                        if inside.len() > shown {
                            let more = format!("+{}", inside.len() - shown);
                            end = right(&p, end, y, more, bold(12.5), DIM).left() - 5.;
                        }
                        for u in inside[..shown].iter().rev() {
                            self.art.pilot(&p, end - 10., y, 25., u.avatar);
                            end -= 21.;
                        }
                    }
                    fit(
                        &p,
                        x + 42.,
                        y,
                        end - x - 50.,
                        name,
                        if here { bold(14.5) } else { normal(14.5) },
                        ink,
                    );
                    if res.clicked() {
                        self.drawer = false;
                        self.enter_voice(*id);
                    }
                }
            },
        );
    }

    fn menu_list(&mut self, ui: &mut Ui, v: &hub::View, area: Rect) {
        let p = ui.painter().clone();
        let x = area.left() + 10.;
        let w = area.width() - 20.;
        let mut y = area.top() + 4.;
        for (page, sym, label, count) in [
            (Page::Home, ic::HOUSE, "Início", 0),
            (Page::Friends, ic::USERS, "Amigos", v.incoming.len()),
        ] {
            let on = self.m.page == page;
            let row = r(x, y, w, 42.);
            let res = hit(ui, row, ("menu", page), label);
            if on {
                p.rect_filled(row, 12, white(0.1));
            }
            let row = wash(&p, &res, 12);
            let cy = row.center().y;
            let ink = if on { FG } else { mix(DIM, FG, hover(&res)) };
            if on {
                solid(&p, x + 22., cy, sym, 20., ink);
            } else {
                icon(&p, x + 22., cy, sym, 20., ink);
            }
            text(&p, x + 44., cy, label, bold(14.5), ink);
            if count > 0 {
                let b = center(row.right() - 22., cy, 24., 22.);
                p.rect_filled(b, 11, SUN);
                mid(
                    &p,
                    b.center().x,
                    cy,
                    &count.to_string(),
                    bold(12.5),
                    rgb(0x2b1405),
                );
            }
            if res.clicked() {
                self.drawer = false;
                self.online.people.tab = if count > 0 { 2 } else { 0 };
                self.act(Action::Go(page));
            }
            y += 46.;
        }
        let friends: Vec<_> = v
            .friends
            .iter()
            .filter_map(|&id| person(v, id))
            .filter(|u| u.presence != hub::Presence::Offline)
            .collect();
        if friends.is_empty() {
            return;
        }
        self.section(&p, x, y + 22., "Online agora");
        scroll(
            ui,
            Rect::from_min_max(pos2(x, y + 42.), pos2(x + w, area.bottom())),
            "online-now",
            friends.len() as f32 * 48.,
            |ui, b| {
                for (k, u) in friends.iter().enumerate() {
                    let row = r(b.left(), b.top() + k as f32 * 48., w, 46.);
                    let res = hit(ui, row, ("friend-side", u.id), &u.name);
                    let p = ui.painter().clone();
                    let row = wash(&p, &res, 13);
                    let cy = row.center().y;
                    self.art
                        .face(&p, x + 25., cy, 32., u.avatar, Some(presence_color(u)));
                    let place = self.whereabouts(v, u.id);
                    let detail = place.map_or(u.status.clone(), |(g, name, _)| {
                        format!("{name}, {}", g.name)
                    });
                    let y = if detail.is_empty() { cy } else { cy - 9. };
                    fit(&p, x + 50., y, w - 60., &u.name, bold(14.), FG);
                    fit(&p, x + 50., cy + 9., w - 60., &detail, normal(12.5), DIM);
                    if res.clicked() {
                        self.drawer = false;
                        self.show_friend(u.id);
                    }
                }
            },
        );
    }

    /// The room where a friend is talking now, when it can be joined.
    pub fn whereabouts<'a>(
        &self,
        v: &'a hub::View,
        id: u64,
    ) -> Option<(&'a comms::Group, &'a str, u64)> {
        let (_, room) = v.chat.calls.iter().find(|c| c.0 == id)?;
        let Conversation::Channel(key) = room else {
            return None;
        };
        channel(v, *room).map(|(g, name)| (g, name, *key))
    }

    fn person_strip(&mut self, ui: &mut Ui, v: &hub::View, side: Rect) {
        let p = ui.painter().clone();
        let x = side.left() + 10.;
        let w = side.width() - 20.;
        let y = side.bottom() - 62.;
        if self.update_room() > 0. {
            let inside = if self.online.in_call() { 66. } else { 0. };
            self.update_notice(ui, r(x, y - 58. - inside, w, 52.));
        }
        if self.online.in_call() && self.m.page != Page::Call {
            let b = r(x, y - 60., w, 54.);
            let res = hit_round(
                ui,
                b.with_max_x(b.right() - 88.),
                "back-to-call",
                "Voltar à chamada",
                16,
            );
            p.rect_filled(b, 16, white(0.1 + 0.05 * hover(&res)));
            let cy = b.center().y;
            let loud = (0..self.online.roster.len())
                .map(|i| self.online.levels[i][1])
                .fold(0.35, f32::max);
            wave(&p, b.left() + 24., cy, MINT, self.clock, loud, 1.);
            fit(
                &p,
                b.left() + 46.,
                cy - 9.,
                b.width() - 140.,
                &self.m.room,
                bold(14.),
                FG,
            );
            text(
                &p,
                b.left() + 46.,
                cy + 10.,
                "Voltar à sala",
                normal(12.5),
                DIM,
            );
            if res.clicked() {
                self.act(Action::Go(Page::Call));
            }
            let mic = self.online.mic;
            if tool(
                ui,
                center(b.right() - 66., cy, 36., 36.),
                if mic {
                    "Desligar microfone"
                } else {
                    "Ligar microfone"
                },
                if mic {
                    ic::MICROPHONE
                } else {
                    ic::MICROPHONE_SLASH
                },
                if mic { FG } else { ROSE },
            ) {
                self.act(Action::Mic);
            }
            if tool(
                ui,
                center(b.right() - 26., cy, 36., 36.),
                "Sair da sala",
                ic::PHONE_DISCONNECT,
                ROSE,
            ) {
                self.hang_up();
            }
        }
        line(&p, x + 6., y - 1., w - 12.);
        let Some(me) = person(v, v.me) else { return };
        let row = r(x, y + 5., w - 44., 48.);
        let res = hit_round(ui, row, "me", "Editar perfil", 14);
        let row = wash(&p, &res, 14);
        let cy = row.center().y;
        let (label, color) = self.online.connection_label();
        self.art.face(&p, x + 26., cy, 34., me.avatar, Some(color));
        fit(&p, x + 52., cy - 9., w - 104., &me.name, bold(14.5), FG);
        text(&p, x + 52., cy + 10., label, normal(12.5), DIM);
        if res.clicked() {
            self.act(Action::Open(Panel::Settings(Tab::Profile)));
        }
        if tool(
            ui,
            center(side.right() - 30., cy, 38., 38.),
            "Configurações",
            ic::GEAR_SIX,
            DIM,
        ) {
            self.act(Action::Open(Panel::Settings(Tab::Sound)));
        }
    }

    /// The world behind a page. It fades where the content begins.
    pub fn backdrop(&mut self, p: &Painter, b: Rect, world: usize, height: f32) {
        let top = b.with_max_y(b.top() + b.height() * height);
        // Mirrored, so its brightest body stays away from the titles.
        // The sun of the third world already stands on the far side.
        self.sky.panorama(p, top, world, 0., world != 3);
        shade(p, top, 0., |y| {
            stops(
                &[
                    (0., alpha(BG, 0.42)),
                    (0.3, alpha(BG, 0.22)),
                    (0.72, alpha(BG, 0.72)),
                    (1., BG),
                ],
                y,
            )
        });
    }

    /// The scrolling column of every page outside a call.
    pub fn column(
        &mut self,
        ui: &mut Ui,
        l: &Plan,
        id: impl std::hash::Hash,
        limit: f32,
        draw: impl FnOnce(&mut Self, &mut Ui, f32),
    ) {
        let gap = if l.free.width() < 640. { 20. } else { 44. };
        let w = (l.free.width() - gap * 2.).min(limit);
        let slide = 16. * self.motion.page(self.previous);
        let mut area = ui.new_child(
            UiBuilder::new()
                .max_rect(l.free.with_min_y(l.full.top() + 60.))
                .id_salt(id),
        );
        area.multiply_opacity(1. - self.motion.page(self.previous));
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut area, |ui| {
                let left = ui.max_rect().left() + gap;
                let top =
                    ui.max_rect().top() + slide + if l.full.height() < 640. { 4. } else { 26. };
                let mut inner = ui.new_child(
                    UiBuilder::new().max_rect(Rect::from_min_size(pos2(left, top), vec2(w, 20.))),
                );
                inner.set_width(w);
                if !self.online.error.is_empty() {
                    self.problem(&mut inner, w);
                }
                draw(self, &mut inner, w);
                inner.add_space(40.);
                let used = inner.min_rect().bottom() - ui.max_rect().top();
                ui.allocate_space(vec2(1., used));
            });
    }
    fn problem(&mut self, ui: &mut Ui, w: f32) {
        let (_, b) = ui.allocate_space(vec2(w, 50.));
        let p = ui.painter().clone();
        p.rect_filled(b, 16, alpha(RED, 0.2));
        solid(
            &p,
            b.left() + 25.,
            b.center().y,
            ic::WARNING_CIRCLE,
            20.,
            ROSE,
        );
        fit(
            &p,
            b.left() + 46.,
            b.center().y,
            w - 100.,
            &self.online.error,
            bold(14.),
            FG,
        );
        if close(ui, b.right() - 25., b.center().y) {
            self.online.error.clear();
        }
        ui.add_space(18.);
    }
}

/// Servers keep one row for as long as they can.
fn tile_columns(w: f32, tiles: usize) -> usize {
    let roomy = (w / 44.) as usize;
    if tiles <= roomy {
        roomy
    } else {
        tiles.min((w / 33.) as usize)
    }
}

pub fn presence_color(u: &hub::User) -> Color32 {
    match u.presence {
        hub::Presence::Online => MINT,
        hub::Presence::Away => SUN,
        hub::Presence::Offline => rgb(0x7d7173),
    }
}
