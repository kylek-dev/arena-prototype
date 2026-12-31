# ADR 0226: The Necromancer's grave matter

Status: accepted 2026-12-31 (the user, in the game, after the sounds were made again in layers).

## Problem

The Necromancer's 21 abilities drew motes, rings and glyphs in teal and violet. They told neither what each does nor which curse is on whom, and the teal is the Tidesinger's now. The dead of the class were nowhere to be seen. The shapes there were (glass, stones, blades) have no hand, bone or cloth in them.

## Decision

- **One matter.** Old bone, wet soil and clay, rotten cloth, ash and cold breath, with a dull tallow light inside. Teal and violet stay as the tints other parts of the game read; no matter of the class shows them. Rend the Ward keeps the pale gold of the ward it tears.
- **The dead are real shapes.** Twelve are made from code by `scripts/vfx/build_vfx_shapes.py`: `hand`, `grasp` (five arms closing on a body), `bone`, `ribs`, `nail`, `shroud` (torn cloth hanging from a head), `wrap` (one strip of linen round a trunk, worn several times), `mantle` (broad ribs, a spine and two shoulder domes standing off the body), `casket` (nine staves of bone shut round a body), `crown` (three hands round a head), `clutch` (two hands gripping a head) and `mire` (one field of broken slabs as wide as its area). Any class may use them. The older 32 shapes are unchanged.
- **Armor is a shape, not a painted skin.** Bone drawn in the skin read as a camouflage jacket and cost the most (below). Ossuary Mantle, Sealed Phylactery, Grave Wardens and Gravetide paint nothing on the body.
- **What holds shows only while it holds.** Gravemire roots, then slows, with one look. A look's `aura` may now list `held` emitters, drawn only while that aura is a control: the hands leave the shins when the root ends, and the clay stays on the feet through the slow. It is empty for every other look.
- **Curses are on the body**: dried skin, black cracks, rakes, clay to the hip. No two lasting looks of the class share both matter and place; a test holds that.
- **An area that spends its bearer has ended, not fallen.** Carrion Bloom's Ghoul is gone in the tick it bursts. The client took that for a killed bearer, so the area's `ground_end` neither showed nor sounded. A summon spent by its own area is now noted, and the ending plays. A Ghoul killed first still takes the area with it, and nothing bursts.
- **The effects lab seats Ghouls** near the target for the abilities that need them.

## Cost

`shapes.glb` grows from 382 to 591 KB, and the test's limit from 400 to 610 KB. Rules, numbers and timing are unchanged.

Six of a kind worn at once, milliseconds a frame over the same run with no effects (2026-12-30, the lab's bench at 1920x1080 on an RTX 3070 Ti through WSL's OpenGL, other work on the machine, so about 0.1 is noise). "First" is this class's first version, before the armor left the skin:

| Look | Processor: old, first, now | Card: old, first, now |
| --- | --- | --- |
| Clutching Dead | 0.3, 0.4, unchanged | 0.1, 0.2, unchanged |
| Gravemire, on the body | 0.2, 0.4, 0.8 | 0.1, 0.1, 0.5 |
| Gravetide | 0.2, 1.4, 0.5 | 0.1, 0.2, 0.2 |
| Ossuary Mantle | 0.1, 1.4, 0.5 | 0.1, 0.8, 0.1 |
| Sealed Phylactery | 0.2, 1.8, 0.5 | 0.0, 2.2, 0.2 |
| Grave Wardens | 0.2, 1.0, 0.3 | 0.0, 0.3, 0.0 |
| Hollow Brand | not timed, not timed, 0.6 | not timed, not timed, 0.2 |

What cost so much, found by taking the looks apart:

- **A skin draws its bearer twice.** Each part of the body it covers, about 14 for a whole figure, is drawn a second time. For six bearers that alone was about 1.1 ms of processor, whatever the pattern.
- **The `crust` pattern is heavy on the card**: 1.8 ms over six whole bodies, against 0.6 for `veins` and 0.4 for `plain`. Together these were nearly all of Sealed Phylactery.
- **A worn mesh is written again every frame**, corner by corner. Gravetide's five hands (about 900 triangles) were most of its cost; three hands without forearms do.

So: a skin for a curse that has to be read on the body, over as few parts as will do; a small mesh for anything that stands off it. The strikes, the ground areas and a browser were not timed. The bench has no scenes for this class; a scratch copy added them.

## Not done

The Ghoul has no model; it needs a paid generation, which is the user's call. Its cloth now hides most of the stand-in body.
