# Dagger clips

One library a finished kit, `<kit id>.glb`: the kit's own 65 joints and 25 clips for a fighter with a dagger in each hand, no mesh, about 553 KB each. `scripts/character_kits.py` adds them to the kit's GLB after the casting clips when it prepares the browser's files; the tracked kit GLBs are not changed ([ADR 0138](../../../docs/decisions/0138-a-stance-and-strikes-for-drawn-weapons.md)).

Original keyframe animation, 2026-12-18, written as code with Anthropic Claude Opus 5.5 assistance and solved in Blender 5.3; no motion capture, no generated motion, no outside clip. The stances, the moves between them, the jump and the landings were keyed again the same day after two videos the user showed of how it should feel: looked at for posture, weight and timing, never traced, and not kept here. The skeleton, the legs of the gaits, and the length of the gaits, jump and landing are the kits' (Quaternius, CC0, [provenance](../../README.md)). New motion curves: MIT, [LICENSE.txt](../LICENSE.txt).

```bash
blender -b --factory-startup -P scripts/blender/dagger_clips.py                        # both kits
blender -b --factory-startup -P scripts/blender/dagger_clips.py -- --check --strips DIR   # only look
blender -b --factory-startup -P scripts/blender/dagger_clips.py -- --check --shared       # the shared clips, for comparison
```

Edit the keys in `scripts/blender/dagger_clip_keys.py`, never the GLBs. A changed hold, strike or length of a strike must also change in `SPELL_CLIPS` (`crates/arena-client/src/spell_clips.rs`), and of a move between stances in `stances.rs`; tests compare them. Every run says how near each blade comes to the body. About 225 mm is the nearest it can read, since the blade is measured from 28 cm up: smaller means something else came near.

## The clips

| clips | what |
| --- | --- |
| `Ready`, `Idle`, `Rest` | standing: engaged, weapons out, weapons on the back (2.8 s, 6.4 s, 6.4 s) |
| `To_Ready`, `To_Idle` | one to the other and back, with a step (0.40 s, 0.65 s) |
| `Draw`, `Draw_Ready`, `Stow` | from the back into either, and back (0.80 s, 0.66 s, 0.90 s) |
| `Move_*`, `Strafe_*` | the kits' gaits, with their own spine and arms |
| `Jump_Start`, `Jump`, `Jump_Land`, `Ready_Land` | the jump, and a landing for each armed stance |
| the rest | strikes, all ending in `Ready` |

In a draw a dagger stays where it lies on the back until its hand is on the grip (`takes`), then follows the hand. The same times are in `crates/arena-client/src/stances.rs`, and the pair's place on the back is `BACK_PAIR` in `held_weapon.rs`; a test compares both. What the two bodies hold differently is `BODY` in the keys.

## Where the hands are

The middle of the grip, in metres right, up and forward of the feet, on the male body (the female's are 3% nearer).

| clip | moment | right hand | left hand |
| --- | --- | --- | --- |
| `dagger_right` | strike, 67 ms | 0.01, 1.39, 0.75 | -0.39, 1.11, 0.29 |
| `dagger_left` | strike, 67 ms | 0.39, 1.11, 0.29 | -0.01, 1.39, 0.79 |
| `dagger_both` | strike, 67 ms | -0.03, 1.38, 0.74 | 0.02, 1.25, 0.78 |
| `dagger_finisher` | strike, 67 ms | 0.09, 1.28, 0.83 | -0.54, 1.21, 0.20 |
| `dagger_toss` | strike, 67 ms | 0.10, 1.48, 0.70 | -0.36, 1.13, 0.33 |
| `dagger_reel` | strike, 67 ms | 0.22, 1.48, 0.62 | -0.68, 1.27, -0.22 |
| `dagger_guard` | strike, 67 ms | 0.11, 1.35, 0.51 | -0.09, 1.34, 0.68 |
| `dagger_call` | hold | 0.12, 1.05, 0.35 | -0.12, 1.01, 0.46 |
| | strike, 67 ms | 0.51, 1.20, 0.18 | -0.62, 1.16, 0.32 |
