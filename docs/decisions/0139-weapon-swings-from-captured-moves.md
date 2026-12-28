# ADR 0139: Weapon swings from captured moves, wound up before the blow

Date: 2026-12-18. Status: accepted by the user as a film ("looks good"), refused in the game for its posture; amended by [ADR 0140](0140-hands-that-hold-the-weapon.md) and accepted there, 2026-12-19.

## Context

Movement keyed by script was rejected ([ADR 0138](0138-a-stance-and-strikes-for-drawn-weapons.md)). The user did not want to buy packs or film themselves, and chose one of nine previews from Meshy's animation library, "Right-hand Sword Slash". It is a 1.5 s lunge whose cut lands half a second in. An auto attack lands the moment the rules say so ([ADR 0099](0099-melee-auto-attacks.md)), so started on the blow it would cut long after the damage and the sound.

## Decision

- **Moves are fitted, not authored.** `scripts/blender/motion_clips.py` turns our bones as the source's turn from their bind pose, on each finished body, and keeps the fist closed on the grip. The only changes to the movement: the way back to the stance runs quicker (the cut itself at its captured speed), the last fifth comes home to the first pose exactly, and the elbow opens for a moment where the blade would graze the body (not needed since ADR 0140, which also sets the posture).
- **The wind-up comes before the blow.** A weapon's blows are evenly spaced, so after one the next is known. The client starts the move 0.37 s ahead, and the cut lands with the damage and the hit sound. A wind-up is a guess: when the enemy steps out of reach, or a control or a cast stops the swing, the body leaves it. The first blow of a fight cannot be foreseen and starts just before its cut. Rules, server and wire are unchanged.
- **One move lasts one swing** (1.0 s) and ends in the stance it began in, so a fighter standing in melee flows from one into the next.
- **On the run and in the air** the upper body plays the cut and the legs go on. That is a second clip without curves for the hips and legs, the chest turning over the whole spine.
- **Spells come first.** A spell's strike or cast is seen to its last quarter second before a swing takes the body again.
- A look asks for a move by its `clip` (`dagger_slash`, on `nightblade-blades`). A character file without these clips plays the shared strike.

## Not covered

One right-hand move for every swing. The stance between fights, the gaits with daggers in hand and the spells' strikes are still the shared clips, with the fault that the blades pass through the body in places.

## Checked by

- `motion_clips.py`, on every run: both blades against the skinned body, standing and over five gaits; the feet; where the hand is at the blow.
- `swing_clip` tests: over ten seconds of the real rules at three frame rates the cut is within 40 ms of each blow, without a gap between moves; nothing is wound up with no blow to come.
- `test_casting_clips.py`: the move closes, and its upper half moves no leg.
- None of this says whether it looks human. The user judges that, moving.

## Amended 2026-12-20: the Nightblade's strikes swing the daggers

"Can you replace the punch animation with starting a new auto attack swing when a melee spell on nightblade is pressed (or throws)": Twinfang Cut, Quiet Severance, Hiltfall, Dusk Verdict, Hollow Rend, Twilight Reel, Severed Word, Crescent Toss and Pinned Shadows ask for `dagger_slash` in `assets/data/visuals/` instead of the kits' `attack` (an unarmed punch). A look that asks for a weapon move starts it as a blow (`swing_clip::Swinging`), so the strike starts a dagger cut of its own, and a wind-up already under way lands with it. A body without the dagger moves still plays the shared Attack clip.
