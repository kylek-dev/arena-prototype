# ADR 0187: Arms that hang by her sides, and straight wrists

Date: 2026-12-23. Status: accepted by the user in Blender; pending its look in the game. Changes the arms of the even stance ([ADR 0178](0178-even-feet-and-a-slimmer-body.md)).

## Context

The user asked for arms "more relaxed and by her side", "wrists not pointing in and holding the dagger closer than the arms", and unbent wrists. With daggers drawn the wrists were bent by 15 to 42 degrees, the blades lay across the front of the thighs, the hands were up to 34 cm from her middle, and the forearms went to and fro all the time.

## Decision

Human female only. `HANG` in `scripts/blender/even_stand.py` no longer nudges the accepted arms but says where they hang:

- **Upper arms** 11 degrees outward, **forearms** 7 outward and 12 ahead, with a breath of about 2 degrees.
- **Wrists** straight; with a dagger 5 degrees towards the little finger, so that the blade points ahead, a little down and a little outward.
- **The forearm turns along with the hand**, so the wrist is not wrung by more than 12 degrees.
- **The flip of the right dagger** keeps the accepted movement and goes in and out of the new pose over about a second.
- The draws, the sheathe and the steps to and from the fight-ready stance are fitted to it as before, and the standing jumps, the backpedal's arms and the fall with daggers are computed again from it (`dagger_run.py`). The fight-ready stance and the runs ahead and to the sides are unchanged.

## Checked by

- `stance_clips.py -- --check`: in every pose of every stance and move each blade is as far from the body as accepted, or farther (left hand standing: 19.9 cm instead of 6.4). Loops close, and the joins between clips are as they were.
- Seen in the user's Blender beside the old one, with daggers and with empty hands, and accepted there. Not yet seen in a browser.
