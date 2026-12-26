// Wandering Moons: a very thin haze of midnight blue close to the metal (ADR
// 0200, `fringe.rs`). It is part of the blade, so nothing of it stays behind
// in a run. The picture (scripts/vfx/wandering-moons_strip.py) goes round both
// ways: soft noise.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::globals,
};

struct Fringe {
    // How bright, how far it reaches.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> fringe: Fringe;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let far = abs(in.uv_b.y);
    let t = globals.time;
    let one = textureSample(art, art_sampler, vec2<f32>(in.uv.x * 0.9 + t * 0.021, fract(0.13 + far * 0.35 - t * 0.03))).r;
    let two = textureSample(art, art_sampler, vec2<f32>(in.uv.x * 1.7 - t * 0.016, fract(0.51 + far * 0.6 - t * 0.05))).g;
    let cloud = smoothstep(0.25, 0.85, one * 0.6 + two * 0.4);
    // Thickest on the metal; gone before the sheet ends.
    let left = exp(-far * 5.0) * smoothstep(0.0, 0.8, in.uv.y) * smoothstep(0.0, 0.8, in.uv_b.x);
    let thick = left * (0.25 + 0.95 * cloud) * fringe.look.x;
    return vec4<f32>(vec3<f32>(0.0070, 0.0155, 0.036) * thick, thick * 0.34);
}
