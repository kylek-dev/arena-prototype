# ADR 0040: Character customization from Quaternius kits

Date: 2026-11-14. **Status: accepted for local integration; not shipped since
2026-11-25**, when [ADR 0053](0053-finished-character-kits.md) made its finished
kits the only ones the game offers (the build code here stays). Built at the user's
request for "a character customization screen where I can view my character up
close and I can select different customization options available in the packs
… all the options available, gender, hair, eyes, etc". Human browser review is
pending.

## Problem

The player was one pre-baked GLB (ADR 0033/0034): the female base wearing the
Ranger outfit with bun hair. The installed packs contain much more: a male
base, eight rigged hairstyles/brows/beard, Ranger and Peasant outfits for both
bodies (with a hood), alternate outfit colours, light/dark underwear textures
and, locally, four QAL elf/orc bodies with their own hair, horns, eyes, skin
variations and a "Size" morph. Baking one GLB per combination is impossible.

## Decision

**Kits, built offline.** `scripts/character_kits.py` (standard library; reuses
the ADR 0033 retargeting/compaction) writes one GLB per body to
`web/public/assets/characters/kits/`: human female/male always, elf/orc
female/male only when the Git-ignored races pack is installed. Each kit holds
the skeleton, the same ten retargeted UAL1/strafe clips and *every* compatible
part as a separately named node (`Hair_*`, `Eyebrows_*`, `Hair_Beard`,
`Ranger_*`, `Peasant_*`, `Race_Hair`, `Race_Horns`). Materials are renamed to
slots (`Skin`, `Skin_Hands`, `Hair_1`, `Hair_2`, `Hair_Fantasy`, `Eyes`,
`Ranger`, `Peasant`). `character.json` gains a `kits` manifest of groups,
options, covered regions and texture variants; the model id is
`quaternius-kits`.

- **Body regions.** The human base body is split (index-only, shared vertex
  data) by each triangle's dominant bone into `Body_Head/Torso/Hips/Arms/
  Thighs/Calves/Shins/Feet`; calves split at 0.45 m between the lowest trouser
  hem (0.40 m) and highest boot top (0.56 m). Each outfit piece lists the
  regions it hides, so any mix of pieces shows skin exactly where nothing is
  worn. The hood also hides hairstyles.
- **Bind poses.** Parts must share joint names, order and hierarchy, but may
  differ slightly in bind pose: a part whose inverse bind matrices differ gets
  its own skin over the same joints. The male outfits/beard/brows share a bind
  pose that differs from the male base by up to 2.4 cm in the limbs, so the
  male kit adopts theirs for the skeleton and the body keeps its own skin.
  Hairstyles and brows are weighted only to `Head`, so every hairstyle works on
  every body (offset kept relative to the head bone).
- **Colours.** Human hair atlases are near-white and tinted at runtime (16
  presets). Skin is tinted (9 presets over the source tone). Eye colours are
  new textures: `arena-textures iris RRGGBB` recolours only the iris of the CC0
  brown eye (pupil, sclera, highlight preserved); elf/orc eyes are added when
  the races pack is installed. Outfit colour variants (Ranger 3, Peasant 2),
  light underwear and race skin/hair variations are separate bounded PNGs
  loaded only when chosen.
- **One scale.** All kits use the previous dressed-female scale, so bodies keep
  their authored relative heights (male taller); sole is the bare body's.
  *Superseded 2026-12-21: each body is drawn its race and sex's height (see
  the amendment below).*

**Runtime.** The browser resolves the saved look against the manifest
(`web/src/domain/appearance.ts`) into a render spec: kit path, visible part
nodes, per-slot tint/texture, morph weight. `arena-client/src/appearance.rs`
only applies it: named node visibility, per-mesh material copies (the shared
glTF asset is never modified), `MorphWeights`. Changing body/ancestry loads the
other kit; the current one stays visible until the new one is ready and
styled, and a kit replaced before it finished loading is discarded. Spec paths
must stay under `characters/`; malformed specs are ignored whole.

**Start screen.** When kits are installed, the arena opens (after loading) on
a start screen that frames the saved character with two choices: **Enter the
arena** or **Customize character**. Customizing is optional. In the
customizer, **Save** returns to the start screen and **Enter the arena** starts
play directly; entering always begins a fresh round. Gameplay input waits
while the start screen is up.

**Customizer.** Also reachable during play from Menu → Customize character
(closed with Done or Escape). A right-hand panel (Body / Head / Outfit,
Randomize, Reset) hides the combat HUD; the camera frames the player from the
front, character left of the panel. Drag turns it; the wheel or the floating
Full body / Face buttons zoom. Walls still shorten the boom but never below
0.6 m. Movement, attacks and jumps are ignored while open. Choices save on
the device immediately (`arena.appearance.v1`). The UI shows only
player-facing names (no asset ids, file or licence details).

## Consequences

- Presentation only: no simulation, collision or rule changes; other units
  stay procedural.
- Human kits are about 13 MB each (previous single model 9.2 MB): they carry
  both outfits and every hairstyle. Only the chosen kit is downloaded; variant
  textures load on demand. Hidden parts are not pre-warmed, so the first
  showing of a piece may compile a pipeline.
- Git now tracks 39 more CC0 Quaternius source files (~76 MB) the kits read.
- Elf/orc kits come from the QAL races pack. They are built only from a local
  install and never committed; the GLB and manifest say QAL. Assess packaging
  before publishing a build that includes them. Outfits are fitted to human
  proportions, so race kits have no outfit slots.
- Supersedes the single `quaternius-female.glb` output of ADR 0033/0034, whose
  default look the default appearance reproduces (hair is now tinted auburn
  instead of the untinted grey atlas).

## Amendment: heights by race and sex (2026-12-21)

**Status: accepted at the user's request; human browser review pending.** The
user found the characters too tall: under the one shared scale (1.0656) the
male kits stood about 1.93 m and the female ones 1.89 m, almost the same. A
man is now drawn **6 ft (1.83 m)** and a woman **5 ft 8 in (1.73 m)**, sole to
bare crown, and the undead as tall as the living of their sex.

- **Heights are data.** `[body.heights]` in `assets/data/visuals/shared.toml` gives
  each race (a kit's `ancestry`) a `male` and a `female` height; a race without
  an entry (the blood and night elves to come, until they get theirs) is drawn
  as tall as a human. `[body] stature = 1.9` names the body every other height
  on a unit in that file is written for.
- **Each kit's own scale.** The manifest no longer carries a `scale`. The
  page hands the engine each kit's measured rest `sole` and `top` (kit.json)
  with its `ancestry` and `body`; `arena-client` scales it by
  `height / (top - sole)`: the male kits 1.83 / 1.8098 (1.0112), the female
  1.73 / 1.772 (0.9763). The customizer preview, the hub and every match use
  the same path, so they agree.
- **What sits on a body follows it.** Each unit's height over `stature`
  multiplies the body points (`chest`, `head`, `hand`, `[body.hands]`), the
  looks' `aura`, `trail` and `swing` heights, an emitter's `offset` up from a
  body point, the lightning's struck chest and fallback hand, the link tether
  and relay thread ends, the nameplate and combat text anchor (2.25 m on the
  file's body), the hover box (1.95 m) and the customizer's framing. The camera
  pivots on the followed body's chest and eyes as shares of its height (eyes
  92%). Weapons and gear ride the kit's bones and sockets, so they scale with
  it, the Nightblade's daggers on the back and the closed hand-hold of
  ADR 0140 included. Units drawn without a kit (summons, the procedural
  stand-in while a kit loads) keep the file's 1.9 m body. The ground anchor's
  wound stands on no unit and keeps its 1.95 m, a little over the tallest
  body (a test holds that).
- **The rules do not change.** Collision, reach, hit size and projectile
  heights stay in `arena-sim` and the server; this is presentation only.
- **Evidence.** `appearance::tests::every_shipped_kit_is_drawn_its_table_height`
  measures all four shipped kits at their table height within 1 cm;
  `spell_vfx::tests::cinematic::effects_on_a_body_sit_as_high_as_it_is_drawn`
  places a blow's chest, a crown over the head and the hand on 1.9, 1.83 and
  1.73 m bodies; the camera, nameplate and hover tests cover the rest.
