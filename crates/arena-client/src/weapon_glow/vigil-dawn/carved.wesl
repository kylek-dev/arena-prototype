// Vigil Dawn set into a weapon's carving (`carved.rs`): old gilding, scorched
// and torn, over a head full of white-gold light that breaks out through the
// carving and every crack, and swells slowly.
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
    let fine = cloud(p.here * 130.0);
    let scorch = smoothstep(0.40, 0.56, cloud(p.here * 24.0) * 0.75 + fine * 0.25);
    let gold = vec3<f32>(0.46, 0.255, 0.070) * (0.40 + 0.8 * fine) * (0.45 + 1.2 * dot(p.steel, vec3<f32>(0.333)));
    let leaf = p.hold * clamp(inside.extra.z, 0.0, 1.0) * (1.0 - scorch * 0.88);
    pbr.material.base_color = vec4<f32>(mix(p.steel * mix(vec3<f32>(1.0), vec3<f32>(0.16, 0.12, 0.09), p.hold), gold, leaf) * (1.0 - p.full), 1.0);
    pbr.material.metallic = mix(pbr.material.metallic, 0.95, leaf);
    pbr.material.perceptual_roughness = mix(mix(pbr.material.perceptual_roughness, 0.8, p.hold), 0.36, leaf);
    let swell = 0.78 + 0.30 * sin(t * 0.9 - p.far * 14.0);
    let drift = cloud(p.here * 40.0 + vec3<f32>(0.0, -t * 0.14, t * 0.08));
    let line = crack(p.split, 0.17, p.blur) * live;
    let core = max(p.full * (0.75 + 0.55 * drift), line * (0.55 + 0.6 * drift)) * swell;
    let light = vec3<f32>(1.55, 0.78, 0.16) * core + vec3<f32>(1.9, 1.65, 1.10) * pow(core, 3.0);
    let spill = vec3<f32>(0.24, 0.105, 0.016) * (p.close + 0.55 * crack(p.split, 0.95, p.blur) * live) * swell;
    var out: FragmentOutput;
    out.color = finish(pbr, currents(p, light) * inside.look.x + spill * inside.look.y);
    return out;
}
