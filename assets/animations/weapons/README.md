# Weapon moves

One library a finished kit, `<kit id>.glb`: the kit's own 65 joints and two clips, no mesh, about 50 KB each. `scripts/character_kits.py` adds them to the kit's GLB for the browser, after the casting clips ([ADR 0139](../../../docs/decisions/0139-weapon-swings-from-captured-moves.md)).

| clip | what | length | blow |
| --- | --- | --- | --- |
| `Dagger_Slash_Right` | the right dagger: across, with a lunge (male); down from overhead, with a step and a dead stop (female) | 1.0 s, then 0.12 s of the stance | 0.367 s |
| `Dagger_Slash_Right_Upper` | the same from the waist up, over a gait or a jump | the same | the same |

## Where it comes from

**The female's** (2026-12-20, [ADR 0142](../../../docs/decisions/0142-a-slash-with-weight.md)) is **Meshy's** preset 202, "Weapon Combo 1", of its animation library (animation `01a291ca-ac0c-74dc-8ef3-54705cd61c56`), on the same rig and plan as the male's below; its overhead cut, driven harder by `scripts/blender/power_slash.py` as worked out with the user. What is said below of rights holds for it too.

**The male's** is **Meshy's** preset 219, "Right-hand Sword Slash", put on this project's human female (itself made with Meshy) on the user's paid plan, 2026-12-18 (remesh `01a28c6b-1a14-7747-848c-a54b0edc1ef3`, rig `01a28c6b-762c-7396-a743-1850b86288a4`, animation `01a28c6b-f130-750c-87cd-37a198f2411a`). The user chose it and decided to publish it here.

It is **not** original motion and **not** under this repository's MIT licence. Meshy's terms of 2026-12-04 say a paid plan owns its output (3.2) and license its "Service Assets", animations among them, for use in that output (3.1); they do not say outright whether a library move may stand as a file of its own. Take these files as part of this game, not as a motion pack. The skeleton and the rest pose are Quaternius', CC0.

Fitting, posture ([ADR 0140](../../../docs/decisions/0140-hands-that-hold-the-weapon.md)), retiming and the waist-up half: `scripts/blender/motion_clips.py`, written with Anthropic Claude Opus 5.5 assistance. The downloads are kept outside the repository.

```bash
blender -b --factory-startup -P scripts/blender/motion_clips.py             # both kits
blender -b --factory-startup -P scripts/blender/motion_clips.py -- --check  # only measure
```

The hands in these clips are posed for the hold of `assets/data/weapon_holds.toml`, which the game puts on over them: run this again after `scripts/finished_kit/weapon_hold.py`. Changed times must also change in `SWING_CLIPS` (`crates/arena-client/src/swing_clip.rs`).
