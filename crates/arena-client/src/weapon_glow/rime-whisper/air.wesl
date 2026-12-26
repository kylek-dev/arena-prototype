// Rime Whisper: a blizzard of its own (ADR 0200, `air.rs`). Hard wind tears
// powder snow off the blade and carries it away in long streaks, fast, thick and
// thin by turns. Each card is one veil: it begins upwind, passes behind the
// blade and points down the wind; one passes before it. The wind is the world's,
// level over the ground, and a runner's or a swing's snow is left behind.
// The picture (scripts/vfx/rime_whisper_wind.py) goes round both ways, across is
// with the wind: R powder, G grains, B the light on it, A powder from afar.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    // x: which edge, 1 or -1; y: how far the veils get, in blade widths; z: how
    // fast, in blade widths a second; w: how thick.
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
    // The way across to the blade's edge (half its width, m).
    @location(4) across: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    // Down the wind from the blade's middle and across it, in blade widths.
    @location(0) at: vec2<f32>,
    // Across the card, -1 to 1.
    @location(1) side: f32,
    // Which card, how hard it blows, how much of it is there, a number.
    @location(2) @interpolate(flat) now: vec4<f32>,
    // 1 for a short blade: its veils are thinner and more torn, or they would
    // make one white flag; more of the snow is grain.
    @location(3) @interpolate(flat) small: f32,
};

// How many blade widths the picture is long and high.
const TILE: vec2<f32> = vec2<f32>(9.0, 5.2);
// How far before the blade's middle a veil begins, in blade widths.
const BEFORE: f32 = 2.6;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let edge = (model * vec4<f32>(v.across.xyz, 0.0)).xyz * air.extra.x;
    let long = max(length(blade), 1e-4);
    let wide = clamp(length(edge) * 2.0, long * 0.1, long * 0.16);
    let k = v.card.x;
    let many = max(v.card.y, 1.0);
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    let t = globals.time + seed;

    // Spread over the blade, each drifting to and fro; the last one is before it.
    let veil = k > many - 1.5;
    var place = (k + 0.5) / (many - 1.0) + 0.06 * sin(t * 0.7 + k * 2.4);
    if (veil) { place = 0.5 + 0.34 * sin(t * 0.43 + 1.0); }
    let local = v.heel + v.blade * place;
    let root = (model * vec4<f32>(local, 1.0)).xyz;
    let was = (get_previous_world_from_local(v.instance) * vec4<f32>(local, 1.0)).xyz;
    let moved = (root - was) / max(globals.delta_time, 0.004);
    let fast = length(moved);

    // The wind blows level over the ground, a little down, across what is seen;
    // to the side the edge looks to, or the point of a blade held level. It is
    // the world's: a run or a swing leaves the snow behind, however it is held.
    let eye = normalize(view.world_position - root);
    let across = cross(vec3<f32>(0.0, 1.0, 0.0), eye);
    let right = across / max(length(across), 1e-3);
    let leans = clamp((dot(normalize(edge), right) + 0.7 * dot(blade, right) / long) * 5.0, -1.0, 1.0);
    let gust = 0.10 * sin(t * 0.83 + k * 1.3);
    let blows = right * leans + vec3<f32>(0.0, gust - 0.16, 0.0) - moved * 0.8;
    let flat_way = blows - eye * dot(blows, eye);
    let way = flat_way / max(length(flat_way), 1e-3);
    let over = cross(eye, way);
    // How squarely it meets the blade.
    let square = abs(dot(over, blade)) / long;

    let hard = clamp(0.62 + 0.30 * sin(t * 1.15 + k * 2.1 + sin(t * 0.61 + k)) + 0.16 * sin(t * 2.9 + k * 4.0), 0.25, 1.0);
    // A short blade's veils are as long for their length as a long one's.
    let short = clamp(pow(0.75 / long, 0.75), 1.0, 1.45);
    let reach = air.extra.y * short * (0.72 + 0.4 * hard) * (0.9 + 0.2 * fract(k * 0.618));
    let high = 0.27 * long / wide * sqrt(short) * select(1.0, 0.7, veil) * mix(0.5, 1.0, square);
    let down = mix(-BEFORE, reach, v.corner.x * 0.5 + 0.5);
    let deep = select(-(0.02 + 0.09 * fract(k * 0.382 + 0.2)), 0.035, veil);
    // They sink a little on their way and fan out.
    let fans = 1.0 + 0.35 * max(down, 0.0) / reach;
    let world = root + eye * deep + way * down * wide + over * v.corner.y * high * fans * wide
        - vec3<f32>(0.0, 0.012 * down * wide, 0.0);
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = vec2<f32>(down, v.corner.y * high * fans);
    out.side = v.corner.y;
    out.small = clamp((short - 1.0) / 0.35, 0.0, 1.0);
    out.now = vec4<f32>(k, hard, select(1.0, 0.4, veil) * mix(1.0, 0.45, smoothstep(9.0, 22.0, fast)), reach);
    return out;
}

// The picture at `at` in blade widths: the sampler does not go round, `fract`
// does.
fn wind(at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, size: f32) -> vec4<f32> {
    let tile = TILE * size;
    return textureSampleGrad(art, art_sampler, fract(at / tile), dx / tile, dy / tile);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let k = in.now.x;
    let hard = in.now.y;
    let dx = dpdx(in.at);
    let dy = dpdy(in.at);
    let down = max(in.at.x, 0.0);
    let gone = clamp(in.at.x / in.now.w, 0.0, 1.0);
    // It wavers, more the further it is out.
    let beat = 0.07 * down * (sin(down * 1.1 - t * 6.3 + k * 1.9) + 0.4 * sin(down * 2.7 - t * 11.0 + k));
    let run = t * air.extra.z * (0.86 + 0.09 * k);
    // Drawn out by its haste: long streaks, and long gaps between them.
    let p = vec2<f32>((in.at.x - run) * 0.42, in.at.y + beat + k * 0.71);
    let q = vec2<f32>((in.at.x - run * 0.71) * 0.6 + k * 2.3, in.at.y * 1.1 - beat * 0.6 + k * 1.37);
    let g = vec2<f32>((in.at.x - run * 1.25) * 0.55, in.at.y + beat * 0.8 + k * 1.93);
    let near_one = wind(p, dx * vec2<f32>(0.42, 1.0), dy * vec2<f32>(0.42, 1.0), 1.0);
    let large = wind(q, dx * vec2<f32>(0.6, 1.1), dy * vec2<f32>(0.6, 1.1), 2.6);
    let fine = wind(g, dx * vec2<f32>(0.55, 1.0), dy * vec2<f32>(0.55, 1.0), 0.8);
    // From afar only the soft of it: fine threads would turn to scribbles.
    let texels = max(length(dx), length(dy)) * 1320.0 / TILE.x;
    let afar = smoothstep(2.0, 6.0, texels);
    let powder = mix(near_one.a * 0.44 + large.a * 0.5 + near_one.r * 0.22 + large.r * 0.12, near_one.a * 0.4 + large.a * 0.66, afar);
    let light = mix(near_one.b, large.b, 0.4);

    // It comes from upwind, thin, passes behind the blade, is thickest where it
    // is torn off the edge, and ends in shreds.
    let begins = smoothstep(0.0, 1.5, in.at.x + BEFORE - 1.55 * (1.0 - powder) - 0.9 * fract(k * 0.618) + 0.8 * in.small);
    let torn_off = mix(mix(0.7, 1.05, in.small), 1.2, smoothstep(-0.7, 0.35, in.at.x));
    let edges = 1.0 - smoothstep(0.2, 1.0, abs(in.side + 0.18 * sin(down * 1.6 - t * 4.1 + k * 3.0)));
    let here = begins * torn_off * edges * (1.0 - smoothstep(0.05, 1.0, gone));
    let thick = here * (0.5 + 0.5 * hard);
    let level = mix(0.62, -0.12, thick) + 0.15 * in.small;
    // Streaks of grain, never smooth like hair, in a thin smoke of the finest.
    let rough = mix(clamp(0.45 + 0.9 * max(fine.g, near_one.g) + 0.5 * fine.r, 0.0, 1.15), 0.9, smoothstep(0.8, 3.0, texels));
    let streaks = smoothstep(level, level + 0.62, powder) * smoothstep(0.0, 0.6, here) * rough * 0.85;
    let smoke = smoothstep(0.12, 0.85, large.a) * smoothstep(0.05, 0.95, here) * mix(0.34, 0.46, smoothstep(0.8, 3.0, texels));
    let cover = (streaks * (1.0 - 0.15 * in.small) + smoke * (1.0 - 0.6 * in.small) * (1.0 - streaks)) * in.now.z * air.extra.w;
    // Grain flies in the streaks, not in the gaps.
    let grains = max((1.0 + 1.6 * in.small) * (near_one.g * near_one.g + 0.8 * fine.g * fine.g) * smoothstep(0.0, 0.5, here) * smoothstep(level - 0.15 - 0.1 * in.small, level + 0.35, powder)
        * (0.5 + 0.9 * hard) * (1.0 - smoothstep(0.8, 3.0, texels)) * in.now.z, 0.0);

    let shade = mix(vec3<f32>(0.24, 0.31, 0.44), vec3<f32>(0.96, 1.05, 1.18), smoothstep(0.15, 0.95, light) * (0.55 + 0.45 * smoothstep(0.1, 0.7, powder)));
    let hides = clamp(cover, 0.0, 0.88);
    let all = clamp(hides + grains * (1.0 - hides), 0.0, 1.0);
    return vec4<f32>((shade * hides + vec3<f32>(1.1, 1.2, 1.32) * grains * (1.0 - hides * 0.5)) * air.look.x, all);
}
