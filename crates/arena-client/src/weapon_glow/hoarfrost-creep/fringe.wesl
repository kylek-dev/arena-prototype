// Frost on a frozen blade's edges (ADR 0200, `fringe.rs`): a painting of ice
// feathers on black. Black is no ice; what is lit adds its light, and hides a
// little of what is behind it so that it holds over a pale floor.
import bevy_pbr::render::forward_io::VertexOutput;

struct Frost {
    // How bright.
    look: vec4<f32>,
    // Unused here.
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> frost: Frost;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let painted = textureSample(art, art_sampler, in.uv).rgb;
    let thick = max(painted.r, max(painted.g, painted.b));
    // Low feathers and the picture's end are thin.
    let here = in.uv_b.x * smoothstep(0.0, 0.06, in.uv.y);
    // Clear and blue where it is thin, white only on its bright rims; the
    // blade's own light runs a little way out into it.
    let rim = smoothstep(0.12, 0.6, thick);
    let cold = mix(vec3<f32>(0.16, 0.62, 1.0), vec3<f32>(0.72, 0.93, 1.0), rim);
    let near = smoothstep(0.45, 1.0, in.uv.y);
    let light = cold * thick * (1.5 + 1.6 * rim + 1.3 * near) * frost.look.x;
    let hides = clamp(thick * 0.9, 0.0, 0.4);
    return vec4<f32>(light, hides) * here;
}
