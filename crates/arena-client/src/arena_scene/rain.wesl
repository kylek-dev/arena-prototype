// Rain (`rain.rs`): thin streaks in a box ahead of the camera, each falling
// through it for ever and coming back elsewhere. Where a streak is depends on
// its number and the clock alone, so it stands still in the world while the
// camera moves. No depth, texture or storage buffer is read: WebGPU and WebGL2
// show the same.
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Rain {
    // The streaks' colour, and how much they cover at most.
    colour: vec4<f32>,
    // The fog's colour and density.
    fog: vec4<f32>,
    // How near the eye they come (m), 1 with the weather reduced, and half
    // the floor with its walls, x and z.
    place: vec4<f32>,
    // The rooms' roof (m).
    roof: vec4<f32>,
    // Each room's min x, min z, max x, max z.
    rooms: array<vec4<f32>, 2>,
};

@group(3) @binding(0) var<uniform> rain: Rain;

struct Vertex {
    // The streak's number.
    @location(0) number: vec3<f32>,
    // Across it, -1 to 1, and from its head to its tail, 0 to 1.
    @location(1) corner: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) corner: vec2<f32>,
    // How much it covers, and how much of it is fog.
    @location(1) look: vec2<f32>,
};

// The box round the view: its side, its height, and how far ahead of the eye
// its middle is (m).
const SIDE: f32 = 40.0;
const HIGH: f32 = 22.0;
const AHEAD: f32 = 14.0;
// Beyond the walls, with the weather reduced: how wide the band is.
const BAND: f32 = 26.0;
// The clock starts again after so long (s): every streak has then come round
// a whole number of times.
const HOUR: f32 = 3600.0;
// Metres to a side for each it falls, and half a streak's width (m).
const SLANT: vec2<f32> = vec2(0.13, 0.05);
const HALF_WIDTH: f32 = 0.009;

// 0 to 1, in whole numbers: steady however long the clock has run.
fn hash(streak: i32, turn: i32, which: i32) -> f32 {
    let n = (u32(streak) * 1597334677u) ^ (u32(turn) * 3812015801u) ^ (u32(which) * 2654435769u);
    let state = n * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return f32(((word >> 22u) ^ word) >> 8u) / 16777215.0;
}

// How far `at` is from the streak from `head` to `tail`.
fn from_streak(at: vec3<f32>, head: vec3<f32>, tail: vec3<f32>) -> f32 {
    let along = tail - head;
    let share = clamp(dot(at - head, along) / dot(along, along), 0.0, 1.0);
    return distance(at, head + along * share);
}

fn under_a_roof(at: vec3<f32>) -> bool {
    var dry = false;
    for (var i = 0; i < 2; i += 1) {
        let room = rain.rooms[i];
        dry = dry || (at.x > room.x - 0.4 && at.z > room.y - 0.4 && at.x < room.z + 0.4 && at.z < room.w + 0.4);
    }
    return dry && at.y < rain.roof.x + 0.5;
}

// A place in the band round the walls, by two shares.
fn beyond(a: f32, b: f32, half_floor: vec2<f32>) -> vec2<f32> {
    let long = 2.0 * (half_floor.x + BAND);
    let short = 2.0 * half_floor.y;
    // Along one side after another: north, south, west, east.
    let way = a * 2.0 * (long + short);
    let out = b * BAND;
    if way < long {
        return vec2(way - 0.5 * long, -half_floor.y - out);
    }
    if way < 2.0 * long {
        return vec2(way - 1.5 * long, half_floor.y + out);
    }
    if way < 2.0 * long + short {
        return vec2(-half_floor.x - out, way - 2.0 * long - 0.5 * short);
    }
    return vec2(half_floor.x + out, way - 2.0 * long - 1.5 * short);
}

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    out.corner = in.corner;
    let reduced = rain.place.y > 0.5;
    let streak = i32(in.number.x + 0.5);
    let eye = view.world_position;
    let ahead = -normalize(view.world_from_view[2].xyz);
    let middle = select(eye + ahead * AHEAD, vec3(0.0, 0.5 * HIGH - 2.0, 0.0), reduced);

    // Down through the box: a new place each time it comes round.
    let speed = 8.5 + 3.0 * hash(streak, 0, 1);
    let turns = round(HOUR * speed / HIGH);
    let fallen = hash(streak, 0, 2) - globals.time * (turns / HOUR) - middle.y / HIGH + 0.5;
    let turn = i32(floor(fallen));
    let height = fract(fallen);
    let a = hash(streak, turn, 3);
    let b = hash(streak, turn, 4);
    var at = vec3(0.0, middle.y + (height - 0.5) * HIGH, 0.0);
    // Falls straight with the weather reduced.
    let slant = select(SLANT, vec2(0.0), reduced);
    var edge = abs(height - 0.5) * 2.0;
    if reduced {
        let place = beyond(a, b, rain.place.zw);
        at.x = place.x;
        at.z = place.y;
    } else {
        let across = fract(vec2(a, b) - (slant * at.y + middle.xz) / SIDE + 0.5) - 0.5;
        at.x = middle.x + across.x * SIDE;
        at.z = middle.z + across.y * SIDE;
        edge = max(edge, max(abs(across.x), abs(across.y)) * 2.0);
    }

    let back = normalize(vec3(-slant.x, 1.0, -slant.y));
    // Those beyond the walls are far off: larger, or they would not be seen.
    let size = select(1.0, 2.5, reduced);
    let tail = at + back * size * (0.5 + 0.4 * hash(streak, 0, 5));
    let near = from_streak(eye, at, tail);
    let away = max(dot(at - eye, ahead), 0.1);
    // Never thinner than a pixel, which would shimmer: fainter instead.
    let pixel = 2.0 * away / (view.viewport.w * view.clip_from_view[1][1]);
    let half_width = max(HALF_WIDTH * size, 0.6 * pixel);
    let to_eye = eye - 0.5 * (at + tail);
    let side = cross(back, to_eye);
    let world = mix(at, tail, in.corner.y) + side / max(length(side), 0.001) * in.corner.x * half_width;

    var cover = rain.colour.a * (0.55 + 0.45 * hash(streak, 0, 6)) * HALF_WIDTH * size / half_width;
    cover *= smoothstep(rain.place.x, rain.place.x + 2.5, near) * (1.0 - smoothstep(0.75, 1.0, edge));
    let gone = rain.fog.a * length(to_eye);
    out.look = vec2(cover, 1.0 - exp(-gone * gone));
    out.clip = view.clip_from_world * vec4(world, 1.0);
    if near <= rain.place.x || cover <= 0.0 || under_a_roof(at) || under_a_roof(tail) {
        // Nowhere: all four corners in one place outside the view.
        out.clip = vec4(2.0, 2.0, 2.0, 1.0);
    }
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let across = 1.0 - in.corner.x * in.corner.x;
    let along = smoothstep(0.0, 0.12, in.corner.y) * (1.0 - smoothstep(0.3, 1.0, in.corner.y));
    let cover = in.look.x * across * along;
    return vec4(mix(rain.colour.rgb, rain.fog.rgb, in.look.y) * cover, cover);
}
