//! Everyone in the room has a frame. Its edge trembles with the voice inside,
//! and a screen on air is a door: it opens under the pointer and becomes the
//! stage when pressed, so there is no separate button to look for.
use super::*;
use shell::Plan;
use std::f32::consts::{FRAC_PI_2, TAU};

const ROOM: Color32 = rgb(0x181116);
/// Height of the frames under a picture.
pub const STRIP: f32 = 72.;

fn slide(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Places `n` frames as large as the area allows, each row centered.
/// `ratio` is how narrow and how wide a frame may be.
pub fn mosaic(area: Rect, n: usize, gap: f32, ratio: (f32, f32), widest: f32) -> Vec<Rect> {
    let size = |cols: usize| {
        let rows = n.div_ceil(cols) as f32;
        let w = (area.width() - gap * (cols - 1) as f32) / cols as f32;
        let h = (area.height() - gap * (rows - 1.)) / rows;
        let w = w.min(h * ratio.1).min(widest).max(1.);
        vec2(w, h.min(w / ratio.0).max(1.))
    };
    let Some((cols, s)) = (1..=n)
        .map(|c| (c, size(c)))
        .max_by(|a, b| (a.1.x * a.1.y).total_cmp(&(b.1.x * b.1.y)))
    else {
        return vec![];
    };
    let rows = n.div_ceil(cols);
    let top = area.center().y - (rows as f32 * (s.y + gap) - gap) / 2.;
    (0..n)
        .map(|k| {
            let row = k / cols;
            let count = (n - row * cols).min(cols) as f32;
            let left = area.center().x - (count * (s.x + gap) - gap) / 2.;
            Rect::from_min_size(
                pos2(
                    left + (k % cols) as f32 * (s.x + gap),
                    top + row as f32 * (s.y + gap),
                ),
                s,
            )
        })
        .collect()
}

/// Points along a rounded rectangle, each with the direction that leaves it.
fn contour(b: Rect, rad: f32) -> Vec<(Pos2, Vec2)> {
    let rad = rad.min(b.width() / 2.).min(b.height() / 2.);
    let i = b.shrink(rad);
    let corners = [
        i.right_top(),
        i.right_bottom(),
        i.left_bottom(),
        i.left_top(),
    ];
    let mut out = Vec::with_capacity(240);
    for (k, &c) in corners.iter().enumerate() {
        let from = (k as f32 - 1.) * FRAC_PI_2;
        for j in 0..=10 {
            let n = Vec2::angled(from + FRAC_PI_2 * j as f32 / 10.);
            out.push((c + n * rad, n));
        }
        let n = Vec2::angled(from + FRAC_PI_2);
        let (a, z) = (c + n * rad, corners[(k + 1) % 4] + n * rad);
        let steps = ((z - a).length() / 7.).ceil().max(1.) as usize;
        for j in 1..steps {
            out.push((a + (z - a) * (j as f32 / steps as f32), n));
        }
    }
    out
}

/// The voice around a frame: a thin steady line, and outside it a light that
/// moves like a string and reaches farther the louder someone speaks.
pub fn rim(p: &Painter, b: Rect, rad: f32, color: Color32, spoke: f32, loud: f32, t: f32) {
    if spoke < 0.01 {
        return;
    }
    let scale = (b.height() / 210.).clamp(0.5, 1.);
    p.add(
        epaint::Shadow {
            offset: [0, 0],
            blur: ((16. + 26. * loud) * scale) as u8,
            spread: ((1. + 5. * loud) * scale) as u8,
            color: alpha(color, spoke * (0.1 + 0.26 * loud)),
        }
        .as_shape(b, rad as u8),
    );
    let points = contour(b, rad);
    let mut along = Vec::with_capacity(points.len());
    let mut total = 0.;
    for (i, (at, _)) in points.iter().enumerate() {
        along.push(total);
        total += at.distance(points[(i + 1) % points.len()].0);
    }
    // Whole waves only, so the string has no seam.
    let (long, short) = ((total / 150.).round(), (total / 58.).round());
    let soft = 1. / p.ctx().pixels_per_point();
    let mut m = Mesh::default();
    let n = points.len() as u32;
    for (i, (&(at, out), s)) in points.iter().zip(along).enumerate() {
        let a = s / total * TAU;
        let wave = 0.5 + 0.3 * (a * long + t * 4.2).sin() + 0.2 * (a * short - t * 6.9).sin();
        let edge = scale.max(0.75) * (1.9 + 0.9 * loud);
        let reach = edge + soft + scale.max(0.6) * loud * (1. + 11. * wave);
        let (full, halo) = (alpha(color, spoke), alpha(color, spoke * 0.42));
        m.colored_vertex(at - out * 2., full);
        m.colored_vertex(at + out * edge, full);
        m.colored_vertex(at + out * (edge + soft), halo);
        m.colored_vertex(at + out * reach, alpha(color, spoke * 0.16));
        m.colored_vertex(at + out * (reach + soft), CLEAR);
        let (i, j) = (i as u32 * 5, (i as u32 + 1) % n * 5);
        for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 4)] {
            m.add_triangle(i + a, i + b, j + a);
            m.add_triangle(i + b, j + b, j + a);
        }
    }
    p.add(Shape::mesh(m));
}

/// A screen nobody opened yet. Its light leaves the center like a signal.
fn signal(p: &Painter, b: Rect, rad: f32, color: Color32, phase: f32) {
    let (high, low) = (mix(ROOM, color, 0.5), mix(ROOM, color, 0.17));
    shade(p, b, rad, |y| mix(high, low, y));
    for i in 0..4 {
        let f = (i as f32 + phase.fract()) / 4.;
        let ring = Rect::from_center_size(b.center(), b.size() * (0.16 + 0.84 * f));
        p.rect_stroke(
            ring,
            (rad * (0.5 + 0.5 * f)) as u8,
            Stroke::new(1.5f32, alpha(color, 0.5 * (1. - f) * (f * 6.).min(1.))),
            StrokeKind::Inside,
        );
    }
}

/// Says that a screen is on air. Returns the space it used.
pub fn on_air(p: &Painter, at: Pos2, mine: bool, label: bool) -> f32 {
    let (fill, ink) = if mine {
        (SUN, rgb(0x331703))
    } else {
        (RED, Color32::WHITE)
    };
    let text = if label { "Ao vivo" } else { "" };
    let w = if label {
        width(p, text, bold(12.5)) + 30.
    } else {
        24.
    };
    let b = Rect::from_min_size(at, vec2(w, 24.));
    p.rect_filled(b, 9, fill);
    p.circle_filled(pos2(b.left() + 12., b.center().y), 3.5, ink);
    if label {
        fit(p, b.left() + 21., b.center().y, w, text, bold(12.5), ink);
    }
    w
}

impl App {
    /// A voice rises at once and leaves slowly, so the edge breathes instead
    /// of blinking between syllables.
    pub fn listen(&mut self, ctx: &Context, dt: f32) -> bool {
        let mut any = false;
        for who in &self.m.people {
            let goal = self.online.loudness(who.id);
            let v = self.loud.entry(who.id).or_insert(0.);
            let speed = if goal > *v { 0.045 } else { 0.2 };
            *v += (goal - *v) * (1. - (-dt / speed).exp());
            if *v < 0.004 {
                *v = 0.;
            }
            any |= *v > 0. || ctx.data(|d| d.get_temp(Id::new(("speaks", who.id)))) == Some(true);
        }
        any
    }
    pub fn loudness(&self, id: u64) -> f32 {
        self.loud.get(&id).copied().unwrap_or(0.)
    }
    /// A moment of silence between words does not end the sentence.
    pub fn speaking(&mut self, ctx: &Context, id: u64) -> f32 {
        let now = self.previous;
        let last = self.heard.entry(id).or_insert(-9.);
        if self.online.level(id) > 0.2 {
            *last = now;
        }
        let on = now - *last < 0.45;
        ctx.data_mut(|d| d.insert_temp(Id::new(("speaks", id)), on));
        ease(ctx, Id::new(("talk", id)), on, 0.18)
    }

    /// Opens a screen from the place where it was pressed.
    pub fn launch(&mut self, id: u64, from: Rect) {
        self.motion
            .snap(Id::new(("screen", id)), from, self.previous);
        self.act(Action::Watch(id));
    }

    /// What can be shown of a screen without asking its owner for video.
    fn glimpse(&mut self, p: &Painter, id: u64, b: Rect, rad: f32) -> bool {
        if self.screen(p, id, b, rad) {
            return true;
        }
        let Some(tex) = self.mist(id) else {
            return false;
        };
        picture(p, tex, b, r(0., 0., 1., 1.), rad, Color32::from_gray(190));
        true
    }

    pub fn crew(&mut self, ui: &mut Ui, l: &Plan) {
        let now = self.previous;
        let people = self.m.people.clone();
        let n = people.len();
        let grand = self.m.stage == Stage::People;
        let (dock, _) = self.dock(ui.painter(), l);
        let g = self
            .motion
            .value(Id::new("grand"), if grand { 1. } else { 0. }, now);
        let goals = if grand {
            let tight = l.full.height() < 600.;
            let area = Rect::from_min_max(
                pos2(
                    l.goal.left() + 26.,
                    l.full.top() + if tight { 64. } else { 76. },
                ),
                pos2(
                    l.goal.right() - 26.,
                    dock.top() - if tight { 16. } else { 26. },
                ),
            );
            let gap = if area.width() < 640. { 12. } else { 18. };
            let invite = n == 1 && self.online.can_invite(Page::Call);
            let mut cells = mosaic(area, n + invite as usize, gap, (1.34, 1.78), 620.);
            if invite && let Some(b) = cells.pop() {
                self.vacant(ui, b);
            }
            cells
        } else {
            self.strip(ui, l, n, dock.left())
        };
        for (k, goal) in goals.into_iter().enumerate() {
            let b = self
                .motion
                .rect(Id::new(("crew", people[k].id)), goal, now)
                .translate(vec2(0., 20. * l.quiet * (1. - g)));
            self.seat(ui, k, &people[k], b, g, l.quiet);
        }
    }

    /// Small frames in one line, beside the buttons.
    fn strip(&mut self, ui: &mut Ui, l: &Plan, n: usize, end: f32) -> Vec<Rect> {
        const GAP: f32 = 8.;
        const LEAST: f32 = 54.;
        let start = l.goal.left() + 22.;
        let room = end - 18. - start;
        let top = l.full.bottom() - 36. - STRIP;
        let w = ((room + GAP) / n as f32 - GAP).min(108.);
        let (w, shown) = if w < LEAST {
            let fit = ((room + GAP) / (LEAST + GAP)).floor().max(0.) as usize;
            (LEAST, fit.saturating_sub(1))
        } else {
            (w, n)
        };
        let cell = |k: usize| r(start + k as f32 * (w + GAP), top, w, STRIP);
        if shown < n && room > LEAST && l.quiet < 0.95 {
            let mut ui = ui.new_child(UiBuilder::new().id_salt("strip-more"));
            ui.multiply_opacity(1. - l.quiet);
            let res = hit_round(&mut ui, cell(shown), "more-people", "Ver todos", 18);
            let b = press(&res, res.rect);
            let p = ui.painter();
            p.rect_filled(b, 18, alpha(mix(ROOM, FG, 0.08 + 0.08 * hover(&res)), 0.92));
            mid(
                p,
                b.center().x,
                b.center().y,
                &format!("+{}", n - shown),
                bold(15.),
                FG,
            );
            tip(&res, "Ver todos");
            if res.clicked() {
                self.act(Action::Look(Stage::People));
            }
        }
        (0..shown).map(cell).collect()
    }

    /// The place of whoever has not arrived.
    fn vacant(&mut self, ui: &mut Ui, b: Rect) {
        let res = hit_round(ui, b, "alone", "Convidar amigos", 26);
        let t = hover(&res);
        let b = press(&res, b);
        let p = ui.painter().clone();
        p.rect_filled(b, 26, white(0.02 + 0.05 * t));
        let mut line: Vec<_> = contour(b, 26.).into_iter().map(|a| a.0).collect();
        line.push(line[0]);
        p.extend(Shape::dashed_line(
            &line,
            Stroke::new(1.5f32, white(0.2 + 0.3 * t)),
            8.,
            7.,
        ));
        let c = b.center();
        let small = b.height() < 170.;
        let y = c.y - if small { 14. } else { 24. };
        let s = if small { 40. } else { 56. };
        p.circle_filled(
            pos2(c.x, y),
            s / 2. * (1. + 0.06 * t),
            mix(rgb(0x3a3036), Color32::WHITE, t),
        );
        solid(&p, c.x, y, ic::USER_PLUS, s * 0.42, mix(FG, DARK, t));
        let w = b.width() - 24.;
        let line = |y: f32, s: &str, f: FontId, c: Color32| {
            let used = width(&p, s, f.clone()).min(w);
            fit(&p, b.center().x - used / 2., y, w, s, f, c);
        };
        line(y + s / 2. + 20., "Convidar amigos", bold(15.5), FG);
        if !small {
            line(
                y + s / 2. + 43.,
                "Só você por aqui, por enquanto",
                normal(14.),
                DIM,
            );
        }
        if res.clicked() {
            self.act(Action::Open(Panel::Invite));
        }
    }

    /// One person. `g` goes from the small frame, zero, to the large one.
    fn seat(&mut self, ui: &mut Ui, k: usize, who: &Person, b: Rect, g: f32, quiet: f32) {
        let ctx = ui.ctx().clone();
        let id = who.id;
        let me = k == 0;
        let color = COLORS[who.avatar % 6];
        let name = if me { "Você" } else { who.name.as_str() };
        let live = self.m.mine(id) || self.m.on_air.contains(&id);
        let spoke = self.speaking(&ctx, id);
        let loud = self.loudness(id) * spoke;
        // At rest only the picture matters, and whoever is speaking over it.
        let show = 1. - quiet * (1. - 0.9 * spoke);
        if show < 0.02 {
            return;
        }
        let mut ui = ui.new_child(UiBuilder::new().id_salt(("seat", id)));
        ui.multiply_opacity(show);
        let ui = &mut ui;
        let rad = slide(18., 26., g);
        let res = live.then(|| {
            let label = if me {
                "Ver sua tela".to_string()
            } else {
                format!("Assistir à tela de {name}")
            };
            (hit_round(ui, b, ("crew", id), &label, rad as u8), label)
        });
        let h = res.as_ref().map_or(0., |r| hover(&r.0));
        let b = res.as_ref().map_or(b, |r| press(&r.0, b));
        let air = ease(&ctx, Id::new(("air", id)), live, 0.4);
        let p = ui.painter().clone();

        rim(&p, b, rad, color, spoke, loud, self.clock);
        p.rect_filled(
            b,
            rad as u8,
            alpha(mix(ROOM, color, 0.1 + 0.06 * loud), slide(0.92, 1., g)),
        );
        let c = b.center();
        // The avatar rests alone, or next to its name when a screen is on air.
        let door = air * g;
        let small = b.width() < 215.;
        let size = slide(
            STRIP * 0.62,
            (b.height() * 0.56).min(b.width() * 0.42).min(190.),
            g,
        );
        let mut at = pos2(c.x, c.y - slide(9., if small { 5. } else { 8. }, g));
        let clip = p.with_clip_rect(b.intersect(p.clip_rect()));
        light(
            &clip,
            pos2(at.x, at.y + size * 0.1),
            vec2(b.width() * 0.46, b.height() * 0.48).min(Vec2::splat(size * 1.25)),
            color,
            0.2 + 0.3 * loud,
        );
        if door > 0.02 {
            // The screen is the frame. It only grows when it goes on air.
            let s = Rect::from_center_size(c, b.size() * slide(0.72, 1., door));
            self.door(&p, id, me, s, rad, color, h, door);
        }
        // Exactly where the name plate leaves room for it.
        let seat = if small {
            vec2(25., -19.)
        } else {
            vec2(31., -27.)
        };
        at += (b.left_bottom() + seat - at) * door;
        let size =
            slide(size, if small { 23. } else { 29. }, door) * (1. + 0.05 * loud * (1. - door));
        at.y -= 4. * loud * (1. - door) * (size / 120.).min(1.);
        card(&p, b, rad as u8, CLEAR, white(0.1 * (1. - spoke)));
        let off = !self.online.mic_on(k);
        let near = ((g - 0.55) / 0.45).clamp(0., 1.);
        if near > 0. {
            self.plate(&p, b, name, off, spoke, loud, color, air, near);
            if live && near > 0.5 {
                let corner = b.left_top() + Vec2::splat(if small { 8. } else { 13. });
                on_air(&p, corner, me, !small);
                if me && !small {
                    self.seen_by(&p, b.right() - 13., corner.y + 12.);
                }
            }
        }
        self.art.pilot(&p, at.x, at.y, size, who.avatar);
        let far = (1. - g * 2.5).clamp(0., 1.);
        if far > 0. {
            self.caption(&p, b, name, off, live, me, h, far);
        }
        if let Some((res, label)) = res {
            if g < 0.5 {
                tip(&res, &label);
            }
            if g > 0.5 && !self.m.reduced && self.signal_moves(id) {
                ctx.request_repaint_after(Duration::from_millis(33));
            }
            if res.clicked() {
                self.launch(id, b);
            }
        }
    }

    fn signal_moves(&self, id: u64) -> bool {
        self.online.feed(id).is_none() && !self.m.mine(id)
    }

    /// The screen of whoever is sending it. The pointer only dims the picture.
    fn door(
        &mut self,
        p: &Painter,
        id: u64,
        me: bool,
        s: Rect,
        rad: f32,
        color: Color32,
        h: f32,
        show: f32,
    ) {
        if !self.glimpse(p, id, s, rad) {
            signal(p, s, rad, color, 0.55 + self.clock * 0.14);
        }
        // The lower edge stays dark enough for the name over any picture.
        shade(p, s, rad, |y| {
            black(0.14 + 0.34 * h + 0.3 * ((y - 0.6) * 2.5).clamp(0., 1.))
        });
        let size = (s.width() / 330.).clamp(0.55, 1.);
        let (at, radius) = (s.center(), 24. * size);
        p.circle_filled(at, radius + 5. * size, black(0.18 * show));
        p.circle_filled(at, radius, white(show));
        let ink = alpha(DARK, show);
        if me {
            solid(p, at.x, at.y, ic::CORNERS_OUT, radius * 0.86, ink);
        } else {
            triangle(p, at, radius * 0.78, ink);
        }
    }

    /// The name inside a large frame, with the state of the microphone.
    fn plate(
        &self,
        p: &Painter,
        b: Rect,
        name: &str,
        off: bool,
        spoke: f32,
        loud: f32,
        color: Color32,
        h: f32,
        show: f32,
    ) {
        let small = b.width() < 215.;
        let (tall, edge) = if small { (24., 7.) } else { (30., 12.) };
        let f = bold(if small { 12.5 } else { 14.5 });
        let lead = if off { 20. } else { 24. * spoke };
        // The avatar lands here when the screen opens.
        let inset = 11. + 27. * h;
        let w = width(p, name, f.clone()).min(b.width() - 2. * edge - 22. - lead - 27. * h);
        let tag = Rect::from_min_size(
            pos2(b.left() + edge, b.bottom() - edge - tall),
            vec2(w + lead + inset + 11., tall),
        );
        p.rect_filled(tag, (tall * 0.38) as u8, black(0.4 * show));
        let y = tag.center().y;
        let x = tag.left() + inset;
        if off {
            solid(p, x + 6., y, ic::MICROPHONE_SLASH, 14.5, alpha(ROSE, show));
        } else if spoke > 0.02 {
            wave(
                p,
                x + 8.,
                y,
                alpha(mix(color, Color32::WHITE, 0.2), show * spoke),
                self.clock,
                loud.max(0.3),
                0.72,
            );
        }
        fit(p, x + lead, y, w + 1., name, f, alpha(FG, show));
    }

    /// The name under a small avatar.
    fn caption(
        &self,
        p: &Painter,
        b: Rect,
        name: &str,
        off: bool,
        live: bool,
        me: bool,
        h: f32,
        show: f32,
    ) {
        let y = b.bottom() - 13.;
        if b.width() >= 70. {
            let f = bold(12.5);
            let lead = if off { 15. } else { 0. };
            let w = width(p, name, f.clone()).min(b.width() - 16. - lead);
            let x = b.center().x - (w + lead) / 2.;
            if off {
                solid(p, x + 5., y, ic::MICROPHONE_SLASH, 12.5, alpha(ROSE, show));
            }
            fit(p, x + lead, y, w + 1., name, f, alpha(FG, show));
        } else if off {
            solid(
                p,
                b.center().x,
                y,
                ic::MICROPHONE_SLASH,
                13.,
                alpha(ROSE, show),
            );
        }
        if !live {
            return;
        }
        let at = b.right_top() + vec2(-15., 15.);
        let s = 20.;
        p.rect_filled(
            center(at.x, at.y, s, s),
            7,
            alpha(if me { SUN } else { Color32::WHITE }, show * (1. - h)),
        );
        solid(
            p,
            at.x,
            at.y,
            ic::SCREENCAST,
            12.5,
            alpha(DARK, show * (1. - h)),
        );
        if h > 0. {
            p.rect_filled(b, 18, black(0.5 * h * show));
            p.circle_filled(b.center(), 17. * (0.8 + 0.2 * h), white(h * show));
            let ink = alpha(DARK, h * show);
            if me {
                let c = b.center();
                solid(p, c.x, c.y, ic::CORNERS_OUT, 15., ink);
            } else {
                triangle(p, b.center(), 13., ink);
            }
        }
    }

    /// How many people are watching me, right-aligned at `x`.
    pub fn seen_by(&self, p: &Painter, x: f32, y: f32) {
        let n = self.m.audience().to_string();
        let w = width(p, &n, bold(12.5)) + 36.;
        let b = r(x - w, y - 12., w, 24.);
        p.rect_filled(b, 9, black(0.5));
        solid(p, b.left() + 14., y, ic::EYE, 14., FG);
        text(p, b.left() + 25., y, n, bold(12.5), FG);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_stay_inside_the_area_and_never_touch() {
        for area in [
            r(310., 76., 1090., 690.),
            r(26., 64., 508., 348.),
            r(0., 0., 1900., 300.),
        ] {
            for n in 1..=9 {
                let list = mosaic(area, n, 14., (1.34, 1.78), 620.);
                assert_eq!(list.len(), n);
                for (i, b) in list.iter().enumerate() {
                    assert!(area.expand(0.1).contains_rect(*b), "{area:?} {n} {b:?}");
                    let ratio = b.width() / b.height();
                    assert!((1.33..1.79).contains(&ratio), "{ratio}");
                    for other in &list[i + 1..] {
                        assert!(!b.expand(6.).intersects(*other));
                    }
                }
            }
        }
        assert!(mosaic(r(0., 0., 10., 10.), 0, 4., (1., 2.), 9.).is_empty());
    }
    #[test]
    fn the_edge_is_closed_and_points_outward() {
        let b = r(10., 20., 320., 200.);
        let list = contour(b, 26.);
        for (i, (at, out)) in list.iter().enumerate() {
            let next = list[(i + 1) % list.len()].0;
            assert!(at.distance(next) < 8.);
            assert!((out.length() - 1.).abs() < 1e-3);
            // Every point rests at the radius of the corners.
            let core = b.shrink(26.);
            assert!((core.distance_to_pos(*at) - 26.).abs() < 1e-2);
            assert!(core.distance_to_pos(*at + *out) > 26.5);
        }
    }
}
