# Gear tools (ADR 0129)

Offline Blender tooling that makes a piece of gear fit **every** character
body, checks it, and renders a review sheet. Nothing here ships in the game.
Decision and reasons: [ADR 0129](../../docs/decisions/0129-gear-fits-every-body.md).

## The rule

Every body (human, undead and the elf races, male and female) has the human
male kit's vertex layout, UVs, skeleton and sockets, only reshaped. Gear is
authored **once** on the source body (the human male kit in its rest pose,
Blender Z-up metres, the space of `assets/characters/kits/meshy-human-male`)
and carried to every other body by the scripts. The gate refuses a body whose
layout differs.

## Files

| File | What it does |
| --- | --- |
| `gearlib.py` | Loads bodies, builds the elf **test** body, moves pieces between bodies, poses bodies, renders on the GPU (OptiX, else CUDA). |
| `helmet_shell.py` | Builds the helmet fit shell outward from the head: the inside surface every helmet must stay outside of, the eye opening where the eyes look out, the face opening and the lowest edge. It fixes fit only; a design's outside shape is free. |
| `gate.py` | Puts one piece on every body (the transfer below) and runs the checks below; writes `report.json`, `report.md` and the renders, and with `--export DIR` each body's variant as GLB; exits 1 on a failure. |
| `sheet.py` | Tiles a gate run's renders into `sheet.png` (a row per body) and `compare.png` (the bodies side by side, a row per view). Needs Pillow. |
| `trim_sheet.py` | Turns a generated trim sheet into the shared trim set: each band made seamless left to right (cut along the best-matching line, no blending), plus normal and roughness/metal maps and `trim.json` with the band positions. Needs numpy and Pillow. |

### Pieces built from the smith's kit (ADR 0208)

| File | What it does |
| --- | --- |
| `smithkit.py` | The parts every piece of the set is made of (plate, rim, rivet, leather, stitch, strap, buckle, staple), each as a game mesh and as a dense twin, and the set's fixed sizes. |
| `pitwarden/` | The Gladiator's large shoulder guard: `form.py` and `fit_concept.py` (its shape, fitted to lines traced from the concept), `design.py` (all its parts), `build.py` (meshes and texture layout), `fit_follow.py` (how far each plate turns with the arm), `follow.json` (what every moving joint of the set follows). |
| `gladiator/` | The Gladiator's starting set: a script a piece, `build.py` (meshes), `carry_over.py` (the other bodies), `reviewed.json` (places the gate names that are right as they are), `ship.py` (the game's files). `views.py` and `make.sh` (pictures). |
| `nightblade/` | The Nightblade's starting set, Hushed Hide, sewn with the same tools: `leather.py` (panels, flat bindings, straps on any surface), a script a piece, `make_set.py` (meshes), `paint_hide.py` and `tone.json` (its own materials), `pictures.py` and `daggers.py` (pictures, with her daggers), `check_clips.py` (what shows through what over whole clips), `cover.py` (cloth no clip ever shows, run after `make_set.py`), `fit_follow.py` (how far the plates turn, and where the lower ones do), `reviewed.json` (places the gate names that are right as they are), `ship.py` (the game's files). |
| `sunwarden/` | The Sunwarden's starting set, Ashen Penitent: a script a piece, `brow.py` (the brow band, made on each body's own head, and how it presses the hair: `bind`), `rings.py` (mail as rings laid in real space, for the bake), `reliefs.py` (folds, seams, hammer marks), `make_set.py` (meshes), `paint_ash.py` and `tone.json` (its materials), `cover.py` (faces no clip shows; run after `make_set.py`), `carry_over.py` (the man's body; lifts cloth off his fuller arm and shin), `pictures.py` (`--hammer`, `--male`, `--without PIECE`), `reviewed.json`, `ship.py`. |
| `necromancer/` | The Necromancer's starting set, Gravekeeper, the first of cloth: a script a piece, `drape.py` (the net the long coat hangs in; the game's own is `worn_gear/drape.rs`, keep the two alike), `wear.py` (folds, seams, old bone), `make_set.py`, `paint_grave.py` and `tone.json` (its materials), `pictures.py`, `ship.py`, `carry_over.py` (the man's). Its followers are measured on the body: `ship.py` reads WORK_ROOT/`follow.json`. |
| `tidesinger/` | The Tidesinger's starting set, Tidewarden, made with the Sunwarden's tools (`tide.py` finds them): a script a piece, `shellguards.py` (the ridged shells), `rings.py`, `paint_tide.py` and `tone.json` (its materials), `fit_guards.py` (how far each plate turns and about which place), `fit_hang.py` (how the coat's panels go with the legs), `clash.py` (what an eye in front or behind sees come through, over whole clips), `check_clips.py`, `cover.py` (the coat well inside the mail; run after `make_set.py`), `carry_over.py` (the man's body), `staff.py` (her staff on the back, for pictures and fits), `pictures.py` (`--staff`), `played.py`, `reviewed.json`, `ship.py`. |
| `bodywrap.py`, `forge.py`, `marks.py` | Shapes laid round a body and what they ride; charts and files for the bake; dents, stitches and buckled straps. |
| `bake.py`, `paint.py` | Carry the dense twin's surface onto the game mesh; paint the materials in real space. |
| `export.py` | Writes a GLB the game wears: its followers, what it hides, and which faces show beside which slots. `gladiator/ship.py` calls it. |
| `retell.py` | Writes anew what a shipped head piece tells the game about the hair (`TELLS`), without its mesh or textures. |
| `gate_worn.py` | What `gate.py` runs for `--slot set` (a folder with a set) and for the shoulder slots: the shipped files, moved as the game moves them. |
| `on_hands.py` | A glove from one hand onto another of the same mesh, each finger on its own: another body's (`carry_over.py`), or the same body's when its hands changed shape. |
| `refit_gloves.py` | Takes a finished set's gloves along when the hands they were made on change shape: `refit_gloves.py SET MODULE WORK_ROOT KITS_BEFORE`, then `ship.py --no-textures`. |
| `check_fingers.py` | How far neighboring fingers are apart, bare and in a set's gloves, at rest, over every clip and in every weapon's hold. |
| `kitpose.py` | A kit body in any frame of any clip, in numpy, as the game poses it. |
| `shoot.py` | Pictures of a piece, alone or on a body. |
| `meshy_low.py`, `meshy_place.py` | A generated model brought to the same budget and place, for comparison. |

```sh
W=~/pitborn-art/gear/gladiator-set/work; PY=~/dev/bodyfit-venv/bin/python; BL=~/dev/blender-5.3/blender
cd scripts/gear; P=chest                                                # one piece
$PY gladiator/build.py $W $P && $BL -b --factory-startup -P bake.py -- $W/$P --ao-samples 96
$PY paint.py $W/$P $W/$P/maps --sizes 1280,1024                         # with the size ship.py asks for (TEX)
$PY gladiator/ship.py $W $P                                             # the source body's file and the textures
$PY gladiator/carry_over.py $W $W-male && $PY gladiator/ship.py $W-male --body human-male --no-textures
$BL -b --factory-startup -P gate.py -- "../../assets/gear/gladiator/{kit}" --slot set --bodies human-female,human-male --fps 6 --out $W/gate
```

Heavy steps go through the machine's lock (`scripts/with-lock.sh`). A new weight needs only
`build.py --low-only` and `ship.py --no-textures`. The gate calls a layer that slides out from under another a failure too:
look at each place it names (`NEW` in its output). Mend what a player can see; what is right as it is goes into
`gladiator/reviewed.json` with its reason, one entry a place, never by raising the limit. `never_played` in that file names
clips the class has no ability for, with the reason; the gate prints that it left them out. `opened` allows a piece a number of
open edges, with the reason: where hidden faces were taken away on purpose. `inside_mm` says how far inside
the cover's edge the two layers cut each other: a small number is a hem, a large one a hole in the middle of a plate.
A glove that hides the hands must have each finger on the body's same finger; one carried over by the nearest skin does not.
Weight cloth under a stiff piece to that piece's joint, as `under` in `nightblade/mantle.py` does, rather than fit shares
until it stays below.

## Bodies

| Name | What it is |
| --- | --- |
| `human-male` | The shipped kit. The source body. Read from the checkout, or from `PITBORN_MALE_KIT` (a rebuilt kit not yet in this checkout). |
| `human-female` | The fitted female kit with head B, built by `scripts/bodyfit` on `feat/human-female-kit` (not in Git yet). Read from `~/pitborn-art/bodyfit/human-female-head/kit/meshy-human-female.glb`, or from `PITBORN_FEMALE_KIT`. |
| `elf-test` | The kit reshaped by per-bone length and thickness changes (1.90 m, slimmer, longer legs and neck, 5% narrower face) with pointed ears and an `EarTuck` fold for helmets. A stand-in that proves the transfer, not an elf design. |

Other race bodies join `BODIES` in `gearlib.py` once they are built with the
kit's layout. The gate runs every body whose kit file is present unless
`--bodies` names them.

## How gear moves

- **Head pieces** (helmets) ride the head socket. On another body they take
  `transfer_piece` with `HeadWarp`:
  1. the affine change below;
  2. a uniform growth about the eyes: the least of 0%, 1% ... 5% for which the
     bend limits of the gate hold (a uniform scale keeps the design's
     proportions, and a slightly larger helmet needs far smaller pushes);
  3. the smoothest extra field that moves the piece at the two eye centres
     exactly as the eyes moved, so the eye and face openings stay over the
     eyes, and moves it away from any skin (head, brows, and ears on bodies
     without an ear fold) closer than 3 mm, or than the piece's own gap there
     on the source body if that is smaller, by just what that skin lacks. The
     pushes are solved together and repeated until no skin is too close.

  "Smoothest" is least bending energy: a 3D biharmonic spline whose points sit
  1 cm under the skin, 5 mm apart, so the piece only meets the field's smooth
  part. Where the new head is smaller than the affine guess the piece is left
  alone (looser is not a crossing). All bodies share one vertex layout, so the
  skin, eyes and normals on both bodies are known vertex by vertex; no matching
  is guessed. On the source body nothing moves. In game the piece stays rigid
  on the Head bone; the warp only makes one variant per body at build time
  (`gate.py --export DIR` writes them).
  Why not make the piece follow every head vertex (keeping its authored gap
  everywhere)? It copies every difference between two heads into the design:
  on the female it stretched the shell 12% (p99) and made new creases of 6
  degrees (p99), 11 at most. The warp above stretched it 1.5% with creases
  under 1 degree.
- **The Gladiator's set** moves with the skin near each point; guards, rivets and the helmet as a whole (ADR 0208).
- **Other rigid pieces** take the least-squares affine change
  of the vertices that move with the attach bone alone (weight 0.9 or more,
  ears left out), baked into the vertices. (Until 2026-12-17 it was set as the
  object's transform, which keeps no shear: on the female that put the helmet
  up to 50 mm off at head height.)
- **Body-hugging pieces** follow the body surface triangle by triangle
  (`SurfaceMap`). Skin-weight transfer for skinned pieces is not written yet,
  so the gate accepts rigid slots only for now.
- **Ears fold under helmets:** a body with a fold key wears it whenever a head
  piece is on. The human kits carry their own `EarFold` morph target
  (`scripts/finished_kit/ear_fold.py` on `feat/human-female-kit`), which the
  gate uses when the kit has it; the elf test body makes its own `EarTuck`.
  Kits built before the fold have none, and their ears are skin the piece must
  clear.

## Checks

Once per piece: triangle budget for the slot, closed surface (seams welded
first), no flush overlapping faces (uses the `blender-asset-qa` skill's
`qa_check.py` when installed; the report says when it did not run), texel
density of the colour map (10.24 px/cm or more).

Per body: nothing crosses the body at rest, the smallest gap to the head
(2 mm or more), both eyes see straight out, at least half of the rays within
30 degrees left and right of each eye are clear, and nothing crosses the body
in any frame checked of every kit clip (6 frames per clip by default).

Per body other than the source, for the transfer:

- **Design distortion** of the warp, against where the affine alone put the
  piece, uniform scale removed: edge length change (6% p99, 12% at most),
  how much more a triangle stretched one way than the other (10% p99, 15% at
  most) and the change of the angle between neighbouring faces, a new crease
  (1.5 degrees p99, 4 at most). Triangles under 0.2 mm tall are left out. The
  report also gives the same numbers with the affine included. These limits
  were set before the warp was measured; a piece that cannot meet them fails,
  and the limits are not loosened for it.
- **Face opening on the eyes:** the source eye centres, carried by the
  transfer, land within 2 mm of this body's eye centres, and the mean direction
  of the clear rays through the openings, seen from each eye (60 degrees left
  and right, 40 up and down), turns no more than 3 degrees from the source
  body's. The first holds by construction for the warp; it is there for the
  affine transfer.

Reported, not gated: crossings with each face shape (`Broad`, `Lean`,
`Rugged`) at full strength, at rest.

## The shared trim

`trim_gemini_v1.png` (1932 px, in `~/pitborn-art/gear/trim/source`) was made by
the user in Gemini on the web on 2026-12-16 from the prompt below; the band
rows in `trim_sheet.py` match that image. `helmet_shell.py --trim DIR` dresses
the shell: knotwork hem, gold line, vine band across the brow, gold frames
round the openings, gold edges on every cut, hammered steel elsewhere. That
is a demo of fit, trim and gate together, not the look of helmets.

<details><summary>Trim prompt</summary>

A seamless TRIM SHEET texture for a fantasy game, square image, viewed
perfectly flat and front-on (orthographic, no perspective, no camera angle).
The image is made of 10 horizontal strips stacked from top to bottom, each
running the full width of the image. Every strip must tile seamlessly
left-to-right: the pattern at the left edge continues exactly at the right
edge. Strips are separated by clean straight horizontal borders, no gaps, no
background between them. Style: hand-painted stylized-realistic, like premium
painted game armor textures. Dark gunmetal steel, warm burnished gold, deep
crimson. Crisp, sharp, high-contrast ornament that stays readable when small.
Even, flat studio lighting with only gentle painted highlights and painted
crevice shading inside engravings; no cast shadows, no directional light, no
reflections of an environment, no glare. No text, no letters, no logos, no
symbols of real brands or religions. Strips from top to bottom (approximate
share of the image height): 1. (12%) Raised gold filigree: flowing scrolling
vines and leaf curls in burnished gold on dark steel, fine engraved detail.
2. (6%) Plain polished gold rim with a bevel highlight along both edges.
3. (10%) Dark blued steel band with a single row of evenly spaced round gold
rivets. 4. (8%) Deep crimson enamel inlay framed above and below by thin gold
lines. 5. (14%) Wide ornate gold border with a repeating interlaced scroll
motif, very crisp. 6. (6%) Narrow twisted gold rope cord. 7. (10%) Hammered
dark steel plate with light worn edges, no ornament. 8. (12%) Dark steel with
thin engraved lines inlaid in gold, a subtle geometric repeating pattern.
9. (6%) Dark steel with a thin double gold pinstripe. 10. (16%) Crimson leather
strap with stitched edges along top and bottom. Make it look like it belongs
on the same armor set: matching gold tone across all strips, matching steel
tone, consistent level of detail.

</details>

## Commands

```sh
BL=~/dev/blender-5.3/blender
OUT=~/pitborn-art/gear
# the helmet base shell
$BL -b --factory-startup -P scripts/gear/helmet_shell.py -- $OUT/shells/helmet_t-visor.glb --view-h 28 --view-up 8 --view-down 6
# the shared trim set, then the shell dressed with it
python3 scripts/gear/trim_sheet.py $OUT/trim/source/trim_gemini_v1.png $OUT/trim
$BL -b --factory-startup -P scripts/gear/helmet_shell.py -- $OUT/shells/helmet_t-visor_trim.glb --view-h 28 --view-up 8 --view-down 6 --trim $OUT/trim
# gate a piece (heavy: run under scripts/with-lock.sh), then tile the sheet
scripts/with-lock.sh -- timeout 2400 $BL -b --factory-startup -P scripts/gear/gate.py -- $OUT/shells/helmet_t-visor.glb --slot head --out $OUT/gate/shell
~/dev/bodyfit-venv/bin/python scripts/gear/sheet.py $OUT/gate/shell   # any Python with Pillow
```

Outputs go to the art workspace (`~/pitborn-art/gear`), outside Git. One gate
run over two bodies and the ten kit clips takes about 15 seconds plus the
renders.
