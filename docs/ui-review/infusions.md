# UI review: infusions

2026-12-21: **proposed, pending the user's look.** Weapon glows ([ADR 0150](../decisions/0150-weapon-glows.md)): light that covers the blade, torn bright edges, a soft smoky halo and a trail while the weapon moves. To look at: Crimson Oath (epic) and Rime Whisper (rare) on the Nightblade's daggers, Hollow Star (legendary) on the Gladiator's greatsword, and Ember Temper (uncommon); standing, running and fighting; from the game camera and up close; on the pale floor and the dark one; in WebGPU and WebGL2 (`?glow=`, docs/BROWSER.md). The agent filmed them natively in the VFX lab (GL backend); no browser was run.

2026-12-21: **built, pending the user's look.** Infusions (weapon glows; [ADR 0150](../decisions/0150-weapon-glows.md), its last amendment): a point light on the hand, arm and floor in each infusion's colour; sparks, embers, drops, smoke, motes, crystals, orbiting moons and an arc to the ground, from our own effects; twelve ways the light moves over the blade; twelve new infusions beside the first four (common to legendary), each with a Meshy-made icon in `assets/icons/infusions/`. To look at, with `?glow=<id>` in practice (ids in `docs/BROWSER.md`, Weapon glows), on the Nightblade's daggers and the Gladiator's greatsword:
- each one from the game camera first: can you tell them apart at a glance?
- the light: warm enough on the hand and floor, never washing the whole body in colour;
- Thunder Vein's arc, Geodeheart's crystals on the daggers, Wandering Moons' orbits, Starless Maw's black blade;
- the 16 icons at 48 px beside the ability icons.
The agent looked at native VFX-lab stills only (GL backend), copied to the user's `Documents/infusions-review/` with a contact sheet; neither browser build was run, so the WebGL2 shader and lights are claimed from the code, not seen.

2026-12-25: **looks approved by the user from lab stills ("infusions look good, NEW is my fav"); the look in the game is pending.** Infusions of rough matter ([ADR 0196](../decisions/0196-infusions-of-rough-matter.md), BROWSER.md item 138). To look at:
- each of the sixteen from the game's camera, standing, running and swinging: bright at once, but dark and worn between the hot places, not neon;
- the trail: none at a run, a short torn rag on a swing. Too little or too much?
- Thunder Vein's arcs, Starless Maw over dark ground, and whether the three legendaries stand out;
- a blade whose light is seen past a leg or arm, and several infused fighters at once (frame rate).

2026-12-26: **pending the user's look; Hoarfrost Creep accepted.** All sixteen infusions ([ADR 0200](../decisions/0200-each-infusion-its-own-shape.md), BROWSER.md scenario 144), the air of each made again as particles let go into the world, after the user refused large pictures that turn to the camera. It replaces the two entries of 2026-12-25 on infusions, above and below. To look at:
- each on a running character in the hub: is its air as full as Hoarfrost Creep's fog, and its own matter;
- walking round it: nothing flat, nothing that turns with the camera;
- Thunder Vein's bolts, Wandering Moons without their rings (slim enough?), Ember Temper's one flame;
- Crimson Oath's thin ropes and dark mist, Scrivened Steel's ink (smooth, not choppy);
- several infused fighters at once (frame rate).

2026-12-25: **replaced by the entry above.** Was: four of sixteen built, pending the user's look; the other twelve wait for it. Infusions with a shape and movement of their own ([ADR 0200](../decisions/0200-each-infusion-its-own-shape.md), BROWSER.md scenario 144), after "infusions are all a very similar effect and style": Crimson Oath, Thunder Vein, Hoarfrost Creep, Starless Maw. To look at:
- are the four told apart at once at the game's distance, and is that the difference wanted;
- is any of them too much on a dagger, or too little;
- Crimson Oath, Thunder Vein and Hoarfrost Creep were made again on 2026-12-25 from source art of their own, after "not the level of quality the homogenous ones were"; the user approved the blood and lightning art from sheets, not yet the looks. Are they now at least as rich as before, close and from the game's camera;
- there are two versions of those three: round 9 (branch `pass/infusions-2`: closer to the look in the game, pieces thrown off a swing) and round 10 (branch `pass/infusions-3`: bolder outlines, nothing loose in a swing). Which one, for each of the three; are the ice crystals too large or too much like feathers;
- blood and mist reach down over the legs: in the way, or right;
- what a swing leaves, and that a run leaves nothing.
