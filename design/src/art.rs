//! Procedural backgrounds rendered locally. No screenshots or network resources.
use rayon::prelude::*;
use resvg::tiny_skia::Pixmap;

type Rgb = [f32; 3];
fn clamp(v: f32) -> f32 {
    v.clamp(0., 1.)
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = clamp(t);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn mul(a: Rgb, t: f32) -> Rgb {
    a.map(|x| x * t)
}
fn plus(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + b[i] * t)
}
fn sq(x: f32) -> f32 {
    x * x
}
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x3f21565b) ^ (y as u32).wrapping_mul(0x9813c6a9);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    (h ^ (h >> 16)) as f32 / 4294967296.
}
fn noise(x: f32, y: f32) -> f32 {
    let i = x.floor() as i32;
    let j = y.floor() as i32;
    let s = x - i as f32;
    let t = y - j as f32;
    let u = s * s * (3. - 2. * s);
    let v = t * t * (3. - 2. * t);
    ((1. - u) * hash(i, j) + u * hash(i + 1, j)) * (1. - v)
        + ((1. - u) * hash(i, j + 1) + u * hash(i + 1, j + 1)) * v
}
fn fb(mut x: f32, mut y: f32, n: usize) -> f32 {
    let (mut a, mut v) = (0.53, 0.);
    for _ in 0..n {
        v += a * noise(x, y);
        (x, y) = (1.84 * x + 0.99 * y + 6.2, -0.99 * x + 1.84 * y + 3.7);
        a *= 0.48;
    }
    v
}
fn star(x: f32, y: f32, freq: f32, cut: f32) -> f32 {
    let a = x * freq;
    let b = y * freq;
    let i = a.floor() as i32;
    let j = b.floor() as i32;
    let h = hash(i, j);
    if h < cut {
        return 0.;
    }
    let dx = a - i as f32 - 0.12 - 0.76 * hash(j + 563, i);
    let dy = b - j as f32 - 0.12 - 0.76 * hash(i - j, i + 245);
    let v = (h - cut) / (1. - cut);
    (0.17 + 0.92 * v) * (-(sq(dx) + sq(dy)) * 900. / (0.27 + v * v)).exp()
}
const SUN_X: f32 = 0.666;
const SUN_Y: f32 = 0.32;
const R: f32 = 0.174;
const HORIZON: f32 = 0.582;
fn sky(x: f32, y: f32) -> Rgb {
    let dx = (x - SUN_X) * 1.6;
    let dy = y - SUN_Y;
    let d = dx.hypot(dy);
    let a = dy.atan2(dx);
    let u = fb(x * 5., y * 5., 5);
    let wisps = fb((x + u * 0.22) * 6., (y + x * 0.44 + u * 0.33) * 7., 7);
    let cloud = fb(x * 13. + wisps * 3., y * 18. + u * 6., 7);
    let haze = (wisps * 0.47 + cloud * 0.31 + u * 0.22).max(0.1);
    let horizon = clamp(y * 1.58);
    let mut c = mix([9., 6., 24.], [72., 34., 146.], horizon);
    c = mix(
        c,
        [255., 153., 233.],
        (-sq((y - 0.59) * 8.) - sq(dx * 1.75)).exp() * 0.94,
    );
    c = plus(c, [50., 9., 105.], clamp((haze - 0.33) * 3.));
    let band = (-sq((y - 0.77 + x * 0.62) * 5.)).exp();
    c = plus(c, [111., 65., 146.], sq(clamp((haze - 0.3) * 2.6)) * band);
    c = plus(
        c,
        [210., 171., 255.],
        star(x * 1.6, y, 51., 0.88)
            + star(x * 1.6, y, 148., 0.90) * 0.7
            + star(x * 1.6, y, 320., 0.91) * 0.45,
    );
    let rim = (d - R).abs();
    let out = d > R;
    if !out {
        let stone = fb(dx * 31., dy * 31., 7);
        c = plus([12., 7., 27.], [19., 9., 39.], stone * stone);
        c = plus(c, [34., 10., 77.], sq(d / R) * (0.62 + dy * 2.4));
        c = plus(
            c,
            [107., 54., 200.],
            (-rim * 54.).exp() * (0.16 + 0.41 * sq(dy / R) + stone * 0.29),
        );
    } else {
        let rays = fb(a.sin() * 55., a.cos() * 55., 4);
        let corona = fb(41. * dx + 1.6 * wisps, 41. * dy + 1.9 * cloud, 6);
        c = plus(
            c,
            [110., 74., 203.],
            (-rim * 9.).exp() * (0.37 + corona * 0.52 + rays * 0.52),
        );
        c = plus(c, [94., 57., 175.], (-rim * 41.).exp() * corona * 2.);
    }
    let light = 0.42 + sq((a * 1.5 - 0.61).cos()) * 0.58;
    c = plus(c, [150., 73., 190.], (-rim * 120.).exp() * light);
    c = plus(c, [250., 225., 255.], (-rim * 470.).exp() * light * 1.9);
    if rim < 0.0011 {
        c = plus(c, [240., 194., 255.], 1.);
    }
    let px = dx - R * 0.754;
    let py = dy + R * 0.657;
    c = plus(
        c,
        [216., 166., 255.],
        (-px.hypot(py) * 42.).exp()
            + 0.43 * (-py.abs() * 1350. - px.abs() * 9.).exp()
            + 0.24 * (-px.abs() * 1370. - py.abs() * 19.).exp(),
    );
    let stratus = fb(x * 9. + 1., y * 105. + x * 11. + u * 3., 6);
    if y > 0.34 {
        c = mix(
            c,
            [253., 172., 255.],
            clamp((stratus - 0.51) * 3.) * clamp((y - 0.34) * 5.) * 0.58,
        );
    }
    c
}
fn ridge(x: f32, z: f32, i: usize) -> f32 {
    let s = i as f32;
    let v = (x - SUN_X).abs();
    let mut sum = 0.;
    let mut amp = 0.51;
    let (mut a, mut b) = (x * (9. + s) + 13.67 * s + 2., z * 0.7 + 4.25 * s);
    let mut weight = 1.;
    for _ in 0..7 {
        let r = 1. - (noise(a, b) * 2. - 1.).abs();
        let f = r * r * weight;
        sum += amp * f;
        weight = clamp(0.42 + f * 2.1);
        amp *= 0.49;
        (a, b) = (1.69 * a + 1.17 * b + 7.4, -1.17 * a + 1.69 * b - 2.);
    }
    let peak = [0.534, 0.557, 0.586, 0.609, 0.652][i];
    let slope = clamp(v * 3.55) * (0.83 + 0.20 * (x * 24. + i as f32 * 0.82).sin());
    let rises = match i {
        0 => 0.05 + 0.28 * slope,
        1 => 0.048 + 0.30 * slope,
        2 => 0.04 + 0.38 * slope,
        3 => 0.042 + 0.36 * slope,
        _ => 0.023 + 0.41 * slope,
    };
    peak - (0.43 + sum * 0.57) * rises + z.abs() * 0.076
}
fn landscape() -> (u32, u32, Vec<Rgb>) {
    let (w, h) = (2592, 1620);
    let mut pixels = vec![[0.; 3]; w * h];
    pixels.par_chunks_mut(w).enumerate().for_each(|(j, row)| {
        for (i, px) in row.iter_mut().enumerate() {
            let (x, y) = (i as f32 / w as f32, j as f32 / h as f32);
            if y < HORIZON + 0.002 {
                *px = sky(x, y);
            }
        }
    });
    let line = (h as f32 * HORIZON) as usize;
    for k in 0..5 {
        let mut layer = vec![vec![[0.; 3]; line + 1]; w];
        layer.par_iter_mut().enumerate().for_each(|(i, col)| {
            let x = i as f32 / w as f32;
            let dx = x - SUN_X;
            let side = if dx < 0. { 1. } else { -1. };
            let mut prev = line;
            let mut old = 0.;
            for step in 0..550 {
                let z = 1.66 - step as f32 * 0.0045;
                let hp = ridge(x, z, k);
                let at = (hp * h as f32) as usize;
                let norm_z = (old - hp) * 222.;
                old = hp;
                if at >= prev {
                    continue;
                }
                let nx = (ridge(x + 0.00045 * side, z, k) - hp) * 75.;
                let lum = clamp((nx * 0.9 - norm_z * 0.23 + 0.09) / (0.2 + nx.hypot(norm_z)));
                let mask = clamp(1.22 - (hp - 0.30) * 3.);
                let t = (k as f32 * 0.225 + z * 0.07).clamp(0., 1.);
                let shade = mix([88., 43., 149.], [6., 5., 16.], t);
                let highlight = mix([207., 140., 249.], [54., 34., 98.], t);
                let spec = clamp((lum + 0.17).powi(3) * mask);
                let c = mix(shade, highlight, 0.38 * lum + spec * 0.5);
                let color = mix(
                    c,
                    [251., 155., 225.],
                    (-sq(dx * 4.45) - sq((0.54 - hp) * 9.)).exp() * (0.93 - t * 0.83),
                );
                for px in &mut col[at..prev] {
                    *px = color;
                }
                prev = at;
            }
        });
        for (i, col) in layer.iter().enumerate() {
            for (j, p) in col.iter().enumerate() {
                if p[0] > 0. {
                    pixels[j * w + i] = *p;
                }
            }
        }
    }
    for j in line..h {
        for i in 0..w {
            let x = i as f32 / w as f32;
            let d = x - SUN_X;
            let y = (j - line) as f32 / h as f32;
            let v = noise(x * 180., y * 600.);
            let offset = y * 0.89 + (v - 0.5) * (0.008 + y * 0.27);
            let yy = line.saturating_sub((h as f32 * offset) as usize + 1);
            let src = pixels[yy * w + i];
            let n = fb(x * 34., y * 900., 4);
            let mut c = mix(mul(src, 0.63), [17., 9., 44.], y * 5.8);
            c = plus(
                c,
                [230., 151., 248.],
                clamp(n * 1.9 - 0.48) * (-d * d * 490. - y * 10.).exp(),
            );
            c = plus(c, [89., 51., 167.], (v - 0.4) * 0.25);
            pixels[j * w + i] = c;
        }
    }
    for i in 0..w {
        let x = i as f32 / w as f32;
        let edge = 0.645
            + (x - 0.666).abs().mul_add(1.75, -0.085).clamp(0., 0.11)
            + 0.026 * (fb(x * 50., 17., 6) - 0.5);
        for j in (h as f32 * edge) as usize..h {
            let y = j as f32 / h as f32;
            let rock = fb(x * 84., y * 78., 5);
            let c = plus(
                [11., 7., 23.],
                [54., 34., 92.],
                rock * (-(y - edge) * 68.).exp(),
            );
            pixels[j * w + i] = c;
        }
    }
    (w as u32, h as u32, pixels)
}

// A stack of translucent, creased silk contours with grazing highlights.
fn silk(w: usize, h: usize, version: usize) -> (u32, u32, Vec<Rgb>) {
    let mut pixels = vec![[0.; 3]; w * h];
    pixels.par_chunks_mut(w).enumerate().for_each(|(j, row)| {
        for (i, p) in row.iter_mut().enumerate() {
            let x = i as f32 / w as f32;
            let y = j as f32 / h as f32;
            let u = x + 0.37 * (y - 0.5);
            let v = y - 0.42 * (x - 0.5);
            let mut c = mix(
                [9., 6., 26.],
                [80., 38., 190.],
                (-sq((x - 0.2) * 2.) - sq((y - 0.58) * 2.)).exp(),
            );
            for layer in 0..7 {
                let f = layer as f32;
                let mid = f * 0.138 - 0.10;
                let phase = mid * 4.2 + version as f32 * 1.23;
                let a = (u * 5.64 + phase).sin();
                let b = (u * 10.4 - phase * 0.5).cos();
                let q = mid + 0.245 * a + 0.09 * b + (u * 2. + phase).sin() * 0.125;
                let t = v - q;
                if t < 0. {
                    c = plus(c, [73., 34., 206.], (t * 18.).exp() * 0.50);
                    continue;
                }
                let z = t * (2.8 + 0.96 * b);
                let k1 = (u * 8.8 + phase + z * 2.).sin();
                let k2 = (u * 5.4 - phase * 1.34 - z * 3.5).cos();
                let mut base = mix([19., 7., 67.], [130., 55., 255.], 0.45 + 0.54 * k1);
                base = mix(base, [77., 123., 255.], clamp(0.68 * k2 - 0.04));
                base = mix(
                    base,
                    [245., 125., 249.],
                    clamp(0.52 * k1 - 0.31 * k2 + 0.24 * b),
                );
                let line = z * (182. + 63. * k1) + 7. * b;
                let spec = (0.5 + 0.5 * line.cos()).powi(4);
                let low = clamp(0.44 + 0.56 * (k1 * 0.3 - k2 * 0.3 + 0.34 * b));
                let body = 0.135 + 0.75 * (-z * 3.1).exp() + low * 0.48;
                let mut color = mul(base, body);
                color = plus(
                    color,
                    [115., 86., 199.],
                    (spec * 0.42 + 0.38) * (-z * 2.8).exp() * (0.65 + 0.35 * b),
                );
                color = plus(
                    color,
                    [245., 217., 255.],
                    (-z * 76.).exp() * (0.23 + 0.49 * low),
                );
                color = plus(
                    color,
                    [154., 116., 231.],
                    (-sq((z - 0.15 - 0.05 * k1) * 14.)).exp() * low * 0.6,
                );
                c = mix(c, color, 0.96);
            }
            if version == 1 {
                c = [
                    c[2] * 0.28 + c[0] * 0.45,
                    c[1] * 0.82 + c[0] * 0.26,
                    c[2] * 0.86 + c[1] * 0.1,
                ];
            }
            *p = c;
        }
    });
    (w as u32, h as u32, pixels)
}
fn save(path: &str, (w, h, pixels): (u32, u32, Vec<Rgb>)) {
    let mut pix = Pixmap::new(w, h).unwrap();
    for (i, (dst, rgb)) in pix.data_mut().chunks_exact_mut(4).zip(pixels).enumerate() {
        let n = (hash(i as i32, 925) - 0.5) * 6.8;
        for k in 0..3 {
            dst[k] = (rgb[k] + n) as u8;
        }
        dst[3] = 255;
    }
    pix.save_png(path).unwrap();
}
pub fn prepare() {
    std::fs::create_dir_all("cache").unwrap();
    for (k, path) in ["cache/eclipse.png", "cache/velvet.png"]
        .into_iter()
        .enumerate()
    {
        if !std::path::Path::new(path).exists() || std::env::var("REDRAW").as_deref() == Ok(path) {
            save(
                path,
                if k == 0 {
                    landscape()
                } else {
                    silk(1536, 864, k - 1)
                },
            );
        }
    }
}
