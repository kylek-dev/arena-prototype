# ADR 0221: A smaller first download

Status: accepted by the user (2026-12-28: "yes, start steps 1 and 2, then test step 3"). Builds on [ADR 0176](0176-compressed-textures.md) and [ADR 0217](0217-the-shipped-builds-settings.md).

## Context

A first visit downloaded about 349 MB of art before the hub showed. At 50 Mbit/s that is a minute.

## Models are sent packed

Caddy packs text on the way, but not `model/gltf-binary`, so the models went out as they are. `scripts/pack-build.mjs` (before: `pack-engine.mjs`) now puts a `.glb.zst` beside every model of the shipping build, zstd at level 19. Caddy sends it as it does the engines and textures.

- **A packed copy of an older model would be sent in place of the new one.** So `build-web.sh` deletes every model and packed model before it writes any; `--check` unpacks each copy in `dist/` and compares; `check-static-assets.py` refuses a shipping build that lacks one and a quick build that has one.
- **The quick build and `ARENA_ASSETS_ONLY=1` pack no models.** The page is on the same machine there. Saved data (ADR 0210) never touches a model.
- `build-web.sh` deletes the models rather than writing into them, because a quick build's `dist/` is hard links to `web/public/`: writing into the file would change the served one as well.
- Packed models are kept by content in `~/.cache/pitborn/gpu-textures/models`, which GitHub already keeps between builds.

## Only the bodies somebody wears

Four bodies (66 MB with their skins and hair) loaded for a hub in which the player stood alone. There were three causes:

- **A frame of the wrong looks.** The engine read the page's looks before it read the server's news. In the frame the hub stood, its first fighters wore the looks of practice's five partners, and each of their bodies was asked for. Now the server's news is read first (`systems.rs`), and a new connection no longer tells the page "practice" before the looks arrive.
- **The practice round behind the launcher page.** It has one opponent, whose body loaded although nobody sees that round. Now only the player's own body loads while no hub, match, practice or Proving Ground is on show, nor behind the character maker. A connection that has yet to say who is there counts as none.
- **Empty places and wooden dummies** wore a look nobody sees. They no longer have a body.

Everyone else's body loads when they come into the hub.

**What is shown meanwhile.** Somebody whose body, skin or hair is not in yet is the plain figure (the simple one built in code that already stood in for a missing model), with their name over it, never bare, nor in the body of whoever stood in that place before. Their own appears in one piece. The player keeps the body they have until a changed one is in; at first entry the loading screen waits for it. A mirror wears its owner's, which is there.

**A match waits for them.** Its loading screen counts the bodies and the effects as it does the map's textures, and the server starts the round when everyone has loaded, or after its own limit of 45 seconds. A file that never comes holds the screen for a minute at most, counted from the last one that did.

## Effects come after the hub

The effects' two pictures (`effects.png` and `sheets.png`) are 250 MB unpacked. Unpacking one takes the page's only thread, which a loading screen hides and a hub does not. So:

- The build cuts them into their 57 layers, `vfx/<name>-NN.rgba`, sent packed (zstd): 19 MB in all, unpacked by the browser on its own threads. The pictures stay the source and are what native builds and the labs read.
- They load when the hub first shows, or with the map of a match or practice, three at a time. Their mips are made in at most 2 ms of a frame while somebody plays.
- An ability cast before all are in works as ever, with its sound, but its painted effect is not drawn. It would be drawn wrong. In a match or practice that cannot happen, for the loading screen waits for them.

## Five masks without a use

`blood-data.png`, `drops-data.png`, `storm-data.png`, `bolts-data.png` and `ice-data.png` in the infusions' folder loaded with the game. A glow without a coat, or with a halo, would draw them; all sixteen infusions have a coat and no halo. They now load only if a glow asks for them. The files are kept.
