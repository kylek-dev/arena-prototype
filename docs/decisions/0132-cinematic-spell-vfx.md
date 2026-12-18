# ADR 0132: Cinematic spell effects (flipbook sheets, ribbons, marks, lights, bent space, weight)

Date: 2026-12-17. **Status: proposed (the engine half; Sundering Lance is the first look on it).** Extends [ADR 0130](0130-spell-vfx-v2.md), whose emitters, moments, caps and hiding rules all stay. Builds on [ADR 0067](0067-webgpu-browser-build.md) (two browser builds) and [ADR 0112](0112-stealth.md) (what a viewer may see).

## Context

The second generation draws painted sprites, particles and simple meshes. The look the user chose next is darker and heavier: fire that rolls rather than flickers, smoke and sparks thrown out behind the struck body, a glassy fold in space with a burning scar under it, coloured light on the ground and the bodies, and blows with weight. Seven things were missing for that: an impact knew nothing of where the blow came from; everything in a moment started at once and followed its unit; a flipbook had sixteen small cells; nothing could be a long smooth strand; nothing lay along the ground under a line; effects lit nothing and, being added light, washed out to pink and white on the arena's pale floor; and nothing could bend the picture behind it.

The limits are ADR 0130's: the web ships WebGPU and WebGL2 builds, so no compute and no storage buffers; steady play allocates nothing a frame; spawning stays a pure function of a moment's seed and ages; nothing may reveal a hidden unit.

## Decision

All of it is data in `assets/data/visuals.toml`, range checked, defaulting to what ADR 0130 drew.

### Time and place

- `delay_ms` starts an emitter that long after its moment; `pin = true` leaves it where the moment began. Both need a moment with a start: `cast.flash`, `impact`, `swing` and a teleport's `trail`. A lasting moment (`cast.emit`, `projectile`, `aura`, `ground`) runs on one shared clock and **refuses** them.
- A direct blow's impact has its line: `forward` is level from the caster to the target, `path` from the caster's hand to the target's chest, both as drawn on the impact's first frame, and then kept. A pulse over time, a burst of the unit's own and a blow whose caster the viewer is not shown keep ADR 0130's behaviour (the struck unit's facing, a line of no length), so the direction never gives a hidden caster away. A pinned mark still goes when its unit slips into hiding: conservative, as ADR 0112 is for everything else.
- The hand an effect is at follows the caster's performance ([ADR 0134](0134-spell-performances.md)): the held hands for `cast.emit`, the strike for `cast.flash`, the flight and the blow's line, from `[body.hands]`. It goes by the look's `clip`, not by the animation's own clock, so a flight keeps its start when the next cast begins. A model without those clips keeps `[body].hand`.
- `cast.flash`, when a look names one, also plays as a **timed** cast completes. ADR 0130 played it for instant casts only, so four timed looks (Rift Bolt, Sundering Lance, Fold Shut, Elsewhere) named a flash nobody saw.
- A burst starts on the frame its projectile lands, aged by what was left of that frame.
- Impacts may last 5 s. The list holds 96, and when full drops the one furthest through its own life, so a lasting mark neither starves new sparks nor is cut short by them.

### What is drawn

- **Flipbook sheets** (`fx_assets.sheets`, `sheet_size`, `sheet_layers`): a second texture array of whole sheets, 4 × 4 or 8 × 8 cells. An emitter's `sprite` may name one. `fps = 0` plays it once over the element's life, above 0 loops; neighbouring cells cross-blend. Red is heat, green the erosion map, blue the light on painted smoke, alpha the coverage. Six mip levels are kept and the UV is held half a texel of the mip read inside its cell, so cells never bleed. On WebGL2 an array whose layer count is 1 or a multiple of 6 gets an empty layer more, because wgpu 30 takes those shapes for a plain image and a cube map. The arrays are built a few rows at a time inside the loading mip budget.
- **`cover`** (0 to 1, for added elements): how much the element also hides what is behind it, so its colour holds on a pale floor; its white-hot heart covers half as much. **`wash`** (0 to 1, for painted elements): how much of `hot` falls on smoke as light. Everything that covers is now sorted back to front across particles, sprites and meshes, after what lies on the floor and before what only adds light. ADR 0130 drew each kind in turn.
- **`kind = "ribbon"`**: a camera-facing strip of 32 segments along the moment's line (a flight's, following its arc, from the head back; a blow's; a streak's), or with `arc` and `radius` swept round a point, its head leading and its tail catching up. `size` and `color` run from head to tail; `brightness`, `alpha` and `dissolve` over its life; `tip` sharpens the head and `tail_dissolve` tears the tail; `uv_metres` keeps the sprite's grain whatever the length; `wobble` strays more toward the tail.
- **`align = "path"`**: a sprite laid on the floor along the moment's line.
- **`at = "to"` while a cast fills**: its line runs from the hand to the chest of its target, so a cast may gather there (Fold Shut closes round it). Nothing is drawn when that target is not shown to this player.
- **`kind = "light"`**: asks for one of six pooled point lights without shadows; the brightest win, the rest are hidden. `brightness` 1 is 400,000 lumens, about 2,000 lux at 4 m beside the arena's sun at 3,200. WebGL2 draws them: Bevy limits that backend to one *directional* light, while point lights are clustered, up to 204 of them in a uniform buffer (`MAX_UNIFORM_BUFFER_CLUSTERABLE_OBJECTS`, bevy_pbr 0.20.1). This lifts ADR 0130's "no lights".
- **`blend = "warp"`**: bends the scene behind an element by `distort` times its noise, or times the slope painted in the layer `bend` names (`glass`); `brightness` (0 unless given) tints it toward `color`; `edge` lights its rim in `hot`. Warps are a second mesh with the same material reading Bevy's view transmission texture, hidden while empty, because the renderer copies the scene whenever it shows. `ScreenSpaceTransmission { steps: 1 }` is on the camera from the start, since every mesh's pipeline depends on it. Warps bend only the opaque scene, not other effects, and are drawn under them. On WebGL2 there is neither the component nor the second mesh: a warp is a faint added sprite.

- **The rough kit** (2026-12-18, after the user found the looks "too plastic/perfect"): three layers, `rough-glass` (tiling black glass with shell-shaped breaks, chips, scratches and dust), `torn-rim` (splinters along an edge, tiling in U, whole at V = 0) and `broken-pane` (tiling dirty glass, cracked, with real holes); and eight shapes with uneven outlines and flat faces, `gap`, `gap_rim`, `crystal`, `blade`, `splinters`, `chunk`, `broken_ring` and `broken_dome`.
- **`facet`** (0 to 1, for painted or added meshes; 0 unless given): the faces of a mesh catch one fixed light. Each vertex's body and hot colours are scaled by how its normal stands to that light and the eye, with a narrow flash in `hot`, where the mesh is copied into the batch. So neither the shader nor the vertex layout changes, both web builds draw the same, and a mesh without it is written exactly as before.

### Weight

`impact.hit_pause_ms` (up to 120) holds the struck character's animation and its shown caster's, and what their gestures count; nothing in the simulation, movement, timers or network reads it. `impact.shake` and `cast.shake` (0 to 1) ask the camera shake ([ADR 0133](0133-camera-shake.md)) at the chest; a pulse asks by its `periodic` share.

### Limits

At most 16 emitters a moment (8 before), 2,400 particles, 384 sprites and 96 meshes and ribbons a frame (1,200, 192 and 48), 96 impacts, 6 lights, ribbons of 60 m at most, a light's range 20 m, a hit pause 120 ms. Past a cap the oldest or the extra is dropped, never grown for.

## Alternatives considered

- **Bending through a full-screen pass of our own**: one more pass and target each frame on every machine, for an effect seldom on screen. Bevy's transmission copy is made only while something uses it.
- **Sheets in the painted layers' array**: every layer would have to be a sheet's size.
- **A draw a blend mode**: separate additive and alpha draws cannot interleave, so a covering flame and the smoke round it could not sort.
- **Lighting effect meshes as the scene's materials are**: another material and draw call, and real lights would dim the effects wherever the arena is dark. Broken glass needs faces that differ, not true light.
- **Dropping the impact with the least life left**: a steady rain of sparks would never lose to a mark, but a full list of marks would push out every new spark at once.

## Consequences

- A look can now be wrong in more ways; every field is range checked, and a field with no effect where it stands is refused with its name.
- A pinned mark vanishes if its unit slips into hiding.
- Warps take the opaque scene behind them in the picture, so a strong bend beside a character may pull in the character's own pixels. They cannot bend smoke or fire.
- A light inside a body lights only the floor and others: offset it.
- A 2048 px sheet takes about 22 MB on the GPU with its mips, uncompressed; five ship, so some 112 MB, uploaded whole once built: a possible hitch, and much for a weak machine.
- With every feature of the arena's lighting on, a lit pixel on WebGPU may bind up to 15 of the 16 textures a browser must offer (counted from Bevy's source: 9 for the view, the transmission texture among them, and 6 for a material). One more feature of either would need thought.

### Evidence

Observed 2026-12-17 and 18, on the development machine:

- Tests beside the old ones for each feature (`spell_vfx/tests/cinematic.rs`): 481 client tests pass, and `scripts/check.sh`.
- CPU cost in a development build (`cost_` tests, ignored by default): a full frame at the new caps (2,400 particles, 384 sprites, 96 meshes and ribbons, 28,704 vertices) takes 0.39 ms to update, emit and write, against ADR 0130's 0.17 ms at half of them; one sheet's mips take 8 ms in all, 0.3 ms in the longest step.
- The native lab, on the machine's own GPU through OpenGL: sheets, ribbons along a flight and swept round a unit, washed smoke, scars, lights on bodies and floor, warps, and the same element at `cover` 0, 0.5 and 1 over the pale floor, where the paving shows through at 0 and not at 1. Warps were looked at with antialiasing off, FXAA, SMAA and MSAA there, and with TAA on the software Vulkan driver (Bevy's TAA does not compile for OpenGL): alike in all five.
- Clippy for the WebGL2 and the WebGPU builds: clean, with `-D warnings`.

Observed 2026-12-18 for the rough kit: filmed in the native lab on Pocket Fold's crystal, Elsewhere's opening and Warp Mantle's blades (trial data, not shipped), from the game's camera and close. With `facet = 0` the same blades look like flat printed stone. The thirty older layers have the same pixels and the nine older shapes the same vertices as before. Each layer adds some 1.4 MB on the GPU; the three add 0.5 MB to `effects.png` (3.45 MB) and the shapes 0.12 MB to `shapes.glb`.

Not observed: any browser, so neither web build's picture nor its frame rate; the GPU cost of six lights, of the transmission copy, or of the raised limits.

