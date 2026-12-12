# ADR 0089: Ranked: ratings, tiers and queues

Date: 2026-12-10. **Status: proposed (implemented on `feat/ranked`, pending the user's browser review; the numbers below are proposed defaults for the user to tune)**. Slice 2 of [ADR 0087](0087-arena-progression-ranked-and-hub-services.md) and [the progression plan](../../planning/PROGRESSION-PLAN.md). Builds on [ADR 0088](0088-match-results-and-history.md) (match results).

## Context

ADR 0087 settled what ranked is:
- all three brackets are ranked;
- solo players and premade parties share the queues;
- ranked needs an account, and no level;
- a hidden Weng-Lin rating sits behind shown points and the tiers Rookie, Sentinel, Vanguard, Apex, Alpha and Prime;
- five placement matches;
- no decay;
- leaving counts as a loss and locks the player out for a while;
- a preseason comes first.

It left the method's details and every number to this slice.

## Decision

### Queues

- **Six queues:** each of 1v1, 2v2 and 3v3, unranked (`2v2`) and ranked (`ranked_2v2`). Unranked stays open to everyone. The two kinds never meet.
- **Who may queue ranked.** Every member of the party must be logged in. The door must also keep results (`ARENA_MATCHES_DATABASE_URL`), and nobody in the party may be locked out. The door refuses otherwise:
  - `ranked_needs_account`;
  - `ranked_unavailable`;
  - `ranked_locked`.
- **Matching.**
  - **The search window.** A ranked match is built round the party at the front of the queue. It takes parties whose mean rating is within the front party's window: 150 points, widening by 25 a second of its wait, up to 1000; once the front party has waited 45 seconds, anyone in the bracket will do. (Amended 2026-12-11: it widened by 5 a second with no opening, so two accounts testing waited longer after every match, about 34 s after the first, and past a 1000-point gap could never meet again. With few players in a bracket every result pulls the same players apart.) The queue tries again every 250 ms, so the window widens on its own.
  - **Choosing parties.** Parties are taken in queue order, so earlier parties go first. A set of parties that can't be split into two even teams is skipped.
  - **The split.** The chosen parties go into the two teams whose summed ratings are closest.
  - **Premades.** A premade party of two or three faces a premade of its own size on the other team. Once it has waited 90 seconds, it takes solo players too.
- **Ratings for matching** are each connected account's means, read when it says hello and updated after each ranked match it plays. Queueing never waits on the database. If the read fails, the account matches as a new player.

### The hidden rating

- **The model.** Weng-Lin's Bayesian approximation with the Bradley-Terry model, the method behind OpenSkill. Each player has a mean and an uncertainty, and a team is the sum of its players. A result moves each player by their share of the team's uncertainty: an unsure player moves further than their settled teammate.
- **Whole numbers.** It is worked out in milli-points, with probabilities in millionths. The logistic function is a fixed-point series. The same result always gives the same ratings on any machine.
- **Pure.** It lives in `crates/arena-world/src/ranked.rs`, with no clock, I/O or randomness. The door passes in what happened.
- **No decay** (user decision). Each day away adds uncertainty back, never beyond a new player's, so a returning player's first matches move them faster. The mean never drops while away.
- **Leaving.** Leaving, or never joining, counts as a loss for that player, whatever their team did.
- **Empty seats.** A match in which a seat was never taken leaves everyone else's rating alone: it says little about them.
- **When ratings change.** In the same database transaction that keeps the result. The accounts' rating rows are locked, so two matches ending together rate in turn, and a repeated report rates nobody twice.

### Shown points, placements and tiers

- **Placements.** Points stay hidden for the first five ranked matches in a bracket each season. The fifth places the player at the hidden rating's target, capped at Apex III (1600).
- **The target** is the mean minus two uncertainties. It rises as the rating firms up, so a new player starts low and climbs.
- **After placements:**
  - a win gains 20 points and a loss costs 20;
  - each match also closes a fifth of the gap between the points and the target;
  - a win always gains at least 5 points and a loss always costs at least 5, at most 50 either way;
  - a draw moves at most 15;
  - points never go below 0.
- **Tiers** are by points, each 300 wide with three divisions of 100 (III lowest, I highest). Prime has no divisions.

| Tier | Points |
|---|---|
| Rookie | below 1000 (III below 800) |
| Sentinel | 1000–1299 |
| Vanguard | 1300–1599 |
| Apex | 1600–1899 |
| Alpha | 1900–2199 |
| Prime | 2200 and up |

### Seasons

- **A `seasons` table** whose first row, the **Preseason**, is made by the migration that adds ranked.
- **Ratings belong to a season.** Ending a season (the soft reset and its rewards) is slice 7.

### Storage

New tables in `arena_matches` (migration 2):
- **`matches.ranked`;**
- **`seasons`;**
- **`ratings`:** one row per season, account and bracket, with the mean, uncertainty, points, played, wins, losses, draws and last played;
- **`rating_changes`:** one row per rated account per ranked match, with its points and ratings before and after.

Deleting an account deletes its ratings and rating changes.

### On the page

- **The Play window's Queue tab** has an **Unranked / Ranked** switch. With Ranked chosen:
  - it names the season;
  - each queue button shows the bracket's standing: "Vanguard II · 1450", "Placements · 2 of 5 played" or "Unrated · 5 placement matches";
  - a guest sees the ranked buttons disabled, with "Log in on the launcher page to play ranked."
- **`/queue ranked 2v2`** in chat queues ranked.
- **The scoreboard.** After a ranked match, the door pushes a `rated` message over the queue connection, and the scoreboard shows what the match did: "Ranked 2v2: +22 points · Up to Vanguard II (1412)", "Placement match 3 of 5 played." or "Placed in Sentinel III with 1050 points."
- **Match history** marks ranked matches and shows each one's change ("+18", "Placement 2 of 5", "Placed: 1210").
- **`GET /api/ranked`** returns the season and the account's standing in each bracket.

### Numbers (proposed defaults)

| What | Value | Why |
|---|---|---|
| New player's mean / uncertainty | 1500 / 500 | OpenSkill's 25 / 8.33, times 60. |
| Performance spread (beta) | 250 | A player 250 better wins about two in three. |
| Drift per match (tau) | 5 | Keeps a settled rating from freezing. |
| Uncertainty regained per day away | 25 (in quadrature) | About 140 after a month away, 500 at most. |
| Placement matches | 5 per bracket per season | ADR 0087. |
| Placement cap | 1600 (Apex III) | The top tiers are climbed, not placed into. |
| Points per win or loss | 20, plus a fifth of the gap to the target | Points follow the hidden rating within a few matches. |
| Change per match | 5 to 50; a draw at most 15 | A win never costs and a loss never pays. |
| Search window | 150, +5 a second, up to 1000 | A close match at first; a match in about three minutes at most. |
| Premade wait | 90 s | Long enough to find a premade in a busy hour. |
| Leaver lockout | 5 minutes | Short (ADR 0087). |

## Consequences

- **Tested on simulated players.** Twelve players of known skill play random 1v1s, or random 3v3 teams. Within about 40 matches each (1v1) and 60 (3v3), the ratings put at least 90% (1v1) and 85% (3v3) of the pairs in their true order, and find the best and worst duelists.
- **A typical new player starts in Rookie.** At the target's two uncertainties below the mean, a player with an even record reaches Sentinel within a few dozen matches, and a settled average player sits in Sentinel I to Vanguard III. That is a climb, not a placement. The user may prefer a flatter start, and the target's two uncertainties are the number to turn.
- **The lockout lives in the door's memory.** A door restart lifts it, as it drops queues.
- **Known gap: a door restart loses the matches in flight** (ADR 0088), and with them their rating changes.
- **The rating line on the scoreboard** arrives when the door hears the result: up to about 10 seconds after the match's end.

## Verification

- **Unit tests:**
  - the fixed-point logistic;
  - symmetry, upsets and teammates' shares;
  - uncertainty regained while away, capped;
  - simulated players ranked in order (1v1 and 3v3);
  - whole-number determinism;
  - tiers and divisions, placements and the points' chase;
  - the window;
  - leavers and empty seats;
  - in the matchmaker: ranked and unranked never mixing, the window widening, the fairest split, premades waiting for premades then not, and parties that can't split;
  - in the door: who may queue ranked, and the lockout.
- **Database tests:** a ranked match rates both accounts once; placements finish on the fifth; a leaver of a won match loses; history carries the change; deleting an account deletes its ratings.
- **End to end (`tests/identity.rs`):**
  - a guest is refused ranked;
  - two accounts play a ranked 1v1 that the stand-in world server reports;
  - both hear their `rated` message;
  - `/api/ranked` and the history show it;
  - the leaver is locked out of ranked, but not of unranked.
- **Page tests:** the parsers and wording, the Play window's switch, standings and refusals, the guest's closed ranked queues, the scoreboard's rating line with Queue again staying ranked, and `/queue ranked`.
- **Browser:** scenario 73 in `docs/BROWSER.md`, pending.
