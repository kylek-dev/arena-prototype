# ADR 0210: Saved data without a build

Status: proposed (2026-12-28). It changes no rule, protocol or look, and the shipped game has none of it.

## Problem

The client's data files are built into the program (`include_str!`), so moving a weapon on a back by 3 cm in `assets/data/visuals/weapons.toml` compiled the engine again. The infusion lab ([ADR 0206](0206-an-infusion-lab.md)) already took saved looks and shaders without a build, but only in its own page.

## Decision

On Vite's dev server (`npm run dev`) the game takes a saved data file or shader as it is, in the hub and in a match.

- **Two locks keep it out of the shipped game.** The engine's side is compiled only with the Cargo feature `live-data`, which is off by default and which the `web` profile's build must never name. The page's side is a module in `web/dev/`, imported only where `import.meta.env.DEV` is true, so the production build has neither the module nor its requests. Without the feature every reader takes the text built in, as before.
- **One reader for each file.** A `Data` (`crates/arena-client/src/live.rs`) holds the text built in, how it is read and checked, and in a development session the last good one saved. The looks keep their registry, which could already be replaced; their files are taken as one ([ADR 0213](0213-a-file-for-each-subject-of-the-looks.md)).
- **The page starts with the files as they are saved**, not as they were built in. So a file that is only read once needs a reload of the page, not a build.
- **A bad file changes nothing.** It is read and checked whole first. The last good one stays, or on a page load the one built in, and a note in the page's corner says what is wrong and where. A shader is tried and put back at its first fault, with the lab's code (`infusion_lab/reload.rs`), which now serves both.
- **Never the rules.** Combat data, the maps and the hub's plan are the server's too. The dev server names such a file to the page when it is saved ("needs a build of the world server and the engine") and does not send it, and the engine does not know its path. A test holds both to that.

| When it shows | Files |
|---|---|
| At once | `assets/data/visuals/**/*.toml`, `assets/data/weapon_holds.toml`, `assets/lighting.json`, `assets/hub/look.json`, the client's shaders (`.wesl`) but for the three below |
| After a page reload | `assets/data/{ambience,animation,culling,loading,proving,shadows,sounds}.toml`, `assets/hub/{buildings,stations}.json`, `assets/hub/models/models.json`, `assets/arenas/*/scene.json`; of `assets/data/visuals/shared.toml`, `[limits]` and `[fx_assets]` |
| After an engine build | `character_light.wesl`, `weapon_glow/{carving,light}.wesl`, `floor-heights.bin`, `flood-glass.jpg`, `docs/palette.json`, all Rust |
| After a build of the world server and the engine | `assets/data/combat.toml`, `assets/data/classes/*.toml`, `assets/data/maps.json`, `assets/maps/*.json`, `assets/hub/town.json` |

## Limits

- `buildings.json` and `models.json` move what is drawn. What a player bumps into comes from the hub's plan in the rules (`scripts/hub/build_town_plan.py`), which needs a build.
- A new shader binding or a new key in a data file is Rust, and needs a build.
- Each accepted edit leaves the one before it in memory, since something may still point to it. Reload the page after a long session.
- `lighting.json` and `ui-sounds.json` are also imported by the page. If one of them is broken when the page loads, Vite shows its own error and the page does not start.
- Models and textures are served files, not data built in; they never needed an engine build.

## Not done

Reloading combat data on a development world server. It would need the server to replace `CombatData` (a process-wide constant today, read by the rules everywhere), end or restart the matches running on the old numbers, since replays and prediction rest on one hash of the data, and send clients the new data, because they predict with their own copy. That is a change to the rules' foundation, for its own decision.
