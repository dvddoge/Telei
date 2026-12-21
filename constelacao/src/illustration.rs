//! Full-resolution drawing for instruments, orbits and the communication satellite.
use super::*;
pub use crate::sky::Scene;
pub fn title(p: &Painter, x: f32, y: f32, w: f32, msg: &str, size: f32, col: Color32) {
    let mut j = text::LayoutJob::simple_singleline(msg.into(), head(size), col);
    j.sections[0].format.extra_letter_spacing = -size * 0.028;
    j.wrap = text::TextWrapping::truncate_at_width(w.max(2.));
    let g = p.layout_job(j);
    p.galley(pos2(x, y - g.size().y / 2.), g, col);
}
pub fn eyebrow(p: &Painter, x: f32, y: f32, msg: &str, col: Color32) {
    let mut j = text::LayoutJob::simple_singleline(msg.into(), bold(11.5), col);
    j.sections[0].format.extra_letter_spacing = 1.25;
    let g = p.layout_job(j);
    p.galley(pos2(x, y - g.size().y / 2.), g, col);
}
pub fn gleam(p: &Painter, pos: Pos2, r: f32, c: Color32, power: f32) {
    if power < 0.01 {
        return;
    }
    let mut m = Mesh::default();
    m.colored_vertex(pos, alpha(c, power));
    for j in 0..=32 {
        let a = j as f32 * std::f32::consts::TAU / 32.;
        m.colored_vertex(pos + vec2(a.cos(), a.sin()) * r, CLEAR);
        if j > 0 {
            m.add_triangle(0, j, j + 1)
        }
    }
    p.add(Shape::mesh(m));
}
pub fn flare(p: &Painter, pos: Pos2, sz: f32, col: Color32) {
    gleam(p, pos, sz * 2.7, col, 0.29);
    for v in [vec2(1., 0.), vec2(0., 1.)] {
        let width = (sz * 0.13).max(0.55);
        p.add(Shape::convex_polygon(
            vec![
                pos - v * sz,
                pos + v.rot90() * width,
                pos + v * sz,
                pos - v.rot90() * width,
            ],
            col,
            Stroke::NONE,
        ));
    }
    p.circle_filled(pos, sz * 0.16, FG);
}
pub fn orbit_pos(at: Pos2, radii: Vec2, tilt: f32, a: f32) -> Pos2 {
    let (x, y) = (a.cos() * radii.x, a.sin() * radii.y);
    at + vec2(
        x * tilt.cos() - y * tilt.sin(),
        x * tilt.sin() + y * tilt.cos(),
    )
}
pub fn orbit(p: &Painter, at: Pos2, radii: Vec2, tilt: f32, phase: f32, col: Color32) {
    let point = |a: f32| orbit_pos(at, radii, tilt, a);
    p.add(Shape::closed_line(
        (0..112)
            .map(|i| point(i as f32 * std::f32::consts::TAU / 112.))
            .collect(),
        Stroke::new(0.9f32, alpha(col, 0.34)),
    ));
    let moon = point(phase);
    gleam(p, moon, 11., col, 0.64);
    p.circle_filled(moon, 2.25, FG);
    p.circle_filled(point(phase + 3.67), 1.5, col);
}
pub fn route(p: &Painter, b: Rect, time: f32, color: Color32) {
    let nodes = [
        (0.03, 0.35),
        (0.23, 0.52),
        (0.41, 0.26),
        (0.55, 0.45),
        (0.75, 0.38),
        (0.91, 0.66),
        (0.99, 0.62),
    ];
    let pts = nodes.map(|(x, y)| b.min + vec2(x * b.width(), y * b.height()));
    p.add(Shape::line(
        pts.to_vec(),
        Stroke::new(0.85f32, alpha(color, 0.44)),
    ));
    for (i, pos) in pts.into_iter().enumerate() {
        if i == 1 || i == 4 {
            flare(p, pos, 5. + 1.1 * (time + i as f32).sin(), color)
        } else {
            p.circle_filled(pos, 1.7, color);
        }
    }
}
pub fn status(p: &Painter, c: Pos2, t: f32, color: Color32) {
    p.circle_filled(c, 7.5 + 1.2 * (2.7 * t).sin(), alpha(color, 0.145));
    p.circle_filled(c, 3.7, color);
}
pub fn glass(p: &Painter, b: Rect, rad: u8, accent: Color32, hover: f32) {
    gradient(
        p,
        b,
        rad as f32,
        mix(rgb(0x221e34), accent, 0.035 + hover * 0.085),
        mix(rgb(0x171523), accent, hover * 0.035),
        false,
    );
    card(
        p,
        b,
        rad,
        CLEAR,
        mix(rgb(0x3c354e), accent, 0.06 + hover * 0.45),
    );
}
pub fn lamp(p: &Painter, x: f32, y: f32, sz: f32, sign: &str, c: Color32) {
    let b = center(x, y, sz, sz);
    glow(p, b, 13, c, 0.17);
    gradient(
        p,
        b,
        13.,
        mix(rgb(0x211b32), c, 0.30),
        mix(rgb(0x171222), c, 0.08),
        false,
    );
    card(p, b, 13, CLEAR, alpha(c, 0.29));
    icon(p, x, y, sign, sz * 0.55, c);
}
pub fn wire(p: &Painter, a: Pos2, b: Pos2, color: Color32, w: f32) {
    p.line_segment([a, b], Stroke::new(w, color));
}
// A gimballed antenna and two articulated arrays. All dimensions use local coordinates.
pub fn satellite(p: &Painter, anchor: Pos2, sz: f32, t: f32, c: Color32) {
    let k = sz / 210.;
    let angle = -0.27 + 0.06 * (t * 0.55).sin();
    let at = anchor + vec2(1.8 * (t * 0.9).cos(), (t * 1.6).sin() * 3.2) * k;
    let pt = |x: f32, y: f32| {
        at + vec2(
            x * angle.cos() - y * angle.sin(),
            x * angle.sin() + y * angle.cos(),
        ) * k
    };
    let poly = |v: &[(f32, f32)], bg: Color32, line: Color32| {
        p.add(Shape::convex_polygon(
            v.iter().map(|&(x, y)| pt(x, y)).collect(),
            bg,
            Stroke::new(k, line),
        ));
    };
    gleam(p, at, 89. * k, c, 0.2);
    for s in [-1., 1.] {
        wire(p, pt(16. * s, 0.), pt(52. * s, 0.), rgb(0x7564a7), 6. * k);
        wire(p, pt(20. * s, -2.), pt(49. * s, -2.), FG, 1.2 * k);
        let offset = 5. * s;
        let panel = |x: f32, y: f32| pt((x * 62. + 39.) * s - 8. * y, y * 45. - offset * x);
        for j in 0..4 {
            for n in 0..3 {
                let (x, y) = (j as f32 * 0.25, n as f32 / 3. - 0.5);
                let a = panel(x, y);
                let b = panel(x + 0.25, y);
                let d = panel(x + 0.25, y + 0.3333);
                let e = panel(x, y + 0.3333);
                p.add(Shape::convex_polygon(
                    vec![a, b, d, e],
                    mix(
                        rgb(0x241e69),
                        rgb(0x8464e9),
                        0.07 + 0.6 * (0.5 - y) * (1. - x) + 0.1 * (t + 2. * x).sin(),
                    ),
                    Stroke::new(0.85 * k, rgb(0xae9ff5)),
                ));
                wire(
                    p,
                    a.lerp(e, 0.5),
                    b.lerp(d, 0.5),
                    alpha(IRIS, 0.52),
                    0.53 * k,
                );
            }
        }
        wire(p, panel(0., -0.5), panel(1., -0.5), FG, 1.7 * k);
        flare(p, panel(1., 0.5), 5. * k, c);
    }
    poly(
        &[(-25., -15.), (-6., -26.), (26., -16.), (10., -5.)],
        rgb(0xe3d6ff),
        FG,
    );
    poly(
        &[(-25., -15.), (10., -5.), (10., 28.), (-25., 18.)],
        rgb(0x594788),
        rgb(0xb99bff),
    );
    poly(
        &[(10., -5.), (26., -16.), (26., 16.), (10., 28.)],
        rgb(0x372856),
        rgb(0x8a7cc1),
    );
    for (a, b) in [(-21., -17.), (2., 6.)] {
        poly(
            &[
                (a, -13. + (a + 25.) * 0.28),
                (b, -13. + (b + 25.) * 0.28),
                (b, 17. + (b + 25.) * 0.28),
                (a, 17. + (a + 25.) * 0.28),
            ],
            rgb(0xeeb88a),
            rgb(0xffd0ab),
        );
    }
    p.circle(
        pt(-7., 5.),
        8. * k,
        rgb(0x231540),
        Stroke::new(2.2 * k, IRIS),
    );
    p.circle_filled(pt(-6., 4.), 3. * k, rgb(0x69e6ff));
    flare(p, pt(-6., 4.), 7. * k, rgb(0x70c4ff));
    wire(p, pt(-2., -22.), pt(-6., -37.), FG, 4. * k);
    for j in 0..6 {
        let cy = -28. - j as f32 * 2.;
        let span = k * (8. + j as f32 * 2.6);
        let pts = (0..44)
            .map(|a| {
                orbit_pos(
                    pt(-7., cy),
                    vec2(span, 6. * k),
                    angle - 0.38,
                    a as f32 * std::f32::consts::TAU / 44.,
                )
            })
            .collect();
        p.add(Shape::convex_polygon(
            pts,
            if j == 5 {
                rgb(0x7462b5)
            } else {
                mix(rgb(0x544681), FG, j as f32 / 5.)
            },
            Stroke::new(k, if j == 5 { FG } else { CLEAR }),
        ));
    }
    wire(p, pt(-7., -38.), pt(-15., -52.), FG, 1.8 * k);
    flare(p, pt(-15., -52.), 6. * k, ROSE);
    for j in 0..3 {
        let radius = (j as f32 * 8. + 11. + (t * 6.) % 8.) * k;
        p.add(Shape::line(
            (0..22)
                .map(|n| {
                    orbit_pos(
                        pt(-15., -52.),
                        vec2(radius, radius),
                        0.,
                        3.25 + n as f32 * 0.066,
                    )
                })
                .collect(),
            Stroke::new(k * 1.7, alpha(c, 0.77 - 0.21 * j as f32)),
        ));
    }
}

impl App {
    pub fn floating(&mut self, p: &Painter, at: Pos2, sz: f32, i: usize) {
        let world = self.m.people[i].avatar;
        let activity = self.levels.get(i).copied().unwrap_or_default();
        self.sky.paint(
            p,
            center(at.x, at.y, sz, sz),
            world,
            0.,
            0.,
            activity,
            [0., 1., 0., 2.],
        );
    }
    pub fn faces(&self, p: &Painter, at: Pos2, ids: &[usize], size: f32) -> f32 {
        let mut x = at.x;
        for &i in ids {
            p.circle_filled(pos2(x, at.y), size * 0.5 + 2., SIDE);
            self.art
                .avatar(p, x, at.y, size, self.m.people[i].avatar, 0.);
            x += size * 0.8;
        }
        x
    }
}
// Raised keycaps and the illuminated mouse follow the two proposed grants separately.
pub fn devices(p: &Painter, at: Pos2, k: f32, rights: Rights, t: f32) {
    let pos = |x: f32, y: f32| at + vec2(x + 0.22 * y, y - 0.18 * x) * k;
    let shape = |x: f32, y: f32, w: f32, h: f32, color: Color32, edge: Color32| {
        p.add(Shape::convex_polygon(
            vec![
                pos(x + 3., y),
                pos(x + w - 3., y),
                pos(x + w, y + 3.),
                pos(x + w, y + h - 3.),
                pos(x + w - 3., y + h),
                pos(x + 3., y + h),
                pos(x, y + h - 3.),
                pos(x, y + 3.),
            ],
            color,
            Stroke::new(0.86 * k, edge),
        ));
    };
    let key = if rights.keys { MINT } else { rgb(0xc7afff) };
    let mouse = if rights.mouse { MINT } else { rgb(0xcdb9ff) };
    let keybase = mix(rgb(0x141027), key, 0.25);
    gleam(p, pos(-35., 0.), 94. * k, key, 0.42);
    gleam(p, pos(72., 0.), 51. * k, mouse, 0.55);
    shape(-105., -28., 142., 65., rgb(0x180f34), rgb(0x312454));
    shape(-105., -33., 142., 65., keybase, key);
    shape(-103., -35., 138., 63., mix(keybase, FG, 0.33), FG);
    shape(-99., -31., 130., 55., rgb(0x241b39), key);
    for row in 0..4 {
        for col in 0..10 {
            if row == 3 && (3..7).contains(&col) {
                continue;
            }
            let x = -96. + col as f32 * 12.5;
            let y = -29. + row as f32 * 12.7;
            let w = if row == 3 && col == 2 { 61. } else { 11. };
            shape(x, y + 2.5, w, 11., mix(keybase, BG, 0.5), BG);
            let light = 0.085 * (0.7 * col as f32 + row as f32 + t * 2.2).sin() + 0.14;
            let face = if (row == 1 && col == 2) || (row == 2 && (1..=3).contains(&col)) {
                key
            } else {
                mix(keybase, key, light)
            };
            shape(x, y, w, 10., face, alpha(key, 0.64));
            wire(
                p,
                pos(x + w * 0.5 - 1., y + 4.),
                pos(x + w * 0.5 + 1., y + 4.),
                FG,
                k,
            );
        }
    }
    let m = pos(72., 0.);
    for (offset, scale, color) in [
        (4., 1., rgb(0x281947)),
        (1., 1., mouse),
        (-1., 0.975, rgb(0x473368)),
        (-3., 0.91, mix(mouse, FG, 0.42)),
    ] {
        let pts = (0..54)
            .map(|j| {
                let a = j as f32 * std::f32::consts::TAU / 54.;
                pos(
                    72. + 21. * a.cos() * (1. + a.sin() * 0.09) * scale,
                    offset + 31. * a.sin() * scale,
                )
            })
            .collect();
        p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    }
    wire(p, pos(72., -32.), pos(72., -7.), keybase, 1.75 * k);
    wire(p, pos(54., -10.), pos(90., -10.), keybase, k);
    wire(p, pos(72., -24.), pos(72., -15.), rgb(0x4d3864), 6. * k);
    wire(p, pos(72., -23.), pos(72., -17.), mouse, 3. * k);
    flare(p, m + vec2(2., 8.) * k, 6. * k, FG);
    if rights.keys {
        flare(p, pos(-91., -30.), 8. * k, MINT)
    }
    if rights.mouse {
        flare(p, pos(84., -25.), 8. * k, MINT)
    }
}

// A live meter surrounds a hand-drawn brushed-metal capsule. The pink light
// means muted, even when the preview's simulated tracks have signal.
pub fn capsule(p: &Painter, at: Pos2, k: f32, t: f32, open: bool, level: f32) {
    let c = COLORS[2];
    let led = if open { MINT } else { ROSE };
    let cy = at.y + k * 2.2 * (1.72 * t).sin();
    let pt = |x: f32, y: f32| pos2(at.x + x * k, cy + y * k);
    let box_at = |x, y, w: f32, h: f32| Rect::from_center_size(pt(x, y), vec2(w, h) * k);
    gleam(p, at, k * 72., c, 0.23);
    for sign in [-1., 1.] {
        for j in 0..9 {
            let u = j as f32;
            let x = sign * (39. + u * 6.);
            let h = (1. - u * 0.08)
                * (10. + 16. * (0.5 + 0.5 * (u * 1.17 + t * 4.).sin()))
                * (0.7 + level);
            wire(p, pt(x, -h), pt(x, h), alpha(c, 0.84 - u * 0.06), 2.6 * k);
        }
    }
    let metal = |b: Rect, r: u8| {
        gradient(p, b, r as f32, rgb(0x72669b), rgb(0xd9faff), true);
        gradient(p, b, r as f32, CLEAR, alpha(rgb(0x443280), 0.57), false);
        card(p, b, r, CLEAR, alpha(FG, 0.72));
    };
    metal(box_at(0., 39., 9., 18.), 3);
    metal(box_at(0., 48., 42., 6.), 4);
    let hinge = |c, th: f32| {
        let pts = (0..33)
            .map(|i| {
                orbit_pos(
                    pt(0., 6.),
                    vec2(29., 27.) * k,
                    0.,
                    i as f32 * std::f32::consts::PI / 32.,
                )
            })
            .collect();
        p.add(Shape::line(pts, Stroke::new(th * k, c)));
    };
    hinge(rgb(0x846eae), 6.5);
    hinge(rgb(0xe2ecff), 2.);
    metal(box_at(0., -9., 43., 74.), 22);
    let grille = box_at(0., -18., 39., 51.);
    let rad = (19. * k) as u8;
    card(p, grille, rad, rgb(0x23203b), rgb(0x6b5897));
    for i in -5..=5 {
        let y = i as f32 * 4.;
        let w = (320. - y * y * 0.58).sqrt();
        wire(
            p,
            pt(-w, y - 18.),
            pt(w, y - 18.),
            mix(rgb(0x514684), FG, (5. - i as f32) * 0.08),
            k * 1.64,
        );
    }
    wire(p, pt(-6., -38.), pt(-6., 2.), alpha(FG, 0.22), 3. * k);
    for s in [-1., 1.] {
        metal(box_at(s * 26., 5., 11., 14.), 5);
    }
    p.circle(
        pt(0., 17.),
        5. * k,
        led,
        Stroke::new(1.65 * k, rgb(0x4d4169)),
    );
    gleam(p, pt(0., 17.), 11. * k, led, 0.74);
    flare(p, pt(-12., -42.), 6. * k, FG);
}
pub fn letter(p: &Painter, at: Pos2, k: f32, t: f32) {
    let c = COLORS[1];
    let at = at + vec2(1.5 * (t * 1.1).cos(), 3. * (t * 1.6).sin());
    let pt = |x: f32, y: f32| at + vec2(x + y * 0.19, y - 0.19 * x) * k;
    let draw = |shape: &[(f32, f32)], bg, line| {
        p.add(Shape::convex_polygon(
            shape.iter().map(|&(x, y)| pt(x, y)).collect(),
            bg,
            Stroke::new(0.85 * k, line),
        ));
    };
    gleam(p, at, 87. * k, c, 0.27);
    for (x, y) in [(-67., -23.), (69., 13.), (-59., 26.), (42., -44.)] {
        flare(p, pt(x, y), (5. + (t + x).cos()) * k, c)
    }
    draw(
        &[
            (-48., -13.),
            (-4., -45.),
            (4., -45.),
            (48., -13.),
            (48., 38.),
            (-48., 38.),
        ],
        rgb(0x733490),
        c,
    );
    draw(
        &[(-38., -33.), (38., -33.), (38., 28.), (-38., 28.)],
        rgb(0xffdcf0),
        FG,
    );
    solid(
        p,
        pt(0., -14.).x,
        pt(0., -14.).y,
        ic::HEART,
        24. * k,
        rgb(0xef528f),
    );
    draw(&[(-48., -13.), (0., 18.), (-48., 38.)], rgb(0xb355ac), c);
    draw(&[(48., -13.), (0., 18.), (48., 38.)], rgb(0x943fa9), c);
    draw(
        &[(-48., 38.), (-5., 9.), (5., 9.), (48., 38.)],
        rgb(0xe078bc),
        rgb(0xffc9f9),
    );
    flare(p, pt(48., -13.), 8. * k, FG);
}
