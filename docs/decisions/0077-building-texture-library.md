# ADR 0077: A library of tiling texture sets for procedural buildings

Date: 2026-12-07. **Status: proposed (converted; waiting on the user's look at the swatches)**. Builds on [ADR 0076](0076-procedural-black-stone-hall-pilot.md) (procedural buildings tile their textures in world metres) and [ADR 0072](0072-black-stone-town-wall.md) (the user's black stone and its derived normal map).

## Context

After the Black Stone Hall was approved, the user wanted more buildings and structures in the same way, in other colours and for other purposes. Recolouring the black stone gives other colours ([ADR 0076](0076-procedural-black-stone-hall-pilot.md), palettes), but not other materials. So the user generated a set of high-fantasy textures with Google Gemini from prompts written for the purpose. Each prompt attached the black stone as a style reference, asked for a square seamless tile lit evenly from the top left, and, for roofs, asked for an exact number of rows.

Gemini's "seamless" images almost tile:

- Edges jump where a stone, course or panel is cut differently on the two sides.
- Some have a painted lighting gradient or hotspot.
- Some are drawn as two copies of a smaller pattern.
- Row counts differ from those asked for (10 rows of roof tiles instead of 8).

## Decision

**Convert once, reproducibly.** `scripts/hub/convert_building_textures.py` holds one recipe per texture and writes the sets to `assets/hub/textures/buildings/`:

- `<name>.jpg`, the colour;
- `<name>-normal.jpg`, the normal map;
- `<name>-glow.jpg`, an emissive map where the texture has glowing paint;
- `sets.json`, the catalogue: kind, metres a repeat (x, y), courses a repeat, roughness, metallic, and a note on use.

The masters stay in the gitignored `assets/hub/source/tiles/`.

**Recipe steps** (only those a texture needs, in this order):

1. **Flatten** a lighting gradient by dividing out a wide blur of the brightness. This was needed for the gold and the beam wood.
2. **Crop** to whole courses, rows or panels, so both edges fall in a joint, or to one copy of a pattern Gemini drew twice (ashlar, slate, shingles, dark arcane stone).
3. **Stitch** each axis with `scripts/hub/make_tileable.py`'s least-difference cut. The far edge band overlaps the near one, and they are joined where they differ least, which in masonry runs along the joints.
   - The overlap is a whole number of courses or panels, so the rhythm survives.
   - For a running bond or staggered roof it is two courses, so the stagger survives. This is also how the 10-row roofs became 8 rows.
4. **Shift** each course of the thatch sideways by its own amount, so its grey bundles do not stack into stripes.

**Normal maps.** Masonry, roofs and boards use `prepare_hub_tiles.normal_map`: the dark joints become the low ground and the stones are raised, as on the black stone. Smooth surfaces (dressed stone, plaster, metal, cloth, carving) use their brightness as a gentle height. The rune boards' glowing orange paint is lifted into a glow map.

**The library** (24 sets, 7.6 MB):

| Kind | Sets |
| --- | --- |
| Walls | `fieldstone`, `moss-ashlar`, `ashlar`, `brick`, `plaster`, `marble`, `dark-arcane` |
| Trim and bands | `dressed-stone`, `frieze-knot`, `frieze-vine` |
| Roofs | `clay-tiles`, `shingles`, `slate` (8 rows each), `thatch` (3 courses), `copper-seam` |
| Wood | `oak-planks`, `oak-planks-runes` (glow), `beam` (one hewn plank), `plank-siding`, `wicker` |
| Metal, glass, cloth | `wrought-iron`, `gold-filigree`, `stained-glass`, `canvas` |

**Sizes.** Most sets are 1024 px on the longer side, and gold is 512. The density is about the black stone's, around 200–500 px a metre. Each set is non-square where its whole courses or panels made it so, and `metres` keeps the texels square.

**Bands tile left to right only.** These are the two friezes and the rune door, which is mapped once up a door.

**Checking.**
- Each conversion reports its edge jumps against an ordinary neighbouring-pixel step; after conversion they are about equal, or the jump falls inside a joint.
- `--sheet DIR` writes each set tiled 2×2 and the full-resolution corner where four copies meet.
- `scripts/hub/texture_swatches.py` renders each set in Blender on a panel two repeats square, under a low sun, into `assets/hub/source/qa/swatch-<name>.png`.

**Later additions:** a carved stone trim sheet (`trim-stone`) and a decal sheet (`decals`), [ADR 0080](0080-trim-sheet-and-decals.md).

**First used by the fieldstone cottage** ([ADR 0078](0078-fieldstone-cottage.md)): buildings now choose sets by role, the projection takes each set's x and y metres, and the roof's courses follow its `courses`. The fieldstone's repeat became 2.5 m after the cottage's first renders.

## Consequences

- **New materials for buildings:** brick workshops, fieldstone cottages, plaster and timber houses, marble temples, a mage tower, and roofs of clay tiles, shingles, thatch or copper, all in the same painted style.
- **Download:** a set reaches the game only inside a building's GLB, about 0.3–0.7 MB for each set a building uses. The library itself is a build input, not a download.
- **Adding a texture:** add a recipe, run the converter with `--sheet`, look at the corners, render a swatch. The `procedural-buildings` skill lists the steps and the prompt rules learned here:
  - ask for perfectly even lighting with no hotspot;
  - ask for an exact number of rows;
  - attach the black stone for style.
- Some repeats will show on large surfaces: the plaster's fallen patches, the brick's dark bricks and the fieldstone's pale boulder. Windows, buttresses and timbers break most walls up, and the building script's per-block shading helps.
- **Provenance** is recorded in `assets/README.md` and the gitignored source `PROVENANCE.md`, with the hashes of each master.
