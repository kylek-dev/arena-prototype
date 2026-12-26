// Adder's Weep: the blade (ADR 0200, `blade.rs`): metal eaten by acid, bile
// lying on it that swells in bubbles and lets them burst. Color painting:
// what it is made of. Data painting: R height, G how much light comes through
// the bile, B how deep it is.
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

fn chance(p: vec2<f32>, n: f32) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973) + n * 0.137);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// Bubbles, one now and then in each cell of `p`: which way the skin leans
// there (xy), how much of a bubble it is (z) and of its rim (w).
fn bubbles(p: vec2<f32>, t: f32, n: f32) -> vec4<f32> {
    var out = vec4<f32>(0.0);
    let home = floor(p);
    for (var k = 0; k < 9; k++) {
        let cell = home + vec2<f32>(f32(k % 3) - 1.0, f32(k / 3) - 1.0);
        let life = t * mix(0.16, 0.4, chance(cell, n)) + chance(cell, n + 1.0) * 9.0;
        let turn = floor(life);
        let age = fract(life);
        let here = cell + 0.5 + 0.62 * (vec2<f32>(chance(cell, n + turn * 1.7 + 2.0), chance(cell, n + turn * 1.3 + 3.0)) - 0.5);
        // Most places are still; few bubbles are large.
        let any = step(0.45, chance(cell, n + turn * 3.3 + 5.0));
        let big = any * mix(0.10, 0.46, pow(chance(cell, n + turn * 2.1 + 4.0), 1.8)) + 1e-3;
        // It swells, and is a thin open ring for a moment when it has burst.
        let burst = smoothstep(0.90, 0.93, age);
        let r = big * (smoothstep(0.0, 0.75, age) * 0.9 + 0.1 + burst * 0.35);
        let way = p - here;
        let d = length(way) / r;
        let whole = (1.0 - burst) * smoothstep(1.0, 0.9, d) * step(0.02, age) * any;
        let rim = smoothstep(0.24, 0.0, abs(d - 0.92)) * (1.0 - smoothstep(0.93, 1.0, age)) * smoothstep(0.0, 0.12, age) * any;
        out = vec4<f32>(mix(out.xy, way / r * d, whole), max(out.zw, vec2<f32>(whole, rim)));
    }
    return out;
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

    let top = textureSampleGrad(emissive_texture, emissive_sampler, in.uv, ux, uy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, in.uv, ux, uy).rgb;
    let bile = smoothstep(0.05, 0.4, top.b);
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
    // Bubbles rise in the bile: large slow ones and a froth of small.
    let square = vec2<f32>(in.uv.x, in.uv.y * TEXELS.y / TEXELS.x * 1.9);
    let time = globals.time;
    let large = bubbles(square * 4.0, time, 0.0);
    let small = bubbles(square * 14.0 + 3.7, time * 1.6, 11.0);
    let deep = smoothstep(0.25, 0.7, top.b);
    let froth = deep * near;
    let lean = (large.xy + small.xy * (1.0 - large.z) * 0.8) * froth;
    let dome = max(large.z, small.z) * froth;
    let rim = max(large.w, small.w * 0.35) * froth;
    // The bile is thick and never quite still: slow swells on it.
    let q = square * 7.0 + 1.4 * sin(square.yx * 4.3 + vec2<f32>(time * 0.21, -time * 0.17));
    let wave = 0.30 * vec2<f32>(cos(q.x + 0.6 * q.y + time * 0.3), sin(q.y * 1.3 - 0.4 * q.x - time * 0.24));
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 2.6 * inside.look.z * near
        + (a * lean.x + b * lean.y) * 0.9
        + (a * wave.x + b * wave.y) * bile * near);

    // Whole stretches lie nearly dark, so no two bubbles shine alike.
    let patchy = 0.5 + 0.5 * sin(square.y * 1.31 + 2.2 * sin(square.x * 2.7 + square.y * 0.53) + time * 0.11);
    // Along the very edge the painting is pale; the bile there is thin, not lit.
    let brink = smoothstep(0.80, 0.97, abs(in.uv_b.y));
    let dim = mix(1.0, mix(0.22, 0.85, patchy) * (1.0 - 0.6 * brink), top.g * bile);
    let body = dim * mix(art, art * 1.25 + vec3<f32>(0.010, 0.040, 0.012), dome);
    pbr.material.base_color = vec4<f32>(body * mix(1.0, 0.50, deep), 1.0);
    pbr.material.metallic = 0.55 * (1.0 - bile);
    pbr.material.perceptual_roughness = mix(0.62, 0.13, bile);
    pbr.specular_occlusion = 1.0 - 0.94 * bile;
    var lit = apply_pbr_lighting(pbr);
    // The sun on wet bile is a glint, never a white patch.
    let strong = max(lit.r, max(lit.g, lit.b));
    lit = vec4<f32>(lit.rgb * select(1.0, (0.40 + (strong - 0.40) * 0.08) / max(strong, 0.40), strong > 0.40) * mix(1.0, 0.45, deep), lit.a);

    let side = abs(in.uv_b.y);
    // A sick light in the thin places, that comes and goes slowly.
    let breath = 0.8 + 0.2 * sin(time * 0.7 + square.y * 2.1) * sin(time * 0.43 + square.y * 0.9 + 1.0);
    let through = top.g * bile * breath * dim;
    let graze = pow(1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0), 4.0);
    let mirrored = reflect(-pbr.V, pbr.N);
    let day = dot((lights.ambient_color.rgb + lights.directional_lights[0].color.rgb * 0.05) * view.exposure, vec3<f32>(0.33));
    let sky = pow(smoothstep(0.42, 0.85, mirrored.y), 2.0) * (0.6 + 1.6 * day);
    let forest = vec3<f32>(0.012, 0.12, 0.035);
    let lime = vec3<f32>(0.42, 0.72, 0.12);
    // Light through the bile: lime where it is thin, forest where it is deeper,
    // black where it is deep. How deep drifts slowly; a bubble is thin.
    let w = square * 3.3 + 0.9 * sin(square.yx * 2.1 + vec2<f32>(time * 0.13, 1.7 - time * 0.09));
    let murk = 0.5 + 0.28 * sin(w.x + 1.7 * sin(w.y * 0.8)) + 0.22 * sin(w.y * 2.3 - 1.3 * w.x + 0.8);
    // Fine clots in it, and bright threads where its swells gather the light.
    let v = square * 12.0 + 1.6 * sin(square.yx * 7.3 + w.yx + vec2<f32>(-time * 0.21, time * 0.17));
    let clots = sin(v.x + 1.4 * sin(v.y * 0.7)) * sin(v.y * 1.2 - 0.6 * v.x + 1.0) + 0.5 * sin(v.x * 2.3 + 1.9 * sin(v.y * 1.9));
    let thread = pow(1.0 - min(abs(sin(v.x * 0.9 + 1.8 * sin(v.y * 0.8 + 0.5)) + 0.4 * sin(v.y * 2.1)) * 1.6, 1.0), 3.0);
    let depth = (0.55 + 8.0 * murk * murk * (1.0 + 0.42 * clots * near) * smoothstep(0.05, 0.75, top.b) * mix(1.0, 0.45, smoothstep(0.55, 1.0, side)))
        * (1.0 - 0.35 * dome) * mix(1.0, 0.75, top.g);
    let lime_light = exp(-depth * vec3<f32>(2.3, 1.15, 5.5)) * bile * breath * (0.75 + 0.9 * thread * near);
    // Its skin stands in relief: what leans up shows more of that light.
    let leans = clamp(dot(pbr.N, normalize(pbr.V + vec3<f32>(0.0, 0.9, 0.0))), 0.0, 1.0);
    let light = lime_light * (0.18 + 0.75 * pow(leans, 5.0)) * inside.look.x
        + art * through * 1.15 * inside.look.x
        + forest * (0.05 + 0.45 * through) * bile * inside.look.x
        + lime * rim * (0.05 + 0.14 * breath) * inside.look.x
        + (forest * 1.2 + lime * 0.25) * smoothstep(0.86, 1.0, side) * bile * inside.look.y
        + vec3<f32>(0.80, 0.92, 0.80) * sky * (0.07 + 0.30 * graze) * bile * near;

    // Each bubble is glass: a small light high on it, a fainter one opposite.
    let glass = (smoothstep(0.24, 0.06, length(large.xy - vec2<f32>(-0.42, -0.46)))
        + 0.35 * smoothstep(0.30, 0.05, length(large.xy - vec2<f32>(0.45, 0.52)))) * large.z * froth;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light + vec3<f32>(0.62, 0.78, 0.55) * glass * (0.22 + 0.45 * day), 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
