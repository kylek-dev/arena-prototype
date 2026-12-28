// Crimson Oath set into a weapon's carving (`carved.rs`): the carving brims
// with blood that beats, and it creeps out over the steel along the cracks and
// down from the emblem, near black where it is thick.
// `extra`: how far the cracks are awake (1 as made), how fast it changes, how
// much of the steel it takes over; the last unused.
import arena_client::weapon_glow::carving::{place, currents, finish, cloud, crack, awake, raised};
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
    let slow = cloud(p.here * 36.0 + vec3<f32>(0.0, t * 0.12, t * 0.06));
    // Two beats and a rest.
    let beat = fract(t * 0.55);
    let pulse = exp(-beat * 7.0) + 0.65 * exp(-max(beat - 0.26, 0.0) * 8.0) * step(0.26, beat);
    let run = smoothstep(0.55, 0.63, cloud(p.here * vec3<f32>(62.0, 9.0, 62.0) + vec3<f32>(0.0, t * 0.10, 0.0)) + 0.06 - p.far * 1.7) * (1.0 - p.full);
    let net = crack(p.split, 0.42, p.blur) * live;
    let blood = clamp(max(max(p.full, run), smoothstep(0.15, 0.6, net)), 0.0, 1.0);
    pbr.N = raised(in, pbr.N, blood * 0.0016 * inside.look.z);
    let dull = mix(vec3<f32>(1.0), vec3<f32>(0.34, 0.29, 0.30), inside.extra.z);
    pbr.material.base_color = vec4<f32>(mix(p.steel * dull, vec3<f32>(0.022, 0.0008, 0.001), blood), 1.0);
    pbr.material.metallic *= 1.0 - blood;
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.10, blood);
    let red = vec3<f32>(1.0, 0.030, 0.022);
    let hot = vec3<f32>(1.0, 0.20, 0.11);
    let glow = p.full * (0.50 + 0.85 * slow) * (0.75 + 0.75 * pulse);
    let light = mix(red, hot, clamp(glow - 0.45, 0.0, 1.0)) * glow * 1.7 + red * (crack(p.split, 0.12, p.blur) * live * (0.35 + 0.8 * pulse) + run * 0.018);
    let spill = red * 0.10 * p.close * (0.6 + 0.8 * pulse);
    var out: FragmentOutput;
    out.color = finish(pbr, currents(p, light) * inside.look.x + spill * inside.look.y);
    return out;
}
