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
        let title_text = if private {
            "Servidor privado"
        } else if confirm {
            "Confira seu e-mail"
        } else if signup {
            "Crie sua conta"
        } else {
            "Entrar no Telei"
        };
        let subtitle = if private {
            "Conecte-se com o código do servidor."
        } else if confirm {
            "Digite o código de confirmação do cadastro."
        } else if signup {
            "Escolha como você aparece nos canais de voz."
        } else {
            "Entre para encontrar seus amigos."
        };
        let (_, hdr) = ui.allocate_space(vec2(w, 87.));
        title(&p, hdr.left() - 1., hdr.top() + 20., w, title_text, 36., FG);
        fit(
            &p,
            hdr.left(),
            hdr.top() + 58.,
            w,
            subtitle,
            normal(15.),
            SOFT,
        );
        if !self.error.is_empty() {
            Frame::new()
                .fill(alpha(ROSE, 0.085))
                .inner_margin(12)
                .corner_radius(11)
                .show(ui, |u| {
                    u.set_min_width((w - 24.).max(1.));
                    u.label(RichText::new(&self.error).color(ROSE).font(normal(14.)));
                });
            ui.add_space(12.);
        }
        if self.client.is_some() {
            let (_, row) = ui.allocate_space(vec2(w, 65.));
            ui.place(
                center(row.left() + 16., row.center().y, 24., 24.),
                Spinner::new().color(IRIS),
            );
            text(
                &p,
                row.left() + 44.,
                row.center().y,
                if self.client.as_ref().unwrap().status() == Status::Retrying {
                    "Reconectando…"
                } else if self.restoring {
                    "Restaurando sessão…"
                } else {
                    "Conectando…"
                },
                bold(16.),
                FG,
            );
            if form_link(ui, "Cancelar", "cancel") {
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
            ui.scope(|u| {
                u.spacing_mut().item_spacing = vec2(8., 9.);
                u.spacing_mut().button_padding = vec2(10., 7.);
                self.private_login(u, art);
            });
            ui.add_space(12.);
            if form_link(ui, "Voltar ao login", "back") {
                self.mode(false, false, false);
            }
            return;
        }
        if self.saved_available && !signup && !confirm {
            if form_link(ui, "Tentar restaurar sessão", "retry-session") {
                self.restore();
                return;
            }
            if form_link(ui, "Esquecer sessão neste PC", "forget-session") {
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
            let (_, row) = ui.allocate_space(vec2(w, 94.));
            text(
                &p,
                row.left(),
                row.top() + 10.,
                "Seu personagem",
                bold(14.),
                FG,
            );
            for i in 0..6 {
                let x = row.left() + 25. + (w - 50.) * i as f32 / 5.;
                let y = row.top() + 54.;
                let res = hit(
                    ui,
                    center(x, y, 50., 50.),
                    ("pilot", i),
                    &format!("Personagem {}", i + 1),
                );
                if res.clicked() {
                    self.avatar = i;
                }
                let selected = self.avatar == i;
                let t = ui.ctx().animate_bool_with_time(
                    res.id.with("active"),
                    selected,
                    ui.style().animation_time,
                );
                art.avatar(&p, x, y - 2. * t, 39. + 4. * hover(&res) + 4. * t, i, t);
                if selected {
                    p.circle_filled(pos2(x + 16., y + 14.), 9., BG);
                    solid(&p, x + 16., y + 14., ic::CHECK_CIRCLE, 18., MINT);
                }
            }
            entry(
                ui,
                "Nome público",
                "Seu nome",
                ic::USER,
                &mut self.name,
                24,
                false,
            );
        }
        entry(
            ui,
            "E-mail",
            "voce@exemplo.com",
            ic::ENVELOPE_SIMPLE,
            &mut self.email,
            254,
            false,
        );
        let submit = if confirm {
            entry(
                ui,
                "Código de confirmação",
                "Código recebido",
                ic::KEY,
                &mut self.code,
                12,
                true,
            )
            .0
        } else {
            let (enter, toggle) = entry(
                ui,
                "Senha",
                if signup {
                    "Pelo menos 8 caracteres"
                } else {
                    "Sua senha"
                },
                ic::LOCK_SIMPLE,
                &mut self.password,
                512,
                !self.show_password,
            );
            if toggle {
                self.show_password ^= true;
            }
            enter
        };
        ui.add_space(5.);
        ui.checkbox(
            &mut self.remember,
            RichText::new("Manter-me conectado")
                .font(normal(15.))
                .color(FG),
        )
        .on_hover_text(
            "Salva a sessão protegida pelo Windows. Use apenas no seu computador pessoal.",
        );
        ui.add_space(8.);
        let (_, cta) = ui.allocate_space(vec2(w, 50.));
        if btn(
            ui,
            cta,
            "submit",
            ic::ARROW_RIGHT,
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
        ui.add_space(12.);
        if confirm {
            let wait = self.cooldown(Instant::now());
            if wait == 0 {
                if form_link(ui, "Reenviar código", "resend") {
                    self.code.clear();
                    self.authenticate(hub::LoginAction::Resend);
                }
            } else {
                let (_, b) = ui.allocate_space(vec2(w, 36.));
                mid(
                    &p,
                    b.center().x,
                    b.center().y,
                    &format!("Reenviar em {wait} s"),
                    normal(14.),
                    SOFT,
                );
            }
            if form_link(ui, "Entrar com senha", "signin") {
                self.mode(false, false, false);
            }
        } else {
            let (_, row) = ui.allocate_space(vec2(w, 44.));
            let (a, b) = if signup {
                ("Já tem uma conta?", "Entrar")
            } else {
                ("Ainda não tem conta?", "Criar conta")
            };
            let aw = p.layout_no_wrap(a.to_owned(), normal(14.), SOFT).size().x;
            let bw = p.layout_no_wrap(b.to_owned(), bold(14.), IRIS).size().x;
            let x = row.center().x - (aw + bw + 8.) / 2.;
            text(&p, x, row.center().y, a, normal(14.), SOFT);
            let link = hit(
                ui,
                r(x + aw + 3., row.top() + 3., bw + 12., 38.),
                "signup",
                b,
            );
            text(
                &p,
                x + aw + 8.,
                row.center().y,
                b,
                bold(14.),
                mix(IRIS, FG, hover(&link)),
            );
            if link.clicked() {
                self.mode(!signup, false, false);
            }
            if !signup {
                ui.add_space(11.);
                let (_, row) = ui.allocate_space(vec2(w, 55.));
                line(&p, row.left(), row.top(), w);
                for (i, label, glyph) in [
                    (0, "Confirmar cadastro", ic::ENVELOPE_SIMPLE),
                    (1, "Servidor privado", ic::HARD_DRIVES),
                ] {
                    if btn(
                        ui,
                        r(row.left() + i as f32 * w / 2., row.top() + 12., w / 2., 40.),
                        ("other", i),
                        if w >= 360. { glyph } else { "" },
                        label,
                        Ghost,
                    ) {
                        self.mode(false, i == 0, i == 1);
                    }
                }
            }
        }
    }
}

pub(super) fn entry(
    ui: &mut Ui,
    label: &str,
    hint: &str,
    glyph: &str,
    value: &mut String,
    limit: usize,
    secret: bool,
) -> (bool, bool) {
    let p = ui.painter().clone();
    let (_, a) = ui.allocate_space(vec2(ui.available_width(), 90.));
    text(&p, a.left(), a.top() + 10., label, bold(14.), FG);
    let b = r(a.left(), a.top() + 28., a.width(), 48.);
    let id = ui.make_persistent_id(("access", label));
    let focus = ui.memory(|m| m.has_focus(id));
    let t = ui
        .ctx()
        .animate_bool_with_time(id.with("focus"), focus, ui.style().animation_time);
    glow(&p, b, 13, rgb(0x9062ff), t * 0.38);
    card(&p, b, 13, rgb(0x191625), mix(rgb(0x3a344c), IRIS, t));
    icon(
        &p,
        b.left() + 23.,
        b.center().y,
        glyph,
        20.,
        mix(DIM, IRIS, t),
    );
    let password = limit == 512;
    let inner = b
        .shrink2(vec2(0., 8.))
        .with_min_x(b.left() + 44.)
        .with_max_x(b.right() - if password { 45. } else { 15. });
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
            SOFT,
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
fn form_link(ui: &mut Ui, label: &str, key: &str) -> bool {
    let (_, b) = ui.allocate_space(vec2(ui.available_width(), 36.));
    let res = hit(ui, b, key, label);
    mid(
        ui.painter(),
        b.center().x,
        b.center().y,
        label,
        bold(14.),
        mix(IRIS, FG, hover(&res)),
    );
    res.clicked()
}

impl App {
    pub(crate) fn access_page(&mut self, ui: &mut Ui) {
        let b = ui.max_rect();
        let p = ui.painter().clone();
        let slim = b.width() < 870.;
        let gap = if slim { 12. } else { 22. };
        let art = if slim {
            r(
                gap,
                gap,
                b.width() - gap * 2.,
                (b.height() * 0.19).clamp(84., 160.),
            )
        } else {
            r(
                gap,
                gap,
                (b.width() * 0.53 - gap).min(b.width() - 486.),
                b.height() - gap * 2.,
            )
        };
        gradient(&p, b, 0., rgb(0x151224), rgb(0x0e0c17), false);
        let i = if self.online.verifying {
            4
        } else {
            self.online.avatar
        };
        let c = COLORS[i];
        let center_at = pos2(
            art.left() + art.width() * if slim { 0.74 } else { 0.51 },
            art.top() + art.height() * if slim { 0.5 } else { 0.43 },
        );
        let d = if slim {
            art.height() * 1.1
        } else {
            art.width().min(art.height() * 0.87) * 0.57
        };
        let time = self.clock;
        self.sky.panorama(&p, art, i, 26., slim);
        if slim {
            gradient(&p, art, 26., alpha(BG, 0.68), CLEAR, true);
        }
        gradient(
            &p,
            art,
            26.,
            alpha(BG, 0.07),
            alpha(rgb(0x100927), 0.53),
            false,
        );
        let clip = p.with_clip_rect(art.shrink(2.).intersect(ui.clip_rect()));
        gleam(&clip, center_at, d * 0.9, c, 0.34);
        for j in 0..3 {
            let n = j as f32;
            orbit(
                &clip,
                center_at,
                vec2(d * (0.56 + n * 0.17), d * (0.34 + n * 0.094)),
                -0.36,
                time * (0.14 + 0.05 * n) + 2.4 * n,
                alpha(c, 0.89 - 0.16 * n),
            );
        }
        if !slim {
            for (n, dx, dy, size) in [(1, -0.56, 0.25, 0.36), (2, 0.56, -0.26, 0.41)] {
                let pos = center_at + vec2(d * dx, d * dy);
                self.sky.paint(
                    &clip,
                    center(pos.x, pos.y, d * size, d * size),
                    (i + n) % 6,
                    0.,
                    0.,
                    [0.; 4],
                    [0., 1., 0., 2.],
                );
            }
            for (dx, dy, s) in [
                (-0.47, -0.38, 9.),
                (0.39, 0.34, 7.),
                (0.65, 0.09, 5.),
                (-0.68, -0.1, 4.),
            ] {
                flare(
                    &clip,
                    center_at + vec2(d * dx, d * dy),
                    s * (1. + 0.14 * (time * 1.4 + dx).sin()),
                    FG,
                );
            }
        }
        if self.online.verifying {
            letter(&clip, center_at, d / 176., time);
        } else {
            self.sky.paint(
                &clip,
                center(center_at.x, center_at.y, d, d),
                i,
                0.,
                0.,
                [0.; 4],
                [0., 1., 0., 2.],
            );
        }
        card(&p, art, 26, CLEAR, alpha(c, 0.32));
        let pad = (art.width() * 0.08).clamp(28., 64.);
        let x = art.left() + pad;
        let y = if slim {
            art.center().y
        } else {
            art.top() + pad
        };
        mark(&p, x + 3., y, 0.97);
        title(&p, x + 52., y - 2., 122., "telei", 36., FG);
        if !slim {
            let size = (art.width() * 0.084).min(art.height() * 0.084).min(68.);
            let y = art.bottom() - pad - size * 0.56;
            title(
                &p,
                x - 2.,
                y - size * 1.04,
                art.width() - pad * 1.4,
                "Sua turma,",
                size,
                FG,
            );
            title(
                &p,
                x - 2.,
                y,
                art.width() - pad * 1.4,
                "na mesma órbita.",
                size,
                rgb(0xd9c5ff),
            );
        }
        let side = if slim {
            b.with_min_y(art.bottom() + 4.)
        } else {
            b.with_min_x(art.right())
        };
        let w = (side.width() - 58.).min(412.);
        let area = center(side.center().x, side.center().y, w, side.height());
        let mode = (
            self.online.signup,
            self.online.verifying,
            self.online.private,
        );
        let h = if self.online.private {
            if self.online.signup { 738. } else { 577. }
        } else if self.online.signup {
            596.
        } else if self.online.verifying {
            440.
        } else {
            478.
        };
        let origin = ((area.height()
            - h
            - if self.online.error.is_empty() {
                0.
            } else {
                60.
            })
            / 2.)
            .max(18.);
        let mut u = ui.new_child(UiBuilder::new().max_rect(area).id_salt("access"));
        u.set_clip_rect(side);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt(mode)
            .show(&mut u, |u| {
                u.set_min_width(w);
                u.add_space(
                    origin
                        + if self.m.reduced {
                            0.
                        } else {
                            self.motion.page_offset(self.previous)
                        },
                );
                self.online.form(u, &self.art);
                u.add_space(16.);
            });
        if mode
            != (
                self.online.signup,
                self.online.verifying,
                self.online.private,
            )
        {
            self.motion.page_in(self.previous);
        }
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
