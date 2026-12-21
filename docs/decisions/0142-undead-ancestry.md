# ADR 0142: The undead ancestry

Date: 2026-12-19. **Status: accepted by the user (the Gravebound prototype); implemented, human review in the game pending.**

## Context

The user asked for a default undead human female and male, made with Blender and the techniques used for the human models, with "more of a world of warcraft feel": an original design in a hand-painted fantasy style, not a copy of any game's characters (docs/ART-PRODUCTION.md). They then asked to see prototypes before anything went into the game. The first round recoloured the human's realistic skin and did not read as hand-painted; the second repainted it in that style (broad painted forms, top light, baked crease shadow, lit bony edges, cool shadows and warm lights, bold outlined wounds and bone), in three directions. The user chose Gravebound ("not a big fan but its fine"), and asked for customization features like the human's.

## Decision

- **The undead are made from the finished human kits** (`scripts/undead/make_undead.py`, Blender 5.3 headless). They keep the skeleton, clips, regions, sockets, face morph targets and UVs. The mesh is drawn in towards the bones at the limbs, neck and waist and hollowed at the cheeks, never out, so every armour piece fitted to the human still covers it. The skin, head, underclothes and eyes are repainted in 3D, in palette colours: Cycles bakes the occlusion, and mesh curvature gives the lit edges and dark creases. Gravebound's wounds (ribs through the left side, the left cheek torn to the teeth), build and patched brown rags are on every undead body.
- **Kits `meshy-undead-male` and `meshy-undead-female`, ancestry `undead`.** The customizer's Ancestry picker shows *Undead* beside *Human*.
- **The customization is the human's except for colour.** Face shapes, brows, hairstyles, beards and hair colour are the human's. The skin is a **complexion**, not a skin tone: Grave green (the model's own), Ashen, Frostbitten or Sallow. Each is the same painting in another palette, shipped as Skin and Skin_Head textures; the head's follows the body's choice (`KitMaterial.follows`). The eyes **glow** (emissive) in Grave light, Frost, Ember or Void: the iris material is named `Eyes` and its colours are texture variants, as the Quaternius kits' eyes were. The client swaps a glowing material's emissive texture with its colour. The human's skin tone swatches and eye colours are hidden for a kit that has no skin or eye tint.
- **Shared, not copied:** an undead kit names the human kit it was made from (`clips` in kit.json). `scripts/character_kits.py` ships it with that kit's casting and weapon clip libraries, since the skeleton is the same, and with its texture variants. `weapon_hold::made_from` gives it the human's weapon holds.

## Consequences

- Two 7.6–8.9 MB GLBs and 18 variant textures are added to `assets/characters/kits/`. A player looking undead loads its own kit as a human loads theirs.
- The wounds and bones are paint, not geometry, so they read flat up close. The bodies cannot be bulkier or hunched than the human without breaking armour and clip fit.
- Rebuilding needs only Blender and the human kits: `blender -b --factory-startup --python scripts/undead/make_undead.py -- install BODY assets/characters/kits/meshy-undead-BODY` (about 2.5 minutes a body).
- The client accepted only PNG variant textures and refused a whole roster of looks when one was malformed. The first build's JPEG complexions put every fighter, human or undead, on the procedural fallback (the user's report, 2026-12-19). It now accepts `.jpg` too. A headless Chrome run of the served build after the fix no longer logs "Ignoring malformed character appearance". The models themselves have not been looked at in the browser.
