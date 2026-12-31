# Project agent skills

Third-party Bevy 0.20 skills copied unchanged from [chrisgliddon/bevy-skills](https://github.com/chrisgliddon/bevy-skills) at commit `475ed421de043b0a8c1d248243f1e937962dfd02` (2026-11-03), under the MIT license in [BEVY-SKILLS-LICENSE](BEVY-SKILLS-LICENSE). Installed 2026-11-14 at the user's request.

Installed: `bevy` (router), `bevy-core-concepts`, `bevy-ecs-components`, `bevy-ecs-queries`, `bevy-ecs-systems`, `bevy-pbr-materials`, `bevy-assets`, `bevy-animation`, `bevy-rendering`, `bevy-wasm-webgpu`, `bevy-cargo-features`, `bevy-testing`, `bevy-cameras`, `bevy-diagnostics-profiling` and `bevy-migration-0-19-to-0-20`.

Not installed, as they don't fit this project: voxel, physics (Rapier; the rules live in `arena-sim`), Bevy UI and accessibility (the HUD is React), input actions (browser input bridge), localization, audio, save/load, capture, porting, `bevy-vfx` (adds third-party particle crates), older migrations and `similarity-rs`. The router skill lists these, but they are absent here.

[AGENTS.md](../../AGENTS.md) and the pinned Bevy 0.20.1 sources take precedence over these skills. To update, re-copy the chosen folders from a newer commit, review the diff and record the new commit above.

## Project-authored skills

`procedural-buildings`: how the hub's procedural buildings are made (`scripts/hub/build_procedural_building.py`, [ADR 0076](../../docs/decisions/0076-procedural-black-stone-hall-pilot.md)). Written 2026-12-07 at the user's request, after they approved the Black Stone Hall. Keep it in step with the script.

`spell-vfx` and `spell-sounds`: how a class's spell effects ([ADR 0130](../../docs/decisions/0130-spell-vfx-v2.md), [0132](../../docs/decisions/0132-cinematic-spell-vfx.md)) and spell sounds ([ADR 0135](../../docs/decisions/0135-game-audio.md)) are made, so that a whole class can be done without the user choosing each one. Written 2026-12-18 at the user's request, after they passed the Riftcaller's whole kit; the Nightblade is their first use. Keep them in step with `scripts/vfx/` and `scripts/audio/`, and add each new verdict of the user to `spell-vfx/references/taste.md` and `scripts/audio/taste.json`.

`combat-animation`: how a character's strikes are timed, posed, checked and shown to the user ([ADR 0144](../../docs/decisions/0144-a-slash-with-weight.md)), with every fault they named and its cure. Written 2026-12-20 at the user's request, after they accepted the female Nightblade's slash; from that work and from principles seen in public showcase films, none of whose motion is used. Keep it in step with `scripts/blender/motion_clips.py` and `power_slash.py`, and add each new verdict to its `references/taste.md`.

`pvp-spell-sfx`: the user's own skill for layered spell sounds, added 2026-12-31; its SKILL.md is theirs, do not edit it. The three scripts it names, and a note on where the game differs, were written the same day in its `scripts/` folder from `scripts/audio/compose_sounds.py`. Tests: `tests/unit/test_pvp_spell_sfx.py`.
