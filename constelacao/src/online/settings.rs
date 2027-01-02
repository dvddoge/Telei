use super::*;

const TABS: [(Tab, &str, &str); 4] = [
    (Tab::Profile, ic::USER, "Perfil"),
    (Tab::Sound, ic::SPEAKER_HIGH, "Som e imagem"),
    (Tab::General, ic::SLIDERS_HORIZONTAL, "Geral"),
    (Tab::Account, ic::KEY, "Conta"),
];
const KEYS: [(&str, &str); 9] = [
    ("Ligar ou desligar o microfone", "Ctrl M"),
    ("Parar ou voltar a ouvir", "Ctrl D"),
    ("Retirar todo o controle do PC", "F8"),
    ("Tela cheia", "F11"),
    ("Barra lateral", "Ctrl B"),
    ("Uma tela, lado a lado, pessoas", "1  2  3"),
    ("Início", "Ctrl Home"),
    ("Configurações", "Ctrl ,"),
    ("Voltar ou pausar o controle", "Esc"),
];

impl App {
    pub(crate) fn settings(&mut self, ctx: &Context, tab: Tab) {
        let screen = ctx.content_rect().size() - vec2(32., 32.);
        let size = vec2(820., 600.).min(screen);
        self.surface(ctx, "settings", size, |app, ui, b| {
            let p = ui.painter().clone();
            let wide = b.width() > 640.;
            let at = TABS.iter().position(|t| t.0 == tab).unwrap_or(0);
            text(
                &p,
                b.left() + 26.,
                b.top() + 35.,
                "Configurações",
                bold(20.),
                FG,
            );
            let body = if wide {
                for (k, (next, sym, label)) in TABS.into_iter().enumerate() {
                    let row = r(b.left() + 16., b.top() + 74. + k as f32 * 46., 188., 42.);
                    let res = hit(ui, row, ("tab", k), label);
                    if k == at {
                        p.rect_filled(row, 13, white(0.1));
                    }
                    let row = wash(&p, &res, 13);
                    let y = row.center().y;
                    let ink = if k == at { FG } else { DIM };
                    if k == at {
                        solid(&p, row.left() + 22., y, sym, 20., ink);
                    } else {
                        icon(&p, row.left() + 22., y, sym, 20., ink);
                    }
                    text(&p, row.left() + 44., y, label, bold(14.5), ink);
                    if res.clicked() {
                        app.act(Action::Open(Panel::Settings(next)));
                    }
                }
                Rect::from_min_max(
                    pos2(b.left() + 236., b.top() + 74.),
                    pos2(b.right() - 20., b.bottom() - 16.),
                )
            } else {
                if let Some(k) = seg(
                    ui,
                    r(b.left() + 20., b.top() + 66., b.width() - 40., 42.),
                    "tabs",
                    &[("", "Perfil"), ("", "Som"), ("", "Geral"), ("", "Conta")],
                    at,
                ) {
                    app.act(Action::Open(Panel::Settings(TABS[k].0)));
                }
                Rect::from_min_max(
                    pos2(b.left() + 24., b.top() + 124.),
                    pos2(b.right() - 14., b.bottom() - 14.),
                )
            };
            let mut area = ui.new_child(UiBuilder::new().max_rect(body).id_salt(("tab", at)));
            area.set_clip_rect(body.expand2(vec2(6., 0.)).intersect(ui.clip_rect()));
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(&mut area, |ui| {
                    let w = body.width() - 14.;
                    ui.set_max_width(w);
                    ui.spacing_mut().item_spacing = vec2(8., 9.);
                    if !app.online.error.is_empty() {
                        ui.label(RichText::new(&app.online.error).color(ROSE));
                    }
                    match tab {
                        Tab::Profile => {
                            if let Some(v) = app.online.view() {
                                app.online.profile(ui, &app.art, &v);
                            }
                        }
                        Tab::Sound => app.sound_settings(ui, w),
                        Tab::General => app.general(ui, w),
                        Tab::Account => app.account(ui, w),
                    }
                    ui.add_space(16.);
                });
        });
    }

    fn sound_settings(&mut self, ui: &mut Ui, w: f32) {
        let p = ui.painter().clone();
        let (_, a) = ui.allocate_space(vec2(w, 58.));
        text(
            &p,
            a.left(),
            a.center().y - 10.,
            "Volume das transmissões",
            bold(15.),
            FG,
        );
        text(
            &p,
            a.left(),
            a.center().y + 11.,
            format!("{}%", self.m.volume),
            normal(13.5),
            DIM,
        );
        range(
            ui,
            r(a.right() - 190., a.center().y - 14., 180., 28.),
            "volume",
            "Volume das transmissões",
            &mut self.m.volume,
        );
        line(&p, a.left(), a.bottom() + 4., w);
        let (_, b) = ui.allocate_space(vec2(w, 58.));
        text(
            &p,
            b.left(),
            b.center().y - 10.,
            "Ouvir a sala",
            bold(15.),
            FG,
        );
        text(
            &p,
            b.left(),
            b.center().y + 11.,
            "Usa a saída padrão do Windows",
            normal(13.5),
            DIM,
        );
        if switch(
            ui,
            b.right() - 33.,
            b.center().y,
            "Ouvir a sala",
            !self.online.muted,
        ) {
            self.online.muted ^= true;
        }
        line(&p, b.left(), b.bottom() + 4., w);
        ui.add_space(6.);
        heading(ui, "Ao transmitir");
        let live = self.m.live.is_some();
        ui.label(soft(if live {
            "Pare a transmissão para mudar a qualidade."
        } else {
            "Ponto de partida de cada transmissão. O som sempre começa desligado."
        }));
        let (res, fps) = (self.m.studio.res, self.m.studio.fps);
        let sizes = [720, 1080, 1440];
        let (_, row) = ui.allocate_space(vec2(w, 44.));
        let half = (w - 12.) / 2.;
        ui.add_enabled_ui(!live, |ui| {
            if let Some(i) = seg(
                ui,
                row.with_max_x(row.left() + half),
                "default-size",
                &[("", "720p"), ("", "1080p"), ("", "1440p")],
                sizes.iter().position(|v| *v == res).unwrap_or(1),
            ) {
                self.act(Action::Resolution(sizes[i]));
            }
            if let Some(i) = seg(
                ui,
                row.with_min_x(row.right() - half),
                "default-frames",
                &[("", "30 fps"), ("", "60 fps")],
                usize::from(fps == 60),
            ) {
                self.act(Action::FrameRate([30, 60][i]));
            }
        });
    }

    fn general(&mut self, ui: &mut Ui, w: f32) {
        self.update_row(ui, w);
        let p = ui.painter().clone();
        let (_, a) = ui.allocate_space(vec2(w, 58.));
        text(
            &p,
            a.left(),
            a.center().y - 10.,
            "Movimento reduzido",
            bold(15.),
            FG,
        );
        text(
            &p,
            a.left(),
            a.center().y + 11.,
            "Sem cenários animados nem transições",
            normal(13.5),
            DIM,
        );
        if switch(
            ui,
            a.right() - 33.,
            a.center().y,
            "Movimento reduzido",
            self.m.reduced,
        ) {
            self.act(Action::Reduce);
        }
        line(&p, a.left(), a.bottom() + 4., w);
        ui.add_space(8.);
        heading(ui, "Atalhos");
        for (label, keys) in KEYS {
            let (_, row) = ui.allocate_space(vec2(w, 30.));
            let y = row.center().y;
            text(&p, row.left(), y, label, normal(14.5), DIM);
            let kw = width(&p, keys, bold(13.)) + 18.;
            let b = center(row.right() - 10. - kw / 2., y, kw, 26.);
            p.rect_filled(b, 8, white(0.1));
            mid(&p, b.center().x, y, keys, bold(13.), FG);
        }
    }

    fn account(&mut self, ui: &mut Ui, w: f32) {
        if self.online.demo.is_some() {
            ui.label(soft(
                "Demonstração. Nada do que você muda aqui sai deste computador.",
            ));
            ui.add_space(12.);
            if plain(ui, "Sair da conta") {
                self.bridge.end_channel(&mut self.m);
                self.online.stand_outside(false);
                self.act(Action::Go(Page::Home));
            }
            return;
        }
        heading(ui, "Sua sessão");
        ui.label(soft(if self.online.remember {
            "Este PC lembra da sua conta, protegida pelo Windows."
        } else {
            "Ao fechar o Telei, será preciso entrar de novo."
        }));
        if plain(ui, "Sair da conta") {
            self.bridge.end_channel(&mut self.m);
            self.online.logout(&mut self.bridge);
            self.act(Action::Go(Page::Home));
            return;
        }
        self.online.server(ui);
        ui.add_space(10.);
        let (_, a) = ui.allocate_space(vec2(w, 12.));
        line(ui.painter(), a.left(), a.top(), w);
        self.online.cloud_settings(ui, &mut self.m);
    }
}
