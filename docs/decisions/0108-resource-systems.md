# ADR 0108: Resource systems

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-resources`, slice 1.9 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Follows [ADR 0094](0094-health-at-scale.md) (resources per class), [ADR 0099](0099-melee-auto-attacks.md) (`OnSwing`), [ADR 0103](0103-shields-and-modifiers.md) (shield triggers), [ADR 0107](0107-spell-schools-and-lockouts.md) (schools) and [ADR 0091](0091-class-kits-and-tunable-combat-data.md) (every number in data).

## Context

Matrix rows M34–M40 had no rules. Resources only regenerated and decayed at fixed rates; only weapon swings granted any (`OnSwing`), and a shield trigger's `GainResource`. The kits need resources that build from combat (Momentum from blows taken, Zeal from hurt allies, Blood from health lost, Cadence on the beat), drain only after a pause (Dread after 6 s without dealing damage, Momentum out of combat), finishers that spend everything (Quiet Severance, Hollow Rend, Hiltfall, Feast of Fear), health costs (Lifeprice), threshold passives (White Heat, Brimming), gain and regeneration modifiers (Roar of the Stands, Molten Vigil, Sink Beneath) and the Tidesinger's beat (Call and Response).

## Decision

### One event-to-gain mechanism

- A **gain rule** `{ trigger, amount, abilities, max_per_cast, every_percent, range_mm, every_pulse, window_ms, while_aura, unless_aura }` sits in a resource's `gains` or in a `ResourceGain { resource, gain }` passive (a nested table: the loader refuses unknown fields everywhere).
- After a tick's damage, healing, auras, removals and moves have landed, `resources::earned` reads the tick's events (`Hit`, `Healed`, `Parried`, `Immune`, `ControlApplied`, `CastInterrupted`, `Dispelled`, `Displaced`) and four facts events do not carry: health paid for spells, spells completed, beats, and weapon effects that struck. Each fighter's rules are matched against them as the tick began (a fighter down then gains nothing; positions for "nearby" are the tick's start).
- Triggers: `OnSwing` (moved from inline in the swing step into the rules), `OnSwingTaken` (an enemy's swing that struck the fighter; a parried swing, or one an immunity met, does not: the Gladiator's "struck by enemy weapon blows", beside its `OnWeaponBlowTaken`), `OnHit` (each enemy a spell strikes, once per spell and enemy a tick: an area's "per enemy hit"), `OnWeaponBlowDealt` and `OnWeaponBlowTaken` (judged per weapon effect, once per spell and unit a tick; swings are `OnSwing`'s and never count here, and a parried blow is none even when the same spell's hit of another school lands), `OnParry`, `OnControlLanded`, `OnInterrupt`, `OnDamageTaken` (per blow or per `every_percent` of health), `OnAllyDamagedNearby` (per `every_percent` of an ally's health within `range_mm`), `OnHealthLost` (per `every_percent`, health costs included), `OnDotTick` and `OnHealTick` (`every_pulse` keeps every n-th pulse of the aura; an aura extended past its duration has no pulse count, so such a rule skips it), `OnZoneTick` (a periodic hit of a spell with a zone; every pulse), `OnDispel`, `OnUnitMoved`, `OnSpellCompleted`, `OnBeat`. `OnPetHit`, `OnPetDeath` and `OnStrainJump` are reserved and refused until slices 1.10 and 1.13.
- `while_aura` and `unless_aura` keep a rule to a fighter that bears, or does not bear, an aura of an ability. Two rules on one trigger express an override: Soulwither's every second pulse `unless_aura = Gravetide` and every pulse `while_aura = Gravetide`.
- Health shares are counted on a grid of whole shares of maximum health (`resources::shares_lost`), so many small losses add up as one large one would, in integer maths.
- `GainResource` is now allowed in abilities: the **caster** gains, once per unit the ability reaches. In a shield trigger or a dispel's `on_each`, validation already makes its recipient the caster. A shared ability may not gain.
- Every gain (rule or ability) is scaled by the fighter's `ResourceRates` auras, then capped at the maximum.

### Decay that waits, and out of combat

- A resource's `decay` takes `when`: `Always` (default), `NoGain`, `NoDamageDealt`, `NoSpellCompleted` (each `after_ms`), or `OutOfCombat` (`combat.toml`'s `[resources] out_of_combat_ms`, 6 s proposed: no damage dealt to or taken from an enemy). Waits are at most 60 s (`MAX_RESOURCE_WAIT_MS`).
- Each fighter holds a **hold** per resource (`Tempo.holds`): ticks before its decay may run, counted down every tick and restarted by the event it waits on. A round (a fresh fighter) starts inside every wait. Decay still lands on multiples of `every_ms` of the match clock, as before.
- A `ResourceRates { pause_decay }` aura stops decay while it lasts.

### Finishers

- An ability's `spend_all = { resource, min }`: refused below `min`, it spends all of that resource (taken with its other costs; `PreparedCast.spent`).
- `per_spent` on `Damage`, `Heal` and `DamageOverTime` adds that much per point spent (a damage over time per pulse, held in the aura's `amount` and checked by aura validation only on a finisher's leaf); `per_spent_steps = [{ at_least, add_ms }]` on `ApplyCC` adds the highest step's time reached (Hiltfall: 3 s, `[{ at_least = 70, add_ms = 1_000 }, { at_least = 100, add_ms = 2_000 }]`), before diminishing returns; at most four steps, each spending more than the last and above the finisher's minimum, each adding more; the aura table's longest time allows the last step. Integer maths throughout.

### Health costs

- `health_cost` (absolute, against the class pool, 1 to pool − 1) is checked at the start and the completion of a cast, charged at completion straight from health: shields and modifiers never lower it. A cast it would kill is refused (`NotEnoughResource`) or stopped at completion. Paid health counts as health lost for `OnHealthLost`.

### Thresholds

- `Threshold { resource, at_least, ability }` passive: while the resource is at least `at_least`, the fighter bears the auras of `ability`, which must be a `passive = true` ability (Self, instant, off the GCD, free, no cooldown, area or conditions, only auras). Each tick before auras count down, a missing aura is applied (`AuraApplied`), one about to run out starts over silently, and below the threshold they come off (`AuraRemoved`, `Expired`). They show as buffs. A passive's damage over time must be `non_lethal`: a pulse never takes the last health point (Brimming).

### Rate modifiers

- `ResourceRates { resource, duration_ms, gain_percent, regen_percent, pause_decay }`, a buff. A fighter's auras on one resource sum, then clamp to `[resources] min_rate_percent` and `max_rate_percent` (−100 and 200 proposed). Gains become `amount × (100 + gain) / 100` rounded down, regeneration likewise.

### The beat

- A class with an `OnBeat` rule keeps a **beat** (`Tempo.beat`: a school and ticks left, for the rule's `window_ms`). An on-GCD spell with a school completing while a beat of another school runs is **on the beat** (`OnBeat` fires); either way the beat becomes that spell's school for the full window (a spell exactly `window_ms` later is still on it). Off-GCD and schoolless spells neither trigger nor reset it; an interrupt breaks it. The ability's school counts, never an effect's own (below).

### School rules decided 2026-12-12 ([ADR 0107](0107-spell-schools-and-lockouts.md))

- `silence_exempt` on a school (Martial): a silence never stops its abilities.
- `lockable = false` on a school (Weapon): an interrupt stops its cast and locks nothing; `usable_while = ["Lockout"]` is refused on it.
- `school` on a `Damage` or `DamageOverTime` effect overrides the ability's for that effect: a non-physical own school is no weapon blow (a parry turns only the blow), and the dispel physical test reads it on its own (an effect without one keeps the whole-ability test). Lockouts and the beat use the ability's school.

### State, wire and versions

- `Combatant.tempo` (`Tempo { holds: [u32; 4], beat: Option<Beat> }`) is hashed after the timed move and checked by `is_valid` (a hold only on a resource that waits, no longer than its wait; a beat only for a class with a beat, within its window).
- On the wire as `WireTempo`: the holds with trailing zeros dropped and an optional `(school, ticks)`, two bytes when idle; in deltas behind `MASK_TEMPO` (bit 21), predicted by plain countdown. The largest hub world snapshot is 30,503 bytes (32,291 with two-byte spell indices) of 32,768, with a fixture kit of 74 abilities.
- `RULES_VERSION` 23, `PROTOCOL_VERSION` 30.

### Data

- `combat.toml`: `[resources]`, Martial `silence_exempt`, Weapon not `lockable`.
- Class files (proposed, from the kits): Momentum `OutOfCombat` and +3 per enemy weapon blow or swing taken; Dread `NoDamageDealt` 6 s; Zeal `NoGain` 5 s and 1 per 2% of a hurt ally within 12 m; Suffering and Souls `OutOfCombat`; Toxicity `NoDamageDealt` 6 s (its strain ticks are damage dealt; a direct hit also restarts it); Flux `NoGain` 6 s; Blood `NoGain` 8 s and 1 per 1% of health lost; Cadence `NoSpellCompleted` 4 s and 8 on the beat within 3 s. The kits' abilities arrive in Phase 3.
- `test_melee` gains Momentum (with the Gladiator's rules: weapon blows taken, on Test Crucible, and swings taken) and Blood (with Soulwither's pulse rules on Test Venom under Test Command), a `Threshold` passive, and `test_sever`, `test_feast`, `test_offering`, `test_sink`, `test_brimming` (passive) and `test_crucible`.

## Consequences

- `arena-headless` with no arguments runs a resources scenario: a Martial blow and an Alchemy spell on the beat, a health-paid offering that becomes Blood and Momentum, another beat, a finisher spending it all, and Blood waiting its 8 s before decaying.
- Every fixture ability costs every fighter of a full hub world its cooldown on the wire: 477 bytes of headroom remain. More fixtures, or more per-fighter state, need the frame budget looked at first.
- The HUD does not dim a decaying bar (deferred: the client would need the hold, which it has, plus the decay rules; no visual change in this slice).

## Not expressible yet (no kit changes made)

- Per-second and per-source caps: the Sunwarden's "at most 5 Zeal a second" from hurt allies (slice 1.13) and Exchanged Hearts' per-source cap (slice 1.12).
- Champion's Challenge (gains from hits by a debuffed enemy) and ~~strain jumps (1.13)~~ (done in 1.13c, [ADR 0116](0116-spreading-and-consuming-damage-over-time.md): `OnStrainJump`); pet hits and deaths (1.10).

## Open items (for the user)

- `out_of_combat_ms` 6 s, the rate clamp (−100 to 200), and every class decay and gain number above (taken from the kit files).
- Whether a beat should also be broken by a silence or a stun, not only an interrupt.
- Whether Toxicity's wait should restart only on strain ticks (today any damage dealt).

## Amendment (2026-12-14, the user's decision)

"Nightblade finishers should restore energy depending on how much dread was used." A finisher's `spend_all` may carry `refund = { resource, amount, per }`: as its costs are paid it gives back `amount` of another class resource for every `per` points spent, rounded down, up to that resource's `max`. It is not a gain rule, so gain rates and modifiers (Moonless Hour) do not change it, and a cast refused or interrupted before it pays gives nothing. The Nightblade's four finishers (Quiet Severance, Hollow Rend, Hiltfall, Feast of Fear) give back 1 Energy per 4 Dread (40 → 10, 100 → 25). `RULES_VERSION` 41.

## Amendment: a threshold's mark on the resource bar (2026-12-14, proposed)

Phase 3 Riftcaller step e. A unit frame marks a resource's bar where a threshold passive of the unit's class turns on (`Threshold`'s `at_least`, now in the generated class table's passive rows), with the same quiet notch as a second bar's finisher mark, lit once the bar reaches it: Brimming at 80 Flux on the Riftcaller's only (first) bar, and so White Heat at 60 Zeal on the Sunwarden's. A second bar keeps its finisher mark where it has one. Presentation only; pending review (UI-REVIEW.md).

## Amendment: a health-paying class's mark and its cost's bleed (2026-12-14, proposed)

Phase 3 Bloodbinder step e. A unit frame of a class whose kit pays some spells in health (`healthCost`; today the Bloodbinder only) marks its resource's bar, where no finisher or threshold mark is, at the least any ability of its kit costs of that resource: Blood's bar shows a notch at 10 (Thinned Blood, the cheapest Blood spell), lit once the bar reaches it, so the bar tells the spells it can cast in Blood. The Bloodbinder's Blood bar is garnet (`ember-2`, its spark `ember-6`; other first bars stay sky), darker than a low health bar's crimson (`ember-3`) so the two never read alike. Classes without a health cost keep their bars as they were (the PlagueDoctor's Toxicity stays bare). As a cast paid in health completes, a small crimson bleed bursts at the payer's chest (the visuals registry's `costs.health`, [ADR 0127](0127-class-weapons-swings-tints-and-clips.md)); none while Ichor Carapace pays the cost in Blood. The client reads that waiver from the caster's auras as the event arrives (no event carries what a cast paid), so a cast completing on the tick the Carapace lands or fades may show or miss the bleed: a known cosmetic edge. Presentation only; pending review (UI-REVIEW.md).

## Amendment: a beat's mark and its ring (2026-12-14, proposed)

Phase 3 Tidesinger step e. The generated class table's passive rows now carry a passive's beat (`beat: { resource, amount, windowMs }`, from an `OnBeat` gain rule: Call and Response). A unit frame of a class keeping a beat on a resource marks that resource's bar, where no threshold or health-cost mark is, at the least any ability of its kit costs of it: the Tidesinger's Cadence bar shows a notch at 10 (Saltmouth, the cheapest Tide spell), lit once Cadence reaches it, so the bar tells whether the rhythm has built enough to spend while it decays. Cadence, its only resource, is drawn on the first bar in the deep sea's cerulean (`cerulean-1`, its spark the sea-foam `teal-5`; other first bars stay sky), apart from a healthy health bar's green, a low one's ember and a shield's pale sky stripes. Classes without a beat keep their bars as they were (the Gladiator's Momentum and the Necromancer's Suffering stay bare). The beat itself is drawn in the world: while a fighter's beat is open (its `tempo.beat`, already on the wire), a ring of pearl droplets lies under it, pulsing, for every viewer who sees it (the visuals registry's `tempo.beat`, [ADR 0127](0127-class-weapons-swings-tints-and-clips.md)). The page has no beat tell of its own: the beat is not in the bridge's unit snapshot (proposed: a pulse on the bar's edge while it is open, a bridge change). Presentation only; pending review (UI-REVIEW.md).

## Amendment: Life Essence's bar (2026-12-15, proposed)

Phase 3 Wildkeeper step e. Life Essence, the Wildkeeper's only resource, is drawn on the first bar in pale lichen (`leaf-6`, its spark the pollen `gold-5`; other first bars stay sky): no other bar's swatch and not the friendly frame glow's teal (`teal-4`), far lighter than a healthy health bar's leaf green (`leaf-4`) above it, apart from a low one's ember and the cast bar's gold below (the Wildkeeper never channels, so the channel bar's teal never sits under it). It has no notch: none of the patterns applies (no finisher, threshold passive, health cost or beat), and Essence regenerates 1 a second. A notch at its cheapest spend (10) or Heartwood Mend's 25 is an open question. Each Seedbloom pulse's gain rule (`OnHealTick`) is carried in the generated class table (`tickGains`) for the tooltips' `{tick_gain}` (ADR 0121). Presentation only; pending review (UI-REVIEW.md).
