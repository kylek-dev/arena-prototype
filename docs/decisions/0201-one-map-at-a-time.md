# ADR 0201: One arena map in memory at a time, and a match that waits for it

Date: 2026-12-25. Status: accepted in principle at the user's request 2026-12-25 (they approved the plan); built, the result pending the user's review. Protocol version 59; rules version unchanged. Amends ADRs [0037](0037-map-files-and-browser-map-editor.md), [0039](0039-render-warmup-behind-loading-screen.md), [0044](0044-authoritative-match-server.md) and [0061](0061-pre-round-countdown.md).

## Context

Ten arenas are planned. The client loaded the only one, the Colosseum, at start and kept it for good, under the hub too; every further map would have added to the download and to the graphics card's memory for everybody. The user: only the map you go into is loaded. A map that loads on entering a match also has to load before the fight, and the server started a match as soon as everyone was connected.

## Decision

- **A table of maps.** `assets/data/maps.json` lists each map and whether players can get it (`queue`). The files are built into both programs, and `Welcome.map` names one by its hash. The client no longer assumes the Colosseum. A match on a map it does not have ends as `VersionMismatch`.
- **A map's things are one package** (`map_package.rs`): the venue's entities, materials and textures, its props and the day sky. It is loaded for a match, for practice and behind the character maker, and freed for the hub, the launcher and another map. The next one is loaded only when the last has left the graphics card. Characters, spells and the hub belong to nobody's package.
- **Textures are destroyed, not dropped.** In wgpu's WebGPU backend dropping a texture frees nothing until the browser collects garbage. The render world keeps the package's textures by name and destroys them four frames after their last use, four a frame. Nothing off that list is ever destroyed. Meshes return to Bevy's shared buffers, which are used again but seldom shrink. Compiled shaders stay, so a second visit is quicker.
- **The hub stays in memory during a match.** Returning to it is the common case, and it costs a moment instead of a loading screen. A page reloaded into a match loads the town only on returning.
- **A loading screen for the map** (`ArenaCover`): its name, who has loaded, one bar. The page's own start is shorter, since there is no arena behind it to prepare.
- **Nobody starts blind.** A client says `Loaded` when the map is on its screen, and the match starts when every seat has said so. It waits at most 45 s from when it was made (`arena-world --load-seconds`), then starts for everyone who has joined. Someone who never joins still ends it after 60 s, as before. The word decides only when the match starts: a false one harms nobody but its sender, and what is solid stays the server's.
- **A failed file does not lock anyone out.** A texture that cannot be loaded counts as done and its surface keeps its plain colour. When nothing arrives for 60 s, or the preparation takes over 15 s, the map is shown as it is.

## Measured

Chrome on an M3 Pro, page and server on the same machine, 2026-12-25. Textures and buffers as the page created and destroyed them; the server sent every file uncompressed and uncached.

| | WebGPU before | WebGPU after | WebGL2 before | WebGL2 after |
| --- | --- | --- | --- | --- |
| Download until the hub shows | 537.6 MB | 531.9 MB | 539.8 MB | 534.2 MB |
| Time until the hub shows (5 runs) | 6.5–7.0 s | 5.4–5.8 s | 8.8–9.4 s | 7.7–8.2 s, and 12.3 s in the very first run |
| Textures in memory, hub | 749 MB | 716 MB | 718 MB | 686 MB |
| The same in a match | 748–756 MB | 748–756 MB | 718 MB | 718–725 MB |
| The same, back in the hub (once, twice) | 756, 756 MB | 723, 723 MB | 725, 725 MB | 693, 693 MB |
| Of these the map's, back in the hub | – | 0 | – | 0 |
| Hub to match, first visit (2 runs) | 0.1 s | 1.5 s | 0.2 s | 1.7–2.0 s |
| Hub to match, second visit (2 runs) | 0.1 s | 1.2 s | 0.1 s | 1.2 s |

The 12.3 s was the first WebGL2 page of the day on that machine; a cold shader cache is the likely cause, not checked.

Pictures of the same match before and after differ in 0.3% of the pixels, against 0.2% between two matches of the old build.

The saving is small today, because the Colosseum is small: its textures are 32 MB of about 750. What matters is that it stays so with ten maps. The price is a loading screen of one to two seconds on this machine where there was none; a slow connection has 6 MB more to wait for at that point.

## Consequences

- Client and servers must be deployed together (protocol 59).
- Bots say `Loaded` at once.
- Not built yet, from the same plan: a package file per map with its own art, sky, light and weather, names with a hash so that a browser may keep them, fetching the map while the queue pops, and a size budget checked in the build. They come with the first map that has art of its own. The queue stayed on the Colosseum until a second map was open to players: since 2026-12-27 it draws among the open maps ([ADR 0203](0203-drowned-cathedral-layout.md)).
