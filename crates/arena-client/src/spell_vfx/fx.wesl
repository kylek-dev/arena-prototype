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
// A warp (`WARP`) reads the scene behind it, drawn so far.
@if(WARP) import bevy_pbr::render::mesh_view_bindings::{
    view_transmission_texture,
    view_transmission_sampler,
};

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

// The second byte of `sheet` that asks for `torn`: `fx/torn.rs` too.
const TORN: u32 = 2u;

// A sheet of streaks torn open where it dissolves (`paint = "torn"`): `uv.x`
// runs from its tail to its head and `uv.y` in from its outer edge; `a` is
// the smooth noise there, and `dx` and `dy` its UVs' screen gradients. The
// inside is dark and frays into shreds, the outer part is lit in streaks,
// and `hot` lies along the lip near the head and round each tear. The
// thresholds of the tear, its rim and the hard step across are slashfx's
// (MIT, Copyright (c) 2026 KanghyuckMoon; fx/slashfx-LICENSE.txt).
@if(!WARP)
fn torn(in: VertexOutput, a: f32, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let finer = vec2<f32>(1.6, 2.7);
    let b = textureSampleGrad(layers, layers_sampler, in.noise_uv * finer + vec2<f32>(0.37, 0.61), 0, dx * finer, dy * finer).r;
    let u = in.uv.x;
    let v = in.uv.y;
    // The noise keeps to the middle of its range; spread over all of it.
    let tear = clamp((0.5 * a + 0.5 * b - 0.2) / 0.52, 0.0, 1.0);
    let ragged = v + (a - 0.5) * 0.25;
    // It opens with age, inward from the lip, toward the tail and in a
    // ragged line at the blade.
    let open = 0.62 * smoothstep(0.30, 1.0, ragged) + 0.22 * (1.0 - u)
        + 0.9 * smoothstep(0.95, 1.0, u + (b - 0.5) * 0.14);
    let gap = tear - mix(-0.02, 1.04, in.params.y) - open;
    let keep = smoothstep(-0.03, 0.03, gap) * smoothstep(0.0, 0.03, v);
    let rim = 1.0 - smoothstep(0.0, 0.09, gap);
    let outer = 1.0 - smoothstep(0.40, 0.46, ragged);
    let lip = (1.0 - smoothstep(0.12, 0.34, v + (b - 0.5) * 0.4)) * smoothstep(0.35, 0.95, u) * f32(in.sheet.z) / 255.0;
    // Lit along the streaks, and thinner between them.
    let streak = smoothstep(0.54, 0.74, b);
    let light = 0.05 + (0.15 + 0.8 * outer) * streak;
    let colour = in.body.rgb * light + in.hot.rgb * (lip + rim * in.hot.a);
    let thick = mix(0.85, 1.0, smoothstep(0.0, 0.3, gap));
    let coverage = clamp(keep * thick * in.body.a, 0.0, 1.0);
    return vec4<f32>(colour * coverage, coverage * min(in.params.w, 1.0));
}

// The farthest a warp bends, as a share of the view's height.
@if(WARP) const BEND_LIMIT: f32 = 0.12;

// The scene `bend` (in the sprite's UVs, whose screen gradients are `dx` and
// `dy`) away from the pixel at `frag`: so the same emitter bends as far, in
// metres, near and far.
@if(WARP)
fn behind(frag: vec2<f32>, bend: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
    let pixels = bend / max(max(length(dx), length(dy)), 1e-5);
    let limit = view.viewport.w * BEND_LIMIT;
    let away = pixels * min(1.0, limit / max(length(pixels), 1e-3));
    let uv = (frag + away - view.viewport.xy) / view.viewport.zw;
    let inside = clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999));
    return textureSampleLevel(view_transmission_texture, view_transmission_sampler, inside, 0.0).rgb;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // A warp's bend layer is packed above its sprite's.
    let packed = i32(in.params.x + 0.5);
    let layer = packed % 256;
    let dissolve = in.params.y;
    let distort = in.params.z;
    // Below 1.5 light is added, covering what is behind by that much; from
    // 2 up it is paint, with `wash` above that.
    let painted = step(1.5, in.params.w);
    let cover = mix(in.params.w, 1.0, painted);
    let wash = max(in.params.w - 2.0, 0.0);

    // Red: smooth noise; green: cells; blue: ridges (the erosion pattern).
    let noise = textureSample(layers, layers_sampler, in.noise_uv, 0);
    @if(WARP)
    let bender = packed / 256;
    @if(WARP)
    let crossed = textureSample(layers, layers_sampler, in.noise_uv + vec2<f32>(0.37, 0.61), 0);
    @if(WARP)
    let surface = textureSample(layers, layers_sampler, in.noise_uv, bender);
    let shift = (noise.rg - vec2<f32>(0.5, 0.5)) * distort;
    // Gradients first, outside the branch: which array is read differs
    // from element to element.
    // A warp keeps its shape: its noise bends the scene, not the sprite.
    @if(WARP)
    let uv = in.uv;
    @else
    let uv = in.uv + shift;
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    @if(!WARP)
    let along = dpdx(in.noise_uv);
    @if(!WARP)
    let down = dpdy(in.noise_uv);
    // Only after every gradient: browsers refuse one taken past a branch.
    @if(!WARP)
    {
        if in.sheet.x == 0u && in.sheet.y == TORN {
            return torn(in, noise.r, along, down);
        }
    }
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
    @if(WARP)
    {
        // The scene bends by the red and green of the layer `bend` names, a
        // slope about a half, else by two reads of the smooth noise. Its
        // rim (where its coverage falls off), the eroding band and the
        // lines where a named layer catches the light glow.
        let named = f32(min(bender, 1));
        let slope = mix(vec2<f32>(noise.r, crossed.r), surface.rg, named) - vec2<f32>(0.5, 0.5);
        let scene = behind(in.clip.xy, slope * distort, dx, dy);
        let tint = in.params.w;
        let seen = mix(scene, in.body.rgb * max(tint, 1.0), clamp(tint, 0.0, 1.0));
        let shape = sprite.a * keep;
        let rim = 4.0 * shape * (1.0 - shape) + band + surface.a * named;
        return vec4<f32>((seen + in.hot.rgb * rim * in.hot.a) * coverage, coverage);
    }
    @else
    {
        let heat = clamp(sprite.r, 0.0, 1.0);
        let colour = mix((in.body.rgb + in.hot.rgb * wash) * lit, in.hot.rgb, heat * heat) + in.hot.rgb * band * in.hot.a;
        // The white-hot heart of added light covers half as much: it adds.
        let hold = cover * (1.0 - 0.5 * heat * (1.0 - painted));
        return vec4<f32>(colour * coverage, coverage * hold);
    }
}
