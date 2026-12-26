// Rime Whisper: dry snow blown off one edge of the blade by a wind of its own
// (ADR 0200, `air.rs`): separate grains and short streaks in gusts, thinner the
// further they get. Three sheets as long as the blade, spread like an open
// book, each with other grains at another speed. The picture
// (scripts/vfx/rime-whisper_strip.py) goes round both ways: R grains and short
// streaks, G fine powder, each as bright as its rank, B puffs.
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    // x: which edge, 1 or -1; y: how far out the furthest grains get, in blade
    // widths; z: how fast, in blade widths a second.
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> air: Air;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

struct Vertex {
    @builtin(instance_index) instance: u32,
    // The blade's heel, and the way from there to its tip (m).
    @location(0) heel: vec3<f32>,
    @location(1) blade: vec3<f32>,
    // Which corner, -1 to 1; which card and of how many.
    @location(2) corner: vec2<f32>,
    @location(3) card: vec2<f32>,
    // The way across to the blade's edge (half its width, m).
    @location(4) across: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    // Along the blade and out from its edge, in blade widths.
    @location(0) at: vec2<f32>,
    // 0 at the guard, 1 at the point.
    @location(1) up: f32,
    @location(2) @interpolate(flat) card: f32,
};

// How many blade widths the picture is wide and high.
const TILE: f32 = 3.6;

// How many texels of the picture fall on a pixel at most.
const FINE: f32 = 1.5;

// How many of the grains are there: `much` 0 none, 1 all.
fn shown(rank: f32, much: f32) -> f32 {
    let level = 1.0 - much;
    return smoothstep(level, level + 0.16, rank) * step(0.02, much);
}

// The grains, the picture laid `size` times as large.
fn grains(at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, size: f32, run: f32) -> vec3<f32> {
    let p = vec2<f32>(at.x, at.y - run) / size;
    let q = vec2<f32>(at.x * 1.7 + at.y * 0.3, at.y * 1.7 - run * 0.9) / size;
    // The sampler does not go round: `fract` does.
    let one = textureSampleGrad(art, art_sampler, fract(p), dx / size, dy / size).rg;
    let two = textureSampleGrad(art, art_sampler, fract(q), dx / size, dy / size).g;
    return vec3<f32>(one, two);
}

// Gusts: one stretch of the blade is blown at, then another; between them it
// is nearly calm.
fn gust(up: f32, t: f32) -> f32 {
    let a = 0.5 + 0.42 * sin(t * 0.83 + 0.9 * sin(t * 0.37));
    let b = 0.5 + 0.46 * sin(t * 0.59 + 2.4 + 0.8 * sin(t * 0.71));
    let one = exp(-pow((up - a) / 0.15, 2.0)) * (0.82 + 0.18 * sin(t * 2.1));
    let two = exp(-pow((up - b) / 0.10, 2.0)) * (0.5 + 0.5 * sin(t * 1.3 + 1.0));
    return clamp(max(one, two), 0.0, 1.0);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let half_wide = (model * vec4<f32>(v.across.xyz, 0.0)).xyz * air.extra.x;
    let wide = max(length(half_wide) * 2.0, 1e-4);
    let edge_way = half_wide * 2.0 / wide;
    let through = normalize(cross(blade, edge_way));
    let lean = (v.card.x - 1.0) * 0.38;
    let way = edge_way * cos(lean) + through * sin(lean);
    let up = v.corner.x * 0.53 + 0.53;
    let far = (v.corner.y * 0.5 + 0.5) * air.extra.y;
    var out: VertexOutput;
    out.at = vec2<f32>(up * length(blade) / wide, far);
    out.up = up;
    out.card = v.card.x;
    // It begins well inside the edge, for the edge is not straight and the
    // steel hides where it begins.
    let world = heel + blade * up + half_wide * 0.3 + way * wide * far;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let k = in.card;
    let far = in.at.y;
    // Each sheet's stream bends its own way as it slows, and wavers.
    let bend = far * (0.10 + 0.13 * (k - 1.0)) + far * far * 0.045 + 0.05 * sin(far * 1.9 - t * 3.1 + k * 2.0) * far;
    let at = vec2<f32>(in.at.x - bend + k * 0.83, far) / TILE;
    let dx = dpdx(at);
    let dy = dpdy(at);
    let fast = air.extra.z * (1.0 + 0.22 * k) / TILE;
    // A grain is never smaller than a pixel or so: further away there are
    // fewer of them, not finer ones, or they would flicker like noise.
    let level = max(log2(max(length(dx), length(dy)) * 1024.0 / FINE), 0.0);
    let size = exp2(floor(level));
    let art_now = mix(grains(at, dx, dy, size, t * fast), grains(at, dx, dy, size * 2.0, t * fast), smoothstep(0.3, 0.7, fract(level)));
    let distant = smoothstep(1.0, 3.2, level);
    let puff = textureSampleGrad(art, art_sampler, fract(vec2<f32>(at.x * 0.6 + 0.3, at.y * 0.45 - t * fast * 0.5)), dx * 0.6, dy * 0.6).b;

    let blown = gust(in.up - bend * 0.06, t - far * 0.12);
    let gone = far / air.extra.y;
    let left = pow(max(1.0 - gone, 0.0), 1.6) * smoothstep(0.02, 0.35, far);
    // Dense where it is torn from the edge, all along; less toward the point,
    // which a curved blade carries away from here.
    let torn = exp(-far / (0.24 + 0.34 * blown)) * (mix(0.52, 0.14, distant) + mix(0.85, 0.62, smoothstep(0.2, 1.8, level)) * blown) * smoothstep(0.0, 0.30, far + 0.22 * (puff - 0.5)) * smoothstep(1.0, 0.75, in.up);
    let much = left * (0.16 + 1.15 * blown) * mix(smoothstep(0.22, 0.62, puff), 0.8, distant);
    let large = shown(art_now.x, max(much, torn * 0.8));
    let powder = max(shown(art_now.y, max(much * mix(0.85, 1.15, distant), torn)), shown(art_now.z, max(torn, much * distant)));
    let ends = smoothstep(0.03, 0.16, in.up) * smoothstep(1.06, 0.92, in.up);
    let grainy = large * mix(1.0, 0.22, smoothstep(0.2, 1.8, level)) + powder * mix(0.9, 0.55, distant);
    // From the game's distance a grain is far below a pixel, and drawn larger
    // it reads as scribbles: there the gust is one soft breath of powder.
    let breath = clamp(max(much, torn), 0.0, 1.0) * (0.25 + 0.75 * puff) * 0.55;
    let cover = clamp(mix(grainy, breath, smoothstep(2.4, 3.6, level)) * ends * air.look.x, 0.0, 0.95);
    let light = vec3<f32>(1.02, 1.10, 1.20) * (0.85 + 0.3 * puff);
    return vec4<f32>(light * cover, cover * 0.9);
}
