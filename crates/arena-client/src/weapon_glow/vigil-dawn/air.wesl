// Vigil Dawn: shafts of light that break out of the cracks in the blade, and
// scraps of burning gold leaf in the air (ADR 0200, `air.rs`). Its painting
// (scripts/vfx/vigil_dawn_pack.py): over, eight scraps on black; under, four
// rays from their root out, R the ray, G the dust in it.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    // y: how long the rays at most (m); w: how bright they are.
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
    // Which painting; a ray's own strength, or how far through its life a
    // scrap is, plus 2.
    @location(1) @interpolate(flat) card: f32,
    @location(2) @interpolate(flat) life: f32,
};

const RAYS: i32 = 11;
const MANY: i32 = 9;
// Where the light in the cracks is strongest, as the pack script prints it:
// how many strips along the blade (0 to 2), which side of its middle, how
// strong.
const CRACKS = array<vec3<f32>, 9>(
    vec3<f32>(0.060, 0.41, 0.66),
    vec3<f32>(0.496, -0.16, 0.76),
    vec3<f32>(0.693, -0.59, 0.89),
    vec3<f32>(0.824, -0.28, 0.80),
    vec3<f32>(1.037, -0.30, 0.71),
    vec3<f32>(1.142, -0.56, 0.78),
    vec3<f32>(1.457, 0.65, 0.73),
    vec3<f32>(1.562, 0.81, 0.77),
    vec3<f32>(1.928, 0.37, 0.69),
);
// How long a strip is, in blade widths (`blade.rs`).
const STRIP: f32 = 5.94;

fn chance(x: f32) -> f32 {
    return fract(sin(x * 12.9898 + 4.1) * 43758.547);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let heel = (model * vec4<f32>(v.heel, 1.0)).xyz;
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let over = (model * vec4<f32>(v.across.xyz, 0.0)).xyz;
    let wide = length(over);
    let long = length(blade);
    let t = globals.time;
    let own = v.card.x * 7.31 + f32(get_tag(v.instance) & 1023u) * 0.731;
    var out: VertexOutput;
    out.at = v.corner;
    var world = heel;
    if i32(v.card.x) < RAYS {
        // `var`: WebGL2 reads no constant array at a changing place.
        var cracks = CRACKS;
        // Those that lie on this blade, clear of its point.
        let run = STRIP * 2.0 * wide / max(long, 1e-3);
        var on_it = 1;
        for (var k = 1; k < MANY; k++) {
            on_it += select(0, 1, cracks[k].x * run < 0.86);
        }
        let k = i32(v.card.x);
        let crack = cracks[k % on_it];
        let place = clamp(crack.x * run + 0.07 * (chance(own + 6.0) - 0.5), 0.02, 0.9);
        let root = heel + blade * place + over * crack.y * 0.6;
        let eye = normalize(view.world_position - root);
        let out_way = cross(eye, blade);
        let side = out_way / max(length(out_way), 1e-5);
        let up = normalize(cross(side, eye));
        // By turns to either side, leaning on toward the point; they drift.
        let left = select(-1.0, 1.0, (k + k / on_it) % 2 == 0);
        let angle = left * (0.45 + 0.85 * chance(own) + 0.14 * sin(t * (0.11 + 0.08 * chance(own + 1.0)) + own));
        let along = up * cos(angle) + side * sin(angle);
        let beside = side * cos(angle) - up * sin(angle);
        let reach = min(long * 0.6, air.extra.y) * (0.5 + 0.5 * chance(own + 2.0));
        let half = reach * (0.3 + 0.3 * chance(own + 3.0));
        // Behind the blade, so that it stays clear.
        world = root - eye * wide * 0.5 + along * reach * (v.corner.x * 0.5 + 0.5) + beside * half * v.corner.y;
        // A swing or a run leaves them behind: they fade until it rests.
        let was = (get_previous_world_from_local(v.instance) * vec4<f32>(v.heel + v.blade * 0.6, 1.0)).xyz;
        let calm = 1.0 - smoothstep(0.7, 2.4, distance(was, heel + blade * 0.6) / max(globals.delta_time, 0.002));
        out.card = 8.0 + floor(chance(own + 4.0) * 3.99);
        // Each comes and goes at its own pace.
        let breath = 0.5 + 0.5 * sin(t * (0.3 + 0.35 * chance(own + 5.0)) + own * 3.0);
        out.life = calm * (0.25 + 0.75 * chance(own + 7.0)) * (0.15 + 0.85 * breath);
    } else {
        let turn = t / (3.6 + 2.8 * chance(own)) + chance(own + 1.0);
        let round = floor(turn);
        let life = fract(turn) / 0.7;
        let c = own + round * 3.17;
        let middle = heel + blade * (0.08 + 0.85 * chance(c + 2.0));
        let eye = normalize(view.world_position - middle);
        let away = normalize(over) * select(-1.0, 1.0, chance(c + 3.0) > 0.5);
        let go = 1.0 - pow(1.0 - clamp(life, 0.0, 1.0), 2.0);
        let sway = sin(life * 5.0 + chance(c + 9.0) * 6.0) * wide * 0.25;
        let place = middle + away * (wide * (0.7 + go * (1.0 + 2.2 * chance(c + 4.0))) + sway)
            + eye * wide * (chance(c + 5.0) - 0.4) * 2.0
            + vec3<f32>(0.0, 1.0, 0.0) * wide * go * (0.2 + 1.8 * chance(c + 6.0));
        let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), eye));
        let up = cross(eye, right);
        let roll = chance(c + 7.0) * 6.28 + life * (chance(c + 8.0) - 0.5) * 3.0;
        // It tumbles: seen from its edge now and then.
        let tilt = cos(life * (3.0 + 4.0 * chance(c + 10.0)) + chance(c + 11.0) * 3.0);
        let q = vec2<f32>(v.corner.x * (0.22 + 0.78 * abs(tilt)), v.corner.y);
        let spun = vec2<f32>(q.x * cos(roll) - q.y * sin(roll), q.x * sin(roll) + q.y * cos(roll));
        let size = min(wide, 0.05) * (0.24 + 0.8 * pow(chance(c + 12.0), 2.0)) * select(0.0, 1.0, life < 1.0);
        world = place + (right * spun.x + up * spun.y) * size;
        out.card = floor(chance(c + 13.0) * 7.99);
        out.life = 2.0 + life;
    }
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let is_ray = in.card > 7.5;
    let cell = vec2<f32>(in.card % 4.0, floor(in.card / 4.0));
    let on_scrap = (cell + in.at * vec2<f32>(0.49, -0.49) + 0.5) / 4.0;
    let on_ray = vec2<f32>(in.at.x * 0.5 + 0.5, 0.5 + (in.card - 8.0 + in.at.y * 0.48 + 0.5) / 8.0);
    let painted = textureSample(art, art_sampler, select(on_scrap, on_ray, is_ray)).rgb;
    if is_ray {
        // Nearly white at the root, amber where it wears out.
        let hue = mix(vec3<f32>(1.0, 0.8, 0.48), vec3<f32>(1.0, 0.62, 0.24), in.at.x * 0.5 + 0.5);
        let ray = (painted.r * 2.6 + painted.g * 2.0) * in.life * air.extra.w;
        // It hides a little: over pale stone light alone is not seen.
        return vec4<f32>(hue * ray * 1.25 * air.look.x, min(ray * 0.2, 0.25));
    }
    let l = in.life - 2.0;
    let thick = max(painted.r, max(painted.g, painted.b));
    let dull = dot(painted, vec3<f32>(0.4, 0.4, 0.2));
    // It burns away, its thin and dark parts first.
    let left = 0.75 + 0.6 * dull - smoothstep(0.5, 1.0, l) * 1.35;
    let body = smoothstep(0.012, 0.04, thick) * smoothstep(0.0, 0.05, left) * smoothstep(0.0, 0.1, l);
    let burning = smoothstep(0.5, 0.95, painted.r - painted.b * 0.6) + smoothstep(0.2, 0.03, left) * 0.8;
    let light = painted * vec3<f32>(2.2, 1.8, 1.15) + vec3<f32>(3.6, 1.4, 0.25) * burning;
    return vec4<f32>(light * air.look.x, 1.0) * body;
}
