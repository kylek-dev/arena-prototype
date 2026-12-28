# Backlog: Lane A and Lane B queues

## Lane A — Autonomous Queue (Machine-Verified)

Ordered from [ROADMAP.md](../ROADMAP.md) and automated critic opportunities:

_Empty: every item was completed on 2026-11-25 (see "Completed by Loop"). Next work is the Lane B follow-ups below, or a critic audit to refill this queue._

## Lane B — Human-Reviewed Queue (Visual / UI / Feel)

Agent implements on a branch, runs automated checks + WASM build, and appends a `pending human review` entry to [docs/UI-REVIEW.md](../../docs/UI-REVIEW.md):

Follow-ups from the 2026-11-29 stack (#149 onward), if they matter in play:

- [ ] (Lane A + B) Tab targeting ignores line of sight (ADR 0062): an enemy behind a pillar in the cone can be selected, and a cast at it then fails as before. The engine could report a per-unit line-of-sight flag beside the positions.
- [ ] (Lane B) Nameplates hide while Settings is open, so nameplate setting changes show only once it closes; a live preview behind the settings window would help.
