// Geodeheart: the blade (ADR 0200, `blade.rs`) under rock that has broken open
// on amethyst, a painted strip (scripts/vfx/geodeheart_strip.py) as Bevy's own
// material, lit by the scene. Color painting: what it is made of, alpha how
// high it stands. Data: R, G which way each facet leans, B how much it is
// rock, A how clear a facet is.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, lights},
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Inside {
    // How bright the light in it, how bright its flashes, how rough the rock,
    // how deep the hollow.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// The strip, in texels.
const TEXELS: vec2<f32> = vec2<f32>(768.0, 2400.0);
// How deep the hollow is, in strip widths.
const DEEP: f32 = 0.13;
const STEPS: i32 = 18;
// How much shorter the strip is laid along the blade: crystals stay chunky.
const SHORT: f32 = 1.45;

fn height(uv: vec2<f32>, ux: vec2<f32>, uy: vec2<f32>) -> f32 {
    return textureSampleGrad(base_color_texture, base_color_sampler, uv, ux, uy).a;
}

// How much a facet that looks along `n` throws light from `to` at the eye.
fn flash(n: vec3<f32>, v: vec3<f32>, to: vec3<f32>, tight: f32) -> f32 {
    return pow(max(dot(reflect(-v, n), normalize(to)), 0.0), tight);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let strip = vec2<f32>(in.uv.x, in.uv.y * SHORT + 0.12);
    let ux = dpdx(strip);
    let uy = dpdy(strip);
    var pbr = pbr_input_from_standard_material(in, is_front);
    // The blade's own faces, so that its ridge and bevels still part the light.
    let round = normalize(in.world_normal);
    let face = cross(dx, dy);
    let flat_way = face * sign(dot(face, round)) / max(length(face), 1e-12);
    let normal = normalize(mix(round, flat_way, 0.6));
    // The strip's own ways over the surface: a step of 1 across and along.
    let r1 = cross(dy, normal);
    let r2 = cross(normal, dx);
    let area = dot(dx, r1);
    let across = (ux.x * r1 + uy.x * r2) / select(area, 1e-12, abs(area) < 1e-12);
    let along = (ux.y * r1 + uy.y * r2) / select(area, 1e-12, abs(area) < 1e-12);
    let a = across / max(length(across), 1e-6);
    let b = along / max(length(along), 1e-6);
    // From afar a pixel holds many facets.
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(9.0, 2.0, texel);

    // Down the eye's ray into the hollow, to where it meets the crystal.
    let shape = vec2<f32>(1.0, TEXELS.x / TEXELS.y * SHORT / 1.9) * DEEP * inside.look.w;
    // Rock is a crust: only the hollow has depth.
    let first = textureSampleGrad(emissive_texture, emissive_sampler, strip, ux, uy).b;
    let ray = -pbr.V;
    // By the smooth surface, for at each small face the hollow would jump; and
    // less along the blade than across it.
    let down = vec2<f32>(dot(ray, a), dot(ray, b) * 0.2) / max(-dot(ray, round), 0.35) * shape * (1.0 - 0.85 * first);
    var at = strip;
    var over = 1.0;
    var last = 0.0;
    // By a softened height: on sharp steps the picture would tear.
    let sx = ux * 4.0 + vec2<f32>(6.0 / TEXELS.x, 0.0);
    let sy = uy * 4.0 + vec2<f32>(0.0, 6.0 / TEXELS.y);
    var gap = 1.0 - height(at, sx, sy);
    for (var k = 0; k < STEPS; k++) {
        if gap <= 0.0 { break; }
        last = gap;
        over -= 1.0 / f32(STEPS);
        at += down / f32(STEPS);
        gap = over - height(at, sx, sy);
    }
    at -= down / f32(STEPS) * clamp(-gap / max(last - gap, 1e-4), 0.0, 1.0);

    let art = textureSampleGrad(base_color_texture, base_color_sampler, at, ux, uy);
    let data = textureSampleGrad(emissive_texture, emissive_sampler, at, ux, uy);
    let rock = data.b;
    let crystal = 1.0 - rock;
    let deep = 1.0 - art.a;

    // The rock's relief by its height, the crystals' by their facets.
    let step = 1.5 / TEXELS;
    let h = vec2<f32>(
        height(at + vec2<f32>(step.x, 0.0), ux, uy) - height(at - vec2<f32>(step.x, 0.0), ux, uy),
        height(at + vec2<f32>(0.0, step.y), ux, uy) - height(at - vec2<f32>(0.0, step.y), ux, uy),
    );
    let lean = (data.rg * 2.0 - 1.0) * (0.35 + 0.65 * near);
    let n = normalize(normal
        - (a * h.x + b * h.y) * 1.5 * inside.look.z * near * mix(0.35, 1.0, rock)
        + (a * lean.x + b * lean.y) * 0.65 * crystal);
    pbr.N = n;

    // The rim throws its shadow into the hollow.
    let sun = lights.directional_lights[0].direction_to_light;
    let up = max(dot(sun, round), 0.0);
    let toward = vec2<f32>(dot(sun, a), dot(sun, b) * 0.5) / max(up, 0.35) * shape;
    var shade = 0.0;
    for (var k = 1; k <= 5; k++) {
        let part = f32(k) / 5.0 * 0.5;
        shade = max(shade, height(at + toward * part, sx, sy) - (art.a + part) - 0.03);
    }
    let open = 1.0 - 0.8 * clamp(shade * 7.0, 0.0, 1.0);
    // And little of the sky comes down into it.
    let sky = mix(1.0, 0.3, smoothstep(0.35, 1.0, deep) * crystal);

    // The arena's sun is strong and warm: darker, and purer where it is clear.
    let gray = dot(art.rgb, vec3<f32>(0.3, 0.5, 0.2));
    let tone = mix(max(mix(vec3<f32>(gray), art.rgb, 1.5), vec3<f32>(0.0)) * (0.42 + 0.7 * gray),
        art.rgb * (0.4 + 0.9 * gray) * vec3<f32>(0.94, 0.97, 1.0), rock);
    pbr.material.base_color = vec4<f32>(tone * open * sky, 1.0);
    pbr.material.metallic = 0.0;
    pbr.material.reflectance = vec3<f32>(mix(0.5, 0.3, rock));
    pbr.material.perceptual_roughness = mix(0.3, 0.92, rock);
    pbr.diffuse_occlusion = vec3<f32>(sky);
    pbr.specular_occlusion = mix(sky * open, 0.6, rock);
    let lit = apply_pbr_lighting(pbr);

    // Facets that catch a lamp, one after another as the blade turns.
    let clear = crystal * smoothstep(0.35, 0.8, data.a);
    let tight = mix(14.0, 70.0, near);
    let caught = flash(n, pbr.V, sun, tight) * (0.35 + 0.65 * open)
        + 0.7 * flash(n, pbr.V, vec3<f32>(-0.7, 0.35, 0.5), tight)
        + 0.5 * flash(n, pbr.V, vec3<f32>(0.75, 0.1, 0.55), tight);
    // A light goes slowly round, deep in the stone: some faces take it up as
    // others lose it.
    let t = globals.time * 0.55 + in.uv_b.x * 5.0;
    let lamp = normalize(a * cos(t) + b * sin(t) * 0.8 + normal * 0.45);
    let taken = max(dot(n, lamp), 0.0);
    let inner = pow(taken, 3.0) * smoothstep(0.15, 0.75, deep) * crystal;
    let hue = art.rgb / max(max(art.r, max(art.g, art.b)), 0.08);
    let violet = mix(vec3<f32>(0.36, 0.10, 0.85), hue, 0.35);

    let light = violet * inner * (0.10 + 0.9 * dot(art.rgb, vec3<f32>(0.4))) * 1.5 * inside.look.x
        + mix(vec3<f32>(0.72, 0.6, 1.0), vec3<f32>(1.0), 0.3) * caught * clear * 1.6 * inside.look.y;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
