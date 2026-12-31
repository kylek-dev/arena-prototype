# Hub art tooling

The hub ([ADR 0195](../../docs/decisions/0195-black-minster-hub.md), plan in
[planning/HUB-PLAN.md](../../planning/HUB-PLAN.md)): finished models, built
offline, and the files that place them.

| Script | Runs in | Does |
| --- | --- | --- |
| `build_procedural_building.py` | Blender 5.3, headless | the hub's black stone from code (designs in `minster_designs.py` and `close_designs.py`) → `assets/hub/models/*.glb` and `models.json` |
| `build_hub_models.py` | Blender 5.3, headless | raw Meshy downloads (`assets/hub/source/meshy/`) → the same folder, with review renders in `assets/hub/source/qa/` |
| `build_town_plan.py` | Python 3 | `town.json`, `buildings.json` and the models' collision plans → the rules' map (`crates/arena-sim/src/hub_plan.rs`) and `anchors.json` |
| `share_textures.py` | Python 3 | each image shared by several models → one file |
| `prepare_hub_tiles.py`, `convert_building_textures.py`, `make_close_textures.py` | Python 3.12 with Pillow and NumPy | the black stone, the texture library, and the crag's rock |

The `assets/hub/source/` folder is gitignored: concepts, raw downloads and
review renders stay local. Provenance is in [assets/README.md](../../assets/README.md).

## Where things stand

`assets/hub/buildings.json` places everything but the three maples, their beds
and the practice posts, which stand where `crates/arena-sim/src/hub.rs` puts
them. Metres, x east, z south.

- A building's `at` is the middle of its ground floor's front face, `facing`
  the compass bearing its front looks toward (0 north, 90 east), a multiple of
  90. Its face stands 0.8 m behind `at`; `aside` moves it along its front.
- With `"centre": true` a thing stands with its middle at `at`. It may also
  `turn` (degrees clockwise), `scale`, or hang `up` (metres), out of
  everyone's way.
- `town.json` lists the walkable areas beyond the court. `stations.json` holds
  the forge's and the mirror's places, `look.json` the hub's light, the
  brightness of its sky and how the camera first stands.

After moving something:

    python3 scripts/hub/build_town_plan.py
    cargo test -p arena-sim hub
    cargo test -p arena-client --lib hub

then rebuild the client **and** the world server: clients compare the map's
digest.

## Rebuilding a model

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/build_hub_models.py -- gargoyle

Each model is scaled to metres, repaired where its recipe says, has flush
parts lifted apart (the build fails if a z-fighting pair is left), and is
exported with JPEG textures.

`TINTS` multiplies a model's colour map in its material, so the user's props,
made for a sunny town, sit in the dusk. `-- --tint` sets them on the built
models without rebuilding.

### Baked ambient occlusion

A model with `"occlusion": <size>` in `MODELS` gets ambient occlusion baked
in Cycles onto its own UVs, with a ground plane under it, and exported as the
glTF occlusion map ([ADR 0069](../../docs/decisions/0069-lighting-pass-and-graphics-quality.md)).
`OCCLUSION_DISTANCE` (2.5 m) sets how far a surface looks for cover and
`OCCLUSION_STRENGTH` (75%) how much of the darkening is kept. The bake takes
about 80 s on the CPU for a model of 150k triangles. `models.json` records the map's
size and mean value. The game's Ambient occlusion graphics setting switches it.

### Procedural buildings

    ~/dev/blender-5.3/blender -b --factory-startup \
        --python scripts/hub/build_procedural_building.py -- black-minster [--fast]

Builds a model from code, the way the user chose with the Black Stone Hall
([ADR 0076](../../docs/decisions/0076-procedural-black-stone-hall-pilot.md)).
The script works in five steps:

1. **Geometry.** Every wall, moulding, window stone, buttress and roof
   course is real geometry. `Facade` places shapes on a wall face in
   (u along, z up, t out). Functions such as `lining`, `portal`, `rose` and
   `pinnacle` make the stonework, and
   `Builder.ring` sweeps mouldings round the footprint.
2. **Cut-outs.** Recesses are boolean cuts in the wall solids.
3. **Textures.** They tile in world metres (UV0), and each dressed stone
   gets its own offset and shade (COLOR_0).
4. **Occlusion.** A 2K map is baked onto a second UV set (UV1).
5. **Export.** The script writes the GLB and its `models.json` entry, and
   renders review views into `assets/hub/source/qa/`.

Each building is a design function plus a palette (and optionally library
sets by role, `sets`, its roof pitch, `roof`, and `glow`, the strength of the
roles that shine by themselves, such as lit glass): `BUILDINGS` maps an
id to them, and `-- ID` builds just that one. The Black Stone Hall and the
Fieldstone Cottage stay in the script as references for their styles
(`REFERENCES`), built only when named. `PALETTES` recolours the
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
building in one Blender process, and builds only what changed.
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

Each build prints `TIME stage seconds` lines. On a 9800X3D the
occlusion bake is about 20 s for a house, and the review renders about
25 s (16 EEVEE samples; WSL renders EEVEE in software). The GPU did not
help: CUDA baked the bakery's occlusion in 16 to 53 s, against 20 s on the
CPU, with the Windows desktop and the game sharing the card.

Two faces of different solids in one plane, looking the same way and
overlapping, flicker as the camera moves. The build parts them itself
(`flush_faces.py`): the lesser face sinks 3.5 mm or more into its own solid,
masonry before dressed stone before ornament, then the smaller before the
larger. The `SETTLED` line counts them, and a build that cannot part them
fails. Lay a thing on another by 2.5 mm or more and it stays as designed.
`tests/unit/test_hub_flush.py` looks through all models as they stand in the
hub, where two may meet; it needs NumPy, which `scripts/check.sh` brings.

`solid_parts.py` lists in `models.json` (`oneSided`) the materials whose parts
are all closed solids; the client draws those from outside only
([ADR 0229](../../docs/decisions/0229-a-quicker-hub.md)). The build does it
for what it built; `--write` does it for all, and
`tests/unit/test_hub_solid_parts.py` checks the list.

Something else looks the same and no check finds it: a long ledge, lap or
joint only 1 to 5 cm wide, lit or shaded unlike its surroundings, is under a
pixel wide from 15 m and comes and goes. Give it to the texture, make it 8 cm
or more, or fill the joint.

### Collision plans

A design may return a fourth value: its collision plan, in Blender axes. The
build writes it to `models.json` under `plan`, in glTF model space:

- `interior` and `doors`: walkable rectangles;
- `blocks`: furniture obstacles;
- `solids`: camera boxes, which stop bodies too where they reach the ground;
- `anchors`: places for people to stand, with a facing.

`build_town_plan.py` places every plan as the client places its model and
writes the walkable areas and the blocks, each with its top: a solid's own, a
furniture block's measured from its model by `block_heights.py`. A model with
no plan at all is measured whole; one with an empty plan (the ground, the
crag) stops nobody. The script refuses a doorway that doesn't reach 1.2 m into
its room and the court, and two buildings whose solids overlap. A thing set
at an angle blocks slices of its own foot, not the upright box round it.

An area before a building reaches to its stone (`town.json`), and the design's
`solids` follow that stone, so a body stops at the wall it sees. What stands
taller than a head against a wall (the altarpiece) is a solid too: the camera
takes it for the wall and is never left behind it.

`tests/unit/test_hub_floor.py` measures all this from the built models: what
lies flat on the floor stays under the lowest marker the client draws on the
ground, and 1.5 mm or more apart; nobody stops more than 40 cm short of
masonry; and rays from all round the walls, down and slanting back in under
the floor, meet footing or rock (`FOOTPRINT` in `close_designs.py` lists what
the crag carries: a building that moves or grows changes it).

`build-inputs.json` does not notice a changed `drape` (how high decals lie):
take the model's line out to build it again.

- **Stations** ([ADR 0193](../../docs/decisions/0193-hub-stations.md)). `assets/hub/stations.json` places the mirror and the forge: `at` is the model's middle, `facing` where its front looks (0 north, 90 east; any angle), `reach` how far from its footprint's edge it can be used. Its model is measured in small pieces, those above 0.7 m too tall to stand on.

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

### Models from Meshy

1. Save the download (the textured full mesh, not a remeshed one) under
   `assets/hub/source/meshy/`, and record it in `assets/provenance/hub-and-maps.md`.
2. Add its recipe to `MODELS` in `build_hub_models.py`: its size (`"fit":
   ("up", height)` or `("across", width)`), `"decimate"` to so many triangles,
   `"front": "half"` for a prop placed by its middle, `"occlusion"`. If the
   review render shows dark triangles on a wall, add `"outward": True`.
3. Build it, place it in `buildings.json`, rerun the plan and the hub tests.

Taking a recipe out of `MODELS` takes the model out of the game: the next
build drops it from `models.json` and deletes its GLB.

| Id | Where | Source |
| --- | --- | --- |
| `maple-tree` | in the three beds (the rules' `PLANTERS`), placed by `hub.rs` | the user's Realistic Cherry Maple (Meshy app, 7.6M triangles), 8.5 m tall, reduced to 64k with its look baked back on (`rebake`) |
| `training-dummy` | on the training and healing posts, placed by `hub.rs` | the user's Wooden Training Dummy (Meshy app) |
| `iron-dummy` | on the tank dummy's post, placed by `hub.rs` | Meshy, for ADR 0195 |
| `gargoyle` | on the piers either side of the minster's door | Meshy, for ADR 0195 |
| `hay-bale`, `hay-bales`, `topiary`, `flower-box`, `herb-bundles`, `well`, `grain-sack`, `grain-sack-open`, `grain-sacks` | in clusters round the close | the user's (Meshy app, ADR 0084 and 0086), kept as built and darkened (`TINTS`) |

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

## The mountains round the hub

`peaks/make.sh` makes the painted mountains, the three spires and the fog's map
of `assets/hub/peaks/` ([ADR 0224](../../docs/decisions/0224-peaks-above-a-sea-of-fog.md));
its first lines say what it needs. How the fog moves stands in
`assets/hub/look.json` under `peaks`. `height` there belongs to the painting:
another one needs the picture made again (`C['level']` in `peaks/fog.py`).
