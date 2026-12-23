# Stances

One library a kit that has them, `<kit id>.glb`: the kit's own 65 joints, its two weapon sockets, three nodes of its face, and eleven clips, no mesh. Only the human female has one so far. `scripts/character_kits.py` adds it to the kit's GLB for the browser, after the weapon moves ([ADR 0143](../../../docs/decisions/0143-the-accepted-stances-and-a-face-that-moves.md)).

| clip | what | length | right, left dagger changes between hand and back |
| --- | --- | --- | --- |
| `Dagger_Away` | at rest, the daggers on the back | 16 s loop | |
| `Dagger_Out` | relaxed, the daggers in the hands; flips one now and then | 16 s loop | |
| `Dagger_Ready` | engaged with an enemy | 9.6 s loop | |
| `Dagger_To_Ready` | `Out` to `Ready` | 0.46 s | |
| `Dagger_To_Out` | `Ready` to `Out` | 0.70 s | |
| `Dagger_Draw` | `Away` to `Out` | 0.80 s | 0.30, 0.34 s |
| `Dagger_Draw_Ready` | `Away` to `Ready` | 0.66 s | 0.22, 0.26 s |
| `Dagger_Stow` | `Out` to `Away` | 0.90 s | 0.5625, 0.5175 s |

`Dagger_Draw`, `Dagger_Draw_Ready` and `Dagger_Stow` come again from the waist up (`_Upper`), for a body that runs.

Since 2026-12-22 she stands evenly on both feet in `Away` and `Out`, and the moves begin and end so: `scripts/blender/even_stand.py` takes the shift from leg to leg out of the accepted poses ([ADR 0178](../../../docs/decisions/0178-even-feet-and-a-slimmer-body.md)).

Original motion, made as code with Anthropic Claude Opus 5.5 assistance and with the user in a live Blender, 2026-12-19. MIT. The skeleton and the Idle pose they start from are Quaternius', CC0. The accepted poses (`poses-female.npz`), and the scripts and settings that made them, are kept outside the repository with the art sources.

```bash
blender -b --factory-startup -P scripts/blender/stance_clips.py
```

Changed times must also change in `DAGGERS` (`crates/arena-client/src/stances.rs`), which a test compares.
