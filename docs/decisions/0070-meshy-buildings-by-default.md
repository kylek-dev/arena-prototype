# ADR 0070: Meshy buildings by default, in lots

Date: 2026-12-06. **Status: superseded in part by [ADR 0071](0071-clear-the-hub-for-new-art.md)** (the tavern, bell tower, guildhall, lots and walls are gone; placing Meshy buildings from `buildings.json` stays). Supersedes the hub's use of code-built buildings from [ADR 0068](0068-hub-buildings.md); the scenery generator itself stays ([ADR 0066](0066-procedural-scenery.md)).

## Context

The user compared the code-built buildings with Meshy models in place (`?meshy=`, ADR 0068) and asked to "remove the code based assets, and use meshy ones by default, then lets get ready to mass produce via meshy". Two Meshy buildings existed:

- the tavern: Meshy 7.5, its full mesh reduced to 150k triangles;
- a stylised bell tower the user made with Meshy's smart topology T3 preview (30k triangles, 8K colour) and saved as a `.blend`.

Asked how to proceed, the user chose to:

- remove every code-built building now, leaving empty lots until Meshy versions exist;
- keep the generator code, unused by the hub;
- keep the code-built walls, corner towers and town gate.

## Decision

- **The hub builds no building from code.** `assets/hub/scenery.json` keeps the four corner towers, the town gate and the walls:
  - The east and south sides are walled straight through again, as before ADR 0068 (x 40.5 and z 42.6).
  - The west keeps its building line (x 42.4) with the tavern and bell tower. A wall replaces the guildhall, and short walls close the west alley's north side and its end.
  - Only the west end of the east–west avenue is paved on as an alley.
  - A test checks the hub's scenery has no `building` or `belfry` piece.
- **Meshy buildings stand in lots** (`assets/hub/buildings.json`):
  - `buildings` places each model by the middle of its lot's front face and a bearing, as the scenery does. The model's measured front face stands 0.8 m behind that line, and `aside` moves it along the front.
  - `lots` records each empty lot's trade, place and size, from the code-built layout: the guildhall, armorer, two shops and five townhouses.
  - A test checks every building is a built model outside where bodies walk, and that every lot lies outside it too.
- **Models are data.** The client's hub models come from `assets/hub/models/models.json` rather than a list in code. A new building needs only:
  - its recipe in `scripts/hub/build_hub_models.py`, which also opens `.blend` sources;
  - a line in `buildings.json`;
  - the wall in front of its lot cut in `scenery.json`.
- **The comparison switch is gone.** With nothing code-built to compare against, `?meshy=` and `ARENA_MESHY` are removed. `tavern-m75` is renamed `tavern`, and the smart-topology comparison tavern (`tavern-t25`) is dropped.

## Consequences

- **Fewer triangles, more download.** The hub's scenery triangles fall back to about the phase 1 count. The download grows by the tavern (22 MB) and the bell tower (4 MB), which load by default.
- **A bare square for now.** Until the lots are filled, the east and south sides are plain walls, and the west side has only the tavern and the bell tower.
- **Style mismatch.** The tavern (Meshy 7.5, painted but realistic in shape) and the bell tower (stylised) differ in style. The mass production run is meant to settle on one.
- **What a model can't do.** A Meshy building has no collision of its own. Lots stand outside the walkable square, so bodies never reach them, and the camera's obstacles are unchanged.

## Addendum: the guildhall pilot (2026-12-06)

The user approved concepts for the empty lots, made through the Meshy API in the bell tower's style for "the village outside the colosseum for the arena tournament" (`assets/hub/source/concepts/C1`–`C7`), and a pilot in 3D. The guildhall (C1) was made with smart topology meshy-t2.5 at 30k triangles and meshy-7 textures at 8K, the connector's nearest to the user's T3 preview settings, which it does not offer. 20 credits.

- It stands in the west lot north of the bell tower; the west wall now stops at z 33.6, inside its corner, and the alley's north wall is gone.
- The mesh had 89 plaster faces wound inside out. They baked as fully occluded and showed as dark triangles on the front. The build script's new `outward` step turns faces that are covered in front and open behind; the guildhall uses it.
- The side arches came out filled in with stone rather than open.

