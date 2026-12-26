// Wandering Moons: the blade (ADR 0200, `blade.rs`), tarnished silver struck by
// craters (scripts/vfx/wandering-moons_strip.py), as Bevy's own material, in
// the shade; and a slanted band of raking moonlight with hard borders that
// never leaves it and wanders slowly up and down. How that light falls in the
// craters is worked out in the picture. Data painting: R height, G how much of
// the low light falls here (0.5 on flat metal), B how bare the silver is, A
// how open to the sky.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct Inside {
    // How bright the band, how bright the worn edge, how high the relief, how
    // deep the craters look.
    look: vec4<f32>,
    // x: how many seconds the band takes there and back; y: how much of the
    // blade it covers.
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// The strip, in texels.
const TEXELS: vec2<f32> = vec2<f32>(768.0, 2400.0);
// How deep the craters are, in strip widths.
const DEEP: f32 = 0.05;
// How much shorter the strip is laid along the blade: craters stay round.
const SHORT: f32 = 1.6;
// How many blade widths a step of 1 along the blade's own strip is.
const WIDTHS: f32 = 1.95;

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
    let place = in.uv_b.x;
    let rows = vec2<f32>(dpdx(in.uv.y), dpdy(in.uv.y));
    let ways = vec2<f32>(dpdx(place), dpdy(place));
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
    let shape = vec2<f32>(1.0, TEXELS.x / TEXELS.y) * DEEP * inside.look.w;
    let ray = -pbr.V;
    let down = vec2<f32>(dot(ray, a), dot(ray, b)) / max(-dot(ray, round), 0.45) * shape;
    var at = strip + down * (0.66 - height(strip, ux, uy));
    at = strip + down * (0.66 - height(at, ux, uy));

    let art = textureSampleGrad(base_color_texture, base_color_sampler, at, ux, uy).rgb;
    let data = textureSampleGrad(emissive_texture, emissive_sampler, at, ux, uy);
    let bare = data.b;
    let step = 1.6 / TEXELS;
    let h = vec2<f32>(
        height(at + vec2<f32>(step.x, 0.0), ux, uy) - height(at - vec2<f32>(step.x, 0.0), ux, uy),
        height(at + vec2<f32>(0.0, step.y), ux, uy) - height(at - vec2<f32>(0.0, step.y), ux, uy),
    ) * inside.look.z * near;
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 5.0);

    // In the shade: old dark silver. The arena's sun is held back and falls
    // into the craters from the same side, so no crater has a ring of light.
    let falls = data.g * 2.0;
    pbr.material.base_color = vec4<f32>(art * vec3<f32>(0.86, 0.94, 1.08) * mix(0.35, 0.8, bare), 1.0);
    pbr.material.metallic = 0.75 * bare;
    pbr.material.perceptual_roughness = mix(0.62, 0.42, bare);
    pbr.specular_occlusion = 0.6 * data.a;
    let lit = lit_by_scene(pbr).rgb * data.a * mix(1.0, min(falls, 1.6), 0.6);

    // The band, in blade widths from its middle, so that it slants alike on a
    // dagger and a greatsword. It never leaves the blade.
    let long = clamp(length(rows) * WIDTHS / max(length(ways), 1e-6), 3.0, 18.0);
    let side = in.uv_b.y;
    let t = globals.time * 6.2832 / max(inside.extra.x, 1.0);
    let middle = 0.5 + 0.25 * sin(t) + 0.06 * sin(t * 2.7 + 1.0);
    let half_way = 0.5 * inside.extra.y * (1.0 + 0.18 * sin(t * 1.7 + 2.0));
    // Its border runs over uneven ground: it wanders, high places catch the
    // light before low ones, craters bite into it, and here and there it is a
    // narrow half shadow.
    let on = place * long;
    let ground = 0.15 * sin(on * 2.3 + side * 1.9) + 0.09 * sin(on * 5.3 - side * 3.4 + 1.0) + 0.05 * sin(on * 11.7 + side * 7.0 + 2.0);
    let off = (place - middle) * long - side * 0.46 + ground + (data.r - 0.66) * 1.25;
    let half_shade = 0.26 * smoothstep(0.0, 0.9, sin(on * 3.1 + side * 4.3 + 0.7));
    let hard = 0.02 + half_shade + 1.5 * length(ways) * long;
    let band = smoothstep(-half_way * long - hard, -half_way * long + hard, off)
        * (1.0 - smoothstep(half_way * long - hard, half_way * long + hard, off));

    let gray = dot(art, vec3<f32>(0.3, 0.5, 0.2));
    let hue = art / max(gray, 0.05);
    // The blade's faces take it a little differently.
    let facet = 0.8 + 0.35 * abs(dot(flat_way, pbr.V));
    let cold = vec3<f32>(0.80, 0.90, 1.0);
    let edge = smoothstep(0.955, 0.99, abs(side)) * bare;
    let moon = cold * hue * falls * (0.03 + 1.15 * gray * gray + 0.35 * gray * bare) * facet * 1.7;
    let light = moon * band * inside.look.x
        + cold * edge * (0.08 + 0.8 * band) * inside.look.y
        // A trace of the same light in the shade, or the craters vanish there.
        + vec3<f32>(0.07, 0.085, 0.12) * falls * (0.1 + gray) * 0.35;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit * mix(0.27, 0.7, band) + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
