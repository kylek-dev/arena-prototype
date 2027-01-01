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
import bevy_pbr::render::mesh_view_bindings::{view, globals};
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
// As in `fx/tongue.rs`: a tongue of flame, which reads no sprite.
const FLAME: u32 = 64u;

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

// The second byte of `sheet` that asks for `water`: `fx/sea.rs` too.
const WATER: u32 = 3u;
// As `FACET_LIGHT` in `fx/write.rs`.
const WATER_LIGHT: vec3<f32> = vec3<f32>(-0.46, 0.74, 0.49);

// How high the water stands at `p` of the noise, 0 to 1: long furrows that
// run with it (`p.y`) and finer ones between them. All its scales are whole,
// so what goes round and meets itself shows no seam.
@if(!WARP)
fn chop(p: vec2<f32>, t: f32, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    let slow = textureSampleGrad(layers, layers_sampler, p + vec2<f32>(0.02, -0.12) * t, 0, dx, dy).r;
    let finer = vec2<f32>(2.0, 2.0);
    let quick = textureSampleGrad(layers, layers_sampler, p * finer + vec2<f32>(-0.05, -0.31) * t, 0, dx * finer, dy * finer).r;
    return clamp((slow * 0.62 + quick * 0.38 - 0.24) / 0.5, 0.0, 1.0);
}

// Heavy sea water (`paint = "water"`): `uv.y` runs from its crest (0) to its
// foot (1), and the surface's own way out comes in `params.xz` and `hot.a`.
// Dark where it is deep, green where the light comes through its thin top,
// the sky on what leans away and one light's broken glint. Dirty foam hangs
// from the crest in threads and lies in flecks below; crest and foot are
// never an even line: both are torn, and it goes in holes.
@if(!WARP)
fn water(in: VertexOutput, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let t = globals.time;
    let p = in.noise_uv;
    let v = in.uv.y;
    let step_by = 0.03;
    let high = chop(p, t, dx, dy);
    let slope = vec2<f32>(chop(p + vec2<f32>(step_by, 0.0), t, dx, dy), chop(p + vec2<f32>(0.0, step_by), t, dx, dy)) - vec2<f32>(high);
    // Toward the eye from a point on the pixel's line of sight.
    let seen_at = (in.clip.xy - view.viewport.xy) / view.viewport.zw * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let near = view.world_from_clip * vec4<f32>(seen_at, 0.5, 1.0);
    let eye = normalize(view.world_position - near.xyz / near.w);
    var out_way = normalize(vec3<f32>(in.params.x, in.hot.a + 1e-4, in.params.z));
    // It has no thickness: both its sides are its surface.
    out_way *= select(-1.0, 1.0, dot(out_way, eye) >= 0.0);
    let round_it = normalize(cross(vec3<f32>(0.02, 1.0, 0.03), out_way));
    let n = normalize(out_way - (round_it * slope.x + cross(out_way, round_it) * slope.y) * 2.2);

    let threads = vec2<f32>(3.0, 2.0);
    let lace = textureSampleGrad(layers, layers_sampler, p * threads + vec2<f32>(0.03, -0.22) * t, 0, dx * threads, dy * threads);
    let fine = clamp((lace.g * 0.6 + lace.b * 0.4 - 0.15) / 0.6, 0.0, 1.0);
    let lip = f32(in.sheet.z) / 255.0;
    let crest = 1.0 - smoothstep(0.0, 0.10 + 0.42 * high, v);
    // Lying on the floor it is thin, and runs out in tongues far in from its rim.
    let flat_ = smoothstep(0.80, 0.97, abs(out_way.y));
    let foot = mix(smoothstep(0.62, 0.95, v), sqrt(smoothstep(0.42, 1.0, v)) * 1.12, flat_);
    let gone = in.params.y;
    // What is left at `gone`, in torn pieces.
    let ragged = 1.0 - smoothstep(0.0, 0.22, v);
    let holds = high * 0.55 + fine * 0.45 - mix(-0.02, 1.05, gone) - 0.30 * ragged * ragged - 0.62 * foot * foot;
    let keep = smoothstep(-0.05, 0.05, holds);
    let rim = (1.0 - smoothstep(0.0, 0.14, holds)) * smoothstep(0.42, 0.72, lace.r) * mix(1.0, 0.8, flat_);
    let flecks = smoothstep(0.62, 0.95, high) * smoothstep(0.35, 0.7, fine);
    let foamy = smoothstep(0.44, 1.02, lip * (1.45 * crest * (0.12 + 1.1 * fine) + mix(0.55, 0.85, flat_) * flecks + 0.8 * rim));

    let light = max(dot(n, WATER_LIGHT), 0.0);
    // Lying flat, all of it would flash at once from the one side.
    let glint = pow(max(dot(n, normalize(WATER_LIGHT + eye)), 0.0), 48.0) * mix(1.0, 0.3, flat_);
    let graze = pow(1.0 - max(dot(n, eye), 0.0), 4.0);
    let sky = smoothstep(-0.15, 0.9, reflect(-eye, n).y);
    let thin = 1.0 - smoothstep(0.02, 0.6, v);
    let deep = in.body.rgb * (0.50 + 0.75 * light + 1.8 * thin * (0.35 + high));
    let bright = length(in.hot.rgb) * 0.58;
    let mirror = (vec3<f32>(0.42, 0.55, 0.58) * sky * (0.09 + 0.7 * graze) + vec3<f32>(0.90, 1.0, 0.96) * glint * 1.1) * bright;
    // Dirty: silt lies in it in patches.
    let silt = textureSampleGrad(layers, layers_sampler, p + vec2<f32>(0.37, -0.10 * t), 0, dx, dy).r;
    let froth = mix(in.body.rgb * 0.9 + in.hot.rgb * 0.05, in.hot.rgb, smoothstep(0.24, 0.55, silt)) * (0.08 + 0.36 * light + 0.50 * fine * fine) + in.body.rgb * 0.25;
    // Thin at the top and where it runs out over the floor.
    let covers = mix(clamp(0.90 - 0.30 * thin - 0.22 * foot - 0.12 * flat_ + 0.5 * max(graze, glint), 0.0, 1.0), 0.92, foamy);
    let coverage = clamp(keep * covers * in.body.a, 0.0, 1.0);
    return vec4<f32>(mix(deep + mirror, froth, foamy) * coverage, coverage);
}

// The second byte of `sheet` that asks for `nacre`: `fx/nacre.rs` too.
const NACRE: u32 = 4u;

// Old mother-of-pearl (`paint = "nacre"`): `uv.x` runs across a scallop and
// `uv.y` from its hinge (0) to its lip (1); the way out comes as for `water`.
// `body` turns to a dull `hot` as the light and the eye move over it. Ridges
// fan from the hinge and scallop the lip, dirt lies between them, the rim is
// chipped, and the hinge is dark under the shell that lies over it.
@if(!WARP)
fn nacre(in: VertexOutput, dx: vec2<f32>, dy: vec2<f32>, span: vec2<f32>) -> vec4<f32> {
    let u = in.uv.x;
    let v = in.uv.y;
    let p = in.noise_uv;
    let broad = textureSampleGrad(layers, layers_sampler, p, 0, dx, dy);
    let finer = vec2<f32>(3.0, 3.0);
    let fine = textureSampleGrad(layers, layers_sampler, p * finer + vec2<f32>(0.37, 0.61), 0, dx * finer, dy * finer);
    let seen_at = (in.clip.xy - view.viewport.xy) / view.viewport.zw * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let near = view.world_from_clip * vec4<f32>(seen_at, 0.5, 1.0);
    let eye = normalize(view.world_position - near.xyz / near.w);
    var out_way = normalize(vec3<f32>(in.params.x, in.hot.a + 1e-4, in.params.z));
    let inner = dot(out_way, eye) < 0.0;
    out_way *= select(1.0, -1.0, inner);

    let turn = u * 6.2831853 * 7.0;
    let ridge = 0.5 + 0.5 * cos(turn);
    // Neither ridges nor bands finer than a pixel or two.
    let ridges = 1.0 - smoothstep(0.25, 0.6, span.x * 7.0);
    let bands = 1.0 - smoothstep(0.2, 0.5, span.y * 9.0);
    let across = normalize(cross(vec3<f32>(0.02, 1.0, 0.03), out_way));
    let n = normalize(out_way + across * sin(turn) * 0.30 * ridges * smoothstep(0.05, 0.4, v));

    // The rim: scalloped, and bitten where the noise says.
    let bite = 0.10 * smoothstep(0.57, 0.63, broad.r) + 0.02 * smoothstep(0.35, 0.7, fine.g);
    let rim = min(1.0 - v - 0.045 * (1.0 - ridge), 1.6 * min(u, 1.0 - u) + 0.02) - bite;
    let gone = in.params.y;
    let whole = fine.b * 0.5 + broad.r * 0.5 - mix(-0.3, 1.0, gone);
    let keep = smoothstep(0.0, 0.02 + span.y, rim) * smoothstep(0.0, 0.05, whole);

    let light = max(dot(n, WATER_LIGHT), 0.0);
    let facing = max(dot(n, eye), 0.0);
    let shine = max(dot(n, normalize(WATER_LIGHT + eye)), 0.0);
    // Which of its two colours it shows moves with both.
    let hue = 0.5 + 0.5 * sin(6.5 * facing + 4.0 * light + 3.2 * v + 5.0 * broad.r - 2.2);
    // Both dulled: a pearl long out of the sea.
    let one = mix(vec3<f32>(dot(in.body.rgb, vec3<f32>(0.3, 0.6, 0.1))), in.body.rgb, 0.42);
    let two = mix(vec3<f32>(dot(in.hot.rgb, vec3<f32>(0.3, 0.6, 0.1))), in.hot.rgb, 0.42);
    var pearl = mix(one, two, hue * 0.95);
    pearl *= 0.94 + 0.07 * bands * sin(v * 40.0 + 9.0 * broad.r);
    // Worn by water: silt in the furrows and in patches, more by the hinge.
    let silt = clamp((1.0 - ridge) * 0.38 * ridges + smoothstep(0.54, 0.68, fine.r) * 0.40 + 0.35 * (1.0 - smoothstep(0.1, 0.5, v)), 0.0, 0.9);
    pearl = mix(pearl, one * vec3<f32>(0.26, 0.26, 0.22), silt);
    // The next shell up shades it; its own lip is worn pale.
    let under = mix(0.40, 1.0, smoothstep(0.08, 0.50, v));
    let worn = (1.0 - smoothstep(0.0, 0.07, rim)) * (1.0 - silt);
    let sheen = mix(one, two, 1.0 - hue) * (0.95 * pow(shine, 12.0) + 0.7 * pow(1.0 - facing, 3.0)) * (1.0 - 0.7 * silt);
    var colour = (pearl * (0.42 + 0.72 * light) * (1.0 + 0.8 * worn) + sheen) * under;
    colour *= select(1.0, 0.6, inner);
    let coverage = clamp(keep * in.body.a, 0.0, 1.0);
    return vec4<f32>(colour * coverage, coverage);
}

// The second byte of `sheet` that asks for `picture`: `fx/write.rs` too.
const PICTURE: u32 = 5u;

// A painted picture on a solid (`paint = "picture"`): its layer (the third
// byte of `sheet`) holds its colours as the eye sees them, and in alpha how
// much of it shines by itself, in `hot`. The way out comes as for `water`.
// The picture has its own painted light, so what falls on it here is soft and
// only turns with the thing: brighter above, a wet gleam where it bends.
@if(!WARP)
fn picture(in: VertexOutput, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let seen = textureSampleGrad(layers, layers_sampler, in.uv, i32(in.sheet.z), dx, dy);
    // A little lifted and fuller: the arena's tones would crush its painted
    // shadows and pale its colours.
    let lifted = pow(seen.rgb, vec3<f32>(1.75));
    let own = max(mix(vec3<f32>(dot(lifted, vec3<f32>(0.3, 0.6, 0.1))), lifted, 1.22), vec3<f32>(0.0));
    let seen_at = (in.clip.xy - view.viewport.xy) / view.viewport.zw * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let near = view.world_from_clip * vec4<f32>(seen_at, 0.5, 1.0);
    let eye = normalize(view.world_position - near.xyz / near.w);
    let n = normalize(vec3<f32>(in.params.x, in.hot.a + 1e-4, in.params.z));
    // From over the eye's own shoulder, so neither side of it is ever dark.
    let lamp = normalize(eye + vec3<f32>(0.0, 0.9, 0.0));
    let light = 0.60 + 0.45 * max(dot(n, lamp), 0.0);
    let gleam = pow(max(dot(n, normalize(lamp + eye)), 0.0), 26.0) * 0.2;
    let shines = seen.a;
    let colour = own * in.body.rgb * mix(light + gleam, 1.0, shines) + (own + 0.04) * in.hot.rgb * 1.9 * shines;
    let coverage = clamp(in.body.a, 0.0, 1.0);
    return vec4<f32>(colour * coverage, coverage);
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

// Smooth noise, 0 to 1, and three octaves of it, for the flames.
fn grain(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let corners = vec4<f32>(
        scatter(i), scatter(i + vec2<f32>(1.0, 0.0)),
        scatter(i + vec2<f32>(0.0, 1.0)), scatter(i + vec2<f32>(1.0, 1.0)),
    );
    let level = mix(corners.xz, corners.yw, u.x);
    return mix(level.x, level.y, u.y);
}

// A corner's own number, 0 to 1, from whole numbers, so that no grid shows
// however long the fire has climbed.
fn scatter(p: vec2<f32>) -> f32 {
    var q = vec2<u32>(vec2<i32>(p)) * vec2<u32>(1664525u, 22695477u) + vec2<u32>(1013904223u);
    q.x += q.y * 1664525u;
    q.y += q.x * 1664525u;
    q ^= q >> vec2<u32>(16u);
    q.x += q.y * 1664525u;
    return f32((q.x ^ (q.x >> 16u)) & 0xffffu) / 65535.0;
}

fn billow(p: vec2<f32>) -> f32 {
    return grain(p) * 0.55
        + grain(vec2<f32>(p.x * 2.1 + 3.7 - p.y * 0.3, p.y * 2.1 + 1.3)) * 0.29
        + grain(vec2<f32>(p.x * 4.3 + 9.1, p.y * 4.3 + 5.2 + p.x * 0.4)) * 0.16;
}

// A tongue of flame at `at` (-1 to 1 across it, 0 at its root to 1 at its
// tip), all worked out from numbers: sheets of fire climb it, curl more
// the higher they are, split along the flow and tear off at the tip. Gaps
// that climb faster than the fire bite holes and ragged edges in it and
// leave soot, dark and thin. Dark red where the fire thins out, the body's
// colour inside, hot only in the heart.
// No texture and no derivative (it is read inside a branch): `span` is how
// much of `at` a pixel covers, and fibres finer than that are left out.
fn flame(at: vec2<f32>, seed: f32, clock: f32, size: vec2<f32>, body: vec4<f32>, hot: vec3<f32>, cover: f32, span: vec2<f32>) -> vec4<f32> {
    let h = clamp(at.y, 0.0, 1.0);
    let s = seed * 37.1;
    let across = at.x * size.y * 0.5;
    let up = h * size.x;
    let climb = clock * 1.9;
    let slow = vec2<f32>(across * 5.5 + s, up * 4.2 - climb * 2.6);
    let curl = grain(slow) * 0.66 + grain(slow * 2.3 + vec2<f32>(3.7, 1.3)) * 0.34 - 0.5;
    let axis = at.x + curl * (0.5 + 2.1 * h);
    // However the rest falls out, nothing burns this far from its axis: a
    // third of the strip, and its costliest noise. What bites it only takes.
    let wide = 0.16 + 0.5 * smoothstep(0.0, 0.3, h) - 0.46 * smoothstep(0.4, 1.0, h);
    let most = 0.62 + 0.12 - 0.62 * pow(h, 1.5) + 0.5 * (1.26 + 1.8 * h);
    if most - 0.62 * abs(axis) / wide < -0.3 || abs(at.x) >= 1.0 || h >= 1.0 {
        return vec4<f32>(0.0);
    }
    let sway = grain(slow + vec2<f32>(17.0, 9.0)) - 0.5;
    let pixel = max(span.x * size.y * 0.5, span.y * size.x);
    let fibres_show = 1.0 - smoothstep(0.35, 0.8, pixel * 95.0);
    // Small eddies fray what the broad curl leaves smooth.
    var eddy = 0.0;
    if fibres_show > 0.0 {
        eddy = (grain(vec2<f32>(axis * size.y * 24.0 + s * 3.1, up * 15.0 - climb * 9.5)) - 0.5) * fibres_show;
    }
    let along = axis * size.y + eddy * (0.012 + 0.05 * h);
    let strands = billow(vec2<f32>(along * 13.0 + s, up * 4.6 - climb * 4.4 + sway * 1.8));
    let threads = grain(vec2<f32>(along * 34.0 + s * 1.7, up * 11.0 - climb * 8.0 + curl * 3.0));
    let fuel = (1.0 - abs(axis) / wide) * 0.62 + 0.12 - 0.62 * pow(h, 1.5)
        + (strands - 0.5) * (1.1 + 1.5 * h) + (threads - 0.5) * (0.16 + 0.3 * h);
    let gaps = grain(vec2<f32>(along * 21.0 + s * 2.3 + sway * 2.0, up * 8.5 - climb * 7.2 + curl * 4.0));
    let crumbs = grain(vec2<f32>(along * 58.0 + s * 0.7 + sway * 3.0, up * 26.0 - climb * 15.0));
    // Fibres along the flow, between them the dark.
    var fibres = 0.5;
    if fibres_show > 0.0 {
        let lie = along * 0.85 + across * 0.35;
        let fine = grain(vec2<f32>(lie * 95.0 + s * 0.7, up * 9.0 - climb * 9.0)) * 0.6
            + grain(vec2<f32>(lie * 170.0 + s, up * 17.0 - climb * 13.0)) * 0.4;
        fibres = mix(0.5, fine, fibres_show);
    }
    // From afar, where they blur together, the fire keeps its body.
    let torn = fuel + 0.06 + 0.14 * (1.0 - fibres_show) - smoothstep(0.44, 0.76, gaps) * (0.22 + h) - (crumbs - 0.42) * (0.25 + 0.7 * h)
        - (0.62 - fibres) * (0.45 + 0.5 * h);
    let inside = smoothstep(0.0, 0.16, h) * (1.0 - smoothstep(0.8, 1.0, h))
        * (1.0 - smoothstep(0.78, 1.0, abs(at.x))) * body.a;
    let solid = smoothstep(0.0, 0.07, torn) * inside;
    let air = smoothstep(-0.3, 0.05, torn) * 0.06 * inside;
    let soot = smoothstep(-0.12, 0.14, fuel) * inside * (0.8 - 0.35 * h);
    let heat = clamp(torn * (1.0 - 0.6 * h) + (strands - 0.5) * 0.95 + (fibres - 0.5) * 0.95 + 0.05, 0.0, 1.0);
    let skin = body.rgb * vec3<f32>(0.09, 0.03, 0.05);
    let colour = mix(mix(skin, body.rgb, smoothstep(0.04, 0.42, heat)), hot, smoothstep(0.42, 0.98, heat));
    // Soot is what the gaps left: next to black, and only where no fire is.
    let dark = soot * (1.0 - solid);
    return vec4<f32>(colour * solid + body.rgb * (air + dark * 0.006), solid * cover + dark);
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
    let span = fwidth(in.uv);
    @if(!WARP)
    let flat_x = dpdx(in.uv);
    @if(!WARP)
    let flat_y = dpdy(in.uv);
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
        if in.sheet.x == 0u && in.sheet.y == WATER {
            return water(in, along, down);
        }
        if in.sheet.x == 0u && in.sheet.y == NACRE {
            return nacre(in, along, down, span);
        }
        if in.sheet.x == 0u && in.sheet.y == PICTURE {
            return picture(in, flat_x, flat_y);
        }
    }
    var sprite: vec4<f32>;
    var lit = 1.0;
    if in.sheet.x == 0u || in.sheet.x == FLAME {
        sprite = textureSampleGrad(layers, layers_sampler, uv, layer, dx, dy);
    } else {
        sprite = flipbook(uv, dx, dy, layer, in.sheet);
        // Light on paint only: what adds light has none falling on it.
        lit = mix(1.0, sprite.b, painted);
    }

    // After every read of a texture: Chrome refuses one behind a return that
    // not all pixels take.
    if in.sheet.x == FLAME {
        return flame(in.uv, in.noise_uv.x, in.noise_uv.y, in.params.yz, in.body, in.hot.rgb, in.params.w, span);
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
