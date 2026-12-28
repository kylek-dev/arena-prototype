# Casting clips

One library a finished kit, `<kit id>.glb`: the kit's own 65 joints and six clips, no mesh, about 218 KB each. `scripts/character_kits.py` adds them to the kit's GLB when it prepares the browser's files; the tracked kit GLBs are not changed ([ADR 0134](../../../docs/decisions/0134-spell-performances.md)).

Original keyframe animation, 2026-12-17, written as code with Anthropic Claude Opus 5.5 assistance and solved in Blender 5.3; no motion capture, no generated motion, no outside clip. The skeleton and the first pose of Idle, which the clips start and end on, are the kits' (Quaternius, CC0, [provenance](../../README.md)). New motion curves: MIT, [LICENSE.txt](../LICENSE.txt).

```bash
blender -b --factory-startup -P scripts/blender/cast_clips.py                       # both kits
blender -b --factory-startup -P scripts/blender/cast_clips.py -- --check --strips DIR  # only look
```

Edit the keys in `scripts/blender/cast_clip_keys.py`, never the GLBs. A changed hold, strike or length must also change in `SPELL_CLIPS` (`crates/arena-client/src/spell_clips.rs`); a test compares them.

## Where the hands are

The middle of the grip, in metres right, up and forward of the caster's feet, as the game draws the kit. The script prints these on every run.

| clip | moment | right hand | left hand | between | apart |
| --- | --- | --- | --- | --- | --- |
| `cast_throw`, male | hold | 0.50, 1.20, 0.15 | -0.29, 1.03, 0.29 | | |
| | strike, 67 ms | 0.21, 1.45, 0.86 | -0.45, 1.01, 0.10 | | |
| `cast_heavy`, male | hold | 0.38, 1.26, 0.24 | -0.29, 1.08, 0.35 | 0.04, 1.17, 0.29 | 0.70 |
| | strike, 67 ms | 0.15, 1.36, 0.87 | -0.15, 1.36, 0.94 | 0.00, 1.36, 0.90 | 0.31 |
| `cast_crush`, male | hold | 0.35, 1.41, 0.35 | -0.35, 1.38, 0.38 | 0.00, 1.40, 0.37 | 0.69 |
| | strike, 67 ms | 0.00, 1.25, 0.46 | 0.00, 1.25, 0.46 | 0.00, 1.25, 0.46 | 0.01 |
| `cast_throw`, female | hold | 0.48, 1.17, 0.14 | -0.28, 1.00, 0.28 | | |
| | strike, 67 ms | 0.20, 1.41, 0.86 | -0.44, 0.98, 0.10 | | |
| `cast_heavy`, female | hold | 0.36, 1.23, 0.24 | -0.28, 1.05, 0.34 | 0.04, 1.14, 0.29 | 0.68 |
| | strike, 67 ms | 0.15, 1.33, 0.86 | -0.14, 1.33, 0.93 | 0.00, 1.33, 0.90 | 0.29 |
| `cast_crush`, female | hold | 0.33, 1.38, 0.34 | -0.33, 1.35, 0.37 | 0.00, 1.36, 0.36 | 0.67 |
| | strike, 67 ms | 0.00, 1.21, 0.45 | 0.00, 1.21, 0.45 | 0.00, 1.21, 0.45 | 0.00 |

`[body.hands]` in `assets/data/visuals/shared.toml` holds the male kit's points (the throw's right hand, between the hands for the other two): change them with the clips.
