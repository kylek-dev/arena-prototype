# ADR 0200: Each infusion has its own shape and movement

Date: 2026-12-25. Status: in progress at the user's request; four of the sixteen were built as a first step; the user found them "more unique each, but not the level of quality the homogenous ones were", and the parts added "low quality, like the lightning looks worse, the blood looks worse". Three of them (Crimson Oath, Thunder Vein, Hoarfrost Creep) were made again from new source art, result pending the user's review (round 9, branch `pass/infusions-2`). **This branch holds a second, bolder variant of those three (round 10), shown beside it: the user chooses.** The rest wait for that. Builds on [ADR 0196](0196-infusions-of-rough-matter.md), whose rough blades, broad soft air and short trails stay.

## Context

The user, after playing with the infusions of ADR 0196: "infusions are all a very similar effect and style. they are much better now, but are all super similar."

They were: sixteen kinds of rough blade, but round every one the same torn haze of the same width, the same small bits shed, and the same rag behind a swing. At ten metres a blade is about 18 pixels long, its matter cannot be seen, and what is left is one cloud in sixteen hues.

## Decision

An infusion is told by **its structure, the place where it is thickest, and how it moves**; its hue comes last. No two share both structure and place. The rarer, the more happens: a common one is nearly still.

Difference must not cost finish. Every infusion is one body made of up to five layers, each of another size and speed:

1. **The blade itself becomes another material.** Only the blade (the weapon's marked Glow part): the user is content that grip, guard and pommel stay as they are.
2. **One rich matter** with fine detail inside it and strong light and dark, thickest in one or two chosen places and never even along the blade.
3. **A thin, wide, very soft haze** in a deeper hue than the matter, with dark smoke in it. No bubble, no orb at the tip.
4. **A few small sharp bits** of very different sizes, near and far.
5. **Its light** on the wearer and on the ground.

A common one has layers 1 and 4, an uncommon one 1 to 3 or 1, 2 and 4; from rare up, all five. A dagger is far smaller on the screen than a sword, so layers 1 and 2 are exaggerated, and every judgement is made at the game camera's real size.

| Infusion | Rarity | Structure | Thickest | The blade becomes | The matter and how it moves | Haze | Bits | What a swing leaves | State |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Whetstone Gleam | common | bare | nowhere | fresh ground steel | one dull glint crosses it now and then | none | pale sparks at a swing | a few sparks | planned |
| Ember Temper | uncommon | flame | the upper edge, middle to point | steel at forging heat | flames that lick up off one edge | deep red | none | a lick of flame | planned |
| Adder's Weep | uncommon | boil | the point | pitted, eaten metal | acid that swells in bubbles, bursts and drips | none | spat drops | spat drops | planned |
| Ashen Shroud | uncommon | flakes | all round, far off the steel | grey burnt wood | paper-thin flakes that flutter, no light | charcoal smoke | larger flakes | a puff of ash | planned |
| Rime Whisper | rare | streaks | the back edge, heel to middle | frosted dull steel | powder snow blown off sideways | slate blue | grains of snow | a gust | planned |
| Scrivened Steel | rare | script | both flats, at the middle | dark steel cut with letters | lines that write themselves, peel off and hang | ink violet | broken strokes | a line of letters | planned |
| Hoarfrost Creep | rare | crystal | the heel, thinning to a clear point | clear ice | broken teeth close to the steel, lit from inside; cold sinks from them | deep sea blue | shards that hover, fine needles | snapped ice | made again, pending review |
| Cinder Fissure | rare | crust | the middle, wide | black rock | slabs that drift apart over a molten core and close again | rust red | crumbs of rock, embers | chips of rock | planned |
| Crimson Oath | epic | skin | the lower edge, middle to point | wet, dark red metal | hot blood that streams to the point, pulls out in tongues and threads, and drips in a few ropes | black red | few drops, small and large | a torn sheet of blood | made again, pending review |
| Thunder Vein | epic | arcs | the point and the heel, leaping between | black steel, cracked with light | arcs that crawl on it and snap outward; now and then one great forked bolt | indigo | sparks that jump, very small | a broken bolt | made again, pending review |
| Geodeheart | epic | growth | one side only, a third of the way up | split stone | one great cluster of crystal, light turning in it | plum | splinters | shards | planned |
| Wandering Moons | epic | orbit | round the heel, well off the steel | dull silver, cratered | broken moons on wide tilted roads | midnight blue | moon dust | nothing | planned |
| Pale Procession | epic | procession | it travels, heel to point | old bone | pale figures of mist that walk up the blade and leave at its point | sick green | motes | the walkers drawn after it | planned |
| Hollow Star | legendary | split | the whole length, in the gap | two dark halves held apart | starlight in the gap that surges and sinks | deep gold brown | points like stars | two thin rags | planned |
| Starless Maw | legendary | hole | the middle, off the steel | steel that drinks light | a torn disc that is stretched and falls in | violet black | crumbs drawn inward | a black tear, lit at its lips | round one built |
| Vigil Dawn | legendary | rays | the heel | white gold, warm all through | slow rays that fan out from the heel | amber | dust in the light | a fading sheet of rays | planned |

### Source art, 2026-12-25

The first four used the general round dot for blood, two plain ribbons for bolts and the general crystal for ice. Now each matter has art of its own, made before anything is built on it and looked at alone, on dark and on pale ground: `scripts/vfx/make_skins.py` (what covers the steel, as a strip that tiles along it, 16 frames), `render_ice.py` (ice), `make_bolts.py` (great bolts, grown by dielectric breakdown), `blood_strands.py` (ropes, from the equations of a liquid thread) and `sim_blood.py` (blood thrown and burst, Blender's liquid).

They were approved in two steps: the user, of the blood and lightning sheets: "those look much better, approved". The ice sheet awaits them. `pack_infusions.py` packs all of it into five textures, `assets/textures/infusions/` (provenance in `assets/README.md`). Spells can use them later.

How it is built:

- `air = { form, side, down, up }` in `[glows.<id>]`: what the aura's quad draws, and the metres it needs beside, below and above the blade. `haze` (the default) is the air of ADR 0196; `clots`, `arcs`, `shards` and `maw` are new. They are laid out on the eye's own upright axes, so blood hangs whichever way the blade points.
- The first three wear a **skin** from the textures: the same strip covers the steel (the shell) and runs on past its edge into the air (the aura's foremost slice), so matter grows out of the blade rather than lying round it. `at` and `wide` say where it is thickest. The aura's mesh carries the outline of each blade, so this follows any weapon.
- **The air has the shape of its matter too** (round 10). In round 9 all three hung in the same round haze, and from the game's camera that haze was the outline: they looked nearly the same as before. Now:
  - *Crimson Oath:* blood in two heaps with the weapon's own edge bare between them; four heavy torn strands hang from the heaps, taking turns, and stream behind in a run; the haze is only a stain under them.
  - *Thunder Vein:* a black blade in a slim blue sheath, light crawling on two short stretches at a time; now and then one long bolt leaves it, up to 0.7 m, lights the whole blade and is gone. A slice of the quad is wide only while a bolt burns.
  - *Hoarfrost Creep:* a cluster of clear crystals on one edge only, two of them large enough to be seen from afar, and cold fog that sinks and spreads.
- Loose matter lags behind a moving blade and catches up.
- **From afar** the art is smaller than a pixel. By how few pixels wide the blade is, each fades to one strong reading: dark red with its knots alight, black with a few white strokes that jump, a white blade with two broad shards on one side.
- **A swing leaves nothing loose.** Round 9 threw sheets, broken bolts and crystals that flew on alone and read as stray scraps. Here a short, faint ribbon of the same matter (0.16 s at most) follows the blade's own path, and the strands and the fog stream after it.
- The lamp on the hand flashes with the same bolts the shader draws.
- **Nothing is left at a run.** Speed alone cannot tell a swing from a run (an arm carries a dagger's tip at up to 11 m/s, a greatsword's at up to 19), so a blade trails only while its own hand strikes: from the start of a weapon move's cut to 0.12 s past it, or while the kit's plain strike plays.
- Blood falls as far as the legs. ADR 0180 kept sheds off them because a haze there hid the legs; these are thin ropes.

## Test for finish

Since 2026-12-25 a new look must win or tie against the one in the game, close and from the game's camera, with an agent that knows nothing of the work: unlabelled pairs in random order, the same frames standing, running and swinging. Last run, daggers: the new Crimson Oath, Thunder Vein and Hoarfrost Creep were each chosen on both cameras (clearly: Crimson Oath twice, Thunder Vein from afar; slightly: the rest). Crimson Oath's knots were then made brighter from afar and it was judged once more, by another agent: chosen on both (clearly close, slightly from afar). At the game's camera, standing, the brightest points of the blade are 0.79 (Crimson Oath), 0.84 and 0.84, against 0.78 for the skin of the bearer's back. Their complaints about the new ones: the blood hides the dagger's shape, the cracks look like marble in a run, the ice spikes are thin and dark, and from afar the thrown pieces are few and loose.

**Round 10**, daggers, the same test against the looks of ADR 0196: chosen on all six pairs. Blood clearly on both cameras, ice clearly close and slightly from afar, lightning (after its swing was made fainter, by another agent) clearly close and slightly from afar. An earlier state lost on lightning and was reworked: a blade that is dark between bolts must still look charged. Against round 9, by a third agent: chosen for blood on both cameras (clearly close, slightly from afar) and close by for lightning and ice (slightly); round 9 was preferred from afar for lightning and ice (slightly). Complaints: the crystals on one side can look like feathers, the strands like a comb, the bolt is thin.

## Test for likeness

**By shape alone.** Three blocks in grey at the game's camera, 14 frames each, in random order: an agent that sees one version only must say which is blood, lightning and ice. Two agents a version, none told anything of it. All named all three rightly, in every version, so the count does not separate them. How sure they were does a little, "certain" out of six answers: ADR 0196 two (both lightning), round 9 one (lightning), round 10 four in its first state (lightning and ice twice each) and none in its last ("likely" throughout). Blood was partly told by elimination in every version, and in round 10 blood and lightning still look alike in grey while standing still.


A sheet in grey, at the game's camera, of frames standing, running and swinging, lettered and without names, is sorted by an agent that knows nothing of the work. Any two it puts together are reworked. First run, 2026-12-25, daggers and greatsword, the four new ones among four in the style of ADR 0196 (Ember Temper, Pale Procession, Hollow Star, Vigil Dawn): each of the four new ones stood alone on both weapons; three of the old ones formed one group and the fourth leaned towards it. It also found Crimson Oath nearly invisible in a swing and Thunder Vein a bare blade between flashes; its ropes, drops and gouts were made larger, and a small arc now crawls on the blade over half the time. That version was not sorted again, nor the three made anew. All sixteen are to be sorted when they are built.

## Cost

**Round 10**, in a frame: lab bench at 1920x1080 on an RTX 3070 Ti, native, six fighters standing with infused daggers, the data of ADR 0196 and round 10's in turn. The card's clock drifts, so the bloom pass (the same work every time) stands beside each: ms for the whole frame on the card / bloom.

| Six fighters | Before | Round 10 |
| --- | --- | --- |
| Thunder Vein | 8.94 / 1.53, 7.46 / 1.26, 5.39 / 1.01 (a fourth spoilt) | 9.02 / 1.53, 8.96 / 1.53, 5.75 / 0.95, 8.96 / 1.49 |
| Crimson Oath | 7.82 / 1.34, 8.08 / 1.41 | 8.15 / 1.52, 7.10 / 1.22 |
| Hoarfrost Creep | 8.65 / 1.49, 3.06 / 0.47 | 8.08 / 1.50, 3.34 / 0.52 |

- Thunder Vein: at an equal clock 0.02 to 0.08 ms more; over all runs, scaled by bloom, about 0.4 ms. Under the 0.5 ms allowed for six fighters.
- Crimson Oath and Hoarfrost Creep: no rise that stands out of the noise.
- On the processor: up to 0.3 ms more for Thunder Vein, up to 0.2 ms for Hoarfrost Creep, none for Crimson Oath, about as much as equal runs differ.
- The download is that of round 9. Not measured: a swing, a greatsword, a browser.

**Round 9.** **Download:** five textures, 2.99 MB together as the browser gets them (block-compressed, then packed; ADR 0176), of a limit of 3 MB; 7.0 MB on the card, a quarter of what they would take plain. They load with the game, whoever wears an infusion.

**In a frame**, lab bench at 1920x1080 on an RTX 3070 Ti, native, all six fighters standing with infused daggers, the data of ADR 0196 and this one's in turn, twice each; mean ms:

| Six fighters | Card, whole frame: before | Now | Processor, main world: before | Now |
| --- | --- | --- | --- | --- |
| Crimson Oath | 8.36, 8.80 | 8.92, 8.83 | 4.87, 4.84 | 5.00, 5.00 |
| Thunder Vein | 7.85 (other run spoilt) | 8.80 (other run spoilt) | 4.83 | 4.83 |
| Hoarfrost Creep | 8.50, 8.80 | 8.85, 8.79 | 4.82, 4.79 | 4.87, 4.85 |

- Crimson Oath and Hoarfrost Creep: 0.2 to 0.3 ms more on the card on average, for twelve blades. Equal runs of the old data differ by 0.3 to 0.4 ms, so this is a rough figure.
- Thunder Vein: one good run each, nearly 1 ms apart; not settled.
- Two runs were spoilt by other work on the card (worst frames of 17 ms). After these runs only the brightness of Crimson Oath's knots changed.
- Not measured: one fighter alone, a swing, a greatsword, frame times in a browser.

Of the first round, for comparison. Small. Lab bench at 1920x1080 on an RTX 3070 Ti, native, fighters standing with daggers, the data of ADR 0196 and this one's run in turn, twice each. The card's clock changes from run to run, so its times are given as a share of the bloom pass, which is the same work every time (about 0.5 ms in most runs).

| On the card, over bloom | One fighter: before | One: now | Six fighters: before | Six: now |
| --- | --- | --- | --- | --- |
| Crimson Oath | 6.2, 7.0 | 5.9, 6.4 | not usable | not usable |
| Thunder Vein | 6.2, 6.5 | 5.9, 5.8 | 6.1 | 6.4, 6.5 |
| Hoarfrost Creep | 6.0, 5.9 | 6.1, 5.7 | 6.2, 6.4 | 6.1, 6.7 |
| Starless Maw | 5.8, 5.8 | 5.5, 5.9 | 6.5, 5.9 | 6.1, 6.6 |

- One infused fighter: no difference that stands out of the noise.
- Six: about 3% more of the whole frame on the card on average, some 0.1 ms, less than the spread between two equal runs. In the pass that draws see-through things alone the rise is steady for Starless Maw, about 0.07 ms for all twelve blades.
- On the processor only Hoarfrost Creep costs more: its twelve spikes a blade take about 0.5 ms a frame for six fighters, 0.1 ms for one.
- Not usable: the six-fighter Crimson Oath runs and the first of Thunder Vein, while other work held the card.
- Not measured: a swing, a greatsword, a browser.

## Step by step to one picture (2026-12-26, proposed)

After ten rounds the user stopped the guessing: real crystals as geometry (tried the same day, commit cd9f4ad4) were too big and not convincing. Now a picture the user made is the goal for Hoarfrost Creep, and one layer is built and judged at a time in the infusion lab, beside it: blade, frost on the edges, fog, motes and light.

**The blade** (`weapon_glow/rime.rs`, `rime.wesl`): a painted strip of frosted steel over the whole width of the blade, its frosted edges on the blade's edges, instead of patterns made from numbers. Bevy's own material lights it; the shader adds the frost's relief, moves the coloured depths behind it as the blade turns, and lets light out of them and along the edge. `rime` in `visuals.toml` sets how much. Its two textures sit in slots every material has, for WebGL2 allows no more.

The user's first word on it: a stronger glow, and a clean line where the blade meets the hilt. The marked blade (ADR 0150) ended along whole triangles above the real joint; `mark_glow.py` now follows the surface down to the crease where it meets the guard (`foot`), and the ice runs 6 mm on into the guard, whose own surface cuts it.

**The frost on the edges**: spikes made as geometry were refused the same day ("solid white", "like hair"). Now it is a painting too (`weapon_glow/fringe.rs`, `fringe.wesl`), the user's choice from a flat mockup of two: ice feathers on see-through sheets that stand on the outline measured from the blade itself, two to an edge and a little apart, high in some places and hardly there in others, bare at the guard. One more draw a blade. `frost` and `reach` of `rime` set how bright and how far. The user accepted it on the blade.

**The fog**: the user chose the calmer of two simulations shown as a film (2026-12-26). `scripts/vfx/sim_fog.py` solves single clouds of the same cold smoke in Blender (Mantaflow), `scripts/vfx/pack_fog.py` packs two of them as flipbook sheets (`fog-well`, `fog-curl`, 22 MB each on the GPU), and the blade sheds them (`gw-rime-fog-*`). They stand a little behind the blade on the line of sight (`nearer` below 0), so it stays clear, with a thin veil before it. `fog = true` on a `shed` list makes clouds larger on a longer blade, lays them along the whole way of a swing, rolls and mirrors them so that none looks like the next, and draws them after a runner. The user accepted it in the lab.

**The dust and the light**: single specks of ice hang in the fog and turn in the light (`gw-rime-dust`), a crystal of the frost flashes now and then (`gw-rime-glints`), and the blade's light on the hand and floor is stronger. A blade carried at a run draws its fog out in one stream. The user has not judged this step, nor the whole in a match.

## Checked by

- Tests of `weapon_glow`, `spell_vfx`, `vfx_lab`, `character_animation` and `swing_clip`, among them that a run never counts as a strike; Clippy native, WebGL2 and WebGPU; both web builds.
- Chrome on Windows, 2026-12-25, both renderers: the three held, in a run and in a swing, without a shader error; blood thrown off a swing was caught in WebGPU, broken bolts and snapped ice only in the lab. After the last change to Crimson Oath's knots, it and Hoarfrost Creep were seen again in both, held only.
- Round 10, Chrome on Windows, 2026-12-25, both renderers: no shader error; the three seen standing or swinging from the game's distance. Not caught there: a run, the long bolt, a close view.
- Lab films with daggers and a greatsword, standing, running and swinging: nothing is left at a run.
- The user has not judged the three made anew yet.
