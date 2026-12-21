//! Original Telei standby illustration. Regenerate with cargo run --release --example horizonte.
use image::{Rgb, RgbImage};
type Ink = [f32; 3];
const W: u32 = 1920;
const H: u32 = 1080;
fn hash(x: i32, y: i32) -> f32 {
    let mut v = (x as u32).wrapping_mul(1376312589) ^ (y as u32).wrapping_mul(374761393);
    v = (v ^ (v >> 13)).wrapping_mul(1274126177);
    (v ^ (v >> 16)) as f32 / u32::MAX as f32
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn mix(a: Ink, b: Ink, t: f32) -> Ink {
    std::array::from_fn(|i| lerp(a[i], b[i], t.clamp(0., 1.)))
}
fn fade(x: f32) -> f32 {
    x * x * (3. - 2. * x)
}
fn noise(x: f32, y: f32) -> f32 {
    let u = x.floor() as i32;
    let v = y.floor() as i32;
    let t = fade(x - u as f32);
    lerp(
        lerp(hash(u, v), hash(u + 1, v), t),
        lerp(hash(u, v + 1), hash(u + 1, v + 1), t),
        fade(y - v as f32),
    )
}
fn fb(mut x: f32, mut y: f32) -> f32 {
    let mut a = 0.54;
    let mut b = 0.;
    for _ in 0..7 {
        b += a * noise(x, y);
        a *= 0.49;
        x = x * 2.08 + 5.2;
        y = y * 2.03 + 2.7;
    }
    b
}
fn rgb(c: Ink) -> Rgb<u8> {
    Rgb(c.map(|b| b as u8))
}
fn dot(im: &mut RgbImage, x: i32, y: i32, c: Ink) {
    if let Some(p) = im.get_pixel_mut_checked(x as u32, y as u32) {
        *p = rgb(c)
    }
}
fn line(im: &mut RgbImage, x: i32, y: i32, x1: i32, y1: i32, c: Ink, n: i32) {
    let k = (x1 - x).abs().max((y1 - y).abs()).max(1);
    for j in 0..=k {
        for a in 0..n {
            for b in 0..n {
                dot(im, x + (x1 - x) * j / k + a, y + (y1 - y) * j / k + b, c)
            }
        }
    }
}
fn pine(im: &mut RgbImage, x: i32, y: i32, h: i32, c: Ink) {
    line(im, x, y, x, y - h, c, (h / 54).max(1));
    for i in 0..h * 9 / 10 {
        let len = (hash(x, i) * 0.13 * i as f32 + 1.) as i32;
        let sign = if i % 2 == 0 { 1 } else { -1 };
        line(
            im,
            x,
            y - h + i,
            x + sign * len,
            y - h + i + len / 2,
            c,
            1 + h / 96,
        );
    }
}
fn main() {
    let mut im = RgbImage::new(W, H);
    let dark = [12., 12., 27.];
    for (i, j, p) in im.enumerate_pixels_mut() {
        let x = i as f32 / W as f32;
        let y = j as f32 / H as f32;
        let dx = (x - 0.365) * 1.77778;
        let dy = y - 0.485;
        let r = dx.hypot(dy);
        let t = (y + 0.09 * (1. - x)).min(0.68);
        let mut c = if t < 0.36 {
            mix([44., 30., 67.], [230., 71., 69.], t / 0.36)
        } else {
            mix([230., 71., 69.], [255., 170., 86.], (t - 0.36) / 0.32)
        };
        let cloud = fb(x * 5., y * 18. + fb(x * 4., y * 3.) * 2.);
        let f = fb(x * 5. + 4., y * 41. + cloud * 1.5 + x * 2.);
        c = mix(
            c,
            [61., 32., 81.],
            (cloud * 0.65 + f * 0.35 - 0.46) * 4. * (1. - t),
        );
        c = mix(c, [255., 118., 66.], (f - 0.54) * 3. * (0.4 + cloud));
        c = mix(c, [255., 123., 46.], 0.65 * (-r * r * 5.).exp());
        c = mix(c, [255., 191., 79.], 0.75 * (-r * r * 14.).exp());
        if r < 0.216 {
            c = mix([255., 247., 184.], [255., 159., 62.], (dy + 0.18) * 2.6);
        }
        if y > 0.38 {
            c = mix(c, [255., 130., 61.], (fb(x * 6., y * 126.) - 0.58) * 2.5);
        }
        if hash(i as i32, j as i32) > 0.99935 && y < 0.28 {
            c = mix(c, [255., 244., 208.], hash(j as i32, 2));
        }
        *p = rgb(c);
    }
    for (x, y, s) in [(166, 218, 180), (1060, 210, 101), (756, 153, 44)] {
        for i in 0..s {
            let u = x + i;
            let v = y - i / 3;
            let old = im.get_pixel(u, v).0.map(|a| a as f32);
            dot(
                &mut im,
                u as i32,
                v as i32,
                mix(old, [255., 229., 173.], (1. - i as f32 / s as f32) * 0.95),
            );
        }
    }
    let hills = [
        (0.52, 0.07, [221., 83., 60.]),
        (0.555, 0.11, [183., 62., 68.]),
        (0.595, 0.16, [142., 47., 68.]),
        (0.64, 0.21, [103., 40., 70.]),
        (0.693, 0.17, [69., 32., 61.]),
        (0.725, 0.21, [45., 27., 53.]),
    ];
    for (k, (a, b, col)) in hills.iter().enumerate() {
        for i in 0..W {
            let x = i as f32 / W as f32;
            let valley = (x - 0.376).abs();
            let m = fb(x * 7. + 52., k as f32 * 9.1 + 1.);
            let h = a - b * (valley * 2.3).min(1.)
                + (m - 0.43) * (0.18 + 0.012 * k as f32)
                + 0.045 * (x * 15. + k as f32 * 1.5).sin();
            let start = (h * H as f32) as i32;
            for j in start..804 {
                let tint = (j - start) as f32 / 320.;
                let c = mix(
                    *col,
                    [255., 124., 75.],
                    tint * 0.5 + (0.4 - valley).max(0.) * 0.58,
                );
                dot(&mut im, i as i32, j, c);
            }
            if k >= 3 && i % 2 == 0 {
                pine(
                    &mut im,
                    i as i32,
                    start + 3,
                    ((hash(i as i32, k as i32) * 5. + 1.) * (k - 2) as f32) as i32,
                    *col,
                )
            }
        }
    }
    for j in 764..1080 {
        for i in 0..1920 {
            let x = i as f32 / 1920.;
            let a = (j - 764) as f32 / 316.;
            let shimmer = noise(x * 84., j as f32);
            let c = mix(
                [252., 102., 61.],
                [61., 27., 56.],
                a * 1.25 + (x - 0.36).abs() * 1.5 + shimmer * 0.27,
            );
            let bright = (0.125 - (x - 0.365).abs() + (shimmer - 0.7) * 0.25 - a * 0.05) * 8.;
            dot(&mut im, i, j, mix(c, [255., 206., 105.], bright));
        }
    }
    for k in 0..3 {
        for i in 0..1920 {
            let x = i as f32 / 1920.;
            let mut h = match k {
                0 => 0.61 + x * 0.65,
                1 => 1.36 - x * 0.67,
                _ => 0.81 + 0.34 * (x * 5.4).sin() - 0.085 * x,
            };
            if k == 2 {
                h = 0.84 + (0.4 - x) * 0.7 + 0.115 * (x * 8.8 - 1.3).sin();
                h = h.max(0.635 + (x - 0.762).abs() * 0.75) + (0.69 - x).max(0.) * 1.65;
            }
            h += (fb(x * 10., k as f32 + 8.) - 0.5) * 0.095;
            let c = if k == 0 {
                [44., 24., 49.]
            } else if k == 1 {
                [27., 20., 41.]
            } else {
                dark
            };
            let j = (h * H as f32) as i32;
            if j > 1300 {
                continue;
            }
            line(&mut im, i, j, i, 1080, c, 1);
            if i % 3 == 0 && (k != 2 || x > 0.86 || x < 0.68) {
                let height =
                    (hash(i, k) * hash(i, k + 1) * if k == 2 { 174. } else { 57. } + 5.) as i32;
                pine(&mut im, i, j + 4, height, c);
            }
        }
    }
    // Lattice mast, narrow walkways and guy wires.
    let x = 1462;
    let y = 244;
    for sign in [-1, 1] {
        line(&mut im, x, y + 116, x + sign * 233, 875, dark, 1);
        line(&mut im, x, y + 270, x + sign * 179, 886, dark, 1);
        for l in 0..16 {
            let a = 5 + l * l / 7;
            let b = 5 + (l + 1) * (l + 1) / 7;
            let v = y + 70 + l * 31;
            line(&mut im, x + sign * a, v, x + sign * b, v + 31, dark, 4);
            line(&mut im, x + sign * a, v, x - sign * b, v + 31, dark, 2);
            line(&mut im, x - a, v, x + a, v, dark, 3);
        }
        for off in [98, 162, 235] {
            line(&mut im, x - 26, y + off, x + 26, y + off, dark, 5);
            line(
                &mut im,
                x + sign * 20,
                y + off,
                x + sign * 20,
                y + off - 29,
                dark,
                4,
            );
            line(
                &mut im,
                x + sign * 18,
                y + off - 6,
                x + sign * 18,
                y + off - 23,
                dark,
                6,
            );
        }
    }
    line(&mut im, x, y, x, y + 84, dark, 4);
    line(&mut im, x - 1, y + 42, x - 1, y + 116, dark, 7);
    for off in [0, 94, 158, 232] {
        for a in -24..25 {
            for b in -24..25 {
                let t = ((a * a + b * b) as f32).sqrt();
                let old = im
                    .get_pixel((x + a) as u32, (y + b + off) as u32)
                    .0
                    .map(|q| q as f32);
                dot(
                    &mut im,
                    x + a,
                    y + b + off,
                    mix(
                        old,
                        if t < 4. {
                            [255., 249., 199.]
                        } else {
                            [255., 26., 6.]
                        },
                        (1. - t / 24.).powi(3),
                    ),
                );
            }
        }
    }
    for i in 0..112 {
        line(
            &mut im,
            1316 + i,
            747 - (i.min(112 - i)) / 2,
            1316 + i,
            842,
            dark,
            2,
        );
    }
    for i in [1344, 1357, 1370] {
        line(&mut im, i, 751, i, 761, [255., 149., 56.], 6)
    }
    for x in [12, 65, 128, 164, 237, 287, 323, 1874, 1919, 1786] {
        pine(&mut im, x, 1084, (hash(x, 77) * 216. + 142.) as i32, dark);
    }
    for (i, j, p) in im.enumerate_pixels_mut() {
        let n = (hash(i as i32 + 1389, j as i32) - 0.5) * 16.;
        *p = rgb(p.0.map(|byte| byte as f32 + n));
    }
    std::fs::create_dir_all("assets").unwrap();
    im.save("assets/horizonte.png").unwrap();
}
