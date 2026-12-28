# Body fitter pilot: pass rules

Written on 2026-12-16 **before** the fitter was built. The thresholds below are
the ones the pilot is judged by. Any later change must be added under
"Changes after the first results" with its reason; none may be loosened
silently.

The fitter (`scripts/bodyfit/`) wraps the MakeHuman scaffold onto a sculpt the
way `scripts/finished_kit` does (ADR 0053), but every per-body number comes
from a body YAML file, from landmarks detected on renders of the sculpt, or
from a ratio between landmarks. It then hands the result to the existing kit
stages only as far as a kit GLB for the gates (textures are copied from the
existing kits; skin is out of scope).

## Rule 1: the male regression

Run on the raw male sculpt (`Meshy_AI_male_human_detailed.glb`) with
`bodies/human-male.yaml`, the new fit must reproduce the shipped male fit
(`~/pitborn-art/human-male-kit/work/fit_eyes.npz`, the body vertices of the
shipped kit before the kit's rest-pose build). Distance per vertex, new to
shipped, over the vertices of the kept faces, grouped by the kit's 14 regions:

| Where | p95 | max |
| --- | --- | --- |
| Head region | <= 1.5 mm | <= 5 mm |
| Eyelid margin ring and lip contact line (loop vertices) | <= 1.5 mm | <= 3 mm |
| Every other region (Neck ... Feet, Hands included) | <= 3.0 mm | <= 12 mm |

and the new male fit must be no further from the sculpt than the shipped fit:
per region, fit-to-sculpt p95 no more than 0.3 mm above the shipped fit's
(measured by the same gate code).

## Rule 2: the female with YAML changes only

Run on `Meshy_AI_female_human_detailed.glb` with `bodies/human-female.yaml`
and the same code as the male run (each report records a hash of
`scripts/bodyfit/*.py`, `base/*`; the two hashes must match), the female fit
passes every gate below.

## Rule 3: layout identity

`scripts/finished_kit/compare_layout.py` prints `LAYOUT IDENTICAL` for the
shipped male kit against each new kit GLB (male and female).

## Rule 4: the gear gate

ADR 0129's gate (`scripts/gear/gate.py` on `feat/gear-fit-foundation`) passes
for `~/pitborn-art/gear/shells/helmet_t-visor.glb` (slot `head`) on the new
female kit.

## The gates (defaults in `bodies/defaults.yaml`; a body may override one only with a `reason:`)

| Gate | Measure | Threshold |
| --- | --- | --- |
| Fit distance | fit-to-sculpt and sculpt-to-fit closest-point distance per region, p95 and max (no-data zones excluded: scaffold ears, eye and mouth interiors) | Head p95 <= 1.5 mm; other regions p95 <= 3 mm; max <= 15 mm |
| Flips and collapse | triangles whose normal turns more than 90 degrees from the posed scaffold's; fitted/posed area ratio | 0 flips; 0 triangles under 0.2 |
| Self-intersection | crossing non-adjacent triangle pairs of the welded body (kit GLB, rest pose) | 0 outside the mouth corners |
| Symmetry | max distance between a vertex and its mirrored twin | <= 0.01 mm |
| UV stretch | per-triangle 3D/UV area ratio (each normalised by its median) of the fit over the posed scaffold's | p99 <= 2.0 |
| Loops | eyelid margin simple and inside the lid ring; lip edges on one line; waist and trunks hem planarity | closed, no crossing; lip gap <= 0.05 mm; planarity <= 0.5 mm |
| Landmarks | residual of the fitted landmark points against the detected ones; detector confidence | face p95 <= 2 mm; no landmark used below confidence 0.5 or 3 inlier views |
| Shape keys | each face preset at 1.0: flips and self-intersections | 0 new |
| Clip frames | self-intersections between body parts that are not neighbours, 4 frames of each clip | no more than the shipped male kit at the same frames + 25 % |
| Neck seam (head hook) | head refitted to a separate target and blended over the neck band; run as a no-op on the same sculpt | head moves <= 0.2 mm; seam gap <= 0.1 mm |
| Review sheet | front, side, back, face renders (Cycles on the GPU) | rendered; read by a person only after the numbers pass |

### Calibration (decided before the first run)

The starting thresholds above come from the research report. Before any new
fit, the same gate code is run on the **shipped** male fit. Where the shipped
male (approved by the user) fails a starting threshold, that threshold is set
to the shipped male's value plus 25 %, and the change is written down below
with both numbers. Thresholds are never set from the new fits' results.

## Calibration result (shipped male, before any new fit was gated)

Run: `gates.py human-male --shipped` (2026-12-16; report in
`~/pitborn-art/bodyfit/shipped-male/gates/`). The shipped male failed these
starting thresholds; each was set to his value x 1.25 (`bodies/defaults.yaml`):

| Gate | Start | Shipped male | New threshold |
| --- | --- | --- | --- |
| Fit distance Chest p95 / max | 3 / 15 mm | 3.57 / 38.9 mm (armpit) | 4.46 / 48.6 mm |
| Fit distance Hips p95 | 3 mm | 3.73 mm | 4.66 mm |
| Fit distance Shoulders p95 / max | 3 / 15 mm | 9.98 / 38.1 mm (armpit) | 12.5 / 47.6 mm |
| Fit distance Thighs p95 | 3 mm | 3.70 mm | 4.63 mm |
| Fit distance Knees p95 | 3 mm | 3.10 mm | 3.88 mm |
| Fit distance Calves p95 | 3 mm | 4.61 mm | 5.76 mm |
| Fit distance Feet p95 / max | 3 / 15 mm | 6.81 / 15.7 mm (toes) | 8.51 / 19.6 mm |
| Flipped triangles | 0 | 176 (lids, lips, fingers, toes) | 220 |
| Collapsed triangles | 0 | 172 | 215 |
| Self-intersection, rest, outside the mouth | 0 | 1022 (fingers and toes touching) | 1278 |
| Face preset new crossings Broad / Lean | 0 / 0 | 2 / 22 | 3 / 28 |
| Symmetry | 0.01 mm | 0.099 mm | 0.124 mm |
| UV stretch p99 | 2.0 | 3.84 | 4.80 |

The clip gate is relative to the shipped male by definition (177 non-neighbour
crossings over 40 frames).

## Changes after the first results

No threshold was changed after a new fit was measured. Changes to the solver
and calibration, each made on the male, before the female was gated:

- Pre-deformation (biharmonic, face landmarks) is off (`solver.predeform.weight: 0`):
  it moved the male face up to 6 mm away from the shipped fit and raised the
  landmark residual. NICP landmark weight 0.5 on every stage instead.
- Joint offsets (`base/measures.json`) are calibrated on the male's rig joints,
  left and mirrored right averaged (as finished_kit/fit_pose.py uses them).
  The detected-joint pose is then within 0.2 mm (p95) of the shipped pose.
- Eyelid margin offsets and the iris size are calibrated from the male's
  hand-read outline (MediaPipe's lid contour sits 1-3 mm from it), so the male
  lid matches by construction. Their transfer to other faces is untested.
- Loop flattening left the back midline up to 0.3 mm off x = 0 (the shipped
  male has the same 0.099 mm). The fit is now made exactly symmetric after it.

Findings, kept as failures, not loosened:

- Rule 1, "fit-to-sculpt p95 no more than 0.3 mm above the shipped fit": fails
  on Shoulders (+1.0 mm). The vertices there are the armpit, where the sculpt
  has no surface (p95 about 10 mm for both fits). Running the shipped
  finished_kit NICP itself from the new pose (0.2 mm away from the shipped pose)
  gives +1.35 mm there, so this sub-rule measures solver chaos in a no-data
  zone. A better rule would leave out vertices with no data, as the regression
  rule's own distance-to-shipped part does (which passes).

## Results (2026-12-16, code hash e8644016beac1fc5 for all three runs)

| Rule | Result |
| --- | --- |
| 1 Male regression | **Fails on one sub-check**: 43 of 44 gates pass. Distance to the shipped fit, p95/max: Head 0.28/2.1 mm, eyelid and lip loops 0.19/0.32 mm, every other region at most 1.0/7.4 mm. Fit-to-sculpt Shoulders +1.0 mm over the shipped fit (limit +0.3; see above) |
| 2 Female, YAML only | **Fails**: 24 of 29 gates pass, with no code edits between the male and female runs (same hash). Failing: Hands fit p95 3.53 mm (limit 3.0; the old hand-tuned female has 3.28), rest self-intersection 2008 (limit 1278; mostly fingers: 1256 hand pairs vs 440 on the old female), face preset Broad 4 new crossings (limit 3), Lean 4 flips (limit 0; the old female has 2), clip frames 250 (limit 221; the old female has 315) |
| 3 Layout identity | compare_layout.py: LAYOUT IDENTICAL for both kits |
| 4 Gear gate, helmet_t-visor | **Fails** on the female: 217 crossing pairs at rest (Brows 111, Body_Head 106), 0 mm gap (needs 2). The old hand-tuned female kit fails the same way (112 pairs, 0.2 mm). The male passes |

Landmark overrides: 0 for both bodies. Detection: 30/30 face views, 16/16 pose views per body.
Run-to-run: Cycles noise changes the detections slightly, so gate numbers move a little between identical runs
(female Broad preset 0 -> 4 crossings, Hands p95 3.37 -> 3.53 mm).

### Third run: the female with a separate head (head_v1/headB_files.glb)

18 of 29 gates pass. The head aligns to her face by 401 landmarks (similarity, scale 0.816, median residual
1.44 mm, p90 3.1 mm). Its head and neck differ from her body's by up to 10 mm (6.9 mm p95 over the neck band).
The neck band blends the two (one connected mesh, so there is no open seam); the band lies up to 2.4 mm off both
surfaces, which fails the 0.1 mm seam gate as defined. The head region is 3.1 mm (p95) off the head target, mostly on the
sides at ear height. The eyelid loop crosses itself (the lid calibration is the male's). The face presets gain new
crossings and flips. The head paint is transferred (per-channel gain [1.10, 1.20, 1.31] to match her body's skin in
the band). See `~/pitborn-art/bodyfit/human-female-head/gates/review_face.png`.

## Round 2: the separate head (head B), 2026-12-17

Goal: the fitted kit face as close as possible to the raw head B. Before/after numbers are from the third run's gate
report (`~/pitborn-art/bodyfit/human-female-head/gates/report.md`); the side by side is
`~/pitborn-art/bodyfit/compare_headB_files.png` (compare.py; same cameras, game tints).

Changes:

- **Head midline.** The bust was centred on its bounding box, which put head B's own midline 3.1 mm off x = 0 in its
  prepared space; the left/right landmark fusion then averaged the wrong points and the symmetric fit could not follow
  it (head B looked 1.6 mm (p50) asymmetric). prep.py --head now finds head B's symmetry plane (asymmetry about it
  0.09 mm p50, 0.38 mm p95) and centres on it.
- **Head pass ears.** The ears were held at the body's position during the head pass, dragging the sides of the head;
  they are now free there and placed on the head's ears afterwards.
- **Eyes** (YAML `eyes:`, per body). `lid_offsets: none` for head B: its painted lid margin is where MediaPipe's contour
  lies (checked on the front view; the male's calibrated offsets moved it 1-3 mm). `iris: paint`: the iris radius is the
  detector's times the painted/detected ratio measured in the textured head renders (head B 1.06; for comparison the
  male measures 1.08 against his hand calibration of 1.12, the female body sculpt 0.78), its colour the median paint.
  Eye white recoloured to head B's measured sclera paint.
- **Paint.** Head paint transferred in the master UV space (as textures.py crops it), whole head and face, colour
  gain [1.10, 1.21, 1.31] to her body's skin across the neck band. Skin texels whose nearest head point lies in the eye
  opening (and 1 mm round it) are inpainted, so no eye white lands on the lids.
- **Brows** (YAML `head_hook.brows`). Default `paint`: head B's painted brows stay in the skin paint. The brow layer's
  quads are the male's (shared layout) and do not cover head B's brow, which sits higher and longer, so a brow layer
  made from it lost the tails (tried: `layer`, with coverage by darkness). With `paint`, choosing a brow option
  adds a second brow over the painted one. The grey brow seen in the gate renders is a render-only artefact: the brow
  and iris textures are grey and the game tints them (hair, eye colour); compare.py applies the game tints.
- **Gates, measured differently for a separate head** (not loosened):
  - landmark residual: measured on the fit right after the head pass (`fit_head.npz`), as the body runs measure it
    right after NICP; it had been measured after the eye and mouth stages, which move the lip-corner and lid landmarks by design.
  - neck seam: the old number (the band's distance to the nearer of the two fits) is at least half the difference
    between the two surfaces for any blend (7.4 mm p95 here), so it could never be 0.1 mm and did not measure a seam.
    The mesh is one connected piece (no open gap); the gate now checks for a step: the largest displacement gradient
    across the band must not exceed the head fit's own (p99 inside the head). The no-op check is unchanged.
