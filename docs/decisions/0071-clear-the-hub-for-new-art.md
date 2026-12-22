# ADR 0071: Clear the hub for new art

Date: 2026-12-06. **Status: proposed (implemented on `feat/hub-buildings`, pending the user's browser review)**. Supersedes the hub's walls, gates and colosseum from [ADR 0063](0063-dressed-hub-town-square.md) and [ADR 0066](0066-procedural-scenery.md), and the buildings and lots of [ADR 0070](0070-meshy-buildings-by-default.md); the way buildings are placed (ADR 0070) stays.

## Context

The user decided to make every piece of the hub town themselves, from their own concepts and Meshy builds, and asked to "remove the existing hub walls, buildings, gates, arena, etc. The only thing I want to keep is the ground textures and the fountain in the middle, and the sandpit." Their first building is the Emerald Griffin Hall, made in the Meshy app and saved as a `.blend`. It is a single 5.37M-triangle mesh, 26.3 m wide, 14.7 m deep and 16 m tall, with an 8K colour map.

## Decision

- **Removed from the hub:**
  - the arena gate and the colosseum ring (`layout.json`), leaving the fountain alone in it;
  - the code-built city walls, corner towers and town gate (`scenery.json` has no pieces);
  - the Meshy tavern, bell tower and guildhall, and the empty lots (`buildings.json`).
- **Removed from the repository:** the removed models' GLBs and their recipes in `scripts/hub/build_hub_models.py`. Their sources stay in the gitignored `assets/hub/source/`, and git history keeps the recipes. Taking a recipe out of the script now drops the model from `models.json` and deletes its GLB, because the client loads every model the manifest lists.
- **Kept:**
  - the floor: flagstones, avenues, kerbs, the mosaic ring, the west alley's paving, grass and the road south;
  - the training yard's sand and the fountain;
  - the scenery generator and the code-built building generator, unused by the hub;
  - the four placeholder planters, because they mark the rules' columns. Bodies cannot walk through those columns, and without the planters they would be invisible obstacles (art rule 7). Removing them needs a rules change. *(2026-12-07: each now holds the user's cherry maple, [ADR 0074](0074-maple-trees-in-the-planters.md).)*
  - the camera's invisible enclosing blocks just outside the walkable square.
- **The Emerald Griffin Hall** (`griffin-hall`):
  - Built at the user's size (16 m tall). Its full mesh is reduced to 150k triangles by edge collapse, which keeps its UVs, as for the old tavern. It ships with 4K colour, a 2K normal map and baked occlusion.
  - It stands at the head of the north–south avenue, behind the training yard, facing south toward the fountain and the arrival rows (players arrive at z = 24 m facing north). Its front stands at z = −43.2 m, just outside the walkable square.

## Consequences

- **What's left:** the hub is an open paved square on grass with one building. Nothing closes its edges until the user's new pieces arrive. The camera still stops at the square's edge.
- **Download:** the hub's download shrinks by the removed models and grows by the hall (about the size of the old tavern).
- **Future buildings:** each new building needs only its recipe in the build script and a line in `buildings.json`.
