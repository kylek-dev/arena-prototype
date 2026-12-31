# Asset provenance: armor

## The Gladiator's starting set (2026-12-27, on trial)

`gear/gladiator/meshy-human-female/*.glb` and `gear/gladiator/meshy-human-male/*.glb`: nine pieces of armor, a file a slot
and body; `gear/gladiator/textures/*.jpg`: their textures, shared by the bodies
([ADR 0208](../../docs/decisions/0208-shoulder-guards-follow-the-arm.md)). Made from code by this project: shapes, dense
models, bakes and paint all come from `scripts/gear` (`gladiator/`, `pitwarden/`, `smithkit.py`, `bake.py`, `paint.py`,
`export.py`). No generated mesh or picture is in the files. The shirt, pants and gloves are laid over the kits' own skin.

- **Reference only:** the designs were drawn with Meshy text to image (nano-banana-pro) on the user's account and chosen
  by the user on 2026-12-27. `form.json` holds lines traced by hand from the large shoulder guard's picture; the pictures
  stay outside Git (`~/pitborn-art/gear`).
- **Not used:** a Meshy image-to-3D model of the same picture (meshy-7.1, 4K texture, 30 credits), made only to
  compare the two ways of working.

## The Nightblade's starting set, Hushed Hide (2026-12-27, on trial)

`gear/nightblade/meshy-human-female/*.glb`: nine pieces of armor, a file a slot, for the human female only;
`gear/nightblade/textures/*.jpg`: their textures ([ADR 0208](../../docs/decisions/0208-shoulder-guards-follow-the-arm.md)).
Made from code by this project: shapes, dense models, bakes and paint all come from `scripts/gear` (`nightblade/`,
`smithkit.py`, `bodywrap.py`, `bake.py`, `paint.py`, `export.py`). No generated mesh or picture is in the files; no Meshy
credits were spent on the models. The shirt, jacket, pants, boots and gloves are laid over the kit's own skin.

- **Reference only:** the design's picture (`~/pitborn-art/gear/nightblade-set/set-1-final-mask.png`) stays outside Git.
  Lines and widths were read off it by hand.

## The Sunwarden's starting set, Ashen Penitent (2026-12-28, on trial)

`gear/sunwarden/meshy-human-female/*.glb` and `gear/sunwarden/meshy-human-male/*.glb`: nine pieces of armor, a file a
slot and body; `gear/sunwarden/textures/*.jpg`: their textures, shared by the bodies
([ADR 0218](../../docs/decisions/0218-mail-a-brow-band-and-the-hammer.md)). Made from code by this
project: shapes, dense models, mail rings, bakes and paint all come from `scripts/gear` (`sunwarden/`, `nightblade/`,
`smithkit.py`, `bodywrap.py`, `bake.py`, `paint.py`, `export.py`). No generated mesh or picture is in the files; no Meshy
credits were spent on the models.

- **Reference only:** the design's picture (`~/pitborn-art/gear/sunwarden-set/set-3.png`) stays outside Git. Lines and
  widths were read off it by hand and by measuring.
- **The head piece's picture**, `helm-a.png` beside it, also outside Git: one of four made from `set-3.png` with Meshy
  image to image (nano-banana-pro, 9 credits each, 36 in all; this one is task 01a2c008-cce7-77ee-a28b-2283b43a480b) on
  the user's account and picked by the user on 2026-12-28. The band itself is made from code (`sunwarden/brow.py`).

## The Necromancer's starting set, Gravekeeper (2026-12-31, accepted from pictures)

`gear/necromancer/<kit>/*.glb`: nine pieces of armor, a file a slot and body; `gear/necromancer/textures/*.jpg`: their
textures, shared by the bodies ([ADR 0228](../../docs/decisions/0228-a-long-coat-hangs-in-a-net.md)). Made from code by this
project: shapes, dense models, bakes and paint all come from `scripts/gear` (`necromancer/`, `sunwarden/`, `nightblade/`,
`smithkit.py`, `bodywrap.py`, `bake.py`, `paint.py`, `export.py`). No generated mesh or picture is in the files; no Meshy
credits were spent on the models.

- **Reference only:** the design's picture (`~/pitborn-art/gear/necromancer-set/set-4.png`) stays outside Git. Lines, widths
  and colors were read off it by hand and by measuring.

- **The head pieces of this set and the Sunwarden's** also tell the game which hair is thin enough to lie under the band
  (`scripts/gear/retell.py`), measured on this project's own hairstyles. No outside source.

## The Tidesinger's starting set, Tidewarden (2026-12-31, approved)

`gear/tidesinger/meshy-human-female/*.glb` and `gear/tidesinger/meshy-human-male/*.glb`: nine pieces of armor, a file a
slot and body; `gear/tidesinger/textures/*.jpg`: their textures, shared by the bodies
([ADR 0227](../../docs/decisions/0227-plates-that-turn-about-their-own-place.md)). Made from code by this
project: shapes, dense models, mail rings, bakes and paint all come from `scripts/gear` (`tidesinger/`, `sunwarden/`,
`smithkit.py`, `bodywrap.py`, `bake.py`, `paint.py`, `export.py`). No generated mesh or picture is in the files; no
credits were spent on the models.

- **Reference only:** the design's picture (`~/pitborn-art/gear/tidesinger-set/set-4.png`) stays outside Git. Lines,
  widths and colors were read off it by measuring.

## Gloves taken along with mended hands (2026-12-31)

The `hands.glb` of all four sets on `meshy-human-female`, and the Gladiator's on `meshy-human-male`, were fitted again
finger by finger with `scripts/gear/on_hands.py` ([ADR 0228](../../docs/decisions/0228-a-long-coat-hangs-in-a-net.md)):
hers because her fingers were mended, his because his glove's fingers did not stand on his. Shape only, from the
project's own gloves and the kits' own skin; no new source, textures unchanged. The user's look at it is awaited.

## Pictures of the pieces

`icons/armor/*-256.webp`: the pictures of these pieces at the mirror, rendered from the GLB files above in Blender
(`scripts/gear/icons.py`, `scripts/gear/pack_icons.py`). No other source, no generation, no credits.
