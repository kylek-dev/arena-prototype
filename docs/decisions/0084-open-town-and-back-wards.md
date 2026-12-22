# ADR 0084: An open town, the back wards, dressed tents and the user's planting

Date: 2026-12-09. **Status: proposed (implemented on `feat/hub-buildings`, pending the user's browser review)**. Revises [ADR 0081](0081-hub-town-master-plan.md) (the hub town) and [ADR 0083](0083-tourney-field.md) (the Tourney Field); builds on [ADR 0082](0082-hub-models-share-textures.md) (shared textures).

Revised by [ADR 0085](0085-plaza-frontage-and-infill.md): more houses in the open town, round the plaza and in two alleys.

## Context

The user's first walkthrough of the finished town found six problems:

- **Invisible walls.** Bodies could walk only on the streets and squares (ADR 0081), so walking off a street's edge hit a wall nobody could see.
- **Wide open areas with no buildings.** The four corners of the 240 m town were empty grass, and the Tourney Field's surroundings were bare. The town felt undeveloped.
- **The code-built mannequins.** The forge's armour stand and the pavilion's plate stands were procedural figures. The user wanted their own training dummy, recoloured where needed.
- **Plain tents.** The pavilions' canvas, valances and trim were flat colour.
- **Plain gold.** Gilt was a flat colour in big blocks: finials, the obelisk's plaques and cap, the guild's crest, the grandstand's gable.
- **Blob plants.** Flower planters and herb bundles were boxes.

The user offered to make textures and models for organic pieces code cannot do well. They made a heavy canvas and an embroidered trim texture, then six Meshy models: a hay bale, a stack of hay bales, a hedge, hanging herb bundles, a flower box and a topiary.

## Decision

### The whole town is walkable

- **Open areas.** `town.json` gains two areas of surface `"open"`:
  - **`town`:** everything inside the wall (±119.5 m);
  - **`tourney-camp`:** the Tourney Field's camp (x −45 to 45, z 122.5 to 212.5).

  The client paves no open area and lays no kerbs along it; the ground under it stays grass or flagstone. Bodies are kept out of the wall by the open area's edge, and out of the camp's edges by a palisade.
- **Buildings stop bodies.** `build_town_plan.py` makes every plan solid that starts below head height (2.4 m) a block in the rules. A model without a plan (the Black Stone Hall, the cottage, the user's props) blocks its whole footprint. Bodies walk up to the walls, not to a street's edge.
- **Footprint checks.** Buildings may not overlap on the ground. Props may stand under eaves, awnings and jetties.
- **Tests.**
  - The client's camera test now asks whether a body can stand inside any camera wall. It samples each solid's floor every 20 cm against the rules' `walkable`.
  - Bodies may come up to the town wall, but never into it.
  - A block must lie inside the town's areas.
- **The palisade.** Sharpened logs on rails with raking braces, 6 m a section: 44 sections and a shut gate on the camp's west, east and south sides. The braces' strip is a block; the logs stand just outside the camp's edge.

### The back wards

Each empty corner gets a square or lane, a landmark and houses (98 placements):

- **South-east.**
  - **Gate Lane east** runs from Arrival Road.
  - On its north side stand the **Drover's Rest** (an inn: brick, an ochre jetty, a gilt-tankard sign, an awning, barrels) and its **stables**: plank stalls with split doors, the top leaves open, hayloft doors, a hitching rail, a trough and hay.
  - Houses line the south side, with the **bakery** among them: a shop window with loaves on its sill, a domed brick oven with its own flue, oven wood.
  - North of the lane is the **warehouse yard**: a **warehouse** (cart door, loft door, a hoist beam holding a crate), a well, a cart, goods and hay.
- **South-west.**
  - **Gate Lane west**: the **watch barracks** (narrow windows, banners, painted shields) and houses.
  - North of it is the **chapel square**. The **chapel** has lancet windows between stepped buttresses, a gabled porch with a gilt cross, and a bell tower whose belfry is cut through both ways round its bell, under a slate spire. Topiaries flank its porch, hedges line the square, and benches face each other.
- **North-east.** The **council square**. The **town hall** has two storeys, steps, banners and the town's arms, and on its ridge a clock turret with a dial on each face under an open lantern. The square also has a well, benches, hedges and topiaries.
- **North-west.** The **weavers' green**: houses round a well, flower boxes, a second warehouse, a cart and hay.

The landmarks are sealed: they frame the back streets, and their plans are only camera solids. They are in `scripts/hub/districts/wards.py` (`chapel`, `town-hall`, `drovers-rest`, `stables`, `bakery`, `warehouse`, `watch-barracks`) and are built on `town_house`.

- **New parts:** `gabled_porch`, `stepped_buttress`, `clock_face`.
- **`town_house` change:** a closed door may give its width and height: `("closed", u, w, h)`.

### The user's models go into procedural builds

- **Inserts.** A design's plan may list `inserts`: `(model, (x, y, z), yaw, tint)`. The build imports `assets/hub/models/<model>.glb` there and joins it into the building. A tint multiplies its colour texture into a copy.
  - The forge holds the training dummy, stained.
  - The champion's pavilion holds two: one lacquered red, one as made.
  - The armour stands are gone.
  - The apothecary hangs eight herb-bundle poles, inside and under its jetty, in place of the cloth boxes.
- **The glTF settings group.** The build makes the glTF add-on's own `glTF Material Output` group (with all its inputs), so an inserted model's import can use it.
- **Meshy props** (`build_hub_models.py`, raw files in `assets/hub/source/tiles/new-models/`):
  - **As they came:** `hay-bale` (4.8k triangles), `hay-bales` (11.5k), `hedge` (4.9k).
  - **Rebaked onto the user's low-poly remesh** (a new `low` source):
    - `herb-bundles`: from 5.6M triangles to 33.8k, then reduced to 8k after the bake (`reduce`);
    - `flower-box`: from 3.3M to 10k;
    - `topiary`: from 2.0M to 10.6k.
  - A prop records `"front": "half"`.
  - `flower-box` replaces the procedural `flower-planter` everywhere; that design is gone.
- **A guard.** `build_hub_models.py` no longer deletes procedural models when it rewrites the manifest. Before this, running it would have removed every procedural model's GLB.

### Dressed tents, styled gold

- **Two texture sets.**
  - **`heavy-canvas`:** stitched and lashed heavy canvas, 3 m a repeat; for tents, pavilions and marquees.
  - **`embroidered-trim`:** a gold-embroidered scroll band and a narrow chain border on red cloth, 1.2 m a repeat.
- **Recolouring the trim.** A set role may give a `ground` colour. The trim's red ground is recoloured, keeping its shading, so the blue tents and the grandstand wear blue embroidery.
- **Fitting the bands.** A model's `fit` maps a role to a v span of its set. Every upright face of that role shows just that strip across its short side, and up the face when the face is tall and narrow. Texels stay square.
- **Tents.**
  - **Walls and roof:** heavy canvas; embroidered hems and seam bands on the drum.
  - **Valance:** two tiers, with gilt tassels.
  - **Top:** an embroidered crown with a cap, a turned finial (`finial`) and painted kite shields.
  - **Door:** a canopy on poles, with its own valance and finials.
- **Champion's pavilion:** embroidered hems at its feet and round its door, and finials on its masts. A crest hangs on the valance over the door and on each gable.
- **Grandstand:** its solid gilt gable becomes cloth over an embroidered band, with gilt-roped edges and a crest. It has finials on its posts and an embroidered band along its front.
- **Tilt barrier:** embroidered hems and finials.
- **Gilt everywhere** now wears the library's `gold-filigree` set. Big flat gold is replaced:
  - finials on the lampposts, banner poles, gate towers, the guild's fleche and the mage tower;
  - the obelisk's plaques become moulded stone frames round painted arms, and its cap a copper pyramidion with a finial;
  - the guild's crest becomes a kite shield on a carved corbel.

## Consequences

- **No invisible walls inside the town.** A body stops only at something it can see: a building, a prop, the town wall, the palisade.
- **The town is much heavier.** The wards add about 1.06M triangles to the 1.05M already placed: about 2.1M in all, most of them repeated row houses.
  - The user's first test dropped from about 240 FPS to about 60, with frequent spikes.
  - So placed models now have a draw distance (`hub.rs` `draw_reach`, Bevy's `VisibilityRange` from each mesh's box centre, which the shadow maps honour too): props (under 4.5 m) fade out between 50 and 60 m, buildings between 150 and 160 m. Landmarks over 18 m tall, the middle's fountain and its trees are always drawn.
  - If that is not enough, LODs or fewer back-ward houses are next.
  - **Lengthened on 2026-12-10, at the user's request** to see farther: props fade out between 108 and 120 m, buildings between 324 and 360 m, enough to draw the whole town and the Tourney Field from anywhere. Counted per placement, that draws 2.3–2.45M triangles from any spot, about 10% more than the fountain view under the first limits (2.15M), where the user measured 205–240 FPS. The first 59 FPS report also came "after using it for a bit", like a later slowdown a refresh cured, so the geometry may not have caused it.
- **Fixes after the first test.**
  - **The palisade and its gate keep the camera out** (camera solids).
  - **The camera's floor reaches the horizon.** Its ground obstacle covered only the paved square inside the wall, so in the camp the boom went under the grass. It now spans the grass (`OUTSIDE`).
  - **Solids past the walkable areas.** `build_town_plan.py` clips a solid's block to the areas it overlaps, so the logs standing just outside the camp add no block outside the town.
- **Every procedural model was rebuilt** (gilt changed everywhere), sequentially in full.
- **Still open.**
  - The diagonal gaps between the plaza and the districts are still grass.
  - The user's hay and planting appear only in the wards and the apothecary.
  - The palisade's gate stays shut: the road beyond it leads nowhere yet.
