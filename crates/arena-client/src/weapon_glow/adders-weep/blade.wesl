// Adder's Weep: the blade (ADR 0200, `blade.rs`): black steel eaten by acid,
// bare; the slime on it is geometry (`coil.wesl`). Color painting: the steel.
// Data painting: R height, G where a little acid still sits, B how deep it is
// eaten.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct Inside {
    // How bright the light in it, how bright the edges, how high the relief,
    // how deep it looks.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// The strip, in texels.
const TEXELS: vec2<f32> = vec2<f32>(768.0, 2400.0);

// The strip at `uv`; a longer blade does not have it twice alike: past its
// end it goes on turned over and from another place.
fn strip(which: texture_2d<f32>, how: sampler, uv: vec2<f32>, ux: vec2<f32>, uy: vec2<f32>, turned: f32) -> vec4<f32> {
    let one = textureSampleGrad(which, how, uv, ux, uy);
    let flip = vec2<f32>(-1.0, 1.0);
    let two = textureSampleGrad(which, how, vec2<f32>(1.0 - uv.x, uv.y + 0.37), ux * flip, uy * flip);
    return mix(one, two, turned);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    var pbr = pbr_input_from_standard_material(in, is_front);
    // The blade's own faces, so that its ridge and bevels still part the light.
    let round = normalize(in.world_normal);
    let face = cross(dx, dy);
    let flat_way = face * sign(dot(face, round)) / max(length(face), 1e-12);
    let normal = normalize(mix(round, flat_way, 0.75));
    // The strip's own ways over the surface: a step of 1 across and along.
    let r1 = cross(dy, normal);
    let r2 = cross(normal, dx);
    let area = dot(dx, r1);
    let across = (ux.x * r1 + uy.x * r2) / select(area, 1e-12, abs(area) < 1e-12);
    let along = (ux.y * r1 + uy.y * r2) / select(area, 1e-12, abs(area) < 1e-12);
    let a = across / max(length(across), 1e-6);
    let b = along / max(length(along), 1e-6);

    let turned = smoothstep(0.93, 1.03, abs(in.uv.y));
    let top = strip(emissive_texture, emissive_sampler, in.uv, ux, uy, turned);
    let art = strip(base_color_texture, base_color_sampler, in.uv, ux, uy, turned).rgb;
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let step = 1.5 / TEXELS;
    let sx = vec2<f32>(step.x, 0.0);
    let sy = vec2<f32>(0.0, step.y);
    let h = vec2<f32>(
        strip(emissive_texture, emissive_sampler, in.uv + sx, ux, uy, turned).r
            - strip(emissive_texture, emissive_sampler, in.uv - sx, ux, uy, turned).r,
        strip(emissive_texture, emissive_sampler, in.uv + sy, ux, uy, turned).r
            - strip(emissive_texture, emissive_sampler, in.uv - sy, ux, uy, turned).r,
    );
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 1.5 * inside.look.z * near);
    let eaten = top.b;
    pbr.material.base_color = vec4<f32>(art * vec3<f32>(0.84, 0.94, 1.08) * (1.0 - 0.80 * eaten), 1.0);
    pbr.material.metallic = 0.96;
    pbr.material.perceptual_roughness = mix(0.40, 0.90, eaten);
    pbr.specular_occlusion = 1.0 - 0.9 * eaten;
    pbr.diffuse_occlusion = vec3<f32>(1.0 - 0.75 * eaten);
    var lit = lit_by_scene(pbr);
    // A flat that catches the sun shines, but stays dark steel.
    let strong = max(lit.r, max(lit.g, lit.b));
    lit = vec4<f32>(lit.rgb * select(1.0, (0.34 + (strong - 0.34) * 0.10) / max(strong, 0.34), strong > 0.34), lit.a);
    // Acid that still sits on rims and in pits: thin, so lime.
    let breath = 0.8 + 0.2 * sin(globals.time * 0.7 + in.uv.y * 19.0);
    let light = vec3<f32>(0.24, 0.42, 0.03) * top.g * breath * 0.55 * inside.look.x;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb * (1.0 - 0.6 * top.g) + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
