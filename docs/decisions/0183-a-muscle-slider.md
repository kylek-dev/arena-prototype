# ADR 0183: A muscle slider for the human female

Date: 2026-12-22. Status: proposed; pending the user's look in Blender and in the game. Builds on the slimmer body of [ADR 0178](0178-even-feet-and-a-slimmer-body.md) and the elbows of [ADR 0179](0179-arms-up-at-the-top-and-a-long-fall.md). This record is the shape; the slider, the saved value and the game's code are ADR 0181.

## Context

The user asked for a muscle slider in the character screen. Her body had been more muscular until `slim.py` drew the limbs in and softened the muscles in the skin's pictures. ADR 0178 named the way: a morph target in the same file, not a second model.

## Decision

- **One morph target `Muscle`** (positions and normals) on the ten pieces that change: neck, chest, abdomen, shoulders, upper arms, forearms, knees, calves, shins and the shorts. 0 is today's body to the bit, 1 an athlete's. `build` in `kit.json` names the pieces and the target's number in each. Hands, feet and head have none: the shape fades out before them. Her top is painted on chest and abdomen, so it follows.
- **Where the muscles lie comes from the scaffold.** Her mesh is MakeHuman's, vertex for vertex, so its CC0 shapes for a young woman's and a young man's full muscles fit it. `scripts/finished_kit/muscle.py` turns them from the scaffold's pose into hers, mixes them with those for legs and the breadth of the back, and adds the girth `slim.py` took. At 1 upper arms, forearms and calves are about 1 cm rounder than before `slim.py`, deltoids and back the same; the thighs are up to 2.5 cm less round, kept so for the hands and the strides.
- **Less of it** between the thighs, at the outer hips where the hands hang, at the bust, at the armpits, and between the shoulder blades, where sheathed daggers rest 4 mm off her.
- **Definition without a second picture.** The relief that `slim.py` took out of the normal maps is read back at each vertex and put in the target's normals.
- **Plain accessors, not sparse ones.** Bevy 0.20.1 reads sparse ones through the `gltf` crate, but our own tools do not, and nearly every vertex of these pieces moves.

## Consequences

- 115,512 bytes more in the GLB. Drawn: the 4,813 vertices and 7,864 triangles of the ten pieces are morphed each frame for every such character, whatever the value; about 230 KB of morph data on the card, once for all of them.
- The pictures stay soft, so fine lines between muscles do not come back. Vertices are 1 to 3 cm apart: broad forms read, the crossways lines of the abs do not.
- A script that knows the kit by where its vertices are still works; `muscle.py` refuses a second run.
- The undead female is a kit of her own and has no slider.
- Not done, for a later decision: more definition close up. The cheapest is to scale the present normal map's strength with the value (no memory; it strengthens folds of cloth too, and the abs stay flat, since little is left of them there). The better one is a second normal map with the old relief, blended by the value: for skin and shorts at 1024 px about 2.8 MB on the card compressed as BC5 (11 MB where it is not), one more texture read a pixel, and a material extension for her skin.

## Checked by

- `muscle.py`'s kit against the one before: every clip, weight, picture, other mesh and today's positions and normals the same to the bit. The shipped kit (`character_kits.prebuilt`) has the same target.
- At 0, .25, .5, .75 and 1, vertices at one place stay at one place, with one normal.
- All 45 clips of the kit and its libraries at 0, .5 and 1, 16 poses each, with the daggers in hand: skin stretch, squeeze and turned-over faces as today; blades, hands and thighs against the body (numbers in `scripts/finished_kit/README.md`).
- Rendered in Blender (Cycles). Not seen in the game.
