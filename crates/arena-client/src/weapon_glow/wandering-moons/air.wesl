// Wandering Moons: three small broken moons that drift slowly round the blade,
// close to it, each on its own tilted road in the blade's own space (ADR 0200,
// `air.rs`). The picture (scripts/vfx/wandering-moons_moons.py): four moons in
// a row, R, G which way the surface looks, B how light it is, alpha what is
// there. The light on them comes from one place in the world.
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
    // Where the light comes from, as the picture lies.
    @location(2) @interpolate(flat) sun: vec3<f32>,
};

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    let moon = v.card.x % 3.0;
    let m = i32(moon);
    let long = max(length(v.blade), 1e-4);
    let up = v.blade / long;
    let half_wide = max(length(v.across.xyz), 1e-5);
    let edge = v.across.xyz / half_wide;
    let face = cross(up, edge);
    let size = (0.005 + 0.011 * long) * array<f32, 3>(1.0, 1.3, 0.72)[m] * air.extra.w;
    // Just clear of the edges, flatter before the faces: the weapon stays slim.
    let far = (half_wide + size + 0.006 + 0.012 * long * array<f32, 3>(0.6, 1.0, 0.2)[m]) * air.extra.z;
    let a = moon * 2.3 + seed * 3.0 + globals.time * array<f32, 3>(0.55, 0.38, 0.75)[m];
    let lean = array<f32, 3>(0.45, -0.35, 0.25)[m];
    let local = v.heel + v.blade * array<f32, 3>(0.30, 0.58, 0.86)[m]
        + (edge + up * lean) * cos(a) * far + face * sin(a) * far * 0.8;
    let place = (model * vec4<f32>(local, 1.0)).xyz;

    let eye = normalize(view.world_position - place);
    let right = normalize(cross(view.world_from_view[1].xyz, eye));
    let upright = cross(eye, right);
    // It rolls slowly.
    let roll = globals.time * (0.22 - 0.13 * moon) + moon * 1.7 + seed;
    let x = right * cos(roll) + upright * sin(roll);
    let y = upright * cos(roll) - right * sin(roll);
    let sun = normalize(vec3<f32>(0.55, 0.72, 0.42));
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(place + (x * v.corner.x + y * v.corner.y) * size, 1.0);
    out.at = v.corner;
    out.moon = moon;
    out.sun = vec3<f32>(dot(sun, x), dot(sun, y), dot(sun, eye));
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let ball = textureSample(art, art_sampler,
        vec2<f32>((clamp(in.at.x, -0.98, 0.98) * 0.5 + 0.5 + in.moon) / 4.0, (0.5 - clamp(in.at.y, -0.98, 0.98) * 0.5) * 0.5));
    let lean = ball.rg * 2.0 - 1.0;
    let n = vec3<f32>(lean, sqrt(max(1.0 - dot(lean, lean), 0.0)));
    let falls = max(dot(n, in.sun), 0.0);
    let light = vec3<f32>(0.80, 0.90, 1.0) * ball.b * (falls * 1.3 + 0.05) + vec3<f32>(0.05, 0.09, 0.22) * pow(1.0 - n.z, 3.0) * 0.4;
    return vec4<f32>(light * air.look.x, 1.0) * smoothstep(0.3, 0.7, ball.a);
}
