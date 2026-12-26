// Cinder Fissure: broken rock standing out past the blade's edges (ADR 0200,
// `fringe.rs`), rendered lumps on black (scripts/vfx/cinder_rocks.py). Black is
// nothing, all else is solid: it hides what is behind it. The arena's sun falls
// on it by the lumps' painted light and dark; the melt under it lights its foot.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{globals, lights, view},
};

struct Fringe {
    // How bright, how far it reaches.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> fringe: Fringe;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

// In blade widths.
const TALL: f32 = 0.42;
// How long the sheets' picture is laid, in blade widths: the coat's `long`.
const LONG: f32 = 4.6;

fn chance(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + 4.13) * 43758.547);
}

// How far the rock stands out at a place along the edge: long clean stretches,
// then one lump or a few, each of its own size.
fn stands(far: f32) -> f32 {
    let at = far * 0.8 + 0.6 * sin(far * 0.7);
    let k = floor(at);
    let mine = chance(k);
    let off = abs(at - k - 0.3 - 0.4 * chance(k + 9.0)) / (0.12 + 0.3 * chance(k + 5.0));
    return step(0.45, mine) * (0.3 + 0.7 * chance(k + 3.0)) * smoothstep(1.0, 0.6, off);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Where the sheet is low the lumps are pressed flat, but where it is high
    // they are not drawn out into spikes: they stand TALL at most.
    let high = abs(in.uv_b.y);
    // How much of a blade width a pixel is.
    let seen = length(vec2<f32>(dpdx(high), dpdy(high)));
    let top = high / max(1.0 - in.uv.y, 0.001);
    let far = in.uv.x * LONG + select(0.0, 57.0, in.uv_b.y > 0.0);
    let lump = stands(far);
    let v = 1.0 - high / max(min(top, TALL) * lump, 0.001);
    let painted = textureSample(art, art_sampler, vec2<f32>(in.uv.x, max(v, 0.004))).rgb;
    let most = max(painted.r, max(painted.g, painted.b));
    // (A dark lump is 0.007 here at least: the picture is sRGB.)
    let solid = smoothstep(0.0035, 0.0065, most) * smoothstep(0.02, 0.1, in.uv_b.x)
        // Seen small, the low ones would be teeth: they go first.
        * step(high, min(top, TALL) * lump) * smoothstep(1.5, 4.0, min(top, TALL) * lump / max(seen, 1e-5));
    let gray = min(painted.r, min(painted.g, painted.b));
    let red = painted.r - gray;
    let sun = lights.directional_lights[0].color.rgb * view.exposure * 0.318
        * (0.45 + 0.35 * max(lights.directional_lights[0].direction_to_light.y, 0.0));
    let sky = lights.ambient_color.rgb * view.exposure;
    let breath = 0.75 + 0.25 * sin(globals.time * 0.9 + in.uv.x * 9.0);
    // As black as the plates, its planes told apart. Never quite black: seen
    // small, the outline is mixed with the nothing beside it.
    let rock = 0.05 * pow(max(gray, 0.045) / 0.08, 1.7) * vec3<f32>(0.98, 0.99, 1.02) * (sun + sky + 0.02);
    let foot = vec3<f32>(1.0, 0.2, 0.03) * (red * 2.2 + gray * smoothstep(0.7, 1.0, v) * 0.8) * breath;
    return vec4<f32>(rock * fringe.look.x + foot * fringe.look.y, 1.0) * solid;
}
