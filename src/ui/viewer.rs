use super::*;
impl Studio {
    pub(super) fn viewer(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32) -> f32 {
        let p = ui.painter().clone();
        let width = (w - 76.).min(1450.);
        let left = x + (w - width) / 2.;
        let top = y + 92.;
        let Some(l) = self.session.clone() else {
            return self.join_form(ui, x, y, w, h);
        };
        let status = *l.status.lock().unwrap();
        let approved = matches!(status, Access::Allowed(_));
        let link = l.link.lock().unwrap().clone();
        text(
            &p,
            left,
            y + 47.,
            if approved {
                "Assistindo"
            } else {
                "Entrando na sala"
            },
            face(26.),
            WHITE,
        );
        if action(
            ui,
            rect(left + width - 124., y + 25., 124., 44.),
            "exit",
            ic::SIGN_OUT,
            "Sair",
            false,
        ) {
            self.stop(ui.ctx());
            return h - 74.;
        }
        let vh = (h - 264.).max(230.);
        let stage = rect(left, top, width, vh);
        if !approved || self.texture.is_none() {
            self.picture(ui, stage);
            let b = center(stage.center().x, stage.center().y, 384., 112.);
            card(&p, b, 16, Color32::from_black_alpha(215), EDGE);
            p.text(
                b.center() - vec2(0., 17.),
                Align2::CENTER_CENTER,
                if approved {
                    "Recebendo o primeiro quadro"
                } else {
                    &link
                },
                face(19.),
                WHITE,
            );
            let code = l.fingerprint.lock().unwrap().clone();
            let label = if code.is_empty() {
                "Preparando conexão segura…".into()
            } else {
                format!("Seu código    {code}")
            };
            p.text(
                b.center() + vec2(0., 19.),
                Align2::CENTER_CENTER,
                label,
                normal(14.),
                SOFT,
            );
            return h - 74.;
        }
        self.watch_video(ui, stage);
        let y = stage.bottom() + 41.;
        let mut v = l.volume.load(Ordering::Relaxed);
        let b = hit(
            ui,
            center(left + 15., y, 32., 34.),
            "mute",
            "Silenciar áudio",
        );
        if b.clicked() {
            v = if v == 0 { 100 } else { 0 };
        }
        glyph(
            &p,
            left + 15.,
            y,
            if v > 0 {
                ic::SPEAKER_HIGH
            } else {
                ic::SPEAKER_SLASH
            },
            22.,
            WHITE,
        );
        let audible = v > 0;
        gain(
            ui,
            rect(left + 41., y - 12., 105., 24.),
            "localgain",
            &mut v,
            0.,
            audible,
        );
        l.volume.store(v, Ordering::Relaxed);
        let btn = rect(left + width - 58., y - 21., 58., 42.);
        if action(ui, btn, "fullscreen", ic::CORNERS_OUT, "", false) {
            self.full = true;
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Fullscreen(true));
        }
        let btn = rect(btn.left() - 208., y - 21., 196., 42.);
        if let Access::Allowed(g) = status {
            if g.any() {
                if action(
                    ui,
                    btn,
                    "control",
                    ic::CURSOR_CLICK,
                    if self.control {
                        "Pausar controle"
                    } else {
                        "Usar controle"
                    },
                    false,
                ) {
                    self.control ^= true;
                    self.reset_input(&l, g);
                }
            } else {
                let pending = self
                    .asked
                    .is_some_and(|when| when.elapsed() < Duration::from_secs(20));
                if action(
                    ui,
                    btn,
                    "request",
                    ic::CURSOR_CLICK,
                    if pending {
                        "Pedido enviado"
                    } else {
                        "Pedir controle"
                    },
                    false,
                ) && !pending
                {
                    l.send(Command::Request);
                    self.asked = Some(Instant::now());
                }
            }
        }
        if width >= 740. {
            let stats = l.stats.lock().unwrap().clone();
            text(&p, left + 175., y - 10., link, face(13.), MINT);
            text(&p, left + 175., y + 11., stats, normal(13.), SOFT);
        }
        h - 74.
    }
    fn join_form(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32) -> f32 {
        let p = ui.painter().clone();
        let narrow = w < 940.;
        let width = (w - 84.).min(1310.);
        let left = x + (w - width) / 2.;
        let top = y + ((h - 74. - 488.) / 2.).max(36.);
        let form_width = if narrow { width } else { 428. };
        let r = rect(left + width - form_width, top, form_width, 488.);
        if !narrow {
            let canvas = rect(left, top, width - form_width - 26., 488.);
            let aspect = canvas.aspect_ratio() / (16. / 9.);
            let uv = Rect::from_center_size(
                pos2(0.55, 0.5),
                vec2(aspect.min(1.), (1. / aspect).min(1.)),
            );
            Image::new(&self.art)
                .uv(uv)
                .corner_radius(18)
                .paint_at(ui, canvas);
        }
        card(&p, r, 18, PANEL, EDGE);
        let x = r.left() + 32.;
        let width = r.width() - 64.;
        glyph(&p, x + 14., top + 50., ic::MONITOR_PLAY, 30., AMBER);
        text(
            &p,
            x,
            top + 103.,
            "Assistir à transmissão",
            face(25.),
            WHITE,
        );
        text(
            &p,
            x,
            top + 142.,
            "Use o convite que seu amigo enviou.",
            normal(15.),
            SOFT,
        );
        text(&p, x, top + 203., "Seu nome", face(14.), WHITE);
        text(&p, x, top + 297., "Convite", face(14.), WHITE);
        let mut enter = false;
        for (i, (hint, string, limit)) in [
            ("Como vão te reconhecer?", &mut self.name, 24),
            ("telei1-…", &mut self.ticket, 2056),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(x, top + 221. + 94. * i as f32, width, 50.);
            card(&p, b, 10, BG, EDGE);
            let field = ui.put(
                b.shrink2(vec2(14., 10.)),
                TextEdit::singleline(string)
                    .hint_text(hint)
                    .password(i == 1)
                    .char_limit(limit)
                    .frame(false)
                    .font(normal(15.))
                    .vertical_align(Align::Center),
            );
            enter |= field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if field.has_focus() {
                p.rect_stroke(b, 10, Stroke::new(1.0f32, AMBER), StrokeKind::Outside);
            }
        }
        if action(
            ui,
            rect(x, top + 398., width, 56.),
            "join",
            ic::SIGN_IN,
            "Entrar na sala",
            true,
        ) || enter
        {
            let name = self.name.trim();
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_alphanumeric() || " ._-".contains(c))
            {
                self.problem("Informe um nome de até 24 caracteres usando letras, números, espaços, ponto, hífen ou sublinhado.");
            } else {
                match Live::join(ui.ctx(), &self.ticket, name.to_owned()) {
                    Ok(l) => {
                        self.session = Some(l);
                    }
                    Err(e) => self.problem(e),
                }
            }
        }
        (r.bottom() - y + 28.).max(h - 74.)
    }

    fn reset_input(&mut self, l: &Live, g: Grant) {
        l.send(Command::Input(g.epoch, Action::Reset));
        self.modifiers = Modifiers::default();
    }
    pub(super) fn watch_video(&mut self, ui: &mut Ui, r: Rect) {
        let Some(l) = self.session.clone() else {
            return;
        };
        let p = ui.painter().clone();
        let frame = self.picture(ui, r);
        let Access::Allowed(g) = *l.status.lock().unwrap() else {
            return;
        };
        if g != self.prev {
            self.control = false;
            self.modifiers = Modifiers::default();
            self.asked = None;
            if g.any() {
                self.notify("Permissão recebida. Clique em Usar controle.");
            } else if self.prev.any() {
                self.notify("O anfitrião revogou o controle.");
            }
            self.prev = g;
        }
        if ui.input(|i| i.key_pressed(Key::Escape) || !i.focused) && (self.full || self.control) {
            self.reset_input(&l, g);
            self.control = false;
            if self.full {
                self.full = false;
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::Fullscreen(false));
            }
            return;
        }
        if self.full
            && !self.control
            && ui.input(|i| i.pointer.hover_pos().is_some_and(|v| v.y < 80.))
            && action(
                ui,
                rect(r.right() - 202., 18., 180., 42.),
                "exitfull",
                ic::CORNERS_IN,
                "Sair  ·  Esc",
                false,
            )
        {
            self.full = false;
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }
        if !self.control || !g.any() {
            return;
        }
        p.rect_stroke(frame, 6, Stroke::new(2.0f32, AMBER), StrokeKind::Inside);
        let label = match (g.mouse, g.keys) {
            (true, true) => "Mouse e teclado",
            (true, _) => "Mouse",
            _ => "Teclado",
        };
        if !self.full {
            right(
                &p,
                r.right() - 145.,
                r.top() - 45.,
                format!("{label}  ·  Esc para sair"),
                normal(13.),
                AMBER,
            );
        }
        let send = |a: Action| l.send(Command::Input(g.epoch, a));
        let coords = |p: Pos2| {
            let v = (p - frame.min) / frame.size();
            (
                (v.x.clamp(0., 1.) * 65535.) as u16,
                (v.y.clamp(0., 1.) * 65535.) as u16,
            )
        };
        let (events, mods, over) = ui.input(|i| {
            (
                i.events.clone(),
                i.modifiers,
                i.pointer.hover_pos().is_some_and(|p| frame.contains(p)),
            )
        });
        if g.keys {
            for (k, old, now) in [
                (16, self.modifiers.shift, mods.shift),
                (17, self.modifiers.ctrl, mods.ctrl),
                (18, self.modifiers.alt, mods.alt),
            ] {
                if old != now {
                    send(Action::Key(k, now));
                }
            }
            self.modifiers = mods;
        }
        for e in events {
            match e {
                Event::PointerMoved(pos) if g.mouse && frame.contains(pos) => {
                    let (x, y) = coords(pos);
                    send(Action::Move(x, y));
                }
                Event::PointerButton {
                    pos,
                    pressed,
                    button,
                    ..
                } if g.mouse && (!pressed || frame.contains(pos)) => {
                    let (x, y) = coords(pos);
                    let id = match button {
                        PointerButton::Primary => 0,
                        PointerButton::Secondary => 1,
                        PointerButton::Middle => 2,
                        _ => continue,
                    };
                    send(Action::Button(id, pressed, x, y));
                }
                Event::MouseWheel { delta, .. } if over && g.mouse => {
                    send(Action::Scroll((delta.y.signum() * 120.) as i16))
                }
                Event::Key { key, pressed, .. } if g.keys && key != Key::Escape => {
                    if let Some(k) = crate::control::virtual_key(key) {
                        send(Action::Key(k, pressed));
                    }
                }
                _ => (),
            }
        }
    }
}
