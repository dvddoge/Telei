use super::*;
use gate::Face;

fn valid_address(address: &str) -> bool {
    address.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && domain.contains('.')
            && domain.split('.').all(|part| !part.is_empty())
            && !domain.contains('@')
            && !address.contains(char::is_whitespace)
    })
}

impl Online {
    pub(crate) fn signed_in(&self) -> bool {
        self.view.is_some()
    }
    /// An answer is on its way.
    pub(crate) fn busy(&self) -> bool {
        self.client.is_some() || self.script.is_some() || self.view.is_some()
    }
    fn retrying(&self) -> bool {
        self.client
            .as_ref()
            .is_some_and(|c| c.status() == Status::Retrying)
    }
    pub(crate) fn face(&self) -> Face {
        if self.busy() && (self.restoring || self.entered) {
            Face::Wait
        } else if self.stalled {
            Face::Stalled
        } else if self.private {
            Face::Private
        } else if self.verifying {
            Face::Confirm
        } else if !self.signup {
            Face::Login
        } else if self.named {
            Face::Account
        } else {
            Face::Who
        }
    }
    /// The day breaks outside as the person gets closer to entering.
    pub(crate) fn daylight(&self, face: Face, elapsed: f64) -> f32 {
        let address = valid_address(self.email.trim()) as u8 as f32;
        let part = |text: &str, full: f32| (text.chars().count() as f32 / full).min(1.);
        match face {
            Face::Stalled => 0.14,
            Face::Wait if self.retrying() => 0.26,
            Face::Wait => 0.9 - 0.82 * (-elapsed as f32 / 3.2).exp(),
            _ if self.busy() => 0.96,
            Face::Login => 0.62 + 0.15 * address + 0.15 * part(&self.password, 6.),
            Face::Who => 0.6 + 0.12 * part(self.name.trim(), 3.),
            Face::Account => 0.66 + 0.1 * address + 0.16 * part(&self.password, 8.),
            Face::Confirm => 0.66 + 0.26 * part(self.code.trim(), 6.),
            Face::Private => 0.64,
        }
    }
    /// Who stands at the middle window.
    pub(crate) fn guest(&self) -> usize {
        self.avatar
    }
    fn mode(&mut self, signup: bool, confirm: bool, private: bool) {
        self.signup = signup;
        self.verifying = confirm;
        self.private = private;
        self.named = false;
        self.stalled = false;
        self.aim = !private;
        self.show_password = false;
        self.password.clear();
        self.code.clear();
        self.error.clear();
    }
    /// From the character to the address and the password.
    fn introduce(&mut self) {
        match hub::validate_profile(&self.name, "", self.avatar) {
            Ok(()) => {
                self.named = true;
                self.aim = true;
                self.error.clear();
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    fn submit(&mut self) {
        if !valid_address(self.email.trim()) {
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
    /// Gives up on an answer. A session already saved stays saved.
    pub(super) fn cancel(&mut self) {
        if !self.restoring
            && !self.entered
            && let Some(client) = &self.client
            && self.remember
            && let Err(e) = client.cancel_login()
        {
            self.error = e.to_string();
            return;
        }
        self.client = None;
        self.script = None;
        self.restoring = false;
        self.entered = false;
        self.saved_available = self.has_session();
        self.error.clear();
    }

    pub(super) fn form(&mut self, ui: &mut Ui, art: &Art, face: Face, show: &dyn Fn(usize) -> f32) {
        let w = ui.available_width();
        let busy = self.busy();
        let tight = tight(ui);
        ui.set_opacity(show(0));
        let back = matches!(face, Face::Account | Face::Confirm | Face::Private);
        if back {
            ui.allocate_space(vec2(w, if tight { 42. } else { 50. }));
        }
        if back && !busy {
            let row = ui.min_rect();
            let b = r(row.left() - 10., row.top(), 92., 36.);
            let res = hit(ui, b, "back", "Voltar");
            let b = wash(ui.painter(), &res, 12);
            let c = mix(DIM, FG, hover(&res));
            let x = b.left() + 18. - 2. * hover(&res);
            icon(ui.painter(), x, b.center().y, ic::ARROW_LEFT, 17., c);
            text(
                ui.painter(),
                b.left() + 34.,
                b.center().y,
                "Voltar",
                bold(14.),
                c,
            );
            if res.clicked() {
                if face == Face::Account {
                    self.named = false;
                    self.error.clear();
                } else {
                    self.mode(false, false, false);
                }
            }
        }
        let sent = self
            .last_request
            .as_ref()
            .is_some_and(|(address, _)| *address == self.email.trim().to_lowercase());
        let (title, subtitle) = match face {
            Face::Who => (
                "Quem é você na turma?".into(),
                "Escolha um personagem e diga seu nome.".into(),
            ),
            Face::Account => (
                format!("Prazer, {}", self.name.trim()),
                "Agora só falta um e-mail e uma senha.".into(),
            ),
            Face::Confirm if sent => (
                "Confira seu e-mail".into(),
                format!("Enviamos um código para {}.", self.email.trim()),
            ),
            Face::Confirm => (
                "Confirme sua conta".into(),
                "Use o e-mail do cadastro e o código que você recebeu.".into(),
            ),
            Face::Private => (
                "Servidor privado".into(),
                "Entre com o código que você recebeu.".to_owned(),
            ),
            _ => (
                "Que bom te ver".to_owned(),
                "Entre para encontrar sua turma.".to_owned(),
            ),
        };
        let (_, head) = ui.allocate_space(vec2(w, if tight { 40. } else { 46. }));
        // Long names shrink a little before they are cut.
        let size = (32. * w / width(ui.painter(), &title, bold(32.)).max(w)).max(25.);
        fit(
            ui.painter(),
            head.left(),
            head.top() + 18.,
            w,
            &title,
            bold(size),
            FG,
        );
        let at = ui.cursor().min;
        let h = para(ui.painter(), at.x, at.y, w, &subtitle, 15.5, DIM);
        ui.allocate_space(vec2(w, h + if tight { 14. } else { 26. }));

        if face == Face::Private {
            ui.set_opacity(show(1));
            self.trouble(ui);
            self.private_login(ui, art);
            return;
        }
        if face == Face::Login && self.saved_available && !busy {
            ui.set_opacity(show(1));
            if self.saved_session(ui) {
                return;
            }
        }
        let mut enter = false;
        ui.add_enabled_ui(!busy, |ui| {
            ui.set_opacity(ui.opacity() * show(1));
            if std::mem::take(&mut self.aim) {
                let first = match face {
                    Face::Who => "Nome",
                    Face::Confirm if sent => "Código",
                    _ => "E-mail",
                };
                let id = ui.make_persistent_id(("access", first));
                ui.memory_mut(|m| m.request_focus(id));
            }
            if face == Face::Who {
                characters(ui, art, &mut self.avatar);
                ui.set_opacity(show(2));
                enter = entry(ui, "Nome", "Como te chamam", &mut self.name, 24, false).0;
                return;
            }
            if face != Face::Confirm || !sent {
                entry(
                    ui,
                    "E-mail",
                    "voce@exemplo.com",
                    &mut self.email,
                    254,
                    false,
                );
            }
            ui.set_opacity(ui.opacity().min(show(2)));
            if face == Face::Confirm {
                enter = entry(
                    ui,
                    "Código",
                    "O código do e-mail",
                    &mut self.code,
                    12,
                    false,
                )
                .0;
                return;
            }
            let signup = face == Face::Account;
            let top = ui.cursor().min;
            let (done, toggle) = entry(
                ui,
                "Senha",
                if busy {
                    "••••••••"
                } else if signup {
                    "Pelo menos 8 caracteres"
                } else {
                    "Sua senha"
                },
                &mut self.password,
                512,
                !self.show_password,
            );
            enter = done;
            self.show_password ^= toggle;
            if signup && !busy {
                let count = self.password.chars().count();
                let y = top.y + 9.;
                if count >= 8 {
                    icon(ui.painter(), top.x + w - 10., y, ic::CHECK, 16., MINT);
                } else if count > 0 {
                    let left = 8 - count;
                    let word = if left == 1 { "falta" } else { "faltam" };
                    right(
                        ui.painter(),
                        top.x + w - 2.,
                        y,
                        format!("{word} {left}"),
                        normal(13.5),
                        DIM,
                    );
                }
            }
        });
        ui.set_opacity(show(3));
        if face != Face::Who {
            let (_, row) = ui.allocate_space(vec2(w, 40.));
            let label = "Continuar conectado neste PC";
            text(
                ui.painter(),
                row.left() + 2.,
                row.center().y,
                label,
                normal(15.),
                DIM,
            );
            if switch(ui, row.right() - 23., row.center().y, label, self.remember) && !busy {
                self.remember ^= true;
            }
        }
        ui.add_space(if tight { 4. } else { 10. });
        self.trouble(ui);
        let (label, working) = match face {
            Face::Who => ("Continuar", ""),
            Face::Account => ("Criar conta", "Criando sua conta"),
            Face::Confirm => ("Confirmar e entrar", "Confirmando"),
            _ => ("Entrar", "Entrando"),
        };
        let working = if self.retrying() {
            "Sem conexão. Tentando de novo"
        } else {
            working
        };
        let pressed = go(ui, label, busy.then_some(working));
        ui.add_space(if tight { 6. } else { 14. });
        if busy {
            if link(ui, "", "Cancelar", "cancel") {
                self.cancel();
            }
            return;
        }
        if pressed || enter {
            if face == Face::Who {
                self.introduce();
            } else {
                self.submit();
            }
            return;
        }
        ui.set_opacity(show(4));
        match face {
            Face::Confirm => {
                let wait = self.cooldown(Instant::now());
                if wait > 0 {
                    let (_, b) = ui.allocate_space(vec2(w, 40.));
                    mid(
                        ui.painter(),
                        b.center().x,
                        b.center().y,
                        &format!("Dá para pedir outro código em {wait} s"),
                        normal(14.5),
                        DIM,
                    );
                } else if link(ui, "Não chegou?", "Enviar outro código", "resend") {
                    self.code.clear();
                    if valid_address(self.email.trim()) {
                        self.authenticate(hub::LoginAction::Resend);
                    } else {
                        self.error = "Digite um e-mail válido.".into();
                    }
                }
                if sent && link(ui, "E-mail errado?", "Corrigir", "correct") {
                    let signup = !self.name.trim().is_empty();
                    self.mode(signup, false, false);
                    self.named = signup;
                }
            }
            Face::Who | Face::Account => {
                if link(ui, "Já tem conta?", "Entrar", "signin") {
                    self.mode(false, false, false);
                }
            }
            _ => {
                if link(ui, "Primeira vez aqui?", "Criar conta", "signup") {
                    self.mode(true, false, false);
                }
                if !tight {
                    ui.add_space(18.);
                }
                let (_, row) = ui.allocate_space(vec2(w, 36.));
                let names = ["Já tenho um código", "Servidor privado"];
                let sizes = names.map(|s| width(ui.painter(), s, normal(13.5)) + 24.);
                let mut x = row.center().x - (sizes[0] + sizes[1] + 8.) / 2.;
                for (i, label) in names.into_iter().enumerate() {
                    let res = hit(ui, r(x, row.top(), sizes[i], 34.), ("other", i), label);
                    let b = wash(ui.painter(), &res, 11);
                    mid(
                        ui.painter(),
                        b.center().x,
                        b.center().y,
                        label,
                        normal(13.5),
                        mix(HINT, FG, hover(&res)),
                    );
                    if i == 0 {
                        let dot = pos2(x + sizes[0] + 4., row.top() + 17.);
                        ui.painter().circle_filled(dot, 1.5, HINT);
                    }
                    x += sizes[i] + 8.;
                    if res.clicked() {
                        self.mode(false, i == 0, i == 1);
                    }
                }
            }
        }
    }

    /// What went wrong, close to the button that tries again.
    fn trouble(&self, ui: &mut Ui) {
        if self.error.is_empty() || self.busy() {
            return;
        }
        let w = ui.available_width();
        let g = ui.painter().layout(
            self.error.clone(),
            normal(14.5),
            rgb(0xffd2cb),
            (w - 58.).max(1.),
        );
        let h = (g.size().y + 24.).max(46.);
        let (_, b) = ui.allocate_space(vec2(w, h));
        let p = ui.painter();
        p.rect_filled(b, 14, alpha(ROSE, 0.13));
        solid(
            p,
            b.left() + 23.,
            b.top() + 23.,
            ic::WARNING_CIRCLE,
            19.,
            ROSE,
        );
        p.galley(pos2(b.left() + 43., b.center().y - g.size().y / 2.), g, FG);
        ui.add_space(14.);
    }

    /// The account kept on this PC, when it did not open by itself.
    fn saved_session(&mut self, ui: &mut Ui) -> bool {
        let w = ui.available_width();
        let (_, b) = ui.allocate_space(vec2(w, 64.));
        let p = ui.painter().clone();
        p.rect_filled(b, 17, alpha(SUN, 0.11));
        let y = b.center().y;
        text(
            &p,
            b.left() + 18.,
            y - 10.,
            "Sua sessão está guardada",
            bold(14.5),
            FG,
        );
        let res = hit(
            ui,
            r(b.left() + 12., y + 1., 128., 24.),
            "forget-session",
            "Esquecer neste PC",
        );
        text(
            &p,
            b.left() + 18.,
            y + 12.,
            "Esquecer neste PC",
            normal(13.),
            mix(DIM, FG, hover(&res)),
        );
        if res.clicked() {
            let forgotten = if self.staged {
                Ok(())
            } else {
                hub::Client::clear_offline_session()
            };
            match forgotten {
                Ok(()) => {
                    self.saved_available = false;
                    self.remember = false;
                    self.error.clear();
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        let again = btn(
            ui,
            r(b.right() - 98., b.top() + 12., 86., 40.),
            "retry-session",
            "",
            "Entrar",
            Quiet,
        );
        ui.add_space(20.);
        if again {
            self.restore();
        }
        again
    }

    /// Only the mark, the light and one sentence.
    fn waiting(&mut self, ui: &mut Ui, face: Face, elapsed: f64, show: &dyn Fn(usize) -> f32) {
        let b = ui.max_rect();
        let x = b.center().x;
        if face == Face::Stalled {
            ui.set_opacity(show(0));
            mid(
                ui.painter(),
                x,
                b.top() + 12.,
                "Não deu para entrar agora",
                bold(25.),
                FG,
            );
            let mut job = text::LayoutJob::simple(
                format!("{}\nSua sessão continua guardada neste PC.", self.error),
                normal(15.),
                DIM,
                (b.width() - 20.).max(1.),
            );
            job.halign = Align::Center;
            for s in &mut job.sections {
                s.format.line_height = Some(23.);
            }
            let g = ui.painter().layout_job(job);
            let h = g.size().y;
            ui.painter().galley(pos2(x, b.top() + 38.), g, DIM);
            ui.set_opacity(show(1));
            let w = b.width().min(300.);
            let at = r(x - w / 2., b.top() + 38. + h + 26., w, 54.);
            let mut u = ui.new_child(UiBuilder::new().max_rect(at.with_max_y(at.bottom() + 60.)));
            if go(&mut u, "Tentar de novo", None) {
                self.restore();
            }
            u.add_space(10.);
            if link(&mut u, "", "Entrar com e-mail", "other-account") {
                self.mode(false, false, false);
            }
            return;
        }
        ui.set_opacity(show(1));
        let (title, detail) = if self.retrying() {
            ("Sem conexão", "Continuamos tentando. Confira sua internet.")
        } else if self.entered {
            ("Reconectando", "")
        } else if elapsed > 7. {
            (
                "Entrando na sua conta",
                "Está levando mais tempo que o normal.",
            )
        } else {
            ("Entrando na sua conta", "")
        };
        mid(ui.painter(), x, b.top() + 10., title, bold(18.), FG);
        mid(ui.painter(), x, b.top() + 38., detail, normal(14.5), DIM);
        // Someone who is only passing through never needs to see this.
        let late = self.retrying() || elapsed > 4.;
        let t = ease(ui.ctx(), Id::new("wait-cancel"), late, 0.4);
        if t > 0. {
            ui.set_opacity(show(1) * t);
            let at = r(b.left(), b.top() + 62., b.width(), 40.);
            let mut u = ui.new_child(UiBuilder::new().max_rect(at));
            if link(&mut u, "", "Cancelar", "cancel") {
                self.cancel();
            }
        }
    }
}

/// The smallest windows give up some of the air between blocks.
fn tight(ui: &Ui) -> bool {
    ui.ctx().content_rect().height() < 600.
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
    let (all, field) = if tight(ui) { (82., 48.) } else { (92., 52.) };
    let (_, a) = ui.allocate_space(vec2(ui.available_width(), all));
    let b = r(a.left(), a.top() + 25., a.width(), field);
    trace(ui, b, label);
    let id = ui.make_persistent_id(("access", label));
    let focus = ui.memory(|m| m.has_focus(id));
    let t = ease(ui.ctx(), id.with("focus"), focus, 0.18);
    let over = ui.is_enabled() && ui.rect_contains_pointer(b);
    let h = ease(ui.ctx(), id.with("over"), over, 0.15);
    text(
        &p,
        a.left() + 2.,
        a.top() + 9.,
        label,
        bold(14.),
        mix(DIM, FG, t),
    );
    p.rect_filled(b, 16, white(0.065 + 0.02 * h + 0.025 * t));
    p.rect_stroke(
        b,
        16,
        Stroke::new(1f32, white(0.07 * (1. - t))),
        StrokeKind::Inside,
    );
    p.rect_stroke(
        b.expand(3. * t),
        19,
        Stroke::new(3f32, alpha(FOCUS, 0.16 * t)),
        StrokeKind::Inside,
    );
    p.rect_stroke(
        b,
        16,
        Stroke::new(1.5f32, alpha(FOCUS, 0.9 * t)),
        StrokeKind::Inside,
    );
    let password = limit == 512;
    let inner = b
        .shrink2(vec2(18., 8.))
        .with_max_x(b.right() - if password { 52. } else { 18. });
    let edit = ui.place(
        inner,
        text_field(value, hint)
            .id(id)
            .frame(false)
            .password(secret)
            .font(normal(16.))
            .char_limit(limit)
            .desired_width(inner.width())
            .vertical_align(Align::Center),
    );
    let reveal = password
        && tool(
            ui,
            center(b.right() - 27., b.center().y, 38., 38.),
            if secret {
                "Mostrar senha"
            } else {
                "Ocultar senha"
            },
            if secret { ic::EYE } else { ic::EYE_SLASH },
            DIM,
        );
    if !reveal
        && ui.is_enabled()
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

/// The way forward. While it works, the bars of the brand take its place.
pub(super) fn go(ui: &mut Ui, label: &str, working: Option<&str>) -> bool {
    let (_, b) = ui.allocate_space(vec2(ui.available_width(), 54.));
    let id = ui.make_persistent_id(("go", label));
    let t = ease(ui.ctx(), id.with("working"), working.is_some(), 0.25);
    let Some(name) = working else {
        let res = hit_round(ui, b, ("go", label), label, 17);
        let h = hover(&res);
        let b = press(&res, b);
        let p = ui.painter();
        light(
            p,
            pos2(b.center().x, b.bottom() - 4.),
            vec2(b.width() * 0.52, 30.),
            SUN,
            0.10 + 0.14 * h,
        );
        // The feathered shape below softens the edge of the shading.
        p.rect_filled(b, 17, rgb(0xffeedb));
        shade(p, b.shrink(0.8), 16.2, |y| {
            mix(
                mix(rgb(0xfff8ef), rgb(0xffe3c6), y),
                mix(rgb(0xffffff), rgb(0xffebd6), y),
                h,
            )
        });
        let w = width(p, label, bold(16.));
        let x = b.center().x - w / 2. - 5. * h;
        text(p, x, b.center().y, label, bold(16.), DARK);
        let c = alpha(DARK, h);
        icon(
            p,
            x + w + 10. + 5. * h,
            b.center().y,
            ic::ARROW_RIGHT,
            17.,
            c,
        );
        return res.clicked();
    };
    let clock = ui.input(|i| i.time) as f32 * pace(ui.ctx(), 1.);
    let p = ui.painter();
    p.rect_filled(b, 17, mix(rgb(0xffebd6), alpha(SUN, 0.13), t));
    let w = width(p, name, bold(15.5));
    let x = b.center().x - (w + 38.) / 2.;
    for i in 0..3 {
        let f = i as f32;
        let beat = 0.5 + 0.5 * (clock * 5. - f * 0.95).cos();
        let h = 7. + 7. * beat;
        let at = pos2(x + 5. + f * 8., b.center().y);
        p.add(Shape::convex_polygon(
            [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                .map(|(a, c)| at + vec2(a * 2.3 - c * h * 0.357, c * h))
                .to_vec(),
            alpha(SUN, 0.45 + 0.55 * beat),
            Stroke::NONE,
        ));
    }
    text(p, x + 38., b.center().y, name, bold(15.5), FG);
    false
}

/// A question in a low voice and the answer that can be clicked.
pub(super) fn link(ui: &mut Ui, ask: &str, label: &str, key: &str) -> bool {
    let (_, row) = ui.allocate_space(vec2(ui.available_width(), 40.));
    let w = width(ui.painter(), label, bold(14.5));
    let lead = if ask.is_empty() {
        0.
    } else {
        width(ui.painter(), ask, normal(14.5)) + 6.
    };
    let x = row.center().x - (w + lead) / 2.;
    let y = row.center().y;
    text(ui.painter(), x, y, ask, normal(14.5), DIM);
    let b = r(x + lead - 10., y - 18., w + 20., 36.);
    let res = hit(ui, b, key, label);
    let b = wash(ui.painter(), &res, 11);
    let c = if ask.is_empty() { FG } else { FOCUS };
    mid(ui.painter(), b.center().x, y, label, bold(14.5), c);
    res.clicked()
}

/// Six characters in a row. The chosen one comes closer.
pub(super) fn characters(ui: &mut Ui, art: &Art, selected: &mut usize) {
    let (_, row) = ui.allocate_space(vec2(ui.available_width(), 88.));
    let step = row.width() / 6.;
    for (i, color) in COLORS.into_iter().enumerate() {
        let b = center(
            row.left() + step * (i as f32 + 0.5),
            row.top() + 32.,
            step - 6.,
            64.,
        );
        let res = hit_round(ui, b, ("avatar", i), &format!("Personagem {}", i + 1), 18);
        if res.clicked() {
            *selected = i;
        }
        let t = ease(ui.ctx(), res.id.with("chosen"), *selected == i, 0.25);
        let h = hover(&res);
        let p = ui.painter();
        p.rect_filled(b, 18, white(0.05 + 0.04 * h));
        p.rect_filled(b, 18, alpha(color, 0.22 * t));
        p.rect_stroke(
            b,
            18,
            Stroke::new(1.5f32, alpha(color, 0.95 * t)),
            StrokeKind::Inside,
        );
        let size = (step - 6.).min(58.) * (0.94 + 0.05 * h + 0.1 * t);
        let at = b.center() - vec2(0., 1. + 2. * t);
        art.guest(p, at, size, i, 0.72 + 0.28 * t.max(h));
    }
}

impl App {
    /// The first thing anyone sees: a window, some friends and one question.
    pub(crate) fn access_page(&mut self, ui: &mut Ui) {
        let b = ui.max_rect();
        let now = self.previous;
        let still = self.m.reduced;
        let face = self.gate.face;
        let alone = matches!(face, Face::Wait | Face::Stalled);
        let elapsed = self.gate.elapsed(now);
        let (target, column, wide) = gate::places(b, face);
        let mark = self.motion.rect(Id::new("gate-mark"), target, now);
        let gaze = ui
            .input(|i| i.pointer.latest_pos())
            .filter(|_| !alone)
            .map_or(Vec2::ZERO, |at| {
                let d = (at - mark.center()) / b.size().max(Vec2::splat(1.));
                d.clamp(Vec2::splat(-1.), Vec2::splat(1.)) * 1.6
            });
        let who = self.online.guest();
        let beat = (face == Face::Wait) as u8 as f32;
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        self.gate
            .breathe(self.online.daylight(face, elapsed), beat, gaze, dt, still);
        let p = ui.painter().clone();
        let tint = if matches!(face, Face::Who | Face::Account) && wide {
            0.26
        } else {
            0.
        };
        self.gate
            .scene(&p, b, mark, self.clock, (COLORS[who % 6], tint));
        self.drag(ui, b);
        let leave = self.gate.farewell(now);
        if !alone {
            let mut p = p.clone();
            p.multiply_opacity(leave * self.gate.arrive(now, 0, still || elapsed > 1.));
            if wide {
                super::mark(&p, b.left() + 32., b.top() + 36., 0.8);
                self.gate.crew(&p, &self.art, who, self.clock, now, still);
            }
            text(&p, b.left() + 80., b.top() + 36., "Telei", bold(20.), FG);
        }
        let arrive: Vec<f32> = (0..5)
            .map(|i| leave * self.gate.arrive(now, i, still))
            .collect();
        let show = |i: usize| arrive[i.min(4)];
        if alone {
            let mut u = ui.new_child(UiBuilder::new().max_rect(column).id_salt(face));
            self.online.waiting(&mut u, face, elapsed, &show);
        } else {
            let h = self.form_height.min(column.height());
            let top = (b.center().y - h / 2. + 4.)
                .min(column.bottom() - h)
                .max(column.top());
            let slide = 14. * (1. - self.gate.arrive(now, 0, still));
            let inner = r(column.left() + slide, top, column.width(), h);
            let mut u = ui.new_child(UiBuilder::new().max_rect(inner).id_salt("access"));
            u.set_clip_rect(inner.expand2(vec2(16., 6.)).intersect(ui.clip_rect()));
            let shown = ScrollArea::vertical()
                .auto_shrink([false, false])
                .id_salt(face)
                .show(&mut u, |u| {
                    u.set_max_width(inner.width());
                    self.online.form(u, &self.art, face, &show);
                });
            if (shown.content_size.y - self.form_height).abs() > 0.5 {
                self.form_height = shown.content_size.y;
                ui.ctx().request_repaint();
            }
        }
        // An old version may be the very reason someone cannot enter.
        let bottom = column.top() + self.form_height + 76.;
        if face != Face::Wait && self.update_room() > 0. && (wide || bottom < b.bottom()) {
            let x = if wide { b.left() + 28. } else { column.left() };
            self.update_notice(ui, r(x, b.bottom() - 72., 264., 52.));
        }
        self.frame_controls(ui, b, 1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_moment_has_its_own_page() {
        let mut net = Online::default();
        assert_eq!(net.face(), Face::Login);
        net.mode(true, false, false);
        assert_eq!(net.face(), Face::Who);
        net.introduce();
        assert!(net.face() == Face::Who && !net.error.is_empty());
        net.name = "Ana".into();
        net.introduce();
        assert!(net.face() == Face::Account && net.error.is_empty());
        net.mode(false, true, false);
        assert_eq!(net.face(), Face::Confirm);
        net.mode(false, false, true);
        assert_eq!(net.face(), Face::Private);
    }
    #[test]
    fn saved_session_waits_alone_and_can_be_cancelled() {
        // The demonstration never reads or erases the real session of this PC.
        let mut net = Online::default();
        net.stand_outside(true);
        assert!(net.busy() && net.restoring && net.face() == Face::Wait);
        assert!(net.daylight(Face::Wait, 8.) > net.daylight(Face::Wait, 0.5));
        net.cancel();
        assert!(!net.busy() && net.saved_available && net.face() == Face::Login);
        net.stalled = true;
        assert_eq!(net.face(), Face::Stalled);
        net.restore();
        assert!(net.face() == Face::Wait && !net.stalled);
        // A new password is not a return: the form stays in place.
        net.cancel();
        net.email = "user@example.invalid".into();
        net.password = "segredo".into();
        net.submit();
        assert!(net.busy() && net.face() == Face::Login && net.password.is_empty());
    }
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
