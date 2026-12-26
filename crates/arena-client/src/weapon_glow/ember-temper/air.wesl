// Ember Temper: the fire that stands off the hot part of the blade (ADR 0200,
// `air.rs`). One simulated fire (scripts/vfx/ember-temper_air.py), 32 pictures
// that loop, eight by four: R how hot, G how much flame, B light on its smoke, A
// how much smoke. Each card is one such fire for some seconds, then burns
// elsewhere. It stands up in the world however the blade is held, and lies back
// from the way the blade goes.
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
    // Which picture (with its fraction); how much of it there is; its smoke's
    // share; how far down the blade it stands.
    @location(1) @interpolate(flat) state: vec4<f32>,
};

fn chance(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + 4.13) * 43758.547);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let before = get_previous_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let across = (model * vec4<f32>(v.across.xyz, 0.0)).xyz;
    let wide = length(across);
    let long = length(blade);
    let own = f32(get_tag(v.instance) & 1023u) * 0.731;
    let seed = own + v.card.x * 7.17;
    let many = max(v.card.y, 1.0);

    // Where it burns now, and for how long.
    let lasts = 2.4 + 1.8 * chance(seed);
    let life = (globals.time + own) / lasts + chance(seed + 1.0);
    let age = fract(life);
    let me = seed + floor(life) * 3.71;
    // Spread over the hot part, each card its own stretch of it.
    let slot = (v.card.x + 0.15 + 0.7 * chance(me + 2.0)) / many;
    let along = mix(0.3, 0.97, slot);
    // Carried on a back, point down, it climbs the blade, close and low, and
    // does not cover its bearer.
    let hangs = smoothstep(0.1, 0.75, -blade.y / long);
    // Every fourth burns before the blade, thin; the rest behind.
    let front = step(2.5, v.card.x % 4.0);
    let side = clamp(0.15 + 1.1 * (chance(me + 3.0) * 2.0 - 1.0), -0.7, 0.85);
    let root = heel + blade * along + across * side;

    // Up in the world, laid back by the way it goes.
    let was = (before * vec4<f32>(v.heel + v.blade * along, 1.0)).xyz;
    let went = (heel + blade * along - was) / clamp(globals.delta_time, 0.004, 0.05);
    let fast = length(went);
    let lean = went / max(fast, 1e-4) * min(fast * 0.32, 2.6);
    let up = normalize(vec3<f32>(0.0, 1.0, 0.0) - lean);
    let eye = normalize(view.world_position - root);
    let raw = cross(up, eye);
    let right = raw / max(length(raw), 1e-4);

    // The fires low on it, where the steel is hardly hot, are small.
    let tall = (0.27 + 0.53 * long) * (0.7 + 0.6 * chance(me + 4.0)) * mix(1.0, 0.75, front) * mix(0.42, 1.0, smoothstep(0.32, 0.62, along)) * mix(1.0, 0.62, hangs)
        * (1.0 + 0.7 * smoothstep(2.0, 9.0, fast));
    let girth = tall * 0.28 * (0.85 + 0.45 * chance(me + 5.0)) * mix(1.0, 0.8, hangs);
    let place = root - eye * mix(0.03 + 0.05 * chance(me + 6.0), -0.03, front);
    // Its head sways and leans out from the blade.
    let sway = 0.16 * sin(globals.time * (0.9 + chance(me + 7.0)) + me) + 0.3 * (chance(me + 8.0) - 0.5) + mix(0.2, 0.05, hangs) * side;
    let high = v.corner.y * 0.5 + 0.5 - 0.17;
    let world = place + up * tall * high + right * (girth * v.corner.x + sway * tall * max(high, 0.0));

    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = vec2<f32>(v.corner.x * select(-1.0, 1.0, chance(me + 9.0) > 0.5), v.corner.y);
    let there = smoothstep(0.0, 0.14, age) * (1.0 - smoothstep(0.84, 1.0, age));
    out.state = vec4<f32>((globals.time * (19.0 + 5.0 * chance(me + 10.0)) + 32.0 * chance(me + 11.0)) % 32.0,
        there * mix(1.0, 0.45, front), mix(1.0, 0.0, front), along);
    return out;
}

fn picture(number: f32, at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let n = floor(number) % 32.0;
    let cell = vec2<f32>(n % 8.0, floor(n / 8.0));
    let share = vec2<f32>(0.125, 0.25);
    let found = textureSampleGrad(art, art_sampler, (cell + clamp(at, vec2<f32>(0.004), vec2<f32>(0.996))) * share, dx, dy);
    // Numbers, though the file is read as a picture.
    return vec4<f32>(pow(found.rgb, vec3<f32>(0.4545)), found.a);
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
    let lies = in.at * vec2<f32>(0.5, -0.5) + 0.5;
    // Drawn together at the foot, so that it comes out from behind the steel.
    let at = vec2<f32>(clamp(0.5 + (lies.x - 0.5) / mix(1.0, 0.45, smoothstep(0.5, 0.88, lies.y)), 0.0, 1.0), lies.y);
    let dx = dpdx(at) * vec2<f32>(0.125, 0.25);
    let dy = dpdy(at) * vec2<f32>(0.125, 0.25);
    let fire = mix(picture(in.state.x, at, dx, dy), picture(in.state.x + 1.0, at, dx, dy), fract(in.state.x));
    // A young or a dying fire is a low one: it goes from its tips down.
    let much = (1.0 - pow(1.0 - min(fire.g, 0.995), 1.7)) * smoothstep(1.0 - in.state.y, 1.35 - in.state.y, at.y * 0.35 + in.state.y * 0.999) * min(in.state.y * 1.6, 1.0)
        * (1.0 - smoothstep(0.7, 0.87, at.y + 0.05 * sin(at.x * 23.0 + in.state.w * 50.0)));
    let h = clamp(fire.r * 1.04, 0.0, 1.1);
    let color = vec3<f32>(2.4 * h * h + 0.35 * h, 1.7 * pow(h, 3.6), 0.6 * pow(h, 7.0));
    let sun = daylight();
    let sky = lights.ambient_color.rgb * view.exposure;
    let smoke = fire.a * in.state.y * in.state.z * (1.0 - much);
    let soot = (sun * fire.b + sky) * 0.07 + vec3<f32>(0.05, 0.012, 0.002) * smoothstep(0.35, 0.8, at.y);
    return vec4<f32>(color * much * 1.1 * air.look.x + soot * smoke * 0.6, much * 0.78 + smoke * 0.6);
}
