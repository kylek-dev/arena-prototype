# Cuts with both hands in turn

One library a finished kit that has them, `<kit id>.glb`: the kit's joints and six clips, no mesh, about 120 KB ([ADR 0143](../../../docs/decisions/0143-both-hands-and-a-shoulder-that-holds.md)). `scripts/character_kits.py` adds them to the kit's GLB for the browser, between the weapon moves and the stances. Only the human female has one yet.

| clip                   | what                                                                                  |
| ---------------------- | ------------------------------------------------------------------------------------- |
| `Dagger_Pair_Right`    | out of the left cut, the right one, and on into the left one's wind-up                |
| `Dagger_Pair_Left`     | out of the right cut, the left one from the side, and on into the right one's wind-up |
| `Dagger_Slash_Left`    | the left cut as the last one: home to the guard                                       |
| the same with `_Upper` | from the waist up, over a gait or a jump                                              |

Each lasts 1.0 s, then 0.12 s more of where it goes; the blow is at 0.367 s, and the ways part at 0.6 s. The same times are in `crates/arena-client/src/swing_clip.rs`.

## Where it comes from

The right cut and the body work under both are the female's slash of [weapons](../weapons/README.md): **Meshy's** preset 202, with the origin, rights and limits written there. The left arm's cut, the steps and the ways between were posed as code with the user's corrections in Blender, 2026-12-20, with Anthropic Claude Opus 5.5 assistance: `scripts/blender/dagger_pair.py`, run by `scripts/blender/motion_clips.py`.
