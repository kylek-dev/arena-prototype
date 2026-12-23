# ADR 0181: Regular colours, a brow colour and a muscle slider

Date: 2026-12-22. Status: accepted for local integration at the user's request; its look in the game is pending the user's review. Amends the colours of [ADR 0040](0040-character-customization-kits.md) and [ADR 0053](0053-finished-character-kits.md).

## Context

The user asked for a muscle slider for the human female, for "more normal/regular colors" of hair, eyes and skin, and for eyebrows with a colour of their own.

The skin swatches had a chroma of 33 to 41 (CIE Lab) from Porcelain to Bronze, where skin has about 15 to 28: everybody was some shade of orange. Hair had crimson, violet, azure and emerald beside a very red auburn and an orange ginger. The eyes borrowed swatches of stone, gold and foliage. The brows always wore the hair's colour.

## Decision

- **Swatches.** The palette's `skin` and `hair` families are new and there is an `eye` family: 9 skin tones from fair to deep; 17 hair colours (black and browns, reds, blondes, greys to white); 8 eye colours (browns, amber brown, hazel, green, blues, grey). All but the three oldest skins were chosen in CIE LCh, for even steps.
- **The user's choice of skin (2026-12-22, after seeing the first set).** The user liked the old Porcelain, Fair and Natural better than the new ones and did not like Olive and Honey. The three have their old swatches and old tints again, made with the old division and rounding. Olive and Honey are gone, and so is Ivory, which was yellowish too. Tan became slightly lighter and warmer, to soften the step from Natural. Bronze to Ebony stay as first made here.
- **What the swatch shows is what the body shows.** `hairAtlas` and `irisAtlas` are now the averages measured on the kits' surfaces (0.80 and 0.59; they said 0.78 and 0.53, which made eyes lighter than their swatches). The division by the atlas is done in linear light, as the engine multiplies. Averages on the female's body are within 1 (hair, eyes) and 2.1 (skin) of the swatch in Lab distance. The pixie's texture is lighter than the other styles' (0.89) and comes out lighter.
- **Saved ids.** A saved look is not rewritten. Every former id is either still offered, with its new colour, or has an alias to the nearest one, resolved when it is drawn and in the customizer: crimson to auburn, violet to dark grey, azure and emerald to grey; violet eyes to blue; olive skin to tan. Honey and ivory, which were never released, go to natural.
- **The undead keep theirs.** Their hair uses the old shades, kept as the palette's `grave` family, with the old atlas and rounding, and their brows stay in their hair colour. A shade chosen on one ancestry shows as the other's nearest. `make_undead.py` keeps it so when the undead are built again from the human kits.
- **Brows** have a tint of their own (`"tint": "brows"` in the human kits) and `browColor` in the look. As the beard, they follow the hair until they are given a colour. A look without the field has brows in its hair colour. They use the hair's multiplier, so the same id gives brows about a tenth darker than the hair, as before.
- **Muscle** is a whole number from 0 to 100 (`muscle` in the look), 0 being the body as built. A kit offers it with `"build": {"label", "nodes": {node: target}}` in its kit.json; without that there is no slider. The page sends the engine one weight for one target of each node (`shapes`, beside the `morphs` lists). The engine writes only that target: the face presets and the ear fold before it and the expression ([ADR 0143](0143-the-accepted-stances-and-a-face-that-moves.md)) keep theirs. A node without the target is left alone.
- **On the wire** (protocol 58): `WireAppearance.brow_color` and `WireAppearance.muscle`. The server refuses a muscle over 100 and an id that is not an identifier, and relays both to everyone, as the rest of the look. Looks are saved only in the browser (`arena.appearance.v1`, still version 1); no database holds them.
- **No rule reads any of it.** Hit boxes and reach do not change with muscle.

## Consequences

- Hair, eyes and the skins from Tan to Ebony change a little for everybody who has them, since the ids stayed and the colours moved. A saved olive skin becomes tan.
- The page and the world server must be updated together, as with every protocol change.
- The slider appears when a kit with the `Muscle` morph target and its `build` entry is installed.

## Checked by

- Rust: the pinned wire frame, refusal of bad values, the relay to other seats and hub players; the morph on a head with presets, fold and expression, on a node of two primitives and on nodes without the target.
- Web: migration of saved looks, every former colour id, the undead's tints against the values of before, the slider and pickers.
- `scripts/character_kits.py`: morph targets and `build` reach the browser's files unchanged.
- Pictures computed from the kits' textures and small Blender renders, old beside new. Not yet seen in a browser.
