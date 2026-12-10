# ADR 0087: Arena progression, ranked seasons and the hub's services

Date: 2026-12-10. **Status: proposed.** The four choices under "Decided by the user" are accepted. The rest is a design for the user to confirm, built in the slices of the build order, each with its own ADR where it settles details.

Builds on:
- [ADR 0046](0046-queues-parties-and-home-screen.md) and [ADR 0047](0047-accepting-matches-and-queue-status.md): queues, parties and accepting matches;
- [ADR 0050](0050-spectating-and-anti-ghosting-delay.md): spectating;
- [ADR 0052](0052-art-scope-and-quality-bar.md): the store and progression equipment;
- [ADR 0055](0055-accounts-oauth-login-in-arena-door.md): accounts in PostgreSQL;
- [ADR 0057](0057-hub-on-the-world-server.md): the hub on the world server;
- [ADR 0060](0060-hub-challenges.md): hub challenges;
- [ADR 0081](0081-hub-town-master-plan.md) and [ADR 0085](0085-plaza-frontage-and-infill.md): the town.

It settles what [GAME.md](../GAME.md) deferred: the loot economy and matchmaking ratings. It also settles roadmap item 6 (progression and store equipment), including the open question of whether progression equipment affects stats.

## Context

The user wants the core loop built around arena PvP (1v1, 2v2, 3v3). Around it they want:
- queueing, vendors, quests, customisation and training dummies;
- rewards, looting and upgrades;
- a ranked system with cosmetic rewards;
- currencies and purchasing.

**What exists today:**
- **Queues.** 1v1, 2v2 and 3v3, where 2v2 and 3v3 take solo players and parties together. Players accept found matches.
- **Social and hub.** Custom matches, spectating, 1v1 challenges in the hub, accounts with friends and blocks, and the hub town with its training dummies.
- **Rules.** Classes, specs and a talent model.

**What doesn't:** nothing records a match's result, and there is no rating, reward, currency or inventory.

## Decided by the user (2026-12-10)

1. **Progression gives sidegrades, never power.** Unlocks are new options of equal strength: spell variants, talent choices and loadouts. Everything else is cosmetic. Equipment has no stats.
2. **Real money buys cosmetics only**, in a separate shop.
3. **2v2 and 3v3 take both solo players and premade parties**, as the queues already do.
4. **Seasons last 8 to 10 weeks.**
5. **All three brackets are ranked:** 1v1, 2v2 and 3v3.
6. **Ratings never decay** with inactivity. The hidden rating's uncertainty grows while a player is away, so their first matches back move them faster, and seasons reset anyway.
7. **Tier names:** Rookie, Sentinel, Vanguard, Apex, Alpha and Prime (lowest to highest). "Pitborn" is a working title, never a tier.
8. **Currency names:** Marks, Glory and Materials.
9. **Ranked needs an account, and no level.** Any logged-in account can queue ranked.

## Decision

### The loop

**Queue → fight → rewards → hub (spend, upgrade, take contracts, customise) → queue.**

- **The hub stop is short.** It takes 30 to 90 seconds. Every frequent stop stands within about 10 s of the plaza's spawn rows (7.2 m/s, so within about 70 m of the fountain).
- **Queueing works from anywhere** through the interface. A herald in the plaza is where it *feels* like you sign up.
- **Matches return players to the plaza** with their party intact, as today.

### Sidegrades and fairness

- **What a sidegrade is.** A spell variant, a talent choice or a loadout: a different way to play the class, balanced against the default. Nothing unlocked is stronger, only different.
- **Unlocking.** Sidegrades unlock by account level, early: the core set is open within the first hours of play.
- **No ranked entry level** (user decision). Sidegrades must unlock early and cheaply, so a new account in ranked is not short of options for long. The unlock pace is tuned with that in mind in slice 6.
- **The rules carry the choice.** A loadout becomes part of what a match is given at the start. The world server checks it against the account's unlocks, and the rules run it with whole numbers like everything else.
- **Equipment is looks.** Armour, weapons, dyes, banners and titles change how a fighter looks, never how they fight. That answers [ADR 0052](0052-art-scope-and-quality-bar.md)'s open question: store and progression equipment are cosmetic.

### Ranked

- **Separate from unranked.** Each bracket (1v1, 2v2, 3v3) has a ranked and an unranked queue. Unranked stays open to everyone, guests included. Ranked needs an account, nothing more.
- **A rating per player per bracket**, not per fixed team. Solo players and parties earn and lose rating the same way.
- **Two numbers.**
  - **Matchmaking rating (hidden).** A Bayesian skill estimate with an uncertainty, which handles teams: Weng-Lin / OpenSkill style. The exact method is chosen in the ranked slice and tested on simulated players.
  - **Shown rating.** The tier and points players see and chase. It moves toward the hidden rating, so it stays honest.
- **Parties and solo players together.** Matching prefers premade parties against premade parties of the same size when the queue allows. The search widens with waiting time.
- **Placements and tiers.**
  - Five placement matches per bracket each season.
  - Then six tiers: **Rookie, Sentinel, Vanguard, Apex, Alpha** and **Prime** at the top. Each tier below Prime has divisions.
- **Leaving.** Leaving or not joining a ranked match counts as a loss and starts a short queue lockout. Matches too short to be real (a leaver, a disconnect at the start) give no rewards.

### Seasons

- **Length.** 8 to 10 weeks. The first, a preseason, starts when ranked ships.
- **Resets.** At a season's end, hidden ratings are pulled part-way toward the middle (a soft reset), and everyone plays placements again.
- **Rewards by the highest tier reached** in each bracket: a title, an armour recolour, a weapon effect and a season banner. Reaching a tier keeps its reward.
- **Top players are shown in town.** The season's champions stand as a statue in the plaza, and the top teams' banners hang over the Tourney grandstand.

### Rewards from every match

- **Account experience** toward account levels, which unlock sidegrades, then cosmetics.
- **Marks**, more for a win.
- **Rating** (ranked only), and **Glory** (ranked only).
- **A chance at a loot drop**, below.
- **Bonuses** for the first win of the day, a win streak and a finished contract.
- **A rewards screen** shows all of it after the match, before the hub.

### Loot drops (user decision, 2026-12-10)

The user likes the luck of it: winning a match and getting a legendary or an epic out of nowhere. Drops are the main chase, so they stay random, and their stakes stay looks only.

- **What drops.**
  - Armour pieces and weapon looks.
  - **Spell looks:** a spell's cast, projectile and impact in a new colour, shape or particle style (for example a Rift Bolt that burns green, or sparks that trail). The spell plays exactly the same; only how it looks changes.
  - Dyes, banners and titles.
- **Rarity tiers:** common, uncommon, rare, **epic** and **legendary**.
  - Each drop rolls its rarity.
  - Epics and legendaries are the full sets, the animated spell looks and the weapon effects.
- **Every arena match can drop**, ranked or unranked, with a slightly better chance for a win.
- **Luck kept, droughts capped.**
  - A drop of some kind is guaranteed after a run of matches without one.
  - The chance of an epic or legendary rises slowly with every match that doesn't give one, and resets when one drops. A lucky first legendary can still come in any match; an unlucky player still gets one eventually.
  - The rates, and how fast they rise, are set in the rewards slice and shown to players.
- **Moments.** An epic or legendary drop gets its own moment on the rewards screen. Drops are not announced to the town (user decision): the moment is the player's.
- **Drop-only.** Legendaries come only from drops (and the forge, from materials, at a high price). The shop never sells them, so a legendary always means luck or play.
- **Duplicates** salvage into materials, more for higher rarities.

### Three currencies

1. **Marks.** Earned in every match and from contracts. Spent at the everyday vendors: dyes, common cosmetics and recolours.
2. **Glory.** Earned only in ranked, with a weekly cap so the heaviest players can't run far ahead. Spent on ranked cosmetics and past seasons' lesser rewards. The top rewards stay earned only.
3. **Materials.** From salvaging duplicate drops. Spent at the forge on looks upgrades: an armour set moves from plain to reinforced to ornate.

None of them can be bought with money, and they can't be traded between players.

### The cosmetic shop (real money)

- **What it sells.** Cosmetics only, at listed prices in real money. There is no fourth, bought currency.
- **What it never sells:** random rewards for money (no paid loot boxes: the luck lives in play, not in purchases), anything that affects a match, the drop-only legendaries, or the ranked season rewards.
- **Bought items are kept forever**, like earned ones.
- **Open for its own slice:** the payment provider, tax and refunds, and age rules.

### Contracts and quests

- **Daily contracts.** Three a day at the Adventurers' Guild's board, for example "win three 2v2 matches" or "land 20 interrupts". One reroll a day.
- **Weekly contracts.** Larger, paying more.
- **Rewards.** Marks, experience and materials.
- **A starter questline.** It teaches the basics on the training dummies, then visits each service once. Its last step is the first queue.

### Jobs for the town's buildings

| Building | Job |
|---|---|
| Plaza | The queue herald, everyday vendors, training dummies, the champion statue |
| Adventurers' Guild | Contracts and the starter questline |
| Emberfall Forge | Salvaging, looks upgrades, recolours |
| Mage Tower | Changing a character's face, hair and body |
| Gilded Tankard | Party finder, leaderboards on the wall, watching top matches |
| Town Hall | Ranked standings and claiming season rewards |
| Chapel | Choosing talents and loadouts (sidegrades) |
| Tourney Field | Duels (the hub's challenges), practice, weekly tournaments |

The Adventurers' Guild, the forge, the mage tower, the Town Hall and the chapel stand farther than 70 m from the spawn rows. Each of them gets a counter or a representative in the plaza's frame of houses (ADR 0085), with the full building for players who walk out. Which plaza houses become which service fronts is a later layout change.

### Where the data lives

- **Who keeps what.** The door keeps identity, so it also keeps results, ratings and wallets. World servers report each finished match's result to the door, signed like tickets.
- **Two new PostgreSQL databases**, one per kind of data, beside the accounts database:
  - `matches`: results, rating history and seasons.
  - `economy`: experience, wallets, unlocks, inventory and an append-only ledger of every grant and spend. Each entry has a unique id, so a repeated report can't pay twice.
- **Guests keep nothing.** Their unranked results count for their opponents' records only.

### Later ideas, not in the first slices

- **Bounties.** A player on a long win streak carries one, paid to whoever beats them.
- **Weekly rule changes in unranked**, such as faster cooldowns or a shrinking arena.
- **Weekly tournaments** in the Tourney Field, with a bracket you can watch from the grandstand.
- **Replays, and spectating** top matches from the tavern (spectating exists: ADR 0050).

## Build order

Each step ships and is playtested before the next.

1. **Match results.** World servers report results; the door stores them in `matches`; a match history in the interface. Everything after this needs it.
2. **Ranked.** Ranked queues per bracket, hidden and shown ratings, placements, tiers, the leaver rule, and a preseason.
3. **Rewards and loot.** Experience and levels, Marks, the ledger in `economy`, cosmetic drops with their rarities, guarantee and rising odds, and the rewards screen. The first catalogue can be small: dyes, banners, titles and spell looks, which need effects work rather than new models.
4. **Customisation and vendors.** Equipment appearance slots and dyes on the character, then the plaza vendors (Marks), the forge (salvage and upgrades) and the mage tower. This depends on the art track's class equipment (roadmap art items 2–3).
5. **Contracts.** The guild's board and the starter questline.
6. **Sidegrades.** Loadouts and talent choices in the rules, the chapel, and unlocks by level. This depends on class kits settling (roadmap art item 4).
7. **Season's end.** Season rewards, the Glory vendor, the Town Hall standings, the tavern's leaderboards, and the champion statue and banners.
8. **The cosmetic shop**, once there are cosmetics worth buying: the payment provider, then the shop.
9. **The later ideas**, by playtest demand.

## Consequences

- **Fair matches.** Skill decides a match: nothing earned or bought makes a fighter stronger. The cost is that players who want to grow stronger get variety and looks instead.
- **Spell looks are effects work.** They reuse the effect techniques of the Pulse lightning and the hub's fire (ADR 0086): colour, shape and particles on the same spell, so the first epics and legendaries don't wait for new armour models.
- **Cosmetics need art.** The cosmetic catalogue is art work. Store and progression equipment (roadmap art item 6) become pure looks, which keeps them out of balancing.
- **A new boundary.** Match results become a trust boundary: world servers sign them, and the door rejects a result for a match it didn't issue.
- **Open question for the user:** the payment provider (before slice 8). The others were answered on 2026-12-10 (decisions 5–9).
