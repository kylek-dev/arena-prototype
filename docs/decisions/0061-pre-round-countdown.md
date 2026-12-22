# ADR 0061: Pre-round countdown

Date: 2026-11-28. **Status: proposed (implemented; `PROTOCOL_VERSION = 14`,
`RULES_VERSION` unchanged)**, from the user's playtest note of 2026-11-28:
"no countdowns in the matches, it starts immediately".

Builds on [ADR 0044](0044-authoritative-match-server.md) (the authoritative
match, now world, server and its waiting phase) and
[ADR 0048](0048-server-authoritative-casting-and-resources.md) (prediction
of movement only).

**Amended 2026-12-13 by [ADR 0119](0119-preparation-phase.md)** (the
user's decision): a match with a preparation phase (15 s by default) does
not count down. The phase replaces the frozen wait, so play (behind closed
gates) starts as soon as every seat has joined; the total wait is the
phase's 15 s. A match with no phase (`round.preparation_ms = 0` or
`--preparation-seconds 0`) still counts down as below. The `Countdown`
message and `--countdown-seconds` are unchanged.

## Context

A match waits until every seat has joined and starts on the next tick. The
moment the last player's character appears, the round clock runs and the
other team may already be moving: there is no beat to get ready, and the
page never says the fight is about to begin.

## Decision

- **The countdown extends the waiting phase.** Once every seat has joined,
  the session holds the match for `Limits::countdown` more ticks before it
  runs. Nothing about waiting changes: snapshots stay at tick 0, inputs are
  acknowledged but never act, and the client predicts nothing while waiting.
  So nobody moves, casts or is mispredicted during it, and the round clock
  (which counts arena ticks) starts with the round. The rules and replays are
  untouched (`RULES_VERSION` stays 8).
- **One message tells it.** `ServerMessage::Countdown { ticks }` (variant 10,
  protocol 14, `1..=MAX_COUNTDOWN_TICKS`, a minute) goes to every connection
  when the countdown starts, and to each seat or spectator attaching during
  it with the ticks left. The client turns it into a deadline on its own
  clock and reports `countdownMs` in its status while waiting; the page
  shows it.
- **Length.** `arena-world --countdown-seconds N` (0–60, default 5).
  `Limits::default` is 0, so tests and tools start at once unless they ask;
  the smoke test runs with 0 so the bots play their whole window.
- **Hub worlds** have no rounds and no countdown.

## Consequences

- Every match takes the countdown longer to start; a disconnect during it
  changes nothing (the round starts on time, and the existing absence rules
  apply).
- A client that misses the message (a frame lost) simply shows waiting until
  the round starts.
- The page shows the seconds left large in the middle of the arena
  (`MatchCountdown`), anchored on each `countdownMs` and counted down
  locally, and the waiting banner says every player has joined; pending
  human review.

## Alternatives considered

- **A countdown in the rules** (the arena holding everyone for its first
  ticks). Deterministic everywhere, but it changes the rules, every round
  limit and replay, and needs the countdown in `Welcome` for prediction; the
  waiting phase already holds everyone, server-side.
