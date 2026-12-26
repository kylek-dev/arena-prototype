// Pale Procession: dead fire on the blade's edges (ADR 0200, `fringe.rs`), in
// ragged tongues that lean to the point and tear off. Its painting
// (scripts/vfx/pale_procession_pack.py) is noise that goes round both ways:
// R large, G small.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::globals};

struct Fringe {
    // How bright, how far it reaches.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> fringe: Fringe;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

// The painting is held at its ends: there and back again shows no seam.
fn round_trip(x: f32) -> f32 {
    return abs(fract(x * 0.5) * 2.0 - 1.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let t = globals.time;
    let up = 1.0 - in.uv.y;
    // Tongues lean over toward the point the further they are out.
    let u = in.uv.x - up * 0.11;
    let bend_at = vec2<f32>(u * 0.8 - t * 0.021, round_trip(in.uv.y * 0.8 + t * 0.55));
    let bend = textureSampleGrad(art, art_sampler, bend_at, dx * 0.8, dy * 0.8).g;
    let shift = (bend - 0.35) * 0.022 * up;
    let big_at = vec2<f32>(u * 0.55 - t * 0.012 + shift, round_trip(in.uv.y * 0.62 + t * 0.5));
    let small_at = vec2<f32>(u * 0.7 - t * 0.03 + shift, round_trip(in.uv.y * 1.0 + t * 1.0));
    // (An sRGB picture: its root makes the noise even again.)
    let big = sqrt(textureSampleGrad(art, art_sampler, big_at, dx * 0.5, dy * 0.5).r);
    let small = sqrt(textureSampleGrad(art, art_sampler, small_at, dx, dy).g);
    let flame = big * 0.92 + small * 0.18;
    // It wears out as it goes up: whole at the root, torn over it.
    let wears = 0.25 + 0.72 * pow(up, 0.85);
    let left = flame - wears;
    let body = smoothstep(0.0, 0.26, left);
    let rim = body * (1.0 - smoothstep(0.1, 0.34, left));
    let here = in.uv_b.x * smoothstep(0.0, 0.12, in.uv.y);
    let hue = mix(vec3<f32>(0.11, 0.42, 0.19), vec3<f32>(0.78, 1.15, 0.8), smoothstep(0.12, 0.6, left));
    let light = hue * (body * 0.75 + rim * 0.2) * (0.7 + 0.9 * in.uv.y * in.uv.y) * fringe.look.x;
    return vec4<f32>(light, 0.3 * body) * here;
}
