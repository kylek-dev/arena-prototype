# ADR 0103: Shields and modifiers

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-shields`, slice 1.4 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0102](0102-telegraphs-and-ground-zones.md) (zones), [ADR 0098](0098-diminishing-returns-conditions-and-passives.md) (conditions and passives), [ADR 0096](0096-spell-aware-combat-events.md) (the event vocabulary, where `Absorbed` and `Dispelled` were reserved) and [ADR 0091](0091-tunable-combat-data.md) (every number in data).

## Context

Matrix rows M13 (absorb shields), M14 (shield break triggers), M15 (healing reduction), M16 (healing-done modifiers) and M17 (filtered damage modifiers) had no rules. Damage went straight to health; the only modifiers were unfiltered `DamageDone` and `DamageTaken` auras and the passives' spell and category bonuses. Nine kits need shields (Tempered Hide, Clotting Ward, Breakwater Veil, Ossuary Mantle...), seven a healing cut (Serrated Draw, Slagburn, Thinned Blood...), and a few filtered modifiers (Champion's Challenge, Unleash the Starved).

## Decision

### The pipeline

One order for every blow and heal, written down so kits can reason about it:

- **Damage:** base amount (with its count scale) → the dealer's damage-done modifiers (its auras whose filter passes this blow, plus its passives' spell and category bonuses; one sum, clamped to `modifier_limits`) → the taker's damage-taken modifiers (auras whose filter passes; one sum, clamped) → crit and resilience, when enabled → **shields** → health. The two modifier sums multiply, rounding down (`modified_damage`).
- **Healing:** base amount → the healer's healing done (its `HealingDone` auras, each with its missing-health bonus, plus its passives; one sum clamped to `min_healing_percent`..`max_healing_percent`) → the target's healing taken (every increase and every reduction summed, like damage taken, then clamped to the healing limits; changed by the user 2026-12-12, below) → health, up to maximum.
- Modifiers read the state before the tick's damage (simultaneous resolution): an aura landing this tick changes nothing until the next. Damage over time and heals over time run the same pipeline on each pulse. Swings are `Physical` blows with no spell (no passives).

### Shields (M13)

- `Shield { amount, duration_ms, scale, stack, max_percent, on_depleted, on_removed }` is a buff aura that holds an amount. `scale` adds one input: `CasterMaxHealth { percent }`, `TargetMaxHealth { percent }`, `CasterMissingHealth { percent }` (1–100), or `PerSummon { percent_per, max_percent }`: `percent_per` (1–100) of the caster's maximum health per summon the cast consumes, at most `max_percent` (counts 0 until summons, slice 1.10, which only supplies the count). Ossuary Mantle, 10% plus 8% per Ghoul up to 34%, is `amount` 10% of the pool, `PerSummon { percent_per = 8, max_percent = 24 }` and `max_percent = 34`. `amount` may be 0 only with a `scale`.
- **Stack** (per shield): `Replace` (default) starts the caster's own shield over at the new amount; `Add` adds the new amount to what it still holds (Sun Tithe: new tithes add to it). Either way its time starts over. `max_percent` (1–1000, optional) is the most that one shield holds, in percent of the bearer's maximum health (Sun Tithe: 20%); the unit's cap for all shields still applies over it. A shield cannot be conditional, lie in a zone rule or target an enemy.
- **Consume order** is one rule for every unit, `shields.consume_order` in `combat.toml`: `Oldest` (shipped, proposed), `Newest`, `Smallest` or `SoonestToExpire`; ties go to the shield that landed first. A blow drains shields in that order and the rest reaches health; each shield it touches emits `Absorbed { actor, target, amount, source, shield_caster, shield }` before the blow's `Hit`. `Hit.damage` is the health part only (capped at the health the unit had), and a blow shields took whole still sends a `Hit` with 0, so "struck" means the same thing as before (it breaks incapacitate, starts engagement).
- **Stacking** is additive, across casters and spells, up to `shields.max_absorb_percent` of the bearer's maximum health (shipped 50, proposed). A shield landing past the cap holds only the room left; with no room it does not land (no event). A recast of the same caster's shield counts only the others, and it moves to the end of the unit's list, so it drains as the newest. Blows in one tick drain in event order; removals in a tick land before that tick's damage.
- `RemoveShields { max }` (harmful) strips the target's shields, newest first, at most `max` (default all, 1–16), each with `AuraRemoved(Dispelled)` and a `Dispelled` event, placed before the first `Hit` on that unit in the tick. It removes nothing else.
- Each shield's remaining amount is part of the aura (`Aura.amount`, 0 on every other aura), checked by `Combatant::is_valid` (1 to `MAX_AMOUNT` on a shield, 0 elsewhere, the sum within the cap) and covered by the state hash.

### Break triggers (M14)

- `on_depleted` fires when damage drains a shield to nothing (`AuraRemoved(Broken)`); `on_removed` when an effect strips it (`AuraRemoved(Dispelled)`). Expiry (`Expired`), a refresh or death fires neither: a shield drained or stripped in the tick its bearer falls fires nothing.
- Each is `{ to = "Caster" | "Bearer", effects }`: helpful effects only (no damage, crowd control, slow or interrupt) plus `GainResource { resource, amount }`, which names a resource of the class, goes only to the `Caster` (the bearer may be of another class) and is allowed nowhere else until slice 1.9. They fire as the shield's caster and spell. A shield's trigger effects follow it among its spell's leaves, `on_depleted` first, so an aura a trigger leaves has its own effect index.

### Healing reduction (M15) and refresh

- `HealingTaken { percent, duration_ms, spread_max_ms }`: a negative percent cuts healing received (a debuff), a positive one raises it. `spread_max_ms` (at most `duration_ms`) is the cap a spread copy will have; spreading arrives with slice 1.13 (done in 1.13c, [ADR 0116](0116-spreading-and-consuming-damage-over-time.md)).
- `RefreshAura { ability }` starts the caster's own auras of `ability` on the target over at their full time (`AuraRefreshed`). The named ability must leave an aura. Crowd control is never refreshed this way (diminishing returns stay the only way a control's time is set).

### Healing done (M16)

- `HealingDone { percent, duration_ms, missing_health }` aura and passive (`HealingDone { percent, missing_health }`). `missing_health = { every_percent, percent, max_percent }` adds `percent` for each whole `every_percent` of the healer's health missing, at most `max_percent`. `percent` may be 0 only with `missing_health`.

### Filtered damage modifiers (M17)

- `DamageDone` and `DamageTaken` take `category` (only blows of that category count; `Pet` is the hook for pet damage until 1.10; `Radiant` arrives with its category in 1.8) and `except_caster` (the modifier ignores blows to, for `DamageDone`, or from, for `DamageTaken`, the aura's own caster). Unfiltered modifiers are as before.

### Limits

`modifier_limits.min_healing_percent` (−100–0, shipped −90) and `.max_healing_percent` (0–1000, shipped 200) clamp healing modifiers, as the damage limits clamp damage.

### Wire (`PROTOCOL_VERSION` 25)

- Each aura carries its `amount` (a varint after `remaining_ticks`; one byte for a non-shield aura). In a delta, a shield whose amount changed resends the aura list (`MASK_AURAS`) as any other aura change.
- `Absorbed` and `Dispelled` (reserved since protocol 19) are now sent. When a tick passes the event limit, an `Absorbed` with a periodic source is dropped with the periodic hits and heals. Decoding refuses an `Absorbed` of 0 or naming a spell without a shield, a `Dispelled` whose spell strips nothing or whose aura is no shield, an `AuraRemoved(Dispelled)` of a non-shield, and an `AuraRemoved(Broken)` of an aura that is neither a shield nor an incapacitate. Snapshots refuse auras the rules could not hold (an amount on a non-shield, a shield of 0, shields past the cap).
- The largest server frame (a full hub world, every aura a full shield, every DR window and area at its widest) measures 22,506 bytes, 24,250 with two-byte spell indices (from 20,009 and 21,753); the 32 KiB limit holds.

### Client (pending human review)

- Health bars (unit frames and nameplates) draw what shields absorb as a hatched pale-sky band just past the health, against the bar's end when health and shields overfill it. The unit tooltip lists "Absorb", a shield's aura icon "Absorbs N".
- Floating combat text shows "Absorbed" (in sky) for the player's blow that shields took whole; a partly absorbed blow shows its health number only. The amount it carries is clamped to `MAX_AMOUNT`.

### Fixtures

On `test_melee` only: `test_ward` (a 6,000 shield), `test_clot_ward` (3,000; depletion refunds its caster 10 Energy, removal quickens its bearer), `test_hide` (15% of the caster's maximum health), `test_tithe_ward` (2,500 that each recast adds to, at most 20% of the bearer's maximum health), `test_sear` (healing taken −30%, spread cap 5 s), `test_reopen` (a blow that refreshes the caster's sear), `test_bled_thin` (healing done +1% per 4% missing, at most +20%), `test_challenge` (damage done −30% except to the caster, Shadow damage taken +20%) and `test_guardbreak` (strips shields, then a blow). Test values. `arena-headless` with no arguments also runs a shield scenario.

### Versions

`RULES_VERSION` 18. `PROTOCOL_VERSION` 25.

## Consequences

- Kits write shields, healing cuts and filtered modifiers as data; ABILITIES describes the fields.
- **Deferred:** spread copies (1.13); `PerSummon` counting summons (1.10); the `Radiant` category (1.8); resource gains outside shield triggers (1.9); a shield on an enemy; dispel types on shields (1.6); an "except one source" filter other than the aura's caster.

## Open items

- Proposed for the user to confirm: consume order `Oldest`, cap 50% of maximum health, healing limits −90/+200, a shield without room not landing, removal before same-tick damage, a recast shield draining as the newest.
- ~~Healing taken counts only the strongest increase (and the strongest reduction), where damage-taken modifiers are summed. Summing increases would match damage; strongest-only keeps stacked healing buffs in check. For the user to choose.~~ Decided by the user (2026-12-12): they all stack (below).
- Absorbed damage is not credited on the scoreboard: `damage_done` and `damage_taken` count health lost only, and nobody gets credit for absorbing. Whether to count absorbs (as damage done, damage prevented, or healing-like credit for the shield's caster) is for the user to choose.
- For human review in the browser (`docs/UI-REVIEW.md`): the absorb band on health bars and nameplates, its overfull placement, and the "Absorbed" text.

## Changed by the user, 2026-12-12

- **Healing-taken modifiers all stack.** Every `HealingTaken` increase and every reduction on the target is summed, like damage taken, and the sum is clamped to `modifier_limits.min_healing_percent`..`max_healing_percent` (−90…+200); before, only the strongest increase and the strongest reduction counted. Two healing reductions from different casters now cut twice as deep, down to the floor. `Auras::healing_taken_percent` sums them; `RULES_VERSION` 26 (outcomes change, the wire does not).

## Amendment: a bonus that leaves one ability alone (2026-12-14, proposed)

Seamrend raises the Riftcaller's Arcane damage by 20%, but the slice 1 decision (proposed, to confirm) leaves its execute, Fold Shut, unraised. `DamageDone` gains `except_ability` (an ability some class file defines): that ability's own direct blows do not count for the bonus, as `except_caster` leaves out blows to the aura's caster; a blow carries the spell that dealt it for the check. `DamageTaken` has no such filter. How modifiers stack is unchanged and recorded here: damage-done and damage-taken changes from different auras add up, then the `modifier_limits` clamp (−90% to +200%) applies; the Riftcaller's three damage-taken reductions (Bent Haven 20%, Warp Mantle 30%, Crossing Seam 25%) reach 75% together, which needs two Riftcallers (Crossing Seam guards another unit, never its caster); one reaches 50% on itself and 45% on an ally. `RULES_VERSION` 45.

## Amendment: damage a unit deals itself (2026-12-14, proposed)

Seamrend's +20% Arcane raised Brimming's burn, Arcane damage the Riftcaller deals itself (300 became 360 a second). A unit's damage-done modifiers and damage passives now never change a blow it deals itself; its damage-taken modifiers still do (Warp Mantle lowers the burn). `RULES_VERSION` 45.
