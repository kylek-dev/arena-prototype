---
name: infusion-vfx
description: "Use when making, redoing or judging how a weapon infusion looks (Hoarfrost Creep, Crimson Oath, Thunder Vein and the rest: 'do the lightning one', 'the blood looks cheap', 'match this picture'), one or many in parallel. Also the method for any other effect that must match a target picture: a spell, a burning body, a prop. Covers the target picture, taking it apart into layers, painted blade strips, fringe sheets, simulated flipbooks, the infusion lab and its tools, frame cost, and the blind check against Hoarfrost Creep. For a spell's timing, looks format and films use spell-vfx beside it."
---

# Infusions

How Hoarfrost Creep went from ten refused rounds to "looks nice, good fog, and fps is smooth" and "I really like how this one came out" in one morning (2026-12-26). **What changed was not the skill of the numbers but the order of work: a picture to match, real art for every material, one layer at a time beside the picture.** It is now the bar: nothing is shown that looks cheaper than it. The other fifteen were then made the same way by five agents in a day; blind judges put each above it, the user's verdict is still open.

- `references/taste.md`: every verdict on infusions. **Read it before designing.**
- `references/lessons.md`: traps with their repairs, and numbers that worked. Read it before writing a shader, an emitter or a measurement.
- ADR 0200 (what each infusion is, how the layers are built), 0206 (the lab), 0150 (which part of a weapon glows), 0196 (rough matter).

## 1. A target picture

No picture, no work. Either the user's own, or one generated: the weapon upright on dark stone, the infusion on the **blade** (what a picture shows on the hilt is ignored unless they ask), photoreal and gritty, the design from the table in ADR 0200. Make the prompt name the material as a thing ("wet, near-black blood in ropes"), its light, its air and its small bits, and say what must not be there. Paid generation needs the user's yes and stays inside their budget; write down what it cost. Targets stay outside Git: `~/.cache/pitborn/pass/shots/infusions/target/`.

Then write, before any building:

- **Three words** that name its outline in grey at ten metres. If another infusion has the same three, change the design now.
- **The layer list**, back to front, each with its material, its place on the blade, its size, its speed:

| Layer | Hoarfrost Creep's | Built as |
| --- | --- | --- |
| blade | frosted ice, teal depths, bright edges | a painted strip, lit by the scene (`blade.wesl`) |
| on the edges | feathers of frost | a painting on see-through sheets on the outline (`fringe.wesl`) |
| round the blade | (none: the fog does it) | cards the infusion's own shader sets out (`air.wesl`) |
| liquid | (none) | real geometry fitted to the blade (`coil`, `coil.wesl`) |
| the air | thick cold fog that sinks | simulated clouds as flipbooks, shed by emitters |
| bits | ice dust, a glint now and then | emitters, few and small |
| light | on the hand and the floor | `light` |

- **What moves and how**: held, carried at a run, swung. Weight decides: fog sinks, embers rise, blood hangs and snaps, lightning jumps and is gone.

What exists to copy from:

| Kind of thing | Look at |
| --- | --- |
| ropes of liquid, glassy, that sway and drip | Crimson Oath: `coil` with `turns` |
| a slab of slime with bubbles and hanging strings | Adder's Weep: `coil` with `slab` and `strings` |
| bolts, each on its own clock | Thunder Vein's cards |
| walkers that travel along the blade and fade when it moves | Pale Procession's cards |
| solid moons on tilted roads, their dust on cards laid flat as discs | Wandering Moons |
| things drawn into a point, and steel bent toward it | Starless Maw |
| flakes, slivers, crumbs, splinters that come off | Ashen Shroud, Scrivened Steel, Cinder Fissure, Hollow Star |
| grains blown in gusts, on sheets as long as the blade | Rime Whisper |
| soft fans of light | Vigil Dawn |
| letters that write themselves, cut in the blade | Scrivened Steel's blade |
| looped flames, or solid rock and crystal, on the edges | Ember Temper; Cinder Fissure, Geodeheart |
| gaps with real depth (the eye's ray marched) | Cinder Fissure, Geodeheart |

If the picture has something none of these can carry, say so and build that piece as a new kind of layer in a file of its own. Do not fake it with dots or plain ribbons: that was refused every time.

## 2. A checkout and its lab

    scripts/infusion/checkout.sh thunder 8031     # ~/pitborn-inf-thunder, its lab, no build

Each infusion lives in its own files, so several can be made at once:

- `[glows.glow-<id>]` in `assets/data/visuals.toml`, and `[emitters.gw-<short>-*]` in one block beside it
- `crates/arena-client/src/weapon_glow/<id>/{blade,fringe,air}.wesl`, and `coil.wesl` for a liquid (listed in `coat.rs`)
- `assets/textures/infusions/<id>-{color,data,fringe,air}.png`

    coat = { light = 2.0, edge = 1.7, relief = 1.0, depth = 1.0, fringe = 1.0, reach = 1.0, cards = 2, air = 1.0, extra = [0.0, 0.0, 0.0, 0.0] }

- `light`, `edge`, `relief`, `depth` (0 to 4): the blade's own numbers. `extra` (four, -20 to 20): free for your shaders.
- The sheets: `fringe` how bright (0: none), `reach`; in blade widths `tall` (0.38) and `long` (4.0), the painting's height and length; `open` (0.42 rad) how far the two sheets of an edge lean apart; `from` (0.1) where they begin along the blade.
- In `fringe.wesl`, `abs(in.uv_b.y)` is the height above the edge in blade widths (a picture laid by it keeps its shape on sheets of uneven height); its sign tells the two edges apart, for matter on one side only.
- The cards: `cards` how many (0 to 16, 0: none), `air` how bright. `air.wesl` has the vertex stage too: it sets each card where and how large it wants (along a bolt, flat like a disc, walking up the blade) or folds it away. The template turns one card about the blade to the eye.
- A liquid: `coil = { strands, turns, radius, thickness, from, to, torn, braid, spray, light, clear, flow, drip }` inside `coat`; with `slab` over 0 it is slime that thick, with `strings` hanging from it. Sizes are in blade widths. `glows.rs` says what each does.
- `blade.wesl` takes the scene's light from `lit_by_scene` (the shared `light.wesl`), never from `apply_pbr_lighting` itself: see the lessons.
- With a `coat` the old shell is gone; set `halo = 0.0` to be rid of the old aura as well. `pattern`, `air = { form }` and the rest of the old numbers then do nothing.
- Every shader has `globals.time`; the templates' comments name each input. A blade without its paintings loaded is bare steel.
- Paintings: `-color` sRGB and `-data` linear, 768 x 2400 (1536 x 2400 holds two strips side by side, so that nothing comes twice on a greatsword, at twice the memory), across is across the blade with both edges whole, down goes round; data R height, G light from the depths, B crust on top (you may use them otherwise). `-fringe` sRGB on black, 2048 x 256, its bottom row the edge, across goes round. `-air` sRGB, any size to 2048, an atlas if you like. They load when somebody first wears the infusion.

**Saving any of these shows in the open lab at once; only Rust needs an engine build** (`scripts/build-engine.sh`, under the lock). A bad file changes nothing and the page says why. Shared files (`assets/vfx/sheets.png`, `effects.png`, `fx.wesl`, Rust) belong to whoever coordinates: ask instead of editing. An emitter that nothing uses makes the whole visuals file invalid: delete it with its last user, and never add one ahead of its use. The flipbooks there are to be used by all, in any colour: `fog-well`, `fog-curl`, `smoke`, `dust-roll`, `fire-lick`, `fire-burst`.

## 3. One layer at a time

For each layer: **art first, looked at alone** on dark and on pale ground; then on the blade; then beside the target. Go on only when it holds up there.

    PORT=8031 GLOW=glow-thunder-vein scripts/infusion/shots.sh DIR
    uv run --no-project --with pillow python -I scripts/infusion/beside.py DIR/beside.jpg TARGET.png DIR/close.png DIR/dagger.png

Look at the picture yourself at full size and write what is worse than the target, the worst first. Fix that one thing. Stop when what is left is taste.

1. **Blade.** The painting of the material on a flat piece of blade, both edges in it (`scripts/vfx/pack_rime.py` is the pattern). Clean where it meets the hilt. It must look like the material without any other layer.
2. **Edges.** A painting on black, growing up from a straight line (`pack_fringe.py`). Uneven: high in places, bare in others.
3. **Air.** Simulate (`sim_fog.py`, `pack_fog.py`), or use the sheets that exist. Mostly **behind** the blade; a thin veil before it.
4. **Bits and light.** Last, and fewer than you think. Turn them off: if it falls apart, an earlier layer is weak.

When the user is judging step by step, show a flat mockup or a short film before building a layer. When they have said not to ask, do the same comparison yourself, and keep each picture for the end.

## 4. In motion

    PORT=8031 GLOW=glow-thunder-vein scripts/infusion/film.sh DIR/film.mp4

Read the strip, then the film. The film is taken live, so what depends on the blade's speed shows. On a character that speed is higher than it feels (a runner's blade 7 m/s and more): no fade below about 15 m/s, or the blade is bare in the game. Look at it there too, weapon in hand and on the back. Held still it must live without a loop to be seen. At a run it goes with its bearer and trails close behind, never standing in the air as separate tufts. A swing leaves its matter **along the blade's path**, gone within a second; nothing flies off alone, no long arcs. The rule tests want a trail of every infusion: 0.02 to 0.06 s and faint is enough, or `gw-no-wake`, which draws nothing. Check both weapons and both renderers.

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

- Tests for `weapon_glow` and `spell_vfx`, Clippy native and both WASM builds (as in AGENTS.md), `scripts/vfx/check_sheets.py` if a sheet changed.
- `assets/README.md`: every picture's origin, tool, credits and script. ADR 0200: the infusion's paragraph, its state, honestly.
- One joined film a finished infusion for the user, and a line on what differs from the target.
- `scripts/infusion/checkout.sh thunder --remove` once merged.
- What they say goes into `references/taste.md`, in their words.

## For other effects

The method carries over: target picture, layer list, art for each material alone, one layer at a time beside the picture, motion, cost, blind judge. For **spells** keep spell-vfx's beats, format and VFX lab, and take from here the target picture, the simulated clouds and the painted, lit surfaces (a frozen or burning body is a `blade.wesl` on another mesh). `sim_fog.py --puff` makes any cold cloud; hot or thrown matter needs its own forces and colours.
