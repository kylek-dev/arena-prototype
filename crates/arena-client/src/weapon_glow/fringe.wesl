// Frost on a frozen blade's edges (ADR 0200, `fringe.rs`): a painting of ice
// feathers on black. Black is no ice; what is lit adds its light, and hides a
// little of what is behind it so that it holds over a pale floor.
import bevy_pbr::render::forward_io::VertexOutput;

struct Frost {
    // How bright.
    look: vec4<f32>,
};
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> frost: Frost;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var art: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var art_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let painted = textureSample(art, art_sampler, in.uv).rgb;
    let thick = max(painted.r, max(painted.g, painted.b));
    // Low feathers and the picture's end are thin.
    let here = in.uv_b.x * smoothstep(0.0, 0.06, in.uv.y);
    let light = painted * vec3<f32>(0.93, 1.03, 1.08) * frost.look.x * 1.5;
    let hides = clamp(thick * 1.6, 0.0, 0.6);
    return vec4<f32>(light, hides) * here;
}
