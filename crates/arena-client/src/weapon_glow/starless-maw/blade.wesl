// Starless Maw: the blade (ADR 0200, `blade.rs`), black steel that light falls
// along, into one small hole in it. Data painting: R height, laid on the
// blade; G torn streaks and B fine threads, laid along the way things fall.
// extra.x: where the hole is (0 the guard, 1 the point), extra.y: how large,
// in halves of the blade's width.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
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
// Half the blade's width, in strips along it (they are drawn out 1.9 times).
const HALVES: f32 = 11.9;
const COLD: vec3<f32> = vec3<f32>(0.80, 0.86, 1.0);
const DUSK: vec3<f32> = vec3<f32>(0.36, 0.22, 0.85);

// How things fall toward the hole, as water runs to a drain between two
// walls: `z` from it, x along the blade, y across, the walls at y = -1 and 1.
// x: which stream (going round, twice); y: how long it still has to fall;
// z: how fast it goes there.
fn fall(z: vec2<f32>, turn: f32) -> vec3<f32> {
    let a = clamp(z.x * 1.5708, -20.0, 20.0);
    let b = z.y * 1.5708;
    let sh = sinh(a);
    let ch = cosh(a);
    let near = sh * sh + sin(b) * sin(b);
    let which = atan2(ch * sin(b), sh * cos(b)) + turn * exp(-1.6 * length(z));
    let speed = sqrt((sh * sh + cos(b) * cos(b)) / max(near, 1e-4));
    return vec3<f32>(which / 3.14159265, 0.5 * log(1.0 + near), speed);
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

    // From the hole, in halves of the blade's width: along, across.
    let run = length(vec2<f32>(ux.y, uy.y)) / max(length(vec2<f32>(dpdx(in.uv_b.x), dpdy(in.uv_b.x))), 1e-6);
    let z = vec2<f32>((in.uv_b.x - inside.extra.x) * run * HALVES, in.uv_b.y);
    let pixel = 2.0 * length(vec2<f32>(ux.x, uy.x)) + 1e-5;
    let r = length(z);
    let hole = inside.extra.y;
    let t = globals.time;

    // Which way those run on the strip.
    let sa = select(-1.0, 1.0, ux.x * dpdx(in.uv_b.y) + uy.x * dpdy(in.uv_b.y) >= 0.0);
    let sb = select(-1.0, 1.0, ux.y * dpdx(in.uv_b.x) + uy.y * dpdy(in.uv_b.x) >= 0.0);

    // What lies round it is drawn toward it.
    let pull = z / max(r * r, 0.12) * hole * hole * 0.55 * exp(-0.5 * r);
    let here = in.uv + vec2<f32>(sa * pull.y * 0.5, sb * pull.x / HALVES);
    let top = textureSampleGrad(emissive_texture, emissive_sampler, here, ux, uy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, here, ux, uy).rgb;

    // The painting's own relief; from afar it is smooth.
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let hop = 1.5 / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, here + vec2<f32>(hop.x, 0.0), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, here - vec2<f32>(hop.x, 0.0), ux, uy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, here + vec2<f32>(0.0, hop.y), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, here - vec2<f32>(0.0, hop.y), ux, uy).r,
    );
    // The steel leans in round the hole.
    let dent = smoothstep(hole * 1.8, hole, r) * 0.35;
    let inward = z / max(r, 1e-3);
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 1.3 * inside.look.z * near - (b * sb * inward.x + a * sa * inward.y) * dent);

    // Filaments, in two layers, over slower torn rags: they part round the
    // hole and curl in, quicker the nearer they come.
    let way = fall(z, 1.5);
    let du = vec2<f32>(pixel * way.z * 0.5, 0.0);
    let dv = vec2<f32>(0.0, pixel * 0.16);
    let long = way.y * 0.1;
    let line = textureSampleGrad(emissive_texture, emissive_sampler, vec2<f32>(fract(way.x), long + t * 0.10), du, dv).b;
    let fine = textureSampleGrad(emissive_texture, emissive_sampler, vec2<f32>(fract(way.x * 2.0 + 0.37), long * 1.5 + t * 0.17 + 0.4), du * 2.0, dv * 1.5).b;
    let rag = textureSampleGrad(emissive_texture, emissive_sampler, vec2<f32>(fract(way.x + 0.61), long * 0.8 + t * 0.08), du, dv).g;
    // The scratches bend with them.
    let cut = textureSampleGrad(emissive_texture, emissive_sampler, vec2<f32>(fract(way.x + 0.2), long * 1.2), du, dv).r - 0.5;
    let close = exp(-0.3 * abs(z.x));
    // Thinner where they crowd together.
    let slim = 0.16 * smoothstep(3.0, 0.6, r);
    let pale = smoothstep(0.12 + slim, 0.8 + 0.15 * slim, line) * (0.34 + 1.5 * close * close);
    let dim = smoothstep(0.15 + slim, 0.85, fine) * (0.10 + 0.9 * close * close);

    // The hole, seen into: its wall below the lip, then nothing.
    let angle = atan2(z.y, z.x);
    let bite = 0.07 * sin(angle * 3.0 + 1.1) + 0.05 * sin(angle * 7.0 - 0.7) + 0.03 * sin(angle * 13.0 + 2.0);
    let edge = r - hole * (1.0 + bite);
    let soft = max(pixel, 0.02);
    let inside_it = smoothstep(soft, -soft, edge);
    let ray = -pbr.V;
    let slide = vec2<f32>(sb * dot(ray, b), sa * dot(ray, a)) / max(-dot(ray, normal), 0.35);
    let floor_at = z + slide * 0.34 * inside.look.w;
    let wall = smoothstep(-soft, soft, length(floor_at) - hole * (0.80 + bite)) * inside_it;
    // A thin lip, torn, bright on one side.
    let turned = smoothstep(-0.1, 1.0, sin(angle + 0.7 + 0.25 * sin(t * 0.4)));
    let thin = 0.008 + 0.022 * turned + pixel * 0.6;
    let torn = 0.25 + 0.75 * smoothstep(-0.3, 0.8, sin(angle * 5.0 - t * 1.3) + 0.8 * sin(angle * 11.0 + t * 0.9));
    let lip = exp(-(edge / thin) * (edge / thin)) * turned * torn * min(0.03 / thin, 1.0);

    // Black metal: its bevels worn bright and cold.
    let side = abs(in.uv_b.y);
    let bevel = smoothstep(0.70, 0.80, side);
    let drained = mix(0.55, 1.0, smoothstep(hole, 3.0, r)) * (1.0 - inside_it);
    let bent = 1.0 + 2.2 * cut * exp(-0.8 * r) * near;
    let steel = (art * 0.9 + 0.02) * vec3<f32>(0.86, 0.94, 1.08) * bent;
    pbr.material.base_color = vec4<f32>(steel * mix(1.0, 2.6, bevel) * drained, 1.0);
    pbr.material.metallic = 0.92 * (1.0 - inside_it);
    pbr.material.perceptual_roughness = clamp(mix(0.46, 0.33, bevel) - 0.5 * (top.r - 0.5), 0.25, 0.75);
    let lit = apply_pbr_lighting(pbr);

    // They pour over the lip and are gone in the dark.
    let over = mix(1.0, smoothstep(hole * 0.35, hole * 0.95, r), inside_it)
        // Beside it, at the edges, nothing falls: no bar there.
        * (1.0 - smoothstep(0.55, 0.9, side) * exp(-z.x * z.x * 12.0));
    let light = (COLD * pale * 1.15 + mix(DUSK, COLD, 0.3) * dim * 1.1 + DUSK * rag * 0.05 * close * smoothstep(1.2, 2.6, r)) * over
        + COLD * lip * 3.0;
    let within = art * wall * 0.35;

        var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb * (1.0 - inside_it) * mix(0.3, 1.0, smoothstep(hole, hole * 2.6, r)) + within + light * inside.look.x, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
