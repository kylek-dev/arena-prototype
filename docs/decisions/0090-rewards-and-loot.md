# ADR 0090: Rewards and loot

Date: 2026-12-10. **Status: proposed (implemented on `feat/rewards`, pending the user's browser review; the numbers below are proposed defaults for the user to tune)**. Slice 3 of [ADR 0087](0087-arena-progression-ranked-and-hub-services.md) and [the progression plan](../../planning/PROGRESSION-PLAN.md). Builds on [ADR 0088](0088-match-results-and-history.md) (match results) and [ADR 0089](0089-ranked-ratings-tiers-and-queues.md) (ranked).

## Context

ADR 0087 settled the shape:
- progression is sidegrades and looks, never power;
- the currencies are **Marks** (everyday), **Glory** (ranked, capped weekly) and **Materials** (from salvage);
- the user loves random epic and legendary cosmetic drops;
- drops are not announced to the town.

It left this slice the database, the drop table, the odds and every number.

## Decision

### Who is paid

A **rewarded match** is a queue match, ranked or unranked, that lasted at least 15 seconds (30 until 2026-12-11, lowered at the user's request: their 1v1s often end in 17–23 seconds) and in which every seat was taken. Each logged-in player in it who stayed to the end is paid.
- **Challenges and custom matches pay nothing:** two friends could farm them.
- **Leavers and guests get nothing.**

### What a match pays

- **Experience,** toward levels that each need a little more than the last. Levels unlock nothing yet; slice 4's vendors and customisation can use them.
- **Marks,** more for a win, with bonuses for the day's first win and for a win streak.
- **Glory,** in ranked only, for any finish, more for a win, up to a weekly cap. Weeks start on Monday, UTC.
- **A chance of a drop** (below).

### The drop

- **Rarities:** common, uncommon, rare, epic and legendary.
- **The roll.** A match drops with a base chance, better after a win. One rarity is then rolled, and one item of that rarity from the catalogue.
- **Never long without a drop.** After five rewarded matches in a row without a drop, the sixth drops.
- **Rising epic odds.** The epic-or-legendary share of drops starts at 4%. It rises by half a point with every rewarded match without one, and goes back to 4% when one drops. An epic or legendary therefore comes within 198 matches, at the very worst. In a simulation of 2 million matches, one came on average every 23 matches for a winner and every 26 for a loser; half came within 21–24 and nine in ten within about 45. One in eight of them is legendary.
- **Duplicates** are salvaged into Materials at once, more for a rarer item.
- **Pure and replayable.** The roll is a pure function (`economy.rs`) of a random seed and the account's luck: matches since a drop, and matches since an epic. The door draws the seed from the operating system and keeps it in the ledger, so any drop can be replayed.
- **Published.** The odds are shown to players in the inventory, with their own current epic chance.

### The catalogue

- **Data.** `crates/arena-world/src/economy/catalogue.json` is built into the door: each item has an id, kind, rarity and name, and a spell look names its spell.
- **The starting 24:**
  - dyes;
  - banners;
  - titles;
  - **spell looks:** variants of Mend, Pulse, Quell and Rift Bolt with another colour, shape or particle style ("Rift Bolt: Verdant Flame").
- **Only what can be used drops** (amended 2026-12-25, [ADR 0198](0198-interface-text.md)): titles and infusions. Dyes, banners and spell looks stay in the catalogue and with their owners, and drop again once they can be worn.
- **Owned, not yet worn.** Owning an item changes nothing in a match. Wearing dyes, banners and titles, and drawing spell looks, is slice 4. The names are original; none uses the working title.

### The economy database

`arena_economy` is a PostgreSQL database of its own (`ARENA_ECONOMY_DATABASE_URL`, compose service `economy-db`), beside the accounts and the matches:
- **`progress`:** one row per account, with experience, the three wallets, its luck, its streak, the day of its last first-win bonus, and this week's Glory.
- **`ledger`:** append-only, every grant under a unique id. The id of a match's reward is `match:<match id>:<account id>`. A row holds what was paid, the drop and the seed.
- **`owned`:** an account's items, each with the ledger entry it came from.

**Paying once.** A grant locks the account's progress row, returns nothing if its ledger id is already there, and otherwise writes the ledger, the progress and any new item in one transaction. A result reported again, or two at once, pays once.

**When rewards are paid.** After the result is kept and rated (ADR 0088, 0089), off the matchmaker task. The economy does not depend on the matches database: a door with only the economy database still pays.

**Account deletion** deletes the account's progress, ledger and items.

### On the page

- **The scoreboard's rewards panel.** When the door's `rewarded` message arrives, the scoreboard shows the experience bar toward the next level, then the experience, Marks and Glory gained, "Level up", "First win of the day" and "3 wins in a row", and the drop.
  - **The drop** is framed in its rarity's colour.
  - **An epic or legendary drop** gets a bigger moment: "Epic drop!" or "Legendary drop!", a larger name and a short burst of light. Reduced motion turns the movement off.
  - **A duplicate** says "Already owned: salvaged into 120 Materials."
- **In game, as it arrives** (amended 2026-12-11 at the user's request: "rewards should be viewable in the game UI when received"):
  - **A notice** at the top of the screen, under the queue bar, for each reward ("Match rewards": the experience bar, what was paid and the drop, with the same bigger moment for an epic or legendary) and each ranked result ("Ranked 1v1": the change in points or the placement squares, ADR 0089). It goes by itself after a few seconds (15 for an epic or legendary) or with its ×. While the scoreboard shows the same rewards, no notice is shown.
  - **Chat lines** in the player's own chat: "Rewards: +150 experience, +40 Marks, +30 Glory (first win of the day).", "Level up! You reached level 2.", "You received Quell: Frostbind (epic spell look)." and "Ranked 1v1: +20 points · Vanguard II (1450)."
  - **A marker** (a small square) on the **I** button until the Inventory window has shown a new item.
- **The party hears a member's drop** (amended 2026-12-11, the user's choice): the door sends `party_drop` (`from`, `drop`) to the dropper's party members, never to the town and never to anyone either side blocked. Each member sees "Wren#0007 received Moss Dye (common dye)." in chat and a short "Party" notice.
- **The Inventory window (I)** opens in game from the launcher's **I** button, the **I** key or `/inventory` (amended 2026-12-11: it was in the launcher page's account menu, which no longer has it). Above the inventory, each ranked bracket's tier and points, or how far its placements are, with its wins and losses. It shows:
  - the level and experience;
  - Marks, Glory (with this week's against the cap) and Materials;
  - "N of 24 items collected";
  - owned items grouped by rarity, rarest first;
  - the drop rates, and the player's own current epic chance.

### Numbers (proposed defaults)

| What | Value |
|---|---|
| Least match length for a reward | 15 s (was 30 s) |
| Experience per match | 100; +50 for a win, +25 for a draw; +200 for the day's first win |
| Experience from level n to n+1 | 1000 + 100 × (n − 1): level 2 at 1000, level 10 at 12,600 |
| Marks per match | 20; +20 for a win, +10 for a draw; +100 for the day's first win |
| Win streak bonus | +5 Marks for each win in a row after the first, up to +25 |
| Glory per ranked match | 30 for a win, 15 for a draw, 10 for a loss |
| Glory weekly cap | 1000 (about 33 wins) |
| Drop chance | 25%; 35% after a win |
| Guaranteed drop | after 5 matches in a row without one |
| Drops, by rarity, at the start | common 60%, uncommon 25%, rare 11%, epic 3.5%, legendary 0.5% |
| Epic-or-legendary rise | +0.5 points per match without one, to 100% |
| Legendary share of epic-or-better | 1 in 8 |
| Salvage (Materials) | common 5, uncommon 15, rare 40, epic 120, legendary 400 |

Played out, about 30% of a losing player's matches drop and 38% of a winning player's.

## Consequences

- **Glory and Materials pile up with nothing to spend them on** until slice 4's vendors. Marks too.
- **The catalogue is small (24 items),** so duplicates come early. That is how Materials appear before the crafting vendor exists, and the catalogue grows with each content drop.
- **Drop odds are generous.** They favour the lucky moment the user wants: an epic every 25 matches or so.
- **No town announcement,** as the user decided: a drop is shown to the player and their party only.
- **`/preview` (admins)** shows sample notices and chat lines without playing a match: `/preview loot epic`, `/preview loot rare dup`, `/preview loot none`, `/preview rank placement|placed|up|down`, `/preview party legendary`, `/preview all`. They are marked "Preview", nothing is sent or saved, and players are told the command does not exist.
- **Known gap: a door restart loses the matches in flight** (ADR 0088), and so their rewards.
- **The rewards panel arrives a moment after the match's end:** after the door hears the result, about 10 seconds at most.

## Verification

- **Unit tests (`economy/tests.rs`, `door/rewards.rs`):**
  - the catalogue is well formed;
  - levels;
  - wins, draws, losses, the first-win bonus and the next day's;
  - the streak cap;
  - Glory: ranked only, capped weekly, reset each week, weeks starting on Monday;
  - a drop is a pure function of the seed and the luck;
  - duplicates are salvaged;
  - over 200,000 rolls, the odds converge on the published rates;
  - the worst possible dice still give an epic or legendary within 198 matches;
  - 100,000 matches played out never wait longer;
  - the published odds add up to 100%;
  - the `rewarded` message.
- **Database tests (`economy/store.rs`):** the ledger never pays twice, also with eight concurrent repeats; drops are owned once and duplicates become Materials; deletion forgets everything.
- **End to end (`tests/identity.rs`):** in a ranked 1v1, the winner hears `rewarded` (350 experience, 140 Marks, 30 Glory, the first win) and `/api/inventory` shows it. The leaver is paid nothing, and a guest is refused.
- **Page tests:** the parsers and wording, the scoreboard's rewards panel and the big moment for an epic drop, the in-game Inventory window, the notices and chat lines for a reward, a rank change and a party drop (and none while the scoreboard shows), the new-item marker, and `/preview`.
- **Door test (`door/queue.rs`):** a drop is told to the rest of the party only, not to a blocker, and a party of one tells nobody; the `party_drop` message's JSON.
- **Browser:** scenario 74 in `docs/BROWSER.md`, pending.
