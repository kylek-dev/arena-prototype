# ADR 0186: Light on characters in the shade

Date: 2026-12-23. Status: proposed; built, the user's look in the game is pending. Adds to [ADR 0065](0065-shadows-and-sky-light.md) and [ADR 0069](0069-lighting-pass-and-graphics-quality.md); neither the zones' light nor the grade changes.

## Context

The user, after the regular colours of [ADR 0181](0181-regular-colours-brow-colour-and-muscle.md): "Colors are fine but the darkest dark is too dark when not facing the sun. Do character models need their own light? is that a thing AAA games normally do? or is that just a problem with our zones?"

**Short answer.** Mostly neither: our final colour grade cut the darkest tones to pure black. The zones' light is even and fine for walls and ground, but the hub is shown darker than the arena, so there dark skin, black hair and dark cloth fell under the cut. And yes, big games commonly do give characters light of their own: light probes that carry the surroundings' ambient light to moving things, and on top of them fill or rim light that only characters get, so they stay readable. (General knowledge, no source checked.) We now do a small version of the second.

## What was measured

Light on an upright white surface, after exposure (1 is what the exposure calls white), from the engine's own formulas (Bevy 0.20.1) and `assets/lighting.json`:

| zone | facing the sun | back to the sun, or in cast shadow |
|---|---|---|
| hub (EV 10), WebGL2 | 0.82 | 0.26 |
| hub, WebGPU | 0.82 | 0.26 to 0.30 |
| arena (EV 8.5), WebGL2 | 2.32 | 0.74 |
| arena, WebGPU | 2.32 | 0.74 to 0.86 |

- **What reaches a surface turned from the sun**: the flat ambient term and the sky's environment map, in both builds and at every graphics quality; and in WebGPU the fill light, which adds up to 0.04 in the hub and 0.12 in the arena on the side away from the sun. Cast shadow takes only the sun away, so it is no darker than the side turned from the sun. Shadow quality changes none of it. Ambient occlusion only touches models with a baked map.
- **The zones** differ by their exposure alone: the hub shows everything 2.8 times darker, chosen in ADR 0065 for its pale stone. There is one arena map, the colosseum.
- **The cut.** The preset's contrast of 1.03 turns about 0.5 in linear light, so it takes 0.0146 from every tone and what is below becomes 0. Skin gives back 2 to 4 % of the light at Ebony: in the hub's shade that is under the cut for green and blue, and nearly so for red.

The same formulas give, on screen (sRGB of 255, matte surface, hub, in shadow, WebGL2): Ebony 0/0/0, black hair 0/0/0, dark cloth 0/0/0, Bronze 62/31/2, Porcelain 113/70/46, pale floor 78/68/55. In the arena: 28/1/0, 0/0/0, 6/4/11, 111/71/40, 169/120/90 and 131/118/102. Real surfaces also have a faint sheen from the sky, so stills read a little higher (below).

So the fault lies in the grade meeting very dark colours, worst in the hub. Walls and ground never go near it, except in their darkest cracks, where the cut is part of the approved look.

## Decision

- **The grade stays.** Taking the contrast off the dark tones for the whole picture was built and looked at: it laid a grey veil over the hub's timber and stone, since every surface has that faint sheen. So did a higher ambient term in principle: it would flatten everything to help the few darkest colours.
- **Characters get a lift where little light reaches them**, in their own material's shading (`character_light.wesl`). It reads how much light the point has, from what it sends back over what its colour can. Where that is low it adds:
  - more of the same light on the point's **own colour** (`characterLift`), more on what faces up and towards the viewer, so hue stays, and so does the form;
  - a faint **rim** on edges that face up (`characterRim`);
  - a share of what the grade cuts (`characterBlacks`), always less than the cut, so black itself stays black.

  All three fade out with light and are gone at `characterLiftUntil`, 0.8: under the hub's full sun.
- **Data.** The four numbers are in `assets/lighting.json` (1.2, 0.8, 0.5, 0.65) and the last four values of the lighting callback, with ranges in `web/src/domain/lighting.ts`. The lighting window itself was removed after a playtest, so there is no slider on screen; natively `ARENA_LIGHTING=31=0,33=0,34=0` turns it all off. The lift is held at 1.2: above that a point with more light could be drawn darker than one with less.
- **Only characters.** Bevy's lights cannot be kept to some meshes. Every `StandardMaterial` worn under a fighter's body (skin, hair, clothes, gear, weapons in hand) is marked with lighting pass id 2 and carries the numbers in its attenuation colour. Both fields are already in the material's uniform in both builds, and nothing opaque uses them. Bevy's fragment shader (`pbr.wesl`) gets one branch for that id when it loads. Scenery, training dummies, ground marks and effects keep id 1 and their old shading.
- **Weapons and gear are lifted too**, or they would look cut out against the body. Bright steel already sends back enough light that it hardly changes. Glowing parts count as lit and get nothing; infusions have a material of their own.
- **Shadows on purpose stay dark.** The Veil and Umbral Double are drawn in `shade.rs`'s own material, with the body itself not drawn, so nothing lifts them.
- **Cost:** a few dozen operations a pixel on characters and one comparison elsewhere. No light, pass, draw, texture, material type or pipeline is added.

## Consequences

- The undead's textures and colours are untouched, but they stand in the same light and are lifted in shade like everybody.
- The shader is changed by its text at load. It is tied to the pinned Bevy version: if the line it looks for is gone after an upgrade, an error is logged and characters are drawn as before.
- Glass worn on a character could not use its attenuation colour. There is none.
- The arena changes very little, since its shade was already near where the lift ends. If dark skin should be clearer there too, raise `characterLiftUntil`; the hub's sunny sides then change as well.
- Stills can show chosen looks (`ARENA_LOOKS=<roster file>`) and stand the first two fighters anywhere (`ARENA_STAND=x,z,degrees`).

## Checked by

- **Stills of the client** (native, on the graphics card through OpenGL), the darkest, a middle and the palest skin, black hair, a woman and a man, in the hub and the arena. Her shin, sRGB of 255, before and after:

  | | Ebony | Bronze | Porcelain |
  |---|---|---|---|
  | hub, back to the sun | 14/3/2 → 33/20/14 | 68/39/17 → 91/59/36 | 117/73/50 → 144/98/71 |
  | hub, in shadow | 12/0/0 → 32/19/13 | 67/38/17 → 91/59/36 | 116/73/49 → 144/97/70 |
  | hub, facing the sun | 40/22/11 → 47/29/19 | 107/68/38 → 114/74/43 | 163/111/76 → 169/117/81 |
  | arena, back to the sun | 51/37/32 → 53/39/33 | 118/81/56, same | 173/125/96, same |
  | arena, facing the sun | 81/60/49, same | 162/117/80, same | 215/173/136, same |

  The hub's sunny side gains 5 to 8 of 255 there, because an upright surface in the hub's sun lies just at the end of the lift. Her black shirt in the hub's shade goes from 0/0/0 to 4/4/5.
- **Only characters change:** between two stills with the same numbers 3 pixels differ outside the bodies and their shadows (the idle movement is not in the same place), and between before and after 2.
- With shadows and anti-aliasing off (`ARENA_GRAPHICS=0=1,3=0`) the lift works alike.
- **Tests:** more light is never drawn darker, also at the most the page may ask; the lift is gone at its end; Ebony in the hub's shade keeps red over green over blue and black stays black; only materials under a fighter's body are marked, also a weapon that comes later, and they follow new numbers; a shader without the line looked for is refused; the page's numbers and order are the preset's.
- **Browser:** both builds (WebGL2 and WebGPU) were started once in headless Chrome on the graphics card, without a server: the practice arena and its fighter are drawn and no shader error is logged. The hub, where the lift matters most, was not seen in a browser.
- **Not seen:** the character creator itself (a close-up still of the face stands in for it), the undead, stealth, death and infusions with the lift, and any measured cost. That the Veil and Umbral Double are not lifted is read from the code.

## Amendment 2026-12-27: bare metal

Status: proposed; built and looked at in stills, the user's look in the game is pending.

The Gladiator's armor ([ADR 0208](0208-shoulder-guards-follow-the-arm.md)) is the first thing worn whose texture says "metal" anywhere. Its dark steel came out pale and flat in the game: a middle tone of 76 to 88 (of 255) in the Colosseum and 78 to 82 in the Drowned Cathedral, against 65 in the approved picture. Texture channels, color space and compression were right. Two lights were the cause, and both take metal for something it is not:

- the **lift** above, which reads dark steel as skin in the shade;
- the zones' **flat ambient light**, which metal mirrors as an even gray room, over the sky map that already says what it mirrors.

So `character_light.wesl` now leaves the lift off to the degree a point is metal, and takes 55 % of the flat ambient light back from it. The rest stands for walls and people near by, which the sky map does not hold; without it bronze went black in the Cathedral. Steel now has a middle tone of 61 (shade) to 78 (sun) in the Colosseum, 44 to 66 in the hub and 47 in the Cathedral, with its dents and stains to be seen again.

What is not metal gets exactly what it got: skin, hair, cloth, leather and all weapons in hand (their materials have no metal). A bare fighter with greatsword in the Colosseum's sun and with their back to it: 0 pixels differ between before and after. Infusions have shaders of their own and are untouched.
