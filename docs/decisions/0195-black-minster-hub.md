# ADR 0195: The hub is one close under a black minster

Date: 2026-12-24. Status: accepted in principle at the user's request 2026-12-24 (they approved the plan); the look approved from native stills 2026-12-25 ("Everything looked good!"); its look in the game is pending. Rules version 75. Replaces the hub's layout and buildings from ADRs [0063](0063-dressed-hub-town-square.md), [0072](0072-black-stone-town-wall.md), [0074](0074-maple-trees-in-the-planters.md), [0081](0081-hub-town-master-plan.md), [0083](0083-tourney-field.md), [0084](0084-open-town-and-back-wards.md) and [0085](0085-plaza-frontage-and-infill.md).

## Context

The user: the hub "was a good building testing zone but does not need to be this big and needs to be rebuilt from a new plan and replace all hub structure/assets"; their favourite building is "the black/gothic church". Then, of the first plan, that it "looked a little empty", and that it should have water.

## Decision

- **One place, not a town.** A close of 40 × 43 m on a crag, with a causeway, a training yard and an overlook: about 2,400 m² walkable instead of 65,000. Every place is at most about 5 s from arrival. The plan is in [HUB-PLAN.md](../../planning/HUB-PLAN.md).
- **The church is new,** drawn after the Black Stone Hall and finer: two spires, buttresses, a rose window, tracery, and an open nave lit by candles and glass. The two stand opposite as warm and cold: a sooty workshop bay with no fire of its own behind the forge, and behind the mirror a great window of frosted, cold-lit glass, which the user liked in the first picture. Its leading and tracery keep it a window, and the mirror stands dark before it. The Black Stone Hall and the Fieldstone Cottage stay in the build script as references for their styles; everything else the town had is gone, models, textures and recipes.
- **Everything placed is a finished model** listed in `assets/hub/buildings.json`, the ground included. The client no longer builds floors, walls or scenery itself; it places only the maples and the practice dummies, whose places are the rules'.
- **A fountain in the middle, low.** 6 m across with a rim 0.55 m high to stand on, a small bowl, dark water ([ADR 0170](0170-fountain-water.md)'s, in new colours). Nothing on it is tall enough to hide the church door on arrival. A waterfall leaves the crag below the church.
- **The user's props come back** (maples, dummies, hay, sacks, well, topiaries, flower boxes, herbs), darkened by a multiplier in their material (`TINTS`), in clusters with code-built dressing.
- **The hub has its own light and sky** (`assets/hub/look.json`, `sky-dusk.png`): the ten or fifteen minutes after sunset. A low warm sun, a cool fill from the sky above, mist with low ridges far off. Darkness belongs in accents, not on the floor people walk on (the user found the first pictures "super dark", then that "too bright can be bad too"). Two faults had made the stone black and brown: contrast over 1, which takes the same amount from every colour, and a fill light that shone up from under the floor; a test now holds both lights above it. Arenas keep their light. These values stand over the lighting panel's in the hub; only its exposure is the panel's (`hubExposure`, now 8.4).
- **The scene lives from its own lights** (the user, 2026-12-25: what is lit hard shows that it was generated). The sun is 65 % of what the first pictures had; braziers, lamps, the forge and the church door throw wide warm pools, the mirror's window a cold one, all without shadows. A fire's light stands well over it and its stone is charred, so that nothing beside a flame burns out; the user's props are darker and greyer than the stone.
- **Every fire smokes** (`vapour.rs`): one ribbon a fire, forge chimney included, turned to the camera, lit from below, all leaning on one wind; a candle gives a thread. Low mist lies in flat sheets over the terrace edges, the yard and round the fountain and thins before the camera reaches it; the air glows round lamps, fires and the cold window. Neither reads depth, so both renderers draw the same.
- **Arrival looks up.** On entering, the camera stands lower than usual (0.085 instead of 0.65 rad) so the whole front shows, and the player's own angle comes back when they leave.
- **Stations stand where [`stations.json`](../../assets/hub/stations.json) says,** 5 × 5 m kept clear for each.
- **No severed or gripping hands** or other body parts on statues, props or the church (the user, 2026-12-24). The two sword-bearing guardians and the altar figure made for this hub were dropped for it; gargoyles crouch on piers either side of the front and a carved altarpiece stands behind the altar. Nothing is shaped like a cross either: the hub's emblem, on the banners, in the great window and in the floor before the fountain, is a flame in a ring of thorns. In the floor it is worn grey stone in the way's own flags, like the lines of the ring round the fountain: gold on black clashed with the rest.
- **The great window over the altar is one picture,** drawn for its tracery. Before, each of its four lancets wore one of only three pictures, drawn at random and stretched about 1.4 times, which looked "stretched and duplicated".
- **The air** (`haze.rs`, numbers in `look.json`): distance fog for the mist, in both renderers. Every mesh's shader depends on whether the camera has fog, so the arena's camera has it too, at zero density, rather than rebuild every pipeline at the door. With WebGPU and Shadows on High or Ultra the sun also stands in the air: Bevy's volumetric fog in one box over the court and yard, its density a small 3D texture of low banks that drifts with the smoke's wind, in 6 steps a ray on High and 24 on Ultra. Everywhere else, and always in the nave, whose glass lets no sunlight through, shafts are ten soft additive ribbons in two draws. Bevy 0.20 marches the lights that come first but sorts those to be marched last, so beside an unmarched fill the sun never was: the fill is marked too, with shadow cascades of none, which draw no shadow map and give the march no light.
- **WebGL2** draws one directional light, so the hub's cool light from above comes from all round there (`fillAround`). It also has room for only 16,384 lamp entries a view, which the wide pools overflowed: hard-edged dark blocks on the floor, every other frame. Its view is cut into 1,024 pieces instead of 4,096 (`graphics::light_grid`).
- **Its surfaces are the user's own textures** (made with Gemini, 2026-12-24): walls, floors, plain stone, carved trim, gold, glass, coals, banners, leaves, cracks and grime. Walls slide and mirror the texture face by face and at each repeat, so no grid shows. Each other window pane wears one whole picture from the glass sheet. Only the light between the coals glows. Leaves, cracks and stains are flat pieces laid on the floor and joined into the ground's model, one draw a sheet. Three sets are 2048 px (minster wall, court floor, glass); the rest are 1024 or less.

## Amended 2026-12-25, after the user's first walk

- **The crag is closed.** The rock's top was only a collar behind the walls' line, so every place where the outline steps back showed the fog through the ground ("its hollow all around"). It is one mass now, its bed closed under the floors, and every outer wall stands on battered, buttressed footings that end inside the rock.
- **Flat things on the floor are in layers** 2.5 mm apart, all under 5 mm: the client's ground markers start at 8 mm. The nave's floor stood 26 to 36 mm high, over the target marker; leaves and inlay reached 21 mm, over four of the other markers.
- **A body stops at the stone it faces** (rules 76). The areas ended at straight lines up to 3.8 m before the forge's back wall, 1.7 m before the mirror's window, 1.5 m before the gate. The forge's bay and the mirror's niche are walked into, and the altar's steps can be stood on. Open edges stop at their balustrades.
- **The camera takes the altarpiece for the wall it stands against.** It was no obstacle, so the eye passed into the gap behind it and looked at its back. The rule for any building: what is taller than a head and stands against a wall is one of its `solids`.
- **No two faces of a building share a plane.** The builder parts them (`scripts/hub/flush_faces.py`): walls and dressed stone lay in one plane on the precinct's buttress heads, the towers' parapets, the gatehouse's ledge and elsewhere, and switched as the camera moved. A check looks through all models together.
- **No hairs.** What flickered most on the forge's roof was no such pair: 5 cm laps of slate, lit from below by the forge, were under a pixel wide from the court and came and went. The hood is one face now, its slates the texture's; the flat roofs lie a hand below their curbs; the joints of the nave's floor and the way's kerb are filled.
- **The clipped hedges are gone** (the user: "blocky rectangular"), with nothing in their place.

## Cost

GPU time per render pass, from timestamp queries in Chrome with WebGPU, 1920 × 1080, High, on an RTX 3070 Ti, 2026-12-25 (10th percentile, since other programs shared the card). Both hubs are seen at arrival from a level camera.

| | old hub | this hub |
|---|---|---|
| whole frame | 3.8 ms | 6.0 to 6.3 ms |
| solid things | 2.2 | 3.9 to 4.2 |
| of that, the lights of fires and lamps | | about 1.4 |
| shadows | 0.9 | 0.6 |
| marched air | | 0.8 (0.9 toward the sunset) |
| smoke, mist, glow and shafts | | about 0.15 |

So the air costs about 1 ms. A step of the march is 0.12 ms: 24 steps cost 2.8 ms, which is why only Ultra has them. The old hub's usual camera looked down at the floor and cost 2.5 ms.

Placed triangles: 0.82 million instead of 2.94 million. Hub and venue textures on the graphics card: 249 MB instead of 385, 156 MB to download instead of 228; models 100 MB instead of 109.

Characters stay as bright as they were (mean sRGB of a body in native stills, both sexes, facing the sunset and away): dark skin 33 to 58 over six places, 40 to 50 in the old hub; light skin 78 to 125, 77 to 103 there. The darkest is a dark-skinned woman in the yard. An arena still is the same before and after.

## Consequences

Client and world server must be updated together: the map is part of the rules, and clients compare its digest. Earlier hub scenarios in [BROWSER.md](../BROWSER.md) that name the town's buildings no longer apply. The dusk sky is a second sky image, about 1.2 MB, loaded after the first.
