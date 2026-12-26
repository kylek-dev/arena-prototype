// Scrivened Steel: burnt strokes that come off the blade (ADR 0200, `air.rs`).
// Each peels off where the pen has been, turns, hangs a moment and burns up
// from its edges. Its painting (scripts/vfx/scrivened_steel_pack.py): R what
// still glows, G how the light lies on it, B its body.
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
    @location(1) @interpolate(flat) card: f32,
    // How far through its life, 0 to 1.
    @location(2) @interpolate(flat) life: f32,
};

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
    // Another number for every weapon in the world, the same all its life.
    let own = v.card.x * 7.31 + f32(get_tag(v.instance) & 1023u) * 0.731;
    // Each has its own long rest between two flights.
    let turn = globals.time / (4.2 + 2.6 * chance(own)) + chance(own + 1.0);
    let round = floor(turn);
    let life = fract(turn) / 0.55;
    let c = own + round * 3.17;
    let at = 0.1 + 0.8 * chance(c + 2.0);
    let side = select(-1.0, 1.0, chance(c + 3.0) > 0.5);
    let middle = heel + blade * at;
    let eye = normalize(view.world_position - middle);
    let out_way = normalize(over) * side;
    // Off the face, out past the edge, and then it hangs and lifts a little.
    let go = 1.0 - pow(1.0 - clamp(life, 0.0, 1.0), 2.6);
    let far = wide * (0.35 + go * (1.0 + 1.3 * chance(c + 4.0)));
    let place = middle + out_way * far + eye * wide * 0.35
        + vec3<f32>(0.0, 1.0, 0.0) * wide * (1.5 * life * life * (0.4 + chance(c + 5.0)));
    // It lies on the blade at first and turns as it goes: seen from its edge
    // now and then.
    let roll = (chance(c + 6.0) - 0.5) * 5.0 + go * (chance(c + 7.0) - 0.5) * 3.0;
    let tilt = cos(life * (2.0 + 3.0 * chance(c + 8.0)) + chance(c + 9.0) * 1.2);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), eye));
    let up = cross(eye, right);
    let size = min(wide, 0.05) * (0.34 + 0.5 * chance(c + 10.0) * chance(c + 11.0)) * 1.4;
    let q = vec2<f32>(v.corner.x * (0.3 + 0.7 * abs(tilt)), v.corner.y);
    let spun = vec2<f32>(q.x * cos(roll) - q.y * sin(roll), q.x * sin(roll) + q.y * cos(roll));
    let shown = select(0.0, 1.0, life < 1.0);
    let world = place + (right * spun.x + up * spun.y) * size * shown;
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = v.corner;
    out.card = floor(chance(c + 12.0) * 7.99);
    out.life = life;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let cell = vec2<f32>(in.card % 4.0, floor(in.card / 4.0));
    let uv = (cell + in.at * vec2<f32>(0.49, -0.49) + 0.5) / vec2<f32>(4.0, 2.0);
    let scrap = textureSample(art, art_sampler, uv).rgb;
    let l = in.life;
    // Burnt away from its thin parts inward, the burning line bright.
    let left = (1.0 - scrap.r) * 0.5 + scrap.g * 0.5 + 0.25 - smoothstep(0.55, 1.0, l) * 1.3;
    let body = scrap.b * smoothstep(0.0, 0.05, left) * smoothstep(0.0, 0.08, l);
    let burning = scrap.b * smoothstep(0.16, 0.03, left) * smoothstep(0.0, 0.04, left);
    let ember = (scrap.r * 1.15 + burning * 1.3) * (0.35 + 0.65 * exp(-l * 2.5));
    let coal = vec3<f32>(3.4, 0.8, 0.09) * ember + vec3<f32>(2.0, 1.5, 0.9) * ember * ember * exp(-l * 4.0);
    let char_ = vec3<f32>(0.03, 0.026, 0.028) * (0.3 + 1.8 * scrap.g);
    return vec4<f32>(char_ * body + coal * body * air.look.x, body);
}
