// Ashen Shroud: a storm of ash that turns round the blade (ADR 0200, `air.rs`).
// Two cards behind and one before are its smoke, simulated (scripts/vfx/
// ashen-shroud_air.py), 24 pictures that loop, eight by three: R light on the
// half behind the blade, G its cover, B and A the same of the half before it. Two
// are filled with many flakes that go round with it, small and far. The rest are
// single flakes that come off the blade, lift and flutter: each loosens on an
// edge, rises slowly, swings from side to side and turns over as paper does, and
// crumbles. The sixteen painted ones (scripts/vfx/ashen_flakes.py) lie under
// the smoke, eight by two.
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
    // Which of the sixteen.
    @location(1) @interpolate(flat) cell: vec2<f32>,
    // How far it has crumbled; how it smolders.
    @location(2) @interpolate(flat) state: vec2<f32>,
    // Which way it faces.
    @location(3) @interpolate(flat) face: vec3<f32>,
    // What it is: 0 a flake, 1 smoke behind, 2 smoke before, 3 flakes behind, 4
    // flakes before; a number of its own; the sheet's length over its width.
    @location(4) @interpolate(flat) kind: vec3<f32>,
};

// A number from 0 to 1 for any other.
fn chance(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + 4.13) * 43758.547);
}

const SHEETS: f32 = 5.0;

// A sheet through the storm, along the blade and turned about it to the eye.
fn storm(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let before = get_previous_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let long = length(blade);
    let own = f32(get_tag(v.instance) & 1023u) * 0.731;
    var kind = array<f32, 5>(1.0, 1.0, 3.0, 2.0, 4.0);
    let what = kind[u32(v.card.x)];
    let front = step(1.5, what) * (1.0 - step(2.5, what)) + step(3.5, what);
    let eye = normalize(view.world_position - heel - blade * 0.5);
    let raw = cross(blade, eye);
    let side = raw / max(length(raw), 1e-4);
    let wide = 0.109 + 0.215 * long;
    // The smoke behind is two sheets, one for each half of the blade.
    let half = step(v.card.x, 1.5);
    let high = mix(0.6 * long + 0.03, 0.4 * long + 0.04, half);
    let middle = 0.5 + half * mix(-0.22, 0.24, v.card.x);
    let at = middle + v.corner.y * 0.5 * high / long;
    // It hangs behind who carries it, more where the blade goes faster.
    let spot = v.heel + v.blade * at;
    let went = ((model * vec4<f32>(spot, 1.0)) - (before * vec4<f32>(spot, 1.0))).xyz / clamp(globals.delta_time, 0.004, 0.05);
    let fast = length(went);
    let behind = -went / max(fast, 1e-4) * min(fast * 0.045, 0.24);
    let world = heel + blade * middle + blade / long * high * v.corner.y + side * wide * v.corner.x
        + eye * wide * mix(-0.22 - 0.08 * v.card.x, 0.22, front) + behind;

    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    // The second mirrored, so that the two are not alike.
    out.at = v.corner * select(vec2<f32>(1.0), vec2<f32>(-1.0, 1.0), v.card.x > 0.5 && v.card.x < 1.5);
    out.cell = vec2<f32>((globals.time * 8.5 + own + v.card.x * 9.0) % 24.0, 0.0);
    out.state = vec2<f32>(globals.time + own, 0.0);
    // For the smoke and the ring of flakes: the sheet's middle and half its
    // height along the blade, and how much this is a short blade (1 a dagger).
    out.face = vec3<f32>(middle, high / long, 1.0 - smoothstep(0.5, 0.75, long));
    out.kind = vec3<f32>(what, own + v.card.x, high / wide);
    return out;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    if v.card.x < SHEETS - 0.5 {
        return storm(v);
    }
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
    out.kind = vec3<f32>(0.0);
    return out;
}

fn picture(number: f32, at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let n = floor(number) % 24.0;
    let found = textureSampleGrad(art, art_sampler, (vec2<f32>(n % 8.0, floor(n / 8.0)) + clamp(at, vec2<f32>(0.004), vec2<f32>(0.996))) * vec2<f32>(0.125, 0.25), dx, dy);
    // Numbers, though the file is read as a picture.
    return vec4<f32>(pow(found.rgb, vec3<f32>(0.4545)), found.a);
}

// One of the sixteen, by its row and column in the old order of four by four.
fn flake(cell: vec2<f32>, inside: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let n = cell.y * 4.0 + cell.x;
    let place = vec2<f32>(n % 8.0, 6.0 + floor(n / 8.0));
    return textureSampleGrad(art, art_sampler, (place + clamp(inside, vec2<f32>(0.01), vec2<f32>(0.99))) * 0.125, dx * 0.125, dy * 0.125);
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

// The sky on it. In WebGL2 the hub's ambient light is far stronger and blue:
// uncapped it turns the ash to pale fog.
@if(!WEBGL2)
fn skylight() -> vec3<f32> {
    return lights.ambient_color.rgb * view.exposure;
}

@if(WEBGL2)
fn skylight() -> vec3<f32> {
    let sky = lights.ambient_color.rgb * view.exposure;
    let bright = dot(sky, vec3<f32>(0.2126, 0.7152, 0.0722));
    return mix(vec3<f32>(bright), sky, 0.3) * min(1.0, 0.14 / max(bright, 1e-5));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let inside = in.at * vec2<f32>(0.5, -0.5) + 0.5;
    let dx = dpdx(inside);
    let dy = dpdy(inside);
    let sunlight = daylight();
    let sky = skylight();
    if in.kind.x > 0.5 && in.kind.x < 2.5 {
        let small = in.face.z;
        // A short blade's sheet is as wide as high: half the picture's height,
        // or its smoke would be drawn out sideways. Each sheet its own half.
        let part = mix(1.0, 0.5, small);
        let place = vec2<f32>(inside.x, 0.5 + (inside.y - 0.5) * part + small * 0.17 * sin(in.kind.y * 5.0));
        let share = vec2<f32>(0.125, 0.25) * vec2<f32>(1.0, part);
        let ash = mix(picture(in.cell.x, place, dx * share, dy * share), picture(in.cell.x + 1.0, place, dx * share, dy * share), fract(in.cell.x));
        let front = in.kind.x > 1.5;
        let lit = select(ash.r, ash.b, front);
        // Ragged and soft all round: no end of a sheet shows.
        let t = in.state.x;
        let low = abs(in.at.y) + 0.13 * sin(in.at.x * 4.0 + t * 0.7 + in.kind.y) + 0.07 * sin(in.at.x * 11.0 - t) + 0.2 * in.at.x * in.at.x;
        let out_ = abs(in.at.x) + 0.1 * sin(in.at.y * 6.0 - t * 0.8 + in.kind.y) + 0.05 * sin(in.at.y * 15.0 + t) + 0.22 * low * low;
        let ends = smoothstep(1.0, 0.55, low) * smoothstep(1.0, 0.68, out_);
        var much = select(ash.g * 0.96, ash.a * ash.a * 0.3, front) * ends;
        let day = pow(lit, 1.15);
        var gray = sunlight * vec3<f32>(0.85, 0.98, 1.22) * (0.028 + 0.66 * day) + sky * (0.06 + 0.275 * day);
        // Round a short blade it is torn: gaps the dark shows through, no even
        // height, thin toward the point until only flakes are left; and dark,
        // with light on its edges alone.
        let tear = vec2<f32>(0.5 - in.at.x * 0.3, 0.5 + in.at.y * 0.2 - small * 0.12 * sin(in.kind.y * 3.0));
        let other = picture(in.cell.x + 13.0, tear, dx * vec2<f32>(0.075, 0.25), dy * vec2<f32>(0.125, 0.1));
        let up = in.face.x + in.at.y * in.face.y;
        let rough = other.g + 0.35 * sin(in.at.x * 3.1 + in.kind.y * 2.0 + t * 0.5) + 0.2 * sin(in.at.x * 7.3 - t * 0.8);
        let left = smoothstep(0.0, 0.5, rough * 0.75 + 0.45 - 0.75 * smoothstep(0.15, 1.15, up) - 0.65 * smoothstep(0.3, 0.95, abs(in.at.x) + 0.12 * sin(up * 9.0 + in.kind.y * 4.0))
            - 0.5 * (1.0 - smoothstep(-0.25, 0.12, up)));
        let torn = much * left;
        let rim = clamp(4.0 * torn * (1.0 - torn), 0.0, 1.0);
        let dim = sunlight * vec3<f32>(0.85, 0.98, 1.22) * (0.02 + 0.42 * day * rim * rim) + sky * (0.03 + 0.18 * day * rim * rim);
        much = mix(much, torn, small);
        gray = mix(gray, dim, small);
        return vec4<f32>(gray * much, much);
    }
    if in.kind.x > 2.5 {
        // Flakes that go round the blade at four distances, seen from the
        // side: they hurry through the middle and turn edge-on at the sides.
        // Their ways are bent and tilted, and they come in gusts: no ring shows.
        let front = in.kind.x > 3.5;
        let way = select(-1.0, 1.0, front);
        var sum = vec4<f32>(0.0);
        for (var k = 0.0; k < 3.5; k += 1.0) {
            let bend = in.at.y * (2.3 + 0.9 * k) + in.state.x * (0.5 + 0.13 * k) + in.kind.y + k * 2.1;
            let ring = (0.36 + 0.17 * k) * (1.0 + 0.13 * sin(bend) + 0.06 * sin(bend * 2.7));
            let off = in.at.x / ring;
            if abs(off) > 0.985 {
                continue;
            }
            let many = 4.0 + 1.0 * k;
            // (Not by the bent way: that would draw the flakes long.)
            let rows = in.kind.z * 2.0 * many / (3.1416 * (0.36 + 0.17 * k));
            let lattice = vec2<f32>((asin(off) / 3.1416 + 0.5) * many + way * in.state.x * many * (0.42 - 0.05 * k),
                inside.y * rows + off * (0.75 - 0.5 * k) + in.state.x * (0.28 + 0.12 * k) + 7.3 * k);
            let id = floor(lattice);
            let me = id.x * 3.17 + id.y * 7.91 + k * 31.7 + select(0.0, 57.0, front);
            // More near the blade's middle, none at the ends.
            let gust = 0.3 * sin(id.y * 0.9 + id.x * 1.7 + k * 2.4) + 0.12;
            // (Round a short blade they go on above the smoke.)
            let small = in.face.z;
            let ends = pow(abs(in.at.y), 3.0) * mix(0.6, select(0.6, 0.25, in.at.y > 0.0), small);
            if chance(me) > 0.72 + gust + 0.22 * small - ends {
                continue;
            }
            let size = 0.08 + 0.27 * pow(chance(me + 1.0), 2.8);
            let beat = in.state.x * (1.4 + 2.0 * chance(me + 2.0)) + 6.283 * chance(me + 3.0);
            let spot = vec2<f32>(0.5) + (vec2<f32>(chance(me + 4.0), chance(me + 5.0)) - 0.5) * (0.9 - 2.0 * size) + vec2<f32>(sin(beat), cos(beat * 1.3)) * 0.04;
            let turn = 6.283 * chance(me + 6.0) + beat * 0.6;
            let tip = max(abs(cos(beat * 0.7)), 0.18);
            let d = (lattice - id - spot) / size;
            // Torn: each bent its own way, some long and narrow.
            let slim = mix(0.55, 1.0, chance(me + 8.0));
            let flat_ = vec2<f32>(d.x * cos(turn) + d.y * sin(turn), (d.y * cos(turn) - d.x * sin(turn)) / (tip * slim));
            let local = flat_ + vec2<f32>(0.0, 0.3 * (chance(me + 9.0) - 0.5) * flat_.x * flat_.x);
            if max(abs(local.x), abs(local.y)) > 1.0 {
                continue;
            }
            var pick = array<f32, 8>(9.0, 4.0, 10.0, 1.0, 6.0, 8.0, 13.0, 14.0);
            let n = pick[u32(chance(me + 7.0) * 7.99)];
            let step_ = many / size * 0.5;
            let found = flake(vec2<f32>(n % 4.0, floor(n / 4.0)), local * 0.5 + 0.5, vec2<f32>(length(dx) * step_, 0.0), vec2<f32>(0.0, length(dx) * step_));
            let bright = (0.35 + 0.65 * tip) * mix(0.45, 1.0, k / 3.0) * select(0.75, 1.0, front);
            let light = vec3<f32>(max(found.g * 0.5, 0.05)) * (sunlight + sky) * air.look.x * bright;
            let solid = found.a * (1.0 - smoothstep(0.86, 0.985, abs(off)));
            sum = vec4<f32>(light * solid, solid) + sum * (1.0 - solid);
        }
        return sum;
    }
    let painted = flake(in.cell, inside, dx, dy).rgb;
    let most = max(painted.r, max(painted.g, painted.b));
    // Its thin places go first.
    let left = in.state.x * 0.5;
    let solid = smoothstep(0.004 + left, 0.012 + left * 1.25, most);
    let sun = sunlight * (0.65 + 0.35 * abs(dot(in.face, lights.directional_lights[0].direction_to_light)));
    let light = vec3<f32>(max(painted.g * 0.5, 0.08)) * (sun + sky + 0.02) * air.look.x;
    return vec4<f32>(light, 1.0) * solid;
}
