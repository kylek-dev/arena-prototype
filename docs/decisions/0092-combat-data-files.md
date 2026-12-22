# ADR 0092: Combat data files

Date: 2026-12-12. **Status: proposed (implemented on `auto/class-data-loader`, slice 0.2 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Carries out the "tunable combat data" part of [ADR 0091](0091-class-kits-and-tunable-combat-data.md) and extends the data contract in [ABILITIES.md](../ABILITIES.md).

## Context

ADR 0091 decided that every gameplay number is data the user can tune without changing code, that the server and the client load the same versioned files, and that a match records the data version. Until now the numbers were constants in `crates/arena-sim` (`spells.rs`, `arena.rs`, `formulas.rs`, `auto_attacks.rs`), and nothing loaded data.

The rules must stay pure (AGENTS.md): integer, fixed-tick, deterministic, with no file, OS or network I/O. The browser client compiles the same rules to WebAssembly, and bots and tests run them in-process.

## Decision

- **Format: TOML**, as ABILITIES.md proposed. `assets/data/combat.toml` holds the global rules (GCD, haste step, melee reach, cast buffer, aura clamps, crit, resilience, diminishing-returns steps and reset window, area caps). `assets/data/classes/<class>.toml` holds one class: id, display name, role, class colour (a palette swatch id), health pool, resources (maximum, start, regeneration, decay, gains), auto attack, guide text and its abilities. Times are milliseconds and distances millimetres, integers only.
- **Parsing lives in `arena-sim`** (`crates/arena-sim/src/data.rs`), with Serde and `toml` (pinned, unknown fields rejected everywhere), so the rules read their own numbers with no new crate and no dependency cycle. The class colour is checked against `arena-palette`, which has no dependencies.
- **Embedded at compile time** with `include_str!`, parsed and validated once on first use into an immutable `CombatData` (`CombatData::embedded()`, a `OnceLock`). The rules never touch files at run time, and the native server, the WebAssembly client, bots and tests all read identical bytes. `CombatData::from_sources` parses any other text, for tests and later tools (an editor, a development reload).
- **Validation on load** follows ABILITIES.md §9 plus area caps, resource rules, the class colour and the roster. Every error names its file (the two cross-file errors, a missing ability and a missing arena class, name every class file) and, for value errors, the class, ability and field. Invalid embedded data stops the program on first use; the crate's tests load the shipped files, so a build that passes its tests cannot ship invalid data, and `arena-world` validates the data at process start and exits with the errors before serving anything.
- **Data version:** a deterministic FNV-1a 64 hash over each file's path and bytes, the rules file first, then the class files in a fixed order (`CombatData::version()`, printed as 16 hex digits). Comments count, so any edit to a file changes the version. `arena-world` logs it as `combat_data` at process start and with the `match_id` when a match or hub world starts, and `arena-headless` prints it (and reports it as `combat_data_version` in its JSON).
- **Spell ids stay as they are for now.** Data ids are stable strings (`rift_bolt`) mapped to today's `SpellId` enum by a checked table; loading fails if a `SpellId` has no ability or an ability names an id the rules do not know. Slice 0.3 replaces the enum and the wire ids (done: [ADR 0093](0093-one-spell-list.md)).
- **Tests do not depend on tuning.** Loader tests read a frozen copy of the slice-0.2 data in `crates/arena-sim/tests/fixtures/combat-data-0.2/`, not the shipped files: the value tests prove the conversion from that fixture to the rules' ticks and shapes gives exactly the old constants, and the negative tests edit the fixture. No test compares the shipped files with old numbers, so retuning `assets/data` never breaks them. That the shipped files equal the old numbers was proved when the slice landed: they are copies of the fixture, and `arena-headless` simulations gave state hashes identical to `main`. The fixture changes only when the format does.
- **No behaviour change.** Today's four-spell kit is the PlagueDoctor's file and the 14 effect test spells are a `test` class's file, with identical values. Until per-player kits (slice 0.5) every fighter is still a PlagueDoctor that knows all 18 spells and pays with its Mana, so validation requires a `plaguedoctor` file with Mana and every ability cost to be Mana or `None`; slice 0.5 lifts both. Health and resources stay `u16` until slice 0.4, so validation keeps pools and amounts within 65,535.

## Consequences

- The constants that held these numbers are gone. Code and tests read them from data (`SpellId::Pulse.spell().range`, `arena::max_health()`, `spells::max_resource()`, `arena::max_cast_buffer_ticks()`), so retuning a number does not break tests that check behaviour.
- New keys are parsed and validated before any code uses them: diminishing-returns reset window, area caps, resource decay and gains, and melee auto attacks. Slices 1.1, 1.2, 1.3 and 1.9 wire them.
- The diminishing-returns steps (100 %, 50 %, 0 %) and the 20 s reset window are proposed defaults for the user to tune; the file says so.
- The stat-template budget (`SECONDARY_STAT_BUDGET`, 70, made as 100 less 30% resilience) stays a constant because stat templates are compile-time values; until stat templates move to data, retuning resilience does not change it. Stat templates, movement speed, jump physics and the old unused auto-attack swing constants move to data with the slices that use them. Effects per ability stay capped at `auras::MAX_SPELL_EFFECTS` (4), a storage limit that validation enforces.
- Changing data means rebuilding: the files are embedded. A development reload between matches (ADR 0091) can use `from_sources` later.
- **Protocol:** unchanged in this slice. When slice 0.3 bumps the protocol, the server's `Welcome` message should carry the data version so a client can tell it plays by different numbers (done: `Welcome.data`, [ADR 0093](0093-one-spell-list.md)).

## Open items

- The client's hit and heal feedback still says "Rift Bolt hit · 40 damage" and guesses the spell from the amount; slice 0.6 replaces both with spell ids in the events.
- The per-class multipliers for damage, healing and health from TEMPLATE.md "Tuning" are not in the format yet; slices 0.4 and 0.5 add them with per-class pools and kits.

## Alternatives considered

- **A separate data crate** (like `arena-map`): the rules would have to depend on it for their own numbers, and it would need the rules' types (`SpellId`, `Control`), a cycle.
- **Generating Rust constants from the files in a build script:** keeps today's constants but needs a second parser at build time, and the rules could never load other data (tests, development reload).
- **Reading files at run time on the server:** breaks the pure rules and the browser client, and lets the server and client disagree.
