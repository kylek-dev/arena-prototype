// Wandering Moons: cards in the air round the blade (ADR 0200, `air.rs`), as many as
// its coat's `cards`. Each is set out here; one not wanted is folded away
// (every corner in one place). Keep them small: what they cover is drawn over
// and over.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag};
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
    @location(1) @interpolate(flat) card: f32,
    @location(2) @interpolate(flat) seed: f32,
};

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let wide = length((model * vec4<f32>(v.across.xyz, 0.0)).xyz);
    let middle = heel + blade * 0.5;
    let eye = normalize(view.world_position - middle);
    // One card along the blade, turned about it to the eye.
    let out_way = cross(blade, eye);
    let side = out_way / max(length(out_way), 1e-5);
    let world = middle + blade * 0.5 * v.corner.y + side * wide * 2.5 * v.corner.x;
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = v.corner;
    out.card = v.card.x;
    // Another number for every weapon in the world, the same all its life.
    out.seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let painted = textureSample(art, art_sampler, in.at * vec2<f32>(0.5, -0.5) + 0.5).rgb;
    return vec4<f32>(painted * air.look.x, 0.0);
}
