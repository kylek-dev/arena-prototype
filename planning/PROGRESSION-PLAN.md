# Progression plan: ranked, rewards, loot and the hub's services

The build plan for [ADR 0087](../docs/decisions/0087-arena-progression-ranked-and-hub-services.md) (2026-12-10). Each slice ships on its own branch off `main` (or stacked on the slice before), with:
- its tests;
- `./scripts/check.sh` and both WASM clippy checks;
- `./scripts/build-web.sh`;
- a `docs/BROWSER.md` scenario;
- an ADR where it settles details.

A slice is done when its checks pass and the user has reviewed it in the browser. Mark each slice's status here as it moves.

**Ground rules for every slice:**
- **The rules stay pure.** No I/O, clocks or floats in `arena-sim`. Ratings, drop rolls and rewards are worked out in the door, from whole numbers, with randomness passed in, so tests are deterministic.
- **The door owns persistent player data.** It already owns identity. World servers only report what happened, signed with the ticket key.
- **Each kind of data gets its own PostgreSQL database**, created and upgraded by numbered migrations like the accounts store (`identity/store.rs`):
  - `arena_matches`: results, ratings, seasons;
  - `arena_economy`: experience, wallets, unlocks, inventory, ledger.
- **Guests play but keep nothing.** Everything persistent needs an account.
- **Nothing earned or bought changes a match**, except sidegrade loadouts (slice 6), which are balanced options.
- **Drops are random, and the shop never sells randomness.** Drops are never announced to the town.

## Slice 1: Match results (foundation)

Status: **implemented, pending the user's browser review** (2026-12-10, `feat/match-results`, [ADR 0088](../docs/decisions/0088-match-results-and-history.md), BROWSER scenario 72).

- **World server.**
  - A finished match keeps a **result report**:
    - the match id;
    - the outcome (team A, team B or a draw);
    - how many ticks it ran;
    - per seat: the ticket's player id and account, the team, whether the player joined and whether they were connected at the end, and the scoreboard row.
  - `GET /matches/{id}` returns it with the state, signed with the ticket key (`x-arena-signature`, label `match-result`).
- **Door.**
  - `check_matches` already polls every seated match. It verifies the signature and passes the report to the queue task.
  - The queue task knows how each match was made (queue bracket, custom match or challenge). It records the result once.
- **Database.** `arena_matches` gets `matches` (one row per match: id, kind, bracket, outcome, length, ended at) and `match_players` (one row per account seat: team, won/lost/draw, scoreboard, left early).
  - Its URL is `ARENA_MATCHES_DATABASE_URL`, with a `matches-db` service in `deploy/compose.yaml`.
  - Without the URL, results aren't stored, as accounts are off without theirs.
- **API and page.**
  - `GET /api/matches/history` returns the logged-in account's last 50 matches.
  - A **Match history** panel in the account menu shows the date, mode, result, length, team-mates and opponents by handle, and the account's own scoreboard row.
- **Tests:**
  - the report is built from a session, and signature failures are refused;
  - a result is recorded once, even when polled twice;
  - guests are left out;
  - the store's migrations and queries run against `ARENA_TEST_DATABASE_URL`;
  - the history endpoint needs a login.

## Slice 2: Ranked

Status: **implemented, pending the user's browser review** (2026-12-10, `feat/ranked`, stacked on `feat/match-results`, [ADR 0089](../docs/decisions/0089-ranked-ratings-tiers-and-queues.md), BROWSER scenario 73). The numbers are proposed defaults, listed in the ADR.

- **Ranked queues** for 1v1, 2v2 and 3v3 beside the unranked ones. They need an account and nothing more (user decision). The queue panel has a Ranked/Unranked switch.
- **Hidden rating** per account per bracket, Weng-Lin (OpenSkill-style) with team support, in whole-number fixed point. Its tests use simulated players of known skill: the ratings must rank them correctly within a set number of matches.
- **Shown rating:** placements (5 matches), then tiers Rookie, Sentinel, Vanguard, Apex, Alpha and Prime, with divisions. Ratings never decay. Points move toward the hidden rating.
- **Matching.** Ranked matching uses the hidden rating, with a search window that widens with waiting time. Premade parties are matched against parties of the same size when the queue allows.
- **The leaver rule.** Not joining or leaving a ranked match counts as a loss and starts a short queue lockout.
- **Seasons table** with a preseason.
- **UI.**
  - Rating and tier on the queue panel and in match history.
  - A rating change line on the scoreboard after a ranked match.
- **Store.** Ratings and rating history live in `arena_matches`.

## Slice 3: Rewards and loot

Status: **implemented, pending the user's browser review** (2026-12-10, `feat/rewards`, stacked on `feat/ranked`, [ADR 0090](../docs/decisions/0090-rewards-and-loot.md), BROWSER scenario 74). The numbers are proposed defaults, listed in the ADR.

- **The `arena_economy` database.** Each account has experience, a level, and wallets for Marks, Glory and Materials. An append-only **ledger** records every grant and spend under a unique id, so a repeated report can't pay twice.
- **Per match:**
  - experience;
  - Marks, more for a win;
  - Glory in ranked, under a weekly cap;
  - bonuses for the first win of the day and a win streak.
- **Loot.**
  - **Rarities:** common, uncommon, rare, epic and legendary.
  - **The catalogue** is data. It starts with dyes, banners, titles and **spell looks** (colour, shape and particle variants of existing spells, drawn like the hub's fire), so it doesn't wait for armour models.
  - **The odds.** A base drop chance per match, better for a win. A guaranteed drop after a dry run. An epic or legendary chance that rises with every match without one and resets on one. All rates are shown to players.
  - **Duplicates** turn into Materials at once.
- **The rewards screen** after a match: experience bar, currencies, rating change, and the drop, with a bigger moment for epic and legendary.
- **Inventory** in the account menu: owned items by rarity.
- **Tests:**
  - the ledger never pays twice;
  - the drop roll is a pure function of a seed and the account's luck state;
  - the odds converge on the published rates over many rolls;
  - the rising odds guarantee an epic or legendary within the stated maximum.

## Slice 4: Customisation and vendors

- **Appearance gains equipment slots** (head, shoulders, chest, hands, legs, feet, weapon, off-hand), a spell look per spell, a dye per slot, a banner and a title. The networked appearance carries them.
- **Spell looks drawn in game.** Each variant is client-side effects data, so every player sees each other's.
- **Interacting in the hub.** Walking up to a service and pressing the interact key opens its panel. The services:
  - **Plaza vendors** (Marks): dyes, common items, recolours.
  - **Emberfall Forge** (Materials): salvage, looks upgrades (plain → reinforced → ornate), crafting a chosen legendary at a high price.
  - **Mage Tower:** face, hair and body changes, replacing the launcher's customiser.
- **A service front in the plaza** for each service farther than 70 m from spawn (ADR 0087).
- **Depends on** the art track's class equipment (roadmap art items 2–3) for armour. Dyes, banners, titles and spell looks can ship first.

## Slice 5: Contracts and the starter questline

- **The Adventurers' Guild's board.** Three daily contracts (one reroll a day) and weekly ones, rewarding Marks, experience and Materials. Contract goals are counted from match reports, for example wins in a bracket, interrupts landed or damage done. Some need new counters in the scoreboard, which is rules work.
- **The starter questline:** training dummies → each service once → the first queue.
- **A contract tracker** in the HUD.

## Slice 6: Sidegrades

- **Loadouts.** Spell variants and talent choices per class and spec. The world server checks a loadout against the account's unlocks. It is carried as part of the ticket (`Claims`) and applied by the rules.
- **The chapel** is where you choose them.
- **Unlocks by account level**, early and cheap: ranked has no entry level, so new accounts must not be short of options for long.
- **Depends on** the class kits settling (roadmap art item 4). Each variant needs balance tests in `arena-sim`.

## Slice 7: Season's end

- **Season rollover:** a soft reset of hidden ratings, then placements.
- **Season rewards** by the highest tier reached per bracket: title, armour recolour, weapon effect and banner. Claimed at the Town Hall.
- **The Glory vendor.**
- **Leaderboards** per bracket: on the Gilded Tankard's wall and in the interface.
- **The season's champion statue** in the plaza and the top teams' banners over the Tourney grandstand: data-driven, refreshed at rollover.

## Slice 8: The cosmetic shop

- **Real-money purchases** of listed cosmetics. There is no bought currency. Drop-only legendaries and season rewards are never for sale.
- **Before building:** the user picks a payment provider, and the slice's ADR covers tax, refunds and age rules.
- **Purchases are ledger entries** in `arena_economy`, from the provider's verified webhook only.

## Slice 9: Later ideas

By playtest demand: bounties on win streaks, weekly rule changes in unranked, weekly tournaments in the Tourney Field, replays, and spectating top matches from the tavern.

## Order and dependencies

```
1 results ─┬─ 2 ranked ── 7 season's end ── 8 shop
           ├─ 3 rewards/loot ─┬─ 4 customisation/vendors
           │                  └─ 5 contracts
           └─ (6 sidegrades waits on class kits; gates ranked entry)
```

Slices 2 and 3 can run side by side once slice 1 has landed.
