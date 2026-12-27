// Rime Whisper: the blade (ADR 0200, `blade.rs`), dull steel sealed under
// black ice (scripts/vfx/rime-whisper_strip.py) as Bevy's own material, lit by
// the scene. Old white cracks stand deep in the ice and shift as the blade
// turns; dry snow is packed along one edge. Hardly any light of its own. Data
// painting: R height, G cracks and bubbles in the ice, B snow, A bare steel.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct Inside {
    // How bright the light in its cracks, how pale the snow, how high the
    // relief, how thick the ice.
    look: vec4<f32>,
    // x: which edge the snow lies on, 1 or -1.
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// The strip, in texels.
const TEXELS: vec2<f32> = vec2<f32>(768.0, 2400.0);
// How thick the ice is, in strip widths.
const DEEP: f32 = 0.16;
// How much shorter the strip is laid along the blade.
const SHORT: f32 = 1.1;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let turned = select(1.0 - in.uv.x, in.uv.x, inside.extra.x > 0.0);
    let strip = vec2<f32>(turned, in.uv.y * SHORT + 0.3);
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

    let top = textureSampleGrad(emissive_texture, emissive_sampler, strip, ux, uy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, strip, ux, uy).rgb;
    let snow = top.b;
    let steel = top.a;
    let clear = (1.0 - snow) * (1.0 - steel);

    // A crack is a wall that goes down into the ice: seen at three depths,
    // each fainter, along the eye's bent ray.
    let ray = refract(-pbr.V, round, 1.0 / 1.31);
    let slide = vec2<f32>(dot(ray, a), dot(ray, b) * TEXELS.x / TEXELS.y * SHORT / 1.9)
        / max(-dot(ray, round), 0.45) * DEEP * inside.look.w * clear;
    // On a long blade the strip comes round again: each time its cracks are
    // turned, stretched, slanted and moved another way, some times there are
    // hardly any, and at the joint there are none.
    let round_no = floor(strip.y);
    let h1 = fract(sin(round_no * 12.99 + 1.7) * 437.58);
    let h2 = fract(sin(round_no * 78.23 + 0.4) * 193.41);
    let h3 = fract(sin(round_no * 39.35 + 2.9) * 311.73);
    let way = vec2<f32>(select(-1.0, 1.0, h1 > 0.5) * (0.62 + 0.5 * h2), select(-1.0, 1.0, h3 > 0.5) * (0.45 + 0.75 * h1));
    let slant = (h2 - 0.5) * 1.1;
    let within = fract(strip.y);
    let ice_at = vec2<f32>(0.5 + way.x * (strip.x - 0.5) + slant * (within - 0.5) + 0.16 * (h3 - 0.5), way.y * within + h3 * 5.0 + h2);
    let joint = smoothstep(0.0, 0.10, within) * smoothstep(1.0, 0.90, within) * (0.25 + 0.75 * smoothstep(0.15, 0.6, fract(h1 * 5.3 + h2)));
    var crack = 0.0;
    for (var k = 0; k < 4; k++) {
        let deep = f32(k) / 3.0;
        let seen = textureSampleGrad(emissive_texture, emissive_sampler, ice_at + way * slide * (0.15 + deep), ux * (1.0 + 2.5 * deep), uy * (1.0 + 2.5 * deep));
        crack = max(crack, seen.g * (1.0 - 0.62 * deep) * (1.0 - seen.b));
    }
    // Not cracked alike all the way: whole stretches of it are black and clean.
    let up = in.uv_b.x;
    let whole = smoothstep(-0.7, 0.75, sin(up * 9.7 + 0.8) + 0.7 * sin(up * 23.0 + in.uv_b.y * 1.6 + 2.0));
    crack *= clear * joint * (0.18 + 0.82 * whole);
    // And a second, larger net of them right at the bottom, on the steel.
    let floor_at = strip * vec2<f32>(0.7, 0.62) + vec2<f32>(0.12, 0.37) + slide * 1.7;
    let below = textureSampleGrad(emissive_texture, emissive_sampler, floor_at, ux, uy);
    let old = below.g * (1.0 - below.b) * clear;

    // Snow has a grainy relief; the ice is smooth but for a few old scars.
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let step = 1.5 / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, strip + vec2<f32>(step.x, 0.0), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, strip - vec2<f32>(step.x, 0.0), ux, uy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, strip + vec2<f32>(0.0, step.y), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, strip - vec2<f32>(0.0, step.y), ux, uy).r,
    );
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 1.7 * inside.look.z * near);

    let gray = dot(art, vec3<f32>(0.3, 0.5, 0.2));
    // Black ice: the steel under it only darkens it, blue where it is thin.
    let ice = vec3<f32>(0.010, 0.017, 0.026) + vec3<f32>(0.018, 0.027, 0.038) * old
        + vec3<f32>(0.24, 0.31, 0.37) * crack * crack + vec3<f32>(0.035, 0.055, 0.075) * crack;
    let packed = vec3<f32>(0.52, 0.68, 0.90) * (0.05 + 0.95 * gray) * inside.look.y;
    let bare = art * vec3<f32>(0.42, 0.47, 0.54);
    pbr.material.base_color = vec4<f32>(mix(mix(ice, bare, steel), packed, snow), 1.0);
    pbr.material.metallic = 0.7 * steel;
    pbr.material.reflectance = vec3<f32>(mix(0.3, 0.2, snow));
    pbr.material.perceptual_roughness = mix(mix(0.34, 0.5, steel), 0.96, snow);
    pbr.specular_occlusion = mix(0.35, 0.3, snow);
    let lit = lit_by_scene(pbr);

    // The least of light in the cracks, waking and going out as if something
    // breathed there.
    let t = globals.time;
    let breath = 0.5 + 0.5 * sin(t * 0.9 + in.uv_b.x * 7.0) * sin(t * 0.37 + in.uv_b.x * 3.0 + 1.0);
    let light = vec3<f32>(0.20, 0.36, 0.55) * (crack * crack * 0.30 + old * 0.03) * (0.35 + 0.65 * breath) * inside.look.x;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
