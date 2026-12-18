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

- **Flipbook sheets** (`fx_assets.sheets`, `sheet_size`, `sheet_layers`): a second texture array of whole sheets, 4 × 4 or 8 × 8 cells. An emitter's `sprite` may name one. `fps = 0` plays it once over the element's life, above 0 loops; neighbouring cells cross-blend. Red is heat, green the erosion map, blue the light on painted smoke, alpha the coverage. Six mip levels are kept and the UV is held half a texel of the mip read inside its cell, so cells never bleed. On WebGL2 an array whose layer count is 1 or a multiple of 6 gets an empty layer more, because wgpu 30 takes those shapes for a plain image and a cube map. The arrays are built a few rows at a time inside the loading mip budget, and go to the GPU in parts (below).
- **`cover`** (0 to 1, for added elements): how much the element also hides what is behind it, so its colour holds on a pale floor; its white-hot heart covers half as much. **`wash`** (0 to 1, for painted elements): how much of `hot` falls on smoke as light. Everything that covers is now sorted back to front across particles, sprites and meshes, after what lies on the floor and before what only adds light. ADR 0130 drew each kind in turn.
- **`kind = "ribbon"`**: a camera-facing strip of 32 segments along the moment's line (a flight's, following its arc, from the head back; a blow's; a streak's), or with `arc` and `radius` swept round a point, its head leading and its tail catching up. `size` and `color` run from head to tail; `brightness`, `alpha` and `dissolve` over its life; `tip` sharpens the head and `tail_dissolve` tears the tail; `uv_metres` keeps the sprite's grain whatever the length; `wobble` strays more toward the tail.
- **`align = "path"`**: a sprite laid on the floor along the moment's line.
- **`at = "to"` while a cast fills**: its line runs from the hand to the chest of its target, so a cast may gather there (Fold Shut closes round it). Nothing is drawn when that target is not shown to this player.
- **`kind = "light"`**: asks for one of six pooled point lights without shadows; the brightest win, the rest are hidden. `brightness` 1 is 400,000 lumens, about 2,000 lux at 4 m beside the arena's sun at 3,200. WebGL2 draws them: Bevy limits that backend to one *directional* light, while point lights are clustered, up to 204 of them in a uniform buffer (`MAX_UNIFORM_BUFFER_CLUSTERABLE_OBJECTS`, bevy_pbr 0.20.1). This lifts ADR 0130's "no lights".
- **`blend = "warp"`**: bends the scene behind an element by `distort` times its noise, or times the slope painted in the layer `bend` names (`glass`); `brightness` (0 unless given) tints it toward `color`; `edge` lights its rim in `hot`. Warps are a second mesh with the same material reading Bevy's view transmission texture, hidden while empty, because the renderer copies the scene whenever it shows. `ScreenSpaceTransmission { steps: 1 }` is on the camera from the start, since every mesh's pipeline depends on it. Warps bend only the opaque scene, not other effects, and are drawn under them. On WebGL2 there is neither the component nor the second mesh: a warp is a faint added sprite.

- **The rough kit** (2026-12-18, after the user found the looks "too plastic/perfect"): three layers, `rough-glass` (tiling black glass with shell-shaped breaks, chips, scratches and dust), `torn-rim` (splinters along an edge, tiling in U, whole at V = 0; taken out of the sheet later that day, since no look kept it) and `broken-pane` (tiling dirty glass, cracked, with real holes); and eight shapes with uneven outlines and flat faces, `gap`, `gap_rim`, `crystal`, `blade`, `splinters`, `chunk`, `broken_ring` and `broken_dome`.
- **`facet`** (0 to 1, for painted or added meshes; 0 unless given): the faces of a mesh catch one fixed light. Each vertex's body and hot colours are scaled by how its normal stands to that light and the eye, with a narrow flash in `hot`, where the mesh is copied into the batch. So neither the shader nor the vertex layout changes, both web builds draw the same, and a mesh without it is written exactly as before.
- **`crumble`** (2026-12-18, for meshes, off unless given): `dissolve` breaks the mesh instead of eating holes in it. Whole faces go, in some two dozen uneven pieces, each glowing by `edge` just before. The faces are dropped where the mesh is copied into the batch, so neither the shader nor the other meshes change; it costs corners of its own for each face while it breaks. On a smooth mesh the pieces are still flat-sided, so a plate drawn as `shard` breaks cleanly too. The endings use it.

### Two hands and instant casts

(2026-12-18, for the Nightblade.)

- **The left hand's blow is a mirror.** A weapon swing that alternates hands ([ADR 0138](0138-a-stance-and-strikes-for-drawn-weapons.md)) draws its `swing` and `impact` for the left hand flipped across the body: offsets, sweeps and the lean of upright sprites. One look serves both hands. A spell's own strike is never flipped: it is written for the clip it plays.
- **`tilt` leans an `align = "upright"` sprite** on the screen, so one stroke texture can be a cut at any angle.
- **A cast may have only a `flash`.** `cast.emit` runs while a timed cast fills; an instant never shows it, so a look for one may leave it out. A `cast` with neither is refused, and so is one without `emit` on a spell with a cast time.
- **What holds a unit is drawn first.** Of the `auras_per_unit` a unit may show, controls (stun, fear, root, silence) come before the rest, whatever the order they landed in: a target carrying a bleed, a scar and a slow still shows the stun.

### Weight

`impact.hit_pause_ms` (up to 120) holds the struck character's animation and its shown caster's, and what their gestures count; nothing in the simulation, movement, timers or network reads it. `impact.shake` and `cast.shake` (0 to 1) ask the camera shake ([ADR 0133](0133-camera-shake.md)) at the chest; a pulse asks by its `periodic` share.

### Openings and endings

(2026-12-18.) A lasting look came and went in one frame: wards, marks and zones had no start or end to draw. A new-form look may now have three one-off moments, each `{ emit, duration_ms }`, checked like every other (16 emitters, known emitters, unknown keys refused) and taking `delay_ms` and `pin`:

- **`aura_end`** plays once on a unit as an aura's look ends on it; **`ground_end`** once where an area lay. Both need the lasting moment they end (`aura`, `ground`).
- **`ground_open`** plays once as an area begins to act as a zone, and **in place of** its `ground` until it is done, then hands over. The rules' own ring for the area (`ground_areas`) is drawn from the first frame all the same, so an opening never hides a danger.

**An ending is debris, not a ward.** The lasting look is still drawn from the state alone and stops on the frame the rules end it. An ending lasts at most 1.2 s, and the file is refused if anything in it could be seen later than that.

No event says "this ended" to every viewer, so `spell_vfx/edges.rs` compares the state with what was last drawn, unit by unit, and plays an edge only when it knows both sides:

| Plays | Does not |
| --- | --- |
| time up; dispelled; taken off by a recast; a zone's mark as its bearer leaves | refreshed, or laid again (by anyone) without a drawn gap: a zone's mark laid every tick ends once |
| an area's time up, or laid again elsewhere | its bearer's, its owner's or its anchor unit's death |
| | a round started over (an earlier tick), the gates opening (the rules wipe short auras, ADR 0119), another world, a slot's new holder, a class change |
| | half a second or more between two drawn states, or a frame that long (the tab was away) |
| | until a connection's first snapshot is drawn, and on that frame (`Session::settling`: a reconnect keeps the old one's last snapshot up) |

Hiding (ADR 0112): what a hidden unit bore is not remembered, so it ends without a burst then or when the unit comes back, and an ending under way goes with its unit, its particles too. An area is seen by everyone wherever its owner is, so it opens and ends for everyone, at its own place.

Interstice, Warp Mantle and Bent Haven have them first. The lab's loop is as long as such a look's rules last and 1.5 s more, so it films the ending; every other look's loop is unchanged.

### Loading

(2026-12-18.) `effects.png` becomes a 43 MB texture array and the sheets a 112 MB one. Bevy's per-frame cap (ADR 0039) lets one whole texture through however large, so each went to the GPU in a single frame. They are now made empty and filled through `loading::LayerQueue`: a layer is built, then written one mip level at a time with what the frame's other textures left of `texture_upload_kib_per_frame` (8 MiB); a frame that sent nothing sends one level, at most 17 MB (a sheet's largest), less than the 22 to 25 MB textures that limit already lets through. A level is never split: writing part of one makes the driver clear it first. New layers are not made while a frame's worth waits, so about two sheets are in memory at once, not all five beside their source.

Until an array is whole, nothing draws with it: without the painted layers the new-form looks draw nothing, and without the sheets their flipbook elements alone are missing, as before. The loading screen does not wait for either, as before.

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
- An aura that ends and is laid again with a drawn gap between, even of one tick, plays its ending. No rule does this today: zones lay theirs before they run out.
- An ending cannot say why: a ward that ran out and one dispelled break alike.
- Warps take the opaque scene behind them in the picture, so a strong bend beside a character may pull in the character's own pixels. They cannot bend smoke or fire.
- A light inside a body lights only the floor and others: offset it.
- A 2048 px sheet takes about 22 MB on the GPU with its mips, uncompressed; five ship, so some 112 MB, much for a weak machine. They reach it over some ten frames or more (Loading), but the memory itself is still claimed at once. Block compression (BC7 on desktop) would take a quarter of it; halving the sheets would lose real detail in the glass and the fire (measured texel by texel: 23 and 7 to 10 of 255 in alpha on average where they are painted, against 2 to 3 in the smoke and dust; no picture was compared).
- With every feature of the arena's lighting on, a lit pixel on WebGPU may bind up to 15 of the 16 textures a browser must offer (counted from Bevy's source: 9 for the view, the transmission texture among them, and 6 for a material). One more feature of either would need thought.

### Evidence

Observed 2026-12-17 and 18, on the development machine:

- Tests beside the old ones for each feature (`spell_vfx/tests/cinematic.rs`): 481 client tests pass, and `scripts/check.sh`.
- CPU cost in a development build (`cost_` tests, ignored by default): a full frame at the new caps (2,400 particles, 384 sprites, 96 meshes and ribbons, 28,704 vertices) takes 0.39 ms to update, emit and write, against ADR 0130's 0.17 ms at half of them; one sheet's mips take 8 ms in all, 0.3 ms in the longest step.
- The native lab, on the machine's own GPU through OpenGL: sheets, ribbons along a flight and swept round a unit, washed smoke, scars, lights on bodies and floor, warps, and the same element at `cover` 0, 0.5 and 1 over the pale floor, where the paving shows through at 0 and not at 1. Warps were looked at with antialiasing off, FXAA, SMAA and MSAA there, and with TAA on the software Vulkan driver (Bevy's TAA does not compile for OpenGL): alike in all five.
- Clippy for the WebGL2 and the WebGPU builds: clean, with `-D warnings`.

Loading and cost, observed 2026-12-18 in the native lab (`--bench`, ADR 0130), on an RTX 3070 Ti through OpenGL on Direct3D 12 in WSL2:

- Loading: before, one frame sent 106.6 MiB of textures and another 41.3 MiB, the two arrays. After, each sheet's largest step is 16 MiB; the largest frames left (30, 27 and 22 MiB) are other textures'.
- The picture: Sundering Lance, Rift Bolt and Fold Shut filmed with the old and the new loading, the films' clock pinned to the same start (without that, scrolling noise starts at another phase from run to run): every third frame from two cameras, the mean difference rounds to 0.0000 of 255 and no pixel differs by more than 8.
- The card's time at 1920x1080 with MSAA 4x, the median of three plays of each frame, then the mean and worst over a 4.5 s rotation (135 ticks), in ms:

| Scene | Whole view | Warps, with the scene's copy | Sprites, particles, shapes |
| --- | --- | --- | --- |
| Six standing, no effects | 3.33 / 4.04 | 0.00 / 0.01 | 0.09 / 0.10 |
| One Sundering Lance | 3.58 / 4.34 | 0.09 / 0.18 | 0.12 / 0.16 |
| All six, all three spells | 3.83 / 4.84 | 0.14 / 0.29 | 0.31 / 0.46 |

  At 2560x1440 the worst fight's warps took 0.14 / 0.30 and its sprites 0.38 / 1.10. The six lights cost at most about 0.3 ms: hiding them saved 0.08 to 0.3 ms from run to run, no more than the solid pass varies by itself. All six drew up to 1,305 particles.
- The CPU's time, development build, for the same fight against none: about 0.2 ms more in the game's systems and 0.3 ms in the renderer.

Observed 2026-12-18 for the rough kit: filmed in the native lab on Pocket Fold's crystal, Elsewhere's opening and Warp Mantle's blades (trial data, not shipped), from the game's camera and close. With `facet = 0` the same blades look like flat printed stone. The thirty older layers have the same pixels and the nine older shapes the same vertices as before. Each layer adds some 1.4 MB on the GPU; the three add 0.5 MB to `effects.png` (3.45 MB) and the shapes 0.12 MB to `shapes.glb`.

Openings and endings, observed 2026-12-18: a test for each row of their table and for the opening's hand-over (`spell_vfx/tests/edges.rs`, `network/tests.rs`), Bent Haven's run through the rules at three frame rates; 521 client tests pass; Clippy is clean natively and for both web builds. The three looks were filmed in the native lab from the game's camera and one closer. A real reconnect, a live match and their cost were not observed.

The rough kit and `crumble` on Warp Mantle, Pare Away, Reknit and Bent Haven and on Interstice's ending, observed 2026-12-18 in the native lab's films from the game's camera and one closer.

Not observed: any browser, so neither web build's picture, frame rate nor loading; the single-threaded WebAssembly build's CPU time; WebGL2's cost; any weaker card; a fight at the raised limits (2,400 particles).

## Amended 2026-12-18: a cast that reaches nobody still shows

An instant spell was drawn only from what it did to someone, so Repulse Seam with no enemy near, and Pare Away with nothing to take, were silent and unseen. Since rules 53 every instant cast that goes off sends `CastCompleted`, which draws its caster's flash, sweep, gesture and release sound, once with whatever else it did on that tick. A purge with nothing to take also flies its projectile, with no impact, so it never claims it took something. An instant that acts after its cast (a delayed area, a lasting zone, Seam Collapse's anchors) keeps its flash for its first blow, as the user approved those. The player's own instant completions wait for the interpolated view, like the blows beside them; only a timed cast's, which ends the cast bar, shows at once.
