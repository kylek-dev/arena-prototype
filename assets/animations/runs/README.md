# Runs with weapons in the hands

One library a finished kit that has them, `<kit id>.glb`: the kit's joints and four clips, no mesh, about 75 KB ([ADR 0172](../../../docs/decisions/0172-daggers-held-steady-on-the-run.md)). `scripts/character_kits.py` adds them to the kit's GLB for the browser, between the cuts with both hands and the stances. Only the human female has one yet.

| clip                  | what                                                                                                                            |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| `Dagger_Run_Forward`  | the kit's `Move_Forward`, arms pumping less, blades steady                                                                      |
| `Dagger_Run_Backward` | `Move_Backward`, arms hanging, blades low ([ADR 0174](../../../docs/decisions/0174-walking-backwards-is-slow.md))               |
| `Dagger_Run_Left`     | the same of `Strafe_Left`, blades turned with the chest ([ADR 0173](../../../docs/decisions/0173-she-runs-the-way-she-goes.md)) |
| `Dagger_Run_Right`    | the same of `Strafe_Right`                                                                                                      |

Legs, hips, spine and head are the kit's own gaits, with the origin and terms written in [assets/README.md](../../README.md). The arms are computed from theirs (backwards: from the stance `Dagger_Out`) by `scripts/finished_kit/dagger_run.py`, with Anthropic Claude Opus 5.6 assistance, 2026-12-22. MIT.

```bash
python scripts/finished_kit/dagger_run.py             # --check only measures
```
