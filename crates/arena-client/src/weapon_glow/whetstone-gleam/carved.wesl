// Whetstone Gleam set into a weapon's carving (`carved.rs`): the head is
// ground bare, scored by the stone, with the carving polished bright; now and
// then a hard glint runs over it. No other light of its own.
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
    // Scores all one way, each its own depth.
    let score = cloud(p.here * vec3<f32>(24.0, 330.0, 24.0));
    let oil = p.hold * smoothstep(0.55, 0.72, cloud(p.here * 15.0));
    let ground = p.hold * clamp(inside.extra.z, 0.0, 1.0) * smoothstep(0.30, 0.52, cloud(p.here * 27.0) + 0.18) * (1.0 - oil * 0.6);
    let bare = vec3<f32>(0.27, 0.275, 0.285) * (0.40 + 1.1 * score);
    pbr.material.base_color = vec4<f32>(mix(p.steel * (mix(1.0, 0.62, p.hold) - 0.25 * oil), bare, max(ground * 0.75, p.full)), 1.0);
    pbr.material.metallic = mix(pbr.material.metallic, 0.92, max(ground, p.full));
    pbr.material.perceptual_roughness = mix(mix(pbr.material.perceptual_roughness, 0.18, oil), 0.30 + 0.22 * score, max(ground, p.full));
    pbr.N = normalize(pbr.N + vec3<f32>(0.0, (score - 0.5) * 0.22 * ground, 0.0));
    let way = dot(p.here, normalize(vec3<f32>(0.5, 1.0, 0.6)));
    let head = fract(t * 0.24) * 1.6 - 0.15;
    let glint = exp(-pow((way - head) * 55.0, 2.0)) + 0.22 * exp(-pow((way - head + 0.035) * 26.0, 2.0));
    let steady = p.full * (0.34 + 0.25 * score);
    let light = vec3<f32>(1.0, 0.97, 0.90) * (glint * (p.full * 2.4 + ground * score * 0.95 + crack(p.split, 0.10, p.blur) * live * 0.8) + steady);
    let spill = vec3<f32>(0.0);
    var out: FragmentOutput;
    out.color = finish(pbr, currents(p, light) * inside.look.x + spill * inside.look.y);
    return out;
}
