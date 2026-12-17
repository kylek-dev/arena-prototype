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
| `helmet_shell.py` | Builds the helmet base shell outward from the head: clearance, eye opening cut where the eyes look out, T opening, flat rim, closed surface. A fitting template, not art. |
| `gate.py` | Puts one piece on every body and runs the checks below; writes `report.json`, `report.md` and the renders; exits 1 on a failure. |
| `sheet.py` | Tiles a gate run's renders into `sheet.png` (needs Pillow). |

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

## Commands

```sh
BL=~/dev/blender-5.3/blender
OUT=~/pitborn-art/gear
# the helmet base shell
$BL -b --factory-startup -P scripts/gear/helmet_shell.py -- $OUT/shells/helmet_t-visor.glb --view-h 28 --view-up 8 --view-down 6
# gate a piece (heavy: run under scripts/with-lock.sh), then tile the sheet
scripts/with-lock.sh -- timeout 2400 $BL -b --factory-startup -P scripts/gear/gate.py -- $OUT/shells/helmet_t-visor.glb --slot head --out $OUT/gate/shell
python3 scripts/gear/sheet.py $OUT/gate/shell
```

Outputs go to the art workspace (`~/pitborn-art/gear`), outside Git. One gate
run over two bodies and the ten kit clips takes about 15 seconds plus the
renders.
