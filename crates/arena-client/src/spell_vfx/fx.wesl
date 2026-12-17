// Spell effects, second generation (ADR 0130). One premultiplied-alpha
// material for every particle, sprite and mesh effect: vertices arrive in
// world space, so the vertex stage only projects them. The fragment stage
// bends the painted sprite by scrolling noise, erodes it by that noise
// against the dissolve threshold (the eroding edge glows in the hot
// colour), mixes the body colour towards the hot one by the sprite's heat
// (red) channel, and writes premultiplied colour: alpha 0 for light that
// adds, the coverage for paint that covers (smoke). No storage buffers,
// compute or bindless arrays: the same code runs on WebGPU and WebGL2.
import bevy_pbr::render::mesh_view_bindings::view;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) noise_uv: vec2<f32>,
    @location(3) body: vec4<f32>,
    @location(4) hot: vec4<f32>,
    @location(5) params: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) noise_uv: vec2<f32>,
    @location(2) body: vec4<f32>,
    @location(3) hot: vec4<f32>,
    @location(4) params: vec4<f32>,
};

// The painted layers; layer 0 is the scrolling noise. Material bind group
// 3 in Bevy 0.20.1 (`MATERIAL_BIND_GROUP_INDEX`).
@group(3) @binding(0) var layers: texture_2d_array<f32>;
@group(3) @binding(1) var layers_sampler: sampler;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(v.position, 1.0);
    out.uv = v.uv;
    out.noise_uv = v.noise_uv;
    out.body = v.body;
    out.hot = v.hot;
    out.params = v.params;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let layer = i32(in.params.x + 0.5);
    let dissolve = in.params.y;
    let distort = in.params.z;
    let painted = in.params.w;

    // Red: smooth noise; green: cells; blue: ridges (the erosion pattern).
    let noise = textureSample(layers, layers_sampler, in.noise_uv, 0);
    let bend = (noise.rg - vec2<f32>(0.5, 0.5)) * distort;
    let sprite = textureSample(layers, layers_sampler, in.uv + bend, layer);

    // Erosion: the sprite's own erosion map (green) roughened by the
    // noise; gone below the threshold, a glowing band just above it.
    let erode = sprite.g * 0.55 + noise.b * 0.45;
    let soft = 0.05;
    let eroding = step(0.001, dissolve);
    let keep = mix(1.0, smoothstep(dissolve - soft, dissolve + soft, erode), eroding);
    let band = (1.0 - smoothstep(dissolve, dissolve + 0.14, erode)) * keep * eroding;

    let coverage = clamp(sprite.a * keep * in.body.a, 0.0, 1.0);
    let heat = clamp(sprite.r, 0.0, 1.0);
    let colour = mix(in.body.rgb, in.hot.rgb, heat * heat) + in.hot.rgb * band * in.hot.a;
    return vec4<f32>(colour * coverage, coverage * painted);
}
