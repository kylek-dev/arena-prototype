// Pale Procession: dead fire on the blade's edges (ADR 0200, `fringe.rs`), in
// a few tall, soft tongues that rise along them to the point. Its painting
// (scripts/vfx/pale_procession_pack.py) is noise that goes round both ways:
// R large, G small.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::globals};

struct Fringe {
    // How bright, how far it reaches.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> fringe: Fringe;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

// How far the painting goes along the edge (the coat's `long`) and how far it
// is from one tongue to the next, in blade widths.
const LONG: f32 = 5.0;
const EVERY: f32 = 1.05;

fn chance(x: f32) -> f32 {
    return fract(sin(x * 12.9898 + 4.1) * 43758.547);
}

// The painting is held at its ends: there and back again shows no seam.
fn round_trip(x: f32) -> f32 {
    return abs(fract(x * 0.5) * 2.0 - 1.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.uv) * 0.6;
    let dy = dpdy(in.uv) * 0.6;
    let t = globals.time;
    // How high over the edge, in blade widths.
    let high = abs(in.uv_b.y);
    let rough = sqrt(textureSampleGrad(art, art_sampler, vec2<f32>(in.uv.x * 0.6 - t * 0.02, round_trip(high * 0.5 - t * 0.42)), dx, dy).rg);
    // How high the sheet stands here: no tongue is taller, so none is cut.
    let sheet = high / max(1.0 - in.uv.y, 0.02);
    // They rise along the edge toward the point, close to it, and sway.
    let along = in.uv.x * LONG - high * (1.7 + 0.5 * high) + (rough.x - 0.65) * 0.7 * high + (rough.y - 0.65) * 0.25 * high;
    var body = 0.0;
    var heart = 0.0;
    for (var k = -1; k <= 1; k++) {
        let cell = floor(along / EVERY) + f32(k);
        let own = chance(cell);
        // Not in every place one, and no two as tall.
        let there = smoothstep(0.42, 0.5, chance(cell + 31.0));
        let tall = min((0.5 + 0.8 * own) * (0.82 + 0.18 * sin(t * (2.1 + own) + own * 40.0)), max(sheet, 0.05) * 0.96);
        let y = clamp(high / tall, 0.0, 1.0);
        let middle = (cell + 0.35 + 0.3 * chance(cell + 17.0)) * EVERY + 0.1 * y * sin(t * 2.7 + own * 60.0 - high * 5.0);
        // A broad foot on the edge, drawn out to a soft point.
        let wide = (0.34 + 0.2 * chance(cell + 53.0)) * pow(1.0 - y, 0.85) + 1e-3;
        // Eaten from its sides by the noise: it licks, it has no outline.
        let inside = clamp(1.0 - abs(along - middle) / wide, 0.0, 1.0) * there;
        let eaten = (inside - max(0.75 - rough.x * 0.6 - rough.y * 0.35, 0.03) * (0.35 + 0.9 * y)) * smoothstep(0.0, 0.12, inside) * smoothstep(0.95, 0.5, y);
        body = max(body, smoothstep(0.0, 0.5, eaten) * (1.0 - 0.7 * y));
        heart = max(heart, smoothstep(0.25, 0.85, eaten) * (1.0 - y) * (1.0 - y));
    }
    // The sheet's own end is never seen.
    let here = in.uv_b.x * smoothstep(0.0, 0.3, in.uv.y);
    let light = (vec3<f32>(0.13, 0.46, 0.22) * body + vec3<f32>(0.62, 0.95, 0.66) * heart) * fringe.look.x;
    return vec4<f32>(light, 0.35 * body) * here;
}
