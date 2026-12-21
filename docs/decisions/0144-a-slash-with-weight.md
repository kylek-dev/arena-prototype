# ADR 0144: A slash with weight, and a blade that leaves a wake

Date: 2026-12-20. Status: the movement accepted by the user in Blender; the whole pending their look at it in the game. Female human only.

## Context

In the game the captured slash of [ADR 0139](0139-weapon-swings-from-captured-moves.md) read as a flat pat, and her hip stood out. The user asked for power: fast, strong, with presence. A swing has that from its body (a wind-up, a step, a drop of the weight, a dead stop) and from what the screen does when it lands.

## Decision

- **Another captured move for the female**: Meshy's preset 202, "Weapon Combo 1", its overhead cut. `scripts/blender/power_slash.py` fits it, worked out with the user in a live Blender: guard, wind-up, drive, stop. `MOVES` in `motion_clips.py` is keyed by body; the male's clip is unchanged to the byte. Length (1.0 s) and blow (0.367 s) are those of before, so no rule changes.
- **The hip was skin, not pose.** The shorts' weights went from pelvis to thigh within a vertex or two. `scripts/finished_kit/hips.py` evens them on the installed kit, below the waistband.
- **The wake follows the blade.** `[fx.*]` looks have a new moment, `wake`: ribbon emitters along the path the drawn weapon's edge really took (`spell_vfx/blades.rs` samples it, `fx/wake.rs` rounds it). So it fits any body, gait and turn, and cannot drift from the clip. It replaces the arc drawn beside her. It is sampled only while the clip cuts (`SwingClip.cut`) and not for a unit hidden from the viewer.
- **The blow holds.** Both bodies stop for `hit_pause_ms` (60). The struck one stops at once; the one that strikes, when its blade has arrived: without a wind-up the blow lands 67 ms before the blade does, and it would have frozen short of the cut. Only drawing stops; rules, movement and timing do not.
- **The kick is the player's own.** A weapon blow shakes the view only of the one who struck it, never for others' blows or a spectator. It obeys the existing shake setting.

## Not covered

The male, until the user says so. A left-hand attack. The stances' hips on the run.

## Checked by

- The shipped poses against the accepted ones: 30 frames, largest difference 1.5e-7. Blades clear of her own body by 23 mm or more standing and over every gait.
- Tests: who stops, when and for how long; whose view shakes; the wake lies on the blade's path, is round between samples and the same at any frame rate; the cut lies round the blow.
- Films of real swings at an enemy, first standing, then running round it: `cargo run -p arena-proclab -- --vfx-lab nightblade --fight --female --film DIR`.
