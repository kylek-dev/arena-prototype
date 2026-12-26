// Hollow Star: a nebula round the blade, and splinters of it that hang beside
// it and fall into its gap (ADR 0200, `air.rs`). The first cards are clouds of
// dust and thin gas at different depths, nearly all behind the blade, brighter
// toward the split, each slowly turning, with stars before and behind it; the
// rest a splinter each. Painting (scripts/vfx/hollow_star_nebula.py), four rows
// of four cells: the first cell holds eight splinters, two rows of four, with
// cover, the gold their side to the light; from the third on, twice seven views
// of a cloud, already dimmed by its cover. extra: y how large the clouds are, in
// lengths of the blade; z how bright; w how bright the stars.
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
    @location(0) at: vec2<f32>,
    // How much of it is there, how near the light it is.
    @location(1) @interpolate(flat) now: vec2<f32>,
    // A cloud: which of the two, which view, how much of it is there, its
    // seed (below 0: a splinter).
    @location(2) @interpolate(flat) cloud: vec4<f32>,
};

const CLOUDS: f32 = 8.0;

fn rand(a: f32, b: f32) -> f32 {
    var p = fract(vec3<f32>(a, b, a + 3.7) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let wide = length((model * vec4<f32>(v.across.xyz, 0.0)).xyz);
    let long = max(length(blade), 1e-4);
    let up = blade / long;
    let eye = normalize(view.world_position - (heel + blade * 0.5));
    let out_way = cross(up, eye);
    let side = out_way / max(length(out_way), 1e-4);
    let front = cross(side, up);

    var out: VertexOutput;
    let t = globals.time;
    if (v.card.x < CLOUDS) {
        let c = v.card.x;
        let own = f32(get_tag(v.instance) & 1023u) * 0.731;
        // Each comes up out of nothing, turns and thins away; another follows.
        let lasts = 8.0 + 3.0 * rand(c, 9.0);
        let turn_ = (t + own) / lasts + c * 0.382;
        let n = floor(turn_) % 997.0;
        let age = fract(turn_);
        let q = vec4<f32>(rand(n, c * 17.0 + 1.0), rand(n, c * 17.0 + 2.0), rand(n, c * 17.0 + 3.0), rand(n, c * 17.0 + 4.0));
        // The last one passes before the blade, thin; the others lie behind it.
        let before_it = c > CLOUDS - 1.5;
        let hand = select(-1.0, 1.0, c % 2.0 > 0.5);
        let place = select(0.10 + 0.133 * c + 0.10 * (q.x - 0.5), 0.2 + 0.6 * q.x, before_it);
        let off = hand * select(0.4 + 1.3 * q.y, 1.9 + q.y, before_it);
        let deep = select(-(0.8 + 0.65 * ((c * 3.0) % 7.0)), 1.1, before_it);
        let size = long * air.extra.y * mix(0.80, 1.22, q.z) * mix(0.86, 1.12, age) * select(1.0, 0.7, before_it);
        var middle = heel + blade * place + (side * off + front * deep) * wide;
        // Dust is slower than steel.
        let was = (get_previous_world_from_local(v.instance) * vec4<f32>(v.heel + v.blade * place, 1.0)).xyz;
        let moved = (heel + blade * place - was) / max(globals.delta_time, 0.004);
        let late = moved * (0.010 + 0.005 * c);
        middle -= late * min(1.0, 0.20 * long / max(length(late), 1e-4));
        let shows = smoothstep(0.0, 0.14, age) * smoothstep(1.0, 0.86, age) * (1.0 - 0.25 * smoothstep(14.0, 32.0, length(moved)));
        // Its bright side to the split.
        let which = select(0.0, 1.0, q.w > 0.45);
        let roll = (q.w - 0.5) * 1.3 + (age - 0.5) * 0.16;
        let x = side * cos(roll) + up * sin(roll);
        let y = up * cos(roll) - side * sin(roll);
        let flat_ = (x * v.corner.x + y * v.corner.y) * size * 1.15;
        // And drawn out along the way it is carried.
        let speed = length(moved);
        let carried = moved / max(speed, 1e-4);
        let world = middle + flat_ + carried * dot(flat_, carried) * min(speed * 0.07, 0.55);
        out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
        out.at = v.corner * vec2<f32>(-hand, select(1.0, -1.0, q.x > 0.5));
        out.now = vec2<f32>(shows * select(1.0, 0.36, before_it), size / wide);
        out.cloud = vec4<f32>(which, age * 5.99, shows, c * 13.0 + n);
        return out;
    }
    let k = v.card.x - CLOUDS;
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    let lives = 2.6 + 1.7 * rand(k, 3.0);
    let clock = (globals.time + seed) / lives + rand(k, 5.0);
    let n = floor(clock) % 997.0;
    let age = fract(clock);
    let key = k * 31.0 + seed;
    let r = vec4<f32>(rand(n, key + 1.0), rand(n, key + 2.0), rand(n, key + 3.0), rand(n, key + 4.0));
    let way = select(-1.0, 1.0, k % 2.0 > 0.5);
    // It hangs, leans in, and is gone at a stroke.
    let falls = age * 0.22 + 0.78 * pow(age, 5.0);
    let off = mix(1.15 + 1.5 * r.x * r.x, 0.0, falls);
    let place = 0.12 + 0.74 * rand(n, key + 6.0);
    let sway = sin(globals.time * 0.7 + r.z * 6.3) * 0.12;
    let middle = heel + blade * place + side * way * off * wide + up * (sway + (r.w - 0.5) * age) * wide
        + front * (v.across.w + 0.004);
    let shows = smoothstep(0.0, 0.12, age) * smoothstep(1.0, 0.9, age);
    // A little larger from afar, or they are lost.
    let far = 1.0 + 0.7 * smoothstep(2.0, 8.0, distance(view.world_position, middle));
    let size = far * wide * mix(0.05, 0.17, r.z * r.z) * shows;
    // The lit side to the blade, turning a little.
    let turn = (r.w - 0.5) * 0.7 + (age * 1.4 - 0.5) * (r.y - 0.5) * 2.0;
    let x = side * way * cos(turn) + up * sin(turn);
    let y = up * cos(turn) - side * way * sin(turn);
    let flip = select(-1.0, 1.0, r.x > 0.5);
    let world = middle + (x * v.corner.x * 0.62 + y * v.corner.y * flip * 1.25) * size;

    let which = floor(r.y * 7.999);
    out.cloud = vec4<f32>(-1.0);
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = 0.25 * (vec2<f32>(which % 4.0, floor(which * 0.25)) + (v.corner * vec2<f32>(0.5, -0.5) + 0.5) * 0.98 + 0.01) * vec2<f32>(0.25, 0.5);
    out.now = vec2<f32>(shows, exp(-off * 0.9));
    return out;
}

fn hash(c: vec2<f32>, layer: f32) -> vec4<f32> {
    var v = vec4<u32>(vec4<i32>(vec4<f32>(c, layer, c.x + c.y)) + 4096) * 1664525u + 1013904223u;
    v += v.yzxy * v.wxyz;
    v ^= v >> vec4<u32>(16u);
    v += v.yzxy * v.wxyz;
    return vec4<f32>(v & vec4<u32>(0xffffu)) / 65535.0;
}

// Single stars, `count` places across a card; one is never smaller than a
// pixel, only fainter. x: how bright, y: how warm.
fn stars(p: vec2<f32>, count: f32, layer: f32, much: f32, fine: f32) -> vec2<f32> {
    let g = p * count;
    let r = hash(floor(g), layer);
    if (r.w > much) { return vec2<f32>(0.0); }
    let own = 0.022 + 0.075 * pow(fract(r.w * 41.0), 5.0);
    let wide = clamp(max(own, fine * count * 0.75), own, 0.3);
    let d = length(fract(g) - 0.5 - (r.xy - 0.5) * (1.0 - 3.0 * wide)) / wide;
    let slow = 0.55 + 0.45 * sin(globals.time * (0.25 + 0.5 * r.z) + r.x * 40.0);
    return vec2<f32>((exp(-d * d * 1.6) + 0.10 * exp(-d * 1.1)) * own / wide * slow * (0.35 + 5.0 * own), r.z);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let ax = dpdx(in.at);
    let ay = dpdy(in.at);
    if (in.cloud.x > -0.5) {
        let p = clamp(in.at * vec2<f32>(0.5, -0.5) + 0.5, vec2<f32>(0.004), vec2<f32>(0.996));
        let first = 2.0 + in.cloud.x * 7.0 + floor(in.cloud.y);
        let gx = ax * vec2<f32>(0.125, -0.125);
        let gy = ay * vec2<f32>(0.125, -0.125);
        let one = textureSampleGrad(art, art_sampler, (vec2<f32>(first % 4.0, floor(first * 0.25)) + p) * 0.25, gx, gy);
        let next = first + 1.0;
        let two = textureSampleGrad(art, art_sampler, (vec2<f32>(next % 4.0, floor(next * 0.25)) + p) * 0.25, gx, gy);
        var dust = mix(one, two, fract(in.cloud.y));
        // It comes and goes from its thin parts inward, never as a gray film.
        let there = smoothstep(0.95, 0.55, in.cloud.z) * 0.85;
        dust *= smoothstep(there, there + 0.3, dust.a + 0.15);
        let edge = 1.0 - length(in.at);
        let fine = length(vec2<f32>(length(ax), length(ay))) * 0.7;
        let far = stars(in.at + 3.0, 6.0, in.cloud.w, 0.55, fine);
        let near = stars(in.at + 5.0, 3.4, in.cloud.w + 7.0, 0.42, fine);
        let in_cloud = smoothstep(0.02, 0.4, edge);
        let light = (far.x * (1.0 - 0.85 * dust.a) + near.x) * in_cloud * in.cloud.z * air.extra.w * 7.0;
        let hue = mix(vec3<f32>(1.0, 0.60, 0.22), vec3<f32>(1.0, 0.93, 0.80), smoothstep(0.1, 0.6, mix(far.y, near.y, step(far.x, near.x))));
        // Old gold and brown, never the orange of a fire: bright at its heart and
        // near black at its rim, or it is lost before warm stone.
        let gray = dot(dust.rgb, vec3<f32>(0.35, 0.5, 0.15));
        let gold = mix(vec3<f32>(gray), dust.rgb, 0.92) * vec3<f32>(0.82, 0.83, 0.92) * (0.28 + 1.75 * smoothstep(0.06, 0.5, gray))
            + vec3<f32>(0.040, 0.024, 0.012) * dust.a;
        return vec4<f32>(gold * in.now.x * air.extra.z + hue * light, dust.a * in.now.x);
    }
    let chip = textureSampleGrad(art, art_sampler, in.at, ax, ay);
    // Gold is what the light in the gap lights.
    let lit = max(chip.r - chip.b * 1.3, 0.0);
    let warm = vec3<f32>(1.0, 0.56, 0.13);
    let light = chip.rgb * 0.6 + warm * lit * (0.10 + 1.6 * in.now.y * in.now.y) * air.look.x + chip.rgb * warm * in.now.y * 1.2;
    let cover = smoothstep(0.35, 0.65, chip.a) * smoothstep(0.0, 0.3, in.now.x);
    return vec4<f32>(light * cover, cover);
}
