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
([ADR 0218](../../docs/decisions/0218-mail-is-painted-and-the-hammer-hangs-straighter.md)). Made from code by this
project: shapes, dense models, mail rings, bakes and paint all come from `scripts/gear` (`sunwarden/`, `nightblade/`,
`smithkit.py`, `bodywrap.py`, `bake.py`, `paint.py`, `export.py`). No generated mesh or picture is in the files; no Meshy
credits were spent on the models.

- **Reference only:** the design's picture (`~/pitborn-art/gear/sunwarden-set/set-3.png`) stays outside Git. Lines and
  widths were read off it by hand and by measuring.

## Pictures of the pieces

`icons/armor/*-256.webp`: the pictures of these pieces at the mirror, rendered from the GLB files above in Blender
(`scripts/gear/icons.py`, `scripts/gear/pack_icons.py`). No other source, no generation, no credits.
