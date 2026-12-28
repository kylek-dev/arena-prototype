# Art production

How finished art gets made, from concept to the game. The quality bar and scope
are in [ADR 0052](decisions/0052-art-scope-and-quality-bar.md); the look is in
[ART-DIRECTION.md](ART-DIRECTION.md).

## Decisions (2026-11-23, by the user)

- **Generator:** Meshy (Pro plan), chosen over Tripo after testing both.
- **Races** (changed by the user on 2026-12-16): Human, Undead and two elf
  races, each with a male and a female body type. The user's working labels
  for the elves, "blood elf" and "night elf", are another game's race names;
  shipped names and looks must be original (AGENTS.md). Female human is next.
- **Gear fits every body:** one vertex layout for all bodies, gear authored
  once and carried to each by script, an automatic gate before review
  ([ADR 0129](decisions/0129-gear-fits-every-body.md), tools in
  `scripts/gear`).
- **Build:** a **modular kit**. Base bodies wear simple underclothes; gear is
  generated as separate pieces and fitted to every body, extending the kit
  system of [ADR 0040](decisions/0040-character-customization-kits.md). How a
  generated body becomes a finished kit is in
  [ADR 0053](decisions/0053-finished-character-kits.md).
- **First class:** Gladiator. Other classes come after the pipeline is proven.
- **Month 1:** one Gladiator vertical slice (below).

## Month 1: Gladiator vertical slice

| Deliverable | Count | Notes |
| --- | --- | --- |
| Human base bodies | 2 (male, female) | Underclothes, bald head, A-pose, split into the kit's body regions |
| Hairstyles | 2 (one per body type) | Sculpted hand-painted locks as separate meshes, weighted to `Head` |
| Gladiator base gear | 6 pieces | One per slot: head (helmet), shoulders (shoulder guard), torso (harness and chest), arms (arm guard and bracers), legs (greaves and skirt), feet (sandal boots) |
| Gladiator weapon | 1 | Two-handed sword (two-handed slot). The game has no shields |
| Gladiator spell icons | 8 | 2D, see the icon list below |
| In game | 1 | Both bodies wearing the set, playing all kit clips, chosen in the customizer |

Generation budget: about 11 assets × about 4 attempts ≈ 45 generations, well
inside Pro's monthly allowance of about 120 assets.

### Icon list (working names)

Only **Decapitate** exists in [the ability examples](../crates/arena-sim/Abilities_example.toml).
The other seven are icon briefs, not game design; the Gladiator kit's real
abilities are still to be designed.

Decapitate, Charge, Pommel Strike, Whirlwind, Rallying Roar, Net Throw, Sunder
(a Negative Effect) and Last Stand (a Positive Effect).

## Technical spec

**Skeleton.** Every character piece uses the kit skeleton: 65 joints with
Unreal (UE4 Mannequin) names (`pelvis`, `spine_01`–`spine_03`, `neck_01`,
`Head`, `clavicle_l`, `upperarm_l`, …). The kit clips key rotations only, plus
pelvis translation, so bodies may differ in proportion. In Meshy, choose the
**Unreal / UE4** rig preset. Its weights are kept when the bone names map;
otherwise Blender bone-heat weights are used.

**Scale.** Match the kit heights within 2 cm: male about 1.81 m and female
about 1.77 m to the scalp, with hair on top. Soles sit at y = 0, facing +Z,
character's left on +X.

**Triangle budgets** (a fully dressed character stays at or under 70k):

| Asset | Max triangles |
| --- | --- |
| Base body (with head, without hair) | 25k |
| Hairstyle | 8k |
| Gear piece | 8k (helmet 6k) |
| Weapon | 5k |

**Textures** (the client decodes PNG and JPEG). Masters are PNG; a built kit
embeds opaque textures as JPEG (base colour at quality 90, normal maps at 95
with full chroma) and keeps alpha-blended ones PNG:

| Asset | Base color | Normal |
| --- | --- | --- |
| Body | 2048² | 1024² |
| Head (own material) | 1024² | 1024² |
| Each gear piece, weapon, hair | 1024² | 1024² |

- Light is painted into the base color. Materials are rough (0.9) and not
  metallic, following the art direction.
- Normal maps carry form only. Generated roughness and metallic maps are
  dropped.
- Every base color is graded to [palette.json](palette.json).

**Body regions.** Finished bodies are cut along edge loops into `Head`,
`Neck`, `Chest`, `Abdomen`, `Shoulders`, `UpperArms`, `Forearms`, `Hands`,
`Knees`, `Calves`, `Shins` and `Feet`, plus the `Trunks` piece over the hips
and thighs. Each gear piece lists the regions it covers, so hidden skin never
pokes through. The slot table and the attachment sockets are in
[ADR 0053](decisions/0053-finished-character-kits.md).

**Rest pose.** The body's own A-pose, bound to the kit skeleton. Generate gear
on or beside the body in that pose.

## Concept inputs

Each asset needs its own concept images. They can come from Meshy's image
generator (Pro includes it), ChatGPT or Gemini. Every image must have:

- One subject, filling about 85–90% of the frame, at 1024 px or more.
- A plain flat grey background, with no text, labels, floor or ground shadow.
- A straight-on, orthographic-style camera at chest height, with soft even
  lighting.
- **Front, side and back views** of the same design, for Meshy's multi-view
  input.
- For bodies: A-pose, symmetrical, bald, in fitted underclothes.
- For gear: the piece alone on an invisible mannequin, or worn on the base
  body in the same A-pose.
- The hand-painted stylized fantasy look and proportions of
  [ART-DIRECTION.md](ART-DIRECTION.md), and no likeness to existing games.

## Meshy settings

- Image to 3D with multiple images (front, side, back).
- Symmetry on for bodies and symmetric gear.
- Quad topology, with the target face count from the budget table.
- Texture from the image, kept stylized and hand-painted rather than
  photoreal.
- Rig: Unreal / UE4 preset, T-pose or A-pose.
- Export GLB (FBX only if GLB is missing), with the rig and skin, without
  animations.
- **Also export the dense High Detail model.** Meshy packs its texture
  islands almost edge to edge, so distant views (mipmaps) blend shirt and
  skin into specks along seams. The pipeline repacks the UVs with wide gaps,
  moves the colour across, and re-bakes the normal map from the dense model.
- Never post game assets to the Meshy Community page: posting makes them
  public under CC0 or CC BY-NC.

## Customization

A finished kit ([ADR 0053](decisions/0053-finished-character-kits.md)) has one
piece and one material slot per customizable feature. Nothing is detected in a
texture.

| Feature | How it is built | In game |
| --- | --- | --- |
| Skin tone | The body's paint is blank skin, graded onto one tan (`skinAtlas` in `web/src/domain/appearance.ts`), so every tone lands on its swatch | Tint of `Skin` and `Skin_Head` |
| Eye colour | Real eyelid openings with an eye white and a grey iris behind them | Tint of `Eye_Iris` |
| Eyebrows | A thin layer of the forehead's own quads with a grey, alpha-blended brow texture | Shape choice; its own colour tint ([ADR 0181](decisions/0181-regular-colours-brow-colour-and-muscle.md)) |
| Hair | Separate meshes weighted to `Head`, grey textures | Style choice; hair colour tint |
| Facial hair | Separate meshes and a stubble layer, grey textures | Style choice; its own colour tint |
| Face | Morph targets on the head, followed by brows and beards | Preset choice |

**Concept tips that keep the rebuild clean:** clothes in a flat colour distinct
from skin; even skin without tattoos or markings; eyes open, looking straight
ahead, with clearly visible whites and irises; 4K texture. Meshy's image editor
refuses "remove the clothing" edits, so ask for the underclothes you want from
the start.

## Files

- **Raw generator output and concept images:** outside Git, in
  `~/pitborn-art/<asset>/` with one dated file per attempt. Back these up;
  Meshy may delete output from inactive accounts (Terms §2.5).
- **Finished, compact source assets:** in the repo under `assets/`, with
  provenance, the same way the Quaternius kit sources are tracked. (Proposal:
  confirm file sizes before the first commit.)
- **Built kit GLBs:** generated into `web/public/` by the build, never edited
  by hand.

## Pipeline

1. **Concept:** front, side and back images that meet the input rules.
2. **Generate in Meshy:** best of several attempts, retopologized, textured
   and rigged.
3. **Finish:**
   - fit to the kit skeleton
   - fit gear to every body and transfer the body's weights
   - set covered regions
   - grade to the palette
   - fix seams, hidden areas and anything else that falls short of the bar
4. **Build into the kit.** The offline tooling fits the scaffold mesh to the
   detailed model, transfers the paint, builds the eyes, brows, trunks, regions,
   sockets and face presets, and writes `<id>.glb` and `kit.json`. Copy both to
   `assets/characters/kits/<id>/`; `scripts/character_kits.py` ships every kit
   found there. The tooling is in
   [scripts/finished_kit](../scripts/finished_kit/README.md) (`run_all.sh`).
   **A weapon** is placed in the hand socket's frame instead
   (`scripts/finished_kit/weapon_place.py` or `weapon_build.py`) and copied
   to `assets/weapons/<id>/<id>.glb`; `scripts/prepare_weapon.py` ships every
   weapon found there.
   - **Every weapon marks its Glow part** (ADR 0150, the user's decision of
     2026-12-21). The part a weapon glow draws is its own mesh node, named
     `Glow` (more than one: `Glow.001`, or `Glow.<name>`), a child of the
     weapon's root node with the weapon's own material, drawn as ordinary
     steel. For a blade it is the whole blade, tip to guard; for a staff, the
     head or crystal that reads as its business end. Add the weapon's rule
     to `RULES` in `scripts/weapons/mark_glow.py` and run it (headless
     Blender, through `scripts/with-lock.sh`): it splits the faces off with
     nothing copied or moved. (A weapon built from separate pieces marks its
     own, as `scripts/weapons/build_sunwarden_hammer.py` does; a new Meshy
     weapon gets a function in `scripts/weapons/build_class_weapons.py`, on the
     shared steps of `weapon_parts.py`, and is looked at with
     `weapon_stills.py`, and in her closed hand with `weapon_in_hand.py` and
     `hold_of.py`. Keep the concept's proportion of shaft to head; only the
     grip narrows, to about 52 mm.) Check
     a still with the part highlighted from at least two sides, and run
     `blender-asset-qa`'s `qa_check`. The game never works out where a blade
     is: a weapon without a `Glow` part shows no glow, `prepare_weapon.py`
     refuses to ship it, and the client's and `test_prepare_weapon.py`'s
     tests fail.
   - **A thick weapon also gets a map of its carving** ([ADR 0209](decisions/0209-infusions-set-into-a-carving.md)): run
     `scripts/weapons/carve_map.py` on its high and low models (a weapon
     without an emblem names the place its infusion starts from, `--seat`), and set
     `carved = true` in its `[weapons.<name>]` in `visuals.toml`. Every
     infusion then sits in its emblem and cracks instead of lying over it.
     Thin blades do without.
   - **How it lies on a back** is `back` in the same section; without it, as a
     sword does. Try it on both bodies running, not only standing.
5. **QA:** posed renders at combat distance and close up, all clips, Low and
   High settings, then human review in the browser.
6. **Provenance:** an entry in [assets/README.md](../assets/README.md) with
   the tool, plan, date, concept source and licence.

## Spell icons

One brief for every ability icon, so a bar of icons from nine classes reads as
one set ([ADR 0120](decisions/0120-icon-ids-and-the-icon-pipeline.md); status:
proposed, pending the user's review of the first sample in
[UI-REVIEW.md](UI-REVIEW.md)).

### Style brief

- **Square and full-bleed.** A 1:1 painting whose ground fills the whole
  square edge to edge. No border, frame, ring, badge, plate or bevel: the HUD
  draws the slot's black stone border.
- **No text.** No letters, numbers, runes or marks that read as writing, no
  watermark.
- **Painted.** A hand-painted stylized fantasy look with visible brushwork,
  matching [ART-DIRECTION.md](ART-DIRECTION.md); not a photo, 3D render or
  flat vector.
- **One subject, readable at 40 px.** One object or effect, centred, filling
  about three quarters of the square, with a bold silhouette and a clear value
  split: a bright subject on a dark ground. Detail that only shows close up is
  fine; meaning that depends on it is not. No characters, faces or portraits.
- **Palette, except the spell's own light.** The ground, metal, stone, glass,
  cloth and every other surface use [palette.json](palette.json) colours
  (metal and stone from `night` and `stone`, highlights `night-12`). The
  spell's light (fire, venom, lightning, a heal's glow) may be any colour and
  the most saturated thing in the icon, as spell effects are
  ([palette.json](palette.json) "exemptions"). Never brown-dominant: no wood,
  leather or rust as a large area.
- **A role colour cue: the ground.** The ground is a dark painted wash of the
  ability's role colour, darkest toward the corners, with soft mottled brush
  texture and no shapes in it; never a stripe on one edge, a corner tab, a
  ring or a circular halo. The role is the ability's primary category in
  [TEMPLATE.md](classes/TEMPLATE.md):

  | Role (template category) | Ground | Swatches |
  | --- | --- | --- |
  | Damage and burst (and a healer's damage) | deep crimson | `ember-1` to `ember-2` |
  | Healing and throughput | deep green | `leaf-1` to `leaf-2` |
  | Crowd control and disruption (interrupts too) | deep violet | `arcane-1` to `arcane-2` |
  | Defensives and anti-control (Break Free) | dark slate | `night-2` to `stone-1` |
  | Mobility and positioning | deep teal | `teal-1` to `teal-2` |
  | Buffs, debuffs and team utility | deep blue | `sky-1` to `sky-2` |

  The subject must part from its ground in value, not only in hue: on the
  slate ground in particular, light iron and stone with the spell's light
  rather than painting grey on grey.
- **Original.** No likeness to another game's icons.
- **Passives and class emblems** (Phase 3) follow the same brief; a passive
  takes its role's ground. A **class emblem** has no role: its ground is a
  near-black night wash (`night-1` to `night-2`) and its light is the class
  colour, so it never reads as an ability. Make it the class's one object
  (its weapon, its tool), different from every ability's subject, since the
  picker and the guide show it beside the name at 40 to 48 px.
- **One class, many weapons.** A class whose abilities share one weapon
  (the Gladiator's greatsword) must vary the composition from icon to icon,
  not only the light: an angle, a close-up of part of the weapon, the thing
  it strikes, or an effect without the weapon, so a bar of them does not
  read as one icon repeated.

### Prompt template

`scripts/gen-image.sh --aspect 1:1 "<prompt>" assets/icons/source/<class>/<icon_id>.jpg`
(`<class>` is the class file's id, `shared` for a shared ability; a passive's,
a weapon attack's and an emblem's master go in the class's folder too). To
keep a class's icons one family with the first sample, pass the sample masters
as style references (`--ref assets/icons/source/test/clout.jpg --ref
assets/icons/source/test/blight.jpg --ref assets/icons/source/shared/break-free.jpg`)
and end the prompt with "Match only the painting style, brushwork, lighting and
full-bleed framing of the reference icons; paint the new subject above, not
theirs." The prompt:

> Square game ability icon, a hand-painted stylized fantasy digital painting
> with visible painterly brushwork, like a painted action-bar icon. One clear
> subject, centred, filling about three quarters of the square, with a bold
> readable silhouette and strong light-against-dark contrast so it still reads
> as a tiny 40 pixel thumbnail. Outside the glowing spell light, use only cool
> blue-black, slate grey stone and iron, and the background colour named
> below. No text, no letters, no numbers, no runes, no symbols that look like
> writing, no border, no frame, no ring, no circle, no circular halo, no badge,
> no UI elements, no watermark, no characters or faces, no brown, no wood, no
> leather. An original design, not taken from any existing game.
> Subject: **{what the ability does, as one object or effect}**.
> Spell light: **{its colours}**. Background: **{the role's ground in words,
> e.g. "a deep crimson red wash (the damage role colour)"}**, filling the whole
> square edge to edge, darkest toward the corners, soft mottled brush texture,
> no shapes or objects in it.

Write the subject from the ability's design (what a player should read at a
glance), never from another game's icon. Keep names, people and private
details out of prompts. One class at a time; a failed generation is retried
once, then logged and skipped (the class kits plan, "Icons").

### Rejection checklist

Look at the master and at the 128 px file shrunk to 40 px beside the other
icons (a contact sheet: `uv run --no-project --with pillow python
scripts/icon_contact_sheet.py OUT.png --class <class>`, OUT outside the
repository). Regenerate when any holds:

- text, letters, numbers or rune-like writing anywhere;
- a border, frame, ring, circular halo or badge, or a ground that is not
  full-bleed;
- a brown-dominant palette, or surfaces outside the palette other than the
  spell's light;
- the subject unreadable at 40 px: too small, too busy, or the same value as
  its ground;
- the ground not its role's colour, or a stripe or tab carrying the colour;
- a character, face or portrait as the subject, or a likeness to another
  game's icon.

### Pipeline

1. The ability names its icon in data: `icon_id` (lowercase words joined by
   hyphens; [ABILITIES.md](ABILITIES.md) §3), required on every ability of a
   playable roster class and every shared ability; a passive's `icon_id`
   (required on a playable roster class's), a weapon's `attack.icon_id` and
   a class's `emblem` (§2.2) are icons too.
2. Regenerate the manifest: `ARENA_WRITE_GENERATED=1 cargo test -p arena-sim
   --test spell_tables` writes `assets/icons/manifest.json` with the spell
   tables.
3. Generate the master into `assets/icons/source/<class>/<icon_id>.jpg`
   (gitignored) with the prompt template, and check it against the rejection
   checklist.
4. Prepare: `uv run --no-project --with pillow --with numpy python
   scripts/prepare_icons.py [icon_id ...]` writes
   `assets/icons/spells/<icon_id>-{128,256}.webp`. It fails, naming the file
   to make, when an icon of the manifest has no master (`--check` only checks).
5. Commit the WebP files (never the masters), record provenance in
   [assets/README.md](../assets/README.md) and a pending entry in
   [UI-REVIEW.md](UI-REVIEW.md). The page shows the icon wherever the spell
   appears; a spell whose icon is not prepared shows its text symbol.

## Spell visuals

Every spell's look in the arena comes from one registry,
[`assets/data/visuals.toml`](../assets/data/visuals.toml)
([ADR 0122](decisions/0122-spell-visuals-registry.md); status: proposed,
pending the user's review in [UI-REVIEW.md](UI-REVIEW.md)). An ability names
its look with `vfx_id` in its class file
([ABILITIES.md](ABILITIES.md) §3); one without draws its school's default.

- **Parts.** A look is built from a few reusable parts, each optional: a
  `cast` glow on the caster's hand while a timed cast or channel runs (a
  brief flash for an instant cast); a `projectile` (a soft star `orb` or a
  `shard` diamond) flying from the hand to the target when a single-target
  spell lands on another unit (a hit, a heal, an aura or control, an
  interrupt), or instead a `beam` on hits (the forking `lightning`); an
  `impact` burst of shards on the unit it lands on (optionally smaller on each pulse over time); `aura` motes
  circling a unit while it bears the spell's aura; a `ground` star glyph
  inside a ground area's ring; and a movement `trail` (or a teleport's
  streak). Every number (sizes, speeds, durations, counts, brightness, the
  caps on effects at once) is in the file.
- **Colour.** Parts are tinted by the ability's school: two palette swatches
  per school (`core`, `glow`) in the registry's `[schools]` table, from
  [docs/palette.json](palette.json) only; `brightness` above 1 feeds the
  bloom. Only the lightning keeps its own blue. The ground areas' rings
  keep the side colours (teal yours, ember the enemy's): the glyph adds the
  school inside them, never replaces them.
- **Shapes.** Stars, diamonds, ribbons and star glyphs: no plain circles or
  rings beyond the ground areas' own (a gameplay outline). No new lights:
  everything is additive and unlit in one mesh, the same in the WebGPU and
  WebGL2 builds.
- **Per class (Phase 3, step e).** Each class adds its own looks (for
  example `vfx.rift-tear`) and names them from its abilities; a look shared
  by several abilities is fine. A new kind of part (a new mesh or shader) is
  a code change: add it to the registry's parts, keep it data-driven and
  palette-tinted, and record it in the ADR.
- **Weapons, swings, tints and clips** ([ADR 0127](decisions/0127-class-weapons-swings-tints-and-clips.md),
  proposed). A look may carry its own `tint` (two palette swatches instead
  of its school's, so one school's abilities differ: the Gladiator's bleeds
  are ember, its sand pale sand and gold, its parry steel) and a `clip`
  (`attack` or `cast`) its caster plays on an instant cast or a weapon swing.
  A `swing` part sweeps a weapon's arc around the caster (`tilt` turns it
  from a level sweep to an overhead chop; `spin` turns it through a
  channel). `[classes.<id>]` names the class's weapon model in hand and its
  swings' look; a class without one goes empty-handed (the user's decision
  2026-12-13).
- **Clips the kits lack** (step e found them for the Gladiator; record each
  class's in its UI-REVIEW entry). Make the **two-handed swing first** (the
  auto attack and most strikes; the user's decision 2026-12-13), the rest in
  no set order: an overhead chop
  (strikes play the unarmed Attack punch), a spin (Millwheel's channel
  plays the cast clip), a leap (Vaulting Strike plays the run, with no
  height), a charge (Headlong plays the run), a roar, a guard pose and a
  drink (each plays the cast gesture). A new clip is a kit build change
  (`build_kit.py`, ADR 0053) and a `Clip` in `character_animation.rs`.
  The Nightblade's step e adds, in no set order after the two-handed
  swing: a **one-handed (dual-wield) slash** alternating hands (its auto
  attack and Blade strikes play the Attack punch), a **throw** (Crescent
  Toss and Pinned Shadows play the Attack punch), a **stealth crouch** or
  hood-draw for Draw the Veil (it plays the cast gesture), a **blink**
  step for Shadeslip and a **sprint** for Moonrun (both play no clip; the
  run plays from the movement), a **guard** with two blades crossed for
  Crossed Blades and a **spin** for Twilight Reel (shared with
  Millwheel's).
  The Sunwarden's step e adds, in no set order after the two-handed
  swing: a **one-handed hammer swing** (its auto attack and hammer blows
  play the Attack punch; Anvilfall and Sundown want an overhead chop, the
  same one the Gladiator lacks), a **chain throw** (Chainbite, Shackle
  Wrap, Hobbling Chain, Chain Haul, Chainvault and Rescue Chain play the
  Attack punch; a pull-back for the hauls), and a **sprint** for Kindled
  Stride (no clip; the run plays from the movement). Its Radiant self arts,
  Ember Mend and Hearthring play the cast gesture.
  The Necromancer's step e adds: a **scythe sweep** for Reaper's Crescent
  (it plays the Attack punch), a **two-handed raising gesture** for
  Gravetide and Grave Wardens, an **ash dash** for Ashen Flight and a
  **march** for Funeral March (both play no clip). Every other spell plays
  the cast gesture. Its Ghouls play the Attack punch on the placeholder
  summon body; a **ghoul claw** and a **crouched run** come with a Ghoul
  model.
  The Riftcaller's step e adds: a **rift tear** (two hands pulling the air
  apart) for Score the Air, Seamrend and Misplace, a **push** for Repulse
  Seam, a **step through** for Stepthrough and a **slide** for Frictionless
  (the last two play no clip). Every other spell plays the cast gesture.
  The PlagueDoctor's step e adds: an underarm **throw** for its darts,
  phials and Fume Flask, a **censer swing and leap** for Censer Vault (it
  plays no clip; the run plays from the movement), a **bell ring** for
  Plague Bell, a **drink** for Quicksilver Tonic and Mithridate (shared
  with the Gladiator's), and a **pod burst** for Choke Spores. Every spell
  plays the cast gesture until then.
  The Bloodbinder's step e adds: a **wrist cut** (a short draw of the
  off hand across the wrist, the health-cost tell, for every spell paid in
  health), a **two-handed offering** (cupped hands raised) for Vital
  Offering and Red Wellspring, a **hook throw** and **pull back** for Vein
  Hook, a **clench** (a fist closing at the chest) for Heartseize and
  Curdle, a **thread toss** for Kinbond, a **step along the thread** for
  Threadwalk and a **sprint start** for Quickened Pulse (the last two play
  no clip). Every other spell plays the cast gesture.
  The Tidesinger's step e adds: a **sung cast** (both hands lifted, the
  head back, for its Song spells: Lilting Rill, Floodtide Canticle as a
  loop, Shoalsleep Air, Clearing Refrain), a **two-handed sweep** (palms
  pushing outward) for Spindrift Ring and Rolling Breaker, a **beckon**
  (an arm drawn in) for Drawn Ashore, a **whip crack** for Saltlash, a
  **melt** (sinking into a crouch) for Sink Beneath, a **surf ride** for
  Wavecrest Glide and a **splashing run start** for Flowing Stride (the
  last three play no clip today). Every other spell plays the cast
  gesture.
  The Wildkeeper's step e adds: a **call or point** (an arm flung toward
  the target, or a whistle) for the hound commands (Sharp Bark, Bowl Over,
  Bristling Howl, Send the Hound, Gnaw Away, Stand Over), a **two-handed
  lift** (palms rising from the ground) for Heaving Roots, a **sinking
  crouch** for Sink to the Roots and a **drink** for Sap Draught (Sink to
  the Roots, Trade Ground and Loping Stride play no clip today). The
  hound needs its own **bite**, **leap**, **rear and howl**, **run** and
  **idle** once it has a model. Every other spell plays the cast gesture.
- **Weapons the classes lack** ([ADR 0127](decisions/0127-class-weapons-swings-tints-and-clips.md)).
  **Done (2026-12-18):** the Nightblade holds a pair of curved daggers, the
  Moonlit Voidblade, one model in both hands (`weapon` and `weapon_left`).
  It needs its own idle, jump and landing: in the shared ones the held blades
  cut into the legs.
  **Done (2026-12-27):** the Sunwarden's two-handed hammer, the Sunface Hammer.
  Still missing: its chain, below.
- **The Riftcaller's Tear** ([ADR 0127](decisions/0127-class-weapons-swings-tints-and-clips.md),
  [ADR 0117](decisions/0117-ground-anchors.md)). A Tear is drawn as the
  shared anchor sliver (its edge in the viewer's side colour) with a
  white-blue core and a few drifting sparks (`[anchors.tear]` in
  `assets/data/visuals.toml`). A seam of its own (a hanging vertical rip in
  the air, white-blue light with a violet rim, about 2 m tall; palette
  colours, no brown) could be a procedural mesh or an effect, not a model;
  a Meshy model would be a paid generation: **ask the user first**. The
  Riftcaller itself holds its split staff (2026-12-27).
- **The Necromancer's Ghoul** ([ADR 0127](decisions/0127-class-weapons-swings-tints-and-clips.md),
  [ADR 0110](decisions/0110-summons-and-pet-ai.md)). The Ghoul is drawn as
  the placeholder summon body (its team's colour at 0.75 scale) with two
  faint teal eye motes (`[units.ghoul]` in `assets/data/visuals.toml`). A
  model of its own (a crouched, starved, pale ghoul, ribs showing, palette
  greys and bone, no brown; rigged to the kits' skeleton or its own) would
  be a paid Meshy generation and rig: **ask the user first**. The
  Necromancer itself holds its scythe (2026-12-27).
- **The casters' weapons** ([ADR 0127](decisions/0127-class-weapons-swings-tints-and-clips.md)).
  Since 2026-12-27 each caster holds one and never swings it: the
  Necromancer a scythe, the Tidesinger a bell staff, the Wildkeeper a crook,
  the PlagueDoctor a vial cane, the Bloodbinder a needle and the Riftcaller a
  split staff (`scripts/weapons/build_class_weapons.py`). They stand up in the
  hand over clips posed with empty hands (`staff_carry.rs`). Wanted, not made:
  a **staff idle, run and strafe** with the second hand on the shaft at times,
  a **cast with a staff** (raised, and its foot set on the ground), a **jump
  and landing** that keep it clear, a **scythe sweep** for Reaper's Crescent
  (it plays the unarmed Attack punch), and **drawing and putting away** over
  the shoulder.
- **The Tidesinger's water** ([ADR 0127](decisions/0127-class-weapons-swings-tints-and-clips.md)).
  Its signature tells are effects, not models: the beat's ring of pearl
  droplets under her (`tempo.beat`), Floodtide Canticle's turning column of
  water, Dragging Eddy's whirlpool glyph and the cast footprints of Brimwater
  and Rolling Breaker (`ground_areas.rs`). Proposed, not made: a **water
  surface for Sink Beneath** (a flat rippling disc of the deep sea,
  `cerulean-1` under foam, about 1.5 m across, a procedural mesh or
  shader, not a model) and a **curling wave** for Wavecrest Glide and
  Hollow of the Wave (a procedural sheet of water, palette colours, no
  brown).
- **The Nightblade's shade** needs no model: since 2026-12-18 it is its
  owner's own body drawn as a shadow ([ADR 0111](decisions/0111-companion-relays-and-mirror.md),
  amended).
- **The Wildkeeper's Rootbound Hound** ([ADR 0127](decisions/0127-class-weapons-swings-tints-and-clips.md),
  [ADR 0111](decisions/0111-companion-relays-and-mirror.md)). The hound
  is drawn as the placeholder summon body (its team's colour at 0.75
  scale) with two lichen-green eye motes, low (`[units.rootbound_hound]`
  in `assets/data/visuals.toml`); its bite, leaps, regrowth, the order
  signs above it and the order marks its keeper sees are effects (shield
  and fang icons over it would replace the signs). Proposed, not made: **a hound
  model**, a long-legged hound of black bark and moss with lichen-green
  eyes (docs/classes/wildkeeper.md; palette `night`/`obsidian` for the
  bark, `leaf-1` to `-3` for the moss, `leaf-6` eyes, no brown), four-legged
  and rigged to its own skeleton (the kits' skeleton is a biped), with
  the clips above. A Meshy model and rig would be a paid generation:
  **ask the user first**. The Wildkeeper itself holds its crook
  (2026-12-27).
- **The PlagueDoctor's flask, censer and bell** ([ADR 0127](decisions/0127-class-weapons-swings-tints-and-clips.md)).
  The kit throws flasks, swings a brass censer and rings a hand bell
  (docs/classes/plaguedoctor.md); no such model is shipped: it
  holds its vial cane (2026-12-27). Without Meshy, the nearest existing source is
  the repository's CC0 Quaternius props: `Potion_1` and `Potion_4`
  (`assets/quaternius/props/Exports/glTF/`) could become a held flask
  through the finished-weapon build (`scripts/finished_kit/weapon_build.py`,
  shipped by `scripts/prepare_weapon.py`) recoloured to palette swatches
  (glass in `leaf`, metal in `stone`/`gold-4`, no brown), pending the
  user's choice. No censer or bell prop exists.
- **The Sunwarden's chain** ([ADR 0127](decisions/0127-class-weapons-swings-tints-and-clips.md)).
  It holds a **two-handed hammer** (the user, 2026-12-27; built by
  `scripts/weapons/build_sunwarden_hammer.py`) and still swings it with
  shared clips: a slow two-handed swing of its own is wanted. The
  **heat-blackened chain** of docs/classes/sunwarden.md does not exist, so
  chain throws are drawn alone. A chain that reaches its target (5–20 m) is a
  drawn effect, not a held model.
- **Review.** Each new look gets a pending entry in
  [UI-REVIEW.md](UI-REVIEW.md) saying how to trigger it (practice spells,
  `/dev/match?classes=`), to be judged in both browser builds.

## Definition of done (per asset)

- It meets the quality bar at combat distance and in the customizer close-up.
- It is within budget, uses the kit skeleton, and holds up in every clip
  (no stretching, poke-through or seams).
- A weapon marks its `Glow` part (Pipeline, step 4).
- Its colors are graded to the palette.
- Its provenance is recorded, it was made on a paid Meshy plan, and it was
  never posted to the Community page.
- A human has reviewed it in the browser; until then it is recorded as
  pending.
