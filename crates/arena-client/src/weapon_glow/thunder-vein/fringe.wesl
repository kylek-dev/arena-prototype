// Thunder Vein: small bolts that jump out of the blade's edges (ADR 0200,
// `fringe.rs`), each on its own clock. in.uv: along the edge, and 1 on the edge to 0 at the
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

fn rand(a: f32, b: f32) -> f32 {
    var p = fract(vec3<f32>(a, b, a + 3.7) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Core, the light round it, which bolt.
    let bolt = textureSample(art, art_sampler, in.uv).rgb;
    let own = floor(bolt.b * 17.0) + floor(in.uv.x) * 17.0;
    // Each jumps out for a moment, now and then.
    let every = 0.55 + 0.7 * rand(own, 1.0);
    let clock = globals.time / every + rand(own, 2.0);
    let age = fract(clock) * every / 0.2;
    let chance = step(rand(floor(clock) % 997.0, own), 0.65);
    let up = 1.0 - in.uv.y;
    let grows = smoothstep(up - 0.25, up, age * 5.0);
    let burn = (exp(-age * 3.0) + 0.7 * step(0.5, age) * exp(-(age - 0.5) * 5.0)) * grows * chance * step(age, 1.0);
    let tint = mix(vec3<f32>(0.10, 0.55, 1.0), vec3<f32>(0.42, 0.16, 1.0), rand(own, 3.0));
    let light = (mix(tint, vec3<f32>(0.85, 0.94, 1.0), smoothstep(0.1, 0.6, bolt.r)) * bolt.r * 4.0
        + tint * bolt.g * bolt.g * 1.2) * burn * fringe.look.x;
    // (Light alone: a glow that hid the ground would be a dark outline.)
    return vec4<f32>(light, 0.0) * in.uv_b.x;
}
