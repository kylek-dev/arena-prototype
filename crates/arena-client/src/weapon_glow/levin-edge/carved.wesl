// Levin Edge set into a weapon's carving (`carved.rs`): the carving is
// white-hot plasma, light green round it, that races out along every crack; a
// thin sheath of it lies over the whole head and shows where it turns away.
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
    let race = cloud(p.here * 38.0 + vec3<f32>(t * 1.3, -t * 1.1, t * 0.8));
    let quiver = 0.93 + 0.07 * sin(t * 31.0) * sin(t * 11.0);
    let surge = pow(0.5 + 0.5 * sin(p.far * 60.0 - t * 11.0 + p.uneven * 8.0), 4.0);
    let line = crack(p.split, 0.15, p.blur) * mix(0.35, 1.0, live) * p.hold * (0.55 + 1.0 * surge);
    let core = clamp(max(p.full * (0.62 + 0.8 * race), line), 0.0, 1.5) * quiver;
    let graze = pow(1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0), 3.0);
    let wisp = smoothstep(0.50, 0.72, race) * smoothstep(0.16, 0.0, p.far);
    let green = vec3<f32>(0.10, 0.95, 0.26);
    pbr.material.base_color = vec4<f32>(p.steel * mix(vec3<f32>(1.0), vec3<f32>(0.36, 0.44, 0.40), inside.extra.z * p.hold) * (1.0 - p.full), 1.0);
    let light = green * core * 1.5 + vec3<f32>(0.80, 1.0, 0.84) * pow(core, 3.0) * 1.7;
    let spill = green * ((p.close * 0.34 + 0.22 * crack(p.split, 0.9, p.blur) * live + wisp * 0.13) * (1.0 - p.full) + graze * 0.55 * p.hold) * quiver;
    var out: FragmentOutput;
    out.color = finish(pbr, currents(p, light) * inside.look.x + spill * inside.look.y);
    return out;
}
