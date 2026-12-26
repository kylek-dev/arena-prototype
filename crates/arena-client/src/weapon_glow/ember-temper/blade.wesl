// Ember Temper: the blade (ADR 0200, `blade.rs`): steel pulled out of the
// forge too soon. The painting (scripts/vfx/fire_strips.py) is cold forged
// steel under scale; how hot it is comes from here: white-yellow along one edge
// from the middle to the point, falling through orange and cherry red to black
// toward the other edge and the guard. Scale lies on it as dark islands that
// keep the light in, and it glows out round their rims. Data painting: R
// height, G the steel's own grain, B scale rather than bare steel.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_tag,
    mesh_view_bindings::globals,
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

fn chance(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + 4.13) * 43758.547);
}

// A soft uneven line, 0 to 1.
fn uneven_line(x: f32) -> f32 {
    let k = floor(x);
    return mix(chance(k), chance(k + 1.0), smoothstep(0.0, 1.0, x - k));
}

// The light of hot steel: dull red, cherry, orange, yellow, nearly white.
fn hot(heat: f32) -> vec3<f32> {
    let h = clamp(heat, 0.0, 1.15);
    return vec3<f32>(
        2.9 * h * h * h + 0.45 * h * h,
        1.55 * pow(h, 4.8),
        0.42 * pow(h, 9.0),
    );
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    // Shorter than the strip is laid: it would look like the grain of wood.
    let uv = in.uv * vec2<f32>(1.0, 1.7);
    let ux = dpdx(uv);
    let uy = dpdy(uv);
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
    let t = globals.time + f32(get_tag(in.instance_index) & 1023u) * 0.731;

    let data = textureSampleGrad(emissive_texture, emissive_sampler, uv, ux, uy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, uv, ux, uy).rgb;
    let scale = data.b;
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let step = 1.5 / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, uv + vec2<f32>(step.x, 0.0), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, uv - vec2<f32>(step.x, 0.0), ux, uy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, uv + vec2<f32>(0.0, step.y), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, uv - vec2<f32>(0.0, step.y), ux, uy).r,
    );
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 3.4 * inside.look.z * near);

    // Uneven, as heat in a bar is: the painting far out of focus.
    let cloudy = textureSampleGrad(emissive_texture, emissive_sampler, uv * vec2<f32>(0.6, 0.8) + vec2<f32>(0.2, t * 0.004),
        vec2<f32>(60.0, 0.0) / TEXELS, vec2<f32>(0.0, 60.0) / TEXELS);
    let uneven = (cloudy.b - 0.75) * 0.35 + 0.04 * sin(uv.y * 13.0 + uv.x * 5.0);
    let place = in.uv_b.x;
    // 1 on the hot edge, 0 on the other.
    let side = 0.5 + 0.5 * in.uv_b.y * inside.extra.x;
    // On a long slim blade an even edge is a lamp: there the heat lies in long
    // and short stretches, reaches in here and is nearly out there.
    let slim = smoothstep(1.2, 1.6, in.uv.y / max(in.uv_b.x, 0.01));
    // (Aslant and wavy, or it would be bands across the blade.)
    let far = in.uv.y * 5.9375 + (1.0 - side) * (1.9 + 0.9 * sin(in.uv.y * 9.0)) + 2.0 * uneven;
    let waves = 0.65 * uneven_line(far * 0.62 + 3.0 + 0.12 * sin(t * 0.21)) + 0.35 * uneven_line(far * 1.9 + 11.0);
    let edge = side - slim * 0.42 * (1.0 - smoothstep(0.25, 0.7, waves)) * smoothstep(0.5, 1.0, side);
    let length_way = smoothstep(0.06, 0.6, place + uneven) * (1.0 - 0.3 * smoothstep(0.86, 1.0, place));
    let breath = 1.0 + 0.045 * sin(t * 1.3 + place * 8.0) * sin(t * 0.71 + 1.0 - place * 3.0);
    let heat = clamp(length_way * (0.4 + 0.62 * pow(edge, 1.7)) * smoothstep(-0.12, 0.42, edge + uneven * 0.8) + uneven * mix(0.6, 0.3, slim) * length_way, 0.0, 1.05) * breath;
    // Scale is colder than what it lies on; it thins and burns off where the
    // steel is hottest.
    let lid = scale * mix(1.0, 0.3, smoothstep(0.7, 1.0, heat)) * smoothstep(0.35, 0.62, data.r + 0.12);
    // Heat knows no border: what the steel keeps back changes softly from
    // scale to bare metal, though the scale itself ends sharply.
    let soft_scale = textureSampleGrad(emissive_texture, emissive_sampler, uv,
        vec2<f32>(80.0, 0.0) / TEXELS, vec2<f32>(0.0, 80.0) / TEXELS).b;
    let held = mix(lid, soft_scale * mix(1.0, 0.3, smoothstep(0.7, 1.0, heat)), 0.78);
    // Its rims, where it lifts.
    let rim = smoothstep(0.05, 0.22, abs(h.x) + abs(h.y)) * near;
    let seen = heat * (1.0 - 0.42 * held) + 0.1 * rim * heat + (data.g - 0.5) * 0.1 * heat;

    // What the arena's light finds: gray scale, or steel in its temper colors.
    let gray = dot(art, vec3<f32>(0.3, 0.5, 0.2));
    let color = max(vec3<f32>(gray) * vec3<f32>(0.94, 0.97, 1.04) + (art - gray) * mix(1.5, 0.25, smoothstep(0.05, 0.4, place)), vec3<f32>(0.0));
    let sooty = mix(0.42, 0.2, lid) * mix(1.0, 0.25, smoothstep(0.2, 0.7, heat));
    pbr.material.base_color = vec4<f32>(color * sooty, 1.0);
    pbr.material.metallic = mix(0.75, 0.1, scale);
    pbr.material.perceptual_roughness = mix(0.42, 0.74, scale);
    let lit = lit_by_scene(pbr);

    let glow = hot(seen) * inside.look.x;
    // The hot edge itself, thin and nearly white.
    let line = vec3<f32>(2.2, 1.25, 0.42) * smoothstep(0.93 - 0.07 * slim * waves, 1.0, edge) * mix(1.0, smoothstep(0.35, 0.8, waves), slim) * smoothstep(0.55, 0.9, heat) * inside.look.y;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + glow + line, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
