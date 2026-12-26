# ADR 0200: Each infusion has its own material, place and movement

Date: 2026-12-25, rewritten 2026-12-26. Status: **Hoarfrost Creep accepted** by the user in the lab and in the game on 2026-12-26. **The other fifteen are proposed**: built the same way, waiting for the user's verdict. None is merged (branch `feat/infusion-set`). Replaces how infusions look in [ADR 0196](0196-infusions-of-rough-matter.md) and the wide soft air of [ADR 0180](0180-infusions-burn-in-soft-air.md). Their rules stay: no bubble, no orb at the tip, a body in front hides the light, no trail at a run.

## Context

The user, after playing with the infusions of ADR 0196: "infusions are all a very similar effect and style. they are much better now, but are all super similar."

They were one recipe in sixteen hues: a rough blade, the same torn haze, the same small bits, the same rag behind a swing. From the game's camera a blade is about 18 pixels long; what was left of it was one cloud in sixteen colors.

The first answers were different but worse: "more unique each, but not the level of quality the homogenous ones were". After ten rounds of numbers the user asked for a mockup first. Hoarfrost Creep was then built against a picture, one layer at a time, and accepted in a morning. The rest follow its method.

## Decision

**An infusion is told by its material, the place where it is thickest, and how it moves.** Hue comes last. No two share material and movement. Common and uncommon ones are quieter, not worse finished. Only the blade (the weapon's marked Glow part) changes; grip, guard and pommel stay.

**A target picture first.** Each is taken apart into layers, and each layer is made and judged beside the picture before the next. Whetstone Gleam alone has no picture. The method is the `infusion-vfx` skill; the tool is the lab of [ADR 0206](0206-an-infusion-lab.md).

**Layers.** An infusion uses those it needs:

| Layer | What | Code in `weapon_glow/` |
| --- | --- | --- |
| Blade | a painted strip over the steel, both edges whole, lit by the scene, running 6 mm into the guard for a clean joint | `blade.rs`, `<id>/blade.wesl` |
| Edges | a painting on sheets that stand on the measured outline, two to an edge | `fringe.rs`, `<id>/fringe.wesl` |
| Air | up to 16 cards that the infusion's shader places: bolts, flakes, walkers, moons, a sheet of dust | `air.rs`, `<id>/air.wesl` |
| Liquid | real geometry fitted to the blade: ropes, or a slab of slime with hanging strings | `coil.rs`, `slime.rs`, `<id>/coil.wesl` |
| Bits and clouds | emitters: simulated fog, embers, dust, drops | `[emitters.gw-*]` |
| Light | on the hand and the floor | `light` in the glow |

- **Own files.** Each infusion has its own shaders and its own paintings (`assets/textures/infusions/<id>-*.png`, provenance in `assets/README.md`), so one can change without touching another. The numbers are `coat`, with `coil` inside it, in `[glows.*]` of `visuals.toml`. A glow with a coat no longer draws the old shell, and `halo = 0.0` drops the old aura.
- **Paintings load when somebody first wears the infusion.** Until then the blade is bare steel.
- **A swing leaves next to nothing.** A blade trails only while its own hand strikes. Speed alone cannot tell a swing from a run: an arm carries a dagger's tip at up to 11 m/s and a greatsword's at up to 19. Most trails now last 0.02 to 0.06 s and are faint. Hoarfrost Creep and Geodeheart keep 0.16 s.

**Light in WebGL2 is cheaper.** Every `blade.wesl` takes the scene's light from the shared `light.wesl`. In WebGPU that is Bevy's full lighting. In WebGL2 the browser needed over three seconds for each shader that holds all of it, with the game standing still. There the blade now gets the sun, the sky and the ambient light, but no lamps and no shadows. Measured in the lab on an RTX 3070 Ti, a new infusion stops WebGL2 for 0.4 s instead of 3.4 s. WebGPU stops for about 0.3 s, unchanged.

### The sixteen

| Infusion | Rarity | Structure | Thickest | The blade becomes | How it moves | Bits | What a swing leaves | State |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Whetstone Gleam | common | bare | nowhere | fresh ground steel | a glint runs up the edges every few seconds | a filing now and then | short sparks | proposed |
| Ember Temper | uncommon | flame | one edge, middle to point | forged steel, one edge hot | low flames lick up off that edge | sparks, scale | a faint smear | proposed |
| Adder's Weep | uncommon | slime | one edge, over both flats | black steel, eaten | bubbles swell and burst; strings stretch and part | drops, low fume | a faint smear | proposed |
| Ashen Shroud | uncommon | flakes | round the whole blade | charcoal under ash | scraps loosen, lift, turn and crumble | ash dust, dark smoke | a faint smear | proposed |
| Rime Whisper | rare | blown snow | one edge, out to the side | black ice over steel | grains blow off in gusts, then calm | few dry specks | more specks, no trail | proposed |
| Scrivened Steel | rare | script | both flats | scorched steel, signs cut in | an unseen pen writes from guard to point; signs cool and die | burnt slivers, embers | a faint smear | proposed |
| Hoarfrost Creep | rare | frost and fog | both edges, uneven | frosted ice, teal depths | thick cold fog sinks | ice dust, rare glints | fog along the path, a breath of powder | **accepted** |
| Cinder Fissure | rare | crust | the river down the middle | basalt over melt | melt creeps, its skin tears and closes | crumbs that fall, embers, thin smoke | a faint smear | proposed |
| Crimson Oath | epic | ropes | round the blade, 0.13 to 0.9 of its length | gray steel, glowing signs | swellings travel along the ropes; tips let go of drops | few drops, faint wisps | a faint smear | proposed |
| Thunder Vein | epic | bolts | all along, forking out | silver steel, dark cracks | bolts strike, strike again and break up | fine sparks, short wisps | a scrap at the point | proposed |
| Geodeheart | epic | growth | the hollow, clusters on one edge | rock broken open on amethyst | a violet light passes from guard to point | falling grit | gray dust, 0.16 s | proposed |
| Wandering Moons | epic | orbit | well off the steel | cratered old silver | three moons roll on tilted roads; a band of moonlight wanders | moon dust | more dust, no trail | proposed |
| Pale Procession | epic | procession | beside the blade, traveling | old cracked bone | veiled figures walk up it and leave at the point | motes | a faint smear; the walkers fade | proposed |
| Hollow Star | legendary | split | a gap, widest near the middle | dark iron, torn in two | stars drift, flare and die; splinters fall in | motes drawn in | a scrap at the point | proposed |
| Starless Maw | legendary | hole | one small hole, 0.4 of the way up | gray steel, drawn in | crumbs and dust circle in and are gone | black ash, drawn in | a scrap at the point | proposed |
| Vigil Dawn | legendary | rays | from the cracks, all along | scorched gold leaf | light swells from guard to point; soft fans come and go | burning leaf, dust, embers | next to nothing | proposed |

- **Whetstone Gleam.** Some 2,200 single scratches on an even grain, a finer bevel, dark oil streaks. The edge is always the brightest line. No air and nothing on the edges.
- **Ember Temper.** The hot edge runs from yellow-white through orange and cherry to dark steel; scale stays darker. The flames are our own fluid simulation, 32 looping frames. They lean upward however the blade is held, and lie back along it at a run.
- **Adder's Weep.** One mass creeps from one edge over both flats, green light coming unevenly through it. Five strings hang straight down in the world. One side of the steel stays free. Its color is the one the user liked before.
- **Ashen Shroud.** Charcoal split into uneven blocks. Spots of fire wake deep in the cracks, live some seconds and go cold. The flakes are torn, folded scraps: thin curls read as hair. It gives very little light.
- **Rime Whisper.** Cracks and bubbles lie at four depths and shift as the blade turns. Snow is packed on one edge; the other is a bare steel line. From afar the grains are drawn larger and fewer, so nothing flickers.
- **Scrivened Steel.** 26 invented signs, no alphabet's. Each goes from white through orange to red and out. Ink-black smoke stays on the blade. The point stays dark.
- **Hoarfrost Creep.** Painted ice with depths that move behind the frost, painted feathers on the edges, and simulated clouds mostly behind the blade. The user chose the blade, the frost and the fog one by one.
- **Cinder Fissure.** The eye's ray goes down into the gaps, so the plates hide what lies behind them. The river is drawn in the shader, wide in three places. Rendered lumps of rock break the outline.
- **Crimson Oath.** One heavy rope and a thin one, melted into one skin that darkens with thickness, like glass. The blade shows through. The user made its target picture.
- **Thunder Vein.** Sixteen bolts grown by dielectric breakdown, each on its own clock; one along the blade is always alive. None goes round the point. The user made its target picture.
- **Geodeheart.** The hollow has real depth and shadows itself. Clusters of very different size stand on one edge only. The last tenth of the blade is bare steel.
- **Wandering Moons.** The light in the craters is worked out per texel, shadows included. The dust lies where each moon lost it, in clumps, and is gone after about a quarter of the road.
- **Pale Procession.** Three walkers from four figures, each turned and stretched by chance, by turns left and right. They fade from 0.5 m/s and are gone at 1.6 m/s, or they would smear. Ghost fire stands on the edges.
- **Hollow Star.** A dark gap with single stars at three depths, in clusters with dark between. Its light falls on the broken faces. No smoke: it gathered at the tip.
- **Starless Maw.** The painting itself is laid along the way water runs to a drain, so the steel bends in and goes dark. A thin, uneven ring of light lies close round the hole.
- **Vigil Dawn.** Large torn sheets of old leaf, about half of it scorched. Eleven soft fans start at the strongest lights in the cracks, behind the blade, and fade in a run or a swing.

## Cost

**Download and graphics memory** (2026-12-26, the built files): an infusion is 3.1 to 8.1 MB packed and 4.9 to 12.6 MB on the card, loaded when somebody in view first wears it; Pale Procession and Vigil Dawn, painted at twice the width, are the largest. All sixteen together: about 80 MB and 119 MB.

- **In a frame:** infusion lab, 1920x1080, no frame cap, RTX 3070 Ti, one greatsword, middle of five takes beside plain steel. Where the plain takes were steady, each of the fifteen costs up to about 0.2 ms more, close up and swinging as well as at the game's distance, in both renderers. Plain steel is about 1.2 ms in WebGPU and 0.9 ms in WebGL2. Other work on the card spoiled some plain takes; nothing is read from those.
- These runs are from before the cheaper WebGL2 light. Those of Thunder Vein, Pale Procession and the three of fire (Ember Temper, Ashen Shroud, Cinder Fissure) are also from before their last changes.
- **Hoarfrost Creep** is the dearest: 3 to 5 ms close up and swinging in WebGPU, against 1.4 for plain steel in its own run, and about 0.2 ms more at the game's distance.
- **Crimson Oath's ropes** take 10 to 18 ms to mesh, once for each weapon, in a native optimized build.
- **Not measured:** several infused fighters at once, other graphics cards.
- The five textures of round 9 (`blood-`, `drops-`, `storm-`, `bolts-` and `ice-data.png`) still load with the game, though every infusion now has a coat and draws none of them.

## How it was judged

A fresh agent saw stills (close, both weapons, the game's distance) and film frames without names, Hoarfrost Creep among them, and gave each a score for finish out of 10. The bar was to match or beat it.

| Round | Scores | Hoarfrost Creep |
| --- | --- | --- |
| 1 | Scrivened Steel 8, Thunder Vein 7.5, Geodeheart 7.5, Whetstone Gleam 6 | 5.5 |
| 2 | Crimson Oath 7.5, Vigil Dawn 7 | 5.5 |
| 3 | Cinder Fissure 8, Ember Temper 8, Ashen Shroud 6.5 | 4.5 |
| 4 | Wandering Moons 7.5, Rime Whisper 6.5 | 5.5 |
| 5 | Pale Procession 7.5, Adder's Weep 7 | 5 |
| 6 | Hollow Star 7.5, Starless Maw 6 (sent back) | 4.5 |
| 7 | Starless Maw 7 | 6 |

Scores compare within a round, not across rounds. They are agents' opinions, not the user's. Nearly all were changed a little after their score, to repair what the judge named, and were not scored again.

**Checked:** each in the lab in WebGPU and WebGL2, with a dagger and a greatsword, without a shader error. Scrivened Steel and Vigil Dawn were not seen on the dagger in WebGL2. With the cheaper light the looks were compared and found the same, and 238 tests passed.

**Not checked:** the fifteen in a match or in a character's hands, two infused daggers at once, other weapons than these two, anything held for longer than a film, and the whole set side by side for likeness.

## What was tried and dropped

- **Formulas for matter.** Ribbons for bolts and round dots for blood looked cheap at once. Blood and lightning need art or simulation of the real thing.
- **One haze for all.** Three new blades in the same round haze looked like the old ones from the game's camera: the haze was the outline. Air must have the shape of its own matter, or be absent.
- **Loose pieces thrown by a swing.** Sheets of blood, broken bolts and snapped crystals flew on alone and read as scraps.
- **Ice as geometry.** Large crystals were too big and not convincing; small needles came out "solid white" and "like hair". Frost is a painting with soft, see-through edges.
- **All layers at once.** Ten rounds changed everything together, so no round said which layer was weak.
- **A likeness test by shape alone.** Agents named blood, lightning and ice rightly in every version, good or bad, so it could not choose between them.
