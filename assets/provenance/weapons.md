# Asset provenance: weapons

## Gladiator greatsword (2026-11-25)

`assets/weapons/gladiator-greatsword/gladiator-greatsword.glb`: the two-handed
sword of the Gladiator slice, held in the finished kit's right-hand socket.

- **Generated** with Meshy (Pro plan) on 2026-11-25 from a concept by the user's
  brief: a `nano-banana-2` text-to-image concept (task
  `01a2114c-5466-7686-b57c-83a640130a48`), then Meshy 7.1 image to 3D with the
  meshy-7 texture at 4K (task `01a2114f-39fe-758f-b5c6-4a0f35adc52b`), 36
  credits. Same licence terms as the kit (Meshy paid-plan output; confirm the
  terms before shipping).
- **Finished** offline by `scripts/finished_kit/weapon.py` (scaled to 1.35 m,
  blade and grip thinned to game proportions, placed in the grip socket's
  frame), `hair_low.py --by-normal` (5,000 triangles, new UVs, normal map baked
  from the dense model), `hair_tex.py --colour` and `weapon_build.py` (JPEG
  textures, 0.67 MB).
- **Tools:** Blender 5.3 and Python. Anthropic Claude (Claude Code) wrote the
  pipeline and this entry. AI assistance does not establish exclusive rights.
- **Glow part marked** on 2026-12-21 (ADR 0150, amended) by
  `scripts/weapons/mark_glow.py` in headless Blender 5.3: the whole blade, from
  the crossguard's top to the tip (1,369 of the 5,000 triangles), split off as
  the root's child node `Glow` with the same material. No face copied or moved;
  the textures are the same bytes; normals within 0.0015 of before (Blender's
  glTF round trip). Anthropic Claude Opus 5.5 (Claude Code) did the marking.
- **Marked again** on 2026-12-26 (ADR 0200): a few triangles of the blade's foot
  left with the guard are in the `Glow` part (1,460 of the 5,000). Nothing copied
  or moved. Anthropic Claude Opus 5.6 (Claude Code) did the marking.

The user reviewed it in the browser, held and sheathed, and accepted it on
2026-11-25.

## Moonlit Voidblade (2026-12-18)

`assets/weapons/moonlit-voidblade/moonlit-voidblade.glb`: the Nightblade's
curved dagger, held as a pair (the same model in both hands' sockets).

- **Generated** with Meshy by the user on 2026-12-18 and supplied as a textured
  Blender file (414,594 triangles, 4K base colour and normal map). The prompt
  and task id are not recorded here. Same licence terms as the greatsword
  (Meshy paid-plan output; confirm the terms before shipping).
- **Reduced** to 5,000 triangles in Blender 5.3: the small relief of the grip
  and guard was smoothed on a guide copy before the collapse, so the triangles
  went to the outline; new UVs (xatlas); base colour and normal map baked from
  the supplied model with the EL4CTEO `blender-texture-baking` skill (MIT) at
  2K, halved to 1K. The mean distance to the supplied surface was under 0.1% of
  its length. Generated roughness and metallic maps are not used in the game.
- **Placed** by `scripts/finished_kit/weapon_place.py` (`--length 0.57 --grip
  0.145,0.335 --grip-width 0.76`): scaled to 0.57 m, the grip thinned to what a
  fist closes around, in the grip socket's frame, JPEG textures, 0.90 MB.
- **Tools:** Blender 5.3 and Python. Anthropic Claude Opus 5.5 (Claude Code) did
  the reduction, wrote the placing script and this entry. AI assistance does not
  establish exclusive rights.
- **Glow part marked** on 2026-12-21 (ADR 0150, amended) by
  `scripts/weapons/mark_glow.py` in headless Blender 5.3: the whole curved blade,
  from the guard's hub to the tip, its crescent base between the guard's horns
  included and the horns left out (690 of the 5,000 triangles), split off as the
  root's child node `Glow` with the same material. No face copied or moved; the
  textures are the same bytes; normals within 0.0003 of before. Anthropic Claude
  Opus 5.5 (Claude Code) did the marking.
- **Marked again** on 2026-12-26 (ADR 0200): the blade's foot, which showed as a
  ragged strip of steel under an infusion, is in the `Glow` part down to the
  crease where it meets the guard (742 of the 5,000 triangles). Nothing copied or
  moved. Anthropic Claude Opus 5.6 (Claude Code) did the marking.

The user accepted the reduced model beside the original on 2026-12-18, and the
same day in the game, asking only that the sheathed pair sit closer to the back.

## Sunwarden Hammer (2026-12-27)

`assets/weapons/sunwarden-hammer/sunwarden-hammer.glb`: the Sunwarden's
two-handed hammer, held in the right hand's socket.

`assets/textures/infusions/carved-sunwarden-hammer.png`: the map of its
carving that infusions are set into (depth, distance from the emblem, distance
from the nearest crack), baked by `scripts/weapons/carve_map.py` from the same
two models; the cracks are drawn by that script. No other source.

- **Generated** with Meshy's web agent by the user on 2026-12-27 (Ultra plan,
  agent credits) from a concept picture made with Meshy's `nano-banana-pro`
  (task `01a2b6b7-6110-76a1-a967-764ee4e69774`): 477,234 triangles, 4K colour,
  metal, roughness and normal maps. The web agent's task id is not recorded.
  Same licence terms as the greatsword (Meshy paid-plan output; confirm the
  terms before shipping).
- **Built** by `scripts/weapons/build_sunwarden_hammer.py` in headless Blender
  5.3: the 9 degree lean taken out, scaled to 1.12 m, the haft thinned by a
  quarter, the cloth strip turned to hang down the haft, about 5,300 triangles
  with new UVs, colour and normals baked at 2K and halved to 1K. The metal and
  roughness maps are not used in the game. The head is a piece of its own and
  is the `Glow` part (ADR 0150).
- **Tools:** Blender 5.3 and Python. Anthropic Claude Opus 5.6 (Claude Code)
  wrote the script and this entry. AI assistance does not establish exclusive
  rights.

## Class weapons (2026-12-27)

`assets/weapons/<id>/<id>.glb`, held in the right hand's socket:

| Id | Raw model (`Meshy_AI_..._20261227_image-to-3d-texture.glb`) | Concept picture |
|---|---|---|
| `necromancer-scythe` | `Necromancer_Scythe`, 360,108 triangles | `6-necromancer-scythe.png` |
| `tidesinger-bell-staff` | `Tidesinger_Bell_Staff`, 405,662 | `2-tidesinger-bell-staff.png` |
| `wildkeeper-crook` | `Wildkeeper_Crook`, 441,252 | `3-wildkeeper-crook.png` |
| `plaguedoctor-vial-cane` | `Plague_Doctor_Cane`, 290,716 | `4-plaguedoctor-vial-cane.png` |
| `bloodbinder-needle` | `Bloodbinder_Needle`, 261,612 | `5-bloodbinder-needle.png` |
| `riftcaller-split-staff` | `Riftcaller_Split_Staff`, 185,728 | `7-riftcaller-split-staff.png` |

- **Generated** with Meshy's web agent by the user on 2026-12-27 (Ultra plan,
  agent credits) from the approved concept pictures, with 4K colour and normal
  maps and a 2K metal and roughness map. The task ids of the models and of the
  concept pictures are not recorded here. Same licence terms as the greatsword
  (Meshy paid-plan output; confirm the terms before shipping). Raw models are
  kept outside the repository.
- **Built** by `scripts/weapons/build_class_weapons.py` (one function each, on
  the shared steps of `weapon_parts.py`) in headless Blender 5.3: set in the
  hand socket's frame, shafts as thick beside their heads as in the concepts and
  drawn in to about 52 mm where the hand holds them, about 5,000 triangles with
  new UVs, colour and normals baked at 2K and halved to 1K. The metal and
  roughness maps are not used. Changed against the raw model: the scythe's and
  the split staff's blades are thinned and made anew from their outlines, and
  the scythe's cloth hangs down the haft; the bell hangs from the crown of the
  hook, and the hook's bare belt has its neighbour's wood; the needle's loose loop of cord is made anew, short
  and stiff and with two knots, on the side away from the hand, and its eye made
  whole from one clean quarter; the crook's wrap keeps its full relief, and tufts
  of moss are raised on its wood, and its curl is drawn together to 68 % (56 cm wide
  before, 39 cm now, the staff 160 cm and now 143 cm long), its wood there to 76 %; the cane's
  vial is a quarter narrower, for the concept's proportion.
- **Glow parts** (ADR 0150): scythe blade; hook and bell; the crook's curl; vial
  and cage; the needle's blade; both split blades.
- **Carving maps** (ADR 0209) `assets/textures/infusions/carved-<id>.png` for the
  three thick ones, by `scripts/weapons/carve_map.py -- WORK.blend HIGH Glow ID`:
  - bell staff, from the bell's mouth band: HIGH `"high+high Glow"`,
    `--seat about=y,0,0.136,0.085 y=0.345,0.386 floor=1 jag=0.010 whole=1.47`,
    LOW `tidesinger-bell-staff+Glow`: a map of the whole staff
  - crook, from the inside of the curl: HIGH `high`,
    `--seat about=x,0.636,-0.0054,0.116 floor=1 jag=0.012 whole=1.15`,
    LOW `wildkeeper-crook+Glow`: a map of the whole staff
  - cane, from the glass: HIGH `high`,
    `--seat about=y,0,0,0.0536 y=0.100,0.296 floor=1`
- **Tools:** Blender 5.3 and Python. Anthropic Claude Opus 5.6 (Claude Code)
  wrote the scripts and this entry. AI assistance does not establish exclusive
  rights.

## Removed test weapons (2026-12-24)

`assets/Aetherthorn.glb` (a crystal staff) and `assets/Verdant Eclipse.glb` (a glaive), the user's own Blender models of 2026-11-07, made with OpenAI GPT-6.1 Sol assistance and published under the repository's MIT terms, were test weapons worn on the back. They left the game and the repository at the user's request ([ADR 0192](../../docs/decisions/0192-one-home-for-each-thing.md)); the Git history keeps the files and their full provenance.

## Crossed back blades (2026-11-07)

`crates/arena-client/src/weapons.rs`: original code-generated weapon geometry and materials, created with OpenAI GPT-6.1 Sol coding assistance. The first iteration was a pair of dark-metal, purple-edged swept swords; the user gave positive visual feedback. The current iteration is a pair of center-gripped, double-ended storm glaives, with opposing hooked blades, green emissive edges, additive halo ribbons, cached animated electrical arcs, and green light spill.

Prompt/reference provenance: the user requested an X on the player's back, then supplied two game screenshots to communicate center grips, blades at both ends, a crossed mounting arrangement and electric green glow. The subsequent refinement narrows and sharpens the blades and places both glaives flush in one intersecting back plane, per user feedback. Only those broad features informed the new original procedural silhouette; no screenshot pixels, textures, meshes, ornaments, insignia or other game asset data are included. No asset-generation service was used. Geometry, materials and effects are authored in Rust. Licensed under the repository MIT license; no additional attribution requirements for this original code. Human rendered review of the thinner, flush-mounted refinement is pending.

Latest glaive refinement (2026-11-07), at the user's request: widen the broad blade faces without thickening the edge-on profile or widening the green cutting-edge bands. The authored maximum face width increases from 0.21 m to 0.35 m; the thin depth, length, sharp tips and intersecting back mounts are preserved. Halo and electrical paths follow the new outline. Same original Rust geometry, coding-assistance provenance and MIT terms as above; no new external references or assets. Human rendered review is pending.

Crescent/angular follow-up (2026-11-07): the user requested a crescent cutout and additional sharp edges/turns rather than one continuous curve. Original authored profile corners now form an open inner recess and three angular outer teeth per blade end. Mesh faces and decorative traces follow the concave outline. Same coding assistance and MIT terms as above; no additional external imagery, geometry or generation service. Human rendered review is pending.
