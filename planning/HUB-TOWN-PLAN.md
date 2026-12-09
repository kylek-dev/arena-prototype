# Hub town: standards, master plan and progress

The working document for the overnight hub-town mission (`overnight-mission.md`, 2026-12-08). Decisions are recorded in [ADR 0081](../docs/decisions/0081-hub-town-master-plan.md); this file holds the measured standards, the district plan and the running checklist.

## Phase 1: audited conventions

### Rules and players (`crates/arena-sim`)

- **Units.** The rules work in integer millimetres on a flat plane, (x, z): x east, z south, north is −z. There is no height, so walkable upper floors, stairs and ramps cannot exist. Jumping is cosmetic for movement.
- **Body.** `BODY_RADIUS` is 450 mm and `MOVE_PER_TICK` is 240 mm (30 ticks/s). `arena-map::CHARACTER_HEIGHT` is 1.9 m.
- **Walkable space.** The union of axis-aligned rectangles (`Layout::regions`) less obstacles. Each rectangle is shrunk by the body radius, so a body's centre stays a radius from its edges.
  - `slide()` moves one axis at a time, each as far as any region holding the body allows.
  - Two rectangles connect only if they overlap by more than a tick's step (`ROOM_OVERLAP`, 1 m).
- **Hub before this mission.** The hub world was an 80 m square (`hub::PLAZA_HALF` 40 m) with five round columns (the fountain and four planters), the training posts at z = −24 and the arrival rows from z = 24.
  - Clients check the layout by `plaza_digest()` in `Welcome.map`.
  - The client predicts movement on the same `hub::plaza()` layout (`arena-protocol` prediction).

### Camera (`crates/arena-client/src/camera.rs`)

- **Boom.** 1.5 m to 22 m. Its eye may reach 23 m up (`HIGHEST_EYE`).
- **Obstacles.** `solid_wall` boxes always shorten the boom. Pillars (non-enclosing) may sit between a distant eye and the player.
- **Hub obstacles before this mission:** the floor, the fountain, the planters, and four 20 m walls just outside the walkable square.

### Placement (`assets/hub/buildings.json`, `hub.rs::buildings`)

- **Fields.** `at` is the middle of the building's ground-floor front face, as the lot's front line. `facing` is the compass bearing the front looks toward: 180 faces south, 270 west. `aside` slides the building along its front.
- **Position.** A building stands `RECESS` (0.8 m) behind `at`. Models face +z in glTF, −y in Blender, with the origin on the ground at the middle of the main mass. `front` (in `models.json`) is metres from the origin to the front face.
- **Lit fronts.** The sun (the lighting preset's key light) shines from the south-west, so fronts facing south or west are lit and fronts facing north or east stand in shadow.

### Procedural buildings (`scripts/hub/build_procedural_building.py`)

- **Build.** Blender 5.3 headless, `--fast` to iterate.
- **Materials.** Ten material slots: `WALL DRESSED SLATE DOOR IRON GLASS COPPER GILT BEAM TRIM`.
- **Textures.** UV0 tiles each texture in world metres, from library sets chosen by role. UV1 holds the baked occlusion and the weathering layer.
- **Export.** glTF, JPEG textures, with tangents.
- **Density.** Texel density is about 200–500 px/m on walls and about 50 px/m on the weathering layer.
- **Triangles.** About 13k for a cottage and 89k for the hall. Aim at 100k or less for a building.
- **Flicker.** No same-facing coplanar faces: embed parts 2 cm into what they meet and vary depths by millimetres.

### The hub client (`crates/arena-client/src/hub.rs`)

- **Ground.** The client draws the paving: flagstone, cobble avenues, the sand yard, kerbs and the mosaic.
- **Town wall.** A square at 60 m with black stone and merlons.
- **Outside.** Grass to 250 m and a road south.
- **Models.** Every model comes from `models.json` and `layout.json` (props by transform) or `buildings.json` (buildings by lot).

## Standards for the new town

| Item | Standard |
| --- | --- |
| Doorway, enterable | Clear opening at least 3.0 m wide and 3.2 m tall: 2.1 m walkable once each side keeps the body radius, so two players pass. The mission's minimum is 2.2 × 2.8 m. |
| Interior | Ceiling or tie beams at least 4.0 m; halls and taverns 5 m or more. Open plans with clear lanes at least 2.5 m wide. |
| Foundation | Every wall solid and plinth reaches 0.6 m below the ground. |
| Facing | 0, 90, 180 or 270 only: the rules' rectangles are axis-aligned. Prefer south or west for lit fronts. |
| Collision | Per building, in model space (glTF metres, x right, z toward the front): `interior` rectangles, `doors` (rectangles through the wall reaching at least 1.2 m outside and inside), `blocks` (furniture obstacles) and `solids` (camera boxes: wall segments, ceilings, the roof mass). No decoration, awning or sign is collision. A sealed building's solids are a wall box from the ground and a roof box from the top of its ground storey; street furniture has blocks and no solids. Neighbours' solids never overlap (`build_town_plan.py` refuses it). |
| Anchors | NPC and interaction markers per building (`vendor`, `bar`, `forge`, `quest-board`, `lectern`, `hearth`, `gather`), each with a position and facing. Recorded in `models.json` and collected into `assets/hub/anchors.json`. |
| Budget | 100k triangles or fewer a building, small props under 3k. Each GLB about 6 MB or less. |

## Phase 2: master plan

**Expansion.** The town wall moves out from 60 m to 120 m, enclosing a 240 m square. The central plaza stays as it is, its walkable square unchanged at 80 m. Four streets leave it, one from the middle of each side, each into a district.

```
                         N (−z)
        ┌────────────────────────────────────────┐  wall 120
        │            Guild Court                 │
        │   [Guild Hall]      [Apothecary]       │
        │   [Mage Tower]  ║   Arcane Lane        │
        │ [Black Stone] Guild [Cottage]          │
        │  Hall        Road                      │
        │         ┌───────────────┐              │
 W      │ Craft   │               │   Market     │      E
 Yard ══╪═Smithy═ │    Plaza      │ ═Market St═  │ Square ══
        │  Lane   │  (fountain)   │   [Tavern]   │ [Store]
        │ [Smithy]│               │   stalls     │
        │[Workshp]└───────────────┘              │
        │          Arrival Road                  │
        │  [houses]    ║    [houses]  terraces   │
        └──────────────╨─────────────────────────┘
                     S gate (+z)
```

The districts, one at a time, each a checkpoint:

1. **Market Quarter (east).** Market Street (8 m, z ±4) runs from the plaza to Market Square (x 62–102, z −28 to 28). The Gilded Tankard tavern (enterable: bar, tables, hearth) stands on the square's north side facing south, and a general store (enterable: counter, shelves) on its east side facing west. Stalls with awnings, a well, crates and barrels fill the square.
2. **Craft Quarter (west).** Smithy Lane (8 m, z ±4) runs into the Craft Yard (x −102 to −62, z −28 to 28). The Emberfall Forge is enterable (two open arches, forge, anvil, quench trough) and stands on the yard's north side; the carpenter's joinery is on Smithy Lane. Houses line the yard's west and south sides; timber, logs, workbenches, racks, a well and a cart fill it.
3. **Guild Quarter (north).** Guild Road (8 m, x ±4) runs between the Black Stone Hall and the cottage to Guild Court (x −34 to 34, z −102 to −62). The Adventurers' Guild is enterable (quest board, lecterns, long tables, clerk, hearth) and closes the court's north side. Hollowroot Apothecary is enterable (counter, shelves, glowing cauldron) on the east side, the Mage Tower stands on the west side as the landmark, and the Founders' Obelisk stands in the middle.
4. **Residential terraces and arrival (south).** Arrival Road (8 m, x ±4, z 39 to 117.8) runs to the South Gate, a twin-towered gatehouse in the town wall, with eleven houses either side and the Lantern House, an enterable home, on the east side.

**Dressing everywhere:** kerbs along every street edge, lampposts, banners, benches, crates, barrels, planters and signposts, all outside the walkable rectangles so no one snags.

## Progress

- [x] Prework: the citadel and Griffin Hall retired (GLBs moved to `assets/hub/source/retired/`).
- [x] Engine: walkable areas and blocks in the rules, a generated town plan, the client's floor, wall and camera from the plan, building plans exported by Blender (ADR 0081, "The engine").
- [x] District 1: Market Quarter (ADR 0081, "District 1"; scenario 64 pending the user's review).
- [x] District 2: Craft Quarter (ADR 0081, "District 2"; scenario 65 pending the user's review).
- [x] District 3: Guild Quarter (ADR 0081, "District 3"; scenario 66 pending the user's review). Hub models share their textures (ADR 0082).
- [x] District 4: Residential and arrival (ADR 0081, "District 4"; scenario 67 pending the user's review).
- [x] Skill upgraded with verified patterns (town buildings, collision plans, round parts, decals, shared textures, memory limits).
- [x] Stretch: a second zone: the Tourney Field outside the opened South Gate (ADR 0083; scenario 68 pending the user's review).
