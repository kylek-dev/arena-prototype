// Levin Edge's plasma and arcs (ADR 0200, `air.rs`). The plasma is a body, not
// pictures: six cards are the sides of a box close round the blade, and the
// eye's ray is followed through it, so it is soft from everywhere and nothing
// turns with the camera. Two runs of one matter, the outer slow and deep, the
// inner fast and bright on the steel. The other cards are short arcs, thick and
// white where they leave the steel, in pieces as Thunder Vein's bolts are. All
// of it is light added to what is behind (alpha 0). The numbers are
// `coat.plasma` in visuals.toml.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    extra: vec4<f32>,
    // w: the core's brightness; the wisps' speed; half an arc's core at its
    // root (m).
    core: vec4<f32>,
    mid: vec4<f32>,
    outer: vec4<f32>,
    // How far the plasma stands off the steel; how far an arc reaches, at least
    // and at most (m, on a dagger); how many flashes a burst has.
    envelope: vec4<f32>,
    // How long a flash is, the dark between two, the rest after the last (s),
    // and how uneven that is.
    burst: vec4<f32>,
    // How much all arcs flash as one; how often a second one changes while it
    // shows; how crooked it is; how long its limbs are.
    arcs: vec4<f32>,
    // How soft the glow is and how bright.
    glow: vec4<f32>,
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
    // Its outline at eight places: how far its middle is off the line, and
    // half its width (m).
    @location(5) middle_a: vec4<f32>,
    @location(6) middle_b: vec4<f32>,
    @location(7) half_a: vec4<f32>,
    @location(8) half_b: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    // An arc's piece: along it and across it (m), how far along the whole arc.
    // The plasma: where on the box, in the blade's own space (m). w: 1 for it.
    @location(0) at: vec4<f32>,
    // An arc: age, power, a number of its own. The plasma: the eye.
    @location(1) @interpolate(flat) now: vec4<f32>,
    // An arc: the lines that part its pieces. The plasma: the blade's length,
    // half its thickness, the envelope, a number of its own.
    @location(2) @interpolate(flat) parts: vec4<f32>,
    // An arc's piece: how long, how thick at either end, how far it glows.
    // The plasma: the box's middle and half across.
    @location(3) @interpolate(flat) size: vec4<f32>,
    @location(4) @interpolate(flat) middle_a: vec4<f32>,
    @location(5) @interpolate(flat) middle_b: vec4<f32>,
    @location(6) @interpolate(flat) half_a: vec4<f32>,
    @location(7) @interpolate(flat) half_b: vec4<f32>,
};

const SIDES: f32 = 6.0;
// An arc's cards: its trunk, then two limbs.
const TRUNK: f32 = 13.0;
const LIMB: f32 = 5.0;
const PIECES: f32 = 23.0;
const STEPS: i32 = 26;

fn rand(a: f32, b: f32) -> f32 {
    var p = fract(vec3<f32>(a, b, a + 3.7) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

fn rand3(a: f32, b: f32) -> vec3<f32> {
    return vec3<f32>(rand(a, b), rand(a + 17.3, b + 5.1), rand(a + 41.9, b + 9.7)) * 2.0 - 1.0;
}

// The outline at `s` along the blade: off the line, and half as wide.
fn pick(a: vec4<f32>, b: vec4<f32>, k: i32) -> f32 {
    if (k < 4) { return a[k]; }
    return b[k - 4];
}

fn outline(s: f32, ma: vec4<f32>, mb: vec4<f32>, ha: vec4<f32>, hb: vec4<f32>) -> vec2<f32> {
    let at = clamp(s, 0.0, 1.0) * 7.0;
    let k = min(i32(at), 6);
    let f = at - f32(k);
    return vec2<f32>(mix(pick(ma, mb, k), pick(ma, mb, k + 1), f), mix(pick(ha, hb, k), pick(ha, hb, k + 1), f));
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
    // Out of the steel in the middle of an arc that comes back to it.
    bow: vec3<f32>,
    key: f32,
    // Of what is fine in it: new many times in its life, so it snaps.
    snap: f32,
    // 1: its far end hangs free; 0: both ends are held.
    free: f32,
};

fn on(p: Path, s: f32) -> vec3<f32> {
    let long = length(p.to - p.from_);
    let held = smoothstep(0.0, 0.1, s) * mix(smoothstep(1.0, 0.9, s), 1.0, p.free);
    let off = jag(s, 2.7, p.key) * 0.13 + jag(s, 6.0, p.snap) * 0.085 + jag(s, 13.0, p.snap + 3.0) * 0.05;
    return mix(p.from_, p.to, s) + p.bow * (4.0 * s * (1.0 - s)) + off * long * held * air.arcs.z;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    let long = max(length(v.blade), 1e-4);
    let up = v.blade / long;
    let edge = v.across.xyz / max(length(v.across.xyz), 1e-5);
    let face = cross(up, edge);
    let grown = sqrt(long / 0.4);
    if (v.card.x < SIDES) {
        return side(v, model, up, edge, face, long, grown, seed);
    }

    let k = floor((v.card.x - SIDES) / PIECES);
    let piece = v.card.x - SIDES - k * PIECES;
    // A burst: some flashes, then a rest, longer or shorter by chance. As one,
    // all arcs of a blade read the same clock; else each has its own.
    let beat = air.burst.x + air.burst.y;
    let burst = air.envelope.w * beat - air.burst.y;
    let every = burst + air.burst.z + 0.001;
    let clock = globals.time + seed * 7.0 + k * 0.37 * every * (1.0 - air.arcs.x);
    let n = floor(clock / every) % 997.0;
    let key = k * 31.0 + seed + n * 3.17;
    let late = mix(rand(n, key + 9.0), rand(n, seed + 9.0), step(0.5, air.arcs.x));
    let since = fract(clock / every) * every - late * air.burst.w * air.burst.z;
    // How far through a flash it is: under 0 or over 1 it is dark.
    var age = -1.0;
    if (since >= 0.0 && since < burst) { age = (since - floor(since / beat) * beat) / air.burst.x; }
    let tick = floor(max(since, 0.0) * air.arcs.y) % 997.0;
    let snap = key + 5.0 + tick * 1.37;

    // Spread over the whole blade in every burst.
    let place = 0.05 + 0.88 * fract(k * 0.618 + rand(n, seed + 1.0) + rand(n, key + 1.0) * 0.12);
    let cut = outline(place, v.middle_a, v.middle_b, v.half_a, v.half_b);
    // Mostly off an edge, a little toward the one eye or the other.
    let turn = (rand(n, key + 2.0) - 0.5) * 2.0;
    let hand = select(-1.0, 1.0, rand(n, key + 12.0) > 0.5);
    let out_way = normalize(edge * hand + face * turn);
    let chance = rand(n, key + 3.0);
    let reach = mix(air.envelope.y, air.envelope.z, chance * chance) * grown;
    let steel = v.heel + v.blade * place + edge * (cut.x + hand * cut.y * 0.45) + face * sign(turn) * v.across.w * 0.7;
    // Toward the point more than back: the charge runs that way.
    let slant = 0.2 + rand(n, key + 4.0) * 1.3;
    var trunk = Path(steel, steel + normalize(out_way + up * slant) * reach, vec3<f32>(0.0), key, snap, 1.0);
    // Every other one leaps from the steel and comes down on it again.
    if (k % 2.0 > 0.5) {
        let there = clamp(place + select(0.3, -0.3, place > 0.6) * (0.6 + 0.8 * rand(n, key + 6.0)), 0.04, 0.96);
        let cut2 = outline(there, v.middle_a, v.middle_b, v.half_a, v.half_b);
        let down = v.heel + v.blade * there + edge * (cut2.x + hand * cut2.y * 0.5);
        trunk = Path(steel, down, out_way * (cut.y * 0.8 + reach * 0.4), key, snap, 0.0);
    }

    var path = trunk;
    var pieces = TRUNK;
    var first = piece;
    var begin = 0.0;
    var thick = 1.0;
    if (piece >= TRUNK) {
        let limb = floor((piece - TRUNK) / LIMB);
        first = piece - TRUNK - limb * LIMB;
        pieces = LIMB;
        begin = 0.2 + 0.28 * limb + 0.16 * rand(n, key + 11.0 + limb);
        let root = on(trunk, begin);
        let way = normalize(normalize(root - steel + out_way * 0.01) + rand3(n, key + 13.0 + limb) * 0.9);
        let far_ = max(length(trunk.to - trunk.from_) * 0.45, air.envelope.y * grown * 0.5) * (0.5 + 0.6 * rand(n, key + 15.0 + limb)) * air.arcs.w;
        path = Path(root, root + way * far_, vec3<f32>(0.0), key + 20.0 + limb, snap + 20.0 + limb, 1.0);
        thick = 0.5;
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
    let full = air.outer.w * grown * thick;
    let ends = vec2<f32>(taper(s, path.free), taper(s + step_, path.free)) * full;
    let cores = max(ends, vec2<f32>(pixel * 0.7));
    let wide = max(0.004 * grown + max(ends.x, ends.y) * 6.0, max(cores.x, cores.y) * 4.0);
    let u = v.corner.x * 0.5 + 0.5;
    let at = vec2<f32>(mix(-wide, run + wide, u), v.corner.y * wide);
    var world = p1 + x * at.x + y * at.y + eye * dot(way, eye) * clamp(at.x / run, 0.0, 1.0);
    if (age < 0.0 || age > 1.0) { world = p1; }

    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = vec4<f32>(at, begin + (s + step_ * u) * (1.0 - begin), 0.0);
    let power = mix(1.0, thick, 0.5) * clamp(max(ends.x, ends.y) / max(cores.x, cores.y), 0.3, 1.0) * mix(0.55 + 0.6 * rand(tick, key + 8.0), 1.0, air.arcs.x);
    out.now = vec4<f32>(age, power, key, 0.0);
    out.parts = parts;
    out.size = vec4<f32>(run, cores, wide);
    return out;
}

// Thick at the root, drawn out to a fine point.
fn taper(s: f32, free: f32) -> f32 {
    let gone = pow(max(1.0 - s, 0.0), 1.3);
    let bowed = 0.45 + 0.55 * pow(abs(2.0 * s - 1.0), 1.5);
    return mix(bowed, gone * 0.95 + 0.05, free);
}

// The way halfway between x and `other`, as seen.
fn halves(other: vec3<f32>, x: vec3<f32>, y: vec3<f32>) -> vec2<f32> {
    let there = vec2<f32>(dot(other, x), dot(other, y));
    let both = there / max(length(there), 1e-6) + vec2<f32>(1.0, 0.0);
    return both / max(length(both), 1e-3);
}

// One side of the box round the blade; those that face the eye are folded, so
// that each ray is followed once.
fn side(v: Vertex, model: mat4x4<f32>, up: vec3<f32>, edge: vec3<f32>, face: vec3<f32>, long: f32, grown: f32, seed: f32) -> VertexOutput {
    let stands = air.envelope.x * grown;
    var low = 1e3;
    var high = -1e3;
    for (var k = 0; k < 8; k++) {
        let m = pick(v.middle_a, v.middle_b, k);
        let h = pick(v.half_a, v.half_b, k);
        low = min(low, m - h);
        high = max(high, m + h);
    }
    let mid = vec3<f32>((low + high) * 0.5, long * 0.5 + stands * 0.35, 0.0);
    let half_ = vec3<f32>((high - low) * 0.5 + stands, long * 0.5 + stands * 0.65, v.across.w + stands);
    let axis = i32(v.card.x) / 2;
    let sign_ = f32(i32(v.card.x) % 2) * 2.0 - 1.0;
    var p = vec3<f32>(0.0);
    p[axis] = sign_;
    p[(axis + 1) % 3] = v.corner.x;
    p[(axis + 2) % 3] = v.corner.y;
    p = mid + p * half_;

    let world = (model * vec4<f32>(v.heel + edge * p.x + up * p.y + face * p.z, 1.0)).xyz;
    // The eye in the blade's own space.
    let scale = length((model * vec4<f32>(up, 0.0)).xyz);
    let from_heel = (view.world_position - (model * vec4<f32>(v.heel, 1.0)).xyz) / (scale * scale);
    let eye = vec3<f32>(
        dot(from_heel, (model * vec4<f32>(edge, 0.0)).xyz),
        dot(from_heel, (model * vec4<f32>(up, 0.0)).xyz),
        dot(from_heel, (model * vec4<f32>(face, 0.0)).xyz),
    );
    let near = (eye[axis] - mid[axis]) * sign_ > half_[axis];

    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    if (near) { out.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    out.at = vec4<f32>(p, 1.0);
    out.now = vec4<f32>(eye, 0.0);
    out.parts = vec4<f32>(long, v.across.w, stands, seed);
    out.size = vec4<f32>(mid.x, half_.x, 0.0, 0.0);
    out.middle_a = v.middle_a;
    out.middle_b = v.middle_b;
    out.half_a = v.half_a;
    out.half_b = v.half_b;
    return out;
}

struct Drawn {
    @location(0) light: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Behind the steel by this much (m), so it never flickers through an edge.
const BEHIND: f32 = 0.002;

// The light of the plasma, and w: how deep in the picture it lies.
fn plasma(in: VertexOutput) -> vec4<f32> {
    let long = in.parts.x;
    let thin = in.parts.y;
    let stands = in.parts.z;
    // From where the eye's ray comes into the box to its far side, which is what
    // is drawn.
    let way = normalize(in.at.xyz - in.now.xyz);
    let mid = vec3<f32>(in.size.x, long * 0.5 + stands * 0.35, 0.0);
    let half_ = vec3<f32>(in.size.y, long * 0.5 + stands * 0.65, thin + stands);
    let safe = select(way, vec3<f32>(1e-5), abs(way) < vec3<f32>(1e-5));
    let begins = (mid - sign(safe) * half_ - in.now.xyz) / safe;
    let enters = max(max(begins.x, max(begins.y, begins.z)), 0.0);
    let from_ = in.now.xyz + way * enters;
    let run = max(dot(in.at.xyz - from_, way), 0.0);
    // It lies where the ray crosses the blade's own plane, so the steel hides
    // all that is before and behind it, to the pixel: it has its own light
    // (`blade.wesl`) and would be washed out. Not where the box ends: on a back
    // that is inside the bearer. A ray along the blade: where it is nearest.
    let crossing = -from_.z / safe.z;
    let nearest = dot(vec2<f32>(mid.x, 0.0) - from_.xz, way.xz) / max(dot(way.xz, way.xz), 1e-4);
    let lies = clamp(select(nearest, crossing, crossing >= 0.0 && crossing <= run) + BEHIND, 0.0, run);
    // The picture's depth is one over the distance.
    let depth = in.clip.z * length(in.at.xyz - in.now.xyz) / max(enters + lies, 1e-4);
    let hop = run / f32(STEPS);
    // Each point of the screen starts elsewhere in the first step: no bands.
    let start = fract(52.9829189 * fract(dot(in.clip.xy, vec2<f32>(0.06711056, 0.00583715))));
    let t = globals.time * air.mid.w;
    let grown = stands / air.envelope.x;
    let close = min(1.0, 0.04 / air.envelope.x);
    var outer = 0.0;
    var inner = 0.0;
    for (var k = 0; k < STEPS; k++) {
        let p = from_ + way * hop * (f32(k) + start);
        let s = p.y / long;
        let cut = outline(s, in.middle_a, in.middle_b, in.half_a, in.half_b);
        // How far off the steel, in envelopes.
        let q = vec3<f32>(max(abs(p.x - cut.x) - cut.y, 0.0), max(p.y - long, max(-p.y, 0.0)), max(abs(p.z) - thin, 0.0));
        let off = length(q) / stands;
        if (off >= 1.0) { continue; }
        // Drawn out along the blade, and left behind the further out it is.
        let on_it = vec2<f32>(p.x * 3.6 + p.z * 5.0 + in.parts.w, p.y * 1.15 - off * 0.13) / grown;
        let bent = (textureSampleLevel(art, art_sampler, on_it * 0.6 - vec2<f32>(t * 0.05, t * 0.22), 0.0).b - 0.5) * 0.22;
        let far = textureSampleLevel(art, art_sampler, on_it + vec2<f32>(bent, bent - t * 0.42), 0.0);
        let near = textureSampleLevel(art, art_sampler, on_it * 1.3 + vec2<f32>(bent + 0.37, bent - t * 1.15), 0.0);
        let foot = smoothstep(-0.28, 0.35, p.y / stands);
        let lick = smoothstep(0.3, 0.95, far.r * 0.75 + far.g * 0.35);
        let reach = 0.16 + 0.84 * lick;
        let o = max(1.0 - off / reach, 0.0);
        // Even and soft, or in licks.
        let even = (1.0 - off) * (1.0 - off) * (0.62 + 0.45 * far.b);
        outer += mix(o * (0.12 + lick), even, air.glow.x) * foot;
        // The inner keeps close to the steel however wide the glow is.
        let reach2 = (0.10 + 0.45 * mix(near.r, 0.5 + 0.3 * near.b, air.glow.x * 0.7)) * close;
        let i = max(1.0 - off / reach2, 0.0);
        inner += i * i * mix(0.15 + near.r * 0.8 + near.g * 0.9, 0.75, air.glow.x * 0.7) * foot / close;
    }
    let much = hop / stands;
    outer *= much;
    inner *= much;
    // Where the inner is thickest it is white.
    let hot = inner * inner / (inner * inner + 0.35);
    let light = air.outer.rgb * outer * 1.5 * air.glow.y + air.mid.rgb * inner * 1.9 + air.core.rgb * air.core.w * hot * 0.13;
    return vec4<f32>(light, depth);
}

fn arc(in: VertexOutput) -> vec3<f32> {
    let age = in.now.x;
    let far = in.at.z;
    // There at once, then it dies down, its fine ends first.
    let left = 1.4 * (1.0 - smoothstep(0.6, 1.0, age));
    let power = 1.15 * exp(-age * 1.3) * smoothstep(left, left - 0.3, far) * in.now.y * step(0.0, age) * step(age, 1.0);
    let along = clamp(in.at.x, 0.0, in.size.x);
    let away = length(in.at.xy - vec2<f32>(along, 0.0));
    let off = min(away / in.size.w, 1.0);
    let core = exp(-pow(away / mix(in.size.y, in.size.z, along / max(in.size.x, 1e-5)), 2.0) * 1.2);
    let halo = pow(1.0 - off, 3.0);
    let fringe = pow(1.0 - off, 1.6);
    return (air.core.rgb * air.core.w * core * 1.6 + air.mid.rgb * halo * 1.5 + air.outer.rgb * fringe * 0.35) * power;
}

@fragment
fn fragment(in: VertexOutput) -> Drawn {
    if (in.at.w > 0.5) {
        let seen = plasma(in);
        return Drawn(vec4<f32>(seen.rgb * air.look.x, 0.0), clamp(seen.w, 0.0, 1.0));
    }
    let before = dot(in.at.xy, in.parts.xy) < 0.0;
    let after = dot(in.parts.zw, in.parts.zw) > 0.0 && dot(in.at.xy - vec2<f32>(in.size.x, 0.0), in.parts.zw) >= 0.0;
    if (before || after) { discard; }
    return Drawn(vec4<f32>(arc(in) * air.look.x, 0.0), in.clip.z);
}
