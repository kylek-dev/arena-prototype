# ADR 0079: A baked weathering layer for procedural buildings

Date: 2026-12-08. **Status: proposed (first on the fieldstone cottage; waiting on the user's look)**. Builds on [ADR 0076](0076-procedural-black-stone-hall-pilot.md) (procedural buildings, baked occlusion) and [ADR 0078](0078-fieldstone-cottage.md) (the cottage).

## Context

Procedural buildings tile their textures in world metres, so every wall is equally clean from the ground to the eaves. Real walls darken where the ground's damp rises and where water runs off sills, lintels and caps. The user asked which other kinds of texture help a building beyond seamless tiles, and chose this one first because it needs nothing from them.

The baked occlusion map can't carry it: Bevy, like glTF, darkens only indirect light with occlusion, so grime baked there would vanish on sunlit walls.

## Decision

**A thin layer.** The build script's `grime_layer()` copies every upright `WALL` face 1 cm proud of the wall. The copy wears one baked, semi-transparent texture (glTF alpha blend, on its own unwrap in the second UV set), so the grime colours the surface in sun and shade alike, and the tiling textures under it keep their sharpness. A building opts in with `"grime": True` in `BUILDINGS`.

**What it holds**, combined by taking the strongest:

- **A damp foot:** dark olive earth up to about 70 cm, its top edge wandering with noise. It is kept below the cottage's sills (0.85 m) so the streaks under them still show.
- **Streaks:** a ray cast straight up from each texel, from 5 cm out of the wall, finds what overhangs it within 1.5 m (a sill, lintel, chimney cap or string course). A dark wash runs down from it, fading with distance, its strength varied by upright noise.
  - Roof eaves don't count: they keep the wall beneath them dry.
  - An upward occlusion bake was tried first. Half of its hemisphere runs into the wall, so every wall came out "covered".
  - Thin drips alone were lost in the busy painted stone, hence the wash.
- **Patches:** faint dust in large noise blotches.

**Cost.** For the cottage the layer is 1024 px, about 50 texels a metre, and fine for soft weathering. It adds about 190 triangles and about 0.6 MB, and its PNG is the only one in the GLB. The glTF exporter keeps any texture whose alpha is used lossless. The build takes about 2 minutes instead of 70 s, most of it in the rays.

`models.json` records it as `procedural.grime` (`size`, and `coverage`, the layer's mean opacity).

## Consequences

- **Every procedural building can opt in.** The Black Stone Hall has not yet: its dark stone would show little, and its many string courses would streak.
- **Transparency in the client.** Bevy sorts blended meshes and draws them after the opaque ones, and the grime casts no shadow. Nothing in the client changed.
- **Turned off with occlusion?** No: the Ambient occlusion graphics preference doesn't touch it. The layer is part of the look.
- **Later:** decals (moss, cracks, soot) from a sheet the user generates would add detail this layer can't. The layer's alpha and colours are numbers in `grime_layer()`, if the user wants more or less.
