# Bevy 0.20 on WebGPU: the device's limits are read on every draw

Date: 2026-12-17. Found in a Chrome profile of the hub (WebGPU build, RTX 3070 Ti, about 72 FPS, main thread about 100% busy). For an upstream issue; nothing here is patched in this repository ([ADR 0131](../decisions/0131-hub-frame-time.md)).

## What happens

- `bevy_pbr` 0.20.1, `src/render/mesh.rs` (about line 4543), in `SetMeshBindGroup::render`, runs once per draw in every binned phase (shadow, prepass, opaque):

  ```rust
  let skins_use_uniform_buffers = skins_use_uniform_buffers(&render_device.limits());
  ```

- `RenderDevice::limits()` (`bevy_render` 0.20.1, `src/renderer/render_device.rs`) calls `wgpu::Device::limits()`.
- On the WebGPU backend, `wgpu` 30.0.0 (`src/backend/webgpu.rs`, `WebDevice::limits`) answers with `map_wgt_limits(self.inner.limits())`: it fetches the browser's `GPUSupportedLimits` and reads each field through wasm-bindgen, about 40 calls from WASM into JavaScript, then builds a `wgpu::Limits` (whose `Default` also shows in the profile).
- Native backends answer from a cached struct, so the cost only shows on the web.

## Cost observed

In a 30 s profile at about 13.9 ms a frame, `map_wgt_limits` and its JavaScript getters took about 1.2 ms a frame (about 9.8% of the main thread inclusive), most of it under the shadow pass, the rest under the prepass and opaque pass. It grows linearly with draw calls.

## Suggested fix upstream

The device's limits cannot change after it is created, so either:

- `bevy_render`: cache `wgpu::Limits` in `RenderDevice` at creation and return a reference (`limits(&self) -> &wgpu::Limits`), or
- `bevy_pbr`: work out `skins_use_uniform_buffers` once (for example in a resource at render startup, as other limit-derived flags are) instead of per draw, or
- `wgpu` (WebGPU backend): cache the mapped limits in `WebDevice` and `WebAdapter`.

Any one removes the cost; the first helps every other per-frame caller too.

## What this repository does instead

The repository pins released dependencies, so it does not `[patch.crates-io]` Bevy. It reduces draw calls (small character parts cast no shadow, shared materials let fighters and dummies instance) and shows the draw counts per pass in the `?debug` panel, so the effect of each change can be read in the browser.
