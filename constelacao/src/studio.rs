//! Everything about a broadcast on one surface, around the picture itself.
use super::*;
use telei::capture::Target;

struct Choice {
    i: usize,
    title: String,
    detail: String,
    window: bool,
}

impl App {
    fn choices(&self) -> Vec<Choice> {
        if !self.m.real {
            return SOURCES
                .iter()
                .enumerate()
                .map(|(i, s)| Choice {
                    i,
                    title: s.0.into(),
                    detail: format!("{} × {}", s.1, s.2),
                    window: i > 1,
                })
                .collect();
        }
        self.bridge
            .targets
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let (w, h) = t.size();
                match t {
                    Target::Monitor(d) => Choice {
                        i,
                        title: format!("Monitor {}", i + 1),
                        detail: if d.x == 0 && d.y == 0 {
                            format!("Principal, {w} × {h}")
                        } else {
                            format!("{w} × {h}")
                        },
                        window: false,
                    },
                    Target::Window(win) => Choice {
                        i,
                        title: win.title.clone(),
                        detail: format!("{w} × {h}"),
                        window: true,
                    },
                }
            })
            .collect()
    }
    fn is_window(&self) -> bool {
        if self.m.real {
            self.bridge.selected_window(&self.m.studio)
        } else {
            self.m.studio.source > 1
        }
    }
    /// The name of what I am sending.
    pub fn source(&self) -> String {
        let i = self.m.studio.source;
        if !self.m.real {
            return SOURCES[i.min(3)].0.into();
        }
        match self.bridge.targets.get(i) {
            Some(telei::capture::Target::Window(w)) => w.title.clone(),
            Some(_) => "Monitor inteiro".into(),
            None => String::new(),
        }
    }
    pub fn sending(&self) -> String {
        let s = &self.m.studio;
        let h = if self.m.real {
            self.bridge.format(s).map_or(s.res, |f| f.h)
        } else {
            s.res
        };
        let quality = format!("{h}p a {} fps", s.fps);
        match self.source() {
            name if name.is_empty() => quality,
            name => format!("{name}, {quality}"),
        }
    }
    fn output(&self) -> String {
        let s = &self.m.studio;
        if !self.m.real {
            return format!("{} × {} a {} fps", s.res * 16 / 9, s.res, s.fps);
        }
        self.bridge.format(s).map_or_else(
            || "Escolha uma tela ou janela".into(),
            |f| format!("{} × {} a {} fps", f.w, f.h, f.fps),
        )
    }

    pub fn studio(&mut self, ctx: &Context) {
        let screen = ctx.content_rect();
        let size = vec2(
            (screen.width() - 32.).min(1010.),
            (screen.height() - 32.).min(684.),
        );
        self.surface(ctx, "studio", size, |app, ui, b| app.studio_body(ui, b));
    }

    fn studio_body(&mut self, ui: &mut Ui, b: Rect) {
        const PAD: f32 = 24.;
        let p = ui.painter().clone();
        let (x, end) = (b.left() + PAD, b.right() - PAD);
        text(&p, x, b.top() + 34., "Transmitir", bold(21.), FG);
        let mut y = b.top() + 66.;
        if self.presets.any() {
            self.preset_row(ui, r(x, y, end - x, 52.));
            y += 68.;
        }
        let foot = b.bottom() - 76.;
        let body = Rect::from_min_max(pos2(x, y), pos2(end, foot - 12.));
        if body.width() >= 760. {
            let wide = (body.width() * 0.6).floor();
            let left = body.with_max_x(x + wide);
            let tall = (body.height() - 160.).min(wide * 9. / 16.);
            self.preview(ui, left.with_max_y(left.top() + tall));
            self.quality(ui, left.with_min_y(left.top() + tall + 16.));
            let side = body.with_min_x(left.right() + 24.);
            let split = side.top() + (side.height() * 0.5).floor();
            self.sources(ui, side.with_max_y(split - 10.));
            self.sound(ui, side.with_min_y(split + 4.));
        } else {
            // One column that scrolls. The picture stays in sight above it.
            let tall = (body.height() * 0.38).min(body.width() * 9. / 16.);
            self.preview(ui, body.with_max_y(body.top() + tall));
            let tracks = self.m.studio.tracks.len() as f32;
            let rows = self
                .choices()
                .iter()
                .filter(|c| c.window == self.windows)
                .count()
                .clamp(1, 4) as f32;
            let list = 58. + rows * 54.;
            let sound = 40. + tracks * 46. + 26.;
            let area = body.with_min_y(body.top() + tall + 14.);
            scroll(ui, area, "studio-all", list + sound + 190., |ui, a| {
                let a = a.with_max_x(a.right() - 10.);
                self.sources(ui, r(a.left(), a.top(), a.width(), list));
                self.sound(ui, r(a.left(), a.top() + list + 14., a.width(), sound));
                self.quality(
                    ui,
                    r(a.left(), a.top() + list + sound + 28., a.width(), 150.),
                );
            });
        }
        line(&p, x, foot, end - x);
        let cy = foot + 38.;
        let ready =
            !self.m.real || self.bridge.ready() && self.bridge.format(&self.m.studio).is_some();
        let go = if ready || !self.bridge.active() {
            "Transmitir agora"
        } else {
            "Preparando"
        };
        let gw = 190f32.min((end - x) * 0.48);
        ui.add_enabled_ui(ready, |ui| {
            if btn(
                ui,
                r(end - gw, cy - 23., gw, 46.),
                "go-live",
                ic::SCREENCAST,
                go,
                Primary,
            ) {
                self.act(Action::Publish);
            }
        });
        let room = end - gw - 16. - x;
        if self.presets.editing() {
            let fw = (room - 208.).clamp(80., 260.);
            let edit = input(
                ui,
                r(x, cy - 21., fw, 42.),
                "field",
                &mut self.presets.name,
                "Nome do preset",
                32,
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if btn(
                ui,
                r(x + fw + 8., cy - 21., 88., 42.),
                "save-preset",
                "",
                "Salvar",
                Quiet,
            ) || enter
            {
                self.presets.save_named(&mut self.m, &self.bridge);
            }
            if btn(
                ui,
                r(x + fw + 102., cy - 21., 98., 42.),
                "drop-preset",
                "",
                "Cancelar",
                Ghost,
            ) {
                self.presets.open();
            }
        } else if self.m.real
            && btn(
                ui,
                r(x - 10., cy - 21., 188f32.min(room), 42.),
                "new-preset",
                ic::BOOKMARK_SIMPLE,
                "Salvar como preset",
                Ghost,
            )
        {
            self.presets.create();
            ui.memory_mut(|m| m.request_focus(Id::new("field")));
        }
    }

    fn preview(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(b, 20, rgb(0x0c090b));
        if !self.m.real {
            let world = SOURCES[self.m.studio.source.min(3)].3;
            let shape = contain(vec2(16., 9.), b);
            self.sky.panorama(&p, shape, world, 20., false);
        } else if let Some(tex) = &self.bridge.frame {
            let size = tex.size_vec2();
            let at = contain(size, b);
            let snug = (at.width() - b.width()).abs() < 3. && (at.height() - b.height()).abs() < 3.;
            let tint = if self.bridge.ready() {
                Color32::WHITE
            } else {
                Color32::from_gray(110)
            };
            picture(
                &p,
                tex.id(),
                at,
                r(0., 0., 1., 1.),
                if snug { 20. } else { 0. },
                tint,
            );
        }
        let c = b.center();
        let failure = &self.bridge.failure;
        if self.m.real && !failure.is_empty() {
            p.rect_filled(b, 20, black(0.6));
            let h = para(
                &p,
                b.left() + 28.,
                c.y - 6.,
                b.width() - 56.,
                failure,
                15.,
                FG,
            );
            solid(&p, b.left() + 40., c.y - 30., ic::WARNING_CIRCLE, 24., ROSE);
            let _ = h;
        } else if self.m.real && self.bridge.frame.is_none() {
            let label = if self.bridge.active() {
                "Abrindo a prévia"
            } else {
                "Escolha o que mostrar"
            };
            mid(&p, c.x, c.y, label, bold(16.), DIM);
        }
        card(&p, b, 20, CLEAR, white(0.1));
        // What leaves this PC, written on the picture of it.
        let note = if self.is_window() {
            "Só esta janela, sem controle remoto"
        } else {
            "A tela inteira, com tudo que aparecer nela"
        };
        let label = format!("{note}. {}", self.output());
        let f = bold(13.);
        let w = width(&p, &label, f.clone()).min(b.width() - 52.);
        let tag = r(b.left() + 12., b.bottom() - 42., w + 24., 30.);
        p.rect_filled(tag, 11, black(0.62));
        fit(&p, tag.left() + 12., tag.center().y, w + 1., &label, f, FG);
    }

    fn quality(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let half = (b.width() - 16.) / 2.;
        let s = &self.m.studio;
        let (res, fps, profile, rate) = (s.res, s.fps, s.profile, s.rate);
        let cell = |k: usize| {
            r(
                b.left() + (k % 2) as f32 * (half + 16.),
                b.top() + (k / 2) as f32 * 74.,
                half,
                62.,
            )
        };
        for (k, label) in [
            "Resolução",
            "Quadros por segundo",
            "Melhor para",
            "Qualidade",
        ]
        .into_iter()
        .enumerate()
        {
            text(
                &p,
                cell(k).left() + 2.,
                cell(k).top() + 8.,
                label,
                bold(13.),
                DIM,
            );
        }
        let track = |k: usize| cell(k).with_min_y(cell(k).top() + 22.);
        let sizes = [720, 1080, 1440];
        if let Some(i) = seg(
            ui,
            track(0),
            "resolution",
            &[("", "720p"), ("", "1080p"), ("", "1440p")],
            sizes.iter().position(|v| *v == res).unwrap_or(1),
        ) {
            self.act(Action::Resolution(sizes[i]));
        }
        if let Some(i) = seg(
            ui,
            track(1),
            "rate-frames",
            &[("", "30"), ("", "60")],
            usize::from(fps == 60),
        ) {
            self.act(Action::FrameRate([30, 60][i]));
        }
        if let Some(i) = seg(
            ui,
            track(2),
            "profile",
            &PROFILES.map(|label| ("", label)),
            profile,
        ) {
            self.act(Action::SetProfile(i));
        }
        let t = track(3);
        p.rect_filled(t, 14, white(0.08));
        mid(
            &p,
            t.center().x,
            t.center().y,
            &format!("{rate} Mb/s por pessoa"),
            bold(13.5),
            FG,
        );
        let at = RATES.iter().position(|v| *v == rate).unwrap_or(3);
        for (sym, label, x, next) in [
            (
                ic::MINUS,
                "Menos dados",
                t.left() + 20.,
                at.checked_sub(1).map(|i| RATES[i]),
            ),
            (
                ic::PLUS,
                "Mais qualidade",
                t.right() - 20.,
                RATES.get(at + 1).copied(),
            ),
        ] {
            let cell = center(x, t.center().y, 32., 32.);
            if let Some(v) = next {
                if tool(ui, cell, label, sym, FG) {
                    self.act(Action::BitRate(v));
                }
            } else {
                icon(&p, x, t.center().y, sym, 20., alpha(HINT, 0.5));
            }
        }
    }

    fn sources(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let fresh = if self.m.real { 48. } else { 0. };
        if let Some(i) = seg(
            ui,
            r(b.left(), b.top(), b.width() - fresh, 42.),
            "source-kind",
            &[(ic::MONITOR, "Telas"), (ic::APP_WINDOW, "Janelas")],
            usize::from(self.windows),
        ) {
            self.windows = i == 1;
        }
        if self.m.real
            && tool(
                ui,
                center(b.right() - 20., b.top() + 21., 40., 40.),
                "Procurar de novo",
                ic::ARROW_CLOCKWISE,
                DIM,
            )
        {
            self.bridge.refresh(&mut self.m);
            self.bridge.programs(&mut self.m);
            self.act(Action::ChooseSource(self.m.studio.source));
        }
        let list: Vec<_> = self
            .choices()
            .into_iter()
            .filter(|c| c.window == self.windows)
            .collect();
        if list.is_empty() {
            mid(
                &p,
                b.center().x,
                b.top() + 86.,
                "Nenhuma janela aberta",
                normal(14.),
                DIM,
            );
            return;
        }
        scroll(
            ui,
            b.with_min_y(b.top() + 52.),
            ("sources", self.windows),
            list.len() as f32 * 54.,
            |ui, a| {
                for (k, c) in list.iter().enumerate() {
                    let row = r(a.left(), a.top() + k as f32 * 54., a.width() - 8., 50.);
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    let res = hit_round(ui, row, ("source", c.i), &c.title, 14);
                    let on = self.m.studio.source == c.i;
                    let p = ui.painter().clone();
                    let t = ease(ui.ctx(), res.id.with("on"), on, 0.16);
                    p.rect_filled(row, 14, white(0.13 * t));
                    let row = wash(&p, &res, 14);
                    let y = row.center().y;
                    let sym = if c.window {
                        ic::APP_WINDOW
                    } else {
                        ic::MONITOR
                    };
                    if on {
                        solid(&p, row.left() + 23., y, sym, 21., FG);
                    } else {
                        icon(&p, row.left() + 23., y, sym, 21., DIM);
                    }
                    let w = row.width() - 84.;
                    fit(&p, row.left() + 46., y - 9., w, &c.title, bold(14.), FG);
                    fit(
                        &p,
                        row.left() + 46.,
                        y + 10.,
                        w,
                        &c.detail,
                        normal(12.5),
                        DIM,
                    );
                    if t > 0. {
                        solid(
                            &p,
                            row.right() - 20.,
                            y,
                            ic::CHECK_CIRCLE,
                            20.,
                            alpha(FG, t),
                        );
                    }
                    if res.clicked() && !on {
                        self.act(Action::ChooseSource(c.i));
                    }
                }
            },
        );
    }

    fn sound(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        text(&p, b.left() + 2., b.top() + 12., "Som", bold(15.), FG);
        let on = self.m.studio.tracks.iter().any(|t| t.on);
        let note = if self.m.studio.tracks[0].on && self.is_window() {
            "Sistema inclui outros aplicativos"
        } else if on {
            ""
        } else {
            "Sem som"
        };
        right(&p, b.right() - 8., b.top() + 12., note, normal(13.), DIM);
        self.mixer(ui, b.with_min_y(b.top() + 30.));
    }

    pub fn mixer(&mut self, ui: &mut Ui, b: Rect) {
        let tracks = self.m.studio.tracks.clone();
        const STEP: f32 = 46.;
        scroll(ui, b, "tracks", STEP * tracks.len() as f32, |ui, a| {
            let p = ui.painter().clone();
            let end = a.right() - 8.;
            for (k, t) in tracks.iter().enumerate() {
                let y = a.top() + (k as f32 + 0.5) * STEP;
                let sym = match k {
                    0 => ic::DESKTOP,
                    1 => ic::MICROPHONE,
                    _ => ic::APP_WINDOW,
                };
                let lit = ease(ui.ctx(), Id::new(("track-on", k)), t.on, 0.18);
                let ink = mix(DIM, FG, lit);
                icon(&p, a.left() + 13., y, sym, 20., ink);
                let gain_w = if t.on { 104. } else { 0. };
                let room = end - 60. - gain_w - a.left() - 34.;
                fit(&p, a.left() + 34., y, room, &t.name, bold(14.), ink);
                if t.on {
                    let slider = r(end - 60. - gain_w + 4., y - 14., gain_w - 14., 28.);
                    let mut gain = t.gain;
                    range(
                        ui,
                        slider,
                        ("gain", k),
                        &format!("Volume de {}", t.name),
                        &mut gain,
                    );
                    if gain != t.gain {
                        self.act(Action::Gain(k, gain));
                    }
                    let peak = self.bridge.peaks.get(k).copied().unwrap_or_default();
                    if peak > 0.01 {
                        p.rect_filled(
                            r(slider.left(), y + 9., slider.width() * peak.min(1.), 3.),
                            2,
                            MINT,
                        );
                    }
                }
                if switch(ui, end - 23., y, &t.name, t.on) {
                    self.act(Action::Track(k));
                }
            }
        });
    }
}
