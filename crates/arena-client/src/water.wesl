// The hub fountain's water (ADR 0170, `water.rs`): the pools in its basin
// and two bowls, and the sheets that spill from one to the next. Drawn from
// numbers alone, with no texture, storage buffer or copy of the scene, so
// WebGPU and WebGL2 show the same. One mesh, one draw; what a vertex
// belongs to is in its `part`. The result is premultiplied: water covers a
// little, its foam covers more, its glints add.
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::{view, globals, lights};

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
    // the way round. Splashes: 2, 0, and the same two.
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
    let at = vec2<i32>(cell);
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

// How high the surface stands (m, about) at `p`: rings running out from
// where water lands, over slow chop.
fn swell(p: vec2<f32>, land: f32, time: f32) -> f32 {
    let r = length(p);
    let away = abs(r - land);
    let wobble = noise(p * 2.3 + vec2(0.0, time * 0.3)) * 2.4;
    let rings = sin(away * 26.0 - time * 7.5 + wobble) * exp(-away * 2.4);
    let chop = noise(p * 3.1 + vec2(time * 0.35, -time * 0.22))
        + 0.5 * noise(p * 7.3 + vec2(-time * 0.55, time * 0.41));
    return rings * 0.011 + chop * 0.026;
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
    // The sun casts shadows, so it comes first; WebGL2 has no other.
    let half_way = normalize(lights.directional_lights[0].direction_to_light + eye);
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

    let e = 0.02;
    let here = swell(p, land, time);
    let slope = vec2(
        swell(p + vec2(e, 0.0), land, time) - here,
        swell(p + vec2(0.0, e), land, time) - here,
    ) / e;
    let normal = normalize(vec3(-slope.x * near, 1.0, -slope.y * near));

    let facing = max(dot(normal, eye), 0.0);
    let mirror = 0.03 + 0.72 * pow(1.0 - facing, 4.0);
    // The farther a glance runs under the surface, the more water it meets.
    let through = clamp(0.30 / max(eye.y, 0.12), 0.0, 1.0);
    var colour = mix(water.shallow.rgb, water.deep.rgb, through);
    colour += water.shallow.rgb * caustics(p - eye.xz * 0.3 + slope * 0.4, time) * 0.75 * (1.0 - through) * near;
    var cover = mix(0.40, 0.84, through);

    let back = reflect(-eye, normal);
    let clouds = noise(back.xz * 2.2 + 3.0);
    let sky = mix(water.horizon.rgb, water.zenith.rgb, smoothstep(0.1, 0.8, back.y) * (0.55 + 0.45 * clouds));
    colour = mix(colour, sky, mirror);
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
    var churn = 0.0;
    if land > 0.0 {
        // Measured round the rim it fell from, as the sheet is.
        let round = fract(atan2(p.y, p.x) / TAU) * in.flow.x;
        let falls = spout(round, vec4(0.0, 0.0, in.flow.y, in.flow.x));
        let off = r - land;
        churn = 0.45 * falls * exp(-off * off * 90.0) + (0.12 + 0.28 * falls) * exp(-off * off * 14.0);
    }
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
    colour = mix(colour, water.foam.rgb, foam);
    cover = mix(cover, 0.95, foam);

    let spark = glint(normal, eye, 420.0) * 2.2 + glint(normal, eye, 60.0) * 0.12;
    return vec4(colour * cover + water.foam.rgb * spark * (1.0 - foam), cover);
}

// Where the rim lets more over it, 0 to 1; this holds still. Nothing falls
// where the way round (`part.w` m) closes, so no seam shows.
fn spout(round: f32, part: vec4<f32>) -> f32 {
    let from_seam = min(round, part.w - round);
    return smoothstep(0.24, 0.58, noise(vec2(round * 2.3, part.z)))
        * smoothstep(0.05, 0.30, from_seam);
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
    let spouts = spout(across, in.part);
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
    return vec4(colour * cover + water.foam.rgb * spark * cover, cover);
}

// Drops thrown up where a sheet lands.
fn splash(in: VertexOutput) -> vec4<f32> {
    let round = in.flow.x;
    let up = in.flow.y;
    let seed = in.part.z;
    let spouts = spout(round, in.part);
    let leap = noise(vec2(round * 6.0, globals.time * 3.1 + seed));
    let drops = noise(vec2(round * 24.0, up * 5.0 - globals.time * 4.2 + seed));
    let cover = smoothstep(0.42, 0.72, drops) * (1.0 - smoothstep(0.0, 0.35 + 0.6 * leap, up)) * spouts * 0.75;
    return vec4(water.foam.rgb * cover, cover);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if in.part.x < 0.5 {
        return pool(in);
    }
    if in.part.x < 1.5 {
        return sheet(in);
    }
    return splash(in);
}
