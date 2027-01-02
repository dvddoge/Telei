// The three bars of the brand are windows over one landscape at daybreak.
// Distances are measured in units of the drawing of the mark (32 tall).
struct Scene {
    view: vec4f,  // size in pixels, time, how much the middle window is open
    place: vec4f, // corner of the surface, centre of the mark
    form: vec4f,  // pixels per unit, growth of the middle window, side windows, sun
    more: vec4f,  // travelling light, glow over the room, gaze
    tint: vec4f,  // colour of who is at the window, amount
}
@group(0) @binding(0) var<uniform> S: Scene;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4f(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn hash(p: vec2f) -> f32 {
    var q = fract(vec3f(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(
        mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x),
        mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x),
        u.y,
    );
}
fn cloud(q: vec2f) -> f32 {
    var p = q;
    var a = 0.5;
    var v = 0.0;
    for (var i = 0; i < 4; i++) {
        v += a * noise(p);
        p = p * 2.03 + vec2f(17.1, 9.2);
        a *= 0.5;
    }
    return v;
}

const SLANT: f32 = 0.357;
const SHORE: f32 = 6.0;

fn slab(p: vec2f, c: vec2f, h: vec2f, r: f32) -> f32 {
    var q = p - c;
    q.x += SLANT * q.y;
    let e = abs(q) - h + r;
    return (length(max(e, vec2f(0.0))) + min(max(e.x, e.y), 0.0) - r) * 0.94;
}

fn shoreline(day: f32) -> vec3f {
    return mix(vec3f(0.50, 0.27, 0.36), vec3f(1.00, 0.76, 0.55), day);
}
fn air(y: f32, day: f32) -> vec3f {
    let v = clamp((SHORE - y) / 23.0, 0.0, 1.0);
    let low = shoreline(day);
    let middle = mix(vec3f(0.27, 0.17, 0.31), vec3f(0.88, 0.51, 0.49), day);
    let high = mix(vec3f(0.13, 0.10, 0.21), vec3f(0.43, 0.31, 0.50), day);
    return mix(mix(low, middle, smoothstep(0.0, 0.48, v)), high, smoothstep(0.3, 1.0, v));
}

fn sunrise() -> vec2f {
    return vec2f(0.3, mix(9.6, -5.6, S.form.w)) + S.more.zw * 0.5;
}
fn heaven(p: vec2f, day: f32, t: f32) -> vec3f {
    var c = air(p.y, day);
    let at = sunrise();
    let d = length(p - at);
    let disc = mix(vec3f(1.00, 0.62, 0.47), vec3f(1.00, 0.95, 0.83), day);
    c += disc * (0.34 * exp(-d * 0.17) + 0.20 * exp(-max(d - 5.0, 0.0) * 0.55)) * (0.35 + 0.65 * day);
    c = mix(c, disc, 1.0 - smoothstep(4.94, 5.06, d));
    let n = cloud(vec2f(p.x * 0.085 + t * 0.016, p.y * 0.34 + 4.0));
    let veil = smoothstep(0.46, 0.78, n) * smoothstep(-15.0, -3.0, p.y);
    return mix(c, mix(shoreline(day), vec3f(1.0, 0.90, 0.82), 0.30 * day), veil * 0.42);
}

fn landscape(p: vec2f, t: f32) -> vec3f {
    let day = smoothstep(0.0, 1.0, S.form.w);
    let low = shoreline(day);
    let far = mix(vec3f(0.24, 0.15, 0.27), vec3f(0.67, 0.40, 0.46), day);
    let near = mix(vec3f(0.16, 0.10, 0.20), vec3f(0.43, 0.26, 0.37), day);
    var c: vec3f;
    if p.y < SHORE {
        c = heaven(p, day, t);
        let x = p.x + S.more.z * 0.2;
        let one = SHORE - 1.0 - 3.6 * noise(vec2f(x * 0.105 + 3.1, 1.0)) - 0.5 * noise(vec2f(x * 0.5, 4.0));
        c = mix(c, mix(far, low, 0.36 * smoothstep(one, SHORE, p.y)), smoothstep(-0.05, 0.05, p.y - one));
        let two = SHORE - 0.1 - 2.5 * noise(vec2f(x * 0.15 + 11.7, 2.0)) * smoothstep(1.0, 12.0, abs(x + 1.0));
        c = mix(c, mix(near, low, 0.28 * smoothstep(two, SHORE, p.y)), smoothstep(-0.05, 0.05, p.y - two));
    } else {
        // Calm water: the same sky, broken by slow ripples.
        let deep = p.y - SHORE;
        let wave = (noise(vec2f(p.x * 0.5 + t * 0.10, deep * 3.6 - t * 0.32)) - 0.5) * (0.5 + deep * 0.34);
        let back = vec2f(p.x + wave * 1.4, SHORE - deep * 1.25 + wave);
        c = heaven(back, day, t) * mix(0.66, 0.86, day);
        c = mix(c, far, 0.34 * exp(-deep * 0.6));
        let lane = exp(-pow((p.x - 0.3) / (2.4 + deep * 0.34), 2.0));
        let spark = smoothstep(0.60, 0.86, noise(vec2f(p.x * 0.9 + t * 0.14, deep * 4.6 - t * 0.46)));
        c += vec3f(1.0, 0.82, 0.62) * lane * spark * 0.42 * day;
        let bank = SHORE + 8.4 - 2.3 * noise(vec2f(p.x * 0.13 + 20.0, 7.0)) + 0.05 * p.x;
        c = mix(c, mix(vec3f(0.11, 0.07, 0.13), vec3f(0.24, 0.14, 0.23), day), smoothstep(-0.06, 0.06, p.y - bank));
    }
    return c;
}

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let t = S.view.z;
    let point = pos.xy - S.place.xy;
    let unit = S.form.x;
    let p = (point - S.place.zw) / unit;
    let grow = S.form.y;
    let day = smoothstep(0.0, 1.0, S.form.w);
    let middle = slab(p / grow, vec2f(0.0), vec2f(6.3, 16.0), 2.1) * grow;
    let left = slab(p, vec2f(-15.0, 1.2), vec2f(6.1, 7.2), 1.8);
    let right = slab(p, vec2f(15.0, -4.6), vec2f(6.1, 7.6), 1.8);

    // The room around the windows.
    let uv = point / S.view.xy;
    var c = mix(vec3f(0.072, 0.050, 0.086), vec3f(0.122, 0.070, 0.092), smoothstep(0.0, 1.1, uv.y));
    let low = shoreline(day);
    let spill = mix(mix(low, vec3f(0.98, 0.40, 0.44), 0.42), S.tint.rgb, S.tint.a * 0.6);
    let sides = S.form.z;
    let near = 0.62 * exp(-max(middle, 0.0) * 0.20)
        + sides * 0.34 * (exp(-max(left, 0.0) * 0.24) + exp(-max(right, 0.0) * 0.24));
    let away = length((point - S.place.zw) / S.view.y);
    let wide = exp(-away * away * 2.6);
    c += spill * (near * 0.24 + wide * 0.17) * S.more.y * (0.45 + 0.55 * day);

    let view = landscape(p / grow, t);
    let scene = mix(view, view * (0.62 + 0.62 * S.tint.rgb), S.tint.a * 0.5);
    var hole = 0.0;
    for (var i = 0; i < 3; i++) {
        var d = left;
        var show = sides;
        if i == 1 { d = middle; show = 1.0; }
        if i == 2 { d = right; }
        let cover = clamp(0.5 - d * unit, 0.0, 1.0) * show;
        if cover <= 0.0 { continue; }
        // A breath of light crosses the three windows, one after the other.
        let beat = 0.5 + 0.5 * cos(t * 2.5 - f32(i) * 0.95);
        let lit = mix(1.0, 0.74 + 0.38 * beat * beat, S.more.x);
        let pane = clamp((p.y / grow + 16.0) / 32.0, 0.0, 1.0);
        var g = scene * lit;
        g += vec3f(1.0, 0.93, 0.86) * 0.05 * (1.0 - pane);
        // Thickness of the glass: bright where the light arrives, dark below.
        let px = -d * unit;
        let thick = max(1.4, unit * 0.13);
        let rim = 1.0 - smoothstep(0.0, thick, px);
        g += vec3f(1.0, 0.90, 0.80) * rim * (0.34 - 0.26 * pane) * (0.4 + 0.6 * day);
        if i == 1 && S.view.w > 0.0 {
            // The sun itself opens: its light runs ahead and the app is behind it.
            let front = S.view.w * 33.0;
            let gone = 1.0 - smoothstep(front - 9.0, front, length(p / grow - sunrise()));
            g += vec3f(1.0, 0.72, 0.50) * (1.0 - smoothstep(front - 4.0, front + 7.0, length(p / grow - sunrise()))) * 0.6;
            hole = cover * gone;
        }
        c = mix(c, g, cover);
    }
    let edge = length((uv - 0.5) * vec2f(1.0, 0.9));
    c *= 1.0 - 0.20 * smoothstep(0.45, 0.85, edge);
    c += (hash(pos.xy + fract(t) * 61.0) - 0.5) / 190.0;
    return vec4f(clamp(c, vec3f(0.0), vec3f(1.0)), 1.0 - hole);
}
