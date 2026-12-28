# ADR 0215: The rules and the protocol in files by topic

Status: proposed (2026-12-28).

## Why

The rules' biggest files (`arena.rs` 14,059 lines, `data_tests.rs` 11,705, `data.rs` 9,209) were read and edited by every task on the rules. An agent had to search them for its topic, and two agents on different topics edited the same file. The goal is less to read and fewer merge conflicts, not faster builds ([research](../research/2026-12-28-crate-split.md)).

## Decision

- **Same crates, same public paths.** `arena_sim::arena::X`, `arena_sim::data::X`, `arena_sim::spells::X` and `arena_protocol::X` stay as they were: each parent file declares its parts and re-exports them with `pub use`.
- **The parent file keeps what all parts share:** imports, limits, the central type. Each part starts with `use super::*;`, so moving an item between parts needs no import edits.
- **Private stays private.** An item or field another part uses is `pub(super)`; the rest has no visibility.
- **Moves only.** No rule, number, text, test or order of steps changed.

| Parent | Parts |
|---|---|
| `arena-sim/src/arena.rs` | `tick` (the order of a tick), `input`, `events`, `combatant`, `roster`, `position`, `round`, `hub_world`, `cast_checks`, `targeting`, `effect_queue`, `damage`, `movement`, `aura_step`, `resource_step`, `summon_step`, `zone_step`, `anchor_step`, `proc_step`, `spread_step`, `rolls`, `hash`, `sandbox`, `preview`; tests beside them, `<topic>_tests.rs` and `<class>_tests.rs`, and the oldest ones in `tests/` |
| `arena-sim/src/data.rs` | What the files hold: `rules`, `class`, `units`, `ability`, `effect`. Their checks: `check_rules`, `check_class`, `check_icons`, `check_ability`, `check_conditions`, `check_units`, `check_references`, `check_effect`. Tests by topic and by class in `tests/` |
| `arena-sim/src/spells.rs` | `kit`, `from_data`, `ids`, `kinds`, `effect`, `spell` |
| `arena-sim/tests/spell_tables.rs` | `effects`, `rows`, `table`, `types`, `icons` |
| `arena-protocol/src/lib.rs` | `versions`, `client`, `server`, `snapshot`, `fighter`, `events`, `identity`, `privacy` (beside `delta`, `prediction`, `cooldowns`); tests by the same families in `tests/`, the pinned bytes in `tests/layout.rs` |
| `arena-headless/src/bots.rs` | `file`, `resolve`, `conditions`, `choose` |
| `arena-world/src/door/queue.rs` | `messages`, `matchmaking`, `presence`, `chat`, `matches`, `connection` |
| `arena-world/src/session/tests.rs` | `seats`, `inputs`, `results`, `views` |

## What stays big

`Arena::advance` is one method of 2,700 lines and has `arena/tick.rs` to itself. It declares about sixty local values its phases share, so cutting it means a new state type and a review of its own, not a move. Until then two tasks that both change the tick still meet there.

## Consequences

- A new rule goes to the file of its topic; a new class test to that class's file.
- A new part needs its `mod` line in the parent and, if others use it, a `use`.
- Git shows the history of a moved line with `git blame -C -C`.
- `tests/domain/network.test.ts` reads the protocol number from `versions.rs`.
