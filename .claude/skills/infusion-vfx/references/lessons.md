# Traps and numbers

From building Hoarfrost Creep and the fifteen after it (ADR 0200). Numbers are where to start, not rules. Read the current value in the file: some were tuned after this was written.

## Blade strip

- The painting: a flat piece of the material, both blade edges in it, no light from one side. The strip is the piece and its mirror image **left for right**, joined where they differ least. Upside-down mirroring makes faces.
- 768 x 2400, colour as sRGB, data linear: R height, G where light comes out, B how much is covered (white frost). Across is edge to edge whatever the blade's width; it is drawn out 1.9 times along a slim blade so that it repeats less.
- Bevy's own PBR lights it: arena light and shadow fall on it, which is most of why it looks real. It is opaque, one draw. Emission on top: from the depths, and a rim right on the edge.
- Mix 0.75 of the flat face normal into the smooth one, so the blade's ridge and bevels still part the light. Look into the depth by sliding the UV along the refracted ray.
- A strip fades to noise from afar: fade the relief once a texel is under a pixel, and leave one strong reading (a bright edge, a dark core). Grains and stars: larger, fewer and softer from afar; one never smaller than a pixel, only fainter.
- The greatsword shows every repeat. Two strips side by side, cuts turned and mirrored, pieces of uneven length whose seams are one more crack, or a feature drawn in the shader in blade widths (Cinder Fissure's river).
- The arena's sun is warm. Cold materials need their red taken down (0.58, 0.84, 1.0).
- The mesh stands 0.9 mm off the steel and runs 6 mm on into the guard. If the join at the hilt is jagged, the fault is the weapon's marked part: `scripts/weapons/mark_glow.py`, `foot`.

## Fringe

- A painting on black, 2048 x 256, bottom row on the edge, going round without a join; black adds no light. Premultiplied: adds its light and hides at most 0.4 behind it, or it vanishes over pale stone.
- Two sheets to an edge, opened like a book (0.42 rad), about 0.38 blade widths high. Height uneven along the blade, bare for the first tenth at the guard.
- It can also be solid: rock, leaf, crystal (nothing where the painting is black, all else hides what is behind). An even row of anything is a comb: long bare stretches, then one large or a few, each of its own size.
- White everywhere reads as solid. Coloured and clear where thin, white only on bright rims. The top rows go to nothing, or a clamped texture draws them on.

## Clouds

- `sim_fog.py --name calm --puff SEED --resolution 128 --frames 40 --skip 0`, then `pack_fog.py DIR 2 4`. Mantaflow gas heavier than air. A whole-blade simulation (`--outline`) is for showing the look as a film; the game uses single clouds that it places and moves itself.
- A puff comes out mushroom-shaped and small unless it is stirred fine and starts as a bent strip. The cell must follow the cloud as it sinks. A round soft window, or the square shows. The outer 8 px of a cell stay empty.
- Sheets: 2048 px, 4 x 4 cells, channels R heat, G what frays first, B light on it, A cover. 22 MB of graphics memory each, for every player from the start; each adds about 1 MB to the download. **All 12 places are taken** (`MAX_SHEETS` in `fx_data.rs`). Reuse one in another colour.
- **Never show a picture twice to fill a sheet.** The shader blends each of the 16 into the next, so a repeated one stands still and then jumps: the smoke looks choppy (Scrivened Steel's ink, from 12 pictures). With fewer than 16, `between()` in `scripts/vfx/pack_air.py` carries the pictures along the way the cloud flows, at even times.
- `pack_air.py` packs its five sheets under the first seven and keeps those as they are. Run `scripts/vfx/check_sheets.py` after it, and list a new sheet in `assets/data/visuals/shared.toml` and in both.
- They come about **ten seconds after the blade** in WebGL2, two to three in WebGPU. A shot before that shows no clouds and is not a bug.
- **Never one large picture that turns to the camera.** It looks like paper from the front and turns as the camera does. The first air of fifteen infusions was made so and all of it was refused. Many small clouds, let go into the world, are whole from every side.
- `nearer` below 0 puts a cloud behind the blade on the line of sight: -0.07 for the thick ones, +0.03 for a veil at a third of the alpha. Thick clouds in front hide the blade, and the blade is the point.
- Fewer and larger is thicker and cheaper: rate 9 with size 0.2 to 0.29 looked like rate 22 with smaller ones, at half the cost.
- Too faint is the usual first fault: brightness about [2.4, 1.9, 1.3], alpha up to 1. Colours pale, calm, `wash` 0.5; a saturated cloud in a swing reads as paint.
- `fog = true` on a shed list: larger on a longer blade, laid along the whole way of a swing, rolled, mirrored and aged so that no two look alike, drawn after a runner. The amounts are constants: `SMEARED` 3.5, `CARRIED`, `DRAWN_AFTER` 0.88, `FOG_ROLL` 0.45, `TORN_SIZE` 1.5. Without them a swing leaves a row of equal tufts.

## Bits

- Know the sprite: `fleck` is a **handful of chips** (reads as confetti in clumps), `mote` has rays (a firework once it is larger than about 2 cm or many), `ember` is one plain chip: right for dust at 5 mm. `spark` is a streak, `shard` a flat crystal.
- Dust: rate 30, 5 mm, life 0.5 to 0.9 s, brightness going up and down ([0, 4.5, 1, 3]) so that it catches the light. Glints: rate 8, a fifth of a second, 26 mm at most.
- A shed emitter lives at most 0.9 s and falls at most 0.3 m; the schema refuses more.

## Shaders

- The material's bind group is literally `@group(3)`; `#{MATERIAL_BIND_GROUP}` does not work in our WESL.
- **Full lighting costs WebGL2 over three seconds a shader.** The browser stands still while it links each program that holds `apply_pbr_lighting`, and each infusion is one. Found by swapping shaders one by one for a flat color: only the blade's lighting mattered; air, edges and liquid cost nothing. `light.wesl` gives WebGL2 the sun, sky and ambient light alone: 3.4 s became 0.4 s. A liquid or card that needs a glint computes its own small one. WebGPU stops about 0.3 s for each new kind either way.
- **WGSL reserves words you would use**: `with`, `from`, `target`, `filter`, `patch`, `ref`, `self`, `set`, `smooth`, `active`, `final`. Do not name a variable or a field so.
- WebGL2 reads no constant array at a changing index: copy it into a `var` first.
- Two daggers in step give the trick away: add `f32(get_tag(in.instance_index) & 1023u) * 0.731` to the time.
- What must not smear at a run fades by the blade's own speed: this frame's place against `get_previous_world_from_local`, both ends, over `globals.delta_time`. Pale Procession fades from 0.5 to 1.6 m/s.
- Matter that hangs or leans (strings, flames) needs the world's down, not the blade's.
- **Every derivative and every plain `textureSample` before the first branch.** Browsers refuse them after one; after it use `textureSampleGrad`. Native builds do not complain.
- WebGL2 allows 16 textures in a stage and the PBR shader uses nearly all. New pictures go into slots the material already has (the data strip sits in the emissive slot, with emission black).
- WebGL2 also keeps only one directional light. Look at both renderers every time.
- **`extra` is read by the blade and the edges too**, not only by the cards. When the cards of an infusion go, `extra` stays: without it Ember Temper's flame stood still (`extra.y` is its loops a second) and burned on both edges.
- A thin thing that must stand in the world (a bolt) is a chain of short pieces along a path in the blade's own space; only its thickness turns to the eye. At least about a pixel thick from afar, and dimmer instead of thinner. Things on roads round the blade take their light from one place in the world, or it turns with the camera.
- A new shader file must be known to the lab's server and to `infusion_lab/reload.rs`, or saving it changes nothing.
- One small file an infusion. The old `weapon_glow.wesl` holds all sixteen in 1,500 lines, and a change for one can alter another.

## Measuring

What went wrong: the first figures said the fog cost nothing. The takes ran before the sheets had loaded, so there was no fog in them. Then one case gave 7.2 ms and 1.7 ms in two takes.

- Wait for the sheets, take a picture at the end, and check that the effect is in it (`perf.sh` does all three).
- Five takes. The first is often high; the card's clock moves, so plain steel stands beside every case in the same run.
- Uncapped frames, 1920 x 1080. A 60 Hz cap hides everything under 16 ms.
- The dearest view is close up on a long blade that swings, not the game's.
- Other agents' stills are not in that queue: one run gave plain steel 2.1 ms and the infusion 1.5. If plain steel is not near 1.4 (WebGPU) or 1.1 (WebGL2), measure again.
- Nothing else on the card: `perf.sh` and `film.sh` queue for it. No films or measurements while the user plays.

## The lab

- Changes in `assets/data/visuals/` inside one infusion reload that alone; elsewhere, the whole file. Every edit stays in memory: reload the page after a long session.
- Its motions are made up; the game's camera, characters and arms are not in it. The last look is in the game.
- A hidden Chrome on Windows takes the user's mouse unless `requestPointerLock` is replaced. The tools do it.
- Simulations and other large working files stay in `~/.cache/pitborn/`, never in Git.

- **A page opened fresh once showed the built-in shaders, not the edited ones**, and said nothing (2026-12-26; repaired in `reload.rs`: an edit waits until the engine has read its own). If an edit seems to do nothing, make it paint the blade red first.
- **Checkouts that share a target folder share its finished builds.** Cargo goes by file times, so after another checkout's build it calls yours fresh and tests or packs *their* code. Inside the lock, before any build or test: `touch crates/arena-client/src/lib.rs crates/arena-sim/src/lib.rs`.
- **The lab moves close once it has measured the weapon**, so a camera set by a button before that is undone (WebGPU starts slower: its "game distance" was really close up until 2026-12-26). Give the view in the address.
- **Pictures and films may share the graphics card (three at once), measurements never.** Queued one by one, a set of five agents waited 12 minutes with the card at 6 %.
