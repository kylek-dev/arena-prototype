# ADR 0177: Jumps that push off, land deep and join the run

Date: 2026-12-22. Status: the animation accepted by the user in Blender, figure by figure; pending its look in the game. Changes the animation of [ADR 0175](0175-one-jump.md); the rules are as they were. The arms and the stance it starts from were changed by [ADR 0178](0178-even-feet-and-a-slimmer-body.md).

## Context

In the game the arms of ADR 0175's jump seemed to reset and to move too fast. The clips' timing was right; the joins were not. Off a run the pose was cut to a stand within 45 ms, and coming down on a run the landing was skipped and raised arms fell within 120 ms. From a stand the jump began in the idle's first pose, though the idle is 16 s long and turns an arm by up to 61 degrees. The hands with daggers were 18 degrees off the stance for the whole jump. The user also asked for a push-off that shows, arms in a W with the palms to the front and the blades upright, a deep landing folded over the knees, arms down before she stands up, and a small bounce.

## Decision

Human female only, as before. Only the drawing changes: she still leaves the ground on the tick of the key.

**Standing (`scripts/finished_kit/jump.py`):** the knees bend to about 80 degrees and drive her up; the drawn feet leave the ground about 0.1 s after the key and the body has caught up with the rules' height after 0.33 s. The landing is 0.8 s, the last half of it the bounce. Both clips begin and end in the stance itself, with the turn the game gives a hand round its weapon counted in.

**Joins (`crates/arena-client/src/leap.rs`):** where a jump meets a stand or a gait, the clip changes at once and the body goes over from the pose it was last shown in, each part in a time of its own. From a stand only what the idle had moved is faded.

- **Off a gait** the foot nearer the ground stays on it, bends, and drives her the way she goes; the other knee comes up; the legs are together again before she lands. The hips keep the way she ran while she is in the air, so a strafe leaps to its side. Going backwards she hops, pushed off by the foot before her.
- **Down on a gait** the hips sink by up to 27 cm, by how far she fell, while the feet keep the gait's steps; half as much going backwards. The knees bend the way the legs run.
- **Jumping again at once** (2026-12-22, the user's finding in the game: the arms stayed up when jumping was spammed on the run). The arms were still up from the landing and took 0.3 to 0.5 s to come over, by when the next jump raised them again. They now come down in 0.15 to 0.21 s, while she pushes off, and rise again. A jump on the very tick of the landing counts as a new one, though no frame shows her on the ground.

A body that is not posed every frame (`animation_lod`) changes clips without this.

## Consequences

- The human male and the undead keep their clips.
- A strike or a cast in the air still takes the whole body. Animation masks (ADR 0163) are for the ground only; using them in the air is a separate step.
- Known: on the running landing a foot goes up to 5 cm into the floor for a frame or two, and in the hop off a backpedal up to 4 cm.

## Checked by

- Every frame of the previews (standing with and without daggers; running ahead, to both sides and backwards): the standing jumps end where they begin, no knee bends backwards, daggers at least 2.6 cm clear of the body standing.
- The previews show one point of the stride each. Slanted ways were not previewed.
- Tests in `leap.rs` and `character_animation.rs`.
