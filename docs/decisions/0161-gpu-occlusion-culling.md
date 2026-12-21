# ADR 0161: GPU occlusion culling stays off

Date: 2026-12-21. **Status: proposed** (on `overnight/occlusion-culling`): the switch exists and is off. Related: [ADR 0160](0160-fewer-shadow-draws.md) (fewer shadow draws, on its own branch).

## Context

The hub's buildings hide most of the props behind them, but those props are still drawn. Bevy 0.20.1 has two-phase GPU occlusion culling: an `OcclusionCulling` component on a view, which needs a `DepthPrepass`. The question was whether it cuts the game's draws in the WebGPU build. It cannot be used in the WebGL2 build, which has no GPU preprocessing.

## What the source says

`GpuPreprocessingSupport::from_world` in `bevy_render-0.20.1/src/batching/gpu_preprocessing.rs` sets culling mode only when all of these hold:

- the device has `Features::INDIRECT_FIRST_INSTANCE | Features::IMMEDIATES`;
- the device allows at least 12 storage textures and 10 storage buffers per shader stage;
- the adapter can run compute shaders;
- the backend is not OpenGL.

Otherwise the best it offers is `PreprocessingOnly`, and a view's `OcclusionCulling` is ignored.

In the browser, wgpu 30's WebGPU backend (`wgpu-30.0.0/src/backend/webgpu.rs`) maps `indirect-first-instance` but has no entry for `immediates`. Its `set_immediates` panics with "IMMEDIATES feature must be enabled". So in the browser Bevy can never reach culling mode. Its console should show "Some GPU preprocessing are limited on this device." Turning the component on in the WebGPU build would therefore only add the depth prepass, which is one more draw of every opaque mesh. The 12-storage-texture limit is also above what browsers commonly offer.

Culling also never lowers the number of draw calls the CPU issues, which `render_counts` reports. Culled meshes become empty indirect draws on the GPU. What it saves is vertex and fragment work on the GPU.

## Measured anyway, natively

The only device here that reaches culling mode is software Vulkan (llvmpipe: `--gpu software`, `WGPU_BACKEND=vulkan`). Offscreen client stills now take `ARENA_RENDER_DIAGNOSTICS=1`, which logs each pass's GPU time and pipeline statistics. `ARENA_OCCLUSION_CULLING=1|0` switches culling without a rebuild, in native builds only.

Hub stills at 640×360, one frame each. The GPU times are a CPU rasteriser's and are noisy.

| | Wide view, culling off | Wide view, culling on | Game camera, culling off | Game camera, culling on |
|---|---|---|---|---|
| Main pass vertex invocations | 1,969,554 | 1,836,488 (−6.8%) | 238,009 | 229,965 (−3.4%) |
| Main pass primitives | 805,807 | 753,729 (−6.5%) | 120,259 | 111,123 (−7.6%) |
| Added early prepass vertex invocations | — | 1,836,485 | — | 229,962 |
| Main pass GPU ms | 1,775 | 1,473 | 137 | 125 |
| Added early prepass GPU ms | — | 93 | — | 16 |
| CPU draw calls (opaque / shadow) | 7 / 27 | 7 / 27 (+6 prepass) | 5 / 29 | 5 / 29 (+4 prepass) |

With full GPU preprocessing, natively, the whole hub takes 5–7 opaque and about 30 shadow draw calls. These are multi-draws. Browser WebGPU has no multi-draw-indirect, which is why the browser's counts are in the hundreds and thousands (ADR 0160).

As an experiment, `OcclusionCulling` was also put on the key light so its shadow cascades culled too. At the game camera the shadow pass took 296 ms against 399 ms without. That was a single frame on the software rasteriser, and it needs the same features, so it was not kept.

## Decision

- `assets/data/culling.toml` has `occlusion_culling = false`. When it is true, `gpu_culling.rs` gives the game camera `DepthPrepass` and `OcclusionCulling`. It does so after the anti-aliasing setting, which removes the depth prepass when TAA is off, and never in the WebGL2 build.
- It stays off. Natively it hid only 3–8% of the main pass's work, while its prepass nearly doubled vertex work. In the browser it cannot cull at all, so switching it on there would only cost.
- To look at again when wgpu's WebGPU backend supports `immediates` and Bevy culls there, and then on the shadow cascades first, where the software measure saved the most.

## Checked by

- Tests: the shipped file is valid and off, and WebGL2 never culls.
- The measurements above, made with `ARENA_OCCLUSION_CULLING=0|1 ARENA_RENDER_DIAGNOSTICS=1 WGPU_BACKEND=vulkan cargo run --release -p arena-proclab -- --client hub --gpu software [--eye 0,30,45,0,0,0]`.
- No browser was used. The browser's console line is to be read by a person (docs/BROWSER.md item 99 on the shadow branch covers the draw counts).
