# ADR 0206: An infusion lab

Status: accepted for development (2026-12-26). The user asked for it: infusions were hard to judge in small pictures of the game, several to one image. It changes no rule, protocol or look, and no player can reach it.

## Decision

A page for the person tuning infusions ([ADR 0150](0150-weapon-glows.md), [ADR 0196](0196-infusions-of-rough-matter.md)) shows one weapon with its infusion, close up, and nothing else.

- **It is the game's renderer.** The page runs the same WASM the game does. When its page asks (`globalThis.infusionLab`), `run()` builds another, smaller app (`crates/arena-client/src/infusion_lab.rs`): the game's camera, lights, bloom, tone mapping and sky light, `weapon_glow` and the effects, with no match, hub, fighters, HUD or arena. Switching off parts of the full client, as the VFX lab does, would have meant guards in dozens of systems.
- **The page is for development.** `web/dev/infusions.html` is served by Vite's dev server alone and is not in the production build. The code behind it is in the shipped WASM, as the VFX lab's is; nothing in the game's page asks for it.
- **Saved files show without a build.** The dev server (`scripts/infusion-lab-server.mjs`) watches `assets/data/visuals/`, `weapon_glow.wesl`, each infusion's own shaders (`weapon_glow/<id>/*.wesl`, [ADR 0200](0200-each-infusion-its-own-shape.md)), `fx.wesl`, `assets/textures/infusions/` and `assets/vfx/`, and sends what was saved to the page, which hands it to the engine. An edit inside one infusion reads only that infusion; anything else in `assets/data/visuals/` reads the whole file.
- **A bad file changes nothing.** The page shows what is wrong and the last good version stays. A shader is tried on the screen and put back at its first fault, at once or up to a second later, since WebGPU reports late.
- **Versions side by side.** Each version is another checkout with the lab merged in, on its own dev server, in its own frame, all on one camera. So each runs its own Rust, shaders and data, and each reloads by itself.
- **Sliders** for the chosen infusion's numbers edit the text of its section, comments kept. "Copy TOML" gives the section to paste; the page never writes a file.

## Limits

- The motions are made up (`infusion_lab/motion.rs`), not a character's clips. What they keep from the game: a swing is fast enough for a trail and nothing else is.
- Only the models in `assets/weapons/` can be shown: today the greatsword and the dagger. There is no staff model.
- Rust changes need `scripts/build-engine.sh`.
- Infusion pictures are read as PNG here, not as the block-compressed copies the game prefers ([ADR 0176](0176-compressed-textures.md)).
- Each accepted edit leaves the registry before it in memory, as in the VFX lab. The large tables are shared between them, so one edit of an infusion costs little; reload the page after a long session.
