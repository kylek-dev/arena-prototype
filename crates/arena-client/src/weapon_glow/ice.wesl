// The crystals of an infused blade (ADR 0200, `crystals.rs`): Bevy's own
// material under the scene's own lights and shadows, and over that what is
// seen inside the ice. The eye's ray is bent at the face it enters by and
// followed a little way through the crystal, past clouds and cracks that hang
// at their own depth, so they shift behind the faces as it turns. No copy of
// the scene and no depth is read: WebGPU and WebGL2 show the same.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_world_from_local,
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Inside {
    // The light in it; w: how strong.
    light: vec4<f32>,
    // Its brightest; w: how strongly its edges shine.
    core: vec4<f32>,
    // Its depths.
    deep: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), u.x), mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), u.x), mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

const STEPS: i32 = 5;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    // How far up the crystal, whether on a bevel, how thick it is (m).
    let up = in.uv.x;
    let bevel = in.uv.y;
    let thick = in.uv_b.x;
    let own = in.uv_b.y * 61.0;
    let normal = normalize(in.world_normal);
    let to_eye = pbr.V;
    let toward = clamp(dot(normal, to_eye), 0.0, 1.0);
    let graze = pow(1.0 - toward, 3.0);

    // In the weapon's own space, so that what is inside turns with it.
    let model = get_world_from_local(in.instance_index);
    let turn = transpose(mat3x3<f32>(model[0].xyz, model[1].xyz, model[2].xyz));
    let inside_at = turn * (in.world_position.xyz - model[3].xyz) + own;
    let way = turn * refract(-to_eye, normal, 1.0 / 1.31);

    // The foot is where the cold comes from: brightest there, clear above.
    let breath = 0.85 + 0.15 * sin(globals.time * 0.9 + own);
    let grain = 1.0 / max(thick, 0.004);
    let reach = thick * mix(1.5, 0.35, up);
    var gathered = 0.0;
    var white = 0.0;
    var clear = 1.0;
    for (var i = 0; i < STEPS; i++) {
        let s = (f32(i) + 0.6) / f32(STEPS);
        let q = inside_at + way * reach * s;
        let cloud = smoothstep(0.45, 0.8, noise(q * grain * 1.3));
        // Cracks are thin sheets: seen edge on they are lines.
        let sheet = (1.0 - smoothstep(0.0, 0.05, abs(noise(q * grain * vec3<f32>(0.8, 0.35, 0.8) + 17.0) - 0.5))) * smoothstep(0.5, 0.75, noise(q * grain * 0.7 + 41.0));
        gathered += clear * (0.25 + 0.75 * cloud) / f32(STEPS);
        white += clear * sheet * 0.5;
        clear *= 1.0 - 0.3 * cloud - 0.35 * sheet;
    }
    let glow = mix(0.1, 1.0, exp(-up * 2.2)) * breath;

    // Rime on the foot, where it broke from the blade, and in a few patches.
    let speck = noise(inside_at * grain * 5.0);
    let rime = smoothstep(0.6, 0.95, 0.8 * exp(-up * 9.0) + 0.5 * speck) * 0.8;

    pbr.material.base_color = vec4<f32>(
        mix(pbr.material.base_color.rgb * mix(0.6, 1.3, white), vec3<f32>(0.86, 0.92, 0.96), rime),
        clamp(max(max(0.86 + 0.14 * graze, rime), 1.0 - up * 0.2), 0.0, 1.0),
    );
    pbr.material.perceptual_roughness = mix(mix(0.12, 0.3, bevel), 0.85, rime);
    var out: FragmentOutput;
    let lit = apply_pbr_lighting(pbr);
    // The sky and the dark ground as a smooth face throws them back.
    let back = reflect(-to_eye, normal);
    let sky = mix(0.05, 1.0, smoothstep(-0.15, 0.75, back.y)) * (0.03 + 0.45 * graze) * (1.0 - rime);
    let inner = inside.light.rgb * gathered * glow * inside.light.w
        + mix(inside.light.rgb, inside.core.rgb, 0.7) * min(white, 1.0) * (0.12 + 0.6 * glow) * inside.light.w
        + inside.deep.rgb * 0.05;
    let shine = mix(inside.light.rgb, inside.core.rgb, 0.75) * bevel * (0.16 + 0.5 * glow) * inside.core.w;
    out.color = vec4<f32>(lit.rgb + inner * (1.0 - 0.75 * rime) + shine + mix(inside.light.rgb, vec3<f32>(0.6, 0.8, 0.95), 0.5) * sky * 0.4, lit.a);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
