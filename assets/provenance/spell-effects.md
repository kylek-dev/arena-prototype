# Asset provenance: spell effects

## Spell effect textures and shapes (2026-12-17)

`assets/vfx/sheets.png`, `assets/vfx/effects.png` and `assets/vfx/shapes.glb`:
the simulated flipbooks, the single sprite layers and the effect meshes of the
second-generation spell visuals
([ADR 0130](../../docs/decisions/0130-spell-vfx-v2.md)). Original work; no
downloaded or third-party assets.

- **Shapes** (`shapes.glb`, SHA-256
  `da9952f7d28d79c50ff481fa5665371fd84c2d117f55c7843479e334e614e7c4`):
  built from formulas by `scripts/vfx/build_vfx_shapes.py` in Blender 5.3
  (bmesh, no add-ons, a fixed seed for the seam's zigzag): crescent, swirl,
  ring, cone, beam, seam, shell, pane and dome, 124 to 528 triangles each,
  positions, normals and UVs only. Eight broken ones since 2026-12-18, the
  same way with seeds of their own and flat faces: gap, gap_rim, crystal,
  blade, splinters, chunk, broken_ring and broken_dome, 60 to 240 triangles.
  Six since 2026-12-25: rock_a to rock_d, the stones of `rubble` cut down to
  170 triangles by `render_told.py`, pour (a sheet that runs out and down)
  and mat (a floor strip), both from formulas. One since
  2026-12-28: cut, three crossed sheets, 6 triangles, from a formula. Eight
  since 2026-12-29: rift (two crossed upright sheets, 4 triangles), sliver (a
  splinter of glass, 8) and maw (34 of them on a ball, 272), slab,
  dagger, grit (twenty small stones in a ball), licks and surge (wide curved
  tongues round a body, and in a ring), from formulas.
- **Shapes made while the game runs** (2026-12-30, the Tidesinger's sea,
  [ADR 0225](../../docs/decisions/0225-sea-water.md)): breaker, crown, curl,
  pool, eddy, bell and gouts, from formulas in
  `crates/arena-client/src/spell_vfx/fx/sea.rs`, original work with no file,
  model or texture behind them. Their water is painted by `fx.wesl` from the
  noise layer that was there.
- **Flipbooks** (`sheets.png`, twelve 2048 px sheets stacked (the sixth and seventh are the fog above, the last five the
  infusions' smokes above), linear data: red heat, green erosion, blue the light on smoke, alpha coverage; SHA-256
  `a0e348504d9e571c359e9f598af1acf776d81e52fc0131f5c14248793da76426`): `fire-burst`,
  `fire-lick`, `smoke` and `dust-roll` from our own 3D fluid simulation
  (`scripts/vfx/fluid.py`, PyTorch 2.7.1 on the GPU, fixed seeds), `shatter`
  from splinters modelled and rendered by `scripts/vfx/render_shatter.py` in
  Blender 5.3 (Cycles on the processor, fixed seed); packed by
  `scripts/vfx/make_flipbooks.py`. A simulation run again on another graphics
  card may differ in the last digits, not in the look.
- **Layers** (`effects.png`, forty-seven 512 px layers stacked, linear data: red
  heat, green erosion, alpha coverage, but for the last two, which are
  pictures in color, see the Necromancer's emblems below; SHA-256
  `8c95c50c69b402dc6b91188863a9321647df6aaafbff88cc95a280f738cdbfd2`): made by
  `scripts/vfx/make_effect_textures.py`, from seeded noise or from the same
  fluid simulation (`scripts/vfx/layer_fluids.py` and the flipbooks), except
  `wisp` and `crack`, painted from masters. `smoke` and `burst` were painted
  too until later on 2026-12-17; they are simulated now, and their masters
  are kept only as a record. `rough-glass`, `torn-rim` and `broken-pane`
  (2026-12-18) are drawn from seeded noise and cracks alone; they were added
  with `--only rough-glass torn-rim broken-pane`, which keeps every other
  layer's pixels as they are and needs neither masters nor simulations. `ink`,
  `ribbon-ink` and `blade-cut` (2026-12-18, the Nightblade's) were drawn and
  added the same way, and so was `coal-ring` (2026-12-25, the Sunwarden's
  Slagskin: broken coals raked into a ring; drawn again coarser and hotter the
  same day, to show from the game's camera). Five layers no look names any more (`flare`, `energy`,
  `circle`, `burst`, `torn-rim`) were taken out the same day, the
  others' pixels copied as they were. Thirteen since 2026-12-25, for what a
  Nightblade's abilities do (`rubble`, `stones`, `crater`, `wound`, `pour`,
  `gobs`, `cleft`, `scar`, `verdict`, `word`, `crossed`, `reel`, `drag`), are
  modelled and lit in Blender 5.3 (Cycles, fixed seeds, every shape from
  seeded noise) by `scripts/vfx/render_told.py`, original work with no
  downloaded parts, and packed by the same script. The painted ones:
  - **Made with** Meshy's image editor (`meshy_image_to_image`, model
    `nano-banana-2-1`, 4 credits each, 16 in all; balance 6,550 before and
    6,534 after) on 2026-12-17, each from a greyscale render of the
    script's own procedural layer as its only reference (written by the
    script's functions to `target/vfx-review/meshy/ref-<name>.png`, 512 px).
  - Prompts (each ended "Greyscale only, centred, on a pure flat black
    background, nothing touching the edges, no text, no frame, no other
    objects", with "vertical" for the crack and "horizontal" for the wisp,
    and "brightest white at the centre" for the burst):
    - `smoke`, task `01a282a9-6b31-76df-8a8d-e9602071f1c9`: "Repaint this
      as a single hand-painted stylized fantasy game effect sprite: a soft
      billowing smoke puff with visible painterly brush strokes and a few
      flat tonal steps, like a hand-painted fantasy RPG ability icon."
    - `burst`, task `01a282a9-7480-72f4-a84e-74d006289e90`: "… a magical
      impact burst, a bright hot core with sharp painted spikes and flicks
      radiating out, painterly brush strokes and a few flat tonal steps …"
    - `wisp`, task `01a282a9-7e6d-7066-a7d2-ef66ad1763a8`: "… one flowing
      magical wisp, a curved tapering ribbon of light painted with long
      confident brush strokes, a brighter inner stroke, a few flat tonal
      steps …"
    - `crack`, task `01a282a9-87bc-704f-afca-3482091eef11`: "… a jagged
      glowing crack torn in the air, a vertical seam of light with a few
      small branches, a bright thin core inside a soft painted glow,
      painterly brush strokes …"
  - Masters (1024 px RGB, gitignored) in `assets/vfx/source/`, SHA-256:
    `smoke.png` `d8c96cf7a24175a3123bc345a2fad9349837fdd2bcc153db581069f19fce7514`,
    `burst.png` `40f5b1cf8431c81c50be134cfb4107f48156ae2433f4766c4b640c302208383d`,
    `wisp.png` `32c81b681ec82b6523a37b6104e79b00044fd0377bdf2f512b2b46c813633308`,
    `crack.png` `6014d2b9c546431458ec69f8b7b7591f61e621ad231cfe1ee32c4882b76500fc`.
  - Prepared by the script: resized to 512 px, brightness as coverage and
    its brightest part as heat; colour comes only from palette swatches in
    `assets/data/visuals/` at draw time.
- **Style references** for the flipbooks and new layers were pictures the
  user supplied, kept outside the repository and used only to judge the way
  light is drawn (fine streaks, solid silhouettes); nothing was copied or
  traced from them.
- **Rebuild** (from the repository root; `$PY` a Python with torch, numpy, pyoxipng,
  opencv and pillow; heavy steps under `scripts/with-lock.sh`):
  `$PY scripts/vfx/make_flipbooks.py --sim fire-burst fire-lick smoke dust-roll`,
  `$PY scripts/vfx/layer_fluids.py`,
  `blender -b --factory-startup -P scripts/vfx/render_shatter.py`,
  `$PY scripts/vfx/make_flipbooks.py --pack`,
  `$PY scripts/vfx/make_effect_textures.py`, then
  `$PY scripts/vfx/check_sheets.py`.
- **Status:** shapes and the sixteen older layer names in use for the
  Riftcaller pilot; the flipbooks and new layers drawn by Sundering Lance,
  Rift Bolt and Fold Shut, whose looks the user approved on 2026-12-18.
  WebGL2 not yet reviewed.

## The Necromancer's shapes (2026-12-30)

`hand`, `grasp`, `bone`, `ribs`, `nail`, `shroud`, `wrap`, `mantle`, `clutch`, `casket`, `crown` and `mire` in `assets/vfx/shapes.glb`: made from code by this project (`scripts/vfx/build_vfx_shapes.py`, Blender 5.3, seeded), with Anthropic Claude Opus 5.6 assistance. No model, picture, scan or generation service was used. They wear the existing `verdict` layer, and `mire` the `rubble` layer. Repository MIT license.

## The Necromancer's emblems and candles (2027-01-01)

`candle`, `candle_wax` and `flame` in `assets/vfx/shapes.glb`: made from code by this project (`scripts/vfx/build_vfx_shapes.py`, Blender 5.3, seeded), with Anthropic Claude Opus 5.6 assistance. No model, scan or generation service was used. The user showed a picture of another game's effect for the style (a solid emblem over a raised hand, in a glow with smoke); nothing was traced or copied from it, and it is not in the repository. They wear the existing `verdict` and `glow` layers. Repository MIT license.

`emblem_eye` and `emblem_shield` in `assets/vfx/shapes.glb`, and the layers `emblem-eye` and `emblem-shield` of `assets/vfx/effects.png`: made from two pictures the project owner made with Google's Nano Banana on 2027-01-01 for this use, from prompts written by Claude. `scripts/vfx/make_emblems.py` cuts each out of its ground inside its drawn outline, works a height map out of its light and dark, and raises a relief with the picture on both sides; the layers are the pictures at 512 px, with what glows in alpha. Written with Anthropic Claude Opus 5.6 assistance; no 3D generation service was used. They replace the first emblems of the same day (`headstone`, `headstone_iron`, `glower`, `glower_slit`, made from code), which the user refused and which are gone. The masters are kept out of Git, in `assets/vfx/source/` (SHA-256: `emblem-eye.jpg` `90816bd8b8ddae3668f610024e9594dc1ba7d9ccf721e44f2ab0027a09771557`, `emblem-shield.jpg` `4df981ea0f9c2bb405da6d5a8be2137b942d2a95bc7ea3a93b5dbfb8f65a7725`). Rebuild: `make_emblems.py`, then `make_effect_textures.py --only emblem-eye emblem-shield`, then `build_vfx_shapes.py`.

## Ossuary's wall of bone (2027-01-01)

`assets/vfx/bone-wall.glb` (with `bone-wall.json`) and `assets/textures/scenery/bone-wall.jpg` and `bone-wall-normal.jpg`: two segments of a wall, each whole, twice damaged and in a dozen pieces, two loose bones and a metre of broken earth.

- **Made with Meshy** on the project owner's account, 77 credits in all. Pictures: segment A, text to image with `nano-banana-pro`, task `01a2d2b0-a290-7004-bde2-b1971704825e` (9 credits); segment B, image to image from it with `nano-banana-2-1`, task `01a2d2b3-992b-716f-90bb-aff87867f286` (4); one more with the same model that was not used, task `01a2d2b1-25f9-7777-ae2b-a82fc4e8c3c1` (4). Models, image to 3D with `meshy-7.1` and a 4K `meshy-7` texture: A, task `01a2d2b1-1aee-719e-b4e2-275197434823` (30); B, task `01a2d2b4-7543-722a-b317-aaa9aaee8d2f` (30). The prompt asked for one free-standing segment of a grim wall made of packed old bones, with no skulls, faces or crosses. No picture of another game or artist was given.
- **Made from them by this project:** `scripts/vfx/build_bone_wall.py` (Blender 5.3, seeded) reduces each from its source to about 6,500 triangles, bakes color and normals onto one sheet, bites the damage out, breaks the pieces and covers their broken sides with bones, and makes the loose bones and the earth from code. Written with Anthropic Claude Opus 5.6 assistance.
- **Masters** (kept out of Git, in `assets/vfx/source/`), SHA-256: `bone-wall-a.glb` `7b055ff18d86cbd14baffb9a50f65cde92020f23682dccce23bc1dc355797cdf`, `bone-wall-b.glb` `f6cf2d8e9d6f0b55fe5e13946619381b27436b671a0949796b98f192c11fb647`.
- **Rebuild:** `blender -b --factory-startup -P scripts/vfx/build_bone_wall.py`, on the GPU.

`splinter` in `assets/vfx/shapes.glb` (Marrow Shard): made from code by this project (`scripts/vfx/build_vfx_shapes.py`), with Anthropic Claude Opus 5.6 assistance; no generation service was used. Repository MIT license.
