# Hub art tooling

The dressed hub ([ADR 0063](../../docs/decisions/0063-dressed-hub-town-square.md)):
floor textures and finished models, built offline, and the layout that places
them, arranged by hand in Blender.

| Script | Runs in | Does |
| --- | --- | --- |
| `prepare_hub_tiles.py` | Python 3.12 with Pillow and NumPy | `assets/hub/source/tiles/*.png` → `assets/hub/textures/*.jpg`, and a derived normal map for the town wall's black stone |
| `build_hub_models.py` | Blender 5.3, headless | raw Meshy downloads (`assets/hub/source/meshy/`) → `assets/hub/models/*.glb` and `models.json`, with review renders in `assets/hub/source/qa/` |
| `hub_layout_blender.py` | Blender, interactive | the **Hub** tab: load, arrange, check and export `assets/hub/layout.json` |

The `assets/hub/source/` folder is gitignored: concepts, raw downloads and
review renders stay local. Provenance is in [assets/README.md](../../assets/README.md).

## Arranging the hub in Blender

1. Open Blender, then in the Text Editor open
   `\\wsl.localhost\Ubuntu-24.04\home\kskel\pitborn\scripts\hub\hub_layout_blender.py`
   (from WSL: `scripts/hub/hub_layout_blender.py`) and press **Run Script**.
2. In a 3D view press **N** and pick the **Hub** tab, then **Load layout**.
   It builds the "Hub Layout" scene from `assets/hub/layout.json`: the pieces
   in "Hub Pieces", and a locked reference in "Hub Reference" (the floor, the
   walkable edge as a red band, the fountain's column and the planters in
   yellow, the training posts and the blue arrival area).
3. Move (G), turn (R Z) and scale (S) pieces. Shift+D or Alt+D duplicates;
   a duplicate exports as another piece. **Add at cursor** places a model.
   Snapping to vertices (Shift+Tab, snap to Vertex) helps close gaps.
4. **Check** selects pieces whose base reaches the walkable square (inside
   the red band). Only the fountain stands inside, on its column at the
   origin, at its built size. It also selects pairs of pieces whose surfaces
   lie flush on each other (two copies overlapping in line, say), which
   would flicker in game: nudge one a few centimetres.
5. **Export layout** writes `assets/hub/layout.json`; it refuses while Check
   finds problems. Save the .blend anywhere you like (it is only a
   convenience; the JSON is what the game reads).
6. Rebuild and reload: `./scripts/build-web.sh`, then refresh the page.
   `cargo test -p arena-client hub` runs the same checks as **Check**.

Only placement lives in the file. The floor (avenues, kerbs, yard, mosaic,
grass, planters and their trees) and the camera's enclosing blocks are drawn by
`crates/arena-client/src/hub.rs`; the reference in Blender mirrors them.
Rotate pieces about the vertical only unless a slope is intended: the
footprint check reads each piece's base.

## Rebuilding a model

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/build_hub_models.py -- town-gate

Each model is scaled to metres, repaired where its recipe says, has flush
parts lifted apart (the build fails if a z-fighting pair is left), and is
exported with JPEG textures. Reload the layout in Blender afterwards.

## Procedural scenery

The client can build walls, corner towers and gates from
`assets/hub/scenery.json` ([ADR 0066](../../docs/decisions/0066-procedural-scenery.md)).
The file has no pieces since the user cleared the hub for new art
([ADR 0071](../../docs/decisions/0071-clear-the-hub-for-new-art.md)). Edit the file
and rebuild the client. Positions are `[x, z]` in metres on the ground (x
east, z south, the fountain at `[0, 0]`); the walkable square reaches 40 m
each way and nothing may stand inside it (a test checks every piece).

| Kind | Fields | Notes |
| --- | --- | --- |
| `wall` | `from`, `to`, `height` | The dressed face is on the right of the direction from `from` to `to`, so list walls clockwise to face them inward. Battlements add about 2.8 m to `height`. |
| `tower` | `at`, `radius`, `height`, `roof` | `height` is to the foot of the corbelled head. `roof` is `"tiles"` or `"slate"`. |
| `gate` | `at`, `facing`, `width`, `height`, `open` | `at` is the middle of the arched face at the ground. `open` leaves the arch clear; `false` hangs doors. |
| `house` | `at`, `facing`, `width`, `depth`, `roof` | `at` is the middle of the front wall. Timber-framed, two floors. |
| `building` | `trade`, `at`, `facing`, `width`, `depth`, `roof`, optional `floors`, `wash`, `shared` | A town building ([ADR 0068](../../docs/decisions/0068-hub-buildings.md)). `trade` is `tavern`, `guildhall`, `shop`, `armorer` or `townhouse`. `at` is the middle of the ground floor's front face; jetties, eaves, signs and awnings stand up to 2 m in front of it. `floors` (1–3) counts the timber floors over the stone one (default 2 for taverns and townhouses, else 1). `wash` is the plaster's colour: `sand` (default), `ochre`, `rose`, `sky` or `leaf`. `shared` lists the sides, `left` and `right` as seen from the front, that stand against a neighbour and are built plain. |
| `belfry` | `at`, `facing`, `size`, `height`, `roof` | A square bell tower with a clock and an open belfry under a spire. `at` is the middle of its front face; `height` is to the belfry's cornice, and the spire adds about 1.35 × `size`. |

`house`, `building` and `belfry` still parse and build, and the look-development
lab uses them, but the hub places no code-built building since
[ADR 0070](../../docs/decisions/0070-meshy-buildings-by-default.md) (a test checks it).

`facing` is a compass bearing in degrees: 0 north, 90 east, 180 south, 270
west. `seed` changes how the stones fall. `replaces` lists model ids from
`layout.json` that the scenery stands in for; take an id out and the models
come back. The Blender layout tool does not show scenery yet.

To see a change without a browser, after `./scripts/build-web.sh`:

```sh
cargo run -p arena-proclab -- --client hub --eye -6,7,30,0,4,-20 --out hub.png
```

To try another scenery file without rebuilding, name it in `ARENA_SCENERY`
(native stills only; the web build always embeds `scenery.json`):

```sh
ARENA_SCENERY=/path/to/try.json cargo run -p arena-proclab -- --client hub --eye 8,9,22,-42,6,-4 --out west.png
```

### Baked ambient occlusion

A model with `"occlusion": <size>` in `MODELS` gets ambient occlusion baked
in Cycles onto its own UVs, with a ground plane under it, and exported as the
glTF occlusion map ([ADR 0069](../../docs/decisions/0069-lighting-pass-and-graphics-quality.md)).
`OCCLUSION_DISTANCE` (2.5 m) sets how far a surface looks for cover and
`OCCLUSION_STRENGTH` (75%) how much of the darkening is kept. The bake takes
about 80 s on the CPU for the 150k tavern. `models.json` records the map's
size and mean value. The game's Ambient occlusion graphics setting switches it.

### Procedural buildings (pilot)

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/build_procedural_building.py [-- --fast]

Builds the Black Stone Hall ([ADR 0076](../../docs/decisions/0076-procedural-black-stone-hall-pilot.md))
from code. The script works in five steps:

1. **Geometry.** Every wall, moulding, window stone, buttress and roof
   course is real geometry. `Facade` places shapes on a wall face in
   (u along, z up, t out). `lining`, `window`, `portal`, `oculus`,
   `buttress`, `pinnacle` and `quoins` make the stonework, and
   `Builder.ring` sweeps mouldings round the footprint.
2. **Cut-outs.** Recesses are boolean cuts in the wall solids.
3. **Textures.** They tile in world metres (UV0), and each dressed stone
   gets its own offset and shade (COLOR_0).
4. **Occlusion.** A 2K map is baked onto a second UV set (UV1).
5. **Export.** The script writes the GLB and its `models.json` entry, and
   renders review views into `assets/hub/source/qa/`.

Each building is a design function plus a palette (and optionally library
sets by role, `sets`, and its roof pitch, `roof`): `BUILDINGS` maps an
id to them, and `-- ID` builds just that one. `PALETTES` recolours the
user's black stone (blocks and mortar separately) and tints the other sets.
`stone_variants.py` renders every palette on a sample wall into
`assets/hub/source/qa/palette-<name>.png`:

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/stone_variants.py [-- PALETTE ...]

How to design a new building is in the project skill
`.claude/skills/procedural-buildings/SKILL.md`.

`--fast` bakes a 512 px map and skips the renders: about 10 s, against
about one to three minutes for a full build.

**Unchanged models are skipped.** With no ID the script builds every
building in one Blender process, and builds only what changed: about two
minutes when nothing did, against some 90 minutes for all 51.
`assets/hub/models/build-inputs.json` (committed) records, for each model:

- **`inputs`:** a digest of this script, the spec, palette, texture sets
  and collision plan, and the mesh the design makes. The mesh counts as its
  faces (material, block, corners' positions, UVs and colours) in any
  order, since wall cuts order them differently each run.
- **`files`:** the files the build read (textures, inserted models' GLBs)
  and their digests.
- **`glb`:** the digest of the GLB it wrote.

Any difference rebuilds the model, and each build prints why
(`BUILDING id - reason`, or `UNCHANGED id`).
- **`--force`** rebuilds anyway.
- **`--adopt`** records the models as they stand without baking. Use it
  after a change to this script that leaves the models alone (the review
  renders, comments): an edit to the script otherwise rebuilds them all.
  It takes about three minutes for all 51.

Each build prints `TIME stage seconds` lines. On a 9800X3D the
occlusion bake is about 20 s for a house, and the review renders about
25 s (16 EEVEE samples; WSL renders EEVEE in software). The GPU did not
help: CUDA baked the bakery's occlusion in 16 to 53 s, against 20 s on the
CPU, with the Windows desktop and the game sharing the card. The `FLUSH` line it prints lists
same-facing coplanar faces from different solids that share area (measured
by clipping the two polygons, not by their bounding boxes); set
`FLUSH_DETAIL=1` to print each pair's materials and extents. A few are
hidden contacts (under a roof slab, inside a lantern); any other is
flicker.

### The town ([ADR 0081](../../docs/decisions/0081-hub-town-master-plan.md))

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/build_procedural_building.py -- gilded-tankard [--fast]
    python3 scripts/hub/build_town_plan.py [--check]

- **Designs.** `town_designs.py` holds the town's shared parts and the market quarter, and each later district has its own file in `districts/` (`craft.py`, …). The build script runs them into its own namespace in that order, so a district can use every earlier part. `town_designs.py` holds:
  - `town_house`: hollow walls, an optional jettied, timber-framed upper storey, a roof with dormers and chimneys, an open or closed front door, windows, and an interior callback;
  - the tavern;
  - the row houses;
  - the street furniture (`prop`).
- **Collision plans.** A design may return a fourth value: its collision plan, in Blender axes. The build writes it to `models.json` under `plan`, in glTF model space:
  - `interior` and `doors`: walkable rectangles;
  - `blocks`: furniture obstacles;
  - `solids`: camera boxes;
  - `anchors`: NPC and interaction points with a facing.
- **The town plan.** `build_town_plan.py` places every plan as the client places its model (`buildings.json`; `centre` places street furniture by its middle), adds `assets/hub/town.json`'s streets and squares, and writes:
  - `crates/arena-sim/src/hub_plan.rs`: the rules' walkable areas and blocks, each with its top: a solid's own, a furniture block's measured from its model (as are street models without a plan, [ADR 0169](../../docs/decisions/0169-hub-fountain-and-planting-as-they-look.md)) by `block_heights.py` (run it alone to list them), or too tall for a building's whole footprint ([ADR 0141](../../docs/decisions/0141-standing-on-low-obstacles.md));
  - `assets/hub/anchors.json`.
- **Stations** ([ADR 0193](../../docs/decisions/0193-hub-stations.md)). `assets/hub/stations.json` places the mirror and the forge: `at` is the model's middle, `facing` where its front looks (0 north, 90 east; any angle), `reach` how far from its footprint's edge it can be used. Its model is measured in small pieces, those above 0.7 m too tall to stand on.
- **Checks.** It refuses a doorway that doesn't reach 1.2 m into its room and a street, and two buildings whose solids overlap in plan.
- **When to rerun it:** after moving a building or a station, changing a plan or rebuilding a model with blocks. Then rebuild the world server: clients compare the map's digest.

### Shared textures ([ADR 0082](../../docs/decisions/0082-hub-models-share-textures.md))

    python3 scripts/hub/share_textures.py [GLB ...] [--check]

- **What it does.** It moves the images embedded in hub GLBs into `assets/hub/models/textures/<hash>.<ext>`, one file per distinct image, and points each GLB at them by URI. A texture shared by many buildings then loads once.
- **When it runs.**
  - The procedural build runs it on every model it exports, then deletes textures no model uses.
  - Run it by hand after adding a GLB from elsewhere.
  - `check.sh` runs `--check`.

### In-game stills

    scripts/hub/proclab-still.sh EX,EY,EZ,TX,TY,TZ OUT.png [MAX_MEMORY]

- **What it does.** It takes one still with `arena-proclab` (build it first) under a memory cap (8 GB by default) and a 5-minute timeout. A runaway render then dies alone instead of exhausting WSL.
- **How to run it:** one at a time, never beside a Blender full build.

### Building texture library

    uv run --no-project --python 3.12 --with pillow==11.3.0 --with numpy==2.3.3 \
        --with scipy==1.16.2 python scripts/hub/convert_building_textures.py [NAME ...] [--sheet DIR]
    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/texture_swatches.py [-- NAME ...]

The user's Gemini textures become tiling sets in
`assets/hub/textures/buildings/` with a `sets.json` catalogue
([ADR 0077](../../docs/decisions/0077-building-texture-library.md)).
Each texture has a recipe in `RECIPES`: crop to whole courses, stitch the
edges seamless (`make_tileable.py`, which also works alone on one image),
flatten painted lighting, derive the normal map. `--sheet DIR` writes each
set tiled 2×2 and the corner where four copies meet; check those, then
render the swatches (`assets/hub/source/qa/swatch-<name>.png`).
A trim sheet records its `strips`; a decal sheet (`kind` "decals") is keyed
off its magenta into a PNG with alpha and each piece's rectangle, and
`--sheet` shows it over grey and stone
([ADR 0080](../../docs/decisions/0080-trim-sheet-and-decals.md)). Buildings
use them through `trims` and `decals` in `BUILDINGS`.

### Meshy buildings

The town's buildings are Meshy models ([ADR 0070](../../docs/decisions/0070-meshy-buildings-by-default.md)).
Since [ADR 0071](../../docs/decisions/0071-clear-the-hub-for-new-art.md) the
hub keeps only its floor, the training yard's sand and the fountain; the user
makes every new piece. `assets/hub/buildings.json` places each building:

- `buildings`: `model` (an id in `models.json`), `at`, `facing` and optional
  `aside`. `at` is the middle of the ground floor's front face, as for the
  scenery; the model's own front face (`front` in `models.json`, measured by
  the build script) stands 0.8 m behind it, so a hanging sign stays outside
  the walkable square. `aside` moves it along its front, toward its own +x.
- `lots`: optional empty places (`trade`, `at`, `facing`, `width`, `depth`)
  waiting for a building. A test checks every one lies outside where bodies
  walk.

The walkable square reaches 40 m from the fountain each way, so a building
facing the fountain stands with its `at` about 42.4 m out (x or z), and the
paving runs to 46 m.

To add a building:

1. Save the Meshy download (the textured full mesh as GLB or `.blend`, not
   a remeshed one) under `assets/hub/source/`, and record it in
   `assets/hub/source/concepts/PROVENANCE.md`.
2. Add its recipe to `MODELS` in `build_hub_models.py` with its size
   (`"fit": ("up", height)` or `("across", width)`), `"decimate": 150000`
   for a full mesh, `"front": True` and `"occlusion": 2048`, then build it.
   If the review render or the game shows dark triangles on a wall, add
   `"outward": True`: it turns faces that are covered in front but open
   behind, which a smart-topology mesh can have wound inside out and which
   bake as fully occluded.
3. Add it to `buildings` in `buildings.json`.
4. `./scripts/build-web.sh`, look at it in the hub, and run the hub tests.

Taking a recipe out of `MODELS` takes the model out of the game: the next
build drops it from `models.json` and deletes its GLB.

#### Detail kits

Meshy smears small ornament on a large model, so the user can generate a
bare building and each detail as its own model, about 1 m across
([ADR 0073](../../docs/decisions/0073-crimson-citadel-and-detail-kits.md)).
`PIECES` names each detail: the source sheet (`Meshy_AI_<name>_20261207_texture.blend`
beside the building) and, for a sheet holding several models, the item by
its centre (x, z) in the sheet. A recipe's `kit` lists the parts: a piece,
`at` (where its back meets the wall, at its foot, in the built model's
metres: x across, front at -y, z up), `size` (width, depth, height; a
length left `None` follows the others), optional `turn` (degrees about the
vertical, counter-clockwise from above, 0 facing front) and `anchor`
`"base"` for pieces standing on something (the middle of the foot). A
part with `replace` (a radius) removes what it stands in for: the shell is
cut at its foot and top within that radius of its axis, the part between
taken out and the cuts capped (a twisted shaft in place of a column's
plain one). A piece with `clip` keeps a band of its source's height. The
build cuts and reduces each item, shades the shell's baked occlusion with
the pieces present, then joins them and lifts any that lie flush on a wall.

To find the spots, build the shell without its kit once and measure it: an
orthographic render with a metre grid, depth maps from each side and
horizontal sections show where the walls, arches, columns and gables are.
For quick looks while placing, import the built GLB in Blender, call
`place_kit` from the script on the kit and render; the full build takes
about 20 minutes.

| Id | Where | Source |
| --- | --- | --- |
| `fountain` | the middle, on the rules' column 0 | Meshy API, smart topology meshy-t2.5 (phase 1) |
| `maple-tree` | on each of the four planters round the fountain (the rules' columns 1-4), facing it; placed by `hub.rs`, not the layout | The Realistic Cherry Maple, made by the user in the Meshy app (7.6M triangles), 8.5 m tall, reduced to 64k by meshoptimizer with its colour and normal maps baked back on (`rebake`) |
| `gilded-tankard`, `thistlewick-store` | the market square, north and east sides (`buildings.json`) | Procedural and enterable, with furnished interiors and collision plans (`town_designs.py`, ADR 0081) |
| `row-house-a`, `-b`, `-c` | round the market square and along Market Street | Procedural, sealed, with camera solids (ADR 0081) |
| `market-stall-*`, `town-well`, `lamppost`, `town-bench`, `goods-pile`, `hand-cart`, `banner-pole-*`, `signpost` | in the market quarter, by their middles (`centre`) | Procedural street furniture: blocks in the rules, no camera solids (ADR 0081) |
| `emberfall-forge` | the craft yard's north side (`buildings.json`) | Procedural and enterable: forge, anvil, trough, racks (`districts/craft.py`, ADR 0081) |
| `oakhewn-joinery`, `row-house-d`, `-e` | round the craft yard and along Smithy Lane | Procedural, sealed (`districts/craft.py`) |
| `log-pile`, `timber-stack`, `yard-workbench`, `yard-weapon-rack` | in the craft yard, by their middles | Procedural yard props (`districts/craft.py`) |
| `adventurers-guild`, `hollowroot-apothecary` | Guild Court, north and east sides | Procedural and enterable (`districts/guild.py`, ADR 0081) |
| `mage-tower`, `founders-obelisk`, `guild-noticeboard` | Guild Court, west side and middle | Procedural landmark and props (`districts/guild.py`) |
| `lantern-house`, `south-gatehouse` | Arrival Road and its end | Procedural home (enterable) and the town gate (`districts/residential.py`, ADR 0081) |
| `champions-pavilion`, `pavilion-tent-red`, `pavilion-tent-blue`, `pavilion-tent-gold`, `tourney-grandstand` | The Tourney Field, outside the South Gate | Procedural marquee (enterable), pavilions and grandstand (`districts/tourney.py`, ADR 0083) |
| `tilt-barrier`, `lance-rack`, `archery-butt`, `camp-brazier`, `palisade`, `palisade-gate` | The Tourney Field and its camp's fence | Procedural props (`districts/tourney.py`) |
| `chapel`, `town-hall`, `drovers-rest`, `stables`, `bakery`, `warehouse`, `watch-barracks` | the back wards, in the town's four corners | Procedural, sealed (`districts/wards.py`, ADR 0084) |
| `hay-bale`, `hay-bales`, `hedge`, `herb-bundles`, `flower-box`, `topiary` | about the wards and Arrival Road, by their middles; the herbs hang in the apothecary as inserts | The user's Meshy models (2026-12-09). Hay and the hedge as they came; the herbs, flower box and topiary rebaked onto the user's own low-poly remesh (`low`), the first two reduced further after the bake (`reduce`) (ADR 0084) |
| `well` | inside every `town-well` (five, in the squares) as its insert | The user's Meshy model (2026-12-10) as it came; `town-well` adds a paved apron, collision and the gathering spot (ADR 0086) |
| `grain-sack`, `grain-sack-open`, `grain-sacks` | in the goods piles as inserts (the stack is not placed yet) | The user's Meshy models (2026-12-10), rebaked onto their low-poly remesh and reduced (ADR 0086) |
| `black-stone-hall` | north side, west of Guild Road (`buildings.json`) | Procedural pilot: built from code by `build_procedural_building.py`, not by this script (ADR 0076) |
| `fieldstone-cottage` | north side, east of Guild Road (`buildings.json`) | Procedural, on the texture library: fieldstone and thatch (ADR 0078), weathered (ADR 0079) |
| `training-dummy` | on each of the hub world's training enemies (the rules' `TRAINING_POSTS` in the yard), in place of their bodies; placed by `hub.rs` | The Wooden Training Dummy, made by the user in the Meshy app (24.5k triangles), 2 m tall, reduced to 12k by edge collapse |

The Griffin Hall and the Crimson Citadel, which this script built, were retired from the hub on 2026-12-08 ([ADR 0081](../../docs/decisions/0081-hub-town-master-plan.md)); their recipes stay here, and their GLBs are in the gitignored `assets/hub/source/retired/`.

#### Foliage: `rebake`

Some Meshy models will not reduce by edge collapse: a tree's leaves tangle
into thousands of loops and its UVs are cut into tiny charts, so the
collapse stops early and wrecks the trunk
([ADR 0074](../../docs/decisions/0074-maple-trees-in-the-planters.md)).
With `"rebake": True` the build reduces the shape alone with meshoptimizer
(`gltfpack -sa`, run through `npx`, so it needs Node), gives the result
UVs of its own and bakes its colour and normal maps from the full source in
Cycles. `base` records how far a model's foot reaches from its axis below
that height (`base` in `models.json`), which the client checks.

When the user supplies Meshy's own low-poly remesh of the same model
(untextured, with UVs and only a normal map), `"low"` names it: it becomes
the bake target as it stands, in place of meshoptimizer's reduction and its
fresh UVs. `"reduce"` then decimates the baked result further by edge
collapse, which keeps the baked UVs (ADR 0084). A small prop placed by its
middle records `"front": "half"`.

Meshy 7.5's Add Low-Poly output is not used: rebuilt from scratch at about 2%
of the triangles, it broke barrels, bent windows and tore timbers. Reducing
the full mesh ourselves (`decimate` in a model's recipe) keeps its shapes and
original UVs; at 120k-250k triangles it is hard to tell from the full mesh up
close, and at 60k window bars begin to kink.
