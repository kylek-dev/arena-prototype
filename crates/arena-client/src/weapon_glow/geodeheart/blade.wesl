// Geodeheart: the blade (ADR 0200, `blade.rs`) under rock that has broken open
// on a deep hollow lined with amethyst, a strip (scripts/vfx/geodeheart_strip.py)
// as Bevy's own material, lit by the scene. The eye's ray goes down into the
// hollow and meets real facets there. Color painting: what it is made of,
// alpha how high it stands. Data: R, G which way each facet looks, B how much
// it is rock, A each facet's own number; on rock: where the crust is off.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    mesh_functions::get_world_from_local,
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, lights},
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct Inside {
    // How bright the light in it, how bright its flashes, how rough the rock,
    // how deep the hollow.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// The strip, in texels.
const TEXELS: vec2<f32> = vec2<f32>(640.0, 4096.0);
// How deep the hollow is, in strip widths.
const DEEP: f32 = 0.26;
const STEPS: i32 = 28;
// How much shorter the strip is laid along the blade: crystals stay chunky.
const SHORT: f32 = 0.67;

fn height(uv: vec2<f32>, ux: vec2<f32>, uy: vec2<f32>) -> f32 {
    return textureSampleGrad(base_color_texture, base_color_sampler, uv, ux, uy).a;
}

// How much a facet that looks along `n` throws light from `to` at the eye.
fn flash(n: vec3<f32>, v: vec3<f32>, to: vec3<f32>, tight: f32) -> f32 {
    return pow(max(dot(reflect(-v, n), normalize(to)), 0.0), tight);
}

// The one of the weapon's own three ways that is nearest to `to`.
fn own_way(model: mat4x4<f32>, to: vec3<f32>) -> vec3<f32> {
    let x = normalize(model[0].xyz);
    let y = normalize(model[1].xyz);
    let z = normalize(model[2].xyz);
    let near = vec3<f32>(dot(x, to), dot(y, to), dot(z, to));
    let far = abs(near);
    if far.x >= far.y && far.x >= far.z { return x * sign(near.x); }
    if far.y >= far.z { return y * sign(near.y); }
    return z * sign(near.z);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    var strip = vec2<f32>(in.uv.x, in.uv.y * SHORT);
    let ux = dpdx(strip);
    let uy = dpdy(strip);
    let torn = textureSample(base_color_texture, base_color_sampler, strip).a;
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
    // The hollow is cut into a flat slab, or it would jump at each small face
    // and at the blade's ridge: its ways are the weapon's own.
    let model = get_world_from_local(in.instance_index);
    let slab_a = own_way(model, a);
    let slab_b = own_way(model, b);
    let third = cross(slab_a, slab_b);
    let slab_n = third * sign(dot(third, round));
    // The point of any blade is bare steel, whatever part of the strip it gets:
    // there the strip's own bare stretch is laid. The crust ends broken.
    if in.uv_b.x + (torn - 0.8) * 0.05 > 0.90 {
        strip = vec2<f32>(strip.x, 0.885 + (in.uv_b.x - 0.90) * 0.5);
    }
    // From afar a pixel holds many facets.
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(9.0, 2.0, texel);

    // Down the eye's ray into the hollow, to where it meets the crystal: in
    // even steps, then by halves, so that no step shows as a level row.
    let shape = vec2<f32>(1.0, 768.0 / 2400.0 * SHORT / 1.9) * DEEP * inside.look.w;
    let ray = -pbr.V;
    let slant = vec2<f32>(dot(ray, slab_a), dot(ray, slab_b)) / max(-dot(ray, slab_n), 0.35);
    // None at the blade's own edges, where the picture ends.
    let down = slant * shape * smoothstep(0.0, 0.14, min(strip.x, 1.0 - strip.x));
    var low = 0.0;
    var high = 0.0;
    for (var k = 1; k <= STEPS; k++) {
        high = f32(k) / f32(STEPS);
        if 1.0 - high <= height(strip + down * high, ux, uy) { break; }
        low = high;
    }
    for (var k = 0; k < 5; k++) {
        let middle = (low + high) * 0.5;
        let clear = 1.0 - middle > height(strip + down * middle, ux, uy);
        low = select(low, middle, clear);
        high = select(middle, high, clear);
    }
    let at = strip + down * high;

    let art = textureSampleGrad(base_color_texture, base_color_sampler, at, ux, uy);
    let data = textureSampleGrad(emissive_texture, emissive_sampler, at, ux, uy);
    let rock = data.b;
    let crystal = 1.0 - rock;
    let steel = rock * smoothstep(0.3, 0.7, data.a);
    let deep = clamp(0.92 - art.a, 0.0, 1.0);

    // The rock's relief by its height; a crystal's facet looks its own way.
    let step = 1.5 / TEXELS;
    let h = vec2<f32>(
        height(at + vec2<f32>(step.x, 0.0), ux, uy) - height(at - vec2<f32>(step.x, 0.0), ux, uy),
        height(at + vec2<f32>(0.0, step.y), ux, uy) - height(at - vec2<f32>(0.0, step.y), ux, uy),
    );
    let looks = (data.rg * 2.0 - 1.0) * mix(0.6, 1.0, near);
    let facet = normalize(slab_a * looks.x + slab_b * looks.y + slab_n * sqrt(max(1.0 - dot(looks, looks), 0.02)));
    let rough = normalize(normal - (a * h.x + b * h.y) * 9.0 * inside.look.z * near * (1.0 - 0.35 * steel));
    let n = normalize(mix(facet, rough, rock));
    pbr.N = n;

    // A wall that falls away steeply has too few texels for its height: it
    // would be drawn out in stripes, so it is lost in the dark.
    let steep = crystal * smoothstep(0.03, 0.085, max(abs(h.x), abs(h.y) * 0.75) * mix(1.6, 1.0, near));
    let dim = 1.0 - 0.86 * steep * near;

    // The rim and the crystals throw their shadows.
    let sun = lights.directional_lights[0].direction_to_light;
    let up = max(dot(sun, slab_n), 0.0);
    let toward = vec2<f32>(dot(sun, slab_a), dot(sun, slab_b)) / max(up, 0.45) * shape;
    var shade = 0.0;
    for (var k = 1; k <= 7; k++) {
        let part = f32(k * k) / 49.0 * 0.6;
        shade = max(shade, (height(at + toward * part, ux, uy) - (art.a + part) - 0.015) / (0.05 + part * 0.25));
    }
    let open = 1.0 - 0.93 * clamp(shade, 0.0, 1.0);
    // And little of the sky comes down into it.
    let sky = mix(1.0, 0.16, smoothstep(0.08, 0.8, deep));

    // The arena's sun is strong and warm: darker, and purer where it is clear.
    let gray = dot(art.rgb, vec3<f32>(0.3, 0.5, 0.2));
    let tone = mix(art.rgb * vec3<f32>(0.9, 0.8, 1.0),
        mix(vec3<f32>(gray), art.rgb, mix(0.3, 0.62, near)) * (0.45 + 0.95 * gray) * vec3<f32>(0.94, 0.98, 1.04), rock);
    let bare = art.rgb * vec3<f32>(0.80, 0.84, 0.90);
    pbr.material.base_color = vec4<f32>(mix(tone * open * sky * dim * mix(1.7, 1.0, near), bare, steel), 1.0);
    pbr.material.metallic = 0.92 * steel;
    pbr.material.reflectance = vec3<f32>(mix(0.5, 0.3, rock));
    pbr.material.perceptual_roughness = mix(mix(0.2, 0.92, rock), 0.40, steel);
    pbr.diffuse_occlusion = vec3<f32>(sky);
    pbr.specular_occlusion = mix(mix(sky * open * dim, 0.6, rock), 0.9, steel);
    let lit = lit_by_scene(pbr);

    // Whole facets flash, one after another, as the blade or the eye turns:
    // from their face, and from a face inside the stone behind it.
    let clear = crystal * (0.35 + 0.65 * smoothstep(0.2, 0.7, data.a));
    let tight = mix(12.0, 48.0, near);
    let bent = strip + down * (high + 0.05) - vec2<f32>(looks.x, looks.y * 0.1128) * 0.045;
    let behind = textureSampleGrad(emissive_texture, emissive_sampler, bent, ux, uy).rg * 2.0 - 1.0;
    let inner_way = normalize(slab_a * behind.x + slab_b * behind.y + slab_n * 0.7);
    let left_lamp = vec3<f32>(-0.7, 0.35, 0.5);
    let right_lamp = vec3<f32>(0.75, 0.1, 0.55);
    let caught = flash(n, pbr.V, sun, tight) * open * 1.6
        + 0.5 * flash(n, pbr.V, left_lamp, tight)
        + 0.4 * flash(n, pbr.V, right_lamp, tight);
    let through = (flash(inner_way, pbr.V, sun, 9.0) * (0.3 + 0.7 * open)
        + 0.5 * flash(inner_way, pbr.V, left_lamp, 9.0) + 0.4 * flash(inner_way, pbr.V, right_lamp, 9.0)) * crystal;
    // A dim light travels in the depth of the stone, from the guard to the
    // point and out, and then it is dark for a while. Each crystal takes it up
    // from inside in its own moment.
    let round_trip = globals.time / 4.0;
    let place = fract(round_trip) * 1.75 - 0.25;
    let own = data.a * 0.24 - 0.12;
    let from_it = (in.uv_b.x + own - place) / 0.13;
    let lit_by = exp(-from_it * from_it);
    let lamp = normalize(b * sign(place - in.uv_b.x) * 0.8 + normal * 0.6);
    let taken = 0.35 + 0.65 * max(dot(n, lamp), 0.0);
    // It comes from the bottom: strong between the crystals' feet, and through
    // the faces that look aside.
    let aside = 1.0 - max(dot(n, pbr.V), 0.0);
    let inner = crystal * smoothstep(0.25, 0.95, deep) * (0.15 + 0.85 * aside * aside) * (mix(0.75, 0.2, near) + lit_by * taken * 1.6);
    let violet = vec3<f32>(0.36, 0.07, 0.85);

    // And now and then one facet throws a hard glint.
    let when = fract(globals.time * 0.21 + data.a * 37.0);
    let glint = crystal * smoothstep(0.55, 0.8, data.a) * smoothstep(0.03, 0.0, abs(when - 0.5)) * open;

    // From afar many facets share a pixel: their flashes even out to a sheen.
    let calm = mix(0.22, 1.0, near);
    let light = violet * inner * dim * 1.6 * inside.look.x
        + (vec3<f32>(0.42, 0.14, 0.85) * through * 0.55 + vec3<f32>(0.86, 0.78, 1.0) * (caught * clear * calm + glint * 1.6 * near) * dim) * inside.look.y;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
