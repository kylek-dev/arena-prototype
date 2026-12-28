# ADR 0136: The Tear is a wound drawn by its own shader

Date: 2026-12-18. **Status: accepted for implementation**: the user approved the concept (a slim standing wound of black glass with a violet night inside) with four changes: about player height, its owner's side colour on its edge, calm while it waits, fewer cracks in the floor. The result is pending the user's review. Replaces the two crossed slivers of [ADR 0117](0117-ground-anchors.md) and the seam and glow of [ADR 0127](0127-class-weapons-swings-tints-and-clips.md).

## Context

A Tear stands for up to its lifetime where both teams must see it, know whose it is at game distance from every side, and see into another place. Up to six can stand at once. The effects system ([ADR 0130](0130-spell-vfx-v2.md), [ADR 0132](0132-cinematic-spell-vfx.md)) draws moving sprites and particles; it cannot show a place behind a hole, and a flat violet glow is not one.

## Decision

- **One small shader** (`crates/arena-client/src/rift.wesl`, `RiftMaterial` in `anchor_markers.rs`): no model and no texture. A Tear is two quads: an upright one that always turns to the viewer about its vertical, and one on the floor.
- **The outline changes as one walks round it.** Each break in the glass belongs to a direction round the wound, so a viewer at another side sees another silhouette, never an edge-on card. What sticks out leans like a barb, up in the upper half and down in the lower.
- **The inside is a place.** Each pixel's line of sight is followed to three spheres about the Tear, 1.5, 2.6 and 6 m out, fixed in the world: dark shreds, a bank of mist with a few bright stars, and the night with small ones. They slide against each other as the camera moves. The glass round the hole has a thickness that shows at an angle.
- **The glass is rock-like**: broken faces each turned its own way, cracks, ripples, scuffed patches, chips along both outlines, uneven thickness. The splinters that hang round it are a small mesh of struck lumps, lit by the scene.
- **Colours.** The razor edge, its halo and the floor's glow and four short cracks are in the side's colour: teal for the viewer's team, ember for the other, brighter while it flares. Violet is inside only. The kind's look in `assets/data/visuals/` gives the inside its colours.
- **How a Tear stands goes in its mesh tag** (width, cut, flare, side, a seed), so every Tear of a kind shares one material and moving one uploads no material.
- **What it does.** A cut runs down and it springs open; it stands still but for its light creeping along the edge and its mist; it narrows in its last 1.5 s; it shuts with a flare; crushed by Seam Collapse it swells for the 0.4 s of the spell's flare, then is crushed in 0.12 s. `[anchors.<id>]` may name looks for `open`, `close` and `crush`, whose `impact` plays there. A Tear first seen later than 0.5 s after it opened plays no opening.
- **Going through one** (a teleport by a spell that uses one up: Stepthrough, Misplace) opens the same wound on the body where it stood for under half a second, and where it comes out when no Tear was there to shut behind it. No line joins the two places.
- **Seam Collapse's reach is drawn as every ground area is** (`ground_areas.rs`): the area's warning, in the owner's side's colour, at the spell's true 5 m round each flaring Tear, for both teams.
- **Warm-up.** One Tear is drawn, tiny, while the loading screen draws its samples, so its pipeline exists before the first real one.

## What the client does not tell apart

It draws a Tear from the state alone. One used by a teleport, replaced by a newer one, run out or lost with its owner is simply no longer there, so all four shut alike; only a Tear that was flaring is known to have been collapsed. The server does send the reason in an event, but withholds it when the owner is hidden ([ADR 0112](0112-stealth.md)), so a different look for each would give a hidden owner away by its absence. The one event used is the opening's: it is all that tells of Score the Air's cast, which until now drew no gesture and no flash. A hidden caster's is not sent, and would not be drawn.

## Cost

Standing: two draws a Tear (the wound and the splinters), no light and no shadow. The shader works only where the wound is: outside it a pixel costs the outline alone; the glass or the night is worked out only for pixels that show it. A Tear also runs a few particles and one quad that bends the air, which on WebGPU makes the frame's copy for bent air run while any Tear stands in view; WebGL2 has no bent air and draws none. Not measured on a real GPU.

## Alternatives considered

- **A generated model.** It would have one silhouette, a fixed surface for the inside, and another download; the outline and the depth are what make it read.
- **A second camera rendering another place.** A whole extra view per frame, per Tear.
- **A texture of a night sky.** Flat once the camera moves.
