// Scrivened Steel: the blade (ADR 0200, `blade.rs`), blackened steel with signs
// cut deep into it, as Bevy's own material, lit by the scene. They light up in
// turn as a pen that nobody holds goes from the guard to the point, cool from
// white to red, and lie dead until it comes by again. Data painting
// (scripts/vfx/scrivened_steel_pack.py): R height; G how deep in a cut (over
// 0.5) or how near one (under it); B when the pen is there, along its row.
// Both paintings hold two strips side by side, so that no sign comes twice.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct Inside {
    // How bright the light in it, how bright its near metal, how high the
    // relief, how deep the cuts.
    look: vec4<f32>,
    // Seconds between two rows, rows between two pens, seconds it takes to
    // go from white to red.
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// One strip, in texels, and the rows of signs on it.
const TEXELS: vec2<f32> = vec2<f32>(384.0, 2400.0);
const ROWS: f32 = 9.0;
// How deep a cut goes, in strip widths.
const DEEP: f32 = 0.024;

fn chance(x: f32) -> f32 {
    return fract(sin(x * 12.9898 + 4.1) * 43758.547);
}

// What a cut gives off at `heat`: 0 nothing, 0.3 dull red, 0.6 orange, 1 white.
fn hot(heat: f32) -> vec3<f32> {
    let red = vec3<f32>(0.5, 0.03, 0.004) * pow(smoothstep(0.02, 0.42, heat), 1.5);
    let gold = vec3<f32>(2.3, 0.62, 0.06) * smoothstep(0.3, 0.72, heat);
    let white = vec3<f32>(3.4, 2.9, 2.0) * smoothstep(0.72, 0.95, heat);
    return red + gold + white;
}

// Where a place on the strip lies in the paintings.
fn packed(uv: vec2<f32>) -> vec2<f32> {
    let second = floor(fract(uv.y * 0.5) * 2.0);
    return vec2<f32>((clamp(uv.x, 0.004, 0.996) + second) * 0.5, uv.y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    let gx = ux * vec2<f32>(0.5, 1.0);
    let gy = uy * vec2<f32>(0.5, 1.0);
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

    // The bottom of a cut lies under the face, so it slides behind its lips.
    let top = textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv), gx, gy);
    let slide = vec2<f32>(dot(pbr.V, a), dot(pbr.V, b)) / max(dot(pbr.V, normal), 0.4);
    let sunk = smoothstep(0.42, 0.7, top.g) * DEEP * inside.look.w;
    let under = in.uv - slide * vec2<f32>(1.0, TEXELS.x / TEXELS.y / 1.9) * sunk;
    let low = textureSampleGrad(emissive_texture, emissive_sampler, packed(under), gx, gy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, packed(in.uv), gx, gy).rgb;

    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let step = 1.5 / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv + vec2<f32>(step.x, 0.0)), gx, gy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv - vec2<f32>(step.x, 0.0)), gx, gy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv + vec2<f32>(0.0, step.y)), gx, gy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv - vec2<f32>(0.0, step.y)), gx, gy).r,
    );
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 2.2 * inside.look.z * near);

    let cut = smoothstep(0.5, 0.56, top.g);
    let side = abs(in.uv_b.y);
    let edge = smoothstep(0.9, 0.98, side);
    pbr.material.base_color = vec4<f32>(art * mix(1.25, 0.8, cut), 1.0);
    pbr.material.metallic = mix(0.75, 0.1, cut);
    pbr.material.perceptual_roughness = mix(mix(0.46, 0.3, edge), 0.95, cut);
    let lit = lit_by_scene(pbr);

    // Which row this is, counted from the guard, and how long ago the pen
    // was at this place in it.
    let t = globals.time;
    let place = in.uv.y * ROWS;
    let sign_at = floor(place);
    let own = chance(sign_at);
    let beat = max(inside.extra.x, 0.1);
    let turns = max(inside.extra.y, 2.0) * beat;
    let write = beat * 1.15;
    let age = fract((t - sign_at * beat - low.b * write) / turns) * turns;
    // One in seven was cut too shallow and only smolders.
    let whole = select(1.0, 0.5, own < 0.16);
    let cool = max(inside.extra.z, 0.2) * (0.7 + 0.8 * own);
    let coals = 0.5 + 0.5 * sin(t * 1.7 + in.uv.x * 23.0 + place * 9.0) * sin(t * 1.1 + place * 17.0 - in.uv.x * 11.0);
    // White under the pen, then orange, then a red that dies unevenly.
    var heat = whole * (0.42 * exp(-age / (cool * 0.55)) + 0.72 * exp(-pow(age / (cool * 1.7), 2.0)));
    heat = max(heat, (0.13 + 0.2 * coals * own) * smoothstep(0.25, 0.6, own));
    heat *= 0.85 + 0.15 * coals;
    let bottom = smoothstep(0.55, 0.9, low.g);
    // White it is full of light; as it dies its bottom goes to clinker first
    // and only its walls and a few coals still burn.
    let clinker = smoothstep(0.12, 0.42, low.r);
    let whole_hot = smoothstep(0.62, 0.9, heat);
    let wall = smoothstep(0.98, 0.56, low.g);
    let burns = mix(mix(0.62, 1.0, wall) * (0.55 + 0.6 * clinker), 0.72 + 0.4 * bottom, whole_hot);
    // From afar a cut is thinner than a pixel: its light spreads over it.
    let seen = mix(smoothstep(0.42, 0.62, low.g), cut, near);
    // White only where it is deepest, orange up its walls.
    let core = mix(0.66, 1.0, smoothstep(0.66, 0.88, low.g));
    let pit = hot(heat * mix(0.85, core, near) * mix(1.0, burns, 0.35 + 0.65 * near)) * seen * mix(0.6, 1.05, max(clinker, whole_hot));
    // Its last few centimeters stay dark: no glowing dot at the point.
    let tip = smoothstep(0.9, 0.8, in.uv_b.x);
    // Its lips burn, and the metal by it takes some of the light.
    let by = clamp(top.g * 2.0, 0.0, 1.0) * (1.0 - cut);
    let lips = hot(heat * 0.72) * pow(by, 5.0) * (0.35 + 2.2 * clamp(top.r - 0.5, 0.0, 0.5));
    let shine = art * vec3<f32>(3.4, 1.15, 0.3) * by * by * smoothstep(0.35, 1.0, heat) * 1.5;
    // From afar the dying ones would only be speckle: the lit ones are left.
    let quiet = tip * mix(smoothstep(0.3, 0.6, heat), 1.0, near);
    let light = ((pit * mix(1.5, 1.0, near) + lips) * inside.look.x + shine * inside.look.y) * quiet;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
