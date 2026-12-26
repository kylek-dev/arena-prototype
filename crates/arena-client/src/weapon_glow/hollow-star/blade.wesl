// Hollow Star: the blade (ADR 0200, `blade.rs`), dark iron split along a
// crooked line, starlight standing deep in the gap. Data painting: R height;
// G how far from the gap's wall (0.5 on it, more inside); B the starlight,
// soft clouds below 0.5 and stars above. extra.x: how much wider the gap is
// than painted, 0 to 0.8 (of 130 texels).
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
const GOLD: vec3<f32> = vec3<f32>(1.0, 0.56, 0.13);
const PALE: vec3<f32> = vec3<f32>(1.0, 0.84, 0.52);
const EMBER: vec3<f32> = vec3<f32>(0.62, 0.20, 0.05);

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

    let along_blade = in.uv_b.x;
    // It closes toward the point and just at the guard.
    let bell = smoothstep(0.0, 0.3, along_blade) * smoothstep(1.0, 0.6, along_blade);
    let wider = inside.extra.x * (0.08 + 0.92 * bell) * (0.8 + 0.2 * sin(in.uv.y * 23.0) * sin(in.uv.y * 9.0 + 1.0))
        - 0.4 * smoothstep(0.88, 1.0, along_blade);
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let top = textureSampleGrad(emissive_texture, emissive_sampler, in.uv, ux, uy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, in.uv, ux, uy).rgb;
    let wall = top.g * 2.0 - 1.0 + wider;
    // A texel is a 130th of it.
    // Never so soft that from afar it is all gap.
    let soft = clamp(texel / 130.0, 0.01, 0.2);
    let gap = smoothstep(-soft, soft, wall);

    // The iron's own relief; from afar it is smooth.
    let hop = 1.5 / TEXELS;
    let left = textureSampleGrad(emissive_texture, emissive_sampler, in.uv - vec2<f32>(hop.x, 0.0), ux, uy);
    let right = textureSampleGrad(emissive_texture, emissive_sampler, in.uv + vec2<f32>(hop.x, 0.0), ux, uy);
    let down = textureSampleGrad(emissive_texture, emissive_sampler, in.uv - vec2<f32>(0.0, hop.y), ux, uy);
    let up = textureSampleGrad(emissive_texture, emissive_sampler, in.uv + vec2<f32>(0.0, hop.y), ux, uy);
    let h = vec2<f32>(right.r - left.r, up.r - down.r);
    let to_gap_flat = vec2<f32>(right.g - left.g, up.g - down.g);
    let to_gap = (a * to_gap_flat.x + b * to_gap_flat.y) / max(length(to_gap_flat), 1e-3);
    let relief = (a * h.x + b * h.y) * inside.look.z * near;
    pbr.N = normalize(normal - relief * 1.8);

    // Down in the gap: first the walls of the iron, then the light, in three
    // depths that shift apart as the blade turns.
    let ray = -pbr.V;
    let slide = vec2<f32>(dot(ray, a), dot(ray, b)) / max(-dot(ray, normal), 0.35)
        * vec2<f32>(1.0, TEXELS.x / TEXELS.y) * inside.look.w;
    let at_wall = textureSampleGrad(emissive_texture, emissive_sampler, in.uv + slide * 0.07, ux, uy);
    let wall_art = textureSampleGrad(base_color_texture, base_color_sampler, in.uv + slide * 0.07 + vec2<f32>(0.11, 0.0), ux, uy).rgb;
    let behind = smoothstep(-0.02, 0.05, at_wall.g * 2.0 - 1.0 + wider);
    let t = globals.time;
    let drift = vec2<f32>(0.0, t * 0.004);
    let first = textureSampleGrad(emissive_texture, emissive_sampler, in.uv + slide * 0.16 + drift, ux, uy).b;
    let second = textureSampleGrad(emissive_texture, emissive_sampler, in.uv * 1.0 + slide * 0.34 + vec2<f32>(0.27, 0.41) - drift * 1.7, ux, uy).b;
    let third = textureSampleGrad(emissive_texture, emissive_sampler, vec2<f32>(1.0 - in.uv.x, in.uv.y) + slide * vec2<f32>(-0.6, 0.6) + vec2<f32>(-0.1, 0.7), ux, uy).b;
    // It surges and sinks, slowly, never everywhere alike.
    let place = in.uv.y * 6.0;
    let surge = 0.62 + 0.28 * sin(t * 0.9 + place) * sin(t * 0.37 - place * 0.6 + 1.0) + 0.16 * sin(t * 1.9 - place * 1.7);
    let deep = smoothstep(0.0, 0.35, wall);
    let cloud = min(first, 0.5) * 0.8 + min(second, 0.5) * 0.8 + min(third, 0.5) * 0.6;
    let stars = pow(max(first - 0.5, 0.0) * 2.0, 1.5) * 14.0 + pow(max(second - 0.5, 0.0) * 2.0, 1.5) * 8.0
        + pow(max(third - 0.5, 0.0) * 2.0, 1.5) * 3.5;
    let starlight = (mix(EMBER, GOLD, deep) * (0.02 + 0.16 * cloud * cloud) + PALE * (pow(cloud, 5.0) * 0.8 * deep + 1.7 * (0.16 + 1.2 * cloud * cloud) * smoothstep(0.12, 0.75, wall))) * (0.35 + 1.2 * surge)
        + mix(GOLD, vec3<f32>(1.0, 0.97, 0.9), 0.88) * stars * (0.6 + 0.6 * surge);
    let lit_wall = wall_art * GOLD * 7.0 * (0.4 + surge) + GOLD * 0.12;
    let within = mix(lit_wall, starlight, behind);

    // Its light on the broken faces beside it: what looks toward it is lit.
    let off = max(-wall, 0.0) + 2.0 * smoothstep(0.12, 0.02, top.g);
    let facing = clamp(0.32 - dot(relief, to_gap) * 5.0, 0.0, 1.6);
    let spill = exp(-off * 5.0) * facing * (0.35 + 0.95 * surge);
    let thin = 0.014 + soft;
    let lip = min(0.05 / thin, 1.0) * smoothstep(0.02, 0.12, top.g) * exp(-(wall / thin) * (wall / thin)) * (0.5 + 0.8 * surge);

    pbr.material.base_color = vec4<f32>(art * 0.36, 1.0);
    pbr.material.metallic = 0.4;
    pbr.material.perceptual_roughness = 0.68;
    let lit = apply_pbr_lighting(pbr);
    let side = abs(in.uv_b.y);
    let light = (art * 3.0 + 0.05) * mix(EMBER, GOLD, exp(-off * 6.0)) * spill * 3.4 * inside.look.x
        + mix(GOLD, PALE, 0.2) * lip * 1.5 * inside.look.x
        + EMBER * smoothstep(0.88, 1.0, side) * 0.12 * inside.look.y;

    var out: FragmentOutput;
    out.color = vec4<f32>(mix(lit.rgb + light, within * inside.look.x + mix(GOLD, PALE, 0.2) * lip * 0.9 * inside.look.x, gap), 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
