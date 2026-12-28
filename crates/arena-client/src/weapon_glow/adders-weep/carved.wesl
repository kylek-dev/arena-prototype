// Adder's Weep set into a weapon's carving (`carved.rs`): the carving stands
// full of bile that seethes and runs down out of it, and the steel round it is
// eaten black.
// `extra`: how far the cracks are awake (1 as made), how fast it changes, how
// much of the steel it takes over; the last unused.
import arena_client::weapon_glow::carving::{place, finish, cloud, crack, awake};
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
};

struct Inside {
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = place(in);
    let t = p.t * inside.extra.y;
    let live = awake(p, inside.extra.x);
    let seethe = cloud(p.here * 48.0 + vec3<f32>(t * 0.2, -t * 0.3, t * 0.15));
    let ate = cloud(p.here * 40.0) + 0.24;
    // Down a whole staff it thins slowly, or the bare wood begins at a line.
    let bitten = select(smoothstep(0.42, 0.68, ate - p.far * 3.5), smoothstep(0.10, 1.0, ate - p.far * 1.9), in.color.w < 0.0);
    let eaten = p.hold * inside.extra.z * bitten * (1.0 - p.full);
    // It runs down the head, slowly, in uneven tears.
    let run = smoothstep(0.56, 0.72, cloud(p.here * vec3<f32>(75.0, 11.0, 75.0) + vec3<f32>(0.0, t * 0.22, 0.0)) + 0.10 - p.far * 1.6) * (1.0 - p.full);
    let line = crack(p.split, 0.2, p.blur) * live;
    let wet = max(max(p.full, run), line);
    pbr.material.base_color = vec4<f32>(mix(p.steel * mix(vec3<f32>(1.0), vec3<f32>(0.40, 0.46, 0.45), p.hold) * (1.0 - 0.85 * eaten), vec3<f32>(0.016, 0.036, 0.004), wet * 0.92), 1.0);
    pbr.material.perceptual_roughness = mix(max(pbr.material.perceptual_roughness, 0.6 * eaten), 0.14, wet);
    pbr.material.metallic *= 1.0 - wet;
    let bile = mix(vec3<f32>(0.10, 0.36, 0.02), vec3<f32>(0.62, 1.05, 0.10), smoothstep(0.35, 0.7, seethe));
    let light = bile * (p.full * (0.55 + 1.1 * seethe) + line * 0.75 + run * 0.11 * (0.3 + seethe));
    let spill = vec3<f32>(0.07, 0.17, 0.012) * p.close;
    var out: FragmentOutput;
    out.color = finish(pbr, light * inside.look.x + spill * inside.look.y);
    return out;
}
