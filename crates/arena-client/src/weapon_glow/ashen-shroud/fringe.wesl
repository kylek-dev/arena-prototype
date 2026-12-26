// Ashen Shroud: burnt skin peeling off the blade's edges (ADR 0200,
// `fringe.rs`): a crust of ash and paper-thin flakes, on black
// (scripts/vfx/ashen_flakes.py). Black is nothing, all else is solid. The
// flakes' loose ends stir; a red one still smolders.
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

// How high the painting stands at most, in blade widths.
const TALL: f32 = 0.4;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    // Pressed flat where the sheet is low, never drawn out where it is high.
    let high = abs(in.uv_b.y);
    let top = high / max(1.0 - in.uv.y, 0.001);
    let up = high / max(min(top, TALL), 0.001);
    let stir = (sin(t * 3.1 + in.uv.x * 37.0) + 0.6 * sin(t * 5.3 - in.uv.x * 71.0)) * 0.006 * up * up;
    let painted = textureSample(art, art_sampler, vec2<f32>(in.uv.x + stir, max(1.0 - up, 0.004))).rgb;
    let most = max(painted.r, max(painted.g, painted.b));
    let solid = smoothstep(0.004, 0.03, most) * smoothstep(0.02, 0.1, in.uv_b.x);
    let red = max(painted.r - painted.g * 1.25, 0.0);
    let sun = lights.directional_lights[0].color.rgb * view.exposure * 0.318
        * (0.5 + 0.3 * max(lights.directional_lights[0].direction_to_light.y, 0.0));
    let sky = lights.ambient_color.rgb * view.exposure;
    let breath = 0.5 + 0.5 * sin(t * 0.85 + in.uv.x * 11.0);
    // (Pale at least: seen small, the outline is mixed with the nothing beside it.)
    let ash = vec3<f32>(max(painted.g, 0.13)) * (sun + sky + 0.02) * fringe.look.x;
    let ember = vec3<f32>(1.0, 0.13, 0.015) * red * (1.0 + 9.0 * breath);
    return vec4<f32>(ash + ember, 1.0) * solid;
}
