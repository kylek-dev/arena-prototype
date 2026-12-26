// Starless Maw: what falls in from beside the blade (ADR 0200, `air.rs`). The
// first card is a sheet along the blade, a little behind it, with fine dust,
// small crumbs, dense near the hole, and soot close to it. The next three are
// the wide infall: torn black smoke on tilted discs, one side of each before the
// blade and the other behind it, that winds down into the small hole. Each of
// the others is a crumb of steel or stone that circles the hole in the blade's
// own plane and is swallowed. Painting, left half: G dust, laid along the way
// it falls, and cover the soot; R shade and B cover of sixteen crumbs, four rows
// of four. Right half (scripts/vfx/starless_maw_infall.py), in turns round the
// hole and the logarithm of the way to it: R the ring's light on the smoke, G
// threads, B the sky's light, cover how thick. extra: x, y as in blade.wesl; z
// how far the infall reaches, in lengths of the blade; w how open its discs lie.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> air: Air;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

struct Vertex {
    @builtin(instance_index) instance: u32,
    // The blade's heel, and the way from there to its tip (m).
    @location(0) heel: vec3<f32>,
    @location(1) blade: vec3<f32>,
    // Which corner, -1 to 1; which card and of how many.
    @location(2) corner: vec2<f32>,
    @location(3) card: vec2<f32>,
    // The way across to the blade's edge (half its width, m); w: half its
    // thickness.
    @location(4) across: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    // The sheet: from the hole, along and across, in halves of the blade's
    // width. A crumb: its place in the painting.
    @location(0) z: vec2<f32>,
    @location(1) at: vec2<f32>,
    // x: 0 the sheet, 1 a crumb, 2 the infall; y: how much of it is there; z: how near the
    // ring's light; w: steel or stone.
    @location(2) @interpolate(flat) now: vec4<f32>,
    // The infall: how it lags behind a moving blade, in its own plane; how much
    // of it is there; which disc.
    @location(3) @interpolate(flat) lag: vec4<f32>,
};

// How far the sheet reaches beside the blade, in halves of its width.
const REACH: f32 = 3.0;
const DISCS: f32 = 3.0;

fn rand(a: f32, b: f32) -> f32 {
    var p = fract(vec3<f32>(a, b, a + 3.7) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

// How things fall toward the hole, as water runs to a drain between two
// walls: `z` from it, x along the blade, y across, the walls at y = -1 and 1.
// x: which stream (going round, twice); y: how long it still has to fall;
// z: how fast it goes there.
fn fall(z: vec2<f32>, turn: f32) -> vec3<f32> {
    let a = clamp(z.x * 1.5708, -20.0, 20.0);
    let b = z.y * 1.5708;
    let sh = sinh(a);
    let ch = cosh(a);
    let near = sh * sh + sin(b) * sin(b);
    let which = atan2(ch * sin(b), sh * cos(b)) + turn * exp(-1.6 * length(z));
    let speed = sqrt((sh * sh + cos(b) * cos(b)) / max(near, 1e-4));
    return vec3<f32>(which / 3.14159265, 0.5 * log(1.0 + near), speed);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let across = (model * vec4<f32>(v.across.xyz, 0.0)).xyz;
    let wide = max(length(across), 1e-4);
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    var out: VertexOutput;
    out.lag = vec4<f32>(0.0);
    if (v.card.x > 0.5 && v.card.x < DISCS + 0.5) {
        let k = v.card.x - 1.0;
        let long = max(length(blade), 1e-4);
        let up = blade / long;
        let hole = heel + blade * air.extra.x;
        let eye = normalize(view.world_position - hole);
        let out_way = cross(up, eye);
        let side = out_way / max(length(out_way), 1e-4);
        let front = cross(side, up);
        // Each disc leans another way and lies more or less open to the eye.
        let lean = vec3<f32>(0.20, -0.10, 0.42)[u32(k)];
        let open = clamp(air.extra.w * vec3<f32>(1.0, 1.18, 0.8)[u32(k)], 0.1, 1.0);
        let reach = long * air.extra.z * vec3<f32>(1.0, 0.86, 0.72)[u32(k)];
        let x_way = up * cos(lean) + side * sin(lean);
        let y_way = (side * cos(lean) - up * sin(lean)) * open + front * sqrt(1.0 - open * open);
        // Smoke is slower than steel: its rim stays behind, its heart is held.
        let before = get_previous_world_from_local(v.instance);
        let was = (before * vec4<f32>(v.heel + v.blade * 0.6, 1.0)).xyz;
        let moved = (heel + blade * 0.6 - was) / max(globals.delta_time, 0.004);
        let speed = length(moved);
        let drag = -moved * 0.075 / reach;
        var lag = vec2<f32>(dot(drag, x_way), dot(drag, normalize(side * cos(lean) - up * sin(lean))) / open);
        lag *= min(1.0, 0.75 / max(length(lag), 1e-4));
        let at = v.corner * (1.0 + length(lag));
        let world = hole + (x_way * at.x + y_way * at.y) * reach - eye * wide * 0.35;
        out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
        out.z = at;
        // Across from the blade, and before it (below 0 behind).
        out.at = vec2<f32>(at.x * sin(lean) + at.y * cos(lean) * open, at.y * sqrt(1.0 - open * open)) * reach / wide;
        out.now = vec4<f32>(2.0, seed, wide / reach, 0.0);
        out.lag = vec4<f32>(lag, 1.0 - 0.75 * smoothstep(4.5, 9.0, speed), k);
        return out;
    }
    if (v.card.x < 0.5) {
        let eye = normalize(view.world_position - (heel + blade * 0.5));
        let out_way = cross(blade, eye);
        let side = out_way / max(length(out_way), 1e-5);
        let along = v.corner.y * 0.5 + 0.5;
        let world = heel + blade * along + side * wide * REACH * v.corner.x - eye * wide * 0.3;
        out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
        out.z = vec2<f32>((along - air.extra.x) * length(blade) / wide, v.corner.x * REACH);
        out.at = v.corner;
        out.now = vec4<f32>(0.0, seed, 0.0, 0.0);
        return out;
    }
    let k = v.card.x;
    let up = normalize(blade);
    let over = across / wide;
    let flat_out = cross(up, over);
    let lives = 1.7 + 1.3 * rand(k, 3.0);
    let clock = (globals.time + seed) / lives + rand(k, 5.0);
    let n = floor(clock) % 997.0;
    let age = fract(clock);
    let key = k * 31.0 + seed;
    let r = vec4<f32>(rand(n, key + 1.0), rand(n, key + 2.0), rand(n, key + 3.0), rand(n, key + 4.0));
    // It circles in, quicker and quicker: a spiral.
    let start = mix(1.7, 3.1, r.x);
    let far = start * pow(max(1.0 - age, 0.0), 0.62);
    let angle = r.y * 6.2832 - 2.6 * log(max(far, 0.12) / start) + age * 1.2;
    let out_from = up * cos(angle) + over * sin(angle);
    let onward = over * cos(angle) - up * sin(angle);
    // Half of them pass before the blade, half behind; all come to its face.
    let face = select(-1.0, 1.0, k % 2.0 > 0.5);
    let lift = flat_out * face * (v.across.w + wide * (0.05 + 0.10 * (r.w - 0.5) * far));
    let middle = heel + blade * air.extra.x + out_from * far * wide + lift;
    let shows = smoothstep(0.0, 0.10, age) * smoothstep(0.18, 0.5, far);
    let from_afar = 1.0 + 1.4 * smoothstep(1.2, 6.0, distance(view.world_position, middle));
    let size = wide * mix(0.07, 0.23, r.z * r.z) * shows * from_afar;
    // Drawn out along its way as it goes in.
    let long = 1.0 + 0.9 * smoothstep(1.4, 0.5, far);
    let spin = (r.w - 0.5) * 5.0 * age * smoothstep(0.5, 1.4, far);
    let way = normalize(onward - out_from * 0.55);
    let other = cross(flat_out, way);
    let x = way * cos(spin) + other * sin(spin);
    let y = other * cos(spin) - way * sin(spin);
    let world = middle + (x * v.corner.y * long + y * v.corner.x) * size;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    let which = floor(r.w * 15.999);
    out.z = vec2<f32>(0.0);
    out.at = (vec2<f32>(which % 4.0, floor(which * 0.25)) + (v.corner * 0.5 + 0.5) * 0.96 + 0.02) * vec2<f32>(0.125, 0.25);
    out.now = vec4<f32>(1.0, shows, exp(-1.3 * max(far - 0.4, 0.0)), step(0.62, r.y));
    return out;
}

fn rand4(c: vec2<f32>, layer: f32) -> vec4<f32> {
    var v = vec4<u32>(vec4<i32>(vec4<f32>(c, layer, c.x + c.y)) + 4096) * 1664525u + 1013904223u;
    v += v.yzxy * v.wxyz;
    v ^= v >> vec4<u32>(16u);
    v += v.yzxy * v.wxyz;
    return vec4<f32>(v & vec4<u32>(0xffffu)) / 65535.0;
}

// Small crumbs, `count` to a turn, in cells that shrink toward the hole with
// everything in them. way: as `fall` gives it; step: a pixel, in turns.
// x: how bright its face, y: cover.
fn crumbs(way: vec2<f32>, count: f32, layer: f32, much: f32, step_: f32, t: f32) -> vec2<f32> {
    let turns = way.x * 0.5 + way.y * 0.25 + t * 0.16;
    let g = vec2<f32>(turns, way.y / 6.2832 + t * 0.085) * count;
    let c = floor(g);
    let r = rand4(vec2<f32>(c.x - count * floor(c.x / count), c.y % 911.0), layer);
    let size = mix(0.38, 0.95, r.x * r.x);
    let spin = r.y * 6.2832 + t * (r.z - 0.5) * 3.0;
    let p = (fract(g) - 0.5 - (r.zw - 0.5) * (1.0 - size) * 0.9) / size;
    let q = vec2<f32>(p.x * cos(spin) - p.y * sin(spin), p.x * sin(spin) + p.y * cos(spin)) * 1.15;
    if (max(abs(q.x), abs(q.y)) > 0.48 || r.w > much) { return vec2<f32>(0.0); }
    let which = floor(fract(r.x * 7.0 + r.w * 5.0) * 15.999);
    let at = (vec2<f32>(which % 4.0, floor(which * 0.25)) + q + 0.5) * 0.25;
    let wide = step_ * count * 0.29 / size;
    let chip = textureSampleGrad(art, art_sampler, at * vec2<f32>(0.5, 1.0), vec2<f32>(wide * 0.5, 0.0), vec2<f32>(0.0, wide));
    return vec2<f32>(chip.r, smoothstep(0.3, 0.6, chip.b));
}

const COLD: vec3<f32> = vec3<f32>(0.80, 0.86, 1.0);

// The infall's painting, which goes round both ways inside its margin.
fn smoke_at(at: vec2<f32>, wide: f32) -> vec4<f32> {
    let p = (fract(at) * 992.0 + 16.0) / 1024.0;
    return textureSampleGrad(art, art_sampler, vec2<f32>(p.x * 0.5 + 0.5, p.y), vec2<f32>(wide * 0.5, 0.0), vec2<f32>(0.0, wide));
}

fn infall(at: vec2<f32>, beside: vec2<f32>, fine: f32, hole: f32, seed: f32, lag: vec4<f32>) -> vec4<f32> {
    let k = lag.w;
    let p = at - lag.xy * min(dot(at, at), 1.4);
    let r = max(length(p), 1e-3);
    if (r > 1.0) { return vec4<f32>(0.0); }
    let t = globals.time + seed;
    let deep = log(r) / 6.2832;
    // The nearer the hole, the farther it has been carried round.
    let round = atan2(p.y, p.x) / 6.2832 + k * 0.37 - t * 0.035;
    let wide = fine / r / 6.2832;
    // Two depths of it, the far one slower: they tear and close over each other.
    let one = smoke_at(vec2<f32>(round, deep + t * 0.050 + k * 0.31), wide);
    let two = smoke_at(vec2<f32>(round * 2.0 - deep + 0.4, deep * 2.0 + t * 0.074 + k * 0.17), wide * 2.0);
    // Uneven arms, that the whole of it winds in.
    let arms = sin(6.2832 * (round + deep * 2.0) + 1.3 * k) + 0.5 * sin(6.2832 * (round * 2.0 + deep * 4.6) + 2.1);
    let thick = one.a * (0.62 + 0.62 * two.a) + 0.26 * arms + 0.12;
    let rim = smoothstep(0.30, 1.0, r);
    let eaten = mix(0.12, 0.98, rim * rim);
    var cover = smoothstep(eaten, eaten + 0.62, thick) * smoothstep(1.0, 0.86, r);
    // It is drawn thin just before it goes.
    cover *= smoothstep(hole * 0.5, hole * 1.6, r) * lag.z;
    let near = exp(-4.0 * max(r - hole, 0.0));
    let lit = one.r * (0.6 + 0.4 * two.r);
    let light = vec3<f32>(0.102, 0.104, 0.119) * (0.05 + one.b * one.b) * (0.3 + 1.0 * two.b * two.b)
        + COLD * air.look.x * (lit * lit * 0.5 * near + one.g * (1.0 - cover) * (0.05 + 0.30 * near));
    // What passes before the blade is thin: the blade is to be seen.
    let veils = smoothstep(1.4, 0.8, abs(beside.x)) * smoothstep(-0.2, 0.6, beside.y);
    let much = cover * (1.0 - 0.72 * veils) * vec3<f32>(0.93, 0.80, 0.68)[u32(k)];
    return vec4<f32>(light * much, much);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let pixel = length(fwidth(in.z)) + 1e-5;
    let ax = dpdx(in.at);
    let ay = dpdy(in.at);
    if (in.now.x > 1.5) { return infall(in.z, in.at, pixel * 0.7, in.now.z * air.extra.y, in.now.y, in.lag); }
    if (in.now.x > 0.5) {
        let chip = textureSampleGrad(art, art_sampler, in.at, ax, ay);
        let cover = smoothstep(0.35, 0.65, chip.b);
        let skin = mix(vec3<f32>(0.15, 0.16, 0.19), vec3<f32>(0.16, 0.145, 0.125), in.now.w);
        let light = skin * chip.r * 1.5 + COLD * smoothstep(0.62, 0.95, chip.r) * (0.10 + 1.2 * in.now.z) * air.look.x;
        return vec4<f32>(light * cover, cover);
    }
    let t = globals.time + in.now.y;
    let way = fall(in.z / REACH, 1.6);
    let du = vec2<f32>(pixel * way.z * 0.5 / REACH, 0.0);
    let dv = vec2<f32>(0.0, pixel * 0.4 / REACH);
    // Drawn out and quicker the nearer it comes: it falls down a logarithm.
    let dust = textureSampleGrad(art, art_sampler, fract(vec2<f32>(way.x + 0.3, way.y * 0.42 + t * 0.2)) * vec2<f32>(0.5, 1.0), du * 0.5, dv).g;
    let smoke = textureSampleGrad(art, art_sampler, fract(vec2<f32>(way.x * 0.5 + 0.4, way.y * 0.3 + t * 0.21)) * vec2<f32>(0.5, 1.0), du * 0.5, dv).a;
    let r = length(in.z);
    let ends = smoothstep(1.0, 0.45, abs(in.at.y)) * smoothstep(REACH, 1.8, abs(in.z.y));
    let close = exp(-0.22 * abs(in.z.x));
    let band = ends * smoothstep(3.6, 0.9, r);
    let soot = smoothstep(0.42, 0.78, smoke) * exp(-r * r * 0.30);
    // Dense near the hole, few farther out.
    let step_ = pixel * way.z * 0.25 / REACH;
    let near = smoothstep(3.0, 0.8, r) * ends;
    let one = crumbs(way.xy, 19.0, 1.0, 0.72 * near, step_, t);
    let two = crumbs(way.xy, 31.0, 2.0, 0.66 * near, step_, t * 1.25);
    let chip = select(two, one, one.y > two.y);
    let light = COLD * dust * (0.10 + 0.8 * close * close) * band * air.look.x;
    let dark = clamp(soot * 0.85 + dust * band * (0.3 + 0.7 * close), 0.0, 0.85);
    let face = vec3<f32>(0.045, 0.047, 0.055) * (0.4 + chip.x) + COLD * smoothstep(0.62, 0.95, chip.x) * 0.22 * exp(-0.5 * r) * air.look.x;
    return vec4<f32>(mix(light, face, chip.y), mix(dark, 1.0, chip.y));
}
