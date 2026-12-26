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

    // What lies round it is drawn toward it.
    let pull = z / max(r * r, 0.12) * hole * hole * 0.55 * exp(-0.5 * r);
    let here = in.uv + vec2<f32>(pull.y * 0.5, pull.x / HALVES);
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
    let dent = smoothstep(hole * 2.2, hole, r) * 0.9;
    let inward = z / max(r, 1e-3);
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 1.8 * inside.look.z * near - (b * inward.x + a * inward.y) * dent);

    // Streams, in two layers: fine quick threads over slower torn rags.
    let way = fall(z, 1.3);
    let du = vec2<f32>(pixel * way.z * 0.5, 0.0);
    let dv = vec2<f32>(0.0, pixel * 0.16);
    let long = way.y * 0.1;
    let line = textureSampleGrad(emissive_texture, emissive_sampler, vec2<f32>(fract(way.x), long + t * 0.13), du, dv).b;
    let fine = textureSampleGrad(emissive_texture, emissive_sampler, vec2<f32>(fract(way.x + 0.37), long * 1.4 + t * 0.21 + 0.4), du, dv * 1.4).b;
    let rag = textureSampleGrad(emissive_texture, emissive_sampler, vec2<f32>(fract(way.x + 0.61), long * 0.8 + t * 0.08), du, dv).g;
    // Faint at the blade's ends, drawn out and brighter the nearer they come.
    let close = exp(-0.34 * abs(z.x));
    let streams = (pow(line, 2.6) * 2.1 + pow(fine, 4.0) * 0.7) * (0.22 + 2.6 * close * close * close);
    let veil = rag * (0.008 + 0.16 * close * close * close);

    // The hole: black, its lip a thin torn ring, brighter to one side, that turns.
    let angle = atan2(z.y, z.x);
    let bite = 0.05 * sin(angle * 3.0 + t * 1.1) + 0.035 * sin(angle * 7.0 - t * 1.7);
    let edge = r - hole * (1.0 + bite);
    let inside_it = smoothstep(max(pixel, 0.03), -max(pixel, 0.03), edge);
    let turned = 0.5 + 0.5 * sin(angle + t * 0.5);
    let thin = 0.010 + 0.034 * turned * turned + pixel;
    let ragged = (0.12 + turned * turned) * (0.45 + 0.55 * smoothstep(-0.4, 0.9, sin(angle * 5.0 - t * 2.3) + 0.7 * sin(angle * 11.0 + t * 1.3)));
    let lip = exp(-(edge / thin) * (edge / thin)) * ragged + 0.035 * exp(-max(edge, 0.0) * 5.0);

    let drained = mix(0.5, 1.0, smoothstep(hole, 3.5, r)) * (1.0 - inside_it);
    pbr.material.base_color = vec4<f32>(art * 0.36 * drained, 1.0);
    pbr.material.metallic = 0.45 * drained;
    pbr.material.perceptual_roughness = 0.62;
    let lit = apply_pbr_lighting(pbr);

    let side = abs(in.uv_b.y);
    let rim = smoothstep(0.86, 1.0, side) * (0.02 + 0.10 * close);
    let light = mix(DUSK, COLD, clamp(0.25 + streams, 0.0, 1.0)) * streams
        + mix(DUSK, COLD, 0.25) * veil
        + mix(DUSK, COLD, 0.6) * rim * inside.look.y;
    let shown = (light * inside.look.x) * (1.0 - inside_it) + mix(COLD, DUSK, 0.15) * lip * 3.2 * inside.look.x * smoothstep(-0.12, 0.0, edge + 0.06);

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb * (1.0 - inside_it) * mix(0.35, 1.0, drained) + shown, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
