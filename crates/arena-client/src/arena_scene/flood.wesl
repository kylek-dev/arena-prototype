// The flood on an arena's floor (`flood.rs`): still, dark water, whose
// reflection is worked out for each pixel. The mirrored ray is followed to
// the nearest of the covers (upright hexagons) and to the walls round the
// floor; where it meets the lit window it reads the glass's picture, over
// the walls it sees the sky. No storage buffer and no copy of the scene, so
// WebGPU and WebGL2 draw the same. The result is premultiplied.
import bevy_pbr::render::fog::{exponential_fog, exponential_squared_fog, linear_fog};
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::{view, globals, fog};

const RINGS: u32 = 24u;
const BODIES: u32 = 8u;
const FIRES: u32 = 8u;
const COVERS: u32 = 12u;
const RING_SECS: f32 = 0.9;

struct Flood {
    // x, z, sill, brightness.
    window: vec4<f32>,
    // Width, height; half the floor.
    glass: vec4<f32>,
    // Heights: north, south, west, east.
    walls: vec4<f32>,
    // Rain rings (0 to 1), seconds since the toll, rings, bodies.
    now: vec4<f32>,
    // Covers, fires, the depth picture's points.
    counts: vec4<f32>,
    // x, z, half across, height.
    covers: array<vec4<f32>, COVERS>,
    // x, y, z.
    fires: array<vec4<f32>, FIRES>,
    // x, z, soles, height.
    bodies: array<vec4<f32>, BODIES>,
    // x, z, age, strength.
    rings: array<vec4<f32>, RINGS>,
};

@group(3) @binding(0) var<uniform> flood: Flood;
@group(3) @binding(1) var glass_picture: texture_2d<f32>;
@group(3) @binding(2) var glass_sampler: sampler;
@group(3) @binding(3) var depth_picture: texture_2d<f32>;
@group(3) @binding(4) var depth_sampler: sampler;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
};

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let at = get_world_from_local(in.instance) * vec4(in.position, 1.0);
    out.world = at.xyz;
    out.clip = view.clip_from_world * at;
    return out;
}

// Linear colours. No teal: that is an ally's.
const DEEP = vec3<f32>(0.0230, 0.0290, 0.0400);
const SILT = vec3<f32>(0.0560, 0.0540, 0.0500);
const STONE = vec3<f32>(0.1150, 0.1280, 0.1600);
const SKY_WEST = vec3<f32>(0.105, 0.125, 0.155);
const SKY_EAST = vec3<f32>(0.065, 0.080, 0.110);
const FIRE = vec3<f32>(1.0, 0.42, 0.13);

// 0 to 1 for a whole-numbered cell, in integers (ADR 0170).
fn hash(cell: vec2<f32>) -> f32 {
    let at = vec2<i32>(floor(cell + 0.5));
    let n = (u32(at.x) * 1597334677u) ^ (u32(at.y) * 3812015801u);
    let state = n * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return f32(((word >> 22u) ^ word) >> 8u) / 16777215.0;
}

// Smooth noise's slope along x and y, and its value.
fn hills(p: vec2<f32>) -> vec3<f32> {
    let cell = floor(p);
    let f = p - cell;
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let a = hash(cell);
    let b = hash(cell + vec2(1.0, 0.0));
    let c = hash(cell + vec2(0.0, 1.0));
    let d = hash(cell + vec2(1.0, 1.0));
    let k = a - b - c + d;
    return vec3(
        du.x * (b - a + k * u.y),
        du.y * (c - a + k * u.x),
        a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y,
    );
}

// A ring's slope: a crest `wide` across, `radius` from its middle.
fn crest(off: vec2<f32>, radius: f32, wide: f32) -> vec2<f32> {
    let away = max(length(off), 0.001);
    let x = (away - radius) / wide;
    return off / away * (-x * exp(-x * x));
}

// Rings of rain, two layers over one another: each cell drops one at a place
// of its own every turn, wholly inside the cell.
fn rain(p: vec2<f32>, time: f32) -> vec2<f32> {
    var slope = vec2(0.0);
    for (var layer = 0u; layer < 2u; layer += 1u) {
        let shift = f32(layer) * 0.43;
        let q = (p + shift) / 0.86;
        let cell = floor(q);
        let own = hash(cell + vec2(f32(layer) * 911.0, 37.0));
        let turns = time / 0.9 + own;
        let turn = floor(turns);
        let age = turns - turn;
        let seed = cell + vec2(turn * 13.0, turn * 7.0 + f32(layer) * 401.0);
        if hash(seed) >= flood.now.x {
            continue;
        }
        let at = 0.3 + 0.4 * vec2(hash(seed + vec2(51.0, 0.0)), hash(seed + vec2(0.0, 83.0)));
        let off = (q - cell - at) * 0.86;
        let fade = (1.0 - age) * (1.0 - age);
        slope += crest(off, 0.02 + 0.2 * age, 0.018 + 0.012 * age) * fade * 0.55;
    }
    return slope;
}

struct Seen {
    colour: vec3<f32>,
    // Metres along the ground to what it is.
    along: f32,
};

// The fires' light on stone at a place, `y` metres up.
fn warmth(at: vec2<f32>, y: f32) -> vec3<f32> {
    var light = 0.0;
    let fires = u32(flood.counts.y);
    for (var i = 0u; i < fires; i += 1u) {
        let to = flood.fires[i].xyz - vec3(at.x, y, at.y);
        light += 1.0 / (1.0 + 0.3 * dot(to, to));
    }
    return FIRE * 0.42 * light;
}

// The air between: far stone is paler and bluer.
fn hazed(colour: vec3<f32>, far: f32) -> vec3<f32> {
    return mix(SKY_EAST * 0.8, colour, exp(-far * 0.012));
}

// What a ray from the surface at `p` along `way` meets.
fn mirrored(p: vec2<f32>, way: vec3<f32>, spread: f32) -> Seen {
    var seen: Seen;
    let flat = max(length(way.xz), 0.001);
    let go = way.xz / flat;
    let climb = way.y / flat;
    // The walls.
    let east = go.x > 0.0;
    let south = go.y > 0.0;
    let far_x = (select(-flood.glass.z, flood.window.x, east) - p.x) / select(min(go.x, -1e-4), max(go.x, 1e-4), east);
    let far_z = (select(-flood.glass.w, flood.glass.w, south) - p.y) / select(min(go.y, -1e-4), max(go.y, 1e-4), south);
    let ends = max(min(far_x, far_z), 0.0);
    let high = ends * climb;
    let end_wall = far_x < far_z;
    let top = select(select(flood.walls.x, flood.walls.y, south), select(flood.walls.z, flood.walls.w, east), end_wall);

    // The two nearest covers the ray meets, each with how much of the ray
    // it stops: the farther it is, the softer the ripples leave its edges.
    var hit = vec2(ends);
    var stops = vec2(0.0);
    var side = array<vec2<f32>, 2>(vec2(0.0), vec2(0.0));
    let across = vec2(go.y, -go.x);
    let covers = u32(flood.counts.x);
    for (var i = 0u; i < covers; i += 1u) {
        let cover = flood.covers[i];
        let to = cover.xy - p;
        let along = dot(to, go);
        let off = abs(dot(to, across));
        // Half its breadth as seen this way, its corners being east and west.
        let half = cover.z * max(1.1547 * abs(across.x), 0.57735 * abs(across.x) + abs(across.y));
        let soft = 0.03 + 0.028 * max(along, 0.0);
        if along < 0.0 || along > ends + cover.z || off > half + soft {
            continue;
        }
        var enter = -1e4;
        var facing = vec2(0.0);
        for (var k = 0u; k < 3u; k += 1u) {
            let n = select(select(vec2(0.8660254, -0.5), vec2(0.8660254, 0.5), k == 1u), vec2(0.0, 1.0), k == 0u);
            let slant = dot(go, n);
            let rate = select(min(slant, -1e-4), max(slant, 1e-4), slant >= 0.0);
            let begins = dot(to, n) / rate - cover.z / abs(rate);
            if begins > enter {
                enter = begins;
                facing = -n * sign(rate);
            }
        }
        // Past its edge the ray is taken to meet it beside its middle.
        let begins = clamp(enter, 0.0, along);
        let stop = smoothstep(-soft, soft, half - off)
            * (1.0 - smoothstep(-soft, soft, begins * climb - cover.w));
        if stop <= 0.0 {
            continue;
        }
        if begins < hit.x {
            hit = vec2(begins, hit.x);
            stops = vec2(stop, stops.x);
            side[1] = side[0];
            side[0] = facing;
        } else if begins < hit.y {
            hit.y = begins;
            stops.y = stop;
            side[1] = facing;
        }
    }

    seen.along = select(ends, hit.x, stops.x > 0.5);
    let sky = mix(SKY_WEST, SKY_EAST, 0.5 + 0.5 * go.x) * (0.8 + 0.4 * clamp(climb, 0.0, 1.0));
    let line = 0.3 + (spread + 0.012) * ends;
    let over = smoothstep(top - line, top + line, high);
    seen.colour = mix(hazed(STONE * 0.55 + warmth(p + go * ends, high), ends), sky, over);
    if end_wall && east {
        let u = (p.y + go.y * ends - flood.window.y) / flood.glass.x + 0.5;
        let sides = smoothstep(0.0, 0.05, u) * (1.0 - smoothstep(0.95, 1.0, u));
        // Ripples draw a light out toward the eye more than aside: five
        // looks up and down the glass.
        let drawn = 0.10 + 0.0055 * ends;
        let low = (high - 2.5 * drawn - flood.window.z) / flood.glass.y;
        let rise = drawn / flood.glass.y;
        if sides > 0.0 && low < 1.0 && low + 5.0 * rise > 0.0 {
            let texels = f32(textureDimensions(glass_picture).y) / flood.glass.y;
            let level = log2(max(max(spread * (ends + 1.0), drawn * 0.4) * texels, 1.0));
            var glass = vec3(0.0);
            for (var k = 0u; k < 5u; k += 1u) {
                let v = low + (f32(k) + 0.5) * rise;
                let here = smoothstep(-0.004, 0.004, v) * smoothstep(-0.004, 0.004, 1.0 - v);
                glass += textureSampleLevel(glass_picture, glass_sampler, vec2(u, 1.0 - v), level).rgb * here;
            }
            seen.colour += glass * 0.2 * sides * flood.window.w;
        }
    }
    for (var k = 2u; k > 0u; k -= 1u) {
        let far = hit[k - 1u];
        let face = side[k - 1u];
        // Wet stone: its western sides have the paler sky.
        let lit = STONE * (0.65 + 0.55 * max(-face.x, 0.0) + 0.2 * abs(face.y)) + warmth(p + go * far, far * climb);
        seen.colour = mix(seen.colour, hazed(lit, far), stops[k - 1u]);
    }

    // The fires on the covers, drawn out long by the ripples.
    let fires = u32(flood.counts.y);
    for (var i = 0u; i < fires; i += 1u) {
        let to = flood.fires[i].xz - p;
        let along = dot(to, go);
        if along < 0.0 || along > seen.along + 1.2 {
            continue;
        }
        let off = to.x * go.y - to.y * go.x;
        let up = along * climb - flood.fires[i].y;
        seen.colour += FIRE * (1.5 * exp(-off * off * 9.0 - up * up * 1.6) + 0.12 * exp(-off * off * 0.9 - up * up * 0.35));
    }
    return seen;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world.xz;
    let points = flood.counts.zw;
    let at = ((p + flood.glass.zw) * 4.0 + 0.5) / points;
    let deep = textureSampleLevel(depth_picture, depth_sampler, at, 0.0).r * 0.255;
    if deep < 0.0015 {
        discard;
    }
    let time = globals.time;
    let to_eye = view.world_position - in.world;
    let away = length(to_eye);
    let eye = to_eye / away;

    // Small slow ripples; those finer than the screen shows would shimmer.
    let near = 1.0 - smoothstep(12.0, 60.0, away);
    let slow = hills(p * 0.9 + vec2(time * 0.11, -time * 0.07)).xy * 0.9;
    let small = hills(p * 3.7 + vec2(-time * 0.28, time * 0.33)).xy * 3.7;
    var slope = slow * 0.013 + small * 0.0030 * (0.25 + 0.75 * near);
    var stirred = 0.0;

    let rings = min(u32(flood.now.z), RINGS);
    for (var i = 0u; i < rings; i += 1u) {
        let ring = flood.rings[i];
        let off = p - ring.xy;
        if dot(off, off) > 0.55 {
            continue;
        }
        let share = ring.z / RING_SECS;
        let radius = 0.05 + 0.55 * sqrt(share) * (0.6 + 0.4 * share);
        let fade = ring.w * (1.0 - share) * (1.0 - share);
        let made = (crest(off, radius, 0.05) + 0.6 * crest(off, radius * 0.6, 0.04)) * fade;
        slope += made * 0.30;
        stirred += length(made);
    }
    let close = 1.0 - smoothstep(14.0, 25.0, away);
    if flood.now.x > 0.0 && close > 0.0 {
        let drops = rain(p, time) * close;
        slope += drops * 0.14;
        stirred += length(drops) * 0.5;
    }
    if flood.now.y >= 0.0 {
        // Out from the bell, over every pool at once.
        let since = flood.now.y;
        let made = crest(p, 3.2 + 8.0 * since, 0.35 + 0.05 * since) * exp(-since * 0.42);
        slope += made * 0.30;
        stirred += length(made) * 1.6;
    }
    let normal = normalize(vec3(-slope.x, 1.0, -slope.y));

    let facing = clamp(dot(normal, eye), 0.0, 1.0);
    let glancing = 1.0 - facing;
    let mirror = 0.045 + 0.85 * glancing * glancing * glancing;

    var back = reflect(-eye, normal);
    back.y = max(back.y, 0.015);
    // How far the ray spreads a metre: a pixel's width and the ripples'.
    let spread = 0.0016 + 0.004 * near;
    let seen = mirrored(p, back, spread);
    var image = seen.colour;

    // Bodies: no likeness, a faint dark smear below each.
    let go = normalize(back.xz + vec2(1e-5, 0.0));
    let climb = back.y / max(length(back.xz), 0.001);
    var smear = 1.0;
    var under = 1.0;
    let bodies = min(u32(flood.now.w), BODIES);
    for (var i = 0u; i < bodies; i += 1u) {
        let body = flood.bodies[i];
        let to = body.xy - p;
        under *= 1.0 - 0.45 * exp(-dot(to, to) * 7.0);
        let along = dot(to, go);
        if along < 0.0 || along > seen.along {
            continue;
        }
        let off = abs(to.x * go.y - to.y * go.x);
        smear *= 1.0 - 0.6 * (1.0 - smoothstep(0.12, 0.42, off)) * (1.0 - smoothstep(1.3, 2.0, along * climb - body.z));
    }
    image *= smear;

    // The farther a glance runs under the surface, the less it brings back.
    let through = 1.0 - exp(-deep / max(eye.y, 0.12) * 15.0);
    let body = mix(SILT, DEEP, through) * under;
    let sheen = mix(SKY_WEST, SKY_EAST, 0.5) * 0.17 * min(stirred, 1.0);
    var colour = mix(body, image, mirror) + sheen;
    var cover = clamp(max(0.30 + 0.68 * through, mirror), 0.0, 1.0);
    // Its edge on the stone is a wet film.
    let film = smoothstep(0.0015, 0.010, deep);
    colour *= film * cover;
    cover *= film;
    // The mirror adds its light whatever lies below.
    colour += image * mirror * film * (1.0 - cover);

    if fog.mode == 1u {
        colour = linear_fog(fog, vec4(colour / max(cover, 0.01), 1.0), away, vec3(0.0)).rgb * cover;
    } else if fog.mode == 2u {
        colour = exponential_fog(fog, vec4(colour / max(cover, 0.01), 1.0), away, vec3(0.0)).rgb * cover;
    } else if fog.mode == 3u {
        colour = exponential_squared_fog(fog, vec4(colour / max(cover, 0.01), 1.0), away, vec3(0.0)).rgb * cover;
    }
    return vec4(colour, cover);
}
