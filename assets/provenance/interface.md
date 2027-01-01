# Asset provenance: interface art and item icons

## Cursor (2026-12-17)

`assets/ui/cursor.png` (19 x 32) and `assets/ui/cursor@2x.png` (39 x 64, for
high-DPI screens): the game's mouse cursor, an ornate arrow with a glowing
crystal tip, gold filigree on dark stone and a ring of runes round its
handle. `web/src/styles/cursor-art.css` gives its click point, the crystal's
tip, and that of its states; the page uses no system cursor.

- **Generated** by the user with Google Gemini (Nano Banana 3) and supplied
  on 2026-12-17 as a 2048 x 2048 PNG with its own transparency. Gemini
  output carries Google's invisible SynthID watermark. AI assistance does
  not establish exclusive rights.
- **Master** (in the gitignored `assets/ui/source/`), SHA-256:
  `cursor.png` `bcdc1d6972ac995d98864c5bb3d1368d4a10b46cd265feb9db4018e6fdf8de0c`.
- **Prepared** by `scripts/prepare_ui_art.py`: turned 15 degrees clockwise
  (the user's request of 2026-12-18), cropped to the art (alpha above 8 of
  255), Lanczos downscale to 32 and 64 px tall, light unsharp
  mask, PNG. Colours as generated, not remapped to the palette.
- **States** (2026-12-25): `assets/ui/cursor-*.png` and their @2x doubles,
  made by `scripts/build_cursors.py` from the two files above. The edges of
  light and the marks (gauntlets, arrows, cross, caret, glint) are drawn by
  the script in palette colours; no generated or third-party art was added.
- **Status:** in use for review; not yet accepted in the browser.

## Window frame (2026-11-28)

`assets/ui/window-frame.webp`: the stone frame windows and dialogs wear, a
CSS 9-slice border (`web/src/styles/window-art.css` gives its slices).

- **Generated** by the user with Google Gemini on 2026-11-28 (model and plan
  not recorded) from the brief: a game UI window frame, polished black
  obsidian stone border with subtle antique gold inlay at the corners,
  empty centre, even front lighting, no text. Gemini output carries
  Google's invisible SynthID watermark. AI assistance does not establish
  exclusive rights. (A seamless obsidian surface texture from the same day
  was tried behind the windows and dropped at the user's request.)
- **Master** (1024² on opaque black, in the gitignored `assets/ui/source/`),
  SHA-256: `window-frame.png`
  `ea8f54551af6e9b6dc43dc476095b7e8bd7131141312247726e5319e330d5ea8`.
- **Replaced on 2026-12-23** by the user's second frame, of smooth polished
  stone with the same gold corners (supplied as a transparent 2048² PNG;
  tool, model and plan not recorded). Master, SHA-256:
  `window-frame-clean.png`
  `42b20e119e8b1e1fa411a84e58d804f9b69f39e1d8863dbc1c103f1308eb1779`.
  The first master is kept but no longer used.
- **Prepared** by `scripts/prepare_ui_art.py`: cropped, the band made solid,
  the stone's slow light and dark along the frame evened and its hue set to
  the interface's obsidian, 360 px square, WebP quality 96 with lossless
  alpha. The gold is as supplied. Its edges are stretched, not repeated.
- **Status:** in use for review; not yet accepted in the browser.

## Interface stone kit (2026-12-23)

`assets/ui/kit/*.webp`: 9-slice frames, panel stone, divider and bar texture
for the interface (ADR 0185); slices in `web/src/styles/kit-art.css`.

- **Generated** by the user with Google Gemini and supplied on 2026-12-23 as
  twelve JPEGs (model and plan not recorded), from prompts written with
  Claude for original black stone and antique gold pieces, with the window
  frame above as the style reference. AI assistance does not establish
  exclusive rights.
- **Scrollbars** (`scroll-*.webp`, 2026-12-23): made with Gemini by the user from prompts written for this kit, no reference picture. Masters `scrollbar.png` (SHA-256 `7ece5a9d15e0ef64caa31bd371880e1b7073b100129d6a50d6ee35b3e88e8a8f`) and `slider.png` (`8a17d3a9790612e6d8457445219ca8cde5cdd16ca43589604e306174ca89c0ca`), in the same folder. The handle's corner ornaments are left out: they would be under a pixel wide.
- **Masters** (in the gitignored `assets/ui/source/kit/`), SHA-256:
  - `bar-fill.jpeg`
    `31c2565e78976fd457dec40d6f44eb9db8134eb334b40da0885d0bbae7988302`
  - `button-disabled.jpeg` (not used)
    `2805ad695851a824c0abe5dab6a6215940ec462d6002ff0ac9e2548b64de6fb2`
  - `button-hover.jpeg`
    `dbec39a048ddc064be25b14e5bdf843c544094990e3341a847b5d6049ec16949`
  - `button-normal.jpeg`
    `c19590d16735d6f39b8f23ee584331d9404af44fc2730441f491688c8d54db71`
  - `button-pressed.jpeg` (not used)
    `5faec42d51c3a9f55b64f60470ab349a5784efdcb43ed644fb378db41de849c9`
  - `divider.jpeg`
    `9e02c66734113e78d17f8aa3b932a8037d37c76dec28e5b668df07052f99a5dd`
  - `input.jpeg`
    `46195807fc13f9f130bc7d9742bdbd5b75e30a40eaf20a7ad8433e84ffc6eff4`
  - `panel-stone.jpeg`
    `b9ccff66f47d04493b9d5affec2844a0256cdbe22e92748659437d06a90fd70d`
  - `slider-knob.jpeg`
    `a755de16eaa1dff80a0b91a9246d7a09739b41e29439efc1130b50cf6563eb12`
  - `slider-track.jpeg` (the user's `slider.jpeg`, 2026-12-23)
    `9a0feb98c17daa3828e650cdf6ae4fb224ca067915c4609cef1818880eedc1f2`
  - `slot.jpeg`
    `ef7cfdf9fa1c2dc9193e0c6500d293747066785938fb26916dbf3cee6ab33bac`
  - `tab-active.jpeg`
    `59c907ec29bf6929ed4e482e1ff353f357205f42929215c42a2371f9f768dd63`
  - `tab-icons.jpeg`
    `aefb02d9120964122cc0e41c99b745063755f431c3e80195959d7f9bf54bc708`
  - `tab-inactive.jpeg`
    `59540c5dd4183365261106c1ddb2817625c573c92ae15f9408390695fd3143f8`
  - `tooltip.jpeg`
    `64a328925c713c53a93e9d990a15bc2f8f22961065663fd3046ed46834e74665`
- **Prepared** by `scripts/prepare_ui_kit.py`: green keyed out and despilled,
  middles cleared, pressed and disabled buttons derived from the normal one,
  panel stone evened, tiled and toned to obsidian, button frames
  shrunk band by band so their gold is a whole pixel, `row.webp` the button
  frame with muted gold; twice the drawn size, WebP. The three tab masters
  (2026-12-23, Gemini, supplied by the user in place of two earlier ones) give
  the frames, the open tab's two stones and the five icons.
- **Status:** in use for review in the Inventory window; the look in the game
  is pending.

## Cast bar art (2026-11-28)

`assets/ui/cast-bar.webp`: the frame every cast bar wears (unit frames, the
separate player cast bar and nameplates), drawn as a CSS 9-slice border so
it stretches to any bar length; `web/src/features/unit-frames/cast-bar-art.css`
gives its slices.

- **Generated** by the user with Google Gemini on 2026-11-28 (model and plan
  not recorded), to match the unit frame art: an empty horizontal bar trough
  in black stone with an antique gold rim. Gemini output carries Google's
  invisible SynthID watermark. AI assistance does not establish exclusive
  rights.
- **Master** (1600 × 500 PNG on opaque black, in the gitignored
  `assets/ui/source/`), SHA-256:
  `cast-bar.png` `8af1a4f541ff6555293189857b4ab523833e91915191ad23882e5b787a752400`.
- **Prepared** by `scripts/prepare_ui_art.py`: the black ground made
  transparent (edges un-blended from black), cropped to the bar, the trough
  measured for the slices, Lanczos downscale to 800 px wide, WebP quality 90
  with lossless alpha. Colours as generated, not remapped to the palette.
- **Status:** in use for review; not yet accepted in the browser.

## Cast shield (2027-01-01)

`assets/ui/cast-guard.webp`: the shield round the spell's picture on a cast
bar no interrupt can stop.

- **Made** from code: modeled, textured with noise and rendered in Blender by
  `scripts/blender/cast_guard.py`, in the cast bar art's black stone and gold.
  No AI picture and no third-party art.
- **Prepared:** cropped to the shield, Lanczos downscale to 128 px wide, WebP
  quality 92.
- **Status:** the look in the game is pending.

## Loading screen art (2027-01-01)

`assets/ui/loading-bar-*.webp`, the frame of every loading bar, and
`assets/ui/loading-hub-*.webp`, the picture behind the hub's loading screen.

- **Supplied** by the user on 2027-01-01; the tool that made them is not
  recorded. AI assistance does not establish exclusive rights.
- **Masters** (in the gitignored `assets/ui/source/`), SHA-256:
  - `loading-bar.png` (4096 × 1024, its own transparency)
    `265ae5aa9e6f70bf81a5791d0134bd7d59711088af99c6046af0353b6f1ee209`
  - `loading-hub.jpg` (2688 × 1512)
    `3d98c4802b71c8b4d48ee9469bac34bad7f78619df0afac8e63d56fb3dbc55d8`
- **Prepared** by `scripts/prepare_ui_art.py loading_bar loading_hub`: the
  frame cropped and its opening measured; the cross on the picture's gable
  painted over with sky; both in two sizes, WebP.
- **Status:** the look in the game is pending.

## Combat mark (2026-12-26)

`assets/ui/combat-mark.webp`: the crossed swords on a unit frame whose unit
is in combat ([ADR 0202](../../docs/decisions/0202-unit-frame-parts-and-default-layout.md)).

- **Supplied** by the user on 2026-12-26; the tool that made it is not
  recorded. AI assistance does not establish exclusive rights.
- **Master** (1024 × 1024 PNG on opaque black, in the gitignored
  `assets/ui/source/`), SHA-256: `combat-mark.png`
  `f9171280cb0edd4daaff70de62e41a0bcbbc2f5ccd214b5cb6e3eb63c401fbdc`.
- **Prepared** by `scripts/prepare_ui_art.py combat_mark`: the black ground
  made transparent; the inside of the rim drawn 1.18 times larger with its
  steel and glow brighter, so the swords show at 34 px, and the stone ring
  narrower by as much; 104 px wide.
- **Status:** in use for review.

## Rites menu icon (2026-12-26)

`assets/ui/menu/rites.webp`: the scroll and quill on the menu bar, drawn by
code (`scripts/draw_menu_icons.py`) in the style of the other menu icons,
its bronze measured from `spells.webp`; no picture was copied or traced. It
replaces an outlined one of 2026-12-21. **Status:** in use for review.

## Unit frame art: dark stone (2026-11-29)

`assets/ui/unit-frame.webp`, `assets/ui/unit-frame-bare.webp` and the
pre-shrunk sizes in `assets/ui/frame/` (`unit-frame-<width>.webp` and
`unit-frame-bare-<width>.webp`, 272 to 840 px wide, named by the portrait
frame's width): the frame every unit frame wears, with and without its
round portrait socket, replacing the gold frame below (which stays in Git
history; its masters are kept, out of Git, in `assets/ui/source/gold/`).
`web/src/features/unit-frames/unit-frame-art.css` gives where each one's
plaque, socket and bar troughs sit.

- **Generated** by the user with Google Gemini (model and plan not
  recorded), as the earlier frames were, and supplied on 2026-11-28 as two
  images (the portrait frame and the frame without it): dark grey stone with
  bevelled troughs, plaque and portrait ring, no gold or gems. Gemini output
  carries Google's invisible SynthID watermark. AI assistance does not
  establish exclusive rights.
- **Masters** (1200 × 500 and 1000 × 400 PNGs on black, each on its own
  canvas, in the gitignored `assets/ui/source/`), SHA-256:
  `unit-frame.png` `ae84fb2bab78e6ea9e45744115b907eb64a85971ae2113e822d7d27257339dbc`,
  `unit-frame-bare.png` `68c9b1882610af1d2cf2411edfcc4effd6f06a8ec09fea6dbd21d95c32a79c9b`.
- **Prepared** by `scripts/prepare_ui_art.py`: the black ground made
  transparent, with dark cracks in the frame's edge kept opaque (openings up
  to 12 px are art, not ground); the troughs, plaque and socket measured by
  hand from brightness profiles (the stone is too dark for the flood fill);
  the bare frame scaled so its troughs are as tall as the portrait frame's;
  Lanczos downscale to 840 px wide with the portrait (bare 673 px), and the
  pre-shrunk sizes each lightly sharpened (unsharp mask 0.8 px, 60%); WebP
  quality 90 with lossless alpha. The page draws, per frame, the narrowest
  size at least as wide as the frame appears in device pixels. Colours as
  painted, not remapped to the palette.
- **Status:** accepted by the user in the browser on 2026-11-29.

## Unit frame art: gold (2026-11-28, replaced 2026-11-29)

`assets/ui/unit-frame.webp` and `assets/ui/unit-frame-bare.webp`: the frame
every unit frame wears, with and without its round portrait socket (a
per-frame layout setting; player and party frames as painted, target, focus
and opponent frames mirrored in CSS), with
`web/src/features/unit-frames/unit-frame-art.css` giving where each one's
plaque, socket and bar troughs sit.

- **Generated** by the user with Google Gemini on 2026-11-28 (model and plan
  not recorded), over several rounds the same day; the ones in use are the
  last portrait frame and a matching frame without the portrait. The brief
  asked for an original horizontal frame: black textured stone with antique
  gold trim and small faceted blue gems, an empty name plaque, two empty bar
  troughs, no dragons or brown, even lighting so it can be mirrored. Earlier
  rounds (dragons around a portrait ring, painted bar fills, opaque
  background; a longer frame with a thin resource trough; an oval ring) were
  replaced. Gemini output carries Google's invisible SynthID watermark. AI
  assistance does not establish exclusive rights.
- **Masters** (1024 × 426 PNGs on opaque black, the same frame with and
  without the portrait, kept out of Git in the gitignored
  `assets/ui/source/`), SHA-256:
  `unit-frame.png` `4ca9611284b906f8227a5ca8147f24f9c7d8926952e7d14c5c86d70758c2add0`,
  `unit-frame-bare.png` `25fc6a407ad6b0eaf5754503015ad9c2c47ae6053c7a0a39542ab1a01b80cf8b`.
- **Prepared** by `scripts/prepare_ui_art.py`: the black ground made
  transparent (edges un-blended from black), each frame cropped to itself
  and its troughs, plaque and socket measured (the live bars are drawn on
  top, sized to the troughs), Lanczos downscale to 840 px wide with the
  portrait (the bare frame at the same density, 621 px), WebP quality 90 with
  lossless alpha. Colours are as generated (antique gold, near-black stone,
  blue gems), not remapped to the palette's swatches; the palette rule for
  painted textures applies before this ships.
- **Status:** in use for review; the user has not yet accepted it in the
  browser ([ADR 0052](../../docs/decisions/0052-art-scope-and-quality-bar.md)).

## Item icons: dyes and banners (2026-12-21)

`assets/icons/items/{dye-ash-grey,dye-sandstone,dye-moss,dye-rust,dye-cerulean,dye-ember,dye-teal,dye-arcane-violet,dye-gilded,banner-plain-pennant,banner-twin-spears,banner-black-stone,banner-griffin}-{128,256}.webp`:
the icons of all 13 physical items the bags hold ([ADR 0153](../../docs/decisions/0153-inventory-tabs-bags-and-character-window.md)),
listed in `assets/icons/items.json`. Each dye is the same small stoppered
glass flask in its own colour, so the nine read as one family; each banner
is its own cloth on a dark iron crossbar or pole.

- **Made with** Meshy's image-to-image, model `nano-banana-2-1` (4 credits
  an image, **52 credits** for the 13), on the user's Meshy account at the
  user's request (a budget of 120 credits), through the Meshy MCP server
  (`meshy_image_to_image`), one square (1:1) image per call, by Claude on
  2026-12-21. Image-to-image rather than text-to-image so the three style
  references could be sent, at the same price: `test/clout.jpg`,
  `test/blight.jpg` and `shared/break-free.jpg` from
  `assets/icons/source/`, as for the class icons. Meshy returns 1024 px PNG;
  each was saved as a JPEG master (quality 95).
- **Every prompt** was the spell icon brief's template (docs/ART-PRODUCTION.md,
  "Spell icons") with "inventory item icon" for "ability icon", one object
  "shown whole and not cropped", "no hands" added, and the emblem's ground:
  "Square game inventory item icon, a hand-painted stylized fantasy digital
  painting with visible painterly brushwork, like a painted action-bar
  icon. One clear object, centred, filling about three quarters of the
  square, shown whole and not cropped, with a bold readable silhouette and
  strong light-against-dark contrast so it still reads as a tiny 40 pixel
  thumbnail. Outside the object's own colour, use only cool blue-black,
  slate grey stone and iron, and the background colour named below. No
  text, no letters, no numbers, no runes, no symbols that look like
  writing, no border, no frame, no ring, no circle, no circular halo, no
  badge, no UI elements, no watermark, no characters or faces, no hands, no
  wood, no leather. An original design, not taken from any existing game.
  Subject: {subject}. Colour: {colour}. Background: a near-black cool
  blue-black night wash, filling the whole square edge to edge, darkest
  toward the corners, soft mottled brush texture, no shapes or objects in
  it. Match only the painting style, brushwork, lighting and full-bleed
  framing of the reference icons; paint the new subject above, not theirs."
  - Every dye's subject: "a small squat stoppered glass flask of dye, a
    rounded glass belly on a short neck with a dark iron stopper and a thin
    iron wire round the neck, standing upright, three quarters full of thick
    swirling liquid pigment, a bright highlight on the glass, a single drop
    of the dye running down the outside of the glass". Colours: Ash Grey
    "the pigment a pale silvery ash grey with lighter swirls, the glass lit
    brightly from above so it parts clearly from the dark ground";
    Sandstone "a warm pale sandstone ochre, light and dusty, not dark
    brown"; Moss "a deep rich moss green with lighter green swirls"; Rust
    "a deep rust orange-red with darker swirls"; Cerulean "a bright
    saturated cerulean sky blue with paler swirls"; Ember "a glowing ember
    orange, faintly lit from within like hot coals, small bright sparks in
    it"; Teal "a deep saturated teal green-blue with paler swirls"; Arcane
    Violet "a luminous arcane violet glowing softly from within, a few tiny
    bright violet motes rising from the stopper"; Gilded "liquid molten
    gold, shining and reflective, bright gold highlights, a faint golden
    shimmer" (each "the pigment ...").
  - Plain Pennant: "a plain long triangular cloth pennant hanging and
    fluttering from a short dark iron pole held diagonally, the cloth plain
    and undecorated with a few soft folds"; "plain undyed pale grey linen
    cloth lit softly from above, nothing painted on it".
  - Twin Spears Banner: "a rectangular cloth war banner hanging from a dark
    iron crossbar with a forked swallowtail lower edge, two crossed spears
    emblazoned on the cloth as a simple bold emblem"; "deep teal cloth with
    the two crossed spears in bright silver-white".
  - Black Stone Banner: "a rectangular cloth banner hanging from a dark
    iron crossbar with a pointed lower edge, a single squared block of
    black stone emblazoned on the cloth as a bold emblem, outlined in
    silver thread"; "black cloth with silver thread and a faint cold blue
    sheen, the silver outlines bright against the black".
  - Griffin Banner: "a tall rectangular cloth war banner hanging from a
    dark iron crossbar with a tattered swallowtail lower edge, a rearing
    griffin emblazoned on the cloth as a bold heraldic silhouette, wings
    raised"; "deep royal violet cloth with the griffin embroidered in
    bright shining gold thread, gold tassels at the crossbar ends".
- **Remade:** none; all 13 are first takes. Meshy refused none.
- **Meshy task ids** (image-to-image):
  `dye-moss` `01a2981f-63dc-7499-ac3c-af7aa11d06cc`,
  `dye-ash-grey` `01a2981f-e703-7148-822d-f52813effb02`,
  `dye-sandstone` `01a2981f-f95c-726f-a8e7-37b52ab88ed6`,
  `dye-rust` `01a29820-0b81-7490-973c-41cc3f03efb9`,
  `dye-cerulean` `01a29820-1e12-7759-80ea-92d244c0bdce`,
  `dye-ember` `01a29820-309f-716e-8c98-8471aaca58a4`,
  `dye-teal` `01a29820-42f2-7476-926a-81e980f1e401`,
  `dye-arcane-violet` `01a29820-55e9-725e-9629-454f3eadef89`,
  `dye-gilded` `01a29820-68b2-76cf-a148-d106638a93a7`,
  `banner-plain-pennant` `01a29820-79d8-72fe-b801-84dfdd5d33a9`,
  `banner-twin-spears` `01a29820-8b7c-74f7-b618-1bafbca71746`,
  `banner-black-stone` `01a29820-9d3c-772d-912b-e68c44f6c35a`,
  `banner-griffin` `01a29820-ae97-71d7-9c09-5da61964287d`.
- Claude looked at each master against the icon brief's rejection
  checklist and on a 256 px and a 40 px contact sheet: no text, frame,
  ring or face; the Plain Pennant came out a square flag rather than a
  triangle, and the Black Stone Banner's stone block reads as a framed
  square, both kept. `nano-banana` models are Google's Gemini image models,
  so the output probably carries Google's invisible SynthID watermark (not
  checked). AI assistance does not establish exclusive rights.
- **Masters** (gitignored), SHA-256, under `assets/icons/source/items/`,
  all 1024² JPEG:
  `banner-black-stone.jpg` `607e86bc484ef5e1351f2795702ea8810671440b580e3e9a6aa3b55ded360ae3`,
  `banner-griffin.jpg` `a6c270cf06ff80d09231fc86dcc2a4b369c626b3e4422038dafd6c07109f1263`,
  `banner-plain-pennant.jpg` `46a52662371ff365e55431db784b7893b7f32a4fb77a4a1d87305ab4ac6dbb94`,
  `banner-twin-spears.jpg` `51b9035d83afe67a7c286975723a3e0ad22c28368755c852ba8ab4a42953a77a`,
  `dye-arcane-violet.jpg` `ef8f730a22a6192862784e0116d1ff63bc12b7bc826b9ea3756300bcbf745e06`,
  `dye-ash-grey.jpg` `c2e74112413b9557a4abbf07a38a8be2be44cc597d908bac72b0a19e3772f09a`,
  `dye-cerulean.jpg` `27547d9a1748815bb3618065f6e2399e828c80c1603ccdc40c98e68cd1444493`,
  `dye-ember.jpg` `5b055dfa58f9fa6101e7f31ff96644a2c5abb2b6cef495f8e5517983ed873d0b`,
  `dye-gilded.jpg` `d205e467ad0cc4d19d4649672badccfa7cca2d7e8693e54c9f0dd3497620d2b3`,
  `dye-moss.jpg` `39a1219f6b80b4d8c3973a8ad7fadbf824cc48cf6dd11e6afdb868450fe525db`,
  `dye-rust.jpg` `21c6b4c95eb3a574225d9b4cbab6875a5bc04a37a2bc07df1dce4c674007b84f`,
  `dye-sandstone.jpg` `632f5a7f42553bddc39294dfa6715933095867770748d37eb6ff31e7d1726fe0`,
  `dye-teal.jpg` `ab790acf3f15e4a97d9aab340f7eca1ded6a373daa6574cbd431ef0a26ba51e3`.
- **Prepared** by `scripts/prepare_icons.py --manifest assets/icons/items.json
  --out assets/icons/items` (the spell icons' script, full-bleed framing,
  black lifted to `night-1`): 128 and 256 px WebP, 196 KB for all 26.
- **Status:** shown in the bags and the Collection tab, pending the user's
  look (docs/UI-REVIEW.md).
