# ADR 0140: Hands that hold the weapon, and a captured move on a body that stands like a person

Date: 2026-12-19. Status: accepted by the user in the game, after working it out in a live Blender.

## Context

The captured slash of [ADR 0139](0139-weapon-swings-from-captured-moves.md) was accepted as a film and refused in the game: "contorted and hunched over, arms bent at weird angles, shoulders making a strange triangle, neck looks super long". The user then watched the repair in Blender and named what was left: broken armpits, a frayed shirt edge, a dagger that lies beside the fingers, a right shoulder that folds and a wrist that goes limp after the cut.

Found by measuring:

- The capture leans 45 degrees, and the same turns on our longer collarbones dragged the shoulders 8 cm down.
- The skin under the arm stretched nine times over: its weights changed from arm to chest within a centimetre, and the normal map was clipped there.
- The hand socket is in the middle of the palm, with the handle's centre 15 mm inside the hand. No finger can reach round it.
- After the cut the capture throws the elbow above the shoulder and lets the hand hang from it.

## Decision

- **A stance on top of the capture** (`STANCE`, `homeward` in `scripts/blender/motion_clips.py`): how much of the lean, the shoulders' drop and the head's tilt stays; how far an upper arm goes behind, across, up and about itself; how far a wrist bends, with the forearm taking half of the hand's roll. After the cut the arm goes the shortest way back to its guard. The move, its timing and its feet stay the capture's. Every later captured move passes through the same limits.
- **The shipped bodies are mended, not rebuilt** (`scripts/finished_kit/mend.py`): smoother weights under the arm and round the shoulder, the clipped normals refilled, and a sewn hem painted where her top frayed. Shape, joints and triangles are unchanged. It starts from the weights as first built, kept in the art workspace, so running it again gives the same file.
- **A weapon may have a hold** (`assets/data/weapon_holds.toml`, made by `scripts/finished_kit/weapon_hold.py`): where its grip sits, at the base of the fingers, and the rotation of every finger joint, solved on each body's own skin. The client seats the weapon there and writes the fingers over whatever the clips say while it is drawn (`weapon_hold.rs`), so every gait, cast and swing grips it, without a second set of clips.
- **The hand turns 18 degrees while it holds one.** The shared clips were posed with empty hands, and in the new grip the blades would pass through the legs of a standing fighter. The weapon clips are made for the turned hand, so `motion_clips.py` runs after `weapon_hold.py`.
- A weapon without a hold hangs in the socket as before.

## Not covered

Only the Nightblade's daggers have a hold; the Gladiator's greatsword still lies in the loose fist. A blade still touches a leg for a moment on landing from a jump and in the shared Attack clip. A faint crease stays behind the left arm at the end of the cut.

## Checked by

- `weapon_hold.py`: the gap between each finger and the handle, and at most 3.2 mm of skin pressed in.
- `motion_clips.py`, on every run: both blades against the skinned body, standing and over five gaits; the feet.
- `weapon_hold` tests: both bodies, both hands, every finger; a hand is turned once, not again each frame; a sheathed weapon gives the clip its hand back.
- The user, watching it in Blender and then in the game ("perfect! accepted").

## Amended 2026-12-27

The six casters' weapons have holds too, on both human bodies (`scripts/finished_kit/weapon_hold.py`). A shaft that is square, carved or wrapped is taken as a round bar of the size it has under the hand.
