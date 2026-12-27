// Levin Edge: the blade (ADR 0200, `blade.rs`), steel under a sheath of
// plasma, as Bevy's own material, lit by the scene. White-hot down its middle,
// arcs that run over it to the point, and a rim of light where it turns from
// the eye. The colours and speeds are `coat.plasma` in visuals.toml. Data
// painting: R height, G a net of thin arcs, B wisps.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct Inside {
    // How bright the light in it, how bright the rim, how high the relief,
    // how much of the steel the plasma covers.
    look: vec4<f32>,
    extra: vec4<f32>,
    // w: the core's brightness; the wisps' speed; the arcs' thickness.
    core: vec4<f32>,
    mid: vec4<f32>,
    outer: vec4<f32>,
    envelope: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

const TEXELS: vec2<f32> = vec2<f32>(384.0, 1200.0);

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    var pbr = pbr_input_from_standard_material(in, is_front);
    let round = normalize(in.world_normal);
    let face = cross(dx, dy);
    let flat_way = face * sign(dot(face, round)) / max(length(face), 1e-12);
    let normal = normalize(mix(round, flat_way, 0.75));

    let t = globals.time * inside.mid.w;
    let art = textureSampleGrad(base_color_texture, base_color_sampler, in.uv, ux, uy).rgb;
    let height = textureSampleGrad(emissive_texture, emissive_sampler, in.uv, ux, uy).r;
    // Two runs of the same matter up the blade, one faster.
    let slow = textureSampleGrad(emissive_texture, emissive_sampler, in.uv - vec2<f32>(0.0, t * 0.35), ux, uy).b;
    let fast = textureSampleGrad(emissive_texture, emissive_sampler, vec2<f32>(1.0 - in.uv.x, in.uv.y * 0.7 - t * 0.9), ux, uy).b;
    // The net jumps from place to place: its own light, a few times a second.
    let beat = floor(globals.time * 13.0) % 64.0;
    let hop = fract(vec2<f32>(beat * 0.618, beat * 0.377));
    let net = textureSampleGrad(emissive_texture, emissive_sampler,
        vec2<f32>(in.uv.x + (hop.x - 0.5) * 0.2, in.uv.y + hop.y), ux, uy).g;

    let along = in.uv_b.x;
    let side = abs(in.uv_b.y);
    pbr.N = normal;
    pbr.material.base_color = vec4<f32>(art, 1.0);
    pbr.material.metallic = 0.9;
    pbr.material.perceptual_roughness = clamp(0.42 - 0.2 * (height - 0.5) * inside.look.z, 0.25, 0.7);
    let lit = lit_by_scene(pbr);

    // It comes up out of the guard and closes at the point.
    let held = smoothstep(0.0, 0.07, along);
    // White in the middle, uneven like something that burns.
    let wide = (0.08 + 0.14 * fast * slow + 0.05 * slow) * mix(1.0, 1.5, along);
    let white = exp(-pow(side / wide, 2.0) * 1.4);
    let blue = exp(-pow(side / (wide * 2.6), 2.0));
    let charge = smoothstep(0.35, 0.85, fast * 0.6 + slow * 0.5);
    let arc = net * smoothstep(0.35, 0.75, slow) * (1.0 - 0.5 * side);
    let turned = pow(1.0 - clamp(abs(dot(round, pbr.V)), 0.0, 1.0), 3.0);
    let rim = (turned * 0.45 + 0.7 * smoothstep(0.78, 1.0, side)) * (0.45 + 0.8 * charge);
    let light = inside.core.rgb * inside.core.w * (white * (0.75 + 0.5 * charge) + 0.7 * pow(arc, 3.0))
        // All of the steel burns, in wisps: `depth` is how much.
        + inside.mid.rgb * (0.62 + 0.5 * charge) * inside.look.w
        + inside.core.rgb * (0.05 + 0.13 * charge * charge) * inside.look.w
        + inside.mid.rgb * (blue * (0.4 + 0.4 * charge) + arc * 0.7 + rim * 0.9 * inside.look.y)
        + inside.outer.rgb * (0.25 + 0.5 * charge) * 0.4;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light * held * inside.look.x, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
