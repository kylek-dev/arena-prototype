# ADR 0068: The hub's buildings, built from code

Date: 2026-12-05. **Status: superseded in part by [ADR 0070](0070-meshy-buildings-by-default.md)** (the hub no longer places code-built buildings; the generator stays), at the user's request to finish dressing the hub with the rest of the buildings, phase 2 of the [hub plan](0063-dressed-hub-town-square.md). Asked whether to build them with Meshy, as the plan first said, or from code like the walls, the user chose code first.

Builds on [ADR 0066](0066-procedural-scenery.md) (procedural scenery described as data), [ADR 0065](0065-shadows-and-sky-light.md) (lighting) and [ADR 0042](0042-closed-color-palette.md) (colours).

## Context

Phase 2 of the hub plan places a tavern and a guildhall with a bell tower on the west side of the square, a market row (armorer, two shops, a townhouse) on the east, and townhouses either side of the town gate. ADR 0066 left one `house` generator, a cottage with its door and window at fixed places, used by the look-development lab.

## Decision

- **One building generator, five trades.** `crates/arena-client/src/scenery/buildings.rs` builds a stone ground floor and one to three jettied timber-framed floors, then a gabled roof either along the front or with its gable to the street. A building's trade decides its proportions, its ground-floor openings (laid out in equal slots across the front) and its fittings:
  - **tavern**: a double door, windows either side, a hanging sign on an iron bracket with a gilt tankard on a red board, barrels at the door, two chimneys and dormers;
  - **guildhall**: an arcade of round arches, the middle one with a door, blue banners on the hall floor, dormers;
  - **shop**: a counter under a striped awning with goods on it, the gable to the street with a small window in it;
  - **armorer**: a forge behind a wide arch, glowing coals, shields with crossed spears on the wall, an anvil at the door, a tall forge chimney;
  - **townhouse**: gable to the street, window boxes with flowers under the first-floor windows.
- **A square bell tower** (`belfry`): coursed stone with corner stones, a clock face, a belfry open on four sides with a bell inside, corbels and a slate spire. With the arena gate, it is the square's second landmark.
- **Plaster washes** (`sand`, `ochre`, `rose`, `sky`, `leaf`) tint the plaster from palette swatches, so neighbours differ. A side that stands against a neighbour (`shared`) is built as one plain panel.
- **A glowing surface** (`Glow`, emissive ember from the palette) for the forge's coals.
- **The hub's layout** (`assets/hub/scenery.json`): the west and east city walls give way to the buildings, whose ground floors stand on a line 2.4 m outside the walkable square so signs, awnings and jetties stay outside it too. The east–west avenue continues between them into an alley on each side, closed by a wall; the paving runs on into the alleys. On the south side four townhouses replace the walls either side of the town gate. Short walls join the buildings to the corner towers.
- **No rules change.** Every piece's footprint, now including how far its fittings reach, stays outside the walkable square (the existing hub test), so `plaza_digest`, prediction, camera obstacles and the server are untouched.
- **Native look development**: offscreen stills read another scenery file from `ARENA_SCENERY` (native builds only, never the web build), so a layout can be tried without recompiling.

## Consequences

- The hub's scenery grows from about 206k to about 391k triangles, still one mesh per surface (twelve meshes). The hub scenery test's budget rises from 260k to 420k. Most of the new geometry is modelled stones and beams; beams laid against plaster no longer build their hidden backs, and leaded window bars have no bevel. Frame time on a real GPU, in both the WebGPU and WebGL2 builds, is for the browser review.
- The cottage in the look-development lab is now built by the same generator, so it looks a little different (its frame is the same; seeds fall differently).
- The palette test now reads source files in subfolders too (`scenery/`, `network/`).
- The tavern's sign has an emblem and no lettering; a name can come later.
- The Meshy wall GLBs still ship, as before.

## Comparison with Meshy (2026-12-05, later)

The user then asked to see Meshy versions to compare, starting with the tavern made both ways from one Gemini concept: Meshy smart topology t2.5 with meshy-7 textures (17k triangles, made through the API) and Meshy 7.5 with Add Low-Poly (58k triangles with a baked normal map, made by the user in the Meshy app). Both are built by `scripts/hub/build_hub_models.py` as `tavern-t25` and `tavern-m75`. Neither is shown unless asked for: `?meshy=<id>` on the page (or `ARENA_MESHY` for native stills) drops the code-built tavern and puts the model in its place, set 0.8 m back so its sign stays outside the walkable square. Only placed models are loaded. Up close the user found both Meshy taverns blurred, jagged and broken (torn barrels, bent windows). Renders of the full 7.5 mesh (1.43M triangles, 4K colour) showed none of that: the breakage came from Meshy's Add Low-Poly remesh, and the blur from the 2K colour texture. `tavern-m75` is now that full mesh reduced to 150k triangles by edge collapse, with its 4K colour texture: 22 MB to download and, as uncompressed textures, about 110 MB of GPU memory. Which way the remaining buildings go waits on the user's comparison in the browser. On 2026-12-06 the user made a bell tower in Meshy in the stylised direction and saved it as a `.blend`; it is built as `bell-tower` (the build script now opens `.blend` sources too), fitted to the code-built tower's 26.2 m and set 0.75 m toward the alley so its 8.1 m timber storey clears the guildhall, and stands in for the scenery's bell tower with `?meshy=bell-tower`.

## Verification

Observed locally on 2026-12-05: `cargo test -p arena-client --lib` passes (including new tests that buildings and bell towers read from a file with their defaults, a bad building says why, every trade stays inside its footprint facing any way and with or without shared sides, and a plan's height matches what it builds; the existing tests that every hub piece stands outside the walkable square and fits the triangle budget). Offscreen stills of the hub from the native client (Mesa llvmpipe) were compared by eye from the square, the alleys and close to each building. `./scripts/check.sh` (with the PostgreSQL account tests), WASM Clippy for the WebGL2 and WebGPU builds with warnings denied, and `./scripts/build-web.sh` passed.

Not observed: any browser, frame rate on a GPU, start-up time of the mesh build in WebAssembly.

Human review must check, in the hub, at combat distance and close up: that the buildings belong with the walls, colosseum and arena gate in colour and scale; flicker where pieces meet (buildings and the bell tower, buildings and walls, the south houses and the town gate); the views down both alleys and between the south houses and the gate (no outside showing through); the awnings, sign, shields and forge glow; that the camera never enters a building and nothing that looks solid can be walked into; loading time and frame time against the previous build.
