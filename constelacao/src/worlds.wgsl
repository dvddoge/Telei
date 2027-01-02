// One of the six worlds. The plates hold the light and the relief; here the air,
// the water and the lights of the sky move.
struct Scene {
    view: vec4f,  // size in pixels, time, world
    place: vec4f, // corner of the surface, radius, mirrored
    more: vec4f,  // how much of the plates has arrived
}
@group(0) @binding(0) var<uniform> S: Scene;
@group(1) @binding(0) var ground: texture_2d<f32>; // colour, outline
@group(1) @binding(1) var heaven: texture_2d<f32>; // colour, moving lights above and water below
@group(1) @binding(2) var soft: sampler;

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
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x),
        mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x),
        u.y,
    );
}
fn drift(p: vec2f) -> f32 {
    return 0.56 * noise(p) + 0.29 * noise(p * 2.1 + 7.3) + 0.15 * noise(p * 4.3 + 3.1);
}

const ASPECT: f32 = 2.3273;
// Order: Órbita, Jardim, Vértice, Horizonte, Eclipse, Fantasmas.
const LEVEL = array<f32, 6>(0.60, 0.60, 0.62, 0.62, 0.62, 0.64);
// Where the eye goes when the frame is narrower than the picture.
const FOCUS = array<f32, 6>(0.24, 0.24, 0.24, 0.72, 0.24, 0.24);
const AIR = array<vec3f, 6>(
    vec3f(0.80, 0.60, 0.80), vec3f(1.00, 0.80, 0.72), vec3f(0.42, 0.72, 0.72),
    vec3f(1.00, 0.72, 0.50), vec3f(0.80, 0.68, 0.74), vec3f(0.78, 0.52, 0.72),
);
const HIGH = array<vec3f, 6>(
    vec3f(0.10, 0.08, 0.22), vec3f(0.27, 0.19, 0.34), vec3f(0.04, 0.11, 0.17),
    vec3f(0.24, 0.13, 0.20), vec3f(0.06, 0.11, 0.25), vec3f(0.12, 0.08, 0.20),
);

fn aurora(v: f32, y: f32) -> vec3f {
    let foot = mix(vec3f(0.42, 0.40, 0.92), vec3f(0.22, 0.92, 0.70), smoothstep(0.10, 0.55, v));
    return mix(vec3f(0.55, 0.36, 0.88), foot, smoothstep(0.02, 0.34, y)) * v;
}

/// A rare, thin streak. Each one has its own place and hour.
fn meteor(q: vec2f, t: f32, seed: f32, pixel: f32) -> f32 {
    let pace = 7.0 + seed * 3.0;
    let turn = floor(t / pace + seed * 0.37);
    let age = fract(t / pace + seed * 0.37) * pace / 0.95;
    if age > 1.0 { return 0.0; }
    let start = vec2f(0.30 + 0.62 * hash(vec2f(turn, seed)), 0.02 + 0.20 * hash(vec2f(seed, turn)));
    let way = normalize(vec2f(-0.90, 0.30 + 0.14 * hash(vec2f(turn, seed + 4.0))));
    let p = (q - start) * vec2f(ASPECT, 1.0) - way * age * 0.62;
    let along = dot(p, -way);
    let side = abs(dot(p, vec2f(-way.y, way.x)));
    let wide = max(0.0011, pixel * 0.7);
    let tail = exp(-along * 9.0) * step(0.0, along) * exp(-pow(side / wide, 2.0));
    let head = exp(-dot(p, p) / (wide * wide * 5.0));
    return (tail + head) * smoothstep(0.0, 0.12, age) * (1.0 - smoothstep(0.55, 1.0, age));
}

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let size = S.view.xy;
    let t = S.view.z;
    let w = i32(S.view.w);
    let point = pos.xy - S.place.xy;
    let uv = point / size;
    let corner = abs(point - size * 0.5) - size * 0.5 + S.place.z;
    let edge = length(max(corner, vec2f(0.0))) + min(max(corner.x, corner.y), 0.0) - S.place.z;

    // The frame keeps the bright body of the sky and the shore, whatever its shape.
    let aspect = size.x / size.y;
    let part = vec2f(min(aspect / ASPECT, 1.0), min(ASPECT / aspect, 1.0)) * 0.975;
    let x = select(uv.x, 1.0 - uv.x, S.place.w > 0.5);
    let q = vec2f(x, uv.y) * part + (1.0 - part) * vec2f(FOCUS[w], 0.36);
    let pixel = part.y / size.y;
    let fine = 1.0 - smoothstep(0.0022, 0.0060, pixel);

    // The ground leans a little more than the sky: a slow sense of depth.
    let sway = sin(t * 0.05);
    let a = q + vec2f(sway * 0.0050, 0.0);
    let b = q + vec2f(sway * 0.0016, 0.0);
    let dx = dpdx(q);
    let dy = dpdy(q);
    let deep = a.y - LEVEL[w];

    let far = textureSampleGrad(heaven, soft, b, dx, dy);
    var c = far.rgb;
    if w == 2 {
        let bend = vec2f(drift(vec2f(b.x * 7.0, t * 0.10)) - 0.5, drift(vec2f(b.x * 11.0 + 9.0, t * 0.13)) - 0.5);
        let v = textureSampleGrad(heaven, soft, b + bend * vec2f(0.030, 0.045), dx, dy).a;
        c += aurora(v * (0.72 + 0.56 * drift(vec2f(b.x * 5.0 - t * 0.06, 3.0))), b.y) * 0.80;
    } else {
        let blink = 0.45 + 0.75 * noise(b * vec2f(420.0, 180.0) + t * vec2f(0.55, 0.38));
        c += vec3f(1.0, 0.95, 0.97) * far.a * mix(0.75, blink, fine);
        if w == 4 {
            c += vec3f(0.86, 0.93, 1.0) * (meteor(b, t, 0.0, pixel) + meteor(b, t, 1.0, pixel) + meteor(b, t, 2.0, pixel));
        }
    }

    // Water: the painted reflection, moved by slow ripples that stretch far away.
    let near = textureSampleGrad(ground, soft, a, dx, dy);
    let water = textureSampleGrad(heaven, soft, a, dx, dy).a * smoothstep(0.9, 1.0, near.a) * step(0.0, deep);
    let reach = max(deep, 0.002);
    let wave = noise(vec2f((a.x - 0.5) * 9.0 / (reach + 0.05) + t * 0.22, 7.0 / (reach + 0.03) + t * 0.60)) - 0.5;
    let pull = water * fine * smoothstep(0.0, 0.10, deep);
    let moved = textureSampleGrad(ground, soft, a + vec2f(wave * 0.006, wave * 0.012) * pull, dx, dy).rgb;
    var land = mix(near.rgb, moved, water);
    if w == 2 {
        let up = vec2f(a.x + wave * 0.02, LEVEL[w] - deep * 0.95 + wave * 0.02);
        let v = textureSampleGrad(heaven, soft, up, dx, dy).a * step(up.y, LEVEL[w] - 0.16);
        land += aurora(v, up.y) * water * 0.26;
    }
    land += AIR[w] * smoothstep(0.22, 0.48, wave) * pull * 0.085 * exp(-deep * 4.0);
    c = mix(c, land, near.a);

    // Mist resting in the valley.
    let bank = exp(-pow((a.y - LEVEL[w] + 0.022) / 0.040, 2.0));
    let veil = smoothstep(0.40, 0.85, drift(vec2f(a.x * 4.0 - t * 0.014, a.y * 13.0 + t * 0.006)));
    c = mix(c, AIR[w] * 0.92, bank * veil * 0.30 * near.a);

    let still = mix(HIGH[w], AIR[w] * 0.45, smoothstep(0.0, 0.9, uv.y));
    c = mix(still, c, S.more.x);
    c += (hash(pos.xy + fract(t) * 61.0) - 0.5) / 200.0;
    return vec4f(clamp(c, vec3f(0.0), vec3f(1.0)), clamp(0.5 - edge, 0.0, 1.0));
}
