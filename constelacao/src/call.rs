use super::*;

impl App {
    pub fn call(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let pad = if b.width() > 925. {
            33.
        } else if b.width() > 655. {
            22.
        } else {
            13.
        };
        let short = b.height() < 620.;
        let gap = if short { 10. } else { 14. };
        let dock = if short { 82. } else { 104. };
        let stage = r(
            b.left() + pad,
            b.top() + if short { 14. } else { 24. },
            b.width() - 2. * pad,
            b.height() - dock - if short { 20. } else { 28. },
        );
        let crew = self.m.members();
        let focus = self.m.focus.filter(|i| crew.contains(i));
        if self.m.live.is_some() || focus.is_some() {
            let sh = (stage.height() * 0.20).clamp(66., 126.);
            let view = stage.with_max_y(stage.bottom() - sh - gap);
            if self.m.live.is_some() {
                if self.m.real {
                    self.bridge.picture(&p, view);
                } else {
                    self.stream(&p, view, self.m.studio.source);
                }
                let cnt = self
                    .m
                    .access
                    .iter()
                    .filter(|s| matches!(s, Access::Watching(_)))
                    .count();
                let lbl = if let Some(i) = self.m.controller() {
                    format!(
                        "{} controla  ·  F8 revoga",
                        if self.m.real {
                            &self.bridge.viewers[i].name
                        } else {
                            self.m.name(i)
                        }
                    )
                } else {
                    format!("{} assistindo", cnt)
                };
                let box1 = r(
                    view.left() + 12.,
                    view.top() + 12.,
                    if self.m.real { 98. } else { 178. },
                    31.,
                );
                card(&p, box1, 10, alpha(BG, 0.89), alpha(FG, 0.15));
                p.circle_filled(box1.left_center() + vec2(15., 0.), 4., ROSE);
                text(
                    &p,
                    box1.left() + 27.,
                    box1.center().y,
                    if self.m.real {
                        "AO VIVO"
                    } else {
                        "AO VIVO  ·  DEMO"
                    },
                    bold(12.),
                    FG,
                );
                let res = hit(
                    ui,
                    r(view.right() - 207., view.top() + 12., 195., 32.),
                    "status",
                    "Gerenciar permissões",
                );
                card(
                    &p,
                    res.rect,
                    10,
                    alpha(BG, 0.92),
                    alpha(FG, 0.2 + hover(&res) * 0.4),
                );
                fit(
                    &p,
                    res.rect.left() + 13.,
                    res.rect.center().y,
                    165.,
                    &lbl,
                    bold(13.),
                    FG,
                );
                if res.clicked() {
                    self.act(Action::Open(Panel::Controls))
                }
                if let Some(i) = self
                    .m
                    .access
                    .iter()
                    .enumerate()
                    .position(|(i, a)| *a == Access::Pending || self.bridge.viewers[i].request)
                {
                    let tile = r(
                        view.left() + 14.,
                        view.bottom() - 60.,
                        (view.width() - 28.).min(414.),
                        46.,
                    );
                    card(&p, tile, 12, alpha(BG, 0.94), rgb(0x675184));
                    if self.m.real {
                        icon(&p, tile.left() + 26., tile.center().y, ic::USER, 18., IRIS)
                    } else {
                        self.art
                            .avatar(&p, tile.left() + 26., tile.center().y, 27., 1, 0.);
                    }
                    let peer = &self.bridge.viewers[i];
                    fit(
                        &p,
                        tile.left() + 49.,
                        tile.center().y,
                        tile.width() - 160.,
                        &if self.m.real {
                            format!(
                                "{} {}",
                                peer.name,
                                if peer.request {
                                    "pediu controle"
                                } else {
                                    "quer assistir"
                                }
                            )
                        } else {
                            "Luna quer assistir".into()
                        },
                        bold(13.),
                        FG,
                    );
                    if btn(
                        ui,
                        r(tile.right() - 103., tile.top() + 6., 96., 34.),
                        "review",
                        "",
                        "Analisar",
                        Selected,
                    ) {
                        self.act(Action::Open(Panel::Controls))
                    }
                }
            } else if let Some(i) = focus {
                self.tile(ui, view, i, false);
            }
            let tw = (stage.width() - gap * (crew.len() - 1) as f32) / crew.len() as f32;
            for (k, i) in crew.into_iter().enumerate() {
                if Some(i) == focus && self.m.live.is_none() {
                    continue;
                }
                let area = r(
                    stage.left() + k as f32 * (tw + gap),
                    stage.bottom() - sh,
                    tw,
                    sh,
                );
                self.tile(ui, area, i, true);
            }
            if let Some(i) = focus
                && self.m.live.is_none()
            {
                let k = self.m.members().iter().position(|v| *v == i).unwrap();
                let a = r(
                    stage.left() + k as f32 * (tw + gap),
                    stage.bottom() - sh,
                    tw,
                    sh,
                );
                if if tw > 115. {
                    btn(ui, a, "grid", ic::SQUARES_FOUR, "Grade", Quiet)
                } else {
                    tool(ui, a, "Voltar à grade", ic::SQUARES_FOUR, IRIS)
                } {
                    self.act(Action::Grid)
                }
            }
        } else {
            let n = crew.len();
            let cols = if n == 1 || n == 2 && stage.aspect_ratio() < 2.2 {
                1
            } else if n >= 3 && stage.aspect_ratio() > 1.96 {
                3
            } else {
                2
            };
            let rows = n.div_ceil(cols);
            let width = (stage.width() - gap * (cols - 1) as f32) / cols as f32;
            let height = (stage.height() - gap * (rows - 1) as f32) / rows as f32;
            for (k, i) in crew.into_iter().enumerate() {
                let offset = if k == n - 1 && n % cols == 1 {
                    (stage.width() - width) * 0.5
                } else {
                    (k % cols) as f32 * (width + gap)
                };
                let tile = r(
                    stage.left() + offset,
                    stage.top() + (k / cols) as f32 * (height + gap),
                    width,
                    height,
                );
                self.tile(ui, tile, i, false);
            }
        }
        let y = b.bottom() - dock / 2. - if short { 2. } else { 7. };
        self.dock(ui, b.center().x, y, b.width() - pad * 2., short);
    }
    fn tile(&mut self, ui: &mut Ui, b: Rect, i: usize, small: bool) {
        let b = self.motion.tile(i, b, self.previous, !self.m.reduced);
        let p = ui.painter().clone();
        let v = if self.m.real {
            self.online.levels[i]
        } else {
            self.levels[i]
        };
        let avatar = self.m.people[i].avatar;
        let res = hit(ui, b, ("tile", i), self.m.name(i));
        let hot = hover(&res);
        let accent = COLORS[avatar];
        let rad = if small { 12 } else { 18 };
        glow(&p, b, rad, accent, v[1] * 0.94 + hot * 0.26);
        self.sky
            .paint(&p, b, avatar, rad as f32, hot, v, [0.5, 1., 0., 1.]);
        if !small && self.m.real && b.height() < 92. {
            let plate = r(
                b.left() + 6.,
                b.bottom() - 26.,
                (b.width() * 0.41).min(118.),
                20.,
            );
            card(&p, plate, 7, alpha(BG, 0.85), alpha(FG, 0.12));
            fit(
                &p,
                plate.left() + 7.,
                plate.center().y,
                plate.width() - 12.,
                self.m.name(i),
                bold(11.5),
                FG,
            );
        }
        if !small && b.height() >= 92. && b.width() >= 185. {
            let slim = b.height() < 167. || b.width() < 320.;
            let name = if i == 0 {
                format!("{} (você)", self.m.name(i))
            } else {
                self.m.name(i).to_string()
            };
            let f = bold(if slim { 12. } else { 13.5 });
            let w = (p.layout_no_wrap(name.clone(), f.clone(), FG).size().x + 47.)
                .min(b.width() * 0.72);
            let h = if slim { 25. } else { 32. };
            let pad = if slim { 9. } else { 15. };
            let plate = r(b.left() + pad, b.bottom() - h - pad, w, h);
            card(&p, plate, 10, alpha(rgb(0x100c1c), 0.92), alpha(FG, 0.15));
            let y = plate.center().y;
            if v[1] > 0.3 {
                pulse(&p, plate.left() + 17., y, accent, self.clock, v[0]);
            } else if (self.m.real && !self.online.mic_on(i))
                || (!self.m.real && i == 0 && !self.m.mic)
            {
                icon(&p, plate.left() + 17., y, ic::MICROPHONE_SLASH, 16., ROSE);
            } else {
                icon(&p, plate.left() + 17., y, ic::MICROPHONE, 16., FG);
            }
            fit(&p, plate.left() + 33., y, w - 40., &name, f, FG);
            if hot > 0.1 || self.m.focus == Some(i) {
                let a = center(b.right() - 28., b.top() + 27., 32., 32.);
                let t = if self.m.focus == Some(i) { 1. } else { hot };
                card(&p, a, 10, alpha(BG, t * 0.78), alpha(FG, 0.18 * t));
                icon(
                    &p,
                    a.center().x,
                    a.center().y,
                    if self.m.focus == Some(i) {
                        ic::CORNERS_IN
                    } else {
                        ic::CORNERS_OUT
                    },
                    17.,
                    alpha(FG, t),
                );
            }
            if i == 0 && self.m.mic && !self.m.real {
                tag(
                    &p,
                    r(b.left() + 13., b.top() + 13., 66., 23.),
                    "LOCAL",
                    MINT,
                );
            }
        }
        if self.m.real && self.online.on_air(i) && self.m.live.is_none() {
            let badge = r(
                b.left() + 10.,
                b.top() + 10.,
                if b.width() < 133. { 34. } else { 103. },
                31.,
            );
            card(&p, badge, 10, alpha(BG, 0.9), alpha(ROSE, 0.65));
            solid(
                &p,
                badge.left() + 17.,
                badge.center().y,
                ic::PLAY,
                17.,
                ROSE,
            );
            if b.width() >= 133. {
                text(
                    &p,
                    badge.left() + 33.,
                    badge.center().y,
                    "Assistir",
                    bold(14.),
                    FG,
                );
            }
            if res.on_hover_text("Pedir para assistir à tela").clicked() {
                self.request_screen(i);
            }
            return;
        }
        if res
            .on_hover_text(if self.m.live.is_some() {
                self.m.name(i)
            } else if self.m.focus == Some(i) {
                "Voltar à grade"
            } else {
                "Focar participante"
            })
            .clicked()
        {
            if self.m.real && self.m.live.is_some() {
                return;
            }
            self.act(if self.m.live.is_some() {
                Action::Go(Page::Profile(i))
            } else {
                Action::Focus(i)
            })
        }
    }
    fn dock(&mut self, ui: &mut Ui, cx: f32, y: f32, width: f32, short: bool) {
        let p = ui.painter().clone();
        let narrow = width < 615.;
        let live = self.m.live.is_some();
        let h = if short || narrow { 46. } else { 52. };
        let gap = if narrow { 6. } else { 10. };
        let main = if narrow { 160. } else { 213. };
        let w = if narrow {
            main + 4. * h + 4. * gap + 22.
        } else {
            main + 6. * h + 6. * gap + 61.
        };
        let b = center(cx, y, w, h + 24.);
        p.add(
            epaint::Shadow {
                offset: [0, 10],
                blur: 41,
                spread: 0,
                color: alpha(rgb(0x773bf5), 0.39),
            }
            .as_shape(center(cx - 49., y, main * 1.34, h + 3.), 23),
        );
        glow(&p, b, 24, rgb(0x7842e9), 0.23);
        gradient(&p, b, 24., rgb(0x29253c), rgb(0x1c192a), false);
        card(&p, b, 24, CLEAR, rgb(0x47405a));
        let mut x = b.left() + if narrow { 11. } else { 15. };
        let mic = if self.m.real {
            self.online.mic
        } else {
            self.m.mic
        };
        let muted = if self.m.real {
            self.online.muted
        } else {
            self.m.muted
        };
        for (id, glyph, label, col, cmd) in [
            (
                0,
                if mic {
                    ic::MICROPHONE
                } else {
                    ic::MICROPHONE_SLASH
                },
                if mic {
                    "Desligar microfone"
                } else {
                    if self.m.real {
                        "Ativar microfone no canal"
                    } else {
                        "Testar microfone local"
                    }
                },
                if mic { MINT } else { ROSE },
                Action::Mic,
            ),
            (
                1,
                if muted {
                    ic::SPEAKER_SLASH
                } else {
                    ic::HEADPHONES
                },
                if !self.m.real {
                    "Som da demonstração"
                } else if muted {
                    "Ouvir canal"
                } else {
                    "Silenciar canal"
                },
                SOFT,
                Action::Mute,
            ),
        ] {
            let area = r(x, y - h / 2., h, h);
            let res = hit(ui, area, ("dock", id), label);
            card(
                &p,
                area,
                16,
                mix(rgb(0x363047), rgb(0x48405f), hover(&res)),
                rgb(0x524960),
            );
            icon(&p, area.center().x, y, glyph, 23., col);
            if res.on_hover_text(label).clicked() {
                self.act(cmd)
            }
            x += h + gap;
        }
        if !narrow {
            p.vline(
                x + 5.,
                (y - 17.)..=(y + 17.),
                Stroke::new(1.0f32, rgb(0x4c4460)),
            );
            x += 20.;
        }
        if btn(
            ui,
            r(x, y - h / 2., main, h),
            "share",
            if live {
                ic::STOP_CIRCLE
            } else {
                ic::SCREENCAST
            },
            if live {
                if narrow {
                    "Encerrar"
                } else {
                    "Parar transmissão"
                }
            } else if narrow {
                "Transmitir"
            } else {
                "Transmitir tela"
            },
            if live { Danger } else { Primary },
        ) {
            self.act(Action::Open(if live { Panel::End } else { Panel::Source }))
        }
        x += main + gap;
        for (i, glyph, label, a) in [
            (
                0,
                ic::SLIDERS_HORIZONTAL,
                "Mixer de áudio",
                Action::Open(if live {
                    Panel::Mixer
                } else {
                    Panel::MixSettings
                }),
            ),
            (
                1,
                ic::CURSOR_CLICK,
                "Permissões de controle",
                Action::Open(Panel::Controls),
            ),
            (
                2,
                ic::DOTS_THREE,
                "Mais opções",
                Action::Open(Panel::Options),
            ),
        ] {
            if narrow && (i == 0 || i == 1) {
                continue;
            }
            if tool(
                ui,
                r(x, y - h / 2., h, h),
                label,
                glyph,
                if i == 1 && self.m.controller().is_some() {
                    ROSE
                } else {
                    FG
                },
            ) {
                self.act(a)
            }
            x += h + gap;
        }
        let end = r(
            x,
            y - h / 2.,
            b.right() - x - if narrow { 11. } else { 14. },
            h,
        );
        let res = hit(ui, end, "hangup", "Sair da chamada");
        let t = hover(&res);
        gradient(
            &p,
            end,
            16.,
            mix(rgb(0xf35f7c), ROSE, t),
            rgb(0xd23f5c),
            false,
        );
        card(&p, end, 16, CLEAR, rgb(0xff829e));
        solid(&p, end.center().x, y, ic::PHONE_DISCONNECT, 25., FG);
        if res.on_hover_text("Sair da chamada").clicked() {
            self.leave_call()
        }
    }
    pub fn stream(&mut self, p: &Painter, b: Rect, source: usize) {
        let (name, _, i) = SOURCES[source];
        let mini = b.width() < 360.;
        self.sky.panorama(p, b, i, 14., source == 2);
        let k = (b.width() / 660.).min(b.height() / 315.).clamp(0.25, 1.65);
        let x = b.center().x;
        let y = b.center().y;
        if source == 3 && b.width() < 170. {
            solid(p, x, y, ic::MUSIC_NOTES, 23., FG);
        } else if source == 2 && b.width() < 170. {
            self.art.pilot(p, x, y, 0.88 * b.height(), 3);
        } else if source < 2 {
            let bar = center(x, b.bottom() - k * 28., k * 164., k * 34.);
            card(p, bar, 9, alpha(BG, 0.75), alpha(FG, 0.2));
            for (j, sym) in [
                ic::FOLDER,
                ic::GLOBE,
                ic::GAME_CONTROLLER,
                ic::MUSIC_NOTES,
                ic::IMAGE,
            ]
            .into_iter()
            .enumerate()
            {
                solid(
                    p,
                    x + (j as f32 - 2.) * 30. * k,
                    bar.center().y,
                    sym,
                    19. * k,
                    COLORS[j],
                );
            }
            if !mini {
                gradient(p, b, 14., alpha(BG, 0.32), alpha(BG, 0.19), false);
                mid(p, x, y - 13. * k, "20:24", head(56. * k), FG);
                mid(
                    p,
                    x,
                    y + 27. * k,
                    "Domingo, 20 de dezembro",
                    bold(14. * k),
                    FG,
                );
            }
        } else if source == 2 {
            gradient(p, b, 14., alpha(rgb(0x170818), 0.83), CLEAR, true);
            let clip = p.with_clip_rect(p.clip_rect().intersect(b.shrink(3.)));
            let gold = rgb(0xffcf80);
            let t = self.clock;
            let at = pos2(x + 136. * k, y - 12. * k);
            gleam(&clip, at, 136. * k, gold, 0.29);
            for j in 0..28 {
                let u = j as f32;
                let loc = pos2(
                    x + k * ((u * 222.61 + 4. * t + 4. * u.cos()).rem_euclid(634.) - 317.),
                    y + k * (141. - (u * 116.13 + 9. * t).rem_euclid(284.)),
                );
                let value = 0.4 + 0.38 * (1.8 * t + u * 4.).sin();
                wire(
                    &clip,
                    loc,
                    loc + vec2(2., -3.2) * k,
                    alpha(gold, value),
                    k * 1.1,
                );
            }
            for j in 0..80 {
                let a = std::f32::consts::TAU * j as f32 / 80. + 0.032 * t;
                let major = j % 10 == 0;
                let d = vec2(a.cos(), a.sin()) * k;
                wire(
                    &clip,
                    at + d * 100.,
                    at + d * if major { 112. } else { 104. },
                    alpha(gold, if major { 0.95 } else { 0.44 }),
                    k.max(0.8),
                );
            }
            orbit(&clip, at, vec2(97., 97.) * k, 0., t * 0.2, gold);
            orbit(&clip, at, vec2(118., 57.) * k, -0.63, t * 0.35 + 3., gold);
            self.floating(&clip, at, 204. * k, 3);
            let left = x - 255. * k;
            wire(
                &clip,
                pos2(left, y - 66. * k),
                pos2(left + 43. * k, y - 66. * k),
                gold,
                k,
            );
            flare(&clip, pos2(left + 46. * k, y - 66. * k), 6. * k, gold);
            text(
                p,
                left + 61. * k,
                y - 66. * k,
                "CAPÍTULO    04",
                bold((13. * k).max(7.)),
                gold,
            );
            title(
                p,
                left - 3. * k,
                y - 17. * k,
                301. * k,
                "Horizonte",
                59. * k,
                FG,
            );
            text(
                p,
                left,
                y + 31. * k,
                "O vale das torres",
                normal(21. * k),
                FG,
            );
            for j in 0..8 {
                let pt = pos2(left + (4. + j as f32 * 18.) * k, y + 70. * k);
                let size = if j == 3 { 6. } else { 3. };
                let d = vec2(size * k, 0.);
                let e = d.rot90();
                p.add(Shape::convex_polygon(
                    vec![pt + d, pt + e, pt - d, pt - e],
                    if j == 3 { gold } else { alpha(FG, 0.53) },
                    Stroke::NONE,
                ));
                if j == 3 {
                    gleam(p, pt, 14. * k, gold, 0.44)
                }
            }
        } else {
            let t = self.clock;
            let c = COLORS[4];
            gradient(p, b, 14., CLEAR, alpha(BG, 0.64), true);
            let at = pos2(x - 145. * k, y - 5. * k);
            gleam(p, at, 146. * k, c, 0.35);
            p.circle(at, k * 105., rgb(0x0d0b22), Stroke::new(1.5 * k, c));
            for j in 0..22 {
                let rad = (39. + j as f32 * 3.) * k;
                p.circle_stroke(
                    at,
                    rad,
                    Stroke::new(0.88 * k, alpha(c, 0.14 + 0.08 * (j as f32).sin())),
                );
            }
            for j in 0..2 {
                for band in 0..6 {
                    let a = j as f32 * std::f32::consts::PI + 0.36 + 0.21 * (t * 1.6).sin();
                    let arc = (0..20)
                        .map(|i| {
                            orbit_pos(
                                at,
                                vec2(1., 1.) * (52. + band as f32 * 9.) * k,
                                0.,
                                a + i as f32 * 0.031,
                            )
                        })
                        .collect();
                    p.add(Shape::line(
                        arc,
                        Stroke::new(7. * k, alpha(c, 0.08 + band as f32 * 0.016)),
                    ));
                }
            }
            p.circle(at, k * 36., rgb(0x532fa1), Stroke::new(k, c));
            for j in 0..7 {
                let d = vec2(27., 27.) * k;
                let loc = orbit_pos(at, d, 0., t * 1.65 + j as f32 * 0.88);
                p.circle_filled(loc, k * 2.1, FG);
            }
            p.circle_filled(at, k * 8., FG);
            let a = at + vec2(95., -91.) * k;
            let b_width = b.width();
            let b = a + vec2(-5., 91.) * k;
            let end = b + vec2(-39., 39.) * k;
            wire(p, a, b, FG, k * 5.);
            wire(p, b, end, FG, k * 5.);
            wire(p, end.lerp(b, 0.36), end, c, k * 13.);
            p.circle(a, k * 14., rgb(0x524692), Stroke::new(3. * k, FG));
            if b_width > 240. {
                let left = x + 8. * k;
                text(p, left, y - 74. * k, "TOCANDO AGORA", bold(13. * k), c);
                title(p, left - 2. * k, y - 34. * k, 264. * k, name, 45. * k, FG);
                text(
                    p,
                    left,
                    y + 6. * k,
                    "Órbita   /   Lado B",
                    normal(17. * k),
                    SOFT,
                );
                for j in 0..48 {
                    let u = j as f32;
                    let h = k
                        * (4. + (24. - (24. - u).abs()) * (0.8 + 0.6 * (t * 3.1 + u * 0.84).cos()));
                    let cy = y + 66. * k;
                    p.vline(
                        left + u * 5.1 * k,
                        (cy - h)..=(cy + h),
                        Stroke::new(k * 2.8, mix(c, FG, 0.4 + 0.4 * (t - u * 0.08).sin())),
                    );
                }
            } else {
                solid(p, x + 95. * k, y, ic::MUSIC_NOTES, 23., FG)
            }
        }
        card(p, b, 14, CLEAR, alpha(FG, 0.2));
    }
    pub fn watch(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let v = b.shrink2(vec2(22., 18.));
        let tight = v.width() < 680.;
        let h = (v.width() * 9. / 16.).min(v.height() - 108.);
        let view = center(
            v.center().x,
            v.top() + (v.height() - 94.) * 0.5,
            (h * 16. / 9.).min(v.width()),
            h,
        );
        gleam(
            &p.with_clip_rect(p.clip_rect().intersect(b)),
            view.center(),
            view.width() * 0.76,
            COLORS[3],
            0.10,
        );
        if self.m.real && !self.bridge.ready() {
            self.sky
                .scene(&p, view, 0, 19., Scene::Dust, [0.7, 1.1], 0.82);
            let c = view.center();
            let d = (view.height() * 0.5).min(178.);
            satellite(&p, c - vec2(0., d * 0.28), d, self.clock, IRIS);
            mid(
                &p,
                c.x,
                c.y + d * 0.31,
                "Aguardando aprovação",
                head(21.),
                FG,
            );
            mid(
                &p,
                c.x,
                c.y + d * 0.31 + 29.,
                &if self.bridge.code.is_empty() {
                    "Conectando ao anfitrião…".into()
                } else {
                    format!("Confira seu código por voz   ·   {}", self.bridge.code)
                },
                normal(14.),
                SOFT,
            );
        } else if self.m.real {
            let frame = self.bridge.picture(&p, view);
            if self.m.guest == Guest::Using && !self.drawer && self.m.panel.is_none() {
                self.bridge.forward(ui, frame);
                card(&p, frame, 3, CLEAR, MINT);
            }
        } else {
            self.stream(&p, view, 2);
            let plate = r(view.left() + 14., view.top() + 14., 178., 31.);
            card(&p, plate, 10, alpha(BG, 0.82), alpha(FG, 0.18));
            status(
                &p,
                pos2(plate.left() + 17., plate.center().y),
                self.clock,
                ROSE,
            );
            text(
                &p,
                plate.left() + 31.,
                plate.center().y,
                "AO VIVO   ·   1080p 60",
                bold(12.),
                FG,
            );
            if self.m.guest == Guest::Using {
                card(&p, view, 14, CLEAR, MINT);
                if let Some(pos) = ui
                    .input(|i| i.pointer.hover_pos())
                    .filter(|pos| view.contains(*pos))
                {
                    p.circle_stroke(pos, 14., Stroke::new(1.8f32, MINT));
                }
                let area = center(view.center().x, view.bottom() - 34., 258., 34.);
                card(&p, area, 12, alpha(BG, 0.91), LINE);
                mid(
                    &p,
                    area.center().x,
                    area.center().y,
                    "Mouse simulado  ·  Esc para pausar",
                    bold(13.),
                    MINT,
                );
            }
        }
        let x = v.left();
        let y = v.bottom() - 38.;
        gradient(
            &p,
            r(x, y - 36., v.width(), 72.),
            18.,
            PANEL,
            rgb(0x1b1828),
            false,
        );
        card(&p, r(x, y - 36., v.width(), 72.), 18, CLEAR, LINE);
        if v.width() > 760. && !self.m.real {
            let ux = v.center().x - 76.;
            self.art.avatar(&p, ux, y, 41., self.m.people[1].avatar, 0.);
            text(&p, ux + 30., y - 10., "Luna", bold(14.), FG);
            text(&p, ux + 30., y + 10., "Horizonte", normal(13.), SOFT);
        }
        let mut volume = self.m.volume;
        if tool(
            ui,
            center(x + 30., y, 33., 36.),
            if self.m.real {
                "Som da transmissão"
            } else {
                "Som da transmissão simulada"
            },
            if self.m.volume == 0 {
                ic::SPEAKER_SLASH
            } else {
                ic::SPEAKER_HIGH
            },
            SOFT,
        ) {
            volume = if self.m.volume > 0 { 0 } else { 75 }
        }
        range(
            ui,
            r(x + 57., y - 13., if tight { 78. } else { 134. }, 26.),
            "volume",
            "Volume",
            &mut volume,
        );
        if volume != self.m.volume {
            self.act(Action::Volume(volume))
        }
        if !tight {
            text(
                &p,
                x + 209.,
                y,
                format!("{}%", self.m.volume),
                normal(13.),
                SOFT,
            );
        }
        let label = match self.m.guest {
            Guest::Idle => "Pedir controle",
            Guest::Asked(_) => "Pedido enviado",
            Guest::Granted if self.m.real => {
                match (self.bridge.grant.mouse, self.bridge.grant.keys) {
                    (true, true) => "Usar mouse e teclas",
                    (false, true) => "Usar teclado",
                    _ => "Usar mouse",
                }
            }
            Guest::Granted => "Usar mouse",
            Guest::Using => "Pausar  ·  Esc",
        };
        if self.bridge.view_only {
            fit(
                &p,
                v.right() - 298.,
                y,
                180.,
                "Somente visualização",
                bold(14.),
                MINT,
            );
        } else if (!self.m.real || self.bridge.ready())
            && btn(
                ui,
                r(v.right() - 299., y - 22., 180., 44.),
                "ask",
                ic::CURSOR,
                label,
                if self.m.guest == Guest::Granted {
                    Primary
                } else {
                    Quiet
                },
            )
        {
            self.act(if self.m.guest == Guest::Idle {
                Action::Ask
            } else {
                Action::Use
            })
        }
        if btn(
            ui,
            r(v.right() - 109., y - 22., 94., 44.),
            "exit",
            ic::SIGN_OUT,
            "Sair",
            Danger,
        ) {
            self.act(Action::ExitViewer)
        }
    }
    pub fn connection_state(&mut self, ui: &mut Ui, b: Rect) {
        let p = ui.painter().clone();
        let x = b.center().x;
        let y = b.center().y;
        let failure = self.m.connection == Connection::Failed;
        let title = match self.m.connection {
            Connection::Failed => "A conexão caiu",
            Connection::Retrying(_) => "Reconectando…",
            _ => "Entrando na sala…",
        };
        let c = if failure { ROSE } else { COLORS[2] };
        let box_w = (b.width() - 44.).min(860.);
        let pane = center(x, y, box_w, (b.height() - 40.).min(492.));
        let world = if failure { 3 } else { 0 };
        self.sky
            .scene(&p, pane, world, 26., Scene::Planet, [0.49, 1.97], 1.27);
        gradient(&p, pane, 26., alpha(BG, 0.07), alpha(BG, 0.68), false);
        card(&p, pane, 26, CLEAR, alpha(c, 0.18));
        let t = self.clock;
        let at = pos2(x, y - 97.);
        let k = (pane.height() / 473.).min(1.);
        let rad = vec2(186., 56.) * k;
        let node = |a| orbit_pos(at, rad, -0.125, a);
        for j in 0..64 {
            if failure && (j % 32 < 4 || j % 32 > 29) {
                continue;
            }
            let a = std::f32::consts::TAU * j as f32 / 64.;
            wire(
                &p,
                node(a),
                node(a + if failure { 0.065 } else { 0.099 }),
                alpha(c, 0.46),
                1.,
            );
        }
        for a in [0., std::f32::consts::PI] {
            let h = node(a + if failure { 0.07 } else { t * 0.84 });
            if failure {
                gleam(&p, h, 28., ROSE, 0.32);
                solid(&p, h.x, h.y, ic::X_CIRCLE, 23., ROSE);
            } else {
                flare(&p, h, 9., c)
            }
        }
        satellite(&p, at, 211. * k, t, c);
        mid(&p, x, y + 12., title, head(27.), FG);
        mid(
            &p,
            x,
            y + 50.,
            if failure {
                "Controle revogado. Você pode voltar à sala."
            } else {
                "Preparando a demonstração local."
            },
            normal(14.),
            SOFT,
        );
        if failure {
            if btn(
                ui,
                center(x - 66., y + 110., 188., 44.),
                "retry",
                ic::ARROW_CLOCKWISE,
                "Tentar de novo",
                Primary,
            ) {
                self.act(Action::Retry)
            }
            if btn(
                ui,
                center(x + 99., y + 110., 112., 44.),
                "exit",
                "",
                "Sair",
                Quiet,
            ) {
                self.act(if self.m.page == Page::Watch {
                    Action::ExitViewer
                } else {
                    Action::Disconnect
                })
            }
        } else {
            if !self.m.reduced {
                ui.put(center(x, y + 94., 28., 28.), Spinner::new().color(IRIS));
            }
            if btn(
                ui,
                center(x, y + 142., 115., 38.),
                "cancel",
                "",
                "Cancelar",
                Ghost,
            ) {
                self.act(if self.m.page == Page::Watch {
                    Action::ExitViewer
                } else {
                    Action::Disconnect
                })
            }
        }
    }
}
