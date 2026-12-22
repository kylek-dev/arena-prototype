# ADR 0160: Fewer shadow draws: small and flat scenery, three cascades

Date: 2026-12-21. **Status: proposed** (on `overnight/shadow-draws`; pending the user's look at the stills and in the browser). Builds on [ADR 0065](0065-shadows-and-sky-light.md) (shadows) and [ADR 0084](0084-open-town-and-back-wards.md) (draw reaches).

## Context

In the hub the `?debug` panel showed about 7,300 entities, 1,250 meshes and 2,616 shadow draws (917 casters over up to 4 cascades) against 80 opaque draws. Frames spiked to 100–200 ms on a desktop RTX 3070 Ti. On the web each draw call costs CPU time, and the shadow pass was the largest pass.

## Measuring without a person

`cargo run -p arena-proclab -- --client hub|arena [--eye x,y,z,x,y,z]` takes an offscreen still of the real client (ADR 0066). It now also logs one line, `draw counts: {...}`, when the still is taken. That line gives the entities, the meshes and the meshes that cast shadows, and the previous frame's per-pass counts from `render_counts.rs` (the numbers the `?debug` panel shows). In WSL2 the client still now runs on the NVIDIA card, through the same relaunch as the VFX lab (`gpu.rs`). For native measuring only, `ARENA_SHADOWS=path` swaps in another `shadows.toml` without a rebuild. The web build never reads it.

These are native counts through wgpu's OpenGL backend. It batches more than the browser's WebGPU, so its draw counts are lower than the panel's (1,047 shadow draws natively, 2,616 in the user's browser). Mesh counts do not depend on batching. Both are given below, and the browser's own numbers are still to be read (docs/BROWSER.md item 99).

## Decision

All the numbers are in `assets/data/shadows.toml`, which is new. `crates/arena-client/src/shadow_casters.rs` reads it.

- **Only scenery is sorted.** Scenery means meshes under the hub's `Plaza` or the arena's `VenueEntity`, which includes their models and props. Characters, skinned meshes and effects keep whatever they had. Each mesh is sorted once, when its bounds first appear, by its world-space size:
  - smaller than 0.5 m (`never_below`): it casts no shadow;
  - flatter than 0.05 m (`flat_below`: floors, kerbs, the mosaic, rugs): it casts no shadow, because there is nothing under it for a shadow to fall on;
  - smaller than 2 m (`small_below`): it casts only while the game camera is within 30 m (`small_reach`), with 2 m of give either way so it does not flicker, rechecked every 0.25 s.
- **Three cascades over 100 m at High**, where there were four over 160 m. High is the default quality. The other qualities keep their old values, now in data, as does the WebGL2 build, which has one cascade.
- **Small parts of hub models fade sooner.** A hub model's meshes smaller than 1 m fade out at 60 m (`fade.small_below`, `fade.small_reach`) instead of at their model's reach. Only meshes that already fade are changed, because a range on a mesh that had none would need new pipelines (ADR 0084's note on `ALWAYS_REACH`). The model reaches themselves (`landmark_height`, `prop_size`, `prop_reach`, `building_reach`, `fade_share`) moved from constants in `hub.rs` into the same file, unchanged.

## Numbers

Native, 1280×720, High, the game camera (`game`) and a wide view over each venue (`--eye 0,30,45,0,0,0`, `wide`):

| View | Shadow meshes before → after | Shadow draws before → after | Opaque draws before → after | Shadow + opaque draws |
|---|---|---|---|---|
| Hub, game camera | 3,793 → 1,690 (−55%) | 1,047 → 449 (−57%) | 65 → 65 | 1,112 → 514 (−54%) |
| Hub, wide | 3,250 → 1,428 (−56%) | 903 → 366 (−59%) | 203 → 193 | 1,106 → 559 (−49%) |
| Arena, game camera | 1,524 → 839 (−45%) | 951 → 609 (−36%) | 40 → 40 | 991 → 649 (−35%) |
| Arena, wide | 1,506 → 719 (−52%) | 951 → 517 (−46%) | 115 → 115 | 1,066 → 632 (−41%) |

Shadow-casting meshes in the hub dropped from 3,439 to 2,614, and in the arena from 1,022 to 820. Shadow draws fell by 40% or more everywhere except the arena from the game camera (−36%). Each change was measured on its own first, in the hub (game camera), as shadow meshes and draws:

- flat scenery: 3,586 and 845;
- adding small scenery: 3,238 and 797;
- adding near-only casters: 2,925 and 718;
- adding 3 cascades over 160 m: 2,217 and 574;
- adding 3 cascades over 100 m: 1,690 and 449.

Four cascades over 100 m gave 2,144 and 575. Three over 80 m gave 1,476 and 392, but it would shorten how far shadows reach, so it was not taken.

## What it looks like

The stills were compared pixel by pixel, counting pixels whose colour changed by more than 40 (of 765):

| View | Pixels that changed |
|---|---|
| Hub, game camera | 0.09% |
| Arena, game camera | 0.00% |
| Hub, wide | 1.09% |
| Arena, wide | 0.20% |

In the hub's wide view the changed pixels lie along shadow edges, where the cascades now split the distance differently, and on the four benches round the fountain. Seen from about 54 m, the benches are past the 30 m reach and lose their small shadows. From the game camera, props within 30 m of it still cast. Whether anything visibly lost its shadow is for a person to judge from the stills and in the browser.

## Not covered

- Occlusion culling is ADR 0161.
- The arena from the game camera stays at −36%. Its remaining shadow draws come from many unbatched venue meshes, which would need merging rather than skipping.
- The Graphics page's qualities: with this change High casts like Medium (three cascades over 100 m, the same 2,048 map), so the two differ only in filtering. Whether High should mean something more is a question for the user. This ADR does not touch the Graphics page.

## Checked by

- Tests:
  - the shipped file is valid and bad values are refused;
  - sizes and heights sort as above;
  - a small caster switches only past the margin;
  - a turned slab measures its height in the world's up;
  - only scenery is sorted.
- The hub's draw-reach test reads the data.
- With every new threshold at 0 and the old cascades, the counts were identical to before the change.
- The stills and counts above, made with the commands above. No browser was used.
