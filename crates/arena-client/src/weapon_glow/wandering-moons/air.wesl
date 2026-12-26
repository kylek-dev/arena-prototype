// Wandering Moons: three broken moons on wide, tilted roads round the blade,
// each with a trail of dust (ADR 0200, `air.rs`), on cards. The picture
// (scripts/vfx/wandering-moons_moons.py): four moons in a row, R, G which way
// the surface looks, B how light it is, alpha what is there; under them dust.
// Cards 0 to 2 are the moons; the next three lie in the planes of their roads
// and carry the dust, so that it runs as smoothly as the road does.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    // z: how wide the roads are; w: how large the moons.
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
    @location(1) @interpolate(flat) moon: f32,
    // Whether it is a moon, or the dust on its road.
    @location(2) @interpolate(flat) dust: f32,
    // The card's own turn, for its light: cosine and sine.
    @location(3) @interpolate(flat) turn: vec2<f32>,
    // Where on its road the moon is (radians).
    @location(4) @interpolate(flat) start: f32,
};

const MOONS: f32 = 3.0;
// How long a trail is, in radians.
const TRAIL: f32 = 1.7;
// How large the card of a road is, 1 the road itself.
const WIDE: f32 = 1.3;

struct Road {
    middle: vec3<f32>,
    u: vec3<f32>,
    v: vec3<f32>,
    start: f32,
};

fn road(moon: f32, heel: vec3<f32>, blade: vec3<f32>, wide: vec3<f32>, seed: f32) -> Road {
    let long = length(blade);
    let axis = blade / max(long, 1e-5);
    let flat_way = normalize(wide);
    let through = cross(axis, flat_way);
    // Each leans another way.
    let lean = array<f32, 3>(0.42, -0.60, 0.26)[i32(moon)];
    let round = seed + moon * 2.4;
    let u0 = flat_way * cos(round) + through * sin(round);
    let v0 = cross(axis, u0);
    let far = (0.055 + 0.09 * long) * array<f32, 3>(1.0, 1.28, 0.82)[i32(moon)] * air.extra.z;
    var r: Road;
    r.middle = heel + blade * array<f32, 3>(0.36, 0.52, 0.70)[i32(moon)];
    r.u = (u0 * cos(lean) + axis * sin(lean)) * far;
    r.v = v0 * far * 0.92;
    r.start = moon * 2.3 + seed * 3.0 + globals.time * array<f32, 3>(0.75, 0.52, 0.95)[i32(moon)];
    return r;
}

fn on(r: Road, a: f32) -> vec3<f32> {
    return r.middle + r.u * cos(a) + r.v * sin(a);
}

fn hash(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}

// Separate grains, `count` places for one round the road; `much` of them are
// there. One too small to see is drawn as large as a pixel, but fainter.
fn grains(round: f32, far: f32, count: f32, seed: f32, much: f32, fine: f32) -> f32 {
    let size = count / 6.2832;
    let p = vec2<f32>((round / 6.2832 + 0.5) * count, far * size);
    let cell = floor(p);
    let h = hash(vec3<f32>(cell.x % count, cell.y, seed));
    let own = 0.09 + 0.20 * h.z * h.z;
    let wide = clamp(max(own, fine * size * 0.8), own, 0.42);
    let middle = 0.5 + (h.xy - 0.5) * (1.0 - 2.0 * wide);
    let there = step(1.0 - much, fract(h.z * 7.13 + h.x * 3.7));
    let dot_at = 1.0 - smoothstep(0.35 * wide, wide, length(fract(p) - middle));
    return dot_at * there * (0.45 + 0.55 * h.y) * own / wide;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let wide = (model * vec4<f32>(v.across.xyz, 0.0)).xyz;
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    var out: VertexOutput;
    let big = (0.0095 + 0.026 * length(blade)) * air.extra.w;
    let moon = select((v.card.x - MOONS) % MOONS, v.card.x, v.card.x < MOONS);
    let r = road(moon, heel, blade, wide, seed);
    let size = big * array<f32, 3>(1.25, 0.8, 0.62)[i32(moon)];
    var world: vec3<f32>;
    out.moon = moon;
    out.dust = select(1.0, 0.0, v.card.x < MOONS);
    out.start = 0.0;
    out.turn = vec2<f32>(1.0, 0.0);
    if v.card.x < MOONS {
        let place = on(r, r.start);
        let eye = normalize(view.world_position - place);
        let right = normalize(cross(view.world_from_view[1].xyz, eye));
        let up = cross(eye, right);
        // It rolls slowly.
        let roll = globals.time * (0.22 - 0.13 * moon) + moon * 1.7 + seed;
        let c = cos(roll);
        let s = sin(roll);
        world = place + ((right * c + up * s) * v.corner.x + (up * c - right * s) * v.corner.y) * size;
        out.at = v.corner;
        out.turn = vec2<f32>(c, s);
    } else {
        // Its whole road, as a disc: the dust is drawn on that.
        out.at = v.corner * WIDE;
        world = r.middle + r.u * out.at.x + r.v * out.at.y;
        out.start = r.start;
    }
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Both pictures first: browsers refuse a plain sample after a branch.
    let ball = textureSample(art, art_sampler,
        vec2<f32>((clamp(in.at.x, -0.98, 0.98) * 0.5 + 0.5 + in.moon) / 4.0, (0.5 - clamp(in.at.y, -0.98, 0.98) * 0.5) * 0.6667));
    let far = max(length(in.at), 0.05);
    let round = atan2(in.at.y, in.at.x);
    let back = fract((in.start - round) / 6.2832) * 6.2832 / TRAIL;
    // Which time round it was left: other grains each time.
    let lap = floor((in.start - round) / 6.2832);
    let fine = max(length(fwidth(in.at)), 1e-5);

    // One cold light from the side for all of them, whichever way one looks.
    let cold = vec3<f32>(0.80, 0.90, 1.0);
    if in.dust < 0.5 {
        let lean = ball.rg * 2.0 - 1.0;
        let turned = vec2<f32>(lean.x * in.turn.x - lean.y * in.turn.y, lean.x * in.turn.y + lean.y * in.turn.x);
        let n = vec3<f32>(turned, sqrt(max(1.0 - dot(turned, turned), 0.0)));
        let falls = max(dot(n, normalize(vec3<f32>(0.76, 0.46, 0.42))), 0.0);
        let rim = pow(1.0 - n.z, 3.0) * max(dot(n.xy, vec2<f32>(-0.8, -0.3)), 0.0);
        let light = cold * ball.b * (falls * 1.55 + 0.012) + vec3<f32>(0.05, 0.09, 0.22) * rim * 0.6;
        let cover = smoothstep(0.3, 0.7, ball.a);
        return vec4<f32>(light * air.look.x, 1.0) * cover;
    }
    // What it has lost lies where it was lost, in clumps with gaps between, and
    // spreads, drifts inward and thins out.
    let off = (far - 1.0 + 0.10 * back) / (0.05 + 0.13 * back);
    let clump = smoothstep(-0.35, 1.1, sin(round * 7.0 + lap * 2.1 + in.moon * 1.9) + 0.8 * sin(round * 17.0 + lap * 5.3 + off * 0.9));
    let thick = exp(-off * off * 1.6) * pow(max(1.0 - back, 0.0), 1.4) * smoothstep(0.0, 0.10, back);
    let much = thick * (0.10 + 0.90 * clump);
    let grit = 0.55 * grains(round, far, 83.0, lap + in.moon * 37.0, much, fine)
        + 0.8 * grains(round, far, 151.0, lap + in.moon * 37.0 + 11.0, much * 1.5, fine)
        + 0.8 * grains(round, far, 263.0, lap + in.moon * 37.0 + 23.0, much * 1.7, fine);
    let left = clamp(grit + 0.13 * much * clump, 0.0, 1.0);
    return vec4<f32>(vec3<f32>(0.62, 0.70, 0.84) * left * air.look.x, left * 0.75);
}
