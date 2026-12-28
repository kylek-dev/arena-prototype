// Ember Temper set into a weapon's carving (`carved.rs`): the carving stands
// full of molten metal that turns over slowly, thin cracks run out from it
// with the heat dying along them, and the steel between stays dark steel,
// sooty where it is near. `extra`: how far the cracks run (1 as made), how
// fast the melt turns over, how sooty the steel is; the last unused.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import arena_client::weapon_glow::carving::{cloud, crack, evened, held};
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_tag,
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct Inside {
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// Dull red, orange, then yellow, never white.
fn melt(heat: f32) -> vec3<f32> {
    let h = clamp(heat, 0.0, 1.2);
    return vec3<f32>(2.6 * h * h + 0.25 * h, 1.25 * pow(h, 3.6), 0.22 * pow(h, 7.0));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let map = textureSample(emissive_texture, emissive_sampler, in.uv);
    let steel = textureSample(base_color_texture, base_color_sampler, in.uv).rgb;
    let blur = fwidth(map.b);
    let here = in.color.xyz;
    let t = globals.time + f32(get_tag(in.instance_index) & 1023u) * 0.731;
    let far = map.g * 0.25;
    let hold = held(here, far, in.color.w);

    // The melt: slow, darker skins drifting on it.
    let turn = t * 0.05 * inside.extra.y;
    let rough = cloud(here * 34.0 + vec3<f32>(0.0, -turn * 9.0, turn * 4.0));
    let skins = cloud(here * 70.0 + rough * 2.2 + vec3<f32>(turn * 7.0, 0.0, 0.0));
    let breath = 1.0 + 0.08 * sin(t * 1.1) * sin(t * 0.47 + 1.0);
    let full = smoothstep(0.12, 0.75, map.r);
    let pool = full * (0.60 + 0.62 * skins) * breath;

    // The cracks: hot by the carving, dying outward, now farther, now less.
    let uneven = cloud(here * 13.0 + vec3<f32>(0.0, t * 0.035, 0.0));
    let alive = smoothstep(0.0, 0.42, 0.40 * inside.extra.x - far * 1.9 + (uneven - 0.5) * 0.75);
    let line = crack(map.b, 0.17, blur);
    let warm = crack(map.b, 0.75, blur);
    let vein = line * alive * (0.62 + 0.40 * skins) * mix(0.75, 1.1, smoothstep(0.12, 0.0, far));

    let heat = max(pool, vein);
    // What it lights of the steel beside it, close.
    let close = smoothstep(0.022, 0.0, far) * (1.0 - full);
    let spill = vec3<f32>(0.30, 0.035, 0.002) * (close * (0.35 + 0.5 * rough) + 0.35 * warm * alive) * breath;

    let soot = hold * inside.extra.z * max(0.42 + 0.2 * uneven, max(smoothstep(0.13, 0.0, far) * (0.7 + 0.45 * uneven), warm * alive));
    pbr.material.base_color = vec4<f32>(evened(steel, hold, in.color.w) * (1.0 - 0.72 * clamp(soot, 0.0, 1.0)) * (1.0 - full), 1.0);
    let lit = lit_by_scene(pbr);
    let light = melt(heat) * inside.look.x + spill * inside.look.y;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
