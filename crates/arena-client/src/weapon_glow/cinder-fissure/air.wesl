// Cinder Fissure: crumbs of rock that break off the blade and fall (ADR 0200,
// `air.rs`): sixteen (scripts/vfx/cinder_crumbs.py), four by four. The side that
// lay on the melt still glows and goes dark on the way down.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals, lights};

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
    @location(0) at: vec2<f32>,
    // Which of the sixteen.
    @location(1) @interpolate(flat) cell: vec2<f32>,
    // How hot its one side still is.
    @location(2) @interpolate(flat) state: vec2<f32>,
    // Which way it faces.
    @location(3) @interpolate(flat) face: vec3<f32>,
};

// A number from 0 to 1 for any other.
fn chance(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + 4.13) * 43758.547);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let across = (model * vec4<f32>(v.across.xyz, 0.0)).xyz;
    let wide = length(across);
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731 + v.card.x * 7.17;
    // Its lives, one after another, each elsewhere; most of one it is not there.
    let lasts = 1.6 + 1.6 * chance(seed);
    let life = globals.time / lasts + chance(seed + 1.0);
    let me = seed + floor(life) * 3.71;
    let seconds = fract(life) * lasts;
    let age = seconds / 0.62;

    let along = 0.06 + 0.86 * chance(me + 2.0);
    let side = select(-1.0, 1.0, chance(me + 3.0) > 0.5);
    let size = max(wide, length(blade) * 0.05) * (0.07 + 0.17 * pow(chance(me + 4.0), 2.0));
    let through = normalize(cross(blade, across));
    let born = heel + blade * along + across * side * 0.95;
    let push = across / max(wide, 1e-5) * side * (0.04 + 0.1 * chance(me + 5.0)) + through * (chance(me + 6.0) - 0.5) * 0.12;
    let middle = born + push * seconds - vec3<f32>(0.0, 1.0, 0.0) * 1.1 * seconds * seconds;

    let turn = 6.283 * chance(me + 7.0) + (chance(me + 8.0) - 0.5) * 14.0 * seconds;
    let eye = normalize(view.world_position - middle);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.001), eye));
    let above = cross(eye, right);
    let first = right * cos(turn) + above * sin(turn);
    let second = above * cos(turn) - right * sin(turn);
    let grown = size * smoothstep(0.0, 0.08, age) * (1.0 - smoothstep(0.75, 1.0, age));
    let world = middle + (first * v.corner.x + second * v.corner.y) * grown;

    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = v.corner;
    let which = floor(chance(me + 9.0) * 15.99);
    out.cell = vec2<f32>(which % 4.0, floor(which / 4.0));
    out.face = cross(first, second);
    out.state = vec2<f32>(1.0 - smoothstep(0.1, 0.9, age), 0.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let inside = in.at * vec2<f32>(0.5, -0.5) + 0.5;
    let painted = textureSample(art, art_sampler, (in.cell + inside) * 0.25).rgb;
    let most = max(painted.r, max(painted.g, painted.b));
    let solid = smoothstep(0.0035, 0.0065, most);
    let sun = lights.directional_lights[0].color.rgb * view.exposure * 0.318 * 0.75;
    let sky = lights.ambient_color.rgb * view.exposure;
    let rock = max(painted.g, 0.006) * vec3<f32>(0.98, 0.99, 1.02) * (sun + sky + 0.02) * air.look.x;
    let hot = smoothstep(0.05, 0.75, -in.at.y + 0.25 * in.at.x) * in.state.x;
    let light = vec3<f32>(2.4, 0.55 * hot, 0.06 * hot) * hot * hot;
    return vec4<f32>(rock + light, 1.0) * solid;
}
