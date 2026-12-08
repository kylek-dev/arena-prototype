# ADR 0081: The hub town master plan: districts, enterable buildings and a walkable town plan

Date: 2026-12-08. **Status: proposed (in progress on `feat/hub-buildings`; each district pending the user's browser review)**. Builds on [ADR 0057](0057-hub-on-the-world-server.md) (hub worlds), [ADR 0072](0072-black-stone-town-wall.md) (the town wall), [ADR 0076](0076-procedural-black-stone-hall-pilot.md) (procedural buildings) and ADRs 0077–0080 (texture library, cottage, weathering, trims and decals).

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

**The town grows to a 240 m square** (the wall moves from 60 m to 120 m), with four districts off the plaza: a market quarter (east), a craft quarter (west), a guild quarter (north) and residential terraces on the arrival road (south). The plan, standards and progress are in `planning/HUB-TOWN-PLAN.md`. Each district is built, checked and committed in turn.

## Consequences

- **Movement.** Players can walk the streets and enter the tavern, store, smithy, guild hall and apothecary. Bots and prediction use the same plan.
- **Line of sight** is still only pillars and the arena floor's edge: building walls don't block it. That matters only for training-dummy combat in the hub; adding walls to sight is a follow-up.
- **Size.** Each district adds buildings and props to the hub's download (several MB each).
- **Camera.** The camera's obstacles come from the buildings' `solids` and the town wall, not from the old walls around the square.
