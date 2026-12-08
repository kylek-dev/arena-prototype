# ADR 0076: A procedural building pilot, the Black Stone Hall

Date: 2026-12-07. **Status: accepted (the user compared it in game on 2026-12-07: "This is PERFECT, INSANE love it!"; more buildings and structures are to be made this way)**. Builds on [ADR 0070](0070-meshy-buildings-by-default.md) (buildings are models placed from `buildings.json`), [ADR 0072](0072-black-stone-town-wall.md) (the black stone) and [ADR 0069](0069-lighting-pass-and-graphics-quality.md) (baked occlusion).

## Context

The user's buildings come from Meshy ([ADR 0071](0071-clear-the-hub-for-new-art.md)). Meshy models carry a lot of sculpted detail, but each one stretches a single texture atlas over the whole building, so fine ornament blurs ([ADR 0073](0073-crimson-citadel-and-detail-kits.md)). The first buildings built from code (ADR 0068) were sharp but simple: boxes and slabs assembled by the client at load time.

The user asked whether procedural modelling could give buildings both the sharpness of tiling textures and real detail. They asked for a pilot in black stone like the town wall, placed among the existing buildings so they could compare in game.

## Decision

**Built offline by a script.** `scripts/hub/build_procedural_building.py` runs Blender headless and writes `assets/hub/models/black-stone-hall.glb` and its `models.json` entry. The client places it like any other building, from `assets/hub/buildings.json`, so nothing in the game is new. The generator lives in the build script, not the client, so it can afford real detail.

**The building.** A Gothic hall, 22 × 12 m with walls 10.6 m high, a 45° slate roof between coped gables, and a 7 × 6 m gate tower. The tower stands 2 m proud of the front and rises to a machicolated, crenellated parapet, corner pinnacles and a verdigris copper spire with a gilt finial, 25 m in all. Every part is closed solid geometry, with edges bevelled 2 cm:

- **Windows.** Lancet windows cut into the walls and lined with long-and-short jamb stones and voussoirs on radial joints. Each has a sloped sill, a hood mould and leaded glass. The upper windows carry plate tracery: two lights and a ring.
- **The gate.** A pointed doorway of two receding orders under a hood, with ironbound oak leaves, iron lanterns and five steps.
- **Walls.** A plinth, string course, cornice and machicolation, each swept round the footprint with mitred corners. Long-and-short quoins at the corners. Corbel tables under the eaves and parapet.
- **Buttresses** with sloped, capped set-offs, each rising to a pinnacle.
- **Roof.** Coped gables with kneelers, round windows and finials. Ridge stones, chimneys, and a slate course every 25 cm, each lifting its lower edge 3 cm so it casts a shadow line.

**Textures tile in world metres.** UV0 projects each face's texture set flat onto it, upright on walls and running up the roof's slopes. Each dressed stone gets its own texture offset and, through COLOR_0, its own shade. The texture sets:

| Set | Source | Repeat |
| --- | --- | --- |
| Walls | the user's black stone, the town wall's | 5 m |
| Dressed stone | the CC0 Poly Haven stone scenery set, tinted 1.9 times as bright as the black stone's blocks | 2 m |
| Door, iron, copper, gilt | the planks and iron scenery sets, tinted | — |
| Slate | generated: staggered courses of random-width slates on the same 25 cm courses as the roof's geometry | — |
| Glass | generated: diamond quarries in lead | — |

All texture sets are 1K.

**Occlusion on its own UVs.** UV1 is a smart-projected atlas that gives every face its own texels. A 2K ambient occlusion map is baked onto it as the other buildings' maps are (2.5 m reach, 75% strength), and the glTF occlusion map reads it from TEXCOORD_1. This build's occlusion map mean is 0.42, but that figure includes the atlas's empty texels.

**Its place.** The north side, west of the Griffin Hall, facing south like it (`at` [-26.5, -42.4], facing 180). The hub's sun comes from the south-west, so only south- and west-facing fronts are lit. The first trial, at the west end of the east–west avenue facing east, stood in permanent shadow and could not be judged against the sunlit Meshy fronts. Its `front` is the gate tower's face; the steps stop 1.5 m short of the walkable square.

**Amended 2026-12-08:** the string course and tower ring wear the trim sheet's carved rope, and the eaves cornice its dentils ([ADR 0080](0080-trim-sheet-and-decals.md)). Geometry unchanged.

## Consequences

- **Look.** The stone, slate and glass stay sharp at any distance, and every joint, reveal and moulding is real geometry that catches the light. The trade-offs:
  - Ornament is architectural: tracery, mouldings and pinnacles, not sculpted figures. Sculpted pieces could still come from Meshy detail kits ([ADR 0073](0073-crimson-citadel-and-detail-kits.md)).
  - The black stone is dark. In shade the hall reads mostly by silhouette, as the town wall does, so the lighter dressed stone carries its structure.
- **Palettes (added on approval).** Each building is a design function plus a palette (`BUILDINGS`, `PALETTES`). A palette recolours the black stone's blocks and mortar separately, keeping its painted shading, and tints the dressed stone, slate and metals. Seven are defined: black, granite, sandstone, red sandstone, limestone, moss and blue slate. `scripts/hub/stone_variants.py` renders each on a sample wall. New colours need nothing from the user; only a new stone pattern needs a new texture.
- **Variants are cheap.** The design is constants and functions: sizes, bay positions and window shapes. A second building is a new set of parameters, built in about a minute with no Meshy credits.
- **Cost.**
  - 89k triangles and 8 materials.
  - The GLB is 14.8 MB: 12.5 MB geometry (180k flat-shaded vertices with float attributes) and only 2.3 MB textures.
  - Bevy 0.20 cannot load `KHR_mesh_quantization` or `EXT_meshopt_compression`, so the geometry cannot be packed yet. Dropping the tangents, which Bevy can generate at load, would save about 2.9 MB.
- **Accepted.** The user wants more buildings and structures made this way, in other stone colours and for other purposes. The method is recorded as the project skill `.claude/skills/procedural-buildings/`. Meshy stays available for sculpted pieces.
