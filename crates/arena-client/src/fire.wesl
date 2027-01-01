// The hub's flames (ADR 0086, `fire.rs`): soft additive blobs turned to the
// camera, every one a pure function of the time, its fire's seed and its own
// index, so the meshes never change (ADR 0233).
import bevy_pbr::render::mesh_functions::{get_tag, get_world_from_local};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

const TAU = 6.283185307;
// Flames reach this many times their bed's width.
const FLAME_HEIGHT = 1.2;

struct Vertex {
    @builtin(instance_index) instance: u32,
    // Round the blob's outline (cosine, sine), and how far out: 0 its middle.
    @location(0) outline: vec3<f32>,
    // Which part of the fire it is of, and which one of them.
    @location(1) part: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) colour: vec4<f32>,
};

// A soft ellipse facing the camera, or a lick of flame.
struct Blob {
    centre: vec3<f32>,
    half_width: f32,
    half_height: f32,
    colour: vec3<f32>,
    alpha: f32,
};

fn hash(a: u32, b: u32) -> u32 {
    let turned = b * 0xc2b2ae35u;
    var x = (a * 0x85ebca6bu) ^ ((turned << 16u) | (turned >> 16u));
    x ^= x >> 16u;
    x *= 0x7feb352du;
    x ^= x >> 15u;
    x *= 0x846ca68bu;
    return x ^ (x >> 16u);
}

// A small xorshift generator: decoration only.
fn seeded(seed: u32) -> u32 {
    return hash(seed, 0x9e3779b9u) | 1u;
}

// In [0, 1).
fn unit(state: ptr<function, u32>) -> f32 {
    var x = *state;
    x ^= x << 13u;
    x ^= x >> 17u;
    x ^= x << 5u;
    *state = x;
    return f32(x >> 8u) / 16777216.0;
}

// A fire's brightness, as `flicker` in fire.rs has it for its light.
fn flicker(seed: u32, t: f32) -> f32 {
    let phase = f32(seed % 997u);
    return 0.88 + 0.09 * sin(t * 2.3 + phase) + 0.05 * sin(t * 9.7 + phase * 1.7)
        + 0.03 * sin(t * 23.1 + phase * 0.3);
}

// A flame's colour at `age` (0 at its birth, 1 as it dies): linear HDR,
// yellow-white, orange, deep red.
fn flame_colour(age: f32) -> vec3<f32> {
    let hot = vec3(2.2, 1.0, 0.24);
    let orange = vec3(2.0, 0.55, 0.08);
    let red = vec3(1.15, 0.22, 0.03);
    let dying = vec3(0.35, 0.06, 0.01);
    if age <= 0.3 {
        return mix(hot, orange, age / 0.3);
    }
    if age <= 0.65 {
        return mix(orange, red, (age - 0.3) / 0.35);
    }
    return mix(red, dying, (age - 0.65) / 0.35);
}

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    let world_from_local = get_world_from_local(in.instance);
    let origin = world_from_local[3].xyz;
    let size = max(length(world_from_local[0].xyz), 0.01);
    let seed = get_tag(in.instance);
    let t = globals.time;
    let across = cross(vec3(0.0, 1.0, 0.0), view.world_position - origin);
    let right = select(vec3(1.0, 0.0, 0.0), across / max(length(across), 1e-6), length(across) > 1e-6);
    let height = FLAME_HEIGHT * size;
    let up = vec3(0.0, 1.0, 0.0);
    let part = u32(in.part.x + 0.5);
    let which = u32(in.part.y + 0.5);
    let i = in.part.y;

    var blob: Blob;
    var lean = vec3(0.0);
    if part == 0u {
        // A dim glow filling the base, breathing with the light.
        blob = Blob(origin + up * 0.2 * height, 0.55 * size, 0.3 * height, vec3(1.2, 0.45, 0.1), 0.22 * flicker(seed, t));
    } else if part == 1u {
        var first = seeded(hash(seed, which));
        let life = (0.5 + 0.35 * unit(&first)) * (0.8 + 0.2 * sqrt(size));
        let clock = t / life + unit(&first);
        let age = fract(clock);
        // Each rebirth starts somewhere new on the bed.
        let turned = (which << 9u) | (which >> 23u);
        var born = seeded(hash(seed ^ turned, u32(floor(clock))));
        let angle = unit(&born) * TAU;
        let radius = sqrt(unit(&born)) * 0.42 * size;
        let start = vec3(cos(angle) * radius, 0.0, sin(angle) * radius);
        let reach = height * (0.65 + 0.5 * unit(&born));
        let sway = vec3(sin(t * 6.1 + i * 1.7), 0.0, cos(t * 4.9 + i * 2.3)) * 0.08 * size * age;
        let half_width = 0.15 * size * (1.0 - 0.6 * age) * (0.7 + 0.6 * unit(&born));
        lean = right * sin(t * 5.3 + i * 2.1) * 0.7 * half_width;
        blob = Blob(
            origin + start * (1.0 - 0.7 * age) + up * reach * pow(age, 0.85) + sway,
            half_width,
            0.0,
            flame_colour(age),
            0.46 * min(age / 0.12, 1.0) * pow(1.0 - age, 1.1),
        );
    } else if part == 2u {
        var first = seeded(hash(seed ^ 0x5a5au, which));
        let life = 1.3 + 0.9 * unit(&first);
        let clock = t / life + unit(&first);
        let age = fract(clock);
        var born = seeded(hash(seed ^ 0xa5a5u ^ which, u32(floor(clock))));
        // Not every rebirth throws a spark.
        let thrown = unit(&born) <= 0.6;
        let angle = unit(&born) * TAU;
        let start = vec3(cos(angle), 0.0, sin(angle)) * unit(&born) * 0.3 * size;
        let drift_x = unit(&born) * 2.0 - 1.0;
        let drift_z = unit(&born) * 2.0 - 1.0;
        let drift = vec3(drift_x, 0.0, drift_z) * 0.4 * size;
        let rise = (1.4 + 1.4 * unit(&born)) * max(size, 0.5);
        let wander = vec3(sin(t * 3.1 + i), 0.0, cos(t * 2.7 + i * 1.3)) * 0.06;
        let twinkle = 0.55 + 0.45 * sin(t * 21.0 + i * 3.7);
        blob = Blob(
            origin + start + drift * age + up * rise * age + wander * age,
            0.022,
            0.03,
            vec3(5.0, 2.1, 0.45),
            select(0.0, twinkle * (1.0 - age), thrown),
        );
    } else {
        // A candle: a teardrop in a larger one.
        let phase = f32(seed % 101u);
        let tall = size * (1.0 + 0.08 * sin(t * 13.0 + phase) + 0.05 * sin(t * 31.0 + phase));
        let tilt = right * 0.04 * size * sin(t * 2.1 + phase);
        if part == 3u {
            blob = Blob(origin + up * 0.5 * tall + tilt, 0.32 * size, 0.6 * tall, vec3(2.2, 0.8, 0.18), 0.55);
        } else {
            blob = Blob(origin + up * 0.42 * tall + tilt * 0.6, 0.16 * size, 0.4 * tall, vec3(4.0, 3.0, 1.5), 0.9);
        }
    }

    var world = blob.centre;
    var colour = vec4(blob.colour, blob.alpha);
    let out_to = in.outline.z;
    if part == 1u {
        // Round below, drawn out to a point above that leans; bright inside,
        // its edge soft but close.
        if out_to > 0.0 {
            let over = max(in.outline.y, 0.0);
            let side = in.outline.x * blob.half_width * (1.0 - 0.6 * over);
            let rise = blob.half_width * select(1.1 * in.outline.y, 3.4 * in.outline.y * in.outline.y, in.outline.y > 0.0);
            world += (right * side + up * rise + lean * over * over) * out_to;
            let rim = out_to > 0.9;
            colour = vec4(blob.colour * select(0.9, 0.5, rim), blob.alpha * select(0.75, 0.0, rim));
        } else {
            world -= up * 0.3 * blob.half_width;
        }
    } else if out_to > 0.0 {
        // Full strength in the middle, clear at the rim.
        world += right * in.outline.x * blob.half_width + up * in.outline.y * blob.half_height;
        colour = vec4(blob.colour * 0.6, 0.0);
    }
    var out: VertexOutput;
    // One with no light in it is nowhere.
    out.clip = select(vec4(0.0, 0.0, 0.0, 1.0), view.clip_from_world * vec4(world, 1.0), blob.alpha > 0.0);
    out.colour = colour;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4(in.colour.rgb * in.colour.a, 0.0);
}
