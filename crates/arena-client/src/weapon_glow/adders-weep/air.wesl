// Adder's Weep (ADR 0200, `air.rs`): heavy fumes that boil off the slime, roll
// over and pour down, straight down in the world however the blade is held.
// The painting (scripts/vfx/adders_weep_fumes.py): 16 frames of 512 of one
// simulated cloud; R how thick, G light from above, B light from the slime.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

// How long a cloud lasts (s), and where in its card it wells out.
const LASTS: f32 = 4.4;
const ROOT: vec2<f32> = vec2<f32>(0.0, 0.56);
// The last few cards are thin strands that pour down past the guard.
const STRANDS: f32 = 3.0;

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
    // How far through its life, how much of it there is, another hue for each.
    @location(1) @interpolate(flat) life: vec3<f32>,
};

fn chance(x: f32) -> f32 {
    return fract(sin(x * 12.9898 + 4.1) * 43758.547);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let over = (model * vec4<f32>(v.across.xyz, 0.0)).xyz;
    let own = v.card.x + f32(get_tag(v.instance) & 1023u) * 0.731;
    let run = globals.time / LASTS + v.card.x * 0.618;
    let life = fract(run);
    let n = own * 5.3 + floor(run) * 3.71;
    // Each has its own stretch of the slime; left and right by turns.
    let clouds = v.card.y - STRANDS;
    let strand = v.card.x > clouds - 0.5;
    let along = select(0.12 + 0.88 * (v.card.x + 0.15 + 0.7 * chance(n)) / clouds, 0.1 * chance(n), strand);
    let hand = select(-1.0, 1.0, (v.card.x + floor(run)) % 2.0 > 0.5);
    let size = (0.08 + 0.160 * length(blade)) * (0.6 + 0.75 * chance(n + 1.0) * chance(n + 9.0) + 0.2 * chance(n + 1.0));
    let spine = (model * vec4<f32>(v.heel + v.blade * along, 1.0)).xyz;
    let root = spine + over * hand * select(0.8, 0.5 + 1.1 * chance(n + 8.0), strand);
    let see = normalize(view.world_position - root);
    let level = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), see));
    let lift = cross(see, level);
    let lies = v.corner - ROOT;
    // It pours: the older, the longer it is drawn down.
    let lean = (chance(n + 2.0) - 0.5) * select(1.0, 0.24, strand);
    let drawn = select(vec2<f32>(1.0, 1.0 + 0.35 * life), vec2<f32>(0.42 - 0.12 * life, 0.9 + 0.7 * life), strand);
    let beside = (level * cos(lean) + lift * sin(lean)) * select(-1.0, 1.0, chance(n + 3.0) > 0.5);
    let up = lift * cos(lean) - level * sin(lean);
    // It is heavy: it hangs behind a moving blade, the lower the farther.
    let before = (get_previous_world_from_local(v.instance) * vec4<f32>(v.heel + v.blade * along, 1.0)).xyz;
    var lag = (before - spine) / max(globals.delta_time, 0.004) * 0.09;
    lag *= min(1.0, size * 1.3 / max(length(lag), 1e-4));
    let world = root - see * (0.05 + 0.04 * chance(n + 4.0)) + (beside * lies.x * drawn.x + up * lies.y * drawn.y) * size
        + lag * clamp(-lies.y * 0.7, 0.0, 1.0);
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = v.corner;
    out.life = vec3<f32>(life, smoothstep(0.0, 0.07, life) * smoothstep(1.0, 0.7, life) * select(1.0, 0.8, strand), chance(n + 6.0));
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let frame = clamp(in.life.x, 0.0, 0.999) * 15.0;
    let k = floor(frame);
    let spot = in.at * vec2<f32>(0.497, -0.497) + 0.5;
    let early = textureSample(art, art_sampler, (vec2<f32>(k % 4.0, floor(k / 4.0)) + spot) / 4.0).rgb;
    let late = textureSample(art, art_sampler, (vec2<f32>((k + 1.0) % 4.0, floor((k + 1.0) / 4.0)) + spot) / 4.0).rgb;
    let cloud = mix(early, late, fract(frame));
    let cover = cloud.r * in.life.y * 0.97;
    // Bottle green in its folds, sick yellow-green where light falls on it.
    let dark = vec3<f32>(0.007, 0.013, 0.002);
    let sick = mix(vec3<f32>(0.110, 0.145, 0.016), vec3<f32>(0.160, 0.155, 0.020), in.life.z);
    var color = mix(dark, sick, clamp(cloud.g * cloud.g * 1.2, 0.0, 1.0));
    color += vec3<f32>(0.10, 0.26, 0.012) * cloud.b * (1.0 - 0.6 * in.life.x);
    return vec4<f32>(color * cover * air.look.x, cover);
}
