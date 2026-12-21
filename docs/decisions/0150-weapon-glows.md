# ADR 0150: Weapon glows

Date: 2026-12-21. Status: proposed. Look built and filmed natively; the user has not judged it yet. Owning, making and wearing a glow are built on the server; choosing one on the page and showing it to other players are not.

## Context

The user wants enchant-style light on a held weapon, as a cosmetic: the blade lit along its shape, brightest at its edges, a soft light round it, and a wisp of trail when it moves. A WoW screenshot was the reference for the style only: a curved blade in hot magenta with a dark smoky trail, and icy blue light on the other weapon. No assets, textures or names are taken from it. A glow must be had four ways: applied to a weapon a player owns, won as a random drop, bought in the cosmetic-only shop (ADR 0087), and crafted.

The economy (ADR 0090) already has owned cosmetic items, drops by rarity and duplicates salvaged into Materials. There is no shop, no crafting and no item store for weapons: a class has one weapon model per hand (`assets/data/classes/*.toml`).

## Decision

### The look

- **Drawn again over the weapon, the way Shade is.** Each mesh of a held weapon gets two more draws in the custom glow material (`crates/arena-client/src/weapon_glow.rs`, `weapon_glow.wesl`). Both draw only the blade part: triangles past the guard, from a data range per weapon model.
  - **A shell** 1.5 mm out along the smoothed normals. It covers the steel with the glow's colour, lightest along both cutting edges and the silhouette. The edge line is torn by noise and broken in places, not an even glass rim, and the light creeps up the blade.
  - **A halo** pushed out a few centimetres and tapered to the tip. It is soft at the silhouette and breaks into drifting smoke.
  - Both use premultiplied alpha with real cover, so they read on the pale floor (the spell-vfx taste rule). Both are cheap: no shadows, no prepass, and one material per glow and pass, shared by everyone.
- **A trail while the blade moves.** The weapon's heel and tip are recorded while the tip moves faster than a data speed. They feed the same wake ribbons that blade swings and spells use (ADR 0144, `spell_vfx/fx/wake.rs`), scaled by the blade's length. A glow names its trail emitters, usually a dark smoke under a thin line of its own light. A still weapon has no trail.
- **Seen in both builds.** The shader uses only what WebGL2 has. It was filmed on the GL backend natively; neither browser build has been looked at yet.
- **Every number is data.** The looks are `[glows.<id>]` in `assets/data/visuals.toml`, beside the emitters their trails use. That file holds the colour swatches (from `docs/palette.json`), the brightness of body, edge, rim and halo, the halo's width in metres, cover, how torn the edge is, flow, pulse, trail emitters and speed. The blade range of each weapon model is in `[blades]`. The registry checks all of it when it loads:
  - swatches exist;
  - values are in range;
  - trail emitters are ribbons that die within the wake's life;
  - every held weapon has a blade range.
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
- **Worn per weapon, not per character.** It is worn on `<class id>.main` or `<class id>.off`. One owned glow may be worn on any number of weapons. The world keeps it in `worn_glows (account, weapon, glow)` (migration 2 of the economy's database), and only a glow the account owns can be worn. `POST /api/glows {weapon, glow | null}` wears one or takes it off, and `GET /api/inventory` lists them under `glows`. Deleting an account forgets them.
- **The sources, through one door.** `EconomyStore::acquire(id, account, item, source)` gives an item from a source and pays its price from the wallets, in one transaction, with the same idempotent ledger as drops.

| Source | Status |
|---|---|
| **Won** | Built: an ordinary drop. |
| **Crafted** | Built in the store: `Source::Forge` costs the item's `forge` price in Materials (60, 160, 480, 1600 by rarity). There is no forge on the page or route yet. |
| **Bought** | Hook only: `Source::Shop` is allowed for items marked `shop`, and never for a legendary. Its price is zero and there is no route, because there is no shop and no paid currency (ADR 0087). |
| **Applied** | Built as wearing (above). A weapon is a class's hand, because there are no weapon items. |

## What is missing

1. **The page does not choose or send glows yet.** The client reads `"glows": {"main", "off"}` in each fighter's render spec (`appearance.rs`), but the page never writes it. The page has no picker. Today only `?glow=<id>` (or `?glow=<right>,<left>`) in the browser, and `ARENA_GLOW` natively, show a glow, on your own fighter in practice.
2. **Other players do not see it.** A worn glow should travel with the look (`WireAppearance.groups` as `glow-main` and `glow-off`). The world relays a look as the client says it is, so the door should put worn glows into the ticket and the world should strip unowned ones.
3. **No forge or shop routes and no screens.** No route calls `acquire` yet. The shop needs a paid currency and a payment provider: a separate decision.
4. **Only class weapons.** Weapon items, skins or transmogs would change "a weapon" from a class hand to an owned item. `worn_glows.weapon` is text, so that can move.
5. **The halo does not light the world.** WebGL2 keeps one light (ADR 0067), so there is no point light on the blade.

## Decisions for the user

- Which sources come first after drops: the forge (Materials only, buildable now) or the shop (needs a currency).
- The rarity names (Uncommon, Rare, Epic, Legendary are the economy's) and the glow names.
- Per weapon (built) or one glow per character.
- Whether a legendary glow may ever be crafted, or only won (now it may be crafted at 1600 Materials).
- The forge prices.

## Consequences

- A new held weapon model needs a `[blades]` range, or the registry refuses to load.
- A new glow is a `[glows.*]` look plus a catalogue item with the same id, or a test fails.
- The wakes' pool grows from 16 to 64 ribbons, so two hands of every fighter can trail at once.

## Checked by

- Films from the VFX lab (native, GL backend): Nightblade daggers with Crimson Oath and Rime Whisper, from the side, close, standing and fighting, and from the game camera; Gladiator greatsword with Hollow Star.
- Tests:
  - the blade mesh keeps the blade and drops the grip;
  - the trail records only while moving and forgets when hidden;
  - `?glow=` parses;
  - shipped glows fit held weapons;
  - catalogue ids equal glow ids;
  - render specs read glows;
  - forge prices rise with rarity and no legendary is sold;
  - weapon slots parse;
  - the store forges once, refuses when too poor or already owned, wears only owned glows, and forgets them on delete;
  - the page reads the `weapon_glow` kind and worn glows strictly.
