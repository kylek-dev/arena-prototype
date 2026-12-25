# ADR 0173: She runs the way she goes

Date: 2026-12-22. Status: the strafe accepted by the user in Blender; it and the ways between pending their look in the game. Female human only.

## Context

The strafe was a side shuffle, which the user found unrealistic. They wanted "the same as the forward run but the head/upper body facing forward and the legs running to left or right", then the chest turned a little with the legs and the head straight.

They also saw in the game that running ahead and to a side at once played the strafe straight to the side, and the body slid over the angle between.

## Decision

- **Both strafes are the run ahead with its legs turned** (`scripts/finished_kit/side_run.py`, in place in the kit): legs 90 degrees, hips 70, chest 36, head 0. Same stride, same footfalls. With daggers in the hands the blades are steady as in [ADR 0172](0172-daggers-held-steady-on-the-run.md) and turn with the chest (`Dagger_Run_Left`, `Dagger_Run_Right`).
- **The hips turn to the way the body really goes** (`crates/arena-client/src/waist.rs`), over whatever gait plays: the difference between the clips' way, as they blend, and hers. The chest follows by two fifths, the head stays ahead. A spring brings them round in about a quarter of a second, so nothing jumps between ahead, slanted, side and stop.
- **Back and to a side she runs backwards at a slant**, no longer to the side: hips cannot turn 135 degrees. Within about 27 degrees of the side it is still the strafe.
- **Under a cut or a draw the waist takes the hips' turn back**: those moves are made for hips that face ahead, and would strike 70 degrees off.
- **Longer blends** into and out of a strafe: 0.22 s, 0.28 s from side to side, 0.13 s into a jump (0.12 and 0.045 s before).

- **Sliding along a wall is no turn** (added 2026-12-24, the user's request). The player's own body takes its way from the keys and only its speed from how it moves, so running into a wall or an object at a slant keeps the run ahead. Other players' keys are not sent to a client: their bodies still turn to the way they slide.

## Consequences

This holds for a kit with every clip library (`Controller::stands`). The male and the undead keep the shuffle, and slide at a slant as before. Order: `side_run.py`, then `dagger_run.py`.

Presentation only: speed, position and facing are the rules' as before.

## Not covered

Slants in the air. Casts, which stop the legs.

## Checked by

- The shipped strafes against the accepted ones: 0.3 mm.
- Daggers 8.8 cm or more clear of her body on a strafe, measured between vertices.
- Tests: the legs' way for ten directions; the spring at 30, 60 and 120 frames a second; hips, chest and head at a slant, with and without a cut over it, also under a root that lies on its back; a body not posed this frame is not turned twice.
- Not filmed.
