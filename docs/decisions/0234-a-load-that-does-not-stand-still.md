# ADR 0234: A load that does not stand still

Status: proposed 2027-01-01 (built on `feat/speed-load`, over `feat/speed-frame`; waits for the user's ear and eye, scenario 171). Follows "Loading" in [ADR 0233](0233-a-leaner-frame.md). The limits of `assets/data/loading.toml` stay as they were.

## Context

The user's complaint: a long loading bar, and the page frozen for most of it. ADR 0233 found most of the time in the browser's graphics process building pipelines.

Long tasks show only part of that. At a normal frame rate the page's own thread is mostly free; the picture stands still because the graphics process does nothing else while it compiles. So this record counts **standing still**: all time between two frames more than 50 ms apart.

What one load builds in WebGPU: 99 pipelines, all distinct, 20 of them compute. 19 are never used before the cover lifts, most of them never at all: Bevy's sky, ambient occlusion and light probe passes, which this game does not have. 98 shader modules, 1.8 million characters.

**The second visit compiled everything again.** 76 of the 98 modules had another text than on the visit before: the same declarations in another order. Bevy's shader linker (`wesl` 0.6) keeps names in sets that go by memory address. To the browser each was a new shader, so its cache on disk never answered.

## Decision

Nothing in Bevy or wgpu is patched. Both parts stand at the page, like the device's facts of ADR 0233, in WebGPU only.

1. **Each shader in one fixed order** (`web/src/bridge/steady-shaders.ts`). WGSL gives no meaning to the order of declarations, so the page sorts them before the browser sees them: 18 ms for all. Every visit then sends the same texts, 75 instead of 98, and the browser answers from its cache.
2. **Render pipelines are compiled beside the frames** (`web/src/bridge/pipelines.ts`) while a loading screen is up, with `createRenderPipelineAsync`, at most `pipelines_at_once` together. The engine gets a stand-in; draws that use an unfinished one are left out of that frame, behind the cover. The cover waits until all are finished, so the picture it lifts on is whole. Once it is up, pipelines are made as before.
3. **Compute pipelines are compiled when first used**, since none of their work may be left out. Those never used are never compiled.
4. **Slow frames no longer hold the cover up** where pipelines are counted this way (`startup.rs`). The last look round needs 58 settled frames, and one over 0.1 s started it again, as a sign of a compile. With the graphics card busy elsewhere no frame was quick enough, and the cover stayed up to its time limit.

`pipelines_at_once = 2` in `assets/data/loading.toml`; 0 switches parts 2 to 4 off.

## Measured

Headless Chrome on an RTX 3070 Ti at 240 Hz, 1920×1080, shipping build with function names, server on the same computer; page opened to hub shown. A first visit has a new browser profile and shaders the driver has not seen. Two runs of each, in the order new, before, before, new; a build ran on the computer during the second half.

| WebGPU | Before | Now |
| --- | --- | --- |
| First visit, total | 10.8 / 16.0 s | 9.8 / 13.5 s |
| standing still | 8.1 / 12.5 s | 2.1 / 3.6 s |
| longest stop | 1.4 / 1.8 s | 0.4 / 0.7 s |
| page's thread in tasks over 50 ms | 1.2 / 2.4 s | 1.3 / 2.7 s |
| Second visit, total | 10.1 / 16.8 s | 4.6 / 7.0 s |
| standing still | 7.3 / 13.2 s | 1.5 / 3.0 s |
| longest stop | 1.2 / 2.1 s | 0.3 / 0.6 s |
| page's thread in tasks over 50 ms | 1.2 / 2.5 s | 1.2 / 2.5 s |

**How many at once**, first visit, one session without other work:

| | Total | Standing still | Longest stop |
| --- | --- | --- | --- |
| 0 (fixed order only) | 12.5 s | 10.1 s | 2.2 s |
| 2 | 8.6 s | 2.0 s | 0.4 s |
| 4 | 7.1, 7.3 s | 2.1, 1.9 s | 0.4 s |
| 8 | 5.7 s | 2.0 s | 0.4 s |

**With the card fully used by another program**, first visit: 50 to 57 s with the fixed order only (four runs), 33 to 41 s with pipelines beside the frames (4 at once: three runs, 2: one).

**The picture.** At the moment the cover lifts and 3 s later both versions draw the same meshes, materials and textures, and the same draws but for a few that depend on the moment. Running and turning for 25 s after a first visit: no task and no frame over 50 ms in either, and the same two late pipelines.

**WebGL2** is as it was (one run, with the version before, while another program used the card): 68 s for a first visit, 62 of them in 53 waits for a program to link, the longest 17 s; 9.0 s for a second. Its shader texts are the same on every visit, so its cache works. None of this touches it.

## The sound

The user's audio crackled when the graphics driver was busy in bursts. What changes:

- **Second visits** give the driver much less to do: nothing is compiled again.
- **First visits** compile the same pipelines, two at a time without the pauses a frozen picture made. This is denser work for the driver than before, and nobody has listened to it yet. If it crackles: `pipelines_at_once = 0`. The fixed order is not part of that switch and adds no work.
- Textures keep their pace of 8 MiB a frame. But frames that no longer stand still come quicker, so the textures of a load arrive in a shorter time. That holds for second visits too.

## Tried and left

- **Shaders shipped as finished WGSL.** Turning WESL into WGSL takes 0.46 s of a second visit. Bevy makes the text inside its `ShaderCache`, for each set of shader definitions, and offers no place to hand in a finished one; only a few of our own materials could go round it. Without a change in Bevy there is no way for its own shaders, which are most of it.
- **Workers for decoding.** Measured at full speed, not under the profiler's load of ADR 0233: reading models 0.23 s, of it tangents 0.08; decoding pictures 0.07; halving large textures 0.04. The module would have to run a second time in a worker and the results be copied back. Not worth it for any of them.

## What is left

- **The longest stop**, 0.3 to 0.4 s, comes twice: starting the engine, and its first frame (setting up Bevy's schedules, the first shaders, the light baked from the sky at 0.09 s).
- **The network is idle** for part of the load. The hub's files are asked for only once the first warmup is done, two models at a time: after 2.9 s of a second visit, after about 7 s of a first, with nothing on the line for most of the time since 2 s. On a local server this costs nothing; over the internet, fetching them ahead into the browser's cache, without decoding, would overlap the download with the compiling. It was not measured.
- **The processor is idle** for about a fifth of a second visit, by the pacing that keeps the sound whole.
- **WebGL2's first visit** could compile its programs side by side if their texts were known before; see the [backlog](../../planning/backlog/2026-12-29-webgl2-first-visit.md).
