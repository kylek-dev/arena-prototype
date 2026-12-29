# What the user likes and refuses

From their verdicts on the Riftcaller, December 2026. Quotes are theirs.

## The bar

**Sundering Lance**: "INSANE i love it". Why it works: a long gather with torn flame dragged into a small white core; one hard straight strike; a white burst on the body for two frames; a torn wall of flame and smoke behind the target; light across the floor; a scar that cools. One hue (ember), real dark, nothing even.

## Refused

| They said | What it was | Instead |
| --- | --- | --- |
| "very basic, cartoony, not cool or epic enough" | glowing dots and rings, additive only | matter that covers the background, broken geometry, light on the scene |
| "too plastic/perfect and needs to be rougher/textured/more real" | smooth glass, clean edges | the rough kit: `rough-glass`, `broken-pane`; meshes `gap`, `crystal`, `blade`, `splinters`, `chunk`, `broken_ring`, `broken_dome`; `facet`, `crumble` |
| "i don't like how it throws a doorway at them when its already closing around them" | two ideas for one event | one idea; if it closes on the target, nothing flies there |
| "i don't think it needs the straight lines at all" | thin guide lines round a mark | leave them out |
| "no glass edge" | a bright even rim | a torn edge, broken in places |
| "makes no sound or animation if it doesn't hit anyone" | an instant with no target hit showed nothing | the cast always shows |
| "my problem wasn't the size ... my problem was the bubble effect surrounding the blade shape, and it didn't blend in with the environment" (infusions, 2026-12-23, [ADR 0180](../../../../docs/decisions/0180-infusions-burn-in-soft-air.md)) | a glow made by pushing the blade's own mesh outward, milky pale light, grey wisps; and the first fix, which made it small and dull | big and vivid: the blade burns in a saturated colour with a hot heart, in a wide uneven glow of soft round lobes that shows no outline |
| "I do not like the orb at the tip of the blade" (infusions, 2026-12-23, ADR 0180) | a star or bright ball on the point of a weapon | the tip ends crisp in the blade's own hot colour; soft light round the blade only |
| "An infusion light shows through the character model which looks a bit strange" (2026-12-23, ADR 0180) | glow drawn nearer the eye than its source; a light without shadows that reaches its own bearer | a body before the light hides it, and the glow shows only round the outline; a light without shadows shines away from who carries it |
| "reduce the weapon trails on infusions and make the infusion visuals all look more intense and gritty. they come across as too perfect right now, very anime/childlike" (2026-12-24, [ADR 0196](../../../../docs/decisions/0196-infusions-of-rough-matter.md), approved 2026-12-25) | an evenly glowing blade with clean white lines along it, a round halo, sine-wave pulsing, twinkling stars, long arcs behind the hands even while running | each blade a dark, rough matter of its own with light breaking out in patches; air torn by smoke and soot; uneven guttering; a short ragged trail on a real swing only. A first version was gritty but dimmer than the old one, with no trail to be seen: not enough. Gritty must also be brighter in its hot parts than what it replaces; measure it from the game's camera |
| "infusions are all a very similar effect and style. they are much better now, but are all super similar" (2026-12-25, [ADR 0200](../../../../docs/decisions/0200-each-infusion-its-own-shape.md), the answer to it pending review) | one recipe in many hues: the same haze, the same small bits, the same trail round each | within a set, each has its own silhouette, movement, rhythm and ending; hue last. Before showing a set, sort it in grey at game distance with someone who has not seen it, and rework whatever they group |
| "they are more unique each, but not the level of quality the homogenous ones were?", "the effects that are added themselves are low quality, like the lightning looks worse, the blood looks worse" (2026-12-25, ADR 0200) | shapes built from what was at hand: round dots for blood, plain ribbons for bolts, one crystal for ice | difference must not cost finish. Make the matter's own source art first (simulated or rendered), look at it alone on dark and pale ground and get a yes ("those look much better, approved"), then build. Layers: the blade becomes another material; one rich matter, thickest at a chosen place; a wide soft haze in a deeper hue; few small sharp bits; light on the wearer. A stranger must choose the new one over the old, unlabelled, close and from the game's camera |
| Not the user's words: found when two versions stood side by side (2026-12-25, ADR 0200, round 10 pending review) | "which is better finished?" was won by a version whose haze had made all three alike again; pieces that a swing throws off on their own read as scraps | ask two questions of strangers: which is better finished, and which is which without colour. The haze is the outline at the game's distance, so it needs its own shape as much as the matter does. What a swing leaves is joined to the blade's path |
| "i also don't like any of the new effects that turn with the camera, like we fixed on the infusions" (Gladiator and Sunwarden, 2026-12-28, [ADR 0221](../../../../docs/decisions/0221-effects-stand-in-the-world.md), the answer to it pending review) | wounds, edge flashes, stars and large puffs, each one flat picture turned to the eye | a wound in the body's own skin, a cut as crossed sheets fixed in the world, a knock as small sparks, dust as many small clouds. Film it with the camera going round |

Found in our own reviews and kept out since: evenly spaced flames ("birthday candles"), glow sticks, lemon yellow, wine pink, brown, the look of lightning, a buff that reads as a debuff (feet on fire), bright motes over a face, a lasting bubble nobody can see a fighter through.

## Colour and light

- The arena is **pale daylight**. Additive light alone washes out there: give glowing parts `cover` (0.3 to 0.5), and painted parts `blend = "alpha"`.
- One saturated hue over a white-hot heart (`hot = "white"`), next to something truly dark. A second hue only as a thin accent.
- Damage is hot and moves outward. Control is cold, dark and closes in, with little fire. Defence stands round the caster, low and open. Movement is a trail, not a burst.
- `kind = "light"`, kept off the body's centre (`offset`), puts the effect in the scene. Six exist at once; the brightest win.
- Rings on the ground are the rules' own: **teal is a friend's, ember red an enemy's**. A look does not repeat or recolour them.

## Time

- Strike: one or two white frames, then a thin shell, then mist or pieces. Most of it is over in 0.4 s.
- The eye needs order: gather, strike, debris. If everything starts on one frame it is a blob; use `delay_ms`.
- A faster cast must still read: charges follow the cast's progress.
- Shake only for heavy hits, 0.1 to 0.35.

## Size by importance

| Weight | Examples | Reads as |
| --- | --- | --- |
| pressed constantly | Rift Bolt, Unthread | small, quick, gone in 0.5 s |
| the class's button | Seam Collapse, Sundering Lance | the whole body, light on the floor |
| control | Fold Shut, Pocket Fold | unmistakable on the target for its whole length |
| self buff | Seamrend, Warp Mantle | clear outline at distance, body still readable |
| utility | Frictionless, Score the Air | low, on the ground, quiet |
