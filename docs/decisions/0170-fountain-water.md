# ADR 0170: Water in the hub's fountain

Date: 2026-12-21. **Status: requested by the user** ("can you add some nice water to the fountain"); checked in stills, the user's look pending. Drawing only: no rules or protocol change.

## Decision

- **Where:** a pool in the basin and in each of the two bowls. Water spills over the griffin's bowl into the middle one, and from there into the basin, in streams with gaps between them, not an even curtain. Drops and foam show where the streams land.
- **Wading:** the basin's water stands 0.4 m over the floor the rules let a player stand on ([ADR 0169](0169-hub-fountain-and-planting-as-they-look.md)), so it reaches up the shins.
- **Made from numbers** (`water.rs`, `water.wesl`): no texture, no copy of the scene, no storage buffer, so WebGPU and WebGL2 draw the same. One mesh of under 5,000 triangles, one draw, and no work from frame to frame outside the shader.
- **Colours** come from the palette's sky and stone ramps, so the painted paving shows through. No teal, which is an ally's colour.
- **One set of spouts** on each rim, unevenly set and of their own widths, decides where the streams fall, where foam gathers and where ripples start. The first version drew the foam as a ring and the ripples as even circles about the middle; the user asked for both to be broken up (2026-12-21).
- **Shade:** the water takes the sun's shadow as the paving does, from the fountain, the town and the players. With shadows off in Settings it is lit evenly. The sun is the brightest of the scene's lights, since Bevy lists those casting shadows last.
- **Falling at the right speed:** the pattern on a sheet runs along the *time* of the fall, so it speeds up as water does.
- **Whole-number noise:** noise hashed in floats tore the streams into steps once the clock had run for half an hour (seen in a still taken at 1,800 s). The hash works in integers.
- It is drawn before every other see-through thing, so spells cast in the water show over it.

## Not covered

- A player standing at the rim's edge can have a foot over the water (left for now by the user, 2026-12-21).
- No sound, and no ripples or splashes from players wading.
- The water mirrors a painted sky, not the town.

## Checked by

Tests of the pools against the model and the rules, and stills from `arena-proclab` on the graphics card through OpenGL, at the start and at 3,500 s. No browser was run.
