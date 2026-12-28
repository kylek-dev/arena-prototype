---
name: procedural-buildings
description: "Use when making a new hub building or structure from code (hall, chapel, tower, gatehouse, keep, guildhall, shop, bridge, wall section, monument) or a variant of the Black Stone Hall, when choosing or adding a stone colour palette, when converting a new texture (Gemini) into a tiling set or choosing one from the building texture library, or when changing scripts/hub/build_procedural_building.py. Covers the Blender build script, its stonework parts, tiling texture sets and palettes, coplanar-free geometry rules, sunlit placement in the hub, verification in game and the docs to update."
---

# Procedural hub buildings

The user's verdict on the first one, the Black Stone Hall: "This is PERFECT, INSANE love it!" ([ADR 0076](../../../docs/decisions/0076-procedural-black-stone-hall-pilot.md)). They want more buildings and structures made the same way, similar but with different colours and purposes. This skill is how.

**The idea.**

- **Offline.** A Blender script builds the whole building from code, headless.
- **Real geometry.** Every stone, moulding, reveal and roof course is solid geometry with bevelled edges.
- **Tiling textures.** Every surface wears a texture set tiled in world metres, so it stays sharp at any size. Meshy stretches one atlas over a whole building instead.
- **Baked occlusion.** Ambient occlusion is baked onto a second UV set.
- **No client changes.** The client just places the GLB from `assets/hub/buildings.json`.

## Files

| File | What |
| --- | --- |
| `scripts/hub/build_procedural_building.py` | Everything: materials, palettes, parts, designs (`BUILDINGS`), assembly, UVs, the occlusion bake, export, the `models.json` entry and review renders. |
| `scripts/hub/stone_variants.py` | Renders each palette on a sample wall into `assets/hub/source/qa/palette-<name>.png`, to choose colours. |
| `assets/hub/textures/black-stone*.jpg` | The user's black stone (Google Gemini): the wall texture every palette recolours. |
| `assets/textures/scenery/*.jpg` | CC0 Poly Haven sets (stone, planks, iron…), tinted for dressed stone, doors, iron, copper and gilt. |
| `assets/hub/textures/buildings/` | The texture library (ADR 0077): 24 sets and `sets.json`, from the user's Gemini textures. |
| `scripts/hub/convert_building_textures.py`, `make_tileable.py`, `texture_swatches.py` | Convert a master into a seamless set (recipes), stitch any image seamless, render the sets on lit panels. |
| `assets/hub/models/<id>.glb`, `models.json` | Output. The entry records size, triangles, palette, occlusion and `front`. |
| `assets/hub/buildings.json` | Placement: `model`, `at`, `facing`, optional `aside`. |

```sh
# Iterate on shape: 512 px occlusion, no renders, about 10 s.
~/dev/blender-5.3/blender -b --factory-startup --python scripts/hub/build_procedural_building.py -- <id> --fast
# Full build: 2K occlusion and review renders, about 30 s to 3 min.
~/dev/blender-5.3/blender -b --factory-startup --python scripts/hub/build_procedural_building.py -- <id>
# Every building, in one process: skips what hasn't changed (build-inputs.json), about 2 min if nothing did.
~/dev/blender-5.3/blender -b --factory-startup --python scripts/hub/build_procedural_building.py
# After an edit to the script that leaves the models alone: record them as current, about 3 min, no bakes.
~/dev/blender-5.3/blender -b --factory-startup --python scripts/hub/build_procedural_building.py -- --adopt
# Palettes on the sample wall, about 60 s for all.
~/dev/blender-5.3/blender -b --factory-startup --python scripts/hub/stone_variants.py [-- granite moss]
```

## Making a new building

1. **Brief.**
   - Agree the purpose (chapel, smithy, watchtower…), the palette and the lot with the user.
   - Show palettes with `stone_variants.py` before building if the colour isn't settled.
   - Add a palette to `PALETTES` for a new colour (below).
   - Pick a lot facing the sun (Placement).
2. **Design function.** Add `def my_building():` beside `black_stone_hall`. It returns `(trims, [(wall_solid, cutter), ...], front)`:
   - `trims`: one `Builder()` holding every bevelled part.
   - wall solids: plain `Builder(N)` boxes or prisms with `bevel=0`, each with a `Builder(M)` of recess cutters (or `None`). Give each builder its own block range (100000, 200000, …) so block numbers don't collide.
   - `front`: metres from the origin to the face the lot measures from (the hall's is its gate tower's face). The front faces −y in Blender; the origin is at ground level, at the middle of the main mass.
3. **Register** it in `BUILDINGS = {"id": {"design": fn, "palette": "name"}}`. Model ids are kebab-case.
4. **Iterate** with `--fast` and the review renders in `assets/hub/source/qa/<id>-{front34,front,gate,top}.png`. Use full builds and contact sheets to look at them.
5. **Place** it in `buildings.json`, run `./scripts/build-web.sh`, then take in-game stills (Verify).
6. **Test.** Add the id to the list in `meshy_buildings_stand_outside_where_bodies_walk_and_none_is_code_built` in `crates/arena-client/src/hub.rs`. Then run `cargo test -p arena-client hub` and `./scripts/check.sh`.
7. **Docs.**
   - A new ADR, or a section in ADR 0076 for a small variant.
   - `assets/provenance/hub-and-maps.md`: a paragraph with the texture sources.
   - `scripts/hub/README.md`: a model-table row.
   - `docs/scenarios/hub.md`: a scenario saying what to look at and that nothing flickers.
   - `docs/ui-review/hub.md`: a "pending human review" entry.
8. **Report** with stills. Don't commit unless asked.

Reuse the hall's parts and proportions, but vary the massing for each purpose: a chapel with an apse and a bellcote, a squat round-towered gatehouse, a long low guildhall with dormers, a market hall on arches. A new kind of part (a round tower, an arcade, a dormer, a spiral stair turret) goes in as a function beside the others, documented like them.

## Coordinates and parts

- **Axes.** Blender is z up. A building faces −y; the exporter turns that into glTF +z, the front the client expects.
- **`Facade(origin, right, normal)`.** One wall face, with `u` along it (rightward, seen from outside), `z` up and `t` out of it. `f.at(u, z, t)` gives a world point.
  - `f.prism(b, outline_uz, t0, t1, material)`: an outline in (u, z), from t0 back to t1 out.
  - `f.profile(b, section_tz, u0, u1, material)`: a (t, z) section run along the face.
- **Facades of a box** `x ∈ [−W, W]`, `y ∈ [−D, D]`:
  - front: `Facade((0,−D,0), X, −Y)`
  - back: `Facade((0,D,0), −X, Y)`
  - left: `Facade((−W,0,0), −Y, −X)`
  - right: `Facade((W,0,0), Y, X)`

**The `Builder` primitives:**

| Primitive | What it makes |
| --- | --- |
| `solid(points, extrude, material, bevel)` | Any planar polygon extruded. Edges sharper than `SHARP` are bevelled `BEVEL` (2.2 cm); the facets of curves aren't. |
| `box(lo, hi, material)` | An axis-aligned box. |
| `ring(path, profile, material, closed=False)` | A moulding swept round a counter-clockwise footprint, mitred at its corners (concave corners work). The profile is (out, up) pairs with the solid on its left; an open profile starts and ends at t < 0, inside the wall. |

**Stonework** (opening sizes: `w` width, `z` sill, `spring` where the arch starts, `R` arch radius; `R = w` is equilateral pointed, `R = w/2` round, larger `R` a lancet):

| Part | What it makes |
| --- | --- |
| `window(f, b, cut, u0, w, z, spring, R, d=0.28, mullion=False, hooded=True)` | A recess cut, long-and-short jamb stones, radial voussoirs, a sloped sill, a hood mould and leaded glass. `mullion=True` adds tracery: two lights and a ring. |
| `portal(f, b, cut, u0, w, z, spring, R)` | A doorway of two receding orders, ironbound oak leaves, iron lanterns either side. |
| `oculus(f, b, cut, u0, zc, r)` | A round window with a stone cross. |
| `belfry(f, b, cut, u0, z, spring)` | Twin louvred openings. |
| `buttress(f, b, u, width, stages, top_z)` | Stepped set-offs with capstones, a pinnacle on top. |
| `pinnacle(b, base, half, shaft, spire)` | Shaft, gablets, spirelet and gilt finial. |
| `pyramid(b, base, hx, hy, h, material)` | Spires and caps. |
| `corbels(f, b, u0, u1, top, spacing, …)` | A row of corbels. |
| `quoins(b, corner, n_a, n_b, z0, z1)` | Long-and-short corner stones. |
| `lining`, `hood`, `band`, `sill`, `tracery`, `lantern` | The pieces the parts above are made of. |

**Roofs.**

- `slate_courses(b)` lays the hall's slate courses. It uses the hall's `ROOF_OVER` and `roof_top()`; make a copy with its own numbers for a new roof.
- Course breaks must fall at `v = k × SLATE_COURSE`, measured from the origin along the slope's up direction. That is what makes the geometry's courses meet the generated texture's.
- `map_surfaces` snaps slate faces near the 45° roof planes to the exact plane. For another pitch, extend that snap, keeping `ROOF_SLOPE` consistent.

**Materials** (indices, also the roles library sets fill): `WALL` (palette-recoloured black stone, 5 m a repeat), `DRESSED` (trims, 2 m), `SLATE` (the roof: generated slate by default), `DOOR` (planks, upright), `IRON`, `GLASS` (generated leaded quarries), `COPPER` (verdigris), `GILT` and `BEAM` (the library's hewn plank, grain along u: lintels, posts, benches).

**Glass styles** (generated, chosen like a set: `"sets": {"glass": ...}`): `glass` (default, the hall's: reads as stained glass), `glass-clear` (diamond quarries, dark with a sky sheen: houses), `glass-square` (square panes). The library's `stained-glass` set is the richest stained glass, for chapels.

**Cottage parts** (ADR 0078): `cottage_window(f, b, cut, u0, w, h, z, shutters=True)` (a square leaded casement: recess, sill, oak lintel, frame with a cross, plank shutters on straps), `cottage_door(f, b, cut, u0)` (plank door deep in the wall, threshold, step, straps, ring), `roof_courses(b, pitch, top, eave_y, x0, x1, course, lip, material, offset, rounded)` (courses on any pitch; `rounded` gives quarter-round lips), `rod(b, p0, p1, r, material)` (liggers, spars, rails), `octagon(...)` (chimney pots, posts) and `rect(u0, z0, u1, z1)`. `fieldstone_cottage()` shows a thatched roof: a slab whose underside passes through the walls' top edges, ending in rounded eave noses, rounded courses, a ridge roll with points and crossed spars.

## Geometry rules (each one learned on the pilot)

- **No same-facing coplanar overlaps.** Two faces in one plane facing the same way flicker. Faces pressed together back to back are fine, being hidden.
  - Embed a part 2 cm into what it meets.
  - Make neighbouring parts differ in width: steps widen 5 cm a tread, kneelers stand 3 cm wider than the coping.
  - Raise a step 1 cm above a plinth it crosses.
  - At corners, let one side's merlons own the corner and stop the other side's against them, caps included.
- **Read the `SETTLED` line** the build prints: how many faces shared a plane with another and were sunk clear of it. A build that cannot part them fails and names the places.
- **Cutters must not overlap each other.** Overlapping cutters once made the exact boolean delete a whole wall. `use_self` is now on and the build raises if a wall loses faces, but keep cutter outlines apart anyway: a hood or recess must clear the string course and the next window.
- **Clear the courses.** Check every opening's top (the `apex()` of the hood's outer offset) against the string course and cornice heights before building. On the hall: ground windows reach 4.84 against a string course at 5.74; upper windows 9.58 against corbels at 9.95.
- **Mind the roof.** Things on a tower's sides must clear the roof line, `roof_top(y)`: the roof climbs the tower, so the side oculi were dropped.
- **Louvres slope down and out.**
- **Ring profiles go counter-clockwise** in (t, z), with the solid on the left.
- **Triangulate** n-gons before export (`assemble` does), or the exporter can't make tangents.

## Palettes and textures

`PALETTES[name]` holds:

- `wall`: `None` (the black stone as it is) or `(blocks, mortar)` sRGB means. `recoloured()` moves each to its colour, keeping its painted shading; the mortar is told apart as warm pixels.
- `dressed_lift`: trims as a multiple of the blocks' mean. Above 1 means lighter trims; pale stone wants about 0.85.
- `slate`: `None`, or a target mean for the roof.
- `door`, `iron`, `copper`, `gilt`: tints.

Existing palettes: `black` (the hall), `granite`, `sandstone` (brown slate), `red-sandstone`, `limestone`, `moss`, `blue-slate`. All but `black` have been sampled on the wall only, not on a building in game.

- **Colours need nothing from the user.** Recolour in a palette and sample it with `stone_variants.py`.
- **Mortar blotches.** The black stone's warm grime smudges count as mortar, so a mortar far from the blocks' colour (charcoal blocks with gold mortar) shows blotches. Keep the mortar near the blocks' family.
- **The texture library** ([ADR 0077](../../../docs/decisions/0077-building-texture-library.md)): 24 converted sets in `assets/hub/textures/buildings/`, catalogued in `sets.json` with kind, `metres` (x, y) a repeat (often non-square), `courses` a repeat, roughness, metallic and a note. Walls: `fieldstone`, `moss-ashlar`, `ashlar`, `brick`, `plaster`, `marble`, `dark-arcane`. Trim: `dressed-stone`, bands `frieze-knot`, `frieze-vine`. Roofs: `clay-tiles`, `shingles`, `slate` (8 rows), `thatch` (3 courses), `copper-seam`. Wood: `oak-planks`, `oak-planks-runes` (glow map; a band, mapped once up a door), `beam` (one plank, grain along u), `plank-siding`, `wicker`. Also `wrought-iron`, `gold-filigree`, `stained-glass`, `canvas`. Plus `trim-stone` (a trim sheet: eight 128-row strips, named in its `strips`) and `decals` (16 pieces with alpha, [ADR 0080](../../../docs/decisions/0080-trim-sheet-and-decals.md)). Swatches: `texture_swatches.py` (skips the decals).
- **Using library sets** (first done on the fieldstone cottage, [ADR 0078](../../../docs/decisions/0078-fieldstone-cottage.md)): give the `BUILDINGS` entry `"sets": {role: set}` (or `{role: {"set": name, "saturation": 0.45}}` to calm a busy set; the cottage's fieldstone uses 0.45) (roles: `wall`, `dressed`, `slate` = the roof, `door`, `iron`, `glass`, `copper`, `gilt`, `beam`). `material_rows()` swaps them in with their x/y metres, roughness, metallic and glow; library sets keep their colours, except `dressed`, tinted to the palette (`"dressed": sRGB` in the palette, as `cottage` does). For a roof other than 45°, add `"roof": {"pitch": p, "snap": tol}` (snap ≥ the course tilt, about 0.3 for a 7 cm lip on 0.5 m courses), `"shuffle": True` for thatch-like sets whose features would line up course to course, and `"wrap": True` so curved roof faces (rounded eaves, course lips, the ridge roll) are mapped with the slope's axes and the texture runs on over them (mapped facet by facet, curves come out banded). Lay the courses with `roof_courses()` at `metres[1] / courses`. The models.json entry records each role's set and metres. Recolouring library sets; recolouring a set's joints separately needs its own mask (the black stone's `mortar_mask` reads warm pixels; moss-ashlar's moss is yellow-green and would count as mortar).
- **A new texture** (one the library lacks): ask the user to make it with Google Gemini. Prompt rules learned on the library:
  - attach the black stone as the style reference;
  - say "seamless tileable on all four edges", square, straight-on, hand-painted high-fantasy game texture;
  - say "perfectly even, flat lighting: no hotspot, no vignette, no darker corners" (the gold came with a hotspot that broke its tiling);
  - give an exact number of rows or panels, and say the top and bottom edges fall in a joint or shadow line;
  - for materials with real-world scale (cloth weave, thatch), describe how they look from a few metres away, not up close (the first canvas came back as basket weave; the first thatch as fur);
  - keep separate features (stripes, timbers, ridges, folds) out of the texture: they are geometry or recolours.
- **Converting one:** add a recipe to `scripts/hub/convert_building_textures.py` (measure courses and panel spacing first: dark-line positions along each axis and whether one half copies the other), run it with `--sheet DIR`, look at every `-corner.jpg` (where four copies meet), render the swatch, then record the master's SHA-256 in the gitignored source `PROVENANCE.md` and the set in `assets/provenance/hub-and-maps.md`. Stitch overlaps must be whole courses or panels, two courses for a stagger.
- **Generated sets** (`slates`, `leaded_glass`) are numpy functions of `(target)`. Their rows run bottom to top, Blender's order, with +y up in the normal map.

## Weathering

`"grime": True` in a `BUILDINGS` entry adds the baked weathering layer ([ADR 0079](../../../docs/decisions/0079-building-weathering-layer.md), `grime_layer()`): upright `WALL` faces copied 1 cm proud, wearing one alpha-blended texture on UV1. It holds a damp foot (to about 70 cm), dark washes under whatever overhangs within 1.5 m (rays straight up; the roof's `SLATE` doesn't count), and faint dust.

- **Not in the occlusion map.** Bevy darkens only indirect light with occlusion, so grime there vanishes in sun.
- **Keep the foot below the sills**, or the washes under them are lost in it.
- **Keep features a few texels wide.** The layer has about 50 texels a metre at 1024 px on the cottage, and thin drips vanish in busy painted stone.
- **Cost.** Its PNG is about 0.6 MB, and the rays add about 50 s to a full build.

## Trims and decals

[ADR 0080](../../../docs/decisions/0080-trim-sheet-and-decals.md).

- **Trims.** `"trims": [{"strip": "rope", "z": (bottom, top)}]` turns every upright `DRESSED` face lying within that band into `TRIM`, mapped to the strip (`apply_trims()`). Strips: `cornice`, `dentils`, `rope`, `acanthus`, `string-course`, `arcade`, `chevron`, `knotwork`. The painted relief is deep: use flat faces, not carved ones. A 10 cm band shows the rope as a fine twist; the wide strips (acanthus, arcade, knotwork) want a frieze band of 30 cm or more. The hall wears rope and dentils, the cottage's chimney caps the string course.
- **Decals.** `"decals": [{"pieces": [...], "count": n, "where": ..., "z": (lo, hi), "below": [materials]}]`, placed by `place_decals()` from a fixed seed. `where`: `wall`, `foot`, `base`, `under` (top edge below a sill, lintel or cap, found by a ray up) or `ground`. Copy `COTTAGE_DECALS` to start.
  - Every wall decal is checked by rays from its corners to lie on one flat stretch of `WALL`, so it crosses no opening or quoin, and cut-out decals don't overlap one another.
  - **Cut-out pieces** (moss, lichen, cracks, spall, chips, fern, nest, leaves) are alpha-mask quads 1.5 cm out (over the grime) or 2 cm above the ground. Masks draw opaque, so nothing sorts or flickers.
  - **Soft pieces** (stains, soot, rust, mud) are baked into the grime layer, so they need `"grime": True`. Two blended layers at nearly one depth would swap order and flicker.
  - A rule needing a rare spot (rust under the lantern) seldom places: random points rarely land there. Write a targeted rule if one is wanted.

## Placement

The hub's sun is the lighting preset's key light (`assets/lighting.json`), turned by `assets/hub/look.json` `keyAngles` in the hub. It shines from the south-west: light travels toward +x and −z, and +z is south, toward the arrival rows.

- **Face south or west.** Only fronts facing south (`facing` 180) or west (270) are lit. A front facing east or north stands in permanent shadow and can't be judged: the pilot's first lot, facing east, had to move.
- **The hub** ([ADR 0195](../../../docs/decisions/0195-black-minster-hub.md), `planning/HUB-PLAN.md`): one close under the Black Minster, `assets/hub/town.json`'s areas. Its light is `assets/hub/look.json`'s. `buildings.json` lists what stands where. The town of ADR 0081 is gone; `town_designs.py` and `districts/` with it (their parts are in Git's history), and designs now live in `minster_designs.py` and `close_designs.py`. What this skill says of the town's lots, districts and wall is how it was done there.
- **Lots.** A building's face stands `front + 0.8 m` (`RECESS`) behind `at`. Put `at` on the edge of the street or square it faces, so its doorway's plan reaches into it. Street furniture (`"centre": true`) stands with its middle at `at`, inside the walkable area, its blocks keeping bodies out.
- **Footprints.** Work out each model's extent (walls plus jetty, eaves and verge: `models.json` `size`) before placing it, and keep 0.5 m between neighbours' eaves and 2 m inside the town wall.
- **Tests guard it.**
  - `nothing_solid_but_the_fountain_reaches_where_bodies_walk` checks each building's camera solids below 2.4 m, or its whole box without a plan, against every walkable rectangle.
  - The rules' `every_street_square_and_room_of_the_town_is_reachable_from_the_arrivals` checks reachability.

## Town buildings, interiors and collision

The town's shared parts and the market quarter live in `scripts/hub/town_designs.py`, and each later district in its own `scripts/hub/districts/<district>.py`. The build script runs them into its own namespace, in that order (districts by name), so a district file uses every earlier part. Start a new district as a new file there. `town_house(W, D, G, E=…, J=…, door=…, windows=…, interior=…, extras=…)` makes a whole building; the tavern (`gilded_tankard`) is the hand-built example. Every pattern here was verified on the market quarter.

**Shell.**
- **Hollow walls.** One closed `Builder.ring` with a rectangular profile from the skirt (−0.6 m) to G (`shell`). Doors and windows cut through it with exact booleans.
- **Jetty.** Under a jettied storey the walls stop 3 cm into it, clear of the joists' tops. A flush storey or gable sits exactly on the walls, or their faces overlap in a band.
- **Upper storey.** A solid plastered block from G to E. Its underside is the room's ceiling; beams hang 0.3 m under it with their ends in the walls.
- **Single storey.** An enterable one gets a planked ceiling slab at G instead.

**Openings.**
- **Doors.** `open_door` (round arch) or `open_square_door` (oak frame), at least 3.0 m wide and 3.0 m high. Grow the cutter 0.32 m beyond the opening and fill the band with lining stones, so no stone face lies in a cut face.
- **Door leaves** fold back flat against the room-side wall, 2–10 cm into the room: inside the bodies' 0.45 m margin, so no one snags.
- **Windows.** `town_window(..., through=True)` cuts through the wall so light and sight pass both ways. Keep the inner lintel at t ≤ −T + 0.25, off the glass's plane.
- **Before cutting, check the room's layout.** Windows hid behind shelves, a stair and folded door leaves until they were moved.

**Framing.**
- **Corners.** `framing` runs its plates and corner posts 7 cm past each face's ends, so they wrap the corner. The faces either side of a corner take different `lift`s (0 and 12 mm), so their plates' tops never coincide.
- **Shutters.** With shutters (`shuttered`), posts stand clear of them, at `w + 0.26` from the window's centre.

**Parts that hang or overhang.** A forge hood stepped out from the wall in the wall's own material read as a floating shelf. Give an overhanging part visible supports (piers, brackets, corbels) and a material that contrasts with what is behind it.

**Inside.**
- **Frames.** Furnish through `Frame`s, one a wall: `a` along it, `d` into the room. `fr.box` and `fr.rect` give geometry and plan rectangles in the same numbers.
- **Parts:** `counter`, `shelves` (stock keeps clear of the uprights), `dining_set` (table, benches and one block), `barrel`, `crate`, `hearth` (FIRE embers and flames), `stair` (one sawtooth solid; stacked step boxes flicker; newels 2.5 cm proud of its side), `rug`, `wall_banner`.
- **Lanes.** Keep a lane at least 2.5 m wide from the door to the focal point (bar, counter, forge) and 1.6 m between blocks. Leave the vendor's lane behind a counter open at one end.

**Collision plan** (a design's fourth return value, Blender axes; written to `models.json` `plan` in glTF space):
- **`interior` and `doors`.** Walkable rectangles. A door's runs from `DOOR_OUT` (1.45 m) past the lot's front line to `DOOR_IN` (1.25 m) into the room (`front_door_area`). The plan generator refuses less than 1.2 m.
- **`blocks`.** Every piece of furniture, stair and hearth, and every street prop.
- **`solids`.** Camera boxes: `plan_walls` splits the front wall round its doorways and adds a lintel box from above the arch, plus one roof box from G over the eaves. Below 2.4 m no solid may touch a walkable rectangle.
- **Sealed houses.** A wall box from the ground and the roof box. Never an awning, sign, lamp or piece of furniture.
- **The town is walkable everywhere** (ADR 0084): `town.json`'s `"open"` areas cover the inside of the wall and the camp. Every solid starting below 2.4 m becomes a block in the rules, and a model without a plan blocks its whole footprint. So a building's ground solids are exactly what stops bodies: a porch, buttress or oven left out of the solids can be walked through.
- **`anchors`.** `kind`, `at` and `dir` (`bar`, `vendor`, `hearth`, `gather`, `forge`, `quest-board`, `lectern`), collected into `assets/hub/anchors.json`.

**Wiring.**
1. Add the lot to `buildings.json`, and any street or square to `town.json`. Put a new paved area before the `"open"` areas: the client test pairs the paved areas with the plan's first areas in order. Work out each footprint first, from the plan's ground solids in `models.json`. `build_town_plan.py` refuses ground footprints that overlap; props may stand under eaves.
   - **Lot facing.** `facing` 180 puts the front to +z (south) with the body north of `at`, 0 the reverse, 90 front east (body west), 270 front west (body east). The front wall stands `RECESS` (0.8 m) behind `at`; a prop meant for the recess goes about 0.4 m in front of the wall, on the street side of it.
   - **Many lots at once.** Script the layout with an overlap check against everything placed (the wards were laid out by a script that reran from saved copies of both files), and render `target/stills/map.py` to see it.
2. Run `python3 scripts/hub/build_town_plan.py` (regenerates `crates/arena-sim/src/hub_plan.rs`).
3. Run `cargo test -p arena-sim hub` and `cargo test -p arena-client --lib hub`.
4. Before the user plays: `./scripts/build-web.sh`, and rebuild the world and door images (the digest changed).

**Round and tapered parts** (`districts/guild.py`, verified on the mage tower and gatehouse):
- **`frustum(b, centre, r0, r1, z0, z1, material, n)`** makes tapers and cones (`r1 = 0`).
- **`round_face(r, k, n, centre=…)`** gives a `Facade` on face `k` of an n-sided round solid, for windows, doors, corbels and merlons. Pass the solid's centre: without it, the gatehouse's tower parapets were built round the origin, inside the gate block, and the build showed 472 flush pairs.
- **Crenellations.** Merlons and crenels overlap at their ends: alternate their foot heights and depths by millimetres.

**Decals stay outside.** `place_decals` skips any wall face whose point 30 cm outward lies in the plan's `interior`. An enterable design needs its `interior` rectangles right for that, as well as for the rules.

**Layered small parts.** Many thin overlapping parts on one surface (notices on a board) need layers: put each part one layer above everything it overlaps, with layers 9 mm apart. The build parts whatever is nearer than 1.8 mm.

**Canvas and tents** (`districts/tourney.py`, verified on the pavilions, marquee and grandstand):
- **Canvas.** Map the `cloth` and `plaster` roles to the user's `heavy-canvas` set and stripe with `CLOTH` (the palette's colour); `tent_sets(palette)` gives the tents' whole set map. Hems (`hem`), seam bands and crowns are thin strips of the trim roles, 12–18 mm out, alternate ones 4 mm apart.
- **Round tents.** `canvas_ring(b, centre, r0, z0, r1, z1, n)` makes thin gores round an axis, each a colour in turn: drums, frustums and cones. Neighbouring gores overlap where their thicknesses meet, so their end faces must not line up: lift alternate gores' ends by 4 mm (without that, a drum's 16 top faces were all flush pairs).
- **Straight canvas.** Walls are boxes 1 m wide, alternating colours. Run the front wall between the side walls, not over their ends: a shared corner square made coplanar faces.
- **Roof stripes.** Make them thin quads extruded straight down: neighbours' side faces then face opposite ways.
- **Valances** (`valance`, `straight_valance`): end them 2 cm short of the roof's ends. Flush ends made pairs with the end stripes.
- **Ground.** A tent's drum starts at `SKIRT`. A marquee stands on a plank deck with skirting boards down to `SKIRT`, the deck's top at `FLOOR_Z`.

**A gate in the town wall** (ADR 0083): a building may stand in the wall only as the gate. `buildings.json` marks it `"gate": true`, and `hub.rs` `GATE_HALF` is the wall's gap, which its towers must cover. Its plan's passage is a room with a doorway out of each face, reaching 1.2 m into the street on each side.

**Dressing with the user's models** (ADR 0084):
- **Inserts.** A plan's `inserts`: `[(model, (x, y, z), yaw_deg, tint or None)]` imports `assets/hub/models/<model>.glb` there and joins it into the building; a tint multiplies a copy of its colour texture (sRGB 0–255, (255, 255, 255) unchanged). The model must be built first (`build_hub_models.py`). Add a block for it yourself. The training dummy stands in the forge and the champion's pavilion; the herb bundles hang in the apothecary.
- **Name clashes.** Every design file runs into one namespace, so a later file's function silently replaces an earlier one of the same name: the wards' `buttress` broke the guild's (now `stepped_buttress`). Grep for a part's name before adding it.

**Trims and gold** (ADR 0084):
- **Fitted bands.** A building's `"fit": {role: (v0, v1)}` maps every upright face of that role to just that strip of its set, across its short side (up it when the face is tall and narrow), with square texels. The `embroidered-trim` set has a scroll band at (0.27, 0.73) and a chain border at (0.025, 0.13); the tents map `wall` (EMBROIDERY) and `copper` (HEM) to them.
- **Recoloured grounds.** A set role `{"set": ..., "ground": sRGB}` recolours a set's red ground (the embroidery's) to that colour, keeping its shading: the blue tents wear blue embroidery.
- **Fire is never modelled.** No glowing cones or blocks for flames: call `effect("fire", at, bed_width)` over a hearth's, forge's or brazier's coals, or `effect("candle", at, flame_height)` on a candle (about 0.07), at the top of the coals or wick (ADR 0086). The game draws real flames, sparks and a flickering light there (`crates/arena-client/src/fire.rs`). Glowing coals stay modelled in `FIRE`, and so do glows meant to glow (lamps behind glass, crystals, a brew). Never use `FIRE` as an ordinary colour.
- **Organic things are the user's.** Sacks, plants, food and hay: use the user's Meshy models as inserts, or ask them for one; don't build rounded-box blobs.
- **Gilt** wears `gold-filigree` everywhere. Never a large flat gold block: use `finial(b, x, y, z, s)` (collar, ball, spike), `kite_shield` for arms (gilt rim, painted field, gilt cross), and frame plaques in moulded stone.

**Flicker check.**
- **The build parts faces that share a plane** (`scripts/hub/flush_faces.py`; the `SETTLED` line counts them, a build that cannot fails): the lesser face sinks 3.5 mm into its own solid. Lay things on others by 2.5 mm or more to keep the order you want.
- **Between models:** `uv run --no-project --with numpy==2.2.6 python -m unittest discover -s tests/unit -p test_hub_flush.py`.
- **Hairs.** Long ledges, laps and open joints 1 to 5 cm wide also flicker from 15 m on, being under a pixel wide, most of all when a lamp lights them from below (the forge's slate laps, 2026-12-25). Leave them to the texture, make them 8 cm or more, or fill the joint. No check finds these: turn the camera in the game.

**Workflow.**
- **Build times.** Fast builds take about 10 s. A full build takes about 30 s to 3 minutes: the occlusion bake (CPU; the GPU was no faster here) and the review renders (EEVEE in software under WSL) are most of it, and each build prints `TIME` lines per stage. Queue full builds in the background.
- **Rebuilding the town.** Run the script with no ID: it skips every model whose inputs match `assets/hub/models/build-inputs.json` and prints why it builds the rest. Commit `build-inputs.json` with the models. An edit to the script itself rebuilds everything; if the edit leaves the models alone, run `-- --adopt` instead. Keep designs repeatable: draw random values in a fixed order (by block number, by sorted position), never in a set's or the mesh's face order, or the build record never matches.
- **Don't edit the design files while a queue runs:** each queued build reads them all when it starts, so an error in any district file breaks every queued build. Run `python3 -m py_compile` on a file before saving it beside a running queue.
- **Shared textures.** Each export moves its images into `assets/hub/models/textures/` (ADR 0082). Copying a GLB elsewhere needs that folder too.
- **Memory.** WSL is capped at 20 GB (`.wslconfig`). A software-rendered still can balloon: once four ran in parallel beside a bake, and once a single still grew to 30 GB. Each time the VM crashed, which also wipes `/tmp`. Take every still through `scripts/hub/proclab-still.sh` (an 8 GB cap and a 5-minute timeout), one at a time, never beside a full build. Keep work in progress in the repo, not the scratchpad.
- **Stills without a web build.** Copy the GLBs into `web/public/assets/hub/models/` and rebuild `arena-proclab` (it compiles the client's hub code), then take stills. The review renders `door` and `inside` show the sightline in and the room.

## Verify

1. Look at the review renders: shapes, proportions, nothing floating or clipping.
2. Run `./scripts/build-web.sh`. Then build `cargo build --release -p arena-proclab` and take stills:
   `scripts/hub/proclab-still.sh ex,ey,ez,tx,ty,tz f.png`
   Take a far view from the fountain, a three-quarter view, a close-up of the entrance, and one beside a Meshy building for scale. The software renderer takes about 15 s a still.
3. Run `cargo test -p arena-client hub` and `./scripts/check.sh`.
4. The user's browser runs the Docker stack on https://localhost:8443. Caddy serves `dist/` directly, so a hard refresh shows the new building. The world server needs a rebuild only if `arena-sim` rules changed.

## Budget and limits

- **The hall:** 89k triangles and 8 materials. Its GLB is 14.8 MB: 12.5 MB of geometry (180k flat-shaded vertices with float position, normal, two UVs, tangent and colour), against 2.3 MB of textures.
- **The cottage:** 12k triangles and 7 library sets; its 3.4 MB GLB is mostly textures (1K each). A small building costs little.
- **Size is geometry.** Bevy 0.20 can't load `KHR_mesh_quantization` or `EXT_meshopt_compression`. If size matters, drop the exported tangents (Bevy can generate them, saving about 2.9 MB) before cutting detail.
- **Aim for about 100k triangles a building.** Bevels and arcs cost the most: voussoirs have three arc samples, rings 14 segments.
- **Occlusion mean.** The occlusion entry's `mean` counts the atlas's empty texels, so 0.42 is normal here, not dark.
