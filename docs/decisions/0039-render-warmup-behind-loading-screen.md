# ADR 0039: Render warmup behind the loading screen

Date: 2026-11-14. **Status: accepted for local integration**, at the user's
request to pre-render the models behind the loading screen so play does not
start with choppy frames. Human browser review is pending.

## Problem

The loading overlay hid after the character asset reported ready and 10 frames
had passed. Bevy uploads meshes/images and compiles render pipelines lazily,
for what the camera actually draws. On the web each new shader variant and
large texture upload can stall a frame. That work therefore landed in the
first seconds of play: the newly visible dressed character, scenery outside the
first view, and the Pulse beam on first use. The draft startup gate from the
ADR 0035 work existed but was not wired in.

## Decision

Wire in `crates/arena-client/src/startup.rs` (presentation only):

- **Assets first.** Wait for the character to finish (ready, failed or
  placeholder), as before. Arena textures and sky are also waited for, but for
  at most 60 s, because they are decoration.
- **Render behind the overlay.** The overlay stays up while Bevy keeps
  rendering underneath. During warmup the camera holds each of four 90°
  headings around the player for 6 frames and then 10 frames at the real view.
  The eye snaps instead of easing, so no camera swing shows after loading. The
  Pulse beam is drawn during warmup.
- **Readiness from the render world.** During extraction the gate counts
  pipelines still waiting to compile, spawned meshes without GPU copies,
  material/sky textures without GPU images, and the total pipeline count.
  Readiness needs a full sweep plus the home view with nothing pending, no new
  pipeline and at least 0.35 s of fresh frames. Any new pipeline or upload
  restarts the sweep. Once ready, the gate never re-locks.
- **Never trap the player.** Warmup gives up after 15 s and reports
  `timedOut: true`. Pipeline errors do not block; Bevy still logs them.
- **Bridge.** The snapshot gains an optional, validated
  `startup: { phase, ready, pending, timedOut }`. The loading screen waits for
  `startup.ready` and shows "Preparing the arena…" once assets are in. Older
  clients without the field keep the previous rule.

The draft's unused in-memory character preloading (an extra asset source fed
by browser-fetched bytes) was not wired in and is removed. A copy of the draft
was kept outside the repository during the change.

## Verification

Rust tests cover waiting for the character and GPU uploads, the four-heading
sweep and home settle, restart on a new pipeline, ignoring stale render
reports, the warmup timeout, the scenery limit and never re-locking. Vitest
covers the loading screen staying up through warmup and the snapshot rejecting
inconsistent or unknown startup states. `./scripts/check.sh`, WASM Clippy with
warnings denied and the full web build passed locally.

No browser was launched, so neither the hitch improvement nor the added loading
time (expected well under a second when nothing new compiles) has been
observed. WebGL drivers may still defer some shader work to first use, and
effects that never appear during warmup can still compile on first sight.
Human review should check the first seconds after loading (turning the camera,
first Pulse, first jump/strafe), loading duration and console warnings.

## Amendment 2026-12-17: gentle on the GPU driver

**Status: accepted for local integration**, at the user's request; human
review with LatencyMon is pending (docs/BROWSER.md scenario 89).

**Problem.** After loading was spread out on the page's thread (2026-12-14:
hub models two at a time after the arena, a 6 ms per-frame mip budget), the
user's audio still crackled in every app while the game loaded (Windows,
Chrome, WebGPU, RTX 3070 Ti, a USB audio interface), and once the interface
had to be replugged. The game opens no audio. LatencyMon during one load:
`nvlddmkm.sys` 66,614 DPCs, the longest 1.05 ms, 787 ms in all;
`dxgkrnl.sys` 32,280, longest 0.25 ms, 654 ms; `Wdf01000.sys` (the USB
audio's framework) 18k; network drivers negligible. So bursts of GPU driver
work starved the USB audio. `?debug` showed ready at 6.9 s and 20 long tasks,
the longest 912 ms.

**What the bursts were** (from the code and the shipped assets; no profile of
the user's machine):

- Every texture that finished loading in a frame went to the GPU in that
  frame, and every texture this client changes after loading went twice:
  Bevy uploads an image when it is added and again, whole, after each change.
  Model textures get their mips a frame or more later, arena textures too
  when the mip budget defers them, and the sky is re-viewed as a cube. The
  town's 215 distinct textures (27 of them 2048², 131 of them 1024², all
  JPEG or PNG decoded to RGBA8) are about 1.1 GB without mips and 1.5 GB
  with them, so loading the hub wrote about 2.6 GB of texture data. Images
  that land in the same frame go together: the kit's 22 come out of one
  task (below), about 81 MB in one frame. None ship GPU-compressed.
- Mesh data shares a few GPU buffers (slabs) per vertex layout that start at
  1 MiB and grow by half: the town's largest layout, about 77 MiB, was
  reallocated and copied eleven times as its models arrived.
- The 912 ms task is most likely the character kit's GLB: in the browser,
  Bevy's glTF loader decodes a GLB's embedded images one after another in one
  task (natively it decodes them in parallel), and the human male kit embeds
  sixteen 1024–2048 px JPEGs and six PNGs, plus tangent generation for its
  35k vertices. The hub models already refer to their images by path, so each
  is its own load.
- Pipeline creation: Bevy 0.20 creates every queued pipeline in one call each
  frame, synchronously in the browser, with no limit to set. The `warming`
  phase itself is frames with nothing new (any new pipeline or upload puts it
  back in `render`).

**Decision.**

- **Textures are capped per frame** (`texture_upload_kib_per_frame` in
  `assets/data/loading.toml`, 8 MiB): `crates/arena-client/src/loading.rs`
  sets Bevy's `RenderAssetBytesPerFrameLimiter` just before textures are
  prepared and lifts it before meshes. Textures past the cap wait a frame;
  one always goes (the largest is the sky's 25 MB). The spell effects'
  texture arrays, far larger, are filled a mip level at a time within the
  same cap since 2026-12-18 ([ADR 0132](0132-cinematic-spell-vfx.md)).
  Meshes are never held:
  meshes Bevy's cap held back were never drawn when it was tried on
  2026-12-11, and its mesh allocator writes their data on arrival anyway.
- **No texture is uploaded twice.** Right after each frame's asset events,
  `textures::hold_until_prepared` takes the images this client will still
  change (model and arena textures that will get mips, the sky until it is
  a cube) out of the render world (their `RenderAssetUsages` lose
  `RENDER_WORLD`), and gives each back once it is done, so it goes to the GPU
  once, finished. This removes about 1.1 GB of the hub's texture writes,
  about 50 MB of the kit's (its colour maps; its normal maps get no mips)
  and the sky's second 25 MB.
- **Mesh slabs start at 4 MiB and double** (`mesh_slab_start_mib`,
  `mesh_slab_growth`): five growths for the town's largest layout instead of
  eleven, at the cost of up to half a slab unused per layout.
- **Kits ship their images as files.** The web build's copy of each finished
  kit (`scripts/character_kits.py`, `ship_glb`) moves its embedded images to
  `characters/kits/images/<hash>.<ext>` (as `scripts/hub/share_textures.py`
  does for the hub), so each is decoded in its own task. The source GLBs are
  unchanged; `check-static-assets.py` fails a kit that still embeds images.
- **Measured where the user can see it.** `?debug`'s `loading` gains `gpu`
  (`maxFrameBytes`: the most texture and mesh data in one frame;
  `totalBytes`; `maxFramePipelines`, counted while either loading screen is
  up) and the longest task's start and the phase it began in
  (`longTasks.longestAtMs`, `longestPhase`). Telemetry is unchanged.

- **Every loading limit is data.** The 2026-12-14 limits, which the user
  found did not help the audio, are now in `assets/data/loading.toml` beside
  the GPU ones, unchanged: `hub_models_after_arena = true` (hub models wait
  for the arena's loading screen), `hub_models_at_once = 2` and
  `mip_budget_ms = 6`. They are page-thread limits; once the user's
  LatencyMon test confirms the GPU pacing, relaxing them for load time is a
  data change.

**Not done.** Pacing pipeline creation inside `bevy_render`
(`PipelineCache::process_queue` takes every waiting pipeline) would mean
patching the pinned dependency; the next amendment paces it from our side. Spreading
textures spreads some of it, since a material's pipeline is specialised only
once its textures are on the GPU; `maxFramePipelines` shows how much is left.
**GPU-compressed textures** (KTX2 with BC7 for the WebGPU desktop build, BC1
or BC3 where WebGL2 lacks BC7, ASTC or ETC2 on mobile, mips made offline)
would cut the town's 1.5 GB to about 0.37 GB (BC7, a quarter) or 0.19 GB
(BC1 for opaque colour, an eighth), send each texture as one ready block, and
remove the JPEG decoding and mip making from the page's thread altogether.
That needs an encoder in the asset pipeline and a per-renderer choice of
format: the larger follow-up.

**Expected effect.** The most texture data in one frame drops from the kit's
whole set (about 81 MB, then its mipped copies) to 8 MiB plus at most one
texture, and the hub's total from about 2.6 GB to 1.5 GB; slab
reallocations fall by more than half; the 912 ms task should split into tasks
of one image each (about 100 ms for a 2048 px JPEG). Loading may take a little
longer: the arena's roughly 310 MB of textures need about 40 frames at the
cap. Verified by unit tests (the settings, the cap's systems, the hold and
release, the load report, the kit's shipped images, the snapshot and the
trace); not observed in a browser or with LatencyMon.

## Amendment 2026-12-17 (second): new pipelines a few at a time

**Status: accepted for local integration**, at the user's request; human
review with audio playing is pending (docs/BROWSER.md scenario 86).

**Problem.** With the texture cap and single uploads, the user still heard
a slight crackle, now about halfway through "Entering the hub" (Windows,
Chrome, WebGPU, RTX 3070 Ti, Focusrite USB interface). LatencyMon over a
separate 23 s run: no DPC over 1 ms (longest `nvlddmkm.sys` 916 µs), 5 of
500 µs or more. A Chrome trace of a hard reload (15.4 s) shows the GPU
process's main thread in eight long tasks: 181, 184, 483, 387 and 206 ms
while the arena loads and 242, 223 and 206 ms around the hub's warmup.
Of its other 8,358 tasks none took over 28 ms. Each long task begins
right after a page frame. The trace's CPU samples (every 0.15 ms) catch the
page in `createShaderModule` or `createRenderPipeline` within 35 ms before
four of them, the hub's first included. The trace has no GPU categories, so
what the tasks are is inferred, not shown.

**What the long tasks are (likely, not proven).** Bevy 0.20.1's
`PipelineCache::process_queue` creates every queued pipeline in the frame
it is queued. In the browser that is synchronous
(`create_pipeline_task` blocks on the task on wasm), through wgpu 30's
WebGPU backend, `GPUDevice.createRenderPipeline` (never the async
version), and the GPU process compiles it: WGSL to HLSL to DXIL, then the
driver. A mesh queues pipelines the first frame it is drawn with a vertex
layout and material features no mesh had (a variant): its colour pass and
its shadow pass. The long tasks come in units of about 180–240 ms. The two
longer ones are about two units each. Nothing falls between 28 and 181 ms.
So one unit is most likely one colour-pass pipeline (Bevy's PBR fragment
shader), and shadow pipelines, being far smaller, are cheap. The hub's two
tasks fall in consecutive frames. The second follows a 7 ms page frame, so
the hub was already creating about one expensive pipeline a frame.
**Spreading cannot make one pipeline faster.** It can stop two expensive
pipelines from landing in one frame, as in the arena's 483 and 387 ms tasks,
and it can space them out. Fewer variants mean fewer ~200 ms tasks in all.

**The hub's variants** (from the shipped GLBs: 59 placed models). All are
double-sided:

| Vertex layout | Alpha | Material features | Models |
|---|---|---|---|
| position, normal, UV0, tangent | opaque | normal map | 16 (props, fountain, trees, dummy) |
| + vertex colour, UV1 | opaque | normal map, occlusion on UV1 | 51 |
| + vertex colour, UV1 | mask | (no normal map) | 22 |
| + vertex colour, UV1 | blend | colour on UV1 (no normal map) | 22 |

Read from the assets, each kind could come twice: once for models that fade
at a distance (Bevy's `VISIBILITY_RANGE_DITHER`) and once for those always
drawn (landmarks, the planters' trees, the dummies). The emissive-strength
materials share the opaque kind.

**Decision.**

- **New variants appear one a frame while a loading screen is up**
  (`crates/arena-client/src/pipeline_pacing.rs`;
  `pipeline_variants_per_frame = 1` and `pipeline_variant_rest_frames = 2`
  in `assets/data/loading.toml`, 0 to switch it off). Each new mesh with a
  `StandardMaterial` waits on a render layer that no camera or light draws
  (layer 31) until extraction knows its variant: Bevy's vertex layout and
  mesh key bits, `StandardMaterialKey`, alpha mode, unlit, skinned,
  crossfading range, shadow caster. A mesh of a variant already drawn
  appears the next frame. A new variant appears once all its material's
  textures are on the GPU, because before that Bevy cannot build its
  pipelines and several would arrive together. At most N new variants
  appear in a frame, with two frames' rest after. For three frames its
  meshes skip frustum culling, so their colour and shadow pipelines are
  built then, not in a burst when the sweep turns toward them. Held meshes
  count as pending, so neither warmup settles while any wait. Game-hidden
  meshes, and meshes waiting over 1,200 frames, are let go. The game's own
  render layers are left alone. When no loading screen is up, nothing waits.
- **No extra variants from the pacing.** Landmarks, the planters' trees and
  the training dummies get a fading range beyond any camera
  (`hub::ALWAYS_REACH`, 100 km), so they share the faded models' variants.
  Without it the pacing added four variants (counts below). Nothing looks
  different: the dithered fade starts at 90 km.
- **Measured.** `?debug`'s `loading.gpu` adds `arenaPipelines` (pipelines
  Bevy had when the arena's warmup finished), `hubPipelines` (how many more
  when the hub's first finished), `variants` (new variants the pacing
  showed) and `maxFrameVariants`. `maxFramePipelines` no longer counts,
  as one frame, the pipelines made between the two loading screens. The
  native client still logs the same report when ready.

**Counted natively** (`arena-proclab --client hub`, which logs `?debug`'s
report when ready; llvmpipe, software Vulkan; Bevy creates pipelines
asynchronously there, so "in one frame" means queued, not compiled):

| Build | Arena's pipelines | Hub's new | New variants paced | Most in one frame |
|---|---|---|---|---|
| Before this amendment | 59 | 8 | – | 50 |
| Pacing, no `ALWAYS_REACH` | 57 | 12 | 11 | 45 |
| Pacing and `ALWAYS_REACH` (shipped) | 57 | 8 | 7 | 45 |

The hub's 8 are the four kinds' colour and shadow pipelines. Before the
pacing, the four "could come twice" variants did not: Bevy apparently
specialised the fading models before their range reached the render world,
so they were drawn without the dithered fade. Held until Bevy knows them,
they now get it (props fade over 108–120 m, buildings over 324–360 m, as ADR
0084 meant), and `ALWAYS_REACH` keeps that from doubling the kinds. The most
pipelines in one frame (45–50) is the first frames' engine pipelines
(post-processing, sky, UI, the first meshes), which are not `StandardMaterial`
meshes and are not paced. In the browser those are the arena's first long
GPU-process tasks.

**Not done, for later.**

- **Fewer variants still** would need the models rebuilt: the four kinds
  above could become two, by giving the prop layout vertex colour and UV1
  and by baking occlusion differently. The blend and mask parts (decals and
  cut-outs) stay distinct.
- **Warming the town's pipelines during the arena's loading screen** is
  possible without loading the town. Pipelines depend only on the four
  variants, not on the models, and the arena and hub share the camera's
  view settings (`graphics.rs`). A handful of tiny code-built meshes with
  the same vertex layouts and material features (placeholder 1×1 textures,
  a fading range) could stand behind the arena's cover, so the hub's
  warmup finds nothing new. Alternatively, one small building (it holds the
  three kinds with vertex colour) and one prop could load before the
  arena's warmup ends. Loading order is unchanged for now, at the user's
  request: they will relax `hub_models_after_arena` step by step.
- **Chrome's own shader cache.** If Dawn's on-disk cache served these
  pipelines, a reload would compile little. The long tasks on a reload
  suggest it did not here; why is unknown.

**Expected effect.** The arena's two double-length tasks (483 and 387 ms)
should become single ones (about 200–240 ms) with rests between. The hub
builds the same 8 pipelines as before, now one variant every third frame.
The first frames' engine pipelines are unpaced. The longest single
GPU-process task stays about one pipeline (~200 ms): whether that still
crackles is for the user to hear. Loading takes a few frames longer per new
variant. Verified by unit tests (the pacing, the hold and release, the
settings, the report and its snapshot); not observed in a browser or with
LatencyMon.

