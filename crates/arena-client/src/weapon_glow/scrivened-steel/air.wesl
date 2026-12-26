// Scrivened Steel (ADR 0200, `air.rs`): ink let into water round the blade, with
// burning signs adrift in it that light it from inside. Each cloud leaves the blade on one side, rises, rolls
// over and thins. The painting (scripts/vfx/scrivened_steel_ink.py) is a grid
// of 512: 12 frames of one simulated cloud (R how thick, G light from above, B
// light from the sign in its middle); in the lowest row, 256 each, 8 signs (R the stroke, G
// the light round it, B when the pen was there).
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> air: Air;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

// How long a cloud lasts (s).
const LASTS: f32 = 6.4;
// Where a cloud leaves the blade, and where its sign is, in its card (-1 to 1).
const ROOT: vec2<f32> = vec2<f32>(0.03, -0.5);
const LAMP: vec2<f32> = vec2<f32>(0.0, 0.16);
// The last few cards are a thin veil along the blade that joins the clouds.
const VEILS: f32 = 3.0;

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
    // How far through its life, 0 to 1, and how much of it there is.
    @location(1) @interpolate(flat) life: vec2<f32>,
    // Which sign it carries, and how brightly that burns.
    @location(2) @interpolate(flat) sign: vec2<f32>,
};

fn chance(x: f32) -> f32 {
    return fract(sin(x * 12.9898 + 4.1) * 43758.547);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let over = (model * vec4<f32>(v.across.xyz, 0.0)).xyz;
    // Another number for every weapon in the world, the same all its life.
    let own = v.card.x + f32(get_tag(v.instance) & 1023u) * 0.731;
    let run = globals.time / LASTS + v.card.x * 0.618;
    let life = fract(run);
    let n = own * 5.3 + floor(run) * 3.71;
    // Each has its own stretch of the blade; left and right by turns.
    let clouds = v.card.y - VEILS;
    let veil = v.card.x > clouds - 0.5;
    let along = select((v.card.x + 0.15 + 0.7 * chance(n)) / clouds * 0.94,
        (v.card.x - clouds + 0.35 + 0.3 * chance(n)) / VEILS * 0.96, veil);
    let hand = select(-1.0, 1.0, (v.card.x + floor(run)) % 2.0 > 0.5);
    let size = (0.07 + 0.172 * length(blade)) * (0.8 + 0.45 * chance(n + 1.0));
    let root = (model * vec4<f32>(v.heel + v.blade * along, 1.0)).xyz;
    let see = normalize(view.world_position - root);
    let flat_over = over - see * dot(over, see);
    let sideways = flat_over / max(length(flat_over), 1e-4) * hand;
    let level = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), see));
    let lift = cross(see, level);
    // Out from the blade and up; one in three goes down, as ink does.
    let climbs = select(0.75, -0.5, chance(n + 7.0) < 0.38);
    let rise = normalize(sideways * (0.75 + 0.6 * chance(n + 2.0)) + lift * climbs);
    let beside = cross(rise, see) * select(-1.0, 1.0, chance(n + 3.0) > 0.5);
    let lies = v.corner - ROOT;
    // Its far end lags behind a moving blade.
    let before = (get_previous_world_from_local(v.instance) * vec4<f32>(v.heel + v.blade * along, 1.0)).xyz;
    var lag = (before - root) / max(globals.delta_time, 0.004) * 0.09;
    lag *= min(1.0, size * 1.3 / max(length(lag), 1e-4));
    var world = root - see * (0.05 + 0.03 * chance(n + 4.0)) + (beside * lies.x + rise * lies.y) * size
        + lag * clamp(lies.y * 0.6, 0.0, 1.0);
    if veil {
        let far_way = normalize(blade - see * dot(blade, see) + lift * 1e-4);
        world = root - see * 0.1 + far_way * v.corner.y * length(blade) * 0.3
            + cross(far_way, see) * v.corner.x * hand * size * 0.8 + lag * 0.4;
    }
    // Two clouds of three carry a sign.
    let burns = select(0.0, 1.0, chance(n + 5.0) < 0.67 && !veil)
        * (0.75 + 0.25 * sin(globals.time * 7.0 + n) * sin(globals.time * 4.3 + n * 2.0));
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = v.corner;
    out.life = vec2<f32>(life, smoothstep(0.0, 0.07, life) * smoothstep(1.0, 0.7, life) * select(1.0, 0.5, veil));
    out.sign = vec2<f32>(floor(chance(n + 6.0) * 7.99), burns);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let l = in.life.x;
    // Which frame of the cloud, and the next.
    let frame = clamp(l, 0.0, 0.999) * 11.0;
    let k = floor(frame);
    let one = vec2<f32>(k % 4.0, floor(k / 4.0));
    let two = vec2<f32>((k + 1.0) % 4.0, floor((k + 1.0) / 4.0));
    let spot = in.at * vec2<f32>(0.497, -0.497) + 0.5;
    let early = textureSample(art, art_sampler, (one + spot) / 4.0).rgb;
    let late = textureSample(art, art_sampler, (two + spot) / 4.0).rgb;
    // The sign rises with the cloud and sways a little.
    let sign_at = (in.at - LAMP - vec2<f32>(0.05 * sin(l * 9.0), 0.04 - 0.8 * (1.0 - l) * (1.0 - l))) / 0.115;
    let inside = clamp(sign_at, vec2<f32>(-0.98), vec2<f32>(0.98));
    let written = textureSample(art, art_sampler, (vec2<f32>(in.sign.x, 7.0) + inside * vec2<f32>(0.5, -0.5) + 0.5) / 8.0).rgb;
    let cloud = mix(early, late, fract(frame));
    let cover = cloud.r * in.life.y;
    // Black where it is thick, violet where light comes through.
    let lit = cloud.g * cloud.g * (1.0 - 0.65 * cover) * 1.3;
    var color = mix(vec3<f32>(0.004, 0.003, 0.008), vec3<f32>(0.078, 0.052, 0.12), clamp(lit, 0.0, 1.0));
    // The pen writes it, it burns, it dies.
    let pen = smoothstep(0.14, 0.36, l) * 1.1;
    let heat = in.sign.y * smoothstep(0.86, 0.5, l) * smoothstep(0.14, 0.3, l);
    color += vec3<f32>(2.2, 0.62, 0.06) * cloud.b * cloud.b * heat;
    let there = smoothstep(written.b - 0.02, written.b + 0.06, pen) * heat;
    let fresh = exp(-max(pen - written.b, 0.0) * 6.0);
    let stroke = written.r * there;
    let fire = mix(vec3<f32>(1.7, 0.36, 0.035), vec3<f32>(3.0, 1.5, 0.5), fresh * 0.8) * stroke
        + vec3<f32>(0.6, 0.13, 0.015) * written.g * written.g * there * 0.5;
    return vec4<f32>(color * cover * (1.0 - stroke) + fire * air.look.x, max(cover, stroke * 0.8));
}
