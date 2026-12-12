# ADR 0094: Health at scale

Date: 2026-12-12. **Status: proposed (implemented on `auto/class-health-scale`, slice 0.4 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0091](0091-class-kits-and-tunable-combat-data.md) (health pools in the tens of thousands, reference 30,000), [ADR 0092](0092-combat-data-files.md) (combat data files) and [ADR 0093](0093-one-spell-list.md) (one spell list).

## Context

After slice 0.3 every fighter had 100 health and one resource, both `u16` in the rules and on the wire, and the loader capped every amount at 65,535. ADR 0091 asks for pools in the tens of thousands with damage and healing written as a share of a 30,000 reference pool, and the nine kits need up to three resources each (Mana plus Toxicity, Momentum, Dread and so on). A `u16` cannot hold a 30,000 pool once buffs, crits and sums are applied, and one resource slot cannot hold a kit.

## Decision

- **Health and amounts are `u32`** in the rules (`Combatant.health`, `ArenaKit.max_health`, damage, healing, over-time totals, costs, events), on the wire (`FighterState.health`, `Hit`/`Healed` amounts, delta health) and in the page. The loader caps every amount, pool and resource maximum at `MAX_AMOUNT` = 4,000,000, about a thousandth of `u32::MAX`, and the rules' math saturates (percent modifiers, crits and resilience compute in `u64` and clamp), so no sum of data values can wrap. Heals clamp at the pool, damage stops at 0.
  - Why `u32` and not `u64` or floats: 4 billion is far beyond any pool, postcard writes `u32` as a varint (a 30,000 value costs 3 bytes, a 100 one byte), JavaScript holds it exactly, and the rules stay integer and deterministic.
- **Each class has its own pool from data** (`health_pool`), and every shipped class file says `30_000 # proposed default (ADR 0091), user to tune`. Every fighter still plays the arena class (Plague Doctor) until slice 0.5.
- **Spell amounts are scaled 300 times** (100 → 30,000), so each spell keeps its share of a pool. The scaling is proposed, user to tune, and the class files say so: Pulse 25 → 7,500 (25 %), Rift Bolt 40 → 12,000 (40 %), Mend 30 → 9,000 (30 %), and the test class the same. The class files say the share beside each number. The frozen slice 0.2 fixture (`crates/arena-sim/tests/fixtures/`) keeps its old values; separate tests load 30,000-pool data with amounts derived as percentages, and data at the 4,000,000 limit, to show the math saturates.
- **Resources stay small integers** written in each kit's file (Mana 100 today; kits keep 100 or less). **A fighter carries every resource of its class**: `Combatant.resources` is an inline list of up to `MAX_RESOURCES` (4) `u32` values in the class file's order (`Resources`, no allocation, still `Clone`), and `ArenaKit.resources` holds each one's maximum, start, regeneration and decay. Each regenerates and then decays by its own rate at the end of a tick while the fighter lives. The class file may list at most 4 resources. Plague Doctor gains its second resource, Toxicity (max 100, start 0, decays 5 a second); what builds it, and the kit's rule that it decays only after 6 s without building, arrive with slice 1.9 (until then it decays whenever it is above 0).
  - Why a fixed array of 4: it keeps `Combatant` small and allocation free, gives one encoding per state, and 4 covers every planned kit (the most is 3).
- **Wire (protocol 17):** `FighterState.resources` is a length-prefixed list of `u32` varints (at most 4; decoding refuses more without allocating), and a delta's resource field sends the whole list when any value changed. `Combatant::is_valid` refuses a list whose length differs from the class's or a value over its maximum, so a snapshot with a wrong list is refused like any invalid state.
- **Rules version 11:** health, amounts and resources changed, so every outcome and the state hash changed (the hash writes health as 4 bytes, then the resource count and each value as 4 bytes).
- **The page:** `adaptSnapshot` accepts health and resources only as safe integers within 0..=`u32::MAX` and their maxima, checks each unit's `resources` against the engine's `resourceKinds` (ids and maxima, 1 to 4), and keeps no 100 fallback. Bars and tooltips show exact amounts with thousands separators (`22,500/30,000`, `formatAmount`), floating combat text shortens from 10,000 (`7,500`, `12.5k`, `+30k`, `formatShort`), scoreboards and spell tooltips use separators, and layout previews take the arena class's pool and resources from the generated table (`ARENA_HEALTH`, `ARENA_RESOURCES`). Unit frames keep one resource bar, the arena resource (the one spells cost); the tooltip lists every resource.

## Consequences

- A kit's numbers read as shares of 30,000; retuning a pool is one number per class file.
- Snapshots grow by about 2 bytes per fighter for health and 2 for the second resource; deltas only when those change.
- Bots and headless policies only ask whether a fighter is alive (`health > 0`), never compare health to a number, and the headless policy checks every resource a spell costs, so they work at any scale; their tests build fighters at fractions of the pool.
- `auto_attacks.rs`'s swing damage (2) is still a code constant at the old scale; no match calls it, and slice 1.2 moves auto attacks into the data.
- A second resource bar on unit frames needs frame art and a review; until then other resources show in the tooltip only.
- Absorbs (ADR 0091's shields) do not exist yet; they arrive with slice 1.4 at this scale.

## Alternatives considered

- **Keep 100 health and scale only the display:** hides the problem; percentage tuning in tens of thousands is what ADR 0091 asks for, and fractional damage would need fixed point anyway.
- **`u64` health:** no pool needs it, and it would cost the page exactness past 2^53.
- **A `Vec` of resources:** allocation per fighter per tick clone, and a second encoding of "no resources"; the inline array is bounded like everything else on the wire.
- **One bar per resource on every frame now:** layout risk on frames the user has reviewed; deferred to a reviewed change.

## Changed by the user, 2026-12-12

- **Health differs by class**, as a balance lever: each class file's `health_pool` is its own (it always was per class in the data, ADR 0095); the shipped values stay the reference 30,000 until Phase 3a sets them. Kit percentages stay written against the 30,000 reference pool (`summons.reference_health` in `combat.toml`), while effects sized by a unit's health at run time (scaled shields, the shield cap, health conditions, Blood per share of health lost) read that unit's own pool. The loader keeps each pool in 1..=`MAX_AMOUNT`; the page sizes every unit by its own class's pool (ADR 0095). A rules test seats two classes with different pools in one match (`classes_with_different_health_pools_share_a_match`, using a test-only per-thread pool override since the shipped pools are equal). No version change of its own.
