// Crimson Oath: ropes of blood round the blade (ADR 0200, `coil.rs`). The
// skin runs, swells and hangs down in drops that let go; what one sees is
// how much blood the eye looks through: near black where it is thick, bright
// red where it is thin or the light comes through it, with wet glints on top.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::{get_world_from_local, mesh_normal_local_to_world, get_tag},
    mesh_view_bindings::{view, globals, lights},
    pbr_bindings::material,
    pbr_functions::{calculate_view, main_pass_post_lighting_processing},
    pbr_types::pbr_input_new,
};

struct Flow {
    // How bright the light in it, how clear, how fast it runs, how far it
    // drips.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> flow: Flow;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // How far along its rope and how thick that is (m).
    @location(2) rope: vec2<f32>,
    // The number of the nearest place that drips, and how far from it; 9: the
    // drop that falls there.
    @location(3) drip: vec2<f32>,
    // The way along the rope.
    @location(4) way: vec4<f32>,
};

const DOWN: vec3<f32> = vec3<f32>(0.0, -1.0, 0.0);
// How much of a drop's time it hangs.
const HANGS: f32 = 0.74;
// What a metre of blood takes away of each color.
const TAKES: vec3<f32> = vec3<f32>(190.0, 1900.0, 1700.0);

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let own = f32(get_tag(v.instance) & 1023u) * 0.731;
    let t = globals.time * flow.look.z;
    var world = (model * vec4<f32>(v.at, 1.0)).xyz;
    var n = normalize(mesh_normal_local_to_world(v.normal, v.instance));
    let way = normalize((model * vec4<f32>(v.way.xyz, 0.0)).xyz);
    let run = v.rope.x;
    let rope = v.rope.y;

    // It sways as one, slowly.
    let sway = vec3<f32>(
        sin(run * 23.0 + t * 0.9 + own),
        sin(run * 31.0 - t * 1.15 + own * 1.7),
        sin(run * 27.0 + t * 0.73 + own * 2.3));
    world += sway * rope * 0.36;

    // A drop gathers, draws out a neck, and lets go.
    let rate = mix(0.2, 0.42, fract(v.drip.x * 5.71 + own));
    let p = fract(t * rate + v.drip.x * 7.3 + own);
    let gathers = clamp(p / HANGS, 0.0, 1.0);
    let after = max(p - HANGS, 0.0) / rate;
    let hangs = select(gathers * gathers * gathers, exp(-after * 26.0), p > HANGS);
    let far = 3.4 * rope * flow.look.w * hangs;
    if (v.drip.y > 8.0) {
        let falls = min(4.9 * after * after, 0.4);
        let size = rope * 0.36 * smoothstep(0.25, 0.8, gathers) * (1.0 - smoothstep(0.2, 0.27, after)) * min(flow.look.w, 1.0);
        let long = 1.0 + 0.5 * hangs + min(after * 4.0, 0.5);
        world += DOWN * (rope * 0.75 + 3.4 * rope * flow.look.w * select(hangs, 1.0, p > HANGS) + falls);
        world += n * size * vec3<f32>(1.0, long, 1.0);
        n = normalize(n / vec3<f32>(1.0, long, 1.0));
    } else {
        // Swellings that run along it.
        // Great slow ones, narrow and far apart, and small ones between.
        let a = run * 48.0 - t * 2.6 + own;
        let b = run * 150.0 - t * 3.9 + own * 3.0;
        let swell = 0.34 * exp(3.0 * (sin(a) - 1.0));
        world += n * rope * (swell - 0.07 + 0.05 * sin(b));
        n -= way * rope * (swell * 3.0 * 48.0 * cos(a) + 0.05 * 150.0 * cos(b));
        let under = max(dot(n, DOWN) / length(n), 0.0);
        let here = exp(-v.drip.y * v.drip.y) * smoothstep(0.1, 1.0, under);
        let hung = far * here * here;
        world += DOWN * hung;
        n = normalize(n) + way * hung * 2.0 * v.drip.y / (rope * 1.1) * under
            + (normalize(n) - DOWN * under) * hung / max(rope, 1e-4) * 0.8;
        n = normalize(n);
    }
    var out: VertexOutput;
    out.world_position = vec4<f32>(world, 1.0);
    out.position = view.clip_from_world * out.world_position;
    out.world_normal = n;
    out.uv = v.rope;
    out.uv_b = v.drip;
    // Where it is on the weapon, for what drifts inside it.
    out.world_tangent = vec4<f32>(v.at, own);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = v.instance;
    return out;
}

// Smooth, uneven, -1 to 1, and its slope.
fn folds(p: vec3<f32>) -> vec4<f32> {
    let a = p + 1.3 * sin(p.yzx * 0.71 + vec3<f32>(0.3, 1.9, 4.1));
    let s = sin(a);
    let c = cos(a);
    return vec4<f32>(c.x * s.y, c.y * s.z, c.z * s.x, (s.x * c.y + s.y * c.z + s.z * c.x) * 0.5);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Not the engine's whole lighting: a skin this dark only mirrors the sun,
    // and in WebGL2 that lighting takes seconds more to get ready.
    var pbr = pbr_input_new();
    pbr.material.flags = material.flags;
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.V = calculate_view(in.world_position, false);
    let t = globals.time * flow.look.z;
    let rope = max(in.uv.y, 5e-4);
    let at = in.world_tangent.xyz;
    let own = in.world_tangent.w;
    // Small folds of its surface, drawn along as it runs.
    let fine = folds(at * 330.0 + vec3<f32>(in.uv.x * 60.0 - t * 3.2 + own));
    let round = normalize(in.world_normal);
    let n = normalize(round + (fine.xyz - round * dot(fine.xyz, round)) * 0.15);
    let nv = clamp(dot(n, pbr.V), 0.0, 1.0);
    // How much of it the eye looks through, with thick clots drifting in it.
    let bent = refract(-pbr.V, n, 1.0 / 1.36);
    let clots = folds((at + (pbr.V + bent) * rope) * 190.0 + vec3<f32>(7.0 + own + in.uv.x * 40.0 - t * 2.1));
    // Even a thick rope is glass at its rim. A large weapon's is not black.
    let scale = sqrt(0.005 / rope);
    let through = 2.0 * rope * scale * max(-dot(bent, n) * 1.5 - 0.72, 0.02) * (1.0 + 0.7 * clots.w);
    let clear = exp(-TAKES * through / max(flow.look.y, 0.05));
    // The sun, and the light behind it: a round rope gathers the sun on its
    // far side.
    let sun = lights.directional_lights[0];
    let gathered = pow(clamp(dot(bent, sun.direction_to_light) * 0.5 + 0.5, 0.0, 1.0), 5.0)
        + pow(clamp(dot(-n, sun.direction_to_light), 0.0, 1.0), 2.0) * 0.6;
    let daylight = sun.color.rgb * view.exposure;
    let ambient = lights.ambient_color.rgb * view.exposure;
    let behind = daylight * gathered * 0.30 + ambient * 0.16 + vec3<f32>(1.0, 0.045, 0.04) * 0.24 * flow.look.x;
    // Light drawn to bright threads where its folds gather it, dark between.
    let threads = folds((at + bent * rope * 1.5) * vec3<f32>(300.0) + clots.xyz * 1.7 + vec3<f32>(own + t * 0.7));
    let caustic = pow(1.0 - min(abs(threads.w) * 1.5, 1.0), 4.0);
    // What it gives of its own where it is not wholly dark.
    let glow = vec3<f32>(0.022, 0.0002, 0.0006) * (0.35 + 0.65 * clots.w * clots.w) * flow.look.x;

    // A wet skin mirrors a pale sky above and little below.
    let mirrored = reflect(-pbr.V, n);
    // A small bright one, brightest at its heart, broken where it folds.
    let high = mirrored.y + 0.10 * fine.w;
    let window = pow(smoothstep(0.91, 1.02, high), 1.6) * smoothstep(-0.15, 0.25, fine.w);
    let graze = 0.035 + 0.965 * pow(1.0 - nv, 5.0);
    let sky = vec3<f32>(0.9, 0.86, 0.88) * (window * 1.6 + 0.05) * (0.25 + 1.2 * dot(ambient + daylight * 0.05, vec3<f32>(0.33)));
    let glint = pow(clamp(dot(n, normalize(sun.direction_to_light + pbr.V)), 0.0, 1.0), 420.0);
    let wet = sky * (graze * 0.3 + window * 0.42) + daylight * glint * 1.2;

    let cover = clamp(1.0 - 0.82 * clear.r + graze * 0.4 + window * 0.5, 0.0, 1.0);
    var out: FragmentOutput;
    out.color = vec4<f32>(behind * clear * (0.70 + 1.2 * caustic) + glow * (1.0 - clear.r) + wet, cover);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    out.color.a = cover;
    return out;
}
