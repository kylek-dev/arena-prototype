# ADR 0225: Sea water, painted on shapes made in code

Status: proposed (2026-12-30; waits for the user's look).

## Why

The Tidesinger is the first class whose matter is a liquid. A flat picture of a splash turns with the camera ([ADR 0221](0221-effects-stand-in-the-world.md)) or shows its edge; the pictures there are (fire, smoke, ink, glass) read as magic, and added light makes water a blue glow. Water needs a body that is dark, lit by the sky from where one stands, with foam only where it breaks, and it has to be torn open as it falls apart.

## Decision

- **A paint, `paint = "water"`** (`fx.wesl`): a mesh or a ribbon is painted as a sheet of sea water. `color` is its depth, `hot` its foam, `lip` how much of it is foam, `dissolve` tears it into tongues and scraps, `noise_scale` is the size of its chop. It shades with the direction of each surface, so it catches the light differently from every side while the shape stays still. It is covered, not added: it is dark on a pale floor and lit only by the arena's own sun and sky. No texture is added; it reads the noise layer all effects share.
- **Seven shapes made in code** (`spell_vfx/fx/sea.rs`), named like those of `shapes.glb`: `breaker` (a wave rolling forward), `crown` (a ring wall thrown up, uneven), `curl` (a wave that hangs over a head), `pool` (lying water with a frayed rim), `eddy` (a funnel turning), `bell` (a drowned bell, not water) and `gouts` (lumps of water). They are built once at the start from formulas.
- **A ribbon painted as water is a round rope**, not a strip: a lash or a runnel has a thickness from every side.
- **A line spell runs down its strip.** The cast and the release of a spell with a line area are drawn along the strip shown on the floor while it was cast (`ground_areas::aim`), not along the caster's facing, which may be elsewhere. The strip's direction is kept for half a second after the cast. It is drawing only: the strip and the rules are as before. Rolling Breaker is the only spell with such an area today.
- **Help and harm are told apart by direction.** Water that helps rises from the floor round an ally and runs down the skin (the `sink` mark); what harms comes from the side or above, and leaves salt.
- **A cleanse cast at a point draws on each one it took something from** (`rinses` in `spell_vfx/events.rs`, Clearing Refrain). Its event was already sent; nothing was drawn for it. One who had nothing to wash off shows nothing, and neither does one hidden from the viewer.

## Not chosen

- **A simulated flipbook of a splash**: a flat picture again, and the sheets are at their size limit.
- **Transparent, refracting water**: it reads as glass or jelly, and as the Riftcaller's.
- **Shapes in `shapes.glb`**: these need directions for the shading and are changed by number while looking at films; the file would have been rebuilt each time.
- **`far` (only the half of a wall beyond the body)**: the missing half follows the eye, so the wall seems to turn. The Tidesinger's walls are whole and low in front of the body instead.

## Consequences

- The paint and shapes are there for any look, and unused by any other class.
- A water surface costs more per pixel than a sprite; the cost is in [the class's page](../classes/tidesinger.md#looks).
- A wall in front of an ally covers some of the legs, or of the back under Hollow of the Wave, for as long as it stands.
