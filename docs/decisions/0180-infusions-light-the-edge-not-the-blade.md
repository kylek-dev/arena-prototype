# ADR 0180: Infusions light the edge, not the blade

Date: 2026-12-22. Status: built at the user's request; the look awaits their judgement in the game. Replaces how the shell, the halo, the trails and the shed particles of [ADR 0150](0150-weapon-glows.md) look. What an infusion is, who owns it, the marked `Glow` part, the sixteen names and ids, the light, studs, orbs and strikes all stay.

## Context

The user's words: "improve the VFX of the infusions, some of them look wrong". With a screenshot of the icy one on two daggers they named six faults:

1. a milky sheet over the blade that washes out metal, bevels and edges ("glowing ice pops");
2. a swollen outline, the tip and cutting edge no longer sharp;
3. blurry realistic smoke in a crisp hand-painted world;
4. one flat, desaturated colour, no hot core, no deep falloff, wisps that turn dirty grey;
5. trails dropping like dry ice across the legs;
6. a plastic bubble: a hard outer boundary, and blending that hides instead of adding light.

Filmed side by side, all sixteen had some of them. The causes were in the shader and the data, not in one look: the shell covered every face by `cover` (0.4 to 0.97), the halo was the whole blade pushed out along its normals and so lay over the face too, and mist, fume and smoke were large soft alpha sprites living up to 1.6 s with gravity.

## Decision

- **Clear metal.** The shell lights the cutting edges, the tip and the grazing outline (Fresnel). Between them it adds only `veil` (at most 0.3, shipped at most 0.08) of the deep colour, which hides nothing. Each pattern is thin shapes with cut edges over that clear steel: cracks, seams, glyphs, a lit fuller, beads, plates of rime from the edges. The dark ones (Starless Maw, Ashen Shroud) eat light in torn teeth at the edges.
- **The halo is behind the steel.** It is still the second twin, but each vertex now moves out in the plane of the screen, off the outline as the eye sees it, and 8 mm away from the eye, so the steel itself hides whatever would lie over the face. It reaches 0 before its own outline. It is 0.012 to 0.042 m wide (was 0.02 to 0.09; the limit is 0.05, was 0.2) and narrows to the tip. `halo = 0` draws no second twin (Whetstone Gleam).
- **Cut shapes, not smoke.** The halo breaks into licks in uneven tufts with an edge about a pixel soft, swept toward the tip (`licks`, `drift` along the blade, never down off it). Smoke and mist ribbons and wisps are eroded by noise with a lit edge. The soft puffs (`gw-frost-mist`, `gw-venom-fume`, `gw-shroud-smoke`) are gone; scraps of frost and small black wisps take their place.
- **A colour ramp.** A new swatch, `outer`, is the deep saturated colour the light falls away to: outer, glow, white-hot core. The scene has no tone mapping, so a light above 1 clips to white by itself; coloured parts are kept near 1 and only the edge line goes far above it.
- **Additive, with cover only where it shines.** Pure additive light vanishes on the pale floor (ADR 0150), so light parts still cover what is behind them, but only under the lit shape. Cold and ghostly trails are now light, not grey paint.
- **Close to the blade.** The registry refuses a shed emitter that lives over 0.9 s or can fall over 0.3 m. Poison drops fall a hand's breadth. Trails live 0.12 to 0.45 s (were up to 0.58).
- **Less light on the legs.** The point lights are 28% to 60% of what they were, and reach about 15% less.
- **At the game's distance** a dagger is about five pixels wide and has no middle to keep clear. There the edge line stays at least a pixel wide and the glow's colour fills the blade, except on the dark ones.
- **The edge is measured better.** A part's width is sampled along every edge of its faces, not only at corners, and the shader takes nearness to the edge from the signed side. Before, a face with corners on both edges counted as all edge and lit up as a white patch.

### Bloom

The game has bloom (`graphics::weapon_bloom`: threshold 0.8, intensity 0.22) in both the WebGPU and the WebGL2 build. It is on in the Medium, High and Ultra presets and by default, off in Low, and can be switched by itself. Nothing about it changes here and no pass is added. The edge lines and cores are above its threshold, so it gives the soft halo the old shell imitated; the licks and the edge carry the look without it.

### Cost

Per blade, by the numbers in the data (no frame time was measured):

- draws: the same two per glowing mesh, one for Whetstone Gleam;
- living shed particles: fewer on thirteen infusions, the same on three (for example Ashen Shroud 22 to 7, Hoarfrost Creep 17 to 5, Crimson Oath 15 to 11), and much less area where soft puffs went (Hoarfrost Creep to about a seventieth);
- trails: as many ribbons, shorter lived;
- the halo stands out about half as far, and where it lies behind the steel the depth test rejects it before it is shaded. A pixel that is shaded reads noise two to four times more than before.

## Consequences

- `[glows.*]` needs `outer`, and may give `veil` and `licks`. The meaning of `cover`, `body`, `dark` and `drift` is narrower; the comment above the glows in `visuals.toml` is the reference.
- An infusion no longer changes the blade's silhouette or hides its texture, so a badly shaped or badly textured blade shows.
- The VFX lab films every infusion in one run: `arena-proclab --vfx-lab <class> --infusions --ground pale|dark --camera blade|game --film DIR [--female]`.

## Checked by

- Stills from the VFX lab before and after, all sixteen on the human female's daggers: held, close, over pale and dark ground; in a slash and from the game's camera over pale ground only; and held with bloom off over the dark (native, OpenGL backend). The Gladiator's greatsword was filmed too, just before the last change to the shader (how the point fades and how Vigil Dawn's rays stand).
- Tests: the registry refuses an unknown `outer`, a veil or halo past its limit, and shed emitters that live too long or fall too far; a long face's edge is known between its corners; the lab shows every infusion.
- The shader, with Bevy's imports stubbed, passes Chromium's WebGPU shader compiler without a message. **Not seen in a browser, in either build.** The user's look in the game is pending.
