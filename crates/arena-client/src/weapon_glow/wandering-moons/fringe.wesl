// Wandering Moons: what stands on the blade's edges (ADR 0200, `fringe.rs`), a painting
// on black. Black is nothing; what is lit adds its light and hides a little
// of what is behind it. in.uv: along the edge, and 1 on the edge to 0 at the
// top; in.uv_b.x: how far it has come up at the guard and the point.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::globals};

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
    let painted = textureSample(art, art_sampler, in.uv).rgb;
    let thick = max(painted.r, max(painted.g, painted.b));
    let here = in.uv_b.x * smoothstep(0.0, 0.06, in.uv.y);
    return vec4<f32>(painted * 2.0 * fringe.look.x, clamp(thick * 0.9, 0.0, 0.4)) * here;
}
