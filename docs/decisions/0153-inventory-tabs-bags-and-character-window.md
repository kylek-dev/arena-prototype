# ADR 0153: Inventory tabs, bags and the Character window

Changed by [ADR 0192](0192-one-home-for-each-thing.md) (2026-12-24): no Forge or Collection tab, 120 bag slots, and ranked standings in the Play window.

Date: 2026-12-21. Status: built overnight at the user's request (an autonomous run, no questions asked); every choice below is the agent's, recorded for the user's review. The look awaits the user's judgement in the game (docs/UI-REVIEW.md). **Numbering:** other agents were adding ADRs the same night (0150's amendment, names and titles); 0153 was picked to leave room for them, and may need renumbering when the branches meet.

## Context

The Inventory window (**I**, ADRs 0089, 0090, 0150) had grown into one long scroll: the ranked standings, the level and currencies, every owned item by rarity, the weapon glow picker, the forge and the drop rates. The user asked to:

- call weapon glows **Infusions** wherever a player reads them;
- split the window into tabs;
- move the ranked records to a window of their own;
- hold the objects a player carries in a bag grid, arranged by dragging like the action bar;
- give dyes and banners icons;
- add a Titles tab, against a server contract another agent was building the same night.

## Decision

### Infusions

- **The player-facing name.** "Weapon glow" becomes "Infusion" in every text a player reads: the kind's name (`kindName`, so drop notices, chat lines and the party line say "epic infusion"), the tab, the forge, the picker, refusals, tooltips and docs/BROWSER.md.
- **Code keeps "glow".** Identifiers, API paths (`/api/glows`), data ids (`glow-*`), `weapon_glow` and `assets/data/visuals/` keep it.
- **Left alone.** The graphics setting "Weapon glow (bloom)" is the weapons' post-processing bloom, not the cosmetic, so it keeps its name.

### The Inventory window's tabs

Tabs along the top, as in the Play window (Radix tabs, the same classes):

- **Bags:** the physical items (below).
- **Infusions:** for each hand of the class played, None and every owned infusion as square tiles, the worn one edged in gold. Below them, the owned infusions with their names and rarities.
- **Forge:** the forge's rows (ADR 0150), each with its icon tile.
- **Titles:** below.
- **Collection:** every owned cosmetic by rarity, the count collected and the drop rates.

The tab is kept while the window is closed (`inventoryTab`). The level bar and the Marks, Glory (with the week's cap) and Materials sit in a footer under every tab.

An item without a painted icon is a square tile:

- **An infusion** shows a diagonal streak in its own light's three palette swatches. They are its `tint` in `assets/data/visuals/`, copied into `domain/item-icons.ts`, and a unit test keeps the two the same.
- **A spell look** shows its spell's icon.
- **Anything else** shows a dark tile edged in its rarity's colour.

The icon lookup is generic, so the infusion icons another agent is painting drop in without code:

- the door's `icon` field, if an item has one: a path under `assets/icons/` without size or extension, as the infusions agent's catalogue names them (`infusions/<id>`, files `assets/icons/infusions/<id>-{128,256}.webp`);
- else the item's own id, among `assets/icons/items/` (the dyes and banners) and `assets/icons/infusions/`.

### The Character window (U)

- **What it holds.** The ranked standings per bracket move out of the inventory into a new **Character** window: the name as the world shows it (with its title), the level bar, and each bracket's tier and points or placements. It is the home for character stats later.
- **Opened from** the launcher (letter **U**), the game menu (**Character**, above Settings), `/character` (`/char`) and a rebindable action, **Character**, under Interface.
- **Default key U.** C would be the usual key for a character window, but the launcher's **C** already opens Customize character, and a C key opening something else would confuse. U was free:
  - no default binding used it;
  - the native client reads no letter keys;
  - like every new default since the nameplate keys, it is dropped from a saved profile that already uses U for something else (`validateConfig`).
- **The launcher letter is the key's.** The launcher shows the key letter, U, as it does for I.

### Bags

- **What goes in.** A kind declares itself **physical** in the kind table (`domain/rewards`, `KINDS[kind].physical`): dyes and banners today. Titles, spell looks and infusions are unlocks shown on their own tabs. Future gear or consumables become bag items by setting that one flag.
- **The grid.** Four rows of eight square slots of 40 px each:
  - an icon per item;
  - an edge in the existing rarity colours;
  - a stack count when the door sends `count` above 1;
  - a tooltip: name in its rarity's colour, a line about the kind, and rarity and kind.
  The bags grow by a whole row when full, so no item is ever left out, and drop empty extra rows again.
- **Arranging, the action bar's feel.** Press an item and move 4 px to drag it, with its icon following the pointer. Drop it on an empty slot to move it, or on an item to swap the two. The listeners are on the document for the gesture, as spell dragging does.
- **From the keyboard.**
  - Only the slot in focus is a tab stop.
  - The arrow keys, Home and End move between slots.
  - Enter or Space picks an item up; Enter or Space on another slot puts it there or swaps.
  - Escape puts it back.
  - A polite live region says what happened, and each slot's label is "Slot 3: Moss Dye, common dye" or "Slot 4: empty".
- **New and removed items.** New items fill the first empty slot, oldest first. An item the door no longer lists leaves its slot empty, and the arrangement is stored again without it.
- **Kept per account, in this browser.** The action bar layout is kept in `localStorage` with the preference profiles (`state/config`), not on the server. The bags do the same, under `arena-bags:<account id>` (`state/bags`): a versioned list of slot ids, parsed defensively.
- **No server copy** this time: it would mean a table and a route in `door/rewards.rs`, which other agents were changing the same night. The arrangement is a preference, like the bars. A server copy can come later, behind the same `state/bags` functions.

### Titles

- **The tab.**
  - "Shown as" previews the player's name with the worn title.
  - None and each owned title are listed as they read ("Arena Veteran Rook", "Rook the Bold"), the title part in its rarity's colour, with its rarity and "before/after the name".
  - The worn one is edged in gold.
  - A choice posts at once.
- **Coded against the other agent's contract:**
  - `GET /api/inventory` carries `title: {equipped: id | null}`, and each title item carries `position: "prefix" | "suffix"`;
  - `POST /api/title {id | null}` answers `200 {equipped}`, `400` for not owned and `401` for a guest, with the same request pattern as `POST /api/glows`;
  - `GET /api/auth/me` carries `displayName`.
- **Parsed defensively**, so the page still works with today's door:
  - no `title` means none worn;
  - junk means none worn;
  - a missing or unknown `position` is read off the name (a title starting "the" follows it);
  - a missing `displayName` falls back to the handle before its `#`.
  An older door answers the POST with 404, and the tab says it did not work.
- **Never on unit frames.** The title shows on the Titles tab and in the Character window's heading. Above heads it belongs to the other agent's nameplates.

### Icons

- **Thirteen painted icons**, one per dye and banner, made with Meshy's image-to-image (`nano-banana-2-1`), 52 of the 120 credits allowed.
- **Style.** They follow the spell icon brief with the class icons' three style references. Each dye is the same glass flask in its own colour; each banner is its own cloth.
- **Where.** They are listed in `assets/icons/items.json` and prepared with `scripts/prepare_icons.py --manifest assets/icons/items.json --out assets/icons/items`. Provenance is in `assets/README.md`.

### A dev lab

- **What it is.** `web/dev/inventory.html` (served by `npm run dev`, not built for production) renders the real windows over a fixture door in the door's format.
- **Query options.** `?tab=` picks the tab, `?character` opens the Character window beside the Inventory, and `?empty` shows a fresh account.
- **Use.** The review screenshots were taken from it in headless Chromium.

## Consequences

- **What players see.** The Inventory reads as five short tabs, the ranked records are one key away, and dyes and banners finally look like things.
- **The arrangement stays on one browser.** A player who logs in on another browser starts with the bags in acquisition order, as the action bars start with their defaults.
- **Merge work for the integration:**
  - the infusion icons, by their file names or an `icon` field;
  - the title routes;
  - `displayName` in `parseMe`, which the identity agent may also have added;
  - the docs/BROWSER.md "Weapon glows" section, which the infusions agent may also edit.
- **Not checked yet:** nothing was looked at in a logged-in game session; the screenshots are of the lab.
