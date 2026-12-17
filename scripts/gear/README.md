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
| `gearlib.py` | Loads bodies, builds the elf **test** body, moves pieces between bodies, poses bodies, renders on the GPU (CUDA). |
| `helmet_shell.py` | Builds the helmet fit shell outward from the head: the inside surface every helmet must stay outside of, the eye opening where the eyes look out, the face opening and the lowest edge. It fixes fit only; a design's outside shape is free. |
| `gate.py` | Puts one piece on every body and runs the checks below; writes `report.json`, `report.md` and the renders; exits 1 on a failure. |
| `sheet.py` | Tiles a gate run's renders into `sheet.png` (needs Pillow). |
| `trim_sheet.py` | Turns a generated trim sheet into the shared trim set: each band made seamless left to right (cut along the best-matching line, no blending), plus normal and roughness/metal maps and `trim.json` with the band positions. Needs numpy and Pillow. |

## Bodies

| Name | What it is |
| --- | --- |
| `human-male` | The shipped kit. The source body. |
| `elf-test` | The kit reshaped by per-bone length and thickness changes (1.90 m, slimmer, longer legs and neck, 5% narrower face) with pointed ears and an `EarTuck` fold for helmets. A stand-in that proves the transfer, not an elf design. |

Real race and female bodies join `BODIES` in `gearlib.py` once they are built
with the kit's layout (ADR 0053's scaffold fit).

## How gear moves

- **Rigid pieces** (helmets, shoulder guards) ride their socket. On another
  body they take the least-squares affine change of the vertices that move
  with the attach bone alone (weight 0.9 or more, ears left out).
- **Body-hugging pieces** follow the body surface triangle by triangle
  (`SurfaceMap`). Skin-weight transfer for skinned pieces is not written yet,
  so the gate accepts rigid slots only for now.
- **Ears fold under helmets:** a body with a fold key wears it whenever a head
  piece is on.

## Checks

Once per piece: triangle budget for the slot, closed surface (seams welded
first), no flush overlapping faces (uses the `blender-asset-qa` skill's
`qa_check.py` when installed; the report says when it did not run), texel
density of the colour map (10.24 px/cm or more).

Per body: nothing crosses the body at rest, the smallest gap to the head
(2 mm or more), both eyes see straight out, at least half of the rays within
30 degrees left and right of each eye are clear, and nothing crosses the body
in any frame checked of every kit clip (6 frames per clip by default).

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
python3 scripts/gear/sheet.py $OUT/gate/shell
```

Outputs go to the art workspace (`~/pitborn-art/gear`), outside Git. One gate
run over two bodies and the ten kit clips takes about 15 seconds plus the
renders.
