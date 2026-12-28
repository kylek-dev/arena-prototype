# ADR 0180: Infusions burn in a soft light, not in a bubble

Date: 2026-12-22, amended 2026-12-23. Status: built at the user's request; the look awaits their judgement in the game. How the blade, the trails and the shed pieces look is replaced by [ADR 0196](0196-infusions-of-rough-matter.md) (2026-12-24); the soft air stayed until [ADR 0200](0200-each-infusion-its-own-shape.md) (2026-12-26), where particles let go into the world take its place. Its rules stay: no bubble, no orb on the tip, a body in front hides the light. Replaces how the shell, the halo, the trails and the shed particles of [ADR 0150](0150-weapon-glows.md) look. What an infusion is, who owns it, the marked `Glow` part, the sixteen names and ids, the light, studs, orbs and strikes all stay.

## Context

The user's words: "improve the VFX of the infusions, some of them look wrong". The original looks had a milky sheet over the blade, a swollen outline, blurry smoke, pale flat colour, mist falling over the legs, and round it all a plastic bubble.

The first answer (never merged) cleared the metal, lit only the edges and shrank the halo to 1 to 4 cm. The user refused it:

> overall they look less vibrant and smaller, my problem wasn't the size of them and them being outside the blade, my problem was the bubble effect surrounding the blade shape, and it didn't blend in with the environment

So size and vividness were right; the shape was wrong. The bubble was the halo itself: the blade's own mesh drawn again, pushed out along its normals. Any such copy repeats the outline, however soft its edge.

The second answer, the one below, was accepted with changes (2026-12-23): "I do not like the orb at the tip of the blade", Ashen Shroud dark again, Whetstone Gleam silver and not blue, Crimson Oath's blade red and not magenta, and no hard line where a leg or the floor cuts the glow.

## Decision

- **The light in the air knows nothing of the blade's outline.** A quad a weapon, turned to the camera in the vertex shader, lies along the part's line from guard to tip. Five large soft round lobes, each its own size and strength, sway along it, with a smaller hot spot in each. Every lobe ends inside the quad at exactly 0, so the quad has no edge from any side; seen along the blade it is a round light. It reaches 0.17 to 0.3 m from a dagger's line (`halo_width`; the registry allows 0.08 to 0.3, since a narrower one is a rim again) and further on a longer blade, by the square root of its length.
- **A leg or the floor close behind the blade cuts it softly.** The quad is drawn in six slices in one draw, from 0.45 of its reach behind the blade to 0.04 m before it, each with an equal share of the light. What stands just behind the blade hides them one after another. Unhidden, they add up to exactly one quad's light. It is also weaker at the guard, by the hand and hip. This needs no depth texture, which only the WebGPU build has (the prepass of TAA and occlusion culling), and is the same in both builds.
- **A body before the blade hides its light** (amended 2026-12-23; the user, in the game: "An infusion light shows through the character model which looks a bit strange"). The slices used to reach 0.3 m before the blade, to soften the edge of a leg standing there, and so 43 % of the light could lie over a body in front of it. Now the light is seen round the body's outline, as behind anything solid, and that outline is crisp.
- **The light on the scene shines away from its bearer.** It casts no shadow, so as a point light it lit the bearer's far arm, leg and face through their body. It is a spot light now, a wide soft cone from the blade, down and away from the bearer's middle (`lamp_way`): it lights the floor and whoever stands on that side, and next to nothing of its bearer, who is tinted only by the light in the air close to the blade. Its brightness, range and flicker are as before.
- **The blade burns.** The shell stays on the steel and is the glow's saturated colour (`veil`, 0.6 to 0.93), shaded by the steel's own normals so bevels and ridges read, with a hot line up the middle (`heart`) and a crisp edge and tip. Each pattern moves in that light: arcs, rime, cracks, glyphs, runnels, facets, ghost fire, embers, a dark that eats in from the edge.
- **Nothing sits on the tip.** It ends crisp in the blade's own hot colour. The star five of them had was refused and its code is gone; Wandering Moons' moons keep to the lower three quarters of the blade.
- **Three are set apart by more than hue.** Ashen Shroud is coal, black but for a few ember cracks and flecks, in soot with a little deep red; Whetstone Gleam is polished steel, neutral silver, dark and bright by how it lies; Crimson Oath is deep red with a pale heart.
- **It blends with the place.** Premultiplied: the light adds, and its deep colour covers a little of what is behind it, so it holds over the pale floor. `outer` is the swatch of the air. Colours are drawn more saturated than their swatches (`vivid`), for the scene has no tone mapping and light that adds up goes white.
- **From the game's distance** fine shapes would only sparkle, so the blade settles into its own even colour by the size of a pixel on it.
- **Kept from the first answer:** no soft alpha smoke (`gw-frost-mist`, `gw-venom-fume` and `gw-shroud-smoke` stay gone), shed particles that live at most 0.9 s and fall at most 0.3 m, short trails, and the edge measured along every face.
- **The lights on the scene** are about half to four fifths of what they were (one, Ashen Shroud's, a little more).

### Bloom

`graphics::weapon_bloom` (threshold 0.8, intensity 0.22) is applied in both builds, on by default and off in the Low preset. Nothing about it changes, no pass is added, and the look does not depend on it.

### Cost

- Draws: one a glowing mesh and one a weapon; before, two a glowing mesh. Never more.
- Overdraw: the aura's quad is several times the area of the old halo. A dagger's is about 0.35 square metres, some 3,500 pixels at the game's distance at 1080p. Each pixel is five lobes and no noise, six times over for the slices (eight until 2026-12-23): about 21,000 cheap pixels a dagger there, and far more close up. The large soft puffs that are gone covered more than that on several.
- Frame time: `--bench` at 1080p from the game's distance, Crimson Oath in the player's two hands against no infusion. In the first run of each, on a quiet card, the card's frame was 6.93 against 6.83 ms, its transparent pass 0.20 against 0.19, and the CPU's part the same. Later runs differ by more than that between themselves, by the card's own clock. That was with eight slices and a point light; six slices and a spot light were not timed. A whole arena of infused fighters, or a camera close to a blade, was not timed.

## Consequences

- `[glows.*]` needs `outer`, and may give `veil` and `heart`; `halo` and `halo_width` mean the aura. The comment in `assets/data/visuals/infusions/about.toml` is the reference.
- The tints are mirrored in the page (`INFUSION_TINTS` in `web/src/domain/item-icons.ts`), with a test. The painted icons are not made from them and stay.
- The VFX lab films every infusion in one run: `arena-proclab --vfx-lab <class> --infusions [--ground pale|dark] --camera blade|across|game --film DIR [--female]`. `across` is the game's own distance from the front, where a weapon can be seen.

## Checked by

- The shader compiles for both builds: as WGSL in Chromium's WebGPU, and as GLSL ES 3.00 (by naga, as wgpu does it) compiled and linked in Chromium's WebGL2. It was given stand-ins for Bevy's own bindings.
- Stills from the VFX lab (native, OpenGL backend) of the original, the first answer and this one, all sixteen: on daggers close and from the game's distance, over pale ground and in the arena's own dark stone, and on the Gladiator's greatsword.
- Tests: the registry refuses an unknown `outer`, an aura too wide or as narrow as a rim, a `veil` or `heart` out of range, and shed emitters that live too long or fall too far; the aura is one quad along the blade's line in slices that add up to its whole light, from tip to tip on a double blade; the page's tints match.
- Films of the change of 2026-12-23 beside the build before it, from the game's camera behind the character (weapons on the back, drawn, striking, running), and from the front and side: Crimson Oath, Hoarfrost Creep and Vigil Dawn on daggers, Crimson Oath and Hoarfrost Creep on the greatsword. A test holds that no glow's light reaches its bearer's middle or far side.
- **This last change was not seen in a browser, in either build.** The user has played with the infusions before it, and has yet to judge this one.
