// Starless Maw: what falls in from beside the blade (ADR 0200, `air.rs`): one
// sheet along the blade, turned about it to the eye and a little behind it.
// Threads of light, dust and dark smoke run in from both sides, along the
// blade, and into the hole. Painting: R threads, G dust, B smoke, laid along
// the way they fall. extra: as in blade.wesl.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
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
    // The way across to the blade's edge (half its width, m); w: half its
    // thickness.
    @location(4) across: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    // From the hole, along and across, in halves of the blade's width; and in
    // the sheet, -1 to 1.
    @location(0) z: vec2<f32>,
    @location(1) at: vec2<f32>,
    @location(2) @interpolate(flat) seed: f32,
};

// How far the sheet reaches beside the blade, in halves of its width.
const REACH: f32 = 3.0;

// How things fall toward the hole, as water runs to a drain between two
// walls: `z` from it, x along the blade, y across, the walls at y = -1 and 1.
// x: which stream (going round, twice); y: how long it still has to fall;
// z: how fast it goes there.
fn fall(z: vec2<f32>, turn: f32) -> vec3<f32> {
    let a = clamp(z.x * 1.5708, -20.0, 20.0);
    let b = z.y * 1.5708;
    let sh = sinh(a);
    let ch = cosh(a);
    let near = sh * sh + sin(b) * sin(b);
    let which = atan2(ch * sin(b), sh * cos(b)) + turn * exp(-1.6 * length(z));
    let speed = sqrt((sh * sh + cos(b) * cos(b)) / max(near, 1e-4));
    return vec3<f32>(which / 3.14159265, 0.5 * log(1.0 + near), speed);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let wide = max(length((model * vec4<f32>(v.across.xyz, 0.0)).xyz), 1e-4);
    let middle = heel + blade * 0.5;
    let eye = normalize(view.world_position - middle);
    let out_way = cross(blade, eye);
    let side = out_way / max(length(out_way), 1e-5);
    let along = v.corner.y * 0.5 + 0.5;
    var world = heel + blade * along + side * wide * REACH * v.corner.x - eye * wide * 0.3;
    if (v.card.x > 0.5) { world = heel; }
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.z = vec2<f32>((along - air.extra.x) * length(blade) / wide, v.corner.x * REACH);
    out.at = v.corner;
    out.seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    return out;
}

const COLD: vec3<f32> = vec3<f32>(0.80, 0.86, 1.0);
const DUSK: vec3<f32> = vec3<f32>(0.34, 0.20, 0.85);

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let pixel = length(fwidth(in.z)) + 1e-5;
    let t = globals.time + in.seed;
    let way = fall(in.z / REACH, 1.6);
    let du = vec2<f32>(pixel * way.z * 0.5 / REACH, 0.0);
    let dv = vec2<f32>(0.0, pixel * 0.4 / REACH);
    let threads = textureSampleGrad(art, art_sampler, fract(vec2<f32>(way.x, way.y * 0.3 + t * 0.24)), du, dv).r;
    let dust = textureSampleGrad(art, art_sampler, fract(vec2<f32>(way.x + 0.3, way.y * 0.42 + t * 0.2)), du, dv).g;
    let smoke = textureSampleGrad(art, art_sampler, fract(vec2<f32>(way.x + 0.6, way.y * 0.22 + t * 0.11)), du, dv).b;
    let dim = textureSampleGrad(art, art_sampler, fract(vec2<f32>(way.x + 0.47, way.y * 0.36 + t * 0.19)), du, dv).r;
    // Close to the blade, and closer still far from the hole; gone at the
    // sheet's ends.
    let far = abs(in.z.x);
    let off = abs(in.z.y);
    let close = exp(-0.22 * far);
    let band = smoothstep(mix(1.7, REACH, close), 0.8, off) * smoothstep(1.0, 0.45, abs(in.at.y));
    let light = (mix(DUSK, COLD, 0.55 + 0.45 * threads) * threads * threads * (0.10 + 1.3 * close * close)
        + mix(DUSK, COLD, 0.6) * dust * (0.12 + 0.9 * close * close)
        + DUSK * smoke * (0.015 + 0.05 * close)) * band * air.look.x;
    // On a pale floor it is the dark in it that shows: threads, and torn
    // smoke against the steel.
    let hug = exp(-1.1 * max(off - 0.8, 0.0));
    let dark = smoothstep(0.04, 0.35, dim) + smoothstep(0.06, 0.5, threads) * 0.6
        + smoothstep(0.15, 0.7, smoke) * 0.7 * hug + dust * 0.5 + 0.10 * hug;
    return vec4<f32>(light, clamp(dark * band * (0.65 + 0.6 * close), 0.0, 0.92));
}
