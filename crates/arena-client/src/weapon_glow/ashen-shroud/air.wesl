// Ashen Shroud: flakes of ash that come off the blade, lift and flutter (ADR
// 0200, `air.rs`): sixteen painted ones (scripts/vfx/ashen_flakes.py), four by
// four. Each card is one flake after another: it loosens on an edge, rises
// slowly, swings from side to side and turns over as paper does, and crumbles.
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
    // How far it has crumbled; how it smolders.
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
    // Its lives, one after another, each elsewhere and of its own length.
    let lasts = 1.7 + 1.9 * chance(seed);
    let life = globals.time / lasts + chance(seed + 1.0);
    let age = fract(life);
    let me = seed + floor(life) * 3.71;

    let along = 0.08 + 0.9 * chance(me + 2.0);
    let side = select(-1.0, 1.0, chance(me + 3.0) > 0.5);
    // Many small, few large.
    // (On a long slim blade they are larger beside it, or they are only specks.)
    let size = wide * mix(0.85, 1.5, smoothstep(12.0, 20.0, length(blade) / max(wide, 1e-4))) * (0.12 + 0.3 * pow(chance(me + 4.0), 2.2));
    let beat = globals.time * (2.2 + 2.0 * chance(me + 5.0)) + 6.283 * chance(me + 6.0);
    // Loose a moment on the edge, then up and off.
    let gone = smoothstep(0.08, 1.0, age);
    let born = heel + blade * along + across * side * (0.98 + size / wide * 0.6);
    let through = normalize(cross(blade, across));
    let drift = across / wide * side * (0.025 + 0.05 * chance(me + 7.0)) + through * (chance(me + 8.0) - 0.5) * 0.09;
    let sway = (across / wide * sin(beat) + through * cos(beat * 0.8)) * 0.014 * smoothstep(0.05, 0.3, age);
    let middle = born + drift * gone + sway + vec3<f32>(0.0, 1.0, 0.0) * (0.13 * gone * (0.6 + 0.8 * chance(me + 9.0)) + 0.008 * sin(beat * 2.0) * gone);

    // Turning over: a way of its own, tipped to and fro.
    let turn = 6.283 * chance(me + 10.0) + (chance(me + 11.0) - 0.5) * 5.0 * gone;
    let tip = 6.283 * chance(me + 12.0) + sin(beat) * 0.9 + gone * 3.0 * (chance(me + 13.0) - 0.3);
    let eye = normalize(view.world_position - middle);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.001), eye));
    let above = cross(eye, right);
    let first = right * cos(turn) + above * sin(turn);
    let second = (above * cos(turn) - right * sin(turn)) * cos(tip) + eye * sin(tip);
    // It grows out of the crust and shrinks to a crumb.
    let grown = size * smoothstep(0.0, 0.07, age) * (1.0 - 0.45 * smoothstep(0.7, 1.0, age));
    let world = middle + (first * v.corner.x + second * v.corner.y) * grown;

    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = v.corner;
    // Torn and folded scraps. Not the thin curls (3, 5, 15): beside a blade
    // they look like hairs.
    let pick = array<f32, 8>(9.0, 4.0, 10.0, 1.0, 6.0, 8.0, 13.0, 14.0);
    let which = pick[u32(chance(me + 14.0) * 7.99)];
    out.cell = vec2<f32>(which % 4.0, floor(which / 4.0));
    out.face = cross(first, second);
    out.state = vec2<f32>(smoothstep(0.72, 1.0, age), chance(me + 15.0) * (1.0 - gone));
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let inside = in.at * vec2<f32>(0.5, -0.5) + 0.5;
    let painted = textureSample(art, art_sampler, (in.cell + inside) * 0.25).rgb;
    let most = max(painted.r, max(painted.g, painted.b));
    // Its thin places go first.
    let left = in.state.x * 0.5;
    let solid = smoothstep(0.004 + left, 0.012 + left * 1.25, most);
    let sun = lights.directional_lights[0].color.rgb * view.exposure * 0.318
        * (0.65 + 0.35 * abs(dot(in.face, lights.directional_lights[0].direction_to_light)));
    let sky = lights.ambient_color.rgb * view.exposure;
    let red = max(painted.r - painted.g * 1.25, 0.0) * in.state.y;
    let light = vec3<f32>(max(painted.g * 0.5, 0.08)) * (sun + sky + 0.02) * air.look.x + vec3<f32>(1.0, 0.14, 0.015) * red * 9.0;
    return vec4<f32>(light, 1.0) * solid;
}
