//! The room. Whoever is on air fills the window and people stay below.
use super::*;
use shell::{NARROW, Plan};

/// Height kept free under a picture that must not be covered.
const BASE: f32 = 166.;

impl App {
    pub fn subject(&self, id: u64) -> String {
        self.online
            .feed(id)
            .map_or_else(String::new, |f| f.0.to_owned())
    }
    /// Draws the latest picture of a screen. False when none arrived yet.
    pub fn screen(&mut self, p: &Painter, id: u64, b: Rect, rad: f32) -> bool {
        match self.online.feed(id) {
            Some((_, Some(world))) => self.sky.panorama(p, b, world, rad, false),
            Some((_, None)) => {
                let tex = self.art.code(p.ctx());
                picture(
                    p,
                    tex.id(),
                    b,
                    cover(tex.size_vec2(), b),
                    rad,
                    Color32::WHITE,
                );
            }
            None => {
                let Some(s) = self.bridge.screen(id) else {
                    return false;
                };
                if let Some(size) = s.video_size
                    && self.video.paint(p, id, b, cover(size, b), rad)
                {
                    return true;
                }
                let Some(tex) = s.frame.as_ref() else {
                    return false;
                };
                picture(
                    p,
                    tex.id(),
                    b,
                    cover(tex.size_vec2(), b),
                    rad,
                    Color32::WHITE,
                );
            }
        }
        true
    }
    fn shape(&self, id: u64) -> Vec2 {
        self.bridge
            .screen(id)
            .and_then(|s| s.video_size.or_else(|| s.frame.as_ref().map(TextureHandle::size_vec2)))
            .unwrap_or(vec2(16., 9.))
    }

    /// A screen waiting in the sidebar.
    pub fn mini(&mut self, ui: &mut Ui, id: u64, who: &Person, b: Rect, open: f32) {
        let res = hit_round(
            ui,
            b,
            ("live", id),
            &format!("Assistir à tela de {}", who.name),
            15,
        );
        // Opening it takes off from here.
        self.motion.snap(Id::new(("screen", id)), b, self.previous);
        let b = press(&res, b);
        let t = hover(&res);
        let p = ui.painter().clone();
        let color = COLORS[who.avatar % 6];
        let small = b.width() < 180.;
        p.rect_filled(b, 15, mix(SIDE, color, 0.16));
        let shown = self.screen(&p, id, b, 15.);
        if !shown {
            let q = p.with_clip_rect(b.intersect(p.clip_rect()));
            light(&q, b.center(), b.size() * 0.55, color, 0.24);
            self.art.pilot(
                &p,
                b.center().x,
                b.center().y - 6.,
                b.height() * 0.52,
                who.avatar,
            );
        }
        shade(&p, b, 15., |y| black(0.72 * ((y - 0.5) * 2.).clamp(0., 1.)));
        if t > 0. {
            p.rect_filled(b, 15, black(0.3 * t));
            let c = b.center();
            p.circle_filled(c, 19. * (0.8 + 0.2 * t), white(t));
            solid(&p, c.x + 1.5, c.y, ic::PLAY, 17., alpha(DARK, t));
        }
        card(&p, b, 15, CLEAR, white(0.1 + 0.12 * t));
        let y = b.bottom() - if small { 16. } else { 19. };
        let mut x = b.left() + 11.;
        if shown {
            self.art.pilot(&p, x + 10., y, 25., who.avatar);
            x += 28.;
        }
        fit(
            &p,
            x,
            y,
            b.right() - x - 8.,
            &who.name,
            bold(13.5),
            alpha(FG, open),
        );
        if res.clicked() {
            self.drawer = false;
            self.act(Action::Watch(id));
        }
    }

    /// The room takes the color of whoever is speaking.
    fn ambient(&mut self, p: &Painter, b: Rect) {
        let loud = self
            .m
            .people
            .iter()
            .map(|who| (self.online.level(who.id), who.avatar))
            .filter(|v| v.0 > 0.2)
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let goal = loud.map_or(rgb(0x6d4a52), |v| COLORS[v.1 % 6]);
        let ctx = p.ctx().clone();
        let part = |i: usize| {
            ctx.animate_value_with_time(
                Id::new(("ambient", i)),
                goal.to_array()[i] as f32,
                pace(&ctx, 0.7),
            ) as u8
        };
        let c = Color32::from_rgb(part(0), part(1), part(2));
        p.rect_filled(b, 0, rgb(0x120e12));
        light(
            p,
            pos2(b.center().x, b.top() + b.height() * 0.62),
            vec2(b.width() * 0.7, b.height() * 0.62),
            c,
            0.2,
        );
    }

    pub fn call(&mut self, ui: &mut Ui, l: &Plan) {
        let p = ui.painter().clone();
        self.ambient(&p, l.full);
        match (self.m.stage, self.m.focus) {
            (Stage::Solo, Some(id)) => self.solo(ui, l, id),
            (Stage::Grid, _) => self.grid(ui, l),
            _ => self.shown = None,
        }
        self.crew(ui, l);
        self.controls(ui, l);
    }

    fn solo(&mut self, ui: &mut Ui, l: &Plan, id: u64) {
        let now = self.previous;
        let p = ui.painter().clone();
        let full = l.full;
        let using = self.m.guest == Guest::Using;
        let docked = using || self.pinned && !self.full && full.width() >= NARROW;
        if self.shown != Some(id) {
            self.under = self.shown.map(|old| (old, now));
            self.shown = Some(id);
        }
        let size = self.shape(id);
        let place = |size: Vec2| {
            if docked {
                let area = Rect::from_min_max(
                    pos2(l.goal.left() + 20., full.top() + 62.),
                    pos2(l.goal.right() - 20., full.bottom() - BASE),
                );
                contain(size, area)
            } else {
                let s = (full.width() / size.x).min(full.height() / size.y);
                let w = size.x * s;
                // Whatever does not fit goes behind the sidebar.
                let x = (l.goal.center().x - w / 2.).min(full.right() - w);
                Rect::from_min_size(pos2(x, full.top()), size * s)
            }
        };
        if !docked && let Some(tex) = self.bridge.screen(id).and_then(|s| s.haze.as_ref()) {
            picture(&p, tex.id(), full, r(0., 0., 1., 1.), 0., white(0.42));
        }
        if let Some((old, at)) = self.under {
            if now - at < motion::GLIDE && self.m.on_air.contains(&old) {
                let b = place(self.shape(old));
                self.screen(&p, old, b, if docked { 18. } else { 0. });
            } else {
                self.under = None;
            }
        }
        let goal = place(size);
        let b = self.motion.rect(Id::new(("screen", id)), goal, now);
        let rest = if docked { 18. } else { 0. };
        let near = ((b.width() / goal.width() - 0.6) / 0.4).clamp(0., 1.);
        let rad = 15. + (rest - 15.) * near;
        // Under every other control, so it only answers on the picture itself.
        if !using {
            let res = ui.interact(b, Id::new("picture"), Sense::click());
            if res.double_clicked() {
                self.fullscreen(ui.ctx());
            }
        }
        let shown = self.screen(&p, id, b, rad);
        if docked {
            card(&p, b, rad as u8, CLEAR, white(0.1));
            if using {
                p.rect_stroke(
                    b.expand(4.),
                    rad + 4.,
                    Stroke::new(2.5f32, MINT),
                    StrokeKind::Inside,
                );
                if b == goal {
                    self.bridge.forward(ui, b);
                }
            }
        } else {
            let t = 1. - 0.75 * l.quiet;
            shade(&p, full, 0., |y| {
                let ink = rgb(0x0c080c);
                alpha(
                    ink,
                    t * if y < 0.17 {
                        0.78 * (1. - y / 0.17)
                    } else if y < 0.56 {
                        0.
                    } else if y < 0.8 {
                        0.7 * (y - 0.56) / 0.24
                    } else {
                        0.7 + 0.25 * (y - 0.8) / 0.2
                    },
                )
            });
        }
        if !shown {
            self.waiting(ui, id, l.goal.intersect(full), 1.);
        }
        if l.quiet > 0.95 && ui.input(|i| i.focused) {
            return;
        }
        self.watching(ui, l, id, docked);
    }

    /// Who is on air on one side, sound and control on the other.
    fn watching(&mut self, ui: &mut Ui, l: &Plan, id: u64, docked: bool) {
        let mut ui = ui.new_child(UiBuilder::new().max_rect(l.full).id_salt("watching"));
        ui.multiply_opacity(1. - l.quiet);
        let ui = &mut ui;
        let p = ui.painter().clone();
        let free = l.free;
        let base = l.full.bottom();
        let empty = self.online.feed(id).is_none()
            && self.bridge.screen(id).is_none_or(|s| s.frame.is_none());
        if empty {
            return;
        }
        if !docked && l.full.height() > 600. {
            let who = self.m.person(id).cloned();
            if let Some(who) = who {
                let x = free.left() + 24.;
                let y = base - 173.;
                p.circle_filled(pos2(x + 19., y), 19., white(0.12));
                self.art.pilot(&p, x + 19., y, 34., who.avatar);
                let room = (free.width() - 400.).max(90.);
                fit(
                    &p,
                    x + 49.,
                    y - 10.,
                    room,
                    &format!("{} está transmitindo", who.name),
                    bold(15.5),
                    FG,
                );
                let detail = if self.m.real {
                    self.bridge.summary(id)
                } else {
                    format!("{}, 1080p a 60 fps", self.subject(id))
                };
                fit(
                    &p,
                    x + 49.,
                    y + 11.,
                    room,
                    &detail,
                    normal(14.),
                    rgb(0xd8cccb),
                );
            }
        }
        let y = base - 133.;
        let mut x = l.full.right() - 28.;
        let view_only = self.bridge.screen(id).is_some_and(|s| s.view_only);
        let (sym, label, kind, action) = match self.m.guest {
            _ if view_only => ("", "Só para assistir", Ghost, None),
            Guest::Idle => (ic::CURSOR, "Pedir controle", Primary, Some(Action::Ask)),
            Guest::Asked(_) => (ic::HOURGLASS, "Pedido enviado", Quiet, None),
            Guest::Granted => (ic::CURSOR, "Usar controle", Good, Some(Action::Use)),
            Guest::Using => (ic::PAUSE, "Pausar controle", Quiet, Some(Action::Use)),
        };
        if view_only {
            let w = width(&p, label, normal(14.));
            right(&p, x, y, label, normal(14.), DIM);
            x -= w + 10.;
        } else {
            let w = btn_width(&p, sym, label) + 6.;
            let pressed = btn(ui, r(x - w, y - 21., w, 42.), "control", sym, label, kind);
            if pressed && let Some(a) = action {
                self.act(a);
            }
            x -= w + 8.;
        }
        if tool(
            ui,
            center(x - 20., y, 40., 40.),
            if self.full {
                "Sair da tela cheia"
            } else {
                "Tela cheia"
            },
            if self.full {
                ic::CORNERS_IN
            } else {
                ic::CORNERS_OUT
            },
            FG,
        ) {
            self.fullscreen(ui.ctx());
        }
        x -= 52.;
        if free.width() < 520. {
            return;
        }
        let mut volume = self.m.volume;
        let on = self.m.sound == Some(id) && volume > 0;
        range(
            ui,
            r(x - 96., y - 14., 92., 28.),
            "screen-volume",
            "Volume da transmissão",
            &mut volume,
        );
        if volume != self.m.volume {
            if self.m.sound != Some(id) {
                self.act(Action::Listen(id));
            }
            self.m.volume = volume;
        }
        let res = hit(
            ui,
            center(x - 122., y, 40., 40.),
            "screen-sound",
            if on { "Tirar o som" } else { "Ouvir" },
        );
        let b = wash(&p, &res, 12);
        let t = ease(ui.ctx(), res.id.with("on"), on, 0.2);
        swap(
            &p,
            b.center(),
            ic::SPEAKER_SLASH,
            ic::SPEAKER_HIGH,
            t,
            20.,
            ROSE,
            FG,
        );
        tip(&res, if on { "Tirar o som" } else { "Ouvir" });
        if res.clicked() {
            if self.m.volume == 0 {
                self.m.volume = 75;
            }
            self.act(Action::Listen(id));
        }
    }

    /// Before the first picture, or after the connection fails.
    fn waiting(&mut self, ui: &mut Ui, id: u64, b: Rect, scale: f32) {
        let Some(who) = self.m.person(id).cloned() else {
            return;
        };
        let p = ui.painter().clone();
        let c = b.center() - vec2(0., 40. * scale);
        let failure = self
            .bridge
            .screen(id)
            .map_or(String::new(), |s| s.failure.clone());
        light(
            &p,
            c + vec2(0., 52. * scale),
            vec2(70., 16.) * scale,
            COLORS[who.avatar % 6],
            0.5,
        );
        let bob = 3. * (self.clock * 1.7).sin();
        self.art
            .pilot(&p, c.x, c.y - 14. * scale + bob, 104. * scale, who.avatar);
        let w = b.width() - 40.;
        let line = if failure.is_empty() {
            format!("Abrindo a tela de {}", who.name)
        } else {
            failure.clone()
        };
        let f = bold(if scale < 1. { 14. } else { 18. });
        let used = width(&p, &line, f.clone()).min(w);
        let y = c.y + 84. * scale;
        fit(&p, c.x - used / 2., y, w, &line, f, FG);
        if failure.is_empty() {
            for k in 0..3 {
                let t = (self.clock * 3.4 - k as f32 * 0.7).sin() * 0.5 + 0.5;
                p.circle_filled(
                    pos2(c.x + (k as f32 - 1.) * 14., y + 28.),
                    3.,
                    white(0.25 + 0.6 * t),
                );
            }
        } else {
            let label = "Tentar de novo";
            let bw = btn_width(&p, "", label);
            if btn(
                ui,
                center(c.x, y + 40., bw, 40.),
                ("retry", id),
                "",
                label,
                Primary,
            ) {
                self.bridge.retry(id);
            }
        }
    }

    fn grid(&mut self, ui: &mut Ui, l: &Plan) {
        self.shown = None;
        let list = self.m.side_by_side();
        let small = l.full.height() < 600.;
        let area = Rect::from_min_max(
            pos2(l.goal.left() + 20., l.full.top() + 68.),
            pos2(
                l.goal.right() - 20.,
                l.full.bottom() - if small { 108. } else { 150. },
            ),
        );
        const GAP: f32 = 14.;
        let n = list.len();
        let (cols, w) = (1..=n)
            .map(|cols| {
                let rows = n.div_ceil(cols) as f32;
                let w = (area.width() - GAP * (cols - 1) as f32) / cols as f32;
                let h = (area.height() - GAP * (rows - 1.)) / rows;
                (cols, w.min(h * 16. / 9.))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((1, 100.));
        let h = w * 9. / 16.;
        let rows = n.div_ceil(cols);
        let top = area.center().y - (rows as f32 * (h + GAP) - GAP) / 2.;
        let p = ui.painter().clone();
        for (k, &id) in list.iter().enumerate() {
            let row = k / cols;
            let count = (n - row * cols).min(cols) as f32;
            let left = area.center().x - (count * (w + GAP) - GAP) / 2.;
            let goal = r(
                left + (k % cols) as f32 * (w + GAP),
                top + row as f32 * (h + GAP),
                w,
                h,
            );
            let Some(who) = self.m.person(id).cloned() else {
                continue;
            };
            let b = self
                .motion
                .rect(Id::new(("screen", id)), goal, self.previous);
            let res = hit_round(
                ui,
                b,
                ("cell", id),
                &format!("Ver só a tela de {}", who.name),
                22,
            );
            let color = COLORS[who.avatar % 6];
            p.rect_filled(b, 22, rgb(0x0b080b));
            let shape = contain(self.shape(id), b);
            let whole = (shape.width() - b.width()).abs() < 2.;
            let shown = self.screen(
                &p,
                id,
                if whole { b } else { shape },
                if whole { 22. } else { 0. },
            );
            if !shown {
                self.waiting(ui, id, b, (w / 560.).clamp(0.5, 0.9));
            } else {
                shade(&p, b, 22., |y| {
                    black(0.78 * ((y - 0.62) / 0.38).clamp(0., 1.))
                });
            }
            let talk = ease(
                ui.ctx(),
                Id::new(("cell-voice", id)),
                self.online.level(id) > 0.2,
                0.18,
            );
            card(&p, b, 22, CLEAR, white(0.1 + 0.14 * hover(&res)));
            p.rect_stroke(
                b,
                22,
                Stroke::new(3f32, alpha(color, talk)),
                StrokeKind::Inside,
            );
            if shown {
                let y = b.bottom() - 32.;
                self.art.pilot(&p, b.left() + 34., y, 38., who.avatar);
                let subject = self.subject(id);
                let two = !subject.is_empty();
                fit(
                    &p,
                    b.left() + 62.,
                    if two { y - 9. } else { y },
                    b.width() - 128.,
                    &who.name,
                    bold(15.5),
                    FG,
                );
                fit(
                    &p,
                    b.left() + 62.,
                    y + 10.,
                    b.width() - 128.,
                    &subject,
                    normal(13.5),
                    rgb(0xd8cccb),
                );
                let on = self.m.sound == Some(id);
                let label = if on { "Tirar o som" } else { "Ouvir esta tela" };
                let sound = hit_round(
                    ui,
                    center(b.right() - 34., y, 42., 42.),
                    ("cell-sound", id),
                    label,
                    13,
                );
                let t = ease(ui.ctx(), sound.id.with("on"), on, 0.2);
                let sb = press(&sound, sound.rect);
                p.rect_filled(sb, 13, white(0.2 * t.max(0.6 * hover(&sound))));
                swap(
                    &p,
                    sb.center(),
                    ic::SPEAKER_SLASH,
                    ic::SPEAKER_HIGH,
                    t,
                    20.,
                    rgb(0xc9bdbc),
                    FG,
                );
                tip(&sound, label);
                if sound.clicked() {
                    self.act(Action::Listen(id));
                    continue;
                }
            }
            if res.clicked() {
                self.act(Action::Watch(id));
            }
        }
    }

    /// Where the buttons rest and whether the main one shows its name.
    fn dock(&self, p: &Painter, l: &Plan) -> (Rect, f32) {
        let people = self.m.stage == Stage::People;
        let label = if self.m.live.is_some() {
            "Transmitindo"
        } else {
            "Transmitir"
        };
        let share = if l.goal.width() < 620. && !people || l.goal.width() < 440. {
            56.
        } else {
            width(p, label, bold(15.5)) + 70.
        };
        let w = 56. * 4. + share + 8. * 4.;
        let right = if people {
            l.goal.center().x + w / 2.
        } else {
            l.goal.right() - 28.
        };
        (r(right - w, l.full.bottom() - 92., w, 56.), share)
    }

    fn crew(&mut self, ui: &mut Ui, l: &Plan) {
        let now = self.previous;
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let stage = self.m.stage;
        let grand = stage == Stage::People;
        let people = self.m.people.clone();
        let n = people.len();
        let base = l.full.bottom();
        let (dock, _) = self.dock(&p, l);
        // A moment of silence between words does not move everybody.
        let mut talk = vec![false; n];
        for (t, who) in talk.iter_mut().zip(&people) {
            let last = self.heard.entry(who.id).or_insert(-9.);
            if self.online.level(who.id) > 0.2 {
                *last = now;
            }
            *t = now - *last < 0.7;
        }
        let mut goals = Vec::with_capacity(n);
        let mut hidden = 0;
        if grand {
            let area = Rect::from_min_max(
                pos2(l.goal.left() + 20., l.full.top() + 66.),
                pos2(l.goal.right() - 20., dock.top() - 14.),
            );
            let extra = if self.m.on_air.is_empty() { 56. } else { 112. };
            // The button under each screen needs its own width.
            let most = if self.m.on_air.is_empty() {
                n
            } else {
                n.min((area.width() / 116.) as usize).max(1)
            };
            let (cols, size) = (1..=most)
                .map(|cols| {
                    let rows = n.div_ceil(cols) as f32;
                    let w = area.width() / cols as f32 * 0.8;
                    (cols, w.min(area.height() / rows - extra).min(150.))
                })
                .fold(
                    (1, 0.),
                    |best: (usize, f32), v| {
                        if v.1 > best.1 + 0.5 { v } else { best }
                    },
                );
            let size = size.max(38.);
            let step = (area.width() / cols as f32).min(size * 1.5 + 34.);
            let rows = n.div_ceil(cols);
            let tall = size + extra;
            let top = area.center().y - tall * rows as f32 / 2.;
            for (k, speaking) in talk.iter().enumerate() {
                let row = k / cols;
                let count = (n - row * cols).min(cols) as f32;
                let x = area.center().x + ((k % cols) as f32 - (count - 1.) / 2.) * step;
                let grow = if *speaking { 1.22 } else { 1. };
                let foot = top + row as f32 * tall + size;
                goals.push(center(x, foot - size * grow / 2., size * grow, size * grow));
            }
        } else {
            let start = l.goal.left() + 22.;
            let room = dock.left() - 16. - start;
            let need: f32 = talk.iter().map(|t| if *t { 140. } else { 80. }).sum();
            let k = (room / need).min(1.);
            let (k, shown) = if k < 0.62 {
                (0.62, (room / 54.).floor().max(0.) as usize)
            } else {
                (k, n)
            };
            let shown = if shown < n {
                shown.saturating_sub(1)
            } else {
                n
            };
            hidden = n - shown;
            let mut x = start;
            for (i, t) in talk.iter().enumerate() {
                if i >= shown {
                    break;
                }
                let wide = if *t && hidden == 0 { 140. } else { 80. } * k;
                let size = if *t { 92. } else { 66. } * k.max(0.7);
                let cx = if *t && hidden == 0 {
                    x + 46. * k
                } else {
                    x + wide / 2.
                };
                goals.push(center(cx, base - 49. - size / 2., size, size));
                x += wide;
            }
            if hidden > 0 && room > 54. {
                let b = center(x + 24., base - 78., 44., 44.);
                let res = hit_round(ui, b, "more-people", "Ver todos", 22);
                p.rect_filled(b, 22, white(0.12 + 0.1 * hover(&res)));
                mid(
                    &p,
                    b.center().x,
                    b.center().y,
                    &format!("+{hidden}"),
                    bold(14.),
                    FG,
                );
                tip(&res, "Ver todos");
                if res.clicked() {
                    self.act(Action::Look(Stage::People));
                }
            }
        }
        let g = self
            .motion
            .value(Id::new("grand"), if grand { 1. } else { 0. }, now);
        for (k, goal) in goals.into_iter().enumerate() {
            let who = &people[k];
            let color = COLORS[who.avatar % 6];
            let on_air = self.m.on_air.contains(&who.id) || k == 0 && self.m.live.is_some();
            let b = self
                .motion
                .rect(Id::new(("crew", who.id)), goal, now)
                .translate(vec2(0., 48. * l.quiet));
            let c = b.center();
            let size = b.width();
            let spoke = ease(&ctx, Id::new(("talk", who.id)), talk[k], 0.25);
            let watch = on_air && k > 0;
            let me = k == 0;
            let name = if me { "Você" } else { who.name.as_str() };
            let res = watch.then(|| {
                let label = format!("Assistir à tela de {name}");
                (hit_round(ui, b, ("crew", who.id), &label, 24), label)
            });
            let lift = res.as_ref().map_or(0., |r| hover(&r.0));
            light(
                &p,
                pos2(c.x, b.bottom() + 12. * g),
                vec2(size * 0.52, size * 0.1),
                color,
                g * (0.34 + 0.4 * spoke),
            );
            let bob = g * 2.4 * (self.clock * 1.5 + k as f32 * 1.3).sin();
            self.art.pilot(
                &p,
                c.x,
                c.y + bob - 2. * lift,
                size * (1. + 0.04 * lift),
                who.avatar,
            );
            let show = 1. - l.quiet;
            if on_air {
                let s = 24. + 6. * g;
                let at = c + vec2(size * 0.36, bob - size * (0.36 - 0.08 * g));
                p.rect_filled(center(at.x, at.y, s + 6., s + 6.), 11, rgb(0x120e12));
                p.rect_filled(
                    center(at.x, at.y, s, s),
                    9,
                    if me { SUN } else { Color32::WHITE },
                );
                solid(&p, at.x, at.y, ic::SCREENCAST, s * 0.62, DARK);
            }
            if show > 0.02 {
                let y = b.bottom() + 17. + 25. * g - 48. * l.quiet;
                let f = bold(14. + 4. * g.round());
                let off = !self.online.mic_on(k);
                let room = if grand { size * 1.5 } else { 78. };
                let w = width(&p, name, f.clone()).min(room - if off { 20. } else { 0. });
                let x = c.x - (w + if off { 20. } else { 0. }) / 2.;
                fit(
                    &p,
                    x,
                    y,
                    w + 1.,
                    name,
                    f,
                    alpha(mix(rgb(0xe2d8d6), FG, spoke), show),
                );
                if off {
                    solid(
                        &p,
                        x + w + 12.,
                        y,
                        ic::MICROPHONE_SLASH,
                        15.,
                        alpha(ROSE, show),
                    );
                }
                if spoke > 0.02 && !off {
                    let level = self.online.level(who.id).max(0.3) * spoke;
                    let (wx, wy) = if grand {
                        (x + w + 24., y)
                    } else {
                        (b.right() + 16., c.y + 6.)
                    };
                    if grand || hidden == 0 {
                        wave(&p, wx, wy, color, self.clock, level, 0.9 + 0.1 * g);
                    }
                }
                if grand && watch && g > 0.9 {
                    let w = 104.;
                    if btn(
                        ui,
                        center(c.x, y + 40., w, 38.),
                        ("watch", who.id),
                        ic::PLAY,
                        "Assistir",
                        Primary,
                    ) {
                        self.act(Action::Watch(who.id));
                    }
                }
                if n == 1 && grand && g > 0.9 {
                    mid(
                        &p,
                        c.x,
                        y + 34.,
                        "Só você por aqui. Quem entrar aparece ao seu lado.",
                        normal(14.5),
                        DIM,
                    );
                    if self.online.can_invite(Page::Call)
                        && btn(
                            ui,
                            center(c.x, y + 78., 166., 42.),
                            "alone",
                            ic::USER_PLUS,
                            "Convidar amigos",
                            Quiet,
                        )
                    {
                        self.act(Action::Open(Panel::Invite));
                    }
                }
            }
            if let Some((res, label)) = res {
                if !grand {
                    tip(&res, &label);
                }
                if res.clicked() {
                    self.act(Action::Watch(who.id));
                }
            }
        }
    }

    fn controls(&mut self, ui: &mut Ui, l: &Plan) {
        if l.quiet > 0.95 {
            return;
        }
        let mut ui = ui.new_child(UiBuilder::new().max_rect(l.full).id_salt("controls"));
        ui.multiply_opacity(1. - l.quiet);
        let ui = &mut ui;
        let p = ui.painter().clone();
        let (goal, share) = self.dock(&p, l);
        let now = self.previous;
        let b = self
            .motion
            .rect(Id::new("dock"), goal, now)
            .translate(vec2(0., 30. * l.quiet));
        let y = b.center().y;
        let mut x = b.left();
        let mic = self.online.mic;
        let muted = self.online.muted;
        let level = self.online.level(self.m.people[0].id);
        let round = |ui: &mut Ui,
                     x: f32,
                     key: &str,
                     label: &str,
                     off: &str,
                     on: &str,
                     state: bool,
                     alarm: bool| {
            let cell = r(x, b.top(), 56., 56.);
            let res = hit_round(ui, cell, key, label, 28);
            let t = ease(ui.ctx(), res.id.with("on"), state, 0.2);
            let cell = press(&res, cell);
            let calm = white(0.14 + 0.09 * hover(&res));
            let warn = mix(rgb(0xffd9d6), Color32::WHITE, hover(&res));
            ui.painter()
                .rect_filled(cell, 28, if alarm { mix(warn, calm, t) } else { calm });
            swap(
                ui.painter(),
                cell.center(),
                off,
                on,
                t,
                23.,
                if alarm { rgb(0xa3182b) } else { FG },
                FG,
            );
            tip(&res, label);
            res.clicked()
        };
        if round(
            ui,
            x,
            "mic",
            if mic {
                "Desligar microfone  (Ctrl+M)"
            } else {
                "Ligar microfone"
            },
            ic::MICROPHONE_SLASH,
            ic::MICROPHONE,
            mic,
            true,
        ) {
            self.act(Action::Mic);
        }
        if mic && level > 0.05 {
            p.circle_stroke(
                pos2(x + 28., y),
                30. + 2.5 * level,
                Stroke::new(2f32, alpha(MINT, 0.3 + 0.7 * level)),
            );
        }
        x += 64.;
        if round(
            ui,
            x,
            "listen",
            if muted {
                "Voltar a ouvir"
            } else {
                "Parar de ouvir  (Ctrl+D)"
            },
            ic::SPEAKER_SLASH,
            ic::HEADPHONES,
            !muted,
            true,
        ) {
            self.act(Action::Mute);
        }
        x += 64.;
        let live = self.m.live.is_some();
        let label = if live { "Transmitindo" } else { "Transmitir" };
        let at = r(x, b.top(), share, 56.);
        if btn(
            ui,
            at,
            "share",
            ic::SCREENCAST,
            label,
            if live { Warm } else { Primary },
        ) {
            self.act(Action::Open(if live {
                Panel::Controls
            } else {
                Panel::Source
            }));
        }
        x += share + 8.;
        if round(
            ui,
            x,
            "more",
            "Mais opções",
            ic::DOTS_THREE,
            ic::DOTS_THREE,
            true,
            false,
        ) {
            self.menu = true;
        }
        self.anchor = pos2(x + 28., b.top());
        x += 64.;
        let cell = r(x, b.top(), 56., 56.);
        let res = hit_round(ui, cell, "leave", "Sair da sala", 28);
        let cell = press(&res, cell);
        p.rect_filled(cell, 28, mix(RED, rgb(0xf04c60), hover(&res)));
        solid(
            &p,
            cell.center().x,
            y,
            ic::PHONE_DISCONNECT,
            24.,
            Color32::WHITE,
        );
        tip(&res, "Sair da sala");
        if res.clicked() {
            self.hang_up();
        }
    }

    pub fn hang_up(&mut self) {
        self.act(if self.m.live.is_some() {
            Action::Open(Panel::Leave)
        } else {
            Action::Disconnect
        });
    }

    /// Everything that is not needed every minute.
    pub fn more(&mut self, ctx: &Context) {
        if !self.menu {
            return;
        }
        enum Pick {
            Do(Action),
            Side,
            Full,
        }
        let live = self.m.live.is_some();
        let mut rows = vec![];
        if self.online.can_invite(Page::Call) {
            rows.push((
                ic::USER_PLUS,
                "Convidar amigos",
                "",
                Pick::Do(Action::Open(Panel::Invite)),
            ));
        }
        if live {
            rows.push((
                ic::EYE,
                "Quem está assistindo",
                "",
                Pick::Do(Action::Open(Panel::Controls)),
            ));
            rows.push((
                ic::FADERS,
                "Som da transmissão",
                "",
                Pick::Do(Action::Open(Panel::Mixer)),
            ));
        }
        rows.push((
            ic::CELL_SIGNAL_FULL,
            "Conexão",
            "",
            Pick::Do(Action::Open(Panel::Link)),
        ));
        rows.push((
            ic::SIDEBAR_SIMPLE,
            if self.side_on(ctx.content_rect().width()) {
                "Esconder barra lateral"
            } else {
                "Mostrar barra lateral"
            },
            "Ctrl+B",
            Pick::Side,
        ));
        rows.push((ic::CORNERS_OUT, "Tela cheia", "F11", Pick::Full));
        rows.push((
            ic::GEAR_SIX,
            "Configurações",
            "Ctrl+,",
            Pick::Do(Action::Open(Panel::Settings(Tab::Sound))),
        ));
        let screen = ctx.content_rect();
        let size = vec2(264., rows.len() as f32 * 42. + 16.);
        let at = pos2(
            (self.anchor.x - size.x / 2.).clamp(12., (screen.right() - size.x - 12.).max(12.)),
            (self.anchor.y - size.y - 12.).max(12.),
        );
        // Everything behind the menu waits. A press there only closes it.
        let veil = Area::new(Id::new("menu-veil"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_response(screen.size(), Sense::click())
            })
            .inner;
        let t = ease(ctx, Id::new("menu-open"), true, 0.14);
        let b = Rect::from_min_size(at + vec2(0., 8. * (1. - t)), size);
        let mut chosen = None;
        Area::new(Id::new("menu"))
            .order(Order::Foreground)
            .fixed_pos(b.min)
            .show(ctx, |ui| {
                ui.multiply_opacity(t);
                ui.allocate_space(size);
                let p = ui.painter().clone();
                shadow(&p, b, 20, 1.);
                card(&p, b, 20, POP, white(0.09));
                for (k, (sym, label, keys, pick)) in rows.into_iter().enumerate() {
                    let row = r(
                        b.left() + 8.,
                        b.top() + 8. + 42. * k as f32,
                        size.x - 16.,
                        42.,
                    );
                    let res = hit(ui, row, ("menu", k), label);
                    let row = wash(&p, &res, 12);
                    let y = row.center().y;
                    icon(&p, row.left() + 21., y, sym, 19., mix(DIM, FG, hover(&res)));
                    text(&p, row.left() + 42., y, label, bold(14.), FG);
                    right(&p, row.right() - 12., y, keys, normal(12.5), HINT);
                    if res.clicked() {
                        chosen = Some(pick);
                    }
                }
            });
        if veil.clicked() || veil.secondary_clicked() {
            self.menu = false;
        }
        if let Some(pick) = chosen {
            self.menu = false;
            match pick {
                Pick::Do(a) => self.act(a),
                Pick::Side => self.toggle_side(screen.width()),
                Pick::Full => self.fullscreen(ctx),
            }
        }
        if !self.menu {
            ctx.animate_bool_with_time(Id::new("menu-open"), false, 0.);
        }
    }

    /// Someone wants the mouse or the keyboard of this PC.
    pub fn request(&mut self, ctx: &Context) {
        let Some(ask) = self.bridge.ask.clone() else {
            return;
        };
        if self.m.panel.is_some() {
            return;
        }
        let screen = ctx.content_rect();
        let w = (screen.width() - 32.).min(436.);
        let h = if ask.busy { 128. } else { 186. };
        let b = r(screen.center().x - w / 2., screen.top() + 74., w, h);
        let mut answer = None;
        Area::new(Id::new("request"))
            .order(Order::Foreground)
            .fixed_pos(b.min)
            .show(ctx, |ui| {
                ui.allocate_space(b.size());
                let p = ui.painter().clone();
                shadow(&p, b, 24, 1.);
                card(&p, b, 24, POP, white(0.12));
                let who = self.m.people.iter().find(|p| p.name == ask.name);
                let y = b.top() + 42.;
                match who {
                    Some(who) => self.art.pilot(&p, b.left() + 44., y, 50., who.avatar),
                    None => solid(&p, b.left() + 44., y, ic::USER_CIRCLE, 40., DIM),
                }
                let x = b.left() + 80.;
                fit(
                    &p,
                    x,
                    y - 11.,
                    w - 100.,
                    &format!("{} quer controlar este PC", ask.name),
                    bold(16.),
                    FG,
                );
                fit(
                    &p,
                    x,
                    y + 12.,
                    w - 100.,
                    &if ask.busy {
                        "Outra pessoa está no controle agora.".to_string()
                    } else if ask.code.is_empty() {
                        "Só aceite se vocês combinaram.".into()
                    } else {
                        format!("Confira por voz o código {}", ask.code)
                    },
                    normal(14.),
                    DIM,
                );
                // The identity in the button keeps a click from reaching
                // whoever asks next.
                let ready = ask.armed();
                let y = b.top() + 82.;
                let half = (w - 40.) / 2.;
                let none = Rights::default();
                if ask.busy {
                    if btn(
                        ui,
                        r(b.right() - 116., y, 100., 38.),
                        ("ask-no", ask.id),
                        "",
                        "Recusar",
                        Quiet,
                    ) {
                        answer = Some(none);
                    }
                    return;
                }
                ui.add_enabled_ui(ready, |ui| {
                    let all = Rights {
                        mouse: true,
                        keys: true,
                    };
                    if btn(
                        ui,
                        r(b.left() + 16., y, half, 42.),
                        ("ask-all", ask.id),
                        "",
                        "Mouse e teclado",
                        Primary,
                    ) {
                        answer = Some(all);
                    }
                    if btn(
                        ui,
                        r(b.left() + 24. + half, y, half, 42.),
                        ("ask-mouse", ask.id),
                        "",
                        "Só o mouse",
                        Quiet,
                    ) {
                        answer = Some(Rights { keys: false, ..all });
                    }
                });
                if btn(
                    ui,
                    r(b.left() + 16., y + 48., w - 32., 40.),
                    ("ask-no", ask.id),
                    "",
                    "Recusar",
                    Ghost,
                ) {
                    answer = Some(none);
                }
            });
        if !ask.armed() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(rights) = answer {
            self.bridge.answer(&mut self.m, ask.id, rights);
            if rights.any() {
                self.m
                    .notify(format!("{} pode controlar. F8 retira tudo.", ask.name));
            }
        }
    }
}
