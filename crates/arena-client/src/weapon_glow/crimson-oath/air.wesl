// Crimson Oath (ADR 0200, `air.rs`): sheets and torn ropes of blood that hang
// in the air round the blade. Each comes together from threads, is drawn out,
// tears, sags and is gone in drops. The painting (scripts/vfx/
// crimson_oath_sheets.py): two films of a liquid, eight frames of 512 each; R
// how thick (its root), G and B the way the skin faces across and down.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals, lights};

// How long one lasts (s).
const LASTS: f32 = 4.6;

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
    // Which film, how far through it, how much of it is there, its number.
    @location(1) @interpolate(flat) film: vec4<f32>,
    @location(2) world: vec3<f32>,
    @location(3) @interpolate(flat) right: vec3<f32>,
    @location(4) @interpolate(flat) up: vec3<f32>,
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
    let along = (v.card.x + 0.15 + 0.7 * chance(n)) / v.card.y * 0.92;
    let hand = select(-1.0, 1.0, (v.card.x + floor(run)) % 2.0 > 0.5);
    let size = (0.062 + 0.153 * length(blade)) * (0.75 + 0.5 * chance(n + 1.0));
    let root = (model * vec4<f32>(v.heel + v.blade * along, 1.0)).xyz;
    let see = normalize(view.world_position - root);
    let flat_over = over - see * dot(over, see);
    let sideways = flat_over / max(length(flat_over), 1e-4) * hand;
    // It wanders round the blade, and sags the more the older it is.
    let away = 0.25 + 0.5 * chance(n + 2.0) + 0.25 * life;
    var middle = root + sideways * size * away - see * (0.05 + 0.05 * chance(n + 4.0))
        + vec3<f32>(0.0, 1.0, 0.0) * size * (0.1 - 0.7 * life * life);
    let roll = (chance(n + 3.0) - 0.5) * 2.4 + (life - 0.5) * (chance(n + 6.0) - 0.5) * 1.1;
    let level = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), see));
    let lift = cross(see, level);
    let right = level * cos(roll) + lift * sin(roll);
    let up = lift * cos(roll) - level * sin(roll);
    // It hangs back from a moving blade, drawn out along the way.
    let before = (get_previous_world_from_local(v.instance) * vec4<f32>(v.heel + v.blade * along, 1.0)).xyz;
    var lag = (before - root) / max(globals.delta_time, 0.004) * 0.08;
    lag *= min(1.0, size * 1.4 / max(length(lag), 1e-4));
    let turned = select(-1.0, 1.0, chance(n + 5.0) > 0.5);
    let q = right * v.corner.x * turned + up * v.corner.y;
    let far = 0.6 + 0.6 * dot(q, lag) / max(length(lag), 1e-4);
    var out: VertexOutput;
    out.world = middle + q * size + lag * max(far, 0.0);
    out.clip = view.clip_from_world * vec4<f32>(out.world, 1.0);
    out.at = v.corner;
    out.film = vec4<f32>(v.card.x % 2.0, life, smoothstep(0.0, 0.22, life) * smoothstep(1.0, 0.6, life), n);
    out.right = right * turned;
    out.up = up;
    return out;
}

fn cell(k: f32, spot: vec2<f32>) -> vec2<f32> {
    return (vec2<f32>(k % 4.0, floor(k / 4.0)) + spot) / 4.0;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let spot = in.at * vec2<f32>(0.497, -0.497) + 0.5;
    let frame = clamp(in.film.y, 0.0, 0.999) * 7.0;
    let first = in.film.x * 8.0 + floor(frame);
    let one = textureSample(art, art_sampler, cell(first, spot)).rgb;
    let two = textureSample(art, art_sampler, cell(first + 1.0, spot)).rgb;
    let mixed = mix(one, two, smoothstep(0.0, 1.0, fract(frame)));
    // Coming and going it is thinner everywhere: only its ropes are left.
    let thick = max(mixed.r - (1.0 - in.film.z) * 0.75 - 0.07, 0.0);
    let rim = smoothstep(0.05, 0.17, thick);
    let lean = (mixed.gb * 2.0 - 1.0) * vec2<f32>(1.0, -1.0);
    // Red only where a sheet is thin and flat, not where a thick one ends.
    let thin = 1.0 - smoothstep(0.35, 0.85, length(lean));
    let see = normalize(view.world_position - in.world);
    let n = normalize(in.right * lean.x + in.up * lean.y + see * sqrt(max(1.0 - dot(lean, lean), 0.06)));
    // What so much blood lets through: near black where it is thick.
    let deep = thick * thick * 7.0;
    let clear = exp(-deep * vec3<f32>(0.9, 9.0, 8.0));
    let sun = lights.directional_lights[0];
    let daylight = sun.color.rgb * view.exposure;
    let ambient = lights.ambient_color.rgb * view.exposure;
    let gathered = pow(clamp(dot(-n, sun.direction_to_light) * 0.5 + 0.5, 0.0, 1.0), 2.5);
    let behind = vec3<f32>(1.0, 0.045, 0.04) * 0.06 + daylight * gathered * 0.12 + ambient * 0.09;
    let day = 0.25 + 1.2 * dot(ambient + daylight * 0.05, vec3<f32>(0.33));
    let mirrored = reflect(-see, n);
    let window = pow(smoothstep(0.80, 1.0, mirrored.y), 2.0);
    let glint = pow(clamp(dot(n, normalize(sun.direction_to_light + see)), 0.0, 1.0), 120.0);
    let wet = vec3<f32>(0.9, 0.80, 0.80) * day * window * 0.34 + daylight * glint * 0.55;
    let cover = rim * clamp(0.62 + deep * 0.5 + 0.3 * (1.0 - thin), 0.0, 0.97);
    return vec4<f32>(((behind * clear * vec3<f32>(0.85, 0.2, 0.2) + vec3<f32>(0.027, 0.0004, 0.0009) * (0.6 + 0.8 * clamp(n.y, 0.0, 1.0))) * mix(0.5, 1.0, thin) + wet * smoothstep(0.10, 0.26, thick)) * rim * air.look.x, cover);
}
