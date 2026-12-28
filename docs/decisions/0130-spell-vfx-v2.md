# ADR 0130: Spell visuals, second generation (textured particles, mesh effects, a VFX lab)

Date: 2026-12-17. **Status: proposed (implemented on `auto/vfx-v2`; the Riftcaller is the pilot); the looks are pending the user's review in both browser builds.** Supersedes the drawing parts of [ADR 0122](0122-spell-visuals-registry.md) for looks written in the new form; keeps everything else of 0122 and [ADR 0127](0127-class-weapons-swings-tints-and-clips.md). Builds on [ADR 0067](0067-webgpu-browser-build.md) (two browser builds) and [ADR 0109](0109-owner-only-kit-state.md) / [ADR 0112](0112-stealth.md) (what a viewer may see).

## Context

ADR 0122 draws every spell from four flat primitives (a soft four-point star, a diamond, a ribbon, a flat star glyph) in one additive, unlit `StandardMaterial` with vertex colours: no textures, no shader of our own, no particle motion. Only the procedural lightning reads well. The user wants a large, visible step up, in a hand-painted stylized fantasy look matching the painted ability icons, and approved a plan: a custom effect material, a CPU particle system, mesh effects and painted effect textures, all data-driven, with a lab to tune them in seconds, piloted on the Riftcaller.

Constraints that shape it: the web ships WebGPU and WebGL2 builds (ADR 0067), so nothing may need compute shaders or storage buffers; WebGL2 keeps one directional light, so effects still use no lights; steady play must not allocate per frame; and nothing may reveal a unit hidden from the viewer.

## Decision

### What stays from ADR 0122 and 0127

Looks are data in `assets/data/visuals/`, read by the client only and outside the hashed combat data; an ability names its look with `vfx_id`; every list of effects has a cap from `[limits]` and drops its oldest; colours are palette swatches only (`docs/palette.json`); no lights; the hiding rules are unchanged (a unit hidden from the viewer draws nothing, an effect under way stops when its unit slips into hiding, ground areas and anchors are seen by everyone). The events that start effects, the projectile timing (a short capped flight after the hit has landed, the impact waiting for it), clips, tints and the specialists (`lightning.rs`, `fire.rs`) are unchanged. Looks in the old form (`[vfx.<id>]`) keep drawing exactly as before, so the other classes are untouched until they get the same treatment.

### Looks in the new form: `[fx.<id>]`

A look may be written as `[fx.<id>]` instead of `[vfx.<id>]` (ids are unique across both; `vfx_id` names either). It has a `role` (`damage`, `control`, `defensive`, `mobility` or `utility`, checked and used by the lab and the tests to keep the roles apart), a `tint` of up to three swatches (`core`, `glow`, `accent`), an optional `clip`, and **moments**, each optional, each naming a list of **emitters** to run:

| moment | when | anchored at | timing fields |
| --- | --- | --- | --- |
| `cast` | while a timed cast or channel runs (its curves may follow the cast's progress); `flash` (or `emit` again) once for an instant cast | the caster's hand | `flash_ms` |
| `projectile` | the flight to a single target | the flying head, along the path | `speed`, `max_flight_ms`, `arc`, `returns` |
| `impact` | once as a spell lands; at `periodic` scale on each pulse over time | the struck unit's chest | `duration_ms`, `periodic` |
| `aura` | while a unit bears the spell's aura | the bearer | |
| `ground` | in each circle ground area, brightness by phase | the area's centre, sizes in area radii | `phases` |
| `trail` | while a spell moves a unit, or once along a teleport's, swap's or link's line | the unit moved, or the line | `duration_ms`, `height` |
| `swing` | once about the caster on an instant cast | the caster's feet | `duration_ms` |

The event code sees each moment as the matching 0122 part, so when a moment fires is decided exactly as before; only the drawing changes.

### Emitters: `[emitters.<id>]`

Shared, named elements of three kinds, every number in the file and checked against a range:

- **`particles`**: a CPU particle emitter. Spawn `shape` (`point`, `sphere`, `ring`, `disc`, `cone`, `line` along the moment's path), `rate` per second while the moment lasts and a `burst` as it starts, `life`, `speed`, `direction` (`out`, `in`, `up`, `down`, `forward`, `back`, `path`, `random`; within `cone` degrees), `gravity`, `drag`, `swirl` (turns a second about the anchor's vertical), `space` (`world`, or `local` to follow the anchor), and curves over life: `size`, `color` (keys `core`, `glow`, `accent`, `white` or a palette swatch), `brightness`, `alpha`, `dissolve`; also `spin`, `align` (`camera`, `velocity` with `stretch`, `ground`), flipbook `frames` and `fps` (a flipbook stays upright), and `fit` (on the ground: sizes and offsets in the area's radii).
- **`sprite`**: one textured quad at the anchor with the same curves, looping over its `life` while the moment lasts.
- **`mesh`**: one of the shared effect shapes (below), scaled, oriented (`up` with the moment's facing, `path` stretched from the line's start to its end, `camera`), turned (`turn` a second from `phase`), leaned (`tilt`), its texture scrolled along its length (`uv_scroll`, `uv_tile`) and dissolved by noise over its life.

Curves are one to four keys spread evenly over the life. Spawning is a pure function of the moment's start, its age before and after the frame, and a seed, so the same frames always give the same particles (tested) and lasting moments need no stored emitter state.

### The effect material (`crates/arena-client/src/spell_vfx/fx.rs`, `fx.wesl`)

One custom `Material` (`AsBindGroup`, a WESL vertex and fragment shader embedded in the binary) bound to one texture array of painted effect sprites (`assets/vfx/effects.png`, a vertical stack of 256 px layers named in `[fx_assets].layers`; mipmapped on load). Per vertex: world position, the sprite's UV (flipbook cell included), a second UV into the scrolling noise layer, a body colour and a hot colour (HDR, so bloom catches them), and parameters (layer, dissolve threshold, noise distortion, additive or alpha). The fragment shader distorts the sprite by scrolling noise, erodes it by the noise against the dissolve threshold with a glowing burnt edge, mixes body to hot colour by the sprite's heat channel, and outputs premultiplied alpha. **One material in `AlphaMode::Premultiplied` draws both additive (alpha written as 0) and alpha-blended (smoke) elements in one draw call.** The vertex shader only multiplies by the view's `clip_from_world`; nothing uses storage buffers, compute, or array-of-texture bindings, so the same shader runs on WebGPU and WebGL2.

**Soft particles (depth fade) are not done.** Bevy 0.20.1 binds the depth prepass to materials only when the view is not multisampled on WebGL2 (wgpu issue 5263, `mesh_view_bindings.rs`), and the game's default antialiasing is MSAA; it would also need a depth prepass over the whole scene. Ground-hugging elements are lifted and fade with height instead.

### Batching and caps

Every new-form effect is written each frame into one dynamic mesh (particles back to front among themselves, then sprites, then mesh effects copied from CPU copies of the shapes), its buffers reused, so steady play allocates nothing and costs one draw call. New `[limits]`: `particles` (live particles, the oldest dropped), `fx_sprites` and `fx_meshes` (drawn per frame, the rest skipped). The old-form mesh stays as it was (its own draw call) while other classes use it.

### Mesh shapes and textures

- `assets/vfx/shapes.glb`: crescent, swirl, ring, cone, beam, seam, shell, pane and dome (and the eight broken ones of [ADR 0132](0132-cinematic-spell-vfx.md)), built by `scripts/vfx/build_vfx_shapes.py` in Blender 5.3 (U along each shape's length for scrolling), loaded once and copied into the batch.
- `assets/vfx/effects.png`: the sprite layers, from `scripts/vfx/make_effect_textures.py` (procedural noise, glows, sparks, rings and painted strokes; painted elements made with Meshy's image editor where the script falls short, recorded in `assets/README.md`). Channels: red is heat (where the hot colour shows), green an erosion map, alpha the coverage. Served like the other textures (`scripts/build-web.sh` copies `assets/vfx/`).

### The VFX lab

`?vfxlab=<class or look id>` in the browser, or `cargo run -p arena-proclab -- --vfx-lab <id> --window` natively (`crates/arena-client/src/vfx_lab.rs`), seats a fresh practice round each loop: the caster of the look's class, an enemy 9 m away at a quarter of its health (so an execute lands), an ally beside the caster, full resources and, for a spell that uses one, a Tear by the enemy; then sends the cast through the practice round's own inputs, so every moment plays from the real events. It loops the chosen look, or every look of a class in turn, with a picker (a list at the top of the page; `[`/`]` and Space natively, the window's title naming the look). While the lab runs the page's network feed is ignored, so it never joins the hub or a match. Natively the lab reloads `assets/data/visuals/` and `effects.png` from disk when they change, so a tuning edit shows within a second. `--vfx-lab <id> --out sheet.png` renders a contact sheet: each look at several moments, for review images without a browser.

**Reach and tools (2026-12-18).** The lab stands the enemy nearer for a spell that reaches less far than 9 m (three fifths of its range): ten of the Nightblade's 22 spells were refused before, and the loop showed nothing. A test casts every spell of the Riftcaller and the Nightblade as the lab does and wants none refused. `scripts/vfx/film_looks.sh` films any number of looks, `film_sheet.py` puts frames of several films on one sheet, and `write_looks.py` writes a group of looks from a compact source. How they are used to make a whole class is the `spell-vfx` skill (`.claude/skills/spell-vfx/`).

**Films (2026-12-17).** A still cannot show timing, so one loop can be filmed:

```sh
cargo run -p arena-proclab -- --vfx-lab sundering-lance --film target/vfx-review/film/sundering-lance
scripts/vfx/film_to_mp4.sh target/vfx-review/film/sundering-lance   # film.mp4, with Blender's own ffmpeg
```

It writes one whole loop (half a second before the cast, the cast, the impact and what follows it, more than 3 s) at a steady clock to `frame_0000.png` onwards, a strip of twelve frames over the cast, the flight, the impact and the aftermath (`strip.png`, four across, the milliseconds stamped on each) and its legend (`strip.txt`: each frame's time and file, when the cast was sent and released and the blow landed, and the adapter). `--fps 30`, `--size 1280x720`, `--from S --to S` (seconds in the loop), `--strip N`, `--distance 20` (metres to the enemy, 9 by default) and `--camera game|close|impact` change it: the game's own camera at its starting distance (and, past 13 m, tilted up so the enemy is in view), one at the caster's shoulder, or one by the enemy. `--foe` (2026-12-18) has an enemy cast it at the viewer's ally, who stands where the enemy otherwise does, with the camera unmoved: that shows an area with the hostile ring. `--back 12` stands everyone 12 m further back, which puts the target on the sunlit floor instead of in shade. `--run` (2026-12-18) keeps the viewer's own character running in a ring the whole loop, for a look that trails a runner (Frictionless).

The lab shows the game's own scene: the human kit, arena, light, bloom and tone curve. Before this the native lab drew placeholder bodies, because the page resolves a look to its kit's parts (`renderSpec`, web/src/domain/appearance.ts) and natively nobody did; the lab now does (`vfx_lab/kits.rs`), from the assets the web build prepares. In a checkout without them run `ARENA_ASSETS_ONLY=1 ./scripts/build-web.sh` once (it builds no WebAssembly).

**Cost (2026-12-18).** `--vfx-lab sundering-lance --bench` (`vfx_lab/bench.rs`; 1920x1080, or `--size`) times a 3v3 instead: nobody casting, one Sundering Lance, then all six casting Sundering Lance, Rift Bolt and Fold Shut on one beat with no cooldowns, and that fight again without its lights, warps or sprites. It prints the CPU's and, from timestamps between the passes, the graphics card's time for each, and what loading sent to the card each frame. Run it under `scripts/with-lock.sh` and nothing else beside it; numbers are in [ADR 0132](0132-cinematic-spell-vfx.md).

**Graphics adapter.** In WSL2 the installed Vulkan drivers are software only, but Mesa's OpenGL reaches the real card through Direct3D 12. The lab's offscreen runs therefore use wgpu's OpenGL backend there (`crates/arena-proclab/src/gpu.rs` sets the variables and runs itself again); `--gpu software` keeps the old way, `--gpu amd` takes the integrated chip, and setting `WGPU_BACKEND` leaves the choice alone. Compute shaders are not available on that road, so ambient occlusion is off in these films, as is anything else that needs them: the browser is still where the final look is judged.

## Proposed (user to confirm)

- The Riftcaller's 23 new looks and the Tear's (each listed in `docs/classes/riftcaller.md`), and the painted textures' style.
- The caps (`particles = 1200`, `fx_sprites = 192`, `fx_meshes = 48`).
- Retiring the old form class by class as each gets the same treatment.

## Consequences

- A class's looks are still data; a new emitter kind or shape is a code or asset change. The lab makes tuning a data edit.
- Two drawing paths exist until every class moves over; the old one should be deleted then.
- Effects drawn in the new form never sort against each other per element across the two meshes; alpha-blended smoke is sorted only within its own batch.
- Effect textures and shapes load asynchronously: until they arrive, new-form looks draw nothing (the loading screen does not wait for them).
- The CPU cost grows with live particles; the caps bound it. Measured numbers are recorded below.

## Evidence

Measured on `auto/vfx-v2`, 2026-12-17, in WSL2 with software rendering only (the real card has been reachable since, for the native lab: see "Graphics adapter" above; these numbers are of the processor's work and were not measured again):

- **CPU cost at the caps** (`cargo test -p arena-client --lib cost_at_the_caps -- --ignored --nocapture`; twelve units each running five particle streams, 96 sprites and 48 turning swirl meshes, held at 1,200 live particles, 192 sprites and 48 meshes, 14,352 vertices and 14,304 triangles written a frame): **0.17 ms a frame** natively for update, emission and writing (0.15 ms in the release profile). The batch is one draw call. Not measured in a browser: the only browsers available run on software rendering at about 4 frames a second, which says nothing about the cost on a player's machine; WebAssembly typically runs such loops two to three times slower, so well under 1 ms is expected and needs checking on real hardware.
- **No allocation in steady play** (tested): after two seconds of warm-up, two more seconds of frames never grow the particle pool, and the geometry buffers grow at most once more (the scene's count wavers); after that the buffers are reused and nothing is allocated.
- **Determinism and caps** (tested): the same moments give the same particles and geometry, a stream gives the same births at any frame rate, a burst fires once, the pool drops its oldest when full, and particles on a unit go when it is no longer shown.
- **Both browser builds render the material**: headless Chromium (SwiftShader, a one-off diagnostic, not a gate) with `?vfxlab=…&renderer=webgl2` and `&renderer=webgpu` drew Sundering Lance, Pocket Fold and Bent Haven with no shader or validation errors in either console.
- **Review images** (local, not in Git): the native contact sheet of all 23 looks (`cargo run -p arena-proclab -- --vfx-lab riftcaller --size 800x450 --out target/vfx-review/riftcaller-native.png`), the texture layers (`target/vfx-review/layers.png`) and shapes (`target/vfx-review/shapes-sheet.png`), and the browser frames (`target/vfx-review/web/`).
- **Tuning from the sheet**: the first sheet showed the small auras (Soundless Rift, Reknit, Frictionless, Brimming) unreadable at game distance and the fire looks pink rather than ember; elements under 0.16 m were enlarged by 1.7, the fire looks' core moved from `sky-8` to `gold-6`, and the lab learned to put the enemy inside a caster-centred area (Repulse Seam hit nobody and drew nothing) and to keep Flux under Brimming's threshold except in Brimming's own loop.

## Alternatives considered

- **GPU particles (compute, `bevy_hanabi`).** No compute on WebGL2, and a dependency the project avoids; CPU particles at these counts are cheap.
- **Entities per effect with their own materials.** Many draw calls and material churn on the web; the batch keeps one draw.
- **A texture atlas instead of an array.** Scrolling a strip along a mesh needs wrapping, which an atlas cell cannot do; WebGL2 supports 2D texture arrays.
- **Two materials (additive and alpha).** Premultiplied alpha draws both in one pass.
