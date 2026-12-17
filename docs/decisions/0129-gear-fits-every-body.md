# ADR 0129: Gear is made once and fits every body

Date: 2026-12-16. **Status: accepted for the foundation (the user, 2026-12-16);
the pilot below is proposed.** Builds on [ADR 0053](0053-finished-character-kits.md)
(finished kits, slots and regions) and [ART-PRODUCTION.md](../ART-PRODUCTION.md).
Research: [AI-assisted armor set pipelines](../research/ai-armor-pipelines-2026-12-16.md).

## Context

On 2026-12-16 we made one legendary helmet with Meshy: a text-to-image
concept, meshy-7.1 geometry with meshy-7 textures (about 1M triangles),
reduced in Blender with Meshy's UVs kept and 4K normal and occlusion maps
baked, then fitted to `socket_head` by a script. Reduced to 6k to 20k
triangles, the gold detail stayed sharp. The fit did not work: the helmet was
a generic shape, too big, with the face pressing the visor at the brow; it
could shrink only about 3%. Meshy's own low-poly model sealed the visor slit.
The user found each problem by eye, one at a time, and judged the process not
worth paying for.

The research found no independent test of AI-generated armor. The one
hands-on test outside the vendors scored the best tool 3.5 out of 5 and saw
invented armor and drift from the input. Studios fit armor from the body, not
from a picture.

The user wants many cosmetic sets (ADR 0087) on eight starting bodies: human,
undead and two elf races, each male and female. Refitting gear per body would
multiply the work by eight.

## Decision

- **One layout for every body** (the user's choice). Every body has the human
  male kit's vertices, UVs, skeleton and sockets, only reshaped. ADR 0053's
  scaffold fit already produces this layout from a generated sculpt. The gear
  tools refuse a body with a different layout.
- **Gear is authored once,** on the source body (the human male kit in its rest
  pose), and carried to every body by script (`scripts/gear`):
  - rigid pieces (head, shoulders) take the best-fit affine change of the
    body around their bone;
  - body-hugging pieces follow the body surface triangle by triangle;
  - ears fold under helmets with a body shape key.
- **Fit shells, not shape templates.** Each slot gets a fit shell built from
  the body once. It defines only what fit needs: the inside surface a piece
  must stay outside of (a set gap from the skin on every body), the openings
  that must stay clear (where the eyes look out) and the lowest edge that
  stays clear of the neck and shoulders in every clip. **A design's outside
  is free:** crests, horns, wide guards, hoods, crowns, masks or open faces.
  A generated piece is fitted by pushing only its inside out to the shell's
  inner surface where it is too tight; its outside stays as designed. Pieces
  that cover less (circlets, open helms) only stay outside the head. Opening
  styles (full visor, T opening, open face) are shell settings. The helmet
  shell is first.
- **An automatic gate before any human review.** Every piece is checked on
  every body at rest and through every kit clip: triangle budget, closed
  surface, no flush overlapping faces, texel density, nothing crossing the
  body, gap to the head, eyes through the opening. It renders one review
  sheet. A person sees a piece only after it passes.
- **Shape from the body, detail from AI, look from a shared library.**
  Concepts are painted over renders of our own bodies. Generated models
  supply a design's outside shape and detail; the shell fixes their inside,
  and they are reduced and baked to budget. They are never trusted to fit on
  their own. One gold
  trim strip and a shared steel, gold and crimson material set carry the look
  across sets.
- **Spending:** no Meshy Ultra plan. A pilot settles what is worth paying
  for (below).

## Evidence (2026-12-16)

- The elf test body (the kit reshaped to 1.90 m, slimmer, 5% narrower face,
  pointed ears) took the trunks, a test chest shell and a helmet with no hand
  fitting. The affine head change for the helmet left a 0.7 mm residual.
- The helmet shell (5,200 triangles) **passed** every check on both bodies:
  4.2 mm and 4.7 mm smallest gaps, eyes clear, 85% and 88% of the view rays
  clear, nothing crossing in 60 clip frames per body.
- The shared trim set, from a trim sheet the user generated in Gemini and
  made seamless by `trim_sheet.py`, dressed the same shell (vine brow band,
  knotwork hem, gold frames). It still passed every check, at a median 86
  pixels per centimetre of the 2048 colour map. This shows fit, trim and gate
  working together; it is not the look of helmets.
- The reduced Meshy helmet (12,000 triangles) **failed** four checks without a
  person looking: a 1.4 mm gap on the human, its surface crossing the elf's
  head in 30 places, and one pair of flush overlapping faces. These are the
  fit problems the user found by eye.

## Not done yet

- Skin-weight transfer and gate checks for skinned slots (chest, gloves,
  boots and the rest).
- Shells for the other slots.
- More shared materials beyond the first trim set (plain steel, gold and
  crimson fills for large surfaces).
- Real race and female bodies. The female human, built by ADR 0053's fit, is
  the first test that the layout holds.
- Delivery as KTX2 (BC7 colour, BC5 normals) with PNG fallbacks; Bevy 0.20.1
  cannot load Basis textures on the web.

## Pilot (proposed)

One helmet and one shoulder guard, made four ways, with pass rules written
before anything is generated and every candidate through the gate:

1. a design modelled by us outside the shell, painted with the shared trim
   (no credits);
2. that design textured by Meshy retexture (about 20 credits);
3. Meshy multi-view geometry, its inside fitted to the shell (about 30
   credits);
4. Tripo geometry, fitted the same way (free tier).

The user ranks the sheets without knowing which is which, and the hours each
took are recorded. If our own modelling wins, or AI wins narrowly, sets are
built that way and Meshy is bought month to month for retextures and ornament detail. If
AI geometry clearly wins, the shells stay and that vendor supplies detail. If
nothing passes, one human-made set is commissioned as the style anchor.
