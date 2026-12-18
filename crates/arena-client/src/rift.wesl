// A ground anchor's wound in the air (ADR 0136, `anchor_markers.rs`): an
// upright quad that turns to the viewer round the wound's axis, and one on
// the floor. Everything is drawn from numbers, with no texture, storage
// buffer or copy of the scene, so WebGPU and WebGL2 show the same.
//
// Its outline is that of a solid: each notch of its glass sticks out to one
// side of the axis, so the outline changes as the viewer walks round it
// though the quad always faces them. Through the opening shows the inside
// of three spheres centred on the wound and fixed in the world, with mist
// and stars on them: where a view ray meets each decides what is seen, so
// they slide past each other as the viewer moves, as things at three
// depths do. The result is premultiplied: the glass and the night cover,
// the edge's light adds and covers a little, so that its colour holds on a
// pale floor.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Rift {
    // The edge's colour: ally idle, ally flaring, hostile idle, hostile
    // flaring.
    edges: array<vec4<f32>, 4>,
    // The fine line where the glass ends, and the night behind it.
    heart: vec4<f32>,
    deep: vec4<f32>,
    // Height, the glass's half width, gap above the floor (m).
    size: vec4<f32>,
};

// How one wound stands, from its mesh tag (`tag` in `anchor_markers.rs`).
struct Stance {
    // Against its width at rest; 1 is open.
    width: f32,
    // How far down its cut has run, and how far it flares, 0 to 1.
    cut: f32,
    flare: f32,
    edge: vec3<f32>,
    seed: u32,
};

fn stance(tag: u32) -> Stance {
    var s: Stance;
    s.width = f32(tag & 1023u) / 256.0;
    s.cut = f32((tag >> 10u) & 31u) / 31.0;
    s.flare = f32((tag >> 15u) & 255u) / 255.0;
    // Indexed by constants: WebGL2 wants no others on a uniform's array.
    let hostile = ((tag >> 23u) & 1u) == 1u;
    let flaring = ((tag >> 24u) & 1u) == 1u;
    let idle = select(rift.edges[0].rgb, rift.edges[2].rgb, hostile);
    s.edge = select(idle, select(rift.edges[1].rgb, rift.edges[3].rgb, hostile), flaring);
    s.seed = tag >> 25u;
    return s;
}

@group(3) @binding(0) var<uniform> rift: Rift;

struct Vertex {
    @builtin(instance_index) instance: u32,
    // x and y on the quad (m); z the height of the floor's, 0 for the other.
    @location(0) position: vec3<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) plane: vec2<f32>,
    @location(2) @interpolate(flat) floor: f32,
    // The wound's middle, and the way round it the viewer stands.
    @location(3) @interpolate(flat) centre: vec3<f32>,
    @location(4) @interpolate(flat) facing: f32,
    @location(5) @interpolate(flat) held: u32,
};

const TAU: f32 = 6.2831853;

// The wound being drawn: its seed, and how far it stands open.
var<private> seed: u32;
var<private> open: f32;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let foot = model[3].xyz;
    let toward = view.world_position.xz - foot.xz;
    let away = max(length(toward), 1e-4);
    let flat_toward = toward / away;
    var at = foot;
    if v.position.z > 0.0 {
        at += v.position.xzy;
    } else {
        // The viewer's right, seen from the viewer.
        let right = vec3<f32>(flat_toward.y, 0.0, -flat_toward.x);
        at += right * v.position.x + vec3<f32>(0.0, rift.size.z + v.position.y, 0.0);
    }
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(at, 1.0);
    out.world = at;
    out.plane = v.position.xy;
    out.floor = sign(v.position.z);
    out.centre = foot + vec3<f32>(0.0, rift.size.z + rift.size.x * 0.5, 0.0);
    out.facing = atan2(flat_toward.x, flat_toward.y);
    out.held = get_tag(v.instance);
    return out;
}

fn mixed(n: u32) -> u32 {
    let state = n * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// 0 to 1, for a whole number and what it is wanted for.
fn chance(n: i32, salt: u32) -> f32 {
    return f32(mixed(u32(n + 4096) * 31u + salt * 7919u + seed) >> 8u) / 16777215.0;
}

fn chance3(cell: vec3<f32>, salt: u32) -> vec3<f32> {
    let i = vec3<i32>(cell) + vec3<i32>(512);
    let a = mixed(u32(i.x) + mixed(u32(i.y) + mixed(u32(i.z) + salt)));
    let b = mixed(a);
    let c = mixed(b);
    return vec3<f32>(f32(a >> 8u), f32(b >> 8u), f32(c >> 8u)) / 16777215.0;
}

// Smooth noise in space, 0 to 1.
fn cloud(p: vec3<f32>, salt: u32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let o = vec2<f32>(0.0, 1.0);
    let low = mix(
        mix(chance3(i + o.xxx, salt).x, chance3(i + o.yxx, salt).x, u.x),
        mix(chance3(i + o.xyx, salt).x, chance3(i + o.yyx, salt).x, u.x),
        u.y,
    );
    let high = mix(
        mix(chance3(i + o.xxy, salt).x, chance3(i + o.yxy, salt).x, u.x),
        mix(chance3(i + o.xyy, salt).x, chance3(i + o.yyy, salt).x, u.x),
        u.y,
    );
    return mix(low, high, u.z);
}

// How far notch `i` of an outline sticks out, 0 to 1, seen on the side of
// the wound that lies `turn` round it.
fn notch(i: i32, salt: u32, turn: f32) -> f32 {
    let toward = 0.5 + 0.5 * cos(turn - chance(i, salt + 1u) * TAU);
    let own = chance(i, salt);
    // Most are shallow; a few stick far out.
    return mix(own * own, toward * toward, 0.5) * select(1.0, 0.22, (i & 1) == 0);
}

// Where along the line notch `i` is, in notches: unevenly apart.
fn place(i: i32, salt: u32) -> f32 {
    return f32(i) + 0.8 * (chance(i, salt + 2u) - 0.5);
}

// The straight-edged line through `count` notches at `t` of the height.
fn jagged(t: f32, count: f32, salt: u32, turn: f32) -> f32 {
    let at = t * count;
    var i = i32(floor(at));
    i -= select(0, 1, at < place(i, salt));
    i += select(0, 1, at >= place(i + 1, salt));
    let a = place(i, salt);
    let b = place(i + 1, salt);
    return mix(notch(i, salt, turn), notch(i + 1, salt, turn), clamp((at - a) / (b - a), 0.0, 1.0));
}

// The slim pointed shape of the whole, 1 at its widest.
fn taper(t: f32) -> f32 {
    let x = clamp(t, 0.0, 1.0);
    // Widest a little above its middle, its foot drawn out long.
    let y = pow(x, 0.86);
    return pow(max(4.0 * y * (1.0 - y), 0.0), 0.8);
}

// Half widths (m) of the glass and of the opening at `t`.
fn widths(t: f32, turn: f32) -> vec2<f32> {
    let full = rift.size.y * taper(t);
    // Broad breaks, and fine chips along them.
    let chips = 0.055 * jagged(t, 31.0, 20u, turn) + 0.022 * jagged(t, 83.0, 30u, turn);
    let glass = full * (0.62 + 1.05 * jagged(t, 9.0, 10u, turn)) + chips * taper(t);
    let hole = rift.size.y * taper((t - 0.06) / 0.89);
    // The hole wanders, so the glass is thick here and a sliver there.
    let nicks = 0.04 * jagged(t, 37.0, 50u, turn) + 0.016 * jagged(t, 97.0, 56u, turn);
    let inside = hole * (0.36 + 0.75 * jagged(t, 12.0, 40u, turn)) + nicks * taper(t);
    return vec2<f32>(glass, min(inside, glass * 0.9)) * open;
}

// About how far (m) `across` lies outside each outline at `t`; below 0
// inside.
fn outside(across: f32, height: f32, turn: f32) -> vec2<f32> {
    const STEP: f32 = 0.006;
    // What sticks out leans: barbs, up in the upper half, down in the lower.
    let out = max(across - 0.5 * rift.size.y * taper(height) * open, 0.0);
    // Never at its points, which stay sharp.
    let lean = (1.0 - 2.0 * smoothstep(0.38, 0.62, height)) * smoothstep(0.06, 0.3, height)
        * (1.0 - smoothstep(0.7, 0.94, height));
    let barb = 0.2 + 1.1 * cloud(vec3<f32>(height * 5.0, sin(turn), cos(turn)), 131u);
    let t = height + lean * barb * out / rift.size.x;
    let here = widths(t, turn);
    let slope = (widths(t + STEP, turn) - here) / (STEP * rift.size.x);
    let beside = (vec2<f32>(across) - here) / sqrt(1.0 + slope * slope);
    // Past its points, the way to them.
    let past = max(max(-height, height - 1.0), 0.0) * rift.size.x;
    return select(beside, vec2<f32>(length(vec2<f32>(across, past))), past > 0.0);
}

// Glass broken like rock: faces each turned its own way, the cracks between
// them catching light or not, curved ripples where a blow ran through, and
// dull scuffed patches. `at` is a point of the solid (m), so the faces stay
// where they are as the viewer walks round.
fn broken(at: vec3<f32>, along: vec3<f32>, pixel: f32) -> vec3<f32> {
    // Taller than wide, and never in rows.
    let warped = at + 0.05 * vec3<f32>(cloud(at * 9.0, 101u), cloud(at * 8.0, 102u), cloud(at * 9.0, 103u));
    let p = warped * vec3<f32>(15.0, 7.5, 15.0);
    let base = floor(p - 0.5);
    var first = 9.0;
    var second = 9.0;
    var face = vec3<f32>(0.0);
    var heart = vec3<f32>(0.0);
    for (var i = 0; i < 8; i++) {
        let cell = base + vec3<f32>(f32(i & 1), f32((i >> 1) & 1), f32((i >> 2) & 1));
        let point = cell + 0.15 + 0.7 * chance3(cell, 111u);
        let d = length(p - point);
        if d < first {
            second = first;
            first = d;
            face = chance3(cell, 117u);
            heart = point;
        } else if d < second {
            second = d;
        }
    }
    // A shallow ripple runs out from a corner of each face.
    let run = length(p - heart - (face - 0.5) * 1.6);
    let ripple = sin(run * 26.0 + face.x * 40.0) * (1.0 - smoothstep(0.02, 0.06, pixel * 4.0));
    let normal = normalize((face - 0.5) * 2.2 - along * 0.9 + vec3<f32>(0.0, 0.10, 0.06) * ripple);
    let light = vec3<f32>(0.36, 0.82, 0.44);
    let gleam = pow(max(dot(reflect(along, normal), light), 0.0), 14.0);
    let scuff = cloud(at * 46.0, 121u) * cloud(at * 17.0, 122u);
    let lit = 0.25 + 0.75 * max(dot(normal, light), 0.0);
    var colour = vec3<f32>(0.020, 0.023, 0.032) * lit * (0.5 + face.y);
    colour += vec3<f32>(0.085, 0.092, 0.105) * lit * smoothstep(0.14, 0.42, scuff);
    colour += vec3<f32>(0.26, 0.31, 0.38) * gleam * (0.35 + 0.65 * face.z);
    // Cracks: some of them chipped and pale, the rest black.
    let gap = second - first;
    let crack = 1.0 - smoothstep(0.02, 0.07 + pixel * 8.0, gap);
    let chipped = smoothstep(0.45, 0.75, cloud(at * 13.0, 127u));
    return mix(colour, vec3<f32>(0.11, 0.13, 0.16) * chipped, crack * 0.85);
}

// A line `wide` (m, from its middle) on distance `d`, never thinner than
// the pixel.
fn line(d: f32, wide: f32, pixel: f32) -> f32 {
    let w = max(wide, pixel * 0.85);
    return 1.0 - smoothstep(w * 0.35, w, abs(d));
}

// Where the ray `along` from `start` (both about the wound's middle) leaves
// the sphere of `radius`, as a direction from that middle.
fn leaves(start: vec3<f32>, along: vec3<f32>, radius: f32) -> vec3<f32> {
    let b = dot(start, along);
    let c = dot(start, start) - radius * radius;
    return (start + along * (sqrt(max(b * b - c, 0.0)) - b)) / radius;
}

// Stars on a sphere `size` cells in radius, seen toward `to`: at most one
// to a cell, `share` of the cells. `pixel` is how far apart two pixels meet
// it, as directions.
fn stars(to: vec3<f32>, size: f32, share: f32, pixel: f32, salt: u32) -> f32 {
    let at = to * size;
    let cell = floor(at);
    let seeds = chance3(cell, salt);
    let place = 0.3 + 0.4 * chance3(cell, salt + 7u);
    let bright = fract(seeds.x * 57.0);
    let own = 0.035 + 0.06 * bright * bright;
    // Drawn no smaller than a pixel, but as much fainter.
    let shown = max(own, pixel * size * 0.75);
    // Brought onto the sphere, or most would lie above or below it.
    let d = length(at - normalize(cell + place) * size);
    let twinkle = 0.75 + 0.25 * sin(globals.time * (0.6 + seeds.y * 1.4) + seeds.z * TAU);
    let lit = (1.0 - smoothstep(shown * 0.25, shown, d)) * min(1.0, own / shown + 0.25);
    return select(0.0, lit * (0.35 + 1.1 * bright) * twinkle, seeds.y < share);
}

// The other place, where a ray leaves each sphere; `spread` is how far apart
// two pixels meet the middle and the far one.
fn night(near: vec3<f32>, middle: vec3<f32>, far: vec3<f32>, spread: vec2<f32>) -> vec3<f32> {
    let t = globals.time;
    let deep = rift.deep.rgb;
    let drift = vec3<f32>(0.03, -0.045, 0.02) * t;
    let wide = cloud(far * 2.3 + drift * 0.4, 3u);
    let bank = cloud(middle * 3.1 + drift + wide * 0.8, 5u) * 0.65
        + cloud(middle * 7.3 - drift * 1.4, 9u) * 0.35;
    let wisp = cloud(near * 4.2 + drift * 2.2 + bank, 11u);
    // Darkest night, violet where the far cloud gathers, a paler bank of
    // mist before it.
    let dusk = deep * 0.72 + vec3<f32>(0.014, 0.018, 0.045);
    var colour = dusk * (0.05 + 0.5 * smoothstep(0.25, 0.85, wide));
    colour += stars(far, 16.0, 0.5, spread.y, 21u) * vec3<f32>(0.8, 0.78, 1.0) * 1.6;
    colour += stars(far, 30.0, 0.5, spread.y, 27u) * vec3<f32>(0.6, 0.56, 0.95) * 0.8;
    let veil = smoothstep(0.48, 0.82, bank);
    colour = mix(colour, dusk * 1.5 + vec3<f32>(0.012, 0.012, 0.03), veil * 0.6);
    colour += stars(middle, 9.0, 0.28, spread.x, 33u) * vec3<f32>(0.92, 0.9, 1.0) * 2.0;
    // Nearest, dark shreds of mist drifting across it all.
    return colour * (1.0 - 0.6 * smoothstep(0.5, 0.8, wisp));
}

// The glow on the floor, with a few short cracks: premultiplied.
fn ground(at: vec2<f32>, pixel: f32, flare: f32, edge: vec3<f32>) -> vec4<f32> {
    let r = length(at);
    let shown = clamp(open, 0.0, 1.0);
    let fade = (1.0 - smoothstep(0.5, 1.08, r)) * shown;
    let glow = exp(-r * r * mix(7.0, 3.5, flare)) * fade * (0.17 + 0.9 * flare);
    var crack = 0.0;
    var dark = 0.0;
    let angle = atan2(at.y, at.x);
    for (var i = 0; i < 4; i++) {
        let kink = 0.16 * sin(r * 9.0 + chance(i, 61u) * TAU) + 0.07 * sin(r * 23.0 + f32(i));
        let heading = (f32(i) + 0.75 * chance(i, 60u)) * TAU / 4.0 + kink;
        let turned = angle - heading;
        let off = abs(turned - TAU * round(turned / TAU)) * r;
        let reach = 0.42 + 0.36 * chance(i, 62u);
        let along = 1.0 - smoothstep(reach * 0.35, reach, r);
        let wide = 0.022 * along + 0.003;
        crack = max(crack, line(off, wide, pixel) * along);
        dark = max(dark, (1.0 - smoothstep(wide, wide * 3.5, off)) * along);
    }
    let lit = glow + crack * shown * (0.4 + 1.6 * flare);
    let cover = max(dark * 0.55, crack * 0.8) * shown;
    return vec4<f32>(edge * lit, clamp(cover + glow * 0.35, 0.0, 1.0));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Gradients first, outside every branch.
    let pixel = max(length(dpdx(in.plane)), length(dpdy(in.plane)));
    let start = in.world - in.centre;
    let along = normalize(in.world - view.world_position);
    let near = leaves(start, along, 1.5);
    let middle = leaves(start, along, 2.6);
    let far = leaves(start, along, 6.0);
    let spread = vec2<f32>(length(fwidth(middle)), length(fwidth(far)));
    let held = stance(in.held);
    seed = held.seed;
    open = held.width;
    let flare = held.flare;
    let edge = held.edge;
    if in.floor > 0.5 {
        return ground(in.plane, pixel, flare, edge);
    }

    let t = in.plane.y / rift.size.x;
    let across = abs(in.plane.x);
    let side = sign(in.plane.x + 1e-5);
    // The way round the wound of the side seen here.
    let turn = in.facing + side * TAU * 0.25;
    let d = outside(across, t, turn);
    let cut = smoothstep(0.98 - held.cut, 1.02 - held.cut, t + 0.02);

    // The opening has thickness: its far side, a hand behind, is seen
    // shifted by the slope of the view.
    let lower = along.y / max(length(along.xz), 0.2) * 0.1;
    let back = outside(across, (in.plane.y + lower) / rift.size.x, turn);

    let body = (1.0 - smoothstep(-0.5 * pixel, 0.5 * pixel, d.x)) * cut;
    let inside = 1.0 - smoothstep(-0.5 * pixel, 0.5 * pixel, d.y);
    let through = 1.0 - smoothstep(-0.5 * pixel, 0.5 * pixel, back.y);

    let solid = vec3<f32>(sin(turn) * across, in.plane.y, cos(turn) * across);
    var glass = vec3<f32>(0.0);
    var behind = vec3<f32>(0.0);
    if body > 0.0 && inside < 1.0 {
        glass = broken(solid, along, pixel);
    }
    // Deeper toward the hole, chipped bright and lit by the edge outside.
    glass *= mix(0.35, 1.0, smoothstep(-0.11, -0.01, d.x));
    glass += edge * 0.10 * smoothstep(-0.045, 0.0, d.x) * (0.4 + 8.0 * glass.b);
    if body > 0.0 && inside > 0.0 {
        // Its broken thickness, seen through the hole, and the night past it.
        if through < 1.0 {
            let thick = solid * 1.3 + vec3<f32>(0.0, 3.0, 0.0);
            behind = broken(thick, along, pixel) * 0.45 + rift.deep.rgb * 0.05;
        }
        if through > 0.0 {
            var sky = night(near, middle, far, spread);
            // It darkens toward the glass, as down a deep hole.
            sky *= mix(0.35, 1.0, 1.0 - smoothstep(-0.09, 0.0, back.y));
            sky = sky * (1.0 + 0.6 * flare) + rift.deep.rgb * 0.08 * flare;
            behind = mix(behind, sky, through);
        }
    }
    var colour = mix(glass, behind, inside) * body;

    // Where light runs along the break: it creeps, mostly dim, with a few
    // stretches white hot.
    let run = cloud(vec3<f32>(t * 6.0, side * 3.0, globals.time * 0.22), 81u);
    let hot = smoothstep(0.5, 0.8, run);

    // The fine cold line where the glass ends, in places.
    let hole = widths(t, turn).y;
    let heart = line(d.y, 0.004, pixel) * body * smoothstep(0.01, 0.04, hole);
    colour += rift.heart.rgb * heart * (0.04 + 0.5 * hot + 1.0 * flare);

    // The razor edge, in its side's colour, never out.
    // It frays: thick and thin within a hand's breadth.
    let fray = 0.35 + 1.1 * cloud(vec3<f32>(in.plane.y * 34.0, side * 5.0, globals.time * 0.1), 83u);
    let razor = line(d.x, (0.006 + 0.010 * hot) * fray + 0.012 * flare, pixel) * cut;
    let bright = (1.0 + 2.6 * hot) * fray + 7.0 * flare;
    colour += (edge * bright + rift.heart.rgb * (1.1 * hot + 3.0 * flare)) * razor;

    // Its halo in the air, gone before the quad ends.
    // From the smooth shape within the breaks: `outside` is only near
    // the outline a true distance.
    let past = max(max(-t, t - 1.0), 0.0) * rift.size.x;
    let far_off = length(vec2<f32>(max(across - rift.size.y * taper(t) * open, 0.0), past));
    let rim = 1.0 - smoothstep(0.12, 0.42, far_off);
    let spilt = smoothstep(0.72 - held.cut, 1.02 - held.cut, t);
    let halo = exp(-far_off * mix(13.0, 5.0, flare)) * (1.0 - body) * rim * spilt
        * (0.09 + 0.12 * hot + 0.55 * flare) * smoothstep(0.0, 0.15, open + flare) * held.cut;
    colour += edge * halo;

    let alpha = clamp(max(body, razor * 0.9) + halo * 0.5, 0.0, 1.0);
    return vec4<f32>(colour, alpha);
}
