# Asset provenance: infusions

## Frosted blade of Hoarfrost Creep (2026-12-26)

`assets/textures/infusions/hoarfrost-creep-color.png` (SHA-256 `6ba2ff104b463be0a1523a034af2548f60bbae688beff194821c16ea55be88d6`) and `hoarfrost-creep-data.png` (`576cc82ade8fe6a706f497a8265a383292fe20ef9c2c1784ec615ce4759d66be`): one flat painting of frosted steel, generated with Gemini (Nano Banana) on the user's subscription from a reference picture the user had made with Gemini, chosen by the user, then joined to its mirror image and split into colour, height, light and frost by `scripts/vfx/pack_rime.py` (ADR 0200). The painting and the reference are kept outside the repository.

`assets/textures/infusions/hoarfrost-creep-fringe.png` (SHA-256 `bff87941673723a2c410e1f7b87706289e0b1defcf7af3c13d466ddee8b5e934`): frost feathers on black, generated with Gemini (Nano Banana) on the user's subscription, with a piece of the user's reference picture as its guide, chosen by the user from a mockup; cut, calmed and joined to its mirror image by `scripts/vfx/pack_fringe.py` (row 737). The painting is kept outside the repository.

## Paintings of the other fifteen infusions (2026-12-26)

The files `assets/textures/infusions/<infusion>-{color,data,fringe,air}.png` of [ADR 0200](../../docs/decisions/0200-each-infusion-its-own-shape.md): `color` and `data` cover the blade, `fringe` stands on its edges, `air` was made for the space round it (only five are left: "The air of five of them"). The scripts were written with Claude Opus 5.6 (Claude Code) at the user's request, with fixed seeds where they draw by chance. Repository MIT license, no attribution needed; AI assistance does not establish exclusive rights.

- **Generated pictures:** Meshy text to image or image to image, model nano-banana-2 (Google's Gemini image model), 6 credits each, on the user's account with the user's approval. **30 pictures, 180 credits:** fire 42, liquid 30, spirit 42, stone 36, storm 30. The prompts asked for original matter and no text; they are given in short here and in full, where the maker kept them, in the notes beside the pictures.
- **Not in Git:** every generated picture, every target picture and the user's reference pictures. They are kept outside the repository.
- **From a picture of the user's:** six targets (Ember Temper, Ashen Shroud, Cinder Fissure, Pale Procession, Scrivened Steel, Vigil Dawn) are image to image from the user's Hoarfrost Creep reference, which the user made with Gemini. The targets were looked at while building; none is in a shipped file (Pale Procession's gave the shapes of its walkers, which are gone).
- **Packing:** every script is in `scripts/vfx/` and names its command at its top.

- **Levin Edge** (`levin-edge-color.png`, `-data.png`, `-air.png`, 2026-12-26): computed by `scripts/vfx/levin_edge.py` with a fixed seed, no generated or outside picture, 0 credits. A target picture was made with Meshy text to image (nano-banana-pro, 9 credits, task `01a2b5a7-8de1-7468-af22-cb8fa2ca8eab`), looked at while building, and is in no file here.

### The air of five of them

Smoke, ink, a storm cloud and moons (2026-12-26): **simulated or computed by our own scripts in `scripts/vfx/`, no generated picture, no outside art, 0 credits.** "Of before" means that part was kept from the earlier sheet, whose origin stands under the infusion.

Since the evening of 2026-12-26 the air is particles that draw the shared flipbook sheets ("Smokes of the infusions", below), not these files. The game loads two of them: `wandering-moons-air.png` for its three moons (the rubble in its lower half is drawn no more), and `thunder-vein-air.png`, which its shader no longer draws. `adders-weep`, `scrivened-steel`, `cinder-fissure` and `thunder-vein` are what `pack_air.py` packs the sheets from. The `-air.png` pictures of the other ten, and the scripts that made only those, were removed as unused; the Git history keeps them with their provenance.

| File | What | Script | SHA-256 |
| --- | --- | --- | --- |
| `adders-weep-air.png` | 16 frames of a simulated heavy fume | `adders_weep_fumes.py` | `03453b37bf042a31b7b738068162aeb410b00d6c3141d4cb3b64924919094aef` |
| `scrivened-steel-air.png` | ink let into water: five million grains in our own flow | `scrivened_steel_ink.py` | `0bf6f7ff490fb028cec7eba9447eb9b10e84b0f3d3a088d0e2c730163e4c9734` |
| `cinder-fissure-air.png` | 24 frames of one simulated burst of black smoke, and the crumbs of before | `cinder-fissure_air.py` | `ef5e88e6205a4124bf873bf041959e7195d971c64ae3691abaff0e20012255e0` |
| `thunder-vein-air.png` | storm cloud, and the bolts of before | `thunder_vein_clouds.py`, then `thunder_vein_bolts.py` | `c004be1c871b08e176feae71fb3adaa7b9e93e0aab60b528c03a0b009d9ab522` |
| `wandering-moons-air.png` | some 42,000 broken grains and haze along a road, and the moons of before | `wandering-moons_rings.py` | `a39bfc20f63d386293931531672b2fdd14ac23bbf1bad069ddcf95b94111e527` |

### Whetstone Gleam

| File | What | SHA-256 |
| --- | --- | --- |
| `whetstone-gleam-color.png` | ground steel | `abd7767dec3df103b7a999d57224dc7a3f72a9d6518d61599f4dae2bd1ab21c7` |
| `whetstone-gleam-data.png` | height, roughness, oil, bevel | `62164a8c02f342622cd4cea986f16b2391eed74af5fbcb8ab28b50f1860cac5b` |

No generated picture and no target, 0 credits.

Numbers alone: `whetstone-gleam_strip.py`.

### Ember Temper

| File | What | SHA-256 |
| --- | --- | --- |
| `ember-temper-color.png` | forged steel under scale | `c6c208fac903fb86a1873f11c6945111f76b826ab272d6839d09fe4574ec12a8` |
| `ember-temper-data.png` | height, grain, scale | `6430fd5b4776797c24168842bb37d3cb1da26bfbb8d091fe1d2747e232f6bd7c` |
| `ember-temper-fringe.png` | 32 looping frames of low flames | `d5f0f634b1d868d6da350c460a2e71fe5e138627e2b6530e69e1cac7ce5e25fb` |

- Target: task `01a2b2b1-8dbb-72d2-a881-5f4cfda5283d`: a blade pulled from the forge too soon, one edge yellow-white, low torn flames on it.
- Steel: task `01a2b2b2-1c72-717d-b0a2-afe628eda2d5`: a flat, cold bar of hand-forged steel, half under cracked blue-black scale.

`fire_strips.py ember-temper` makes the strip from the steel. The flames are our own fluid simulation, `ember_flames.py`; no picture was used.

### Adder's Weep

| File | What | SHA-256 |
| --- | --- | --- |
| `adders-weep-color.png` | black steel eaten by acid | `db12be25652e1a25bc58a9272a906e8fc30d410c1d0bf293ca9cdd7599aa9d66` |
| `adders-weep-data.png` | height, acid left in the pits, depth of the pits | `d09aced2b493f68e6d98d64e5020cff93b8c88245f65b7ef0816ee9fd9753421` |

- Target: task `01a2b2b4-1b4e-7636-a290-20da35af10df`: a dagger whose blade acid eats, under thick dark green bile.
- Steel, two pictures: tasks `01a2b3aa-182f-772f-b9bd-51c4265b9b9e` (deep ragged craters, bitten edges) and `01a2b3aa-2152-7410-a099-6330a1d45e9b` (old forged plate, one winding channel, few craters).
- Not used in the end: task `01a2b2c9-e720-7058-a341-a868b9ed3789`, steel with the bile painted on.

`adders_weep_blade.py` makes the strip from the two pictures. The slime is geometry made in code.

### Ashen Shroud

| File | What | SHA-256 |
| --- | --- | --- |
| `ashen-shroud-color.png` | charcoal in blocks, white ash | `3fc96ae65aa283b62a13ab09272c99e61caeaefab0f6e6a23ac8bc7638c2c77e` |
| `ashen-shroud-data.png` | height, cracks, ash | `1e75c72b06c7564375b2112299f09873dd9786f82077c96ed901733d241715ea` |
| `ashen-shroud-fringe.png` | torn crust of ash and peeling flakes | `9c67a46326119cfc7c9e3d16f10c4d18113a5c6e3c3031764b8ac211a5b9582e` |

- Target: task `01a2b2b1-9900-738a-90e1-ae62a1c329d9`: a blade burnt to charcoal, ash on its high places, flakes and dark smoke.
- Charcoal: task `01a2b2b2-289a-7467-9f44-d70abbe2d951`: a burnt plank, checked into uneven blocks, ash along both borders.
- Flakes: task `01a2b2b2-335d-722a-a4a6-c7791948c10d`: sixteen separate flakes of burnt paper on black.

`fire_strips.py ashen-shroud` makes the strip; `ashen_flakes.py` makes the crust from the flakes and the charcoal.

### Rime Whisper

| File | What | SHA-256 |
| --- | --- | --- |
| `rime-whisper-color.png` | black ice over steel, packed snow on one edge | `fe2dc7cc54ee1a32682f39e56a541ef35aa946ce190e72ecf808c319c8f01475` |
| `rime-whisper-data.png` | height, cracks and bubbles, snow, bare steel | `e2ead002bc993e3ac7fa77de90eba4c0fb24ecbcdfd710efbeeb453609d1b9e1` |

- Target: task `01a2b2b1-cbe8-766a-b00d-a616ad48550e`: frost-bitten steel under clear black ice, wind tearing powder snow off one edge.
- Ice: task `01a2b2b1-f292-74c0-9fba-f24866a023bf`: dark steel under black lake ice, white cracks, stacks of flat bubbles.

`rime-whisper_strip.py` makes both; the snow is numbers alone.

### Scrivened Steel

| File | What | SHA-256 |
| --- | --- | --- |
| `scrivened-steel-color.png` | blackened steel, soot and heat tint round the cuts | `7cd53bf29d0f6ba88cecb2f0609d7333086488eeba6f5abfa00f54439541611a` |
| `scrivened-steel-data.png` | height, the cut signs, when the pen comes by | `09e0369245519e6598b697bc3b437c21dbc0f0c4ad518704d2f2dd8395c0f3c4` |

- Target: task `01a2b2b4-4709-7498-aee8-1f5fc6fa7f1e`: scorched steel, crude invented signs cut deep, some white-hot, some dead.
- Steel: task `01a2b2b5-20ce-7146-808a-f0087a14cc98`: a flat strip of blackened, hammered steel, no letters.

`scrivened_steel_pack.py` makes both. The 26 signs are drawn in it stroke by stroke; the target's own signs are not used.

### Cinder Fissure

| File | What | SHA-256 |
| --- | --- | --- |
| `cinder-fissure-color.png` | plates of basalt | `de8a8c83310398eff1f104baa58d76cbe872f504757f9f8c1d7e3eabd0e721c8` |
| `cinder-fissure-data.png` | height, heat, rock | `6491729667992c28b64d4cc92df16685c6a0cec1bed6b6d4ff86b1d3a5accc1f` |
| `cinder-fissure-fringe.png` | broken lumps of rock | `6582abf5658d729a2f99ab064d94019ebc3a35b5c3dd247db52d701e02785224` |

- Target: task `01a2b2b1-8213-754e-b091-c395c8af5339`: thick broken basalt plates that do not fit, slow lava deep between them.
- Rock: task `01a2b2b2-1051-7282-b8cc-37428f967f37`: flat plates of black basalt with melt in uneven gaps.

`fire_strips.py cinder-fissure` makes the strip. `cinder_rocks.py` renders the lumps in Blender 5.3 with the same rock on them; `pack_fire_fringe.py` and `cinder_crumbs.py` pack that render.

### Crimson Oath

| File | What | SHA-256 |
| --- | --- | --- |
| `crimson-oath-color.png` | dark steel, strands of blood, cut signs | `dbdf06fcab8c233117ac0e72ba861b898dc1c5f6d476c2ddb91464aadf5fa758` |
| `crimson-oath-data.png` | height, light in the signs, depth of the blood | `d934c40cb0b872da8357955ccd3e37b9eef89d335de4b10e5d0ad703db73d951` |

- Target: the user's own picture. Which tool made it is not recorded in the notes.
- Steel: task `01a2b2b4-0c43-775b-bcea-f43f26588e35`: old forged steel with an empty groove and an uneven net of wet blood.

`crimson_oath_blade.py` keeps about 8% of the surface under blood and draws the signs, which are no script. The ropes are geometry made in code.

### Thunder Vein

| File | What | SHA-256 |
| --- | --- | --- |
| `thunder-vein-color.png` | bright cracked steel | `e7c28ff79abf8fad5bacdf083b48f10576528f0b78a267f3615f61e3dd20553b` |
| `thunder-vein-data.png` | height, cracks, crawling arcs | `72a94094d2cfb629e8cd149e6dc83f1d170b9e16a8a95fabd5f450bac4d488de` |
| `thunder-vein-fringe.png` | small bolts on the edges | `73df0ce72b117d3fd469117e0a476525670c428f92a502266a9117022541f8e7` |

- Target: the user's own picture. Which tool made it is not recorded in the notes.
- Steel: task `01a2b2b2-654b-77ed-8f4b-ccf526be6a58`: bare, pale sword steel with hairline cracks, some heat-tinted blue.

`thunder_vein_bolts.py` grows every bolt and arc by dielectric breakdown, no picture used; `thunder_vein_strip.py` makes the strip from the steel and those arcs.

### Geodeheart

| File | What | SHA-256 |
| --- | --- | --- |
| `geodeheart-color.png` | rock, agate and amethyst; alpha is height | `31d92a1aafed165d52559aadeef62dffb82e14eaf6387da1017f59041f655821` |
| `geodeheart-data.png` | which way facets lean, rock, clear crystal or bare steel | `0de1e3b84dadef0cdfea979692db6b0d5ce7949a45ca8e50d2e6f621265e77fa` |

- Target: task `01a2b2b1-b188-75e0-af86-64c383657afc`: a blade overgrown with gray rock, broken open on a long geode.
- Geode: task `01a2b2b1-ddfe-7387-bba7-88ecdbb24116`: a long strip of a split geode, seen flat.

`geodeheart_strip.py` makes the strip: only the rock of the geode picture is used. The hollow and its crystals are our own, modeled by numbers in `geodeheart_hollow.py`; the first version's crystal clusters on the edge, their painting and their Blender script are gone.

### Wandering Moons

| File | What | SHA-256 |
| --- | --- | --- |
| `wandering-moons-color.png` | tarnished silver | `90cca7c07c6e60c825a3abd09d073f4cb7abdd4efc33e1f9cf70a7d309a8f679` |
| `wandering-moons-data.png` | height, low light, bare silver, open sky | `fe8b8e5d979d3f438432e87b59919bfdcefcd60ca2f8a9d8213ccf985d480852` |
| `wandering-moons-fringe.png` | soft haze | `5a78161973c7113c5e002061794de17226cca20de7c3eb1264a56d607deade01` |

- Target: task `01a2b2b1-bfa8-7184-867c-4d51b021663a`: old silver pitted with craters, a cold band of light, three small broken moons.
- Not used in the end: task `01a2b2b1-e7b6-7272-bc22-53ebb2a585b9`, a flat plate of cratered silver.

`wandering-moons_strip.py` makes blade and haze from numbers alone; `wandering-moons_moons.py` renders the moons in Blender 5.3 (Cycles) and packs them.

### Pale Procession

| File | What | SHA-256 |
| --- | --- | --- |
| `pale-procession-color.png` | old cracked bone; alpha is pits | `cc511d5b6813a88edffbd306f2a6790986967b9048e97564c54c98dffc67140b` |
| `pale-procession-data.png` | height, light in the marrow line | `235e90f5b676973ed61d94ef8fb77a045828e8bb7fe91318a353954425008cdd` |
| `pale-procession-fringe.png` | noise for the ghost fire | `a5513cfb92d36bb35c053f694696d017705ade5fccb1ce1133fbc327590e6ca1` |

- Target: task `01a2b2b4-4ed9-7012-8bc6-3f1aecb0211d`: a blade of old porous bone, ghost fire, tall wisps that faintly suggest hooded walkers.
- Bone: task `01a2b2ff-e770-7119-ae83-353f2b48414c`: one flat slab of very old dry bone.
- Not used in the end: task `01a2b2b5-3744-7384-a6a8-d78a087a7bc9`, a first bone that read as bark.

`pale_procession_pack.py` makes all three: the first two from the bone, the last from noise.

### Hollow Star

| File | What | SHA-256 |
| --- | --- | --- |
| `hollow-star-color.png` | dark split iron | `4198f5ddfe0c27a43b996de0bb2ce70790c3013929ac3c353a2b4fb257a45d43` |
| `hollow-star-data.png` | height, distance from the gap's wall | `27ef3c3ca8f2d4a9ae589723a162a41e6b1117ab11a21e8552bb96641773950d` |

- Target: task `01a2b2b2-5a41-7075-a303-8f2cd9abe474`: a sword split lengthwise, dense starlight in the gap.
- Iron: task `01a2b2b9-f481-70d6-9055-15c511fa498b`: a flat piece of dark iron blade with one crooked gap, painted plain white.

`hollow_star_paint.py` makes both. The stars are drawn by the shader.

### Starless Maw

| File | What | SHA-256 |
| --- | --- | --- |
| `starless-maw-color.png` | gray steel | `b9edd206d572b8730ed7fb972c834dfa97b641a4bce29b3e6cf58e6e0470c792` |
| `starless-maw-data.png` | height, fine broken scratches | `ff0c0a3b869b1a294f0e6806fac77c9edbc8cce790f20b47f99c9a7f5e86f2d5` |

- Target: task `01a2b2b2-4c7b-7411-9531-d588918d68c5`: near-black steel with one small pit of perfect black, everything bending toward it.
- Steel: task `01a2b2b9-e7ad-7529-82b6-da8483284bfe`: a flat piece of blackened steel with long fine scratches.

`starless_maw_paint.py` makes both; the scratches are our own code.

### Vigil Dawn

| File | What | SHA-256 |
| --- | --- | --- |
| `vigil-dawn-color.png` | torn sheets of old gold leaf | `ba6a4710b48a9da19095e751934422028b1d2151a4c182ff6f0f19838d2546ec` |
| `vigil-dawn-data.png` | height, light in the cracks, nearness of a crack | `1a8b58ef9a895de8ccf712480fdc7e87c2c2761ade6fb10185bebd82d61c68a5` |
| `vigil-dawn-fringe.png` | torn leaf off the edges | `cbade4c52b6b262a792c098541bf8659aa02eb00a235559c6946e8b3bc46033a` |

- Target: task `01a2b2b4-4a99-750e-9109-bb4299ed69c0`: scorched, crazed gilding with white-gold light through every crack.
- Gilding: task `01a2b2b5-2de2-73ba-ab8d-e0a381016644`: a flat strip of very old gilding, cracked and scorched.

`vigil_dawn_pack.py` makes all three from the gilding.

## Fog of Hoarfrost Creep (2026-12-26)

The sixth and seventh sheets of `assets/vfx/sheets.png`, `fog-well` and `fog-curl`: clouds of cold smoke solved in Blender 5.3 (`scripts/vfx/sim_fog.py -- --puff 2` and `4`, `--name calm --resolution 128 --frames 40 --skip 0`) and packed by `scripts/vfx/pack_fog.py DIR 2 4`. Original work ([ADR 0200](../../docs/decisions/0200-each-infusion-its-own-shape.md)). All infusions use them, each in its own colors.

## Smokes of the infusions (2026-12-26)

The last five sheets of `assets/vfx/sheets.png`, packed by `scripts/vfx/pack_air.py` from paintings listed under "The air of five of them": our own simulations and code, no generated picture, no outside art, 0 credits. The first seven sheets are kept as they were. Written with Claude Opus 5.6 (Claude Code) at the user's request ([ADR 0200](../../docs/decisions/0200-each-infusion-its-own-shape.md)). Repository MIT license, no attribution needed.

| Sheet | What | From | Drawn by |
| --- | --- | --- | --- |
| `fume` | heavy fume that boils and rolls over | `adders-weep-air.png` | Adder's Weep |
| `ink-billow` | ink that billows as in water, 10 of its 12 pictures filled in to 16 along the way it flows | `scrivened-steel-air.png` | Scrivened Steel, Hollow Star |
| `coal-billow` | thick coal smoke | `cinder-fissure-air.png` | Cinder Fissure, Ashen Shroud, Thunder Vein, Starless Maw |
| `thunderhead` | one storm cloud that swells and frays | `thunder-vein-air.png` | nothing at present |
| `signs` | three invented signs, written, held and burned away | `scrivened-steel-air.png` | Scrivened Steel |

## Infusion icons (2026-12-21)

`assets/icons/infusions/{glow-whetstone-gleam,glow-ember-temper,glow-adders-weep,glow-ashen-shroud,glow-rime-whisper,glow-scrivened-steel,glow-hoarfrost-creep,glow-cinder-fissure,glow-crimson-oath,glow-thunder-vein,glow-geodeheart,glow-wandering-moons,glow-pale-procession,glow-hollow-star,glow-starless-maw,glow-vigil-dawn}-{128,256}.webp`: the icons of all 16 infusions (weapon glows, ADR 0150), the four first and the twelve added on 2026-12-21, one per `weapon_glow` item of `crates/arena-world/src/economy/catalogue.json`, which names each as `infusions/<id>`. All 16 were made with Meshy's image-to-image (`meshy_image_to_image`, model `nano-banana-2`, 6 credits each, 96 credits in all, one generation each, none retried) by Claude (Opus 5.5) on 2026-12-21, while the user was away, from one prompt per icon written for the set: the same sword in every icon (a straight double-edged blade running diagonally from a plain dark iron crossguard and grip in the lower left corner to its point near the upper right), its infusion's light and motion on it, a dark ground in its hue.

- **Every prompt** was the spell icons' brief (docs/ART-PRODUCTION.md) word for word, with "no hands" added to its exclusions, the subject "a single straight double-edged sword blade, shown whole and not cropped, running diagonally from a plain dark iron crossguard and short dark grip in the lower left corner up to its point near the upper right corner, the blade {effect}", then "Spell light: {light}. Background: {ground}, filling the whole square edge to edge, darkest toward the corners, soft mottled brush texture, no shapes or objects in it. Match only the painting style, brushwork, lighting and full-bleed framing of the reference icons; paint the new subject above, not theirs.", sent with the same three style references as the class icons (`test/clout.jpg`, `test/blight.jpg`, `shared/break-free.jpg`), with (effect; light; ground) and Meshy task id:
  - `glow-whetstone-gleam` (`01a29830-118a-72e4-8479-a8a32aca10e5`): bare polished cold steel with a single bright pale silver-white band of sheen sweeping along it and one small sharp white glint on its edge, otherwise plain unlit steel; pale silver-white and cold steel blue, faint; a deep slate blue-grey wash.
  - `glow-ember-temper` (`01a29830-2318-7687-9006-a5d8ab63f0ea`): fresh from the forge, its cutting edges glowing orange-hot, warm molten gold light running up the flat in streaks, a few bright sparks lifting off it; forge orange and molten gold with a near-white core along the edges; a deep dark ember red wash.
  - `glow-adders-weep` (`01a29830-350c-7700-9aa7-a5e1dd72c57d`): coated in glowing wet green poison, dark green ooze sliding over the steel, bright green beads along the edge and luminous green drops dripping from the blade and its point, a thin green fume; sickly bright leaf green with a pale green-white core, never yellow; a deep dark green wash.
  - `glow-ashen-shroud` (`01a29830-4706-75b8-80e6-0320ce7de567`): blackened and wrapped in thick slow charcoal smoke rolling up off it, a few tiny orange embers winking along its edge, flakes of ash drifting; only tiny points of ember orange inside the dark smoke; a dark smoky charcoal blue-grey wash.
  - `glow-rime-whisper` (`01a29830-576c-7384-9363-d10385d233cf`): glowing pale ice blue all over with a white-hot cutting edge, a soft white frost mist trailing off it; ice blue and white; a deep midnight blue wash.
  - `glow-scrivened-steel` (`01a29830-74ef-722d-9c66-2e221a7312ff`): dark steel with glowing gold abstract angular carved strokes climbing up the middle of the blade, simple marks that are not letters and not runes, small gold motes rising from it; warm gold with a pale gold-white core; a deep night blue-black wash with a faint warm gold glow behind the blade.
  - `glow-hoarfrost-creep` (`01a29830-8685-731c-a0d0-621a1d45c5c8`): crusted with feathery white rime frost crystals growing up from the crossguard over its lower half, its upper half glowing cold blue, a cold white mist spilling down off it; white and pale cold blue; a deep cold blue wash.
  - `glow-cinder-fissure` (`01a29830-981e-7293-9e36-e5b5ab0ef6be`): covered in a black charred crust cracked into plates, bright molten orange-gold light glowing in the cracks like lava, small cinders lifting off it; molten orange and gold, near-white in the widest cracks; a deep dark red-black wash.
  - `glow-crimson-oath` (`01a29830-a99a-7777-b3f4-42d43aeedaab`): burning hot crimson leaning to magenta all over with a white-hot cutting edge, a torn trail of black smoke dragging behind it, crimson embers; hot crimson and magenta with a white core; a deep dark crimson wash.
  - `glow-thunder-vein` (`01a2982f-1dd5-7392-bf84-72bdda6d0194`): dark steel with crackling blue-white lightning arcs crawling along it and jumping between its edges, one jagged arc leaping down from its point, small sparks spitting off; electric pale blue and violet-tinted white; a deep stormy indigo wash.
  - `glow-geodeheart` (`01a29830-baab-75f2-b1c5-fc344db06bbe`): with rough amethyst crystals grown out of both cutting edges like a split geode, the blade between them faceted violet crystal glowing from within, small sharp glints; amethyst violet with pale lavender-white glints; a deep dark violet wash.
  - `glow-wandering-moons` (`01a29830-daa9-72ae-bb5c-53e1ae90cb24`): softly lit, with three small pale glowing orbs like tiny moons circling it at different heights, each orb leaving a short curved streak of light behind it; pale silver-lavender moonlight; a deep night blue wash.
  - `glow-pale-procession` (`01a29830-ebbd-7371-85ee-957a7d34985c`): wreathed in a ghostly see-through teal-white flame flowing up the steel, pale ghost wisps curling and rising off it; pale ghostly teal and white; a deep dark teal wash.
  - `glow-hollow-star` (`01a29830-fd84-71b5-872f-d65761ebacfd`): glowing deep violet round a star-white cutting edge, a long trail of night-black smoke with violet light inside it, small motes of starlight drawn in toward the blade; deep violet with a star-white edge; a deep dark violet-black wash.
  - `glow-starless-maw` (`01a29831-0f17-7267-946a-31bed8eca7d9`): a pure black void that swallows the light, outlined by a bright torn violet-white rim, black smoke pooling round it and small specks of light being pulled into it; only the thin violet-white rim and the specks of light; a deep violet wash.
  - `glow-vigil-dawn` (`01a29831-2044-7214-8ee1-10d1d71b13a7`): radiant with warm white-gold holy light, soft straight rays of light standing out from the blade like a sunrise behind it, a band of brighter light climbing it, small gold motes rising; warm white and soft pale gold; a deep dusky blue wash with a warm glow behind the blade.
- **`glow-levin-edge`** (added 2026-12-26, the seventeenth; Claude Opus 5.6): the same model, three references and 6 credits, task `01a2b5b6-c48c-75b8-8e56-6a25dcb70e95`, from the same brief with the blade "completely sheathed in light green plasma that hugs its outline, a white-hot line of energy down its middle, short jagged light green lightning arcs" on a deep green-black wash. Master `glow-levin-edge.png` SHA-256 `6d94de2890cd75666074f738eb96803d20ea7dac3d91ebb52f3f657456baf9c7`.
- **Masters** (gitignored), SHA-256, under `assets/icons/source/infusions/`, all 1024² PNG:
  `glow-whetstone-gleam.png` `7304834dcc3a46d0cef18c4bc5a8cc9c29e2468f8c7d1130ad817fcf81bbd4ff`,
  `glow-ember-temper.png` `30a2d7cd493118de2dde47c79277c0672e660cc08f2e02e4a43c2e163bd1fd01`,
  `glow-adders-weep.png` `b2ab28711280c26f06c3095dac05cb1b1da79e210677bf2b1b7af73c35211491`,
  `glow-ashen-shroud.png` `68f3cbbc465d3a5060b0d7ccae6c6cdd65019f4782baeac2867d596030d4fd25`,
  `glow-rime-whisper.png` `a842e5a252374a517fb20f8671f0eb0c750feb64a5057c7017f77653974fb1f5`,
  `glow-scrivened-steel.png` `b1c7291730822b4a2577dd4cab2c6ee06080cce97193194a28ed0da97f0b686b`,
  `glow-hoarfrost-creep.png` `965a447f8061fecc407fb532110997b77330fbd06ef20a189ace27f8193eb63e`,
  `glow-cinder-fissure.png` `831538d6b40e759bebf8be2048eb51395bc4167c7d951d81644acb34e8ac8520`,
  `glow-crimson-oath.png` `d67bff5e903d8cef37679a2e258451571030b97f0bf1dd6112d848acd81c9d83`,
  `glow-thunder-vein.png` `f9ba72cd0b604f15a649b1558f5047c8e06d6cde8c3926384b91f9db991d9835`,
  `glow-geodeheart.png` `50b3fa78a359140d9e45695192f48d657985043864f7ef4a02fc857b0707c416`,
  `glow-wandering-moons.png` `0f10cd5fd9d1820f54ef9de1249c95ee6bfda8493f5416a3075f65f432cd3dd7`,
  `glow-pale-procession.png` `b09c7161ae8142047db4af87dd32d3ed1caf1c906738eb6cc6f9038d8201bb19`,
  `glow-hollow-star.png` `e93e109820152c88fba2ab0942ffdda541297ef8f2c4aad8310df3c9edd9c15c`,
  `glow-starless-maw.png` `4284634febe7a77d83bfb02718dc41c3da36ad86462fe4e9b08204121cf092d1`,
  `glow-vigil-dawn.png` `e7fd81e4565ebc7b073cc087b4cc6e91e3bec9c66df8c1fde04ad11e2c063e1e`.
- **Prepared** by `scripts/prepare_infusion_icons.py`, which uses `scripts/prepare_icons.py`'s downscale (whole square, linear light, blacks lifted to night-1), except Rime Whisper's, whose master came with a thin pale border: its centred 930 px square is used.
- **Notes from the review:** every icon paints its own infusion on the one sword; none has text, a face, a hand or brown. At 40 px they read by colour and silhouette (the venom's drips, the smoke, the crystals, the moons, the black void blade). Scrivened Steel's gold marks are a zigzag of strokes, near to a pattern of runes though not letters. `nano-banana` models are Google's Gemini image models, so the output probably carries Google's invisible SynthID watermark (not checked). AI assistance does not establish exclusive rights.

## Infusion matter: blood, lightning, ice (2026-12-25)

`assets/textures/infusions/*-data.png`, linear data that `weapon_glow.wesl` colours and lights ([ADR 0200](../../docs/decisions/0200-each-infusion-its-own-shape.md)). Original, made by the scripts below, written with Claude Opus 5.6 (Claude Code) at the user's request; fixed seeds; no outside picture, model, texture or generation service, no credits. The user approved the blood and the lightning from sheets on 2026-12-25; the ice awaits their review. Repository MIT license, no attribution needed. Meant for spells too: the two throws of blood in `drops-data.png` are drawn by nothing yet. Since the paintings of 2026-12-26 (above) no infusion draws any of the five; they still load with the game.

| File | What | Made by (`scripts/vfx/`) | SHA-256 |
| --- | --- | --- | --- |
| `blood-data.png` (512x2048) | blood that covers a blade, 16 frames | `make_skins.py blood`: a liquid simulation in PyTorch | `b28d734f3023003a64115b94113ab535c2fc4c0357ec2bd18302918bd8c2dc36` |
| `storm-data.png` (512x2048) | arcs that crawl on a blade, 16 frames | `make_skins.py storm`: dielectric breakdown | `889c2a0855d6824e6f4134fd4efac931cd4b96c763e1b0394f5ffe764387bbbc` |
| `ice-data.png` (2048x512) | ice grown on a blade, its shards lit from inside | `render_ice.py`: Blender 5.3, Cycles | `87a6eca50ae56625b963b60f403fd3ea13923f401d4fa150a988f2597a53fa64` |
| `bolts-data.png` (1024x1024) | eight great bolts | `make_bolts.py`: dielectric breakdown | `9337769adba56fce7184ff4a65113ff473508a927281ff638233809b8edc6a7b` |
| `drops-data.png` (1024x1024) | two throws of blood in eight frames, six ropes that sag and snap | `sim_blood.py`: Blender 5.3's liquid (Mantaflow); `blood_strands.py`: the equations of a liquid thread | `0bd90f9057835d7d9e00ae2b5a14947e68f3392a30783d4d268504d2c9ffa8cf` |

`pack_infusions.py` packs them from the git-ignored `target/vfx-cache`; `--check` compares.
