//! Surfaces that open over the room. Each one asks or shows a single thing.
use super::*;

const PAD: f32 = 26.;

impl App {
    /// A floating surface that owns the keyboard until it closes.
    pub fn surface(
        &mut self,
        ctx: &Context,
        key: &str,
        size: Vec2,
        draw: impl FnOnce(&mut Self, &mut Ui, Rect),
    ) {
        let id = Id::new(key);
        let t = 1. - self.motion.sheet(self.previous);
        let modal = Modal::new(id)
            .area(Modal::default_area(id).fade_in(false))
            .frame(Frame::NONE)
            .backdrop_color(black(0.62 * t))
            .show(ctx, |ui| {
                let (_, space) = ui.allocate_space(size);
                let b = space.translate(vec2(0., 18. * (1. - t)));
                ui.multiply_opacity(t);
                let p = ui.painter().clone();
                shadow(&p, b, 28, t);
                card(&p, b, 28, POP, white(0.09));
                draw(self, ui, b);
                if close(ui, b.right() - 33., b.top() + 34.) {
                    self.act(Action::Close);
                }
            });
        // A press outside closes. Dragging text out of a field does not.
        if modal.backdrop_response.clicked() {
            self.act(Action::Close);
        }
    }

    pub fn dialog(&mut self, ctx: &Context, panel: Panel) {
        use Panel::*;
        let live = self.m.live.is_some();
        let screen = ctx.content_rect().size() - vec2(32., 32.);
        let watching = self.m.audience();
        let friends = self.online.view().map_or(0, |v| v.friends.len());
        let facts = self.facts();
        let (title, w, h) = match panel {
            Source => return self.studio(ctx),
            Settings(tab) => return self.settings(ctx, tab),
            Invite => (
                "Convidar amigos",
                460.,
                if friends == 0 {
                    236.
                } else {
                    126. + friends.min(7) as f32 * 58.
                },
            ),
            NewGroup => ("Criar servidor", 440., 318.),
            Channel => ("Nova sala", 440., 238.),
            Mixer => (
                "Som da transmissão",
                460.,
                110. + 46. * self.m.studio.tracks.len().min(8) as f32,
            ),
            Controls => (
                "Sua transmissão",
                480.,
                if live {
                    184. + watching.max(1) as f32 * 62.
                } else {
                    160.
                },
            ),
            Access(_) => ("O que pode controlar", 440., 372.),
            Link => ("Conexão", 460., 106. + facts.len().max(1) as f32 * 38.),
            Leave => ("Sair e parar de transmitir?", 440., 212.),
            Switch => ("Trocar de sala?", 440., 212.),
            Update => ("Atualização", 460., self.update_height()),
        };
        self.surface(ctx, "sheet", vec2(w, h).min(screen), |app, ui, b| {
            let p = ui.painter().clone();
            fit(
                &p,
                b.left() + PAD,
                b.top() + 35.,
                b.width() - PAD * 2. - 40.,
                title,
                bold(20.),
                FG,
            );
            let body = Rect::from_min_max(
                pos2(b.left() + PAD, b.top() + 70.),
                pos2(b.right() - PAD, b.bottom() - PAD),
            );
            match panel {
                Invite => app.invite(ui, body),
                NewGroup | Channel => app.naming(ui, body, panel),
                Mixer => app.mixer(ui, body),
                Controls => app.audience(ui, body),
                Access(i) => app.rights(ui, body, i),
                Link => app.link(ui, body, &facts),
                Leave | Switch => app.confirm(ui, body, panel),
                Update => app.update_panel(ui, body),
                Source | Settings(_) => {}
            }
        });
    }

    fn footer(ui: &mut Ui, b: Rect, label: &str, k: Kind) -> bool {
        let w = (btn_width(ui.painter(), "", label) + 14.).max(120.);
        btn(
            ui,
            r(b.right() - w, b.bottom() - 46., w, 46.),
            "confirm",
            "",
            label,
            k,
        )
    }

    fn naming(&mut self, ui: &mut Ui, b: Rect, panel: Panel) {
        let p = ui.painter().clone();
        let server = panel == Panel::NewGroup;
        let mut y = b.top();
        if server {
            // The symbol it will have in the sidebar.
            let n = self.online.view().map_or(0, |v| v.chat.groups.len());
            let (sym, world) = shell::EMBLEMS[n % 6];
            let tile = r(b.left(), y + 2., 64., 64.);
            self.sky.panorama(&p, tile, world, 20., false);
            solid(&p, tile.center().x, tile.center().y, sym, 30., FG);
            para(
                &p,
                b.left() + 82.,
                y + 8.,
                b.width() - 82.,
                "Um lugar para sua turma, com salas de voz para até oito pessoas.",
                14.5,
                DIM,
            );
            y += 88.;
        }
        let edit = input(
            ui,
            r(b.left(), y, b.width(), 50.),
            "field",
            &mut self.m.field,
            if server {
                "Nome do servidor"
            } else {
                "Nome da sala"
            },
            24,
        );
        if edit.changed() {
            self.m.error.clear();
        }
        fit(
            &p,
            b.left() + 2.,
            y + 68.,
            b.width() - 160.,
            &self.m.error,
            normal(13.5),
            ROSE,
        );
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let ready = !self.m.field.trim().is_empty();
        let go = ui
            .add_enabled_ui(ready, |ui| {
                Self::footer(
                    ui,
                    b,
                    if server {
                        "Criar servidor"
                    } else {
                        "Criar sala"
                    },
                    Primary,
                )
            })
            .inner;
        if go || enter {
            self.act(if server {
                Action::CreateGroup
            } else {
                Action::CreateChannel
            });
        }
    }

    fn confirm(&mut self, ui: &mut Ui, b: Rect, panel: Panel) {
        let leave = panel == Panel::Leave;
        let n = self.m.audience();
        let who = match n {
            0 => String::new(),
            1 => " 1 pessoa está assistindo.".into(),
            n => format!(" {n} pessoas estão assistindo."),
        };
        para(
            ui.painter(),
            b.left(),
            b.top(),
            b.width(),
            &format!(
                "{} encerra sua transmissão.{who}",
                if leave { "Sair" } else { "Trocar de sala" }
            ),
            15.,
            DIM,
        );
        if Self::footer(
            ui,
            b,
            if leave {
                "Sair da sala"
            } else {
                "Trocar de sala"
            },
            Danger,
        ) {
            if leave {
                self.act(Action::Disconnect);
            } else {
                if let Some(id) = self.online.switching.take() {
                    self.join(id);
                }
                self.act(Action::Close);
            }
        }
        if btn(
            ui,
            r(b.left() - 12., b.bottom() - 46., 108., 46.),
            "keep",
            "",
            "Ficar aqui",
            Ghost,
        ) {
            self.act(Action::Close);
        }
    }

    fn audience(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        if self.m.live.is_none() {
            text(
                &p,
                b.left(),
                b.top() + 10.,
                "Você não está transmitindo.",
                normal(15.),
                DIM,
            );
            return;
        }
        let list = b.with_max_y(b.bottom() - 76.);
        let people: Vec<_> = (0..6)
            .filter_map(|i| match self.m.access[i] {
                Access::Watching(g) => Some((i, g)),
                Access::Outside => None,
            })
            .collect();
        if people.is_empty() {
            para(
                &p,
                b.left(),
                b.top() + 2.,
                b.width(),
                "Ninguém assistindo ainda. Quem está na sala já vê o botão Assistir.",
                15.,
                DIM,
            );
        }
        let fixed = self.bridge.view_only;
        scroll(ui, list, "audience", people.len() as f32 * 62., |ui, a| {
            let p = ui.painter().clone();
            for (k, &(i, g)) in people.iter().enumerate() {
                let y = a.top() + k as f32 * 62. + 27.;
                let v = self.bridge.viewers[i].clone();
                match self.m.people.iter().find(|p| p.name == v.name) {
                    Some(who) => self.art.pilot(&p, a.left() + 22., y, 44., who.avatar),
                    None => solid(&p, a.left() + 22., y, ic::USER_CIRCLE, 34., DIM),
                }
                let w = a.width() - 176.;
                fit(&p, a.left() + 56., y - 10., w, &v.name, bold(15.), FG);
                let mut detail = g.label().to_owned();
                if !v.route.is_empty() {
                    detail = format!("{detail}, {}", v.route.to_lowercase());
                }
                fit(
                    &p,
                    a.left() + 56.,
                    y + 11.,
                    w,
                    &detail,
                    normal(13.5),
                    if g.any() { MINT } else { DIM },
                );
                if btn(
                    ui,
                    r(a.right() - 112., y - 20., 104., 40.),
                    ("rights", v.id),
                    "",
                    if fixed { "Remover" } else { "Permissões" },
                    Quiet,
                ) {
                    self.act(if fixed {
                        Action::Refuse(i)
                    } else {
                        Action::Open(Panel::Access(i))
                    });
                }
            }
        });
        if self.m.controller().is_some() {
            if btn(
                ui,
                r(b.left(), b.bottom() - 46., 168., 46.),
                "take-back",
                "",
                "Retirar controle",
                Quiet,
            ) {
                self.act(Action::Revoke);
            }
        } else if btn(
            ui,
            r(b.left(), b.bottom() - 46., 92., 46.),
            "open-mixer",
            ic::FADERS,
            "Som",
            Quiet,
        ) {
            self.act(Action::Open(Panel::Mixer));
        }
        if Self::footer(ui, b, "Parar de transmitir", Danger) {
            self.act(Action::Stop);
        }
    }

    fn rights(&mut self, ui: &mut Ui, b: Rect, i: usize) {
        let p = ui.painter().clone();
        let v = self.bridge.viewers[i].clone();
        let code = if v.fingerprint.is_empty() {
            String::new()
        } else {
            format!(" Confira por voz o código {}.", v.fingerprint)
        };
        para(
            &p,
            b.left(),
            b.top() - 6.,
            b.width(),
            &format!("{} usa seu PC como se estivesse nele.{code}", v.name),
            14.5,
            DIM,
        );
        for (k, (sym, label, on, action)) in [
            (
                ic::MOUSE_SIMPLE,
                "Mouse",
                self.m.rights.mouse,
                Action::Mouse,
            ),
            (
                ic::KEYBOARD,
                "Teclado",
                self.m.rights.keys,
                Action::Keyboard,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let row = r(b.left(), b.top() + 48. + k as f32 * 62., b.width(), 54.);
            let res = hit_round(ui, row, ("right", k), label, 16);
            let t = ease(ui.ctx(), res.id.with("on"), on, 0.18);
            p.rect_filled(row, 16, white(0.06 + 0.07 * t + 0.04 * hover(&res)));
            let y = row.center().y;
            icon(&p, row.left() + 27., y, sym, 22., mix(DIM, FG, t));
            text(&p, row.left() + 52., y, label, bold(15.5), FG);
            if switch(ui, row.right() - 36., y, label, on) || res.clicked() {
                self.act(action);
            }
        }
        fit(
            &p,
            b.left(),
            b.top() + 184.,
            b.width(),
            &if self.m.error.is_empty() {
                "F8 retira todo o controle a qualquer momento.".to_string()
            } else {
                self.m.error.clone()
            },
            normal(13.5),
            if self.m.error.is_empty() { DIM } else { ROSE },
        );
        if Self::footer(ui, b, "Aplicar", Primary) {
            self.act(Action::Apply(i));
        }
        if btn(
            ui,
            r(b.left() - 12., b.bottom() - 46., 190., 46.),
            "remove-viewer",
            "",
            "Tirar da transmissão",
            Ghost,
        ) {
            self.act(Action::Refuse(i));
        }
    }

    fn facts(&self) -> Vec<(&'static str, String)> {
        let id = self.m.focus.filter(|_| self.m.stage != Stage::People);
        self.bridge.facts(id)
    }
    fn link(&mut self, ui: &mut Ui, b: Rect, facts: &[(&'static str, String)]) {
        if facts.is_empty() {
            para(
                ui.painter(),
                b.left(),
                b.top() - 4.,
                b.width(),
                if self.m.real {
                    "Assista a uma tela ou transmita para ver as medidas."
                } else {
                    "Demonstração. Nenhum dado sai deste computador."
                },
                15.,
                DIM,
            );
            return;
        }
        scroll(ui, b, "facts", facts.len() as f32 * 38., |ui, a| {
            let p = ui.painter();
            for (k, (label, value)) in facts.iter().enumerate() {
                let y = a.top() + k as f32 * 38. + 15.;
                text(p, a.left(), y, label, normal(14.5), DIM);
                let f = bold(14.);
                let room = a.width() - 176.;
                let w = width(p, value, f.clone()).min(room);
                fit(p, a.right() - 8. - w, y, room, value, f, FG);
                if k > 0 {
                    line(p, a.left(), y - 19., a.width() - 8.);
                }
            }
        });
    }
}
