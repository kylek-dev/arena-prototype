// A weapon glow (ADR 0150, `weapon_glow.rs`): the blade of a held weapon
// drawn again over its steel, twice. The shell lies on the steel: light
// over the blade's faces, running up it toward the tip, a white-hot line
// along the cutting edge, broken in places, and a bright outline where the
// eye grazes it. The halo stands out round it along the blade's smoothed
// normals, coming to a point at the tip: soft light that fades toward its
// own outline, torn by smoke drifting up through it.
//
// Only the part the weapon model marks as its `Glow` is drawn (the whole
// blade, or a staff's head), all of it. Each vertex carries where on that
// part it is (how far along, from the heel's 0 at the guard to the tip's
// 1, and how near its edge, from the middle's 0 to the edge's 1) and the
// part's length, all measured from the part itself, so the same numbers
// fit a dagger, a greatsword and a crystal. Everything is drawn from numbers, with no
// texture or storage buffer: WebGPU and WebGL2 show the same. The result
// is premultiplied: the light adds, and covers what is behind it as much as
// `cover` says, so its colour holds over the pale floor.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag, mesh_normal_local_to_world};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Glow {
    // The white-hot edge (linear); w: the edge line's brightness.
    core: vec4<f32>,
    // The blade's light; w: its brightness over the faces.
    glow: vec4<f32>,
    // The outline's brightness, the halo's, how far the halo stands out
    // (m), and how much the light covers.
    light: vec4<f32>,
    // How deep it breathes, breaths a second, blade lengths a second its
    // light runs up the blade, how broken its edge line is.
    moves: vec4<f32>,
    // x: 1 for the halo, 0 for the shell.
    mode: vec4<f32>,
};

@group(3) @binding(0) var<uniform> glow: Glow;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Up the blade, 0 to 1, and toward its cutting edge, 0 to 1.
    @location(2) blade: vec2<f32>,
    // The blade's length (m).
    @location(3) size: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) blade: vec2<f32>,
    @location(3) @interpolate(flat) length: f32,
    @location(4) @interpolate(flat) seed: f32,
};

const TAU: f32 = 6.2831853;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let normal = normalize(mesh_normal_local_to_world(v.normal, v.instance));
    let along = v.blade.x;
    var out_by = 0.0015;
    if glow.mode.x > 0.5 {
        // Out from the steel, coming to a point at the tip and rising
        // quickly out of the guard.
        let taper = (1.0 - 0.75 * smoothstep(0.7, 1.0, along)) * (0.35 + 0.65 * smoothstep(0.0, 0.06, along));
        out_by = glow.light.z * taper;
    }
    let world = (model * vec4<f32>(v.position, 1.0)).xyz + normal * out_by;
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = normal;
    out.blade = v.blade;
    out.length = v.size.x;
    out.seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    return out;
}

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

// Smooth noise, 0 to 1.
fn noise(p: vec3<f32>) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let low = mix(
        mix(hash(cell), hash(cell + vec3(1.0, 0.0, 0.0)), u.x),
        mix(hash(cell + vec3(0.0, 1.0, 0.0)), hash(cell + vec3(1.0, 1.0, 0.0)), u.x),
        u.y,
    );
    let high = mix(
        mix(hash(cell + vec3(0.0, 0.0, 1.0)), hash(cell + vec3(1.0, 0.0, 1.0)), u.x),
        mix(hash(cell + vec3(0.0, 1.0, 1.0)), hash(cell + vec3(1.0, 1.0, 1.0)), u.x),
        u.y,
    );
    return mix(low, high, u.z);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let along = in.blade.x;
    let edge = in.blade.y;
    let t = globals.time;
    let eye = normalize(view.world_position - in.world);
    let facing = abs(dot(normalize(in.normal), eye));
    // It breathes, each blade in its own time.
    let breath = 0.5 + 0.5 * sin(t * glow.moves.y * TAU + in.seed * 5.0);
    let pulse = 1.0 - glow.moves.x * breath;
    // The whole part shines, from the guard to the tip; only the halo
    // softens where it leaves the guard.
    let rise = 0.5 + 0.5 * smoothstep(0.0, 0.06, along);
    // Metres up the blade, running toward the tip.
    let up = (along - t * glow.moves.z) * in.length;

    if glow.mode.x > 0.5 {
        // Smoke drifting up through the halo tears it into wisps.
        let drift = in.world * 14.0 - vec3<f32>(0.0, t * 1.1, 0.0) + vec3<f32>(in.seed);
        let smoke = noise(drift) * 0.6 + noise(drift * 2.3 + vec3<f32>(5.1)) * 0.4;
        let wisp = smoothstep(0.28, 0.8, smoke);
        // Fades toward its own outline, so it has none.
        let soft = pow(facing, 1.3);
        let h = glow.light.y * soft * (0.3 + 0.7 * wisp) * pulse * rise;
        let colour = mix(glow.glow.rgb, glow.core.rgb, 0.12 * wisp) * h;
        return vec4<f32>(colour, clamp(h * glow.light.w * 0.5, 0.0, 0.9));
    }

    // Streaks of light running up the faces.
    let p = vec3<f32>(up * 24.0, edge * 3.0, in.seed);
    let streak = noise(p) * 0.65 + noise(p * vec3<f32>(2.7, 2.1, 1.0) + vec3<f32>(3.7)) * 0.35;
    // The cutting edge: a white-hot line, broken where the streaks thin.
    let line = smoothstep(0.6, 0.97, edge);
    let broken = mix(1.0, smoothstep(0.28, 0.62, streak), glow.moves.w);
    let rim = pow(1.0 - facing, 3.0);
    let face = glow.glow.w * (0.5 + 0.7 * streak);
    let hot = (glow.core.w * line * broken + glow.light.x * rim) * (0.5 + 0.7 * streak);
    let lit = (glow.glow.rgb * face + glow.core.rgb * hot) * pulse;
    // The steel under it is all but gone: the blade is its light.
    let cover = clamp(glow.light.w * (0.7 + 0.3 * streak) + hot * 0.15, 0.0, 1.0);
    return vec4<f32>(lit, cover);
}
