// The mountains round the hub (ADR 0224, `peaks.rs`): the sea of fog under
// it and the rock spires that stand in the fog. Both are painted with the
// picture behind them, seen from the middle of the court, so what is solid
// and what is painted meet without an edge. No distance fog: its air is in
// the painting. Nothing here branches on the renderer.
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Peaks {
    // The fog's height (m), the painting's brightness, how high mist climbs
    // the spires (m) and how ragged it is (m).
    air: vec4<f32>,
    // The drift (m/s, east and south), how long one stretch of it is seen
    // (s), and how far the next one lies from it (m).
    drift: vec4<f32>,
    // The eddies: how far they carry (m), their size (m), how fast they
    // change (radians/s).
    eddies: vec4<f32>,
};

@group(3) @binding(0) var<uniform> peaks: Peaks;
@group(3) @binding(1) var painting: texture_cube<f32>;
@group(3) @binding(2) var painting_sampler: sampler;
// How freely the fog moves (red): not at all by a mountain's foot. Round the
// court from left to right, and outward by the logarithm of the distance.
@group(3) @binding(3) var free: texture_2d<f32>;
@group(3) @binding(4) var free_sampler: sampler;
@group(3) @binding(5) var rock: texture_2d<f32>;
@group(3) @binding(6) var rock_sampler: sampler;

const NEAREST: f32 = 100.0;
const FARTHEST: f32 = 40000.0;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    // On the spires' picture; the sea has -1.
    @location(1) uv: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    out.world = (get_world_from_local(in.instance) * vec4(in.position, 1.0)).xyz;
    out.clip = view.clip_from_world * vec4(out.world, 1.0);
    out.uv = in.uv;
    return out;
}

// The painting toward a place, as the middle of the court sees it. Cube
// textures are left-handed: z is turned, as Bevy's skybox does.
fn painted(place: vec3<f32>) -> vec3<f32> {
    return textureSample(painting, painting_sampler, place * vec3(1.0, 1.0, -1.0)).rgb;
}

fn freedom(at: vec2<f32>) -> f32 {
    let away = max(length(at), NEAREST);
    let uv = vec2(
        atan2(at.y, at.x) / 6.2831853 + 0.5,
        log(away / NEAREST) / log(FARTHEST / NEAREST),
    );
    return textureSampleLevel(free, free_sampler, uv, 0.0).r;
}

// Slow eddies of three sizes, none a multiple of another.
fn eddy(at: vec2<f32>, time: f32) -> vec2<f32> {
    let p = at / peaks.eddies.y;
    let t = time * peaks.eddies.z;
    return vec2(
        sin(p.y * 1.00 + t) + 0.6 * sin(p.y * 2.37 - p.x * 0.9 - t * 1.31) + 0.3 * sin(p.y * 4.91 + p.x * 2.1 + t * 1.77),
        cos(p.x * 1.13 - t * 0.89) + 0.6 * cos(p.x * 2.61 + p.y * 0.8 + t * 1.17) + 0.3 * cos(p.x * 5.23 - p.y * 1.9 - t * 1.59),
    );
}

fn turned(at: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2(at.x * c - at.y * s, at.x * s + at.y * c);
}

struct Stretch {
    at: vec2<f32>,
    share: f32,
};

// One of two stretches of drift that take turns: each carries the painting
// along with the wind, unseen as it begins again, from another place.
fn stretch(at: vec2<f32>, loose: f32, beat: f32) -> Stretch {
    let turn = floor(beat);
    let along = fract(beat);
    // So far and no farther: more would wring the fog round what holds it.
    let stray = sin(turn * 2.399 + 0.7) * peaks.drift.w / max(length(at), 5.0 * peaks.drift.w);
    let carried = peaks.drift.xy * (along - 0.5) * peaks.drift.z;
    var out: Stretch;
    out.at = turned(at, stray * loose) - carried * loose;
    out.share = 1.0 - abs(2.0 * along - 1.0);
    return out;
}

fn sea(at: vec2<f32>) -> vec3<f32> {
    let height = peaks.air.x;
    let away = length(at);
    let loose = freedom(at) * (1.0 - smoothstep(6000.0, 16000.0, away));
    let moved = at + eddy(at, globals.time) * peaks.eddies.x * loose;
    // Not everywhere at once.
    let beat = globals.time / peaks.drift.z + 0.23 * sin(at.x / 610.0 + 1.0) + 0.23 * sin(at.y / 530.0);
    let one = stretch(moved, loose, beat);
    let other = stretch(moved, loose, beat + 0.5);
    let blend = one.share * painted(vec3(one.at.x, height, one.at.y))
        + other.share * painted(vec3(other.at.x, height, other.at.y));
    // Two pictures over each other are flatter than one: that is given back,
    // round the colour the fog has here on the whole.
    let whole = textureSampleLevel(painting, painting_sampler, vec3(at.x, height, -at.y), 5.0).rgb;
    let flatter = sqrt(one.share * one.share + other.share * other.share);
    let full = max(whole + (blend - whole) / flatter, blend * 0.5);
    return mix(blend, full, loose);
}

fn hash(cell: vec3<f32>) -> f32 {
    let at = vec3<i32>(cell);
    let n = (u32(at.x) * 1597334677u) ^ (u32(at.y) * 3812015801u) ^ (u32(at.z) * 2798796415u);
    let state = n * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return f32(((word >> 22u) ^ word) >> 8u) / 16777215.0;
}

fn noise(p: vec3<f32>) -> f32 {
    let c = floor(p);
    let f = p - c;
    let u = f * f * (3.0 - 2.0 * f);
    let low = mix(
        mix(hash(c), hash(c + vec3(1.0, 0.0, 0.0)), u.x),
        mix(hash(c + vec3(0.0, 0.0, 1.0)), hash(c + vec3(1.0, 0.0, 1.0)), u.x),
        u.z,
    );
    let high = mix(
        mix(hash(c + vec3(0.0, 1.0, 0.0)), hash(c + vec3(1.0, 1.0, 0.0)), u.x),
        mix(hash(c + vec3(0.0, 1.0, 1.0)), hash(c + vec3(1.0, 1.0, 1.0)), u.x),
        u.z,
    );
    return mix(low, high, u.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Every texture is read before the branch: WebGPU asks for it.
    let stone = textureSample(rock, rock_sampler, in.uv).rgb;
    let behind = painted(in.world);
    var colour = sea(in.world.xz);
    if in.uv.x >= 0.0 {
        // Mist climbs the spire's foot and drifts past it, until there is
        // only the fog the painting has there.
        let drift = vec3(peaks.drift.x, -0.4, peaks.drift.y) * globals.time;
        let p = (in.world - drift) / vec3(70.0, 38.0, 70.0);
        let wisps = noise(p) * 0.6 + noise(p * 2.7 + 9.0) * 0.28 + noise(p * 6.1 + 4.0) * 0.12;
        let above = in.world.y - peaks.air.x + (wisps - 0.5) * peaks.air.w;
        let clear = smoothstep(0.0, peaks.air.z, above);
        colour = mix(behind, stone, clear);
    }
    return vec4(colour * peaks.air.y * view.exposure, 1.0);
}
