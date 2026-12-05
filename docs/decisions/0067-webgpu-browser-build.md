# ADR 0067: WebGPU browser build with a WebGL2 fallback

Date: 2026-12-02. **Status: accepted for implementation**, at the user's request, as the first thing to try before considering another engine (the alternatives discussed were Godot, Unreal and Unity; none was chosen). Implemented in the working tree. Checked in headless Chromium with software WebGPU and WebGL2 (below); **reviewed by the user in their browser on 2026-12-05, who approved merging** on a real GPU (the renderer the loader chose was not recorded).

## Context

The browser client rendered through WebGL2 only. Bevy 0.20.1 caps WebGL2 at one directional light and one shadow cascade, which forced ADR 0065 to drop the fill light from browser builds and squeeze shadows into one 4096 px map reaching 75 m. WebGL2 also has no compute shaders, which rules out GPU-side effects and filtering. Chrome, Edge and Firefox ship WebGPU, and recent Safari does too; Bevy supports it through wgpu's `BROWSER_WEBGPU` backend.

Bevy 0.20.1 cannot put both backends in one binary. Its `webgl` and `webgpu` features select limits, bind group layouts and shader defs at compile time (`cfg(all(feature = "webgl", target_arch = "wasm32", not(feature = "webgpu")))` throughout `bevy_render`, `bevy_pbr`, `bevy_light` and `bevy_core_pipeline`), and with both on, `WgpuSettings` asks for `BROWSER_WEBGPU` alone. A WebGPU-only binary would leave out browsers without a usable WebGPU adapter.

## Decision

- **Two engine builds.** `arena-client` gains the features `webgl2` (default) and `webgpu`; Bevy's own `webgl2` feature moves from the dependency line to the first. `scripts/build-web.sh` builds both: the WebGL2 build as before (`pkg/arena_client*`), the WebGPU build with `--no-default-features --features webgpu` into `target/webgpu` (`pkg/arena_client_webgpu*`). Native builds are unaffected; both features only change wasm32 code.
- **The page chooses before loading the WASM** (`web/src/domain/renderer.ts`, used by `bridge/loader.ts`): WebGPU when `navigator.gpu` exists and `requestAdapter({ powerPreference: "high-performance" })` returns an adapter, otherwise WebGL2. `?renderer=webgpu` or `?renderer=webgl2` forces one, for comparison and diagnosis. The choice is logged (`Pitborn renderer: …`) and kept on `window.arenaShell.renderer`. Players download only the build they use.
- **The WebGL2 compromises apply to WebGL2 only.** `graphics::webgl2()` replaces the `wasm32` checks behind ADR 0065's limits: a WebGPU build spawns the fill light and draws the key light's shadows with four 2048 px cascades to 160 m, like native. `fillLight` in the lighting preset therefore reaches WebGPU browsers too.
- **WASM Clippy covers both builds** in `.github/workflows/client-build.yml` and `docs/BROWSER.md`.

No simulation, protocol, input or HUD change. The sky light's CPU bake (ADR 0065) stays; WebGPU could filter it on the GPU, but there is no need yet.

## Evidence (2026-12-02)

- `./scripts/build-web.sh` built both. WebGL2 WASM 34,991,195 bytes (7,596,778 gzip); WebGPU WASM 32,697,539 bytes (6,784,049 gzip). Build and bindings took 94 s with warm caches.
- WASM Clippy passed for both feature sets with `-D warnings`; `tests/domain/renderer.test.ts` covers detection, fallback and the override.
- Headless Chromium 1248 against the local Docker stack, software rendering (SwiftShader) for both: with WebGPU enabled the loader chose `webgpu`, Bevy reported `backend: BrowserWebGpu`, and the hub rendered with the character's shadow on the floor. With `?renderer=webgl2` the WebGL2 build loaded on ANGLE and rendered the same scene. Both ran at about 2 fps, as software rendering does; that says nothing about real-GPU performance. No console errors beyond the map editor's dev-only `/__map-editor/status` 404, which predates this change.

## Consequences

- The web build compiles the client twice: roughly double the WASM build time and `target/` space, and two WASM files in `dist/`.
- Two renderers to review. Lighting tuned in one can look different in the other (WebGPU adds the fill light and longer shadows). A rendering change needs a look in both until WebGL2 is dropped.
- If WebGPU starts but misbehaves on some GPU or driver, `?renderer=webgl2` is the workaround; there is no automatic fallback after the adapter check, and no saved preference yet.
- Compute-based work (GPU particles, GPU-filtered environment maps, Bevy features that require storage buffers or compute) becomes possible for WebGPU players, but anything players depend on must still work on WebGL2 while it is shipped.
- Open: measure frame time on real GPUs with each renderer, and decide whether to drop WebGL2 once WebGPU coverage among players is known.
