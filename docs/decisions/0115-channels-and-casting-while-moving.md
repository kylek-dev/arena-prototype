# ADR 0115: Channels and casting while moving

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-channels`, slice 1.13b of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Builds on [ADR 0048](0048-server-authoritative-casting-and-resources.md) (casting, costs and the GCD), [ADR 0058](0058-cast-buffer.md) (the cast buffer), [ADR 0100](0100-area-shapes-caps-and-friendly-rules.md) (areas), [ADR 0107](0107-spell-schools-and-lockouts.md) (lockouts), [ADR 0109](0109-owner-only-kit-state.md) (concealment) and [ADR 0114](0114-procs-and-modifiers.md) (procs, instant modifiers). Mechanics M59 and the moving part of M23 of [CLASS-MECHANICS.md](../../planning/CLASS-MECHANICS.md).

## Context

Two kits channel: Millwheel (Gladiator: 3 s, 4 pulses around the caster, walking at 70% speed, needs the target within 4 m to start) and Floodtide Canticle (Tidesinger: 4 s, 8 heal pulses on up to 3 allies, a cleanse and 20 Cadence only if it completes, stopped by an interrupt of Song, a stun or line of sight). Sap Draught (Wildkeeper) is usable while moving. A timed cast so far applied its effects once, at its end, and was interrupted by any walking unless `cast_while_moving`.

## Decision

### The channel

An ability's optional `channel = { pulses, move_percent?, follow = true, on_complete = [] }` makes its timed cast a channel lasting `cast_time_ms`.

- **Pulses by count.** Its `effects` act `pulses` times (1 to 30, at most one a tick), evenly: a pulse fires on each tick where `elapsed × pulses / total` grows, the last as the channel ends. A count, not an interval, so any length divides into whole ticks (750 ms is not a whole tick at 30 Hz).
- **Through an area.** Every pulse picks its units again through the ability's `area` (no delay or zone), so line of sight, range and caps are judged per pulse, and the channel runs on when its target dies or slips into stealth. A channel without an area must be `Self`. `follow = false` (only with an area around the caster) keeps the area where the caster stood when it began; that point is the cast's existing `point`.
- **The cast's target in its area.** A new area filter condition, `IsCastTarget`, holds for the unit the cast names, so `Any { IsCastTarget, TargetHasAura { own } … }` is Millwheel's "the current target plus enemies carrying the Gladiator's debuffs". Where an area's filters name it, the target takes the area's first place, so nearer qualifying units never push it out of the cap. Only in an area's `filters` (in an `Any` or `All` too), on an ability cast at a unit, and never in a telegraph or zone.
- **Paid at the start.** Its resource and health costs, its cooldown (charges included) and the GCD are paid as it starts. Ending early refunds nothing, not even the GCD.
- **Completion.** Only a full run is a completed cast: after its last pulse, `on_complete` effects act once through the same area, and `CastCompleted` with everything keyed on it (`OnSpellCompleted` gains, beats, `NoSpellCompleted`) follows. Per-pulse effects raise their own events, so gains on blows or heals, procs and stealth breaks happen per pulse.
- **Each tick** only the caster is checked: alive, not stunned, incapacitated or feared, not silenced or locked out of its school (or disarmed, for a weapon blow), not unable to act, and not moving unless `cast_while_moving` (forced moves count). Target, range and conditions are judged at the start only; that is Millwheel's start condition (an `Enemy` ability with a 4 m range).
- **Interrupts** end it and lock its school like any cast (`lockable` counts channels). Death ends it (`CasterDead`).
- **Another cast.** A press the real cast path accepts (lag compensation, relays and every gate as for any press, judged as if the channel were not running) ends the channel (`Cancelled`) and casts at once; a refused press leaves it running. This holds for an off-GCD press too: an accepted off-GCD ability ends the channel like any other (a proposed default, for the user to confirm; the alternative is to let off-GCD abilities go off without ending it). In its last cast-buffer window it blocks like any cast, so a press there is held. The client's Escape cancel ends it like a cast.
- **Moving.** `move_percent` (1 to 100, only with `cast_while_moving`) slows its caster's walk while it lasts; speed returns when it ends.
- Validation refuses: a channel without a cast time, on a passive, with `spend_all`, summons, relays, `instant_in_stealth`, moves or teleports, a delayed or zone area, or one around a summon. `ModifyAbilities { instant }` never makes a channel instant.

### Casting while moving

`cast_while_moving` stays the one per-ability flag for timed casts and channels; instants ignore it (Sap Draught, being instant, was already usable on the move). The client replay keeps an active channel that slows its caster and only counts it down (`Arena::set_replaying`), so walking while channelling predicts the server's pace without corrections.

### Wire, HUD and bots

No wire change: a channel rides `WireCast` (its fixed point in `point`, validated per spell), and other players see it as they see casts (concealment as ADR 0109). Spell indices are varints, so the data passing 128 spells only lengthens an index to two bytes. `PROTOCOL_VERSION` stays 36; `RULES_VERSION` 30. The generated spell table carries `channel` and the `IsCastTarget` condition. The cast bar drains a channel from full in teal (palette swatches) instead of filling in gold, marked between its pulses; its endings start from the drained fill and a completed one flashes teal (pending human review, docs/UI-REVIEW.md). The bot policy presses nothing while its fighter casts, so bots never break their own channels.

## Not expressed

- A single-target channel at a unit (no area) is refused; no kit needs one.

## Consequences

Fixtures on `test_melee`: `test_millwheel` (its target and enemies bearing the caster's Test Pin or Test Venom, the target first), `test_floodtide` (its Energy gain on completion is a gain rule with `abilities`), `test_wake` (fixed pulses) and `test_draught` (a timed cast while moving). The headless channels scenario drives two channels with the bot policy.

## Amendment (2026-12-13, Phase 3a Nightblade)

`IsCastTarget` may also be a `Conditional`'s own condition (not inside `Any` or `All` there), on an ability cast at a unit that acts as it lands (no telegraph, zone or channel): the unit the cast names takes the `then` effects and every other unit the area picks the `else` effects. Twilight Reel deals 8% to its main target and 4% to each other enemy this way. The cast's target rides the effect resolution (`Before::cast_target`); effects no cast at a unit resolves (zones, telegraphs, channels, procs) see none, so the branch is `else` there, which the loader refuses anyway. `RULES_VERSION` 38.
