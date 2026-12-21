//! Six miniature vinyl helmets for Telei. Orthographic SDF renderer with studio lighting.
use rayon::prelude::*;
use resvg::tiny_skia::Pixmap;
type V = [f32; 3];
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn add(a: V, b: V, k: f32) -> V {
    std::array::from_fn(|i| a[i] + b[i] * k)
}
fn mult(a: V, k: f32) -> V {
    a.map(|x| x * k)
}
fn unit(v: V) -> V {
    mult(v, 1. / dot(v, v).sqrt().max(0.00001))
}
fn clamp(f: f32) -> f32 {
    f.clamp(0., 1.)
}
fn rot(x: f32, y: f32, t: f32) -> (f32, f32) {
    let (s, c) = t.sin_cos();
    (x * c - y * s, x * s + y * c)
}
fn apply(p: V, idx: usize, inv: bool) -> V {
    let x = [0.15, -0.07, 0.10, 0.07, 0.12, -0.07][idx];
    let y = [0.31, -0.27, 0.27, -0.36, 0.27, -0.18][idx];
    let z = [-0.1, 0.13, 0.11, -0.12, -0.13, 0.12][idx];
    let [a, b, c] = p;
    if !inv {
        let (a, b) = rot(a, b, -z);
        let (b, c) = rot(b, c, -x);
        let (a, c) = rot(a, c, y);
        [a, b, c]
    } else {
        let (a, c) = rot(a, c, -y);
        let (b, c) = rot(b, c, x);
        let (a, b) = rot(a, b, z);
        [a, b, c]
    }
}
fn orb(p: V, c: V, r: f32) -> f32 {
    let d = add(p, c, -1.);
    dot(d, d).sqrt() - r
}
fn cyl(x: f32, y: f32, z: f32, r: f32, depth: f32, round: f32) -> f32 {
    let v = (x * x + y * y).sqrt() - r + round;
    let w = z.abs() - depth + round;
    (v.max(0.).powi(2) + w.max(0.).powi(2)).sqrt() + v.max(w).min(0.) - round
}
fn box3(p: V, b: V, r: f32) -> f32 {
    let d = std::array::from_fn::<_, 3, _>(|i| p[i].abs() - b[i] + r);
    let q = d.map(|x| x.max(0.));
    dot(q, q).sqrt() + d[0].max(d[1]).max(d[2]).min(0.) - r
}
fn cone(p: V, a: V, b: V, r: f32, t: f32) -> f32 {
    let pa = add(p, a, -1.);
    let ba = add(b, a, -1.);
    let h = clamp(dot(pa, ba) / dot(ba, ba));
    let d = add(pa, ba, -h);
    dot(d, d).sqrt() - r - (t - r) * h
}
fn field(p: V, i: usize) -> (f32, u8) {
    let [x, y, z] = p;
    let u = x.abs();
    let mut hit = (5., 0);
    let mut put = |d: f32, k: u8| {
        if d < hit.0 {
            hit = (d, k)
        }
    };
    // Base shell, visor gasket, domed dark glass and ear pads.
    let f = [x, (y - 0.01) * 1.09, z * 1.05];
    put(box3(f, [0.82, 0.83, 0.74], 0.66) * 0.91, 0);
    let lens = [
        x,
        (y + 0.045) * 1.29,
        z - 0.439 + 0.23 * x * x + 0.31 * y * y,
    ];
    put(box3(lens, [0.785, 0.692, 0.392], 0.389) * 0.63, 2);
    put(box3(lens, [0.759, 0.665, 0.416], 0.404) * 0.63, 1);
    let vis = box3(lens, [0.732, 0.63, 0.466], 0.418);
    put(vis * 0.706, 3);
    if u > 0.48 {
        put(cyl(y + 0.05, z + 0.03, u - 0.803, 0.343, 0.11, 0.073), 2);
        put(cyl(y + 0.05, z + 0.03, u - 0.915, 0.285, 0.101, 0.069), 0);
        put(cyl(y + 0.05, z + 0.03, u - 1.008, 0.184, 0.023, 0.021), 1);
        put(cyl(y + 0.05, z + 0.03, u - 1.03, 0.113, 0.016, 0.015), 4);
    } else {
        put(0.555 - u, 2);
    }
    match i {
        0 => {
            put(
                cone(
                    p,
                    [-0.41, 0.45, -0.08],
                    [-0.595, 1.07, -0.075],
                    0.043,
                    0.036,
                ),
                2,
            );
            put(orb(p, [-0.60, 1.088, -0.075], 0.12), 4);
            put(orb(p, [-0.45, 0.600, -0.07], 0.108), 1);
            put(
                box3([x, y - 0.596, z - 0.485], [0.193, 0.091, 0.048], 0.042),
                1,
            );
            put(
                box3([x, y - 0.597, z - 0.53], [0.105, 0.026, 0.013], 0.012),
                4,
            );
        }
        1 => {
            let v = [u, y, z];
            put(
                cone(v, [0.49, 0.50, -0.02], [0.72, 1.023, -0.09], 0.309, 0.064) * 0.76,
                0,
            );
            put(
                cone(v, [0.54, 0.62, 0.14], [0.696, 0.948, 0.019], 0.153, 0.024) * 0.74,
                5,
            );
            for j in 0..3 {
                put(
                    box3(
                        [u - 0.195 * j as f32, y - 0.67, z - 0.37],
                        [0.042, 0.081, 0.07],
                        0.035,
                    ),
                    1,
                );
            }
        }
        2 => {
            let v = [u, y, z];
            let (a, b) = rot(u - 0.414, y - 0.921, 0.28);
            put(box3([a, b, z + 0.082], [0.167, 0.526, 0.146], 0.145), 0);
            put(
                box3([a, b - 0.035, z - 0.047], [0.090, 0.42, 0.061], 0.061),
                1,
            );
            put(orb(v, [0.41, 0.61, 0.39], 0.072), 4);
        }
        3 => {
            let v = [u, y, z];
            put(
                cone(v, [0.56, 0.50, 0.035], [0.855, 0.874, 0.04], 0.205, 0.116),
                1,
            );
            put(
                cone(v, [0.85, 0.865, 0.04], [0.907, 1.155, 0.12], 0.12, 0.019) * 0.8,
                1,
            );
            put(
                cone(v, [0.35, 0.69, -0.41], [0.66, 1.067, -0.48], 0.133, 0.028),
                0,
            );
            put(
                cone(v, [0.6, -0.317, 0.31], [0.95, -0.465, 0.373], 0.115, 0.028),
                0,
            );
        }
        4 => {
            let v = [u, y, z];
            for j in 0..3 {
                let q = j as f32;
                put(
                    cone(
                        v,
                        [0.806, 0.19 - q * 0.10, -0.06],
                        [1.123 - q * 0.012, 0.645 - q * 0.197, -0.24],
                        0.122,
                        0.052,
                    ),
                    if j == 1 { 1 } else { 0 },
                );
            }
            put(
                cyl(x, z, y - 1.04, 0.47, 0.030, 0.024).max(0.434 - (x * x + z * z).sqrt()),
                4,
            );
        }
        _ => {
            let (a, b) = rot(x, y - 0.633, -0.1);
            put(cyl(a, z * 1.05, b, 1.109, 0.08, 0.077), 0);
            put(
                cone([a, b, z], [0., -0.055, 0.], [-0.044, 0.52, 0.], 0.654, 0.29) * 0.8,
                0,
            );
            put(
                cone(
                    [a, b, z],
                    [-0.03, 0.472, 0.],
                    [0.36, 0.729, 0.],
                    0.31,
                    0.079,
                ) * 0.69,
                0,
            );
            put(orb([a, b, z], [0.449, 0.706, 0.005], 0.099), 4);
            put(cyl(a, z, b - 0.14, 0.594, 0.079, 0.058), 1);
            put(
                box3([a, b - 0.148, z - 0.591], [0.108, 0.092, 0.04], 0.028),
                5,
            );
        }
    }
    hit
}
fn lamp(n: V, l: V, p: f32) -> f32 {
    clamp(dot(n, unit(l))).powf(p)
}
fn eye(x: f32, y: f32, i: usize) -> f32 {
    let v = [x.abs() - 0.284, y + 0.085, 0.];
    let [x, y, _] = v;
    match i {
        1 => {
            ((x * x + (y + 0.06).powi(2)).sqrt() - 0.124)
                .abs()
                .max(-y - 0.016)
                - 0.033
        }
        3 => box3([x, y - x * 0.47, 0.], [0.119, 0.046, 0.04], 0.037),
        4 => {
            let r = (x.abs().powf(0.67) + y.abs().powf(0.67)).powf(1.5);
            r * 0.52 - 0.077
        }
        5 => cone(v, [-0.063, -0.076, 0.], [0.066, 0.078, 0.], 0.038, 0.038).min(cone(
            v,
            [0.063, -0.076, 0.],
            [-0.066, 0.078, 0.],
            0.038,
            0.038,
        )),
        _ => cone(v, [0., -0.061, 0.], [0., 0.075, 0.], 0.065, 0.065),
    }
}
fn shade(p: V, k: u8, i: usize) -> V {
    let mut g = [0.; 3];
    for a in 0..3 {
        let mut t = p;
        t[a] += 0.002;
        let d = field(t, i).0;
        t[a] -= 0.004;
        g[a] = d - field(t, i).0;
    }
    let n = unit(g);
    let norm = apply(n, i, true);
    let refl = add([0., 0., -1.], norm, 2. * norm[2]);
    let [rx, ry, rz] = refl;
    let light = lamp(norm, [-0.6, 1., 0.52], 1.);
    let edge = (1. - clamp(norm[2])).powi(2);
    let soft = lamp(norm, [1., 0.71, -0.39], 2.);
    let bottom = lamp(norm, [0.4, -1., 0.4], 1.);
    let mut ao = 1.;
    for d in [0.046, 0.12, 0.25] {
        let h = field(add(p, n, d), i).0;
        ao -= 0.24 * clamp(0.85 - h / d);
    }
    let body = [
        [166., 140., 252.],
        [255., 141., 186.],
        [112., 231., 235.],
        [238., 87., 44.],
        [215., 220., 250.],
        [112., 62., 170.],
    ][i];
    let inner = [
        [92., 56., 177.],
        [207., 76., 131.],
        [24., 131., 157.],
        [255., 193., 78.],
        [75., 119., 233.],
        [202., 112., 232.],
    ][i];
    let neon = [
        [209., 178., 255.],
        [255., 156., 214.],
        [92., 255., 250.],
        [255., 189., 70.],
        [120., 199., 255.],
        [245., 152., 255.],
    ][i];
    let mut col;
    let shine = lamp(refl, [-0.62, 0.75, 0.45], 27.) + 0.3 * lamp(refl, [0.75, 0.8, -0.35], 14.);
    let stripe = (-(ry - 0.66 + rx * 0.16).abs() * 30.).exp() * clamp(-rx * 1.65 + 0.46);
    if k == 3 {
        col = add([13., 10., 29.], inner, 0.05 + 0.18 * clamp(ry));
        col = add(col, neon, 0.235 * shine + 0.27 * stripe + edge * 0.34);
        col = add(
            col,
            [107., 100., 156.],
            0.47 * clamp(ry * 5. - 3.27) * clamp(2. * rz),
        );
        let [x, y, _] = p;
        let mut d = eye(x, y, i);
        if i == 0 || i == 2 {
            d = d.min((((x * x + (y + 0.159).powi(2)).sqrt() - 0.080).abs() - 0.018).max(y + 0.19));
        }
        col = add(
            col,
            neon,
            clamp(-d * 210. + 0.5) * 0.93 + 0.36 * (-14. * d.max(0.)).exp(),
        );
        if i == 1 {
            let blush =
                clamp(1. - ((x.abs() - 0.44) / 0.093).powi(2) - ((y + 0.209) / 0.05).powi(2));
            col = add(col, [255., 85., 142.], blush.sqrt());
        }
    } else if k == 4 {
        col = add(
            mult(neon, 0.79 + light * 0.44),
            [255.; 3],
            0.24 * light + shine,
        );
    } else {
        let c = match k {
            0 => body,
            1 => inner,
            2 => [37., 30., 58.],
            _ => [255., 172., 95.],
        };
        col = mult(c, 0.46 + 0.62 * light + 0.24 * soft);
        col = add(col, inner, 0.43 * bottom);
        col = add(
            col,
            [255., 248., 255.],
            0.36 * shine + 0.18 * stripe + 0.33 * edge,
        );
        col = add(col, neon, 0.52 * soft + 0.31 * edge);
        col = add(
            col,
            [124., 108., 187.],
            0.56 * lamp(refl, [-0.78, -0.39, -0.55], 6.),
        );
        col = mult(col, ao);
    }
    col
}
fn head(i: usize) {
    let path = format!("cache/crew-{i}.png");
    let mut img = Pixmap::new(432, 432).unwrap();
    let scale = [1.34, 1.34, 1.49, 1.395, 1.36, 1.48][i];
    let top = [0.18, 0.12, 0.295, 0.125, 0.15, 0.238][i];
    img.data_mut()
        .par_chunks_mut(432 * 4)
        .enumerate()
        .for_each(|(y, row)| {
            let ry = (215.5 - y as f32) * scale / 216. + top;
            let dir = apply([0., 0., -1.], i, false);
            for (x, out) in row.chunks_exact_mut(4).enumerate() {
                let rx = (x as f32 - 215.5) * scale / 216.;
                if rx.abs() > 1.31 || ry < -1.14 {
                    continue;
                }
                let start = apply([rx, ry, 1.6], i, false);
                let mut t = 0.;
                for _ in 0..88 {
                    let p = add(start, dir, t);
                    let (d, k) = field(p, i);
                    if d < 0.00055 {
                        let c = shade(p, k, i);
                        out[..3].copy_from_slice(&c.map(|v| v as u8));
                        out[3] = 255;
                        break;
                    }
                    t += d * 0.96;
                    if t > 3.3 {
                        break;
                    }
                }
            }
        });
    img.save_png(path).unwrap();
}
pub fn render() {
    for i in 0..6 {
        head(i);
    }
}
