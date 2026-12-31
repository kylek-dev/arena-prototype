// Smoke, ground mist and the glow of damp air round a light (ADR 0195,
// `vapour.rs`). Soft at every edge, gone before the camera is in it; no
// depth is read, so both renderers draw the same.
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Vapour {
    // Its colour, and how thick or bright it is.
    colour: vec4<f32>,
    // The light on it at its foot (smoke), or toward the sun (mist).
    lit: vec4<f32>,
    // The wind (m/s, x and z), and which it is: 0 smoke, 1 mist, 2 glow.
    wind: vec4<f32>,
};

@group(3) @binding(0) var<uniform> vapour: Vapour;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    // Across, -1 to 1, and up a plume (0 to 1) or across the other way.
    @location(1) corner: vec2<f32>,
    // A sheet of mist's thickness and seed.
    @location(2) numbers: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) at: vec2<f32>,
    // Smoke: height over the fire (m), half width (m), a seed, a share.
    @location(2) numbers: vec4<f32>,
};

fn facing(at: vec3<f32>) -> vec3<f32> {
    let side = cross(vec3(0.0, 1.0, 0.0), view.world_position - at);
    return side / max(length(side), 0.001);
}

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = get_world_from_local(in.instance);
    let origin = world_from_local[3].xyz;
    let size = length(world_from_local[0].xyz);
    let seed = fract(origin.x * 0.37 + origin.z * 0.61) * 40.0;
    out.at = in.corner;
    out.numbers = in.numbers;
    let kind = vapour.wind.w;
    if kind < 0.5 {
        // A candle's thread, or a fire's plume.
        let small = size < 0.2;
        let height = select(2.6 + 1.8 * size, 5.0 * size, small);
        let up = in.corner.y;
        let rise = height * up;
        let bend = height * pow(up, 1.6);
        let sway = 0.07 * bend * vec3(sin(globals.time * 0.9 - up * 5.0 + seed), 0.0, cos(globals.time * 0.7 - up * 4.0 + seed));
        let drift = vec3(vapour.wind.x, 0.0, vapour.wind.y) * bend * 0.9;
        let middle = origin + vec3(0.0, rise, 0.0) + drift + sway;
        let half_width = select(size * (0.5 + 0.5 * up) + 0.6 * up, size * (0.12 + 0.5 * up), small);
        out.world = middle + facing(middle) * in.corner.x * half_width;
        out.numbers = vec4(rise, half_width, seed, select(1.0, 0.35, small));
    } else if kind < 1.5 {
        out.world = in.position;
    } else {
        // Turned to the camera, and a little toward it.
        let to_eye = view.world_position - origin;
        let away = max(length(to_eye), 0.001);
        let right = facing(origin);
        let up = cross(to_eye / away, right);
        let radius = 1.0 + 1.1 * size;
        out.world = origin + to_eye / away * min(0.3, 0.5 * away) + (right * in.corner.x + up * in.corner.y) * radius;
        out.numbers = vec4(radius, 0.0, seed, 1.0);
    }
    out.clip = view.clip_from_world * vec4(out.world, 1.0);
    return out;
}

fn hash(cell: vec2<f32>) -> f32 {
    let at = vec2<i32>(floor(cell + 0.5));
    let n = (u32(at.x) * 1597334677u) ^ (u32(at.y) * 3812015801u);
    let state = n * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return f32(((word >> 22u) ^ word) >> 8u) / 16777215.0;
}

fn noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(cell), hash(cell + vec2(1.0, 0.0)), u.x),
        mix(hash(cell + vec2(0.0, 1.0)), hash(cell + vec2(1.0, 1.0)), u.x),
        u.y,
    );
}

fn smoke(in: VertexOutput, away: f32) -> vec4<f32> {
    let time = globals.time;
    let across = in.at.x * in.numbers.y;
    let rise = in.numbers.x;
    // Smaller threads turn faster and closer.
    let scale = select(1.0, 9.0, in.numbers.w < 0.5);
    let p = vec2(across * 1.6, rise * 0.7 - time * 0.8) * scale + in.numbers.z;
    // Threads that wander apart as they climb, torn by finer turns.
    let slow = vec2(0.0, rise * 0.55 - time * 0.5) * scale + in.numbers.z;
    let loose = 0.25 + 1.5 * in.at.y;
    let first = (noise(slow) - 0.5) * loose;
    let second = (noise(slow * 1.3 + 17.0) - 0.5) * loose;
    let torn = (noise(p * 2.4) - 0.5) * 0.5 * loose;
    let width = 0.3 + 0.3 * in.at.y;
    let a = (in.at.x - first + torn) / width;
    let b = (in.at.x - second - torn) / (width * 0.7);
    let folds = noise(p * 1.7 + torn * 2.0) * 0.6 + noise(p * 4.3) * 0.4;
    let wisps = min(exp(-a * a) + 0.8 * exp(-b * b), 1.0) * smoothstep(0.2, 0.5, folds);
    let edge = 1.0 - smoothstep(0.65, 1.0, abs(in.at.x));
    let ends = smoothstep(0.04, 0.2, in.at.y) * pow(max(1.0 - in.at.y, 0.0), 0.6);
    let cover = vapour.colour.a * edge * ends * wisps * in.numbers.w * smoothstep(select(2.0, 0.6, in.numbers.w < 0.5), select(6.5, 2.0, in.numbers.w < 0.5), away);
    // The flame lights it from below.
    let colour = vapour.colour.rgb + vapour.lit.rgb * exp(-rise * 1.3);
    return vec4(colour * cover, cover);
}

fn mist(in: VertexOutput, away: f32, eye: vec3<f32>) -> vec4<f32> {
    let time = globals.time;
    let drift = vapour.wind.xy * time;
    let p = (in.world.xz - drift) * 0.16 + in.numbers.y;
    let turn = noise(p * 1.3 + time * 0.02);
    let banks = noise(p + turn * 0.9) * 0.6 + noise(p * 2.6 - turn + time * 0.015) * 0.28 + noise(p * 6.1 + turn) * 0.12;
    let edge = (1.0 - in.at.x * in.at.x) * (1.0 - in.at.y * in.at.y);
    if in.numbers.z > 0.5 {
        // The cloud round the crag's foot: broad heaps, gone well before
        // its sheets end, so no edge or blotch shows on the sea beyond.
        let q = (in.world.xz - drift * 1.5) * 0.045 + in.numbers.y;
        let fold = noise(q * 1.7 + time * 0.01);
        let heaps = noise(q + fold * 0.7) * 0.55 + noise(q * 2.3 - fold) * 0.3 + noise(q * 5.1 + fold) * 0.15;
        let foot = max(1.0 - dot(in.at, in.at), 0.0);
        let thick = in.numbers.x * foot * foot * smoothstep(0.15, 0.85, heaps) * min(0.35 / max(abs(eye.y), 0.05), 1.2);
        let cover = min(1.0 - exp(-vapour.colour.a * thick), 0.75);
        return vec4(vapour.colour.rgb * vec3(0.62, 0.68, 0.80) * cover, cover);
    }
    // Seen along its layer there is more of it, up to a point.
    let depth = min(0.35 / max(abs(eye.y), 0.05), 1.6);
    let thick = in.numbers.x * edge * smoothstep(0.38, 0.72, banks) * depth * smoothstep(2.0, 9.0, away);
    let cover = min(1.0 - exp(-vapour.colour.a * thick), 0.6);
    return vec4(vapour.colour.rgb * cover, cover);
}

fn glow(in: VertexOutput, away: f32) -> vec4<f32> {
    let off = dot(in.at, in.at);
    let soft = pow(max(1.0 - off, 0.0), 3.0);
    let curl = 0.75 + 0.5 * noise(in.at * 1.6 + vec2(globals.time * 0.06, in.numbers.z));
    let light = soft * curl * vapour.colour.a * smoothstep(1.0, 5.0, away);
    return vec4(vapour.colour.rgb * light, 0.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let to_eye = view.world_position - in.world;
    let away = length(to_eye);
    if vapour.wind.w < 0.5 {
        return smoke(in, away);
    }
    if vapour.wind.w < 1.5 {
        return mist(in, away, to_eye / max(away, 0.001));
    }
    return glow(in, away);
}
