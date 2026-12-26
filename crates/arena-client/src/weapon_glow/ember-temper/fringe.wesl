// Ember Temper: low flames on the blade's hot edge (ADR 0200, `fringe.rs`), one
// edge only (`extra.x`: which, 1 or -1). They are simulated (scripts/vfx/
// ember_flames.py): 32 pictures that loop, in two columns of 16. R how hot, G
// how much flame. However the blade is held they lean the way up.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::globals};

struct Fringe {
    // How bright, how far it reaches.
    look: vec4<f32>,
    // Which edge burns; pictures a second.
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> fringe: Fringe;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

// How high a picture stands, in blade widths, and how much of the edge one
// is long: they are 8 times as long as high.
const TALL: f32 = 0.95;
// How long the sheets' picture is laid, in blade widths: the coat's `long`.
const LONG: f32 = 4.96;
// Below 1: the flames broader than they were simulated, fewer and larger.
const WIDE: f32 = 0.6;

fn chance(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + 4.13) * 43758.547);
}

// How high it burns at a place along the edge (in blade widths): mostly low, out
// in places, and here and there a tongue three times as tall. They shift slowly.
fn tongue(far: f32, t: f32) -> f32 {
    let at = far * 1.5 + 0.35 * sin(t * 0.23);
    let k = floor(at);
    let f = smoothstep(0.0, 1.0, at - k);
    let now = mix(chance(k), chance(k + 1.0), f);
    let live = clamp(now + 0.13 * sin(t * 1.1 + far * 2.3) + 0.08 * sin(t * 2.7 - far * 4.1), 0.0, 1.0);
    return 0.42 * smoothstep(0.12, 0.4, live) + 1.0 * smoothstep(0.55, 0.95, live);
}

fn picture(number: f32, at: vec2<f32>, ux: vec2<f32>, uy: vec2<f32>) -> vec2<f32> {
    let n = floor(number) % 32.0;
    let cell = vec2<f32>(floor(n / 16.0), n % 16.0);
    let inside = vec2<f32>(clamp(fract(at.x), 0.002, 0.998), clamp(at.y, 0.02, 0.98));
    let share = vec2<f32>(0.5, 1.0 / 16.0);
    let found = textureSampleGrad(art, art_sampler, (cell + inside) * share, ux * share, uy * share).rg;
    // Numbers, though the file is read as a picture.
    return pow(found, vec2<f32>(0.4545));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    let height = abs(in.uv_b.y);
    let hx = dpdx(height);
    let hy = dpdy(height);
    // Which way along and out of the edge lie in the world.
    let area = ux.x * hy - hx * uy.x;
    let safe = select(area, 1e-9, abs(area) < 1e-9);
    let along = normalize((dx * hy - dy * hx) / safe + vec3<f32>(1e-7));
    let out_way = normalize((dy * ux.x - dx * uy.x) / safe + vec3<f32>(1e-7));
    let lean = along.y / max(out_way.y, 0.5);
    // An edge that looks down burns lower.
    let tall = TALL * mix(0.55, 1.0, smoothstep(-0.7, 0.1, out_way.y))
        * mix(0.35, 1.0, smoothstep(0.0, 1.0, in.uv_b.x))
        * max(tongue(in.uv.x * LONG, globals.time), 0.12);
    let stretch = WIDE / (max(tall, 0.2) * 8.0);
    let slant = clamp(lean, -1.6, 1.6) * 0.62;
    // (The coat's `long` is 8 TALL: along the edge as many as the uv says.)
    let at = vec2<f32>(in.uv.x * WIDE - slant * height * stretch, 1.0 - height / tall);
    let gx = vec2<f32>(ux.x * WIDE - slant * hx * stretch, -hx / tall);
    let gy = vec2<f32>(uy.x * WIDE - slant * hy * stretch, -hy / tall);
    let now = globals.time * fringe.extra.y;
    let flame = mix(picture(now, at, gx, gy), picture(now + 1.0, at, gx, gy), fract(now));

    // The sheet's own top cuts nothing off: the flames thin out before it.
    let much = flame.y * smoothstep(0.0, 0.4, in.uv.y) * in.uv_b.x * step(0.0, in.uv_b.y * fringe.extra.x)
        * step(height, tall);
    let h = clamp(flame.x * 1.05, 0.0, 1.1) * (0.8 + 0.2 * clamp(at.y, 0.0, 1.0));
    let color = vec3<f32>(2.4 * h * h + 0.35 * h, 1.7 * pow(h, 3.6), 0.6 * pow(h, 7.0));
    return vec4<f32>(color * much * 1.25 * fringe.look.x, much * 0.4);
}
