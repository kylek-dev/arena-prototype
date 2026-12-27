// Vigil Dawn: torn gold leaf that stands off the blade's edges (ADR 0200,
// `fringe.rs`), lit from the cracks under it, its rim still burning. Black in
// the painting is nothing; the rest hides what is behind it.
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
    let here = smoothstep(0.0, 0.25, in.uv_b.x) * smoothstep(0.0, 0.05, in.uv.y);
    let body = smoothstep(0.012, 0.04, thick) * here;
    let t = globals.time;
    let coals = 0.6 + 0.4 * sin(in.uv.x * 40.0 + t * 1.3) * sin(in.uv.x * 23.0 - t * 0.9);
    let burning = smoothstep(0.5, 0.95, painted.r - painted.b * 0.6);
    // Light comes up from the blade at its root.
    let root = smoothstep(0.55, 1.0, in.uv.y);
    let light = pow(painted, vec3<f32>(0.85)) * vec3<f32>(1.35, 1.15, 1.05) * (0.6 + 1.6 * root)
        + vec3<f32>(3.2, 1.5, 0.35) * burning * coals * 0.8;
    return vec4<f32>(light * fringe.look.x, 0.96) * body;
}
