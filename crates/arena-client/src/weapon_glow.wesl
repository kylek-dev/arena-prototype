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
// greatsword and a crystal. No storage buffer or depth read: WebGPU and
// WebGL2 show the same.
//
// Most of it is drawn from numbers. An infusion with a skin (ADR 0200) wears
// real matter instead: simulated blood, grown lightning, ice rendered with
// the light inside it, all as linear data that is lit and coloured here
// (scripts/vfx/pack_infusions.py). The same strip runs over the steel in the
// shell and out past its edge in the aura's foremost slice, so it is one
// thing; behind it, in the other slices, is air of its own shape (`own_air`).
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
    // Where along the blade its skin is thickest (two places, 0 to 1), how
    // far from there, and how far it stands off the steel of a blade 0.3 m
    // long (m; 0: it has no skin).
    place: vec4<f32>,
};

@group(3) @binding(0) var<uniform> glow: Glow;
// Its skin, a strip along the blade in frames, and what else it is made of:
// the bolts of a storm, the ropes of blood.
@group(3) @binding(1) var skin: texture_2d<f32>;
@group(3) @binding(2) var skin_sampler: sampler;
@group(3) @binding(3) var parts: texture_2d<f32>;
@group(3) @binding(4) var parts_sampler: sampler;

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
    // The aura: the way across the blade to its one edge and how thick it
    // is, and where each edge is at the four `STATIONS` along it (m).
    @if(AURA) @location(4) across: vec4<f32>,
    @if(AURA) @location(5) low: vec4<f32>,
    @if(AURA) @location(6) high: vec4<f32>,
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
    // The aura: where the blade's edges are at each station as the eye sees
    // them, and how far its matter lags behind it (m), on the eye's axes; z:
    // 1 when the second edge is the upper one, -1 when it is the lower.
    @location(11) @interpolate(flat) low: vec4<f32>,
    @location(12) @interpolate(flat) high: vec4<f32>,
    @location(13) @interpolate(flat) lag: vec3<f32>,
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
const CLOTS: f32 = 1.0;
const ARCS: f32 = 2.0;
const SHARDS: f32 = 3.0;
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
        var room = glow.room.yzw * grown(distance(heel, tip));
        if airs(ARCS) {
            // Slim but for the moment a bolt burns, and then only the slice
            // that has the bolt is wide.
            let burns = struck(globals.time, get_tag(v.instance) & 1023u);
            let most = select(0.14, select(0.26, 10.0, v.size.y > 0.9), burns > 0.0);
            room = min(room, vec3<f32>(most * grown(distance(heel, tip))));
        }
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
        // How far before the blade its slice lies.
        v.size.y,
    );
    out.blade = v.blade;
    out.length = distance(heel, tip);
    out.side = 0.0;
    out.at = at;
    out.span = line;
    out.share = v.size.x;
    let tag = get_tag(v.instance);
    out.seed = f32(tag & 1023u) * 0.731;
    out.low = vec4<f32>(0.0);
    out.high = vec4<f32>(0.0);
    out.lag = vec3<f32>(0.0, 0.0, 1.0);
    @if(AURA)
    if glow.place.w > 0.0 {
        let right = normalize(cross(view.world_from_view[1].xyz, facing));
        let above = cross(facing, right);
        let way = select(vec2<f32>(0.0, 1.0), line / max(length(line), 1e-4), length(line) > 0.005);
        let edge = normalize((model * vec4<f32>(v.across.xyz, 0.0)).xyz);
        let turned = dot(edge, above * way.x - right * way.y);
        let thick = v.across.w * sqrt(max(1.0 - turned * turned, 0.0));
        out.low = v.low * turned - thick * sign(turned);
        out.high = v.high * turned + thick * sign(turned);
        // Seven bits an axis, as `Lag` packs them.
        let packed = vec3<f32>(vec3<u32>(tag >> 10u, tag >> 17u, tag >> 24u) & vec3<u32>(127u));
        let lag = (packed - 63.0) / 63.0 * LAG_MOST;
        out.lag = vec3<f32>(dot(lag, right), dot(lag, above), select(-1.0, 1.0, turned > 0.0));
    }
    let t = globals.time;
    let pace = glow.mode.w;
    out.strength = glow.light.y * (1.0 - glow.moves.x * (1.0 - gutter(t * glow.moves.y, out.seed)));
    if is(STORM) {
        // It flares with the great arcs.
        out.strength *= mix(0.55, 0.85, arcing(t * pace, out.seed)) + 1.9 * struck(t, tag & 1023u);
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
    @if(AURA) { return aura(v, model); }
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
    out.low = vec4<f32>(0.0);
    out.high = vec4<f32>(0.0);
    out.lag = vec3<f32>(0.0, 0.0, 1.0);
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

// Light and paint together, already times how much of it there is; `cover`
// hides what is behind.
struct Air {
    lit: vec3<f32>,
    cover: f32,
};

// The light in the air at one place, from how much of it hangs there
// (`haze`), how hot it burns (`hot`), how thick the smoke across it is, and
// how `close` to the steel: ADR 0196's air, whatever shape it has. `h` is
// how strongly it burns now.
fn kindle(haze: f32, hot: f32, thick: f32, close: f32, h: f32) -> Air {
    let rag = glow.accent.w;
    let torn = smoothstep(0.26, 0.66, thick + 0.12 * haze);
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
    return Air(lit, cover);
}

const LOBES: i32 = 4;

// The light in the air round the blade.
fn air(in: VertexOutput) -> vec4<f32> {
    return hung(in, length(fwidth(in.at)));
}

// The same, `pixel` handed in: browsers refuse a derivative taken after an
// early return.
fn hung(in: VertexOutput, pixel: f32) -> vec4<f32> {
    let t = globals.time;
    let pace = glow.mode.w;
    let seen = in.span.x;
    let reach = in.span.y;
    // A blade a few pixels wide has only this to be seen by: stronger there.
    // A skin holds the eye by itself close by, and leaves the air dimmer.
    let near_far = select(vec2<f32>(1.15, 1.05), vec2<f32>(1.2, 2.2), glow.place.w > 0.0);
    let h = in.strength * (near_far.x + near_far.y * smoothstep(0.004, 0.012, pixel));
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
        var away = 0.4 + 0.6 * smoothstep(0.0, 0.45, up);
        if glow.place.w > 0.0 {
            // Gathered where its matter is thickest.
            away = 0.15 + 0.95 * place(up);
        }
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
    let place = in.normal.xy;
    let rise = vec2<f32>(0.0, t * 0.5 * pace);
    let drift = (place - rise) * vec2<f32>(13.0, 8.5);
    let bend = vec2<f32>(noise(drift * 0.8 + 3.0, in.seed), noise(drift * 0.8 + 11.0, in.seed + 1.0)) - 0.5;
    let thick = fbm(drift + bend * 2.6, in.seed + 2.0);
    // Near the steel the light holds together, farther out it is rags.
    let along = clamp(in.at.x, 0.0, seen);
    let close = soft(in.at - vec2<f32>(along, 0.0), reach * 0.5);
    let made = kindle(haze, hot, thick, close, h);
    let lit = made.lit;
    let cover = made.cover;
    // One slice's part of it: all of them over each other are exactly this.
    let part = 1.0 - pow(1.0 - cover, in.share);
    return vec4<f32>(lit * select(in.share, part / cover, cover > 0.001), part);
}

// Whether an arc burns now, 0 or 1: struck at odd moments, a few stutters
// together, then nothing.
fn arcing(t: f32, seed: f32) -> f32 {
    let burst = step(0.42, wander(t * 2.3, seed + 11.0));
    return burst * step(0.35, hash(vec3(floor(t * 17.0), seed, 2.0)));
}

// Whole numbers scattered, 0 to 1: `weapon_glow::scatter` is the same to the
// last bit, so the light a storm throws flashes with its bolts.
fn scatter(a: u32, b: u32) -> f32 {
    var h = (a * 0x9E3779B1u) ^ (b * 0x85EBCA77u + 0x5bd1e995u);
    h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
    h = (h ^ (h >> 12u)) * 0x297A2D39u;
    h ^= h >> 15u;
    return f32(h & 0xffffu) / 65535.0;
}

// How many great bolts a blade may have at once, and how long one lives (s).
const BOLTS: u32 = 2u;
const BOLT_LIFE: f32 = 0.55;

// Bolt `k` of the blade `id` at `t`: x, how far through its life (below 0:
// none burns); y, which one it is. They come at odd moments.
fn bolt_at(t: f32, id: u32, k: u32) -> vec2<f32> {
    let every = 2.1 + 1.4 * f32(k);
    let clock = t / every + scatter(id, 40u + k);
    let n = u32(floor(clock));
    let roll = id * 64u + k * 16u + 7u;
    let starts = scatter(roll, n * 3u) * (every - BOLT_LIFE);
    let age = (fract(clock) * every - starts) / BOLT_LIFE;
    let burns = scatter(roll, n * 3u + 1u) < 0.8 && age >= 0.0 && age < 1.0;
    return vec2<f32>(select(-1.0, age, burns), f32(n % 4096u));
}

// How bright a bolt is `age` through its life: the leader feeling its way,
// the flash, dark, two strokes again.
fn flash(age: f32) -> f32 {
    if age < 0.0 {
        return 0.0;
    }
    var lit = 0.12 * step(age, 0.2) + step(0.2, age) * exp(-max(age - 0.21, 0.0) * 26.0);
    lit += step(0.4, age) * 0.6 * exp(-max(age - 0.4, 0.0) * 17.0);
    lit += step(0.55, age) * 0.32 * exp(-max(age - 0.55, 0.0) * 13.0);
    return min(lit, 1.0);
}

// How much the air round the blade `id` is lit by its bolts now.
fn struck(t: f32, id: u32) -> f32 {
    return max(flash(bolt_at(t, id, 0u).x), flash(bolt_at(t, id, 1u).x));
}

// How thick its matter lies `u` of the way up the blade, 0.3 to 1.
fn place(u: f32) -> f32 {
    let a = (u - glow.place.x) / glow.place.z;
    let b = (u - glow.place.y) / glow.place.z;
    return 0.3 + 0.7 * max(exp(-a * a), exp(-b * b));
}

// The same with nothing left between its places, 0 to 1.
fn heap(u: f32) -> f32 {
    return clamp((place(u) - 0.36) / 0.64, 0.0, 1.0);
}

// How strongly a storm burns there now, 0.22 to 1: two short stretches of the
// blade, here and then there, and the rest is nearly black. A bolt lights it
// all.
fn crawls(u: f32, t: f32, seed: f32, id: u32) -> f32 {
    var on = 0.22;
    for (var k = 0; k < 2; k++) {
        let kf = f32(k);
        let clock = t * (2.6 + 0.9 * kf) + seed + 0.5 * kf;
        let at = 0.5 * kf + 0.06 + 0.42 * hash(vec3(floor(clock), seed, 21.0 + kf));
        let d = (u - at - 0.12 * fract(clock)) / 0.15;
        on = max(on, exp(-d * d) * smoothstep(1.0, 0.75, fract(clock)));
    }
    return max(on, struck(t, id));
}

// Metres one skin is long, and the frames of one that moves.
fn tile() -> f32 {
    return select(0.34, 0.52, airs(SHARDS));
}
const FRAMES: f32 = 16.0;

// The skin `m` metres up the blade at height `v` (0 the middle of the steel,
// `EDGE` its edge, 1 the last of it in the air), in `frame`.
const EDGE: f32 = 0.25;
fn strip(m: f32, v: f32, frame: f32, pixel: f32) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(skin));
    let frames = select(FRAMES, 1.0, airs(SHARDS));
    let high = size.y / frames;
    let level = clamp(log2(max(pixel, 1e-5) * size.x / tile()), 0.0, max(log2(high) - 3.0, 0.0));
    // Half a texel of the coarser level read inside the frame, so none of
    // its neighbours comes in.
    let margin = 0.5 * exp2(ceil(level)) / high;
    let y = clamp(1.0 - v, margin, 1.0 - margin);
    return textureSampleLevel(skin, skin_sampler, vec2<f32>(m / tile(), (frame + y) / frames), level);
}

// The same at `time` frames, blood flowing from one into the next and
// lightning jumping; `side`: which half of the blade (each its own), and near
// its middle the two run into each other.
fn matter_at(m: f32, v: f32, side: f32, seed: f32, pixel: f32) -> vec4<f32> {
    let t = globals.time * glow.mode.w;
    var got = vec4<f32>(0.0);
    // How much of the other half comes in over the middle.
    let other = clamp(0.5 - v * 9.0, 0.0, 0.5);
    for (var k = 0; k < 2; k++) {
        let much = select(1.0 - other, other, k == 1);
        if much <= 0.0 {
            continue;
        }
        let here = select(side, -side, k == 1);
        let at = m + select(0.0, 0.43 * tile(), here > 0.0) + seed * 0.137;
        let clock = t * select(11.0, 13.0, airs(ARCS)) + select(0.0, 7.0, here > 0.0) + seed;
        var q: vec4<f32>;
        if airs(SHARDS) {
            q = strip(at, v, 0.0, pixel);
        } else if airs(ARCS) {
            q = strip(at, v, floor(clock) % FRAMES, pixel);
        } else {
            q = mix(strip(at, v, floor(clock) % FRAMES, pixel), strip(at, v, (floor(clock) + 1.0) % FRAMES, pixel), fract(clock));
            // Its slope is toward its own edge.
            q.z = select(q.z, 1.0 - q.z, k == 1);
        }
        got += q * much;
    }
    return got;
}

// What a wet face mirrors, `r` the way it looks (right, up, toward the eye):
// a dark place, one tall window to the left, torn by whatever stands before
// it, a low far light on the right and a little sky.
fn dim_room(r: vec3<f32>, torn: f32) -> f32 {
    let window = smoothstep(0.30, 0.44, -r.x) * smoothstep(0.90, 0.72, -r.x) * smoothstep(-0.35, 0.0, r.y)
        * smoothstep(0.95, 0.7, r.y) * smoothstep(0.32, 0.5, torn);
    return window * 2.6 + smoothstep(0.62, 0.95, r.x) * smoothstep(-0.7, 0.2, r.y) * 0.3 + smoothstep(0.55, 1.0, r.y) * 0.2;
}

// The infusion's colour with nothing else in it.
fn pure() -> vec3<f32> {
    let c = glow.outer.rgb;
    let most = max(max(c.r, c.g), max(c.b, 1e-3));
    return c / most;
}

// Blood: `n` the way its face looks (right, up, toward the eye), `thick` how
// much of it lies here, `knots` its own light in it, `torn` a slow noise.
// Black where it is thick, red where light comes through, and it shines.
fn blood(n: vec3<f32>, thick: f32, knots: f32, torn: f32) -> vec3<f32> {
    let red = pure();
    let through = exp(-thick * mix(vec3<f32>(16.0), vec3<f32>(5.2), red));
    let light = 0.5 + 0.35 * n.y - 0.25 * n.x + 0.25 * n.z;
    var lit = red * 0.03 * light;
    lit += red * 1.7 * through * (0.5 + 0.5 * light);
    lit += mix(red, glow.core.rgb, 0.16 * knots) * 3.6 * glow.glow.w * knots * (0.25 + 0.75 * (1.0 - min(thick, 1.0)));
    let r = vec3<f32>(2.0 * n.z * n.xy, 2.0 * n.z * n.z - 1.0);
    let graze = pow(1.0 - clamp(n.z, 0.0, 1.0), 4.0);
    let shine = dim_room(r, torn) * smoothstep(0.25, 0.6, torn) * (0.25 + 0.75 * clamp(2.2 * (0.05 + 0.95 * graze), 0.0, 1.0));
    return lit + vec3<f32>(1.0, 0.82, 0.8) * shine * 0.75;
}

// Where blood glows from inside: a few knots, slowly on the move.
fn knots(m: f32, y: f32, seed: f32) -> f32 {
    let t = globals.time * glow.mode.w;
    let n = noise(vec2<f32>(m * 21.0 - t * 1.1, y * 70.0 + 3.0), seed + 2.0) * 0.65
        + noise(vec2<f32>(m * 62.0 - t * 2.1, y * 160.0), seed + 5.0) * 0.35;
    return smoothstep(0.58, 0.84, n) * place(clamp(m / 0.3, 0.0, 1.0));
}

// Lightning's light, from how much of a pixel its channel fills (`core`) and
// the light close round it (`halo`): a white hair in a deep glow.
fn charged(core: f32, halo: f32) -> vec3<f32> {
    let deep = pure();
    return deep * (0.25 * halo + 1.5 * halo * halo) * glow.glow.w
        + mix(glow.glow.rgb, glow.core.rgb, 0.8) * pow(core, 1.3) * 7.0;
}

// Ice: `q` from its strip (the light inside gathered and even, the room in
// its faces). Deep sea colour, near white only where the light gathers.
fn ice(q: vec4<f32>, glint: f32, breath: f32) -> vec3<f32> {
    let deep = pure();
    // One range of light over it all, from the black of its depth to the
    // white of a crack or a face that turns the light to the eye.
    let cracks = smoothstep(0.42, 0.85, q.g);
    let lamp = smoothstep(0.3, 0.95, q.r);
    let faces = smoothstep(0.16, 0.6, q.b);
    let x = breath * (0.65 * cracks + 0.6 * lamp) + 0.6 * faces * (0.5 + glint);
    return deep * 0.02 + mix(deep, glow.glow.rgb, 0.55) * 1.3 * pow(x, 1.7) * glow.glow.w
        // White only where the crack or the face is, not in the soft light
        // under it.
        + glow.core.rgb * (smoothstep(0.55, 0.95, q.g) * (0.45 + 0.55 * lamp) * breath * 2.4 + faces * faces * (0.25 + 1.1 * glint));
}

// How far off a blade `length` m long is, by how few pixels it is wide: near
// 1 its art is lost and it has to read by a few strong places.
fn distant(pixel: f32, length: f32) -> f32 {
    return smoothstep(0.35, 1.0, pixel / (0.033 * sqrt(max(length, 0.05))));
}

// The blade in its infusion's skin: the shell of an infusion that has one.
fn worn(in: VertexOutput) -> vec4<f32> {
    let dx = dpdx(in.world);
    let dy = dpdy(in.world);
    let pixel = min(length(dx), length(dy));
    let normal = normalize(in.normal);
    // The ways up the blade and out to this edge, on its surface.
    let r1 = cross(dy, normal);
    let r2 = cross(normal, dx);
    let facing = sign(dot(dx, r1));
    let up_way = facing * (dpdx(in.blade.x) * r1 + dpdy(in.blade.x) * r2);
    let out_way = facing * (dpdx(in.side) * r1 + dpdy(in.side) * r2) * sign(in.side);
    let along = up_way / max(length(up_way), 1e-9);
    let out = out_way / max(length(out_way), 1e-9);
    let m = in.blade.x * in.length;
    // The strip's last row is the seam of its render.
    // The ice is clearest toward the edge of the strip, by the crystals.
    let v = select(max(abs(in.side), 0.12), 0.45 + 0.55 * abs(in.side), airs(SHARDS)) * EDGE;
    let side = sign(in.side);
    let q = matter_at(m, v, side, in.seed, pixel);
    let axes = mat3x3<f32>(view.world_from_view[0].xyz, view.world_from_view[1].xyz, view.world_from_view[2].xyz);
    let u = in.blade.x;
    let far = distant(pixel, in.length);
    let t = globals.time;
    if airs(CLOTS) {
        let slope = (q.xz * 2.0 - 1.0) * vec2<f32>(1.7, 1.3);
        let bent = normalize(normal + along * slope.x + out * slope.y);
        let n = normalize(bent * axes);
        let glows = knots(m, in.side * 0.018, in.seed);
        // No light along the ridge of the steel: the blood fills it.
        let torn = noise(vec2<f32>(m * 26.0 + t * 0.6, in.side * 1.6), in.seed + 9.0) * smoothstep(0.02, 0.3, abs(in.side));
        var lit = blood(n, q.y, glows, torn);
        // A few pixels wide it is one thing: dark red and wet, its knots
        // alight.
        let coal = smoothstep(0.3, 0.6, noise(vec2<f32>(m * 8.0 - t * 0.5, 0.5), in.seed + 4.0)) * place(u) * smoothstep(1.0, 0.3, abs(in.side - 0.2));
        let seen = mix(pure() * (0.3 + 0.7 * place(u)), glow.core.rgb * vec3<f32>(3.6, 4.6, 4.6), coal * coal);
        lit = mix(lit, seen + lit * 0.15, far * 0.9);
        // It lies in one or two heaps; between them is the weapon's own
        // steel, stained, its edge bare.
        let wet = smoothstep(0.34, 0.5, heap(u) + 0.5 * (noise(vec2<f32>(m * 34.0, in.side * 2.2), in.seed + 12.0) - 0.35));
        let bare = smoothstep(0.55, 0.95, abs(in.side));
        let stain = pure() * (0.05 + 0.1 * noise(vec2<f32>(m * 60.0, in.side * 3.0), in.seed + 13.0)) + glow.core.rgb * bare * mix(0.35, 0.6, far);
        let cover = mix(0.42, glow.outer.w, wet);
        return vec4<f32>(mix(stain, lit, wet) * cover, cover);
    }
    let n = normalize(normal * axes);
    let r = vec3<f32>(2.0 * n.z * n.xy, 2.0 * n.z * n.z - 1.0);
    let room = dim_room(r, 0.6) * smoothstep(0.05, 0.35, abs(in.side));
    if airs(ARCS) {
        // Black steel. Light crawls on one short stretch of it at a time.
        let id = u32(round(in.seed / 0.731));
        let on = crawls(u, t, in.seed, id);
        let hair = smoothstep(0.5, 0.95, q.r);
        let edge = smoothstep(0.8, 0.97, abs(in.side));
        let live = smoothstep(0.35, 0.6, noise(vec2<f32>(m * 30.0, side * 3.0 + floor(t * 9.0)), in.seed));
        var lit = glow.accent.rgb * (0.4 + 0.6 * n.y) + vec3<f32>(0.05, 0.06, 0.09) * room;
        lit += charged(hair * on * 1.4, smoothstep(0.35, 1.0, q.g) * on * 0.6);
        lit += pure() * edge * (0.9 + 1.5 * live) + glow.core.rgb * edge * live * on * 3.0;
        // A few pixels wide: black, one edge of it alight, and the stretch
        // that burns white.
        let rim = smoothstep(0.15, 0.6, in.side);
        let seen = glow.accent.rgb * 0.5 + mix(pure(), glow.glow.rgb, 0.5) * rim * (1.0 + 1.4 * live)
            + mix(glow.glow.rgb, glow.core.rgb, 0.8) * smoothstep(0.3, 0.8, on) * (0.8 + 2.8 * rim);
        lit = mix(lit, seen, far * 0.9);
        return vec4<f32>(lit * glow.outer.w, glow.outer.w);
    }
    let breath = (0.75 + 0.5 * wander(t * 0.5 + m * 6.0, in.seed)) * (0.35 + 0.85 * place(u));
    // Thick where it grew; past it black steel, with frost creeping in from
    // the edges in tongues.
    let creep = noise(vec2<f32>(m * 30.0, in.side * 1.5), in.seed + 6.0);
    let rime = smoothstep(0.0, 0.3, place(u) * 1.3 + abs(in.side) * 0.55 + creep * 0.7 - 0.85);
    let steel = glow.accent.rgb * (0.4 + 0.6 * n.y) + vec3<f32>(0.10, 0.13, 0.17) * room;
    // Hoar on its edges, white, thickest where the ice is.
    let grain = noise(vec2<f32>(m * 150.0, in.side * 9.0), in.seed + 2.0);
    let hoar = smoothstep(0.62, 0.95, abs(in.side) * 0.75 + 0.45 * grain * place(u) + 0.12 * creep) * (0.25 + 0.75 * place(u));
    let lit = mix(steel, ice(q, 0.7 * room, breath) * 0.8 + pure() * 0.12 * (0.5 + creep), rime) + mix(pure(), glow.core.rgb, 0.8) * hoar * 1.3;
    let seen = mix(pure() * 1.1, glow.core.rgb * 2.4, smoothstep(0.12, 0.45, (0.4 + 0.6 * place(u)) * (0.25 + 1.0 * noise(vec2<f32>(m * 19.0 - in.side * 0.9, in.side * 1.6), in.seed))));
    return vec4<f32>(mix(lit, seen, far * 0.92) * glow.outer.w, glow.outer.w);
}

// Where along the blade its edges are known, and there, `u` of the way up:
// at the tip they meet.
const STATIONS: vec4<f32> = vec4<f32>(0.04, 0.34, 0.66, 0.9);
fn station(w: vec4<f32>, u: f32) -> f32 {
    if u < STATIONS.y {
        return mix(w.x, w.y, clamp((u - STATIONS.x) / (STATIONS.y - STATIONS.x), 0.0, 1.0));
    }
    if u < STATIONS.z {
        return mix(w.y, w.z, (u - STATIONS.y) / (STATIONS.z - STATIONS.y));
    }
    if u < STATIONS.w {
        return mix(w.z, w.w, (u - STATIONS.z) / (STATIONS.w - STATIONS.z));
    }
    return mix(w.w, 0.0, clamp((u - STATIONS.w) / (1.0 - STATIONS.w), 0.0, 1.0));
}

// How far matter may lag behind a moving blade (m, an axis).
const LAG_MOST: f32 = 0.25;

// The air of the infusions with a shape or a skin of their own. `at` is on
// the eye's axes from the heel (m), `span` the tip there, and down is down
// whatever way the blade is held.
fn shaped(in: VertexOutput) -> vec4<f32> {
    // Taken before any branch: browsers refuse a derivative after one.
    let pixel = length(fwidth(in.at)) * 0.7;
    if airs(MAW) {
        let air = maw(in, pixel);
        let cover = clamp(air.cover, 0.0, 0.97);
        let part = 1.0 - pow(1.0 - cover, in.share);
        return vec4<f32>(air.lit * select(in.share, part / cover, cover > 0.001), part);
    }
    // Along the blade and across it, as the eye sees it.
    let seen = max(length(in.span), 1e-3);
    let dir = select(vec2<f32>(0.0, 1.0), in.span / seen, seen > 0.005);
    let perp = vec2<f32>(-dir.y, dir.x);
    let p = vec2<f32>(dot(in.at, dir), dot(in.at, perp));
    let haze = own_air(in, pixel);
    // What is solid stands at the blade's own depth: one slice has it.
    if in.normal.z < 0.9 {
        return haze;
    }
    var stands = skin_in_air(in, p, dir, perp, seen, pixel);
    if airs(CLOTS) {
        let hangs = ropes(in, perp, seen, pixel);
        stands = hangs + stands * (1.0 - hangs.a);
    } else if airs(SHARDS) {
        let grown_out = plates(in, dir, perp, pixel);
        stands = grown_out + stands * (1.0 - grown_out.a);
    } else if airs(ARCS) {
        stands += bolts(in, p, seen, pixel) * vec4<f32>(1.0, 1.0, 1.0, 1.0 - stands.a);
    }
    return stands + haze * (1.0 - stands.a);
}

// The air of an infusion with a skin, each its own shape on the eye's axes:
// blood hangs, a storm is a slim dark sheath until it strikes, cold sinks.
fn own_air(in: VertexOutput, pixel: f32) -> vec4<f32> {
    let t = globals.time * glow.mode.w;
    let size = grown(in.length);
    let line = in.span;
    let near = from_blade(in.at, line) / size;
    // Stronger on a blade a few pixels wide, as in `hung`.
    let h = in.strength * (1.1 + 1.6 * smoothstep(0.0055, 0.017, pixel * 1.4));
    var haze = 0.0;
    var hot = 0.0;
    var fog = 0.0;
    if airs(CLOTS) {
        // A stain under each heap, long and narrow, left behind in a run.
        haze = 0.55 * soft(vec2<f32>(near, 0.0), 0.085);
        for (var k = 0; k < 2; k++) {
            let u = glow.place[k];
            let d = (in.at - line * u) / size;
            let y = -d.y;
            let long = 0.1 + 0.05 * f32(k);
            let h = clamp(y / long, 0.0, 1.0);
            let x = d.x - in.lag.x / size * 1.3 * h * h;
            haze += 0.6 * soft(vec2<f32>(x, y - h * long), 0.12);
            hot += soft(d, 0.09) * in.burns[k];
        }
    } else if airs(ARCS) {
        let burst = struck(globals.time, u32(round(in.seed / 0.731)));
        haze = 1.1 * soft(vec2<f32>(near, 0.0), 0.12) + 0.9 * burst * soft(vec2<f32>(near, 0.0), 0.25);
        hot = 0.35 * soft(vec2<f32>(near, 0.0), 0.05) * (0.4 + in.burns.y) + burst * soft(vec2<f32>(near, 0.0), 0.16);
    } else {
        haze = 1.0 * soft(vec2<f32>(near, 0.0), 0.11);
        hot = 0.6 * soft(vec2<f32>(near, 0.0), 0.05) * (0.5 + in.burns.x);
        for (var k = 0; k < 5; k++) {
            let kf = f32(k);
            let f = fract(t / (2.3 + 0.9 * hash(vec3(kf, in.seed, 5.0))) + kf * 0.21);
            let u = 0.05 + 0.2 * kf;
            let sway = sin(t * 0.7 + kf * 2.1 + in.seed) * 0.05;
            // Colder air falls, spreads and is gone.
            let d = (in.at - line * u) / size - vec2<f32>(sway * f + in.lag.x / size * 1.6 * f, -0.02 - 0.27 * f);
            fog += soft(d * vec2<f32>(0.75, 1.0), 0.075 + 0.09 * f) * smoothstep(0.0, 0.2, f) * smoothstep(1.0, 0.55, f);
        }
    }
    if haze + hot + fog < 0.0005 {
        return vec4<f32>(0.0);
    }
    let fall = select(vec2<f32>(0.0, t * 0.5), vec2<f32>(0.0, -t * 0.16), airs(CLOTS) || airs(SHARDS));
    let drift = (in.normal.xy - fall) * vec2<f32>(15.0, 8.0);
    let bend = noise(drift * 0.8 + 3.0, in.seed) - 0.5;
    let thick = fbm(drift + bend * 2.2, in.seed + 2.0);
    let made = kindle(haze, hot, thick, soft(vec2<f32>(near, 0.0), 0.12), h);
    var lit = made.lit;
    var cover = made.cover;
    let mist = clamp(fog * 1.5 * smoothstep(0.2, 0.62, thick + 0.15 * fog), 0.0, 1.0) * 0.62;
    if mist > 0.0 {
        // Pale and grey: it is lit by the day, not by the blade.
        let pale = mix(vec3<f32>(dot(glow.core.rgb, vec3<f32>(0.33))), pure(), 0.22) * (0.42 + 0.4 * thick);
        lit = pale * mist + lit * (1.0 - mist);
        cover = mist + cover * (1.0 - mist);
    }
    let part = 1.0 - pow(1.0 - cover, in.share);
    return vec4<f32>(lit * select(in.share, part / cover, cover > 0.001), part);
}

// Ice grown out of one edge of the blade: three great crystals, the largest below
// its middle, and small ones between, clear, each with a lit face and a deep one.
// How long each is on a dagger (m), where it stands on the blade, and how far
// it leans to the point: a cluster below its middle, and one that strayed.
const PLATES = array<vec3<f32>, 5>(
    vec3<f32>(0.16, 0.32, 0.75),
    vec3<f32>(0.08, 0.42, 1.6),
    vec3<f32>(0.115, 0.2, 0.2),
    vec3<f32>(0.055, 0.12, 0.0),
    vec3<f32>(0.075, 0.66, 1.0),
);
fn plates(in: VertexOutput, dir: vec2<f32>, perp: vec2<f32>, pixel: f32) -> vec4<f32> {
    let size = grown(in.length);
    let far = distant(pixel, in.length);
    let out = perp * in.lag.z;
    var got = vec4<f32>(0.0);
    for (var i = 0; i < 5; i++) {
        // The small ones are lost far off.
        if i != 0 && i != 2 && far > 0.6 {
            continue;
        }
        let kf = f32(i);
        let own = hash(vec3(kf, in.seed, 31.0));
        let other = hash(vec3(kf, in.seed, 33.0));
        let u = PLATES[i].y + 0.05 * own;
        let long = PLATES[i].x * (0.8 + 0.45 * other) * size * (1.0 + 0.4 * far);
        let a = station(in.low, u);
        let b = station(in.high, u);
        let edge = select(min(a, b), max(a, b), in.lag.z > 0.0);
        let way = normalize(out + dir * (PLATES[i].z + 0.4 * hash(vec3(kf, in.seed, 35.0)) - 0.2));
        let q = in.at - in.span * u - perp * edge + way * long * 0.12;
        let x = dot(q, way) / long;
        let broad = max(long * (0.16 + 0.1 * other), pixel * 2.7);
        let y = dot(q, vec2<f32>(-way.y, way.x)) / broad;
        if x < 0.0 || x > 1.0 || abs(y) > 1.0 {
            continue;
        }
        let k = (i + i32(in.seed)) % 3;
        let ends = CRYSTALS[k];
        let axis = ends.zw - ends.xy;
        let texels = length(axis);
        let along = axis / texels;
        let at = ends.xy + axis * x + vec2<f32>(-along.y, along.x) * y * CRYSTAL_WIDE[k];
        let level = clamp(log2(pixel * texels / long), 0.0, 5.0);
        let art = textureSampleLevel(skin, skin_sampler, at / vec2<f32>(2048.0, 512.0), level);
        // Whole crystals: their outline is their own, cut to a point.
        let point = mix(1.0 - smoothstep(0.62, 1.0, x), 1.0 - x, far);
        // Chipped, and at its foot lost in the rime it grew from.
        let chips = noise(vec2<f32>(x * 9.0, y * 2.0 + kf * 7.0), in.seed) - 0.5;
        let shape = smoothstep(0.0, 0.12, 0.96 * point + 0.03 - abs(y) - 0.16 * chips * (1.0 - far));
        let foot = smoothstep(0.42, 0.08, x + 0.35 * chips);
        let face = smoothstep(-0.12, 0.05, y * in.lag.z + 0.25 * (x - 0.5));
        let cover = shape * mix(0.72, 0.97, max(max(foot, face), far));
        let ridge = smoothstep(0.1, 0.0, abs(y * in.lag.z + 0.25 * (x - 0.5) + 0.03));
        let breath = 0.75 + 0.35 * wander(globals.time * 0.4, in.seed + kf);
        var lit = ice(art, 0.4 + 0.6 * face, breath) * 0.8 + mix(pure() * 0.16, mix(pure(), glow.core.rgb, 0.6) * 0.75, face)
            + glow.core.rgb * ridge * 0.5 + mix(pure(), glow.core.rgb, 0.5) * exp(-x * 4.0) * 0.8 * breath
            + mix(pure(), glow.core.rgb, 0.75) * foot * (0.3 + 0.5 * noise(q * 260.0, in.seed));
        lit = mix(lit, mix(pure() * 1.1, glow.core.rgb * 1.25, 0.6 + 0.4 * face), far * 0.8);
        got = got + vec4<f32>(lit * cover, cover) * (1.0 - got.a);
    }
    return got;
}

// The skin where it stands out past the steel's edge. Premultiplied.
fn skin_in_air(in: VertexOutput, p: vec2<f32>, dir: vec2<f32>, perp: vec2<f32>, seen: f32, pixel: f32) -> vec4<f32> {
    let u = p.x / seen;
    let a = station(in.low, u);
    let b = station(in.high, u);
    let middle = (a + b) * 0.5;
    let half = max(abs(b - a) * 0.5, 0.0008);
    let above = select(-1.0, 1.0, p.y > middle);
    let out = perp * above;
    let inside = abs(p.y - middle) - half;
    let d = length(vec2<f32>(max(p.x - seen, 0.0), max(inside, 0.0)));
    // It stands off the steel by where it is, further on the side it lags to
    // and, if it is a liquid, below.
    let lags = vec2<f32>(dot(in.lag.xy, dir), dot(in.lag.xy, out));
    let size = grown(in.length);
    var stand = glow.place.w * size;
    let loose = select(1.0, 0.0, airs(SHARDS));
    if airs(CLOTS) {
        // Heaped on the lower side, next to nothing between the heaps.
        let much = heap(clamp(u, 0.0, 1.0));
        stand = max(stand * (1.0 - 0.7 * out.y) * much + lags.y * 0.4 * much, 0.002);
    } else if airs(SHARDS) {
        // A crust of rime; what is large is `plates`.
        stand *= 0.12 + 0.2 * noise(vec2<f32>(p.x * 22.0, above * 3.0), in.seed + 8.0);
    } else {
        stand = max(stand * place(clamp(u, 0.0, 1.0)) + lags.y * 0.3, 0.25 * stand);
    }
    let high = d / stand;
    if high > 1.0 {
        return vec4<f32>(0.0);
    }
    let v = select(EDGE + (1.0 - EDGE) * high, EDGE * abs(p.y - middle) / half, d <= 0.0);
    // Its feet stay where they stand; its ends are left behind.
    let foot = p.x - loose * lags.x * high * high;
    // The shell counts its length along the steel, this as it is seen.
    let m = foot / seen * in.length;
    let side = above * in.lag.z;
    let q = matter_at(m, v, side, in.seed, pixel);
    // None on the guard and the hand.
    let there = q.a * smoothstep(-0.004, 0.012, p.x);
    let t = globals.time;
    let far = distant(pixel, in.length);
    if airs(CLOTS) {
        let slope = q.xz * 2.0 - 1.0;
        let flat = dir * slope.x + out * slope.y;
        let n = vec3<f32>(flat, sqrt(max(1.0 - dot(flat, flat), 0.02)));
        let glows = knots(m, side * (half + d), in.seed) * 0.6 * (1.0 - high);
        let torn = noise(vec2<f32>(m * 26.0 + t * 0.6, high * 3.0), in.seed + 9.0);
        var lit = blood(n, q.y, glows, torn);
        lit = mix(lit, pure() * (0.35 + 0.65 * (1.0 - high)) + lit * 0.2, far * 0.85);
        let cover = clamp(there * (1.0 + far), 0.0, 1.0) * 0.96;
        return vec4<f32>(lit * cover, cover);
    }
    if airs(ARCS) {
        let power = 1.35 * crawls(clamp(u, 0.0, 1.0), t, in.seed, u32(round(in.seed / 0.731)));
        let core = min(q.r * q.r * (1.0 + 5.0 * far), 1.0) * power;
        let shown = smoothstep(-0.004, 0.012, p.x);
        // The air close to them is dark, so they hold on pale ground.
        return vec4<f32>(charged(core, q.g * min(power, 1.2)) * shown, clamp(there * 0.8 * min(power, 1.0), 0.0, 0.9));
    }
    let breath = (0.75 + 0.5 * wander(t * 0.5 + m * 6.0, in.seed)) * (0.35 + 0.85 * place(clamp(u, 0.0, 1.0)));
    let cover = clamp(there * (1.0 + 0.8 * far), 0.0, 1.0) * 0.97;
    // Its own light runs up each shard and thins to clear ice.
    let lit = ice(q, 0.8 + 0.5 * out.y, breath) + mix(pure(), glow.core.rgb, 0.55) * q.g * 1.5 * exp(-high * 1.8) * breath
        + mix(pure(), glow.core.rgb, 0.7) * smoothstep(0.1, 0.5, q.b) * 0.5;
    return vec4<f32>(mix(lit, pure() * 0.55 + glow.core.rgb * 0.5 * (1.0 - high), far * 0.6) * cover, cover);
}

// How wide rope `kind` is `y` of the way down what is known of it, `f`
// through its life (scripts/vfx/blood_strands.py), in its own measure.
fn rope_width(kind: u32, f: f32, y: f32) -> f32 {
    let cell = vec2<f32>(f32(kind % 4u), 12.0 + f32(kind / 4u));
    let at = vec2<f32>(clamp(y, 0.002, 0.998), clamp(f, 0.01, 0.99));
    let got = textureSampleLevel(parts, parts_sampler, (cell + at) / vec2<f32>(4.0, 16.0), 0.0).r;
    return got * got * 1.1;
}

// How long a rope is known for, in its own measure.
const ROPE: f32 = 13.0;

// Blood hanging from the lower edge in ropes that sag, neck, bead and snap.
fn ropes(in: VertexOutput, perp: vec2<f32>, seen: f32, pixel: f32) -> vec4<f32> {
    let t = globals.time * glow.mode.w;
    let size = grown(in.length);
    var across = 0.0;
    var wide = 0.0;
    var slope = 0.0;
    var near = 0.0;
    var there = 0.0;
    var down = 0.0;
    let far = distant(pixel, in.length);
    for (var k = 0u; k < 7u; k++) {
        let kf = f32(k);
        // Four great ones, two under each heap, taking turns; the rest thin.
        let great = k < 4u;
        let every = select(2.6 + 2.6 * hash(vec3(kf, in.seed, 1.0)), 4.6, great);
        let clock = t / every + select(hash(vec3(kf, in.seed, 2.0)) * 7.0, in.seed + 0.29 * kf, great);
        let f = fract(clock);
        let own = hash(vec3(kf, floor(clock), in.seed));
        let other = hash(vec3(kf, floor(clock), in.seed + 3.0));
        // Gathered where the blood is thickest, one or two astray.
        let u = clamp(select(glow.place.x, glow.place.y, k % 2u == 1u) + (own - 0.5) * select(1.3, 1.0, great) * glow.place.z, 0.05, 0.98);
        // Few are heavy.
        let scale = select(0.0035 + 0.004 * other * other, 0.0125 + 0.0095 * other, great) * size * (1.0 + 0.9 * far);
        let a = station(in.low, u);
        let b = station(in.high, u);
        // The lower edge, or either in turn when the blade stands upright.
        let lower = select(select(-1.0, 1.0, perp.y < 0.0), select(-1.0, 1.0, k % 2u == 0u), abs(perp.y) < 0.3);
        let edge = select(min(a, b), max(a, b), lower > 0.0);
        // Upright, it runs down beside the blade, not behind it.
        let beside = 1.6 * scale * (1.0 - smoothstep(0.1, 0.5, abs(perp.y)));
        let root = in.span * u + perp * (edge + lower * (beside - 0.3 * scale));
        let d = in.at - root;
        let y = -d.y;
        let long = ROPE * scale;
        let h = y / long;
        if h < -0.05 || h > 1.0 || abs(d.x) > 0.3 {
            continue;
        }
        // It lags behind the blade, more the lower it is, and wanders.
        let sway = (noise(vec2<f32>(y * 17.0, kf * 3.0 + t * 0.15), in.seed) - 0.5) * 0.012 * smoothstep(0.0, 0.04, y);
        let x = d.x - in.lag.x * 1.2 * h * h - sway;
        // Clots: it is never even.
        let clot = 0.8 + 0.42 * noise(vec2<f32>(y / scale * 1.05 - t * 1.6, kf * 5.0), in.seed + 1.0);
        // A great one is torn matter, thick at its root whatever the thread does.
        let rag = select(0.0, 0.5 * max(1.0 - h / (0.55 + 0.4 * own), 0.0), great) * sin(3.14159 * f);
        let w = max(rope_width(k, f, h), rag) * scale * clot;
        let below = max(rope_width(k, f, h + 0.02), rag * 0.97) * scale * clot;
        // Never thinner than a part of a pixel, or it breaks up far off.
        let half = max(w, pixel * 0.5 * step(scale * 0.04, w));
        let shown = smoothstep(half + pixel * 0.6, half - pixel * 0.6, abs(x)) * step(scale * 0.02, w);
        if shown > there {
            there = shown;
            across = clamp(x / half, -1.0, 1.0);
            wide = w / scale;
            slope = (w - below) / (0.02 * long);
            near = exp(-y * 14.0 / size);
            down = y;
        }
    }
    if there < 0.003 {
        return vec4<f32>(0.0);
    }
    let up = sqrt(max(1.0 - across * across, 0.0));
    let n = normalize(vec3<f32>(across, -slope * up, up + 0.06));
    let torn = noise(vec2<f32>(across * 0.7 + 5.0, down * 50.0 - t * 1.5), in.seed + 6.0);
    var lit = blood(n, wide * up * 1.5, 0.25 * near, torn);
    lit = mix(lit, pure() * (0.42 + 0.5 * near) + lit * 0.4, far * 0.85);
    return vec4<f32>(lit * there, there * 0.97);
}

// A bolt's light at `q` of picture `kind`, `age` through its life: x its
// core, y the light round it (scripts/vfx/make_bolts.py has the same rule).
// `far`: how much its hair must be raised to hold a pixel.
fn bolt_light(kind: u32, q: vec2<f32>, age: f32, level: f32, seed: f32) -> vec2<f32> {
    if q.x < 0.0 || q.x > 1.0 || q.y < 0.0 || q.y > 1.0 || age < 0.0 {
        return vec2<f32>(0.0);
    }
    let at = (vec2<f32>(f32(kind % 2u), f32(kind / 2u)) + clamp(q, vec2<f32>(0.02), vec2<f32>(0.98))) / vec2<f32>(2.0, 4.0);
    let got = textureSampleLevel(parts, parts_sampler, at, min(level, 4.0));
    let core = min(got.r * (1.0 + 2.6 * level), 1.0);
    let reach = age / 0.2;
    let lead = step(got.g, reach) * (0.1 + 0.9 * smoothstep(0.13, 0.0, reach - got.g)) * step(age, 0.2);
    let hit = smoothstep(0.2, 0.21, age) * exp(-max(age - 0.21, 0.0) * 26.0);
    let again = step(0.4, age) * 0.8 * exp(-max(age - 0.4, 0.0) * 17.0) + step(0.55, age) * 0.45 * exp(-max(age - 0.55, 0.0) * 13.0);
    let main = smoothstep(0.45, 0.85, got.a * (1.0 + 0.5 * level));
    let beads = noise(q * vec2<f32>(23.0, 11.5), seed) * 0.62 + noise(q * vec2<f32>(64.0, 32.0), seed + 1.0) * 0.38;
    let ember = smoothstep(0.3, 0.45, age) * (1.0 - smoothstep(0.75, 1.0, age)) * 0.34 * main
        * smoothstep(0.0, 0.16, beads - 0.18 - 0.62 * smoothstep(0.42, 1.0, age));
    let carried = 0.45 + 0.55 * smoothstep(0.1, 0.6, got.a);
    return vec2<f32>(
        core * (lead * 0.4 + hit * carried * 1.25 + again * main + ember),
        got.b * (1.0 + 0.7 * level) * (lead * 0.22 + hit * 1.15 + again * main * 0.9 + ember * 0.35),
    );
}

// The great bolts: from the heel to the point and back into the steel, or
// thrown out of it and lost.
fn bolts(in: VertexOutput, p: vec2<f32>, seen: f32, pixel: f32) -> vec4<f32> {
    let id = u32(round(in.seed / 0.731));
    let size = grown(in.length);
    var light = vec2<f32>(0.0);
    for (var k = 0u; k < BOLTS; k++) {
        let now = bolt_at(globals.time, id, k);
        if now.x < 0.0 {
            continue;
        }
        let n = u32(now.y) + k * 97u;
        let own = scatter(id, n * 5u + 11u);
        let other = scatter(id, n * 5u + 12u);
        let side = select(-1.0, 1.0, scatter(id, n * 5u + 13u) > 0.5);
        var q: vec2<f32>;
        var kind: u32;
        var long: f32;
        if own < 0.15 {
            // Home again.
            kind = 4u + u32(other * 3.99);
            long = max(seen, 0.16 * size) * 1.02;
            q = vec2<f32>(p.x / long * 0.93 + 0.03, 0.89 - side * p.y / long * 1.5);
        } else {
            kind = u32(other * 3.99);
            long = (0.5 + 0.24 * scatter(id, n * 5u + 14u)) * size;
            // From the point mostly.
            let from_tip = scatter(id, n * 5u + 15u) > 0.35;
            let root = vec2<f32>(select(0.15, 0.97, from_tip) * seen, 0.0);
            let turn = side * select(1.5, 0.25 + 0.9 * scatter(id, n * 5u + 16u), from_tip);
            let d = p - root;
            let c = cos(turn);
            let s = sin(turn);
            q = vec2<f32>((d.x * c + d.y * s) / long * 0.93 + 0.03, 0.5 - (d.y * c - d.x * s) / long * 1.8);
        }
        let level = max(log2(pixel * 512.0 / long), 0.0);
        light = max(light, bolt_light(kind, q, now.x, level, own * 90.0));
    }
    return vec4<f32>(charged(light.x, light.y), clamp(0.5 * light.y + light.x, 0.0, 0.9));
}

// The single crystals of the ice strip, from where each breaks off to its
// point (texels), and half how wide it is there.
const CRYSTALS = array<vec4<f32>, 3>(
    vec4<f32>(1024.0, 300.0, 1090.0, 100.0),
    vec4<f32>(1558.0, 325.0, 1546.0, 140.0),
    vec4<f32>(636.0, 325.0, 645.0, 210.0),
);
const CRYSTAL_WIDE = array<f32, 3>(38.0, 27.0, 33.0);
// How far `p` is from the blade's line as seen.
fn from_blade(p: vec2<f32>, line: vec2<f32>) -> f32 {
    return length(p - line * clamp(dot(p, line) / max(dot(line, line), 1e-5), 0.0, 1.0));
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
    if glow.place.w > 0.0 && glow.mode.x < 0.5 {
        return worn(in);
    }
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
