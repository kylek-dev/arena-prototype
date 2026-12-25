# ADR 0200: Each infusion has its own shape and movement

Date: 2026-12-25. Status: in progress at the user's request; four of the sixteen are built as a first step, result pending the user's review. The other twelve wait for that answer. Builds on [ADR 0196](0196-infusions-of-rough-matter.md), whose rough blades, broad soft air and short trails stay.

## Context

The user, after playing with the infusions of ADR 0196: "infusions are all a very similar effect and style. they are much better now, but are all super similar."

They were: sixteen kinds of rough blade, but round every one the same torn haze of the same width, the same small bits shed, and the same rag behind a swing. At ten metres a blade is about 18 pixels long, its matter cannot be seen, and what is left is one cloud in sixteen hues.

## Decision

An infusion is told by **what stands round the blade and how it moves**; its hue comes last. No two share both a silhouette and a movement. The rarer, the more happens: a common one is nearly still.

| Infusion | Rarity | Its one idea | What a swing leaves | State |
| --- | --- | --- | --- | --- |
| Whetstone Gleam | common | bare grey steel, no air at all; one dull glint crosses it now and then | a few pale sparks | planned |
| Ember Temper | uncommon | real flames licking up off the edge | a lick of flame | planned |
| Adder's Weep | uncommon | acid that bubbles, spits and sizzles as it drips | a few spat drops | planned |
| Ashen Shroud | uncommon | paper-thin burnt flakes fluttering in a wide cloud, no light | a puff of ash | planned |
| Rime Whisper | rare | powder snow blown sideways off the blade in streaks | a gust | planned |
| Scrivened Steel | rare | letters peel off and hang in the air behind it | a line of letters | planned |
| Hoarfrost Creep | rare | long ice spikes grown out of both edges, cold mist pouring off them | snapped ice, powder, no light | **built** |
| Cinder Fissure | rare | slabs of rock floating apart over a lava core | chips of rock | planned |
| Crimson Oath | epic | heavy ropes of blood that sag, neck, snap and fall | gouts of blood | **built** |
| Thunder Vein | epic | dead black, then forked bolts at odd moments, then dark | a crack of broken bolts | **built** |
| Geodeheart | epic | one big cluster of crystal grown on one side | shards | planned |
| Wandering Moons | epic | broken moons on wide, tilted orbits | nothing | planned |
| Pale Procession | epic | pale wisps with tails circling wide and slow | the wisps drawn after it | planned |
| Hollow Star | legendary | the blade split in two along its length, starlight in the gap | two thin rags | planned |
| Starless Maw | legendary | a hole in the air that swallows light, a torn disc falling into it | a black tear, lit at its lips | **built** |
| Vigil Dawn | legendary | slow steady rays, like dawn through a window | a fading sheet of rays | planned |

How it is built:

- `air = { form, side, down, up }` in `[glows.<id>]`: what the aura's quad draws, and the metres it needs beside, below and above the blade. `haze` (the default) is the air of ADR 0196; `threads`, `strikes`, `mist` and `maw` are new. They are laid out on the eye's own upright axes, so blood hangs and mist falls whichever way the blade points, and no new draw is added.
- Hoarfrost's spikes are real crystal meshes on the edges (`studs`), each with a lean and length of its own. This also makes Geodeheart's crystals less regular.
- `trail.thrown`: particles flung off the outer half of the blade the way the tip goes, for at most 0.6 s, with or without a ribbon.
- **Nothing is left at a run.** Speed alone cannot tell a swing from a run (an arm carries a dagger's tip at up to 11 m/s, a greatsword's at up to 19), so a blade trails only while its own hand strikes: from the start of a weapon move's cut to 0.12 s past it, or while the kit's plain strike plays.
- Blood and mist now fall as far as the legs. ADR 0180 kept sheds off them because a haze there hid the legs; these are thin threads and ragged wisps.

## Test for likeness

A sheet in grey, at the game's camera, of frames standing, running and swinging, lettered and without names, is sorted by an agent that knows nothing of the work. Any two it puts together are reworked. First run, 2026-12-25, daggers and greatsword, the four new ones among four in the style of ADR 0196 (Ember Temper, Pale Procession, Hollow Star, Vigil Dawn): each of the four new ones stood alone on both weapons; three of the old ones formed one group and the fourth leaned towards it. It also found Crimson Oath nearly invisible in a swing and Thunder Vein a bare blade between flashes; its ropes, drops and gouts were made larger, and a small arc now crawls on the blade over half the time. That version was not sorted again. All sixteen are to be sorted when they are built.

## Cost

Small. Lab bench at 1920x1080 on an RTX 3070 Ti, native, fighters standing with daggers, the data of ADR 0196 and this one's run in turn, twice each. The card's clock changes from run to run, so its times are given as a share of the bloom pass, which is the same work every time (about 0.5 ms in most runs).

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

## Checked by

- Tests of `weapon_glow`, `spell_vfx`, `vfx_lab`, `character_animation` and `swing_clip`, among them that a run never counts as a strike; Clippy native, WebGL2 and WebGPU; both web builds.
- Chrome on Windows, 2026-12-25, both renderers: the four drew, sheathed on the back, without a shader error.
- Lab films of the four with daggers and a greatsword, standing, running and swinging: nothing is left at a run.
- Not seen: a held blade, a run or a swing in a browser. The user has not judged them yet.
