# ADR 0178: Even feet, a slimmer body and lower arms in the jump

Date: 2026-12-22. Status: accepted by the user in Blender; pending its look in the game. The jump's arms are replaced by [ADR 0179](0179-arms-up-at-the-top-and-a-long-fall.md). Changes the stances of [ADR 0143](0143-the-accepted-stances-and-a-face-that-moves.md) and the arms of [ADR 0177](0177-jumps-that-join-the-run.md).

## Context

The user's findings on the human female: the hips lean and change from leg to leg while she stands; now and then an arm hangs out stiffly, which reads badly from behind; in the jump the arms go too high and the chest stretches; the daggers are too still there; and she is too muscular, above all the abs.

## Decision

Human female only.

- **She stands evenly (`scripts/blender/even_stand.py`).** Both feet side by side, knees bent 30 degrees, hips level, a sway of less than a centimetre. Both arms hang alike through the whole loop. It is computed from the accepted poses, so breath, gaze and the dagger's flip stay. The draw, the sheathe and the steps to and from the fight-ready stance are fitted to it: their hands move as accepted, and a foot goes to its new place only while it steps. The fight-ready stance itself is unchanged.
- **The jump's arms (`jump.py`)** rise only to about 51 degrees below level, elbows bent to about 92 degrees, the shoulders lifted by 2 degrees instead of 9. Most of the stretch came from the height of the arm. They rise slowly and evenly from the push-off and are up only as she comes down (2026-12-22, the user's finding in the game: the forearms were up within a tenth of a second and then stood still). The blades trail the hands and turn upright with them, in one slow movement; a sway to and fro was tried and refused.
- **A slimmer body (`scripts/finished_kit/slim.py`).** Arms are drawn in towards the bone by up to 18%, thighs by up to 16%, nothing at shoulder, hip, hand and foot. Muscles in the skin's pictures are softened and the abs nearly removed; seams and hems stay. Vertices, weights and joints are as they were, so every clip and hold still fits. Generating a new body was not needed.

## Consequences

- The backpedal's arms with daggers and all standing jumps were computed again from the new stance.
- Clips for the slimmer body are the old ones: a hand that rested close to an arm or thigh is now a little farther from it.
- Small folds of the top at the front of the waist went with the abs, as they are in the same place of the picture.
- A body build the player chooses was discussed and left for later: a morph target in the same file, not a second model.
- Known: on the running landing a foot still goes about 3 to 5 cm into the floor for a moment.

## Checked by

- Every pose of the stances and moves: joins between clips unchanged from the accepted ones, no foot slides on the ground more than before, and each blade in a hand is as far from the body as accepted, or farther.
- The jump standing, running, to both sides and backwards: no knee bends backwards, daggers at least 3.5 cm clear of the body standing.
- Shown in Blender beside what the game had, and accepted there.
