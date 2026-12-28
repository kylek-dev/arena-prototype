// Cinder Fissure set into a weapon's carving (`carved.rs`): the head is plates
// of black basalt that stand apart, and lava creeps wide and deep between them
// and in the carving, skinned over in places.
// `extra`: how far the cracks are awake (1 as made), how fast it changes, how
// much of the steel it takes over; the last unused.
import arena_client::weapon_glow::carving::{place, finish, cloud, crack, awake, raised};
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
    let taken = clamp(inside.extra.z, 0.0, 1.0) * p.hold;
    let rock = cloud(p.here * 60.0) * 0.6 + cloud(p.here * 190.0) * 0.4;
    let plates = smoothstep(0.12, 0.7, p.split);
    pbr.N = raised(in, pbr.N, (plates * 0.0035 + rock * 0.0012) * inside.look.z * p.hold * (1.0 - p.full));
    let stone = vec3<f32>(0.013, 0.0125, 0.0135) * (0.25 + 1.7 * rock);
    pbr.material.base_color = vec4<f32>(mix(p.steel, stone, taken * 0.92) * (1.0 - p.full), 1.0);
    pbr.material.metallic *= 1.0 - 0.95 * taken;
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.70, p.hold);
    // The melt creeps; its skin tears and closes again.
    let creep = cloud(p.here * 30.0 + vec3<f32>(0.0, -t * 0.16, t * 0.05));
    let skin = smoothstep(0.42, 0.60, cloud(p.here * 64.0 + creep * 2.5 + vec3<f32>(t * 0.10, 0.0, 0.0)));
    let wide = 0.30 + 0.35 * p.uneven;
    let river = crack(p.split, wide, p.blur) * mix(0.35, 1.0, live) * p.hold;
    let heat = max(p.full * 0.95, river) * mix(1.05, 0.34, skin);
    let light = vec3<f32>(2.5 * heat * heat + 0.2 * heat, 0.95 * pow(heat, 3.4), 0.10 * pow(heat, 7.0));
    let spill = vec3<f32>(0.13, 0.013, 0.001) * (p.close + 0.75 * crack(p.split, 1.0, p.blur) * live) * (0.5 + rock);
    var out: FragmentOutput;
    out.color = finish(pbr, light * inside.look.x + spill * inside.look.y);
    return out;
}
