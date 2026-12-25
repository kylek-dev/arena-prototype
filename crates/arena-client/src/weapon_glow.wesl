// A weapon glow (ADR 0150, 0180, 0196; `weapon_glow.rs`), an infusion to
// players, in two draws. The shell is the blade drawn again on its own
// steel, as the matter its infusion has made of it: scale and forge heat,
// rime, wet blood, basalt split by lava, burnt metal under an arc. Most of
// it is dark and rough, lit like the steel it replaces; its light breaks
// out in places, uneven, and gutters. It never leaves the steel.
//
// The aura is the light in the air: one quad that faces the eye along the
// blade's line, several blade widths wide, filled with a few large soft
// lobes torn by smoke that rises in the world, with soot between them. It
// knows nothing of the blade's outline, so no bubble can show
// it; every lobe ends inside the quad, so the quad has no edge at any
// angle, and seen along the blade it is a round light. The quad is drawn in
// slices, from a little behind the blade to its own depth, each with
// its share of the light: a leg or the floor close behind the blade hides
// them one after another, so the light sinks into it with no hard line, and
// needs no depth texture for that. A body before the blade hides them all:
// the light shows round it, never on it. Its deep colour and its soot cover
// some of what is behind it, so it holds over the pale floor; the rest adds.
//
// Light above 1 feeds bloom, where it is on. Nothing depends on bloom.
//
// Only the part the weapon model marks as its `Glow` is drawn (the whole
// blade, or a staff's head). Each vertex of the shell carries where on that
// part it is (how far along, from the heel's 0 at the guard to the tip's 1,
// and on which side of its middle, -1 to 1) and the part's length, all
// measured from the part itself, so the same numbers fit a dagger, a
// greatsword and a crystal. Everything is drawn from numbers, with no
// texture, storage buffer or depth read: WebGPU and WebGL2 show the same.
// The result is premultiplied.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag, mesh_normal_local_to_world};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Glow {
    // Its hottest colour (linear); w: the brightness of its bare edge.
    core: vec4<f32>,
    // The blade's own light; w: its brightness over the faces.
    glow: vec4<f32>,
    // The outline's brightness, the aura's, how far the aura reaches from
    // a blade 0.3 m long (m), and how much the light covers.
    light: vec4<f32>,
    // How deep it gutters, flickers a second, blade lengths a second its
    // light runs up the blade, how broken its edge line is.
    moves: vec4<f32>,
    // x: 1 for the aura, 0 for the shell; y: the pattern; z, w: its grain
    // and speed (1: its own).
    mode: vec4<f32>,
    // How far the aura darkens toward the accent, how much of the blade is
    // dark crust rather than light, how fast the aura's lobes run toward
    // the tip (m/s), and the brightness of its hottest places.
    more: vec4<f32>,
    // The accent (linear): soot, crust, the void's black; w: how far its
    // smoke tears the aura.
    accent: vec4<f32>,
    // The aura's saturated colour (linear); w: how far the blade is its
    // infusion's matter rather than the weapon's own steel.
    outer: vec4<f32>,
    // What stands in the air (`glows::AirForm`), and the room it needs
    // beside, below and above a blade 0.3 m long (m).
    room: vec4<f32>,
};

@group(3) @binding(0) var<uniform> glow: Glow;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Up the blade, 0 to 1, and toward its cutting edge, 0 to 1.
    @location(2) blade: vec2<f32>,
    // The blade's length (m), and the side of its middle, -1 to 1. The
    // aura: its slice's share of the light, and how deep the slice lies, 0
    // behind the blade to 1 before it.
    @location(3) size: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) blade: vec2<f32>,
    @location(3) @interpolate(flat) length: f32,
    @location(4) @interpolate(flat) seed: f32,
    @location(5) side: f32,
    // The aura: where this is on its quad, along the blade's line from its
    // heel and across it (m), and that line's length as seen and its reach.
    @location(6) at: vec2<f32>,
    @location(7) @interpolate(flat) span: vec2<f32>,
    // Its slice's share of the light.
    @location(8) @interpolate(flat) share: f32,
    // How strongly it burns now, and each lobe's hot spot: the same all over
    // the quad, so worked out once a corner.
    @location(9) @interpolate(flat) burns: vec4<f32>,
    @location(10) @interpolate(flat) strength: f32,
};

const TAU: f32 = 6.2831853;

// How far behind the blade the aura's slices begin, in reaches, and how far
// before it they end (m): the hand's own depth, no more, or the light would
// show through a body standing between the blade and the eye.
const SLICES_BEHIND: f32 = 0.45;
const SLICES_BEFORE: f32 = 0.04;

// The patterns, as `[glows.*] pattern` names them (`glows::Pattern`).
const FORGE: f32 = 0.0;
const STORM: f32 = 1.0;
const FROST: f32 = 2.0;
const HOLLOW: f32 = 3.0;
const MOLTEN: f32 = 4.0;
const RUNES: f32 = 5.0;
const VENOM: f32 = 6.0;
const CRYSTAL: f32 = 7.0;
const SPECTRAL: f32 = 8.0;
const GILT: f32 = 9.0;
const SMOKE: f32 = 10.0;
const SHEEN: f32 = 11.0;
const ICE: f32 = 12.0;
const BLOOD: f32 = 13.0;
const RIFT: f32 = 14.0;
const LUNAR: f32 = 15.0;

// What stands in the air (`glows::AirForm`).
const HAZE: f32 = 0.0;
const THREADS: f32 = 1.0;
const STRIKES: f32 = 2.0;
const MIST: f32 = 3.0;
const MAW: f32 = 4.0;

fn airs(form: f32) -> bool {
    return abs(glow.room.x - form) < 0.5;
}

fn is(pattern: f32) -> bool {
    return abs(glow.mode.y - pattern) < 0.5;
}

// How much larger what stands round a blade `length` m long is than round
// a dagger.
fn grown(length: f32) -> f32 {
    return clamp(sqrt(length / 0.3), 0.75, 1.9);
}

// The aura's quad: `position` is the heel, `normal` the way from it to the
// tip, `blade` the corner (0 or 1 along, -1 or 1 across).
fn aura(v: Vertex, model: mat4x4<f32>) -> VertexOutput {
    let heel = (model * vec4<f32>(v.position, 1.0)).xyz;
    let tip = heel + (model * vec4<f32>(v.normal, 0.0)).xyz;
    let middle = (heel + tip) * 0.5;
    let eye = view.world_position;
    let far = max(distance(eye, middle), 0.05);
    let facing = (eye - middle) / far;
    // Both ends as the eye sees them, on the plane through the middle that
    // faces it.
    let near_heel = dot(eye - heel, facing);
    let near_tip = dot(eye - tip, facing);
    let a = eye + (heel - eye) * far / max(near_heel, 0.05);
    let b = eye + (tip - eye) * far / max(near_tip, 0.05);
    let seen = distance(a, b);
    // Seen along the blade there is no direction left: any one will do, for
    // the light is round then.
    let up = select(normalize(cross(facing, vec3<f32>(0.31, 0.2, 0.93))), (b - a) / max(seen, 1e-4), seen > 1e-3);
    let across = cross(facing, up);
    let reach = glow.light.z * grown(distance(heel, tip));
    var at = vec2<f32>(mix(-reach, seen + reach, v.blade.x), v.blade.y * reach);
    var world = a + up * at.x + across * at.y;
    var line = vec2<f32>(seen, reach);
    var nearer = v.blade.x;
    if !airs(HAZE) {
        // Something that falls, rises or has a shape of its own: a frame on
        // the eye's axes with room for it round the whole blade, `at` from
        // the heel to the right and up, `span` the tip there.
        let right = normalize(cross(view.world_from_view[1].xyz, facing));
        let above = cross(facing, right);
        line = vec2<f32>(dot(b - a, right), dot(b - a, above));
        let room = glow.room.yzw * grown(distance(heel, tip));
        let low = min(line, vec2<f32>(0.0)) - vec2<f32>(room.x, room.y);
        let high = max(line, vec2<f32>(0.0)) + vec2<f32>(room.x, room.z);
        at = mix(low, high, vec2<f32>(v.blade.x, v.blade.y * 0.5 + 0.5));
        world = a + right * at.x + above * at.y;
        nearer = clamp(dot(at, line) / max(dot(line, line), 1e-5), 0.0, 1.0);
    }
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    // As deep as the blade's own line there, and before or behind it as its
    // slice lies.
    let end = mix(heel, tip, nearer) + facing * mix(-SLICES_BEHIND * reach, SLICES_BEFORE, v.size.y);
    let deep = view.clip_from_world * vec4<f32>(end, 1.0);
    out.clip.z = clamp(deep.z / max(deep.w, 0.01), 0.0, 1.0) * out.clip.w;
    out.world = world;
    // Where on the screen's own axes it is from the heel (m): the smoke
    // rises there, however the blade is held.
    out.normal = vec3<f32>(
        dot(world - a, view.world_from_view[0].xyz),
        dot(world - a, view.world_from_view[1].xyz),
        0.0,
    );
    out.blade = v.blade;
    out.length = distance(heel, tip);
    out.side = 0.0;
    out.at = at;
    out.span = line;
    out.share = v.size.x;
    out.seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    let t = globals.time;
    let pace = glow.mode.w;
    out.strength = glow.light.y * (1.0 - glow.moves.x * (1.0 - gutter(t * glow.moves.y, out.seed)));
    if is(STORM) {
        // It flares with the great arcs.
        out.strength *= mix(0.8, 1.5, arcing(t * pace, out.seed));
    }
    out.burns = vec4<f32>(lobe_burns(0.0, out.seed), lobe_burns(1.0, out.seed), lobe_burns(2.0, out.seed), lobe_burns(3.0, out.seed));
    return out;
}

// How hot lobe `k` burns now, each guttering in its own time.
fn lobe_burns(k: f32, seed: f32) -> f32 {
    let burns = gutter(globals.time * (1.6 + 1.5 * hash(vec3(k, seed, 9.0))) * glow.mode.w, k * 5.3 + seed);
    return burns * burns * 1.7;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    if glow.mode.x > 0.5 {
        return aura(v, model);
    }
    let normal = normalize(mesh_normal_local_to_world(v.normal, v.instance));
    let steel = (model * vec4<f32>(v.position, 1.0)).xyz;
    let eye = normalize(view.world_position - steel);
    // On the steel, and a hair toward the eye so no ridge pokes through.
    let world = steel + normal * 0.0008 + eye * 0.002;
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = normal;
    out.blade = v.blade;
    out.length = v.size.x;
    out.side = v.size.y;
    out.at = vec2<f32>(0.0);
    out.span = vec2<f32>(0.0);
    out.share = 1.0;
    out.burns = vec4<f32>(0.0);
    out.strength = 0.0;
    out.seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    return out;
}

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

// Smooth noise over a plane, 0 to 1; `seed` picks which.
fn noise(p: vec2<f32>, seed: f32) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(vec3(cell, seed)), hash(vec3(cell + vec2(1.0, 0.0), seed)), u.x),
        mix(hash(vec3(cell + vec2(0.0, 1.0), seed)), hash(vec3(cell + vec2(1.0, 1.0), seed)), u.x),
        u.y,
    );
}

// Three octaves of it, each turned, 0 to 1.
fn fbm(p: vec2<f32>, seed: f32) -> f32 {
    let q = vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) * 2.13;
    let r = vec2<f32>(q.x * 0.6 - q.y * 0.8, q.x * 0.8 + q.y * 0.6) * 2.07;
    return noise(p, seed) * 0.52 + noise(q, seed + 3.7) * 0.3 + noise(r, seed + 7.9) * 0.18;
}

// Smooth noise in time, 0 to 1.
fn wander(t: f32, seed: f32) -> f32 {
    let f = fract(t);
    return mix(hash(vec3(floor(t), seed, 7.7)), hash(vec3(floor(t) + 1.0, seed, 7.7)), f * f * (3.0 - 2.0 * f));
}

// A fire's own unevenness: slow swells, quick stutter and now and then a
// drop, 0 to 1. Never a wave.
fn gutter(t: f32, seed: f32) -> f32 {
    let slow = wander(t, seed);
    let quick = wander(t * 4.3, seed + 1.0);
    let drop = smoothstep(0.12, 0.3, wander(t * 1.7, seed + 2.0));
    return (slow * 0.55 + quick * 0.45) * (0.45 + 0.55 * drop);
}

// Cells: the distance to the nearest cell's point and the next nearest,
// and the nearest cell's own number, 0 to 1.
fn cells(p: vec2<f32>, seed: f32) -> vec3<f32> {
    let cell = floor(p);
    let f = fract(p);
    var first = 8.0;
    var second = 8.0;
    var id = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2<f32>(f32(x), f32(y));
            let c = cell + o;
            let point = vec2<f32>(hash(vec3(c, seed)), hash(vec3(c, seed + 17.3)));
            let d = length(o + point - f);
            if d < first {
                second = first;
                first = d;
                id = hash(vec3(c, seed + 41.9));
            } else if d < second {
                second = d;
            }
        }
    }
    return vec3<f32>(first, second, id);
}

// The distance from `p` to the segment from `a` to `b`.
fn segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

// One glyph's strokes at `q` (0 to 1 in its box), chosen by `bits`.
fn glyph(q: vec2<f32>, bits: u32) -> f32 {
    var d = 10.0;
    // The stem is always there, so every glyph reads as one.
    d = min(d, segment(q, vec2(0.5, 0.12), vec2(0.5, 0.88)));
    if (bits & 1u) != 0u { d = min(d, segment(q, vec2(0.2, 0.15), vec2(0.2, 0.6))); }
    if (bits & 2u) != 0u { d = min(d, segment(q, vec2(0.8, 0.4), vec2(0.8, 0.85))); }
    if (bits & 4u) != 0u { d = min(d, segment(q, vec2(0.2, 0.85), vec2(0.5, 0.65))); }
    if (bits & 8u) != 0u { d = min(d, segment(q, vec2(0.5, 0.5), vec2(0.8, 0.3))); }
    if (bits & 16u) != 0u { d = min(d, segment(q, vec2(0.2, 0.15), vec2(0.5, 0.35))); }
    if (bits & 32u) != 0u { d = min(d, segment(q, vec2(0.5, 0.88), vec2(0.8, 0.7))); }
    if (bits & 64u) != 0u { d = min(d, segment(q, vec2(0.25, 0.45), vec2(0.75, 0.45))); }
    return d;
}

// `x` cut at `at`: a painted shape's edge, one pixel soft, or a little more
// close up, never a blur.
fn cut(x: f32, at: f32) -> f32 {
    let soft = clamp(fwidth(x) * 0.7, 0.015, 0.2);
    return smoothstep(at - soft, at + soft, x);
}

// A vein where noise crosses its middle: `wide` in the noise's own measure,
// thinner than a pixel never.
fn vein(n: f32, wide: f32) -> f32 {
    let half = max(wide, clamp(fwidth(n), 0.0, 0.2) * 0.8);
    return 1.0 - smoothstep(half * 0.45, half * 1.25, abs(n - 0.5));
}

// A line where `x` nears 0, `wide` across but never thinner than a pixel, so
// it does not break into dots far away.
fn seam_line(x: f32, wide: f32) -> f32 {
    let pixel = clamp(fwidth(x), 0.0, 0.25);
    let half = max(wide, pixel * 0.8);
    return 1.0 - smoothstep(half * 0.6, half * 1.3, x);
}

// Its light at heat `x`, as metal cools: nothing, deep, its own colour,
// and its hottest only at the very top.
fn fire(x: f32) -> vec3<f32> {
    let deep = glow.outer.rgb * (0.55 * smoothstep(0.02, 0.45, x));
    let own = mix(deep, glow.glow.rgb * 1.1, smoothstep(0.26, 0.6, x));
    return mix(own, glow.core.rgb * glow.more.w * 1.25, smoothstep(0.66, 0.95, x));
}

// A soft round light: 1 in its middle, and exactly 0 from `reach` out.
fn soft(d: vec2<f32>, reach: f32) -> f32 {
    let x = max(0.0, 1.0 - dot(d, d) / (reach * reach));
    return x * x * x;
}

const LOBES: i32 = 4;

// The light in the air round the blade.
fn air(in: VertexOutput) -> vec4<f32> {
    let t = globals.time;
    let pace = glow.mode.w;
    let seen = in.span.x;
    let reach = in.span.y;
    // A blade a few pixels wide has only this to be seen by: stronger there.
    let pixel = length(fwidth(in.at));
    let h = in.strength * (1.15 + 1.05 * smoothstep(0.004, 0.012, pixel));
    // Large lobes, each its own size, strength and slow sway; together they
    // are the haze. A lobe's furthest point is 0.98 of the reach.
    var haze = 0.0;
    var hot = 0.0;
    let run = t * glow.more.z * 0.25 / max(in.length, 0.1);
    for (var k = 0; k < LOBES; k++) {
        let kf = f32(k);
        let own = hash(vec3(kf, in.seed, 5.0));
        let other = hash(vec3(kf, in.seed, 9.0));
        let up = fract((kf + 0.5 + 0.7 * (own - 0.5)) / f32(LOBES) + run);
        // One leaving at the tip dies away, as the next is born at the heel.
        let alive = select(1.0, smoothstep(0.0, 0.15, up) * smoothstep(1.0, 0.8, up), glow.more.z != 0.0);
        let sway = vec2<f32>(sin(t * (0.5 + own) + kf * 2.4), sin(t * (0.7 + 0.6 * other) + kf * 4.1 + in.seed));
        let centre = vec2<f32>(up * seen, 0.0) + sway * vec2<f32>(0.05, 0.16) * reach;
        let wide = reach * (0.5 + 0.3 * other) * (1.0 + 0.02 * sway.x);
        // Weaker at the guard, where the hand and the hip are.
        let away = 0.4 + 0.6 * smoothstep(0.0, 0.45, up);
        haze += soft(in.at - centre, wide) * (0.35 + 0.65 * own) * alive * away;
        // Its hot spot, near the steel.
        let spot = vec2<f32>(up * seen, sway.y * 0.05 * reach);
        hot += soft(in.at - spot, reach * (0.2 + 0.18 * own)) * in.burns[k] * alive * away;
    }
    // The quad's empty corners.
    if haze + hot < 0.0005 {
        return vec4<f32>(0.0);
    }
    // Smoke rising past it in the world, bent by its own turning, tears the
    // light into rags and leaves soot where it is thick. It hangs from the
    // blade, so it goes where the blade goes.
    let rag = glow.accent.w;
    let place = in.normal.xy;
    let rise = vec2<f32>(0.0, t * 0.5 * pace);
    let drift = (place - rise) * vec2<f32>(13.0, 8.5);
    let bend = vec2<f32>(noise(drift * 0.8 + 3.0, in.seed), noise(drift * 0.8 + 11.0, in.seed + 1.0)) - 0.5;
    let thick = fbm(drift + bend * 2.6, in.seed + 2.0);
    let torn = smoothstep(0.26, 0.66, thick + 0.12 * haze);
    // Near the steel the light holds together, farther out it is rags.
    let along = clamp(in.at.x, 0.0, seen);
    let close = soft(in.at - vec2<f32>(along, 0.0), reach * 0.5);
    let whole = mix(1.0, mix(0.12, 1.75, torn), rag * (1.0 - 0.45 * close));
    let dense = 1.0 - exp(-1.5 * haze * whole);
    let bright = 1.0 - exp(-1.3 * hot * mix(1.0, 0.35 + torn, rag));
    let soot = rag * smoothstep(0.52, 0.24, thick) * smoothstep(0.02, 0.5, haze);
    // Smoke dulls its colour; only by the steel is it pure.
    let outer = mix(vec3<f32>(dot(glow.outer.rgb, vec3<f32>(0.3, 0.5, 0.2))), glow.outer.rgb, 0.84 + 0.16 * bright);
    let dark = glow.more.x;
    // Deep and saturated far out, its full colour nearer, its own hot light
    // at the steel; a dark one is stained shadow far out.
    let deep = mix(outer * 0.8, outer * 0.12 + glow.accent.rgb * 0.05, dark);
    // Thinning twice as fast as it covers, so that over the dark too it dies
    // away and never ends.
    let ash = 1.0 - 0.75 * dark;
    // What light a dark one has not eaten yet hangs in the thick of its
    // smoke, and parts it from a dark ground.
    let brink = dark * dense * smoothstep(0.4, 0.78, thick) * (0.6 + 0.7 * bright);
    let lit = (deep * dense * (0.25 + 0.75 * dense) + outer * 2.4 * brink + outer * 1.35 * bright * ash
        + glow.glow.rgb * 0.95 * bright * bright * ash) * h * (1.0 - 0.6 * soot)
        + glow.accent.rgb * 0.3 * soot * min(h, 1.0);
    let cover = clamp((dense * mix(0.3 + 0.4 * dense, 0.85, dark) + 0.3 * bright + 0.55 * soot) * min(h, 1.2) * glow.light.w, 0.0, 0.92);
    var arc = 0.0;
    if is(STORM) {
        arc = leaps(in, t * pace, pixel);
    }
    // One slice's part of it: all of them over each other are exactly this.
    let part = 1.0 - pow(1.0 - cover, in.share);
    return vec4<f32>(lit * select(in.share, part / cover, cover > 0.001)
        + mix(glow.glow.rgb, glow.core.rgb * 2.2, smoothstep(0.35, 0.9, arc)) * arc * in.share, part);
}

// Arcs that leave the blade, jump through the air and come back to it, each
// somewhere else at every stutter: one always, a second mostly, and both
// great ones while `arcing`. `pixel` is handed in: browsers refuse a
// derivative taken after `air`'s early return.
fn leaps(in: VertexOutput, t: f32, pixel: f32) -> f32 {
    let great = arcing(t, in.seed);
    let wide = (0.0011 + 0.0009 * great) + 0.7 * pixel;
    var arc = 0.0;
    for (var k = 0; k < 2; k++) {
        let own = in.seed + f32(k) * 13.0;
        let roll = floor(t * (13.0 + 6.0 * f32(k)));
        let start = hash(vec3(roll, own, 1.0)) * 0.6 * in.span.x;
        let long = (0.22 + 0.25 * hash(vec3(roll, own, 2.0)) + 0.25 * great) * in.span.x;
        let x = (in.at.x - start) / max(long, 0.01);
        let side = select(-1.0, 1.0, hash(vec3(roll, own, 3.0)) > 0.5);
        let bow = 4.0 * x * (1.0 - x) * side * (0.12 + 0.2 * hash(vec3(roll, own, 4.0)) + 0.1 * great) * in.span.y;
        // Pinned to the blade at both ends, wild between; its light runs
        // thick and thin along it.
        let loose = smoothstep(0.0, 0.2, x) * smoothstep(1.0, 0.8, x);
        let kink = loose * ((noise(vec2(in.at.x * 38.0, roll), own) - 0.5) * 0.075
            + (noise(vec2(in.at.x * 101.0, roll), own) - 0.5) * 0.03
            + (noise(vec2(in.at.x * 260.0, roll), own) - 0.5) * 0.009);
        let full = 0.45 + 0.75 * noise(vec2(in.at.x * 70.0, roll), own + 4.0);
        let d = abs(in.at.y - bow - kink);
        let on = step(0.0, x) * step(x, 1.0);
        let alight = max(great, select(step(0.35, hash(vec3(roll, own, 5.0))), 1.0, k == 0) * 0.8);
        arc = max(arc, alight * full * on * (smoothstep(wide * 1.6, wide * 0.4, d) + 0.3 * smoothstep(wide * 8.0, 0.0, d)));
    }
    return arc;
}

// Whether an arc burns now, 0 or 1: struck at odd moments, a few stutters
// together, then nothing.
fn arcing(t: f32, seed: f32) -> f32 {
    let burst = step(0.42, wander(t * 2.3, seed + 11.0));
    return burst * step(0.35, hash(vec3(floor(t * 17.0), seed, 2.0)));
}

// The air of the infusions with a shape of their own. `at` is on the eye's
// axes from the heel (m), `span` the tip there, and down is down whatever
// way the blade is held. `lit` is light and paint together, already times
// how much of it there is; `cover` hides what is behind.
struct Air {
    lit: vec3<f32>,
    cover: f32,
};

fn shaped(in: VertexOutput) -> vec4<f32> {
    // Taken before any branch: browsers refuse a derivative after one.
    let pixel = length(fwidth(in.at)) * 0.7;
    var air: Air;
    if airs(THREADS) {
        air = threads(in, pixel);
    } else if airs(STRIKES) {
        air = strikes(in, pixel);
    } else if airs(MIST) {
        air = mist(in);
    } else {
        air = maw(in, pixel);
    }
    let cover = clamp(air.cover, 0.0, 0.97);
    let part = 1.0 - pow(1.0 - cover, in.share);
    return vec4<f32>(air.lit * select(in.share, part / cover, cover > 0.001), part);
}

// How far `p` is from the blade's line as seen.
fn from_blade(p: vec2<f32>, line: vec2<f32>) -> f32 {
    return length(p - line * clamp(dot(p, line) / max(dot(line, line), 1e-5), 0.0, 1.0));
}

// Something `wide` to each side, `d` from its middle: never thinner than a
// pixel, so it holds from far off.
fn solid(d: f32, wide: f32, pixel: f32) -> f32 {
    let w = max(wide, pixel * 0.75);
    let soft = max(pixel * 0.6, 0.0008);
    return smoothstep(w + soft, w - soft, d);
}

// Crimson Oath. Blood too thick to run: it gathers under the blade, sags in
// ropes, each at its own pace, necks, snaps, and the drop falls.
fn threads(in: VertexOutput, pixel: f32) -> Air {
    let t = globals.time * glow.mode.w;
    let size = grown(in.length);
    let bulk = sqrt(size);
    var blood = 0.0;
    var shine = 0.0;
    for (var k = 0; k < 6; k++) {
        let kf = f32(k);
        let every = 1.3 + 1.7 * hash(vec3(kf, in.seed, 1.0));
        let clock = t / every + hash(vec3(kf, in.seed, 2.0)) * 7.0;
        let f = fract(clock);
        let own = hash(vec3(kf, floor(clock), in.seed));
        let other = hash(vec3(kf, floor(clock), in.seed + 3.0));
        let root = in.span * clamp((kf + 0.1 + 0.8 * own) / 6.0, 0.05, 0.97);
        let d = in.at - root;
        let down = -d.y;
        let sag = smoothstep(0.0, 0.7, f);
        let long = (0.13 + 0.32 * other) * size;
        let hang = long * sag * sag;
        // After it snaps: the thread springs back, the drop is gone.
        let free = max(f - 0.72, 0.0) * every;
        let left = hang * (1.0 - smoothstep(0.0, 0.2, free));
        let v = clamp(down / max(left, 0.001), 0.0, 1.0);
        let neck = 1.0 - 0.75 * sag * smoothstep(0.15, 0.7, v);
        let bend = (noise(vec2(down * 14.0, kf), in.seed) - 0.5) * 0.012 * v;
        let root_wide = 0.018 * pow(1.0 - v, 3.0);
        let rope = solid(abs(d.x + bend), (0.0115 * neck + root_wide) * bulk, pixel * 1.5) * step(-0.006, down) * step(down, left);
        // The drop: long above, round below.
        var q = vec2<f32>(d.x, down - hang - 3.6 * free * free);
        q.y *= select(1.0, 0.42, q.y < 0.0);
        let round = (0.014 + 0.011 * own) * bulk * smoothstep(0.05, 0.4, f);
        let drop = solid(length(q), round, pixel * 1.8) * smoothstep(0.34, 0.26, free) * step(0.05, f);
        blood = max(blood, max(rope, drop));
        // One wet glint, high on its side.
        let glint = (d - vec2<f32>(-0.38 * round, -hang - 3.6 * free * free + 0.45 * round)) * vec2<f32>(1.6, 0.8);
        shine = max(shine, drop * smoothstep(round * 0.42, round * 0.1, length(glint)));
        shine = max(shine, rope * smoothstep(0.004, 0.0, abs(d.x + bend + 0.003)) * 0.5 * noise(vec2(down * 60.0, kf), in.seed));
    }
    // A dim red air that has sunk under the blade.
    let low = soft(vec2<f32>(from_blade(in.at + vec2<f32>(0.0, 0.05 * size), in.span), 0.0), 0.17 * size);
    let torn = 0.35 + 1.1 * smoothstep(0.35, 0.7, fbm(in.at * 11.0 + vec2<f32>(0.0, t * 0.12), in.seed));
    let haze = low * torn * in.strength * 0.4;
    let red = glow.outer.rgb;
    let paint = red * (0.3 + 0.65 * smoothstep(0.003, 0.009, pixel)) * blood + glow.core.rgb * shine * 1.3;
    return Air(paint + red * haze * (1.0 - blood), max(blood * 0.96, haze * 0.4));
}

// A crooked line: sharp turns, one a unit of `x`, -1 to 1.
fn jag(x: f32, key: f32) -> f32 {
    let n = floor(x);
    return mix(hash(vec3(n, key, 1.7)), hash(vec3(n + 1.0, key, 1.7)), x - n) * 2.0 - 1.0;
}

// How near `p` is to a bolt from `a` to `b`: its hard line, and its light.
// Pinned at `a`, and at `b` when `home`.
fn bolt(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, key: f32, bow: f32, home: f32, wide: f32) -> vec2<f32> {
    let long = max(distance(a, b), 1e-4);
    let along = (b - a) / long;
    let x = dot(p - a, along) / long;
    let y = dot(p - a, vec2<f32>(-along.y, along.x));
    let loose = smoothstep(0.0, 0.15, x) * mix(1.0, smoothstep(1.0, 0.85, x), home);
    let off = loose * long * (0.2 * jag(x * 3.7, key) + 0.11 * jag(x * 9.0, key + 5.0) + 0.045 * jag(x * 23.0, key + 9.0))
        + bow * 4.0 * x * (1.0 - x);
    let on = step(0.0, x) * step(x, 1.0);
    let thin = mix(1.0, 0.45, x * (1.0 - home));
    let d = abs(y - off) * 0.75;
    let light = clamp(1.0 - d / 0.075, 0.0, 1.0);
    return vec2<f32>(smoothstep(wide * thin * 1.6, wide * thin * 0.5, d) * on, light * light * light * on * thin);
}

// Thunder Vein. Black and still, then it goes off: a bolt thrown out into
// the air or from one place on the blade to another, forked, twice as long
// as the blade is wide awake, a few flashes and dark again.
fn strikes(in: VertexOutput, pixel: f32) -> Air {
    let t = globals.time * glow.mode.w;
    let size = grown(in.length);
    let wide = 0.0022 * size + 0.8 * pixel;
    let line = in.span;
    let across = vec2<f32>(-line.y, line.x) / max(length(line), 0.02);
    var hard = 0.0;
    var light = 0.0;
    var flash = 0.0;
    for (var k = 0; k < 4; k++) {
        let kf = f32(k);
        // The first three are great ones; the last a small one that crawls.
        let small = step(2.5, kf);
        let every = mix(0.8 + 0.55 * hash(vec3(kf, in.seed, 1.0)), 0.31, small);
        let clock = t / every + hash(vec3(kf, in.seed, 2.0)) * 5.0;
        let n = floor(clock);
        let age = fract(clock) * every;
        let own = in.seed + n * 3.1 + kf * 17.0;
        let lasts = mix(0.13 + 0.17 * hash(vec3(own, 1.0, 1.0)), 0.2, small);
        let going = step(0.25 - 0.15 * small, hash(vec3(own, 2.0, 1.0))) * step(age, lasts);
        if going < 0.5 {
            continue;
        }
        // It strikes again down nearly the same way, crooked otherwise.
        let roll = own + floor(age * 19.0) * 0.37;
        let burns = (1.0 - 0.55 * age / lasts) * (0.55 + 0.45 * step(0.35, hash(vec3(floor(t * 38.0), own, 3.0))));
        let u = 0.1 + 0.85 * hash(vec3(own, 4.0, 1.0));
        let a = line * u;
        let turn = (hash(vec3(own, 5.0, 1.0)) - 0.5) * 2.4;
        let side = select(-1.0, 1.0, hash(vec3(own, 6.0, 1.0)) > 0.5);
        let way = across * side * cos(turn) + normalize(line + vec2<f32>(1e-4, 0.0)) * sin(turn);
        let home = step(0.62, hash(vec3(own, 7.0, 1.0)));
        let reach = mix(0.2 + 0.2 * hash(vec3(own, 8.0, 1.0)), 0.1, small) * size;
        let out = a + way * reach;
        let back = line * clamp(u + select(-0.6, 0.6, u < 0.5), 0.0, 1.0);
        let b = mix(out, back, home);
        var got = bolt(in.at, a, b, roll, home * side * reach * 0.6, home, wide);
        // Its forks, from two places on it.
        if small < 0.5 {
            let f1 = mix(a, b, 0.38);
            let f2 = mix(a, b, 0.66);
            let bent = vec2<f32>(-way.y, way.x) * side;
            got = max(got, bolt(in.at, f1, f1 + (way * 0.6 + bent * 0.8) * reach * 0.5, roll + 2.0, 0.0, 0.0, wide * 0.7) * 0.8);
            got = max(got, bolt(in.at, f2, f2 + (way * 0.7 - bent * 0.7) * reach * 0.38, roll + 4.0, 0.0, 0.0, wide * 0.6) * 0.7);
        }
        hard = max(hard, got.x * burns);
        light += got.y * burns;
        flash = max(flash, burns * mix(1.0, 0.25, small));
    }
    // The air flashes with it, torn; between, there is nothing.
    let near = soft(vec2<f32>(from_blade(in.at, line), 0.0), 0.3 * size);
    let torn = 0.3 + 1.2 * smoothstep(0.35, 0.7, fbm(in.at * 12.0, in.seed + floor(t * 9.0)));
    let lit = glow.outer.rgb * (near * torn * flash * 0.6 + light * 1.0) * in.strength
        + mix(glow.glow.rgb, glow.core.rgb, 0.75) * hard * 3.4;
    return Air(lit, clamp(0.45 * light + 0.12 * near * flash + hard, 0.0, 0.8) * glow.light.w);
}

// Hoarfrost Creep. The cold itself, seen: mist spills off the blade, falls,
// spreads and is gone. Pale and dull; nothing in it glows.
fn mist(in: VertexOutput) -> Air {
    let t = globals.time * glow.mode.w;
    let size = grown(in.length);
    var thick = 0.0;
    var high = 0.0;
    for (var k = 0; k < 7; k++) {
        let kf = f32(k);
        let every = 1.7 + 1.2 * hash(vec3(kf, in.seed, 1.0));
        let clock = t / every + hash(vec3(kf, in.seed, 2.0)) * 5.0;
        let f = fract(clock);
        let own = hash(vec3(kf, floor(clock), in.seed));
        let root = in.span * clamp((kf + own) / 7.0, 0.0, 1.0);
        let falls = 0.02 + 0.44 * f * (0.45 + 0.55 * f);
        let centre = root + vec2<f32>((own - 0.5) * 0.16 * f, -falls) * size;
        let wide = (0.055 + 0.1 * f) * size;
        let d = (in.at - centre) * vec2<f32>(0.8, 1.15);
        let puff = soft(d, wide) * smoothstep(0.0, 0.12, f) * (1.0 - f);
        thick += puff * 1.7;
        high += puff * (1.0 - f);
    }
    let p = in.at + vec2<f32>(0.0, t * 0.17);
    let bend = noise(p * 13.0, in.seed + 4.0) - 0.5;
    let body = fbm(p * vec2<f32>(17.0, 8.5) + bend * 1.6, in.seed);
    let shown = smoothstep(0.08, 0.5, thick * (0.25 + 1.5 * smoothstep(0.3, 0.68, body)));
    let grey = mix(glow.outer.rgb, vec3<f32>(dot(glow.core.rgb, vec3<f32>(0.33))), 0.6);
    let lit = grey * (0.52 + 0.65 * smoothstep(0.35, 0.75, body) + 0.25 * clamp(high, 0.0, 1.0));
    let cover = shown * 0.85 * min(in.strength, 1.2);
    return Air(lit * cover, cover);
}

// Starless Maw. A hole in the air at the middle of the blade: what light
// there is goes round it in a torn disc and in, one side of it brighter;
// scraps are dragged after it; round it all it is darker than it should be.
fn maw(in: VertexOutput, pixel: f32) -> Air {
    let t = globals.time * glow.mode.w;
    let size = grown(in.length);
    let line = in.span;
    let seen = length(line);
    let up = select(vec2<f32>(0.0, 1.0), line / max(seen, 1e-4), seen > 0.01);
    let across = vec2<f32>(up.y, -up.x);
    // The disc stands across the blade, so it is flat as the blade is long
    // to the eye; never quite edge on.
    let flat = clamp(sqrt(max(1.0 - pow(seen / max(in.length, 0.01), 2.0), 0.0)), 0.34, 1.0);
    let d = in.at - line * 0.55;
    let q = vec2<f32>(dot(d, across), dot(d, up + across * 0.28) / flat) / (0.3 * size);
    let r = max(length(q), 1e-3);
    let way = q / r;
    // Faster the nearer it is, wound up, going in.
    let wound = 2.4 * log(r + 0.08) - t * 1.5;
    let c = cos(wound);
    let s = sin(wound);
    let turned = vec2<f32>(way.x * c - way.y * s, way.x * s + way.y * c);
    let grit = fbm(in.at * 34.0 / size + vec2<f32>(t * 0.4, 0.0), in.seed + 7.0) - 0.5;
    let streak = fbm(turned * 2.6 + vec2<f32>(r * 3.4 + t * 0.35, r), in.seed) + 0.42 * grit;
    let fine = noise(turned * 9.0 + vec2<f32>(r * 7.0 + t, 0.0), in.seed + 2.0);
    let ring = smoothstep(0.3, 0.42, r) * smoothstep(1.05, 0.5, r);
    let matter = smoothstep(0.42, 0.66, streak + 0.34 * (fine - 0.5) + 0.1 * (1.0 - r)) * ring;
    let toward = 0.4 + 1.0 * smoothstep(-0.7, 0.9, way.x);
    let hot = smoothstep(0.56, 0.36, r + 0.2 * grit) * matter * matter;
    var lit = (glow.outer.rgb * matter * 1.25 + mix(glow.glow.rgb, glow.core.rgb, 0.22) * hot * 1.5) * toward * in.strength;
    // The black: the disc's heart, and torn up and down the blade.
    let near = from_blade(in.at, line);
    let gnaw = fbm(in.at * 19.0 + vec2<f32>(0.0, t * 0.3), in.seed + 5.0) - 0.5;
    let hole = smoothstep(0.44, 0.34, r + 0.5 * gnaw);
    let sleeve = smoothstep(0.07, 0.025, near / size + 0.09 * gnaw);
    let shadow = soft(vec2<f32>(near, 0.0), 0.34 * size);
    var black = max(max(hole, sleeve * 0.9), shadow * 0.6);
    // Scraps going in, each a sliver along its way.
    for (var k = 0; k < 6; k++) {
        let kf = f32(k);
        let every = 0.8 + 0.8 * hash(vec3(kf, in.seed, 1.0));
        let clock = t / every + hash(vec3(kf, in.seed, 2.0)) * 5.0;
        let f = fract(clock);
        let own = hash(vec3(kf, floor(clock), in.seed)) * TAU;
        let far = 1.5 - 1.25 * f * f;
        let turn = own + 2.6 * f * f;
        let at = vec2<f32>(cos(turn), sin(turn));
        let e = q - at * far;
        let longways = dot(e, at);
        let sideways = dot(e, vec2<f32>(-at.y, at.x));
        let scrap = smoothstep(1.0, 0.5, length(vec2<f32>(longways / (0.09 + 0.12 * f), sideways / (0.035 + pixel * 2.5)))) * smoothstep(0.0, 0.25, f);
        lit += glow.glow.rgb * scrap * (0.5 + 1.5 * f) * in.strength * 0.6;
        black = max(black, scrap * 0.5);
    }
    let keep = 1.0 - 0.97 * max(hole, sleeve * 0.6);
    return Air(lit * keep, max(black, matter * 0.7) * 0.95);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if glow.mode.x > 0.5 {
        if airs(HAZE) {
            return air(in);
        }
        return shaped(in);
    }
    let along = in.blade.x;
    // From the signed side, so a face that spans the blade knows its middle.
    let edge = abs(in.side);
    let side = in.side;
    let seed = in.seed;
    let t = globals.time;
    let grain = glow.mode.z;
    let pace = glow.mode.w;
    let core = glow.core.rgb;
    let light = glow.glow.rgb;
    let accent = glow.accent.rgb;
    let outer = glow.outer.rgb;
    let body = glow.glow.w;
    let veil = glow.outer.w;
    let grime = glow.more.y;
    let eye = normalize(view.world_position - in.world);
    let normal = normalize(in.normal);
    let facing = abs(dot(normal, eye));
    // Metres up the blade and across it: a blade is about this wide for its
    // length, so what is drawn on it is as long as it is broad.
    let m = along * in.length;
    let at = vec2<f32>(m, side * 0.045 * sqrt(in.length)) * grain;
    // The point of the blade, its last three centimetres.
    let tip = smoothstep(0.03, 0.004, (1.0 - along) * in.length);
    let near = max(smoothstep(0.35, 1.0, edge), tip * 0.8);
    let rim = pow(1.0 - facing, 3.0);

    // The crust on it: rough, lit from above like the steel it covers, with
    // pits in it.
    let rough = fbm(at * 72.0, seed);
    let relief = clamp(0.5 + (rough - fbm(at * 72.0 + vec2<f32>(0.16, 0.22), seed)) * 3.0, 0.0, 1.5);
    let pits = smoothstep(0.66, 0.78, noise(at * 240.0, seed + 3.0));
    let bevel = 0.5 + 0.5 * dot(normal, normalize(vec3<f32>(0.35, 0.8, 0.3)));
    let shade = mix(0.3, 1.25, bevel) * mix(0.35, 1.45, relief) * (1.0 - 0.6 * pits);
    let crust = (accent * 1.5 + vec3<f32>(0.006)) * shade;

    // Where it burns: patches a few centimetres long that wander up the
    // blade and gutter, each on its own.
    let zone = noise(vec2(m * 12.0 - t * glow.moves.z * 1.5, t * 0.23 * pace), seed);
    let spot = noise(vec2(m * 31.0 * grain - t * glow.moves.z * 3.0, side * 0.9 + t * 0.4 * pace), seed + 5.0);
    let coals = zone * 0.6 + spot * 0.4;
    let gust = gutter(t * glow.moves.y + zone * 1.5, seed);
    let pulse = 1.0 - glow.moves.x * (1.0 - gust);
    // Bare metal along the cutting edge, chipped and dull in places.
    let grown = clamp(fwidth(edge) * 1.2, 0.0, 0.3);
    let line = max(smoothstep(0.93 - grown, 0.99 - grown * 0.5, edge), tip * tip * 0.7);
    let chips = noise(vec2(m * 75.0 * grain, step(0.0, side) * 9.0), seed + 8.0) * 0.6
        + noise(vec2(m * 23.0 * grain, step(0.0, side) * 5.0), seed + 9.0) * 0.4;
    let whole = mix(1.0, cut(chips, 0.52), glow.moves.w);
    let bare = line * whole * glow.core.w;

    // Each pattern says how hot the blade is here (`heat`), what lies on it
    // (`matter`), what shines on that (`sheen`), and how much of it there
    // is (`cover`).
    var heat = 0.0;
    var matter = crust;
    var sheen = mix(light, core, 0.35) * bare * (0.25 + 0.75 * coals);
    var cover = veil;
    // What a blade a few pixels wide shows of it all, from far off.
    var glare = smoothstep(0.34, 0.68, coals + 0.1 * near);

    if is(FORGE) {
        // Steel from the fire: hottest along the edge and toward the point,
        // cherry red then black toward the spine and the guard; scale lies
        // on it in wide ragged sheets, thickest where it has cooled.
        let h = coals * 0.45 + 0.34 * smoothstep(0.0, 0.8, along) + 0.5 * smoothstep(0.1, 1.0, edge) + (rough - 0.5) * 0.35;
        let hot = smoothstep(0.38, 1.05, h);
        let sheet = fbm(at * vec2(24.0, 46.0) + 7.0, seed + 6.0);
        let flake = cut(sheet + grime * 0.22 - hot * 0.3, 0.45);
        heat = hot * (1.0 - 0.9 * flake) * (0.75 + 0.5 * relief) + (1.0 - flake) * 0.1;
        glare *= 0.3 + 0.7 * smoothstep(0.0, 0.7, along);
    } else if is(ICE) {
        // Clear black ice over the steel, clouded white where it is thick,
        // split by old cracks; light lies deep in it, not on it.
        let cloud = smoothstep(0.6, 0.9, fbm(at * vec2(20.0, 38.0), seed + 2.0) + 0.24 * near);
        let c = cells(at * vec2(13.0, 20.0) + (rough - 0.5) * 0.4, seed + 4.0);
        let split = seam_line(c.y - c.x, 0.03 + 0.05 * rough) * smoothstep(0.32, 0.5, spot);
        let deep = smoothstep(0.35, 0.75, coals) * (0.35 + 0.9 * c.z) * (1.0 - cloud);
        matter = crust + mix(outer, vec3<f32>(dot(core, vec3<f32>(0.33))), 0.6) * cloud * shade * 0.55;
        heat = deep * 0.6 + 0.45 * smoothstep(0.3, 0.0, c.y - c.x) * smoothstep(0.35, 0.6, spot);
        sheen += core * split * (0.35 + 0.6 * bevel) * body * 0.9 + core * pow(relief, 6.0) * 0.03;
        glare = 0.2 + 0.75 * glare;
    } else if is(BLOOD) {
        // Wet blood: near black where it lies thick, red where it is thin,
        // running in threads to the point, and it shines like a liquid.
        let run = noise(vec2(m * 9.0 - t * 0.09 * pace, side * 2.6 + noise(vec2(m * 22.0, 1.0), seed) * 1.6), seed);
        let clot = fbm(at * vec2(26.0, 70.0) - vec2(t * 0.02 * pace, 0.0), seed + 1.0);
        let thick = smoothstep(0.36, 0.62, run * 0.55 + clot * 0.5);
        let lip = thick * (1.0 - smoothstep(0.62, 0.74, run * 0.55 + clot * 0.5));
        let wet = pow(clamp(bevel * 0.55 + relief * 0.4, 0.0, 1.0), 9.0) * thick;
        matter = mix(outer * 0.42 * shade, outer * 0.05 + accent * shade, thick);
        heat = (1.0 - thick) * (0.25 + 0.6 * smoothstep(0.35, 0.75, coals)) + lip * 0.4 * coals;
        sheen = sheen * 0.7 + core * wet * 2.6 * body;
        // Paint, not light: red from far off, never white.
        glare = 0.1 + 0.42 * glare;
    } else if is(STORM) {
        // Metal burnt black by lightning: the branched scars of it glow
        // dully; an arc now and then follows one, white, and is gone.
        let wind = (noise(at * 24.0, seed + 1.0) - 0.5) * 2.2;
        let scar = fbm(at * vec2(20.0, 30.0) + wind, seed + 2.0);
        let burn = vein(scar, 0.014) * smoothstep(0.35, 0.65, spot);
        let roll = floor(t * 17.0 * pace);
        let path = (noise(vec2(m * 17.0, roll * 1.7), seed) * 2.0 - 1.0) * 1.2
            + (noise(vec2(m * 60.0, roll * 2.3), seed) - 0.5) * 0.7;
        let window = smoothstep(0.42, 0.12, abs(along - hash(vec3(roll, seed, 4.0))));
        let struck = arcing(t * pace, seed);
        let d = abs(side - path);
        let arc = (smoothstep(0.14 + grown, 0.03, d) + 0.3 * smoothstep(0.8, 0.0, d)) * window * struck;
        heat = burn * (0.4 + 0.5 * coals + 0.6 * struck * window) + 0.2 * smoothstep(0.65, 0.85, coals);
        sheen = sheen * 0.6 + mix(light, core, smoothstep(0.3, 0.9, arc)) * arc * body * 3.0;
        glare = 0.3 * glare + 0.9 * window * struck;
    } else if is(FROST) {
        // Rime grown out from both edges in splinters, dirty white and
        // thick at the guard, over steel gone blue-black with cold.
        let splinter = noise(vec2(m * 130.0 * grain + side * 9.0, side * 1.1), seed) * 0.6
            + noise(vec2(m * 47.0 * grain - side * 6.0, side * 1.7), seed + 1.0) * 0.4;
        let creep = 0.26 + 0.34 * along - 0.12 * wander(t * 0.2 * pace, seed);
        let depth = edge * 0.8 + (splinter - 0.5) * 0.85 + (coals - 0.5) * 0.45 - creep;
        let rime = cut(depth, 0.0);
        let front = rime * (1.0 - smoothstep(0.0, 0.16, depth));
        let white = mix(outer * 1.3, core, 0.6) * (0.34 + 0.6 * bevel) * mix(0.35, 1.3, splinter) * mix(0.5, 1.2, relief);
        matter = mix(crust, white * body, rime);
        heat = (1.0 - rime) * smoothstep(0.5, 0.85, coals) * 0.5 + front * 0.62 * coals;
        cover = max(cover, rime * 0.95);
        glare = glare * 0.7 + 0.42;
    } else if is(HOLLOW) {
        // Black, and nothing on it: the light left is being eaten, thin
        // torn bites of it along the middle, brightest where they end.
        let gnaw = fbm(at * vec2(30.0, 55.0) + vec2(t * 0.1 * pace, 0.0), seed) * 0.7 + 0.3 * coals;
        let bite = edge * 0.7 + (gnaw - 0.5) * 1.5;
        let left = 1.0 - cut(bite, 0.3);
        let lip = smoothstep(0.36, 0.3, bite) * smoothstep(0.2, 0.29, bite) * cut(chips, 0.42);
        matter = accent * 0.6 * shade;
        heat = min(left * 0.4 * smoothstep(0.3, 0.7, coals) * (0.4 + relief) + lip * (0.55 + 0.9 * coals) * (0.5 + gust), 0.92);
        sheen = sheen * 0.35 * coals;
        glare = 0.12 * near + smoothstep(0.5, 0.75, coals) * 0.42;
    } else if is(MOLTEN) {
        // Basalt: thick plates that do not fit, lava deep between them,
        // skinned over in places and running where it is not.
        let bent = at * 40.0 + (vec2<f32>(rough, coals) - 0.5) * 1.5;
        let c = cells(bent, seed * 1.3);
        let gap = c.y - c.x;
        let open = 0.05 + 0.2 * smoothstep(0.4, 0.75, coals);
        let crack = 1.0 - smoothstep(open * 0.5, open + clamp(fwidth(gap), 0.0, 0.2), gap);
        let skin = smoothstep(0.35, 0.65, noise(at * 70.0 + vec2(t * 0.15 * pace, 0.0), seed + 2.0));
        let lip = smoothstep(open + 0.28, open, gap);
        matter = crust * (0.55 + 0.9 * c.z);
        heat = crack * (0.35 + 0.8 * skin * (0.4 + coals)) + lip * 0.24 * coals;
        glare *= 0.7;
    } else if is(RUNES) {
        // Letters cut deep and burnt in by a bad hand, no two alike: some
        // white hot, some dying, some long dead, soot round each.
        let size = 0.062 * grain;
        let u = m / size + 0.2 * sin(side * 2.0 + seed);
        let n = floor(u);
        let own = hash(vec3(n, 3.7, seed));
        let q = vec2<f32>(side / 0.66 * 0.5 + 0.5, fract(u)) + (vec2<f32>(rough, relief * 0.5) - 0.4) * vec2(0.1, 0.08);
        let d = glyph(q, u32(own * 127.0)) + (rough - 0.5) * 0.06;
        let on = step(edge, 0.72);
        let mark = smoothstep(0.115, 0.045, d) * on;
        let scorch = smoothstep(0.36, 0.08, d) * on;
        let life = smoothstep(0.25, 0.8, gutter(t * 0.5 * pace + own * 9.0, n + seed));
        heat = mark * (0.3 + 0.85 * life) + scorch * 0.2 * life;
        matter = crust * (1.0 - 0.75 * scorch * (1.0 - life));
        glare = 0.25 + 0.85 * life * step(0.3, fract(u)) * (0.5 + coals);
    } else if is(VENOM) {
        // Bile on metal it has eaten into: thick, dark and wet, bright only
        // where it is thin; pits, slow bubbles, threads running to the point.
        let ooze = fbm(at * vec2(24.0, 48.0) - vec2(t * 0.05 * pace, 0.0), seed) + 0.12 * near;
        let wet = cut(ooze, 0.47);
        let lip = wet * (1.0 - smoothstep(0.47, 0.54, ooze)) * smoothstep(0.35, 0.6, coals);
        let c = cells(at * 85.0 - vec2(t * 0.5 * pace, 0.0), seed);
        let bubble = wet * step(0.7, c.z) * smoothstep(0.34, 0.24, c.x) * smoothstep(0.1, 0.24, c.x);
        let eaten = smoothstep(0.52, 0.6, noise(at * 120.0, seed + 6.0)) * (1.0 - wet);
        let gloss = pow(clamp(bevel * 0.5 + relief * 0.42, 0.0, 1.0), 8.0) * wet;
        matter = mix(crust * (1.0 - 0.7 * eaten), outer * 0.16 * shade, wet);
        heat = lip * (0.3 + 0.7 * coals) + wet * 0.85 * smoothstep(0.34, 0.68, coals) * (0.3 + 0.9 * rough) + bubble * 0.6;
        sheen = sheen * 0.6 + core * gloss * 0.7 * body;
        glare = 0.2 + 0.85 * glare;
    } else if is(CRYSTAL) {
        // Raw geode: rough grey rock, broken open on crystal, each face of
        // it dark or lit by how it lies to the eye.
        let shell = fbm(at * vec2(13.0, 26.0), seed + 1.0) + 0.12 * near;
        let open = cut(shell, 0.47);
        let lip = open * (1.0 - smoothstep(0.47, 0.53, shell));
        let c = cells(at * 62.0, seed);
        let turn = fract(c.z * 7.0 + dot(eye, vec3<f32>(1.3, 0.9, 1.7)) * (0.6 + c.z) + wander(t * 0.3 * pace, c.z * 9.0) * 0.3);
        let plane = turn * turn * turn;
        let seam = seam_line(c.y - c.x, 0.05);
        let rock = vec3<f32>(dot(accent, vec3<f32>(0.33))) * 1.3 + accent * 0.4;
        matter = mix(rock * shade, outer * (0.06 + 0.4 * plane) * (0.5 + bevel), open);
        heat = open * (plane * 0.95 * (0.5 + coals) + 0.16) * (1.0 - 0.7 * seam);
        sheen = sheen * 0.6 + core * open * smoothstep(0.93, 1.0, turn) * body * 0.8 + light * lip * 0.12;
        glare *= 0.85;
    } else if is(SPECTRAL) {
        // Dead fire: ragged tongues torn off a blade gone black, mostly
        // smoke, pale only where a tongue is rooted.
        let climb = t * glow.moves.z * 0.12;
        let lick = fbm(vec2((m - climb) * 19.0, side * 1.5 + noise(vec2((m - climb) * 30.0, t * 0.7 * pace), seed) * 1.3) * grain, seed);
        let tongue = lick + 0.2 * edge - 0.08 + (coals - 0.5) * 0.35;
        let flame = smoothstep(0.4, 0.68, tongue);
        let root = smoothstep(0.58, 0.8, tongue);
        let hole = smoothstep(0.55, 0.72, noise(at * 58.0 - vec2(climb * 80.0, 0.0), seed + 3.0));
        heat = (flame * 0.66 + root * 0.8) * (1.0 - 0.85 * hole) * (0.55 + 0.45 * gust);
        glare = (0.15 + 0.85 * glare) * (0.55 + 0.45 * gust);
    } else if is(GILT) {
        // Old gilding, scorched and lifting off in scraps; behind it, and
        // through every crack in it, a light too strong for it.
        let leaf = fbm(at * vec2(38.0, 105.0), seed + 1.0);
        let split = vein(fbm(at * 36.0 + 5.0, seed + 2.0), 0.018);
        let gone = max(cut(leaf + 0.3 * (coals - 0.5) + 0.16 * near, 0.62), split * smoothstep(0.3, 0.55, coals));
        let curl = smoothstep(0.43, 0.55, leaf) * (1.0 - gone);
        matter = mix(outer * vec3<f32>(0.5, 0.42, 0.3) * shade, crust, 0.55 + 0.4 * curl);
        heat = gone * (0.42 + 0.7 * coals * (0.5 + gust)) * (0.7 + 0.5 * rough) + 0.2 * curl * coals;
        sheen += light * pow(clamp(relief * 0.75, 0.0, 1.0), 5.0) * 0.18 * (1.0 - gone);
        glare = max(glare, 0.25);
    } else if is(SMOKE) {
        // Charcoal: checked black, white ash on its high places, the fire
        // nearly out, alive only down in the cracks where the air gets in.
        let c = cells(at * vec2(46.0, 62.0) + (rough - 0.5) * 0.8, seed * 1.7);
        let gap = c.y - c.x;
        let crack = seam_line(gap, 0.02 + 0.08 * rough * rough);
        let breath = smoothstep(0.52, 0.78, coals * 0.9 + (gust - 0.5) * 0.2);
        let ash = smoothstep(0.5, 0.75, fbm(at * 48.0, seed + 5.0)) * smoothstep(0.1, 0.35, gap);
        matter = crust * (0.4 + 0.9 * c.z) + vec3<f32>(0.13, 0.12, 0.115) * ash * shade;
        heat = crack * (0.2 + 0.75 * breath) + smoothstep(0.3, 0.05, gap) * breath * 0.34;
        sheen = sheen * breath * 0.6;
        glare = 0.12 + smoothstep(0.5, 0.75, coals) * 0.8;
    } else if is(SHEEN) {
        // A working edge: ground by hand on a coarse stone, scored across,
        // black oil in the scores, a dull light on the bare bevel.
        let score = noise(vec2(m * 420.0 + side * 34.0, side * 0.9), seed) * 0.55
            + noise(vec2(m * 170.0 - side * 21.0, side * 0.7), seed + 1.0) * 0.45;
        let ground = smoothstep(0.42, 0.62, edge + (coals - 0.5) * 0.3);
        let oil = smoothstep(0.52, 0.72, fbm(at * vec2(18.0, 40.0), seed + 2.0)) * (1.0 - 0.6 * ground);
        let polish = pow(clamp(bevel * 0.75 + (score - 0.5) * 0.9, 0.0, 1.0), 3.0);
        matter = mix(crust, light * (0.1 + 1.35 * polish) * body, 0.3 + 0.7 * ground) * (1.0 - 0.8 * oil);
        // A gleam that goes along it as the hand turns, broken by the scores.
        let sweep = fract(t * 0.17 * pace + seed * 0.07) * 2.6 - 0.4;
        let gleam = exp(-pow((along - sweep + side * 0.05) * in.length * 28.0, 2.0)) * score * score;
        sheen = sheen * (0.5 + polish) + core * gleam * 2.6 * (0.3 + ground) + core * pow(polish, 2.0) * ground * 0.8;
        glare = 0.5 + 0.45 * coals + gleam;
    } else if is(LUNAR) {
        // Tarnished silver, cratered; a cold light crosses it as it crosses
        // a moon, and the rest is in shadow.
        let c = cells(at * vec2(17.0, 24.0) + (rough - 0.5) * 0.25, seed);
        let wide = 0.1 + 0.34 * c.z * c.z;
        let bowl = smoothstep(wide, wide * 0.7, c.x);
        let lip = smoothstep(wide * 0.75, wide, c.x) * smoothstep(wide * 1.35, wide, c.x);
        let tarnish = fbm(at * 26.0, seed + 1.0);
        let day = smoothstep(0.32, 0.72, 0.5 + 0.42 * sin(m * 11.0 - t * 0.35 * pace + seed) + (rough - 0.5) * 0.5 + 0.12 * side);
        let dust = mix(light, vec3<f32>(dot(core, vec3<f32>(0.33))), 0.6) * mix(0.45, 1.0, smoothstep(0.3, 0.7, tarnish)) * mix(0.3, 1.2, bevel) * (0.5 + 0.7 * relief) * (1.0 - 0.8 * bowl) + core * lip * 0.3 * shade * bevel;
        matter = crust + dust * day * body * 0.95;
        heat = 0.3 * day * smoothstep(0.35, 0.7, tarnish);
        sheen *= day;
        glare = 0.25 + day * 0.75;
    } else {
        // A rift down a black blade: it has come apart along a crooked line
        // and starlight stands in the gap, violet at its torn lips.
        let bend = (noise(vec2(m * 15.0, t * 0.12 * pace), seed) - 0.5) * 1.5 + (noise(vec2(m * 58.0, t * 0.3 * pace), seed + 1.0) - 0.5) * 0.6;
        let gape = (0.46 * smoothstep(0.36, 0.7, coals) + 0.03) * (0.6 + 0.6 * gust) * (0.4 + 1.2 * chips);
        let d = abs(side - bend) + (rough - 0.5) * 0.12;
        let open = smoothstep(gape + grown, gape * 0.55, d);
        let lips = smoothstep(gape + 0.4, gape, d);
        let branch = vein(fbm(at * 34.0 + 2.0, seed + 4.0), 0.018) * smoothstep(0.9, 0.2, d);
        matter = accent * 0.8 * shade;
        heat = open * (0.55 + 0.55 * coals) + lips * 0.4 * (0.3 + coals) + branch * 0.6 * coals;
        sheen *= 0.45;
        glare = 0.1 + smoothstep(0.36, 0.66, coals);
    }

    // From far off (the game's own distance, a dagger four pixels wide) fine
    // shapes would only sparkle: it settles into the patches that burn and
    // the dark between them. By metres a pixel, along whichever way is less
    // foreshortened.
    let pixel = min(length(dpdx(in.world)), length(dpdy(in.world)));
    let far = 0.95 * smoothstep(0.003, 0.0075, pixel);
    let rimmed = light * glow.light.x * rim * (0.2 + 0.8 * coals);
    let close_lit = matter + (fire(clamp(heat, 0.0, 1.0)) * body + sheen) * pulse + rimmed;
    let dim = mix(accent * 1.5, outer * 0.45, 0.6) * mix(0.35, 1.3, bevel);
    let far_lit = dim + fire(clamp(glare * mix(1.3, 1.12, grime), 0.0, 1.0)) * body * 1.9 * pulse + rimmed;
    let covers = clamp(max(cover, min(heat, 1.0) * 0.9), 0.0, 0.97);
    return vec4<f32>(mix(close_lit * covers, far_lit * veil, far), mix(covers, veil, far));
}
