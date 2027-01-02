//! The room. Whoever is on air fills the window and people stay below.
use super::*;
use shell::Plan;

/// Height kept free under a picture that must not be covered.
const BASE: f32 = 166.;

impl App {
    pub fn subject(&self, id: u64) -> String {
        if self.m.mine(id) {
            return self.source();
        }
        self.online
            .feed(id)
            .map_or_else(String::new, |f| f.0.to_owned())
    }
    /// Draws the latest picture of a screen. False when none arrived yet.
    pub fn screen(&mut self, p: &Painter, id: u64, b: Rect, rad: f32) -> bool {
        if self.m.mine(id) {
            if self.m.veiled {
                return false;
            }
            if !self.m.real {
                let world = SOURCES[self.m.studio.source.min(3)].3;
                self.sky.panorama(p, b, world, rad, false);
                return true;
            }
            let Some(tex) = &self.bridge.frame else {
                return false;
            };
            let uv = cover(tex.size_vec2(), b);
            picture(p, tex.id(), b, uv, rad, Color32::WHITE);
            return true;
        }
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
    /// The blurred light of a screen, which outlives its last picture.
    pub fn mist(&self, id: u64) -> Option<TextureId> {
        if self.m.mine(id) {
            let haze = self.bridge.haze.as_ref().filter(|_| !self.m.veiled);
            return haze.map(TextureHandle::id);
        }
        let screen = self.bridge.screen(id)?;
        screen.haze.as_ref().map(TextureHandle::id)
    }
    fn shape(&self, id: u64) -> Vec2 {
        if self.m.mine(id) {
            let frame = self.bridge.frame.as_ref();
            return frame.map_or(vec2(16., 9.), TextureHandle::size_vec2);
        }
        self.bridge
            .screen(id)
            .and_then(|s| {
                s.video_size
                    .or_else(|| s.frame.as_ref().map(TextureHandle::size_vec2))
            })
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
        // Opening it takes off from here, unless its frame was pressed.
        if !matches!(self.cmd, Some(Action::Watch(other)) if other == id) {
            self.motion.snap(Id::new(("screen", id)), b, self.previous);
        }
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
            triangle(&p, c, 14.5, alpha(DARK, t));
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
        // Beside an open sidebar the picture uses only what is left. Without
        // it, the picture is the window.
        let docked = using || l.beside();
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
                let b = contain(size, full);
                b.translate(vec2(0., full.top() - b.top()))
            }
        };
        if let Some(tex) = self.mist(id) {
            let t = if docked { 0.2 } else { 0.42 };
            picture(&p, tex, full, r(0., 0., 1., 1.), 0., white(t));
        }
        if let Some((old, at)) = self.under {
            let there = self.m.on_air.contains(&old) || self.m.mine(old);
            if now - at < motion::GLIDE && there {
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
        let color = self.m.person(id).map_or(DIM, |who| COLORS[who.avatar % 6]);
        if docked {
            shadow(&p, b, rad as u8, 0.7);
            p.rect_filled(b, rad as u8, mix(rgb(0x140e13), color, 0.07));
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
            let space = if docked { goal } else { full };
            self.waiting(ui, id, space, if space.height() < 330. { 0.7 } else { 1. });
        }
        if l.quiet > 0.95 && ui.input(|i| i.focused) {
            return;
        }
        self.watching(ui, l, id);
    }

    /// Whose screen it is on one side, what can be done with it on the other.
    fn watching(&mut self, ui: &mut Ui, l: &Plan, id: u64) {
        let mut ui = ui.new_child(UiBuilder::new().max_rect(l.full).id_salt("watching"));
        ui.multiply_opacity(1. - l.quiet);
        let ui = &mut ui;
        let mine = self.m.mine(id);
        let empty = !mine
            && self.online.feed(id).is_none()
            && self.bridge.screen(id).is_none_or(|s| !s.has_video());
        if empty {
            return;
        }
        let y = l.full.bottom() - 136.;
        let end = if mine {
            self.own_tools(ui, l, y)
        } else {
            self.guest_tools(ui, l, id, y)
        };
        let Some(who) = self.m.person(id).cloned() else {
            return;
        };
        let p = ui.painter().clone();
        let x = l.goal.left() + 24.;
        let room = end - 20. - x - 40.;
        if room < 70. {
            return;
        }
        self.art.pilot(&p, x + 15., y, 34., who.avatar);
        let name = if mine { "Sua tela" } else { who.name.as_str() };
        let used = fit(&p, x + 40., y, room, name, bold(15.5), FG);
        let detail = if mine {
            self.sending()
        } else if self.m.real {
            self.bridge.summary(id)
        } else {
            format!("{}, 1080p a 60 fps", self.subject(id))
        };
        if room - used > 90. {
            let x = x + 40. + used + 11.;
            fit(
                &p,
                x,
                y,
                room - used - 11.,
                &detail,
                normal(14.),
                rgb(0xcabebd),
            );
        }
    }

    /// Returns where the free space ends.
    fn own_tools(&mut self, ui: &mut Ui, l: &Plan, y: f32) -> f32 {
        let p = ui.painter().clone();
        let mut x = l.full.right() - 28.;
        let w = btn_width(&p, ic::STOP, "Parar");
        let b = r(x - w, y - 20., w, 40.);
        if btn(ui, b, "own-end", ic::STOP, "Parar", Quiet) {
            self.act(Action::Stop);
        }
        x -= w + 8.;
        let n = self.m.audience();
        let label = if l.goal.width() < 620. {
            n.to_string()
        } else {
            format!("{n} assistindo")
        };
        let w = btn_width(&p, ic::EYE, &label);
        let b = r(x - w, y - 20., w, 40.);
        if btn(ui, b, "own-audience", ic::EYE, &label, Quiet) {
            self.act(Action::Open(Panel::Controls));
        }
        x -= w + 8.;
        let (sym, label) = if self.m.veiled {
            (ic::EYE, "Mostrar prévia")
        } else {
            (ic::EYE_SLASH, "Ocultar prévia")
        };
        if tool(ui, center(x - 20., y, 40., 40.), label, sym, FG) {
            self.act(Action::Veil);
        }
        x - 40.
    }

    fn guest_tools(&mut self, ui: &mut Ui, l: &Plan, id: u64, y: f32) -> f32 {
        let p = ui.painter().clone();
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
            let pressed = btn(ui, r(x - w, y - 20., w, 40.), "control", sym, label, kind);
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
        if l.free.width() < 520. {
            return x;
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
        x - 142.
    }

    /// My own picture while it is hidden or has not arrived.
    fn own_waiting(&mut self, ui: &mut Ui, b: Rect, scale: f32) {
        let p = ui.painter().clone();
        let c = b.center();
        if !self.m.veiled {
            mid(&p, c.x, c.y, "Abrindo sua prévia", bold(16.), DIM);
            return;
        }
        let y = c.y - 46. * scale;
        solid(&p, c.x, y, ic::EYE_SLASH, 34. * scale, DIM);
        let w = b.width() - 32.;
        let line = |y: f32, s: &str, f: FontId, ink: Color32| {
            let used = width(&p, s, f.clone()).min(w);
            fit(&p, c.x - used / 2., y, w, s, f, ink);
        };
        line(y + 36., "Prévia oculta", bold(16.), FG);
        line(
            y + 59.,
            "Quem está assistindo continua vendo sua tela",
            normal(14.),
            DIM,
        );
        let label = "Mostrar prévia";
        let w = btn_width(&p, "", label);
        if btn(ui, center(c.x, y + 98., w, 38.), "unveil", "", label, Quiet) {
            self.act(Action::Veil);
        }
    }

    /// Before the first picture, or after the connection fails.
    fn waiting(&mut self, ui: &mut Ui, id: u64, b: Rect, scale: f32) {
        if self.m.mine(id) {
            self.own_waiting(ui, b, scale);
            return;
        }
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
        let list = self.m.mosaic();
        let small = l.full.height() < 600.;
        let area = Rect::from_min_max(
            pos2(l.goal.left() + 20., l.full.top() + 68.),
            pos2(
                l.goal.right() - 20.,
                l.full.bottom() - if small { 108. } else { 150. },
            ),
        );
        let cells = tile::mosaic(area, list.len(), 14., (16. / 9., 16. / 9.), f32::INFINITY);
        let p = ui.painter().clone();
        for (&id, goal) in list.iter().zip(cells) {
            let w = goal.width();
            let mine = self.m.mine(id);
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
                &if mine {
                    "Ver só a sua tela".to_string()
                } else {
                    format!("Ver só a tela de {}", who.name)
                },
                22,
            );
            let color = COLORS[who.avatar % 6];
            let spoke = self.speaking(ui.ctx(), id);
            let loud = self.loudness(id) * spoke;
            tile::rim(&p, b, 22., color, spoke, loud, self.clock);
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
            card(
                &p,
                b,
                22,
                CLEAR,
                white((0.1 + 0.14 * hover(&res)) * (1. - spoke)),
            );
            if mine {
                tile::on_air(&p, b.left_top() + vec2(14., 14.), true, true);
                self.seen_by(&p, b.right() - 14., b.top() + 26.);
            }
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
                    if mine { "Sua tela" } else { &who.name },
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
                let corner = center(b.right() - 34., y, 42., 42.);
                if mine {
                    if tool(ui, corner, "Ocultar prévia", ic::EYE_SLASH, FG) {
                        self.act(Action::Veil);
                        continue;
                    }
                    if res.clicked() {
                        self.act(Action::Watch(id));
                    }
                    continue;
                }
                let on = self.m.sound == Some(id);
                let label = if on { "Tirar o som" } else { "Ouvir esta tela" };
                let sound = hit_round(ui, corner, ("cell-sound", id), label, 13);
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
    pub fn dock(&self, p: &Painter, l: &Plan) -> (Rect, f32) {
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
