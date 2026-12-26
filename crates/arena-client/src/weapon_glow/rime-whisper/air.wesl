// Rime Whisper: a blizzard of its own (ADR 0200, `air.rs`). Hard wind tears
// powder snow off one edge of the blade and carries it away sideways in long
// veils, fast, thick and thin by turns. Each card is one veil: it begins just
// before the blade, a little behind it, and points down the wind. The wind is
// the weapon's own and the air it moves through, so a runner's veils bend back.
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
};

// How many blade widths the picture is long and high.
const TILE: vec2<f32> = vec2<f32>(9.0, 5.2);
// How far before the blade's middle a veil begins, in blade widths.
const BEFORE: f32 = 1.5;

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

    // The wind as it is seen; one that comes at the eye goes aside.
    let eye = normalize(view.world_position - root);
    let aside = cross(blade / long, eye);
    let blows = normalize(edge) + aside * 0.15 * sign(dot(aside, edge) + 1e-4) - moved * 0.8;
    let flat_way = blows - eye * dot(blows, eye);
    let way = flat_way / max(length(flat_way), 1e-3);
    let over = cross(eye, way);

    let hard = clamp(0.62 + 0.30 * sin(t * 1.15 + k * 2.1 + sin(t * 0.61 + k)) + 0.16 * sin(t * 2.9 + k * 4.0), 0.25, 1.0);
    // A short blade's veils are as long for their length as a long one's.
    let short = clamp(pow(0.75 / long, 0.75), 1.0, 1.6);
    let reach = air.extra.y * short * (0.72 + 0.4 * hard) * (0.9 + 0.2 * fract(k * 0.618));
    let high = 0.27 * long / wide * sqrt(short) * select(1.0, 0.7, veil);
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
    out.now = vec4<f32>(k, hard, select(1.0, 0.4, veil) * mix(1.0, 0.3, smoothstep(4.0, 10.0, fast)), reach);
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
    // It beats like a cloth, more the further it is out.
    let beat = 0.16 * down * (sin(down * 1.1 - t * 6.3 + k * 1.9) + 0.4 * sin(down * 2.7 - t * 11.0 + k)) * 0.55;
    let run = t * air.extra.z * (0.86 + 0.09 * k);
    let p = vec2<f32>(in.at.x - run, in.at.y + beat + k * 0.71);
    let q = vec2<f32>(in.at.x - run * 0.71 + k * 2.3, in.at.y * 1.1 - beat * 0.6 + k * 1.37);
    let near_one = wind(p, dx, dy, 1.55);
    let large = wind(q, dx, dy, 3.1);
    // From afar only the soft of it: fine threads would turn to scribbles.
    let texels = max(length(dx), length(dy)) * 1320.0 / TILE.x;
    let afar = smoothstep(2.0, 6.0, texels);
    let powder = mix(near_one.a * 0.34 + large.a * 0.56 + (near_one.r + large.r) * 0.22, near_one.a * 0.4 + large.a * 0.66, afar);
    let light = mix(near_one.b, large.b, 0.4);

    // Thick where it is torn off the blade, then thinner, at last only shreds.
    let begins = smoothstep(-BEFORE, 0.2, in.at.x - 0.8 * large.a);
    let edges = 1.0 - smoothstep(0.25, 1.0, abs(in.side + 0.18 * sin(down * 1.6 - t * 4.1 + k * 3.0)));
    let here = begins * edges * (1.0 - smoothstep(0.2, 1.0, gone));
    // The powder hangs between its veils as well: never bare shreds.
    let thick = here * (0.5 + 0.5 * hard);
    let level = mix(0.52, -0.07, thick);
    let cover = smoothstep(level, level + 0.66, powder) * smoothstep(0.0, 0.7, here) * in.now.z * air.extra.w;
    let grains = near_one.g * near_one.g * smoothstep(0.0, 0.5, here) * (0.35 + 0.9 * hard) * (1.0 - smoothstep(0.8, 3.0, texels)) * in.now.z;

    let shade = mix(vec3<f32>(0.24, 0.31, 0.44), vec3<f32>(0.96, 1.05, 1.18), smoothstep(0.15, 0.95, light) * (0.55 + 0.45 * smoothstep(0.1, 0.7, powder)));
    let hides = clamp(cover, 0.0, 0.88);
    let all = clamp(hides + grains * (1.0 - hides), 0.0, 1.0);
    return vec4<f32>((shade * hides + vec3<f32>(1.1, 1.2, 1.32) * grains * (1.0 - hides * 0.5)) * air.look.x, all);
}
