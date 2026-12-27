// Levin Edge has no sheets on its edges (its coat's `fringe` is 0): its plasma
// is all in `air.wesl`. Every infusion names this shader, so it draws nothing.
import bevy_pbr::render::forward_io::VertexOutput;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
