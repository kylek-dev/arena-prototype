# Finished kit build (human male, human female)

Offline tooling that rebuilds a generated body into a finished character kit,
as decided in [ADR 0053](../../docs/decisions/0053-finished-character-kits.md).
It produces `meshy-human-male.glb` (or `meshy-human-female.glb`) and
`kit.json`. Nothing here runs in the game build or in the browser: the game
ships the built files from `assets/characters/kits/meshy-human-male/` and
`assets/characters/kits/meshy-human-female/`.

## Bodies

`KIT_BODY` picks the body (default `human-male`); every stage reads it. Each
body's values (raw file names, heights, the hand-read eye outline, garment
heights, sockets) live in `bodies.py`; the male's are the values these scripts
were built with, so the default run is unchanged.

Another body (`layout_from: human-male`) gets exactly the male kit's mesh
layout: the same vertices in the same order, faces, UVs, regions, eye and
mouth loops, brow quads, skeleton and sockets. Its stages reuse the male's
index choices from `human-male-kit/work/` (which must exist) and measure only
positions and paint. `compare_layout.py MALE.glb OTHER.glb` checks the result.

The female body differs from the male in three ways the scripts handle:

- Meshy gave no rigged or retopologized model, so `meshy_joints.py` estimates
  `work/meshy_joints.json` from the sculpt (limb tubes traced by plane cuts;
  the ratios were set on the male, where it lands within 5 cm of the rig) and
  there is no `bake_low.png` (`Bold` brows are a heavier `Natural`).
- She is sculpted palms forward, so `repose.py` turns the fitted arms and
  hands into the male kit's rest pose after the bakes (`fit_rest.npz`,
  `pose_rest.npz`); later stages use those (`REST_FIT`, `REST_POSE` in
  `kitlib.py`).
- She keeps her painted top (`keep_top`): `skin_paint.py` lays it back on the
  blank skin with a smoothed edge. She has seven hairstyles (below) and no
  beards or stubble (the user's choice).

Set `KIT_CYCLES_DEVICE=GPU` to run the normal bake on the GPU; the review
renders take `--gpu`. Both use OptiX, or CUDA where OptiX does not start
(`cycles_gpu.py`; `KIT_CYCLES_DEVICE=CUDA` forces CUDA). In WSL, run
`scripts/optix-wsl.sh` once, and again after each Windows driver update.

## What it needs

- **The art workspace**, outside Git (`~/pitborn-art`, or set `PITBORN_ART`):
  - `character-sheets/human/male/Meshy_AI_male_human.glb` and
    `Meshy_AI_male_human_detailed.glb`: the raw Meshy exports.
  - `build/meshy-human-male/meshy-human-male.glb`: the first Meshy kit. Its
    bind pose and its ten clips are reused.
  - `human-male-kit/src/`: the raw textures (`extract_textures.py`), plus
    `rig.game_engine.json` and `targets/` copied from the MPFB add-on's CC0
    asset pack.
  - `human-male-kit/work/mh_base.npz`: the scaffold mesh, exported once from
    a Blender session with MPFB (`export_scaffold.py`).
  - For the female: `character-sheets/human/female/Meshy_AI_female_human_detailed.glb`,
    and `human-female-kit/` with `src/rig.game_engine.json`, `src/targets/`
    and `work/mh_base.npz` copied from the male's.
  - `human-male-kit/work/`, `tex/`, `out/`, `qa/`: intermediate files, final
    textures, the built kit and review renders. All are regenerated.
- **Python 3.12** with numpy 2.2, scipy 1.18, libigl 2.5, scikit-image, xatlas, opencv-python-headless
  5.1 and pillow 13 (`KIT_PYTHON`, default `~/dev/warrior/.venv/bin/python`).
- **Blender 5.3**, headless (`BLENDER`, default `~/dev/blender-5.3/blender`),
  for the normal bake and the review renders.

## Build

```sh
./run_all.sh                          # the male, from the raw files, 4096 px masters
KIT_BODY=human-female ./run_all.sh    # the female (after her prep stages)
```

`run_all.sh` runs `run_fit.sh 4096` and then the texture, face, brow and kit
stages. To change one thing, re-run its stage and every later stage.

| Stage | Script | Writes |
| --- | --- | --- |
| Prep, once | `extract_textures.py`, `prep_target.py`, `dehem.py`, `eye_outline.py` | `src/*.png`, `work/target.npz`, `work/target_clean.npz`, `work/eye_outline.json` |
| Joints, once, without a rigged model | `meshy_joints.py` (after `prep_target.py`) | `work/meshy_joints.json` |
| Pose the scaffold | `fit_pose.py` | `work/pose.npz` |
| Surface fit | `fit_nicp.py` | `work/fit.npz` |
| Eyes | `eyes.py` | `work/fit_eyes.npz`, `work/eye_parts.npz` |
| Closed mouth | `mouth.py` | `work/fit_eyes.npz` (in place) |
| Regions, straight garment edges | `regions.py` | `work/regions.npz`, `work/fit_eyes.npz` (in place) |
| Iris and eye white | `iris.py` | `work/tex_eye_*.png` |
| Paint transfer | `bake.py RES` | `work/bake_*.png`, `work/bake_*.npz` |
| Normal map | `bake_normal.py` (Blender), `normal_post.py` | `work/bake_normal.png` |
| Blank skin, graded to the palette | `skin_paint.py` | `work/tex_skin.png` |
| Arms into the rest pose (palms-forward bodies) | `repose.py` | `work/fit_rest.npz`, `work/pose_rest.npz` |
| Final textures | `textures.py` | `tex/*.png` |
| Face presets | `faces.py` | `work/face_morphs.npz` |
| Eyebrows | `brows.py` | `work/brows.npz`, `tex/brows_*.png` |
| Ear fold (a body's `ear_fold` setting) | `ear_fold.py` | `work/ear_fold.npz` |
| Hair and beards, per style (below) | `hair_refs.py` … `hair_tex.py` | `work/<stem>.npz`, `tex/<stem>*.png` |
| Stubble | `stubble.py` | `work/stubble.npz`, `tex/stubble.png` |
| Kit | `build_kit.py [OUT_DIR]` | `out/meshy-human-<body>.glb`, `out/kit.json` |
| Shoulders, armpits, her hem (on the installed kits) | `mend.py human-male human-female` | `assets/characters/kits/*/*.glb` |
| Hips without a step in the shorts (on an installed kit) | `hips.py human-female` | `assets/characters/kits/*/*.glb` |
| Shoulders that keep their shape (on an installed kit, last) | `shoulders.py human-female` | `assets/characters/kits/*/*.glb` |
| A face that moves (on an installed kit) | `face.py human-female` | `assets/characters/kits/*/*.glb`, `kit.json` |
| Slimmer limbs and softer muscles (on an installed kit, after those above) | `slim.py` | `assets/characters/kits/meshy-human-female/*.glb` |
| Skin that bends at armpits and elbows (on an installed kit, after `slim.py`) | `bends.py` | `assets/characters/kits/meshy-human-female/*.glb` |
| The muscle slider's morph target (on an installed kit, after `bends.py`) | `muscle.py` | `assets/characters/kits/meshy-human-female/*.glb`, `kit.json` |
| Her hairstyles (on an installed kit, before or after `female_faces.py`) | `hair_fit.py`, `hair_build.py`, then `hair_install.py` | `assets/characters/kits/meshy-human-female/*.glb`, `kit.json` |
| Her faces beside Chiseled (on an installed kit, last of those that change its shape) | `female_faces.py` | `assets/characters/kits/meshy-human-female/*.glb`, `kit.json` |
| Her neck without hard colour edges (on an installed kit, any time) | `neck_skin.py` | `assets/characters/kits/meshy-human-female/*.glb` |
| Whole index and middle fingers for her (on an installed kit, after `slim.py`) | `fingers.py` | `assets/characters/kits/meshy-human-female/*.glb` |
| Hands closed on a weapon | `weapon_hold.py` | `assets/data/weapon_holds.toml` |
| Strafes from the run ahead (on an installed kit) | `side_run.py` | `assets/characters/kits/meshy-human-female/*.glb` |
| The walk backwards (on an installed kit) | `backpedal.py` | `assets/characters/kits/meshy-human-female/*.glb` |
| The jump and the loop of a long fall with a weapon in hand (on an installed kit) | `jump.py` | `assets/characters/kits/meshy-human-female/*.glb` |
| Runs with a dagger in each hand and the other jumps and falls, after `weapon_hold.py`, `side_run.py`, `backpedal.py` and the stances | `dagger_run.py` | `assets/animations/runs/*.glb` |

### After a kit is installed

`mend.py` evens the skin weights under the arms and round the shoulders,
refills clipped normals there and paints the hem of her top ([ADR
0140](../../docs/decisions/0140-hands-that-hold-the-weapon.md)). It keeps the
weights it found in `work/mend_weights.npz` and starts from them each time;
delete that file after installing a newly built kit. Then run
`weapon_hold.py` (the grip is solved on the kit's own skin) and
`scripts/blender/motion_clips.py` (its clips are posed for that grip).

`shoulders.py` adds a helper joint to each shoulder and hands it the skin that
chest and arm share ([ADR 0145](../../docs/decisions/0145-both-hands-and-a-shoulder-that-holds.md));
the game turns it half as far as the arm. Run it after `mend.py` and `hips.py`.

`hips.py` evens the weights of her shorts between pelvis and thigh ([ADR
0144](../../docs/decisions/0144-a-slash-with-weight.md)). It keeps the weights it
found in `work/hips_weights.npz`; delete that file too after installing a
newly built kit.

`face.py` gives the female the face worked out with the user in a live Blender
([ADR 0143](../../docs/decisions/0143-the-accepted-stances-and-a-face-that-moves.md)):
clean eye whites, eyelids, shapes for look, blink, mouth and brows, and brows
of strokes. Its source is kept in the art workspace; run it after `mend.py`,
again whenever the kit is built anew.

`slim.py` draws the female's arms and legs in and softens the muscles in her
skin's pictures ([ADR 0178](../../docs/decisions/0178-even-feet-and-a-slimmer-body.md)).
Run it once, after the steps above: `mend.py`, `hips.py` and `shoulders.py`
know a kit by where its vertices are, so do not run them on a slimmed one.
Start again from the kit before it (in Git) instead; it refuses a kit that has
been slimmed.

`bends.py` follows it: skin that hung on the wrong joint at her armpits and
above her elbows, and fuller elbows ([ADR
0179](../../docs/decisions/0179-arms-up-at-the-top-and-a-long-fall.md)). It too
runs once and says so in the kit.

`muscle.py [--kit DIR]` adds the morph target `Muscle` that the character
screen's slider drives, and `build` to `kit.json` ([ADR
0183](../../docs/decisions/0183-a-muscle-slider.md)). Run it after `bends.py`,
before or after anything done to the hair; it runs once and says so in the kit
(`asset.extras.muscle`). To change the shape, start from the kit without it and
turn the values at its top: `MIX` (how much of the scaffold's woman's and man's
muscles, on limbs and trunk), `GROUPS` (single muscle groups), `GIRTH` (what `slim.py` took), `DEEPER`, `RELIEF`
(definition) and `INNER`, `HIP`, `BUST`, `PIT`, `BACK` (what is left where less is
wanted). It needs, in the art workspace:

- `muscle-work/src/`: `universal-{female,male}-young-maxmuscle-averageweight`,
  `[lr]-upperleg-muscle-incr`, `[lr]-lowerleg-muscle-incr` and
  `torso-muscle-dorsi-incr` (`.target.gz`), copied from the MPFB add-on
  (2.0.18, `data/targets`), CC0;
- `bodyfit/human-female-head/stage/human-female-kit/work/{mh_base,fit_rest}.npz`,
  the scaffold and its fit to her;
- `dagger-run/kit-before-slim.glb`, the kit before `slim.py`.

Measured over all clips, 16 poses each, at 0 and at 1, the whole dagger with
its pommel: standing with daggers drawn they stay 2.8 cm or more off the body
(3.4 at 0), in the cuts 3.0 (3.3), in the run 1.2 (1.2); sheathed on her back
standing, 3 mm (4). Hands at rest are 1.5 cm from her thighs (2.1). Two things
touch that did not: the thighs as they pass in the strafes (0.5 to -1.1 cm,
shorts against shorts), and right forearm and body for a moment in
`Dagger_Slash_Right` and `Dagger_Pair_Right` (1.5 to -1.0 cm; their `_Upper`
twins already did, -1.2 to -2.1). A sheathed dagger's tip or edge sinks in a
little further in the strafes (-0.9 to -1.3 cm).

`female_faces.py [--kit DIR]` gives the female the faces beside Chiseled ([ADR
0184](../../docs/decisions/0184-faces-of-real-women.md)): Gentle, Delicate,
Radiant, Noble, Serene, Seasoned. They replace the Broad, Lean and Rugged that
`faces.py` made (the male keeps his). Run it after everything done to the hair,
since it gives each `Hair_*` piece its share of every face; `muscle.py` may run
before or after. It runs once and says so in the kit (`asset.extras.faces`); to
change a face, start from the kit without them and turn the values in `FACES`:
how much of which shape, how much wider and taller the eye is and how far its
outer corner goes up, and how far the brow goes up at its inner end, middle
and outer end. `a>b` stands for what turns the scaffold's person a into b.
In `kit.json` an option's `weights` has one number per face, and `faceTargets`
says which morph target of each node each of them sets. It needs, in the art
workspace:

- `faces-work/src/`: the folders `cheek`, `chin`, `head`, `macrodetails`,
  `mouth` and `nose` of the MPFB add-on's `data/targets` (2.0.18), CC0;
- `bodyfit/human-female-head/stage/human-female-kit/work/{mh_base,fit_rest}.npz`,
  the scaffold and its fit to her;
- `human-male-kit/work/eye_loops_l.npy`, the rings of vertices round the eye.

`neck_skin.py [--kit DIR]` takes the hard colour edges out of the female's neck
([ADR 0184](../../docs/decisions/0184-faces-of-real-women.md)): borders of the
generated paint's patches, and the step between `Skin_Head` and `Skin`. It works
on the kit's own two colour pictures, before or after the other scripts, and
only once (`asset.extras.neckSkin`). `mend.py` writes the body's picture from the
masters again, so after it the neck has to be mended again. The male's neck has
no such edges.

`fingers.py [--kit DIR]` gives the female whole index and middle fingers
([ADR 0228](../../docs/decisions/0228-a-long-coat-hangs-in-a-net.md)). Her
sculpt has the two in one lump; `fit_pose.py` split it across the middle and
aimed the index finger into its neighbour, on both hands. The script lays the
male kit's fingers on her knuckles, to her length and thickness; the hands are
one mesh, so joints, weights and vertex order stay. It runs once and says so in
the kit (`asset.extras.fingers`). Her joints still lean to the middle finger as
the lump did, so the finger is a compromise: `BESIDE` further out parts the
fingers more when the hand hangs open and spreads the index finger more in an
empty fist (about 20 degrees now). `scripts/gear/check_fingers.py` measures the
gaps over every clip and weapon hold. Gloves made before it follow with
`scripts/gear/refit_gloves.py`. `weapon_holds.toml` was not solved anew: with
the old holds both fingers still lie on every grip, at most 2 mm pressed in.

### Ear fold

`ear_fold.py` makes the `EarFold` morph target on the head (ADR 0129), which
the game sets to 1 while the head slot holds a piece, so the ears lie flat
inside a helmet. It is made like the elf test body's fold: the ear zone is
the gear gate's (measured on the male head, carried to each body by vertex
through the shared layout), and the fold comes from the body's own shape.
Under the ears, `ears.py` makes a membrane (the zone's vertices replaced by
the smoothest surface joining the skin around it, the head without ears);
each side's ear is pressed in along its mean outward normal, every height
over `rise` scaled down so the highest point stands `height` above the
membrane, leaning back by `back` mm per mm pressed; then it is blended in by
the zone's weight and smoothed `smooth` rounds. Settings are `BODY['ear_fold']`
(male and female: rise 1 mm, height 3 mm, back 0.4, 3 rounds). `build_kit.py`
adds the target after the face shapes on every `Body_Head` primitive and
writes `earFold: {node, target}` to `kit.json` (the game's loader drops glTF
target names). At 0 the kit is unchanged; a body without the setting gets no
target.

### Hair and beards

Each style is generated in Meshy as a bust (the kit's own head with the style
on it) and cut out of it. Raw downloads live in `$PITBORN_ART/human-<body>-hair/`.
Each body's pieces and the settings each was built with are its `hair` entry in
`bodies.py`; `run_hair.sh` rebuilds them all (KIT_BODY picks the body). The
zones the scripts test (the skin used for the fit, the face, the back
hairline, the ears, the brow box) were measured on the male head; on another
body they are tested at the same place on the male head through the shared
layout (`kitlib.reference_points`), so only heights in the body's own space
(`--zmin`, the chart centre) are per body.

1. `hair_refs.py` (Blender): front, side, back and three-quarter renders of the
   bald kit head on flat grey, the concept edit's input.
2. Concept edit and multi-image to 3D in Meshy (paid; confirm each call).
3. `hair_fit.py RAW.glb FIT.npz`: similarity fit of the bust to the kit head,
   driven only by skin that is skin on both (face, ears, jaw, neck).
4. `hair_cut.py FIT.npz DENSE.npz`: the part of the bust that stands clear of
   the kit head (a thick core grown 2 mm into its tapering edge; stricter on
   the face, nothing below the back hairline), carved 6 mm clear of the kit's
   ears. The edge is smoothed and sunk 1.2 mm under the skin beside the ears,
   never into them. `--union` keeps the geometry's hair as well as the
   paint's (a fringe over the brows); `--hang MM` keeps hair hanging over the
   back (a braid: faces standing MM clear behind the neck and back, not lifted
   or sunk); `--cover-ears MM` is for a style that covers an ear: an ear the hair
   covers (seen from the side) is not carved, the hair is pushed out sideways
   until it passes MM outside it, and an ear tucked behind the hair is carved
   as usual, or with `--tuck` not carved: on that side the hair is lifted off
   and sunk into the head without the ear (`ears.py`'s membrane), hair in front
   of the ear (seen from the side) or where the ear is too low to pass under
   is cut away, and the rest is pressed in to pass 1.5 mm under the ear's back,
   smoothed over 10 mm around it, so the ear lies on the hair (her bob's left
   ear). `--feather MM` smooths the hairline: the piece's mask is blurred over
   the surface (a Gaussian of MM) where the hair lies on the skin and the piece
   is cut again exactly along the blurred mask's zero line, through the
   triangles, so the line has no notches. Hair never grows into skin left bare
   on purpose, and on the neck (whose skin moves under it in the clips) the cut
   stays as it was.
5. `hair_low.py DENSE.npz LOW.npz NORMAL.png` (Blender): reduced to the
   budget (`--clean MM` first dissolves needle triangles shorter than MM,
   which can unwrap across a whole chart and spoil the bake), charts split
   until each is a disc (a ponytail is a tube),
   direction charts (set `--centre` lower for a beard) unwrapped and packed with 12 px gutters,
   normal map baked from the dense piece. A hanging piece's tube is charted in
   three strips along its own centre line instead, cut every 8 cm.
6. `hair_tex.py LOW.npz DENSE.npz RAW_BASECOLOR.png NORMAL.png tex/hair_<style>`:
   paint moved across by closest point, the generated skin under the edge
   replaced by hair paint, then grey averaging `hairAtlas`.
7. Copy `LOW.npz` to `work/<stem>.npz` (in the body's `pieces` directory) and
   add the style to the body's `hair` entry in `bodies.py`.

Beards use `hair_fit.py --beard` (fits on the bald scalp and upper face) and
`hair_cut.py --paint RAW_BASECOLOR.png --beard`. The user preferred the beards
without the later nose cut, ear carve, extra smoothing and chart splitting, so
`run_hair.sh` turns those off for them (`--no-nose`, `--no-ears`,
`--paint-smooth 3`, `hair_low.py --no-split`). Pieces too thin to tell from
the generated skin by thickness (the close crop's fade, the handlebar) are cut
with `--paint` too: where Meshy painted hair decides the edge. The stubble
(`stubble.py BEARD_FULL_DENSE.npz`) is the full beard's footprint on the skin
as an alpha-blended layer of the face's quads; it is not generated.

A style's `scalp` setting (`dict(close=N)`, all four of hers) adds a scalp
layer to its piece: the scalp's own quads that lie under the hair (a ray
straight out from each corner meets the piece), with gaps closed by N rings,
0.7 mm above the skin, alpha-blended and tinted with the hair colour like the
hair (material `Hair_Scalp`, alpha fading to 0 at its border). Any parting or
gap in the hair then reads as hair, not skin. The male's styles have none.
A piece with its scalp layer must stay within 8,000 triangles (ADR 0053;
`build_kit.py` stops otherwise), so her styles' `tris` leave room for it.
`run_hair.sh` rebuilds only the styles listed in `HAIR_ONLY` (`braid,bob`)
when it is set. Her bob and braid are baked at 2048 (`--res 2048`): about 31
and 40 px/cm, against 19 to 23 for her bun and pixie and 20 to 26 for his
styles at 1024.

In the kit, a piece follows the head's skin weights within 8 mm of it and is
rigid on `Head` from 20 mm out (the neck's skin does not count, so the male's
ponytail stays rigid). A piece with `hang` (her braid) instead takes the
weights of the neck, shoulder or chest skin nearest the centre of each of its
cross-sections wherever that skin is nearer than the head's, blended over
`hang['blend']`, so it follows the neck and upper back in the clips. With
`tube=False` (her bob, whose ends lie by the jaw and neck) the weights are
taken at each vertex instead of each cross-section.
`hair_clips.py KIT.glb OUT [--styles ...] [--render side,back]` measures how
far each style passes into the body in the clips (vertices inside it more than
1 mm that were not at rest, by ray parity) and renders clip frames.

For her (the body fitter's head-B kit), run the hair scripts and
`build_kit.py` in the fitter's stage:
`PITBORN_ART=$PITBORN_ART/bodyfit/human-female-head/stage KIT_BODY=human-female ./run_hair.sh $PITBORN_ART/bodyfit/human-female-head/kit`
(`scripts/bodyfit/kit.py` links her hair directories into the stage).

`check_glb.py KIT.glb OUT --hair r,g,b --beard r,g,b --hair-only` renders each hairstyle
tinted by a hair swatch (the palette colour divided by `hairAtlas`); `--head-z`,
`--frame`, `--views`, `--brows None` and `--styles` frame another body's head.

`build_kit.py` embeds opaque textures as JPEG (colour quality 90, normals 95 at
full chroma) and alpha-blended ones as PNG; the PNG masters stay in `tex/`.

### Her hairstyles (ADR 0188)

Her seven styles do not come from the steps above; those still make the male's
hair and beards, and the four styles a newly built female kit starts with,
which `hair_install.py` then replaces. Each is made from a bust in
`$PITBORN_ART/hair-new/busts/` (`<name>.glb`, `<name>_base_color.png`):

1. `hair_fit.py busts/<name>.glb work/<name>_fit.npz`, with
   `PITBORN_ART=$PITBORN_ART/bodyfit/human-female-head/stage KIT_BODY=human-female`.
   The ponytail's needs `--head .45`, since its tail stands high over the head.
2. `hair_build.py [Waves SideShave Dreads Shag Mohawk HighTail LowBun]` writes
   `hair-new/pieces/`. `hair_bust.py` holds the work on the bust:
   - `Bust` draws the bust's bare skin (and shaved sides) onto hers, to about
     0.3 mm, and the hair goes along; `lifted` raises hair that would lie in
     her skull or on an ear it covers; `aside` keeps hanging hair 3 mm off neck,
     back and chest.
   - `solid` (styles with `slits`: Dreads and Shag) first makes the bust one
     closed surface, filling the slits and tunnels of generated locks up to that
     width; the paint is then looked up by place on the bust as it was.
   - `standing` is the hair with a body of its own, 1 mm clear of her skin. It is
     cut out along that line, the edge evened and sunk 0.6 mm into the skin. What
     cannot be seen from outside goes. Blender reduces it (`hair_low.py --reduce`),
     xatlas unwraps it and Blender bakes its normals (`--low`).
   - `scalp` paints the rest on her own scalp: a layer of the head's own
     triangles, 0.5 mm above them, with a picture of its own (grey, and how
     much of it is hair) taken from the bust: hairline, short fine hairs,
     partings and shaved sides. Both pictures come from the same paint, so the
     piece's edge cannot be seen against it. It paints only where hair grows
     (`natural`, from the ponytail's bust, kept in `work/natural.npy`; delete
     that when its code changes), so never on eyes, brows or ears.
   - A style's `band` finds leather, cords and pins by their paint. They become a
     primitive of their own, `Hair_<Style>_Band`, dark and never tinted.
3. `hair_install.py [KIT.glb] [--out DIR] [--only Waves,LowBun]` replaces every
   `Hair_*` node of the kit and its entries in `kit.json`; the first style is the
   default, and `replaces` names the retired styles whose wearers get it. It
   touches nothing else and can run again. It gives the hair weights from the
   skin of the kit it is given (run it again after those change), its share of
   the faces where the kit has them, and a `Muscle` target where the body under
   it grows.

Check with `hair_check.py BEFORE.glb AFTER.glb` (everything that is not hair is
the same, and each piece is sound; at most 14,000 triangles), `hair_turn.py KIT.glb`
(does skin come through an edge when the head turns or nods), `hair_clips.py`
(motion) and `hair_views.py` with `hair_sheet.py` (close-ups; `--gpu`, `--turn
left,right,down,up` moves the head, `--skin`, `--muscle`, `--face`, `--flat` shows
the paint alone, in which skin showing through a gap stands out).

### Weapons

A weapon is generated alone (concept image, then image to 3D) and built in the
kit's grip-socket frame, so the client parents it under `socket_weapon_r` with
no offset:

1. `weapon.py RAW.glb DENSE.npz [--length M] [--hand M]`: scale to length,
   thin the blade and grip (one image cannot show depth), origin where the
   right hand holds, +Y to the tip, +Z along the edge.
2. `hair_low.py DENSE.npz LOW.npz NORMAL.png --tris 5000 --by-normal`.
3. `hair_tex.py LOW.npz DENSE.npz RAW_BASECOLOR.png NORMAL.png tex/NAME --colour`.
4. `weapon_build.py LOW.npz tex/NAME NAME assets/weapons/<id>/<id>.glb`;
   `prepare_weapon.py` ships it as `weapons/<id>.glb`.

A model that already has its low mesh and baked textures (the Nightblade's
dagger) needs only `weapon_place.py LOW.glb NAME assets/weapons/<id>/<id>.glb
--length M --grip A,B [--grip-width F]`: it scales, thins the grip and moves it
into the socket's frame, keeping the normals its normal map was baked against.
Both hands' sockets share their axes, so one model serves either hand
(`weapon` and `weapon_left` in `assets/data/visuals/weapons.toml`, ADR 0127).

Shared modules: `kitlib.py` (paths, spaces, mesh helpers), `mh.py` (scaffold),
`rigdata.py` and `skeleton.py` (the kit skeleton for this body), `layout.py`
(faces, UVs, regions), `glbwriter.py` and `gltfkit.py` (GLB input and output),
`eyelib.py`.

## Install into the game

```sh
cp "$PITBORN_ART/human-male-kit/out/"{meshy-human-male.glb,kit.json} \
   ../../assets/characters/kits/meshy-human-male/
# the female, built with the separate head:
cp "$PITBORN_ART/bodyfit/human-female-head/kit/"{meshy-human-female.glb,kit.json} \
   ../../assets/characters/kits/meshy-human-female/
python3 ../prepare_character.py      # ships every kit into web/public
../build-web.sh                      # refreshes dist for `npm run serve`
```

## Review tools

All take the built GLB, which is what the game loads.

- `check_glb.py KIT.glb OUT_PREFIX [--no-shadow] [--skin r,g,b] [--hair r,g,b] [--hair-only] [--gpu] [--height H]`:
  structure checks and renders of the body, face, mouth, waist, back and hems.
  `--skin` and `--hair` apply a tint the way the game does; `--hair-only`
  renders the hairstyles. `--gpu` renders with Cycles on the GPU; `--height`
  moves the shots for a body of another height.
- `clip_sheet.py KIT.glb OUT_DIR [frames] [view] [--gpu]`: frames of every clip.
- `compare_layout.py REF.glb KIT.glb`: checks two kits share the mesh layout,
  skeleton and sockets.
- `ref_dense.py` (Blender): renders the raw sculpt in the fit's space.
- `clip_closeups.py`, `hand_track.py`: close-ups that follow a point or a hand
  through a clip.
- `torso_profile.py KIT.glb`: the torso's outline in the bind pose and Idle.
- `sheet.py OUT.png COLS HEIGHT images…`: contact sheet.
- `overlay.py`, `heat.py`, `render_fit.py`, `region_view.py`,
  `assemble_preview.py`, `ref_renders.py`, `ref_views.py`: fit, region and
  reference renders used while building.

## Status

- `build_kit.py` run from this directory reproduces the installed kit byte for
  byte (checked on 2026-11-24), before `mend.py` (since 2026-12-19).
- The whole of `run_all.sh` has not been re-run from this directory since the
  scripts moved here from the art workspace.
- `export_scaffold.py` is the code that was run once in a live Blender; it has
  not been re-run.
- `run_hair.sh` records the settings each hair and beard piece was built with,
  but has not been run end to end. Her four hairstyles were built stage by
  stage with those settings on 2026-12-17. After the hair settings moved into
  `bodies.py`, the male's fit and cut of the swept-back, tied-back and full
  beard pieces and his `build_kit.py` output were checked identical to the
  code before (and the kit to the installed one) on 2026-12-17. The shipped swept-back hairstyle (approved
  as it is) predates the ear carve in `hair_cut.py` and the chart splitting in
  `hair_low.py`, so a re-run would change it slightly.
