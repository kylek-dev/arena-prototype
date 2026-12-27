// Vigil Dawn: morning light in dusty air. Broad soft shafts come out of the
// split blade and turn slowly round it; they are seen only by the thin dust
// they cross, and its clouds break them; gold specks at many depths light up
// inside a shaft and are nearly dark outside; scraps of leaf burn away (ADR
// 0200, `air.rs`). A runner's streams back; a swing leaves it behind.
// Its painting (scripts/vfx/vigil_dawn_haze.py): on top eight scraps on black;
// under them eight pictures of the dust that go round: R how thick, G the light
// in it, B and alpha how far it goes until the next.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    // x: seconds a swell of the light takes along the blade (as in
    // blade.wesl); w: how bright the shafts are.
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
    // A scrap: its corner, -1 to 1.
    @location(0) at: vec2<f32>,
    // Which card; how thick a sheet is, or how far
    // through its life a scrap is.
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
        let half = size * mix(0.33, 0.29, v.card.x * 0.5);
        let drawn = dot(back, right);
        let left_reach = half * (1.0 + select(-0.35, 1.3, drawn < 0.0) * abs(drawn));
        let right_reach = half * (1.0 + select(-0.35, 1.3, drawn > 0.0) * abs(drawn));
        let x = select(right_reach, -left_reach, v.corner.x < 0.0);
        let u = mix(-0.24, 1.17, v.corner.y * 0.5 + 0.5);
        let lag = dot(back, along) * 0.9;
        let away = select(select(0.035, -0.012, k == 1), -0.045, k == 0);
        let world = heel + blade * u + right * x + along * lag * abs(x) + toward * away;
        out.at = vec2<f32>(x, u);
        out.reach = vec4<f32>(left_reach, right_reach, lag, long);
        out.much = calm;
        out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
        return out;
    }
    let own = v.card.x * 7.31 + seed;
    let turn = t / (3.6 + 2.8 * chance(own)) + chance(own + 1.0);
    let life = fract(turn) / 0.7;
    let c = own + floor(turn) * 3.17;
    let from_ = heel + blade * (0.08 + 0.85 * chance(c + 2.0));
    let away = right * select(-1.0, 1.0, chance(c + 3.0) > 0.5);
    let go = 1.0 - pow(1.0 - clamp(life, 0.0, 1.0), 2.0);
    let sway = sin(life * 5.0 + chance(c + 9.0) * 6.0) * wide * 0.25;
    let place_ = from_ + away * (wide * (0.7 + go * (1.0 + 2.2 * chance(c + 4.0))) + sway)
        + eye * wide * (chance(c + 5.0) - 0.4) * 2.0
        + vec3<f32>(0.0, 1.0, 0.0) * wide * go * (0.2 + 1.8 * chance(c + 6.0));
    let flat_ = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), eye));
    let up = cross(eye, flat_);
    let roll = chance(c + 7.0) * 6.28 + life * (chance(c + 8.0) - 0.5) * 3.0;
    // It tumbles: seen from its edge now and then.
    let tilt = cos(life * (3.0 + 4.0 * chance(c + 10.0)) + chance(c + 11.0) * 3.0);
    let q = vec2<f32>(v.corner.x * (0.22 + 0.78 * abs(tilt)), v.corner.y);
    let spun = vec2<f32>(q.x * cos(roll) - q.y * sin(roll), q.x * sin(roll) + q.y * cos(roll));
    let small = min(wide, 0.05) * (0.24 + 0.8 * pow(chance(c + 12.0), 2.0)) * select(0.0, 1.0, life < 1.0);
    out.clip = view.clip_from_world * vec4<f32>(place_ + (flat_ * spun.x + up * spun.y) * small, 1.0);
    out.at = v.corner;
    out.card = f32(SHEETS) + floor(chance(c + 13.0) * 7.99);
    out.much = life;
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

// The gold specks of one ring round the blade, seen from outside: rgb their light,
// a what they hide. at: metres across, and along; by: the ring's radius;
// cell: how far apart they are (m); wet: metres a pixel spans.
fn grains(at: vec2<f32>, by: f32, cell: f32, side: f32, t: f32, own: f32, wet: f32, crowd: f32) -> vec4<f32> {
    let c = at.x / by;
    let s = sqrt(max(1.0 - c * c, 0.0));
    if s < 0.12 {
        return vec4<f32>(0.0);
    }
    // Where on the ring: it turns, the inner ones faster, and climbs.
    let speed = 0.022 / by;
    let angle = side * acos(c);
    let many = max(round(6.28318 * by / cell), 6.0);
    let round_ = (angle + t * speed) / 6.28318 * many;
    let up = at.y / cell - t * 0.008 / cell + own * 17.0;
    let id = vec2<f32>(floor(round_), floor(up));
    let luck = mixed(vec3<f32>(id.x - floor(id.x / many) * many, id.y, own * 91.0 + by * 700.0));
    let more = fract(luck * 57.31);
    let there = crowd * 0.5;
    let place_ = vec2<f32>((id.x + 0.2 + 0.6 * luck.x) / many * 6.28318 - t * speed, (id.y + 0.2 + 0.6 * luck.y) * cell + t * 0.008 - own * 17.0 * cell);
    let off = at - vec2<f32>(by * cos(place_.x), place_.y);
    let size = cell * (0.07 + 0.17 * pow(luck.z, 5.0));
    // Never finer than the screen: a smaller one is dimmer instead.
    let wide = max(size, wet * 0.6);
    let kept = min(size * size / (wide * wide) * 1.6, 1.0);
    let spot = 1.0 - smoothstep(0.55, 1.25, length(off) / wide);
    // Its faces turn: dark, then for an instant all light.
    let face = abs(cos(t * (0.4 + 1.5 * more.x) + more.y * 6.283));
    let flash = pow(face, 90.0) * (0.3 + 0.7 * luck.z) + pow(face, 8.0) * 0.07 + 0.035;
    let hue = mix(vec3<f32>(1.2, 0.62, 0.14), vec3<f32>(1.3, 1.05, 0.62), luck.z * luck.z);
    let is_ = step(luck.w, there) * spot * kept * smoothstep(0.12, 0.3, s);
    let one = vec4<f32>(hue * (0.12 + flash), 0.12) * is_;
    // From afar they run together.
    let afar = smoothstep(0.35, 0.8, wet / cell);
    let mean = vec4<f32>(vec3<f32>(0.9, 0.55, 0.18) * 0.12, 0.02) * there;
    return mix(one, mean, afar);
}

// How much light the shafts bring there. at: metres across, and along from the
// guard. Each leaves the split at its own height and goes its own way round;
// one that comes toward the eye or goes from it is short.
fn shafts(at: vec2<f32>, long: f32, t: f32, own: f32) -> f32 {
    var sum = 0.0;
    for (var i = 0; i < 6; i++) {
        let n = f32(i);
        let a = chance(n * 3.7 + 1.3);
        let b = chance(n * 5.1 + 2.9);
        let round_ = n * 2.4 + own * 3.0 + t * (0.1 + 0.06 * a);
        let root = vec2<f32>(0.0, long * (0.08 + 0.16 * n + 0.05 * sin(t * 0.13 + n)));
        // Up more than down, as morning light through a window's bars.
        let rise = mix(-0.3, 1.1, b) + 0.12 * sin(t * 0.17 + n * 2.0);
        let way = vec2<f32>(cos(round_), rise);
        let show = length(way);
        let to = way / max(show, 0.05);
        let d = at - root;
        let on = dot(d, to);
        let off = abs(d.x * to.y - d.y * to.x);
        let reach = (0.05 + 0.95 * long) * mix(0.33, 0.52, a) * (0.25 + 0.75 * show);
        let broad = 0.012 + 0.012 * b + max(on, 0.0) * mix(0.15, 0.32, chance(n * 7.7));
        let across = exp(-off * off / (broad * broad));
        let on_ = max(on, 0.0) / reach;
        let along = exp(-on_ * on_ * 1.3) * smoothstep(-0.02, 0.06, on);
        sum += across * along * mix(0.6, 1.0, b) * (0.8 + 0.2 * sin(t * 0.4 + n * 1.9));
    }
    return sum;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dx = dpdx(in.at);
    let dy = dpdy(in.at);
    let k = i32(in.card + 0.5);
    if k >= SHEETS {
        let scrap = vec2<f32>((f32(k - SHEETS) + in.at.x * 0.49 + 0.5) / 8.0, (in.at.y * -0.49 + 0.5) / 8.0);
        let grad = vec2<f32>(0.0613, 0.0613);
        let painted = textureSampleGrad(art, art_sampler, scrap, dx * grad, dy * grad).rgb;
        let thick = max(painted.r, max(painted.g, painted.b));
        let dull = dot(painted, vec3<f32>(0.4, 0.4, 0.2));
        // It burns away, its thin and dark parts first.
        let left = 0.75 + 0.6 * dull - smoothstep(0.5, 1.0, in.much) * 1.35;
        let body = smoothstep(0.012, 0.04, thick) * smoothstep(0.0, 0.05, left) * smoothstep(0.0, 0.1, in.much);
        let burning = smoothstep(0.5, 0.95, painted.r - painted.b * 0.6) + smoothstep(0.2, 0.03, left) * 0.8;
        let light = painted * vec3<f32>(2.2, 1.8, 1.15) + vec3<f32>(3.6, 1.4, 0.25) * burning;
        return vec4<f32>(light * air.look.x, 1.0) * body;
    }
    let t = globals.time;
    let own = in.seed + f32(k) * 0.37;
    let half = select(in.reach.y, in.reach.x, in.at.x < 0.0);
    // It swells and draws in along the blade, on each side its own way.
    let part = select(0.0, 2.4, in.at.x < 0.0) + own * 7.0;
    let swells = 0.84 + 0.14 * sin(in.at.y * 6.1 + part - t * 0.27) + 0.1 * sin(in.at.y * 12.3 - part * 1.6 + t * 0.21);
    let x = in.at.x / half / swells;
    let u = in.at.y - in.reach.z * abs(in.at.x) / in.reach.w * 0.4;
    // The painting is three times as long as it is broad.
    let tile = 3.0;
    let breadth = (in.reach.x + in.reach.y) * 0.5 * 2.0;
    let turned = select(1.0, -1.0, k == 0);
    let at = vec2<f32>(x * turned * 0.5 + 0.5, u * in.reach.w / (breadth * tile) + own);
    let grad = vec2<f32>(0.0625 / half, 0.72 / (breadth * tile) * in.reach.w);
    let s = seen(at, fract(t * 0.2 + f32(k) * 0.33) * 8.0, 512.0, 1536.0, tile, dx * grad, dy * grad);
    // It frays out over the guard and past the point.
    let ends = smoothstep(-0.21, 0.08, u) * smoothstep(1.14, 0.84, u) * smoothstep(1.0, 0.6, abs(x));
    let dust = smoothstep(0.1, 0.85, s.x);
    let near = f32(k == 2);
    // The light swells from guard to point, as the blade's does.
    let swell = 0.8 + 0.35 * cos(6.2832 * (u * 0.6 - t / max(air.extra.x, 0.5)));
    let spot = vec2<f32>(in.at.x, u * in.reach.w);
    let ray = shafts(spot, in.reach.w, t, in.seed) * swell * air.extra.w;
    let close = exp(-abs(in.at.x) / (0.045 + 0.07 * in.reach.w));
    // Deep amber where no shaft goes, and little of it; pale gold in one.
    let lit = ray * (0.14 + 1.35 * dust * dust) * (0.35 + 0.9 * s.y);
    let gold = mix(vec3<f32>(1.15, 0.5, 0.09), vec3<f32>(1.6, 1.12, 0.52), clamp(lit * 1.1, 0.0, 1.0));
    let thin = dust * (0.3 + 0.12 * close);
    let share = select(select(0.75, mix(0.08, 0.42, smoothstep(0.035, 0.09, abs(in.at.x))), k == 2), 0.45, k == 0);
    var all_ = vec4<f32>(vec3<f32>(0.2, 0.085, 0.015) * thin + gold * lit * 1.42, thin * 0.8 + min(lit, 1.0) * 0.32) * ends * share;
    // The specks: far on the far sheet, near behind it, and a few before.
    let wet = max(length(vec2<f32>(dx.x, dx.y * in.reach.w)), length(vec2<f32>(dy.x, dy.y * in.reach.w)));
    let body = in.reach.w * 0.95 + 0.05;
    let stretch = half / (body * 0.29);
    let clear = mix(1.0, mix(0.1, 0.8, smoothstep(0.03, 0.07, abs(in.at.x))), near);
    for (var i = 0; i < 5; i++) {
        let n = f32(i) + near * 0.5;
        let by = body * stretch * mix(select(0.055, 0.14, k == 0), select(0.15, 0.24, k == 0), n / 4.5);
        let cell = mix(0.0065, 0.014, fract(n * 0.618 + f32(k) * 0.37));
        let g = grains(spot, by, cell, select(-1.0, 1.0, k == 2), t, own + n * 0.13, wet, (0.4 + dust) * ends * clear);
        all_ += vec4<f32>(g.rgb * (0.25 + 7.0 * ray), g.a * 0.5);
    }
    return vec4<f32>(all_.rgb * air.look.x, min(all_.a, 1.0)) * in.much;
}
