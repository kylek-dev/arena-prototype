// A body drawn as a shadow (ADR 0112 amended, `shade.rs`): the Veil on a
// stealthed unit, and Umbral Double's shade. Its own small shader rather
// than the PBR one: it compiles quickly, so a first shadow mid fight costs
// little, and it needs no light of the scene's.
//
// It is see-through by leaving pixels out, not by blending: the body writes
// depth like any solid one, so its own arm never shows through its chest
// and nothing needs sorting. With multisampling the share left out is
// spread over each pixel's samples (alpha to coverage); without it, over
// neighbouring pixels.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_functions::get_tag;
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Shade {
    // The dark it is made of; w: how much of the body's own colours stay.
    ink: vec4<f32>,
    // The light along its outline; w: how thin that line is.
    rim: vec4<f32>,
    // How solid it is facing the viewer, along its outline and as it
    // begins; w: the body's own cutout.
    solid: vec4<f32>,
    // The pulse: its depth and turns a second; how much the smoke in it
    // thins it; the height (m) below which its feet fade.
    moves: vec4<f32>,
    // The body's own colour.
    base: vec4<f32>,
};

@group(3) @binding(0) var<uniform> shade: Shade;
@group(3) @binding(1) var own_texture: texture_2d<f32>;
@group(3) @binding(2) var own_sampler: sampler;

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let low = mix(
        mix(hash(cell), hash(cell + vec3(1.0, 0.0, 0.0)), u.x),
        mix(hash(cell + vec3(0.0, 1.0, 0.0)), hash(cell + vec3(1.0, 1.0, 0.0)), u.x),
        u.y,
    );
    let high = mix(
        mix(hash(cell + vec3(0.0, 0.0, 1.0)), hash(cell + vec3(1.0, 0.0, 1.0)), u.x),
        mix(hash(cell + vec3(0.0, 1.0, 1.0)), hash(cell + vec3(1.0, 1.0, 1.0)), u.x),
        u.y,
    );
    return mix(low, high, u.z);
}

// Smoke rising slowly through the body, 0 to 1.
fn smoke(at: vec3<f32>) -> f32 {
    let p = at * 4.5 - vec3(0.0, globals.time * 0.55, 0.0);
    let big = noise(p);
    let small = noise(p * 2.7 + vec3(11.3, -globals.time * 0.4, 5.1));
    return smoothstep(0.2, 0.55, big * 0.65 + small * 0.35);
}

// A rough scatter of thresholds over neighbouring pixels, like the grain of
// film: an even one shows as a weave, and plain chance clumps, so each
// pixel is set apart from the four round it.
fn grain(pixel: vec2<f32>) -> f32 {
    return hash(vec3(pixel, 7.0));
}

fn scatter(position: vec2<f32>) -> f32 {
    let p = floor(position);
    let round = grain(p + vec2(1.0, 0.0)) + grain(p - vec2(1.0, 0.0))
        + grain(p + vec2(0.0, 1.0)) + grain(p - vec2(0.0, 1.0));
    // Short of 1, or a body quite solid would keep pinholes and one quite
    // clear would show specks.
    return min(smoothstep(-0.62, 0.62, grain(p) - 0.25 * round), 0.999);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var own = shade.base;
@if(VERTEX_UVS_A)
    own *= textureSample(own_texture, own_sampler, in.uv);
    if own.a < shade.solid.w {
        discard;
    }
    let at = in.world_position.xyz;
    let normal = normalize(in.world_normal);
    let eye = normalize(view.world_position - at);
    let edge = pow(1.0 - abs(dot(normal, eye)), shade.rim.w);
    let wisp = smoke(at);

    // Its own colours are only just there, under a light from above.
    let above = 0.35 + 0.65 * clamp(normal.y * 0.5 + 0.5, 0.0, 1.0);
    let colour = shade.ink.rgb
        + own.rgb * shade.ink.w * above
        + shade.rim.rgb * edge * (0.45 + 0.55 * wisp);

    let pulse = 0.5 + 0.5 * sin(globals.time * shade.moves.y * 6.2831853);
    var solid = mix(shade.solid.x, shade.solid.y, edge);
    solid *= 1.0 - shade.moves.z * (1.0 - wisp);
    solid *= 1.0 - shade.moves.x * pulse;
    solid *= mix(0.25, 1.0, smoothstep(0.0, max(shade.moves.w, 0.001), at.y));
    // It comes over the body from how it began (the mesh tag, 0 to 255).
    let come = f32(get_tag(in.instance_index) & 255u) / 255.0;
    solid = clamp(mix(shade.solid.z, solid, come), 0.0, 1.0);

    let threshold = scatter(in.position.xy);
@if(ALPHA_TO_COVERAGE) {
    // Four samples hold five steps: the scatter fills in between them.
    let covered = floor(solid * 4.0 + threshold) / 4.0;
    if covered <= 0.0 {
        discard;
    }
    return vec4(colour, covered);
}
@else {
    if solid <= threshold {
        discard;
    }
    return vec4(colour, 1.0);
}
}
