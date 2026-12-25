// The hub's water (ADR 0170 and 0195, `water.rs`): the pools in the
// fountain's basin and bowl, the sheet that spills from one to the other,
// and the spring that falls from the crag into the mist. Drawn from
// numbers alone, with no texture, storage buffer or copy of the scene, so
// WebGPU and WebGL2 show the same. One mesh, one draw; what a vertex
// belongs to is in its `part`. The result is premultiplied: water covers a
// little, its foam covers more, its glints add.
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::{view, globals, lights};
import bevy_pbr::render::mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT;
import bevy_pbr::render::shadows::fetch_directional_shadow;

struct Water {
    // Looking straight down into it, and through much of it.
    shallow: vec4<f32>,
    deep: vec4<f32>,
    // What it mirrors: the sky overhead and near the horizon.
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    foam: vec4<f32>,
};

@group(3) @binding(0) var<uniform> water: Water;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    // Pools: metres round the rim the water falls from, and that sheet's
    // seed. Sheets: metres round the fountain, and how far along
    // the fall in time, 0 to 1 (over 1 on the splash).
    @location(1) flow: vec2<f32>,
    // Pools: 0, the radius where water lands, the stone's radius inside
    // and outside. Sheets: 1, seconds the fall takes, a seed, metres all
    // the way round. Splashes: 2, 0, and the same two. The crag's fall: 3,
    // seconds, a seed, its width; its flow is metres across and the way
    // down in time. Its stream: 4, 0, a seed, its width; its flow is metres
    // across and along.
    @location(2) part: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) local: vec3<f32>,
    @location(2) flow: vec2<f32>,
    @location(3) part: vec4<f32>,
};

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let at = get_world_from_local(in.instance) * vec4(in.position, 1.0);
    out.world = at.xyz;
    out.clip = view.clip_from_world * at;
    out.local = in.position;
    out.flow = in.flow;
    out.part = in.part;
    return out;
}

const TAU: f32 = 6.2831853;

// 0 to 1 for a whole-numbered cell. In integers: one in floats rounds
// differently from call to call once the clock has run for minutes, which
// tore the streams across.
fn hash(cell: vec2<f32>) -> f32 {
    // To the nearest: a number handed on from the vertices comes a hair off.
    let at = vec2<i32>(floor(cell + 0.5));
    let n = (u32(at.x) * 1597334677u) ^ (u32(at.y) * 3812015801u);
    let state = n * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return f32(((word >> 22u) ^ word) >> 8u) / 16777215.0;
}

fn noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(cell), hash(cell + vec2(1.0, 0.0)), u.x),
        mix(hash(cell + vec2(0.0, 1.0)), hash(cell + vec2(1.0, 1.0)), u.x),
        u.y,
    );
}

// Which light the sun is: the brightest. (Bevy lists those that cast
// shadows last; WebGL2 has only the sun.)
fn sun() -> u32 {
    var which = 0u;
    var most = -1.0;
    for (var i = 0u; i < lights.n_directional_lights; i += 1u) {
        let bright = dot(lights.directional_lights[i].color.rgb, vec3(0.2126, 0.7152, 0.0722));
        if bright > most {
            most = bright;
            which = i;
        }
    }
    return which;
}

// How much of the sun reaches a point of the water, 0 to 1: the fountain's
// own stone, the town and the players shade it as they do the paving.
fn sunlit(world: vec3<f32>, normal: vec3<f32>, pixel: vec2<f32>) -> f32 {
    let light = sun();
    if lights.n_directional_lights == 0u
        || (lights.directional_lights[light].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u {
        return 1.0;
    }
    let at = vec4(world, 1.0);
    let depth = dot(
        vec4(
            view.view_from_world[0].z,
            view.view_from_world[1].z,
            view.view_from_world[2].z,
            view.view_from_world[3].z,
        ),
        at,
    );
    return fetch_directional_shadow(light, at, normal, depth, pixel);
}

// One place where a rim lets water over it. Its sheet thickens there, and
// foam and ripples stand under it.
struct Spout {
    // Where on the way round (0 to 1), half its width (m), how much runs
    // (0 for none), and a number of its own (0 to 1).
    turn: f32,
    width: f32,
    flow: f32,
    own: f32,
};

// Spouts on a rim `round` metres about: one a stretch, unevenly set.
fn stretches(round: f32) -> f32 {
    return max(floor(round * 1.7), 3.0);
}

fn spout(which: f32, count: f32, seed: f32) -> Spout {
    let k = which - count * floor(which / count);
    let a = hash(vec2(k, seed));
    let b = hash(vec2(k, seed + 1.0));
    let c = hash(vec2(k, seed + 2.0));
    var s: Spout;
    s.turn = (which + 0.5 + (a - 0.5) * 0.7) / count;
    s.width = 0.17 + 0.20 * b;
    // One in ten runs dry. None stands where the way round closes, so the
    // sheet's pattern has no seam.
    s.flow = step(0.1, c) * (0.65 + 0.35 * b) * step(0.5, k) * step(k, count - 1.5);
    s.own = c;
    return s;
}

// How much falls `turn` of the way round, 0 to 1.
fn pouring(turn: f32, round: f32, seed: f32) -> f32 {
    let count = stretches(round);
    let here = floor(turn * count);
    var most = 0.0;
    for (var i = -1; i <= 1; i += 1) {
        let s = spout(here + f32(i), count, seed);
        let off = (turn - s.turn) * round / s.width;
        most = max(most, s.flow * exp(-off * off * off * off));
    }
    return most;
}

// What the spouts do to the pool they land in.
struct Landing {
    // The surface's slope from their ripples.
    slope: vec2<f32>,
    // Foam: thick right under a spout, thin about it.
    thick: f32,
    thin: f32,
};

fn landing(p: vec2<f32>, land: f32, round: f32, seed: f32, time: f32) -> Landing {
    var out: Landing;
    if land <= 0.0 {
        return out;
    }
    let count = stretches(round);
    let here = floor(fract(atan2(p.y, p.x) / TAU) * count);
    // The ones either side reach here too.
    for (var i = -2; i <= 2; i += 1) {
        let s = spout(here + f32(i), count, seed);
        let angle = s.turn * TAU;
        let axis = vec2(cos(angle), sin(angle));
        let from_spout = p - axis * (land + (s.own - 0.5) * 0.06);
        let along = dot(from_spout, vec2(-axis.y, axis.x)) / (s.width * land * TAU / round + 0.03);
        let across = dot(from_spout, axis) / 0.13;
        let near = along * along + across * across;
        out.thick = max(out.thick, s.flow * exp(-near * 0.9));
        out.thin = max(out.thin, s.flow * exp(-near * 0.16));
        // Rings of its own size and pace, gone within a stride.
        let away = max(length(from_spout), 0.001);
        let size = 21.0 + 13.0 * s.own;
        let wave = cos(away * size - time * (5.5 + 3.0 * s.own) + s.own * 40.0);
        out.slope += from_spout / away * wave * s.flow * 0.17
            * exp(-away * 3.4) * smoothstep(0.03, 0.15, away);
    }
    return out;
}

// Slow chop on the surface (m, about).
fn chop(p: vec2<f32>, time: f32) -> f32 {
    return (noise(p * 3.1 + vec2(time * 0.35, -time * 0.22))
        + 0.5 * noise(p * 7.3 + vec2(-time * 0.55, time * 0.41))) * 0.026;
}

// A net of light on the stone below, 0 to 1.
fn caustics(p: vec2<f32>, time: f32) -> f32 {
    let bend = vec2(noise(p * 1.7 + time * 0.23), noise(p * 1.7 + vec2(7.1, -time * 0.19)));
    let q = p * 2.6 + bend * 2.2;
    let a = abs(noise(q + vec2(time * 0.21, 0.0)) - 0.5);
    let b = abs(noise(q * 1.6 + vec2(3.7, time * 0.27)) - 0.5);
    let net = 1.0 - smoothstep(0.0, 0.14, min(a, b));
    return net * net;
}

// Light the sun throws off a surface facing `normal`.
fn glint(normal: vec3<f32>, eye: vec3<f32>, tight: f32) -> f32 {
    if lights.n_directional_lights == 0u {
        return 0.0;
    }
    let half_way = normalize(lights.directional_lights[sun()].direction_to_light + eye);
    return pow(max(dot(normal, half_way), 0.0), tight);
}

// Flecks of foam, 0 to 1.
fn flecks(p: vec2<f32>) -> f32 {
    return noise(p * 13.0) * 0.55 + noise(p * 31.0) * 0.45;
}

fn pool(in: VertexOutput) -> vec4<f32> {
    let p = in.local.xz;
    let time = globals.time;
    let land = in.part.y;
    let r = length(p);
    let to_eye = view.world_position - in.world;
    let eye = normalize(to_eye);
    // Ripples finer than the screen shows would only shimmer.
    let near = 1.0 - smoothstep(18.0, 55.0, length(to_eye));

    let fall = landing(p, land, in.flow.x, in.flow.y, time);
    let e = 0.02;
    let here = chop(p, time);
    let slope = fall.slope + vec2(
        chop(p + vec2(e, 0.0), time) - here,
        chop(p + vec2(0.0, e), time) - here,
    ) / e;
    let normal = normalize(vec3(-slope.x * near, 1.0, -slope.y * near));

    let lit = sunlit(in.world, vec3(0.0, 1.0, 0.0), in.clip.xy);
    let shade = mix(0.42, 1.0, lit);

    let facing = max(dot(normal, eye), 0.0);
    let mirror = 0.03 + 0.72 * pow(1.0 - facing, 4.0);
    // The farther a glance runs under the surface, the more water it meets.
    let through = clamp(0.30 / max(eye.y, 0.12), 0.0, 1.0);
    var colour = mix(water.shallow.rgb, water.deep.rgb, through);
    colour += water.shallow.rgb * caustics(p - eye.xz * 0.3 + slope * 0.4, time) * 0.75 * (1.0 - through) * near * lit;
    colour *= shade;
    var cover = mix(0.40, 0.84, through);

    let back = reflect(-eye, normal);
    let clouds = noise(back.xz * 2.2 + 3.0);
    let sky = mix(water.horizon.rgb, water.zenith.rgb, smoothstep(0.1, 0.8, back.y) * (0.55 + 0.45 * clouds));
    // Shade dims what it mirrors only a little.
    colour = mix(colour, sky * mix(0.72, 1.0, lit), mirror);
    cover = max(cover, mirror);

    // Foam: churned where the streams land and drifting off from there, a
    // thin line along the stone.
    let out = p / max(r, 0.001);
    // It drifts a hand's breadth, fades and starts again, two sets of it
    // turn about, so it never stretches however long the fountain runs.
    let way = out * sign(r - land) * 0.4;
    let turn = fract(time * 0.4);
    let other = fract(time * 0.4 + 0.5);
    let grain = mix(
        flecks(p - way * turn),
        flecks(p - way * other + 17.3),
        abs(2.0 * turn - 1.0),
    );
    let churn = max(0.72 * fall.thick, 0.40 * fall.thin);
    let lap = 0.05 + 0.025 * sin(time * 1.3 + r * 3.0) + 0.05 * noise(p * 3.0 + time * 0.2);
    let stone = max(
        1.0 - smoothstep(in.part.z, in.part.z + lap, r),
        smoothstep(in.part.w - lap, in.part.w, r),
    );
    let foam = clamp(
        smoothstep(1.0 - churn, 1.35 - churn * 0.7, grain + 0.26) * 0.78
            + stone * (0.18 + 0.32 * smoothstep(0.35, 0.7, grain)),
        0.0, 0.9,
    );
    colour = mix(colour, water.foam.rgb * mix(0.55, 1.0, lit), foam);
    cover = mix(cover, 0.95, foam);

    let spark = glint(normal, eye, 420.0) * 2.2 + glint(normal, eye, 60.0) * 0.12;
    return vec4(colour * cover + water.foam.rgb * spark * lit * (1.0 - foam), cover);
}

// Away from the fountain's middle.
fn outward(in: VertexOutput) -> vec3<f32> {
    return normalize(vec3(in.local.x, 0.0, in.local.z));
}

// A thin sheet falling, torn into streams as it speeds up.
fn sheet(in: VertexOutput) -> vec4<f32> {
    let round = in.flow.x;
    let fallen = in.flow.y;
    let seed = in.part.z;
    // Along the fall in seconds, so everything in it speeds up as it drops.
    let run = fallen * in.part.y - globals.time;
    let sway = 0.05 * sin(globals.time * 1.1 + round * 2.0) * fallen;
    let across = round + sway;
    let spouts = pouring(clamp(across / in.part.w, 0.0, 0.9999), in.part.w, seed);
    let strands = noise(vec2(across * 17.0, run * 5.0 + seed));
    let fine = noise(vec2(across * 46.0, run * 9.0 + seed * 3.0));
    let body = strands * 0.62 + fine * 0.38;
    // Whole at the lip, in ribbons by the end.
    let torn = mix(0.18, 0.50, fallen);
    var cover = smoothstep(torn, torn + 0.34, body) * spouts;
    cover = max(cover, spouts * 0.34 * (1.0 - fallen));
    cover *= smoothstep(0.0, 0.10, fallen) * 0.65 + 0.25;
    // Lost in its own splash.
    cover *= 1.0 - 0.75 * smoothstep(0.90, 1.0, fallen);

    let white = smoothstep(0.45, 0.85, body) * 0.75 + 0.25 * fallen;
    let clear = mix(water.horizon.rgb, water.zenith.rgb, 0.45);
    let colour = mix(clear, water.foam.rgb, white);
    let spark = smoothstep(0.80, 0.95, body) * spouts * 0.35;
    let lit = sunlit(in.world, outward(in), in.clip.xy);
    return vec4((colour * mix(0.55, 1.0, lit) + water.foam.rgb * spark * lit) * cover, cover);
}

// Drops thrown up where a sheet lands.
fn splash(in: VertexOutput) -> vec4<f32> {
    let round = in.flow.x;
    let up = in.flow.y;
    let seed = in.part.z;
    let spouts = pouring(clamp(round / in.part.w, 0.0, 0.9999), in.part.w, seed);
    let leap = noise(vec2(round * 6.0, globals.time * 3.1 + seed));
    let drops = noise(vec2(round * 24.0, up * 5.0 - globals.time * 4.2 + seed));
    let cover = smoothstep(0.42, 0.72, drops) * (1.0 - smoothstep(0.0, 0.35 + 0.6 * leap, up))
        * smoothstep(0.0, 0.2, up) * spouts * 0.75;
    let lit = sunlit(in.world, outward(in), in.clip.xy);
    return vec4(water.foam.rgb * mix(0.55, 1.0, lit) * cover, cover);
}

// The spring running to its lip: dark, quick, streaked along its way.
fn stream(in: VertexOutput) -> vec4<f32> {
    let across = in.flow.x;
    let run = in.flow.y - globals.time * 1.5;
    let eye = normalize(view.world_position - in.world);
    let streaks = noise(vec2(across * 5.0, run * 0.9 + in.part.z));
    let fine = noise(vec2(across * 15.0, run * 2.6 + in.part.z * 3.0));
    let edge = min(across, in.part.w - across);
    let foam = smoothstep(0.62, 0.9, streaks * 0.6 + fine * 0.4 + 0.25 * (1.0 - smoothstep(0.0, 0.35, edge)));
    let mirror = 0.05 + 0.5 * pow(1.0 - max(eye.y, 0.0), 4.0);
    let lit = mix(0.5, 1.0, sunlit(in.world, vec3(0.0, 1.0, 0.0), in.clip.xy));
    let colour = mix(mix(water.deep.rgb, water.horizon.rgb, mirror), water.foam.rgb, foam * 0.7) * lit;
    return vec4(colour * 0.92, 0.92);
}

// A veil of the crag's fall: whole at the lip, torn to spray, lost in mist.
fn cataract(in: VertexOutput) -> vec4<f32> {
    let across = in.flow.x;
    let fallen = in.flow.y;
    let run = fallen * in.part.y - globals.time;
    let seed = in.part.z;
    let sway = 0.12 * sin(globals.time * 0.7 + fallen * 5.0 + seed) * fallen;
    let ropes = noise(vec2((across + sway) * 2.6, run * 1.3 + seed));
    let strands = noise(vec2((across + sway) * 9.0, run * 3.2 + seed));
    let fine = noise(vec2(across * 27.0, run * 7.0 + seed * 3.0));
    let body = ropes * 0.45 + strands * 0.35 + fine * 0.2;
    let edge = min(across, in.part.w - across);
    let ragged = smoothstep(0.0, 0.25 + 0.6 * fallen, edge - 0.3 * fallen * ropes);
    let torn = mix(0.10, 0.42, fallen);
    var cover = smoothstep(torn, torn + 0.4, body) * ragged * 0.8;
    cover *= 1.0 - smoothstep(0.45, 0.98, fallen);
    let lit = mix(0.45, 1.0, sunlit(in.world, vec3(0.0, 0.0, 1.0), in.clip.xy));
    let colour = mix(water.zenith.rgb, water.foam.rgb, smoothstep(0.35, 0.8, body)) * lit;
    return vec4(colour * cover, cover);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if in.part.x < 0.5 {
        return pool(in);
    }
    if in.part.x < 1.5 {
        return sheet(in);
    }
    if in.part.x < 2.5 {
        return splash(in);
    }
    if in.part.x < 3.5 {
        return cataract(in);
    }
    return stream(in);
}
