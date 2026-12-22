# ADR 0114: Procs, ability modifiers, costs and cooldowns

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-procs`, slice 1.13a of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Builds on [ADR 0103](0103-shields-and-modifiers.md) (the pipeline, shield triggers), [ADR 0108](0108-resource-systems.md) (gain rules, health costs, the event reading of `resources.rs`), [ADR 0109](0109-owner-only-kit-state.md) (owner-only cooldowns), [ADR 0111](0111-companion-relays-and-mirror.md) (the companion) and [ADR 0113](0113-links-and-bonds.md) (moved hits). Mechanics M55 to M58 of [CLASS-MECHANICS.md](../../planning/CLASS-MECHANICS.md) and the 1.13 items deferred by ADRs 0108 and 0110 to 0113.

## Context

Kits react to events (Grit and Champion's Guard build Momentum from blows taken and parries, Sun Tithe turns Radiant damage into a shield on the most hurt ally, Quarantine Shroud contaminates each attacker once, Slagskin, Spectacle), buff other abilities (Roar of the Stands, Molten Vigil's splash, Shroud the Eyes), change costs (Plague Bell, Ichor Carapace, Seamrend), and bend cooldowns (Shade Pact's free Shadeslip, Score the Air and Fold Shut's refunds, a shared cooldown, resets). Earlier slices deferred more: a per-second gain cap (Sunwarden's 5 Zeal a second), auras refreshed by a summon's claws (Hollow Brand), a bite that applies an aura (Harry), an effect when an aura ends (Sink to the Roots), passives conditional on the companion being down, and Champion's Challenge.

## Decision

### Event triggers (M55)

`{ type = "Proc", duration_ms?, on, to, range_mm?, abilities, category, units, order, direct, while_aura, unless_aura, cooldown_ms, once_per_unit, effects }`.

- With `duration_ms` it is a helpful aura (`AuraEffect::Proc`) on the unit its ability reaches; without, in a `passive = true` ability named by a class passive `{ type = "Proc", ability }`, it is always on for the class (`ClassKit::procs`).
- `on`: `OnHitTaken`, `OnDamageDealt` (each blow between enemies that struck, absorbed or not, with the shields it drained in its amount; a share a link moved is not the dealer's blow, as for gains), `OnParry`, `OnControlLanded` (each enemy control the tick's applications will land: immunity and diminishing returns are applied to copies in the order queued), `OnInterrupt` (a `CastInterrupted` naming its interrupter), `OnPetHit` (a swing of one of the bearer's summons; `units` and `order` filter), `OnExpire` (its aura running out of time).
- Filters are data: `abilities`, `category` (the struck blow's own damage effect's categories, recorded per `Hit` as it is sent, so Crucible Blow's Physical blow and its Radiant hit are judged apart; a swing's are its kind's), `direct`, `while_aura`, `unless_aura`. `cooldown_ms` is an internal cooldown per bearer and proc; `once_per_unit` fires once per other unit for each aura (a refreshed aura has more time left than the mark, so it fires again).
- `to`: the bearer, the other unit, or `LowestHealthAlly` within `range_mm` of the bearer (the lowest share of health after the tick's damage, ties to the lower index; the bearer when none). Amended 2026-12-14 (the user's second balance pass, rules version 40): `LowestHealthAllyNotSelf` picks the same friend but never the bearer; with none in reach the proc does not fire (Sun Tithe shields allies only).
- **When.** Procs read the tick's events once, in phase 4c after shields drain and before health falls: for each event in order, the bearer's passive procs, then its proc auras in aura order (auras as the tick began, still held). Their effects queue through `queue_effects_on` like any effect, with the proc's caster as the actor, and land the same tick. A bearer the tick's damage fells fires nothing.
- **Recursion guard.** A proc fires auras, heals, gains, `RefreshAura`, `ReduceCooldown` and shields only (validated): no damage (direct or over time), moves, procs or modifiers, and nothing reads the tick's events again, so what a proc fires never fires a proc. One level, by construction.
- **Shields sized by the event**: `scale = { type = "Trigger", percent }`, only in a proc on blows.
- **`OnExpire`** fires as phase 6 removes the aura for its time: not on a dispel, break or cancel (decided per kit: Sink to the Roots rises only when the aura ends on its own). Its effects land at once: heals, gains, helpful auras on the bearer, and `Teleport { to = "Companion" }`, which needs the proc's `range_mm`: beside the living companion within it, else the bearer stays where it is (Sink to the Roots' "within 40 m, otherwise where they sank"); no shields, refreshes or cooldown changes.

### Ability modifiers (M56) and costs (M57)

`{ type = "ModifyAbilities", duration_ms, abilities, tags, resource, instant, amount_percent, cost_percent, cooldown_ms, splash, pay_health_in }` is a helpful aura (`AuraEffect::Modify`) changing its bearer's own abilities named or tagged (an ability's `tags`; neither names every ability). It applies as each cast is judged (`Combatant::spell`: cast time, costs, cooldown) and as it resolves (`queue_effects_on`: amounts, `Empowered`; `queue_spell_effects`: the splash), deterministically, from the caster's auras as the tick began.

- `instant` makes the cast instant; `amount_percent` changes direct damage, heals and shields of the cast (not damage over time, not what its procs fire); a `Conditional { condition = { type = "Empowered" } }` takes its `then` branch while a modifier names the ability ("enables an extra effect").
- `splash = { radius_mm, max_targets, percent }`: a single-target cast at an enemy repeats its damage effects at `percent` on the nearest other living, visible enemies within `radius_mm` of its target.
- `cost_percent` (−100 to 100, summed per resource, rounded down; `resource` limits it to one); `pay_health_in = { resource, per_percent }` moves a health cost to the resource at `per_percent` per 1% of `summons.reference_health`, rounded up, before cost changes.
- `cooldown_ms` replaces the cooldown when shorter; as the buff lands it cuts the running cooldowns of its abilities to it. Abilities with charges are left alone (their slot counts the time until every charge is back at their own recharge, so a shorter one would hand out extra casts); a modifier with `cooldown_ms` naming one, by id or tag, is refused by the loader.
- Lifeprice reads the cost as its caster cast it: a health cost a modifier paid in a resource is no health cost, so that heal may reach its caster through a link.

### Cooldowns (M58)

- `charges` (2 to 5): the cooldown slot holds the time until every charge is back; a cast adds a full cooldown; the spell waits only while no charge is left (`Combatant::cooldown_remaining`), and `Combatant::charges` counts what is held. Charges need `cooldown_ms` and no `combat_cooldown_ms`.
- `shared_cooldown = { abilities, ms }`: as the ability is cast those abilities wait at least `ms` (one with charges has none for that long). Exchanged Hearts and Opened Artery is a kit question; the mechanism is tested on fixtures only.
- `ReduceCooldown { abilities, by_ms | reset }` on a `Self` ability or in a proc, landing after the tick's auras; `reset` returns every charge.
- `free_at_aura = "id"`: on cooldown, a cast at a unit bearing the caster's aura of that ability ignores it once per aura, the cooldown running on (Shade Pact's Shadeslip). Since 2026-12-16 also when ready, starting no cooldown (amended below). Instant, unit-targeted, no charges. A full ledger spends no free cast: the cast is an ordinary one, waiting for its cooldown if it is cooling down and starting it if it is ready.
- `refund_on_kill = { within_ms }`: the cast's first resource cost comes back if its enemy target dies within that time (Score the Air, Fold Shut), unscaled, clamped to the maximum.

### Gains and passives

- A gain rule's `per_second` caps what it grants in each second of the match clock (before `ResourceRates`; one capped rule a resource), the Sunwarden's 5 Zeal a second.
- `from_aura = "id"` counts only blows from a dealer bearing the fighter's aura of that ability (Champion's Challenge: Momentum from the challenged enemy's blows; `OnDamageTaken`, `OnSwingTaken`, `OnWeaponBlowTaken`). Champion's Guard's parry Momentum is an `OnParry` proc on the guard's aura.
- `HealingDone { percent, companion_down = true }` holds only while the fighter's companion is dead and waiting to regrow.
- Hollow Brand's refresh is an `OnPetHit` proc with `units = ["ghoul"]`, `to = "Other"` and `RefreshAura`; Harry's slow an `OnPetHit` proc with `units = ["hound"]`, `order = "Attack"` and a `MovementSpeed` aura on the other unit (pets still carry no spells).

### The ledger

Each fighter's `ledger` holds what the rules remember for these: internal cooldowns, units a `once_per_unit` proc fired on, free casts spent, refunds waiting (at most 32 entries, counted down in phase 6) and what each capped rule granted this second. It is in the state hash (nothing when empty, so old states hash as before), checked by `is_valid`, cleared when the fighter falls, and **never on the wire**: no client shows it, `conceal` clears it, so the shared hash leaves it out, and a client rebuilding a fighter starts with an empty one. Protocol stays 36; rules 29.

### On the screen

The action bar shows a spell's charges (a gold count, bottom right) and a gold rim while a modifier changes it, under a lockout's or an unusable state's rim; cost and cast time are the modified ones (pending human review, Lane B). The page's spell table carries the new fields and effect types; a tooltip closes with the spell's charges, shared cooldowns, kill refund and free cast, from the data.

### Cleanup

The unwired passive variants of `spells.rs` (`RemoveTargetHealthRestriction`, `IncreaseSummonCount`, `ChanceToReplaceSummon`, `AddDamageOverTime`, `BecomeAoE`) are gone; `ModifyAbilities` and procs supersede them.

## Consequences

- Rules 29, protocol 36 (no wire change). The melee fixture carries `test_retort`, `test_drill`, `test_quarantine`, `test_rally`, `test_bell`, `test_quickdraw`, `test_lunge`, the passive `test_reflexes` and a passive with a companion-down heal bonus and a capped, marked Momentum rule; `test_offering` gained a tag. Its kit limit is 112.
- Fixture procs on class passives are gated by fixture auras (`while_aura = "test_bell"`), so earlier tests play as before.
- Not expressed (listed for the kits): procs with a random chance; damage fired by a proc (a hit back that deals damage would need a second pass through shields); a modifier spent by its next cast ("your next X"): the buff lasts its time; procs on heals done or taken; a splash on an area ability; free casts on timed casts.

## Alternatives considered

- **Procs fire every level until quiet**: more general, but needs a loop through the shield step and a cap; no kit needs it.
- **Ledger on the wire for the owner**: no client prediction reads it, and each entry would be more owner-only state; a missing ledger only changes what a client predicts for internal cooldowns, which the server corrects.
- **Charges as a separate counter**: a second per-spell list on the wire; the cooldown slot already counts the time until every charge is back.

## Changed by the user, 2026-12-16: a free cast never starts the cooldown

The user: "my shadeslip still has a cooldown after using shade pact on them - shouldn't it skip the cd?", then "the cooldown starts when I shadeslip the shade pacted dummy, even though the cooldown should not start". A free cast (`free_at_aura`) applied only while its spell was cooling down, so a ready Shadeslip to the unit under the caster's Shade Pact paid its full cooldown.

- **Rule.** A cast at a unit bearing the caster's `free_at_aura` aura is free of the cooldown whether or not the spell is cooling down: it neither waits for it nor starts it. The cooldown stays as it was (0 if ready, its time left if cooling down). Still once per aura, by the `FreeCast` ledger mark; a full ledger still spends none (the cast is then ordinary: it waits for the cooldown, or starts it when ready).
- **Query.** `Arena::is_free_cast(actor, spell, target)` answers whether a cast would be free now, for the action bar.
- **The bar.** While the free cast is there at the current target, the slot shows no cooldown sweep or number and reads ready. The ledger is still never on the wire (above), so a network client keeps its own record of the free casts it spent: a `free_at_aura` spell it cast (seen by its teleport, Shadeslip being the only one) whose cooldown did not start was free, spent at the unit bearing its aura (`Session::spent_free_casts`), and the client puts those marks on its rebuilt fighter so the rules' own checks see them as the server does. The client records a spent free cast only from certain evidence, the snapshot of the tick before; across a gap in snapshots it records none, and the bar may then show a spent one ready until the pact ends (the server still refuses the press).
- **Tooltip.** Shade Pact: "While it lasts, one Shadeslip to that ally is free of Shadeslip's cooldown: it neither waits for nor starts it."
- Rules version 52; no wire change.

## Changed by the user, 2026-12-18: a page that joins again is told its spent free casts

The user: "Cooldowns are reset on refresh, need to make sure this cannot be abused mid match to reset cds, hub is fine." The match server resets nothing on a refresh ([ADR 0044](0044-authoritative-match-server.md), note of the same day). One display was wrong, though: the client's own record of spent free casts goes with the page, so a Nightblade who had spent the free Shadeslip of a running Shade Pact and refreshed saw Shadeslip ready, while the server still held its cooldown and refused the press.

- **`ServerMessage::FreeCastsSpent`** (variant 11, protocol 48): right after `Welcome`, to that player alone and only when there are any, each `FreeCast` mark of its ledger (spell, target, ticks left). The client puts them in its record as the first snapshot gives it the local numbering. Sent in hub worlds too, where a dropped connection that returns within its grace keeps its fighter; there it names no unit hidden by a block.
- **The rest of the ledger stays off the wire**: nothing on the screen shows it.
- **Rejected: the ledger in the owner's snapshots.** It would add owner-only bytes to every frame for something a client that stays connected already sees.
- No rules change in this.

### And one free cast is one to the end

On the single tick an aura of `free_at_aura` reads 0 ticks left, the mark of the free cast spent on it had already run out, so a second Shadeslip to the pacted ally was free: a way past a cooldown mid match. `free_cast` now counts only an aura with time left, so on that tick a Shadeslip waits for and starts its cooldown as it does once the pact is off, whether or not the free one was used. Pinned by `shade_pacts_last_tick_frees_no_second_shadeslip`. Rules version 56.

## Amended 2026-12-21: a modifier spent by its next cast, fired by a proc

The user asked for Vein Hook to get "a proc ... every 10 seconds or so ... which increases the healing by 3x the amounts, and it's instant casts". **Status: proposed** (built on `feat/tank-dummy`; not yet seen in a browser).

- **`consume`.** A `ModifyAbilities` with `consume = true` is spent by its bearer's next completed cast of one of its abilities: the cast is still changed by it (instant, `Empowered`, amounts), and the aura comes off at the end of that tick's combat as `AuraRemoved { reason: Consumed }` (`Arena::spend_modifiers`). Only a modifier the bearer held as the tick began is spent, so one a proc gives in the same tick waits for the next cast. It needs named `abilities` or `tags` (a modifier of every ability would vanish with any cast). This lifts "a modifier spent by its next cast" from the list of things not expressed.
- **A proc may fire one.** A proc (not `OnExpire`) may fire a `consume` modifier on its bearer, one with no `cooldown_ms` of its own. It fires nothing itself and changes casts only from the next tick on, so the one-level recursion guard still holds. Any other modifier is still refused in a proc.
- **Leech up to 300%.** `leech_percent` may reach `MAX_LEECH_PERCENT` (300); it was at most 100.
- **Not by a cast already under way** (the user's report of 2026-12-21: "if the proc appears while you're mid casting, it consumes the proc, but we don't want that to happen"). A `consume` modifier is spent only by a cast that began after it landed (or was refreshed). One landing while a timed cast of its ability is under way, its first tick included, neither empowers that cast nor is spent by it. It waits for the next cast (`procs::held_through`, `Before::cast_ticks`). Rules version 62.
- **`OnBeat`, the world's clock.** The user, correcting a first version that fired on a blow with a 10 s internal cooldown: "I want it to be every 10 seconds on the world clock where it decides that it's going to make an instant cast ... Not necessarily 10 second Cooldown of the spell being used." A passive's proc with `on = "OnBeat"` fires on its bearer every tick that its `cooldown_ms` (the beat, not an internal cooldown) divides, after the first (tick 0 never beats), whatever the bearer did. It needs `cooldown_ms` and `to = Bearer`, has no `duration_ms`, and is not filtered by `abilities`.
- **The Bloodbinder.** Its passive Arterial Surge is an `OnBeat` proc every 10 s. It gives a 15 s `consume` modifier of Vein Hook (`instant`), and Vein Hook's `Empowered` branch leeches 150% instead of 50%. A surge spent late in a beat is followed by the next one moments later; a held one is refreshed. Its icon is a copy of Vein Hook's until one is painted.
- **The action bar.** A spell with a `consume` modifier on it (a proc ready to spend) is published `proc` and its slot glows and pulses gold (still pulsing under reduced motion as a steady glow), the user's request of 2026-12-21: "the procs that populate whenever something happens, it should glow the spell on the action bar". A spell with charges also publishes `recharge`/`maxRecharge` while one charge comes back and another is held, and its slot shows a lighter sweep and a smaller time over a slot still ready to press (the user's request of the same day: "it should show the cooldown of the other charge being built back up").
- **Wire.** Protocol 53: a `Consumed` removal is accepted for a `consume` modifier. Rules version 61.
