# ADR 0222: A smaller first download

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

**What is shown meanwhile.** Somebody whose body, skin or hair is not in yet is the plain figure (the simple one built in code, all of it in one dark slate so that it does not catch the eye; pets, which have no other body, keep its paint), with their name over it, never bare, nor in the body of whoever stood in that place before. Their own appears in one piece. The player keeps the body they have until a changed one is in; at first entry the loading screen waits for it. A mirror wears its owner's, which is there.

**A match waits for them.** Its loading screen counts the bodies and the effects as it does the map's textures, and the server starts the round when everyone has loaded, or after its own limit of 45 seconds. A file that never comes holds the screen for a minute at most, counted from the last one that did.

## Effects come after the hub

The effects' two pictures (`effects.png` and `sheets.png`) are 250 MB unpacked. Unpacking one takes the page's only thread, which a loading screen hides and a hub does not. So:

- The build cuts them into their 57 layers, `vfx/<name>-NN.rgba`, sent packed (zstd): 19 MB in all, unpacked by the browser on its own threads. The pictures stay the source and are what native builds and the labs read.
- They load when the hub first shows, or with the map of a match or practice, three at a time. Their mips are made in at most 2 ms of a frame while somebody plays.
- An ability cast before all are in works as ever, with its sound, but its painted effect is not drawn. It would be drawn wrong. In a match or practice that cannot happen, for the loading screen waits for them.

## Five masks without a use

`blood-data.png`, `drops-data.png`, `storm-data.png`, `bolts-data.png` and `ice-data.png` in the infusions' folder loaded with the game. A glow without a coat, or with a halo, would draw them; all sixteen infusions have a coat and no halo. They now load only if a glow asks for them. The files are kept.

## Measured

2026-12-29, shipping builds, RTX 3070 Ti, headless Chrome at 1920x1080, nothing cached, a man alone in the hub. "Before" is main with the packed engine of ADR 0217. Seconds from opening the page to the hub on the screen.

| | Before | After |
| --- | --- | --- |
| Requests before the hub shows | 304 to 319 | 238 to 252 |
| Downloaded before the hub shows | 356 MB | 185 MB |
| Downloaded after it | 6 MB | 26 MB |
| WebGPU, local server | 11.6 | 10.3 |
| WebGPU, 50 Mbit/s | 64.8 | 38.2, 39.5 |
| WebGL2, local server | 50 to 67 (3 runs) | 16 to 27 (3 runs) |
| WebGL2, 50 Mbit/s | 111.8 | 45.6, 47.8 |

- The first run in WebGL2 with a new browser profile is far slower, before and after: the driver's shaders are built for the first time, and the page stands still for up to 17 s at a time. The runs above come after one such run. Of three of those, two (one before, one after) lost the connection on the way and ended in practice; the third took 63 s.
- After the hub shows, the longest frame while the effects load was 40 to 57 ms, before 0 to 35 ms.
- A 3v3 at 50 Mbit/s opened straight from a link: the effects and bodies were in before the first tick, in both renderers.
- The quick build is no slower: cutting and packing the layers takes under 0.6 s once cached, and it packs no models.
- Ten men coming in at once before a woman, at 20 Mbit/s: plain figures for some seconds, then all of them themselves.
