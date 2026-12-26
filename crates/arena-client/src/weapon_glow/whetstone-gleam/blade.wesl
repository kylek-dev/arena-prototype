// Whetstone Gleam: the blade (ADR 0200, `blade.rs`), bare steel fresh off a
// coarse stone (scripts/vfx/whetstone-gleam_strip.py) as Bevy's own material,
// lit by the scene. Light lies along ground steel in a band across the scores,
// so that is added to what the scene gives; and now and then one dull glint
// goes up the blade. No light of its own. Data painting: R height, G how
// rough, B oil, A the bevel.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, lights, view},
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Inside {
    // How bright the glint, how bright the bevel, how deep the scores, how
    // thick the oil.
    look: vec4<f32>,
    // x: seconds from one glint to the next.
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// The strip, in texels.
const TEXELS: vec2<f32> = vec2<f32>(768.0, 2400.0);

// How much steel scored along `t` throws light from `to` at the eye.
fn drawn(t: vec3<f32>, v: vec3<f32>, to: vec3<f32>, tight: f32) -> f32 {
    let along = dot(t, normalize(v + to));
    return pow(sqrt(max(1.0 - along * along, 0.0)), tight);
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

    let art = textureSampleGrad(base_color_texture, base_color_sampler, in.uv, ux, uy).rgb;
    let data = textureSampleGrad(emissive_texture, emissive_sampler, in.uv, ux, uy);
    let oil = data.b * inside.look.w;
    let bevel = data.a;
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.2, texel);
    let step = 1.2 / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, in.uv + vec2<f32>(step.x, 0.0), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, in.uv - vec2<f32>(step.x, 0.0), ux, uy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, in.uv + vec2<f32>(0.0, step.y), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, in.uv - vec2<f32>(0.0, step.y), ux, uy).r,
    );
    // Oil fills the scores.
    let scored = (a * h.x + b * h.y) * inside.look.z * near * (1.0 - 0.7 * oil);
    // The bevel is a face of its own: it leans to the edge.
    let side = in.uv_b.y;
    let ground = normalize(normal + a * sign(side) * 0.34 * bevel);
    pbr.N = normalize(ground - scored * 1.3);

    let gray = dot(art, vec3<f32>(0.3, 0.5, 0.2));
    // Oil is dark and a little brown, with a breath of color at a slant.
    let slant = 1.0 - max(dot(ground, pbr.V), 0.0);
    let film = 0.5 + 0.5 * cos(vec3<f32>(0.0, 2.1, 4.2) + (data.b * 5.0 + slant * 7.0));
    pbr.material.base_color = vec4<f32>(art * mix(vec3<f32>(0.74, 0.76, 0.79), vec3<f32>(0.50, 0.44, 0.37), oil) * mix(1.0, 0.95 + 0.5 * smoothstep(0.72, 1.0, abs(side)), bevel), 1.0);
    pbr.material.metallic = 0.94;
    pbr.material.perceptual_roughness = clamp(data.g, 0.12, 0.9);
    let lit = apply_pbr_lighting(pbr);

    // The band of light that lies across the scores.
    let line = normalize(a - b * mix(0.62, 0.2, bevel));
    let sun = lights.directional_lights[0];
    let strong = sun.color.rgb * view.exposure * 0.3183;
    let faces = max(dot(pbr.N, sun.direction_to_light), 0.0);
    let grain = 0.35 + 1.3 * smoothstep(0.42, 0.62, data.r);
    let band = drawn(normalize(line + scored * 0.8), pbr.V, sun.direction_to_light, 46.0) * faces
        + 0.35 * drawn(line, pbr.V, normalize(vec3<f32>(-0.6, 0.5, 0.6)), 30.0) * 0.5;

    // One glint now and then, slow, dull, broken by the scores; the bevel
    // takes it up brighter than the flat.
    let turn = fract(globals.time / max(inside.extra.x, 1.0) + 0.15);
    let at = in.uv_b.x + side * 0.10 - turn * 3.2 + 0.4;
    let glint = exp(-at * at / 0.0045) * (0.25 + 0.75 * bevel) + 0.4 * exp(-at * at / 0.03) * bevel;
    let edge = smoothstep(0.955, 1.0, abs(side));

    let light = (strong + 0.05) * band * grain * gray * 1.15 * (1.0 - 0.55 * oil)
        + vec3<f32>(0.90, 0.95, 1.0) * glint * grain * gray * 1.5 * inside.look.x
        + (strong * 0.35 + 0.05) * edge * (0.5 + gray) * inside.look.y
        + film * oil * (0.02 + 0.16 * slant * slant) * (0.3 + faces) * strong;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
