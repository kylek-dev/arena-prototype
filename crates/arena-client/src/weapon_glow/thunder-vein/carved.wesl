// Thunder Vein set into a weapon's carving (`carved.rs`): the carving is full
// of violet light that seethes, and current runs out from it along the
// cracks, now down one, now down another. `extra`: how far the current runs
// (1 as made), how fast it changes, how dark and blue the steel is; the last
// unused.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import arena_client::weapon_glow::carving::{cloud, crack, currents, held, place};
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

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let map = textureSample(emissive_texture, emissive_sampler, in.uv);
    let steel = textureSample(base_color_texture, base_color_sampler, in.uv).rgb;
    let blur = fwidth(map.b);
    let here = in.color.xyz;
    let t = (globals.time + f32(get_tag(in.instance_index) & 1023u) * 0.731) * inside.extra.y;
    let far = map.g * 0.25;
    let full = smoothstep(0.12, 0.75, map.r);

    // The light in the carving.
    let seethe = cloud(here * 42.0 + vec3<f32>(t * 0.9, -t * 0.7, t * 0.5));
    let quiver = 0.92 + 0.08 * sin(t * 23.0) * sin(t * 7.3 + 1.0);
    let pool = full * (0.45 + 1.05 * seethe) * quiver;

    // Which cracks carry current now: some always a little, a few a lot, and
    // a surge runs out along them from the carving.
    let which = cloud(here * 9.0 + vec3<f32>(0.0, t * 0.55, t * 0.23));
    let live = smoothstep(0.0, 0.35, 0.36 * inside.extra.x - far * 1.5 + (which - 0.5) * 1.5);
    let surge = pow(0.5 + 0.5 * sin(far * 70.0 - t * 9.0 + which * 9.0), 6.0);
    let line = crack(map.b, 0.13, blur);
    let halo = pow(1.0 - clamp(map.b, 0.0, 1.0), 2.0);
    let power = live * (0.6 + 1.0 * surge) * quiver;

    let violet = vec3<f32>(0.17, 0.12, 1.0);
    let white = vec3<f32>(0.70, 0.76, 1.0);
    let core = clamp(max(pool, line * power), 0.0, 1.6);
    let bright = violet * core * 2.0 + white * pow(core, 3.0) * 1.5;
    let close = smoothstep(0.024, 0.0, far) * (1.0 - full);
    let spill = violet * (close * 0.34 + halo * power * 0.30) * (1.0 - full) * quiver;

    let dark = mix(vec3<f32>(1.0), vec3<f32>(0.24, 0.26, 0.40), inside.extra.z * held(here, far, in.color.w));
    pbr.material.base_color = vec4<f32>(steel * dark * (1.0 - full), 1.0);
    let lit = lit_by_scene(pbr);

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + currents(place(in), bright) * inside.look.x + spill * inside.look.y, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
