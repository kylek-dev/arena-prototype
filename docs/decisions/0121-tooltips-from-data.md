# ADR 0121: Tooltips from data

Date: 2026-12-13. **Status: proposed (implemented on `auto/tooltips`, slice 2.2 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)); the tooltip's look is pending the user's review ([UI-REVIEW.md](../UI-REVIEW.md)).** Builds on [ADR 0092](0092-combat-data-files.md) (combat data files), [ADR 0093](0093-one-spell-list.md) (generated spell tables), [ADR 0094](0094-health-at-scale.md) (health at scale), [ADR 0098](0098-diminishing-returns-conditions-and-passives.md) (DR kinds), [ADR 0100](0100-area-shapes-caps-and-friendly-rules.md) (areas), [ADR 0105](0105-dispels.md) (dispel types), [ADR 0108](0108-resource-systems.md) (resources) and [ADR 0118](0118-control-behaviour-and-aura-rules.md) (control break rules).

## Context

Spell tooltip texts were typed into `web/src/domain/abilities/catalog.ts` (`SPELL_ART`), keyed by ability id, with a few numbers filled from the spell table and others typed in ("up to 3 opponents"). The tooltip's facts came from the engine's live spell state, with a Damage or Heal fact picked by a hard-coded list of healing spells, and a unit's resource bar was sized by its Mana by name. Phase 3 brings nine kits of about 20 abilities each: their text must live beside their numbers, never go stale when a number is retuned, and name each class's own resources.

## Decision

- **`tooltip` on an ability** (class files and `[[shared_abilities]]`), optional, presentation only: plain words with placeholders the page fills from the ability's own numbers. `{name}` reads the ability or, for an effect placeholder, the first effect with the value (`damage`, `heal` and `total` add up every such effect); `{name.N}` reads the ability's `N`th effect (counted from 1 in `effects`). The placeholders (`arena_sim::tooltip::PLACEHOLDERS`, listed in [ABILITIES.md](../ABILITIES.md) §3.3): the ability's `range`, `cast`, `cooldown`, `cost`, `school`, `charges`, `pulses`, `radius`, `cap` and `area`; an effect's `damage`, `category`, `heal`, `absorb`, `total`, `per_tick`, `each`, `duration`, `percent`, `control`, `dr`, `breaks`, `lockout`, `distance` and `dispel`.
- **Checked at load** (`tooltip::check`): not empty, at most 600 bytes, braces paired, every name known, no number on an ability placeholder, an effect number within the effects and naming one with the value, and a bare placeholder some effect (or the ability) has; a bare `{total}` is refused when the ability has both damage and healing over time. The Dispel and Diminishing returns facts read conditional branches too. The page's filler throws on the same faults, and a page test fills every shipped template at every playable class's pool, so the Rust and TypeScript lists cannot drift silently.
- **The spell table carries** each ability's `tooltip`, its `area` (shape and sizes, side, cap, a telegraph's delay, a zone's time) and each control's diminishing returns kind (`dr`, from `combat.toml`'s mapping), so the filler needs nothing but the row and the class table.
- **Whose pool.** Amounts in the data are absolute, written against the 30,000 reference pool (ADR 0094, amended 2026-12-12), and every fighter deals them as written whatever its own pool, so tooltips show them as written. An amount the rules size by the **caster's** health at run time (a shield of a share of the caster's maximum health, a per-summon shield) shows as a real amount at the **viewing class's** pool: the reader is the caster (the class's own pool in the catalog, the player's class in game). One sized by the **target's** health (a shield of the target's maximum health, the break threshold of a control) stays a percentage, since the target is not known.
- **Formatting:** amounts with a comma between thousands (`formatAmount`); times in seconds with at most two decimals, whole minutes as minutes, words in the text (`6 seconds`, `2 minutes`) and short units in the facts (`6 s`, `2 min`); distances in metres with one decimal; counts with a plural noun unless 1 (`1 pulse`, `2 charges`); resource names from the data, spaced (`Life Essence`); a dispel type always named (ADR 0105).
- **Without a template** the page describes the ability from its effects, one sentence per effect it knows (damage, heals, controls with their break rule, modifiers, shields, moves, dispels, summons, branches) and its area, telegraph and zone; procs and other rare rules say nothing until a template explains them. Fixture abilities may stay without one; kit abilities should have one.
- **One facts block** on every spell tooltip, built from the data in one order: Cost (resource with its name, health, a finisher's spend; "None"), Cast (Instant, a time, "Channel 3 s, 4 pulses", Passive), Cooldown (with charges and an in-combat cooldown), Range ("Self", "8–25 m"), School, then Area, Dispel (each type of the auras it leaves, or "Cannot be dispelled") and Diminishing returns when the spell has them. While a buff of the player changes the spell (ADR 0114), Cost, Cast and Cooldown show the engine's live values.
- **No resource by name in page code:** the unit frame's single resource bar (ADR 0094) shows the class's first resource (`arena-client` reports it as `resource`, `maxResource` its maximum; the page sizes units by it). Every class today lists Mana first where it has Mana, so nothing changes in play. A page test fails on a quoted "Mana" in `web/src` code.
- **Removed:** `SPELL_ART`'s typed-in texts (the symbols stay as `SPELL_SYMBOLS`, a fallback until icons exist), the Damage/Heal fact and its hard-coded list of healing spells, the Lockout fact (in Quell's text now) and the legacy `pulse` facts.
- **Wire:** none. Tooltip data stays in the page's generated table; rules and protocol versions are unchanged (the data version changes, as with any data edit).

## Proposed (user to confirm)

- The placeholder names and the `{name.N}` effect numbering.
- The facts block's contents and order, and that damage and healing live in the text, not the facts.
- The unit frame's bar showing a class's first resource.
- The test spells' texts (moved from `catalog.ts`, numbers replaced by placeholders).

## Consequences

- Retuning any number changes its tooltip with no text edit; a template that no longer fits its ability (an effect removed or reordered) fails the loader with the ability and placeholder named.
- Reordering an ability's effects changes what `{name.N}` reads; the loader catches a number that no longer names an effect with the value, but not one that now names a different effect of the same kind.
- The table grows by the templates, areas and DR kinds (about 6 KB, to 97 KB, today); nothing is sent per frame.
- `crates/arena-sim/src/tooltip.rs` and `web/src/domain/abilities/tooltip-template.ts` keep the same placeholder list; adding a placeholder means both, plus ABILITIES.md §3.3.
- **Deferred:** finisher growth and count scalings as placeholders (`{damage}` shows the base; the description from effects names them); placeholders inside `Conditional` branches, proc effects and zone rules (only top-level effects are read); class passives (`[[passives]]`) have no text field yet (with their icons, before Phase 3 step d); the class guide (slice 2.5) reuses these tooltips.

## Amendment: placeholders for the Gladiator's numbers (2026-12-13)

Proposed, Phase 3 Gladiator step f (`auto/gladiator-docs`). The Gladiator's templates had to leave numbers out (Crowd-Pleaser's two amounts, Decapitate's windows, the Momentum each builder, parry or hit grants, Roar's gain rate, Guardbreaker's purge), so nine placeholders join the list, on both sides (`tooltip.rs` and `tooltip-template.ts`) and in [ABILITIES.md](../ABILITIES.md) §3.3:

- `{gain}` (effect): a `GainResource`'s amount, or the one a `Proc` grants, with the resource's name (`15 Momentum`).
- `{rate}` (effect): a `ResourceRates`' `gain_percent`, without its sign (`100%`); refused on one changing only regeneration.
- `{purge}` (effect): a `Purge`'s count, types, what it takes (its `priority` tiers, in order) and its `order` (`1 Magic buff at random`, `2 Magic shields or buffs, in that order, newest first`).
- `{move}` (ability): a channel's walking speed (`move_percent`, 100 when unset), only on a channel cast while moving (`70%`). `{cast}` now reads in words like the text's other times (`3 seconds`, was `3 s`).
- `{then}` and `{else}` (effect): a `Conditional`'s amount when its condition holds and otherwise, its branch's damage, else its healing. This answers the deferred "placeholders inside `Conditional` branches" for amounts; `{category}` now reads a branch's blows too.
- `{above}` and `{below}` (ability): a cast gate's `TargetHealthAbove` / `TargetHealthBelow` share, inside `Any` and `All` too (`80%`).
- `{aura_gain}` (ability): a gain rule of the ability's class that its aura turns on (`while_aura` or `from_aura` naming it: Grit's and Champion's Challenge's 5 Momentum a hit). The loader checks it against the defining class (`tooltip::check` now takes the class); the generated table carries those rules on each resource (`ResourceRow.auraGains`, one entry per aura a rule names). `{category}` reads blows in branches at any depth on both sides.

Still deferred: finisher growth and count scalings, proc effects other than a gain, zone rules, and passive texts. `tests/domain/gladiator-tooltips.test.ts` snapshots every Gladiator tooltip as filled, so a retune shows as a diff of the words players read, and `the_gladiator_guide_matches_its_data` checks the guide's typed numbers against the data.

## Alternatives considered

- **Numbers typed into the text, checked by a test.** Every retune would edit text in two places; the point of ADR 0091 is one number in one place.
- **Effect labels (`{damage.burst}`) instead of numbers.** Needs a label field on every effect for a rare case; the effect's position is already its identity elsewhere (`ApplyAura`'s `effect`).
- **Templates in a separate localisation file.** Cleaner for translation, but splits an ability across files before the game has a second language; the field can move later with a generator change.
- **Percent-of-pool amounts in the data with real amounts computed per class.** ADR 0094 chose absolute amounts at the reference pool; tooltips follow the rules, not the other way round.

## Amendment (2026-12-13, Phase 3a Nightblade)

Finisher growth is no longer deferred:

- `{per_spent}` (effect): a finisher's (`spend_all`) growth per point spent on a `Damage`, `Heal` or `DamageOverTime` (its whole growth, every pulse), with the resource's name (`60 per Dread spent`).
- `{steps}` (effect): a finisher's `ApplyCC` `per_spent_steps`, each step's whole duration and the points it needs (`4 seconds at 70 Dread and 5 seconds at 100 Dread`).
- `{then}` and `{else}` read a branch's `GainResource` when it has no damage or healing (`40 Dread`, Moonless Hour doubling a builder's Dread).

Still deferred: count scalings, proc effects other than a gain, zone rules, passive texts, a unit's numbers (a mirror's share and lifetime), a `Stealth`'s numbers and a `Link`'s share; the Nightblade's tooltips leave those numbers out until step f.

## Amendment: placeholders for the Nightblade's numbers (2026-12-13)

Proposed, Phase 3 Nightblade step f (`auto/nightblade-docs`). Twelve placeholders close the gaps step a listed, on both sides (`tooltip.rs` and `tooltip-template.ts`) and in [ABILITIES.md](../ABILITIES.md) §3.3:

- `{regen}` (effect): a `ResourceRates`' `regen_percent`, without its sign (Moonless Hour's `50%`); refused on one changing only gains.
- `{offset}` (effect): a `Teleport`'s or `TeleportTarget`'s `offset_mm` (Shadeslip's `1.5 m`).
- `{redirect}` (effect): a `Link`'s `redirect` share (Shade Pact's `30%`).
- `{detection}`, `{grace}` and `{combat_duration}` (effect): a `Stealth`'s numbers (the Veil's `2.5 m`, `1 second`, `6 seconds`); `{percent}` also reads a `Stealth`'s `speed_percent` (`15%`).
- `{combat_cooldown}` (ability): `combat_cooldown_ms` (`2 minutes`).
- `{lifetime}`, `{mirror}` and `{leash}` (effect): the unit a `Summon` raises, from its class's `[[units]]` (the loader looks there; the page in the unit registry): its lifetime, its mirror's share and its leash (Umbral Double's `8 seconds`, `40%`, `25 m`). The generated `UnitRow` carries `leashMm` and `mirrorPercent`.
- `{zone}` and `{zone_percent}` (ability): a lasting zone's time and the percentage of the first effect of its rules with one (Pall of Night's `6 seconds`, `25%`). This answers "zone rules" for the one number a zone's tooltip needs; the generated `SpellArea` carries the rules' effects (`zoneEffects`).

Still deferred: count scalings, proc effects other than a gain, other zone rule numbers, and passive texts (From the Dark and Paired Blades have none yet). `tests/domain/nightblade-tooltips.test.ts` snapshots every Nightblade tooltip as filled, and `the_nightblade_guide_matches_its_data` checks the guide's typed numbers (and the abilities Umbral Double's tooltip names) against the data.

## Amendment: placeholders for the Sunwarden's numbers (2026-12-13)

Proposed, Phase 3 Sunwarden step f (`auto/sunwarden-visuals`). Five placeholders, on both sides (`tooltip.rs` and `tooltip-template.ts`) and in [ABILITIES.md](../ABILITIES.md) §3.3, so Sun Tithe's and Molten Vigil's tooltips state their numbers:

- `{share}` (effect): the share of the blow that fired a `Proc` its `Shield` takes (`scale = { type = "Trigger" }`): Sun Tithe's `20%`, and with an index its Molten Vigil proc's `30%`.
- `{stack_cap}` (effect): a stacking `Shield`'s `max_percent`, its own or the one a `Proc` lays: `20% of the bearer's maximum health` (`{cap}` stays the area's target cap).
- `{reach}` (effect): a `Proc`'s `range_mm`, where its `to` looks for its unit (`12 m`).
- `{proc_duration}` (effect): the time of the first lasting effect a `Proc` lays (`8 seconds`).
- `{splash}` (effect): a `ModifyAbilities`' splash: `50% of its damage to up to 2 more enemies within 3 m of its target` (Molten Vigil's Searbrand).

This answers "proc effects other than a gain" for a proc's shield, and "passive texts" for a passive ability's own tooltip (the spellbook shows Sun Tithe and White Heat with their texts). Still deferred: count scalings, other proc effects, other zone rule numbers (Hearthring's 0.5 s after leaving), and a number another ability's aura changes (Molten Vigil's 30% tithe is stated in Sun Tithe's tooltip, the splash in Molten Vigil's, not in Searbrand's). `tests/domain/sunwarden-tooltips.test.ts` snapshots every Sunwarden tooltip as filled, and `the_sunwarden_guide_matches_its_data` checks the guide's typed numbers (and Burn Clean's named categories) against the data.

## Amendment: placeholders for the Necromancer's summons (2026-12-14)

Proposed, Phase 3 Necromancer step f (`auto/necromancer-visuals`). Nine placeholders, on both sides (`tooltip.rs` and `tooltip-template.ts`) and in [ABILITIES.md](../ABILITIES.md) §3.3, so the Ghoul abilities' tooltips state their numbers instead of "two", "faster" or "after a moment":

- `{consume}` (ability): the summons it eats, `summons.consume` (`3`; `all` for `consume_all`): Ossuary Mantle.
- `{delay}` (ability): a telegraph's `delay_ms` before it acts (`0.5 seconds`): Carrion Bloom, Gravemire.
- `{cap_raise}` (ability): how many more of its class's units its aura lets the caster hold, from the unit's `cap_raised_by` (`2`): Gravetide. The generated `UnitRow` carries `capRaisedBy`.
- `{count}` (effect): a `Summon`'s `count`, or a `CommandSummons`' `max` (`2`): Gravetide's Ghouls, Grave Wardens' guards.
- `{summon_cost}` and `{least}` (effect): what each unit a `Summon` raises costs, its resource singular for one (`1 Soul`), and its `min_total` (`2`): Reaper's Crescent.
- `{swing}` (effect): a `CommandSummons`' `swing_percent` (`50%`): Unleash the Starved.
- `{within}` (effect): a `CommandSummons`' `within_mm` or a `Conditional`'s `SummonWithin` distance (`5 m`): Clutching Dead.
- `{guard}` (effect): a `Guard` order's share of each blow, the unit's `guard.percent` (`40%`): Grave Wardens.

`{then}` and `{else}` also read a branch's crowd control time when the branch has no damage, healing or gain (Clutching Dead's `3 seconds` or `2.5 seconds`), and a `CommandSummons` with a guard's `mark` counts as lasting on the page as it does in the loader, so Grave Wardens' facts show "Dispel: Magic" (only the Necromancer's snapshot changed). A per-summon shield's share now reads `2,400 per summon consumed, up to 7,200 more` (it read `at most 7,200`, which looked like a cap on the whole shield; the cap is on the share, ADR 0103). Still deferred: a passive's gain rule numbers (Soulwither's "every second pulse" is the Ledger of Souls' `every_pulse` in words). `tests/domain/necromancer-tooltips.test.ts` snapshots every Necromancer tooltip as filled, and `the_necromancer_guide_matches_its_data` checks the guide's typed numbers against the data.

## Amendment: placeholders for the Riftcaller's anchors, zones and changes (2026-12-14)

Proposed, Phase 3 Riftcaller step f (`auto/riftcaller-visuals`). Eleven placeholders, on both sides (`tooltip.rs` and `tooltip-template.ts`) and in [ABILITIES.md](../ABILITIES.md) §3.3, so the Riftcaller's tooltips state their numbers instead of "15 seconds", "two at a time", "halved" or "1,200":

- `{anchor_life}`, `{anchor_cap}` (ability): the lifetime (`15 seconds`) and cap (`2`) of the anchor kind the ability opens (`OpenAnchor`) or uses (`anchor.kind`); on an ability named by the kind's `cap_raised_by`, the raised cap (`3`): Score the Air, Seamrend. The generated tables gain `ANCHORS` (id, class, lifetime, cap, raises).
- `{anchor_within}` (ability): its `anchor.within_mm` (`20 m`): Misplace, Stepthrough.
- `{cast_gain}` (ability): a class resource gain rule `OnSpellCompleted` naming the ability (`10 Flux`): Score the Air. The generated `ResourceRow` carries `castGains`.
- `{zone_damage}`, `{zone_each}`, `{zone_slow}` (ability): a lasting zone's first rule damage (`1,200`), how often its `Tick` rules act (`each second`; the generated area carries `zoneIntervalMs`) and its first rule slow without its sign (`40%`): Ashfall Breach, Bent Haven.
- `{threshold}` (ability): the class resource at which a passive's `Threshold` turns the ability's auras on (`80 Flux`): Brimming. The generated `PassiveRow` carries `threshold`.
- `{bonus}`, `{cost_change}`, `{cooldown_to}` (effect): a `ModifyAbilities`' `amount_percent` and `cost_percent` without their signs (`15%`, `50%`) and its `cooldown_ms` (`4 seconds`): Brimming, Seamrend.

Facts and openers (after review): a ground spell that only opens an anchor shows no radius and no Area fact; a Dispel fact whose auras differ in type names what each covers ("Magic (immunity), Cannot be dispelled (slow)"; since the merge with the PlagueDoctor's step f, also its Wasting Ague, "Cannot be dispelled (healing reduction), Poison (damage over time)", the one change to its snapshot); `{zone_slow}` reads only a slow (a negative speed). Fold Shut's "If it dies within a second, the Flux comes back" was dropped: the page already adds "Its cost comes back if its target dies within 1 s" from `refund_on_kill`. Still deferred: the White Heat tooltip's typed "60 Zeal" (it could read `{threshold}`; the Sunwarden's snapshot is left as it was). `tests/domain/riftcaller-tooltips.test.ts` snapshots every Riftcaller tooltip as filled, Brimming's included, and `the_riftcaller_guide_matches_its_data` checks the guide's typed numbers against the data.

## Amendment: placeholders for the PlagueDoctor's strains, zone and proc (2026-12-14)

Proposed, Phase 3 PlagueDoctor step f (`auto/plaguedoctor-visuals`). Seven placeholders, on both sides (`tooltip.rs` and `tooltip-template.ts`) and in [ABILITIES.md](../ABILITIES.md) §3.3, so its tooltips state the numbers they gave in words ("nearby", "faster and farther", "halved", "less damage", "more for each"):

- `{spread}` (ability): a strain's `spread`, its pulse, reach and host cap: `every 3 seconds within 5 m, on at most 3 enemies at once` (Toxic Dart, Wasting Ague); a pulse of one second reads `every second`.
- `{copy}` (ability): the most time a spread copy keeps, `spread.copy_max_ms` (`5 seconds`): Wasting Ague.
- `{zone_damage}` (ability): the amount of the first `Damage` among a zone's rules (`450`): Fume Flask. The generated area already carries its zone's effects. (The Riftcaller's amendment above added the same placeholder for Ashfall Breach; the two merged into one reader, 2026-12-14.)
- `{per_aura}` (effect): a `Damage`'s count scaling, `scale.per_aura` (`900`): Mercy Dose.
- `{jump}` and `{cost_cut}` (effect): a `ModifyAbilities`' `spread` change (`every second within 8 m`; either half alone when only one changes) and its `cost_percent` without its sign (`50%`): Plague Bell.
- `{proc_percent}` (effect): the percent of the first effect a `Proc` lays that has one, without its sign (`20%`): Quarantine Shroud's Contaminated.

Wording fixes in the PlagueDoctor's templates only: "Magic (Magic)" reads "(Magic)"; Toxic Dart names its dispel on Sallow Fever; Fume Flask and Censer Vault no longer read their area as "within 6 m of you" (the cloud is at a point; the smoke reads "within 4 m of that spot", where the leap began). A zero `spread.every_ms`, `spread.radius_mm` or `cost_percent` fills no `{jump}` or `{cost_cut}` on either side (the loader refuses a zero spread and reads a zero cost change as none). Still deferred: a zone's interval ("each second" is written; `{zone_each}` from the Riftcaller's amendment could now read it), and halved costs' rounding ("rounded down" is written). `tests/domain/plaguedoctor-tooltips.test.ts` snapshots every PlagueDoctor tooltip as filled, and `the_plaguedoctor_guide_matches_its_data` checks the guide's typed numbers against the data.

## Amendment: placeholders for the Bloodbinder's costs, links and transfers (2026-12-14)

Proposed, Phase 3 Bloodbinder step f (`auto/bloodbinder-visuals`). Nine placeholders and two widened, on both sides (`tooltip.rs` and `tooltip-template.ts`) and in [ABILITIES.md](../ABILITIES.md) §3.3, so its tooltips state their health costs and the numbers they gave in words ("half", "two", "40 m apart", "Blood back"):

- `{health_cost}` (ability): the health a cast costs, `health_cost` (`1,800 health`): each of its eleven health-cost spells now states its health cost in its text, usually as a closing "Costs 1,800 health." (Vital Offering's adds "which becomes Blood"), as its Blood spells state theirs ("Costs 40 Blood.").
- `{zone_heal}` (ability): the first `Heal` among a zone's rules (`750`): Crimson Font ("healed 750 each second"; before, the amount was missing).
- `{leech}` (effect): a `Damage`'s `leech_percent` (`50%`): Vein Hook.
- `{echo}` (effect): a `Link`'s `echo_percent` (`40%`); `{reach}` now also reads a `Link`'s `reach_mm` (`40 m`): Communion of Blood.
- `{leash}` now also reads a `Link`'s `leash.range_mm` (`40 m`), and `{leash_time}` (effect) its `leash.break_ms` (`3 seconds`): Kinbond.
- `{depleted_gain}` (effect): the resource gain of a `Shield`'s `on_depleted` (`10 Blood`): Clotting Ward.
- `{pay_rate}` (effect): a `ModifyAbilities`' `pay_health_in` (`1 Blood per 1% of health`): Ichor Carapace.
- `{cleanse_max}` and `{transfer}` (effect): a `Cleanse`'s `max` and `transfer_percent` (`2`, `50%`): Shoulder the Wound.

Wording fixes in the Bloodbinder's templates only: Communion of Blood reads "Bind up to 3 allies within 30 m of you, yourself included" (it read "yourself and up to 3 allies", four in all); "a bleed (Bleed)" reads "it bleeds … (…; Bleed)"; Opened Artery and Exchanged Hearts no longer say "shares its cooldown with …" (the page's own line, "Leaves … on cooldown for at least …", says it with the number). Still deferred: a passive's gain rule numbers (Lifeprice's rates are written in the guide's Resource line; Exchanged Hearts' cap of 30 Blood a swap is in no tooltip; a `{health_gain}` would need the passives' gain rules in the generated tables). `tests/domain/bloodbinder-tooltips.test.ts` snapshots every Bloodbinder tooltip as filled and checks every health cost in the text and the facts, and `the_bloodbinder_guide_matches_its_data` checks the guide's typed numbers against the data.

## Amendment: placeholders for the Tidesinger's zone, shield break and cleanse rewards (2026-12-14)

Proposed, Phase 3 Tidesinger step f (`auto/tidesinger-visuals`). Seven placeholders, on both sides (`tooltip.rs` and `tooltip-template.ts`) and in [ABILITIES.md](../ABILITIES.md) §3.3, so the three tooltips slice 1 left in words ("a moment", "speeds the ally away", "heals them and builds Cadence") state their numbers:

- `{zone_linger}`, `{zone_pull}` and `{zone_dispel}` (ability): how long a zone's first rule slow lasts once laid, after its bearer leaves (`1 second`); how far its first rule move takes a unit (`3 m`); and the dispel type of what it lays, the ability's (`Magic`): Dragging Eddy ("50% slower, for 1 second more after leaving (Magic). As it ends, those still inside are dragged 3 m toward its centre").
- `{depleted_percent}` and `{depleted_time}` (effect): the percent of the first effect a `Shield`'s `on_depleted` lays that has one, without its sign, and the time of the first lasting one (`30%`, `3 seconds`): Breakwater Veil ("Broken through, the ally moves 30% faster for 3 seconds").
- `{cleanse_heal}` and `{cleanse_gain}` (effect): the `Heal` and the resource gain a `Cleanse`'s `on_each` gives for each effect it removes (`900`, `5 Cadence`): Clearwater Rinse ("Each one washed away heals them 900 and builds 5 Cadence").

Wording fix: Floodtide Canticle read "8 pulses pulses" (`{pulses}` carries its noun). Still in words: Floodtide Canticle's completion rinse ("washes one harmful effect off each of them"; a channel's `on_complete` has no placeholder) and Call and Response's beat (a passive has no tooltip; the guide's Resource line names its 3 s and +8, checked by `the_tidesinger_guide_matches_its_data`). `tests/domain/tidesinger-tooltips.test.ts` snapshots every Tidesinger tooltip as filled.

## Amendment: placeholders for the Wildkeeper's relays, pulse gains and proc cooldowns (2026-12-15)

Proposed, Phase 3 Wildkeeper step f (`auto/wildkeeper-visuals`). Three placeholders, on both sides (`tooltip.rs` and `tooltip-template.ts`) and in [ABILITIES.md](../ABILITIES.md) §3.3, so the numbers slice 1 typed in its tooltips come from data:

- `{relay}` (ability): a `Fallback` relay's `range_mm`, how near its companion the target may be (`15 m`): Seedbloom, Heartwood Mend, Lichen Mantle and Draw Out the Venom ("or one within 15 m of your hound that it sees"). An `Always` relay has no reach of its own and fills none.
- `{tick_gain}` (ability): the class resource gain each pulse of the ability's heal over time gives (an `OnHealTick` gain rule naming it, without `while_aura` or `unless_aura`), with the resource's name (`2 Life Essence`): Seedbloom. The generated class table's resource rows carry these as `tickGains`.
- `{proc_cooldown}` (effect): a `Proc`'s internal `cooldown_ms` (`6 seconds`): Harry's bite ("at most once every 6 seconds").

`{guard}` now also reads a companion's order by target (`ByTarget`, which guards an ally): Send the Hound ("takes 15% of every blow on them"). Lichen Mantle names its refund with `{depleted_gain}`, Pack Oath its heal and dispel with `{zone_heal}`, `{zone_each}` and `{zone_dispel}`, Sheltering Canopy its dispel with `{zone_dispel}`. An area around the caster of a spell relayed through a companion reads "of your <unit>" (`areaText` with the spell's `relay`), in the template and the facts block: Bristling Howl and Pack Oath ("up to 3 enemies within 8 m of your Rootbound Hound"). `tests/domain/wildkeeper-tooltips.test.ts` snapshots every Wildkeeper tooltip as filled, and `the_wildkeeper_guide_matches_its_data` checks the guide's typed numbers against the data.

## Changed at the user's request, 2026-12-15: sections and colour

The user: "the UI for the tooltips needs to be improved, needs to show the icon and color sections of the tooltip to be very clear." The card now reads top to bottom as distinct sections (proposed look, pending the user's review):
- **Heading:** the spell's (or aura's) icon in a square stone socket, the name, and the key as a small chip. On a spell, the heading is tinted by the spell's school.
- **Facts:** in a well of their own, before the description. The cost is in its resource's colour (the bars' colours, a shade lighter; health for a spell paid only in health), and the school is in its school's colour.
- **Description:** every number in it (amounts, times, distances, percentages) is marked in gold.
- **Status:** a badge, leaf when ready and ember otherwise.
- **Footer:** below a rule.

The facts' rows and order are unchanged.

## Amendment, 2026-12-25: every tooltip rewritten, passive texts and the global cooldown

At the user's request (the text audit; its decisions 1, 2 and 3 accepted by the user, the finished texts pending their review). Quotes of tooltips in the sections above are the texts of their day.

- **Texts.** All 200 shipped tooltips are rewritten: they start with the effect and leave out the story, and what the facts already say (range, cost, cast time, dispel type). The rules of the voice are in ADR 0198.
- **Off the global cooldown** is part of the Cast fact ("Instant, off the global cooldown"), from the ability's `gcd`, also while the engine gives a live cast time. No tooltip says it (`tooltips_leave_the_global_cooldown_to_the_cast_fact`).
- **Passives say what they do.** `[[passives]]` gains an optional `text`, plain words without placeholders, since a passive's effects have none; `passive_texts_match_the_data` writes each text from the data's numbers and names and compares. A passive that only bears a passive ability of its own name (Arterial Surge, Brimming, Sun Tithe, White Heat) has no `text`: its generated row names the `ability`, and the page fills that tooltip. The class guide shows them, the one place that lists passives; the spellbook shows passive abilities with their tooltips, as before.
- **Openers and rules.** "Ground target, radius 5 m." and "Enemy or friendly target." open only a description built from the effects, not a template, which says it itself. Charges are only in the Cooldown fact. The line for `free_at_aura` is gone: Shade Pact's tooltip says it.
- **`{zone_control}`** (ability): how long the first crowd control among a zone's rules lasts (`3 seconds`): Congealing Pool, whose root had no time in its tooltip.
- **Typed words** that stand for numbers ("half of it", "twice the Dread") are held to the data by `typed_tooltip_words_match_the_data`.
- **No rules change:** nothing in the simulation reads a tooltip or a passive's `text`. `RULES_VERSION` stays; the data version changes, as with any data edit, so page, client and world server must be deployed together.
