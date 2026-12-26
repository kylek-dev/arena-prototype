// Cinder Fissure: the plume of black ash that the cracks blow out, and crumbs of
// rock that break off the blade and fall (ADR 0200, `air.rs`). The first `PLUME`
// cards are clouds: one simulated burst (scripts/vfx/cinder-fissure_air.py), 24
// pictures of its life, five by five: R its fire from inside, G daylight on it, B
// the light of the melt under it, A cover. The last cell holds sixteen crumbs (cinder_crumbs.py),
// four by four; the side that lay on the melt still glows and goes dark on the
// way down.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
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
    // Which of the sixteen; of a cloud: which picture (with its fraction), -1.
    @location(1) @interpolate(flat) cell: vec2<f32>,
    // How hot its one side still is; of a cloud: how much of it, how hot.
    @location(2) @interpolate(flat) state: vec2<f32>,
    // Of a cloud: how far from the blade, in its own half widths.
    @location(3) near: f32,
};

// A number from 0 to 1 for any other.
fn chance(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + 4.13) * 43758.547);
}

const PLUME: f32 = 12.0;

// A cloud of the plume: it wells out of the blade, goes up, falls behind who
// carries it, and thins.
fn cloud(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let before = get_previous_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let across = (model * vec4<f32>(v.across.xyz, 0.0)).xyz;
    let own = f32(get_tag(v.instance) & 1023u) * 0.731;
    let seed = own + v.card.x * 7.17;
    let lasts = 2.6 + 1.2 * chance(seed);
    let life = (globals.time + own) / lasts + v.card.x * 0.618;
    let age = fract(life);
    let me = seed + floor(life) * 3.71;
    let slot = fract(v.card.x * 0.382 + floor(life) * 0.27);
    let along = 0.03 + 0.85 * slot;
    // Every fifth before the blade, thin.
    let front = step(3.5, v.card.x % 5.0);
    let side = chance(me + 3.0) * 1.8 - 0.9;

    let was = (before * vec4<f32>(v.heel + v.blade * along, 1.0)).xyz;
    let went = (heel + blade * along - was) / clamp(globals.delta_time, 0.004, 0.05);
    let fast = length(went);
    let behind = -went / max(fast, 1e-4) * min(fast * 0.055, 0.3) * age;
    let size = (0.06 + 0.145 * length(blade)) * (0.8 + 0.5 * chance(me + 4.0)) * (0.6 + 0.55 * sqrt(age)) * mix(1.0, 0.75, front);
    var middle = heel + blade * along + across * side * (0.7 + 1.2 * age) + behind
        + vec3<f32>(0.0, 1.0, 0.0) * size * (0.05 + 0.95 * age);
    let eye = normalize(view.world_position - middle);
    middle -= eye * mix(0.05 + 0.05 * chance(me + 5.0), -0.05, front);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.001), eye));
    let above = cross(eye, right);
    let turn = (chance(me + 6.0) - 0.5) * 1.5 + (chance(me + 7.0) - 0.5) * 0.7 * age;
    let first = right * cos(turn) + above * sin(turn);
    let second = above * cos(turn) - right * sin(turn);

    var out: VertexOutput;
    let world = middle + (first * v.corner.x + second * v.corner.y) * size;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = vec2<f32>(v.corner.x * select(-1.0, 1.0, chance(me + 9.0) > 0.5), v.corner.y);
    out.cell = vec2<f32>(3.0 + pow(age, 1.2) * 19.99, -1.0);
    out.state = vec2<f32>(smoothstep(0.0, 0.1, age) * (1.0 - smoothstep(0.62, 1.0, age)) * mix(1.0, 0.4, front), 0.7 + 0.6 * chance(me + 8.0));
    out.near = distance(world, heel + blade * clamp(dot(world - heel, blade) / dot(blade, blade), 0.0, 0.9)) / size;
    return out;
}

fn picture(number: f32, at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let n = clamp(floor(number), 0.0, 23.0);
    let found = textureSampleGrad(art, art_sampler, (vec2<f32>(n % 5.0, floor(n / 5.0)) + clamp(at, vec2<f32>(0.004), vec2<f32>(0.996))) * 0.2, dx, dy);
    // Numbers, though the file is read as a picture.
    return vec4<f32>(pow(found.rgb, vec3<f32>(0.4545)), found.a);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    if v.card.x < PLUME - 0.5 {
        return cloud(v);
    }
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
    out.near = 0.0;
    out.state = vec2<f32>(1.0 - smoothstep(0.1, 0.9, age), 0.0);
    return out;
}

// The day on it: of the brightest light, no more than soot and ash give back.
// (Not light 0: that is the weak fill where the sun casts shadows, and the sun
// itself in WebGL2.)
fn daylight() -> vec3<f32> {
    var most = vec3<f32>(0.0);
    for (var i = 0u; i < lights.n_directional_lights; i += 1u) {
        let one = lights.directional_lights[i].color.rgb;
        most = select(most, one, one.g > most.g);
    }
    let day = most * view.exposure * 0.318;
    return day * min(1.0, 0.125 / max(day.g, 1e-5));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let inside = in.at * vec2<f32>(0.5, -0.5) + 0.5;
    let dx = dpdx(inside) * 0.2;
    let dy = dpdy(inside) * 0.2;
    let sun = daylight() * 0.75;
    let sky = lights.ambient_color.rgb * view.exposure;
    if in.cell.y < -0.5 {
        let ash = mix(picture(in.cell.x, inside, dx, dy), picture(in.cell.x + 1.0, inside, dx, dy), fract(in.cell.x));
        // It frays: its thin places go first.
        let gone = (1.0 - in.state.x) * 0.75;
        let much = ash.a * smoothstep(gone, gone + 0.35, ash.a * 0.7 + 0.35 * ash.g + 0.1) * min(in.state.x * 1.5, 1.0) * 0.94;
        // The melt lights what is close to it: creases and undersides, never
        // the skin that looks away.
        let close = 1.0 - smoothstep(0.1, 1.35, in.near);
        let fire = min((pow(ash.r, 2.0) * 1.1 + pow(ash.b, 2.6) * 1.7) * close * close * close * in.state.y, 0.9);
        let day = pow(ash.g, 2.2);
        let light = (sun * (0.003 + 0.2 * day) + sky * (0.012 + 0.05 * day)) * vec3<f32>(1.0, 0.95, 0.9)
            + vec3<f32>(1.7 * fire, 0.6 * fire * close * close, 0.02 * fire * fire) * air.look.x;
        return vec4<f32>(light * much, much);
    }
    let cell = (vec2<f32>(4.0) + (in.cell + inside) * 0.25) * 0.2;
    let painted = textureSampleGrad(art, art_sampler, cell, dx * 0.25, dy * 0.25).rgb;
    let most = max(painted.r, max(painted.g, painted.b));
    let solid = smoothstep(0.0035, 0.0065, most);
    let rock = max(painted.g, 0.006) * vec3<f32>(0.98, 0.99, 1.02) * (sun + sky + 0.02) * air.look.x;
    let hot = smoothstep(0.05, 0.75, -in.at.y + 0.25 * in.at.x) * in.state.x;
    let light = vec3<f32>(2.4, 0.55 * hot, 0.06 * hot) * hot * hot;
    return vec4<f32>(rock + light, 1.0) * solid;
}
