// Hoarfrost Creep set into a weapon's carving (`carved.rs`): the carving is
// full of clear ice, lit from inside; rime has crept out from it over the
// steel, thick and white near it and ragged at its edge, and the cracks are
// frozen shut. `extra`: how far the rime has crept (1 as made), how bright
// the frozen cracks are, how cold the steel looks; the last unused.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import arena_client::weapon_glow::carving::{cloud, crack, held};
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
    let t = globals.time + f32(get_tag(in.instance_index) & 1023u) * 0.731;
    let far = map.g * 0.25;
    let hold = held(here, far, in.color.w);

    let broad = cloud(here * 15.0);
    let ragged = cloud(here * 52.0 + broad * 2.0);
    let grain = cloud(here * 210.0);
    let full = smoothstep(0.25, 0.75, map.r);
    // Grooves off the emblem hold rime too, where it lies.
    let groove = smoothstep(0.08, 0.4, map.r) * (1.0 - full);

    // The rime: from the emblem out, and ragged where it ends.
    let reach = 0.62 * inside.extra.x - far * 9.5 + (broad - 0.5) * 1.5 + (ragged - 0.5) * 0.9;
    let rime = max(smoothstep(0.42, 0.95, reach) * 0.8, groove * hold * smoothstep(0.35, 0.6, broad)) * (1.0 - full);
    let thick = rime * (0.55 + 0.45 * grain);

    // It stands up from the steel.
    let height = thick * 0.0022 * inside.look.z;
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let r1 = cross(dy, pbr.N);
    let r2 = cross(pbr.N, dx);
    let area = dot(dx, r1);
    let slope = (dpdx(height) * r1 + dpdy(height) * r2) * sign(area);
    pbr.N = normalize(max(abs(area), 1e-9) * pbr.N - slope);

    let chilled = mix(steel, steel * vec3<f32>(0.26, 0.46, 0.62), inside.extra.z * hold);
    let frost = mix(vec3<f32>(0.09, 0.22, 0.34), vec3<f32>(0.42, 0.58, 0.68), smoothstep(0.38, 0.72, grain));
    pbr.material.base_color = vec4<f32>(mix(chilled, frost, rime * 0.92) * (1.0 - full * 0.85), 1.0);
    pbr.material.metallic *= 1.0 - rime;
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.62, rime);
    let lit = lit_by_scene(pbr);

    // The ice in the carving: deep blue with paler clouds that drift slowly.
    let drift = cloud(here * 46.0 + vec3<f32>(0.0, t * 0.10, t * 0.05));
    let breath = 1.0 + 0.10 * sin(t * 0.7);
    let deep = mix(vec3<f32>(0.03, 0.42, 1.0), vec3<f32>(0.62, 1.0, 1.15), smoothstep(0.30, 0.66, drift));
    let ice = deep * full * (0.8 + 0.9 * drift) * 2.3 * breath;
    // The frozen cracks, brighter where the rime has reached them.
    let alive = smoothstep(-1.1, 0.2, reach);
    let vein = crack(map.b, 0.13, blur) * alive * (0.35 + 0.65 * ragged) * inside.extra.y;
    let veins = vec3<f32>(0.10, 0.52, 0.95) * vein * 1.35;
    let close = smoothstep(0.024, 0.0, far) * (1.0 - full);
    let spill = vec3<f32>(0.02, 0.15, 0.30) * (close * (0.7 + 0.6 * ragged) + 0.10 * rime) * breath;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + (ice + veins) * inside.look.x + spill * inside.look.y, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
