// Hollow Star: splinters of the blade that hang beside it and fall into its
// gap (ADR 0200, `air.rs`), one to a card. Painting: eight of them, two rows
// of four, with cover; the gold is their side to the light.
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
    // How much of it is there, how near the light it is.
    @location(1) @interpolate(flat) now: vec2<f32>,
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
    let seed = f32(get_tag(v.instance) & 1023u) * 0.731;
    let lives = 2.6 + 1.7 * rand(k, 3.0);
    let clock = (globals.time + seed) / lives + rand(k, 5.0);
    let n = floor(clock) % 997.0;
    let age = fract(clock);
    let key = k * 31.0 + seed;
    let r = vec4<f32>(rand(n, key + 1.0), rand(n, key + 2.0), rand(n, key + 3.0), rand(n, key + 4.0));
    let way = select(-1.0, 1.0, k % 2.0 > 0.5);
    // It hangs, leans in, and is gone at a stroke.
    let falls = age * 0.22 + 0.78 * pow(age, 5.0);
    let off = mix(1.15 + 1.5 * r.x * r.x, 0.0, falls);
    let place = 0.12 + 0.74 * rand(n, key + 6.0);
    let sway = sin(globals.time * 0.7 + r.z * 6.3) * 0.12;
    let middle = heel + blade * place + side * way * off * wide + up * (sway + (r.w - 0.5) * age) * wide
        + front * (v.across.w + 0.004);
    let shows = smoothstep(0.0, 0.12, age) * smoothstep(1.0, 0.9, age);
    // A little larger from afar, or they are lost.
    let far = 1.0 + 0.7 * smoothstep(2.0, 8.0, distance(view.world_position, middle));
    let size = far * wide * mix(0.13, 0.5, r.z * r.z * r.z) * shows;
    // The lit side to the blade, turning a little.
    let turn = (r.w - 0.5) * 0.7 + (age * 1.4 - 0.5) * (r.y - 0.5) * 2.0;
    let x = side * way * cos(turn) + up * sin(turn);
    let y = up * cos(turn) - side * way * sin(turn);
    let flip = select(-1.0, 1.0, r.x > 0.5);
    let world = middle + (x * v.corner.x * 0.62 + y * v.corner.y * flip * 1.25) * size;

    let which = floor(r.y * 7.999);
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = (vec2<f32>(which % 4.0, floor(which * 0.25)) + (v.corner * vec2<f32>(0.5, -0.5) + 0.5) * 0.98 + 0.01) * vec2<f32>(0.25, 0.5);
    out.now = vec2<f32>(shows, exp(-off * 0.9));
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let chip = textureSample(art, art_sampler, in.at);
    // Gold is what the light in the gap lights.
    let lit = max(chip.r - chip.b * 1.3, 0.0);
    let warm = vec3<f32>(1.0, 0.56, 0.13);
    let light = chip.rgb * 0.75 + warm * lit * (0.8 + 7.0 * in.now.y) * air.look.x + chip.rgb * warm * in.now.y * 1.2;
    let cover = smoothstep(0.35, 0.65, chip.a) * smoothstep(0.0, 0.3, in.now.x);
    return vec4<f32>(light * cover, cover);
}
