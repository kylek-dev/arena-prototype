// Crimson Oath: the blade (ADR 0200, `blade.rs`): dark steel with a net of
// wet blood on it and a line of cut signs down its middle that glow. Color
// painting: what it is made of. Data painting: R height, G the light in the
// signs, B how deep the blood is.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, lights, view},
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
    let art = textureSampleGrad(base_color_texture, base_color_sampler, in.uv, ux, uy).rgb;
    let blood = smoothstep(0.05, 0.4, top.b);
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
    pbr.N = normalize(normal - (a * h.x + b * h.y) * mix(1.0, 4.0, blood) * inside.look.z * near);

    // The cut lies dark where its sign is lit, and the edge under its red.
    // The edge's red swells and dies along it, is broken in places, and
    // differs on the two sides.
    let place = in.uv.y * TEXELS.y / TEXELS.x + select(0.0, 5.3, in.uv_b.y > 0.0);
    let ember = 0.55 * sin(place * 3.1 + 0.7 * sin(place * 1.3)) + 0.30 * sin(place * 7.7 + 1.9 - globals.time * 0.35)
        + 0.25 * sin(place * 17.0 + 2.0 * sin(place * 4.1));
    let burns = smoothstep(-0.10, 0.75, ember);
    let brink = smoothstep(0.86, 1.0, abs(in.uv_b.y)) * burns;
    let lit_part = smoothstep(0.03, 0.09, in.uv_b.x) * smoothstep(0.74, 0.70, in.uv_b.x);
    pbr.material.base_color = vec4<f32>(
        art * mix(0.78, 1.0, blood) * (1.0 - 0.7 * top.g * lit_part) * mix(vec3<f32>(1.0), vec3<f32>(0.55, 0.12, 0.11), brink), 1.0);
    pbr.material.metallic = 0.92 * (1.0 - blood);
    pbr.material.perceptual_roughness = mix(0.40, 0.14, blood);
    // Blood mirrors the sun, not the whole gray sky.
    pbr.specular_occlusion = 1.0 - 0.85 * blood;
    var lit = lit_by_scene(pbr);
    // A flat that catches the sun shines, but stays steel and not white.
    let strong = max(lit.r, max(lit.g, lit.b)) * (1.0 - blood);
    lit = vec4<f32>(lit.rgb * select(1.0, (0.55 + (strong - 0.55) * 0.10) / max(strong, 0.55), strong > 0.55), lit.a);

    // Where across the blade: 0 its middle, 1 its edge. in.uv_b.x: 0 the
    // guard, 1 the point.
    let side = abs(in.uv_b.y);
    let up = in.uv_b.x;
    let t = globals.time;
    // Some signs burn low, some high.
    let place_mid = in.uv.y * TEXELS.y / TEXELS.x;
    // The signs: a slow surge climbs them, none is ever out.
    let held = smoothstep(0.03, 0.09, up) * smoothstep(0.74, 0.70, up);
    let surge = pow(0.5 + 0.5 * sin(up * 7.0 - t * 1.1), 4.0);
    let gutters = 0.88 + 0.12 * sin(t * 2.3 + up * 31.0) * sin(t * 1.37 + up * 13.0);
    // Above the last sign one thin line runs out toward the point.
    let line = smoothstep(0.035, 0.012, side) * smoothstep(0.71, 0.75, up) * smoothstep(0.92, 0.76, up);
    let sign_light = max(top.g * held, line * 0.75) * (0.72 + 0.6 * surge) * gutters
        * mix(0.30, 1.15, smoothstep(-0.7, 0.7, 0.6 * sin(place_mid * 2.3 + 0.9) + 0.6 * sin(place_mid * 5.9 + 2.0)));
    let red = vec3<f32>(1.0, 0.030, 0.022);
    let hot = vec3<f32>(1.0, 0.22, 0.13);
    // Its light comes red through thin blood, and runs along the edges.
    let thin = blood * (1.0 - smoothstep(0.35, 0.85, top.b));
    let graze = pow(1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0), 4.0);
    // As on the ropes, a pale sky in the wet skin.
    let mirrored = reflect(-pbr.V, pbr.N);
    let day = dot((lights.ambient_color.rgb + lights.directional_lights[0].color.rgb * 0.05) * view.exposure, vec3<f32>(0.33));
    let sky = smoothstep(0.25, 0.5, mirrored.y) * smoothstep(0.98, 0.7, mirrored.y) * (0.6 + 1.6 * day);
    let light = (red * sign_light * 2.6 + hot * pow(sign_light, 3.0) * 2.2) * inside.look.x
        + red * (0.075 * thin + 0.012 * blood) * inside.look.x
        + red * burns * (0.12 * smoothstep(0.80 - 0.35 * burns, 1.0, side) + 0.9 * burns * smoothstep(0.97 - 0.10 * burns, 1.0, side)) * inside.look.y
        + vec3<f32>(0.9, 0.80, 0.82) * sky * (0.05 + 0.5 * graze) * blood * near;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
