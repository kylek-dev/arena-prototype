// Rime Whisper set into a weapon's carving (`carved.rs`): black ice over the
// whole head, split by old white cracks, with dry snow packed on all that looks
// up; the carving holds paler ice. Hardly any light of its own.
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
    let clouded = smoothstep(0.40, 0.72, cloud(p.here * 21.0 - pbr.V * 0.25));
    let fine = cloud(p.here * 180.0);
    let up = in.world_normal.y;
    // No snow on a whole weapon's foot: it lay on its edge as a white ring.
    let bare = select(1.0, smoothstep(0.235, 0.17, p.far), in.color.w < 0.0);
    let snow = smoothstep(0.30, 0.58, up + (cloud(p.here * 30.0) - 0.5) * 0.9 + (fine - 0.5) * 0.35) * (1.0 - 0.6 * p.full) * p.hold * bare;
    let line = crack(p.split, 0.16, p.blur) * mix(0.30, 1.0, live) * p.hold;
    let haze = crack(p.split, 0.75, p.blur) * mix(0.2, 0.8, live);
    let iced = clamp(inside.extra.z, 0.0, 1.0) * p.hold;
    let ice = p.steel * vec3<f32>(0.055, 0.085, 0.115) + vec3<f32>(0.020, 0.034, 0.050) * clouded + vec3<f32>(0.30, 0.39, 0.46) * line + vec3<f32>(0.045, 0.07, 0.095) * haze;
    let pale = vec3<f32>(0.26, 0.36, 0.44) * (0.6 + 0.6 * clouded);
    pbr.N = raised(in, pbr.N, snow * (0.7 + 0.5 * fine) * 0.0032 * inside.look.z);
    pbr.material.base_color = vec4<f32>(mix(mix(mix(p.steel, ice, iced), pale, p.full), vec3<f32>(0.58, 0.68, 0.80) * (0.75 + 0.3 * fine), snow), 1.0);
    pbr.material.metallic *= (1.0 - iced) * (1.0 - snow);
    pbr.material.perceptual_roughness = mix(mix(pbr.material.perceptual_roughness, 0.13, p.hold), 0.95, snow);
    let breath = 0.8 + 0.2 * sin(t * 0.5);
    let light = vec3<f32>(0.30, 0.52, 0.76) * (p.full * (0.55 + 0.6 * clouded) + line * 0.16) * breath * (1.0 - snow);
    let spill = vec3<f32>(0.020, 0.048, 0.085) * p.close * breath;
    var out: FragmentOutput;
    out.color = finish(pbr, light * inside.look.x + spill * inside.look.y);
    return out;
}
