# ADR 0171: Skins drawn on the body

Date: 2026-12-23. Status: built for the Bloodbinder's previews (round 2 of its spell looks); the looks themselves await the user's judgement.

## Context

The user's notes on the Bloodbinder's first full pass asked for two looks drawn on the character itself: Blood Tithe "made markings on the player's arms and chest… the skin should look hardened with the blood, like the blood is connected to the skin", and Coagulant Skin "a mask over the player with the same almost-metallic hardened-blood texture… to signify the hardened blood is protecting them". Bloodless Swoon had earlier wanted a pale body, and nothing could draw it.

The effects of ADR 0130 only place particles, sprites, ribbons and shapes at a body's points (hand, chest, head, feet) with offsets. A crust built of sprites floats over the body, flat and screen-facing, and never follows an arm.

## Decision

- **A look may carry a `skin`**: drawn on the bearer's own body for as long as the look's `aura` lasts (it needs one). It is data in `[fx.<id>]` of `assets/data/visuals.toml`, checked when the registry loads (`fx_data::SkinFile`, every problem listed):
  - `regions`, the body regions it lies on: the character kits' region nodes (`head`, `neck`, `chest`, `abdomen`, `shoulders`, `upper_arms`, `forearms`, `hands`, `knees`, `calves`, `shins`, `feet`, `trunks`), or `arms`, `legs`, `torso` and `body` (everything but the head). The only field that must be given.
  - `pattern`: `crust` (glossy plates of set blood, wet crimson cracks between them), `veins` (branching raised veins with a pulse in them, the skin about them stained and hardened) or `plain` (an even film: a tint).
  - `color`, `deep` and `edge`: its lit colour, its colour in the dark and its wet edge's glow, each `core`, `glow`, `accent`, `white` or a palette swatch.
  - `cover` (how much of the regions it covers, 0 to 1), `opacity`, `scale` (plates or veins a metre), `gloss` (0 matt to 1 near metallic), `glow`, `pulse` (`[depth, beats a second]`, a heartbeat running out over the body), `lift` (metres off the skin), `from` (`chest`, `feet` or `head`: where it starts crawling from), `spread_ms` (how long it takes to cover the body as the aura begins) and `fade_ms` (how long it takes to crumble away once the aura ends, at most 1.2 s like every ending).
- **Drawn again over the body, the way Shade is (ADR 0112).** Each of the body's meshes in those regions gets a twin: a child drawing the same mesh on the same bones in its own small material (`spell_vfx/skin.rs`, `skin.wesl`), pushed a few millimetres out along its normals. The body is never touched; a region hidden, a model loading late or a look changed carries the twin along.
- **Its pattern is drawn on the rest pose.** The shader takes each vertex's position before the bones move it (the kits' rest pose, metres from the soles), so the pattern sticks to the skin as the body moves and has no seam where the kit's texture has one. It is drawn from numbers (noise and cells), lit by the scene's sun with a gloss of its own, bumped from its own height, premultiplied: what it covers it hides, its glow adds.
- **It comes and goes.** As the aura begins it crawls out from `from` over `spread_ms`, a wet front running ahead; while it lasts a heartbeat runs out from there; as it ends it crumbles piece by piece, each piece lifting and breaking with a bright edge. The mesh tag of each twin carries how far along both are and a seed of its bearer's, so one material serves everyone wearing that look.
- **Cheap.** One more draw a covered mesh of a body (the kits split a body into a dozen region meshes), one shared material a look, no texture, no shadows and no prepass. At most two skins on one body.
- **Presentation only, and who sees what.** It reads the auras the server sent, like the motes. A unit down keeps its skin crumbling; one hidden from this player loses it at once; one drawn as a shadow (the Veil, a mirror) shows none.
- **Writing it.** `scripts/vfx/write_looks.py` passes a look's other fields through as given: `look(..., skin={...})`.

## Consequences

- Blood Tithe and Coagulant Skin can be drawn on the body itself; a whole-body tint (`pattern = "plain"`) is there for Bloodless Swoon.
- Only bodies built from the character kits have regions. A summon or a stand-in with no kit shows no skin.
- The head's mesh has the face presets (morph targets), which the twin follows; but the face should stay clear of lasting effects (the spell-vfx taste rules), so the Bloodbinder's skins leave it out.
- The first skin drawn builds its pipeline then (it is not warmed behind the loading screen like the shadows): one hitch the first time.
