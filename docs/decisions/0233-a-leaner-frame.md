# ADR 0233: A leaner frame

Status: proposed 2027-01-01 (built on `feat/speed-frame`; waits for the user's look). Builds on [ADR 0160](0160-fewer-shadow-draws.md), [ADR 0161](0161-gpu-occlusion-culling.md), [ADR 0204](0204-hud-updates.md) and [ADR 0229](0229-a-quicker-hub.md).

## Context

Since ADR 0229 a frame in the browser waits for the processor, not for the graphics card: on arrival in the hub at High about 3.8 of 4.3 ms were the page's only thread, and a picture a ninth of the size took 4.1 ms. A profile of the shipping build with its function names kept showed where the time went, in the hub and in practice:

- Every draw asked the browser for all of the device's limits: thirty calls out of the engine, each time, to learn one thing that never changes. In practice that was a fifth of the frame.
- The hub's flames were built again each frame, 450 KB of triangles, and uploaded.
- Bevy made the meshes' bind groups again each frame, 49 of them, though they held the same buffers as two frames before.
- The list of joints was uploaded up to the longest it had ever been: 339 KB, of which a third was in use.
- The shadow maps drew each piece of scenery by itself, once for each cascade: about 800 of practice's 930 draws.

## Decision

Nothing in Bevy is patched; each of these stands in the place of something of Bevy's through what it makes public. The picture stays the same.

1. **The device's facts are read once** (`web/src/bridge/device-facts.ts`): the page gives `GPUDevice.limits` and `.features` a remembered answer before the engine starts.
2. **A draw asks nothing** (`lean_frame.rs`): `SetMesh` does what Bevy's `SetMeshBindGroup` does for a device that keeps skins in storage buffers. Bevy's materials look their draw command up by type, so ours is entered under theirs. This game has no lightmaps, which it leaves out.
3. **Bind groups are kept** while their buffers are the same, in two sets, since skins swap two buffers in turn.
4. **The joint list ends after the last skin in use.**
5. **Flames move on the graphics card** (`fire.wesl`): all fires share one mesh and all candles another, and the vertex shader does what `fire.rs` did, by the same formulas. The processor only shows the near ones and flickers their lights.
6. **Scenery that stands still casts its shadow together** (`joined_shadows.rs`, `[join]` in `assets/data/shadows.toml`): a second after the last piece has come, the casters in each corner of 24 by 24 m become one mesh of positions that only the key light sees. What has holes, fades nearby, casts only near the camera or is large keeps its own shadow. If one of a group moves, hides, goes or changes its mesh or material, the group comes apart in that frame.
7. **A crowd's poses are spread over the frames** (`animation_lod.rs`). Far and hidden bodies pose a few times a second, but those that arrived together all did so in the same frame. Each now has its own moment in the interval.
8. Two small ones: the hub plan's digest is worked out once, and bodies are searched for empty hands only when somebody came, went or changed weapons.

In WebGL2 only 4 to 8 apply: skins lie in another kind of buffer there.

## Measured

Headless Chrome on an RTX 3070 Ti without a frame limit, shipping settings with function names kept, both versions open in one session and measured in turns of half a second. Time of the page's main thread for a frame, in ms. Other work ran on the computer, so only pairs compare.

| | Before | Now | |
| --- | --- | --- | --- |
| Hub, 640×360, WebGPU, run A / B | 3.80 / 7.20 | 2.37 / 4.61 | -38% and -36%, quicker in 24 of 24 turns |
| Hub, 1920×1080, WebGPU, run A / B | 3.68 / 3.40 | 2.36 / 3.44 | the card is the limit: the thread waits for it |
| Practice, 1920×1080, WebGPU, run A / B | 4.52 / 3.48 | 2.85 / 2.37 | -37%, 12 of 12, twice |
| Hub with 63 bots, 1920×1080, WebGPU, three runs each | 8.75, 8.22, 9.94 | 6.93, 8.29, 8.49 | -12% on average; runs vary as the bots walk |

WebGL2 was measured against the quick build only: hub 7.53 to 4.70 ms (10 of 10 turns), part of which is the build.

The page opened second came out up to 13% quicker than the first whatever it held, so what counts was run in both orders.

**Slow frames in a crowd.** Before the poses were spread, 23 of 472 frames took over 1.7 times the median, and the 95th percentile was 1.7 times it; after, 3 of 637, and 1.2 times.

Draws a frame: practice 928 to 330, hub 602 to 522. Written to the card: hub 829 to 143 KB, practice 378 to 221 KB.

**The quick build** that `deploy` serves while developing takes 10 to 18% longer on the main thread than the shipping one, hub and practice, in both orders: about 0.5 ms of 3.8.

**The picture.** With time held, practice with joined and with separate shadows has no pixel different. In the hub, two pictures of the same version differ by as much as one of each. Braziers look alike side by side in WebGPU and WebGL2.

## Tried and left

- **Sorting lamps into clusters on the processor** instead of the graphics card, which saves six passes' setup: no difference that could be told from noise (hub 5 of 12 turns quicker, practice 7 of 12).
- **The page's state each frame** (0.2 ms with the page's own work): ADR 0204 settled what it says and when; not touched.

- **`opt-level = 3` for our own crates** (the dependencies have it since ADR 0217). Everything at 3: with 63 bots 6.93, 8.29, 8.49 became 6.38, 7.50, 8.36 ms (-6%); the quiet hub showed no difference beyond the order of the pages; startup the same (11.9 and 12.0 s). The module without names grows from 48.0 to 50.1 MB, 11.4 to 12.1 MB with gzip. Only `arena-client`, `arena-sim` and `arena-protocol` at 3: 9.59, 7.24, 9.40 ms, no gain shown. Left as it is: 6% more download for a gain hardly above the noise.

## What is left

Under the profiler, of 2.7 to 3.3 ms in the hub: shadow passes 0.3, the page's state and what React does with it 0.25, the depth and color passes 0.4, clustering of lamps 0.25, glow 0.1, poses 0.1, Bevy's own scheduling 0.3. No single waste stands out; each is the work of a frame. Calls from the engine into the browser are the floor: about 500 draws with their bindings, 26 passes and 50 objects made a frame come to roughly 1 ms. Going much lower takes fewer passes and draws, or render bundles, which Bevy does not use.

## Loading

Taken up in [ADR 0234](0234-a-load-that-does-not-stand-still.md).

Measured, not changed: the limits in `assets/data/loading.toml` keep the user's sound whole. Second visit with a warm cache, page opened to hub shown: 11.9 to 12.4 s, of which 7.4 to 8.6 s in tasks over 50 ms, the worst 2.5 to 3.3 s. The table is from a slower run under the profiler (17.8 s, 12.4 s in long tasks). When something else used the graphics card fully, the same load took about a minute.

| What the thread does | s |
| --- | --- |
| Stands still in the next write to the card, while the browser's graphics process builds pipelines (shows as skins, prepass textures) | about 7.4 |
| Uploads textures, 8 MiB a frame (the deliberate pace) | 1.7 |
| Turns shaders from WESL to WGSL | 0.85 |
| Halves large textures for the quick first picture | 0.45 |
| Reads models, 0.13 of it tangents | 0.38 |
| Meshes to the card | 0.16 |
| Reads our data files | 0.1 |
| The rest: frames drawn under the cover, the page, the browser | about 6 |

Proposals, by what they may give on that scale:

1. **Build pipelines without waiting** (`createRenderPipelineAsync`): most of the 7.4 s would stop blocking, though the whole would hardly be shorter. wgpu 30 does not offer it in the browser; it needs a change there or one at the page, like the device's facts. The graphics process would be as busy as now, so the sound must be tried first.
2. **Ship the shaders as finished WGSL**, made at build time: up to 0.8 s.
3. **Keep the halved textures as files**: 0.4 s, for some more download.
4. **Put tangents into the models**: 0.1 s.
