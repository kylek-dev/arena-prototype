# ADR 0226: The Necromancer's grave matter

Status: proposed (2026-12-30). Waits for the user's look and ear.

## Problem

The Necromancer's 21 abilities drew motes, rings and glyphs in teal and violet. They told neither what each does nor which curse is on whom, and the teal is the Tidesinger's now. The dead of the class were nowhere to be seen. The shapes there were (glass, stones, blades) have no hand, bone or cloth in them.

## Decision

- **One matter.** Old bone, wet soil and clay, rotten cloth, ash and cold breath, with a dull tallow light inside. Teal and violet stay as the tints other parts of the game read; no matter of the class shows them. Rend the Ward keeps the pale gold of the ward it tears.
- **The dead are real shapes.** Seven are made from code by `scripts/vfx/build_vfx_shapes.py`: `hand`, `grasp` (five arms closing on a body), `bone`, `ribs`, `nail`, `shroud` (torn cloth hanging from a head) and `wrap` (linen wound three times). Any class may use them. The older 32 shapes are unchanged.
- **Curses are on the body**: dried skin, black cracks, rakes, clay to the hip. No two lasting looks of the class share both matter and place; a test holds that.
- **An area that spends its bearer has ended, not fallen.** Carrion Bloom's Ghoul is gone in the tick it bursts. The client took that for a killed bearer, so the area's `ground_end` neither showed nor sounded. A summon spent by its own area is now noted, and the ending plays. A Ghoul killed first still takes the area with it, and nothing bursts.
- **The effects lab seats Ghouls** near the target for the abilities that need them.

## Cost

`shapes.glb` grows from 382 to 465 KB, and the test's limit from 400 to 470 KB. Rules, numbers and timing are unchanged.

Six of a kind worn at once, milliseconds a frame over the same run with no effects (2026-12-30, the lab's bench at 1920x1080 on an RTX 3070 Ti through WSL's OpenGL, other work on the machine, so about 0.1 is noise):

| Look | Processor, old | Processor, new | Card, old | Card, new |
| --- | --- | --- | --- | --- |
| Clutching Dead | 0.3 | 0.4 | 0.1 | 0.2 |
| Gravemire, on the body | 0.2 | 0.4 | 0.1 | 0.1 |
| Gravetide | 0.2 | 1.4 | 0.1 | 0.2 |
| Ossuary Mantle | 0.1 | 1.4 | 0.1 | 0.8 |
| Sealed Phylactery | 0.2 | 1.8 | 0.0 | 2.2 |
| Grave Wardens | 0.2 | 1.0 | 0.0 | 0.3 |

Sealed Phylactery is the heaviest: a sixth of it, about 0.4 ms on the card, is what one costs. The strikes, the ground areas and a browser were not timed. The bench has no scenes for this class; a scratch copy added them.

## Not done

The Ghoul has no model; it needs a paid generation, which is the user's call. Gravemire's root and its slow look the same, since they are one aura's look.
