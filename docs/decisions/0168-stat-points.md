# ADR 0168: Stat points: cast speed, critical strikes and defense

Date: 2026-12-21. **Status: requested by the user** ("configurable stats where I can change my casting speed, my critical strike chance, and my defense, which reduces damage taken … a certain amount of stat points that I can put in each category"). The numbers and the rules marked *proposed* are the agent's, for the user to tune. The look awaits the user's review ([UI-REVIEW](../UI-REVIEW.md)). [ADR 0165](0165-ruin.md) adds a fourth stat, Ruin, to the build and to every message below (protocol 54).

## Context

[ADR 0087](0087-arena-progression-ranked-and-hub-services.md) decided that progression gives sidegrades, never power, and that equipment has no stats. A fixed budget that everyone has from the start, and only spreads differently, keeps to that: nothing here is earned, bought or worn.

## Decision

- **One budget for everyone.** `[stats]` in `assets/data/combat.toml` holds the points (30), what a point of each stat gives in permille, and the default build (10/10/10) (*proposed*). Points may be left unspent. There is no cap on one stat below the budget.
- **Cast speed** (5‰ a point, 15% at most). A cast takes `ceil(ticks × 1000 / (1000 + permille))`, at least one tick. The same percentage joins the haste that shortens the global cooldown, so instant spells and melee kits gain from it too. A channel keeps its length and its pulses, and weapon swings keep their time.
- **Critical strikes** (10‰ a point, 30% at most). Adds to the global chance, which stays off (`crit.enabled`, [ADR 0098](0098-diminishing-returns-conditions-and-passives.md)). Direct spell damage, weapon swings and direct heals (the user's decision, 2026-12-21; on others and on oneself) roll; damage and healing over time, leech and what a proc or dispel heals do not (*proposed*). A critical strike deals or heals `crit.damage_percent` (150%), and a heal's echoes copy the critical amount. The combat text draws one's number large, bold and outlined, without a word, and the combat log says "critically hits" or "critically heals" (the user's requests, 2026-12-21; `critical` on the hit and heal events). Rolls come from the match seed, so replays roll the same.
- **Defense** (5‰ a point, 15% at most). Takes a share off every blow and pulse the fighter takes from others, after damage-taken modifiers and the critical strike, before shields. What a unit does to itself is not lessened.
- **No points, no change.** A fighter without points plays, rolls and hashes exactly as before. Summons and training dummies have none.
- **The rules carry the build** (`Combatant.stats`, `Arena::set_stats`). It is on the wire and in the state hash, so anyone in a match can see it.
- **The server checks it.** The page sends the build beside the class: to the door with every queue, lobby and challenge request and as `set_stats`; to a hub world in `Hello.stats` and `SetStats`. A build over the budget is refused (`invalid_stats` at the door, a malformed frame at a world), never trimmed. A player who names none gets the default build, bots included.
- **A match plays the build its tickets name**, for every seat, like the class ([ADR 0095](0095-classes-and-per-player-kits.md)). It cannot change during a match; a change made then waits for the next one. In a hub world and in practice it applies at once.
- **One build per class**, kept on this device like the class choice. It is edited in the Character window (U). A slider per stat (the user's request, 2026-12-21): raising one spends the points left, then takes from the other stats, the larger first; dragging back in the same drag returns them.

### Messages

| Where | Shape |
| --- | --- |
| Door JSON, beside every optional `class` | `"stats": {"cast_speed": 10, "crit": 10, "defense": 10}`, optional |
| Door JSON, the standing choice | `{"type": "set_stats", "stats": {…}}` |
| World, `Hello` | after `class`, an option: `0`, or `1` and three bytes (cast speed, crit, defense) |
| World, `SetStats` | variant 6, then the same three bytes |
| Page, `web/src/generated/spells.js` | `STAT_RULES` |

- **Matches and hub worlds roll from a secret random seed.** The server had never set one, so every match rolled from 0 and a modified client could have foretold each critical strike. Random dispel picks use the same seed, so they vary between matches now too.
- **Deploying.** The protocol (53) and the signed tickets changed, so the page, the front door and the world server go out together.

## First balance reading

Read before direct heals could strike critically. Bots, 1v1 class mirrors, all 30 points in one stat, 64 matches a row with sides swapped (`arena-headless balance --stats`, 2026-12-21). Wins, the rest being draws; bots do not play around a build, so these are leads, not verdicts.

| Class | Speed : defense | Crit : defense | Speed : crit |
| --- | --- | --- | --- |
| Gladiator | 0 : 64 | 33 : 10 | 40 : 24 |
| Nightblade | 15 : 48 | 16 : 32 | 42 : 21 |
| Sunwarden | 25 : 39 | 23 : 39 | 43 : 20 |
| Riftcaller | 44 : 20 | 38 : 25 | 59 : 5 |
| Necromancer | 40 : 24 | 20 : 44 | 54 : 10 |
| Plague Doctor | 14 : 50 | 25 : 39 | 27 : 37 |
| Bloodbinder | 19 : 3 | 9 : 20 | 42 : 8 |
| Wildkeeper | 2 : 0 | 0 : 0 | 22 : 1 |
| Tidesinger | 0 : 0 | 0 : 0 | 0 : 0 |

No stat wins for every class. Defense leads for the melee classes and the Plague Doctor, cast speed for the other casters, and crit is the weakest overall. A Gladiator with all its points in cast speed lost every match against defense, and dealt less damage than its opponent.

## Rejected

- **Equipment with stats.** ADR 0087 rules it out.
- **Trusting the page's build, or trimming one over the budget.** The server owns the rules.
- **The compile-time stat templates** (`stat_templates.rs`). They carry a mastery stat nothing reads and are the same for every specialisation; the baseline 23% haste still comes from them.

## Left open

- The numbers: the user plays first, then tunes.
- Whether opponents should see each other's builds.
