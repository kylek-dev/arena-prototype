# ADR 0072: A black stone town wall

Date: 2026-12-06. **Status: proposed (implemented on `feat/hub-buildings`, pending the user's browser review)**. Builds on [ADR 0071](0071-clear-the-hub-for-new-art.md) (the hub cleared for new art).

## Context

With the old walls gone, the user supplied a seamless black stone texture and asked for "a surrounding wall and all building fall inside that". The user generated it with Google Gemini. It is 1024² and painterly, with about ten courses of dark grey blocks, warm dust in the corners and pale bevelled edges. It tiles left to right as supplied, and also top to bottom, because both its top and bottom edges fall in a mortar joint. It has no normal map.

## Decision

- **A square wall round everything.** Its inner face stands 60 m from the fountain on each side. The walkable square reaches 40 m, so the wall leaves a 20 m ring for buildings on every side. The Griffin Hall's back stands at 58 m.
  - The wall is 2 m thick and 8 m to the walk along its top. Merlons 1.6 m wide and 1.5 m high, with 1.2 m gaps, run from corner to corner.
  - The north and south walls run across the corners.
  - Its foot sinks 10 cm below the grass outside.
  - It is one mesh of about 1,800 triangles, built in `crates/arena-client/src/hub.rs` from constants (`WALL_INNER`, `WALL_HEIGHT` and so on).
  - A test checks every building stands inside it and every face is wound to its normal.
- **The texture.**
  - One repeat covers 5 m both ways, so each course is about 0.5 m, near the size of the hall's own blocks.
  - UVs follow world position, so the stone runs on from wall to merlon, and the image stays upright on every face.
  - `scripts/hub/prepare_hub_tiles.py` takes the master (`assets/hub/source/tiles/T1-black-stone.png`) and writes `black-stone.jpg`. It also derives `black-stone-normal.jpg`: the darkest part, the mortar, becomes the low ground, and the stones the raised faces, with a little of their painted relief. The blurs and slopes wrap round the edges, so the normal map tiles like the colour.
  - The wall is the first hub surface with a normal map; its mesh carries generated tangents.
- **The paving runs to the wall.** The flagstones, both avenues and their kerbs now reach the middle of the wall, so the ring for buildings is paved. The old west alley's separate paving was removed: it would have lain in the same plane as the extended flagstones and flickered against them.
- No gate yet. The road south still runs outside the wall, behind the south wall.

## Consequences

- **The hub is enclosed again.** The camera still stops at the walkable square's edge, 20 m short of the wall.
- **Download:** about 460 KB more, for the colour and normal maps.
- **Shade:** the texture is dark (mean brightness about 17%), so walls facing away from the sun read close to black; the sunlit ones show their stone and relief. A lighter version of the texture, or a lift in the prepare script, would fix that if the review asks.
- **Future buildings:** they go in the ring between 42.4 m and 60 m out; `buildings.json` places them as before.
