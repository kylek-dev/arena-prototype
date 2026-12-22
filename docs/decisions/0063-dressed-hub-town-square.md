# ADR 0063: The dressed hub, a walled town square

Date: 2026-11-29. **Status: accepted (phase 1 implemented on
`feat/hub-dressing`, reviewed by the user in their browser on 2026-12-05, who approved merging)**, at the user's
request to replace the graybox hub with real textures, houses, a water
fountain and walls, generated with Meshy, and without procedural textures
unless they look amazing.

Builds on [ADR 0056](0056-social-hub.md) ("graybox first; the dressed hub is
an art production track"), [ADR 0057](0057-hub-on-the-world-server.md) (the
plaza the hub world runs on) and the quality bar of
[ADR 0052](0052-art-scope-and-quality-bar.md).

## Decision

- **The place.** A walled town square at the foot of the arena, approved by
  the user from a sketched plan: the arena gate set into a colosseum to the
  north, the town gate where players arrive to the south, a tavern and a
  guildhall with a bell tower to the west and a market row to the east
  (phase 2), a fountain on a mosaic ring in the middle, two cobble avenues,
  and a sand training yard round the training posts.
- **No rules change.** The 80 m square, the fountain's and columns'
  obstacles, the training posts and the arrival places keep their numbers,
  so `plaza_digest`, prediction and the server are unchanged. Every solid
  piece except the fountain stands outside the square (a test checks each
  placed footprint against where bodies can be); the columns become planters
  (trees in phase 3). Art rule 7 holds: nothing a body can reach looks solid
  without blocking.
- **How pieces are made.** 2D concepts in Gemini (run by the user from
  written prompts, with a style painting attached), models through Meshy's
  image to 3D with smart topology at a triangle budget and the meshy-7
  texture model (preferred over meshy-n1 after a side-by-side on the
  fountain: crisper painted highlights and a normal map), finished by a
  headless Blender script that also repairs generation faults. Every
  model must pass a z-fight check: Meshy's parts often lie flush on each
  other, which flickered in the first build (reported by the user), so the
  build moves the smaller part 8 mm out and fails if any flush pair is left. Floor
  textures are painted tiles from the same concepts, made seamless where
  needed. Provenance is in [assets/README.md](../../assets/README.md).
- **Placement is a file, arranged by hand (2026-11-30, the user's choice
  over generating the town as one model).** `assets/hub/layout.json` lists
  every piece (model, translation, rotation, scale). The user arranges it in
  Blender with `scripts/hub/hub_layout_blender.py`, which loads the file into
  a scene with the floor and walkable edge as reference, checks footprints
  and exports it back; the client embeds it. Tests reject unknown models,
  pieces whose base reaches the walkable square and a fountain moved off its
  column. The first file was the generated layout below.
- **In the client.** `hub.rs` lays the floor (flagstone, avenues, yard,
  kerbs, mosaic, outer grass and the road out of the town gate) as flat
  layers a centimetre or two apart, and places the models from a pure
  `layout` (walls stretched to fit each side, towers at the corners, 16
  colosseum bays on an arc, every other one a centimetre higher so their
  overlapping ledges never lie flush). The town gate's round towers are
  measured by the build (`towers` in the manifest): the south walls stand
  2 cm behind the towers' fronts and run 15 cm past their centres, so no
  wall end shows beside a tower (reported by the user), and the west and
  east walls reach back to meet them. Floor tiles load with the venue's textures, so
  the loading screen covers them; models load in the background at startup.
  Enclosing camera blocks just outside each edge keep the boom inside the
  square. Hub models' embedded textures, normal maps included, get mip
  chains like character textures.

**Update 2026-12-01:** the city walls, corner towers and town gate are now built by the client as procedural scenery ([ADR 0066](0066-procedural-scenery.md)); their models and layout entries are kept and switched off by the scenery file's `replaces` list. The fountain, arena gate and colosseum bays are unchanged.

**Update 2026-12-05:** phase 2's buildings are built from code as procedural scenery too ([ADR 0068](0068-hub-buildings.md)), pending the user's browser review.

## Phases

1. Floor and structure (this change): five floor textures, fountain, arena
   gate, colosseum bay, town gate, city wall, wall tower.
2. Buildings: tavern, guildhall with bell tower, shop house, armorer,
   townhouse, standing outside the square in place of wall runs.
3. Life and dressing: fountain water (scrolling painted tiles), trees in the
   planters, statues by the arena gate, lanterns, banners and props.

## Consequences

- About 11 MB of models and floor textures (9.8 MB GLB, 1.6 MB JPEG), about
  223k triangles placed (16 colosseum bays 91k, 22 wall segments 59k); the browser decodes textures to
  uncompressed RGBA, so GPU memory and frame time need measuring in review.
- Meshy packs UV islands edge to edge; at hub distances the bleed is a few
  texels and the UVs are kept. Close-up pieces in later phases may need the
  character kits' repacking.
- The colours are as generated, not remapped to the palette; a grading pass
  is open.
