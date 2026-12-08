# ADR 0080: A stone trim sheet and weathering decals for procedural buildings

Date: 2026-12-08. **Status: proposed (on the fieldstone cottage and the Black Stone Hall; waiting on the user's look)**. Builds on [ADR 0077](0077-building-texture-library.md) (the texture library), [ADR 0079](0079-building-weathering-layer.md) (the weathering layer) and [ADR 0076](0076-procedural-black-stone-hall-pilot.md) (the hall).

## Context

Tiling textures keep large surfaces sharp, but every stretch of wall looks alike, and mouldings carry only plain dressed stone. The user asked which other kinds of texture help, and generated two from prompts written in the conversation with Google Gemini, attaching the black stone or fieldstone for style:

- **A trim sheet:** eight carved strips stacked on one square image, each tiling left to right.
- **A decal sheet:** 16 separate weathering pieces on flat magenta.

Both came back usable as they were. The trim sheet's strips are exactly 256 rows each and already tile. Every decal sits in its own cell on a pure magenta background.

## Decision

**Both join the library** (`sets.json`, now 26 sets), made by `convert_building_textures.py` from the masters `T25-trim-stone.jpg` and `T26-decals.jpg`.

**`trim-stone`**, 1024 px with a relief normal map:

- Its `strips` list names the eight strips, top to bottom: `cornice`, `dentils`, `rope`, `acanthus`, `string-course`, `arcade`, `chevron`, `knotwork`.
- A building lists `trims`, bands of `{"strip", "z": (bottom, top)}`. `apply_trims()` turns every upright `DRESSED` face lying within a band into the new `TRIM` material and maps it to the strip:
  - the strip's height spans the band;
  - its length runs along the face, eight times the band's height for one repeat, so the texels stay square;
  - it sits 1.5 texels inside the strip, so filtering doesn't reach the next.
- `TRIM` is tinted to the palette's dressed stone, as `DRESSED` is.
- The painted relief is deep, so strips go on flat faces, not on carved geometry.

**`decals`**, a 1024 px PNG with alpha:

- **Keying.** The magenta is keyed out by how magenta each pixel is. The pieces are near-neutral, green or warm, so a soft stain painted over magenta comes back translucent rather than pink. Colours are unmixed from the background and spread into the transparent texels, so filtering leaves no fringe.
- **Pieces.** Each of the 16 pieces records its rectangle, a width in metres, and whether it is soft:
  - **Cut-out:** moss (three), lichen, two crack networks, a spall, chips, a fern, a nest, leaves.
  - **Soft:** dark and pale water stains, soot, rust, a mud splash.
- **Placement.** A building lists `decals` rules (`pieces`, `count`, `where`, optional `z` and `below`). `place_decals()` places them at random from a fixed seed. Each `where` is defined in the script:
  - `wall`: anywhere on an upright wall face;
  - `foot`: bottom edge within 30 cm of the ground;
  - `base`: standing on the ground;
  - `under`: top edge just below a sill, lintel or cap, found by a ray straight up;
  - `ground`: flat on the ground beside a wall, under nothing.
- **Fit checks.**
  - A wall decal must lie wholly on one flat stretch of wall: rays from its corners and centre must meet the wall at its own depth, so none crosses an opening, quoin or corner.
  - Cut-out decals don't overlap one another.
- **Cut-out pieces** become quads 1.5 cm off the wall, or 2 cm above the ground, in one alpha-mask material (cut off at 0.5). Masked materials draw in the opaque pass, so the client needs no sorting and nothing flickers. They sit over the weathering layer, which is 1 cm out.
- **Soft pieces** are laid into the weathering layer's texture, projected onto its texels. Two alpha-blended layers at nearly the same depth could swap drawing order from frame to frame. Soft pieces need the building's `grime`.

**Where they're used.**

- **The cottage.** It has 34 cut-out decals and 18 soft ones:
  - moss at the foot and a little under the eaves;
  - lichen, cracks and spalls up the walls;
  - ferns at the base, and leaves on the ground;
  - stains under the sills;
  - soot under the chimney caps;
  - mud along the base.

  The rust rule was dropped: random points seldom land under the lantern bracket. The chimney caps wear the tooled `string-course` strip.
- **The Black Stone Hall.** Its string course (10 cm face) and tower ring wear the `rope` strip, and its eaves cornice (12 cm face) the `dentils` strip. The triangle count is unchanged (88,790). The bands are thin, so the carving reads as a fine twisted edge up close.

## Consequences

- **Cost.**
  - Cottage: about 70 triangles of decals and 1.3 MB more (the decal PNG, 1 MB, is embedded whole), now 5.3 MB.
  - Hall: about 0.3 MB for the trim sheet.
- **More pieces** mean more cells on a new sheet, or a second sheet. The converter takes any grid of pieces.
- **Not yet used:**
  - the nest (it wants a ledge) and the rust (it wants a targeted rule);
  - the cornice, acanthus, arcade, chevron and knotwork strips, which want a wide flat band, such as a frieze on a grander building.
- The rules are numbers in `COTTAGE_DECALS`. A different seed or count gives another arrangement.
