//! Painted skies for the voice room, rendered at twice the layout resolution.
use rayon::prelude::*;
use resvg::tiny_skia::Pixmap;
type C = [f32; 3];
fn sat(x: f32) -> f32 {
    x.clamp(0., 1.)
}
fn sq(x: f32) -> f32 {
    x * x
}
fn add(a: C, b: C, k: f32) -> C {
    std::array::from_fn(|i| a[i] + k * b[i])
}
fn mul(a: C, k: f32) -> C {
    a.map(|x| x * k)
}
fn mix(a: C, b: C, t: f32) -> C {
    add(mul(a, 1. - sat(t)), b, sat(t))
}
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x22bbca7d) ^ (y as u32).wrapping_mul(0xc1ff4a33);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    (h ^ (h >> 16)) as f32 / 4294967296.
}
fn n(x: f32, y: f32) -> f32 {
    let i = x.floor() as i32;
    let j = y.floor() as i32;
    let u = x - i as f32;
    let v = y - j as f32;
    let u = u * u * (3. - 2. * u);
    let v = v * v * (3. - 2. * v);
    ((1. - u) * hash(i, j) + u * hash(i + 1, j)) * (1. - v)
        + ((1. - u) * hash(i, j + 1) + u * hash(i + 1, j + 1)) * v
}
fn fb(mut x: f32, mut y: f32, l: usize) -> f32 {
    let mut s = 0.;
    let mut t = 0.53;
    for _ in 0..l {
        s += n(x, y) * t;
        (x, y) = (1.89 * x + 1.06 * y + 1.87, -1.06 * x + 1.89 * y + 7.73);
        t *= 0.487;
    }
    s
}
fn stars(x: f32, y: f32, f: f32, cut: f32) -> f32 {
    let (x, y) = (x * f, y * f);
    let h = hash(x as i32, y as i32);
    if h < cut {
        return 0.;
    }
    let a = x.fract() - 0.11 - 0.78 * hash(y as i32 + 17, x as i32 - 83);
    let b = y.fract() - 0.11 - 0.78 * hash(x as i32 - 219, y as i32 + 279);
    let amp = sq((h - cut) / (1. - cut));
    let d = sq(a) + sq(b);
    let sparkle = if amp > 0.91 {
        (-a.abs() * 145. - b.abs() * 12.).exp() + (-b.abs() * 147. - a.abs() * 18.).exp()
    } else {
        0.
    };
    (0.34 + 0.7 * amp) * ((-d * 2800. / (amp + 0.25)).exp() + 0.25 * (-d * 57.).exp() + sparkle)
}
fn sky(id: usize, x: f32, y: f32) -> C {
    let (base, neb, hue) = [
        ([22., 11., 51.], [115., 60., 216.], [196., 148., 255.]),
        ([43., 12., 47.], [154., 50., 107.], [255., 155., 196.]),
        ([6., 18., 40.], [12., 77., 118.], [92., 233., 221.]),
        ([46., 15., 28.], [155., 53., 47.], [255., 163., 78.]),
        ([8., 19., 55.], [47., 81., 182.], [143., 181., 255.]),
        ([22., 8., 43.], [108., 39., 154.], [225., 115., 246.]),
    ][id];
    let u = id as f32 * 8.97 + x;
    let haze = fb(u * 5., y * 2.5, 5);
    let nebula = fb(u * 6.7 + haze * 1.68, y * 5. + haze * 1.6, 7);
    let mut c = mix(
        base,
        neb,
        sq(y) * 0.85 + 0.32 * (-sq((x - 0.5) * 3.) - sq((y - 0.49) * 3.)).exp(),
    );
    let band = (-sq((y - 0.73 + x * 0.66 + 0.16 * (u * 6.3).sin()) * 3.7)).exp();
    c = add(c, neb, 0.74 * band * sq(sat((nebula - 0.24) * 2.25)));
    c = add(c, hue, 0.41 * sq(sat((nebula - 0.39) * 3.0)) * band);
    c = add(
        c,
        hue,
        (-sq((y - 0.73) * 5.) - sq((x - 0.5) * 1.9)).exp() * 0.36,
    );
    let stars = stars(u * 2.32, y, 13., 0.845) * 0.87
        + stars(u * 2.32, y, 53., 0.93) * 0.74
        + stars(u * 2.32, y, 88., 0.93) * 0.41;
    c = add(c, [233., 221., 255.], stars);
    match id {
        0 | 1 | 3 | 5 => {
            let (cx, cy, rad) = match id {
                0 => (0.217, 0.37, 0.145),
                1 => (0.759, 0.319, 0.099),
                3 => (0.277, 0.594, 0.171),
                _ => (0.749, 0.46, 0.112),
            };
            let dx = (x - cx) * 2.31;
            let dy = y - cy;
            let d = dx.hypot(dy);
            c = add(c, hue, (-d * 6.5).exp() * 0.46);
            let a = (dx * 0.932 - dy * 0.362) / rad;
            let b = (dy * 0.932 + dx * 0.362) / rad;
            if d < rad {
                let z = (1. - sq(d / rad)).sqrt();
                let trade = fb(a * 2. + 72., b * 14. + z * 2., 5);
                let light = sat(0.22 + 0.71 * dx / rad - 0.87 * dy / rad - 0.41 * z);
                let day = mix(neb, hue, 0.38 + 0.62 * trade);
                if id == 0 {
                    c = mix(
                        [39., 19., 85.],
                        day,
                        0.08 + light * 0.9 + 0.056 * trade + 0.17 * (1. - z),
                    );
                    c = add(c, hue, (1. - z).powi(3) * (0.4 + 0.56 * light));
                } else if id == 1 {
                    if (dx - 0.035).hypot(dy + 0.033) > rad * 0.88 {
                        c = add(hue, [35., 78., 49.], 1. - z * 0.35);
                    }
                } else if id == 3 {
                    c = mix(
                        [255., 113., 47.],
                        [255., 221., 150.],
                        0.65 - 0.5 * dy / rad + 0.05 * trade,
                    );
                } else {
                    c = mix(
                        neb,
                        [237., 180., 255.],
                        0.58 + 0.35 * fb(dx * 27., dy * 36., 6),
                    );
                }
            }
            if id == 0 && (d > rad || b > 0.) {
                let radius = a.hypot(b * 4.93);
                let rings = sat((radius - 1.13) * 16.) * sat((1.96 - radius) * 13.);
                let glow = 0.22 + 0.3 * n(radius * 71., 3.9) + 0.16 * (radius * 32.).sin();
                c = add(
                    c,
                    hue,
                    rings * glow + 0.38 * (-(radius - 1.99).abs() * 58.).exp(),
                );
            }
            if id == 1 || id == 3 || id == 5 {
                let cloud = fb(u * 6. + haze, y * 11. + nebula * 0.77, 7);
                let edge = 0.8 - y * 0.52 + 0.13 * (x * 11. + id as f32).sin();
                let density = sat((cloud - edge) * 10.);
                let v = sat(0.8 + (edge - cloud) * 3. + nebula * 0.33);
                let cloud_color = mix(mul(base, 1.2), hue, 0.12 + v * v * 0.57);
                c = mix(c, cloud_color, density * sat((y - 0.12) * 1.56));
            }
        }
        2 => {
            for k in 0..3 {
                let o = k as f32;
                let ridge = 0.29
                    + 0.20 * (x * 6. + o * 0.77).cos()
                    + 0.17 * x
                    + 0.28 * fb(x * 5., 12. + o, 5)
                    + o * 0.08;
                let h = y - ridge;
                let tint = if k == 0 {
                    [78., 232., 198.]
                } else if k == 1 {
                    [14., 175., 216.]
                } else {
                    [103., 88., 214.]
                };
                let amp = 0.19 + 0.49 * fb((x + y * 0.038) * 89., o, 4);
                c = add(
                    c,
                    tint,
                    amp * sat(-h * 32.)
                        * (h.min(0.) * 8.).exp()
                        * (1. - 0.64 * sq((x * 3.3).sin())),
                );
            }
        }
        _ => {
            for (x0, y0, t) in [
                (0.18, 0.483, 0.64),
                (0.675, 0.395, 0.475),
                (0.275, 0.237, 0.64),
                (0.789, 0.51, 0.42),
            ] {
                let dx = (x - x0) * 2.31;
                let dy = (y - y0) + dx * t;
                let line = (-dy.abs() * 289.).exp() + 0.23 * (-dy.abs() * 50.).exp();
                c = add(
                    c,
                    [168., 189., 255.],
                    line * sat(1. - dx * 2.9) * sat(1. + dx * 1024.),
                );
                c = add(c, [235., 209., 255.], (-dx.hypot(dy) * 92.).exp());
            }
        }
    }
    // Distant silhouettes, with a different horizon in each portrait.
    for k in 0..5 {
        let q = k as f32;
        let depth = (x - 0.49).abs();
        let (ax, az) = (u * 8.3 + q * 12.3, q + id as f32 * 3.);
        let noise = fb(ax, az, 7) - 0.5;
        let mut hi = 0.728 + q * 0.060 - (depth.powf(1.8)) * 0.64
            + noise * 0.34
            + 0.04 * (x * 12. + q * 2.56).sin();
        if id == 3 {
            let mesa = n(u * 12.9, az + 1.8);
            hi = 0.742 + q * 0.054 + noise * 0.119
                - 0.19 * sat((mesa - 0.65) * 19.)
                - 0.245 * depth * depth;
        } else if id == 1 {
            hi += 0.078;
        } else if id == 2 || id == 5 {
            hi += 0.037;
            if k >= 2 {
                let scale = [226., 153., 90.][k - 2];
                let s = u * scale;
                let twig = hash(s.floor() as i32, k as i32);
                let tree = 0.036 * twig * q;
                hi -= tree * sat(1. - (s.fract() - 0.5).abs() * 2.8) + 0.012 * n(u * 580., y * 41.);
            }
        }
        if y > hi {
            c = mix(mix(base, neb, 0.43), [7., 6., 20.], (q * 0.24).min(1.));
            c = add(c, hue, (-sq((x - 0.5) * 4.) - q * 0.53).exp() * 0.46);
            c = add(c, hue, (-16. * (y - hi) - q * 0.62).exp() * 0.1);
        }
    }
    let edge = sq(2. * x - 1.) + sq(2. * y - 1.);
    c = mul(c, 0.92 - 0.285 * edge.min(1.6));
    add(
        c,
        [1.; 3],
        (hash((x * 1142.) as i32, (y * 920.) as i32) - 0.5) * 6.4,
    )
}
pub fn render() {
    for i in 0..6 {
        let mut p = Pixmap::new(1000, 432).unwrap();
        p.data_mut()
            .par_chunks_mut(4000)
            .enumerate()
            .for_each(|(j, row)| {
                for (k, px) in row.chunks_exact_mut(4).enumerate() {
                    let rgb = sky(i, k as f32 / 1000., j as f32 / 432.);
                    px[..3].copy_from_slice(&rgb.map(|v| v as u8));
                    px[3] = 255;
                }
            });
        p.save_png(format!("cache/sky-{i}.png")).unwrap();
    }
}
