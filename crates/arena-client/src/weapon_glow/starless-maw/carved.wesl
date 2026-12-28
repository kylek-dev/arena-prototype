// Starless Maw set into a weapon's carving (`carved.rs`): the emblem is a hole
// that light falls into. The steel round it goes dark and gray and is drawn
// toward it along the cracks; a thin cold ring of light lies on its brink.
// `extra`: how far the cracks are awake (1 as made), how fast it changes, how
// much of the steel it takes over; the last unused.
import arena_client::weapon_glow::carving::{place, currents, finish, cloud, crack, awake, evened};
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
    let near = smoothstep(0.13, 0.0, p.far);
    let steel = evened(p.steel, p.hold, in.color.w);
    let gray = vec3<f32>(dot(steel, vec3<f32>(0.3, 0.6, 0.1))) * vec3<f32>(0.94, 0.98, 1.06);
    let drained = p.hold * clamp(inside.extra.z * (0.45 + 0.55 * near), 0.0, 1.0);
    let gap = max(p.full, crack(p.split, 0.26, p.blur) * live);
    pbr.material.base_color = vec4<f32>(mix(steel, gray * mix(0.50, 0.13, near), drained) * (1.0 - gap), 1.0);
    pbr.material.metallic *= 1.0 - gap;
    pbr.material.reflectance *= 1.0 - gap;
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 1.0, gap);
    // What falls goes inward, faster the nearer it is.
    let fall = pow(0.5 + 0.5 * sin(sqrt(p.far + 0.002) * 62.0 + t * 5.0 + p.uneven * 14.0), 10.0);
    let thread = smoothstep(0.30, 0.0, abs(p.split - 0.34)) * live * fall;
    let brink = smoothstep(0.10, 0.55, p.groove + p.full) * smoothstep(0.75, 0.35, p.full) * smoothstep(0.02, 0.0, p.far);
    let shimmer = 0.75 + 0.5 * cloud(p.here * 40.0 + vec3<f32>(0.0, t * 0.6, 0.0));
    let cold = vec3<f32>(0.80, 0.86, 1.0);
    let light = cold * brink * shimmer * 3.0 + mix(vec3<f32>(0.42, 0.24, 1.0), cold, fall) * thread * 0.8;
    let spill = vec3<f32>(0.060, 0.045, 0.14) * p.close * shimmer;
    var out: FragmentOutput;
    out.color = finish(pbr, currents(p, light) * inside.look.x + spill * inside.look.y);
    return out;
}
