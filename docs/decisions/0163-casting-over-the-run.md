# ADR 0163: Casting and striking over the run

Date: 2026-12-21, amended 2026-12-23. **Status: switched on** at the project owner's request ("I want to enable animation masks", 2026-12-23); how it looks in the game is theirs to judge. Builds on [ADR 0139](0139-weapon-swings-from-captured-moves.md) (the weapon moves' upper clips) and [ADR 0173](0173-she-runs-the-way-she-goes.md) (hips that turn the way she goes). The first version was a prototype that shipped switched off; it is described at the end.

## Context

A moving character that casts or strikes plays a whole-body clip, so its legs stop. The weapon moves already avoid this with authored `_Upper` clips that leave out the hips and legs (`LEGS` in `scripts/blender/motion_clips.py`). The shared cast and strike and the spells' performances have no such clips. Bevy 0.20's `AnimationMask` can hide bones from a graph node instead.

What a player saw before, by class:

| who | on the run, a strafe or backwards | in the air |
|---|---|---|
| Gladiator, Sunwarden: weapon blows and striking abilities (`attack`) | the legs stop for 0.67 s and the body slides | no strike seen |
| every class: instant spells (`cast`), and the Gladiator's Millwheel, a channel on the move | the legs stop for 0.33 s (Millwheel: for all of it) | no gesture seen |
| Nightblade's dagger blows | the legs run on (upper clips of their own) | the same |
| Riftcaller's three performances, everyone's timed casts | the rules end a cast that moves, so only the first moments, and a release that a runner leaves | not seen |

The same for the human man, the human woman and both undead; the undead have no performances and play the shared cast.

## Decision

- **Data.** `[mask]` in `assets/data/animation.toml`: `cast_over_gait = true`, **the way back**: `false` gives the behaviour above, with no extra node in any graph. `lower_bones` are the bones the legs' clip keeps (`LEGS` of `scripts/blender/motion_clips.py`). `twist_degrees` and `hips_degrees` are below. Native films override the switch with `ARENA_CAST_OVER_GAIT=0|1`; the web build never reads that.
- **Graph.** Each character file's graph has a second, masked copy of Cast, Attack and the Throw, Heavy and Crush charges and releases, after every clip, so the clips' own nodes do not move.
- **When.** A cast, strike or performance goes to the upper-body layer (`swing_clip::Layer`) when the body moves or is in the air. Once there it stays to its end: a body that stops goes on with its arms and never snaps into the whole clip. One begun standing takes the whole body, and goes over to the layer where it is when the body sets off. Out of a landing it stands in, a body still casts with all of itself.
- **Time.** The controller keeps the gesture's clock (`Gesturing`) and the masked copy is held to it, so a charge loops its hold, a heavy blow holds it, and it neither restarts nor runs on at a change. The rules, the ticks of blows and releases, and the effects are untouched.
- **The chest.** A masked spine is made for the hips of its own clip. The shared cast turns its hips 41 degrees and its chest 50, so on a runner's hips the arm pointed 40 degrees off: that was the raised sword hand of the first films. `waist` now samples the clip's own hips and turns the chest to where the clip has it, for every kit.
- **The waist's limit.** Legs that run left under a chest that aims right would be 130 degrees apart. Beyond `twist_degrees` (60) the hips come round by up to `hips_degrees` (25) while the thighs keep the legs' way; what is left the chest falls short of, and the arms and the head make it up, so the hand and the eyes stay on the target.
- **The jump.** The legs keep the jump, its landing and the fall loop. `leap` lets go of the arms and the chest as far as a gesture has them, and the chest does not nod with a landing while it aims.
- **Blends.** In as fast as the whole clip (0.12 s, a charge 0.16, a release 0.035), what it replaces goes at the same pace; out in 0.18 s, a broken charge in 0.26 s.

Two faults of the prototype would have shown at once: on the man and the undead, whose files have fewer clips, the copies were looked up in the wrong place and nothing would have played; and a gesture restarted whenever the body set off or stopped.

## Measured

`crates/arena-client/src/masked_moves.rs` poses the shipped kits with the game's own systems, without a renderer, at 60 frames a second. Six ways (ahead, back, left, right, ahead and left, back and right), all five moves, woman, man and undead woman (`cargo test -p arena-client --lib -- --ignored --nocapture masked_moves::table`):

| | result |
|---|---|
| feet, shins and thighs against the run alone | the same step; at most 5.1 cm off, where the hips come round (woman); 1.1 cm or less for man and undead; up to 6.9 cm while she lands on a strafe to the left |
| level arms against the same move standing | within 1.1 degrees |
| chest against the same move standing | within 0.5 degrees where the waist allows it; short by up to 50 on her run to the left, 14 back and right |
| chest against hips | 67 degrees at most |
| largest turn of a bone in a frame | strikes and performances: as standing (41 to 80 degrees, in the clips themselves); the cast 14 to 20 against 14 standing and 16 in the run itself |
| daggers to legs and trunk | 4.5 cm or more, and that least is the run's own; 6.7 cm or more through a cast or strike elsewhere (rods for limbs, not the skin) |
| arms while landing on a strafe | up to 9 degrees off for a moment, the hips still turning out of the jump |

Cost: eight nodes more in each file's graph (45 before), and one sampled curve for a body that casts. A frame of one body takes 1.1 ms in the test with the masks off and on; the difference is below the noise (0.05 ms). Measured natively, not in a browser. Far and off-screen bodies are posed as rarely as before (`animation_lod`), and one not posed is not turned twice.

## Films of 2026-12-23

Native films with the switch off and on, of the woman (a cast ahead, back, left and right, one in a jump, and sword blows on a run round an enemy) and the man (a cast ahead). `--go` and `--jump` of the VFX lab were added for them:

```
ARENA_CAST_OVER_GAIT=0|1 cargo run -p arena-proclab -- --vfx-lab seamrend --female --go left --camera front --from 0.4 --to 1.2 --fps 15 --film DIR --size 960x540
ARENA_CAST_OVER_GAIT=0|1 cargo run -p arena-proclab -- --vfx-lab gladiator --fight --female --camera front --from 6.4 --to 8.4 --fps 15 --film DIR --size 960x540
```

Off, the legs plant and the body slides, for about 0.7 s through a sword blow; on, they run through both, and the arm still reaches ahead. In the jump the arm now reaches where it was not seen to cast at all. To the left her trunk is visibly turned away from the reaching arm. The man's blow, the undead and turning on the spot were not filmed.

## Not covered

- The strike itself is the kits' shared punch, also with a sword in the hand: it now runs, it is not a better strike.
- The cast reaches with the left hand, whatever the right one holds, as it does standing.
- Dagger cuts over a strafe keep their full twist (their authored clips do not use the waist's limit).
- No browser was used.

## Tests

- Feet, aim, twist and jerk within bounds for six ways on four kits; setting off, stopping, jumping, landing and a broken charge; daggers clear of the legs.
- A strike goes on where it is over the run and does not snap back; a cast in the air leaves the legs to the jump.
- Masked copies are found whatever clips a kit lacks; the clips' own nodes do not move.

## The prototype of 2026-12-21

### Films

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

### What was expected to look broken

- **The spine.** The authored `_Upper` clips also turn the three spine bones so the chest keeps its direction over the gait. A mask cannot, so a masked clip's spine is its own, blended with the run's. A twist or lean in the cast may fight the run's.
- **The shared `cast` with a weapon in hand.** The reaching arm becomes a raised sword hand in the film above.
- **Charges.** On the main clip a charge is looped over its `hold` by `spell_clips::held`. The layer does not do that, so a masked charge would run past its hold. No film shows one, for the reason above.
- **Strikes (`attack`).** These were not filmed; they are the same mechanism as the cast.

### Checked by

- Tests:
  - the shipped file is valid, off, and names the gait's bones and no spine bone;
  - masked copies follow the clips in order with the gait masked, and the clips' own nodes do not move;
  - only a moving, grounded cast, strike or performance goes over the gait;
  - with the switch off the graph has only its clips.
- The films above. No browser was used. The prototype is not switched on, and nothing here says it looks right.
