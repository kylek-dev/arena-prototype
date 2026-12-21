// A weapon glow (ADR 0150, `weapon_glow.rs`), an infusion to players: the
// blade of a held weapon drawn again over its steel, twice. The shell lies
// on the steel: light over the blade's faces moving in the glow's own
// pattern (streaks running up, arcs crawling, rime creeping, a black core,
// molten cracks, glyphs, ooze, facets, ghost light, radiance, smoke or a
// sweeping sheen), a white-hot line along the cutting edge, broken in
// places, and a bright outline where the eye grazes it. The halo stands
// out round it along the blade's smoothed normals, coming to a point at the
// tip: soft light that fades toward its own outline, torn by smoke drifting
// up (or a mist falling) through it, darkened toward the accent when the
// glow eats light.
//
// Only the part the weapon model marks as its `Glow` is drawn (the whole
// blade, or a staff's head), all of it. Each vertex carries where on that
// part it is (how far along, from the heel's 0 at the guard to the tip's
// 1, and how near its edge, from the middle's 0 to the edge's 1, and on
// which side, -1 to 1) and the part's length, all measured from the part
// itself, so the same numbers fit a dagger, a greatsword and a crystal.
// Everything is drawn from numbers, with no texture or storage buffer:
// WebGPU and WebGL2 show the same. The result is premultiplied: the light
// adds, and covers what is behind it as much as `cover` says, so its colour
// holds over the pale floor; a dark glow covers with darkness.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag, mesh_normal_local_to_world};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Glow {
    // The white-hot edge (linear); w: the edge line's brightness.
    core: vec4<f32>,
    // The blade's light; w: its brightness over the faces.
    glow: vec4<f32>,
    // The outline's brightness, the halo's, how far the halo stands out
    // (m), and how much the light covers.
    light: vec4<f32>,
    // How deep it breathes, breaths a second, blade lengths a second its
    // light runs up the blade, how broken its edge line is.
    moves: vec4<f32>,
    // x: 1 for the halo, 0 for the shell; y: the pattern; z, w: its grain
    // and speed (1: its own).
    mode: vec4<f32>,
    // How far the halo darkens toward the accent, the brightness of a band
    // running up the blade, and the halo smoke's drift (m/s, up).
    more: vec4<f32>,
    // The accent (linear): smoke, crust, the void's black.
    accent: vec4<f32>,
};

@group(3) @binding(0) var<uniform> glow: Glow;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // Up the blade, 0 to 1, and toward its cutting edge, 0 to 1.
    @location(2) blade: vec2<f32>,
    // The blade's length (m), and the side of its middle, -1 to 1.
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
};

const TAU: f32 = 6.2831853;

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

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let normal = normalize(mesh_normal_local_to_world(v.normal, v.instance));
    let along = v.blade.x;
    var out_by = 0.0015;
    if glow.mode.x > 0.5 {
        // Out from the steel, coming to a point at the tip and rising
        // quickly out of the guard.
        let taper = (1.0 - 0.75 * smoothstep(0.7, 1.0, along)) * (0.35 + 0.65 * smoothstep(0.0, 0.06, along));
        out_by = glow.light.z * taper;
    }
    let world = (model * vec4<f32>(v.position, 1.0)).xyz + normal * out_by;
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = normal;
    out.blade = v.blade;
    out.length = v.size.x;
    out.side = v.size.y;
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

struct Shell {
    lit: vec3<f32>,
    cover: f32,
};

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let along = in.blade.x;
    let edge = in.blade.y;
    let side = in.side;
    let t = globals.time;
    let grain = glow.mode.z;
    let pace = glow.mode.w;
    let core = glow.core.rgb;
    let light = glow.glow.rgb;
    let accent = glow.accent.rgb;
    let edge_bright = glow.core.w;
    let body = glow.glow.w;
    let rim_bright = glow.light.x;
    let cover = glow.light.w;
    let eye = normalize(view.world_position - in.world);
    let facing = abs(dot(normalize(in.normal), eye));
    // It breathes, each blade in its own time.
    let breath = 0.5 + 0.5 * sin(t * glow.moves.y * TAU + in.seed * 5.0);
    let pulse = 1.0 - glow.moves.x * breath;
    // The whole part shines, from the guard to the tip; only the halo
    // softens where it leaves the guard.
    let rise = 0.5 + 0.5 * smoothstep(0.0, 0.06, along);
    // Metres up the blade, and the same running toward the tip.
    let m = along * in.length;
    let up = (along - t * glow.moves.z) * in.length;

    if glow.mode.x > 0.5 {
        // Smoke drifting through the halo tears it into wisps.
        let drift = in.world * 14.0 * grain - vec3<f32>(0.0, t * glow.more.z, 0.0) + vec3<f32>(in.seed);
        let smoke = noise(drift) * 0.6 + noise(drift * 2.3 + vec3<f32>(5.1)) * 0.4;
        let wisp = smoothstep(0.28, 0.8, smoke);
        // Fades toward its own outline, so it has none.
        let soft = pow(facing, 1.3);
        var h = glow.light.y * soft * (0.3 + 0.7 * wisp) * pulse * rise;
        if is(STORM) {
            // It flares with the arcs.
            h *= 0.45 + 0.8 * step(0.45, hash(vec3(floor(t * 14.0 * pace), in.seed, 2.0)));
        } else if is(RADIANT) {
            // Rays standing out of the blade, shimmering slowly.
            let ray = noise(vec3<f32>(m * 26.0 * grain, in.seed, t * 0.35 * pace));
            h *= 0.35 + 1.4 * ray * ray;
        } else if is(SPECTRAL) {
            h *= 0.35 + 0.9 * wisp;
        }
        let dark = glow.more.x;
        let shine = mix(light, core, 0.12 * wisp) * h * (1.0 - dark);
        let shade = accent * 0.04 * dark * soft * wisp;
        let darkness = dark * soft * (0.25 + 0.75 * wisp) * 0.8 * rise;
        let alpha = clamp(h * cover * 0.5 * (1.0 - dark) + darkness, 0.0, 0.92);
        return vec4<f32>(shine + shade, alpha);
    }

    // What every pattern shares: the cutting edge and the grazing outline.
    let line = smoothstep(0.6, 0.97, edge);
    let rim = pow(1.0 - facing, 3.0);
    var s: Shell;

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
            let window = smoothstep(0.45, 0.0, abs(along - centre));
            let on = step(0.3, hash(vec3(roll, kf, in.seed)));
            arcs += (smoothstep(0.08, 0.0, d) + smoothstep(0.4, 0.0, d) * 0.3) * window * on;
        }
        let murk = 0.6 + 0.4 * noise(vec3(m * 8.0, side * 2.0, t * 3.0));
        s.lit = light * body * 0.35 * murk + (core * edge_bright + light * 1.5) * arcs
            + core * edge_bright * 0.35 * line + core * rim_bright * rim * 0.5;
        s.cover = cover * 0.6 + min(arcs, 1.0) * 0.3;
    } else if is(FROST) {
        // White rime grown up from the guard, its front creeping up and
        // back, crystals in it and a bright line where it grows.
        let front = 0.5 + 0.3 * sin(t * 0.25 * pace + in.seed) + 0.2 * (fbm(vec3(side * 3.0, m * 6.0, t * 0.1)) - 0.5);
        let rime = smoothstep(front + 0.05, front - 0.1, along);
        let c = cells(vec2(m * 30.0 * grain, side * 3.0), in.seed);
        let seams = smoothstep(0.08, 0.0, c.y - c.x);
        let growing = smoothstep(0.1, 0.0, abs(along - front));
        let bare = light * body * 0.5 * (0.6 + 0.4 * noise(vec3(up * 10.0, side * 2.0, in.seed)));
        let frost = (core * 0.65 + light * 0.3) * body * (0.45 + 0.55 * c.z) + core * seams * edge_bright * 0.35;
        s.lit = mix(bare, frost, rime) + core * growing * edge_bright * 0.5 + core * rim_bright * rim
            + core * edge_bright * 0.5 * line;
        s.cover = mix(cover * 0.5, 0.95, rime);
    } else if is(HOLLOW) {
        // A black core that swallows the steel and the light round it,
        // stirring faintly, inside a bright torn outline.
        let swirl = fbm(vec3(m * 10.0 * grain + t * 0.5 * pace, side * 2.5 - t * 0.3 * pace, t * 0.4 * pace));
        let torn = smoothstep(0.28, 0.62, swirl);
        let broken = mix(1.0, torn, glow.moves.w);
        s.lit = accent * 0.03 + light * body * 0.3 * smoothstep(0.55, 0.9, swirl)
            + (core * 0.6 + light * 0.5) * rim_bright * pow(1.0 - facing, 2.2) + core * edge_bright * line * broken;
        s.cover = 0.97;
    } else if is(MOLTEN) {
        // A dark crust cracked into plates, molten light in the cracks
        // pulsing along them.
        let c = cells(vec2(m * 16.0 * grain, side * 2.2), in.seed * 1.3);
        let width = 0.06 + 0.04 * noise(vec3(m * 30.0, side * 5.0, 0.0));
        let crack = smoothstep(width, 0.0, c.y - c.x);
        let heat = 0.55 + 0.45 * sin(t * 1.3 * pace - m * 9.0 + c.z * 6.0);
        let crust = accent * 0.06 + light * 0.03 * c.z;
        let broken = mix(1.0, smoothstep(0.3, 0.7, noise(vec3(m * 24.0, side, in.seed))), glow.moves.w);
        s.lit = crust + (light * 1.2 + core * crack) * crack * body * heat * 2.0
            + core * edge_bright * line * broken * 0.8 + light * rim_bright * rim * 0.4;
        s.cover = 0.93;
    } else if is(RUNES) {
        // Glyphs climbing the middle of the blade, each flaring in turn,
        // over dark steel lit faintly.
        let size = 0.05 * grain;
        let u = (m - t * 0.06 * pace) / size;
        let n = floor(u);
        let inside = step(abs(side), 0.62);
        let q = vec2<f32>(side / 0.62 * 0.5 + 0.5, fract(u));
        let bits = u32(hash(vec3(n, 3.7, in.seed)) * 127.0);
        let d = glyph(q, bits);
        let mark = smoothstep(0.09, 0.04, d) * inside;
        let haze = smoothstep(0.25, 0.0, d) * inside;
        let flare = 0.55 + 0.45 * sin(t * 2.2 * pace + n * 1.7);
        s.lit = light * body * 0.25 + (core * 0.8 + light * 0.6) * mark * edge_bright * flare
            + light * haze * 0.5 * flare + core * edge_bright * 0.25 * line + core * rim_bright * rim * 0.5;
        s.cover = cover * 0.6 + mark * 0.35;
    } else if is(VENOM) {
        // A wet, bubbling light with dark ooze sliding over it and beads of
        // poison running along the edge.
        let ooze = fbm(vec3(m * 9.0 * grain + t * 0.25 * pace, side * 2.0, t * 0.35 * pace));
        let spots = smoothstep(0.52, 0.72, ooze);
        let c = cells(vec2(m * 30.0 * grain - t * 0.4 * pace, side * 4.0), in.seed);
        let ring = smoothstep(0.05, 0.0, abs(c.x - 0.22 * (0.5 + 0.5 * sin(t * 2.0 * pace + c.z * 20.0))));
        let bead = smoothstep(0.72, 0.95, noise(vec3(m * 25.0 * grain - t * 1.2 * pace, step(0.0, side) * 9.0, in.seed))) * line;
        s.lit = mix(light * body * (0.6 + 0.6 * ooze), accent * 0.05, spots) + core * ring * edge_bright * 0.3
            + core * bead * edge_bright + core * rim_bright * rim;
        s.cover = cover + spots * 0.2;
    } else if is(CRYSTAL) {
        // Flat facets, each its own brightness and tint, bright seams
        // between them and now and then a glint.
        let c = cells(vec2(m * 20.0 * grain, side * 2.5), in.seed);
        let tint = mix(light, core, fract(c.z * 3.7));
        let seam = smoothstep(0.05, 0.0, c.y - c.x);
        let flash = pow(max(0.0, sin(dot(in.world, vec3(7.0, 11.0, 5.0)) * 0.9 + c.z * 30.0 + t * 0.6 * pace)), 12.0);
        let glint = step(0.85, c.z) * pow(max(0.0, sin(t * 2.5 * pace + c.z * 40.0)), 16.0);
        s.lit = tint * body * (0.25 + 0.75 * c.z) + core * seam * edge_bright * 0.6
            + core * (flash * 0.8 + glint * 2.0) * edge_bright * 0.5 + core * rim_bright * rim;
        s.cover = cover;
    } else if is(SPECTRAL) {
        // Pale light you can see through, flowing quickly up the blade and
        // flickering like a candle in a draught.
        let wisp = fbm(vec3(up * 10.0 * grain, side * 2.0, t * 0.6 * pace + in.seed));
        let flicker = 0.75 + 0.25 * sin(t * 13.0 * pace + in.seed) * sin(t * 7.3 * pace);
        let broken = mix(1.0, smoothstep(0.3, 0.65, wisp), glow.moves.w);
        s.lit = (light * body * (0.3 + smoothstep(0.35, 0.8, wisp)) + core * edge_bright * line * broken) * flicker
            + core * rim_bright * rim;
        s.cover = cover * (0.5 + 0.5 * wisp);
    } else if is(RADIANT) {
        // Even, warm, near-white light, shimmering softly.
        let shimmer = noise(vec3(m * 6.0 * grain, side * 1.5, t * 0.8 * pace));
        s.lit = light * body * (0.85 + 0.3 * shimmer) + core * edge_bright * line + core * rim_bright * rim;
        s.cover = cover;
    } else if is(SMOKE) {
        // Dark smoke rolling up over the steel, embers winking on the edge.
        let smoke = fbm(vec3(up * 9.0 * grain, side * 2.2, t * 0.5 * pace + in.seed));
        let thick = smoothstep(0.35, 0.75, smoke);
        let ember = smoothstep(0.62, 0.92, noise(vec3(m * 30.0, side * 3.0, t * 2.0 * pace))) * line;
        s.lit = (accent * 0.06 + light * body * 0.25) * (1.0 - thick) + core * ember * edge_bright
            + light * rim_bright * rim * 0.5;
        s.cover = cover * (0.5 + 0.5 * thick);
    } else if is(SHEEN) {
        // Cold steel with a sheen sweeping up it now and then, slanted.
        let sweep = fract(t * 0.28 * pace + in.seed * 0.07) * 1.8 - 0.4;
        let band = exp(-pow((along - sweep + side * 0.08) * 7.0, 2.0));
        s.lit = light * body * 0.4 + core * band * edge_bright + core * rim_bright * rim + core * edge_bright * 0.3 * line;
        s.cover = cover * (0.4 + 0.6 * band);
    } else {
        // Streaks of light running up the faces, the cutting edge a
        // white-hot line broken where the streaks thin.
        let p = vec3<f32>(up * 24.0 * grain, edge * 3.0, in.seed);
        let streak = noise(p) * 0.55 + noise(p * vec3<f32>(2.7, 2.1, 1.0) + vec3<f32>(3.7)) * 0.3
            + noise(p * vec3<f32>(6.1, 4.3, 1.0) + vec3<f32>(8.2)) * 0.15;
        let broken = mix(1.0, smoothstep(0.28, 0.62, streak), glow.moves.w);
        let face = body * (0.5 + 0.7 * streak);
        let hot = (edge_bright * line * broken + rim_bright * rim) * (0.5 + 0.7 * streak);
        s.lit = light * face + core * hot;
        // The steel under it is all but gone: the blade is its light.
        s.cover = cover * (0.7 + 0.3 * streak) + hot * 0.15;
    }

    // A band of light running up the blade now and then.
    let climb = fract(t * 0.35 * pace + in.seed * 0.13) * 1.6 - 0.3;
    let band = exp(-pow((along - climb) * 6.0, 2.0)) * glow.more.y;
    let lit = s.lit * pulse + (core * 0.6 + light * 0.4) * band;
    return vec4<f32>(lit, clamp(s.cover + band * 0.1, 0.0, 1.0));
}
