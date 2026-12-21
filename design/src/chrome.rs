//! Orthographic projection of a swept, polished trefoil tube. The only lighting is procedural.
use rayon::prelude::*;
use resvg::tiny_skia::Pixmap;
use std::f32::consts::TAU;
type V = [f32; 3];
fn add(a: V, b: V, k: f32) -> V {
    std::array::from_fn(|i| a[i] + k * b[i])
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: V) -> V {
    let d = dot(a, a).sqrt().max(1e-7);
    a.map(|v| v / d)
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn curve(t: f32) -> V {
    let x = 0.260 * t.sin() + 0.504 * (2. * t).sin();
    let y = 0.260 * t.cos() - 0.504 * (2. * t).cos();
    let z = -0.31 * (3. * t).sin();
    let yy = y * 0.966 + z * 0.259;
    [
        0.83 * x + 0.557 * yy,
        0.83 * yy - 0.557 * x,
        z * 0.966 - y * 0.259,
    ]
}
fn env(n: V) -> V {
    let [x, y, z] = n;
    let mut c = [7., 4., 20.];
    let h = y + x * 0.29 + 0.29 * z;
    let band = |t: f32, w: f32| (-(t / w).abs().powf(5.)).exp();
    c = add(
        c,
        [67., 14., 198.],
        (0.44 - 0.42 * x - 0.4 * y + 0.12 * z).max(0.),
    );
    c = add(
        c,
        [174., 124., 246.],
        band(h - 0.21, 0.18) * (0.62 + 0.52 * x),
    );
    c = add(
        c,
        [229., 224., 253.],
        band(h - 0.38, 0.056) * (0.94 + 0.72 * x),
    );
    c = add(
        c,
        [131., 95., 255.],
        band(h + 0.315, 0.4) * (-z * 0.45 + 0.72),
    );
    c = add(
        c,
        [247., 201., 221.],
        band(h + 0.56 + 0.21 * z, 0.036) * (0.65 - 0.34 * x),
    );
    c = add(c, [198., 160., 250.], band(h + 0.73, 0.064) * 0.59);
    c = add(
        c,
        [237., 197., 252.],
        band(x - 0.25 + y * 0.53, 0.126) * band(z - 0.83, 0.38),
    );
    c = add(
        c,
        [110., 172., 255.],
        band(x + 0.73 + 0.35 * y, 0.12) * band(z + 0.34, 0.52),
    );
    c = add(
        c,
        [255., 134., 250.],
        band(x - 0.89 - 0.17 * y, 0.086) * band(z + 0.23, 0.38),
    );
    c
}
pub fn render() {
    const W: usize = 1536;
    const H: usize = 864;
    let n = 1240;
    let points: Vec<_> = (0..n)
        .map(|i| {
            let t = i as f32 * TAU / n as f32;
            let r = 0.158 + 0.039 * (3. * t + 1.).sin();
            (curve(t), r, t)
        })
        .collect();
    let mut out = Pixmap::new(W as u32, H as u32).unwrap();
    out.data_mut()
        .par_chunks_mut(W * 4)
        .enumerate()
        .for_each(|(j, row)| {
            let y = (j as f32 - H as f32 * 0.485) / 365.;
            let mut zbuf = [-10f32; W];
            let mut ids = [0usize; W];
            for (i, ([a, b, c], r, _)) in points.iter().copied().enumerate() {
                let dy = y - b;
                let rem = r * r - dy * dy;
                if rem <= 0. {
                    continue;
                }
                let l = (768. + (a - rem.sqrt()) * 365.) as usize;
                let h = (768. + (a + rem.sqrt()) * 365.) as usize;
                for px in l..=h.min(W - 1) {
                    let dx = (px as f32 - 768.) / 365. - a;
                    let z = c + (rem - dx * dx).sqrt();
                    if z > zbuf[px] {
                        zbuf[px] = z;
                        ids[px] = i;
                    }
                }
            }
            for (i, p) in row.chunks_exact_mut(4).enumerate() {
                let x = (i as f32 - 768.) / 365.;
                let mut col = add(
                    [11., 7., 30.],
                    [94., 37., 183.],
                    (-0.6 * x * x - 0.79 * (y - 0.38).powi(2)).exp(),
                );
                col = add(
                    col,
                    [178., 101., 194.],
                    (-0.44 * (x + 0.84).powi(2) - 3.4 * (y - 1.).powi(2)).exp(),
                );
                col = add(
                    col,
                    [51., 42., 202.],
                    (-2. * (x - 1.2).powi(2) - 1.5 * (y + 0.43).powi(2)).exp(),
                );
                let z = zbuf[i];
                if z > -9. {
                    let (p0, _, t) = points[ids[i]];
                    let p = [x, y, z];
                    let tangent = unit(add(curve(t + 0.002), curve(t - 0.002), -1.));
                    let normal = unit(add(p, p0, -1.));
                    let side = unit(cross(normal, tangent));
                    let normal = unit(add(
                        normal,
                        tangent,
                        -dot(tangent, normal) - 0.02 * (3. * t + 1.).cos(),
                    ));
                    let angle = dot(normal, [0., 1., 0.]).atan2(normal[0]) + t * 0.9;
                    let normal = unit(add(
                        normal,
                        side,
                        0.041 * (angle * 5.).sin() + 0.1 * (t * 7.).sin(),
                    ));
                    let refl = add([0., 0., -1.], normal, 2. * normal[2]);
                    let mut lit = env(refl);
                    let mut occlusion = 0f32;
                    let mut bounce = 0f32;
                    for &(point, r, _) in points.iter().step_by(14) {
                        let ray = add(point, p, -1.);
                        let d = dot(ray, ray).sqrt();
                        let hemi = (dot(normal, ray) / d).max(0.);
                        occlusion = occlusion.max(hemi * (r / d) * 1.2);
                        let s = dot(refl, ray);
                        if s > 0.13 && hemi > 0.05 {
                            bounce = bounce.max(((s * s + r * r - d * d) * 120.).clamp(0., 1.));
                        }
                    }
                    let fresnel = (1. - normal[2].abs()).powi(3);
                    lit = add(lit, [172., 121., 255.], fresnel * 1.17);
                    let factor = (1. - 0.74 * occlusion.clamp(0., 1.)) * (1. - bounce * 0.72);
                    col = add(lit.map(|c| c * factor), [60., 17., 170.], bounce * 0.27);
                }
                let k = (i + j * W) as u32;
                let grain = ((k.wrapping_mul(3731467873) ^ (k >> 2).wrapping_mul(478009047)) % 1000)
                    as f32
                    * 0.009
                    - 4.5;
                for q in 0..3 {
                    p[q] = (col[q] + grain) as u8;
                }
                p[3] = 255;
            }
        });
    out.save_png("cache/chrome.png").unwrap();
    crate::board::pixmap_down(&out, "cache/chrome-p.png", 768);
}
