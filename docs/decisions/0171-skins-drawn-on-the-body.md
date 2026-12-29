# ADR 0171: Skins drawn on the body

Date: 2026-12-23. Status: built for the Bloodbinder's previews (round 2 of its spell looks); the looks themselves await the user's judgement.

## Context

The user's notes on the Bloodbinder's first full pass asked for two looks drawn on the character itself: Blood Tithe "made markings on the player's arms and chest… the skin should look hardened with the blood, like the blood is connected to the skin", and Coagulant Skin "a mask over the player with the same almost-metallic hardened-blood texture… to signify the hardened blood is protecting them". Bloodless Swoon had earlier wanted a pale body, and nothing could draw it.

The effects of ADR 0130 only place particles, sprites, ribbons and shapes at a body's points (hand, chest, head, feet) with offsets. A crust built of sprites floats over the body, flat and screen-facing, and never follows an arm.

## Decision

- **A look may carry a `skin`**: drawn on the bearer's own body for as long as the look's `aura` lasts (it needs one). It is data in `[fx.<id>]` of `assets/data/visuals/`, checked when the registry loads (`fx_data::SkinFile`, every problem listed):
  - `regions`, the body regions it lies on: the character kits' region nodes (`head`, `neck`, `chest`, `abdomen`, `shoulders`, `upper_arms`, `forearms`, `hands`, `knees`, `calves`, `shins`, `feet`, `trunks`), or `arms`, `legs`, `torso` and `body` (everything but the head). The only field that must be given.
  - `pattern`: `crust` (glossy plates of set blood, wet crimson cracks between them), `veins` (branching raised veins with a pulse in them, the skin about them stained and hardened) or `plain` (an even film: a tint).
  - `color`, `deep` and `edge`: its lit colour, its colour in the dark and its wet edge's glow, each `core`, `glow`, `accent`, `white` or a palette swatch.
  - `cover` (how much of the regions it covers, 0 to 1), `opacity`, `scale` (plates or veins a metre), `gloss` (0 matt to 1 near metallic), `glow`, `pulse` (`[depth, beats a second]`, a heartbeat running out over the body), `lift` (metres off the skin), `from` (`chest`, `feet` or `head`: where it starts crawling from), `spread_ms` (how long it takes to cover the body as the aura begins) and `fade_ms` (how long it takes to crumble away once the aura ends, at most 1.2 s like every ending).
- **Drawn again over the body, the way Shade is (ADR 0112).** Each of the body's meshes in those regions gets a twin: a child drawing the same mesh on the same bones in its own small material (`spell_vfx/skin.rs`, `skin.wesl`), pushed a few millimetres out along its normals. The body is never touched; a region hidden, a model loading late or a look changed carries the twin along.
- **Its pattern is drawn on the rest pose.** The shader takes each vertex's position before the bones move it (the kits' rest pose, metres from the soles), so the pattern sticks to the skin as the body moves and has no seam where the kit's texture has one. It is drawn from numbers (noise and cells), lit by the scene's sun with a gloss of its own, bumped from its own height, premultiplied: what it covers it hides, its glow adds.
- **Drawn as forged, detailed matter, not flat cells** (round 3: the user found the first crust "too cartoony" and asked for "more high fantasy, more HD"). Each pattern is a height over the skin with its exact slope, worked out with it in the rest pose (no screen derivatives, so it is as sharp at every pixel and the same on both backends) and carried onto the drawn body through its bones' turn. The crust: warped cells give long, curved plates; each stands about 8 mm off its crack with a rounded bevel (height from the true distance to the plate's edge), a slight dome, its own small lean (so each takes the sun its own way), a forged rim line inset along its edge, growth ripples round its heart, a grain, pits and fine crazing; the cracks run from hairlines to open seams, dark and deep, and only the open ones hold a thin, broken thread of wet crimson. The veins stand up as rounded cords. It is lit as lacquer over dark metal: a tight clear-coat glint (white, not red), a weaker sheen in its colour, a Fresnel rim mirroring a sky and floor of its own, crevices darkened by how low they lie, light through the rare thin plate. Detail finer than a few pixels fades out rather than glitters. No new data: `scale`, `gloss`, `glow` and the colours drive it.
- **It comes and goes.** As the aura begins it crawls out from `from` over `spread_ms`, a wet front running ahead; while it lasts a heartbeat runs out from there; as it ends it crumbles piece by piece, each piece lifting and breaking with a bright edge. The mesh tag of each twin carries how far along both are and a seed of its bearer's, so one material serves everyone wearing that look.
- **Cheap.** One more draw a covered mesh of a body (the kits split a body into a dozen region meshes), one shared material a look, no texture, no shadows and no prepass. At most two skins on one body.
- **Presentation only, and who sees what.** It reads the auras the server sent, like the motes. A unit down keeps its skin crumbling; one hidden from this player loses it at once; one drawn as a shadow (the Veil, a mirror) shows none.
- **Writing it.** `scripts/vfx/write_looks.py` passes a look's other fields through as given: `look(..., skin={...})`.

## Consequences

- Coagulant Skin lies on the arms and legs only (shoulders to fingertips, knees to toes, hands and feet as gauntlets and sabatons): the skin a player sees, since a shirt covers the torso; the neck stays clear, framing the face. Its cast's marks sit on the legs and the casting hand, which follow the body through the gesture.
- Blood Tithe and Coagulant Skin can be drawn on the body itself; a whole-body tint (`pattern = "plain"`) is there for Bloodless Swoon.
- Only bodies built from the character kits have regions. A summon or a stand-in with no kit shows no skin.
- The head's mesh has the face presets (morph targets), which the twin follows; but the face should stay clear of lasting effects (the spell-vfx taste rules), so the Bloodbinder's skins leave it out.
- ~~The first skin drawn builds its pipeline then: one hitch the first time.~~ Changed 2026-12-24, below.

## Amendment: warmed, and dropped with its bearer (2026-12-24)

From a review of the change, no look changed; pending the user's review with the rest.

- **Warmed behind the loading screen.** One twin of each kind of mesh a skin may cover (its vertex layout, skinned, with morph targets or not), crumbled quite away so nothing shows, is drawn while a loading screen is up, in both renderers, and paced like every new pipeline (`pipeline_pacing.rs`). All looks share the pipeline. The kits' bodies have two kinds (the human woman's has morph targets, the others' none), so loading gains at most two pipelines, a colour pass each, no shadow or prepass.
- **Gone with its match, world or slot.** What is worn is kept with the frame's other effects (`Effects`), so a new match or hub world, or a slot's new holder, drops it at once; a skin crumbling away covers no mesh that arrives meanwhile.
- **Cheaper crust.** The search for a pixel's plate and its nearest edge passes over the cells whose point cannot matter: about 17 points worked out a pixel instead of 54 (20,000 random places, the same plate and edge every time).

## Amendment: a burning body (2026-12-25)

A pilot for the Sunwarden's Slagskin, pending the user's judgement. The user pointed at the "ember-brand" effect of [GameDev-AI](https://github.com/csdjk/GameDev-AI) (MIT, © 2026 csdjk). Only the idea was taken, a body of char over fire with flames off its limbs; the shaders and code here are our own, and nothing was ported.

- **`pattern = "slag"`**: plates of black rock over a fire that drifts and breathes in the cracks, drawn on the rest pose like the other patterns. `hot` is the heart of its glow. It comes behind a burning front, and as it ends the cracks go dark from `from` before the pieces leave.
- **A blow flares it.** The mesh tag had eight bits to spare: four say which way the last direct enemy hit came from, about the body, four how bright it still is. It costs no new event, material or draw. The blow waits for its projectile to land, and an attacker the viewer cannot see gives no direction away. Hits of damage over time do not flare it. The engine does not know where on the body a blow fell, only from which side.
- **`flames`** beside a `skin`: up to eighteen tongues of fire a body, rooted at its shoulders, arms and legs. Each is a ribbon whose spine remembers where its root was, so it trails a run and swings with a limb, drawn in the effects' one mesh and one draw (`fx/tongue.rs`, `fx.wesl`), with no texture of its own. They catch as the front passes, burn `surge` times longer at first and settle over `settle_ms`.
- **What it costs.** Timed with `--bench` at 1920x1080 on an RTX 3070 Ti through WSL's OpenGL, with a second render running to keep the card awake: six burning at once add about 0.6 ms of card time to a frame of about 2.6 ms at the card's highest clock, and up to twice that when it clocks itself down. The clock still moved between runs, so take it as within a tenth or two. Nearly all of it is the skins' twins, one draw a region and one or two more for the hair (which adds about 0.1 ms); a region costs the same as Coagulant Skin's. The slag's slow noise is worked out at the vertices, and what is finer than a pixel, in the rock, the hair and the flames, is skipped. Not timed in a browser.
- **Hair burns with it.** The region `hair`, which only `slag` may name, is whichever hair and beard the kit shows: the same front, cooling and end, drawn as black strands of which a few still glow. Its material is a second one of the same look, because hair is loose sheets seen from both sides: it is not culled, and stands off towards the eye instead of along the normal. The kits' scalp and stubble sheets, which are see-through textures on the skin, and the brows are left as they are.
- **What it does not cover:** a held weapon keeps its own look. The kits have no worn armour or headgear yet; a piece of either would hide the slag under it until it is given a region.

## Amendment: dry stone, and over armor (2026-12-28)

For the Gladiator's Grit, which the user found almost black from the game's camera; pending their look.

- **`dust`** (0 to 1, 0 unless given; not for `slag`): pale dust in a skin's cracks and on it. The cracks stop being black, and the stone is lighter than the floor in the shade and in the sun. It only changes the shader's light.
- **The region `armor`**: every piece of armor worn but the helmet. Armor hides the body, and a skin with it, so Grit could not be seen at all on a dressed Gladiator. A skin that names `armor` gives each piece a twin, as it does the body's regions. Only Grit names it; every other skin is still hidden by what is worn over it, which is a choice for when armor is in the game. It costs one more draw a mesh of armor.

**A wound, 2026-12-28 (proposed, [ADR 0221](0221-effects-stand-in-the-world.md)).** The pattern `wound` cuts into the body where it was struck. It is the one skin a blow may also leave without an aura, as its impact's `mark`.
