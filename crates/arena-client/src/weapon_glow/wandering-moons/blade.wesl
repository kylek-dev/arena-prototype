// Wandering Moons: the blade (ADR 0200, `blade.rs`), tarnished silver pitted by
// craters (scripts/vfx/wandering-moons_strip.py), as Bevy's own material, lit
// by the scene; and a cold, low light of its own that goes slowly up it like
// morning over a moon, every crater's rim lit and its floor black. Data
// painting: R height, G how bare the silver is, B how deep in a crater, A dust.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Inside {
    // How bright the light that crosses it, how bright the worn edge, how
    // high the relief, how deep the craters look.
    look: vec4<f32>,
    // x: how many seconds a crossing takes; y: how broad the light is.
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// The strip, in texels.
const TEXELS: vec2<f32> = vec2<f32>(768.0, 2400.0);
// How deep the craters are, in strip widths.
const DEEP: f32 = 0.06;
// How much shorter the strip is laid along the blade: craters stay round.
const SHORT: f32 = 1.6;

fn height(uv: vec2<f32>, ux: vec2<f32>, uy: vec2<f32>) -> f32 {
    return textureSampleGrad(emissive_texture, emissive_sampler, uv, ux, uy).r;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let strip = vec2<f32>(in.uv.x, in.uv.y * SHORT);
    let ux = dpdx(strip);
    let uy = dpdy(strip);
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
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(8.0, 1.5, texel);

    // Craters go in: slide by how deep the metal is here.
    let shape = vec2<f32>(1.0, TEXELS.x / TEXELS.y * SHORT / 1.9) * DEEP * inside.look.w;
    let ray = -pbr.V;
    let down = vec2<f32>(dot(ray, a), dot(ray, b) * 0.4) / max(-dot(ray, round), 0.4) * shape;
    var at = strip + down * (0.66 - height(strip, ux, uy));
    at = strip + down * (0.66 - height(at, ux, uy));

    let art = textureSampleGrad(base_color_texture, base_color_sampler, at, ux, uy).rgb;
    let data = textureSampleGrad(emissive_texture, emissive_sampler, at, ux, uy);
    let bare = data.g;
    let step = 1.6 / TEXELS;
    let h = vec2<f32>(
        height(at + vec2<f32>(step.x, 0.0), ux, uy) - height(at - vec2<f32>(step.x, 0.0), ux, uy),
        height(at + vec2<f32>(0.0, step.y), ux, uy) - height(at - vec2<f32>(0.0, step.y), ux, uy),
    ) * inside.look.z * near;
    let n = normalize(normal - (a * h.x + b * h.y) * 3.0);
    pbr.N = n;

    // Old silver, black in its low places; the arena's sun is held back, so
    // that its own light is what one sees.
    let gray = dot(art, vec3<f32>(0.3, 0.5, 0.2));
    let silver = mix(vec3<f32>(gray), art, 0.35) * vec3<f32>(0.84, 0.93, 1.12);
    pbr.material.base_color = vec4<f32>(silver * mix(0.42, 1.0, bare) * (1.0 - 0.5 * data.b), 1.0);
    pbr.material.metallic = mix(0.75, 0.25, data.a) * mix(0.75, 1.0, bare);
    pbr.material.perceptual_roughness = mix(0.55, 0.36, bare);
    pbr.specular_occlusion = 0.7 * (1.0 - 0.6 * data.b);
    let lit = apply_pbr_lighting(pbr);

    // Where the light stands: it comes up along the blade at a slant and the
    // night follows it. `day`: 0 where it is just rising.
    let side = in.uv_b.y;
    let pace = max(inside.extra.x, 1.0);
    let broad = max(inside.extra.y, 0.05);
    let place = in.uv_b.x + side * 0.055;
    let day = fract(globals.time / pace + 0.35) * (1.45 + broad) - 0.15 - place;
    let up = clamp(day / broad, 0.0, 1.0);
    // Low where it rises, high behind; then the night takes it back.
    let shine = smoothstep(0.0, 0.05, day) * (1.0 - smoothstep(0.35, 1.0, up));
    let low = mix(0.10, 0.9, up);
    // What stands up throws a long shadow along the blade while it is low.
    var shade = 0.0;
    let toward = vec2<f32>(0.35, -1.0) * vec2<f32>(1.0, TEXELS.x / TEXELS.y * SHORT / 1.9);
    for (var k = 1; k <= 5; k++) {
        let far = f32(k) * 0.022;
        shade = max(shade, height(at + toward * far, ux, uy) - data.r - far * low * 3.2);
    }
    let falls = dot(n, normalize(normal * low + (a * 0.33 - b * 0.94)));
    let open = 1.0 - clamp(shade * 9.0, 0.0, 1.0);
    let raking = max(falls, 0.0) * open * shine;
    // Its hard edge, where only rims are lit yet.
    let first = smoothstep(-0.05, 0.0, day) * (1.0 - smoothstep(0.0, 0.06, day)) * smoothstep(0.66, 0.85, data.r);
    let cold = vec3<f32>(0.66, 0.82, 1.0);
    let edge = smoothstep(0.86, 1.0, abs(side)) * bare;
    let light = cold * (raking * (0.16 + 1.5 * gray) * 1.5 + first * 0.5) * inside.look.x
        + cold * edge * (0.10 + 0.9 * shine) * inside.look.y
        // A little of the night's own blue in the dark, or it is only dull.
        + vec3<f32>(0.05, 0.09, 0.22) * (0.25 + gray) * (1.0 - shine) * 0.35;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb * mix(0.5, 0.9, shine) + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
