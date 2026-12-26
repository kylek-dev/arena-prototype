// Wandering Moons: three broken moons on wide, tilted roads round the blade,
// each with a trail of dust (ADR 0200, `air.rs`), on cards. The picture
// (scripts/vfx/wandering-moons_moons.py): four moons in a row, R, G which way
// the surface looks, B how light it is, alpha what is there; under them dust.
// Cards 0 to 2 are the moons; the rest, four to a moon, its trail.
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
    // Which moon; for its trail, 0 at the moon to 1 where it ends.
    @location(1) @interpolate(flat) moon: f32,
    @location(2) back: f32,
    // The card's own turn, for its light: cosine and sine.
    @location(3) @interpolate(flat) turn: vec2<f32>,
    // How much of a trail's side the eye sees: 0 where it runs straight at it.
    @location(4) broad: f32,
    // How far a trail's piece bows out of its straight card, in half widths,
    // and where on it this is, 0 to 1.
    @location(5) @interpolate(flat) bow: f32,
    @location(6) piece: f32,
};

const MOONS: f32 = 3.0;
// How long a trail is, in radians.
const TRAIL: f32 = 1.8;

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

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let wide = (model * vec4<f32>(v.across.xyz, 0.0)).xyz;
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    var out: VertexOutput;
    let big = (0.012 + 0.016 * length(blade)) * air.extra.w;
    let moon = select((v.card.x - MOONS) % MOONS, v.card.x, v.card.x < MOONS);
    let r = road(moon, heel, blade, wide, seed);
    let size = big * array<f32, 3>(1.25, 0.8, 0.62)[i32(moon)];
    var world: vec3<f32>;
    out.moon = moon;
    out.bow = 0.0;
    out.piece = 0.0;
    out.broad = 1.0;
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
        out.back = -1.0;
        out.turn = vec2<f32>(c, s);
    } else {
        // A band behind it, along its road, turned to the eye.
        let count = max((v.card.y - MOONS) / MOONS, 1.0);
        let k = floor((v.card.x - MOONS) / MOONS);
        let back = (k + v.corner.x * 0.5 + 0.5) / count;
        let a = r.start - back * TRAIL - 0.05;
        let place = on(r, a);
        let way = normalize(r.v * cos(a) - r.u * sin(a));
        let eye = normalize(view.world_position - place);
        let out_way = cross(way, eye);
        out.broad = length(out_way);
        let side = out_way / max(length(out_way), 0.2);
        // The card is straight and the road is not: the fragment bends it.
        let begins = r.start - k / count * TRAIL - 0.05;
        let ends = begins - TRAIL / count;
        let mid_way = r.v * cos((begins + ends) * 0.5) - r.u * sin((begins + ends) * 0.5);
        let mid_side = cross(normalize(mid_way), eye);
        let spread = size * (0.75 + 1.1 * (k + 0.5) / count);
        let off = on(r, (begins + ends) * 0.5) - (on(r, begins) + on(r, ends)) * 0.5;
        out.bow = clamp(dot(off, mid_side / max(length(mid_side), 0.2)) / spread, -2.0, 2.0);
        out.piece = v.corner.x * 0.5 + 0.5;
        let tall = 1.0 + abs(out.bow);
        // It spreads and sinks as it is left behind.
        world = place + side * v.corner.y * tall * size * (0.75 + 1.1 * back)
            - vec3<f32>(0.0, 1.0, 0.0) * back * back * size * 0.9;
        out.at = vec2<f32>(a, v.corner.y * tall);
        out.back = back;
    }
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Both pictures first: browsers refuse a plain sample after a branch.
    let ball = textureSample(art, art_sampler,
        vec2<f32>((clamp(in.at.x, -0.98, 0.98) * 0.5 + 0.5 + in.moon) / 4.0, (0.5 - clamp(in.at.y, -0.98, 0.98) * 0.5) * 0.6667));
    let y = in.at.y - in.bow * 4.0 * in.piece * (1.0 - in.piece);
    let across = 0.6667 + 0.3333 * (0.5 - clamp(y, -0.96, 0.96) * 0.5);
    // There and back, as the picture does not go round.
    let band = abs(fract((in.at.x * 0.16 + in.moon * 0.31) * 0.5) * 2.0 - 1.0);
    let gx = vec2<f32>(dpdx(in.at.x) * 0.16, dpdx(across));
    let gy = vec2<f32>(dpdy(in.at.x) * 0.16, dpdy(across));
    let fine = textureSampleGrad(art, art_sampler, vec2<f32>(band, across), gx, gy);
    // Most of it is too fine to see: the same dust, blurred.
    let haze = textureSampleGrad(art, art_sampler, vec2<f32>(band, across), gx + vec2<f32>(0.02, 0.0), gy + vec2<f32>(0.0, 0.03));
    let grains = mix(haze, fine, 0.45);

    // One cold light from the side for all of them, whichever way one looks.
    let cold = vec3<f32>(0.80, 0.90, 1.0);
    if in.back < 0.0 {
        let lean = ball.rg * 2.0 - 1.0;
        let turned = vec2<f32>(lean.x * in.turn.x - lean.y * in.turn.y, lean.x * in.turn.y + lean.y * in.turn.x);
        let n = vec3<f32>(turned, sqrt(max(1.0 - dot(turned, turned), 0.0)));
        let falls = max(dot(n, normalize(vec3<f32>(0.76, 0.46, 0.42))), 0.0);
        let rim = pow(1.0 - n.z, 3.0) * max(dot(n.xy, vec2<f32>(-0.8, -0.3)), 0.0);
        let light = cold * ball.b * (falls * 1.55 + 0.012) + vec3<f32>(0.05, 0.09, 0.22) * rim * 0.6;
        let cover = smoothstep(0.3, 0.7, ball.a);
        return vec4<f32>(light * air.look.x, 1.0) * cover;
    }
    // Thick by the moon, then thinner till only grains are left.
    let thin = 1.0 - in.back;
    let left = smoothstep(in.back * 0.55, in.back * 0.55 + 0.4, grains.a) * thin * thin * smoothstep(0.04, 0.2, in.back)
        * smoothstep(1.0, 0.7, abs(y)) * smoothstep(0.3, 0.75, in.broad);
    let light = mix(vec3<f32>(0.20, 0.27, 0.42), cold * 0.85, grains.b) * left * 0.75;
    return vec4<f32>(light * air.look.x, left * 0.45);
}
