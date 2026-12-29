//! The selected source stays in view while the four stages change around it.
use super::*;
use telei::capture::Target;
const STEPS: [Panel; 4] = [Panel::Source, Panel::Quality, Panel::Mixer, Panel::Preview];
const LABELS: [&str; 4] = ["Fonte", "Qualidade", "Áudio", "Prévia"];
const TITLES: [&str; 4] = [
    "O que você quer mostrar?",
    "Qualidade de vídeo",
    "Som da transmissão",
    "Tudo pronto?",
];
const NEXT: [&str; 4] = [
    "Qualidade",
    "Escolher áudio",
    "Ver prévia",
    "Iniciar transmissão",
];

impl App {
    fn source_name(&self) -> String {
        let i = self.m.studio.source;
        if self.m.real {
            match self.bridge.targets.get(i) {
                Some(Target::Monitor(_)) => format!("Monitor {}", i + 1),
                Some(Target::Window(_)) => "Janela".into(),
                None => "Escolha a fonte".into(),
            }
        } else {
            SOURCES[i].0.into()
        }
    }
    fn output(&self) -> String {
        if !self.m.real {
            return self.m.studio.format();
        }
        self.bridge.format(&self.m.studio).map_or_else(
            || "Sem fonte".into(),
            |f| format!("{} × {}  ·  {} fps  ·  {} Mb/s", f.w, f.h, f.fps, f.mbps),
        )
    }
    fn preview(&mut self, p: &Painter, view: Rect) {
        if self.m.real {
            self.bridge.picture(p, view);
        } else {
            self.stream(p, view, self.m.studio.source);
        }
    }
    pub fn studio(&mut self, ctx: &Context, stage: usize) {
        let screen = ctx.content_rect();
        let w = (screen.width() - 38.).min(944.);
        let h = (screen.height() - 32.).min(574.);
        let wide = w >= 822.;
        let left = if wide { (w * 0.43).min(401.) } else { 0. };
        let id = Id::new("studio");
        let modal = Modal::new(id)
            .area(Modal::default_area(id).fade_in(false))
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_rgba_premultiplied(8, 5, 17, 198))
            .show(ctx, |u| {
                let (_, shell) = u.allocate_space(vec2(w, h));
                let p = u.painter().clone();
                let x = shell.left() + left + 27.;
                let right = shell.right() - 27.;
                let y = shell.top();
                let rw = right - x;
                let offset = if self.m.reduced {
                    0.
                } else {
                    self.motion.sheet_offset(self.previous)
                };
                p.add(
                    epaint::Shadow {
                        offset: [0, 15],
                        blur: 60,
                        spread: 1,
                        color: Color32::from_black_alpha(145),
                    }
                    .as_shape(shell, 24),
                );
                gradient(&p, shell, 24., rgb(0x231e35), rgb(0x171522), false);
                if wide {
                    self.monitor(&p, r(shell.left() + 9., y + 9., left - 9., h - 18.), stage);
                }
                card(&p, shell, 24, CLEAR, rgb(0x554966));
                if close(u, right - 7., y + 35.) {
                    self.act(Action::Close)
                }
                if stage == 0 && self.presets.visible {
                    self.preset_list(u, r(x, y, rw, h));
                    return;
                }
                let step_w = (rw - 11.) / 4.;
                let progress = if self.m.reduced {
                    stage as f32
                } else {
                    ctx.animate_value_with_time(id.with("step-progress"), stage as f32, 0.23)
                };
                for (j, label) in LABELS.into_iter().enumerate() {
                    let cx = x + 15. + j as f32 * step_w;
                    let cy = y + 81.;
                    if j < 3 {
                        let start = pos2(cx + 14., cy);
                        let end = pos2(cx + step_w - 15., cy);
                        wire(&p, start, end, rgb(0x49405f), 1.4);
                        let travelled = (progress - j as f32).clamp(0., 1.);
                        if travelled > 0. {
                            let point = start.lerp(end, travelled);
                            wire(&p, start, point, IRIS, 1.5);
                            if travelled < 1. {
                                flare(&p, point, 5., IRIS)
                            }
                        }
                    }
                    let current = stage == j;
                    let tone = if j <= stage { IRIS } else { DIM };
                    if current {
                        gleam(&p, pos2(cx, cy), 26., IRIS, 0.34);
                    }
                    p.circle(
                        pos2(cx, cy),
                        if current { 10.5 } else { 8.5 },
                        if j < stage {
                            rgb(0x8350ee)
                        } else {
                            rgb(0x29253d)
                        },
                        Stroke::new(1.45f32, if j <= stage { IRIS } else { rgb(0x5a526b) }),
                    );
                    if current {
                        p.circle_filled(pos2(cx, cy), 4.8, IRIS);
                    }
                    if j < stage {
                        icon(&p, cx, cy, ic::CHECK, 12., FG);
                    }
                    text(
                        &p,
                        cx - 10.,
                        cy + 26.,
                        label,
                        bold(12.5),
                        if current { FG } else { tone },
                    );
                    if j < stage {
                        let resp = hit(
                            u,
                            r(cx - 13., cy - 14., step_w - 9., 52.),
                            ("step", j),
                            label,
                        );
                        let tone = hover(&resp);
                        if tone > 0. {
                            p.circle_stroke(
                                pos2(cx, cy),
                                14.,
                                Stroke::new(1.4f32, alpha(IRIS, tone)),
                            );
                        }
                        if resp.clicked() {
                            self.act(Action::Open(STEPS[j]))
                        }
                    }
                }
                eyebrow(
                    &p,
                    x,
                    y + 35.,
                    if self.presets.editing() {
                        "CONFIGURAR PRESET"
                    } else {
                        "TRANSMITIR TELA"
                    },
                    IRIS,
                );
                if !wide {
                    let source = self.m.studio.source;
                    tag(
                        &p,
                        r(right - 183., y + 21., 141., 27.),
                        &self.source_name(),
                        if self.m.real {
                            IRIS
                        } else {
                            COLORS[SOURCES[source].2]
                        },
                    );
                }
                if stage == 3 && self.presets.editing() {
                    u.put(
                        r(x, y + 131., rw, 39.),
                        text_field(&mut self.presets.name, "Nome do preset")
                            .char_limit(32)
                            .font(bold(17.)),
                    );
                } else {
                    title(&p, x, y + 151. + offset, rw, TITLES[stage], 25., FG);
                }
                let body = r(x, y + 183. + offset, rw, h - 273.);
                match stage {
                    0 => self.sources(u, body),
                    1 => self.video_settings(u, body),
                    2 => self.mixer(u, body),
                    _ => self.summary(u, body, wide),
                }
                line(&p, x, shell.bottom() - 77., rw);
                let cy = shell.bottom() - 39.;
                if btn(
                    u,
                    r(x, cy - 21., 113., 42.),
                    "back",
                    if stage > 0 { ic::ARROW_LEFT } else { "" },
                    if stage == 0 { "Cancelar" } else { "Voltar" },
                    Ghost,
                ) {
                    self.act(Action::Back)
                }
                if self.m.real
                    && stage == 0
                    && self.bridge.targets.get(self.m.studio.source).is_none()
                {
                    return;
                }
                if stage == 3 && self.presets.editing() {
                    if btn(
                        u,
                        r(right - 211., cy - 23., 211., 46.),
                        "save-preset",
                        ic::CHECK,
                        "Salvar preset",
                        Primary,
                    ) {
                        if self.presets.save_named(&mut self.m, &self.bridge) {
                            self.presets.open();
                            self.act(Action::Open(Panel::Source));
                        }
                    }
                    return;
                }
                if btn(
                    u,
                    r(right - 211., cy - 23., 211., 46.),
                    "studio-next",
                    if stage < 3 {
                        ic::ARROW_RIGHT
                    } else {
                        ic::SCREENCAST
                    },
                    if self.m.real && stage == 3 && !self.bridge.ready() {
                        "Aguardando prévia"
                    } else {
                        NEXT[stage]
                    },
                    Primary,
                ) {
                    self.act(if stage == 3 {
                        Action::Publish
                    } else {
                        Action::Open(STEPS[stage + 1])
                    })
                }
            });
        if modal.backdrop_response.clicked() {
            self.act(Action::Close)
        }
    }
    fn monitor(&mut self, p: &Painter, b: Rect, stage: usize) {
        let idx = self.m.studio.source;
        let name = self.source_name();
        let i = if self.m.real {
            idx % COLORS.len()
        } else {
            SOURCES[idx].2
        };
        let c = COLORS[i];
        let x = b.center().x;
        let y = b.top();
        let t = self.clock;
        self.sky
            .scene(p, b, i, 17., Scene::Planet, [0.28, 1.4], 0.82);
        gradient(p, b, 17., alpha(BG, 0.16), alpha(BG, 0.55), false);
        let q = p.with_clip_rect(b.shrink(2.).intersect(p.clip_rect()));
        route(
            &q,
            r(b.left() + 38., y + 49., b.width() - 66., 103.),
            t,
            alpha(c, 0.8),
        );
        let label = r(b.left() + 19., y + 18., 153., 28.);
        card(p, label, 10, alpha(BG, 0.54), alpha(c, 0.24));
        status(p, pos2(label.left() + 15., label.center().y), t, c);
        text(
            p,
            label.left() + 30.,
            label.center().y,
            if !self.m.real {
                "Prévia simulada"
            } else if stage == 3 {
                "Prévia local"
            } else if self.bridge.selected_window(&self.m.studio) {
                "Só a janela"
            } else {
                "Monitor inteiro"
            },
            bold(12.),
            FG,
        );
        let yy = b.center().y - 28. + (t * 1.2).sin() * 2.8;
        let sw = b.width() * 0.825;
        let view = center(x, yy, sw, sw * 0.5625);
        let pedestal = pos2(x, view.bottom() + 44.);
        for j in 0..3 {
            let d = j as f32;
            orbit(
                &q,
                pedestal,
                vec2(62. + d * 23., 9. + d * 4.),
                0.,
                (t * 0.65 + 2. * d) * if j == 1 { -1. } else { 1. },
                alpha(c, 0.88 - d * 0.19),
            );
        }
        gleam(&q, pedestal, 68., c, 0.42);
        let mut beam = Mesh::default();
        for (pt, a) in [
            (view.left_bottom(), 0.07),
            (view.right_bottom(), 0.07),
            (pedestal + vec2(42., 0.), 0.24),
            (pedestal - vec2(42., 0.), 0.24),
        ] {
            beam.colored_vertex(pt, alpha(c, a));
        }
        beam.add_triangle(0, 1, 2);
        beam.add_triangle(0, 2, 3);
        q.add(Shape::mesh(beam));
        let frame = view.expand(7.);
        glow(p, frame, 20, c, 0.92);
        gradient(p, frame, 20., mix(c, FG, 0.58), mix(c, BG, 0.52), false);
        card(p, frame.shrink(2.), 18, rgb(0x181429), rgb(0x292338));
        if self.m.real && stage != 3 {
            mid(p, x, yy, &name, head(21.), FG);
            mid(p, x, yy + 32., "Prévia na última etapa", normal(13.), SOFT);
        } else {
            self.preview(p, view);
        }
        p.circle_filled(pos2(x, frame.bottom() - 3.5), 1.45, c);
        for (j, (d, e)) in [(-0.42, -0.5), (0.38, 0.5), (-0.48, 0.26)]
            .into_iter()
            .enumerate()
        {
            flare(
                &q,
                pos2(x + sw * d, yy + view.height() * e),
                6. + 1.5 * (t * 1.7 + j as f32).sin(),
                FG,
            );
        }
        if stage == 2 && !self.m.real {
            let area = center(x, yy, sw - 32., 57.);
            card(p, area, 13, alpha(BG, 0.78), alpha(c, 0.24));
            let tracks = &self.m.studio.tracks;
            let vol = tracks
                .iter()
                .filter(|v| v.on)
                .map(|v| v.gain)
                .max()
                .unwrap_or(0) as f32
                / 100.;
            if vol == 0. {
                mid(p, x, yy, "Sem som", bold(14.), FG)
            } else {
                for j in -27..=27 {
                    let o = j as f32;
                    let f = ((t * 5. + o * 0.36).cos() * 0.5 + 0.5)
                        * ((o * 2.15 + t * 2.6).sin() * 0.42 + 0.57);
                    let h = 1. + vol * (f * 19. + 2.);
                    p.vline(
                        x + o * 4.3,
                        yy - h..=yy + h,
                        Stroke::new(2.3f32, mix(c, FG, f)),
                    );
                }
            }
        }
        let y = b.bottom() - 80.;
        if let Some(Target::Window(window)) = self.bridge.targets.get(idx) {
            fit(
                p,
                b.left() + 24.,
                y,
                b.width() - 48.,
                &window.title,
                head(18.),
                FG,
            );
        } else {
            mid(p, x, y, &name, head(24.), FG);
        }
        mid(p, x, y + 31., &self.output(), normal(14.), SOFT);
        card(p, b, 17, CLEAR, alpha(c, 0.26));
    }
    fn sources(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        if self.m.real {
            let selected = self.bridge.targets.get(self.m.studio.source);
            let hint = match selected {
                Some(Target::Monitor(_)) => "Monitor inteiro, com todas as janelas.",
                Some(Target::Window(_)) => "Somente esta janela, sem controle remoto.",
                None => "Selecione uma fonte disponível.",
            };
            fit(
                &p,
                b.left(),
                b.top() + 16.,
                b.width() - 124.,
                hint,
                normal(13.),
                SOFT,
            );
            if btn(
                ui,
                r(b.right() - 112., b.top(), 112., 32.),
                "refresh",
                ic::ARROW_CLOCKWISE,
                "Atualizar",
                Quiet,
            ) {
                self.bridge.refresh(&mut self.m);
            }
            let area = b.with_min_y(b.top() + 43.);
            scroll(
                ui,
                area,
                "sources",
                self.bridge.targets.len() as f32 * 60.,
                |u, b| {
                    for (i, source) in self.bridge.targets.iter().enumerate() {
                        let row = r(b.left(), b.top() + 60. * i as f32, b.width() - 12., 53.);
                        let (title, kind, glyph) = match source {
                            Target::Monitor(d) => (
                                format!("Monitor {}", i + 1),
                                if d.x == 0 && d.y == 0 {
                                    "Tela principal"
                                } else {
                                    "Tela"
                                },
                                ic::MONITOR,
                            ),
                            Target::Window(win) => (win.title.clone(), "Janela", ic::APP_WINDOW),
                        };
                        let res = hit(u, row, ("source", i), &title).on_hover_text(&title);
                        let selected = self.m.studio.source == i;
                        let p = u.painter();
                        glass(
                            p,
                            row,
                            12,
                            IRIS,
                            if selected { 1. } else { hover(&res) * 0.7 },
                        );
                        let cy = row.center().y;
                        icon(
                            p,
                            row.left() + 26.,
                            cy,
                            glyph,
                            21.,
                            if selected { IRIS } else { SOFT },
                        );
                        fit(
                            p,
                            row.left() + 50.,
                            cy - 9.,
                            row.width() - 96.,
                            &title,
                            bold(14.),
                            FG,
                        );
                        let (w, h) = source.size();
                        text(
                            p,
                            row.left() + 50.,
                            cy + 10.,
                            format!("{kind}  ·  {w} × {h}"),
                            normal(12.),
                            SOFT,
                        );
                        if selected {
                            icon(p, row.right() - 22., cy, ic::CHECK_CIRCLE, 19., MINT);
                        }
                        if res.clicked() {
                            self.cmd = Some(Action::ChooseSource(i));
                        }
                    }
                },
            );
            return;
        }
        let step = b.height() / 4.;
        for (i, (name, info, w)) in SOURCES.iter().enumerate() {
            let a = r(b.left(), b.top() + i as f32 * step, b.width(), step - 7.);
            let res = hit(ui, a, ("source", i), name);
            let cur = self.m.studio.source == i;
            let t = ui.ctx().animate_bool_with_time(
                res.id.with("selected"),
                cur,
                ui.style().animation_time,
            );
            let cy = a.center().y;
            let c = COLORS[*w];
            glass(&p, a, 13, c, hover(&res) * 0.72 + t);
            let media = r(a.left() + 7., a.top() + 6., 86., a.height() - 12.);
            self.sky.panorama(&p, media, *w, 8., i == 2);
            if i == 2 {
                self.art.pilot(&p, media.center().x, cy, media.height(), 3)
            }
            if i == 3 {
                pulse(&p, media.center().x, cy, FG, self.clock, 0.78)
            }
            text(&p, a.left() + 109., cy - 9., name, bold(15.), FG);
            text(&p, a.left() + 109., cy + 11., info, normal(12.5), SOFT);
            let dot = pos2(a.right() - 28., cy);
            p.circle_stroke(dot, 9., Stroke::new(1.5f32, mix(rgb(0x69617d), c, t)));
            if t > 0. {
                p.circle_filled(dot, 5.1 * t, c);
                card(&p, a, 13, CLEAR, alpha(c, t * 0.71));
            }
            if res.clicked() {
                self.act(Action::ChooseSource(i))
            }
        }
    }
    fn video_settings(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let s = &self.m.studio;
        let row = (b.height() - 19.) / 4.;
        for (k, (label, values)) in [
            ("Resolução máxima", &[720, 1080, 1440][..]),
            ("Quadros por segundo", &[30, 60][..]),
            ("Taxa de bits por pessoa", &[4, 8, 12, 18, 24, 36, 50][..]),
            ("Perfil", &[0, 1, 2][..]),
        ]
        .into_iter()
        .enumerate()
        {
            let y = b.top() + k as f32 * row;
            text(&p, b.left(), y + 10., label, bold(14.), FG);
            if k == 2 {
                p.text(
                    pos2(b.right(), y + 10.),
                    Align2::RIGHT_CENTER,
                    "Mb/s",
                    normal(13.),
                    DIM,
                );
            }
            let step = (b.width() + 8.) / values.len() as f32;
            for (j, &val) in values.iter().enumerate() {
                let a = r(
                    b.left() + step * j as f32,
                    y + 26.,
                    step - 8.,
                    (row - 32.).min(44.),
                );
                let on = if k == 3 {
                    s.profile as u32
                } else {
                    [s.res, s.fps, s.rate][k]
                } == val;
                if btn(
                    ui,
                    a,
                    ("format", k, j),
                    if on && k < 2 { ic::CHECK } else { "" },
                    &if k == 3 {
                        crate::model::PROFILES[val as usize].to_string()
                    } else {
                        format!("{val}{}", ["p", " fps", ""][k])
                    },
                    if on { Selected } else { Quiet },
                ) {
                    self.cmd = Some(match k {
                        0 => Action::Resolution(val),
                        1 => Action::FrameRate(val),
                        2 => Action::BitRate(val),
                        _ => Action::SetProfile(val as usize),
                    });
                }
            }
        }
        text(
            &p,
            b.left(),
            b.bottom() - 7.,
            format!("Saída estimada   ·   {}", self.output()),
            normal(13.),
            SOFT,
        );
    }
    pub fn mixer(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let body = b.with_max_y(b.bottom() - 32.);
        let step = if self.m.real { 46. } else { body.height() / 5. };
        scroll(
            ui,
            body,
            "tracks",
            step * self.m.studio.tracks.len() as f32,
            |ui, b| {
                let w = b.width() - 12.;
                let x = b.left();
                let end = b.right() - 12.;
                for (k, t) in self.m.studio.tracks.iter().enumerate() {
                    let p = ui.painter().clone();
                    let cy = b.top() + (k as f32 + 0.5) * step;
                    let glyph = [
                        ic::DESKTOP,
                        ic::MICROPHONE,
                        ic::GAME_CONTROLLER,
                        ic::MUSIC_NOTES,
                        ic::GLOBE,
                    ][k.min(4)];
                    let c = [IRIS, MINT, COLORS[3], COLORS[4], COLORS[1]][k.min(4)];
                    lamp(
                        &p,
                        x + 17.,
                        cy,
                        step.min(38.) - 4.,
                        glyph,
                        if t.on { c } else { DIM },
                    );
                    fit(
                        ui.painter(),
                        x + 45.,
                        cy,
                        105.,
                        &t.name,
                        bold(13.5),
                        if t.on { FG } else { SOFT },
                    );
                    let mut gain = t.gain;
                    let slider = r(x + 157., cy - 11., w - 280., 22.);
                    range(ui, slider, ("gain", k), &t.name, &mut gain);
                    if gain != t.gain {
                        self.cmd = Some(Action::Gain(k, gain))
                    }
                    if t.on {
                        let val = if self.m.real {
                            self.bridge.peaks.get(k).copied().unwrap_or_default()
                        } else {
                            (0.69
                                + 0.13 * (self.clock * 7. + k as f32).sin()
                                + 0.1 * (self.clock * 13.).cos())
                                * gain as f32
                                / 100.
                        };
                        p.hline(
                            slider.left()..=slider.left() + slider.width() * val,
                            cy + 10.,
                            Stroke::new(1.6f32, c),
                        );
                    }
                    text(
                        &p,
                        end - 100.,
                        cy,
                        format!("{}%", t.gain),
                        normal(13.),
                        SOFT,
                    );
                    if switch(ui, end - 23., cy, &t.name, t.on) {
                        self.cmd = Some(Action::Track(k))
                    }
                }
            },
        );
        text(
            &p,
            b.left(),
            b.bottom() - 9.,
            if self.bridge.selected_window(&self.m.studio) {
                "Sistema envia todo o som do PC, inclusive de outras janelas."
            } else if self.m.real {
                "O áudio ativado será enviado aos espectadores."
            } else {
                "Selecione o sistema ou os aplicativos. Áudio simulado."
            },
            normal(12.5),
            DIM,
        );
    }
    fn summary(&mut self, ui: &mut Ui, b: Rect, wide: bool) {
        let p = ui.painter().clone();
        let step = b.height() / 4.;
        let s = &self.m.studio;
        let tracks: Vec<_> = s
            .tracks
            .iter()
            .filter(|t| t.on)
            .map(|t| t.name.as_str())
            .collect();
        let name = self.m.room_name(self.m.voice.unwrap());
        let labels = [
            match self.bridge.targets.get(s.source) {
                Some(Target::Window(w)) => (ic::APP_WINDOW, "Janela", w.title.clone()),
                _ => (ic::MONITOR, "Fonte", self.source_name()),
            },
            (ic::VIDEO_CAMERA, "Imagem", self.output()),
            (
                ic::FADERS,
                "Áudio",
                if tracks.is_empty() {
                    "Sem áudio".into()
                } else {
                    tracks.join(", ")
                },
            ),
            (
                ic::LOCK_SIMPLE,
                "Quem está no canal pode assistir",
                if self.bridge.selected_window(s) {
                    "Somente visualização".into()
                } else {
                    format!("{name}  ·  Controle bloqueado")
                },
            ),
        ];
        for (j, (sym, caption, value)) in labels.iter().enumerate() {
            let row = r(b.left(), b.top() + step * j as f32, b.width(), step);
            let x = b.left();
            let cy = row.center().y;
            let thumb = !wide && j == 0;
            if thumb {
                self.preview(&p, center(x + 56., cy, 107., step - 8.))
            } else {
                lamp(&p, x + 22., cy, 38., sym, if j == 3 { MINT } else { IRIS })
            }
            let xx = if thumb { x + 126. } else { x + 58. };
            text(&p, xx, cy - 11., caption, normal(12.5), SOFT);
            fit(
                &p,
                xx,
                cy + 11.,
                row.right() - xx - 36.,
                value,
                bold(14.5),
                FG,
            );
            if j < 3 {
                let res = hit(ui, row, ("summary", j), caption);
                light(&res);
                icon(&p, row.right() - 18., cy, ic::PENCIL_SIMPLE, 18., DIM);
                if res.clicked() {
                    self.act(Action::Open(STEPS[j]))
                }
                line(&p, x + 56., row.bottom(), row.width() - 59.);
            }
        }
    }
}
