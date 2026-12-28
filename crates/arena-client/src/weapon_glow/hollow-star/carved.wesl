// Hollow Star set into a weapon's carving (`carved.rs`): black iron come
// apart; the carving and the cracks are gaps with nothing behind them but
// starlight, and their rims are lined with gold.
// `extra`: how far the cracks are awake (1 as made), how fast it changes, how
// much of the steel it takes over; the last unused.
import arena_client::weapon_glow::carving::{place, finish, cloud, chance, awake};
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
    let wide = 0.36 * mix(0.35, 1.0, live);
    let gap = max(p.full, smoothstep(wide, wide * 0.55, p.split) * step(0.02, live));
    let dark = mix(vec3<f32>(1.0), vec3<f32>(0.26, 0.255, 0.25), inside.extra.z * p.hold);
    pbr.material.base_color = vec4<f32>(p.steel * dark * (1.0 - gap), 1.0);
    pbr.material.metallic *= 1.0 - gap;
    pbr.material.reflectance *= 1.0 - gap;
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 1.0, gap);
    // Stars, at most one a cell, each on its own clock.
    var stars = 0.0;
    for (var k = 0; k < 2; k++) {
        let q = p.here * (95.0 + 90.0 * f32(k)) - pbr.V * 1.3 + 17.0 * f32(k);
        let cell = floor(q);
        let own = chance(cell);
        let at = 0.3 + 0.4 * vec3<f32>(chance(cell + 11.3), chance(cell + 27.1), chance(cell + 41.7));
        stars += step(0.42, own) * smoothstep(0.24, 0.05, length(fract(q) - at)) * (0.55 + 0.45 * sin(t * (0.8 + 3.0 * own) + own * 40.0));
    }
    let nebula = smoothstep(0.42, 0.75, cloud(p.here * 26.0 - pbr.V * 0.6 + vec3<f32>(0.0, t * 0.05, 0.0)));
    let brim = p.groove * smoothstep(0.03, 0.0, p.far) + smoothstep(0.20, 0.0, abs(p.split - wide)) * live * (1.0 - p.full) * 0.45;
    let light = (vec3<f32>(1.0, 0.90, 0.72) * stars * 5.0 + vec3<f32>(0.42, 0.17, 0.035) * nebula * 0.75) * gap
        + vec3<f32>(1.0, 0.50, 0.11) * brim * (0.65 + 0.6 * p.uneven) * 1.5;
    let spill = vec3<f32>(0.20, 0.095, 0.02) * p.close;
    var out: FragmentOutput;
    out.color = finish(pbr, light * inside.look.x + spill * inside.look.y);
    return out;
}
