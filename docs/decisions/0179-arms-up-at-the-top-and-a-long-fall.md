# ADR 0179: Arms up at the top of the jump, and a long fall

Date: 2026-12-22. Status: accepted by the user in Blender; pending its look in the game. Replaces the arms of the jump in [ADR 0178](0178-even-feet-and-a-slimmer-body.md); the push-off, the landing and the joins with the run ([ADR 0177](0177-jumps-that-join-the-run.md)) stay.

## Context

The user drew the top of the jump: upper arms straight out at the shoulders' height, forearms up, blades leaning in over the head, legs long. A long fall should look the same. Until now a fall longer than a jump stood still in the jump's last pose, feet reaching for a ground far below. In Blender the raised arms showed two faults of the skin: her sides were drawn out with the arms, and the arms were pinched above the elbow.

## Decision

Human female only. No rules change.

- **The jump (`scripts/finished_kit/jump.py`)** rises to the drawn pose from the push-off to just past the highest point and holds it until the feet touch. The right leg curls about half as much.
- **The fall loop**, 2.5 s: that pose, arms, blades and legs floating slowly. `Jump` in the kit, `Dagger_Fall` and `Rest_Fall` in the library of runs.
- **When it plays (`Controller::fall`).** The client counts the rule ticks until the body is on what lies under it. The last third of the flight's clip, in which she reaches for the ground, is kept for the last 0.28 s of any fall. Until then she holds the top of the jump, and when the fall is 0.2 s or more longer than a jump's she goes over into the loop and out of it again, 0.18 s each. A plain jump plays as before.
- **The skin (`scripts/finished_kit/bends.py`).** What lies between arm and ribs hangs on the ribs. The skin above the elbow is the upper arm's again: `shoulders.py` had given some of it to the shoulder's helper joint. The elbow is up to 1 cm fuller and smoother, since `slim.py` had taken most where the arm was thinnest.

## Consequences

- The skin's change shows in every clip, not only in the air.
- Walking off an edge begins in the middle of the jump, as before, and now floats when it is high enough.
- Bodies without all clips (the male, yet) fall as before.
- Known: a small fold at the armpit with the arms level, and in the left hand's cuts the skin right at the armpit stretches more than before for a moment.

## Checked by

- Tests of long and short falls in `character_animation.rs`.
- Every clip of the kit and its libraries on the skin before and after: stretch, squeeze and gaps between the pieces.
- Shown in Blender beside what the game had, and accepted there. Not yet seen in a browser.
