// Crimson Oath: the blade (ADR 0200, `blade.rs`): dark steel with a net of
// wet blood on it and a line of cut signs down its middle that glow. Color
// painting: what it is made of. Data painting: R height, G the light in the
// signs, B how deep the blood is.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, lights, view},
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
    pbr.N = normalize(normal - (a * h.x + b * h.y) * mix(1.5, 4.0, blood) * inside.look.z * near);

    pbr.material.base_color = vec4<f32>(art, 1.0);
    pbr.material.metallic = 0.75 * (1.0 - blood);
    pbr.material.perceptual_roughness = mix(0.5, 0.14, blood);
    // Blood mirrors the sun, not the whole gray sky.
    pbr.specular_occlusion = 1.0 - 0.85 * blood;
    let lit = apply_pbr_lighting(pbr);

    // Where across the blade: 0 its middle, 1 its edge. in.uv_b.x: 0 the
    // guard, 1 the point.
    let side = abs(in.uv_b.y);
    let up = in.uv_b.x;
    let t = globals.time;
    // The signs: a slow surge climbs them, none is ever out.
    let held = smoothstep(0.03, 0.09, up) * smoothstep(0.90, 0.76, up);
    let surge = pow(0.5 + 0.5 * sin(up * 7.0 - t * 1.1), 4.0);
    let gutters = 0.88 + 0.12 * sin(t * 2.3 + up * 31.0) * sin(t * 1.37 + up * 13.0);
    let sign_light = top.g * held * (0.72 + 0.6 * surge) * gutters;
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
        + red * (0.05 * smoothstep(0.70, 1.0, side) + 0.5 * smoothstep(0.90, 1.0, side)) * inside.look.y
        + vec3<f32>(0.9, 0.80, 0.82) * sky * (0.05 + 0.5 * graze) * blood * near;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
