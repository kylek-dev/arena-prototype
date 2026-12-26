// Hollow Star: the blade (ADR 0200, `blade.rs`), dark iron split along a
// crooked line, starlight standing deep in the gap. Data painting: R height;
// G how far from the gap's wall (0.5 on it, more inside). extra.x: how
// much wider the gap is than painted at its widest place, in 200 texels.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_world_from_local,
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

// How many of its widths the strip is long, as it lies on the blade.
const TALL: f32 = 5.94;

fn rand4(c: vec2<f32>, layer: f32) -> vec4<f32> {
    var v = vec4<u32>(vec4<i32>(vec4<f32>(c, layer, c.x + c.y)) + 4096) * 1664525u + 1013904223u;
    v += v.yzxy * v.wxyz;
    v ^= v >> vec4<u32>(16u);
    v += v.yzxy * v.wxyz;
    return vec4<f32>(v & vec4<u32>(0xffffu)) / 65535.0;
}

// Stars, at most one a cell, each with its own place, size and clock.
fn points(p: vec2<f32>, cells: f32, layer: f32, crowd: f32, grain: f32) -> f32 {
    let g = p * cells;
    let r = rand4(floor(g), layer);
    let away = length(fract(g) - 0.5 - (r.xy - 0.5) * 0.6);
    let size = mix(0.045, 0.15, r.z * r.z * r.z);
    // Never smaller than the screen can show; then fainter instead.
    let seen = max(size, grain * cells * 0.6);
    let there = smoothstep(r.w - 0.06, r.w + 0.06, crowd);
    let twinkle = 0.7 + 0.3 * sin(globals.time * (1.2 + 2.6 * r.x) + r.y * 40.0);
    let core = exp(-(away / seen) * (away / seen)) * (size / seen) * (size / seen);
    let halo = 0.05 * exp(-away * 9.0) * smoothstep(0.5, 0.3, away) * r.z;
    return (core + halo) * (0.35 + 0.65 * r.z) * there * twinkle;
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

    let along_blade = in.uv_b.x;
    // One wide place, a lens; to both ends it closes to a hairline.
    let lens = smoothstep(0.14, 0.42, along_blade) * smoothstep(0.70, 0.46, along_blade);
    let wider = mix(-0.135, inside.extra.x, lens) + 0.03 * sin(in.uv.y * 23.0) * sin(in.uv.y * 9.0 + 1.0)
        - 0.1 * smoothstep(0.9, 1.0, along_blade);
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let top = textureSampleGrad(emissive_texture, emissive_sampler, in.uv, ux, uy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, in.uv, ux, uy).rgb;
    let wall = top.g * 2.0 - 1.0 + wider;
    // A texel is a 200th of it.
    // Never so soft that from afar it is all gap.
    let soft = clamp(texel / 200.0, 0.006, 0.15);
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
    // It surges and sinks, slowly, never everywhere alike.
    let place = in.uv.y * 6.0;
    let surge = 0.62 + 0.28 * sin(t * 0.9 + place) * sin(t * 0.37 - place * 0.6 + 1.0) + 0.16 * sin(t * 1.9 - place * 1.7);
    let deep = smoothstep(0.02, 0.55, wall);
    // Points, one by one, more of them toward the middle; the deeper ones
    // smaller and slower to shift.
    // By the weapon's own ways, not each face's: a face's tilt would smear
    // the points over the ridge.
    let own = get_world_from_local(in.instance_index);
    let sideways = normalize(own[0].xyz + own[2].xyz);
    let shift = vec2<f32>(dot(ray, sideways), dot(ray, normalize(own[1].xyz))) * inside.look.w;
    let p = vec2<f32>(in.uv.x, in.uv.y * TALL);
    let grain = texel / TEXELS.x;
    let stars = points(p + shift * 0.14, 13.0, 1.0, deep * 0.62, grain) * 11.0
        + points(p + shift * 0.26, 21.0, 2.0, deep * 0.72, grain) * 6.0
        + points(p + shift * 0.42, 34.0, 3.0, deep * 0.8, grain) * 2.8;
    let starlight = mix(EMBER, GOLD, 0.5) * (0.012 + 0.075 * deep * deep * surge)
        + mix(GOLD, vec3<f32>(1.0, 0.95, 0.84), 0.7) * stars;
    let lit_wall = wall_art * GOLD * 7.0 * (0.4 + surge) + GOLD * 0.12;
    let within = mix(lit_wall, starlight, behind);

    // Its light on the broken faces beside it: what looks toward it is lit.
    let off = max(-wall, 0.0) + 2.0 * smoothstep(0.12, 0.02, top.g);
    let facing = clamp(0.32 - dot(relief, to_gap) * 5.0, 0.0, 1.6);
    let spill = exp(-off * 7.5) * facing * (0.35 + 0.95 * surge);
    let thin = 0.010 + soft;
    let lip = min(0.03 / thin, 1.0) * smoothstep(0.02, 0.12, top.g) * exp(-(wall / thin) * (wall / thin)) * (0.5 + 0.8 * surge);

    // Forged, dull; its bevels ground bright.
    let side = abs(in.uv_b.y);
    let bevel = smoothstep(0.70, 0.78, side);
    pbr.material.base_color = vec4<f32>(mix(art * 0.36, art * 0.9 + vec3<f32>(0.16, 0.155, 0.15), bevel), 1.0);
    pbr.material.metallic = mix(0.4, 0.85, bevel);
    pbr.material.perceptual_roughness = mix(0.68, 0.42, bevel);
    let lit = apply_pbr_lighting(pbr);
    let light = (art * 3.0 + 0.05) * mix(EMBER, GOLD, exp(-off * 9.0)) * spill * 3.4 * inside.look.x
        + mix(GOLD, PALE, 0.2) * lip * 1.5 * inside.look.x
        + EMBER * smoothstep(0.88, 1.0, side) * 0.12 * inside.look.y;

    var out: FragmentOutput;
    out.color = vec4<f32>(mix(lit.rgb + light, within * inside.look.x + mix(GOLD, PALE, 0.2) * lip * 0.9 * inside.look.x, gap), 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
