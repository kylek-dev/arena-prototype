// Scrivened Steel set into a weapon's carving (`carved.rs`): blackened steel;
// the emblem and thin cuts across the head light up in turn, as if a hot pen
// went along them, cool from white to red and lie dead till it comes again.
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
    // When the pen is here: it wanders over the head and is never twice at once.
    let order = cloud(p.here * 7.0) * 1.7 + p.here.y * 1.1;
    let since = fract(t * 0.13 - order);
    let heat = exp(-since * 5.5) * smoothstep(0.0, 0.015, since);
    let afar = 0.20 + 0.10 * p.uneven;
    let cut = crack(p.split, 0.12, p.blur) * live;
    let deep = max(p.full, cut);
    let hot = max(heat, afar * p.full);
    pbr.material.base_color = vec4<f32>(p.steel * mix(vec3<f32>(1.0), vec3<f32>(0.20, 0.195, 0.20), inside.extra.z * p.hold) * (1.0 - 0.9 * deep), 1.0);
    let ink = vec3<f32>(0.62, 0.05, 0.006) * pow(smoothstep(0.02, 0.42, hot), 1.5)
        + vec3<f32>(1.9, 0.58, 0.06) * smoothstep(0.28, 0.72, hot)
        + vec3<f32>(1.9, 1.6, 1.05) * smoothstep(0.72, 0.97, hot);
    let light = ink * deep;
    let spill = vec3<f32>(0.42, 0.13, 0.02) * (p.close * 0.8 + 0.6 * crack(p.split, 0.8, p.blur) * live) * heat * (1.0 - deep) + vec3<f32>(0.05, 0.012, 0.001) * p.close;
    var out: FragmentOutput;
    out.color = finish(pbr, currents(p, light) * inside.look.x + spill * inside.look.y);
    return out;
}
