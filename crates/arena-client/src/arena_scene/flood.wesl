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
const RING_SECS: f32 = 1.2;
const THROWN: f32 = 0.48;
// The water is drawn over whatever stands up to this much above it (m), so
// that its edge runs across the slabs and not along them.
const OVER: f32 = 0.066;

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
    // Its depth alone is that of a level a little higher, on the same ray.
    let to_eye = view.world_position - at.xyz;
    let share = min(OVER / max(to_eye.y, 0.2), 0.9);
    let raised = view.clip_from_world * vec4(at.xyz + to_eye * share, 1.0);
    out.clip.z = raised.z / raised.w * out.clip.w;
    return out;
}

// Linear colours. No teal: that is an ally's.
const DEEP = vec3<f32>(0.0230, 0.0290, 0.0400);
const SILT = vec3<f32>(0.0560, 0.0540, 0.0500);
const STONE = vec3<f32>(0.1150, 0.1280, 0.1600);
const SKY_WEST = vec3<f32>(0.105, 0.125, 0.155);
const SKY_EAST = vec3<f32>(0.065, 0.080, 0.110);
const CLOUD = vec3<f32>(0.040, 0.050, 0.070);
const BREAK: f32 = 2.4;
// The window's light where it is only a gleam.
const MOON = vec3<f32>(0.46, 0.58, 0.88);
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

// The drops a foot throws up from the water: a handful, each its own size,
// way and time, all down again within `THROWN` seconds.
fn drops(ring: vec4<f32>, off: vec2<f32>, to_eye: vec3<f32>, away: f32) -> f32 {
    var seen = 0.0;
    let seed = floor(ring.xy * 41.0);
    // Something in the air is seen against the water beyond it.
    let beyond = -to_eye.xz / max(to_eye.y, 0.3);
    let some = 9u + u32(13.0 * flood.now.x);
    for (var i = 0u; i < some; i += 1u) {
        let own = hash(seed + vec2(f32(i) * 17.0, f32(i) * 5.0));
        let one = fract(own * 37.0);
        let two = fract(own * 911.0);
        let three = fract(own * 5413.0);
        let flown = (ring.z - 0.11 * three) / (0.17 + 0.20 * one);
        if flown <= 0.0 || flown >= 1.0 {
            continue;
        }
        let turn = 6.2831853 * own;
        let aim = vec2(cos(turn), sin(turn));
        let rise = (0.10 + 0.34 * one * two) * 4.0 * flown * (1.0 - flown);
        let at = aim * (0.02 + 0.13 * three + (0.08 + 0.40 * two * two) * flown) + beyond * rise;
        // Drawn out the way it flies, and never finer than the screen shows.
        let from_it = off - at;
        let size = max(0.005 + 0.013 * three * three, away * 0.0011);
        let long = dot(from_it, aim) / (1.0 + 0.6 * one);
        let broad = from_it.x * aim.y - from_it.y * aim.x;
        let far = length(vec2(long, broad));
        seen += smoothstep(size * 1.25, size * 0.5, far) * (0.45 + 0.75 * two) * (1.0 - flown * flown * flown);
    }
    return seen;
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

// The sky the water gives back: dark cloud with pale breaks. They drift
// over the floor as one walks, more than a far sky's would.
fn sky_of(p: vec2<f32>, way: vec3<f32>) -> vec3<f32> {
    let q = way.xz / (way.y + 0.3) * 1.5 + p * 0.045 + vec2(globals.time * 0.012, 0.0);
    let cloud = 0.64 * hills(q * 1.1 + 7.0).z + 0.36 * hills(vec2(q.x + 0.6 * q.y, q.y - 0.6 * q.x) * 2.6).z;
    let breaks = smoothstep(0.44, 0.74, cloud);
    return mix(CLOUD, mix(SKY_WEST, SKY_EAST, 0.5 + 0.5 * way.x) * BREAK, breaks);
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
    var side = array<vec3<f32>, 2>(vec3(0.0), vec3(0.0));
    let across = vec2(go.y, -go.x);
    let covers = u32(flood.counts.x);
    for (var i = 0u; i < covers; i += 1u) {
        let cover = flood.covers[i];
        let to = cover.xy - p;
        let along = dot(to, go);
        let off = abs(dot(to, across));
        // Half its breadth as seen this way, its corners being east and west.
        let half = cover.z * max(1.1547 * abs(across.x), 0.57735 * abs(across.x) + abs(across.y));
        let soft = 0.05 + 0.05 * max(along, 0.0);
        if along < 0.0 || along > ends + cover.z || off > half + soft {
            continue;
        }
        var enter = -1e4;
        for (var k = 0u; k < 3u; k += 1u) {
            let n = select(select(vec2(0.8660254, -0.5), vec2(0.8660254, 0.5), k == 1u), vec2(0.0, 1.0), k == 0u);
            let slant = dot(go, n);
            let rate = select(min(slant, -1e-4), max(slant, 1e-4), slant >= 0.0);
            let begins = dot(to, n) / rate - cover.z / abs(rate);
            enter = max(enter, begins);
        }
        // Past its edge the ray is taken to meet it beside its middle.
        let begins = clamp(enter, 0.0, along);
        let stop = smoothstep(-soft, soft, half - off)
            * (1.0 - smoothstep(-soft, soft, begins * climb - cover.w));
        if stop <= 0.0 {
            continue;
        }
        // Its shafts taken as round, so no edge between two faces shows.
        let round = clamp(dot(to, across) / -half, -1.0, 1.0);
        let facing = vec3(across * round - go * sqrt(1.0 - round * round), 0.86 + 0.14 * cos(round * 11.0) * exp(-0.09 * along));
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
    let line = 0.3 + (spread + 0.012) * ends;
    let over = smoothstep(top - line, top + line, high);
    var sky = vec3(0.0);
    if over > 0.0 && stops.x < 1.0 {
        sky = sky_of(p, way);
    }
    // Piers and the arches between them, a dado under a string course.
    let along_wall = select(p.x + go.x * ends, p.y + go.y * ends, end_wall);
    let bay = 0.5 + 0.5 * cos(along_wall * 0.7);
    let pier = bay * bay;
    let course = exp(-(high - 3.2) * (high - 3.2) * 5.0);
    let relief = 0.40 + 0.40 * pier + 0.25 * course + 0.22 * smoothstep(5.0, 12.0, high);
    seen.colour = mix(hazed(STONE * relief + warmth(p + go * ends, high), ends), sky, over);
    if east {
        // The window's light runs on toward the eye beyond its likeness, a
        // broken streak, and fades.
        let across = (p.y + go.y * far_x - flood.window.y) / flood.glass.x;
        let up = far_x * climb;
        let past = max(up - flood.window.z - flood.glass.y, 0.0) / flood.glass.y + max(flood.window.z - up, 0.0) / flood.window.z * 0.6;
        seen.colour += MOON * 0.42 * exp(-across * across * 5.0 - past * 1.1);
    }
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
            // Its foot is frayed by the ripples, not cut.
            let fray = 0.16 * (hills(vec2(p.x * 1.3, p.y * 0.8) + globals.time * 0.2).z - 0.5);
            for (var k = 0u; k < 3u; k += 1u) {
                let v = low + (f32(k) + 0.5) * rise * 1.6667;
                let here = smoothstep(-0.02, 0.10, v + fray) * smoothstep(-0.004, 0.004, 1.0 - v);
                glass += textureSampleLevel(glass_picture, glass_sampler, vec2(u, 1.0 - v), level).rgb * here;
            }
            seen.colour += glass * 0.3333 * sides * flood.window.w;
        }
    }
    for (var k = 2u; k > 0u; k -= 1u) {
        let far = hit[k - 1u];
        let face = side[k - 1u];
        // Wet stone: its western sides have the paler sky.
        let lit = STONE * (0.50 + 0.65 * max(-face.x, 0.0) + 0.15 * abs(face.y)) * face.z + warmth(p + go * far, far * climb);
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
    // Metres into the water from its shore, which wanders over the stones.
    let at = ((p + flood.glass.zw) * 4.0 + 0.5) / points;
    let level = textureSampleLevel(depth_picture, depth_sampler, at, 0.0).r * 3.0 - 1.0;
    if level < -0.95 {
        discard;
    }
    // Farther in than it reaches there is nothing for it to change.
    var ragged = 0.0;
    var frayed = 0.0;
    if level < 1.35 {
        ragged = hills(p * 0.62 + 31.0).z - 0.5;
        frayed = hills(vec2(p.x + 0.7 * p.y, p.y - 0.7 * p.x) * 2.1).z - 0.5;
    }
    // Less of it on the dry side, where it would leave spots by themselves.
    let shore = level + (1.05 * ragged + 0.40 * frayed) * smoothstep(-0.85, 0.05, level);
    // Stone soaked beyond the edge, here a hand's breadth, there a step.
    let soaked = 0.26 + 0.22 * (frayed - ragged);
    if shore < -soaked {
        discard;
    }
    let time = globals.time;
    let to_eye = view.world_position - in.world;
    let away = length(to_eye);
    let eye = to_eye / away;

    // Ripples of three sizes, each its own way; those finer than the screen
    // shows would shimmer.
    let near = 1.0 - smoothstep(9.0, 34.0, away);
    let broad = hills(p * 0.62 + vec2(time * 0.13, -time * 0.08)).xy * 0.62;
    let turned = hills(vec2(0.8 * p.x + 0.6 * p.y, 0.8 * p.y - 0.6 * p.x) * 1.9 + vec2(-time * 0.30, time * 0.12)).xy * 1.9;
    let small = hills(vec2(0.4 * p.x - 0.917 * p.y, 0.4 * p.y + 0.917 * p.x) * 4.7 + vec2(time * 0.42, time * 0.37)).xy * 4.7;
    var slope = broad * 0.072
        + vec2(0.8 * turned.x - 0.6 * turned.y, 0.6 * turned.x + 0.8 * turned.y) * 0.026 * (0.4 + 0.6 * near)
        + vec2(0.4 * small.x + 0.917 * small.y, 0.4 * small.y - 0.917 * small.x) * 0.0095 * near;

    // Water thins to nothing at its edge, and lies still there.
    slope *= smoothstep(-0.05, 0.35, shore);
    var stirred = 0.0;
    var splash = 0.0;

    let rings = min(u32(flood.now.z), RINGS);
    for (var i = 0u; i < rings; i += 1u) {
        let ring = flood.rings[i];
        let off = p - ring.xy;
        let apart = length(off);
        if apart > 0.95 {
            continue;
        }
        let share = ring.z / RING_SECS;
        let radius = 0.06 + 0.70 * sqrt(share) * (0.6 + 0.4 * share);
        let fade = ring.w * (1.0 - share);
        let made = (crest(off, radius, 0.060) + 0.7 * crest(off, radius * 0.58, 0.045)) * fade;
        slope += made * 0.95;
        stirred += length(made);
        if ring.z < THROWN {
            splash += drops(ring, off, to_eye, away);
        }
    }
    let close = 1.0 - smoothstep(14.0, 25.0, away);
    if flood.now.x > 0.0 && close > 0.0 && shore > 0.05 {
        let fallen = rain(p, time) * close;
        slope += fallen * 0.42;
        stirred += length(fallen) * 0.5;
    }
    if flood.now.y >= 0.0 {
        // Out from the bell, over every pool at once.
        let since = flood.now.y;
        let made = crest(p, 3.2 + 8.0 * since, 0.35 + 0.05 * since) * exp(-since * 0.42);
        slope += made * 0.30;
        stirred += length(made) * 1.6;
    }
    let normal = normalize(vec3(-slope.x, 1.0, -slope.y));

    // More of a mirror than water is: the game looks down on it steeply.
    let glancing = 1.0 - clamp(dot(normal, eye), 0.0, 1.0);
    let mirror = 0.34 + 0.56 * glancing * glancing;

    var back = reflect(-eye, normal);
    back.y = max(back.y, 0.015);
    // How far the ray spreads a metre: a pixel's width and the ripples'.
    let spread = 0.0016 + 0.004 * near;
    let seen = mirrored(p, back, spread);
    var image = seen.colour;

    // Bodies: a soft dark shape standing on its head below each.
    let go = normalize(back.xz + vec2(1e-5, 0.0));
    let climb = back.y / max(length(back.xz), 0.001);
    var under = 1.0;
    let bodies = min(u32(flood.now.w), BODIES);
    for (var i = 0u; i < bodies; i += 1u) {
        let body = flood.bodies[i];
        let to = body.xy - p;
        under *= 1.0 - 0.4 * exp(-dot(to, to) * 9.0);
        let along = dot(to, go);
        if along < -0.2 || along > seen.along {
            continue;
        }
        // How far up it the ray passes: legs, trunk and shoulders, head.
        let up = max(along, 0.0) * climb / body.w;
        let wide = mix(0.15, 0.27, smoothstep(0.34, 0.60, up)) - 0.15 * smoothstep(0.80, 0.88, up);
        let off = abs(to.x * go.y - to.y * go.x);
        let there = (1.0 - smoothstep(wide - 0.05, wide + 0.07, off)) * (1.0 - smoothstep(0.96, 1.06, up));
        image = mix(image, vec3(0.010, 0.012, 0.017), 0.88 * there);
    }

    // Glints: where the water leans so that it gives back the brightest of
    // the sky, the far side of a ripple dark against it.
    let ahead = normalize(to_eye.xz + vec2(1e-5, 0.0));
    let lean = -dot(slope, ahead);
    let bright = smoothstep(0.070, 0.15, lean);
    let dull = smoothstep(0.03, 0.20, -lean);
    // Over dark stone the ripples keep a faint sheen of the window's light.
    image += MOON * 0.05 * smoothstep(-0.02, 0.10, lean);
    image = image * (1.0 - 0.55 * dull)
        + (MOON * 0.16 + image * 0.8) * bright * (0.25 + 0.75 * near);

    // One film from the dry stone into the water: soaked and dark first, then
    // the stone below fades within a long step, from however low it is seen.
    let wet = smoothstep(-soaked, 0.06, shore) * smoothstep(-0.95, -0.75, level);
    let film = smoothstep(-0.015, 0.045, shore);
    let shallow = max(shore, 0.0);
    let through = (1.0 - exp(-shallow * shallow * 4.2)) * film;
    let body = mix(SILT * 0.5, DEEP, through) * under;
    let sheen = mix(SKY_WEST, SKY_EAST, 0.5) * 0.10 * min(stirred, 1.0);
    // A thin film holds the broad pale sky more than any one thing in it.
    let gloss = 0.16 + 0.26 * glancing * glancing;
    image = mix(mix(SKY_WEST, SKY_EAST, 0.5) * 2.1 * (0.75 + 0.8 * frayed), image, 0.35 + 0.65 * through);
    let mirrors = mix(gloss * wet, mirror * (0.6 + 0.4 * through), film);
    let stain = mix(0.36 * wet, 1.0, through);
    let cover = stain + (1.0 - stain) * mirrors;
    var colour = mix(vec3(0.010, 0.011, 0.014), body, film) * stain * (1.0 - mirrors)
        + image * mirrors + (sheen + MOON * 0.80 * splash) * film;

    if fog.mode == 1u {
        colour = linear_fog(fog, vec4(colour / max(cover, 0.01), 1.0), away, vec3(0.0)).rgb * cover;
    } else if fog.mode == 2u {
        colour = exponential_fog(fog, vec4(colour / max(cover, 0.01), 1.0), away, vec3(0.0)).rgb * cover;
    } else if fog.mode == 3u {
        colour = exponential_squared_fog(fog, vec4(colour / max(cover, 0.01), 1.0), away, vec3(0.0)).rgb * cover;
    }
    return vec4(colour, cover);
}
