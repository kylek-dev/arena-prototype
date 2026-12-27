# ADR 0196: Infusions are rough matter that burns, not neon

Date: 2026-12-24. Status: accepted in principle at the user's request 2026-12-24; the user approved the looks on 2026-12-25 from before/after stills of the native lab; how they look in the game in a browser is still theirs to judge. Superseded in part by [ADR 0200](0200-each-infusion-its-own-shape.md) (2026-12-26): each infusion now has a painted coat and a body of air of its own; the torn soft air, the blades and the bits described below are history, the rules (gritty, no trail at a run) stay. Replaces how the blade, the trails and what falls off it look in [ADR 0180](0180-infusions-burn-in-soft-air.md). What an infusion is, who owns it and the marked `Glow` part ([ADR 0150](0150-weapon-glows.md)) stay, and so does everything the user settled in ADR 0180: the wide soft light with no bubble round the weapon, no orb on the tip, a body before the blade hides its light.

## Context

The user: "reduce the weapon trails on infusions and make the infusion visuals all look more intense and gritty. they come across as too perfect right now, very anime/childlike."

Seen in stills of all sixteen from before: one recipe in sixteen hues. An evenly glowing blade with a clean white line along each edge and up the middle (a light tube), an even round glow, brightness that breathes in a sine wave, twinkling stars and round motes, and while running two arcs of light behind the hands as long as the body, because a trail was drawn whenever the tip moved 1.5 to 3.5 m/s through the world and a run alone is faster than that.

## Decision

- **Each infusion turns the blade into a matter**, and the matter decides where light may be. Most of the blade is dark, rough and lit like the steel it covers (a crust with relief and pits); light breaks out of it in patches a few centimetres long. No two share a pattern:

  | Infusion | The blade | Its light |
  | --- | --- | --- |
  | Whetstone Gleam | steel scored by a coarse stone, black oil in the scores | a dull gleam on the bare bevel |
  | Ember Temper | steel from the forge under sheets of scale | heat along the edge, black toward the spine and the guard |
  | Adder's Weep | bile, thick and dark, on eaten metal | where the bile is thin |
  | Ashen Shroud | charcoal, ash on its high places | nearly out, down in the cracks |
  | Rime Whisper | black ice, clouded and split | deep in the ice and in a few wide fractures |
  | Scrivened Steel | blackened steel with letters burnt in | each letter flares and dies alone |
  | Hoarfrost Creep | dirty white rime in splinters from both edges | little, along the front of the rime |
  | Cinder Fissure | basalt plates that do not fit | lava in the cracks |
  | Crimson Oath | wet blood, near black where thick | red where it is thin; wet highlights |
  | Thunder Vein | metal burnt black, branched scars | arcs that leave the blade and jump back: one always, great ones at odd moments |
  | Geodeheart | grey rock broken open on raw amethyst | single faces of the crystal |
  | Wandering Moons | tarnished, cratered silver; four broken lumps tumble round it | a cold light crosses it, the rest is in shadow |
  | Pale Procession | a black blade | ragged tongues of dead fire, more smoke than flame |
  | Hollow Star | a black blade split along a crooked line | starlight in the gap |
  | Starless Maw | black that eats the light in bites | torn scraps along the middle; the smoke round it is lit violet, so it stands off dark ground |
  | Vigil Dawn | scorched gilding lifting off | a light too strong for it, through every crack |

- **No straight hot lines.** The line up the middle and the even line along the edges are gone; the edge is chipped bare metal, bright only here and there.
- **The air is torn.** The soft lobes of ADR 0180 stay, as wide as before, but smoke that rises in the world (it sinks from cold and wet ones) tears them into rags and leaves soot in them (`rag`). Dark beside the light makes it stronger.
- **It gutters.** Brightness, hot spots and the light on the scene follow chance swells, stutters and drops, never a wave.
- **Trails: a brief rag behind a real swing, nothing else.** The tip's speed is measured beside its bearer, so leaping or being thrown leaves none. **Corrected 2026-12-25:** it said running leaves none either; films showed small scraps at a run, because an arm carries a dagger's tip at up to 11 m/s and a greatsword's at up to 19, faster than some swings. [ADR 0200](0200-each-infusion-its-own-shape.md) draws a trail only while the hand strikes.

  | | Before | Now |
  | --- | --- | --- |
  | Drawn when the tip moves | 1.5 to 3.5 m/s through the world | 7.5 m/s beside its bearer, more for a blade over 0.3 m (13.7 for 1 m) |
  | Lasts | 0.12 to 0.45 s | 0.15 s |
  | Width, in blade lengths | 0.8 to 1.3, and a white line of 0.14 at the tip | 0.45, narrowing to 0.2; no line |
  | Torn from birth | little or not | from 30 to 36%, gone by its end |
  | Ribbons at once | up to 4 | 1 or 2 |

  It breaks up into the infusion's own matter: a blade sheds six times as much while it swings.
- **Bright where it is hot.** A first version was grittier but dimmer, and its trail could not be seen. The user confirmed: brighter, with a short ragged trail. Cracks, letters and edges reach their hottest colour sooner, and more so from far off; the legendaries were lifted most. In lab stills from the game's camera the 20 most lit pixels went from 204 (of 255) to 220 standing and from 195 to 220 in a swing, the mean of all sixteen.
- **What falls off has weight.** Sparks, scale, chips of ice, blood, filings, burnt flakes and grit in place of round motes and stars.
- **From the game's distance** the blade settles into patches that burn and dark between them, where it used to settle into one even colour.
- Data: `[glows.*]` gains `grime` and `rag`, loses `surge` (a clean band of light climbing the blade), and names one of sixteen patterns. An orbit may hold meshes. Accents are now the dark of each infusion; the page's tints follow.
- The painted icons were not made from these looks and stay.

## Cost

No added cost could be measured. Lab bench at 1920x1080 on an RTX 3070 Ti, one fighter with the infusion on its weapon (a Riftcaller's staff head; this first said both daggers, corrected 2026-12-25), standing, mean time on the card a frame, old and new run one after the other (the card's clock differs from pair to pair, so only compare within one):

| | Before | Now |
| --- | --- | --- |
| Crimson Oath | 1.74 ms | 1.75 ms |
| Crimson Oath, again | 5.61 ms | 5.42 ms |
| Hollow Star | 4.67 ms | 4.48 ms |

Particles at rest on a 0.6 m blade, worked out from the data and summed over all sixteen: 131 before, 98 now. Ashen Shroud, Scrivened Steel, Thunder Vein, Ember Temper, Geodeheart and Vigil Dawn have a few more than before (at most 2.6 each). A swing sheds six times as much for its moment. Not measured: Thunder Vein's arcs, a swing, a greatsword, several infused fighters at once.

## Checked by

- The user, on before/after stills of all sixteen at the game's camera and close up, 2026-12-25: "infusions look good, NEW is my fav".
- Tests of `weapon_glow`, `spell_vfx` and `vfx_lab`; Clippy native, WebGL2 and WebGPU; both web builds.
- Chrome on Windows with both renderers, 2026-12-25: six of the sixteen, standing, sheathed on the back, drew without a shader error. It first failed on WebGPU: a derivative after an early return, which native accepts. No repository test catches that; open the page with `?renderer=webgpu` after changing a shader.
- Not seen: a swing or a run in a browser, and the other ten there.
