# ADR 0150: Weapon glows

The forge left the Inventory window ([ADR 0192](0192-one-home-for-each-thing.md), 2026-12-24).

How the shell, halo, trails and shed particles look is replaced by [ADR 0180](0180-infusions-burn-in-soft-air.md) (2026-12-22): the blade burns in its colour and a soft round light, never a copy of its outline, fills the air round it. The descriptions of the look below are history; the rest stands. How the infusions look and are built today is [ADR 0200](0200-each-infusion-its-own-shape.md).

Date: 2026-12-21. Status: accepted in its design by the user (decisions below); the look awaits their judgement in the game. Built: the look, owning a glow, the forge, and wearing one on your own fighter. Not built: the shop, and other players seeing your glow. Amended 2026-12-21 by the user: every weapon marks the part that glows, and the glow draws exactly that part (below). Amended again 2026-12-21: infusions, a light, particles, twelve new looks and icons (below), pending the user's look.

Date: 2026-12-21. Status: accepted in its design by the user (decisions below); the look awaits their judgement in the game. Built: the look, owning a glow, the forge, and wearing one on your own fighter. Not built: the shop. Amended 2026-12-21 by the user: every weapon marks the part that glows, and the glow draws exactly that part (below). Amended 2026-12-21 overnight: other players see your glows (below, and ADR 0151).

## Context

The user wants enchant-style light on a held weapon, as a cosmetic: the blade lit along its shape, brightest at its edges, a soft light round it, and a wisp of trail when it moves. A WoW screenshot was the reference for the style only: a curved blade in hot magenta with a dark smoky trail, and icy blue light on the other weapon. No assets, textures or names are taken from it. A glow must be had four ways: applied to a weapon a player owns, won as a random drop, bought in the cosmetic-only shop (ADR 0087), and crafted.

The economy (ADR 0090) already has owned cosmetic items, drops by rarity and duplicates salvaged into Materials. There is no shop, no crafting and no item store for weapons: a class has one weapon model per hand (`assets/data/classes/*.toml`).

## Decision

### The look

- **Drawn again over the weapon, the way Shade is.** Each mesh of a held weapon's glowing part gets two more draws in the custom glow material (`crates/arena-client/src/weapon_glow.rs`, `weapon_glow.wesl`). The part is the one the weapon model marks as its `Glow` (amended 2026-12-21, below), all of it; nothing is cut away.
  - **A shell** 1.5 mm out along the smoothed normals. It covers the steel with the glow's colour, lightest along both cutting edges and the silhouette. The edge line is torn by noise and broken in places, not an even glass rim, and the light creeps up the blade.
  - **A halo** pushed out a few centimetres and tapered to the tip. It is soft at the silhouette and breaks into drifting smoke.
  - Both use premultiplied alpha with real cover, so they read on the pale floor (the spell-vfx taste rule). Both are cheap: no shadows, no prepass, and one material per glow and pass, shared by everyone.
- **A trail while the blade moves.** The glowing part's heel and tip are recorded while the tip moves faster than a data speed. They feed the same wake ribbons that blade swings and spells use (ADR 0144, `spell_vfx/fx/wake.rs`), scaled by the blade's length. A glow names its trail emitters, usually a dark smoke under a thin line of its own light. A still weapon has no trail.
- **Seen in both builds.** The shader uses only what WebGL2 has. It was filmed on the GL backend natively; neither browser build has been looked at yet.
- **Every number is data.** The looks are `[glows.<id>]` in `assets/data/visuals/infusions/`, a file each, beside the emitters their trails use. That folder holds the colour swatches (from `docs/palette.json`), the brightness of body, edge, rim and halo, the halo's width in metres, cover, how torn the edge is, flow, pulse, trail emitters and speed. Where it glows is not data there: it is the weapon model's `Glow` part. The registry checks all of it when it loads:
  - swatches exist;
  - values are in range;
  - trail emitters are ribbons that die within the wake's life.
  The VFX lab reloads the file while it runs, natively.

### The four samples

| id | name | rarity | look |
|---|---|---|---|
| `glow-ember-temper` | Ember Temper | uncommon | forge-gold edge on ember, a faint light trail |
| `glow-rime-whisper` | Rime Whisper | rare | icy sky blue, white edges, a mist and light trail |
| `glow-crimson-oath` | Crimson Oath | epic | hot magenta/crimson, a dark smoky trail with light in it |
| `glow-hollow-star` | Hollow Star | legendary | deep violet, white-hot edges, a long dark trail |

### Owning, wearing and the sources

- **A glow is an item** of the economy's catalogue (`crates/arena-world/src/economy/catalogue.json`), of kind `weapon_glow`, under the same id as its look. A client test keeps the two lists equal. It drops like any item at its rarity, and a duplicate is salvaged into Materials as any item is.
- **Worn per weapon, not per character.** It is worn on `<class id>.main` or `<class id>.off`. One owned glow may be worn on any number of weapons. The world keeps it in `worn_glows (account, weapon, glow)` (migration 2 of the economy's database), and only a glow the account owns can be worn. `POST /api/glows {weapon, glow | null}` wears one or takes it off, within a limit of its own per account (60 at once, then two a second), and `GET /api/inventory` lists them under `glows`. Deleting an account forgets them.
- **The sources, through one door.** `EconomyStore::acquire(id, account, item, source)` gives an item from a source and pays its price from the wallets, in one transaction, with the same idempotent ledger as drops.

| Source | Status |
|---|---|
| **Won** | Built: an ordinary drop. |
| **Crafted** | Built: the forge. `Source::Forge` costs the item's `forge` price in Materials (60, 160, 480, 1600 by rarity), legendaries included. `POST /api/forge {item}`; the Inventory window's Forge lists each glow with its rarity, price and whether it is owned. |
| **Bought** | Hook only: `Source::Shop` is allowed for items marked `shop`, and never for a legendary. Its price is zero and there is no route, because there is no shop and no paid currency (ADR 0087). |
| **Applied** | Built as wearing (above). A weapon is a class's hand, because there are no weapon items. The Inventory window's Weapon glows section picks a glow, or none, for each hand of the class being played. |

## What is missing

1. **Other players do not see it** (built since: see the overnight amendment below). Your own fighter wears your glows everywhere: the page reads them from the inventory when you log in and puts them in your render spec, as `{"<class id>.<hand>": id}`, and the client picks the class you play. Everyone else's fighter shows none. Showing them needs a protocol change, and another branch is moving the protocol to 50, so it waits. The design:
   - a worn glow travels with the look (`WireAppearance.groups`, as `glow-main` and `glow-off`, for the class the seat plays);
   - the world relays a look as the client sends it, so the door signs the worn glows into the ticket and the world strips any it did not sign.
2. **No shop.** `Source::Shop` exists, but there is no route and no screen. It needs a paid currency and a payment provider: a separate decision.
3. **Your own glow, before the inventory is read.** It shows a moment after logging in. A guest has none.
4. **Only class weapons.** Weapon items, skins or transmogs would change "a weapon" from a class hand to an owned item. `worn_glows.weapon` is text, so that can move.
5. ~~**The halo does not light the world.**~~ Superseded by the later amendment of 2026-12-21: a point light without shadows sits on the marked part.

## The user's decisions (2026-12-21)

1. **Both the forge and the shop, eventually; the forge first.** The forge is built. The shop waits for a currency.
2. **The names stay:** the economy's rarity names, and Ember Temper, Rime Whisper, Crimson Oath and Hollow Star.
3. **One glow per weapon**, as built: each hand of each class wears its own.
4. **Legendaries can be crafted**, at 60, 160, 480 and 1,600 Materials from uncommon to legendary.

## Amendment (2026-12-21): every weapon marks the part that glows

In the game the glow did not cover the whole blade: it was cut at a guard height per weapon (`[blades]` in `assets/data/visuals/`) and faded in over the first tenth above it. The user does not want the blade worked out at all. Their decision, the pattern for every weapon from now on:

- **Every weapon model marks the part that glows as its own named part.** For a blade that is the whole blade, tip to guard. A staff marks the part that shows where to glow: its head, crystal or the like, judged per staff.
- **The glow draws exactly that part**, all of it, and nothing else. There is no guard height and no calculation of where the blade is.

The convention:

- The glowing part is one or more mesh nodes named **`Glow`**, or **`Glow.<anything>`** (Blender numbers a second one `Glow.001`; a part renamed from a multi-part export keeps its description, `Glow.Dawn swept blade`). It is a child of the weapon's root node (in a flat export, one of its roots), keeps the weapon's own material and is drawn as ordinary steel: the weapon looks the same without a glow.
- **Finished weapons** (`assets/weapons/<id>/<id>.glb`) are marked by `scripts/weapons/mark_glow.py` in headless Blender, by a rule per weapon chosen once while preparing the asset: the faces above the guard joined to the tip's, with the blade's steep foot down into the guard. They are split off, not copied: no face is drawn twice, no vertex moves, the root, origin and material are unchanged, and the textures are the same bytes. Normals are rewritten by Blender's glTF round trip to within 0.0015 (under 0.1°). Marked so: the Gladiator greatsword (the blade from the crossguard's top to the tip, 1,460 of 5,000 triangles since 2026-12-26) and the Moonlit Voidblade (the curved blade from the guard's hub to the tip, its crescent base between the guard's horns included, 742 of 5,000 since then).
- **Weapons built from multi-part exports** rename their glowing nodes in `scripts/prepare_weapon.py` (`GLOW_PARTS`), leaving the sources untouched: Verdant Eclipse's two blades whole, with the jade faces, emerald channels, filaments and sigils laid on them; Aetherthorn's six-sided power crystal. Neither is held in a hand today (both are back-mounted cosmetics), so neither is drawn with a glow yet.
- **The client measures the marked part, not the weapon.** Its vertices' place along the part (0 at the end nearer the grip, 1 at the tip) comes from the part's own extent along its longest axis, their nearness to the edge from its second longest, and the trail's heel and tip from the same. The shell covers the whole part from the guard; only the halo rises quickly out of the guard.
- **A weapon without a `Glow` part shows no glow** and logs one warning. `prepare_weapon.py` refuses to ship one, and two tests fail on one: the client's (every finished weapon and every model a class holds) and `tests/unit/test_prepare_weapon.py` (every shipped weapon, the adapters' included).
- The step is in `docs/ART-PRODUCTION.md` (Pipeline, step 4) and its definition of done.

Stills of each weapon with its marked part highlighted (Cycles on the CPU) await the user's approval; the glow on the marked parts awaits their judgement in the game.

## Amendment (2026-12-21, later): infusions, a light, things that leave the blade, sixteen looks and icons

Players call weapon glows **infusions**; the renaming of the page's words belongs to another branch (the inventory window is not touched here). The code, the data and this record keep "glow": `[glows.*]`, `weapon_glow.rs`, the `weapon_glow` item kind.

### A light on the hand, the arm and the floor

- A glow with `light = { brightness, range, flicker, flicker_rate, at }` puts one **point light without shadows** at its weapon's marked `Glow` part, `at` of the way from heel to tip, in its glow colour. Its brightness is in the effect lights' unit (1 is `LUMENS`, 400,000 lm) and flickers by `flicker` (0 to 1) at `flicker_rate` a second. It is hidden whenever the blade is (Shade, hidden fighters), and despawned with the glow's draws.
- **Both builds.** WebGL2 keeps one shadowed directional light (ADR 0067) but clusters point lights (204 in Bevy 0.20's WebGL2 limit, the same path the effect light pool, `spell_vfx::fx::LIGHTS`, already uses). Twelve fighters with two glowing hands is 24 lights, all without shadows. The point light replaces item 5 of "What is missing" ("the halo does not light the world").
- **No position is worked out.** The light, and everything below, sits on the marked part as measured from itself (the amendment above): its heel, tip, and its width at each height.

### Things that leave the blade, from our own effects

All four are emitters of `assets/data/visuals/` run by the CPU effect system (`spell_vfx/fx.rs`), the same in both builds (no GPU compute, so no bevy_hanabi):

- **`shed`**: particle emitters born anywhere on the blade's line (`from`/`to`, 0 the heel, 1 the tip) at their `rate` for a 0.6 m blade, more on a longer one. `Spawn::Line` gained a `radius`: a particle starts that far off the line and, with `direction = "in"`, is pulled back to it (motes drawn into the blade). Sparks, embers, cinders, ash, drops, glints, wisps, motes and smoke.
- **`studs`**: `count` mesh or sprite pieces on the blade's two edges, sides in turn, unevenly apart, leaning toward the tip, each where the marked part is as wide as it is there (Geodeheart's crystals).
- **`orbit`**: `count` orbs circling the blade's line `radius` m out, each at its own pace, phase and height (Wandering Moons).
- Studs and orbs are sized by the blade's length over 0.6 m, within 0.55 to 1.25 (smaller on a dagger than on a greatsword); shed rates rise with the square root of the same.
- **`strike`**: every `every` s, by `chance`, a one-off arc from the tip to the ground within `reach` m (Thunder Vein): ribbons along it, a splash where it lands.

The registry checks each list's kinds, that a shed emitter is born on the line in the world, spans, counts (12 studs, 6 orbs) and ranges, as it checks the rest.

### The shader moves twelve ways

`weapon_glow.wesl` now draws a `pattern` per glow over the shell: `streaks` (the first four; now three octaves of noise), `storm` (jagged arcs crawling and jumping), `frost` (rime with crystals creeping up and back), `void` (a black core that eats the light inside a torn bright outline), `molten` (a cracked crust over pulsing light), `runes` (glyph strokes climbing the middle, flaring in turn), `venom` (ooze, rings, beads running down the edge), `crystal` (facets, seams and glints), `spectral` (a see-through flame flowing up), `radiant` (rays and a steady warm light), `smoke` (a dark blade rolling with smoke) and `sheen` (a polish sweeping up). Every glow also has `surge` (a band of light climbing the blade now and then), `dark` (the halo darkening toward the accent: smoke that eats light) and `drift` (the halo's smoke rising or falling). The shader keeps to what WebGL2 has; bloom is `graphics::weapon_bloom` as before.

### Sixteen infusions

The first four keep their names and colours and gain a light, a surge and what they shed. Twelve are new. Prices are the forge's by rarity (4× the salvage value): common 20, uncommon 60, rare 160, epic 480, legendary 1,600 Materials. Legendaries are never sold.

| id | name | rarity | how it moves |
|---|---|---|---|
| `glow-whetstone-gleam` | Whetstone Gleam | common | cold bare steel, a sheen sweeping up now and then, a glint or two |
| `glow-ember-temper` | Ember Temper | uncommon | forge-hot edge, sparks lifting off, a warm light on the hand |
| `glow-adders-weep` | Adder's Weep | epic | wet green poison, beads running down the edge, drops falling from the blade and tip, a thin fume |
| `glow-ashen-shroud` | Ashen Shroud | rare | a dark blade in slow rolling smoke, ash drifting off, embers winking on the edge |
| `glow-rime-whisper` | Rime Whisper | rare | ice-blue breathing light, white edge, mist sinking, cold glints falling |
| `glow-scrivened-steel` | Scrivened Steel | rare | gold glyph strokes climbing the middle, flaring in turn, gold motes rising |
| `glow-hoarfrost-creep` | Hoarfrost Creep | rare | rime growing up from the guard and falling back, cold mist spilling down |
| `glow-cinder-fissure` | Cinder Fissure | rare | black crust cracked over pulsing molten light, cinders and heat smoke |
| `glow-crimson-oath` | Crimson Oath | epic | crimson leaning magenta round a white-hot edge, embers and black wisps, a torn smoke trail |
| `glow-thunder-vein` | Thunder Vein | epic | arcs crawling and jumping, sparks spitting, now and then an arc from the tip to the ground; its light flickers with them |
| `glow-levin-edge` | Levin Edge | epic | added 2026-12-26: light green plasma over the whole blade, a white-hot middle, short arcs that snap out of it |
| `glow-geodeheart` | Geodeheart | epic | amethyst crystals standing out of both edges, faceted light between them |
| `glow-wandering-moons` | Wandering Moons | uncommon | three small pale moons circling the blade at their own pace, trailing light |
| `glow-pale-procession` | Pale Procession | uncommon | a see-through ghost flame racing up, flickering, ghost wisps rising |
| `glow-hollow-star` | Hollow Star | legendary | violet round a star-white flickering edge, starlight drawn in, a long black trail |
| `glow-starless-maw` | Starless Maw | legendary | a black blade that eats the light inside a bright torn outline, darkness pooling, motes pulled in |
| `glow-vigil-dawn` | Vigil Dawn | legendary | warm near-white radiance, rays, a band of light climbing, gold motes; the brightest light |

Every visual number is in `[glows.*]` and the `gw-*` emitters of `assets/data/visuals/`; the format comment in `infusions/about.toml` there explains each key.

### Icons

- **Path convention.** An infusion's icon is `assets/icons/infusions/<id>-{128,256}.webp`, served like the spell icons. Its catalogue item names it as `"icon": "infusions/<id>"` (a new optional `icon` field of `Item`). The world's API does not send it yet; `infusionIcon(id)` in `web/src/domain/infusion-icons.ts` gives a screen both sizes' URLs (Vite bundles them where it is imported). Showing them is the inventory window's work, on another branch. A world test fails if a glow's `icon` is not `infusions/<id>` or either file is missing.
- **Made** with Meshy image-to-image (nano-banana-2, 16 × 6 = 96 credits) from the spell icons' brief and its three style references: the same sword in each, its infusion's light on it, a dark ground in its hue. The masters are gitignored in `assets/icons/source/infusions/`; `scripts/prepare_infusion_icons.py` prepares them like the spell icons. Prompts, task ids and hashes are in `assets/README.md`.

### Checked by (this amendment)

- Films from the VFX lab (native, GL backend), every infusion on the Nightblade's daggers and the Gladiator's greatsword, from a new close camera beside the hands (`--camera blade`) and from the game camera; stills in the user's `Documents/infusions-review/`.
- Tests: a part knows its sides and its edges' places, between measured bands too (a box blade has vertices only at its ends); studs stand on both edges in turn, unevenly, leaning to the tip; shed particles are born on the blade, crystals and moons are drawn each frame, an arc reaches the ground now and then and not always; every infusion moves its own way and has a light, and the epics and legendaries shed or hold something; the registry refuses a shed emitter not on the line, a ribbon in a shed list, too many studs or orbs, an unknown emitter, spans out of order, a light out of range and an unknown pattern; catalogue icons and their files.
- Not looked at in either browser build: the WebGL2 shader compile and the light count are claimed from the code and Bevy's limits, not from a browser session.

## Consequences

- A new weapon model marks its `Glow` part (amended 2026-12-21), or it shows no glow, is refused by `prepare_weapon.py` and fails the tests.
- A new glow is a `[glows.*]` look plus a catalogue item with the same id, or a test fails.
- The wakes' pool grows from 16 to 64 ribbons, so two hands of every fighter can trail at once.

## Checked by

- Films from the VFX lab (native, GL backend): Nightblade daggers with Crimson Oath and Rime Whisper, from the side, close, standing and fighting, and from the game camera; Gladiator greatsword with Hollow Star.
- Tests:
  - a glowing part is named `Glow` or `Glow.<name>`; it is measured from itself, heel to tip, and drawn whole, a double blade from its grip out to both tips;
  - every finished weapon and every held model marks a `Glow` part, and so does every shipped weapon (`test_prepare_weapon.py`);
  - the trail records only while moving and forgets when hidden;
  - `?glow=` parses;
  - shipped glows fit held weapons;
  - catalogue ids equal glow ids;
  - render specs read glows;
  - forge prices rise with rarity and no legendary is sold;
  - weapon slots parse;
  - the store forges once, refuses when too poor or already owned, wears only owned glows, and forgets them on delete;
  - the door lists the forge with prices and refuses: too poor, not craftable, unknown, malformed, logged out, wrong origin; and a glow not owned, a weapon that is not a hand, a dye;
  - a fighter wears the glow its own class wears, and `?glow=` overrides only the player's;
  - the page reads the `weapon_glow` kind, worn glows and the forge strictly;
  - the forge screen forges, shows what was made and the Materials left, and words refusals;
  - the picker offers each hand of the class played (one for the Gladiator, none for a caster), sends the choice, and the engine's spec carries it.
- Stills of the Inventory window (headless Chromium over a fixture door; no game, no Playwright).

## Amendment (2026-12-21, overnight): everyone sees everyone's glows

Built while the user slept, with display names and titles ([ADR 0151](0151-display-names-titles-and-names-over-heads.md)), which needed the same path. This replaces the design under "What is missing" 1: the glows do not travel in `WireAppearance.groups`.

- **Signed, not sent by the page.** The door reads the account's worn glows (only items of kind `weapon_glow` in its catalogue) and signs them into the ticket with its display name and title, as `Cosmetics.glows`: `(class, off hand, glow id)`, at most one per class and hand. A seat's ticket carries only the glows of the class it plays; a hub ticket every class's. The world relays them as signed (protocol 51: `ServerMessage::Cosmetics` in a match, `Member.cosmetics` in a hub world) and never takes them from a client.
- **Ids, not looks.** A glow is its catalogue id, a few bytes. The client draws it from its own `[glows.*]` looks; an id it does not know shows nothing. No glow id is written into the protocol, the door or the page: any glow added to the catalogue and to `assets/data/visuals/` travels without a change here.
- **Into each fighter's render spec.** The page puts each other fighter's relayed glows in its spec, by `<class id>.<hand>`, as it put the player's own; the player's own still come from the inventory, at once.
- **At once in the hub.** Wearing or taking off a glow at the door sends a player in a hub world a fresh ticket the world relays (`restyle`). A match shows what each seat wore when it joined.
- **Hidden stays hidden.** A unit in shadow or hidden in stealth shows no glow (unchanged), and the relay says nothing of where anyone is.
- **Bots** wear none: their tickets carry no glows.

Not built still: the shop, the halo lighting the world.
