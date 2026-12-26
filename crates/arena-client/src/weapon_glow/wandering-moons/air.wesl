// Wandering Moons: three broken moons on wide, tilted roads round the blade,
// each in a broad ring of dust and rubble where it plows a gap (ADR 0200,
// `air.rs`), on cards. The picture (scripts/vfx/wandering-moons_moons.py):
// four moons in a row, R, G which way the surface looks, B how light it is,
// alpha what is there; under them (scripts/vfx/wandering-moons_rings.py) half a
// round of a ring, R, G the grains' faces, B haze, alpha the grains. Cards 0 to
// 2 are the rings, each cut into lanes that go round at their own pace, the
// inner ones faster; the next three are the moons.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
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
    // A ring: across from the blade, in halves of its width, and before it
    // (below 0 behind); how much of it is there.
    @location(5) beside: vec3<f32>,
    // Where the light comes from, and how the rim lags behind a moving blade,
    // in the ring's plane.
    @location(6) @interpolate(flat) sun: vec4<f32>,
};

const MOONS: f32 = 3.0;
// From where to where a ring reaches, 1 the moon's own road.
const INNER: f32 = 0.46;
const OUTER: f32 = 1.42;

struct Road {
    middle: vec3<f32>,
    u: vec3<f32>,
    v: vec3<f32>,
    start: f32,
};

fn road(moon: f32, heel: vec3<f32>, blade: vec3<f32>, wide: vec3<f32>, seed: f32) -> Road {
    let long = length(blade);
    let axis = blade / max(long, 1e-5);
    // Each leans another way, and lies open to the eye, whichever way one looks:
    // a ring seen from its side would be a line.
    let middle = heel + blade * array<f32, 3>(0.27, 0.50, 0.80)[i32(moon)];
    let eye = normalize(view.world_position - middle);
    let out_way = cross(axis, eye);
    let side = out_way / max(length(out_way), 1e-4);
    let front = cross(side, axis);
    let lean = array<f32, 3>(0.50, -0.42, 0.12)[i32(moon)];
    let open = array<f32, 3>(0.42, 0.50, 0.40)[i32(moon)];
    let u0 = side * cos(lean) + axis * sin(lean);
    let v0 = (axis * cos(lean) - side * sin(lean)) * open - front * sqrt(1.0 - open * open);
    let far = (0.013 + 0.226 * long) * array<f32, 3>(0.92, 1.34, 0.70)[i32(moon)] * air.extra.z;
    var r: Road;
    r.middle = middle;
    r.u = u0 * far;
    r.v = v0 * far;
    r.start = moon * 2.3 + seed * 3.0 + globals.time * array<f32, 3>(0.50, 0.36, 0.66)[i32(moon)];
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
    let big = (0.0095 + 0.026 * length(blade)) * air.extra.w;
    let moon = v.card.x % MOONS;
    let is_ring = v.card.x < MOONS;
    let r = road(moon, heel, blade, wide, seed);
    let size = big * array<f32, 3>(1.0, 1.3, 0.7)[i32(moon)];
    var world: vec3<f32>;
    out.moon = moon;
    out.dust = select(0.0, 1.0, is_ring);
    out.beside = vec3<f32>(0.0);
    out.sun = vec4<f32>(0.0);
    let was = (get_previous_world_from_local(v.instance) * vec4<f32>(v.heel + v.blade * 0.6, 1.0)).xyz;
    let moved = (heel + blade * 0.6 - was) / max(globals.delta_time, 0.004);
    let drag = -moved * 0.055;
    var lag = vec2<f32>(dot(drag, r.u) / dot(r.u, r.u), dot(drag, r.v) / dot(r.v, r.v));
    lag *= min(1.0, 0.42 / max(length(lag), 1e-4));
    out.start = 0.0;
    out.turn = vec2<f32>(1.0, 0.0);
    if !is_ring {
        let place = on(r, r.start) + r.u * lag.x + r.v * lag.y;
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
        out.at = v.corner * (OUTER + 0.02 + 2.0 * length(lag));
        world = r.middle + r.u * out.at.x + r.v * out.at.y;
        out.start = r.start;
        let eye = normalize(view.world_position - r.middle);
        let axis = blade / max(length(blade), 1e-5);
        let out_way = cross(axis, eye);
        let half = max(length(wide), 1e-5);
        let from_blade = world - r.middle;
        // A swing blurs it away; what it sheds lies along the path instead.
        let speed = length(moved);
        out.beside = vec3<f32>(dot(from_blade, out_way / max(length(out_way), 1e-4)) / half, dot(from_blade, eye) / half,
            1.0 - 0.5 * smoothstep(6.0, 12.0, speed));
        // The same cold light from the side as on the moons.
        let right = normalize(cross(view.world_from_view[1].xyz, eye));
        let light = normalize(right * 0.76 + cross(eye, right) * 0.46 + eye * 0.42);
        out.sun = vec4<f32>(dot(light, normalize(r.u)), dot(light, normalize(r.v)), lag);
    }
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Both pictures first: browsers refuse a plain sample after a branch.
    let ball = textureSample(art, art_sampler,
        vec2<f32>((clamp(in.at.x, -0.98, 0.98) * 0.5 + 0.5 + in.moon) / 4.0, (0.5 - clamp(in.at.y, -0.98, 0.98) * 0.5) * 0.5));
    // Where this dust would lie at rest.
    var rest = in.at - in.sun.zw * min(dot(in.at, in.at), 2.1);
    rest = in.at - in.sun.zw * min(dot(rest, rest), 2.1);
    let far = max(length(rest), 0.05);
    let round = atan2(rest.y, rest.x);
    let fine = max(length(fwidth(in.at)), 1e-5) * 0.7;
    // How far across the ring, and which lane; each goes at its own pace.
    let over = (far - INNER) / (OUTER - INNER);
    var lane = 0.0;
    for (var k = 1; k < 6; k += 1) { lane += step(array<f32, 7>(0.0, 0.17, 0.33, 0.50, 0.68, 0.86, 1.0)[k], over); }
    let own = fract(sin(lane * 12.9 + in.moon * 4.7 + 1.3) * 437.58);
    let lane_pace = pow(INNER + (OUTER - INNER) * (lane + 0.5) / 6.0, -1.5) * array<f32, 3>(0.50, 0.36, 0.66)[i32(in.moon)];
    let along = fract((round - globals.time * lane_pace) / 3.14159265 + own * 7.0);
    let ring_at = vec2<f32>((along * 2016.0 + 16.0) / 2048.0, 0.5 + 0.5 * clamp(over, 0.004, 0.996));
    let gx = vec2<f32>(fine / far / 3.14159265, 0.0);
    let gy = vec2<f32>(0.0, fine / (OUTER - INNER) * 0.5);
    let grit = textureSampleGrad(art, art_sampler, ring_at, gx, gy);
    // The same, out of focus: dust that hangs above and below the ring.
    let soft = textureSampleGrad(art, art_sampler, ring_at, vec2<f32>(0.035, 0.0), vec2<f32>(0.0, 0.05)).b;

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
    // Dense lanes and thin ones, with gaps between that are never quite clean;
    // the edges fray.
    let frays = (grit.b - 0.45) * 0.09 + 0.012 * sin(round * 3.0 + in.moon * 2.0);
    let w = over + frays;
    var much = 0.0;
    var from_ = array<f32, 6>(0.05, 0.19, 0.33, 0.60, 0.70, 0.90);
    var to = array<f32, 6>(0.16, 0.34, 0.47, 0.70, 0.87, 0.96);
    var thick = array<f32, 6>(0.30, 0.95, 0.80, 0.70, 1.0, 0.22);
    for (var k = 0; k < 6; k += 1) {
        much = max(much, thick[k] * smoothstep(from_[k] - 0.03, from_[k] + 0.05, w) * smoothstep(to[k] + 0.03, to[k] - 0.05, w));
    }
    // The moon's gap: swept clean behind it, filling up again as the road goes
    // round, with a wake on either side.
    let back = fract((in.start - round) / 6.2832);
    let off = far - 1.0;
    let wake = sin(back * 6.2832 * 7.0) * exp(-back * 5.0) * 0.035;
    let gap = 1.0 - smoothstep(0.055, 0.105, abs(off + wake * sign(off)) + 0.06 * back);
    much *= 1.0 - gap * (1.0 - 0.45 * back);
    // Light from one side; the blade and the ring's own far side lie in shade.
    let way = rest / far;
    let sun_way = normalize(in.sun.xy);
    let lit_side = 0.30 + 0.70 * smoothstep(-0.8, 0.45, dot(way, sun_way));
    let beam = dot(rest, vec2<f32>(-sun_way.y, sun_way.x));
    let shade = 1.0 - 0.75 * smoothstep(0.20, 0.09, abs(beam)) * step(dot(rest, sun_way), 0.0);
    let light_here = lit_side * shade;
    // Grains and stones, each with a lit and a dark face.
    let lean_ = grit.rg * 2.0 - 1.0;
    let round_way = vec2<f32>(-way.y, way.x);
    let n = round_way * lean_.x + way * lean_.y;
    let face = clamp(0.42 + dot(n, sun_way) * 0.95, 0.03, 1.2);
    let grains = clamp(grit.a * smoothstep(0.02, 0.5, much + 0.12) * 1.15, 0.0, 1.0);
    let hang = smoothstep(0.0, 0.42, over) * smoothstep(1.0, 0.70, over) * smoothstep(0.25, 0.62, soft) * (1.0 - 0.55 * gap);
    let haze = clamp(much * (0.25 + 0.75 * smoothstep(0.1, 0.8, grit.b)) * 0.95 + mix(0.80, 0.30, smoothstep(0.008, 0.03, fine)) * hang, 0.0, 0.94);
    let silver = vec3<f32>(0.86, 0.91, 1.0);
    let dusty = silver * (0.05 + 0.95 * light_here * light_here) * (0.40 + 0.75 * grit.b) * haze;
    let stony = vec3<f32>(0.78, 0.82, 0.90) * face * (0.10 + 0.90 * light_here) * 1.1;
    // The part before the blade is thin.
    let veils = smoothstep(1.35, 0.85, abs(in.beside.x)) * step(0.0, in.beside.y);
    let shows = in.beside.z * smoothstep(1.0, 0.97, over) * smoothstep(0.0, 0.16, over) * (1.0 - 0.6 * veils);
    let cover = haze * (1.0 - grains) + grains;
    return vec4<f32>((dusty * (1.0 - grains) + stony * grains) * air.look.x, cover) * shows;
}
