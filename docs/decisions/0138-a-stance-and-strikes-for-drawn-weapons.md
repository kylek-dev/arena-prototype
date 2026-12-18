# ADR 0138: A stance and strikes for drawn weapons

Date: 2026-12-18. **Status: proposed (implemented on `auto/nightblade-animations`; the user has not seen it in the game).**

## Context

The Nightblade holds a dagger in each hand, but stood, ran, jumped and struck in the clips every body shares. The user saw the result in the game: the held blades cut the legs in the idle, the jump and the landing. Measured over every frame on both bodies it was worse: the running blades pass through the face, the shared strike through the shoulders, and the Cast gesture through the right hip. The shared strike is a punch, and a strike on the run froze the legs in it, so the body slid.

The user agreed the list on 2026-12-18: slashes (right, left, both), a heavy finisher, a throw, a spin, a crossed guard, and an armed idle, jump and landing, with the runs and strafes checked too.

## Decision

- **A stance.** `[classes.<id>] stance = "daggers"` in `visuals.toml`. While that class's weapons are in its hands, the body stands, runs, strafes, jumps and lands in clips of its own: the shared clips' legs and timing, with the arms solved again around the blades. Sheathed, or on a body without the library, the shared clips play. Gaits swap at the same step, since each pair has the same length; the idle starts again under a short blend.
- **Eight strikes.** Right, left, both, finisher, toss, reel, guard and the call (a charge and a release), asked by a look's `clip` (`dagger_right` and so on). The first frame is already wound up and the blade lands by 67 ms, because the rules apply an instant blow at once. The cost is that there is little wind-up to read.
- **The call was not on the agreed list.** It replaces the shared Cast gesture for the shadow techniques, because that one drives the right blade through the hip. Shroud the Eyes, the one timed spell, holds its charge.
- **Swings alternate hands.** Every second weapon swing plays the left hand's slash. Only the clip alternates so far; the drawn arc still sweeps one way.
- **Strikes over the legs.** A strike whose body moves or flies plays from the waist up, over the gait or the jump. A standing body lunges with its legs as well. One strike may change from one to the other half way, and keeps its time. This uses a second node for the same clip in the animation graph, with the hips and legs masked out and a weight that drowns the gait above them. The spin takes the legs on the run as well, since it turns the whole body.
- **Data, not mesh.** One library a body in `assets/animations/daggers/` (17 clips, about 367 KB each), added after the casting library when `scripts/character_kits.py` prepares the browser's files. Keys in code, no motion capture, no generated motion, no credits.

## Consequences

- Another armed class needs its own stance and library; `Stance` and `ClipName` are where they go. Nothing is shared between weapons yet.
- Every kit download grows by the library, whichever class is played. It is fetched once per body.
- The clip order in the file is a contract between `character_kits.py` and `Clip::ALL`; tests read both.
- Still missing for the Nightblade: a stealth crouch, a sprint and a blink step (agreed to wait).

## Checked by

- `scripts/blender/dagger_clips.py --check`: casts rays along both blades against the skinned body on every frame of every clip, and every strike laid over each gait and the jump at three phases; also planted feet. It exits with an error, and writes nothing, when a blade cuts. All clear on both bodies.
- `tests/unit/test_casting_clips.py`: names, order, size, the skeleton, that strikes end in the stance, that the call's hold closes, and that the gaits keep the kits' own legs.
- `armed_clips`, `spell_clips` and `character_animation` unit tests: the table's times match the shipped files, strikes hand over between whole body and waist up, and the stance follows the sheathed state, the class and the kit.
- Films in the VFX lab. Nobody has judged it in the browser.
