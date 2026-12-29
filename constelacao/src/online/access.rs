use super::*;

impl Online {
    pub(crate) fn signed_in(&self) -> bool {
        self.view.is_some()
    }
    fn mode(&mut self, signup: bool, confirm: bool, private: bool) {
        self.signup = signup;
        self.verifying = confirm;
        self.private = private;
        self.show_password = false;
        self.password.clear();
        self.code.clear();
        self.error.clear();
    }
    fn submit(&mut self) {
        let address = self.email.trim();
        if !address.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && domain.contains('.')
                && domain.split('.').all(|part| !part.is_empty())
                && !domain.contains('@')
                && !address.contains(char::is_whitespace)
        }) {
            self.error = "Digite um e-mail válido.".into();
            return;
        }
        if self.verifying {
            if self.code.trim().is_empty() {
                self.error = "Informe o código que chegou por e-mail.".into();
                return;
            }
            let code = std::mem::take(&mut self.code);
            self.authenticate(hub::LoginAction::Confirm(code));
            return;
        }
        if self.signup
            && let Err(e) = hub::validate_profile(&self.name, "", self.avatar)
        {
            self.error = e.to_string();
            return;
        }
        if self.password.is_empty() || (self.signup && self.password.chars().count() < 8) {
            self.error = if self.signup {
                "Use pelo menos 8 caracteres na senha."
            } else {
                "Digite sua senha."
            }
            .into();
            return;
        }
        let profile = self
            .signup
            .then(|| (self.name.trim().to_owned(), self.avatar));
        self.show_password = false;
        let password = std::mem::take(&mut self.password);
        self.authenticate(hub::LoginAction::Password(password, profile));
    }

    pub(super) fn form(&mut self, ui: &mut Ui, art: &Art) {
        let p = ui.painter().clone();
        let w = ui.available_width();
        let signup = self.signup;
        let confirm = self.verifying;
        let private = self.private;
        let (title, subtitle) = if private {
            ("Servidor privado", "Entre com o código que você recebeu.")
        } else if confirm {
            (
                "Confira seu e-mail",
                "Enviamos um código para confirmar a conta.",
            )
        } else if signup {
            ("Crie sua conta", "Escolha como seus amigos vão ver você.")
        } else {
            ("Entrar no Telei", "Sua turma já pode estar numa sala.")
        };
        let (_, hdr) = ui.allocate_space(vec2(w, 76.));
        fit(&p, hdr.left(), hdr.top() + 16., w, title, bold(27.), FG);
        fit(
            &p,
            hdr.left(),
            hdr.top() + 47.,
            w,
            subtitle,
            normal(15.),
            DIM,
        );
        if !self.error.is_empty() {
            Frame::new()
                .fill(alpha(RED, 0.2))
                .inner_margin(13)
                .corner_radius(14)
                .show(ui, |u| {
                    u.set_min_width((w - 26.).max(1.));
                    u.label(RichText::new(&self.error).font(normal(14.)));
                });
            ui.add_space(14.);
        }
        if self.client.is_some() {
            let (_, row) = ui.allocate_space(vec2(w, 65.));
            ui.place(
                center(row.left() + 14., row.center().y, 24., 24.),
                Spinner::new().color(FG),
            );
            text(
                &p,
                row.left() + 42.,
                row.center().y,
                if self.client.as_ref().unwrap().status() == Status::Retrying {
                    "Reconectando"
                } else if self.restoring {
                    "Entrando na sua conta"
                } else {
                    "Conectando"
                },
                bold(16.),
                FG,
            );
            if link(ui, "Cancelar", "cancel") {
                if !self.restoring
                    && let Some(client) = &self.client
                    && self.remember
                    && let Err(e) = client.cancel_login()
                {
                    self.error = e.to_string();
                    return;
                }
                self.client = None;
                self.restoring = false;
                self.saved_available = hub::Client::has_saved_session();
                self.error.clear();
            }
            return;
        }
        if private {
            self.private_login(ui, art);
            ui.add_space(10.);
            if link(ui, "Voltar para a conta Telei", "back") {
                self.mode(false, false, false);
            }
            return;
        }
        if self.saved_available && !signup && !confirm {
            if link(ui, "Tentar entrar com a sessão salva", "retry-session") {
                self.restore();
                return;
            }
            if link(ui, "Esquecer a sessão salva neste PC", "forget-session") {
                match hub::Client::clear_offline_session() {
                    Ok(()) => {
                        self.saved_available = false;
                        self.remember = false;
                        self.error.clear();
                    }
                    Err(e) => self.error = e.to_string(),
                }
            }
            ui.add_space(6.);
        }
        if signup {
            avatars(ui, art, &mut self.avatar);
            ui.add_space(6.);
            entry(ui, "Nome público", "Seu nome", &mut self.name, 24, false);
        }
        entry(
            ui,
            "E-mail",
            "voce@exemplo.com",
            &mut self.email,
            254,
            false,
        );
        let submit = if confirm {
            entry(ui, "Código", "O código do e-mail", &mut self.code, 12, true).0
        } else {
            let (enter, toggle) = entry(
                ui,
                "Senha",
                if signup {
                    "Pelo menos 8 caracteres"
                } else {
                    "Sua senha"
                },
                &mut self.password,
                512,
                !self.show_password,
            );
            if toggle {
                self.show_password ^= true;
            }
            enter
        };
        let (_, row) = ui.allocate_space(vec2(w, 44.));
        let label = "Continuar conectado neste PC";
        text(&p, row.left(), row.center().y, label, normal(15.), FG);
        if switch(ui, row.right() - 23., row.center().y, label, self.remember) {
            self.remember ^= true;
        }
        ui.add_space(12.);
        let (_, cta) = ui.allocate_space(vec2(w, 50.));
        if btn(
            ui,
            cta,
            "submit",
            "",
            if confirm {
                "Confirmar e entrar"
            } else if signup {
                "Criar conta"
            } else {
                "Entrar"
            },
            Primary,
        ) || submit
        {
            self.submit();
        }
        ui.add_space(8.);
        if confirm {
            let wait = self.cooldown(Instant::now());
            if wait == 0 {
                if link(ui, "Enviar outro código", "resend") {
                    self.code.clear();
                    self.authenticate(hub::LoginAction::Resend);
                }
            } else {
                let (_, b) = ui.allocate_space(vec2(w, 38.));
                mid(
                    &p,
                    b.center().x,
                    b.center().y,
                    &format!("Outro código em {wait} s"),
                    normal(14.),
                    DIM,
                );
            }
            if link(ui, "Entrar com senha", "signin") {
                self.mode(false, false, false);
            }
        } else if signup {
            if link(ui, "Já tenho conta", "signup") {
                self.mode(false, false, false);
            }
        } else {
            if link(ui, "Criar conta", "signup") {
                self.mode(true, false, false);
            }
            let (_, row) = ui.allocate_space(vec2(w, 54.));
            line(&p, row.left(), row.top() + 5., w);
            for (i, label) in ["Já tenho um código", "Servidor privado"]
                .into_iter()
                .enumerate()
            {
                let half = w / 2.;
                let b = r(row.left() + i as f32 * half, row.top() + 13., half, 40.);
                let res = hit(ui, b, ("other", i), label);
                let b = wash(&p, &res, 12);
                mid(
                    &p,
                    b.center().x,
                    b.center().y,
                    label,
                    normal(14.),
                    mix(DIM, FG, hover(&res)),
                );
                if res.clicked() {
                    self.mode(false, i == 0, i == 1);
                }
            }
        }
    }
}

/// A labelled field. Returns whether Enter was pressed and the eye clicked.
pub(super) fn entry(
    ui: &mut Ui,
    label: &str,
    hint: &str,
    value: &mut String,
    limit: usize,
    secret: bool,
) -> (bool, bool) {
    let p = ui.painter().clone();
    let (_, a) = ui.allocate_space(vec2(ui.available_width(), 84.));
    text(&p, a.left() + 2., a.top() + 9., label, bold(14.), FG);
    let b = r(a.left(), a.top() + 24., a.width(), 48.);
    let id = ui.make_persistent_id(("access", label));
    let focus = ui.memory(|m| m.has_focus(id));
    let t = ease(ui.ctx(), id.with("focus"), focus, 0.15);
    p.rect_filled(b, 14, white(0.08 + 0.03 * t));
    p.rect_stroke(
        b,
        14,
        Stroke::new(1.5f32, alpha(FOCUS, t)),
        StrokeKind::Inside,
    );
    let password = limit == 512;
    let inner = b
        .shrink2(vec2(16., 8.))
        .with_max_x(b.right() - if password { 48. } else { 16. });
    let edit = ui.place(
        inner,
        text_field(value, hint)
            .id(id)
            .frame(false)
            .password(secret)
            .font(normal(15.))
            .char_limit(limit)
            .desired_width(inner.width())
            .vertical_align(Align::Center),
    );
    let reveal = password
        && tool(
            ui,
            center(b.right() - 24., b.center().y, 36., 36.),
            if secret {
                "Mostrar senha"
            } else {
                "Ocultar senha"
            },
            if secret { ic::EYE } else { ic::EYE_SLASH },
            DIM,
        );
    if !reveal
        && ui.input(|i| {
            i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|pt| b.contains(pt))
        })
        && ui.rect_contains_pointer(b)
    {
        edit.request_focus();
    }
    (
        edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)),
        reveal,
    )
}
fn link(ui: &mut Ui, label: &str, key: &str) -> bool {
    let (_, row) = ui.allocate_space(vec2(ui.available_width(), 40.));
    let w = width(ui.painter(), label, bold(14.5)) + 28.;
    let res = hit(
        ui,
        center(row.center().x, row.center().y, w, 38.),
        key,
        label,
    );
    let b = wash(ui.painter(), &res, 12);
    mid(
        ui.painter(),
        b.center().x,
        b.center().y,
        label,
        bold(14.5),
        FG,
    );
    res.clicked()
}

impl App {
    /// The first thing anyone sees. A world, a face and one form.
    pub(crate) fn access_page(&mut self, ui: &mut Ui) {
        let b = ui.max_rect();
        let p = ui.painter().clone();
        let who = if self.online.verifying {
            4
        } else {
            self.online.avatar
        };
        self.sky.panorama(&p, b, [3, 1, 2, 0, 4, 5][who], 0., false);
        shade(&p, b, 0., |y| black(0.2 + 0.5 * y * y));
        self.drag(ui, b);
        mark(&p, b.left() + 32., b.top() + 36., 0.8);
        text(&p, b.left() + 76., b.top() + 36., "Telei", bold(20.), FG);
        let wide = b.width() >= 940.;
        let w = (b.width() - 40.).min(420.);
        let x = if wide {
            b.right() - w - (b.width() * 0.07).min(110.)
        } else {
            b.center().x - w / 2.
        };
        if wide {
            let c = pos2((b.left() + x) / 2., b.center().y - 20.);
            let size = (x - b.left()).min(b.height()) * 0.44;
            let bob = 6. * (self.clock * 1.2).sin();
            light(
                &p,
                c + vec2(0., size * 0.56),
                vec2(size * 0.52, size * 0.1),
                COLORS[who],
                0.55,
            );
            self.art.pilot(&p, c.x, c.y + bob, size, who);
            mid(
                &p,
                c.x,
                c.y + size * 0.5 + 84.,
                "Sua turma na mesma sala.",
                bold((size * 0.105).clamp(22., 36.)),
                FG,
            );
        }
        let limit = b.height() - 72. - 20.;
        let h = (self.form_height + 60.).min(limit);
        let top = (b.center().y - h / 2.).max(b.top() + 68.);
        let surface = r(x, top, w, h);
        shadow(&p, surface, 30, 1.);
        card(&p, surface, 30, alpha(SIDE, 0.96), white(0.1));
        // An old version may be the very reason someone cannot enter.
        if self.update_room() > 0. && (wide || surface.bottom() + 76. < b.bottom()) {
            let at = if wide { b.left() + 28. } else { x };
            self.update_notice(ui, r(at, b.bottom() - 72., 264., 52.));
        }
        let mode = (
            self.online.signup,
            self.online.verifying,
            self.online.private,
        );
        let inner = surface.shrink2(vec2(30., 30.));
        let mut u = ui.new_child(UiBuilder::new().max_rect(inner).id_salt("access"));
        u.set_clip_rect(surface.shrink2(vec2(20., 14.)).intersect(ui.clip_rect()));
        let shown = ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt(mode)
            .show(&mut u, |u| {
                u.set_max_width(inner.width());
                self.online.form(u, &self.art);
            });
        if (shown.content_size.y - self.form_height).abs() > 0.5 {
            self.form_height = shown.content_size.y;
            ui.ctx().request_repaint();
        }
        self.frame_controls(ui, b, 1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_forms_never_start_a_network_request() {
        let mut session = Online::default();
        for invalid in [
            "",
            "x",
            "@example.net",
            "nome@.",
            "a b@site.net",
            "nome@email..net",
        ] {
            session.email = invalid.into();
            session.submit();
            assert!(session.error.contains("e-mail") && session.client.is_none());
        }
        session.email = "user@example.invalid".into();
        session.submit();
        assert!(session.error.contains("senha") && session.client.is_none());
        session.mode(true, false, false);
        session.name = "Davi".into();
        session.password = "1234".into();
        session.show_password = true;
        session.submit();
        assert!(session.error.contains("8 caracteres") && session.client.is_none());
        session.mode(false, true, false);
        assert!(session.password.is_empty() && !session.show_password);
        session.submit();
        assert!(session.error.contains("código") && session.client.is_none());
    }
}
