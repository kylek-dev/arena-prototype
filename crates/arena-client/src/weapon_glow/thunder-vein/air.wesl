// Thunder Vein's bolts (ADR 0200, `air.rs`): each card carries one bolt of the
// atlas (scripts/vfx/thunder_vein_bolts.py), rooted on the blade. It is born,
// strikes again and dies on its own clock, then comes back as another bolt
// elsewhere. The first two run along the blade and take turns, so one is
// always alive; the next ones fork out of it, spread over its length and both
// its sides; the rest are small and quick. None goes round the point.
// Before them come the cards of a small thunderhead
// (scripts/vfx/thunder_vein_clouds.py): each knows every bolt's clock and is
// lit from where the brightest two of them run, in the moment they strike.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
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
    @location(0) at: vec2<f32>,
    // A bolt: how far through its life (0 to 1), how violet, how strong, a
    // number of its own. A cloud: how much of it is there, whether its
    // picture is turned about (1 or -1), which picture, how far it has rolled.
    @location(1) @interpolate(flat) now: vec4<f32>,
    // The two bolts that light a cloud: from where to where, on its card.
    @location(2) @interpolate(flat) one: vec4<f32>,
    @location(3) @interpolate(flat) two: vec4<f32>,
    // How strongly they and the light deep inside it burn; w: 1 for a cloud.
    @location(4) @interpolate(flat) lit: vec4<f32>,
};

// The first cards are clouds, the last of these a thin one before the blade.
const CLOUDS: f32 = 0.0;
// Then the bolts: two along the blade, the great ones, the small ones.
const GREAT_TO: f32 = 5.5;

fn rand(a: f32, b: f32) -> f32 {
    var p = fract(vec3<f32>(a, b, a + 3.7) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

// Where the blade is and how it is seen.
struct Blade {
    heel: vec3<f32>,
    way: vec3<f32>,
    long: f32,
    wide: f32,
    up: vec3<f32>,
    side: vec3<f32>,
    front: vec3<f32>,
    toward: vec3<f32>,
    // The way across to the edge.
    edge: vec3<f32>,
    seed: f32,
};

struct Bolt {
    root: vec3<f32>,
    along: vec3<f32>,
    // How high on the picture its root is.
    rise: f32,
    size: vec2<f32>,
    cell: vec4<f32>,
    age: f32,
    over: vec3<f32>,
    violet: f32,
    strong: f32,
    own: f32,
};

// Bolt `k` as it is now.
fn bolt_of(k: f32, blade: Blade) -> Bolt {
    var b = blade;
    let runner = k < 1.5;
    let great = !runner && k < GREAT_TO;
    // How long between two births, and how long it lives (s).
    var every = 0.5 + 0.09 * (k - 6.0);
    var lives = 0.3;
    if (runner) { every = 1.3; lives = 0.9; }
    if (great) { every = 1.0 + 0.12 * (k - 2.0); lives = 0.7; }
    let clock = globals.time + b.seed * 7.0 + select(k * 0.37, k * every * 0.5, runner);
    let n = floor(clock / every) % 997.0;
    let key = k * 31.0 + b.seed;
    // It comes at no fixed beat.
    let late = select(rand(n, key + 9.0) * (every - lives), 0.0, runner);
    let age = (clock - floor(clock / every) * every - late) / lives;

    let r = vec4<f32>(rand(n, key + 1.0), rand(n, key + 2.0), rand(n, key + 3.0), rand(n, key + 4.0));
    // The great ones share out the two sides, or all may stand on one.
    let way = select(select(-1.0, 1.0, r.x > 0.5), (k % 2.0) * 2.0 - 1.0, great);
    let flip = select(-1.0, 1.0, rand(n, key + 5.0) > 0.5);
    // It stands out from the blade its own way, fixed in the world: whoever
    // walks round it sees it from another side.
    let around = 6.2832 * rand(n, key + 8.0);
    b.side = blade.edge * cos(around) + cross(b.up, blade.edge) * sin(around);
    var root: vec3<f32>;
    var along: vec3<f32>;
    var rise = 0.5;
    var size: vec2<f32>;
    var cell: vec4<f32>;
    // Longer on a longer blade.
    let grown = sqrt(b.long / 0.4);
    if (runner) {
        let reach = b.long * (0.6 + 0.24 * r.y);
        let begin = select(0.88, 0.0, way > 0.0);
        root = b.heel + b.way * begin + b.side * b.wide * (r.z - 0.5) * 0.5 + b.toward;
        along = normalize(b.up * way + b.side * (r.w - 0.5) * 0.1);
        size = vec2<f32>(reach, max(reach * 0.25, b.wide * 2.4));
        cell = vec4<f32>(floor(r.w * 1.999) * 0.5, 0.5, 0.5, 0.125);
    } else if (great) {
        let reach = (0.19 + 0.085 * r.y) * grown;
        // Each time another seventh of the blade; from low on it they
        // rise, from high on it they also go down.
        let place = 0.05 + 0.78 * (((k * 3.0 + n * 2.0) % 7.0) + rand(n, key + 6.0)) / 7.0;
        let turn = mix(mix(0.65, 1.05, place), mix(1.6, 2.4, place), r.z);
        root = b.heel + b.way * place - b.side * way * b.wide * 0.15 + b.toward;
        along = b.up * cos(turn) + b.side * way * sin(turn);
        size = vec2<f32>(reach, reach * 0.5);
        let which = floor(r.w * 3.999);
        cell = vec4<f32>((which % 2.0) * 0.5, floor(which * 0.5) * 0.25, 0.5, 0.25);
    } else {
        let which = floor(r.w * 3.999);
        let home = (k % 2.0) < 0.5;
        // The home ones stay below the point.
        let reach = min((0.11 + 0.1 * r.y) * grown, select(1.0, 0.32, home) * b.long);
        let place = 0.04 + select(0.76, 0.56, home) * rand(n, key + 6.0);
        // The home ones stand on the edge like a handle; the others leap
        // off the face.
        let turn = mix(0.35, 1.3, r.z);
        root = b.heel + b.way * place + b.side * way * b.wide * select(0.1, 0.5, home) + b.toward;
        along = select(b.up * cos(turn) + b.side * way * sin(turn), b.up, home);
        rise = select(0.5, 0.1, home);
        size = vec2<f32>(reach, max(reach * 0.26, b.wide * 0.55));
        cell = vec4<f32>((floor(which * 0.5) * 2.0 + select(0.0, 1.0, home)) * 0.25,
            0.625 + (which % 2.0) * 0.0625, 0.25, 0.0625);
    }
    // Up in the picture is away from the blade for the home ones.
    // The picture is turned about its own way only, to show its breadth.
    let turned = cross(normalize(view.world_position - root), along);
    var over = turned / max(length(turned), 1e-3);
    over *= select(flip, sign(dot(over, b.side) * way + 1e-4), rise < 0.4);
    return Bolt(root, along, rise, size, cell, age, over, rand(n, key + 7.0),
        select(select(0.8, 1.15, great), 1.0, runner), r.y * 40.0);
}

// How bright a bolt burns at `age`: the stroke, then twice again.
fn stroke(age: f32) -> f32 {
    return step(0.13, age) * (exp(-max(age - 0.13, 0.0) * 7.0) + 0.3 * smoothstep(1.0, 0.6, age))
        + step(0.42, age) * exp(-max(age - 0.42, 0.0) * 9.0) * 0.8
        + step(0.66, age) * exp(-max(age - 0.66, 0.0) * 9.0) * 0.55;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    var b: Blade;
    b.heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    b.way = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let across = (model * vec4<f32>(v.across.xyz, 0.0)).xyz;
    b.wide = length(across);
    b.edge = across / max(b.wide, 1e-5);
    b.long = max(length(b.way), 1e-4);
    b.up = b.way / b.long;
    let eye = normalize(view.world_position - (b.heel + b.way * 0.5));
    let out_way = cross(b.up, eye);
    b.side = out_way / max(length(out_way), 1e-4);
    b.front = cross(b.side, b.up);
    b.toward = b.front * (v.across.w + 0.006);
    // Another number for every weapon in the world, the same all its life.
    b.seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    if (v.card.x < CLOUDS - 0.5) { return cloud(v, b, eye); }

    let bolt = bolt_of(v.card.x - CLOUDS, b);
    let at = v.corner * 0.5 + 0.5;
    var world = bolt.root + bolt.along * at.x * bolt.size.x + bolt.over * (at.y - bolt.rise) * bolt.size.y;
    if (bolt.age < 0.0 || bolt.age > 1.0) { world = bolt.root; }

    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = bolt.cell.xy + bolt.cell.zw * (vec2<f32>(at.x, 1.0 - at.y) * 0.992 + 0.004);
    out.now = vec4<f32>(bolt.age, bolt.violet, bolt.strong, bolt.own);
    return out;
}

// A cloud's card stands upright to the eye, behind the blade. It swells, rolls,
// thins out and comes back elsewhere, never two at once.
fn cloud(v: Vertex, b: Blade, eye: vec3<f32>) -> VertexOutput {
    let k = v.card.x;
    let veil = k > CLOUDS - 1.5;
    let every = 5.2;
    let clock = (globals.time + b.seed * 3.0) / every + k * 0.381;
    let n = floor(clock) % 997.0;
    let age = fract(clock);
    let key = k * 17.0 + b.seed + 60.0;
    let r = vec4<f32>(rand(n, key + 1.0), rand(n, key + 2.0), rand(n, key + 3.0), rand(n, key + 4.0));
    let there = smoothstep(0.0, 0.18, age) * smoothstep(1.0, 0.82, age);

    let grown = sqrt(b.long / 0.4);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), eye) + vec3<f32>(1e-5, 0.0, 0.0));
    let upright = cross(eye, right);
    var large = (0.150 + 0.038 * r.x) * grown * (0.86 + 0.24 * age);
    var place = (k + 0.25 + 0.5 * r.y) / (CLOUDS - 1.0);
    if (veil) { place = 0.15 + 0.6 * r.y; large *= 0.8; }
    // It goes round the blade slowly: from one side behind it to the other.
    let from_side = select(-1.0, 1.0, (k + n) % 2.0 > 0.5);
    let aside = from_side * mix(0.36, -0.2, age) * large;
    let away = select(-(0.05 + 0.05 * r.z) , 0.045, veil);
    var middle = b.heel + b.way * mix(0.04, 0.96, place) + b.side * aside + eye * away
        + upright * (age - 0.5) * 0.05 * grown;

    // At a run it lags and is drawn out; a swing leaves it to what is shed.
    let before = get_previous_world_from_local(v.instance);
    let local = v.heel + v.blade * place;
    let moved = (model_at(v.instance, local) - (before * vec4<f32>(local, 1.0)).xyz) / max(globals.delta_time, 0.004);
    let fast = length(moved);
    let way = moved / max(fast, 1e-3);
    middle -= way * min(fast * 0.035, 0.16);
    let turned = select(-1.0, 1.0, r.w > 0.5);
    var off = right * v.corner.x * large + upright * v.corner.y * large * 0.92;
    // Drawn out along the blade, so that they run into each other.
    off += b.up * dot(off, b.up) * clamp(b.long / large * 0.09, 0.1, 0.4);
    off += way * dot(off, way) * min(fast * 0.06, 0.5);
    let world = middle + off;

    // The two bolts that burn brightest near it, and where they run on it.
    var one = vec4<f32>(0.0);
    var two = vec4<f32>(0.0);
    var lit = vec3<f32>(0.0);
    for (var j = 0.0; j < GREAT_TO; j += 1.0) {
        let bolt = bolt_of(j, b);
        if (bolt.age <= 0.0 || bolt.age >= 1.0) { continue; }
        let tip = bolt.root + bolt.along * bolt.size.x * 0.8;
        let line = vec4<f32>(dot(bolt.root - middle, right), dot(bolt.root - middle, upright),
            dot(tip - middle, right), dot(tip - middle, upright)) / large;
        let near = length((line.xy + line.zw) * 0.5);
        let burns = stroke(bolt.age) * bolt.strong * smoothstep(2.4, 0.6, near);
        if (burns > lit.x) { two = one; lit.y = lit.x; one = line; lit.x = burns; }
        else if (burns > lit.y) { two = line; lit.y = burns; }
    }
    // And now and then one that nobody sees flickers deep inside.
    let beat = globals.time * 0.9 + k * 0.37 + b.seed;
    let m = floor(beat) % 997.0;
    let late = fract(beat) - 0.5 * rand(m, key + 6.0);
    lit.z = step(0.45, rand(m, key + 5.0)) * step(0.0, late) * (exp(-late * 16.0) + 0.7 * step(0.13, late) * exp(-(late - 0.13) * 11.0));

    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = v.corner;
    let which = floor(rand(n, key + 8.0) * 3.999);
    out.now = vec4<f32>(there * select(1.0, 0.42, veil) * mix(1.0, 0.35, smoothstep(3.0, 9.0, fast)), turned, which, clock * every);
    out.one = one;
    out.two = two;
    out.lit = vec4<f32>(lit, 1.0);
    return out;
}

fn model_at(instance: u32, local: vec3<f32>) -> vec3<f32> {
    return (get_world_from_local(instance) * vec4<f32>(local, 1.0)).xyz;
}

const TEAL: vec3<f32> = vec3<f32>(0.10, 0.48, 1.0);
const BLUE: vec3<f32> = vec3<f32>(0.10, 0.32, 1.0);
const VIOLET: vec3<f32> = vec3<f32>(0.42, 0.14, 1.0);

// The cloud's picture at `at` (-1 to 1): lit from the left, right and above, and
// how much is there.
fn puff(at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, which: f32) -> vec4<f32> {
    let inside = clamp(at, vec2<f32>(-0.99), vec2<f32>(0.99));
    let uv = vec2<f32>((which + inside.x * 0.5 + 0.5) * 0.25, 0.75 + (0.5 - inside.y * 0.5) * 0.25);
    return textureSampleGrad(art, art_sampler, uv, dx * vec2<f32>(0.125, 0.125), dy * vec2<f32>(0.125, 0.125));
}

// How a cloud rolls: heaps that turn against each other.
fn rolls(p: vec2<f32>, own: f32) -> vec2<f32> {
    let a = p * 3.1 + own * 2.3;
    let c = p * 6.7 - own * 1.7;
    return vec2<f32>(sin(a.y) + 0.45 * sin(c.y + 1.3 * sin(a.x)), sin(a.x + 1.9) + 0.45 * sin(c.x + 0.7) + 0.25);
}

// The light of a bolt that runs from `line.xy` to `line.zw`, at `p`: the way it
// comes from, and how much of it gets here.
fn from_bolt(p: vec2<f32>, line: vec4<f32>) -> vec3<f32> {
    let way = line.zw - line.xy;
    let t = clamp(dot(p - line.xy, way) / max(dot(way, way), 1e-4), 0.0, 1.0);
    let to = line.xy + way * t - p;
    let d = length(to);
    return vec3<f32>(to / max(d, 0.05), exp(-d * d * 14.0) + 0.16 * exp(-d * 3.2));
}

fn cloudy(in: VertexOutput, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let p = in.at;
    let q = vec2<f32>(p.x * in.now.y, p.y);
    // Two takes of one picture, each carried along and let go in turn.
    let flow = rolls(q, in.now.z) * 0.085;
    let clock = in.now.w * 0.33;
    let a = fract(clock);
    let c = fract(clock + 0.5);
    let one = puff(q - flow * (a - 0.5), dx, dy, in.now.z);
    let two = puff(q - flow * (c - 0.5), dx, dy, in.now.z);
    var art_now = mix(one, two, abs(a * 2.0 - 1.0));
    // Turned about, its left is its right.
    let left = select(art_now.y, art_now.x, in.now.y > 0.0);
    let right = select(art_now.x, art_now.y, in.now.y > 0.0);
    let above = art_now.z;
    let below = clamp(left + right - above, 0.0, 1.0);
    // It comes and goes from its thin parts.
    let there = in.now.x;
    let cover = art_now.w * smoothstep(0.0, 0.5, art_now.w - 0.75 * (1.0 - min(there * 1.6, 1.0))) * min(there * 1.3, 1.0);

    // By itself blue-black, its heaps gray where the sky finds them.
    var light = mix(vec3<f32>(0.010, 0.013, 0.022), vec3<f32>(0.090, 0.105, 0.130), above * above) + vec3<f32>(0.012, 0.016, 0.024) * left * left;
    let thin = 1.0 - 0.75 * art_now.w;
    for (var j = 0; j < 2; j++) {
        let got = from_bolt(p, select(in.two, in.one, j == 0));
        let faces = left * max(-got.x, 0.0) + right * max(got.x, 0.0) + above * max(got.y, 0.0) + below * max(-got.y, 0.0);
        let burns = select(in.lit.y, in.lit.x, j == 0) * got.z;
        // Only what is near it, and never to white.
        light += mix(vec3<f32>(0.20, 0.27, 0.46), vec3<f32>(0.52, 0.62, 0.80), burns * faces) * (1.0 - exp(-burns * (faces * faces * 1.5 + thin * 0.2)));
    }
    let deep = exp(-dot(p, p) * 5.0) * in.lit.z;
    light += vec3<f32>(0.20, 0.23, 0.55) * deep * (0.25 + 1.3 * (1.0 - above) * thin + 0.5 * below);
    return vec4<f32>(light * cover * air.look.x, cover);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dx = dpdx(in.at);
    let dy = dpdy(in.at);
    if (in.lit.w > 0.5) { return cloudy(in, dx, dy); }
    // Core, the light round it, when the leader gets there; and the current.
    let bolt = textureSampleGrad(art, art_sampler, in.at, dx, dy);
    let age = in.now.x;
    let reach = age / 0.13;
    // A leader feels its way out, bright at its tip.
    let lead = smoothstep(reach + 0.02, reach - 0.12, bolt.b) * (0.4 + 0.7 * smoothstep(0.16, 0.0, reach - bolt.b)) * step(age, 0.13);
    // Then all of it at once; then its main limbs once or twice more.
    let main_limbs = smoothstep(0.22, 0.6, bolt.a);
    let flash = step(0.13, age) * exp(-max(age - 0.13, 0.0) * 7.0);
    let again = step(0.42, age) * exp(-max(age - 0.42, 0.0) * 9.0) * 0.8
        + step(0.66, age) * exp(-max(age - 0.66, 0.0) * 9.0) * 0.55;
    // Between strokes it glows on, and at last breaks up,
    // from its far ends home; what is left of it holds to the steel.
    let gone = smoothstep(0.62, 1.0, age);
    let torn = 0.09 * sin(bolt.b * 61.0 + in.now.w) * sin(bolt.b * 23.0 + in.now.w * 1.7);
    let left = 1.35 * (1.0 - gone);
    let broken = smoothstep(left, left - 0.22, bolt.b + torn);
    let glows = step(0.13, age) * 0.42 * main_limbs * (1.0 - gone);
    let power = (lead * 0.7 + flash * (0.5 + 0.5 * smoothstep(0.05, 0.4, bolt.a)) + (again + glows) * main_limbs * broken) * in.now.z;

    let far = smoothstep(0.05, 0.9, bolt.b);
    let hue = mix(mix(TEAL, BLUE, smoothstep(0.0, 0.35, bolt.b)), VIOLET, clamp(in.now.y * 1.5 - 0.45 + 0.4 * far, 0.0, 0.95));
    let halo = bolt.g * bolt.g;
    let hot = mix(hue, vec3<f32>(0.86, 0.93, 1.0), smoothstep(0.1, 0.7, bolt.r));
    let light = (hot * bolt.r * 6.5 + hue * (halo * 3.6 + max(bolt.g - 0.22, 0.0) * 0.9) * smoothstep(0.10, 0.30, bolt.g)) * power;
    // It hides a little of a pale floor, or its colour is lost there.
    let hides = clamp((max(bolt.g - 0.2, 0.0) * 0.85 + bolt.r * 0.5) * power, 0.0, 0.75);
    return vec4<f32>(light * air.look.x, hides);
}
