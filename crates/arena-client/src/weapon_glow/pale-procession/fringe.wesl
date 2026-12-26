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
const EVERY: f32 = 1.15;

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
    let along = in.uv.x * LONG - high * (1.7 + 0.5 * high) + (rough.x - 0.65) * 0.42 * high + (rough.y - 0.65) * 0.12 * high;
    var body = 0.0;
    var core = 0.0;
    for (var k = -1; k <= 1; k++) {
        let cell = floor(along / EVERY) + f32(k);
        let own = chance(cell);
        // In few places one, at no even step, and most of them low.
        let there = step(0.57, chance(cell + 31.0));
        let tall = min((0.28 + 1.15 * own * own) * (0.82 + 0.18 * sin(t * (2.1 + own) + own * 40.0)), max(sheet, 0.05) * 0.96);
        let y = clamp(high / tall, 0.0, 1.0);
        let middle = (cell + 0.1 + 0.8 * chance(cell + 17.0)) * EVERY + 0.12 * y * sin(t * 2.7 + own * 60.0 - high * 5.0);
        // A broad foot on the edge, drawn out to a soft point.
        let wide = (0.3 + 0.3 * chance(cell + 53.0)) * pow(1.0 - y, 0.8) + 1e-3;
        let inside = clamp(1.0 - abs(along - middle) / wide, 0.0, 1.0) * there;
        // Thin at its sides and end, deep in its middle; the noise only stirs
        // it, or its edges are torn paper.
        let deep = inside * (0.72 + 0.5 * (rough.x - 0.5) + 0.25 * (rough.y - 0.5));
        body = max(body, smoothstep(0.02, 0.7, deep) * pow(1.0 - y, 1.1));
        core = max(core, smoothstep(0.3, 0.85, deep) * pow(1.0 - y, 1.6));
    }
    // The sheet's own end is never seen.
    let here = in.uv_b.x * smoothstep(0.0, 0.3, in.uv.y);
    // Dark and thin outside, green within, pale at the heart by the bone.
    let light = (vec3<f32>(0.05, 0.24, 0.12) * body + vec3<f32>(0.14, 0.5, 0.25) * body * body + vec3<f32>(0.72, 1.05, 0.74) * core * core) * fringe.look.x;
    return vec4<f32>(light, 0.45 * body) * here;
}
