// Whetstone Gleam: the blade (ADR 0200, `blade.rs`), bare steel fresh off a
// coarse stone (scripts/vfx/whetstone-gleam_strip.py) as Bevy's own material,
// lit by the scene. Light lies along ground steel in a band across the scores,
// so that is added to what the scene gives; and every few seconds a hard glint
// runs up the edge. No other light of its own. Data painting: R height, G how
// rough, B oil, A the bevel.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, lights, view},
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct Inside {
    // How bright the glint, how bright the bevel, how deep the scores, how
    // thick the oil.
    look: vec4<f32>,
    // x: seconds from one glint to the next, about.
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

// Behind the glint's head only.
fn step_down(x: f32) -> f32 {
    return smoothstep(0.1, -0.1, x);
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
    let bevel = data.a;
    // Oil is laid on by a longer measure than the scores, and there is little
    // of it on some stretches: no streak comes round again.
    let long = vec2<f32>(1.0, 0.41);
    let wiped = smoothstep(-0.5, 0.9, sin(in.uv.y * 2.1 + 0.6) + 0.6 * sin(in.uv.y * 4.7 + 2.0));
    let film_of = textureSampleGrad(emissive_texture, emissive_sampler, in.uv * long + vec2<f32>(0.0, 0.17), ux * long, uy * long).b * wiped;
    let oil = film_of * (1.0 - 0.8 * bevel) * inside.look.w;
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
    let film = 0.5 + 0.5 * cos(vec3<f32>(0.0, 2.1, 4.2) + (film_of * 5.0 + slant * 7.0));
    pbr.material.base_color = vec4<f32>(art * mix(vec3<f32>(0.74, 0.76, 0.79), vec3<f32>(0.12, 0.12, 0.13), oil * 0.9) * mix(1.0, 0.62 + 0.3 * smoothstep(0.72, 1.0, abs(side)), bevel), 1.0);
    pbr.material.metallic = 0.94;
    pbr.material.perceptual_roughness = clamp(data.g - 0.2 * oil, 0.12, 0.9);
    let lit = lit_by_scene(pbr);

    // The band of light that lies across the scores.
    let line = normalize(a - b * mix(0.62, 0.2, bevel));
    let sun = lights.directional_lights[0];
    let strong = sun.color.rgb * view.exposure * 0.3183;
    let faces = max(dot(pbr.N, sun.direction_to_light), 0.0);
    let grain = 0.35 + 1.3 * smoothstep(0.42, 0.62, data.r);
    let band = drawn(normalize(line + scored * 0.8), pbr.V, sun.direction_to_light, 46.0) * faces
        + 0.35 * drawn(line, pbr.V, normalize(vec3<f32>(-0.6, 0.5, 0.6)), 30.0) * 0.5;

    // A hard glint runs up the edges from the guard to the point, at uneven
    // times, broken by the scores; at the point the metal flashes once.
    let span = max(inside.extra.x, 1.0);
    let turn = floor(globals.time / span);
    let late = fract(sin(turn * 12.9898) * 437.585) * 0.45;
    let since = (fract(globals.time / span) - late) * span;
    let head = since / 0.62;
    // One edge runs before the other: across the flat it leans like a score.
    let run = in.uv_b.x + side * 0.045 - head * 1.0;
    let at = run / 0.022;
    let trail = run / 0.13;
    let runs = select(0.0, 1.0, head > 0.0 && head < 1.05) * smoothstep(0.03, 0.12, in.uv_b.x);
    let broken = 0.25 + 1.5 * smoothstep(0.44, 0.58, data.r);
    let rim = smoothstep(0.80, 0.97, abs(side));
    let glint = runs * (exp(-at * at) * (0.05 + 0.3 * bevel + 2.6 * rim) + 0.5 * exp(-trail * trail) * step_down(trail) * (0.3 * bevel + rim)) * broken;
    let last = (since - 0.62) / 0.07;
    let far = (in.uv_b.x - 0.95) / 0.035;
    let flash = exp(-last * last) * exp(-far * far) * (0.3 + 0.7 * bevel) * broken;
    // The very edge is fresh: thin, and always the brightest line.
    let edge = smoothstep(0.925, 0.965, abs(side));

    let light = (strong + 0.05) * band * grain * gray * (1.0 + 1.6 * rim) * (1.0 - 0.8 * oil)
        + vec3<f32>(1.0, 0.97, 0.90) * (glint * 2.6 + flash * 7.0) * inside.look.x
        + (strong * 0.6 + 0.42) * edge * (0.6 + 0.8 * gray) * inside.look.y
        + film * oil * (0.02 + 0.20 * slant * slant) * (0.3 + faces) * strong;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
