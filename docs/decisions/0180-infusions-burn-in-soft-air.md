# ADR 0180: Infusions burn in a soft light, not in a bubble

Date: 2026-12-22, amended 2026-12-23. Status: built at the user's request; the look awaits their judgement in the game. Replaces how the shell, the halo, the trails and the shed particles of [ADR 0150](0150-weapon-glows.md) look. What an infusion is, who owns it, the marked `Glow` part, the sixteen names and ids, the light, studs, orbs and strikes all stay.

## Context

The user's words: "improve the VFX of the infusions, some of them look wrong". The original looks had a milky sheet over the blade, a swollen outline, blurry smoke, pale flat colour, mist falling over the legs, and round it all a plastic bubble.

The first answer (never merged) cleared the metal, lit only the edges and shrank the halo to 1 to 4 cm. The user refused it:

> overall they look less vibrant and smaller, my problem wasn't the size of them and them being outside the blade, my problem was the bubble effect surrounding the blade shape, and it didn't blend in with the environment

So size and vividness were right; the shape was wrong. The bubble was the halo itself: the blade's own mesh drawn again, pushed out along its normals. Any such copy repeats the outline, however soft its edge.

## Decision

- **The light in the air knows nothing of the blade's outline.** One quad a weapon, turned to the camera in the vertex shader, lies along the part's line from guard to tip. Five large soft round lobes, each its own size and strength, sway along it, with a smaller hot spot in each. Every lobe ends inside the quad at exactly 0, so the quad has no edge from any side; seen along the blade it is a round light. It reaches 0.17 to 0.3 m from a dagger's line (`halo_width`; the registry allows 0.08 to 0.3, since a narrower one is a rim again) and further on a longer blade, by the square root of its length.
- **It lies 3 cm behind the blade.** The steel stands crisp before it, a leg or arm nearer than the blade hides it, and it does not wash over the body. It has no depth fade: that needs a depth texture the WebGL2 build would have to pay for.
- **The blade burns.** The shell stays on the steel and is the glow's saturated colour (`veil`, 0.5 to 0.9), shaded by the steel's own normals so bevels and ridges read, with a hot line up the middle (`heart`) and a crisp edge and tip. Each pattern moves in that light: arcs, rime, cracks, glyphs, runnels, facets, ghost fire, embers, a dark that eats in from the edge.
- **A star at the tip** (`star`) on five: Rime Whisper, Hoarfrost Creep, Hollow Star, Thunder Vein and Vigil Dawn.
- **It blends with the place.** Premultiplied: the light adds, and its deep colour covers a little of what is behind it, so it holds over the pale floor. `outer` is the swatch of the air. Colours are drawn more saturated than their swatches (`vivid`), for the scene has no tone mapping and light that adds up goes white.
- **From the game's distance** fine shapes would only sparkle, so the blade settles into its own even colour by the size of a pixel on it.
- **Kept from the first answer:** no soft alpha smoke (`gw-frost-mist`, `gw-venom-fume` and `gw-shroud-smoke` stay gone), shed particles that live at most 0.9 s and fall at most 0.3 m, short trails, and the edge measured along every face.
- **The point lights** are about half to four fifths of what they were (one, Ashen Shroud's, a little more), so a leg is lit but not painted.

### Bloom

`graphics::weapon_bloom` (threshold 0.8, intensity 0.22) is applied in both builds, on by default and off in the Low preset. Nothing about it changes, no pass is added, and the look does not depend on it.

### Cost

- Draws: one a glowing mesh and one a weapon; before, two a glowing mesh. Never more.
- Overdraw: the aura's quad is several times the area of the old halo. A dagger's is about 0.35 square metres, some 3,500 pixels at the game's distance at 1080p. Each pixel is five lobes and no noise; the old halo read noise twice. The large soft puffs that are gone covered more than that on several.
- Frame time: `--bench` at 1080p with Crimson Oath on the player's two hands, two runs each of no infusion, the original and this one (before the last small changes to the falloff and the star, which add no work). The CPU's part was 13.0 to 14.3 ms in all six, and the card's transparent pass swung by more between two equal runs (0.12 to 0.41 ms with no infusion) than between the looks. So no difference was seen, and one under about 0.3 ms would not have been.

## Consequences

- `[glows.*]` needs `outer`, and may give `veil`, `heart` and `star`; `halo` and `halo_width` mean the aura. The comment above the glows in `visuals.toml` is the reference.
- The tints are mirrored in the page (`INFUSION_TINTS` in `web/src/domain/item-icons.ts`), with a test. The painted icons are not made from them and stay.
- The VFX lab films every infusion in one run: `arena-proclab --vfx-lab <class> --infusions [--ground pale|dark] --camera blade|across|game --film DIR [--female]`. `across` is the game's own distance from the front, where a weapon can be seen.

## Checked by

- Stills from the VFX lab (native, OpenGL backend) of the original, the first answer and this one, all sixteen: on daggers close and from the game's distance, over pale ground and in the arena's own dark stone, and on the Gladiator's greatsword.
- Tests: the registry refuses an unknown `outer`, an aura too wide or as narrow as a rim, a `veil` or `heart` out of range, and shed emitters that live too long or fall too far; the aura is one quad along the blade's line, from tip to tip on a double blade; the page's tints match.
- **Not seen in a browser, in either build.** The user's look in the game is pending.
