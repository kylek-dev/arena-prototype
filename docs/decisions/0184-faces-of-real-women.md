# ADR 0184: Faces of real women for the human female

Date: 2026-12-23. Status: proposed; pending the user's look in Blender and in the game. Replaces three of the female's four face presets of [ADR 0053](0053-finished-character-kits.md); the male and the undead keep theirs. Stands beside the muscle slider of [ADR 0183](0183-a-muscle-slider.md).

## Context

The user likes only Chiseled among her faces; "everything else is blocky and ugly and not real". Rendered side by side, Broad, Lean and Rugged fail for these reasons:

- They are one face with another outline. `faces.py` held the eyes, the lids and everything near them still, and hardly touched the lips, so all four look out of the same eyes.
- The outline comes from whole-head shapes (`head-square`, `head-rectangular`) and wider chin bones, made for the male kit. On her they give a flat, square jaw as wide as the cheekbones and take away what reads as a woman's face.
- The targets had no normals, so in the game the new shape kept Chiseled's shading: planes where there should be curves.

## Decision

- **Chiseled stays to the bit, and six women stand beside her**: Gentle (a soft oval, large eyes, a short nose), Delicate (high cheekbones, a small pointed chin, eyes that rise outwards), Radiant (full lips, a broad nose, open eyes), Noble (narrow, with an aquiline nose and a long chin), Serene (a flat bridge, slanted eyes, level brows) and Seasoned (older: hollow cheeks, folds beside the mouth, lowered outer brows and eyes).
- **Whole people first, features second.** Her head is the MakeHuman scaffold vertex for vertex (to 0.0001 mm), so its CC0 shapes fit. The basis of each face is what turns one of the scaffold's people into another (man into woman, young into old, one ancestry into another), with their skulls laid on each other. Such a change moves all features together, as they belong. Single shapes (nose, chin, lips, cheeks) come on top. No likeness of a real person, nothing generated.
- **Skull, scalp, ears and neck line stay.** Hair drawn back does not move at all; hair that hangs at the face goes with the skin near it. The ear fold and the muscles need no change.
- **The eye moves as one.** The lids' edge takes a smooth shape (place, width, height, slant) and eyeball and lid piece take the same one, so they need targets too. The skin between it and the face is passed over evenly, because the scaffold's own moves crease there. Height is set by hand, up to 1.1 mm.
- **Brows are part of a face.** The skin under them slides up or down along the forehead and they ride on it. Chiseled's low inner ends made every face frown.
- **The order of the targets holds.** Gentle, Delicate and Radiant take the places 0 to 2; the others come after a piece's last target, so ear fold and expressions keep their numbers. `faceTargets` in `kit.json` names the target of each face on each node, and `renderSpec` places the weights by it. A kit without it works as before. The client takes 32 morph nodes a look, up from 16: with seven hairstyles she has 13.
- **Retired ids fall back.** A saved `broad`, `lean` or `rugged` is unknown to her kit and shows its first face, Chiseled, by the rule that was there. The male still finds his.

## The neck

In the pictures of the faces the user saw a hard edge down the neck, below the ear. It was there on Chiseled before, and it is paint, not relief: the generated skin carries the straight borders of its own patches (beside the throat, at the nape), and the head's later picture met the neck's with up to 33 of 255 levels between them (median 9 along the jaw side). Normals differ by less than 3 degrees there. `neck_skin.py` finds the neck's colours again from the differences between neighbouring texels, leaves out those that make a hard border, and allows none across the seam, so what remains spreads over the whole neck. The throat's cords, the jaw's shadow, the collarbones and the grain stay as painted. The seam is now within 3 levels. The male's (at most 5) needs nothing; the undead have pictures of their own and were left alone.

## Consequences

- About 0.8 MB more in the GLB. With the muscles and three more hairstyles the kit has 12.9 MB of the 14 MB allowed. A hairstyle at the face costs about 0.3 MB, one drawn back almost nothing, since still targets share one accessor.
- `kit.json` with the new faces needs this branch's `appearance.ts`: older code would set the eyes' and lids' first targets instead, which the client's expression then overwrites.
- The picture of the skin is Chiseled's for all: lip colour and the shadow at the lids go with the skin, and no face has wrinkles of its own. Seasoned is older by shape only.

## Checked by

- The changed kit against the one before: all clips, weights, pictures, other meshes, today's positions and normals and every other target the same to the bit; also on the hair branch's kit with seven styles. A second run is refused.
- At the neck seam positions and normals of every face are Chiseled's (0.0000 mm).
- Seen from the front in 0.15 mm cells: with lids shut no white or iris shows on any face, and nothing lies open behind the lids; iris stays before the white in all four looks.
- Hair that lay on the skin stays on it; at most 3 of some 4,000 vertices of a style sink into it.
- Rendered in Blender (Cycles) from the front, three quarters and the side, with short and long hair, and with blink, half shut lids, smile, raised brows and looks aside. Not seen in the game.
