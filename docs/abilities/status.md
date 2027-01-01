# Ability data: examples, ownership, future and what is implemented (§10–13)

## 10. Example Ability Interactions

### 10.1 Necromancer: Soulwither

- Applies a Shadow damage-over-time effect.
- Deals damage every 2 seconds for 12 seconds.
- Tears out a Soul every 8 seconds; renewed in its last 3 seconds it loses no time and gives one more.
- Souls can be spent on other abilities.

### 10.2 Necromancer: Reap

- Costs a Soul and hits one enemy close by.
- Heals the caster for the damage it dealt.
- Restless Soul, a proc, can make it free.

### 10.3 Gladiator — Decapitate

- Melee Physical ability.
- Costs Momentum.
- Only usable against enemies above 80% HP or below 20% HP.
- Deals direct damage.

### 10.4 PlagueDoctor — Toxic Dart

- Instant Nature damage ability.
- Costs Mana.
- Deals direct damage to an enemy.

### 10.5 Wildkeeper — Heartwood Mend

- Casted Nature healing ability.
- Costs Life Essence.
- Restores health to an ally.

All numerical values are provisional.

## 11. Ownership

**Gameplay — Skide**

- Ability data format.
- Class and spell design.
- Resource mechanics.
- Spell tuning.
- CC and diminishing returns rules.
- Casting and gameplay feedback requirements.

**Simulation / Backend**

- Authoritative casting validation.
- Cooldowns and resource state.
- Damage, healing, and effect resolution.
- Summoned unit state.
- Deterministic combat events.

**Client / Art**

- Animation playback.
- VFX and icon lookup.
- Cast bars.
- Combat log display.
- Ability feedback and visual presentation.

The client must not decide authoritative combat outcomes.

## 12. Future Extensions

Included in proposed v0.2:

- Direct damage and healing.
- Absorbs and crowd control.
- Damage over time.
- Resource generation.
- Summoned units.
- Cone targeting (implemented as area shapes, §3.2).
- Conditional casting.

Not yet included:

- Healing over time.
- Dispels and cleanses.
- Talent-driven spell modifications.
- Projectile travel time.
- Damage and healing scaling formulas.
- Pet AI and pet commands.
- Spell proc chances (procs, slice 1.13a, fire on every event; no random chance).

These should be introduced as explicit data fields or effect variants when required.

## 13. Implementation Status

Implemented in slice 0.2 ([ADR 0092](../decisions/0092-combat-data-files.md)): the file layout (§2), the global rules (§2.1), the class format (§2.2), the ability fields and effect types marked implemented (§3, §4), the validation in §9 and the data version (§9.1). The rules read every spell number, health, resource, GCD and cast buffer from the data, with the values the code had before; tests in `crates/arena-sim/src/data_tests.rs` check that the shipped files load, and use a frozen fixture (`crates/arena-sim/tests/fixtures/combat-data-0.2/`) for the old values and each kind of bad value, so retuning never breaks them.

Implemented in slice 0.3 ([ADR 0093](../decisions/0093-one-spell-list.md)): the data is the one spell list. Spell indices follow the order of the files and their abilities, the wire carries those indices and cooldown lists of any length, `Welcome.data` names the data version, and the page's tables (`web/src/generated/spells.js` and `spells.d.ts`: ids, names, targets, costs, times, ranges and effects) are generated from the data by `crates/arena-sim/tests/spell_tables.rs`, which fails when they are stale. Tooltip numbers are filled from that table into templates (`web/src/domain/abilities/`); the templates move into the data with slice 2.2.

Implemented in slice 0.4 ([ADR 0094](../decisions/0094-health-at-scale.md)): 32-bit health and amounts, the class's `health_pool` (30,000 proposed by default, spell amounts scaled to it), and every resource of the class on each fighter (at most 4), each regenerating and decaying by its own rate.

Implemented in slice 0.5 ([ADR 0095](../decisions/0095-classes-and-per-player-kits.md)): a file for every class (`playable = false` for the eight without a kit yet), kits shared by reference (`includes`), and per-player classes: each fighter has a class, its resources and health pool, and casts only from its kit; the server gives each seat its class (default `test`).

Implemented in slice 0.6 ([ADR 0096](../decisions/0096-spell-aware-combat-events.md)): the optional `vfx` key (`lightning`, Pulse's), which the client reads by the spell each combat event names. Slice 2.3 ([ADR 0122](../decisions/0122-spell-visuals-registry.md)) replaced it with `vfx_id`, a key of the visuals registry.

Implemented in slice 1.1 ([ADR 0098](../decisions/0098-diminishing-returns-conditions-and-passives.md)): diminishing returns in matches per target and DR kind (§8, the `kinds` mapping in §2.1), spell conditions as cast gates, `Conditional` effects and count-scaled amounts (§4, §5), class passives (§2.2), and the crit and resilience switches (off). `RULES_VERSION` 13, `PROTOCOL_VERSION` 20.

Implemented in slice 1.2 ([ADR 0099](../decisions/0099-melee-auto-attacks.md)): auto attacks (§2.2 `[auto_attack]`) and `OnSwing` gains in matches, the ability `weapon` tag (§3) in place of the Physical rule, and the `fixture` flag with the `test_melee` test class. `RULES_VERSION` 14, `PROTOCOL_VERSION` 21.

Implemented in slice 1.3a ([ADR 0100](../decisions/0100-area-shapes-caps-and-friendly-rules.md)): the ability `area` (§3.2: around the caster or the target, cones, lines and chains; caps, order and filters), `area_caps` in use with `min_damage_cooldown_ms` (§2.1), and the `FriendlyNotSelf` target type (§3.1). The area test spells are on the `test_melee` fixture class only, so the default class plays as before. A kit holds at most 33 abilities (§9). `RULES_VERSION` 15, `PROTOCOL_VERSION` 22 (server frames up to 32 KiB; the messages are unchanged).

Implemented in slice 1.3b ([ADR 0101](../decisions/0101-ground-point-targeting.md)): the `Ground` target type (§3.1) with the `AtPoint` area shape (§3.2), a cast at a point on the wire (`CastAt`), the server's range, open floor and line of sight checks for the point, the `InvalidPoint` refusal, and the client's aiming reticle. The ground test spells (`test_ground_blast`, `test_ground_mend`, `test_ground_snare`) are on the `test_melee` fixture class only. `RULES_VERSION` 16, `PROTOCOL_VERSION` 23.

Implemented in slice 1.3c ([ADR 0102](../decisions/0102-telegraphs-and-ground-zones.md)): telegraphs (`delay_ms`, `warn_ms`) and ground zones (`zone`: duration, interval, slots and rules) on areas (§3.2.1), each caster's areas in its state and on the wire, the `AreaResolved` event, and ground decals in the client. The zone test spells (`test_ground_flare`, `test_ground_mire`, `test_ground_font`, `test_ground_eddy`) are on the `test_melee` fixture class only. `RULES_VERSION` 17, `PROTOCOL_VERSION` 24.

Implemented in slice 1.4 ([ADR 0103](../decisions/0103-shields-and-modifiers.md)): shields (`Shield` with scales, stacking to `shields.max_absorb_percent`, the data's consume order, `on_depleted` and `on_removed` triggers), `RemoveShields`, `HealingTaken` (healing reduction, a spread cap for 1.13), `RefreshAura`, `HealingDone` auras and passives with a missing-health bonus, `category` and `except_caster` filters on damage modifiers, the healing limits, and the pipeline in §4.5. `Absorbed` and `Dispelled` are sent; auras carry their amount on the wire. The shield test spells are on the `test_melee` fixture class only. `RULES_VERSION` 18, `PROTOCOL_VERSION` 25.

Implemented in slice 1.5 ([ADR 0104](../decisions/0104-immunity-break-free-and-parry.md)): `Immunity` (§4.6: damage, a category, harmful effects, crowd control, roots and slows; untargetable, cannot cast or move, paused damage over time, ended by a recast or a hostile cast), `Parry`, `RemoveControls`, `RemovePeriodicDamage`, the ability's `usable_while`, and `[[shared_abilities]]` in `combat.toml` with Break Free in every playable kit (a deliberate change to default gameplay). `Immune` and `Parried` are sent. The immunity test spells are on the `test_melee` fixture class only. `RULES_VERSION` 19, `PROTOCOL_VERSION` 26.

Implemented in slice 1.6 ([ADR 0105](../decisions/0105-dispels.md)): dispel types on every aura (§3, the ability's `dispel` and an effect's own; proposed types for every existing spell; physical, martial and healing-reduction rules checked), `Cleanse` (types, categories, roots and slows, crowd control by type, order, count, per-removal triggers, the transfer) and `Purge` (buff types, tiers in priority, count, order) in §4.7; `Purge` replaces `RemoveShields` (Guardbreaker's fixture migrated). `Dispelled` is sent for every aura a dispel takes; aura tooltips name the dispel type, and an interface option colours aura edges by it. The dispel test spells are on the `test_melee` fixture class only. `RULES_VERSION` 20, `PROTOCOL_VERSION` 27.

Implemented in slice 1.7 ([ADR 0106](../decisions/0106-movement.md)): `Knockback`, `Pull`, `Charge`, `Leap`, `Dash`, `Teleport`, `TeleportTarget` and `Swap` (§4.8) as timed moves on the unit or instant landings, wall-aware; the shared `Displacement` diminishing returns and `Immunity { to = ["Displacement"] }` on enemy moves; `blocked_by_root` and the `Rooted` refusal; `min_range_mm` and the `TooClose` refusal; the two-sided `EnemyOrFriendly` and `EnemyOrFriendlyNotSelf` target types; `after_move` crowd control. `Displaced` is sent and `DisplacementResisted` added; each fighter's move in progress is on the wire. The movement test spells are on the `test_melee` fixture class only (the fixture's `test_ground_eddy` gained Dragging Eddy's end pull). `RULES_VERSION` 21, `PROTOCOL_VERSION` 28.

Implemented in slice 1.8 ([ADR 0107](../decisions/0107-spell-schools-and-lockouts.md)): spell schools (`[[schools]]` in `combat.toml`, a required `school` on every ability, `"None"` for Break Free; proposed schools for every existing spell); an interrupt locks the stopped spell's school for the interrupter's `lockout_ms`, each school on its own timer, and `usable_while = ["Lockout"]` passes any of them; physical schools count as martial for dispels; damage categories `Radiant`, `Arcane` and `Water`. The action bar greys a locked school's spells with the time left; tooltips name the school. `RULES_VERSION` 22, `PROTOCOL_VERSION` 29.

Implemented in slice 1.9 ([ADR 0108](../decisions/0108-resource-systems.md)): gain rules on resources and `ResourceGain` passives (every trigger but the reserved pet and spreading ones), fed by the tick's combat events after everything else lands; `GainResource` in abilities, to the caster; decay that waits (`NoGain`, `NoDamageDealt`, `NoSpellCompleted`, `OutOfCombat` with `resources.out_of_combat_ms`); spend-all finishers with `per_spent` on damage, heals and damage over time and `per_spent_steps` on crowd control; health costs (never lethal, past shields, feeding Blood); `Threshold` passives over `passive` abilities with `non_lethal` damage over time; `ResourceRates` auras (gain and regeneration percentages, decay pause); the beat (`OnBeat`). The class files got their kits' decay waits, the Bloodbinder's Blood per 1% lost, the Sunwarden's Zeal from hurt allies, the Gladiator's Momentum from weapon blows and swings taken and the Tidesinger's Call and Response. Decided 2026-12-12: Martial is `silence_exempt`, Weapon is not `lockable`, and effects may name their own school. Each fighter's holds and beat are hashed and on the wire. The resource test spells are on the `test_melee` fixture class only. `RULES_VERSION` 23, `PROTOCOL_VERSION` 30.

Implemented in slice 1.10b ([ADR 0110](../decisions/0110-summons-and-pet-ai.md)): the unit registry (`[[units]]`, `[summons]`), `Summon` and `CommandSummons` (§4.4), the ability `summons` use (needs, consumes; the `NoSummons` refusal), `PerSummon` shields by the count consumed, the server-side pet AI, summons in the roster after the players and on the wire, and the `OnPetHit` and `OnPetDeath` triggers; a `Summon`'s per-unit `cost` and `min_total`, `summons.share`, and the `CasterSummons` and `SummonWithin` conditions. The summon test spells are on the `test_melee` fixture class only. `RULES_VERSION` 24, `PROTOCOL_VERSION` 32.

Implemented in slice 1.10c ([ADR 0111](../decisions/0111-companion-relays-and-mirror.md)): the persistent companion (`companion`, the `Companion` passive, regrowth, Heel and Harry), `Hold` and `ByTarget` orders with `within_mm` and orders until replaced, the ability `relay` (`Always`, `Fallback`, the `NoCompanion` refusal), companion leaps, teleports and swaps, `AroundSummon` areas (anchored, consuming, never picking their anchor), the untargetable `mirror`, and summons on the page (tags, plates, a pet frame, click and Tab targeting). The companion test spells are on the `test_melee` fixture class only. `RULES_VERSION` 25, `PROTOCOL_VERSION` 33.

Changed by the user's rule review (2026-12-12, slice 1.10d): healing-taken modifiers all stack (§4.5 pipeline); a cleanse, transfer or purge tier that cannot take every match picks at random from the match's seeded rolls (§4.7); roots stop knockbacks and pulls, not teleports or swaps (§4.8); auto-attack swings never hit a unit under a control damage breaks, pausing on a chosen enemy (`[auto_attack]`); class health pools may differ (`health_pool`). `RULES_VERSION` 26, `PROTOCOL_VERSION` 34 (the `Rooted` resist reason).

Implemented in slice 1.11 ([ADR 0112](../decisions/0112-stealth.md)): the `Stealth` effect (detection radius, grace, out-of-combat and in-combat durations, slow; breaks on hostile use, damage dealt and damage taken after the grace), the ability fields `keeps_stealth`, `instant_in_stealth` and `combat_cooldown_ms`, the conditions `CasterStealthed` (a cast gate too) and `CasterBehind`, the `AmbushDamage` passive and the `OnAmbush` and `OnSpellFromBehind` triggers (§4.9); each player's fighter's time left in combat; per-viewer hiding of stealthed enemies beyond detection on the wire; the stealthed self tint, the shimmer and hidden plates on the page. The stealth test spells are on the `test_melee` fixture class only. `RULES_VERSION` 27, `PROTOCOL_VERSION` 35.

Implemented in slice 1.12 ([ADR 0113](../decisions/0113-links-and-bonds.md)): the `Link` and `SwapHealth` effects, `leech_percent`, the `BondPartner` target type, units' `guard` shares, gain-rule `caps`, `[links] max_redirect_percent`, the `Transferred` event and `NoBond` rejection, link auras withheld from viewers their caster is hidden from, the client's placeholder tether (§4.10). The link test spells are on the `test_melee` fixture class only. `RULES_VERSION` 28, `PROTOCOL_VERSION` 36.

Implemented in slice 1.13a ([ADR 0114](../decisions/0114-procs-and-modifiers.md)): `Proc` effects on auras and `Proc` passives (seven triggers, filters, internal cooldowns, once per unit, the lowest-health ally, `Trigger` shields, one level deep), `ModifyAbilities` (instant, amounts, costs, cooldowns, splash, health paid in a resource, `Empowered`), ability `tags`, `charges`, `shared_cooldown`, `refund_on_kill` and `free_at_aura`, `ReduceCooldown`, gain-rule `per_second` and `from_aura`, `HealingDone { companion_down }`, and each fighter's ledger (§4.11); the unwired passive variants in `spells.rs` are gone. The action bar shows charges and a modified spell; tooltips name charges, shared cooldowns, kill refunds and free casts from the data. The proc test spells are on the `test_melee` fixture class only. `RULES_VERSION` 29, `PROTOCOL_VERSION` 36 (no wire change).

Implemented in slice 1.13b ([ADR 0115](../decisions/0115-channels-and-casting-while-moving.md)): channels (§4.12: pulses by count through an area, paid at the start, `on_complete` and completion only on a full run, `move_percent`, `follow`, ended by the caster's controls, silence, lockout, death, moving where it may not, or another accepted cast) and `cast_while_moving` as the one moving flag for timed casts and channels; the client replay keeps a slowing channel so walking while channelling predicts without corrections. The cast bar drains a channel in its own colour, marked between pulses. The channel test spells (`test_millwheel`, `test_floodtide`, `test_wake`, `test_draught`) are on the `test_melee` fixture class only. `RULES_VERSION` 30, `PROTOCOL_VERSION` 36 (no wire change).

Implemented in slice 1.13c ([ADR 0116](../decisions/0116-spreading-and-consuming-damage-over-time.md)): spreading strains (§4.13: the ability's `spread`, jumps on the match clock to the nearest enemy in reach and sight, copies within their caps, the host cap, immune, untargetable and hidden units passed by), `ModifyAbilities { spread }`, `OnStrainJump` gains, `ConsumeAura` and the effects' `spread_max_ms`. The `Spread` event and the `Consumed` aura removal are sent; jumps show in the copies' auras and a consume's burst as its spell's hit. The spreading test spells (`test_fever`, `test_rupture`, `test_toll`) are on the `test_melee` fixture class only. `RULES_VERSION` 31, `PROTOCOL_VERSION` 37.

Implemented in slice 1.14 ([ADR 0117](../decisions/0117-ground-anchors.md)): ground anchors (§4.14: the `[[anchors]]` registry with lifetimes and raised caps, `OpenAnchor`, the ability `anchor` rule finding the newest or every idle anchor in reach of the caster or the target, `NoAnchor`, `Teleport` and `TeleportTarget` to an anchor, `AroundAnchors` areas with flares, consumption, owner death), each fighter's anchors in its state and on the wire, the `Anchor` event, and a placeholder marker in the client. `RULES_VERSION` 32, `PROTOCOL_VERSION` 38.

Implemented in slice 1.16 ([ADR 0119](../decisions/0119-preparation-phase.md), proposed; the phase decided by the user 2026-12-12): the preparation phase before each match round (`[round] preparation_ms` in `combat.toml`, 15 s, at most 60 s, 0 for none; §2.1). Through it every unit stays in its start room behind the closed gate; only friendly spells may be cast (`Spell::friendly_only`: no enemy target, no area or zone reaching enemies, no spread, and no effect it resolves that harms anyone, a heal's rider included; a debuff only on a caster that alone can bear it), a two-sided spell only at a friend and a ground spell only inside the caster's room, else the `Preparation` refusal; auto attacks do not swing. As the round starts every unit's cooldowns (charges full), GCD, lockouts, diminishing returns and swing timer reset and every player's health, resources and resource timing return to their start; long buffs carry on (untimed auras such as Kinbond's bond and stealth, and any lasting at least `round.preparation_carry_min_ms`) while shields, heals over time and shorter auras end (`Expired`); summons, areas, anchors and casts in progress are kept. A match with a phase has no frozen countdown (ADR 0061 amended). `Welcome.preparation_ticks`, the HUD's preparation countdown, bots that only buff in the phase. `RULES_VERSION` 34, `PROTOCOL_VERSION` 40.

Implemented in slice 2.1 ([ADR 0120](../decisions/0120-icon-ids-and-the-icon-pipeline.md), proposed): the ability `icon_id` (§3), required on playable roster kits and shared abilities, checked for form and uniqueness (§9); the spell table carries it as `icon` and the generator writes `assets/icons/manifest.json`, which `scripts/prepare_icons.py` prepares from (failing on a missing master). The PlagueDoctor's four spells and Break Free name icons, and two test spells (Blight, Clout) carry the first icons painted to the style brief. No rules or protocol version change (the data version changes, as with any data edit).

Implemented in Phase 3 Gladiator step d ([ADR 0120](../decisions/0120-icon-ids-and-the-icon-pipeline.md) as amended, proposed): the passive `icon_id` (§2.2, required on playable roster classes' passives) and the class `emblem` (§2.2, optional), checked with every other icon id for form and uniqueness (§9); the class table carries `emblem` and `passives` (id, name, icon) and the manifest lists weapon attacks', passives' and emblems' icons after the abilities' (each entry says its `kind`). The Gladiator names all of them. No rules or protocol version change.

Implemented in slice 2.2 ([ADR 0121](../decisions/0121-tooltips-from-data.md), proposed): the ability `tooltip` (§3, §3.3), checked by the loader (§9); the spell table carries it with each ability's `area` and each control's diminishing returns kind (`dr`); the page fills it at the reading class's pool, describes an ability without one from its effects, and closes every spell tooltip with one facts block (cost with the resource's name, cast or channel, cooldown and charges, range, school, then area, dispel types and diminishing returns). The PlagueDoctor's spells, Break Free and the test spells that had typed-in texts carry templates; numbers typed into `catalog.ts` and the unit frame's Mana assumption are gone (a unit's bar shows its class's first resource). No rules or protocol version change (the data version changes, as with any data edit).

Implemented in slice 2.3 ([ADR 0122](../decisions/0122-spell-visuals-registry.md), proposed): the optional ability `vfx_id` (§3) in place of `vfx`, checked for its form by the loader; the client's visuals registry `assets/data/visuals/` (parts, school swatches and defaults, caps; outside the hashed combat data) resolves every spell to a look. The PlagueDoctor's spells and many test spells name shared looks; the rest draw their school's default. No rules or protocol version change (the data version changes, as with any data edit).

Changed by the user (2026-12-13, Phase 3a Gladiator): `BreakShields` (§4.7) breaks every absorb shield whatever its dispel type; it is not a dispel ([ADR 0105](../decisions/0105-dispels.md)). Guardbreaker is a break and a purge of one buff at random. `RULES_VERSION` 36; no protocol version change.

Changed by the user (2026-12-13, Phase 3 Gladiator step b, [ADR 0125](../decisions/0125-attack-input-per-class.md)): the attack input is per class. A class with a weapon engages its target (the swings follow it; no cast, cost or GCD) and a caster casts its own basic spell, the class's `attack` (§2.2), replacing the fixed Pulse; a playable class must define it. The new `NoSwings` refusal. `RULES_VERSION` 37, `PROTOCOL_VERSION` 42 (the `Attack` action and the `NoSwings` rejection).

Implemented in Phase 3a Nightblade (2026-12-13, the user's decisions for the kit): `ApplyAura` in an ability's own effects (§4; Hollow Rend gives the real Gloomscar, [ADR 0118](../decisions/0118-control-behaviour-and-aura-rules.md) amended); `IsCastTarget` as a `Conditional`'s condition (§5; Twilight Reel's main target, [ADR 0115](../decisions/0115-channels-and-casting-while-moving.md) amended); a mirror's `categories` applied to its copies and an area's copied only on its cast's target (§4.4; [ADR 0111](../decisions/0111-companion-relays-and-mirror.md) amended); an ambush's damage over time raised by the ambush percent (§2.2, [ADR 0112](../decisions/0112-stealth.md) amended); the tooltip placeholders `{per_spent}` and `{steps}`, and `{then}`/`{else}` reading a branch's `GainResource` (§3.3, [ADR 0121](../decisions/0121-tooltips-from-data.md) amended). Fixtures `test_wound`, `test_reel` and `test_shadow_ward` (fixture kit limit 131). `RULES_VERSION` 38; no protocol version change.

Implemented in Phase 3 PlagueDoctor slice 1 (2026-12-14, decisions proposed to the user): the passive effect `TargetAurasDamage` (§2.2; Virulent Load, [ADR 0098](../decisions/0098-diminishing-returns-conditions-and-passives.md) amended). The shared arena kit (Pulse, Rift Bolt, Quell, Mend) moved from `plaguedoctor` to the `test` class, tagged `shared_kit`; `test_melee` includes `test` with `include_tags = ["shared_kit"]` (§2.2: its kit is unchanged, [ADR 0095](../decisions/0095-classes-and-per-player-kits.md) amended). `RULES_VERSION` 44; no protocol version change.

Not yet: the proposed fields and effects this draft lists but the loader rejects. Data is embedded at build time; a development reload between matches is future work.

Before implementing the rest, the team should review:

1. Ability field names and supported effect types.
2. Resource identifiers and class/spec restrictions.
3. Telegraphs and zones (slice 1.3c, proposed in ADR 0102).
4. DoT and summon behavior.
5. Casting, cooldown, and DR rules.

Built for the class redesign, proposed ([ADR 0232](../decisions/0232-walls-that-rise-in-a-fight.md)): the `RaiseWall` effect, a wall that rises across the aim, stops walking and sight for both teams and can be broken. Only the melee fixture's Test Wall has it.
