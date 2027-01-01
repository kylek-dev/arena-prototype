# Ability data: effect types, damage over time and resources (§4–4.3)

## 4. Effect Types

Each ability contains one or more `[[abilities.effects]]` entries.

Effects are processed in their listed order.

Implemented effect types (`type` selects one; unknown types and fields are rejected):

| Type | Fields | Description |
|---|---|---|
| `Damage` | `amount`, `categories` | Instant damage; `categories` lists one or two of `Physical`, `Shadow`, `Poison`, `Blood`, `Nature`, `Pet`, `Radiant`, `Arcane`, `Water` (the last three from slice 1.8: a closed list in the engine, since immunities, modifiers and cleanses name categories; [ADR 0107](../decisions/0107-spell-schools-and-lockouts.md)) (a weapon blow is the ability's `weapon` tag, §3, not its category). `leech_percent` (0–300, default 0; 300 since 2026-12-21, Arterial Surge's empowered Vein Hook) heals the caster for that percent of what the blow dealt after reductions (§4.10). `Enemy` only |
| `Heal` | `amount` | Instant healing up to maximum health. Not on `Enemy` |
| `DamageOverTime` | `amount`, `duration_ms`, `tick_interval_ms`, `categories`, `non_lethal` (default false) | `amount` every tick interval; the duration must be a whole number of intervals. `Enemy` only, except on a `passive` ability, whose damage over time is on its bearer and must be `non_lethal`: a pulse never takes the last health point (Brimming) |
| `HealOverTime` | `amount`, `duration_ms`, `tick_interval_ms` | `amount` every tick interval. Not on `Enemy` |
| `ApplyCC` | `category`, `duration_ms`, `after_move` (default false), `per_spent_steps` (default none), `motion`, `flee_from`, `breaks`, `immune` (default the category's), `cure_own_periodic` (default false) | Crowd control: `Stun`, `Incapacitate`, `Fear`, `Silence`, `Root` or `Disarm` (the category: its diminishing returns and what it stops). How it behaves is the category's default (`controls` in `combat.toml`) or its own overrides (§8.2). `Enemy` only. With `after_move = true` (an ability with a `Knockback` or `Pull`) it is timed from the move's landing, not the cast (§4.8). A finisher's lasts longer by the highest of its `per_spent_steps = [{ at_least, add_ms }]` it spent at least `at_least` for (before diminishing returns; at most 4 steps, each `at_least` above the last and the finisher's `min`, each `add_ms` more than the last, at most 60,000): Hiltfall's 3, 4 or 5 s |
| `MovementSpeed` | `percent`, `duration_ms` | Movement speed changed by `percent` (not 0, within the speed limits in `modifier_limits`, −70 to 100 today; negative slows). `fleeing_degrees` (1 to 359, a slow's) holds only steps away from its caster ([§4.15](effects-renewal-choices-and-counters.md)) |
| `DamageDone` | `percent`, `duration_ms`, `category` (optional), `except_caster` (default false), `except_ability` (optional) | Damage the bearer deals changed by `percent` (not 0, within the damage limits in `modifier_limits`); with `category`, only blows of that category; with `except_caster`, not blows to the aura's caster; with `except_ability`, not that ability's own blows (Seamrend's Arcane bonus leaves Fold Shut alone) (§4.5) |
| `DamageTaken` | `percent`, `duration_ms`, `category`, `except_caster`, `school` (optional: see "Finishers and own schools") | Damage the bearer takes changed by `percent` (same limits and filters; `except_caster`: not blows from the aura's caster) |
| `HealingDone` | `percent` (default 0), `duration_ms`, `missing_health` (optional) | Healing the bearer does changed by `percent`, plus the missing-health bonus (§4.5); `percent` is 0 only with `missing_health` |
| `HealingTaken` | `percent`, `duration_ms`, `spread_max_ms` (optional) | Healing the bearer receives changed by `percent` (negative: a healing reduction, a debuff); `spread_max_ms` caps a spread copy (§4.13) |
| `Shield` | `amount`, `duration_ms`, `scale`, `stack`, `max_percent`, `on_depleted`, `on_removed` (all but `duration_ms` optional) | Absorbs damage before health (§4.5). Not on `Enemy` nor in a zone rule; in a `Conditional` only without `on_depleted` and `on_removed`, and the shields of its two branches take each other's place (Sun Tithe) |
| `Purge` | `types` (`Magic`), `priority` (tiers `Shields`, `HealsOverTime`, `Buffs`), `max` (optional, 1–16), `order` (`Random`, the default, `Newest` or `Oldest`), `on_each` (optional) | Takes the target's buffs of its `types`, by tier in `priority` order, at most `max` in all (§4.7). Stripped shields fire their `on_removed`. `Enemy` only, not in a `Conditional` or a zone rule. Replaces slice 1.4's `RemoveShields` |
| `BreakShields` | none | Breaks every absorb shield on the target whatever its dispel type (not a dispel, §4.7): each ends `Broken` and fires its `on_removed`. `Enemy` only, not in a `Conditional` or a zone rule; harmful immunity refuses it |
| `RefreshAura` | `ability` | Starts the caster's own auras of `ability` (which must leave one) on the target over at their full time; never crowd control |
| `ApplyAura` | `ability`, `effect` (counted from 0 among its effects, a `Conditional`'s branches in its place) | Lands the aura that `ability`'s effect leaves, as if `ability` had put it on: the same aura, refreshing either's ([ADR 0118](../decisions/0118-control-behaviour-and-aura-rules.md), Fume Flask giving Toxic Dart's Sallow Fever). Only damage or healing over time (not a finisher's), a slow or a modifier; harmful ones reach enemies only, helpful ones friends only. In a ground zone's `Enter` or `Tick` rule, or in the ability's own effects (a `Conditional`'s branches too; not a proc's or trigger's), on an ability at an enemy or an area on enemies for a harmful aura (Hollow Rend putting on the Nightblade's own Gloomscar, never a second one; amended in Nightblade step a). Harmful immunity refuses it. Its events on a hidden unit are withheld as an area spell's |
| `TickAura` | `ability` | One pulse of the caster's damage over time of `ability` on the target at once (§4.15). `Enemy` only, not in a zone rule |
| `Stance` | none | A buff without a time that its `Self` ability puts on and, cast again, takes off (§4.15) |
| `Mark` | `duration_ms`, `amount`, `percent`, `categories`, `on_dispel` (all but `duration_ms` optional) | A debuff other effects look for and use up, or a delayed curse (§4.15). `Enemy` only |
| `Levels` | `max` (1–9), `per_level` (1–20, default 1), `duration_ms` (optional: no time), `cast_speed_percent`, `damage_done_percent`, `shield_percent` (each one number a level, optional), `top` (what abilities get at the highest level), `gain`, `lose` | A counter that the match raises and lowers (§4.15): `gain` on `Kept`, `Vented` or `Used`, `lose` on `RanOut`, `Interrupted` or `Reached`. The only effect of a `passive` ability, put in force by the class passive `Levels` |
| `ConsumeAura` | `ability`, `percent` (1–500, default 100) | Takes the caster's debuffs of `ability` off the target and deals what the pulses of its damage over time had left at once, at `percent` of it (§4.13); a mark deals nothing (§4.15). Does nothing when the target bears none. `Enemy` only, not in a zone rule |
| `GainResource` | `resource`, `amount` | The caster gains `amount` of a resource of its class ([ADR 0108](../decisions/0108-resource-systems.md)): once for each unit the ability reaches (an area's "per enemy hit"), scaled by its `ResourceRates` auras. In a shield trigger or an `on_each`, the trigger's recipient, which is the caster. Not on a shared ability |
| `ResourceRates` | `resource`, `duration_ms`, `gain_percent` (default 0), `regen_percent` (default 0), `pause_decay` (default false) | A buff ([ADR 0108](../decisions/0108-resource-systems.md)): the bearer's gains (from rules and abilities) of `resource` change by `gain_percent` and its regeneration by `regen_percent` (summed over its auras, clamped to `resources.min_rate_percent` and `max_rate_percent`, rounded down), and with `pause_decay` it does not decay. Roar of the Stands (+100), Molten Vigil (+50), Sink Beneath (−100, paused). Not on `Enemy`; changes something |
| `Interrupt` | `lockout_ms` | Interrupts a timed cast and locks the target out of that spell's school for `lockout_ms` (the interrupter's, [ADR 0107](../decisions/0107-spell-schools-and-lockouts.md)); other schools stay castable, a schoolless cast locks nothing, and a second lock on a school keeps the longer time. `Enemy` only |
| `Immunity` | `duration_ms`, `to`, `category`, `untargetable`, `cannot_cast`, `cannot_move`, `pause_periodic`, `cancel_on_recast`, `ends_on_hostile` (all but `duration_ms` optional) | An immunity aura (§4.6). Not on `Enemy`, not in a `Conditional` or a zone rule |
| `Parry` | `duration_ms`, `arc_degrees` (1–180) | A parry stance (§4.6): enemy weapon blows from within the arc of the bearer's facing deal nothing. Not on `Enemy`, not in a `Conditional` or a zone rule |
| `Stealth` | `duration_ms` (optional: until broken), `combat_duration_ms`, `detection_mm` (1 to the longest range), `grace_ms`, `speed_percent` (−90–0, default 0) | Stealth (§4.9): enemies beyond `detection_mm` cannot see or target the bearer. `Self` only, without an area, not in a `Conditional` or a zone rule |
| `Link` | `duration_ms` (optional: until broken, which needs a `leash` or `one_per_caster`), `leash = { range_mm, break_ms }`, `one_per_caster`, `redirect = { percent, stage = "BeforeReductions" \| "AfterReductions", to = "Caster" \| "Companion" }`, `share`, `echo_percent` (0–100), `reach_mm` (required exactly with `share` or `echo_percent`), `overheal` (at least one part) | A link aura from the caster (§4.10). Helpful only; `one_per_caster` on a `Friendly` or `FriendlyNotSelf` ability without an area; a redirect to the `Caster` not on a `Self` ability. Not in a `Conditional` or a zone rule |
| `SwapHealth` | `mode = "Values" \| "Percent"` (default `Values`) | The caster and the target swap health (§4.10). `FriendlyNotSelf` or `BondPartner` without an area; not in a `Conditional` or a zone rule |
| `RemoveControls` | `controls` (crowd control kinds), `slows` (default false) | Takes those crowd controls and, with `slows`, every slow off the target (§4.6). Not on `Enemy` |
| `RemovePeriodicDamage` | `category` (optional) | Takes the target's damage over time off, all or only that category's (§4.6). Not on `Enemy` |
| `Cleanse` | `types` (dispel types), `categories` (damage categories), `roots_and_slows` (default false), `include_control` (default true), `max` (optional, 1–16), `order` (`Random`, the default, `Newest` or `Oldest`), `transfer_percent` (optional, 1–100), `include_healing_reduction` (default false; only with `transfer_percent`), `on_each` (optional) | Takes the target's debuffs by dispel type, damage over time by category, and roots and slows, at most `max` (§4.7). Crowd control follows its type unless `include_control = false`; never a `None` debuff (a transfer with `include_healing_reduction` excepted: it moves healing reductions), and a bleed only when `types` names `Bleed`. Not on `Enemy`, not in a `Conditional` or a zone rule |
| `Knockback` | `from` (`Caster`, `Centre` or `Facing`), `distance_mm`, `speed_mm_per_s` or `duration_ms` | Pushes the unit `distance_mm` away from the caster, the area's centre, or along the caster's facing, over time (§4.8). Enemies only (harmful); never the caster |
| `Pull` | `to` (`Caster`, `CasterFront` or `Centre`), `distance_mm`, `stop_mm` (default 0), `speed_mm_per_s` or `duration_ms` | Draws the unit at most `distance_mm` toward the caster (ending `stop_mm` short), to the point `stop_mm` in front of it, or toward the area's centre, over time (§4.8). On an enemy or a friend; never the caster |
| `Charge` | `stop_mm` (default 0), `speed_mm_per_s` or `duration_ms`, `blocked_by_root` (default true) | The caster rushes along the ground to its unit target, following it, ending `stop_mm` short (§4.8) |
| `Leap` | `to` (`Point` or `Movement`), `distance_mm` (with `Movement`), `standing` (`Facing`, the default, or `Backward`), `speed_mm_per_s` or `duration_ms`, `blocked_by_root` (default true), `untargetable` (default false) | The caster leaps to the `Ground` point it is cast at, or `distance_mm` in its movement direction (a `Self` ability) (§4.8) |
| `Dash` | `distance_mm`, `standing`, `speed_mm_per_s` or `duration_ms`, `blocked_by_root` (default true), `untargetable` (default false) | The caster dashes `distance_mm` in its movement direction (a `Self` ability) (§4.8) |
| `Teleport` | `to` (`Point`, `Forward`, `BehindTarget` or `BesideTarget`), `distance_mm` (with `Forward`), `offset_mm` (behind or beside), `blocked_by_root` (default false) | The caster appears at once at the `Ground` point, `distance_mm` ahead (a `Self` ability), or `offset_mm` behind its target (facing it) or beside it (§4.8) |
| `TeleportTarget` | `offset_mm` | The target (an `Enemy`, `FriendlyNotSelf` or `EnemyOrFriendlyNotSelf` ability, no area) appears at once `offset_mm` in front of the caster (§4.8) |
| `Swap` | `blocked_by_root` (default false) | The caster and its target (an `Enemy`, `FriendlyNotSelf` or `EnemyOrFriendlyNotSelf` ability, no area) trade places at once (§4.8) |
| `Conditional` | `condition`, `then`, `else` (optional) | When the spell lands, `then`'s effects if the condition (§5) holds for its caster and target, else `else`'s. Branches hold no `Conditional` and no `Interrupt`; `then` is not empty ([ADR 0098](../decisions/0098-diminishing-returns-conditions-and-passives.md)) |

**Finishers and own schools** ([ADR 0108](../decisions/0108-resource-systems.md), [ADR 0107](../decisions/0107-spell-schools-and-lockouts.md)): on a `spend_all` ability, `Damage`, `Heal` and `DamageOverTime` take `per_spent` (0 to 4,000 per point; `amount` may then be 0): the amount, or each pulse, grows by `per_spent` times the points spent, in integer maths (Quiet Severance, Hollow Rend, Feast of Fear). `Damage` and `DamageOverTime` may name their own `school` (decided 2026-12-12), over the ability's, and so may `DamageTaken` (for its dispel rule only: Crucible Blow's Magic debuff after its weapon blow, the Sunwarden's decision 2026-12-13): an effect in a school of its own that is not physical is no weapon blow (a parry sees only the blow), and the dispel physical test reads its school; the cast's lockout and beat stay the ability's school (Crucible Blow: a Physical weapon blow, then a Radiant hit).

`Damage` and `Heal` take an optional `scale = { per_aura, auras, max }`: the amount grows by `per_aura` for each ability in `auras` (each leaving an aura, listed once) whose aura the caster has on the target, at most `max` (from `amount` to 4,000,000). Example, 4,200 plus 900 per Blight or Hobble, at most 5,700:

```toml
effects = [{ type = "Damage", amount = 4_200, categories = ["Poison"], scale = { per_aura = 900, auras = ["blight", "hobble"], max = 5_700 } }]
```

A spell's **leaves** are its effects with each `Conditional` replaced by its `then` effects and then its `else` effects; an aura's effect index on the wire is its place among the leaves.

Amounts are 1–4,000,000 (a periodic effect's total too); health and amounts are 32-bit and the math saturates, so the cap keeps every sum far from overflow ([ADR 0094](../decisions/0094-health-at-scale.md)). Write them against the 30,000 reference pool: 7,500 is a quarter of a fighter's health. `Summon` is §4.4 (slice 1.10b; `GenerateResource` became gain rules and `GainResource`, slice 1.9); `Absorb` is `Shield` (§4.5).

### 4.1 Basic Effects

| Type | Fields | Description |
|---|---|---|
| `Damage` | `amount` | Deals damage to a target |
| `Heal` | `amount` | Restores health up to maximum HP |
| `Shield` | `amount`, `duration_ms` | Applies a temporary damage shield (§4.5; once proposed as `Absorb`) |
| `ApplyCC` | `category`, `duration_ms` | Applies crowd control, subject to DR and immunity |

### 4.2 Damage Over Time

**Type:** `DamageOverTime`

Fields:

- `amount`: Damage dealt per tick.
- `duration_ms`: Total effect duration.
- `tick_interval_ms`: Time between damage ticks.

Example:

```toml
[[abilities.effects]]
type = "DamageOverTime"
amount = 12
duration_ms = 12000
tick_interval_ms = 2000
```

This example deals 12 damage every 2 seconds for 12 seconds.

Assuming the first tick occurs after 2 seconds, it deals 72 total damage over 6 ticks.

DoT timing and stacking rules must be implemented in the simulation.

### 4.3 Resource Generation

Implemented in slice 1.9 as gain rules (§2.2) and `GainResource` (§4); Soulwither's Souls will be two `OnDotTick` rules with `abilities = ["soulwither"]` when its kit lands (Phase 3): `every_pulse = 2, unless_aura = "gravetide"` and `while_aura = "gravetide"`. The draft below is kept for reference; the loader rejects `GenerateResource`.

**Type:** `GenerateResource` (draft)

Fields:

- `resource`: Resource being generated.
- `amount`: Amount generated per trigger.
- `trigger`: Event that causes resource generation.

Example:

```toml
[[abilities.effects]]
type = "GenerateResource"
resource = "Souls"
amount = 1
trigger = "OnDotTick"
```

For v0.2, `OnDotTick` refers to the preceding `DamageOverTime` effect in the same ability.

Soulwither uses this mechanic to generate Souls whenever its damage-over-time effect ticks.

The simulation must prevent resource generation beyond the resource's maximum capacity.

Other triggers may be added later.
