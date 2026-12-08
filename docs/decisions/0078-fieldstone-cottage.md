# ADR 0078: A thatched fieldstone cottage, the first building on the texture library

Date: 2026-12-08. **Status: proposed (built and placed; waiting on the user's look in game)**. Builds on [ADR 0076](0076-procedural-black-stone-hall-pilot.md) (procedural buildings) and [ADR 0077](0077-building-texture-library.md) (the texture library).

## Context

The texture library gave the building script 24 new materials, but nothing used them yet. Using them needed three things the script lacked:

- a building to choose its sets;
- repeats with different widths and heights;
- roof courses for a roofing other than the hall's 45° slate.

The user agreed to a first test building: a fieldstone cottage with a thatched roof, on the free sunlit lot east of the Griffin Hall.

## Decision

**Buildings choose library sets by role.** A `BUILDINGS` entry may give `sets`, a map from a material role to a set in `sets.json`. The roles are `wall`, `dressed`, `slate` (the roof), `door`, `iron`, `glass`, `copper`, `gilt` and the new `beam`.

- `material_rows()` puts each chosen set in place of the role's default, with its metres, roughness, metallic and glow map.
- Library sets keep their own colours, except dressed stone, which is tinted to the palette's trims. A role can tone its set down: `{"set": name, "saturation": s}` moves each colour toward its own luminance in linear light, 1 as made and 0 grey, keeping the painted shading. The new `cottage` palette gives warm grey trims.
- The new `beam` role carries timber, the library's `beam` set by default, with the grain along u.
- The hall's choices are unchanged. It rebuilds to the same 88,790 triangles.

**UVs take a width and a height.** `map_surfaces` divides by each set's x and y metres. Roof faces snap to the building's own pitch (`roof.pitch`, `roof.snap`). `roof.shuffle` slides each roof course's texture sideways by its own amount, so the thatch's grey bundles don't line up course to course; v stays put, so courses still meet the geometry's.

**Weathering.** The cottage is the first building with the baked weathering layer ([ADR 0079](0079-building-weathering-layer.md)): a damp foot, dark washes under its sills, door lintel and chimney caps, and faint dust.

**Decals.** Moss, lichen, cracks, spalls, ferns and leaves as cut-out decals, and stains, soot and mud in the weathering layer; the chimney caps wear a tooled trim strip ([ADR 0080](0080-trim-sheet-and-decals.md)).

**`roof.wrap`** maps every roof face running along the ridge (the rounded eaves, course lips, soffits and the ridge roll) with its slope's axes, so the straw runs on unbroken over curves; mapped facet by facet, each took its own strip of the texture and the nose looked banded.

**Glass styles.** The generated leaded glass has three styles: `glass` (the hall's, with amber, green and red quarries among the grey, which reads as stained glass), `glass-clear` (diamond quarries, dark with the sky's sheen across them) and `glass-square` (square panes, 5 × 4 a metre). A building picks one like a library set, `"sets": {"glass": "glass-clear"}`. The user asked for an alternative to stained glass on the cottage; no new texture was needed.

**`roof_courses()`** generalises the hall's slate courses. It takes any pitch, any roof surface `top(y)`, course length and lip. Its breaks fall at `k × course + offset` up the slope, where the texture's courses fall.

**The cottage** (`fieldstone-cottage`, 12k triangles, 3.4 MB):

- **Walls.** 14 × 7 m of fieldstone (2.5 m a repeat, toned to 45% saturation at the user's request: its blue, green and ochre stones were too busy) to 3.8 m, with gables and dressed long-and-short quoins.
- **Roof.** 50° thatch, 45 cm thick, with 60 cm eaves and 45 cm verges. Its courses are 0.5 m (the set's 3 a repeat), each lifting 7 cm with a quarter-round lip. Each eave ends in a rounded nose, a half round as thick as the thatch (added at the user's request, 2026-12-08).
- **Ridge.** A ridge roll with scalloped points and hazel liggers with criss-cross spars.
- **Chimneys.** Two fieldstone stacks inside the gables, with dressed caps and pots.
- **Windows.** Clear leaded casements (diamond quarries) in oak frames, under oak lintels on dressed sills, with plank shutters on iron straps. Small attic windows in the gables.
- **Door and front.** A plank door with strap hinges and a ring, deep in the wall, on a threshold and step, with a lantern. A bench by the door.

The new parts (`cottage_window`, `cottage_door`, `rod`, `octagon`, `rect`) sit beside the hall's.

**Placement.** At [26.5, −42.4] facing 180, mirroring the Black Stone Hall across the Griffin Hall, its front in the sun.

## Consequences

- **Library sets are in use.** Another building can choose its sets by role with no code change.
- **Library tweaks.** The fieldstone's repeat went from 4 m to 2.5 m after the first renders showed boulder-sized stones.
- **Geometry and size.** The cottage is simple next to the hall, at 12k triangles against 89k. Its size is mostly textures: seven sets at 1K.
- **Thatch look.** Thatch is stylised as stepped courses with rounded lips and eaves. The verges (gable ends) are still cut square.
