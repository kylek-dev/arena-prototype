// Thunder Vein's lightning (ADR 0200, `air.rs`): jagged paths in three
// dimensions, out of the storm cloud that hangs round the blade (its
// `shed`) into the steel, or from the steel out into the air. A bolt is a chain
// of short pieces, one a card, so it stands in the world like a wire: whoever
// walks round it sees its other side. Only a piece's thickness faces the eye.
// Each bolt is born, strikes twice more and dies on its own clock, then comes
// back as another one elsewhere.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    // How far a bolt reaches from the blade, at least and at most (m, on a
    // dagger); how many times a second each strikes.
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> air: Air;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

struct Vertex {
    @builtin(instance_index) instance: u32,
    // The blade's heel, and the way from there to its tip (m).
    @location(0) heel: vec3<f32>,
    @location(1) blade: vec3<f32>,
    // Which corner, -1 to 1; which card and of how many.
    @location(2) corner: vec2<f32>,
    @location(3) card: vec2<f32>,
    // The way across to the blade's edge (half its width, m); w: half its
    // thickness.
    @location(4) across: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    // On this piece: along it from its first corner and across it (m).
    @location(0) at: vec2<f32>,
    // How far along the whole bolt.
    @location(1) far: f32,
    // Its age (0 to 1), how violet, how strong, a number of its own.
    @location(2) @interpolate(flat) now: vec4<f32>,
    // The lines that part it from the piece before and the one after.
    @location(3) @interpolate(flat) parts: vec4<f32>,
    // How long it is; how thick the core is at either end, and how far the
    // glow reaches (m).
    @location(4) @interpolate(flat) size: vec4<f32>,
};

// A bolt's cards: its trunk, then two limbs.
const TRUNK: f32 = 14.0;
const LIMB: f32 = 5.0;
const PIECES: f32 = 24.0;

fn rand(a: f32, b: f32) -> f32 {
    var p = fract(vec3<f32>(a, b, a + 3.7) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

fn rand3(a: f32, b: f32) -> vec3<f32> {
    return vec3<f32>(rand(a, b), rand(a + 17.3, b + 5.1), rand(a + 41.9, b + 9.7)) * 2.0 - 1.0;
}

// Straight between uneven corners, never round.
fn jag(s: f32, often: f32, key: f32) -> vec3<f32> {
    let at = s * often;
    let k = floor(at);
    return mix(rand3(k, key + often), rand3(k + 1.0, key + often), at - k);
}

struct Path {
    from_: vec3<f32>,
    to: vec3<f32>,
    key: f32,
    // 1: its far end hangs free; 0: both ends are held.
    free: f32,
};

fn on(p: Path, s: f32) -> vec3<f32> {
    let long = length(p.to - p.from_);
    let held = smoothstep(0.0, 0.12, s) * mix(smoothstep(1.0, 0.88, s), 1.0, p.free);
    let off = jag(s, 2.6, p.key) * 0.14 + jag(s, 6.0, p.key) * 0.08 + jag(s, 14.0, p.key) * 0.045;
    return mix(p.from_, p.to, s) + off * long * held;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    let long = max(length(v.blade), 1e-4);
    let up = v.blade / long;
    let half_wide = max(length(v.across.xyz), 1e-5);
    let edge = v.across.xyz / half_wide;
    let face = cross(up, edge);
    let grown = sqrt(long / 0.4);

    let k = floor(v.card.x / PIECES);
    let piece = v.card.x - k * PIECES;
    // No fixed beat: it comes late by chance.
    let every = (1.0 + 0.13 * k) / max(air.extra.z, 0.1);
    let lives = min(0.42, every * 0.7);
    let clock = globals.time + seed * 7.0 + k * 0.37;
    let n = floor(clock / every) % 997.0;
    let key = k * 31.0 + seed + n * 3.17;
    let age = (fract(clock / every) * every - rand(n, key + 9.0) * (every - lives)) / lives;

    // Where it touches the steel, and how far out it goes: mostly near the
    // least, now and then to the most.
    let place = 0.06 + 0.9 * fract(k * 0.382 + rand(n, key + 1.0) * 0.5);
    let around = 6.2832 * rand(n, key + 2.0);
    let out_way = edge * cos(around) + face * sin(around);
    let chance = rand(n, key + 3.0);
    let reach = mix(air.extra.x, air.extra.y, chance * chance * chance) * grown;
    let steel = v.heel + v.blade * place + out_way * vec3<f32>(half_wide * abs(cos(around)) * 0.8 + v.across.w);
    // Up or down the blade as well as out.
    let slant = (rand(n, key + 4.0) * 2.0 - 1.0) * 1.1;
    let far_end = steel + normalize(out_way + up * slant) * reach;
    // Every third runs over the steel, out of the cloud at one end of the blade
    // and into it again near the other.
    let along = k % 3.0 > 1.5;
    var trunk = Path(steel, far_end, key, 1.0);
    if (along) {
        let away = v.heel + v.blade * select(0.05, 0.95, place < 0.5) - out_way * (half_wide + 0.012);
        trunk = Path(steel + out_way * air.extra.x * 0.5 * grown, away, key, 0.0);
    }

    // Which piece of which limb.
    var path = trunk;
    var pieces = TRUNK;
    var first = piece;
    var begin = 0.0;
    var thick = 1.0;
    if (piece >= TRUNK) {
        let limb = floor((piece - TRUNK) / LIMB);
        first = piece - TRUNK - limb * LIMB;
        pieces = LIMB;
        begin = 0.24 + 0.3 * limb + 0.16 * rand(n, key + 11.0 + limb);
        let root = on(trunk, begin);
        let way = normalize(normalize(trunk.to - trunk.from_) + rand3(n, key + 13.0 + limb) * 0.95);
        path = Path(root, root + way * length(trunk.to - trunk.from_) * (0.28 + 0.3 * rand(n, key + 15.0 + limb)), key + 20.0 + limb, 1.0);
        thick = 0.6;
    }
    // This piece, and the corners before and after it.
    let step_ = 1.0 / pieces;
    let s = first * step_;
    let p1 = (model * vec4<f32>(on(path, s), 1.0)).xyz;
    let p2 = (model * vec4<f32>(on(path, s + step_), 1.0)).xyz;
    let p0 = (model * vec4<f32>(on(path, max(s - step_, 0.0)), 1.0)).xyz;
    let p3 = (model * vec4<f32>(on(path, min(s + 2.0 * step_, 1.0)), 1.0)).xyz;
    let far = length(view.world_position - p1);
    let eye = (view.world_position - p1) / max(far, 1e-4);
    // As it is seen: x along it, y across.
    let way = p2 - p1;
    let seen = way - eye * dot(way, eye);
    let run = max(length(seen), 1e-5);
    let x = seen / run;
    let y = cross(eye, x);
    // Two pieces part on the line that halves their corner, so none is drawn
    // twice there and none is missing.
    var parts = vec4<f32>(0.0);
    if (first > 0.5) { parts = vec4<f32>(halves(p1 - p0, x, y), parts.zw); }
    if (first < pieces - 1.5) { parts = vec4<f32>(parts.xy, halves(p3 - p2, x, y)); }

    // From afar it stays at least about a pixel thick, and is dimmer instead.
    let pixel = far * 0.0009;
    let full = 0.0012 * grown * thick;
    let ends = vec2<f32>(taper(s, first, key, path.free), taper(s + step_, first + 1.0, key, path.free)) * full;
    let cores = max(ends, vec2<f32>(pixel * 0.7));
    let wide = max(0.016 * grown * mix(thick, 1.0, 0.4), max(cores.x, cores.y) * 4.0);
    let u = v.corner.x * 0.5 + 0.5;
    let at = vec2<f32>(mix(-wide, run + wide, u), v.corner.y * wide);
    var world = p1 + x * at.x + y * at.y + eye * dot(way, eye) * clamp(at.x / run, 0.0, 1.0);
    if (age < 0.0 || age > 1.0) { world = p1; }

    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = at;
    out.far = begin + (s + step_ * u) * select(1.0 - begin, 1.0, thick > 0.9);
    out.now = vec4<f32>(age, rand(n, key + 7.0), thick * clamp(max(ends.x, ends.y) / max(cores.x, cores.y), 0.35, 1.0), key);
    out.parts = parts;
    out.size = vec4<f32>(run, cores, wide);
    return out;
}

// Uneven along the way, and drawn out to a point where it ends in the air.
fn taper(s: f32, corner: f32, key: f32, free: f32) -> f32 {
    return (1.0 - 0.55 * s * free) * (0.75 + 0.5 * rand(corner, key + 27.0)) * mix(1.0, smoothstep(1.0, 0.75, s) * 0.9 + 0.1, free);
}

// The way halfway between x and `other`, as seen.
fn halves(other: vec3<f32>, x: vec3<f32>, y: vec3<f32>) -> vec2<f32> {
    let there = vec2<f32>(dot(other, x), dot(other, y));
    let both = there / max(length(there), 1e-6) + vec2<f32>(1.0, 0.0);
    return both / max(length(both), 1e-3);
}

const BLUE: vec3<f32> = vec3<f32>(0.10, 0.36, 1.0);
const VIOLET: vec3<f32> = vec3<f32>(0.42, 0.16, 1.0);

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let age = in.now.x;
    // A leader feels its way out; then all of it at once, twice more, and it
    // breaks up from its far end.
    let lead = step(age, 0.12) * step(in.far, age / 0.12) * 0.5;
    let flash = step(0.12, age) * exp(-max(age - 0.12, 0.0) * 6.0);
    let again = step(0.42, age) * exp(-max(age - 0.42, 0.0) * 9.0) * 0.8 + step(0.66, age) * exp(-max(age - 0.66, 0.0) * 9.0) * 0.5;
    let left = 1.4 * (1.0 - smoothstep(0.6, 1.0, age));
    let power = (lead + flash + again + 0.12 * step(0.12, age)) * smoothstep(left, left - 0.25, in.far) * in.now.z * step(0.0, age) * step(age, 1.0);

    let before = dot(in.at, in.parts.xy) < 0.0;
    let after = dot(in.parts.zw, in.parts.zw) > 0.0 && dot(in.at - vec2<f32>(in.size.x, 0.0), in.parts.zw) >= 0.0;
    if (before || after) { discard; }
    let along = clamp(in.at.x, 0.0, in.size.x);
    let away = length(in.at - vec2<f32>(along, 0.0));
    let off = min(away / in.size.w, 1.0);
    let core = exp(-pow(away / mix(in.size.y, in.size.z, along / in.size.x), 2.0) * 1.2);
    let halo = pow(1.0 - off, 3.0);
    let hue = mix(BLUE, VIOLET, clamp(in.now.y * 1.3 - 0.4 + 0.4 * in.far, 0.0, 0.9));
    let light = (mix(hue, vec3<f32>(0.86, 0.93, 1.0), 0.85) * core * 6.5 + hue * halo * 1.5) * power;
    // Light alone: whatever hid the ground would stand as a dark outline.
    return vec4<f32>(light * air.look.x, 0.0);
}
