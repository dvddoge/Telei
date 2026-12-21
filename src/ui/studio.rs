use super::*;
impl Studio {
    pub(super) fn studio(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, h: f32) -> f32 {
        let p = ui.painter().clone();
        let narrow = w < 940.;
        let pad = if w < 1060. { 24. } else { 44. };
        let width = (w - pad * 2.).min(1390.);
        let left = x + (w - width) / 2.;
        let side = if narrow {
            width
        } else {
            (width * 0.319).max(315.)
        };
        let gap = if narrow { 0. } else { 28. };
        let lw = if narrow { width } else { width - side - gap };
        let top = y + 96.;
        let vh = lw * 9. / 16.;
        let main_h = (vh + 105.).max(448.);
        let right_x = if narrow { left } else { left + lw + gap };
        let right_y = if narrow { top + vh + 133. } else { top };
        let rh = if narrow { 497. } else { main_h };
        let footer = right_y + rh + 32.;
        let live = self.live();
        let title = text(&p, left, top - 51., "Estúdio", face(31.), WHITE);
        let badge = rect(
            title.right() + 18.,
            top - 63.,
            if live { 91. } else { 104. },
            26.,
        );
        let c = if live { CORAL } else { SOFT };
        card(
            &p,
            badge,
            14,
            if live {
                Color32::from_rgb(62, 30, 28)
            } else {
                PANEL
            },
            EDGE,
        );
        p.circle_filled(pos2(badge.left() + 15., badge.center().y), 3.5, c);
        text(
            &p,
            badge.left() + 26.,
            badge.center().y,
            if live {
                "Ao vivo"
            } else if self.preview {
                "Prévia"
            } else {
                "Fora do ar"
            },
            face(12.5),
            c,
        );
        if !live {
            let label = right(
                &p,
                left + width,
                top - 49.,
                "Somente por convite",
                normal(14.),
                SOFT,
            );
            glyph(
                &p,
                label.left() - 18.,
                top - 49.,
                ic::LOCK_SIMPLE,
                18.,
                SOFT,
            );
        } else if let Some(l) = self.session.clone() {
            let invite = l.invite.lock().unwrap().clone();
            let people = l.room.lock().unwrap().peers.len();
            let b = rect(left + width - 165., top - 70., 165., 42.);
            if action(
                ui,
                b,
                "invite",
                ic::COPY,
                if invite.is_empty() {
                    "Preparando…"
                } else {
                    "Copiar convite"
                },
                false,
            ) && !invite.is_empty()
            {
                ui.ctx().copy_text(invite);
                self.notify(if *l.link.lock().unwrap() == "Rede local" {
                    "Convite local copiado. A conexão à internet ainda não foi confirmada."
                } else {
                    "Convite copiado. Envie em particular aos seus amigos."
                });
            }
            let b = rect(b.left() - 79., b.top(), 70., 42.);
            if action(ui, b, "people", ic::USERS, &people.to_string(), false) {
                self.dialog = Some(Dialog::People);
            }
        }
        let stage = rect(left, top, lw, vh);
        self.picture(ui, stage);
        p.rect_stroke(
            stage,
            16,
            Stroke::new(1.0f32, Color32::from_white_alpha(25)),
            StrokeKind::Inside,
        );
        let d = self.displays.get(self.selected).copied();
        let (tw, th) = d.map(|d| d.dimensions(self.quality)).unwrap_or_default();
        let glass = Color32::from_black_alpha(153);
        let tag = rect(left + 20., top + 20., if live { 121. } else { 130. }, 32.);
        card(&p, tag, 9, glass, Color32::from_white_alpha(30));
        let seconds = self
            .session
            .as_ref()
            .map_or(0, |l| l.since.elapsed().as_secs());
        let status = if live {
            format!(
                "{:02}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            )
        } else {
            format!("Monitor {}", self.selected + 1)
        };
        if live {
            p.circle_filled(pos2(tag.left() + 18., tag.center().y), 4., CORAL);
        } else {
            glyph(
                &p,
                tag.left() + 20.,
                tag.center().y,
                ic::MONITOR,
                18.,
                WHITE,
            );
        }
        text(
            &p,
            tag.left() + 37.,
            tag.center().y,
            status,
            face(13.),
            WHITE,
        );
        let bottom = stage.bottom() - 39.;
        if live {
            let stats = self.session.as_ref().unwrap().stats.lock().unwrap().clone();
            let label = if stats.is_empty() {
                "Aguardando espectadores".to_owned()
            } else {
                stats
            };
            let info = rect(stage.left() + 18., bottom - 18., 218., 36.);
            card(&p, info, 9, glass, Color32::from_white_alpha(25));
            text(&p, info.left() + 15., bottom, label, face(13.), WHITE);
        } else {
            let b = rect(stage.left() + 20., bottom - 20., 166., 40.);
            let label = if self.preview {
                "Ocultar prévia"
            } else {
                "Mostrar prévia"
            };
            let resp = hit(ui, b, "preview", label);
            card(
                &p,
                b,
                10,
                if resp.hovered() {
                    FIELD
                } else {
                    Color32::from_rgba_unmultiplied(28, 24, 37, 210)
                },
                Color32::from_white_alpha(65),
            );
            glyph(
                &p,
                b.left() + 24.,
                bottom,
                if self.preview { ic::EYE_SLASH } else { ic::EYE },
                21.,
                WHITE,
            );
            text(&p, b.left() + 45., bottom, label, face(14.), WHITE);
            if resp.clicked() {
                if self.preview {
                    self.stop(ui.ctx());
                } else {
                    self.start(ui.ctx(), true);
                }
            }
        }
        let t = format!("{tw} × {th}");
        let tr = right(&p, stage.right() - 24., bottom, t, face(13.), WHITE);
        if self.texture.is_some() {
            p.rect_filled(tr.expand2(vec2(9., 6.)), 7, glass);
            right(
                &p,
                stage.right() - 24.,
                bottom,
                format!("{tw} × {th}"),
                face(13.),
                WHITE,
            );
        }
        let dy = if narrow {
            stage.bottom() + 55.
        } else {
            top + rh - 54.
        };
        let col = (lw - 28.) * 0.286;
        let source = rect(left, dy, lw - col * 2. - 28., 54.);
        let size = rect(source.right() + 14., dy, col, 54.);
        let rate = rect(size.right() + 14., dy, col, 54.);
        if dropdown(
            ui,
            source,
            "Fonte de vídeo",
            &format!("Monitor {}", self.selected + 1),
            ic::MONITOR,
            !live,
        ) {
            self.displays = capture::displays();
            self.selected = self.selected.min(self.displays.len().saturating_sub(1));
            self.dialog = Some(Dialog::Screens);
        }
        if dropdown(
            ui,
            size,
            "Resolução",
            &format!("{}p", tw.min(th)),
            ic::CORNERS_OUT,
            !live,
        ) {
            self.dialog = Some(Dialog::Size);
        }
        if dropdown(
            ui,
            rate,
            "Quadros",
            &format!("{} fps", self.fps),
            ic::GAUGE,
            !live,
        ) {
            self.dialog = Some(Dialog::Fps);
        }
        let mixer = rect(right_x, right_y, side, rh - 202.);
        self.mix(ui, mixer);
        let permissions = rect(right_x, mixer.bottom() + 18., side, 104.);
        let b = hit(ui, permissions, "permissions", "Controle remoto");
        card(
            &p,
            permissions,
            16,
            if b.hovered() { FIELD } else { PANEL },
            EDGE,
        );
        let y = permissions.center().y;
        let selected = self.session.as_ref().and_then(|l| {
            let room = l.room.lock().unwrap();
            room.peers
                .iter()
                .find(|p| p.rights().any())
                .map(|p| p.name.clone())
        });
        let col = if selected.is_some() { AMBER } else { WHITE };
        glyph(&p, right_x + 36., y - 13., ic::CURSOR_CLICK, 23., col);
        text(
            &p,
            right_x + 59.,
            y - 13.,
            "Controle remoto",
            face(17.),
            col,
        );
        let tip = if let Some(n) = selected {
            format!("{n}  ·  F8 para revogar")
        } else if live {
            "Gerenciar acesso por pessoa".into()
        } else {
            "Requer sua autorização".into()
        };
        fitted(
            &p,
            right_x + 59.,
            y + 15.,
            &tip,
            side - 103.,
            normal(13.5),
            SOFT,
        );
        glyph(&p, permissions.right() - 28., y, ic::CARET_RIGHT, 19., SOFT);
        if b.clicked() {
            self.dialog = Some(if live { Dialog::People } else { Dialog::Remote });
        }
        let start = rect(right_x, right_y + rh - 62., side, 62.);
        if action(
            ui,
            start,
            "start",
            if live { ic::STOP_CIRCLE } else { ic::BROADCAST },
            if live {
                "Encerrar transmissão"
            } else {
                "Iniciar transmissão"
            },
            true,
        ) {
            if live {
                self.stop(ui.ctx());
            } else {
                self.start(ui.ctx(), false);
            }
        }
        line(&p, left, footer, width);
        let y = footer + 33.;
        let help = hit(ui, rect(left, y - 17., 166., 34.), "help", "Como funciona");
        let hc = if help.hovered() { WHITE } else { DIM };
        glyph(&p, left + 10., y, ic::QUESTION, 18., hc);
        text(&p, left + 29., y, "Como funciona", normal(13.5), hc);
        if help.clicked() {
            self.dialog = Some(Dialog::Help);
        }
        let b = rect(left + width - 195., y - 17., 195., 34.);
        let resp = hit(ui, b, "bits", "Taxa de bits");
        let col = if resp.hovered() { WHITE } else { SOFT };
        glyph(&p, b.right() - 11., y, ic::FADERS_HORIZONTAL, 19., col);
        right(
            &p,
            b.right() - 34.,
            y,
            format!("H.264    ·    {} Mb/s", self.bitrate),
            normal(13.5),
            col,
        );
        if resp.clicked() {
            self.dialog = Some(Dialog::Rate);
        }
        (footer + 66. - (top - 96.)).max(h - 74.)
    }
    fn mix(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        card(&p, r, 16, PANEL, EDGE);
        let x = r.left() + 24.;
        let end = r.right() - 24.;
        let y = r.top() + 34.;
        glyph(&p, x + 12., y, ic::WAVEFORM, 24., AMBER);
        text(&p, x + 36., y, "Mixer de áudio", face(18.), WHITE);
        let tracks = self.tracks.iter().filter(|t| t.on).count();
        right(
            &p,
            end,
            y,
            format!("{} via{}", tracks, if tracks == 1 { "" } else { "s" }),
            normal(13.),
            DIM,
        );
        let dy = (r.height() - 125.) / 2.;
        let mut dirty = false;
        let apps = self
            .tracks
            .iter()
            .filter(|t| matches!(t.source, Source::App(..)) && t.on)
            .count();
        for i in 0..2 {
            let t = &mut self.tracks[i];
            let y = r.top() + dy * (i as f32 + 0.5) + 54.;
            let (title, icon) = if i == 0 {
                ("Áudio do sistema", ic::SPEAKER_HIGH)
            } else {
                ("Microfone", ic::MICROPHONE)
            };
            let tint = if t.on { WHITE } else { SOFT };
            glyph(&p, x + 11., y - 12., icon, 21., tint);
            text(&p, x + 35., y - 12., title, face(14.5), tint);
            if toggle(
                ui,
                center(end - 20., y - 12., 40., 22.),
                ("on", i),
                title,
                &mut t.on,
            ) {
                dirty = true;
                if i == 0 && t.on {
                    for a in self.tracks.iter_mut().skip(2) {
                        a.on = false;
                    }
                }
            }
            let t = &mut self.tracks[i];
            let old = t.gain;
            gain(
                ui,
                rect(x + 4., y + 6., end - x - 61., 20.),
                ("gain", i),
                &mut t.gain,
                t.peak,
                t.on,
            );
            dirty |= old != t.gain;
            right(
                &p,
                end,
                y + 16.,
                format!("{}%", t.gain),
                normal(13.),
                if t.on { SOFT } else { DIM },
            );
        }
        if dirty {
            self.sync_tracks();
        }
        line(&p, x, r.bottom() - 64., end - x);
        let y = r.bottom() - 32.;
        let b = hit(
            ui,
            rect(x - 5., y - 22., end - x + 10., 44.),
            "apps",
            "Escolher aplicativos",
        );
        let col = if b.hovered() { WHITE } else { AMBER };
        glyph(
            &p,
            x + 11.,
            y,
            if apps == 0 { ic::PLUS } else { ic::STACK },
            20.,
            col,
        );
        let title = if apps == 0 {
            "Escolher aplicativos".to_owned()
        } else {
            format!("Aplicativos ({apps})")
        };
        text(&p, x + 33., y, title, face(14.), col);
        glyph(&p, end - 8., y, ic::CARET_RIGHT, 17., col);
        if b.clicked() {
            self.load_programs();
        }
    }
    pub(super) fn load_programs(&mut self) {
        let load = std::thread::spawn(audio::programs).join();
        match load {
            Ok(Ok(mut list)) => {
                for t in self.tracks.iter().skip(2) {
                    if t.on && !list.contains(&t.source) {
                        list.push(t.source.clone());
                    }
                }
                self.programs = list;
                self.dialog = Some(Dialog::Apps);
            }
            _ => self.problem("Não foi possível listar as sessões de áudio do Windows."),
        }
    }
}
