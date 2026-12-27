// Geodeheart: ground crystal. Thousands of grains go round the blade on rings
// of many breadths, in lanes with gaps between, and flash as their faces catch
// the light; dark violet dust hangs among them, lit only near the hollow;
// crumbs of the broken geode ride in it (ADR 0200, `air.rs`). A runner's
// streams back; a swing leaves it.
// Its painting (scripts/vfx/geodeheart_dust.py): eight pictures that go round,
// on top the half behind the blade, under it the half before: R how thick, G
// the light on it, B and alpha how far it goes until the next; last, eight
// crumbs: R and G which way the stone looks, B rock or crystal, alpha its shape.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    // The fringe's own.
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
    // A sheet: metres to the right of the blade, and shares of it along it.
    // A crumb: its corner, -1 to 1, turned.
    @location(0) at: vec2<f32>,
    // Which card; how thick a sheet is, or which crumb.
    @location(1) @interpolate(flat) card: f32,
    @location(2) @interpolate(flat) much: f32,
    // A sheet: half its breadth to the left and to the right (m), how far it
    // is drawn along the blade by a run, the blade's length (m).
    @location(3) @interpolate(flat) reach: vec4<f32>,
    @location(4) @interpolate(flat) seed: f32,
};

const SHEETS: i32 = 3;

fn chance(x: f32) -> f32 {
    return fract(sin(x * 12.9898 + 4.1) * 43758.547);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let wide = length((model * vec4<f32>(v.across.xyz, 0.0)).xyz);
    let long = max(length(blade), 1e-3);
    let along = blade / long;
    let middle = heel + blade * 0.5;
    let eye = normalize(view.world_position - middle);
    let out_way = cross(along, eye);
    let right = out_way / max(length(out_way), 1e-3);
    let toward = cross(right, along);
    // How its bearer carries it, and how fast it turns in the hand.
    let before = get_previous_world_from_local(v.instance);
    let pace = 1.0 / max(globals.delta_time, 0.004);
    let heel_goes = (heel - (before * vec4<f32>(v.heel, 1.0)).xyz) * pace;
    let tip_goes = (heel + blade - (before * vec4<f32>(v.heel + v.blade, 1.0)).xyz) * pace;
    // A swing leaves the air behind: it comes again when the blade rests.
    // A runner's arm swings the blade too: only a real blow is as fast as this.
    let calm = 1.0 - smoothstep(9.0, 18.0, distance(heel_goes, tip_goes));
    let run = (heel_goes + tip_goes) * 0.5;
    let fast = length(run);
    let back = -run / max(fast, 1e-3) * smoothstep(0.3, 5.0, fast);
    let t = globals.time;
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    // A little fuller on a short blade.
    let size = 0.05 + 0.95 * long;

    var out: VertexOutput;
    out.card = v.card.x;
    out.seed = seed;
    let k = i32(v.card.x);
    if k < SHEETS {
        // Three long sheets turned to the eye: far, near behind, before.
        let half = size * mix(0.33, 0.29, step(0.5, v.card.x));
        let drawn = dot(back, right);
        let left_reach = half * (1.0 + select(-0.35, 1.3, drawn < 0.0) * abs(drawn));
        let right_reach = half * (1.0 + select(-0.35, 1.3, drawn > 0.0) * abs(drawn));
        let x = select(right_reach, -left_reach, v.corner.x < 0.0);
        let u = mix(-0.27, 1.14, v.corner.y * 0.5 + 0.5);
        let lag = dot(back, along) * 0.9;
        let away = select(select(0.035, -0.012, k == 1), -0.045, k == 0);
        let world = heel + blade * u + right * x + along * lag * abs(x) + toward * away;
        out.at = vec2<f32>(x, u);
        out.reach = vec4<f32>(left_reach, right_reach, lag, long);
        out.much = calm;
        out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
        return out;
    }
    // A crumb goes round with the dust, and slowly up.
    let own = v.card.x * 7.31 + seed;
    let up_ = t / (13.0 + 9.0 * chance(own)) + chance(own + 1.0);
    let way = fract(up_);
    let c = own + floor(up_) * 3.17;
    let far = size * (0.075 + 0.13 * chance(c + 2.0));
    let round = t * 0.075 / far * 0.9 + chance(c + 3.0) * 6.283;
    // Not so deep as broad: a bearer's back may be close behind.
    let from_ = heel + blade * (way * 1.05 - 0.05 + 0.02 * sin(t + c))
        + right * far * cos(round) - toward * min(far, 0.065) * sin(round)
        + back * size * 0.16 * (0.5 + chance(c + 4.0));
    let roll = chance(c + 5.0) * 6.283 + t * (chance(c + 6.0) - 0.5) * 1.6;
    let tilt = 0.72 + 0.28 * cos(t * (0.5 + chance(c + 7.0)) + c);
    let q = vec2<f32>(v.corner.x * tilt, v.corner.y);
    let spun = vec2<f32>(q.x * cos(roll) - q.y * sin(roll), q.x * sin(roll) + q.y * cos(roll));
    let big = chance(c + 8.0);
    let small = min(size, 0.9) * (0.003 + 0.0025 * big);
    let there = smoothstep(0.0, 0.08, way) * smoothstep(1.0, 0.92, way) * calm;
    out.clip = view.clip_from_world * vec4<f32>(from_ + (right * spun.x + along * spun.y) * small * there, 1.0);
    out.at = v.corner;
    out.much = floor(chance(c + 9.0) * 7.99);
    // The sun, as the turned crumb has it: up and to the left, toward the eye.
    let sun = normalize(vec3<f32>(-0.45, 0.75, 0.3));
    let sx = dot(sun, right);
    let sy = dot(sun, along);
    out.reach = vec4<f32>(sx * cos(roll) + sy * sin(roll), -sx * sin(roll) + sy * cos(roll), abs(dot(sun, toward)) * 0.6 + 0.35, 1.0);
    return out;
}

// One place of the sheet in one of its eight pictures.
fn place(at: vec2<f32>, picture: f32, first: f32, rows: f32) -> vec2<f32> {
    let x = clamp(at.x, 0.01, 0.99);
    return vec2<f32>((picture + x) / 8.0, (first + 16.0 + (1.0 - fract(at.y)) * (rows - 32.0)) / 2048.0);
}

// How thick and how lit the air is there, each picture carried on into the
// next along its own flow.
fn seen(at: vec2<f32>, when: f32, first: f32, rows: f32, tile: f32, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let one = floor(when);
    let two = (one + 1.0) % 8.0;
    let part = when - one;
    let by = vec2<f32>(0.25, 0.25 / tile);
    let a = (textureSampleGrad(art, art_sampler, place(at, one, first, rows), dx, dy).ba - 0.502) * by;
    let b = (textureSampleGrad(art, art_sampler, place(at, two, first, rows), dx, dy).ba - 0.502) * by;
    let now = textureSampleGrad(art, art_sampler, place(at - a * part, one, first, rows), dx, dy).rg;
    let next = textureSampleGrad(art, art_sampler, place(at + b * (1.0 - part), two, first, rows), dx, dy).rg;
    return mix(now, next, part);
}

fn mixed(p: vec3<f32>) -> vec4<f32> {
    var q = fract(p.xyzx * vec4<f32>(0.1031, 0.1030, 0.0973, 0.1099));
    q += dot(q, q.wzxy + 33.33);
    return fract((q.xxyz + q.yzzw) * q.zywx);
}

// The grains of one ring round the blade, seen from outside: rgb their light,
// a what they hide. at: metres across, and along; by: the ring's radius;
// cell: how far apart they are (m); wet: metres a pixel spans.
fn grains(at: vec2<f32>, by: f32, cell: f32, side: f32, t: f32, own: f32, wet: f32, crowd: f32) -> vec4<f32> {
    let c = at.x / by;
    let s = sqrt(max(1.0 - c * c, 0.0));
    if s < 0.12 {
        return vec4<f32>(0.0);
    }
    // Where on the ring: it turns, the inner ones faster, and climbs.
    let speed = 0.05 / by;
    let angle = side * acos(c);
    let many = max(round(6.28318 * by / cell), 6.0);
    let round_ = (angle + t * speed) / 6.28318 * many;
    let up = at.y / cell - t * 0.012 / cell + own * 17.0;
    let id = vec2<f32>(floor(round_), floor(up));
    let luck = mixed(vec3<f32>(id.x - floor(id.x / many) * many, id.y, own * 91.0 + by * 700.0));
    let more = fract(luck * 57.31);
    // Lanes: two arms of a wide screw, the dust between them thin.
    let arm = 0.5 + 0.5 * cos(2.0 * (angle + t * 0.16) - at.y * 13.0 + sin(at.y * 7.0 + own * 5.0) * 0.9 + by * 9.0);
    let there = crowd * (0.05 + 0.95 * smoothstep(0.25, 0.7, arm));
    let place_ = vec2<f32>((id.x + 0.2 + 0.6 * luck.x) / many * 6.28318 - t * speed, (id.y + 0.2 + 0.6 * luck.y) * cell + t * 0.012 - own * 17.0 * cell);
    let off = at - vec2<f32>(by * cos(place_.x), place_.y);
    let size = cell * (0.07 + 0.17 * pow(luck.z, 5.0));
    // Never finer than the screen: a smaller one is dimmer instead.
    let wide = max(size, wet * 0.6);
    let kept = min(size * size / (wide * wide) * 1.6, 1.0);
    let spot = 1.0 - smoothstep(0.55, 1.25, length(off) / wide);
    // Its faces turn: dark, then for an instant all light.
    let face = abs(cos(t * (0.4 + 1.5 * more.x) + more.y * 6.283));
    let flash = pow(face, 90.0) * (0.3 + 0.7 * luck.z) + pow(face, 8.0) * 0.07 + 0.035;
    let hue = mix(mix(vec3<f32>(0.46, 0.2, 1.0), vec3<f32>(1.0, 0.92, 1.1), smoothstep(0.5, 0.75, more.z)), vec3<f32>(1.1, 0.42, 0.85), smoothstep(0.86, 0.9, more.z));
    let lit = 0.35 + 0.65 * exp(-by / 0.12);
    let is_ = step(luck.w, there) * spot * kept * smoothstep(0.12, 0.3, s);
    let one = vec4<f32>(hue * flash * 16.0 * lit, 0.8) * is_;
    // From afar they run together.
    let afar = smoothstep(0.35, 0.8, wet / cell);
    let mean = vec4<f32>(vec3<f32>(0.42, 0.26, 0.72) * lit * 0.55, 0.3) * there * 0.3;
    return mix(one, mean, afar);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dx = dpdx(in.at);
    let dy = dpdy(in.at);
    let k = i32(in.card + 0.5);
    if k >= SHEETS {
        let grad = vec2<f32>(0.0613, 0.0613);
        let on = vec2<f32>((in.much + in.at.x * 0.49 + 0.5) / 8.0, (7.0 + in.at.y * -0.49 + 0.5) / 8.0);
        let stone = textureSampleGrad(art, art_sampler, on, dx * grad, dy * grad);
        let flat_ = stone.rg * 2.0 - 1.0;
        let looks = normalize(vec3<f32>(flat_, sqrt(max(1.0 - dot(flat_, flat_), 0.04))));
        let sun = normalize(in.reach.xyz);
        let light = max(dot(looks, sun), 0.0);
        let shine = pow(max(dot(looks, normalize(sun + vec3<f32>(0.0, 0.0, 1.0))), 0.0), 40.0);
        let crystal = smoothstep(0.4, 0.8, stone.b);
        let rock = vec3<f32>(0.32, 0.3, 0.29) * (0.15 + 1.5 * light);
        let glass = vec3<f32>(0.36, 0.16, 0.66) * (0.3 + 1.8 * light) + vec3<f32>(1.3, 1.1, 1.5) * shine;
        return vec4<f32>(mix(rock, glass, crystal), 1.0) * smoothstep(0.35, 0.65, stone.a);
    }
    let t = globals.time;
    let own = in.seed + f32(k) * 0.41;
    let half = select(in.reach.y, in.reach.x, in.at.x < 0.0);
    // The swirl swells and draws in along the blade, on each side its own way.
    let part = select(0.0, 2.1, in.at.x < 0.0) + own * 7.0;
    let swells = 0.80 + 0.13 * sin(in.at.y * 7.3 + part + t * 0.31) + 0.10 * sin(in.at.y * 13.1 - part * 1.7 - t * 0.23);
    let x = in.at.x / half / swells;
    let u = in.at.y - in.reach.z * abs(in.at.x) / in.reach.w * 0.4;
    // The painting is 2.67 times as long as it is broad.
    let tile = 2.667;
    let breadth = in.reach.x + in.reach.y;
    let before = k == 2;
    let first = select(0.0, 1024.0, before);
    let rows = select(1024.0, 768.0, before);
    let at = vec2<f32>(x * 0.5 + 0.5, u * in.reach.w / (breadth * tile) + own);
    let grad = vec2<f32>(0.0625 / half, rows / 2048.0 / (breadth * tile) * in.reach.w);
    let s = seen(at, fract(t * select(0.4, 0.3, k == 0) + f32(k) * 0.33) * 8.0, first, rows, tile, dx * grad, dy * grad);
    let ends = 1.0 - smoothstep(-0.26, 0.02, u) * smoothstep(1.13, 0.88, u);
    let torn = ends * 0.85 + 0.15;
    let thick = clamp((s.x - torn) / (1.0 - torn * 0.7), 0.0, 1.0);
    let side = smoothstep(1.0, 0.8, abs(x));
    let cover = (1.0 - exp(-thick * 3.4)) * side;
    // Dark, near black; violet only where it faces the hollow.
    let near = exp(-abs(in.at.x) / (0.1 * in.reach.w + 0.01));
    let color = vec3<f32>(0.03, 0.017, 0.055) + vec3<f32>(0.3, 0.1, 0.72) * s.y * s.y * (0.1 + 1.1 * near);
    let most = select(select(0.55, 0.26 * smoothstep(0.035, 0.09, abs(in.at.x)), before), 0.38, k == 0);
    let a = cover * in.much * most;
    var all_ = vec4<f32>(color * a, a);
    // The grains: the wide rings' far side on the far sheet, the narrow ones'
    // on the one behind the blade, and before it only a few.
    let wet = max(length(vec2<f32>(dx.x, dx.y * in.reach.w)), length(vec2<f32>(dy.x, dy.y * in.reach.w)));
    let spot = vec2<f32>(in.at.x, u * in.reach.w);
    let body = in.reach.w * 0.95 + 0.05;
    let stretch = half / (body * 0.29);
    let crowd = (0.45 + 1.1 * smoothstep(0.05, 0.5, s.x)) * smoothstep(-0.2, 0.06, u) * smoothstep(1.12, 0.9, u);
    // What goes before the blade leaves the blade itself nearly clear.
    let clear = select(1.0, mix(0.12, 1.0, smoothstep(0.03, 0.07, abs(in.at.x))), before);
    for (var i = 0; i < select(5, 3, before); i++) {
        let n = f32(i) + select(0.0, 0.5, before);
        let by = body * stretch * mix(select(0.055, 0.15, k == 0), select(0.15, 0.24, k == 0), n / select(4.5, 2.5, before));
        let cell = mix(0.005, 0.0098, fract(n * 0.618 + f32(k) * 0.37));
        let g = grains(spot, by, cell, select(1.0, -1.0, before), t, own + n * 0.13, wet, crowd * clear);
        all_ = vec4<f32>(all_.rgb * (1.0 - g.a) + g.rgb * in.much, all_.a * (1.0 - g.a) + g.a * in.much);
    }
    return vec4<f32>(all_.rgb * air.look.x, all_.a);
}
