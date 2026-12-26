// Pale Procession: tall shapes of mist that walk up beside the blade, from its
// heel to its point, one after another, and leave there; and thin mist behind
// it (ADR 0200, `air.rs`).
// Its painting (scripts/vfx/pale_procession_pack.py): R four of them side by
// side, heads on top; G noise that goes round both ways.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    // Seconds a walker takes along the blade, how many walk at once.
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
    // Which painting, and how far along its way it is.
    @location(1) @interpolate(flat) card: f32,
    @location(2) @interpolate(flat) way: f32,
    @location(3) @interpolate(flat) own: f32,
    // 1 on a blade at rest, 0 on one that runs or swings.
    @location(4) @interpolate(flat) calm: f32,
};

fn chance(x: f32) -> f32 {
    return fract(sin(x * 12.9898 + 4.1) * 43758.547);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let wide = length((model * vec4<f32>(v.across.xyz, 0.0)).xyz);
    // A blade that moves would smear them: they are gone at once, and back when
    // it rests. The faster of its two ends counts, for one may stand still.
    let before = get_previous_world_from_local(v.instance);
    let foot_was = (before * vec4<f32>(v.heel, 1.0)).xyz;
    let tip_was = (before * vec4<f32>(v.heel + v.blade, 1.0)).xyz;
    let speed = max(distance(foot_was, heel), distance(tip_was, heel + blade)) / max(globals.delta_time, 0.002);
    let calm = 1.0 - smoothstep(0.5, 1.6, speed);
    let t = globals.time;
    let many = max(air.extra.y, 1.0);
    let is_mist = v.card.x > many - 0.5;
    // An even file: each a step behind the one before.
    let turn = t / max(air.extra.x, 0.5) + v.card.x / many;
    let own = v.card.x * 5.17 + floor(turn) * 3.31 + f32(get_tag(v.instance) & 1023u) * 0.731;
    let way = fract(turn);
    let middle = heel + blade * 0.5;
    let eye = normalize(view.world_position - middle);
    let out_way = cross(eye, blade);
    let side = out_way / max(length(out_way), 1e-5);
    let along = normalize(blade);
    // They walk by turns to its left and right, some nearer, some further.
    let left = select(-1.0, 1.0, v.card.x % 2.0 > 0.5);
    // A step: it rises and leans a little with each.
    let step = way * 9.0 + own;
    let tall = min(wide, 0.05) * (2.5 + 1.9 * chance(own + 1.0));
    let off = wide * (1.15 + 0.5 * chance(own + 2.0)) * mix(1.0, 0.45, smoothstep(0.75, 1.1, way));
    let at = -0.02 + 1.1 * way;
    let foot = heel + blade * at + along * abs(sin(step * 3.1416)) * wide * 0.09
        + side * left * off - eye * wide * (1.6 + 1.2 * chance(own + 3.0));
    let lean = side * (0.22 * (chance(own + 5.0) - 0.5) + 0.05 * sin(step * 3.1416) - 0.1 * left * smoothstep(0.7, 1.0, way));
    // It is drawn out long as it leaves.
    let long = tall * (1.0 + 0.5 * smoothstep(0.8, 1.0, way));
    var world = foot + (along + lean) * long * (v.corner.y * 0.5 + 0.35)
        + side * tall * 0.135 * (0.75 + 0.6 * chance(own + 6.0)) * v.corner.x;
    if is_mist {
        // Thin mist that wells up behind the blade.
        let lies = heel + blade * (0.1 + 0.75 * way) - eye * wide * 1.4 + side * left * wide * 0.5;
        world = lies + (along * v.corner.y * 1.5 + side * v.corner.x) * min(wide, 0.05) * (1.5 + 0.9 * way);
    }
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = v.corner;
    // Below 0: mist. Each of the four figures, turned one way or the other.
    out.card = select(floor(chance(own + 4.0) * 3.99), -1.0, is_mist);
    out.at.x *= select(-1.0, 1.0, chance(own + 7.0) > 0.5);
    out.way = way;
    out.own = own;
    out.calm = calm;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let at = in.at * vec2<f32>(0.5, -0.5) + 0.5;
    let drift = vec2<f32>(at.x * 0.25 + in.own * 0.37, at.y * 0.55 - t * 0.09);
    let dx = dpdx(at);
    let dy = dpdy(at);
    let mist = sqrt(textureSampleGrad(art, art_sampler, fract(drift), dx * 0.5, dy * 0.5).g);
    let fine = sqrt(textureSampleGrad(art, art_sampler, fract(drift * 2.3 + vec2<f32>(0.3, -t * 0.06)), dx, dy).g);
    // The mist it is of moves in it, more toward its foot.
    let torn = (vec2<f32>(mist, fine) - 0.5) * vec2<f32>(0.08, 0.03) * (0.25 + at.y);
    let on = clamp(at + torn, vec2<f32>(0.02), vec2<f32>(0.98));
    let shape = textureSampleGrad(art, art_sampler, vec2<f32>((on.x + in.card) * 0.25, on.y), dx * 0.25, dy).r;
    if in.card < -0.5 {
        let round = clamp(1.0 - dot(in.at, in.at), 0.0, 1.0);
        let cloud = round * round * smoothstep(0.35, 0.85, mist * 0.7 + fine * 0.3) * sin(in.way * 3.1416) * in.calm;
        return vec4<f32>(vec3<f32>(0.16, 0.27, 0.2) * cloud * 0.5 * air.look.x, cloud * 0.22);
    }
    // It comes out of the guard and is gone at the point, from its foot up.
    let comes = smoothstep(0.0, 0.16, in.way);
    let goes = smoothstep(0.78, 1.0, in.way);
    // Some whole, some in rags already.
    let rags = goes * 1.15 + 0.32 * chance(in.own + 8.0);
    let holes = smoothstep(rags, rags + 0.35, mist * 0.65 + fine * 0.35 + 0.5 * (1.0 - at.y));
    let edge = smoothstep(1.0, 0.8, abs(in.at.x)) * smoothstep(1.0, 0.9, abs(in.at.y));
    let much = shape * (0.95 + 0.35 * mist) * comes * holes * edge * in.calm;
    let hue = mix(vec3<f32>(0.17, 0.32, 0.23), vec3<f32>(0.4, 0.58, 0.46), smoothstep(0.15, 0.9, much));
    return vec4<f32>(hue * much * 1.3 * air.look.x, min(much * 0.7, 0.55));
}
