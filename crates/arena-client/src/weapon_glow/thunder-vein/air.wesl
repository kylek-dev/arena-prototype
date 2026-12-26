// Thunder Vein's bolts (ADR 0200, `air.rs`): each card carries one bolt of the
// atlas (scripts/vfx/thunder_vein_bolts.py), rooted on the blade. It is born,
// strikes again and dies on its own clock, then comes back as another bolt
// elsewhere. Cards 0 and 1 run along the blade and take turns, so one is
// always alive; 2 to 8 fork out of it, spread over its length and both its
// sides; the rest are small and quick. None goes round the point.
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
    @location(0) at: vec2<f32>,
    // How far through its life (0 to 1), how violet, how strong, a number of
    // its own.
    @location(1) @interpolate(flat) now: vec4<f32>,
};

fn rand(a: f32, b: f32) -> f32 {
    var p = fract(vec3<f32>(a, b, a + 3.7) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let wide = length((model * vec4<f32>(v.across.xyz, 0.0)).xyz);
    let long = max(length(blade), 1e-4);
    let up = blade / long;
    let eye = normalize(view.world_position - (heel + blade * 0.5));
    let out_way = cross(up, eye);
    let side = out_way / max(length(out_way), 1e-4);
    let front = cross(side, up);

    let k = v.card.x;
    // Another number for every weapon in the world, the same all its life.
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    let runner = k < 1.5;
    let great = !runner && k < 8.5;
    // How long between two births, and how long it lives (s).
    var every = 0.5 + 0.09 * (k - 9.0);
    var lives = 0.3;
    if (runner) { every = 1.3; lives = 0.9; }
    if (great) { every = 1.0 + 0.12 * (k - 2.0); lives = 0.7; }
    let clock = globals.time + seed * 7.0 + select(k * 0.37, k * every * 0.5, runner);
    let n = floor(clock / every) % 997.0;
    let key = k * 31.0 + seed;
    // It comes at no fixed beat.
    let late = select(rand(n, key + 9.0) * (every - lives), 0.0, runner);
    let age = (clock - floor(clock / every) * every - late) / lives;

    let r = vec4<f32>(rand(n, key + 1.0), rand(n, key + 2.0), rand(n, key + 3.0), rand(n, key + 4.0));
    // The great ones share out the two sides, or all may stand on one.
    let way = select(select(-1.0, 1.0, r.x > 0.5), (k % 2.0) * 2.0 - 1.0, great);
    let flip = select(-1.0, 1.0, rand(n, key + 5.0) > 0.5);
    var root: vec3<f32>;
    var along: vec3<f32>;
    var rise = 0.5;
    var size: vec2<f32>;
    var cell: vec4<f32>;
    let toward = front * (v.across.w + 0.006);
    // Longer on a longer blade.
    let grown = sqrt(long / 0.4);
    if (runner) {
        let reach = long * (0.6 + 0.24 * r.y);
        let begin = select(0.88, 0.0, way > 0.0);
        root = heel + blade * begin + side * wide * (r.z - 0.5) * 0.5 + toward;
        along = normalize(up * way + side * (r.w - 0.5) * 0.1);
        size = vec2<f32>(reach, max(reach * 0.25, wide * 2.4));
        cell = vec4<f32>(floor(r.w * 1.999) * 0.5, 0.75, 0.5, 0.125);
    } else if (great) {
        let reach = (0.19 + 0.085 * r.y) * grown;
        // Each time another seventh of the blade; from low on it they
        // rise, from high on it they also go down.
        let place = 0.05 + 0.78 * (((k * 3.0 + n * 2.0) % 7.0) + rand(n, key + 6.0)) / 7.0;
        let turn = mix(mix(0.65, 1.05, place), mix(1.6, 2.4, place), r.z);
        root = heel + blade * place - side * way * wide * 0.15 + toward;
        along = up * cos(turn) + side * way * sin(turn);
        size = vec2<f32>(reach, reach * 0.5);
        let which = floor(r.w * 5.999);
        cell = vec4<f32>((which % 2.0) * 0.5, floor(which * 0.5) * 0.25, 0.5, 0.25);
    } else {
        let which = floor(r.w * 3.999);
        let home = (k % 2.0) < 0.5;
        // The home ones stay below the point.
        let reach = min((0.11 + 0.1 * r.y) * grown, select(1.0, 0.32, home) * long);
        let place = 0.04 + select(0.76, 0.56, home) * rand(n, key + 6.0);
        // The home ones stand on the edge like a handle; the others leap
        // off the face.
        let turn = mix(0.35, 1.3, r.z);
        root = heel + blade * place + side * way * wide * select(0.1, 0.5, home) + toward;
        along = select(up * cos(turn) + side * way * sin(turn), up, home);
        rise = select(0.5, 0.1, home);
        size = vec2<f32>(reach, max(reach * 0.26, wide * 0.55));
        cell = vec4<f32>((floor(which * 0.5) * 2.0 + select(0.0, 1.0, home)) * 0.25,
            0.875 + (which % 2.0) * 0.0625, 0.25, 0.0625);
    }
    // Up in the picture is away from the blade for the home ones.
    var over = cross(front, along);
    over *= select(flip, sign(dot(over, side) * way + 1e-4), rise < 0.4);
    let at = v.corner * 0.5 + 0.5;
    var world = root + along * at.x * size.x + over * (at.y - rise) * size.y;
    if (age < 0.0 || age > 1.0) { world = root; }

    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = cell.xy + cell.zw * (vec2<f32>(at.x, 1.0 - at.y) * 0.992 + 0.004);
    out.now = vec4<f32>(age, rand(n, key + 7.0), select(select(0.8, 1.15, great), 1.0, runner), r.y * 40.0);
    return out;
}

const TEAL: vec3<f32> = vec3<f32>(0.10, 0.48, 1.0);
const BLUE: vec3<f32> = vec3<f32>(0.10, 0.32, 1.0);
const VIOLET: vec3<f32> = vec3<f32>(0.42, 0.14, 1.0);

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Core, the light round it, when the leader gets there; and the current.
    let bolt = textureSample(art, art_sampler, in.at);
    let age = in.now.x;
    let reach = age / 0.13;
    // A leader feels its way out, bright at its tip.
    let lead = smoothstep(reach + 0.02, reach - 0.12, bolt.b) * (0.4 + 0.7 * smoothstep(0.16, 0.0, reach - bolt.b)) * step(age, 0.13);
    // Then all of it at once; then its main limbs once or twice more.
    let main_limbs = smoothstep(0.22, 0.6, bolt.a);
    let flash = step(0.13, age) * exp(-max(age - 0.13, 0.0) * 7.0);
    let again = step(0.42, age) * exp(-max(age - 0.42, 0.0) * 9.0) * 0.8
        + step(0.66, age) * exp(-max(age - 0.66, 0.0) * 9.0) * 0.55;
    // Between strokes it glows on, and at last breaks up,
    // from its far ends home; what is left of it holds to the steel.
    let gone = smoothstep(0.62, 1.0, age);
    let torn = 0.09 * sin(bolt.b * 61.0 + in.now.w) * sin(bolt.b * 23.0 + in.now.w * 1.7);
    let left = 1.35 * (1.0 - gone);
    let broken = smoothstep(left, left - 0.22, bolt.b + torn);
    let glows = step(0.13, age) * 0.42 * main_limbs * (1.0 - gone);
    let power = (lead * 0.7 + flash * (0.5 + 0.5 * smoothstep(0.05, 0.4, bolt.a)) + (again + glows) * main_limbs * broken) * in.now.z;

    let far = smoothstep(0.05, 0.9, bolt.b);
    let hue = mix(mix(TEAL, BLUE, smoothstep(0.0, 0.35, bolt.b)), VIOLET, clamp(in.now.y * 1.5 - 0.45 + 0.4 * far, 0.0, 0.95));
    let halo = bolt.g * bolt.g;
    let hot = mix(hue, vec3<f32>(0.86, 0.93, 1.0), smoothstep(0.1, 0.7, bolt.r));
    let light = (hot * bolt.r * 6.5 + hue * (halo * 3.6 + max(bolt.g - 0.22, 0.0) * 0.9) * smoothstep(0.10, 0.30, bolt.g)) * power;
    // It hides a little of a pale floor, or its colour is lost there.
    let hides = clamp((max(bolt.g - 0.2, 0.0) * 0.85 + bolt.r * 0.5) * power, 0.0, 0.75);
    return vec4<f32>(light * air.look.x, hides);
}
