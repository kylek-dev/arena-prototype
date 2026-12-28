---
name: infusion-vfx
description: "Use when making, redoing or judging how a weapon infusion looks (Hoarfrost Creep, Crimson Oath, Thunder Vein and the rest: 'do the lightning one', 'the blood looks cheap', 'match this picture'), one or many in parallel. Also the method for any other effect that must match a target picture: a spell, a burning body, a prop. Covers the target picture, taking it apart into layers, painted blade strips, fringe sheets, air made of particles from simulated flipbooks, the infusion lab and its tools, frame cost, and the blind check against Hoarfrost Creep. For a spell's timing, looks format and films use spell-vfx beside it."
---

# Infusions

How Hoarfrost Creep went from ten refused rounds to "looks nice, good fog, and fps is smooth" and "I really like how this one came out" in one morning (2026-12-26). **What changed was not the skill of the numbers but the order of work: a picture to match, real art for every material, one layer at a time beside the picture.** It is now the bar: nothing is shown that looks cheaper than it, and it is never changed. The other fifteen were then made the same way by five agents in a day. Blind judges put each above it, but the user refused their first air: large pictures that turned to the camera. Their air is now particles let go into the world, as Hoarfrost Creep's fog is; the user's verdict on them is still open.

- `references/taste.md`: every verdict on infusions. **Read it before designing.**
- `references/lessons.md`: traps with their repairs, and numbers that worked. Read it before writing a shader, an emitter or a measurement.
- ADR 0200 (what each infusion is, how the layers are built), 0209 (on a thick weapon), 0206 (the lab), 0150 (which part of a weapon glows), 0196 (rough matter).

## 1. A target picture

No picture, no work. Either the user's own, or one generated: the weapon upright on dark stone, the infusion on the **blade** (what a picture shows on the hilt is ignored unless they ask), photoreal and gritty, the design from the table in ADR 0200. Make the prompt name the material as a thing ("wet, near-black blood in ropes"), its light, its air and its small bits, and say what must not be there. Paid generation needs the user's yes and stays inside their budget; write down what it cost. Targets stay outside Git: `~/.cache/pitborn/pass/shots/infusions/target/`.

Then write, before any building:

- **Three words** that name its outline in grey at ten metres. If another infusion has the same three, change the design now.
- **The layer list**, back to front, each with its material, its place on the blade, its size, its speed:

| Layer | Hoarfrost Creep's | Built as |
| --- | --- | --- |
| blade | frosted ice, teal depths, bright edges | a painted strip, lit by the scene (`blade.wesl`) |
| on the edges | feathers of frost | a painting on see-through sheets on the outline (`fringe.wesl`) |
| liquid | (none) | real geometry fitted to the blade (`coil`, `coil.wesl`) |
| the air | thick cold fog that sinks | simulated clouds as flipbooks, let go into the world by emitters (`shed`, `fog = true`) |
| bits | ice dust, a glint now and then | emitters, few and small |
| fixed small things | (none) | only for bolts and moons: cards placed in the blade's own space (`air.wesl`) |
| light | on the hand and the floor | `light` |

- **What moves and how**: held, carried at a run, swung. Weight decides: fog sinks, embers rise, blood hangs and snaps, lightning jumps and is gone.

What exists to copy from:

| Kind of thing | Look at |
| --- | --- |
| ropes of liquid, glassy, that sway and drip | Crimson Oath: `coil` with `turns` |
| a slab of slime with bubbles and hanging strings | Adder's Weep: `coil` with `slab` and `strings` |
| thick fog that sinks | Hoarfrost Creep: `gw-rime-fog-*` |
| ink that billows, with small signs that rise in it (both liked a lot) | Scrivened Steel: `gw-ink-*`, `gw-script-signs` |
| oily smoke, black or lit from under; ash that climbs | Cinder Fissure, Ashen Shroud |
| heavy fume that rolls down | Adder's Weep: `gw-venom-*` |
| a storm cloud that flashes inside, and bolts that stand in the world | Thunder Vein: `gw-thunder-*`, and its `air.wesl` |
| a body of light close round the blade, soft from every side (a ray followed through a box) | Levin Edge's `air.wesl`, numbers in `coat.plasma` |
| small moons on tilted roads, slim | Wandering Moons' `air.wesl` |
| smoke and dust drawn in, and steel bent toward a hole | Starless Maw: `gw-maw-*` (`direction = "in"`) |
| flakes and crumbs that come off | Ashen Shroud, Cinder Fissure |
| powder and driven grains | Rime Whisper: `gw-snow-*` |
| stars that hang in dust | Hollow Star: `gw-star-*` |
| letters that write themselves, cut in the blade | Scrivened Steel's blade |
| one looped flame, or solid rock, on the edges | Ember Temper; Cinder Fissure |
| gaps with real depth (the eye's ray marched) | Cinder Fissure, Geodeheart |

If the picture has something none of these can carry, say so and build that piece as a new kind of layer in a file of its own. Do not fake it with dots or plain ribbons: that was refused every time.

## 2. A checkout and its lab

    scripts/infusion/checkout.sh thunder 8031     # ~/pitborn-inf-thunder, its lab, no build

Each infusion lives in its own files, so several can be made at once:

- `[glows.glow-<id>]` and its `[emitters.gw-<short>-*]` in one file, `assets/data/visuals/infusions/<id>.toml` (a new one needs no list; what each key means: `about.toml` there)
- `crates/arena-client/src/weapon_glow/<id>/{blade,fringe}.wesl`, `coil.wesl` for a liquid and `air.wesl` for the few that have cards (both listed in `coat.rs`)
- `assets/textures/infusions/<id>-{color,data,fringe}.png`, and `<id>-air.png` with cards or as the source of a flipbook sheet

    coat = { light = 2.0, edge = 1.7, relief = 1.0, depth = 1.0, fringe = 1.0, reach = 1.0, extra = [0.0, 0.0, 0.0, 0.0] }
    shed = [{ emit = ["gw-ink-well", "gw-ink-curl", "gw-ink-veil"], fog = true }, { emit = ["gw-script-signs"], fog = true }]

- `light`, `edge`, `relief`, `depth` (0 to 10): the blade's own numbers. `extra` (four, -20 to 20): free for your shaders. **The blade, the edges and the cards all read it.** Ember Temper lost its `extra` when its cards went, and its flame stood still and burned on both edges.
- The sheets: `fringe` how bright (0: none), `reach`; in blade widths `tall` (0.38) and `long` (4.0), the painting's height and length; `open` (0.42 rad) how far the two sheets of an edge lean apart; `from` (0.1) where they begin along the blade.
- In `fringe.wesl`, `abs(in.uv_b.y)` is the height above the edge in blade widths (a picture laid by it keeps its shape on sheets of uneven height); its sign tells the two edges apart, for matter on one side only.
- **The air is `shed` with `fog = true`**: at most four lists. Usually three emitters, `gw-<short>-well` and `-curl` (behind the blade, `nearer = -0.07`) and `-veil` (before it, `0.03`, a third of the alpha), then a list of specks. Start from `gw-rime-fog-*`; change the sheet (`sprite`), `color`, `direction` and `gravity` (does it sink, climb, hang?), then `rate` and `size`. No Rust needed.
- `plasma` (Levin Edge): colors, core brightness, speed, envelope, and its arcs by number, reach and rate; its shader's cards follow from `arcs`, so it has no `cards`.
- The cards: `cards` how many (0 to 240; Thunder Vein's bolts are 24 each), `air` how bright. **For small things with a fixed place at the blade only**: Thunder Vein's bolts (six of 24 pieces, 3D paths of which only the thickness faces the eye) and Wandering Moons' three moons. Never for smoke, light, figures or anything large. `air.wesl` has the vertex stage too, and sets each card where and how large it wants. Leave `cards` out otherwise.
- A liquid: `coil = { strands, turns, radius, thickness, from, to, torn, braid, spray, light, clear, flow, drip }` inside `coat`; with `slab` over 0 it is slime that thick, with `strings` hanging from it. Sizes are in blade widths. `glows.rs` says what each does.
- `blade.wesl` takes the scene's light from `lit_by_scene` (the shared `light.wesl`), never from `apply_pbr_lighting` itself: see the lessons.
- With a `coat` the old shell is gone; set `halo = 0.0` to be rid of the old aura as well. `pattern`, `air = { form }` and the rest of the old numbers then do nothing.
- Every shader has `globals.time`; the templates' comments name each input. A blade without its paintings loaded is bare steel.
- Paintings: `-color` sRGB and `-data` linear, 768 x 2400 (1536 x 2400 holds two strips side by side, so that nothing comes twice on a greatsword, at twice the memory), across is across the blade with both edges whole, down goes round; data R height, G light from the depths, B crust on top (you may use them otherwise). `-fringe` sRGB on black, 2048 x 256, its bottom row the edge, across goes round. They load when somebody first wears the infusion.

**The lab's page** sets smoke, sparks and trails too (`[emitters.gw-*]`), and leaves out the numbers that draw nothing once a blade has a `coat` (`body`, `rim`, `veil`, `heart`...). What the user copies there holds the infusion and each changed layer: put every section in its place. `?bare=1` is the page the tools here photograph.

**On a back** (sheathed) what a blade sheds is kept out of the body by the engine (`Ctx::worn`). A shader's own body of light must do it itself: give it the depth of the blade, not of its far side (`levin-edge/air.wesl`). Look at every new one on a back in the game.

**A new infusion:** start the lab again once its folder exists. The lab lists the shader files only when it starts, and draws the built ones without a word until then.

**Saving any of these shows in the open lab at once; only Rust needs an engine build** (`scripts/build-engine.sh`, under the lock). A bad file changes nothing and the page says why. Shared files (`assets/vfx/sheets.png`, `effects.png`, `fx.wesl`, Rust) belong to whoever coordinates: ask instead of editing. An emitter that nothing uses makes the whole visuals file invalid: delete it with its last user, and never add one ahead of its use. The flipbooks there are to be used by all, in any colour: `fog-well`, `fog-curl`, `fume`, `ink-billow`, `coal-billow`, `thunderhead`, `signs`, `smoke-puff`, `dust-roll`, `fire-lick`, `fire-burst`. That is 12 sheets with `shatter`, the most the loader takes: a new one must replace one (`thunderhead` is drawn by nothing).

## 3. One layer at a time

For each layer: **art first, looked at alone** on dark and on pale ground; then on the blade; then beside the target. Go on only when it holds up there.

    PORT=8031 GLOW=glow-thunder-vein scripts/infusion/shots.sh DIR
    uv run --no-project --with pillow python -I scripts/infusion/beside.py DIR/beside.jpg TARGET.png DIR/close.png DIR/dagger.png

Look at the picture yourself at full size and write what is worse than the target, the worst first. Fix that one thing. Stop when what is left is taste.

1. **Blade.** The painting of the material on a flat piece of blade, both edges in it (`scripts/vfx/pack_rime.py` is the pattern). Clean where it meets the hilt. It must look like the material without any other layer.
2. **Edges.** A painting on black, growing up from a straight line (`pack_fringe.py`). Uneven: high in places, bare in others.
3. **Air.** Use the sheets that exist, or simulate one (`sim_fog.py`, `pack_fog.py`; `pack_air.py` packs a sheet from a painted run of pictures). Particles let go into the world, mostly **behind** the blade, a thin veil before it. About as much area as Hoarfrost Creep's fog, of the infusion's **own** matter: `scripts/infusion/fill.sh`. Walk the camera round it: it must be as thick from every side.
4. **Bits and light.** Last, and fewer than you think. Turn them off: if it falls apart, an earlier layer is weak.

When the user is judging step by step, show a flat mockup or a short film before building a layer. When they have said not to ask, do the same comparison yourself, and keep each picture for the end.

## 4. In motion

    PORT=8031 GLOW=glow-thunder-vein scripts/infusion/film.sh DIR/film.mp4

Read the strip, then the film. The film is taken live, so what depends on the blade's speed shows. On a character that speed is higher than it feels (a runner's blade 7 m/s and more): no fade below about 15 m/s, or the blade is bare in the game. Look at it there too, weapon in hand and on the back. Held still it must live without a loop to be seen. At a run it goes with its bearer and trails close behind, never standing in the air as separate tufts. A swing leaves its matter **along the blade's path**, gone within a second; nothing flies off alone, no long arcs. The rule tests want a trail of every infusion: 0.02 to 0.06 s and faint is enough, or `gw-no-wake`, which draws nothing. Check both weapons and both renderers.

## 4b. On a thick weapon (hammer, staff head)

A coat is for thin blades; on the hammer the user called it "TERRIBLE". There the infusion is **set into the carving** (ADR 0209): the steel stays steel, the emblem is filled, cracks run to the rims. All 17 are approved that way on the Sunwarden's hammer.

- A new weapon: `scripts/weapons/carve_map.py` makes its map, `carved = true` in `[weapons.<name>]`. Then look at all 17 on it, stone and dark ground, WebGPU and WebGL2, before showing any.
- A part that is no sword's blade says so in `[weapons.<name>] glow`: `low_edge` (scythe), `prongs`, `broad` (a glass, a bell's mouth), `vent` (where fire and smoke start), `whole` (a staff with no clear spot: covered from head to foot; its map needs `whole=` and `jag=`, ADR 0209). In a `carved.wesl`, what changes the material itself must be times `p.hold`, or it ends at a line there. Set these before touching any shader: they mend all 17 at once.
- `carving.wesl` is compiled into the engine: a change to it needs an engine build, unlike the infusions' own files.
- A new infusion: `weapon_glow/<id>/carved.wesl` on `carving.wesl` (listed in `CARVED`, `coat.rs`, ids apart by spaces) and one line `carved = { ... }` in its section.
- Learned: the emblem must read first, so matter over it (frost, crystals) stays thin there; keep the steel darker than feels right; flames need `align = "velocity"`; what is shed falls at most 0.3 m.

## 5. What it costs

    PORT=8031 GLOW=glow-thunder-vein scripts/infusion/perf.sh DIR

Plain steel beside it, five takes, with proof that the effect was on the screen. The bar is Hoarfrost Creep: a greatsword close up and swinging 3 to 5 ms on WebGPU against 1.4 for plain steel, about 0.2 ms more at the game's distance. Over that, first make fewer and larger clouds; what costs is see-through area, not the count of specks. The fifteen cost up to about 0.2 ms over plain steel, so there is room. Say what was not measured.

## 6. The judge

You have looked too long. Give a fresh agent unlabelled pictures, close, at the game's distance and swinging, in random order, and ask:

1. A set of about three, Hoarfrost Creep among them: **score each for finish out of 10, and say what is wrong with each, the worst first.** The new ones must win or tie. Scores compare within a set only: the same Hoarfrost Creep got 4.5 to 6.
2. The new one beside its target: what is missing?
3. The whole set in grey at the game's distance: which look alike? Rework what is put together.

A complaint about finish is a fault to repair, not an opinion to answer.

## 7. Several at once

Five agents made fifteen in a day: one family each (fire, liquid, spirit, stone, storm), so that neighbors in look are in one pair of eyes.

- A checkout, a port and a branch each; one commit a finished infusion. A written brief with the files they may touch, the bars above and a hard cap on credits.
- One person or agent leads: looks at every hand-over at full size first, sends back, and only then calls the judge. About half came back for a real round, the rest for small repairs.
- Shared Rust, sheets and documents are the lead's. Agents leave `notes.md` beside their pictures: layers, tasks, prompts, commands, faults, what was not checked. It feeds the provenance.
- **Look at any agent that has been silent for 15 minutes.** Two hung for hours and nobody noticed. Stop it and resume it: its context is kept.

## 8. Done

- The rules of `references/taste.md`, one by one, against the pictures: nothing large that turns to the camera, nothing solid as a flat picture off the blade, no needles or hairs, no bubble, nothing on the tip, no body parts, the weapon not bulky, gritty and not anime.
- Tests for `weapon_glow` and `spell_vfx`, Clippy native and both WASM builds (as in AGENTS.md), `scripts/vfx/check_sheets.py` if a sheet changed.
- `assets/provenance/infusions.md`: every picture's origin, tool, credits and script. ADR 0200: the infusion's paragraph, its state, honestly.
- One joined film a finished infusion for the user, and a line on what differs from the target.
- `scripts/infusion/checkout.sh thunder --remove` once merged.
- What they say goes into `references/taste.md`, in their words.

## For other effects

The method carries over: target picture, layer list, art for each material alone, one layer at a time beside the picture, motion, cost, blind judge. For **spells** keep spell-vfx's beats, format and VFX lab, and take from here the target picture, the simulated clouds and the painted, lit surfaces (a frozen or burning body is a `blade.wesl` on another mesh). `sim_fog.py --puff` makes any cold cloud; hot or thrown matter needs its own forces and colours.
