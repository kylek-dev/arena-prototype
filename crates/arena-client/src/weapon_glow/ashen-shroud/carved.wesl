// Ashen Shroud set into a weapon's carving (`carved.rs`): the head is burnt to
// charcoal with ash white on it; the fire is nearly out, and wakes for a while
// deep in the carving and in the cracks, never everywhere at once.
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
    let grain = cloud(p.here * 170.0);
    let broad = cloud(p.here * 22.0);
    let burnt = p.hold * clamp(inside.extra.z * (0.62 + 0.5 * broad), 0.0, 1.0);
    let ash = smoothstep(0.34, 0.86, cloud(p.here * 60.0) * 0.6 + grain * 0.4 + 0.05 * smoothstep(0.3, 0.9, p.split)) * (1.0 - p.full);
    let coal = vec3<f32>(dot(p.steel, vec3<f32>(0.333))) * vec3<f32>(0.11, 0.107, 0.105) * (0.4 + 0.9 * grain);
    let deep = crack(p.split, 0.22, p.blur) * p.hold;
    pbr.material.base_color = vec4<f32>(mix(mix(p.steel, coal, burnt), vec3<f32>(0.17, 0.168, 0.162) * (0.5 + 0.7 * grain), ash * burnt * 0.55) * (1.0 - 0.85 * max(p.full, deep)), 1.0);
    pbr.material.metallic *= 1.0 - 0.9 * burnt;
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.95, burnt);
    let breath = smoothstep(0.40, 0.66, cloud(p.here * 12.0 + vec3<f32>(0.0, t * 0.16, t * 0.11)));
    let coals = cloud(p.here * 90.0 + vec3<f32>(0.0, t * 0.2, 0.0));
    let heat = max(p.full * (0.62 + 0.75 * breath) * (0.35 + coals), deep * live * breath * 0.95);
    let light = vec3<f32>(2.1 * heat * heat + 0.18 * heat, 0.62 * pow(heat, 3.2), 0.07 * pow(heat, 6.0));
    let spill = vec3<f32>(0.20, 0.022, 0.002) * (p.close + 0.5 * crack(p.split, 0.8, p.blur) * live) * breath;
    var out: FragmentOutput;
    out.color = finish(pbr, light * inside.look.x + spill * inside.look.y);
    return out;
}
