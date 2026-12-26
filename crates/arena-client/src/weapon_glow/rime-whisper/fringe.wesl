// Rime Whisper: powder snow torn off one edge of the blade by a wind of its
// own (ADR 0200, `fringe.rs`): spindrift, thick at the edge and gone a hand's
// breadth out. The picture (scripts/vfx/rime-whisper_strip.py) goes
// round both ways: R grains, G torn powder, B gusts.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{globals, lights, view},
};

struct Fringe {
    // How bright, how far it reaches.
    look: vec4<f32>,
    // x: which edge, 1 or -1; y: how far out the snow gets, in blade widths;
    // z: how fast, in blade widths a second.
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> fringe: Fringe;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

// How many blade widths the picture is high.
const TILE: f32 = 1.7;

fn wind(at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
    // Up it does not go round by itself.
    return textureSampleGrad(art, art_sampler, vec2<f32>(at.x, fract(at.y)), dx, dy).rgb;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let far = abs(in.uv_b.y);
    let t = globals.time;
    let u = in.uv.x;
    // The streams waver and lean toward the point as they leave.
    let bend = far * 0.10 + far * far * 0.05 * sin(t * 2.3 + u * 5.0) + 0.012 * sin(far * 6.0 - t * 9.0 + u * 11.0) * far;
    let at = vec2<f32>(u - bend, far / TILE);
    let dx = dpdx(at);
    let dy = dpdy(at);
    if in.uv_b.y * fringe.extra.x < 0.0 { discard; }
    let fast = fringe.extra.z / TILE;
    let near = wind(vec2<f32>(at.x, at.y - t * fast), dx, dy);
    let other = wind(vec2<f32>(at.x * 1.7 + 0.37, at.y * 0.8 - t * fast * 1.35), dx * 1.7, dy * 1.7);
    let broad = wind(vec2<f32>(at.x * 0.55 + t * 0.02, at.y * 0.35 - t * fast * 0.42), dx * 0.55, dy * 0.55);

    // It comes in gusts, a few to a blade, and between them there is little.
    let gust = 0.25 + 0.75 * smoothstep(0.34, 0.62, broad.b);
    let reach = fringe.extra.y * (0.22 + 0.95 * gust);
    let gone = far / max(reach, 0.05);
    let left = max(1.0 - gone, 0.0);
    // The powder tears into rags on its way out.
    let cloud = near.g * 0.6 + other.g * 0.4;
    let powder = smoothstep(0.30 + 0.38 * gone, 0.72 + 0.2 * gone, cloud) * left;
    let grains = near.r + 0.6 * other.r;
    let thick = powder * (0.20 + 0.66 * gust) + grains * sqrt(left) * (0.16 + 1.1 * powder) * (0.35 + 0.65 * gust)
        // Dense where it is torn from the edge.
        + smoothstep(0.14, 0.0, far) * cloud * (0.25 + 0.6 * gust);
    let ends = smoothstep(0.0, 0.5, in.uv_b.x) * smoothstep(0.0, 0.3, in.uv.y);
    let cover = clamp(thick * ends * fringe.look.x, 0.0, 0.92);

    let sun = lights.directional_lights[0];
    let strong = sun.color.rgb * view.exposure * 0.3183;
    let light = vec3<f32>(0.56, 0.66, 0.80) * (0.56 + 0.18 * min(dot(strong, vec3<f32>(0.33)), 1.0)) * (0.75 + 0.6 * grains);
    return vec4<f32>(light * cover, cover * 0.85);
}
