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
    body around their bone; head pieces then take a smooth warp that keeps
    them clear of the new head (below, 2026-12-17);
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

## Helmets on the female head (2026-12-17)

**Status: proposed. Built and gated on 2026-12-17 at the user's request; it
becomes the accepted transfer for head pieces once the user has reviewed the
sheets.** The female body's numbers are from her pilot kit.

The fitted female kit (head B, `scripts/bodyfit` on `feat/human-female-kit`)
has the shared layout, but her head differs from the male's in ways no affine
change follows: wider, with the back of the skull and the ears further out.
After the best-fit affine change the helmet shell came within 0.1 mm of her
head (the gate needs 2 mm); head vertices still sat up to 9.7 mm off the
affine guess. (The earlier count of about 705 crossings came mostly from an error in the
tool: it set the affine change as the object's transform, which keeps only
location, rotation and scale. The female's change has a shear; dropping it
turned the helmet about the origin at the floor, up to 50 mm off at head
height. The affine change is now baked into the vertices.)

Decision: head pieces take a **warp** at build time, one variant per body; in
game the piece still rides the Head bone rigidly.

1. The affine change, as before.
2. A uniform growth about the eyes, the least of 0%, 1% ... 5% for which the
   bend limits below hold (a uniform scale keeps the design's proportions).
3. The smoothest extra field (least bending energy: a 3D biharmonic spline)
   that moves the piece at the two eye centres exactly as the eyes moved, and
   moves it away from any skin (head, brows, and ears on bodies without an ear
   fold) that is closer than 3 mm, or than the piece's own gap on the source
   body if smaller, by just what it lacks. The pushes are solved together and
   repeated until no skin is too close. The spline's points sit 1 cm under
   the skin, so the piece only meets its smooth part.

Where the new head is smaller, the piece is left alone; looser is not a
crossing. The method needs no matching guesswork: the shared layout says which
skin, eye and normal on one body is which on the other.

Rejected: making the helmet follow every head vertex (it keeps its authored
gap everywhere). On the female it copied every difference between the two
heads into the design: surface stretch 12% (p99), one-way stretch 24%, new
creases of 6 degrees (p99) and 11 at most. Pushing without the uniform growth
passed everything but one crease of 5.4 degrees over her ears (limit 4).

New gate checks, with limits set before the warp was measured: design
distortion of the warp against the affine placement (stretch 6% p99 and 12%
at most; one-way stretch 10% and 15%; new crease 1.5 and 4 degrees; slivers
left out) and the face opening on the eyes (eye centres within 2 mm of where
the piece put them; the opening's centre, as each eye sees it, turned 3
degrees at most). Crossings with each face shape at full strength are
reported, not gated.

Results (gate runs of 2026-12-17, all bodies at rest and 60 clip frames each;
`~/pitborn-art/bodyfit/gear-gate-helmet-v2/`):

| Piece, body | Grown | Pushes | Crossings rest / clips | Smallest gap | Opening turned | Stretch p99 / max | One-way p99 / max | Crease p99 / max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Shell (and trimmed shell), male | source | none | 0 / 0 | 4.2 mm | 0 | | | |
| Shell, female | 2% | 2 | 0 / 0 | 3.1 mm | 1.2 degrees | 1.5% / 2.6% | 2.3% / 2.7% | 0.22 / 0.63 degrees |
| Shell, elf test | 0% | 0 | 0 / 0 | 7.2 mm | 0.4 degrees | 0.0% / 0.0% | 0.0% / 0.0% | 0.00 / 0.01 degrees |
| Meshy helmet, female | 2% | 7 | 0 / 0 | 2.9 mm | 1.0 degrees | 1.9% / 4.4% | 3.5% / 8.0% | 1.07 / 3.82 degrees |

The shell passes the whole gate on all three bodies. The Meshy helmet's
transfer passes on the female, but the piece still fails as before: a 1.4 mm
gap on the male (1.3 mm on the elf test body, which the warp keeps, since it
never asks for more room than the design gave) and one pair of flush faces.
The `Lean` face shape at full strength moves the ears out, and they cross the
sides of both helmets on the male too (62 and 40 triangle pairs; 66 and 44 on
the female). The elf test body, whose ears fold under helmets, has none. The
male and female kits have no ear fold, so their ears are skin the helmet
must clear; with a face shape they do not. Open: give every body an ear fold
(as this ADR already says) or have the warp clear every face shape.

Update, 2026-12-17: the male and female kits now carry an ear fold, an
`EarFold` morph target made like the elf's (one ear zone on the shared layout,
measured on the male and carried by vertex; each ear pressed flat and swept
back to 3 mm off the head; `scripts/finished_kit/ear_fold.py` on
`feat/human-female-kit`). The game sets it whenever the head slot holds a
piece. The gate takes a kit's `EarFold` as that body's fold. Gate runs with
every face shape at full strength (`/tmp` runs, not kept):

| Piece | Body | Result | Smallest gap | Grown, pushes | Face shape crossings (Broad, Lean, Rugged) |
| --- | --- | --- | --- | --- | --- |
| Shell (and trimmed shell) | male | pass | 7.4 mm (was 4.2) | source | 0, 0, 0 (Lean was 62) |
| Shell (and trimmed shell) | female | pass | 3.1 mm | 0%, 20 | 0, 0, 0 (Lean was 66) |
| Shell (and trimmed shell) | elf test | pass | 7.2 mm | 0%, 0 | 0, 0, 0 |
| Meshy helmet (legendary slot) | male | fails as before | 1.4 mm | source | 0, 0, 0 (Lean was 40) |
| Meshy helmet (legendary slot) | female | transfer passes | 2.9 mm | 2%, 1 | 0, 0, 0 (Lean was 44) |
| Meshy helmet (legendary slot) | elf test | fails as before | 1.3 mm | 0%, 0 | 0, 0, 0 |

The Meshy helmet still fails only on its own design: the 1.4 mm and 1.3 mm
gaps and one pair of flush faces. No clip frame crosses on any body.

## Not done yet

- Skin-weight transfer and gate checks for skinned slots (chest, gloves,
  boots and the rest).
- Shells for the other slots.
- More shared materials beyond the first trim set (plain steel, gold and
  crimson fills for large surfaces).
- Real race bodies. The female human (pilot kit, above) is the first real
  body after the source.
- Face shapes in the fit: the shell and the warp use each body's base face.
  With the ear folds (above) no face shape crosses either helmet; the warp
  still does not see face shapes.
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
