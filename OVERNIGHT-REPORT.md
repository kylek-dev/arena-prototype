# Overnight report: Bevy features for Pitborn (2026-12-21)

There are four branches, each made from `main` at `22ab0c0e`. None is merged or pushed. They are bundled in `overnight.bundle` at the repository root, which is not in Git: `git bundle create overnight.bundle --branches=overnight/*`.

Stills and films are in `overnight-stills/`, which is local and not in Git. No browser was used for any task, and no Playwright was run.

Checks on every branch, run before its commit, with these results:
- `./scripts/check.sh`: exit 0. PostgreSQL ran in Docker, so the account tests ran.
- `cargo clippy -p arena-client --target wasm32-unknown-unknown --locked -- -D warnings`, plus the WebGPU variant (`--no-default-features --features webgpu`): clean.
- Native Clippy on the crates touched: clean.
- `./scripts/build-web.sh && npm run build`: exit 0.
- `npm run typecheck && npm run lint && npm run format:check && npm test`: exit 0, 939 tests.

| Task | Branch | Result |
|---|---|---|
| 1. Fewer shadow draws | `overnight/shadow-draws` | Done. Shadow draws fell 57% in the hub and 36% in the arena from the game camera (native counts). |
| 2. GPU occlusion culling | `overnight/occlusion-culling` | Measured. Not worth it; left off. |
| 3. Animation events for swings | `overnight/animation-events` | Partly done. The times are now in data, bit-identical; the cues were not moved to animation events. |
| 4. Cast while running (masks) | `overnight/animation-masks` | Prototype done, off by default. Films made. |

## Task 1: fewer shadow draws

**Branch** `overnight/shadow-draws`, commit `d2cba274`. ADR 0160 (proposed). docs/BROWSER.md item 99.

**What changed:**
- Scenery stops casting shadows where they can't matter. Scenery means hub and arena meshes; characters and effects are untouched. The rules:
  - meshes under 0.5 m cast no shadow;
  - flat meshes (floors, kerbs, rugs) cast no shadow;
  - meshes under 2 m cast only within 30 m of the camera.
- Small parts of hub models fade out at 60 m.
- High shadow quality now uses 3 cascades over 100 m, where it used 4 over 160 m.
- Every number is in the new `assets/data/shadows.toml`, including the hub's draw reaches, which moved there from code unchanged.
- Offscreen client stills (`arena-proclab --client hub|arena`) now log the draw counts and run on the NVIDIA card in WSL2.

**Numbers.** Native, wgpu on OpenGL, 1280×720, High quality:

| View | Shadow draws | Shadow meshes | Opaque draws |
|---|---|---|---|
| Hub, game camera | 1,047 → 449 (−57%) | 3,793 → 1,690 | 65 → 65 |
| Hub, wide | 903 → 366 (−59%) | 3,250 → 1,428 | 203 → 193 |
| Arena, game camera | 951 → 609 (−36%) | 1,524 → 839 | 40 → 40 |
| Arena, wide | 951 → 517 (−46%) | 1,506 → 719 | 115 → 115 |

Native draw counts are lower than the browser's, because the browser's WebGPU batches less. The browser panel showed 2,616 shadow draws in the hub before this change; the browser's numbers after it are still to be read.

**Look at:** `overnight-stills/shadow-draws/` holds `{hub,arena}-{game,wide}-{before,after}.png` and `hub-wide-changed-pixels.png`. Changed pixels per view: hub game 0.09%, arena game 0.00%, hub wide 1.09%, arena wide 0.20%. In the wide hub view the changes are shifted shadow edges and the benches' small shadows, which are gone because those benches are more than 30 m from that camera.

**Open questions:**
- High shadows now cast like Medium (both 3 cascades over 100 m with a 2,048 map), so the two differ only in filtering. Should High mean more?
- The arena from the game camera falls only 36%, short of the 40% aim. Its remaining draws are many unbatched venue meshes, which would need merging rather than skipping.

## Task 2: GPU occlusion culling (WebGPU only)

**Branch** `overnight/occlusion-culling`, commit `08c6f2dc`. ADR 0161 (proposed).

**What changed:**
- `assets/data/culling.toml` has `occlusion_culling = false`. When true, the game camera gets `DepthPrepass` and `OcclusionCulling`, never on WebGL2. It ships off.
- Offscreen stills log per-pass GPU time and pipeline statistics when `ARENA_RENDER_DIAGNOSTICS=1` is set. Native measuring can switch culling with `ARENA_OCCLUSION_CULLING=0|1`.

**Finding.** Bevy 0.20.1 culls only on devices that have the `immediates` feature. wgpu 30's browser WebGPU backend never offers it, so in the browser the component would be ignored and only the extra prepass would be paid for. Measured natively on software Vulkan, the only device here that culls:

| View | Main-pass primitives culled | Vertex work the prepass adds |
|---|---|---|
| Hub, game camera | −7.6% | +230k vertex invocations, nearly doubling vertex work |
| Hub, wide | −6.5% | +1.84M vertex invocations |

CPU draw calls are unchanged by culling, because culled meshes become empty indirect draws.

**Look at:** ADR 0161's table.

**Open question:** none for now. Look at this again when wgpu's WebGPU backend supports `immediates`, starting with the shadow cascades: culling them cut the shadow pass from 399 to 296 ms in one software frame.

## Task 3: animation events for swing timing

**Branch** `overnight/animation-events`, commit `2f69893b`. ADR 0162 (proposed).

**What changed.** The swing's times (strike, turn, cut, length, late, held, grace) moved from constants in `swing_clip.rs` to `[swing]` in `assets/data/animation.toml`. A test proves they equal the old values to the bit, so nothing fires at a different time.

**What was not done, and why.** The cues were not moved to Bevy animation events, for three reasons:
- The hit's sound and arc are fired by the rules' blow on its tick, not by a client timer. The clip is wound up to meet the blow.
- The trail and the striker's hit pause already read the swing's own clip clock.
- In Bevy 0.20.1, animation events would change timing in three ways: `seek_to` fires every event it skips; clips that are fading out still fire theirs; and the animation LOD's swap to an empty graph runs in no fixed order relative to the event trigger, so events of far characters can be lost.

ADR 0162 lists what a future move to events would need.

**Look at:** nothing changes visibly.

**Open question:** do you still want the cues on animation events? If so, the ADR's workarounds come first.

## Task 4: animation masks, cast while running (prototype, off)

**Branch** `overnight/animation-masks`, commit `e4c7410b`. ADR 0163 (proposed). This branch also holds this report.

**What changed:**
- `[mask]` in `assets/data/animation.toml` names the gait's bones (root, pelvis, legs) and has `cast_over_gait = false`.
- When it is on, the character graphs get masked copies of the cast, the strike and the spell performances. A moving body plays them on the existing upper-body layer while its legs keep running.
- When it is off, the graphs and playback are unchanged (tested).

**Films** are in `overnight-stills/animation-masks/`: PNG frames plus `strip.png` and `strip.txt` for each. There is no ffmpeg on this machine, so there are no videos.
- `guard-run-side-mask0` and `mask1`: Champion's Guard cast while running, side camera.
  - Switch off: the legs stop for the cast, from 567 to about 867 ms.
  - Switch on: the legs keep running. The cast's level arm reach is not seen; the sword hand rises and the blade stands upright at 700–867 ms.
- `rift-bolt-run-mask0` and `mask1`: Rift Bolt, game camera. No cast gesture is visible in either film; the runner seems not to cast a timed spell while moving.

**Clips that may look broken when masked** (yours to judge; ADR 0163):
- the spine, which a mask cannot counter-turn the way the authored upper clips do;
- the shared cast with a weapon in hand;
- charges, which the layer does not loop over their hold;
- strikes, which were not filmed.

**Open questions:**
- Does the masked cast look acceptable, or should cast and strike get authored `_Upper` clips like the weapon moves?
- Should Rift Bolt and other timed casts be filmed some other way to show a charge?

## Housekeeping

- `dist/` was rebuilt from each branch during the night, then rebuilt from `main` at the end, so the game served on :8000 is `main` again.
- Local and not in Git, all ignored through `.git/info/exclude`: `ROADMAP.md`, `OVERNIGHT-HANDOFF.md`, `overnight-stills/`, `overnight.bundle`.
