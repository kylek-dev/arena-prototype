# ADR 0088: Match results and match history

Date: 2026-12-10. **Status: proposed (implemented on `feat/match-results`, pending the user's browser review)**. Slice 1 of [ADR 0087](0087-arena-progression-ranked-and-hub-services.md) and [the progression plan](../../planning/PROGRESSION-PLAN.md). Builds on [ADR 0045](0045-front-door-and-playtest-deployment.md) (the door and tickets) and [ADR 0055](0055-accounts-oauth-login-in-arena-door.md) (accounts).

## Context

Ranked ratings (slice 2) and rewards (slice 3) both start from one fact: who played a match and how it ended. Until now nothing kept it. The world server knew the result, and the door knew who held each ticket, but neither wrote it down.

## Decision

### The world server reports, signed

- **A finished match keeps a report** (`results::MatchReport`) for as long as it keeps the ended match (10 minutes):
  - the match id;
  - the outcome: `team_a`, `team_b`, `draw` or `time_limit`;
  - how many ticks it ran (30 a second);
  - per seat: the player id and account from the first ticket that took it, whether anyone joined it, whether they were connected at the end, and the seat's scoreboard row.
- **Only a decided match has a report.** A match closed by a server stop before its round is decided has none, as before. One stopped while it lingers on its scoreboard has none afterwards either, but the door may already have kept the result it reported while live (amended 2026-12-14, below); the ledger and the matches database keep it once.
- **`GET /matches/{id}`** returns `{"state":"ended","result":{...}}`. The body is signed with the ticket key, under the label `match-result`, in the `x-arena-signature` header. The label keeps a result's signature from passing for any other signed message, such as the instance directory.
- **Amended 2026-12-14** (the user's report: "rewards came in very slow in the scoreboard"): the result is final from the tick the round is decided, so a live match lingering on its scoreboard (5 s) reports it too, `{"state":"live","result":{...}}`. The door keeps it then; the match stays seated until it ends. With checks every second (below), the result and its rewards reach the page within about a second of the round's end, instead of 5 to 10 s (the linger, then up to one 5 s check).

### The door records, once

- **The door remembers how it made each match** (`results::Issued`): queue, challenge or custom, the size, and which player id and account holds each seat. It forgets them 26 minutes after issuing them (the 21-minute match plus 5 minutes' grace).
- **It asks about every match it still remembers**, not only those with a player still connected. A match whose players all closed their tabs still gets its result. It asks every 5 seconds, as before (every second since the 2026-12-14 amendment).
- **A result counts only when** the signature verifies, the report is for the match asked about, and its seats match the door's: the same number, and every joined seat's account the same as the ticket's. Anything else is refused and counted.
- **Guests play but keep nothing.** A match with no account at all is not stored. In a match with some accounts, the guests' seats are stored without an account, so their opponents' histories show them by their guest handle.
- **A seat "left"** when nobody joined it, or its player was gone at the end.
- **Standing.** Each seat has won, lost or drawn. A time-limit end is a draw.
- **Once only.** A repeated report (two checks overlapping, or a restart) is ignored by the database (`ON CONFLICT DO NOTHING`).

### A database of its own

- **`arena_matches`**, in a `matches-db` PostgreSQL container, at `ARENA_MATCHES_DATABASE_URL`. Without the URL, results are not stored and the history answers 404, as accounts are off without theirs.
- **Tables.**
  - `matches`: id, kind, mode, outcome, ticks, ended (Unix seconds).
  - `match_players`: one row per seat: team, account (NULL for guests), handle at the time, standing, left early, and the scoreboard (damage done and taken, healing done and received, killing blows).
- **Migrations** are numbered and run under an advisory lock, like the accounts store. The accounts store's connection code is shared.
- **Deleting an account** forgets it here too. Its seats keep their scores, for the other players' histories, but lose the account and the handle. If the matches database cannot be reached at that moment, the door logs an error. The account itself is still deleted.

### The history

- **`GET /api/matches/history`** returns the logged-in account's last 50 matches, newest first. Each has its kind, mode, outcome, the account's standing and team, the length in seconds, the end time and every seat: handle, team, whether it is the account's own, standing, left, and the scoreboard.
  - It answers 401 to a guest, 404 without a matches database and 429 past 10 reads in a burst per account.
- **The page.** **Match history…** in the launcher page's account menu opens a dialog:
  - the record over the matches shown (won, lost, drawn);
  - one row per match: Victory, Defeat or Draw (green and red edges), the mode and kind, the opponents, the length and when it ended;
  - a row opens into both teams' scoreboards, the account's own line in gold.

### Numbers

| What | Value | Why |
|---|---|---|
| History length | 50 matches | Enough to see a session; ratings (slice 2) read their own tables. |
| History reads | 10 in a burst, one every 3 s after | The dialog reads once when it opens. |
| How long the door remembers a match | 21 + 5 minutes | The longest match, plus time to hear its end. |
| How long the world keeps a report | 10 minutes | Unchanged from the ended-match record. |
| Result checks | every 1 s (5 s until 2026-12-14) | Rewards show on the scoreboard within about a second; one small status request a second for each seated match. |

## Consequences

- **Slices 2 and 3 start from a stored, trusted result.** Ratings and rewards are worked out from it in the door.
- **Known gap: a door restart loses the matches in flight.** Their results are not stored, because the door no longer knows who held the seats. Slice 2 can store the issued matches if this matters for ranked.
- **Known gap: matches are kept for ever.** Nothing expires them yet. A row is about 100 bytes a seat.
- **The privacy notice** now says the game keeps match results.

## Verification

- **Unit tests:**
  - the report is built from a finished session with holders and scores;
  - only a result signed with the ticket key, under its label, for the match asked about, counts;
  - seat mismatches are refused, guests-only matches keep nothing, and a seat that never joined has left;
  - the store keeps a match once, reads it back in each player's history and forgets a deleted account.
- **End to end (`tests/identity.rs`):** two accounts queue a 1v1 and close their connections. A stand-in world server reports the result, signed. Both histories show it, once, with the right standing, handles and scores. A guest gets 401.
- **Browser:** scenario 72 in `docs/BROWSER.md`, pending.
