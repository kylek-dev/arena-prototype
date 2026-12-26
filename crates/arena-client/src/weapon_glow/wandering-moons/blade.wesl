// Wandering Moons: the blade (ADR 0200, `blade.rs`), a painted strip as Bevy's own
// material, lit by the scene. Colour painting: what it is made of. Data
// painting: R height, G where light comes out of the depths, B how much it is
// crust on top rather than what lies under it.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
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
// How deep the light lies under the surface, in strip widths.
const DEEP: f32 = 0.05;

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

    let top = textureSampleGrad(emissive_texture, emissive_sampler, in.uv, ux, uy);
    // Where the eye's ray, bent by what it goes through, meets what lies deep.
    let ray = refract(-pbr.V, normal, 1.0 / 1.4);
    let slide = vec2<f32>(dot(ray, a), dot(ray, b)) / max(-dot(ray, normal), 0.35);
    let under = in.uv + slide * vec2<f32>(1.0, TEXELS.x / TEXELS.y) * DEEP * inside.look.w * (1.0 - top.b);
    let low = textureSampleGrad(emissive_texture, emissive_sampler, under, ux, uy);
    let art_top = textureSampleGrad(base_color_texture, base_color_sampler, in.uv, ux, uy).rgb;
    let art_low = textureSampleGrad(base_color_texture, base_color_sampler, under, ux, uy).rgb;
    let crust = top.b;
    let art = mix(art_low, art_top, clamp(0.35 + crust, 0.0, 1.0));

    // The painting's own relief; from afar it is smooth.
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let step = 1.5 / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, in.uv + vec2<f32>(step.x, 0.0), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, in.uv - vec2<f32>(step.x, 0.0), ux, uy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, in.uv + vec2<f32>(0.0, step.y), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, in.uv - vec2<f32>(0.0, step.y), ux, uy).r,
    );
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 1.6 * inside.look.z * near);

    let glow = low.g * (1.0 - 0.75 * crust);
    pbr.material.base_color = vec4<f32>(art, 1.0);
    pbr.material.metallic = 0.4 * (1.0 - crust);
    pbr.material.perceptual_roughness = mix(0.4, 0.85, crust);
    let lit = apply_pbr_lighting(pbr);
    // Where across the blade: 0 its middle, 1 its edge. in.uv_b.x: 0 the
    // guard, 1 the point.
    let side = abs(in.uv_b.y);
    let breath = 0.85 + 0.15 * sin(globals.time * 0.8 + in.uv.y * 9.0);
    let light = art_low * glow * 2.4 * breath * inside.look.x
        + art_low * smoothstep(0.82, 1.0, side) * inside.look.y;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
