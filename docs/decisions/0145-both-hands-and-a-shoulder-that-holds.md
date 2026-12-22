# ADR 0145: Both hands in turn, and a shoulder that holds its shape

Date: 2026-12-20. Status: both accepted by the user in Blender; pending their look at them in the game. Female human only.

## Context

The Nightblade carries two daggers and struck with one. The user asked for a left-hand attack "from a different angle", not the mirror image of the right. Its first version had a ruined shoulder at the blow, and they asked whether the rig or its weights were at fault.

They were, in part. The pose swung the arm 110 to 125 degrees across the chest. And the skin between chest and arm hung on two joints alone, the collarbone's side and the arm's: averaged, two joints turned far apart collapse. Measured round the joint, the skin lost 57% of its volume at the blow, and 35% in the stop of the accepted right cut.

## Decision

- **A helper joint in each shoulder.** `shoulder_l` and `shoulder_r` lie where the upper arms do, under the collarbones, and take half of the arm's turn; the skin that chest and arm share hangs mostly on them (`scripts/finished_kit/shoulders.py`). With a better pose (about 85 degrees) the loss at the blow is 16%, in the right cut's stop 9%.
- **The game moves them, not the clips** (`crates/arena-client/src/shoulders.rs`), from the arm as this frame's blend has it. So every clip, old and new, profits, and none had to be changed: no joint changed its name, number, place or rest pose.
- **No other skeleton.** An automatic rigger's would have broken every clip, hold and piece of gear, and two joints at the shoulder would still have been two.
- **A cut from the side for the left hand** (`scripts/blender/dagger_pair.py`), on the body work of [ADR 0144](0144-a-slash-with-weight.md). While blow follows blow there is no guard between them: each cut goes out of its stop into the other hand's hold. The way parts 0.6 s into a move: if another blow is due it leads on, else it goes home to the guard.
- **Right first, then in turn.** A spell, or a pause, begins with the right again. The wake follows the hand that cuts. No rule changes: one swing a second, the same damage and sounds; which hand it was is presentation, and each client shows it for itself.
- **Moves over a gait share the arms.** When one takes over from another, their weights together leave the gait only what is left; before, the run showed through for a few frames.

## Consequences

- A kit may have 67 joints. Gear that covers a shoulder needs the same two helpers and the same hand-over of weights, or it will part from the skin there.
- Opened in Blender, the helpers stay at rest until something turns them; a Copy Rotation of the upper arm, local, at one half, does what the game does.
- A kit has the pair and the stances or neither: the game finds clips by their place.

## Not covered

The male, until the user says so: no helpers, no left hand. Forearms, hips and knees may want helpers too; not measured. A small crease on top of the right shoulder at the height of the right wind-up remains.

## Checked by

- The shipped poses against the accepted ones: no difference in 60 frames. The clips that existed: unchanged to the byte.
- Blades clear of her own body by 95 mm or more, standing and over every gait.
- Tests: hands alternate and the last cut goes home; a body without the pair uses its right; one cut ends where the other begins; the running arms never fall back to the gait between two; a helper takes half of its own arm's turn.
- A film of real swings at an enemy, standing and running round it.
