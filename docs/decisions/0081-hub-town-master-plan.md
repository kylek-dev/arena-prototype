# ADR 0081: The hub town master plan: districts, enterable buildings and a walkable town plan

Date: 2026-12-08. **Status: proposed (implemented on `feat/hub-buildings`: the engine and all four districts; each district pending the user's browser review)**. Builds on [ADR 0057](0057-hub-on-the-world-server.md) (hub worlds), [ADR 0072](0072-black-stone-town-wall.md) (the town wall), [ADR 0076](0076-procedural-black-stone-hall-pilot.md) (procedural buildings) and ADRs 0077–0080 (texture library, cottage, weathering, trims and decals).

The town was replaced on 2026-12-24 by [ADR 0195](0195-black-minster-hub.md).

Revised by [ADR 0084](0084-open-town-and-back-wards.md): the whole town is walkable, buildings are the obstacles, and the empty corners are built up.

Revised by [ADR 0085](0085-plaza-frontage-and-infill.md): house fronts frame the plaza, two alleys and more houses fill the town, and the forge moves to the end of Smithy Lane.

## Context

The user asked for the hub town to be finished overnight: themed districts, streets and props, enterable key buildings with interiors built for play, clean collision, all made with the procedural Blender workflow (`overnight-mission.md`). As prework, they asked to remove the two Meshy buildings, the Emerald Griffin Hall and the Crimson Dome Citadel.

**The hub as it stands.**

- **Rules.** The walkable world was one 80 m square with five round columns. Every building stood outside it (art rule 7), so nothing could be entered.
- **Movement is flat.** The rules move bodies on a flat plane in millimetres, inside a union of axis-aligned rectangles less obstacles.
  - There is no height, so upper floors, stairs and ramps cannot be walked.
  - A doorway is a rectangle bridging two others, the same way starting rooms already join an arena floor.

## Decision

**Prework.** The Griffin Hall and the citadel leave the hub: their placements and manifest entries are removed. Their GLBs move to the gitignored `assets/hub/source/retired/`, so they can return. [ADR 0073](0073-crimson-citadel-and-detail-kits.md) is superseded.

**The town plan is data.**

- **In the rules.** The rules gain walkable *areas* (rectangles beyond the plaza's square: streets, squares, interiors, doorways) and *blocks* (rectangular obstacles: counters, stalls, wells). The digest in `Welcome.map` covers them.
- **Generated, not hand-written.** The plan is generated into Rust (`crates/arena-sim/src/hub_plan.rs`) by `scripts/hub/build_town_plan.py`. The rules crate has no dependencies, so this can't be a parsed file. The generator reads:
  - `assets/hub/town.json`: streets, squares and prop blocks;
  - `assets/hub/buildings.json`: where each building stands;
  - each building's collision plan in `assets/hub/models/models.json`, written by the Blender build.
- **Checked against the files.** A client test recomputes the plan from the same files and fails if the generated code is stale.

**Buildings carry their own collision** in model space:

- `interior` rectangles;
- `doors`: rectangles through the wall, reaching at least 1.2 m outside and inside;
- `blocks`: furniture;
- `solids`: the camera's boxes.

Decoration (trim, awnings, signs, clutter) is never collision. Enterable buildings are shells (walls, floor, ceiling) with a doorway at least 3.0 × 3.2 m. Interior ceilings are 4 m or more. Walls reach 0.6 m below the ground. Facing is 0, 90, 180 or 270.

**One storey to walk.** Interiors are single-storey to walk. Galleries and stairs, where drawn, are dressing, blocked off by `blocks`.

**The town grows to a 240 m square** (the wall moves from 60 m to 120 m), with four districts off the plaza: a market quarter (east), a craft quarter (west), a guild quarter (north) and residential terraces on the arrival road (south). The plan, standards and progress were in `planning/HUB-TOWN-PLAN.md`, removed with the town. Each district is built, checked and committed in turn.

## Consequences

- **Movement.** Players can walk the streets and enter the tavern, store, smithy, guild hall and apothecary. Bots and prediction use the same plan.
- **Line of sight** is still only pillars and the arena floor's edge: building walls don't block it. That matters only for training-dummy combat in the hub; adding walls to sight is a follow-up.
- **Size.** Each district adds buildings and props to the hub's download (several MB each).
- **Camera.** The camera's obstacles come from the buildings' `solids` and the town wall, not from the old walls around the square.

## Implementation

### The engine (2026-12-08)

**Rules** (`arena-sim`):

- **New fields.** `Layout` gains `areas` (walkable rectangles, shrunk by the body radius as the floor is) and `blocks` (rectangular obstacles, padded by the body radius and rounded at the corners). Bodies slide along a block's faces and round its corners, as round pillars.
- **Open edge in a town.** A layout with areas has no wall at its floor's edge, for sight or movement.
- **Generated plan.** `hub::plaza()` builds the town from `hub_plan.rs`, which `scripts/hub/build_town_plan.py` generates. `plaza_digest()` covers the areas and blocks.
- **Tests:**
  - areas join where they overlap;
  - walls hold beside a doorway;
  - bodies slide along and round blocks, never into them;
  - every street, square, doorway and room of the town is reachable from the arrival rows.

**Plans** (`scripts/hub/build_town_plan.py`):

- **Sources.** It places each building's collision plan exactly as the client places the model, and adds the plans to `town.json`'s streets and squares.
- **Doorway check.** It refuses a doorway that doesn't reach 1.2 m into both its room and a street.
- **Anchors.** It collects every NPC and interaction anchor into `assets/hub/anchors.json`.
- **Checks.** `check.sh` runs it with `--check`. A client test also fails if the rules' streets differ from the client's paving.

**Collision plans.** `build_procedural_building.py` writes each building's plan into `models.json`, in glTF model space:

- interiors, doorways and blocks as rectangles;
- solids as boxes;
- anchors with a facing.

Sealed buildings have a plan too: a wall box from the ground and a roof box from the top of the ground storey. Their awnings, signs and lamps never collide. Street furniture has blocks and no camera solids. `buildings.json` places furniture by its middle (`centre`).

**Client** (`crates/arena-client/src/hub.rs`):

- **Paving.** It paves `town.json`'s streets and squares, with kerbs along every edge that meets neither the plaza nor another street.
- **Town wall.** It moves to 120 m.
- **Camera.** The camera meets the town's floor, every building's compound solids and the town wall, in place of the four walls round the old square.
- **Tests.** No camera box below 2.4 m stands where a body walks; above that, lintels, ceilings and roofs may span the rooms.

**Town designs** (`scripts/hub/town_designs.py`, executed into the build script's namespace):

- **Walls.** Hollow walls are one ring solid, so rooms can be cut into them. A plinth and the walls reach 0.6 m below the ground.
- **Openings.** Through-cut casement windows. Open round-arched or oak-framed doorways at least 3.0 m wide, their leaves folded back flat inside the bodies' margin.
- **Upper storey.** A jettied, timber-framed block whose underside is the ground floor's beamed ceiling, at 4.6 m or more.
- **Roof and furnishings.** A general gable roof with dormers, chimneys and bargeboards. Furniture includes counters, shelves with stock, tables with benches, barrels, crates, a hearth with an emissive fire and a decorative stair into a stairwell.
- **New materials.** `PLASTER`, `FLOOR`, `FIRE` (emissive: interiors' warm focal points, as WebGL2 has no lights to spare) and `CLOTH` (canvas tinted by the palette).

**Flicker check.** The build's check now measures the area two coplanar faces share, not their bounding boxes. Arch stones had been flagged by overlapping boxes while meeting only edge to edge.

### District 1: the market quarter (2026-12-08)

- **Streets.** Market Street (8 m) runs east from the plaza to Market Square (40 × 56 m, cobbled).
- **The Gilded Tankard** (enterable), on the square's north side facing south:
  - outside: fieldstone, a jettied timber-framed storey, a clay-tile roof with dormers and two chimneys, a gilt sign;
  - inside: a 16.7 × 12.7 m room under a 5.4 m beamed ceiling. A 3.2 × 4.6 m open arch looks down a clear lane to the bar and its bottle shelves. A hearth with a log fire stands on the east wall, and tables either side of the lane. A stair climbs into a stairwell. Candle wheels hang from the beams;
  - anchors: barkeep, customer, hearth and two gathering places.
- **Thistlewick's Provisions** (enterable), on the east side facing west:
  - outside: brick under green awnings, an ochre close-studded storey, a shingle roof;
  - inside: a counter across the room, shelves on three walls, a display table, barrels and crates, hanging lamps;
  - anchors: shopkeeper and customer.
- **Row houses.** Three sealed variants (fieldstone and plaster with clay tiles; brick and ochre with shingles; ashlar with slate) frame the street and square on nine lots.
- **Street furniture:** six market stalls in three colours, each with a trader anchor; a well with benches; lampposts with lit lanterns; banner poles; goods piles; a hand cart; a signpost at the plaza.

### District 2: the craft quarter (2026-12-08)

- **Design files.** Each district's designs now live in their own file under `scripts/hub/districts/`. The build script runs them after `town_designs.py`, in name order, so a district uses every earlier part.
- **Overlap check.** `build_town_plan.py` refuses two planned buildings whose solids overlap in plan (walls, eaves, stacks).
- **Streets.** Smithy Lane (8 m, cobbled) runs west from the plaza to the Craft Yard (40 × 56 m, sand).
- **The Emberfall Forge** (enterable), on the yard's north side facing south:
  - outside: grey stone with quoins, two open round arches, clerestory windows, a slate roof, a great stack rising past the ridge, and a slate lean-to over a log store on its east side;
  - inside: one 15 × 10.6 m room under a planked, beamed ceiling at 5.8 m. The forge glows against the back wall under a stepped hood on two stone piers, its bellows beside it. The anvil stands before it, with a quench trough and a coal bin on either side. Also: a weapon rack with shields, a workbench, a grindstone, an armour stand, barrels, and lamps on the beams;
  - anchors: the smith at the forge and at the anvil, the armourer, a watcher.
- **The Oakhewn Joinery** (sealed), on Smithy Lane's north side: fieldstone, plank siding, a shingle roof, a hoist beam over the loft door, timber leaning on its front.
- **Two more row houses:**
  - `row-house-d`: fieldstone with a plank-clad upper storey under thatch;
  - `row-house-e`: brick with a whitewashed, close-studded upper storey under steep slate with dormers.
- **Houses round the quarter.** Twelve houses (with the joinery) frame the yard and the lane.
- **Yard props:** log piles, timber stacks under plank roofs, open-air workbenches with saw horses, and weapon racks. The market's well, benches, cart, goods, lampposts and banner poles are reused. A signpost stands at the plaza.

### District 3: the guild quarter (2026-12-09)

- **Streets.** Guild Road (8 m) runs north from the plaza between the Black Stone Hall and the cottage to Guild Court, 68 × 40 m of flagstone.
- **The Adventurers' Guild** (enterable), at the head of the court facing south down Guild Road:
  - outside: a long, tall ashlar hall under a steep slate roof with dormers. Buttresses with pinnacles, blue banners and lanterns flank a great round arch under a gilt crest, and a copper fleche with a glowing lantern rides the ridge;
  - inside: one 20.6 × 10.6 m room under a 7 m beamed ceiling. The quest board, pinned with layered notices and sealed contracts, hangs on the back wall between two lecterns with open books. Four long tables flank the lane from the door. The clerk's counter and ledger shelves stand on the west wall, the hearth and a weapon rack on the east. Banners, shields, stained glass and candle wheels finish it;
  - anchors: quest board, two lecterns, clerk, customer, hearth, a gathering place.
- **Hollowroot Apothecary** (enterable), on the court's east side facing west:
  - outside: moss-jointed ashlar below, a sage-green plastered and timber-framed jetty above, steep clay tiles, herbs drying under the jetty, a copper-emblem sign;
  - inside: shelves of jars and bottles behind a long counter, a cauldron glowing over coals, a work table, herbs hung from every beam;
  - anchors: herbalist, customer, cauldron.
- **The Mage Tower** (sealed, the quarter's landmark), on the court's west side: a 31 m round tower of violet-black rune stone in three stages, a corbelled and crenellated gallery, a belfry of tall stained-glass lights and a copper spire carrying a glowing crystal. Its rune-carved door is shut.
- **The Founders' Obelisk** stands in the court's middle, on the axis of the guild's door: marble on stepped dressed stone, with gilt plaques and a gilt cap. Benches face it.
- **Also:** a notice board where Guild Road enters the court (an anchor); eight more houses; lampposts, banner poles, goods and a signpost.
- **New parts:**
  - `frustum` (tapers and cones);
  - `round_face` (a facade on any face of a round solid, about any centre);
  - `notice_board`, whose notices are layered so that only non-overlapping ones share a plane;
  - `lectern`, `candle_wheel`, `outside_banner`, `cauldron`, `herb_bundles`.
- **Decals stay outside.** The weathering decals had also landed on the walls facing into rooms. They now skip any face whose outward point lies in the plan's interior; the tavern, store and forge were rebuilt.
- **Shared textures.** Hub models now share their textures instead of embedding copies ([ADR 0082](0082-hub-models-share-textures.md)).

### District 4: the residential quarter and the south gate (2026-12-09)

- **Arrival Road** (8 m, cobbled) runs south from the plaza to the town's gate. (Since [ADR 0083](0083-tourney-field.md), the gate stands in the town wall and the road ends at its passage, z 117.8.)
- **The Lantern House** (enterable), a family home on the road's east side facing west:
  - outside: brick below, a cream plastered and close-studded jetty above, clay tiles with a dormer, window boxes of flowers, a lantern by the oak-framed door;
  - inside: one room with a hearth and a pot on its crane, a table set for supper with benches, a box bed under a red quilt, a chest, a dresser of crockery, a spinning wheel and a rag rug;
  - anchors: the householder at the hearth, the supper table, the spinning wheel.
- **The South Gate**, where the road ends: a crenellated gate block of grey stone between two round towers under slate cones. Its deep round arch is lined with voussoirs, and blue banners and two lanterns hang on the front. Anchor: the gate warden. It was first built sealed, with its ironbound gates shut under a raised portcullis; [ADR 0083](0083-tourney-field.md) opened it onto the Tourney Field.
- **Houses.** Eleven houses line the road, five on its sunlit east side and six on its west.
- **Street furniture.** Lampposts and flower planters alternate along the road's edges. Red banner poles mark where the road leaves the plaza, beside a signpost.
- **New parts:** `bed`, `chest`, `spinning_wheel`, `flower_planter`.

