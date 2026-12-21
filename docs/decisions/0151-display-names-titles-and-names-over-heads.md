# ADR 0151: Display names, titles and names over heads

Date: 2026-12-21. Status: built overnight while the user slept; they asked for no questions, so every choice below is the agent's and is open to their change. The look awaits their judgement in the game (docs/UI-REVIEW.md).

## Context

Every player has a handle, `Name#1234` (ADR 0055): unique, picked once a week, and the way friends, whispers and invites find an account. In the game world it showed in full on frames, plates and in the log, number and all. The user asked for:

- a **display name** apart from the handle, shown wherever the game world names a character;
- **titles** from the economy's catalogue (ADR 0090), worn one at a time, beside the name;
- **names over heads** for every character, in the hub and in matches, players and bots alike, with a "Show my own name" setting;
- other players' **weapon glows** (ADR 0150) seen by everyone, which needs the same path: see the amendment to ADR 0150.

## Decision

### Display names

- **Every account has one.** By default it is the handle's name part (`Rook#0042` shows as `Rook`). A guest (`Guest#0007`) shows as `Guest`, and so does a bot by its handle's name.
- **A handle name's rules**: 3–16 ASCII letters and digits, starting with a letter, and the same blocked words (`identity/names.rs`, digit swaps undone). So a display name never holds a space or `#`, and cannot pose as a title ("Rook the Bold") or as someone's handle ("Rook#0042").
- **Not unique.** Two players may share one; the handle stays unique, and the unit tooltip shows it (below) so a namesake is always told apart.
- **Once a day.** The first change is free, as is a change of letter case; then 24 hours (`DISPLAY_RENAME_EVERY`), a shorter clock than the handle's week because it names no account. Choosing the handle's own name again is the default: it is stored as none and follows the handle when that changes. An admin clearing a handle (`/api/admin/handles/clear`) clears the display name too.
- **Stored with the account** in the identity database: migration 2 adds `accounts.display_name` and `accounts.display_renamed`.
- **The API.** `GET /api/auth/me` gains `display_name` and `display_rename_at`; `POST /api/auth/display_name {"name"}` changes it (docs/PROTOCOL.md). A player in a hub world sees the change there at once (below).
- **Where it is changed:** the launcher page's account menu, beside the handle: "Change display name…", a dialog like "Change name…". The handle shows "as Rooky" beside it when the two differ. Never in the inventory or in game.

### Where each name shows

The page names units by `Entity.name`; the relay sets it to the display name and keeps the full handle as `Entity.handle`.

| Shows the display name | Keeps the full handle |
|---|---|
| Names over heads and on nameplates | The friends list, requests and presence lines |
| Unit frames: player, target, focus, team, arena; pets' owners | The account bar (with "as <display name>" beside it) |
| The unit tooltip's title (with the title, and the handle as a "Player" line) | Whispers, invites, add friend, block (the unit menu acts on the handle) |
| The combat log and death recap, combat text | Chat senders and their tooltips |
| The scoreboard, during and after a match | Party and lobby lists, invites and challenges |
| The unit menu's heading | Match history (an account record) |
| The hub roster (display name first, the handle leading its status line) | Admin tools |

### Titles

- **Each title has a place**, `"position": "prefix" | "suffix"` in `crates/arena-world/src/economy/catalogue.json`, checked by the catalogue test (a title must have one, nothing else may). The five today:

| Title | Place | Reads |
|---|---|---|
| the Steady | suffix | Rook the Steady |
| the Bold | suffix | Rook the Bold |
| Arena Veteran | prefix | Arena Veteran Rook |
| the Unbroken | suffix | Rook the Unbroken |
| Stormcaller | prefix | Stormcaller Rook |

  "the X" titles follow the name and rank-like ones lead it; no comma, so "Rook the Steady".
- **One owned title, or none.** Stored with the economy beside worn glows: migration 3, `worn_title (account, title)`. `GET /api/inventory` carries `"title": {"equipped": id | null}` and each title item its `position`; `POST /api/title {"id": id | null}` answers `200 {"equipped"}`, `400` for anything but a title the account owns, `401` for guests, with the auth, origin and rate limit of `POST /api/glows`. Deleting the account forgets it.
- **Shown over the head and in the unit tooltip; never on unit frames**, plates' own plain names, the log or the scoreboard.
- **Ids only travel.** The page looks the title's words and place up in the shipped catalogue it imports at build time; a title id it does not know (a newer door) shows nothing rather than an id.

### Names over heads

- **DOM, projected like the nameplates, not Bevy text.** The engine already projects each visible unit's plate anchor (2.25 m scaled by its drawn height, ADR 0040 amended 2026-12-21) and leaves out every unit hidden in stealth (ADR 0112). Names use those same projections, so they follow each unit's height, stack with the plates, use the page's sans-serif font and palette, cost the engine nothing, and cannot show a hidden unit: there is no projection to put a name on. Bevy text would need its own font atlas in both builds, its own hiding, and would sit apart from the plates it must stand over.
- **On the plate when there is one.** With others' names on, a plate's name line becomes the name over the head: display name and title, centred, slightly larger and bolder (11 px, 600), in its side's colour (the plate colours' light swatch mixed with the light text colour) with a thin dark outline. Without a plate (that side's plates off), the same label stands alone at the anchor, at the plates' scale. A summon keeps its plate's plain name: names over heads are for characters.
- **The player's own name** is off by default. When on, the engine also projects the player's own anchor (`ownPlate` in the state, `null` when spectating or off screen) and the label stands there, never as a plate.
- **Settings → Interface → Nameplates → Names**: "Show my own name" (off) and "Show other characters' names" (on), saved with the interface profile (`unitNames`). The plates' own toggles still hide plates, not names.
- **Hidden units.** A stealthed enemy beyond detection has no projection, so no name and no place; one detected shows as its plate would. The relay of names, titles and glows says who is in the match, as handles already did, never where. Glows on a unit in shadow or hidden are not drawn (ADR 0150, unchanged).

### The wire (protocol 51)

The door builds a fighter's cosmetics (display name, worn title, worn glows) from its databases and signs them into its tickets with its handle, so the world server trusts no page for them:

- a seat's ticket carries the glows of the class it plays; a hub ticket every class's (a hub player swaps class in place);
- a match relays them per seat (`ServerMessage::Cosmetics`, right after `Tags`), locked with the handle on a seat's first join;
- a hub world carries them in each `Member`;
- a change at the door while the player is in a hub world sends the page a fresh hub ticket (`restyle`), which it hands the world (`ClientMessage::Restyle`); the world checks it names the same world and player and relays a fresh `Member` at once, under the look cooldown. A match keeps what it locked at join; the next match shows the change.

Tickets grew to fit the widest cosmetics (a 16-letter name, a 32-character title and 22 glows of 32 characters): `MAX_TICKET` 1,280 bytes, `MAX_CLIENT_FRAME` 2 KiB. Details are in docs/PROTOCOL.md.

## Consequences

- A new title is a catalogue item with a `position`, or the catalogue test fails.
- The page's name for a unit (`Entity.name`) is now a display name, not unique: anything that must find an account uses `Entity.handle`.
- A display name change shows in a hub world at once and in matches from the next one.
- A change of handle no longer renames a player's display name if they chose one.

## Checked by

- Rust tests: display names default to the handle's name, change once a day (case free, the handle's name back to the default), and clear with an admin's handle clear; a title is equipped only while owned, one at a time, never a glow or dye, and forgotten on delete; the door's display name and title routes and every refusal, and the inventory's `title` and `position`; tickets carry cosmetics within `MAX_TICKET` (the widest included) and a seat only its class's glows; a match relays each seat's cosmetics, a hub world's roster carries them, and a restyle reaches everyone who may see the player, as `Member` entries only (no position), and only with its own world's and player's ticket; the client renumbers the relay into local order and forgets it on a new connection; the protocol's golden bytes.
- Vitest: the relay parses strictly; every shipped title in its place (prefix, suffix); display names shown, handles kept; names over heads on plates, alone without, the player's own only when chosen and never while watching, none for a unit with no projection; the settings and their defaults; the account menu's display name form (rules, refusals, the wait); the restyle ticket handed to the world and kept for a reconnect.
- The look in the game awaits the user (docs/UI-REVIEW.md).
