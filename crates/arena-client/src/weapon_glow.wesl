// A weapon glow (ADR 0150, 0180; `weapon_glow.rs`), an infusion to players,
// in two draws. The shell is the blade drawn again on its own steel: it
// burns in the glow's saturated colour, shaded so its form still reads, with
// a white-hot heart up the middle, a crisp hot edge and tip, and shapes in
// the glow's own pattern (streaks, arcs, rime, a dark that bites in from the
// edge, cracks, glyphs, beads, facets, ghost fire, smoke or a sheen). It
// never leaves the steel.
//
// The aura is the light in the air: one quad that faces the eye along the
// blade's line, several blade widths wide, filled with a few large soft
// round lobes that drift and breathe along the blade, and a small hot spot
// in each. It knows nothing of the blade's outline, so no bubble can show
// it; every lobe ends inside the quad, so the quad has no edge at any
// angle, and seen along the blade it is a round light. The quad is drawn in
// slices, from a little behind the blade to its own depth, each with
// its share of the light: a leg or the floor close behind the blade hides
// them one after another, so the light sinks into it with no hard line, and
// needs no depth texture for that. A body before the blade hides them all:
// the light shows round it, never on it. Its deep colour covers a little of what
// is behind it, so it holds over the pale floor; the rest adds.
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
    // The white-hot edge (linear); w: the edge line's brightness.
    core: vec4<f32>,
    // The blade's own light; w: its brightness over the faces.
    glow: vec4<f32>,
    // The outline's brightness, the aura's, how far the aura reaches from
    // a blade 0.3 m long (m), and how much the light covers.
    light: vec4<f32>,
    // How deep it breathes, breaths a second, blade lengths a second its
    // light runs up the blade, how broken its edge line is.
    moves: vec4<f32>,
    // x: 1 for the aura, 0 for the shell; y: the pattern; z, w: its grain
    // and speed (1: its own).
    mode: vec4<f32>,
    // How far the aura darkens toward the accent, the brightness of a band
    // running up the blade, how fast the aura's lobes run toward the tip
    // (m/s), and the brightness of the hot line up the middle.
    more: vec4<f32>,
    // The accent (linear): smoke, crust, the void's black; w: unused.
    accent: vec4<f32>,
    // The aura's saturated colour (linear); w: how far the blade is its
    // light rather than steel.
    outer: vec4<f32>,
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
};

const TAU: f32 = 6.2831853;

// How far behind the blade the aura's slices begin, in reaches, and how far
// before it they end (m): the hand's own depth, no more, or the light would
// show through a body standing between the blade and the eye.
const SLICES_BEHIND: f32 = 0.45;
const SLICES_BEFORE: f32 = 0.04;

// The patterns, as `[glows.*] pattern` names them (`glows::Pattern`).
const STREAKS: f32 = 0.0;
const STORM: f32 = 1.0;
const FROST: f32 = 2.0;
const HOLLOW: f32 = 3.0;
const MOLTEN: f32 = 4.0;
const RUNES: f32 = 5.0;
const VENOM: f32 = 6.0;
const CRYSTAL: f32 = 7.0;
const SPECTRAL: f32 = 8.0;
const RADIANT: f32 = 9.0;
const SMOKE: f32 = 10.0;
const SHEEN: f32 = 11.0;

fn is(pattern: f32) -> bool {
    return abs(glow.mode.y - pattern) < 0.5;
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
    let reach = glow.light.z * clamp(sqrt(distance(heel, tip) / 0.3), 0.75, 1.9);
    let at = vec2<f32>(mix(-reach, seen + reach, v.blade.x), v.blade.y * reach);
    let world = a + up * at.x + across * at.y;
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    // As deep as the blade's own line there, and before or behind it as its
    // slice lies.
    let end = select(heel, tip, v.blade.x > 0.5) + facing * mix(-SLICES_BEHIND * reach, SLICES_BEFORE, v.size.y);
    let deep = view.clip_from_world * vec4<f32>(end, 1.0);
    out.clip.z = clamp(deep.z / max(deep.w, 0.01), 0.0, 1.0) * out.clip.w;
    out.world = world;
    out.normal = facing;
    out.blade = v.blade;
    out.length = distance(heel, tip);
    out.side = 0.0;
    out.at = at;
    out.span = vec2<f32>(seen, reach);
    out.share = v.size.x;
    out.seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    return out;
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

// Three octaves of it, 0 to 1.
fn fbm(p: vec3<f32>) -> f32 {
    return noise(p) * 0.5 + noise(p * 2.03 + vec3(1.7)) * 0.3 + noise(p * 4.01 + vec3(3.1)) * 0.2;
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

// A line where `x` nears 0, `wide` across but never thinner than a pixel, so
// it does not break into dots far away.
fn seam_line(x: f32, wide: f32) -> f32 {
    let pixel = clamp(fwidth(x), 0.0, 0.25);
    let half = max(wide, pixel * 0.8);
    return 1.0 - smoothstep(half * 0.6, half * 1.3, x);
}

// The glow's colour at strength `x`: deep, its own, then white-hot at 1.
fn ramp(x: f32) -> vec3<f32> {
    let low = mix(glow.outer.rgb, glow.glow.rgb, smoothstep(0.05, 0.6, x));
    return mix(low, glow.core.rgb, smoothstep(0.65, 1.0, x));
}

// A soft round light: 1 in its middle, and exactly 0 from `reach` out.
fn soft(d: vec2<f32>, reach: f32) -> f32 {
    let x = max(0.0, 1.0 - dot(d, d) / (reach * reach));
    return x * x * x;
}

const LOBES: i32 = 5;

// The light in the air round the blade.
fn air(in: VertexOutput) -> vec4<f32> {
    let t = globals.time;
    let pace = glow.mode.w;
    let seen = in.span.x;
    let reach = in.span.y;
    let breath = 0.5 + 0.5 * sin(t * glow.moves.y * TAU + in.seed * 5.0);
    var h = glow.light.y * (1.0 - glow.moves.x * breath);
    if is(STORM) {
        // It flares with the arcs.
        h *= 0.55 + 0.45 * step(0.45, hash(vec3(floor(t * 14.0 * pace), in.seed, 2.0)));
    } else if is(SPECTRAL) || is(SMOKE) {
        h *= 0.85 + 0.15 * sin(t * 11.0 * pace + in.seed) * sin(t * 6.1 * pace);
    }
    // Large lobes, each its own size, strength and slow sway; together they
    // are the haze. A lobe's furthest point is 0.98 of the reach.
    var haze = 0.0;
    var hot = 0.0;
    let run = t * glow.more.z * 0.25 / max(in.length, 0.1);
    for (var k = 0; k < LOBES; k++) {
        let kf = f32(k);
        let own = hash(vec3(kf, in.seed, 5.0));
        let other = hash(vec3(kf, in.seed, 9.0));
        let up = fract((kf + 0.5 + 0.5 * (own - 0.5)) / f32(LOBES) + run);
        // One leaving at the tip dies away, as the next is born at the heel.
        let alive = select(1.0, smoothstep(0.0, 0.15, up) * smoothstep(1.0, 0.8, up), glow.more.z != 0.0);
        let sway = vec2<f32>(sin(t * (0.5 + own) + kf * 2.4), sin(t * (0.7 + 0.6 * other) + kf * 4.1 + in.seed));
        let centre = vec2<f32>(up * seen, 0.0) + sway * vec2<f32>(0.05, 0.16) * reach;
        let wide = reach * (0.5 + 0.3 * other) * (1.0 + 0.02 * sway.x);
        let d = in.at - centre;
        // Weaker at the guard, where the hand and the hip are.
        let away = 0.4 + 0.6 * smoothstep(0.0, 0.45, up);
        haze += soft(d, wide) * (0.35 + 0.65 * own) * alive * away;
        // Its hot spot, near the steel.
        let spot = vec2<f32>(up * seen, sway.y * 0.05 * reach);
        hot += soft(in.at - spot, reach * (0.24 + 0.16 * own)) * (0.55 + 0.45 * sin(t * (1.1 + other) * pace + kf * 1.9)) * alive * away;
    }
    // A line of light close by the steel, joining them.
    let along = clamp(in.at.x, 0.0, seen);
    let close = soft(in.at - vec2<f32>(along, 0.0), reach * 0.42);
    let dense = 1.0 - exp(-1.4 * haze);
    let bright = 1.0 - exp(-(1.3 * hot + 0.3 * close));
    let outer = glow.outer.rgb;
    let dark = glow.more.x;
    // A charred blade's air is soot with little fire in it.
    let ash = select(1.0, 0.2, is(SMOKE));
    // Deep and saturated far out, its full colour nearer, its own hot light
    // at the steel; a dark one is stained shadow far out.
    let deep = mix(outer * 0.95, outer * 0.22 * ash + glow.accent.rgb * 0.05, dark);
    // Thinning twice as fast as it covers, so that over the dark too it dies
    // away and never ends.
    let lit = (deep * dense * (0.35 + 0.65 * dense) + outer * 1.5 * bright * (1.0 - 0.45 * dark) * ash + glow.glow.rgb * 0.5 * bright * bright * ash) * h;
    let cover = clamp((dense * mix(0.3 + 0.4 * dense, 0.85, dark) + 0.3 * bright) * min(h, 1.2) * glow.light.w, 0.0, 0.92);
    // One slice's part of it: all of them over each other are exactly this.
    let part = 1.0 - pow(1.0 - cover, in.share);
    return vec4<f32>(lit * select(in.share, part / cover, cover > 0.001), part);
}

struct Shell {
    lit: vec3<f32>,
    cover: f32,
};

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if glow.mode.x > 0.5 {
        return air(in);
    }
    let along = in.blade.x;
    // From the signed side, so a face that spans the blade knows its middle.
    let edge = abs(in.side);
    let side = in.side;
    let t = globals.time;
    let grain = glow.mode.z;
    let pace = glow.mode.w;
    let core = glow.core.rgb;
    let light = glow.glow.rgb;
    let accent = glow.accent.rgb;
    let outer = glow.outer.rgb;
    let edge_bright = glow.core.w;
    let body = glow.glow.w;
    let rim_bright = glow.light.x;
    let cover = glow.light.w;
    let torn = glow.moves.w;
    let eye = normalize(view.world_position - in.world);
    let facing = abs(dot(normalize(in.normal), eye));
    // It breathes, each blade in its own time.
    let breath = 0.5 + 0.5 * sin(t * glow.moves.y * TAU + in.seed * 5.0);
    let pulse = 1.0 - glow.moves.x * breath;
    // Metres up the blade, and the same running toward the tip.
    let m = along * in.length;
    let up = (along - t * glow.moves.z) * in.length;
    // The point of the blade, its last three centimetres, where both edges
    // meet.
    let tip = smoothstep(0.03, 0.004, (1.0 - along) * in.length);

    // What every pattern shares. The cutting edge: a hot line at least a
    // pixel and a half wide however far away, and the deep light behind it,
    // gone before the middle. The outline where the eye grazes the steel.
    let grown = clamp(fwidth(edge) * 1.2, 0.0, 0.3);
    let line = max(smoothstep(0.94 - grown, 0.99 - grown * 0.5, edge), tip * tip);
    let near = max(smoothstep(0.4, 1.0, edge), tip * 0.8);
    let bank = near * near;
    let rim = pow(1.0 - facing, 3.0);
    let inner = 1.0 - smoothstep(0.55, 0.8, edge);
    // Broken in places, not an even wire.
    let wear = noise(vec3(up * 34.0 * grain, side * 2.0, in.seed)) * 0.65
        + noise(vec3(up * 90.0 * grain, side * 3.0, in.seed + 4.0)) * 0.35;
    let broken = mix(1.0, cut(wear, 0.42), torn);
    let edges = mix(light, core, 0.6) * edge_bright * line * broken
        + light * edge_bright * 0.3 * smoothstep(0.72, 0.95, edge) * broken
        + ramp(0.5 * bank) * body * bank * (1.0 - 0.5 * torn * (1.0 - wear))
        + light * rim_bright * rim;
    // The blade itself is its light, as far as `veil` says: saturated, and
    // shaded like the steel it replaces, so its ridges and bevels read;
    // deepest between the heart and the edge.
    let bevel = 0.5 + 0.5 * dot(normalize(in.normal), normalize(vec3<f32>(0.35, 0.8, 0.3)));
    let grainy = 0.75 + 0.5 * noise(vec3(up * 18.0 * grain, side * 2.2, in.seed));
    let form = mix(0.35, 1.15, bevel) * grainy;
    let hollow = 1.0 - 0.45 * smoothstep(0.1, 0.45, edge) * smoothstep(0.95, 0.6, edge);
    let veil = mix(outer, light, 0.35 + 0.5 * bevel) * form * hollow * body * glow.outer.w;
    // The white-hot line up its middle, thinning to the tip.
    let slim = mix(0.2, 0.1, along) + grown * 0.6;
    let heart = smoothstep(slim, slim * 0.25, edge) * smoothstep(1.0, 0.85, along);
    let hot = (core * heart + light * 0.35 * smoothstep(slim * 2.4, 0.0, edge)) * glow.more.w;
    // From far off (the game's own distance, a dagger four pixels wide) fine
    // shapes would only sparkle: it settles into its colour. By metres a
    // pixel, along whichever way is less foreshortened.
    let pixel = min(length(dpdx(in.world)), length(dpdy(in.world)));
    let far = 0.95 * smoothstep(0.003, 0.0075, pixel);
    var s: Shell;
    s.lit = edges + veil + hot;
    s.cover = max(cover * max(bank * 0.6, line * broken), max(glow.outer.w, heart * min(glow.more.w, 1.0)));

    if is(STORM) {
        // Arcs crawling along the blade, each a jagged line re-rolled many
        // times a second, lit only within a window that climbs the blade.
        var arcs = 0.0;
        for (var k = 0; k < 3; k++) {
            let kf = f32(k);
            let roll = floor(t * (9.0 + kf * 4.0) * pace + kf * 1.3 + in.seed);
            let path = (noise(vec3(m * 14.0 * grain, kf * 7.1, roll * 1.7)) * 2.0 - 1.0) * 1.1
                + (noise(vec3(m * 45.0 * grain, kf * 3.3, roll * 2.3)) - 0.5) * 0.4;
            let d = abs(side - path);
            let centre = fract(t * 0.7 * pace * (1.0 + kf * 0.3) + kf * 0.37 + in.seed * 0.11) * 1.4 - 0.2;
            let window = smoothstep(0.45, 0.25, abs(along - centre));
            let on = step(0.3, hash(vec3(roll, kf, in.seed)));
            arcs += (smoothstep(0.1 + grown, 0.03, d) + smoothstep(0.3, 0.0, d) * 0.18) * window * on;
        }
        s.lit += ramp(arcs) * edge_bright * arcs;
        s.cover += min(arcs, 1.0) * 0.4;
    } else if is(FROST) {
        // Rime: plates of ice grown in from both edges, deepest at the
        // guard, their front creeping up and back; clear steel inside.
        let c = cells(vec2(m * 34.0 * grain, side * 2.6), in.seed);
        let front = 0.62 + 0.25 * sin(t * 0.25 * pace + in.seed);
        let reach = 0.85 - 0.6 * smoothstep(front, front - 0.6, along);
        let rime = cut(edge + (c.z - 0.5) * 0.35, reach);
        let seam = seam_line(c.y - c.x, 0.07);
        let plate = 0.12 + 0.88 * c.z * c.z;
        s.lit += rime * (ramp(0.75 * plate) * body * plate * 0.8 + core * seam * edge_bright * 0.4);
        s.cover = max(s.cover, rime * (0.25 + 0.5 * plate));
    } else if is(HOLLOW) {
        // A dark that bites into the blade from its edges in torn teeth,
        // lit where it ends; the steel between is left to be seen.
        let swirl = fbm(vec3(m * 16.0 * grain + t * 0.5 * pace, side * 2.5 - t * 0.3 * pace, t * 0.4 * pace));
        let bite = edge + (swirl - 0.5) * 1.1;
        let eaten = cut(bite, 0.62);
        let lip = eaten * (1.0 - cut(bite, 0.72));
        s.lit = edges * mix(1.0, 0.35, eaten * (1.0 - line)) + (veil + hot) * (1.0 - 0.9 * eaten) + light * lip * body * 1.2;
        s.cover = max(s.cover, eaten * 0.95);
    } else if is(MOLTEN) {
        // Molten light in cracks over the dark steel, pulsing along them.
        let c = cells(vec2(m * 16.0 * grain, side * 1.7), in.seed * 1.3);
        let width = 0.05 + 0.05 * noise(vec3(m * 30.0, side * 5.0, 0.0));
        let gap = c.y - c.x;
        let crack = seam_line(gap, width * 0.8);
        let warm = 1.0 - smoothstep(width, width * 4.0, gap);
        let heat = 0.55 + 0.45 * sin(t * 1.3 * pace - m * 9.0 + c.z * 6.0);
        s.lit += (ramp(0.5 + 0.5 * heat) * crack * 1.6 + outer * warm * 0.7) * body * heat;
        s.cover = max(s.cover, max(crack * 0.8, 0.35 * inner * (1.0 - warm)));
    } else if is(RUNES) {
        // Glyphs climbing the middle of the blade, each flaring in turn,
        // cut into bare steel.
        let size = 0.05 * grain;
        let u = (m - t * 0.06 * pace) / size;
        let n = floor(u);
        let inside = step(abs(side), 0.62);
        let q = vec2<f32>(side / 0.62 * 0.5 + 0.5, fract(u));
        let bits = u32(hash(vec3(n, 3.7, in.seed)) * 127.0);
        let d = glyph(q, bits);
        let mark = smoothstep(0.1, 0.05, d) * inside;
        let haze = smoothstep(0.24, 0.05, d) * inside;
        let flare = 0.55 + 0.45 * sin(t * 2.2 * pace + n * 1.7);
        s.lit += (ramp(0.55 + 0.45 * flare) * mark * edge_bright + outer * haze * body) * flare;
        s.cover = max(s.cover, mark * 0.6);
    } else if is(VENOM) {
        // Beads of poison running along the edges, runnels of it creeping in
        // over the steel with a bright lip, a bubble here and there.
        let ooze = fbm(vec3(m * 13.0 * grain + t * 0.25 * pace, side * 2.0, t * 0.3 * pace));
        let thick = edge * 0.55 + ooze * 0.75;
        let wet = cut(thick, 0.72);
        let lip = wet * (1.0 - cut(thick, 0.8));
        let c = cells(vec2(m * 30.0 * grain - t * 0.4 * pace, side * 3.0), in.seed);
        let bubble = wet * step(0.55, c.z) * (1.0 - cut(c.x, 0.2));
        let bead = cut(noise(vec3(m * 34.0 * grain - t * 1.2 * pace, step(0.0, side) * 9.0, in.seed)), 0.66) * near;
        s.lit += outer * wet * body * 0.8 + light * lip * body * 1.3 + core * bubble * edge_bright * 0.35
            + ramp(0.85) * bead * edge_bright * 0.6;
        s.cover = max(s.cover, wet * 0.55 + bead * 0.3);
    } else if is(CRYSTAL) {
        // Facets: bright seams between clear planes, a few planes lit, and
        // now and then a glint.
        let c = cells(vec2(m * 20.0 * grain, side * 2.0), in.seed);
        let seam = seam_line(c.y - c.x, 0.045);
        let turn = 0.5 + 0.5 * sin(dot(in.world, vec3(7.0, 11.0, 5.0)) * 0.9 + c.z * 30.0 + t * 0.6 * pace);
        let plane = pow(turn, 5.0) * (0.35 + 0.65 * near);
        let glint = step(0.8, c.z) * pow(max(0.0, sin(t * 2.5 * pace + c.z * 40.0)), 16.0);
        s.lit += ramp(0.8 * plane) * plane * body * 0.8 + light * seam * body * (0.35 + 0.65 * near)
            + core * glint * edge_bright * 0.6;
        s.cover = max(s.cover, cover * max(plane * 0.5, seam * 0.4));
    } else if is(SPECTRAL) {
        // Licks of ghost fire racing up from the edges, cut hard, flickering
        // like a candle in a draught.
        let wisp = fbm(vec3(up * 16.0 * grain, side * 1.6, t * 0.6 * pace + in.seed));
        let flicker = 0.75 + 0.25 * sin(t * 13.0 * pace + in.seed) * sin(t * 7.3 * pace);
        let tongue = edge * 0.5 + wisp * 0.8;
        let lick = cut(tongue, 0.74);
        let flame = cut(tongue, 0.9);
        s.lit = (s.lit + mix(ramp(0.4), ramp(0.8), flame) * lick * body * 0.8) * flicker;
        s.cover = max(s.cover, cover * lick * 0.7);
    } else if is(RADIANT) {
        // A lit fuller up the middle of clear steel, shimmering softly.
        let shimmer = noise(vec3(m * 14.0 * grain, side, t * 0.8 * pace));
        let fuller = smoothstep(0.1 + grown, 0.03, abs(side)) * smoothstep(0.92, 0.7, along);
        let glowing = smoothstep(0.5, 0.0, abs(side)) * (1.0 - tip);
        s.lit += ramp(0.65 + 0.35 * shimmer) * fuller * body * (0.6 + 0.6 * shimmer) + outer * glowing * body * 0.3;
        s.cover = max(s.cover, cover * fuller * 0.6);
    } else if is(SMOKE) {
        // Charred black, split by a few thin cracks with embers in them,
        // flecks winking along the edges.
        let c = cells(vec2(m * 11.0 * grain, side * 1.1), in.seed * 1.7);
        let gap = c.y - c.x;
        let crack = seam_line(gap, 0.03);
        let heat = 0.04 + 0.96 * smoothstep(0.42, 0.72, noise(vec3(up * 12.0, side * 1.5, t * 0.6 * pace + in.seed)));
        let ember = cut(noise(vec3(m * 75.0, side * 3.0, t * 1.6 * pace)), 0.64) * bank;
        let coal = accent * (0.5 + 1.5 * bevel) * grainy;
        s.lit = coal + (ramp(0.35 + 0.5 * heat) * crack + outer * 0.35 * smoothstep(0.2, 0.0, gap)) * heat * body
            + ramp(0.5 + 0.5 * ember) * ember * edge_bright
            + mix(outer, light, 0.6) * line * broken * edge_bright * 0.5 + outer * rim_bright * rim;
        s.cover = max(glow.outer.w, max(crack, ember));
    } else if is(SHEEN) {
        // Bare steel with a sheen sweeping up it now and then, slanted.
        let sweep = fract(t * 0.28 * pace + in.seed * 0.07) * 1.8 - 0.4;
        let off = (along - sweep + side * 0.08) * in.length;
        let band = exp(-pow(off * 75.0, 2.0)) + 0.35 * exp(-pow((off + 0.035) * 160.0, 2.0));
        // Polished: dark and bright by how it lies, like steel, not milk.
        let polish = smoothstep(0.3, 0.9, bevel + 0.4 * (noise(vec3(side * 7.0, m * 9.0, in.seed)) - 0.5));
        s.lit = edges + veil * mix(0.25, 1.7, polish) + hot + ramp(band) * band * edge_bright * 0.6;
        s.cover = max(s.cover, cover * band * 0.5);
    } else {
        // Streaks of light running up the faces, thin and cut, more of them
        // toward the edge.
        let p = vec3<f32>(up * 16.0 * grain, side * 4.5, in.seed);
        let streak = noise(p) * 0.6 + noise(p * vec3<f32>(2.7, 2.1, 1.0) + vec3<f32>(3.7)) * 0.4;
        let lit = cut(streak + 0.22 * near, 0.72);
        s.lit += ramp(0.35 + 0.5 * near) * lit * body * 0.7;
        s.cover = max(s.cover, cover * lit * 0.5);
    }

    // A band of light running up the edges now and then.
    let climb = fract(t * 0.35 * pace + in.seed * 0.13) * 1.6 - 0.3;
    let band = exp(-pow((along - climb) * 6.0, 2.0)) * glow.more.y * max(bank, 0.12);
    let near_lit = s.lit * pulse + mix(light, core, 0.5) * band;
    // The same light, evened out: its own colour, and a wide soft heart.
    let middle = 1.0 - smoothstep(0.0, 0.6, edge);
    var even = (light * mix(1.1, 1.5, bevel) + core * 0.45 * middle * glow.more.w) * body * glow.outer.w
        * (1.0 - 0.6 * glow.more.x) * pulse;
    if is(SMOKE) {
        // Coal, its embers only along the edges and in a few places.
        let glint = smoothstep(0.66, 0.82, noise(vec3(m * 34.0, side, t * 0.8 * pace + in.seed)));
        even = accent * (0.5 + 1.5 * bevel) + light * body * (0.9 * glint + 0.04 * smoothstep(0.5, 1.0, edge)) * pulse;
    }
    return vec4<f32>(mix(near_lit, even, far), clamp(mix(s.cover, glow.outer.w, far), 0.0, 0.97));
}
