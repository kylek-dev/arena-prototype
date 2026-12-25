// Shafts of low sun (ADR 0195, `haze.rs`): each a ribbon along the light,
// turned to the camera about its own axis. It only adds light, has no edge
// anywhere, and goes as the camera comes near it or looks along it.
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Shafts {
    light: vec4<f32>,
    way: vec4<f32>,
};

@group(3) @binding(0) var<uniform> shafts: Shafts;

struct Vertex {
    // Where the shaft starts.
    @location(0) start: vec3<f32>,
    // Which side, -1 or 1, and how far along, 0 or 1.
    @location(1) corner: vec2<f32>,
    // Half its width, its reach (m), its share of the light, a seed.
    @location(2) numbers: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) at: vec2<f32>,
    @location(2) numbers: vec4<f32>,
};

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let way = shafts.way.xyz;
    let middle = in.start + way * in.corner.y * in.numbers.y;
    let side = cross(way, view.world_position - middle);
    let across = side / max(length(side), 0.001);
    // It spreads a little on its way.
    let half_width = in.numbers.x * (1.5 + 0.5 * in.corner.y);
    out.world = middle + across * in.corner.x * half_width;
    out.clip = view.clip_from_world * vec4(out.world, 1.0);
    out.at = in.corner;
    out.numbers = in.numbers;
    return out;
}

fn hash(cell: vec2<f32>) -> f32 {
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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let half_width = in.numbers.x;
    let along = in.at.y * in.numbers.y;
    let seed = in.numbers.w;
    let to_eye = view.world_position - in.world;
    let away = length(to_eye);
    let eye = to_eye / max(away, 0.001);

    let off = in.at.x * 2.1;
    let edge = exp(-off * off) * (1.0 - smoothstep(0.75, 1.0, abs(in.at.x)));
    let ends = smoothstep(0.0, 0.14, in.at.y) * (1.0 - smoothstep(0.45, 1.0, in.at.y));

    // Streaks along it, and dust turning over in it, both slow.
    let across = in.at.x * half_width;
    let time = globals.time;
    let streaks = noise(vec2(across * 2.6 + seed, along * 0.10 + time * 0.03));
    let dust = noise(vec2(across * 1.1 - time * 0.05, along * 0.7 + time * 0.09 + seed));
    let body = 0.35 + 0.75 * streaks * (0.55 + 0.45 * dust);

    // Gone before the camera is in it, and where it is seen end on.
    let near = smoothstep(1.5, 7.0, away);
    let turned = smoothstep(0.12, 0.5, length(cross(shafts.way.xyz, eye)));
    // Dust throws light on ahead, so it shows most toward the sun.
    let ahead = 0.45 + 0.55 * pow(max(dot(shafts.way.xyz, eye), 0.0), 2.0);

    let light = edge * ends * body * near * turned * ahead * in.numbers.z;
    return vec4(shafts.light.rgb * light, 0.0);
}
