// Pale Procession: the dead walk by. Four bowed shrouds of ghost mist, none
// like another in size, height and depth, go round the blade one way: three
// behind it, one before it and beside it, their hems trailing; low mist joins
// them (ADR 0200, `air.rs`). A runner's stream back from him; a swing scatters
// them.
// Its painting (scripts/vfx/pale_procession_shrouds.py): 8 x 2 cells, a row a
// shroud, eight pictures that go round. R how thick, G the light on it, B and
// alpha how far the mist goes until the next picture.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    // Seconds a veil takes past the blade; how long it is (m, on a blade a
    // metre long); how many there are at once: the other cards are mist.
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
    // Which figure, how far through its pictures, how thick, how far off.
    @location(1) @interpolate(flat) row: f32,
    @location(2) @interpolate(flat) when: f32,
    @location(3) @interpolate(flat) much: f32,
    @location(4) @interpolate(flat) far: f32,
    // How torn it is.
    @location(5) @interpolate(flat) torn: f32,
};

const UP = vec3<f32>(0.0, 1.0, 0.0);

fn chance(x: f32) -> f32 {
    return fract(sin(x * 12.9898 + 4.1) * 43758.547);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let long = max(length(blade), 1e-3);
    let along = blade / long;
    // How its bearer carries it, and how fast it turns in the hand.
    let before = get_previous_world_from_local(v.instance);
    let pace = 1.0 / max(globals.delta_time, 0.004);
    let heel_goes = (heel - (before * vec4<f32>(v.heel, 1.0)).xyz) * pace;
    let tip_goes = (heel + blade - (before * vec4<f32>(v.heel + v.blade, 1.0)).xyz) * pace;
    let swung = distance(heel_goes, tip_goes);
    // A runner's arm swings the blade too: only a real blow is as fast as this.
    let calm = 1.0 - smoothstep(9.0, 18.0, swung);
    let run = (heel_goes + tip_goes) * 0.5;
    let fast = length(run);
    let back = -run / max(fast, 1e-3) * smoothstep(0.3, 5.0, fast);

    let t = globals.time;
    let k = v.card.x;
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    let veils = air.extra.z;
    let low = k > veils - 0.5;
    // Evenly after one another, each at its own pace.
    let turn = t / max(air.extra.x, 0.5) * select(1.0, 0.8, low) + select(k / max(veils, 1.0), k * 0.37, low) + seed;
    let own = k * 5.17 + floor(turn) * 3.31 + seed;
    let way = fract(turn);

    let middle = heel + blade * 0.5;
    let eye = normalize(view.world_position - middle);
    let out_way = cross(along, eye);
    let side = out_way / max(length(out_way), 1e-3);
    // They stand upright, and lean with a blade that slants.
    let sky = UP - eye * dot(UP, eye);
    let stand = normalize(sky + along * dot(along, UP) * 0.9 + back * 0.9);
    let right = normalize(cross(stand, eye));
    let size = clamp(long, 0.35, 1.1) * 0.9 + 0.06;

    // One way round the blade: behind it to the left, before it to the right.
    let front = k > veils - 1.5 && !low;
    let heads = select(1.0, -1.0, front);
    // Each of its own size, height and depth: far and high, near, far and low.
    let kind = i32(k + 0.5);
    let tall_by = select(select(select(0.98, 0.7, kind == 2), 1.0, kind == 1), 0.72, kind == 0);
    let high_by = select(select(select(0.4, 0.2, kind == 2), 0.5, kind == 1), 0.74, kind == 0);
    let depth = select(select(select(0.0, 0.7, kind == 2), 0.25, kind == 1), 1.0, kind == 0);
    let away = select(-(0.01 + 0.035 * select(depth, 0.5, low)), 0.045, front);
    var tall = size * air.extra.y * tall_by * mix(0.95, 1.06, chance(own + 1.0));
    var broad = tall * 0.185;
    // The one before the blade is seen beside it, and hardly while it passes.
    var off = -heads * size * (way - 0.5) * select(0.62, 0.52, front) + size * 0.012 * sin(t * 0.21 + own);
    var at = high_by + 0.05 * (chance(own + 4.0) - 0.5) + 0.008 * sin(way * 25.0 + own);
    if low {
        // Mist, broad and low, from the veils' hems.
        tall = size * 0.52;
        broad = size * 0.24;
        at = -0.02 + 0.2 * (k - veils) + 0.08 * way;
        off = size * 0.05 * sin(t * 0.17 + own * 3.0);
    }
    // What hangs lower stays further behind.
    let high = v.corner.y * 0.5 + 0.5;
    let wind = back * tall * (1.0 - high) * (1.0 - high) * 0.6
        + side * heads * tall * (1.0 - high) * (1.0 - high) * select(0.06, 0.0, low);
    let sway = right * sin(t * 0.35 + own + high * 2.0) * 0.012 * tall;
    let world = heel + blade * at + side * off + eye * away + stand * tall * (high - 0.5)
        + right * broad * v.corner.x + wind + sway;

    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = vec2<f32>(v.corner.x * heads * 0.5 + 0.5, 0.5 - v.corner.y * 0.5);
    if low { out.at.y = 0.56 + out.at.y * 0.4; }
    out.row = f32(kind % 2);
    out.when = fract(t * 0.13 + chance(own + 6.0)) * 8.0;
    let there = smoothstep(0.0, 0.16, way) * smoothstep(1.0, 0.82, way);
    let passing = smoothstep(0.02, 0.13, abs(off) / size);
    out.much = there * calm * mix(1.0, 0.8, depth) * select(1.0, mix(0.22, 0.9, passing), front);
    out.far = select(depth, 0.5, low);
    // It comes together out of the mist, and comes apart again.
    out.torn = 0.5 * smoothstep(0.76, 1.0, way) + 0.45 * smoothstep(0.18, 0.0, way);
    if low { out.torn = -1.0; }
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dx = dpdx(in.at) / vec2<f32>(8.0, 2.0);
    let dy = dpdy(in.at) / vec2<f32>(8.0, 2.0);
    let first = floor(in.when);
    let part = in.when - first;
    // Where the mist here comes from in this picture, and goes to in the next.
    let a = cell(in.at, first, in.row);
    let b = cell(in.at, (first + 1.0) % 8.0, in.row);
    let from_a = textureSampleGrad(art, art_sampler, a, dx, dy);
    let from_b = textureSampleGrad(art, art_sampler, b, dx, dy);
    let goes_a = (from_a.ba - 0.502) * 0.25 * part;
    let goes_b = (from_b.ba - 0.502) * 0.25 * (1.0 - part);
    let now = textureSampleGrad(art, art_sampler, cell(in.at - goes_a, first, in.row), dx, dy);
    let next = textureSampleGrad(art, art_sampler, cell(in.at + goes_b, (first + 1.0) % 8.0, in.row), dx, dy);
    let seen = mix(now.rg, next.rg, part);
    let is_low = in.torn < -0.5;
    // Its hem goes first when it comes apart, then its thin places.
    let torn = select(in.torn * (0.45 + 0.75 * in.at.y), 0.0, is_low);
    var thick = clamp((seen.x - torn) / (1.0 - torn * 0.8), 0.0, 1.0);
    var soft = 1.0;
    if is_low {
        let up = (in.at.y - 0.56) / 0.4;
        soft = smoothstep(0.0, 0.5, up) * smoothstep(1.0, 0.6, up);
        thick *= soft * 1.5;
    }
    let cover = (1.0 - exp(-thick * 4.3)) * in.much * soft;
    let bright = smoothstep(0.22, 0.9, seen.y);
    let fold = smoothstep(0.25, 0.9, thick);
    // The marrow's cold blue-green: nearly black in its own shade, pale only
    // along a fold that the light finds.
    var hue = mix(vec3<f32>(0.006, 0.05, 0.05), vec3<f32>(0.42, 0.98, 0.84), bright);
    hue += vec3<f32>(0.6, 0.75, 0.68) * bright * bright * fold;
    hue = mix(hue, vec3<f32>(0.03, 0.17, 0.16), in.far * 0.45);
    return vec4<f32>(hue * cover * air.look.x, cover * 0.8);
}

fn cell(at: vec2<f32>, picture: f32, row: f32) -> vec2<f32> {
    let inside = clamp(at, vec2<f32>(0.01, 0.005), vec2<f32>(0.99, 0.995));
    return (vec2<f32>(picture, row) + inside) / vec2<f32>(8.0, 2.0);
}
