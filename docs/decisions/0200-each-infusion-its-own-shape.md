# ADR 0200: Each infusion has its own material, place and movement

Date: 2026-12-25, rewritten 2026-12-26. Status: **accepted** by the user on 2026-12-27, who had them pushed after playing with them: the whole set, Levin Edge (epic, a plasma blade) with it. Hoarfrost Creep was accepted first, on 2026-12-26; Levin Edge and Thunder Vein carry the user's own numbers from the lab. The air of all but Levin Edge's plasma is particles let go into the world, not pictures that turn to the camera ("A body of air"). Replaces how infusions look in [ADR 0196](0196-infusions-of-rough-matter.md) and the wide soft air of [ADR 0180](0180-infusions-burn-in-soft-air.md). Their rules stay: no bubble, no orb at the tip, a body in front hides the light, no trail at a run.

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
| Liquid | real geometry fitted to the blade: ropes, or a slab of slime with hanging strings | `coil.rs`, `slime.rs`, `<id>/coil.wesl` |
| Air | particles let go into the world: simulated clouds on flipbook sheets, embers, dust, drops | the `shed` lists with `fog = true`, `[emitters.gw-*]` |
| Fixed small things | cards that the infusion's shader places in the blade's own space. Thunder Vein's bolts and Wandering Moons' moons only | `air.rs`, `<id>/air.wesl` |
| Light | on the hand and the floor | `light` in the glow |

- **Own files.** Each infusion has its own shaders and its own paintings (`assets/textures/infusions/<id>-*.png`, provenance in `assets/README.md`), so one can change without touching another. The numbers are `coat`, with `coil` inside it, in `[glows.*]` of `assets/data/visuals/`. A glow with a coat no longer draws the old shell, and `halo = 0.0` drops the old aura.
- **Paintings load when somebody first wears the infusion.** Until then the blade is bare steel.
- **A swing leaves next to nothing.** A blade trails only while its own hand strikes. Speed alone cannot tell a swing from a run: an arm carries a dagger's tip at up to 11 m/s and a greatsword's at up to 19. Most trails now last 0.02 to 0.06 s and are faint. Hoarfrost Creep and Geodeheart keep 0.16 s.

**Light in WebGL2 is cheaper.** Every `blade.wesl` takes the scene's light from the shared `light.wesl`. In WebGPU that is Bevy's full lighting. In WebGL2 the browser needed over three seconds for each shader that holds all of it, with the game standing still. There the blade now gets the sun, the sky and the ambient light, but no lamps and no shadows. Measured in the lab on an RTX 3070 Ti, a new infusion stops WebGL2 for 0.4 s instead of 3.4 s. WebGPU stops for about 0.3 s, unchanged.

### A body of air

The user's judgment of the first finished set (2026-12-26): Hoarfrost Creep's big fog was a favorite part and the others lacked it. *"each infusion needs to come up with a way to fill in the same area as hoarfrost, not all with the same smoke, but with an effect that fits their infusion."* So each of the fifteen got a body of its own matter. Before it they covered 24 to 41 % of Hoarfrost's area.

**First answer, refused the same day:** up to 16 large pictures a blade that turned to the camera, set out by each infusion's own `air.wesl`. They turned as the camera turned, looked like paper from the front and left no thick trail as Hoarfrost Creep does. What follows is the second answer.

- **Let go into the world, as Hoarfrost's fog is.** Each blade sheds many small clouds. They are whole from every side, lie along the way of a swing, and are drawn after a runner. Usually three emitters, `gw-<name>-well` and `-curl` behind the blade and a thin `-veil` before it, and then specks. They are `shed` lists with `fog = true` in `assets/data/visuals/`, so a look is changed without Rust.
- **As large as Hoarfrost's fog, of its own matter:** dark fire smoke, oily smoke lit by melt, blood mist, heavy fume, ink in water, a storm cloud, driven snow, metal dust, a nebula, smoke drawn into a hole, violet crystal dust, ghost mist, golden haze, ash. Wandering Moons is slim on purpose, so that the weapon does not look bulky. Ember Temper has only its flame and thin smoke.
- **Shared flipbook sheets.** `assets/vfx/sheets.png` holds 12 sheets, the most the loader takes. Five are the infusions' own (`fume`, `ink-billow`, `coal-billow`, `thunderhead`, `signs`), packed by `scripts/vfx/pack_air.py` from paintings already made. `thunderhead` is drawn by nothing at present: Thunder Vein's cloud uses `coal-billow`. The shader blends each of a sheet's 16 pictures into the next. A cloud with fewer source pictures is filled in along its flow, never by showing one twice: repeats made Scrivened Steel's ink look choppy.
- **Cards only for small things with a fixed place at the blade.** Thunder Vein has 144: six bolts of 24 pieces, jagged paths in three dimensions, of which only the thickness faces the eye. Wandering Moons has three moons on roads in the blade's space, lit from one place in the world. All others have `cards = 0`.
- **Measured:** `scripts/infusion/fill.sh` compares the area with Hoarfrost's in the same take, once for all that can be seen and once for what is plain. The aim is 90 to 130 %. The present air has no figures here yet. One number moves by about 20 points from take to take, for clouds come and go.
- **Simulated or computed, not painted:** the clouds come from our own flows and from Blender.
- **It must hold on a runner.** A runner's blade moves at 7 to 15 m/s. An air that faded from 9 m/s left the blade nearly bare in the game, and the film tool hid it: it stepped the clock, so the shaders read a speed of zero. It films live now.
- **It must stand out from the hub's warm stone,** not only from the lab's gray.
- **No solid thing as a flat picture off the blade.** The user called Geodeheart's crystal clusters "2d paper looking geodes" and the weakest of the set. Its crystals are now modeled and lie inside a hollow in the blade.

### The sixteen

| Infusion | Rarity | Structure | Thickest | The blade becomes | How it moves | Air and bits | What a swing leaves | State |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Whetstone Gleam | common | bare | nowhere | fresh ground steel | a glint runs up the edges every few seconds | filings, steel dust, sparks | short sparks | accepted |
| Ember Temper | uncommon | flame | one edge, middle to point | forged steel, one edge hot | one low flame licks up off that edge | thin dark smoke, sparks, scale | a faint smear | accepted |
| Adder's Weep | epic | slime | one edge, over both flats | black steel, eaten | bubbles swell and burst; strings stretch and part | heavy fume, drops | a faint smear | accepted |
| Ashen Shroud | rare | flakes | round the whole blade | charcoal under ash | scraps loosen, lift, turn and crumble | ash smoke that climbs, flakes | a faint smear | accepted |
| Rime Whisper | rare | blown snow | one edge, out to the side | black ice over steel | grains blow off in gusts, then calm | driven snow | more specks, no trail | accepted |
| Scrivened Steel | rare | script | both flats | scorched steel, signs cut in | an unseen pen writes from guard to point; signs cool and die | ink in water, burning signs that rise in it | a faint smear | accepted |
| Hoarfrost Creep | rare | frost and fog | both edges, uneven | frosted ice, teal depths | thick cold fog sinks | ice dust, rare glints | fog along the path, a breath of powder | **accepted** |
| Cinder Fissure | rare | crust | the river down the middle | basalt over melt | melt creeps, its skin tears and closes | oily black smoke, red near the melt, embers | a faint smear | accepted |
| Crimson Oath | epic | ropes | round the blade, 0.06 to 0.95 of its length | gray steel, glowing signs | swellings travel along the ropes; tips let go of drops | dark red mist, a few beads of blood | a faint smear | accepted |
| Thunder Vein | epic | bolts | all along, forking out | silver steel, dark cracks | bolts strike, strike again and break up | a dark storm cloud that flashes, fine sparks | a scrap at the point | accepted |
| Levin Edge | epic | sheath | all along, close to the outline | steel under light green plasma | wisps run to the point, arcs snap | none: a body of plasma round the blade, few sparks | a scrap at the point | accepted |
| Geodeheart | epic | growth | the hollow, all along | rock broken open on amethyst | a violet light passes from guard to point | violet dust, glittering grains, grit | gray dust, 0.16 s | accepted |
| Wandering Moons | uncommon | orbit | close round the steel | cratered old silver | three small moons drift on tilted roads; a band of moonlight wanders | slim pale mist, dust | more dust, no trail | accepted |
| Pale Procession | uncommon | ghost mist | round the whole blade | old cracked bone | a dead light passes up its cracks; ghost fire on its edges | mist that rises in tall wisps, motes | a faint smear | accepted |
| Hollow Star | legendary | split | a gap, widest near the middle | dark iron, torn in two | stars drift, flare and die | a dark nebula with gold in it, stars | a scrap at the point | accepted |
| Starless Maw | legendary | hole | one small hole, 0.4 of the way up | gray steel, drawn in | smoke and dust are drawn in and are gone | black smoke, dust | a scrap at the point | accepted |
| Vigil Dawn | legendary | light in haze | from the cracks, all along | scorched gold leaf | light swells from guard to point | warm golden haze, specks, burning leaf | next to nothing | accepted |

- **Whetstone Gleam.** Some 2,200 single scratches on an even grain, a finer bevel, dark oil streaks. The edge is always the brightest line. Round it hang gray grit and filings that flash, and sparks fly off the edge as at a grindstone.
- **Ember Temper.** The hot edge runs from yellow-white through orange and cherry to dark steel; scale stays darker. The flame is our own fluid simulation, 32 looping frames, drawn on the edge by `fringe.wesl`. It leans upward however the blade is held. It is one flame: a second, larger fire that stood off the blade read as vertical strips and is gone. Thin dark smoke, sparks and scale come off it.
- **Adder's Weep.** One mass creeps from one edge over both flats, green light coming unevenly through it. Five strings hang straight down in the world. One side of the steel stays free. Its color is the one the user liked before. Thick yellow-green fume wells off the slime and pours down, heavier than air.
- **Ashen Shroud.** Charcoal split into uneven blocks. Spots of fire wake deep in the cracks, live some seconds and go cold. The flakes are torn, folded scraps: thin curls read as hair. It gives very little light. Thick ash smoke climbs off it, with flakes in it.
- **Rime Whisper.** Cracks and bubbles lie at four depths and shift as the blade turns. Snow is packed on one edge; the other is a bare steel line. Clouds of powder and driven grains fly off it and are quickly gone.
- **Scrivened Steel.** 26 invented signs, no alphabet's. Each goes from white through orange to red and out. Violet-black ink curls round the blade as in water, and burning signs rise in it. The user likes this look and its floating signs. The point stays dark.
- **Hoarfrost Creep.** Painted ice with depths that move behind the frost, painted feathers on the edges, and simulated clouds mostly behind the blade. The user chose the blade, the frost and the fog one by one.
- **Cinder Fissure.** The eye's ray goes down into the gaps, so the plates hide what lies behind them. The river is drawn in the shader, wide in three places. Rendered lumps of rock break the outline. Oily black smoke climbs off it, red only close to the melt.
- **Crimson Oath.** A thin rope and a thinner one wound round the blade, melted into one skin that darkens with thickness, like glass. The blade shows through. Dark red mist hangs round it, not large pieces of blood. The user made its target picture.
- **Levin Edge** (the seventeenth, asked for by the user on 2026-12-26 after Thunder Vein was accepted). One source of light that hugs the blade: white-hot down the middle, light green over the whole of the steel, deep green at its fringe, all of it added to what is behind. The user turned down a version with dark steel showing and a blue charge: it should cover "the whole blade like a lightsaber", in light green. The aura is no picture: six cards are the sides of a box close round the blade, of which the far ones are drawn, and the shader follows the eye's ray through the box (26 steps). So it is soft from everywhere, nothing turns with the camera, and the steel itself hides what is behind it to the pixel. The other cards are arcs (23 each), thick at the steel and fine at the tip. At the user's wish of 2026-12-27 they all flash as one, twice, then stay dark for about a second, and each burst is a new pattern; the glow round the blade is even and soft, for its first licks looked like thin lines. `coat.plasma` in `assets/data/visuals/` holds its colors, brightness, speed, glow, and the number, reach, rhythm and shape of its arcs; no shader needs a change for them. Not measured yet: its frame time.
- **Thunder Vein.** A dark storm cloud that flashes from inside, and six bolts, each on its own clock. A bolt is a jagged path fixed in the blade's space, so whoever walks round it sees its other side. Two of the six run along the steel; the rest go out into the air, mostly a short way. The user made its target picture.
- **Geodeheart.** The hollow holds some 2,000 modeled crystals and has real depth. Violet dust full of grains of very unlike size hangs round the blade; each grain flashes as it turns.
- **Wandering Moons.** The light in the craters is worked out per texel, shadows included. The three moons are small and stay close to the steel. Broad rings of rubble once marked their roads; they made the weapon look bulky and are gone.
- **Pale Procession.** Cold blue-green mist rises round the blade in tall wisps. A dead light passes up its cracks. Ghost fire stands on the edges. The hooded shrouds that walked round it were flat pictures and are gone.
- **Hollow Star.** A dark gap with single stars at three depths, in clusters with dark between. Its light falls on the broken faces. Round it stands a nebula, near black with gold in it, full of small stars that flare once.
- **Starless Maw.** The painting itself is laid along the way water runs to a drain, so the steel bends in and goes dark. A thin, uneven ring of light lies close round the hole. Black smoke and dust are drawn in toward the blade.
- **Vigil Dawn.** Large torn sheets of old leaf, about half of it scorched. A warm golden haze hangs round it, with specks and scraps of burning leaf in it.

## Cost

**Since the air is particles** (frame time not measured yet; the sizes are worked out, not measured): the five new sheets add about 6 MB to the download and some 110 MB to the graphics memory (22 MB each, uncompressed, ADR 0176), for every player and from the start, for all effects share the sheets. An infusion's own files are smaller, for the pictures of its cards are no longer loaded, except Thunder Vein's and Wandering Moons'. The figures below are from **before** that change.

**Download and graphics memory** (2026-12-26, the built files, first bodies of air included): an infusion was 4.2 to 11.2 MB packed and 5.6 to 16.8 MB on the card, loaded when somebody in view first wears it; Vigil Dawn, Pale Procession and Ember Temper are the largest. All sixteen together: about 107 MB and 172 MB.

- **In a frame:** infusion lab, 1920x1080, no frame cap, RTX 3070 Ti, one greatsword, middle of five takes beside plain steel. Where the plain takes were steady, each of the fifteen costs up to about 0.2 ms more, close up and swinging as well as at the game's distance, in both renderers. Plain steel is about 1.2 ms in WebGPU and 0.9 ms in WebGL2. Other work on the card spoiled some plain takes; nothing is read from those.
- **With the first bodies of air** (cards; same method, a take of the greatsword close and swinging, by the makers; not run again for the last small changes): 1.55 to 1.61 ms in WebGPU for Cinder Fissure, Thunder Vein, Rime Whisper, Whetstone Gleam, Geodeheart, Pale Procession, Vigil Dawn, Hollow Star and Wandering Moons, against 1.64 to 1.73 for Hoarfrost Creep and about 1.45 for plain steel. Ember Temper 1.60 against 1.54 for its own plain take, Ashen Shroud 1.71 against 1.55.
- The runs of the first point are from before the bodies of air and from before the cheaper WebGL2 light. Those of Thunder Vein, Pale Procession and the three of fire (Ember Temper, Ashen Shroud, Cinder Fissure) are also from before their last changes.
- **Hoarfrost Creep** is the dearest: 3 to 5 ms close up and swinging in WebGPU, against 1.4 for plain steel in its own run, and about 0.2 ms more at the game's distance.
- **Crimson Oath's ropes** take 10 to 18 ms to mesh, once for each weapon, in a native optimized build.
- **Not measured:** several infused fighters at once, other graphics cards.
- The five textures of round 9 (`blood-`, `drops-`, `storm-`, `bolts-` and `ice-data.png`) loaded with the game, though every infusion now has a coat and draws none of them. Since [ADR 0221](0221-a-smaller-first-download.md) they load only if a glow does.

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

**In the game** (before the air became particles: the hub, WebGPU, a greatsword in hand and at a run, 2026-12-26): seen on a character, 148 to 175 frames a second against 171 with plain steel.

**Not checked:** the fifteen in a match, two infused daggers at once, other weapons than these two, anything held for longer than a film, and the whole set side by side for likeness.

## What was tried and dropped

- **Formulas for matter.** Ribbons for bolts and round dots for blood looked cheap at once. Blood and lightning need art or simulation of the real thing.
- **One haze for all.** Three new blades in the same round haze looked like the old ones from the game's camera: the haze was the outline. Air must have the shape of its own matter, or be absent.
- **Loose pieces thrown by a swing.** Sheets of blood, broken bolts and snapped crystals flew on alone and read as scraps.
- **Ice as geometry.** Large crystals were too big and not convincing; small needles came out "solid white" and "like hair". Frost is a painting with soft, see-through edges.
- **Air as large pictures that face the camera.** Refused by the user: they turn with the camera and look like paper from the front. Flat things with a shape of their own, shrouds and splinters, went with them.
- **Rings round the moons, a second fire on Ember Temper, large sheets of blood.** Bulky, vertical strips, too much.
- **All layers at once.** Ten rounds changed everything together, so no round said which layer was weak.
- **A likeness test by shape alone.** Agents named blood, lightning and ice rightly in every version, good or bad, so it could not choose between them.
