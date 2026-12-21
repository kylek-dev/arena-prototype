# ADR 0163: Casting and striking over the run, a masked prototype (off)

Date: 2026-12-21. **Status: proposed** (on `overnight/animation-masks`; a prototype that ships switched off, pending the project owner's judgement of the films). Builds on [ADR 0139](0139-weapon-swings-from-captured-moves.md) (the weapon moves' upper clips).

## Context

A moving character that casts or strikes plays a whole-body clip, so its legs stop. The weapon moves already avoid this with authored `_Upper` clips that leave out the hips and legs (`LEGS` in `scripts/blender/motion_clips.py`). The shared cast and strike and the spells' performances have no such clips. Bevy 0.20's `AnimationMask` can hide bones from a graph node instead.

## Decision

- **Data.** `[mask]` in `assets/data/animation.toml` has two keys:
  - `cast_over_gait = false`;
  - `lower_bones`, the bones the gait keeps. These are the same as `LEGS`: root, pelvis, and the thigh, calf, foot and ball bones of each side.

  Native films can override the switch with `ARENA_CAST_OVER_GAIT=1`. The web build never reads that variable.
- **Graph.** When the switch is on, each character file's graph (`animation_masks::graph`, used by `character.rs` in both places that build one) gets a second, masked copy of these clips: Cast, Attack, and the Throw, Heavy and Crush charges and releases. The copies are added after every clip, so the clips' own node indices do not move. As a body spawns, each bone named in `lower_bones` joins mask group 0 in its player's graph, and the copies mask that group out.
- **Playback.** A grounded, moving body whose clip would be one of those plays its gait as the main clip instead. The clip goes on the upper-body layer that the weapon moves already use (`swing_clip::Layer`), through the masked copy (`animation_masks::over_nodes`), at the clip's own speed. `Over` gained a `speed` field for this. It is 1 everywhere else, so nothing else changes.
- **Off by default.** With the switch off, the graph has only its clips (tested) and the controller takes no new path. All 614 client tests pass unchanged.

## Films

Native films, with the switch off (`mask0`) and on (`mask1`):

```
ARENA_CAST_OVER_GAIT=0|1 cargo run --release -p arena-proclab -- --vfx-lab champions-guard --run --camera side --film DIR --size 960x540
ARENA_CAST_OVER_GAIT=0|1 cargo run --release -p arena-proclab -- --vfx-lab rift-bolt --run --camera game --film DIR --size 960x540
```

They are in `overnight-stills/animation-masks/` (local, not in Git). Each film has PNG frames, `strip.png` and `strip.txt`; this machine has no ffmpeg for `scripts/vfx/film_to_mp4.sh`. Each pair was made from identical runs: a second run with the switch off matched the first pixel for pixel.

What the frames show, without judging how it looks:

- **Champion's Guard (an instant cast, the shared `cast` clip), side camera.**
  - Switch off: from the cast (567 ms) to about 867 ms the legs stand still, and the right arm reaches out level.
  - Switch on: the legs keep the run in every frame. The level reach of the right arm is not seen. Instead the sword hand rises, and the blade stands upright at 700–867 ms. That is the cast's arm blended over the run's arm.
- **Rift Bolt (a 1.5 s cast with the throw performance), game camera.** No cast gesture is visible in either film. The runner does not appear to charge or throw while running, presumably because the rules do not allow a timed cast while moving. The two films differ, but only slightly: the following camera moves a little with the body.

## Clips that may look broken when masked (for the owner to judge)

- **The spine.** The authored `_Upper` clips also turn the three spine bones so the chest keeps its direction over the gait. A mask cannot, so a masked clip's spine is its own, blended with the run's. A twist or lean in the cast may fight the run's.
- **The shared `cast` with a weapon in hand.** The reaching arm becomes a raised sword hand in the film above.
- **Charges.** On the main clip a charge is looped over its `hold` by `spell_clips::held`. The layer does not do that, so a masked charge would run past its hold. No film shows one, for the reason above.
- **Strikes (`attack`).** These were not filmed; they are the same mechanism as the cast.

## Checked by

- Tests:
  - the shipped file is valid, off, and names the gait's bones and no spine bone;
  - masked copies follow the clips in order with the gait masked, and the clips' own nodes do not move;
  - only a moving, grounded cast, strike or performance goes over the gait;
  - with the switch off the graph has only its clips.
- The films above. No browser was used. The prototype is not switched on, and nothing here says it looks right.
