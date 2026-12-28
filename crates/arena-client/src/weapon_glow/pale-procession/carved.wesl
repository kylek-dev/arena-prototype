// Pale Procession set into a weapon's carving (`carved.rs`): the head has gone
// to old bone, cracked and brown in its hollows, and a dead green light passes
// slowly up through the carving and the cracks.
// `extra`: how far the cracks are awake (1 as made), how fast it changes, how
// much of the steel it takes over; the last unused.
import arena_client::weapon_glow::carving::{place, currents, finish, cloud, crack, awake};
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
    let grain = cloud(p.here * vec3<f32>(120.0, 34.0, 120.0));
    let stain = cloud(p.here * 19.0);
    let bone = mix(vec3<f32>(0.200, 0.180, 0.128), vec3<f32>(0.060, 0.047, 0.029), smoothstep(0.42, 0.68, stain)) * (0.62 + 0.6 * grain);
    let hollow = max(p.full, max(p.groove, crack(p.split, 0.30, p.blur)) * p.hold);
    let turned = clamp(inside.extra.z, 0.0, 1.0) * p.hold;
    pbr.material.base_color = vec4<f32>(mix(p.steel, bone, turned * 0.93) * (1.0 - 0.92 * hollow), 1.0);
    pbr.material.metallic *= 1.0 - turned;
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.74, turned);
    // One after another they go by, from below.
    let wave = pow(0.5 + 0.5 * sin(p.here.y * 19.0 - t * 1.5 + (p.uneven - 0.5) * 3.0), 3.0);
    let drift = cloud(p.here * 44.0 - vec3<f32>(0.0, t * 0.35, 0.0));
    let vein = crack(p.split, 0.17, p.blur) * live;
    let dead = mix(vec3<f32>(0.16, 0.72, 0.34), vec3<f32>(0.70, 1.15, 0.76), smoothstep(0.4, 1.0, wave * (0.5 + drift)));
    let light = dead * (p.full * (0.75 + 0.8 * drift + 0.9 * wave) + vein * (0.22 + 1.1 * wave));
    let spill = vec3<f32>(0.045, 0.18, 0.085) * (p.close + 0.5 * crack(p.split, 0.9, p.blur) * live * wave) * (0.5 + wave);
    var out: FragmentOutput;
    out.color = finish(pbr, currents(p, light) * inside.look.x + spill * inside.look.y);
    return out;
}
