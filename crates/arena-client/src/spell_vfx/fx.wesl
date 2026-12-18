// Spell effects, second generation (ADR 0130). One premultiplied-alpha
// material for every particle, sprite and mesh effect: vertices arrive in
// world space, so the vertex stage only projects them. The fragment stage
// bends the painted sprite by scrolling noise, erodes it by that noise
// against the dissolve threshold (the eroding edge glows in the hot
// colour), mixes the body colour towards the hot one by the sprite's heat
// (red) channel (`wash` lets some of the hot colour fall on a painted
// element as light), and writes premultiplied colour: alpha 0 for light that
// adds (more, as its `cover` says, for light that also hides what is behind
// it), the coverage for paint that covers (smoke). A sprite is a painted
// layer, or a flipbook sheet's cell blended into the next one. No storage
// buffers, compute or bindless arrays: the same code runs on WebGPU and
// WebGL2.
import bevy_pbr::render::mesh_view_bindings::view;

struct Vertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) noise_uv: vec2<f32>,
    @location(3) body: vec4<f32>,
    @location(4) hot: vec4<f32>,
    @location(5) params: vec4<f32>,
    @location(6) sheet: vec4<u32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) noise_uv: vec2<f32>,
    @location(2) body: vec4<f32>,
    @location(3) hot: vec4<f32>,
    @location(4) params: vec4<f32>,
    @location(5) @interpolate(flat) sheet: vec4<u32>,
};

// The painted layers; layer 0 is the scrolling noise. Material bind group
// 3 in Bevy 0.20.1 (`MATERIAL_BIND_GROUP_INDEX`).
@group(3) @binding(0) var layers: texture_2d_array<f32>;
@group(3) @binding(1) var layers_sampler: sampler;
// The flipbook sheets: red heat, green erosion, blue light, alpha coverage.
@group(3) @binding(2) var sheets: texture_2d_array<f32>;
@group(3) @binding(3) var sheets_sampler: sampler;

// As in `fx.rs`: the sheets' last mip level, and the flag on a sheet's
// grid for UVs that wrap inside its cells.
const SHEET_TOP: f32 = 5.0;
const TILED: u32 = 128u;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(v.position, 1.0);
    out.uv = v.uv;
    out.noise_uv = v.noise_uv;
    out.body = v.body;
    out.hot = v.hot;
    out.params = v.params;
    out.sheet = v.sheet;
    return out;
}

// The corner of cell `index` of a sheet `grid` cells a side, in cells.
fn corner(index: u32, grid: u32) -> vec2<f32> {
    return vec2<f32>(f32(index % grid), f32(index / grid));
}

// Sheet `layer` at `uv` of the cell `sheet` shows, mixed into the next
// cell. The UV stays half a texel of the coarser mip read inside its cell,
// so no filter ever reaches a neighbour.
fn flipbook(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, layer: i32, sheet: vec4<u32>) -> vec4<f32> {
    let grid = sheet.x & (TILED - 1u);
    let cell = 1.0 / f32(grid);
    let texels = f32(textureDimensions(sheets).x) * cell;
    let spread = max(max(length(dx), length(dy)) * texels, 1.0);
    let margin = 0.5 * exp2(min(ceil(log2(spread)), SHEET_TOP)) / texels;
    let tiled = (sheet.x & TILED) != 0u;
    let inside = clamp(select(uv, fract(uv), tiled), vec2<f32>(margin), vec2<f32>(1.0 - margin));
    let shown = (corner(sheet.y, grid) + inside) * cell;
    let next = (corner(sheet.z, grid) + inside) * cell;
    let a = textureSampleGrad(sheets, sheets_sampler, shown, layer, dx * cell, dy * cell);
    let b = textureSampleGrad(sheets, sheets_sampler, next, layer, dx * cell, dy * cell);
    return mix(a, b, f32(sheet.w) / 255.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let layer = i32(in.params.x + 0.5);
    let dissolve = in.params.y;
    let distort = in.params.z;
    // Below 1.5 light is added, covering what is behind by that much; from
    // 2 up it is paint, with `wash` above that.
    let painted = step(1.5, in.params.w);
    let cover = mix(in.params.w, 1.0, painted);
    let wash = max(in.params.w - 2.0, 0.0);

    // Red: smooth noise; green: cells; blue: ridges (the erosion pattern).
    let noise = textureSample(layers, layers_sampler, in.noise_uv, 0);
    let bend = (noise.rg - vec2<f32>(0.5, 0.5)) * distort;
    // Gradients first, outside the branch: which array is read differs
    // from element to element.
    let uv = in.uv + bend;
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    var sprite: vec4<f32>;
    var lit = 1.0;
    if in.sheet.x == 0u {
        sprite = textureSampleGrad(layers, layers_sampler, uv, layer, dx, dy);
    } else {
        sprite = flipbook(uv, dx, dy, layer, in.sheet);
        // Light on paint only: what adds light has none falling on it.
        lit = mix(1.0, sprite.b, painted);
    }

    // Erosion: the sprite's own erosion map (green) roughened by the
    // noise; gone below the threshold, a glowing band just above it.
    let erode = sprite.g * 0.55 + noise.b * 0.45;
    let soft = 0.05;
    let eroding = step(0.001, dissolve);
    let keep = mix(1.0, smoothstep(dissolve - soft, dissolve + soft, erode), eroding);
    let band = (1.0 - smoothstep(dissolve, dissolve + 0.14, erode)) * keep * eroding;

    let coverage = clamp(sprite.a * keep * in.body.a, 0.0, 1.0);
    let heat = clamp(sprite.r, 0.0, 1.0);
    let colour = mix((in.body.rgb + in.hot.rgb * wash) * lit, in.hot.rgb, heat * heat) + in.hot.rgb * band * in.hot.a;
    // The white-hot heart of added light covers half as much: it adds.
    let hold = cover * (1.0 - 0.5 * heat * (1.0 - painted));
    return vec4<f32>(colour * coverage, coverage * hold);
}
