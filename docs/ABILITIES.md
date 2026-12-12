
# Ability Data Contract (Draft v0.2)

**Owner:** Skide (Gameplay)  
**Status:** Proposal — requires team review. The loader and the fields marked *implemented* below exist since slice 0.2 ([ADR 0092](decisions/0092-combat-data-files.md)), and the spell list comes from the data since slice 0.3 ([ADR 0093](decisions/0093-one-spell-list.md)); the rest of this draft is still a proposal.  
**Format:** TOML: `assets/data/combat.toml` for the global rules, one file per class in `assets/data/classes/` with one `[[abilities]]` entry per ability  
**Scope:** Static ability definitions, not runtime combat state

## 1. Goals

- Designers can create and balance abilities without writing ability-specific Rust functions.
- The server/shared simulation handles ability validation and combat outcomes.
- The client handles animations, VFX, icons, cast bars, and combat logs.
- Ability IDs must be unique and remain stable.
- Ability data is loaded and validated before a match starts.
- Client and server use the same ability definitions, but the server remains authoritative.

## 2. File Layout

The data lives in `assets/data` (implemented):

| File | Holds |
|---|---|
| `assets/data/combat.toml` | Global combat rules (§2.1) |
| `assets/data/classes/<class>.toml` | One class: health, resources, auto attack, guide text and its abilities (§2.2) |

There is one file per class of the roster plus `test` (ADR 0095). `plaguedoctor.toml` holds the four-spell arena kit; `test.toml` holds one effect test spell per kind of effect (ADR 0064) and includes the PlagueDoctor kit; the other eight classes have their header data (health, resources, auto attack) and `playable = false` with no abilities until their slices build their kits. Every fighter has a class, carries that class's resources and health pool, and casts only from its class's kit; a seat given no class plays `test`, which keeps matches as they were before classes.

The rules embed these files at compile time (`include_str!` in `crates/arena-sim/src/data.rs`), parse and validate them once, and read every number from them; the server, the browser client, bots and tests all play by the same bytes, and the rules never read files at run time. A match records the **data version**, a content hash of the files (§9.1).

Units: times are milliseconds and must be whole simulation ticks (multiples of 100 ms at 30 ticks a second), except `gcd_ms`, which the haste formula rounds up; distances are millimetres; amounts and percentages are integers. TOML allows `_` in numbers (`12_000`).

`crates/arena-sim/Abilities_example.toml` holds five proposed example abilities from before the loader:

- Soulwither (Necromancer)
- Reaper's Crescent (Necromancer)
- Toxic Dart (PlagueDoctor)
- Decapitate (Gladiator)
- Heartwood Mend (Wildkeeper)

They show fields this draft proposes but the loader does not accept yet (§3). Their damage, costs, cooldowns, and other values may change during balancing.

### 2.1 Global Rules: `combat.toml`

| Key | Type | Meaning |
|---|---|---|
| `gcd_ms` | integer, 1–10,000 | Global cooldown before haste (every full 5% haste removes 50 ms) |
| `melee_reach_mm` | integer > 0 | How close a melee fighter must stand to swing |
| `cast_buffer_ms` | integer, whole ticks, at most 255 ticks | Longest cast buffer (spell queue window, ADR 0058) |
| `haste.step_percent`, `haste.step_ms` | integers, 1–100 and 0–`gcd_ms` | Every full `step_percent` of haste removes `step_ms` from the GCD |
| `modifier_limits.min_speed_percent`, `.max_speed_percent` | 0–100 and 100–1000 | Summed slows and quickening clamp walking speed to this range, in percent of normal |
| `modifier_limits.min_damage_percent`, `.max_damage_percent` | −100–0 and 0–1000 | Summed damage-done and damage-taken modifiers clamp to this range |
| `crit.damage_percent` | integer, 100–1000 | A critical strike deals this percentage of the damage |
| `resilience.reduction_percent` | integer, 0–100 | Most damage one resilience proc prevents |
| `resilience.proc_chance_percent` | integer, 0–100 | Chance that resilience reduces a hit |
| `diminishing_returns.steps_percent` | list of 0–100, never rising, ending at 0 | Duration of the 1st, 2nd, 3rd... application of one CC kind on one target within the window; later applications use the last step |
| `diminishing_returns.reset_window_ms` | integer > 0 | The window resets this long after the last application (20 s, a proposed default for the user to tune) |
| `area_caps.damage`, `.crowd_control`, `.heal` | integer ≥ 1 | Most units one area ability affects (TEMPLATE.md "Area effects") |

Crit, resilience, diminishing returns and area caps are parsed and validated but not used in matches yet (slices 1.1 and 1.3).

### 2.2 Class Files: `classes/<class>.toml`

| Key | Type | Meaning |
|---|---|---|
| `id` | string | A roster id: `gladiator`, `nightblade`, `sunwarden`, `necromancer`, `plaguedoctor`, `riftcaller`, `wildkeeper`, `bloodbinder`, `tidesinger`, or `test` |
| `name` | string | Display name |
| `role` | `melee`, `caster` or `healer` | The class's one role (ADR 0091) |
| `colour` | string | Class colour: a swatch id in `docs/palette.json` (the roster in `docs/classes/TEMPLATE.md`) |
| `health_pool` | integer, 1–4,000,000 | Health of a fighter of this class; 30,000 is the proposed default ([ADR 0094](decisions/0094-health-at-scale.md)) |
| `summary` | string, at most 200 characters | One sentence for the class picker: the first sentence of the Identity section of `docs/classes/<class>.md` ([ADR 0097](decisions/0097-class-choice.md)) |
| `guide` | string | Short in-game class guide (written in Phase 3) |
| `[[resources]]` | array of tables | The class's resources, below: at most 4, each fighter carries all of them in this order |
| `[auto_attack]` | table | Weapon swings, below |
| `playable` | boolean, default `true` | Whether a seat may play the class. `false` for a class whose kit is not built yet: it needs no abilities, and the server, headless runner and wire all refuse it ([ADR 0095](decisions/0095-classes-and-per-player-kits.md)) |
| `includes` | list of class ids, default empty | Classes whose abilities this class's kit shares by reference, before its own: `test` includes `plaguedoctor`. One level only (an included class includes nothing itself); not itself, not twice, only classes with a file |
| `[[abilities]]` | array of tables | The class's own abilities (§3); a class's **kit** is its included classes' abilities, in `includes` order, then its own |

Each `[[resources]]` entry:

| Key | Type | Meaning |
|---|---|---|
| `id` | string | A resource name (`Mana`, `Energy`, `Rage`, `Toxicity`, `Momentum`, `Dread`, `Blood`, `Suffering`, `LifeEssence`, `Zeal`, `Flux`, `Cadence`, `Souls`) |
| `max` | integer, 1–4,000,000 | Most the fighter holds (kits keep resources small, 100 or less) |
| `start` | integer ≤ `max` | What a fresh fighter starts with |
| `regen` | `{ amount, every_ms }`, optional | Passive regeneration: `amount` (1–`max`) every `every_ms` |
| `decay` | `{ amount, every_ms }`, optional | Passive decay, same shape, applied after regeneration while the fighter lives |
| `gains` | list of `{ trigger, amount }` | Events that grant the resource: `OnHit`, `OnSwing`, `OnDamageTaken`, `OnAllyDamagedNearby`, `OnDotTick`, `OnUnitMoved` (validated; applied from slice 1.9) |

`[auto_attack]`: `weapon = "none"` for casters and healers; melee classes use `"one_handed"` or `"two_handed"` with `swing_ms` and `damage` (validated; played from slice 1.2).

Example:

```toml
id = "plaguedoctor"
name = "PlagueDoctor"
role = "caster"
colour = "ochre-1"
health_pool = 100
summary = "A masked physician who carries the sickness instead of curing it."
guide = "TODO(Phase 3): ..."

[[resources]]
id = "Mana"
max = 100
start = 100
regen = { amount = 1, every_ms = 100 }
gains = []

[auto_attack]
weapon = "none"

[[abilities]]
id = "rift_bolt"
name = "Rift Bolt"
target_type = "Enemy"
resource = "Mana"
resource_cost = 35
cast_time_ms = 1_500
cooldown_ms = 2_000
gcd = "Normal"
range_mm = 12_000
cast_while_moving = false
effects = [{ type = "Damage", amount = 40, categories = ["Shadow"] }]
```

Effects may also be written as `[[abilities.effects]]` tables.

## 3. Ability Fields

Implemented (every field required unless marked optional):

| Field | Type | Description |
|---|---|---|
| `id` | string | Unique, stable ability identifier across all class files: code, saved action bars and the page name a spell by it. Each id is defined exactly once; the data must define `pulse`, which the attack input casts. Its **spell index**, the number the rules' tables and the wire use, is its position in the data: the class files in order (`arena_sim::data::CLASSES`), then each file's abilities in the order written, from 0 ([ADR 0093](decisions/0093-one-spell-list.md)); at most 1024 abilities in all |
| `name` | string | Display name |
| `target_type` | string | `Enemy`, `Friendly` (a friend or oneself) or `Self` |
| `resource` | string | A resource of the class, or `None` |
| `resource_cost` | integer | Amount consumed: 1 to the resource's `max`, or 0 with `None` |
| `cast_time_ms` | integer | Casting time; 0 means instant |
| `cooldown_ms` | integer | The ability's own cooldown |
| `gcd` | string | `Normal` (the global cooldown after haste), `Off`, or `Custom` |
| `gcd_ms` | integer, optional | Only with `gcd = "Custom"`: the ability's own global cooldown, at most twice `gcd_ms` in `combat.toml` |
| `range_mm` | integer | Maximum range; 0 for `Self`, 1–65,535 otherwise |
| `cast_while_moving` | boolean | Whether moving does not stop the cast |
| `effects` | array of tables | Effects applied when the ability succeeds (§4), one to four |
| `vfx` | string, optional | The visual each direct hit of the ability draws in the client; presentation only, the rules never read it. Known keys: `lightning` (forking lightning from the caster's hand to the target; Pulse's). Any other value is rejected. Combat events name the spell, so the client picks the visual by spell, never by amount ([ADR 0096](decisions/0096-spell-aware-combat-events.md)); slice 2.3 replaces this key with the full visual registry |

Proposed, not accepted by the loader yet (unknown fields are rejected): `class` (the file says it), `spec`, `needs_los` (every ability needs line of sight today), `school` (slice 1.8), `animation_clip`, `vfx_id` (slice 2.3, replacing `vfx`), `icon_id` (slice 2.1), `condition` (slice 1.1), `cone_angle` (slice 1.3).

The draft table:

| Field | Type | Required | Description |
|---|---|---|---|
| `id` | string | Yes | Unique ability identifier |
| `class` | string | Yes | Class that owns the ability |
| `spec` | string | No | Specialization restriction, if applicable |
| `name` | string | Yes | Display name |
| `cast_time_ms` | integer | Yes | Casting time in milliseconds; 0 means instant |
| `cooldown_ms` | integer | Yes | Ability cooldown |
| `gcd_ms` | integer | Yes | Global cooldown; 0 means off-GCD |
| `resource` | string | Yes | Resource required to cast |
| `resource_cost` | integer | Yes | Amount of resource consumed |
| `range` | number | Yes | Maximum range in game-world units |
| `needs_los` | boolean | Yes | Whether line of sight is required |
| `target_type` | string | Yes | Enemy, Ally, Self, Ground, or Cone |
| `cone_angle` | number | Conditional | Cone angle in degrees, required for Cone targeting |
| `school` | string | Yes | Spell school used for interrupt lockouts |
| `animation_clip` | string | Yes | Animation identifier |
| `vfx_id` | string | Yes | Visual effect identifier |
| `icon_id` | string | Yes | Ability icon identifier |
| `condition` | table | No | Additional casting requirements |
| `effects` | array of tables | Yes | Effects applied when the ability succeeds |

All times are expressed in milliseconds.

Damage, healing, and resource values are fixed prototype numbers. Scaling formulas may be added later.

### 3.1 Target Types

- `Enemy`: Targets an enemy unit.
- `Ally`: Targets a friendly unit.
- `Self`: Targets the caster.
- `Ground`: Targets a position in the world.
- `Cone`: Affects valid targets inside a cone originating from the caster.

For Cone abilities, `range` represents the cone's maximum reach, and `cone_angle` represents its total width in degrees.

The client supplies an aiming direction, but the server determines which targets are actually hit.

## 4. Effect Types

Each ability contains one or more `[[abilities.effects]]` entries.

Effects are processed in their listed order.

Implemented effect types (`type` selects one; unknown types and fields are rejected):

| Type | Fields | Description |
|---|---|---|
| `Damage` | `amount`, `categories` | Instant damage; `categories` lists one or two of `Physical`, `Shadow`, `Poison`, `Blood`, `Nature`, `Pet` (Physical makes it a weapon blow). `Enemy` only |
| `Heal` | `amount` | Instant healing up to maximum health. Not on `Enemy` |
| `DamageOverTime` | `amount`, `duration_ms`, `tick_interval_ms`, `categories` | `amount` every tick interval; the duration must be a whole number of intervals. `Enemy` only |
| `HealOverTime` | `amount`, `duration_ms`, `tick_interval_ms` | `amount` every tick interval. Not on `Enemy` |
| `ApplyCC` | `category`, `duration_ms` | Crowd control: `Stun`, `Incapacitate`, `Fear`, `Silence`, `Root` or `Disarm`. `Enemy` only |
| `MovementSpeed` | `percent`, `duration_ms` | Movement speed changed by `percent` (not 0, within the speed limits in `modifier_limits`, −70 to 100 today; negative slows) |
| `DamageDone` | `percent`, `duration_ms` | Damage the bearer deals changed by `percent` (not 0, within the damage limits in `modifier_limits`) |
| `DamageTaken` | `percent`, `duration_ms` | Damage the bearer takes changed by `percent` (same limits) |
| `Interrupt` | `lockout_ms` | Interrupts a cast and locks the target out of casting. `Enemy` only |

Amounts are 1–4,000,000 (a periodic effect's total too); health and amounts are 32-bit and the math saturates, so the cap keeps every sum far from overflow ([ADR 0094](decisions/0094-health-at-scale.md)). Write them against the 30,000 reference pool: 7,500 is a quarter of a fighter's health. `Absorb`, `GenerateResource` and `Summon` below are proposals the loader rejects until their slices (1.4, 1.9, 1.10).

### 4.1 Basic Effects

| Type | Fields | Description |
|---|---|---|
| `Damage` | `amount` | Deals damage to a target |
| `Heal` | `amount` | Restores health up to maximum HP |
| `Absorb` | `amount`, `duration_ms` | Applies a temporary damage shield |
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

**Type:** `GenerateResource`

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

### 4.4 Summoning

**Type:** `Summon`

Fields:

- `unit`: Type of unit to summon.
- `count`: Number of units summoned per successful trigger.
- `per_target_hit`: Whether summoning occurs for each valid target hit.
- `resource`: Additional resource consumed by the summon effect.
- `resource_cost`: Resource cost per summoned unit.
- `max_summons`: Maximum number of units created by one activation.

Example:

```toml
[[abilities.effects]]
type = "Summon"
unit = "Ghoul"
count = 1
per_target_hit = true
resource = "Souls"
resource_cost = 1
max_summons = 3
```

Reaper's Crescent uses this effect.

It summons one Ghoul per valid enemy hit, consuming one Soul per Ghoul, up to three Ghouls per cast.

If there are insufficient Souls, only the number of Ghouls that can be paid for are summoned.

The ability's main resource cost is separate from the summon effect's resource cost.

Summoned units are controlled and validated by the authoritative simulation.

Summon duration, pet AI, and maximum active pet count are not yet defined.

## 5. Conditional Casting

Some abilities have additional requirements before they can be activated.

These requirements are stored in an optional `[abilities.condition]` table.

### 5.1 Target Health Percentage

**Type:** `TargetHealthPercentage`

Fields:

- `above`: Target health percentage threshold.
- `below`: Target health percentage threshold.
- `operator`: How the thresholds are combined.

Example:

```toml
[abilities.condition]
type = "TargetHealthPercentage"
above = 80
below = 20
operator = "OR"
```

Decapitate uses this condition.

It can only be activated when the enemy has:

- More than 80% HP, OR
- Less than 20% HP.

The thresholds are exclusive. Exactly 80% or 20% HP does not satisfy the condition.

The server checks the target's current health percentage before executing the ability.

Additional condition types may be added later.

## 6. Resources

Each class can use one or more resources.

Proposed resource identifiers:

| Resource | Intended Use |
|---|---|
| `Mana` | Spellcasting and healing |
| `Energy` | Fast-paced abilities |
| `Rage` | Warrior-style combat |
| `Pain` | Necromancer abilities |
| `Souls` | Secondary Necromancer resource |
| `Momentum` | Gladiator abilities |
| `Blood` | Bloodbinder abilities |
| `LifeEssence` | Wildkeeper abilities |

These identifiers are provisional and must match the class/resource registry.

### 6.1 Primary and Secondary Resources

An ability has one primary resource cost using:

- `resource`
- `resource_cost`

Certain effects may generate or consume additional resources.

Example:

- Soulwither costs Pain and generates Souls.
- Reaper's Crescent costs Pain and consumes Souls to summon Ghouls.
- Decapitate costs Momentum.

Each resource must have a maximum capacity defined by the gameplay system.

Resource regeneration, decay, and starting values are outside the scope of this document.

## 7. Casting and Validation

Proposed ability execution flow:

1. The client sends an ability ID and target reference or aiming information.
2. The simulation checks that the player knows the ability and can use it with their class/spec.
3. Check whether the caster is alive and allowed to act.
4. Check active casts, GCD, individual cooldown, and available primary resources.
5. Check target type, target existence, range, and line of sight.
6. Check any additional casting conditions.
7. If the ability has a cast time, begin casting and revalidate relevant conditions on completion.
8. On successful activation, spend the primary resource and start the cooldown/GCD.
9. Resolve the ability's effects in their listed order, including any secondary resource costs.
10. Emit combat events for animations, VFX, UI, and combat logs.

Rejected ability requests must not consume resources.

A request blocked by an active cast, the GCD or the ability's own cooldown
that ends within the player's **cast buffer** (at most 400 ms) is held and
runs through this flow on the tick that wait ends; see [ADR 0058](decisions/0058-cast-buffer.md).

The client never decides authoritative damage, healing, CC duration, or resource changes.

### 7.1 Open Casting Decisions

The team still needs to decide:

- ~~Whether cooldowns and GCD start at cast start or completion.~~ Decided for the current kit in [ADR 0048](decisions/0048-server-authoritative-casting-and-resources.md): GCD at start, personal cooldown on completion; a cast that does not complete refunds its GCD.
- ~~When resources are spent and whether interrupted casts receive refunds.~~ Decided for the current kit in [ADR 0048](decisions/0048-server-authoritative-casting-and-resources.md): costs are checked at cast start and charged at completion, so interrupted casts spend nothing.
- ~~Whether range and LoS are rechecked at cast completion.~~ Decided in [ADR 0048](decisions/0048-server-authoritative-casting-and-resources.md): yes.
- How ground-target positions are represented.
- Whether DoTs refresh, stack, or overwrite existing applications.
- How temporary shields stack.
- Whether failed secondary effects affect the rest of an ability.
- How interrupted casts interact with cooldowns.

## 8. Crowd Control and Diminishing Returns

Initial CC categories:

- `Stun`
- `Incapacitate`
- `DisorientFear`
- `Silence`
- `Root`
- `InterruptLockout`

### 8.1 Proposed DR Behavior

Diminishing returns are tracked per target and CC category.

Repeated applications of the same category within its reset window receive progressively shorter durations, eventually resulting in immunity.

After the reset window expires, the category returns to its initial state.

The duration steps and the reset window are data in `combat.toml` (§2.1); the formula reads the steps, and matches apply them from slice 1.1.

Different CC categories maintain independent DR states.

### 8.2 Open DR Decisions

The team must determine:

- Duration reduction percentages.
- DR reset window.
- Whether the window begins on application or effect expiration.
- Whether immune or failed applications advance DR.
- How simultaneous CC applications are ordered.
- Whether InterruptLockout uses DR or a separate mechanic.

Exact values will be determined through playtesting rather than copied directly from another game.

## 9. Data Validation

The loader (`crates/arena-sim/src/data.rs`, implemented) deserializes the files with Serde and rejects unknown fields and unsupported effect types. Every error names its file (cross-file errors name all the class files); structural errors (malformed TOML, unknown or missing fields, unknown kinds, negative counts) give the line and key, and value errors name the class, the ability or resource and the field.

Implemented checks:

- The TOML parses; no unknown fields anywhere; every required field is present.
- Ability ids are non-empty and unique across all class files; `pulse` (the attack input's spell) is among them; there are at most 1024 abilities in all (`MAX_SPELLS`, ADR 0093).
- Target types, effect types, CC categories, damage categories, roles, weapons and gain triggers are known values.
- Counts, amounts and times are not negative (the parser refuses them); health pools, resource maximums, effect amounts and durations, tick intervals, interrupt lockouts and regeneration rates are above zero.
- Times are whole ticks and at most ten minutes; a periodic effect's duration is a whole number of its tick interval.
- `gcd_ms` only with `gcd = "Custom"`, and then above 0 and at most twice the global cooldown; an instant ability off the global cooldown has a cooldown (else it could fire every tick).
- `Self` abilities have range 0, every other ability a range above 0.
- Damage, damage over time, crowd control and interrupts target an `Enemy`; heals do not.
- Percent modifiers are not 0 and lie within `modifier_limits`; an ability lists one to four effects.
- Resources: known names, listed once per class, `start` ≤ `max`, regeneration and decay amounts within `max`.
- Every ability cost names a resource of its class (or `None` with cost 0) and is at most that resource's `max`; an included ability's cost must also name a resource of each class that includes it.
- Kits: a playable class's kit is not empty and contains `pulse` (the attack input); a class with no abilities and no includes says `playable = false`; `includes` follow the rules in §2.2.
- Auto attacks: only melee classes have a weapon; a weapon needs `swing_ms` and `damage`, no weapon takes neither.
- The class id is on the roster and used by one file only, the name, summary (at most 200 characters) and guide are not empty, and the class colour is a swatch in `docs/palette.json`.
- The default class (`test`, played by a seat given no class) has a file and is playable.
- Global rules: GCD 1–10,000 ms, haste step 1–100 % and at most the GCD, modifier limits in range, melee reach above 0, cast buffer at most 255 ticks, crit 100–1000 %, resilience 0–100 %, diminishing-returns steps 0–100 %, never rising and ending at 0, reset window above 0, area caps at least 1.

Still to add with their mechanics: schools, specializations, Cone angles, conditions, `GenerateResource` triggers matched to a DoT, the summon unit registry and `max_summons`, and animation, VFX and icon ids once their registries exist.

### 9.1 Data Version

`CombatData::version()` is an FNV-1a 64 hash over each file's path and bytes (the rules file first, then the class files in a fixed order), printed as 16 hex digits. Any edit, comments included, changes it. `arena-world` logs it as `combat_data` with the `match_id` when a match starts, `arena-headless` prints it, the server sends it in `Welcome.data` (a client with other data refuses the match), and the generated page table carries it as `DATA_VERSION` (ADR 0093).

## 10. Example Ability Interactions

### 10.1 Necromancer — Soulwither

- Applies a Shadow damage-over-time effect.
- Deals damage every 2 seconds for 12 seconds.
- Generates one Soul per tick.
- Souls can be spent on other abilities.

### 10.2 Necromancer — Reaper's Crescent

- Sweeps a spectral scythe in a cone.
- Damages valid enemies hit by the cone.
- Consumes Souls to summon Ghouls.
- Summons one Ghoul per enemy hit, up to three per activation.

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
- Costs Mana.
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
- Cone targeting.
- Conditional casting.

Not yet included:

- Ability charges.
- Healing over time.
- Dispels and cleanses.
- Talent-driven spell modifications.
- Projectile travel time.
- Damage and healing scaling formulas.
- Pet AI and pet commands.
- Spell proc chances.
- Multiple simultaneous casting conditions.

These should be introduced as explicit data fields or effect variants when required.

## 13. Implementation Status

Implemented in slice 0.2 ([ADR 0092](decisions/0092-combat-data-files.md)): the file layout (§2), the global rules (§2.1), the class format (§2.2), the ability fields and effect types marked implemented (§3, §4), the validation in §9 and the data version (§9.1). The rules read every spell number, health, resource, GCD and cast buffer from the data, with the values the code had before; tests in `crates/arena-sim/src/data_tests.rs` check that the shipped files load, and use a frozen fixture (`crates/arena-sim/tests/fixtures/combat-data-0.2/`) for the old values and each kind of bad value, so retuning never breaks them.

Implemented in slice 0.3 ([ADR 0093](decisions/0093-one-spell-list.md)): the data is the one spell list. Spell indices follow the order of the files and their abilities, the wire carries those indices and cooldown lists of any length, `Welcome.data` names the data version, and the page's tables (`web/src/generated/spells.js` and `spells.d.ts`: ids, names, targets, costs, times, ranges and effects) are generated from the data by `crates/arena-sim/tests/spell_tables.rs`, which fails when they are stale. Tooltip numbers are filled from that table into templates (`web/src/domain/abilities/`); the templates move into the data with slice 2.2.

Implemented in slice 0.4 ([ADR 0094](decisions/0094-health-at-scale.md)): 32-bit health and amounts, the class's `health_pool` (30,000 proposed by default, spell amounts scaled to it), and every resource of the class on each fighter (at most 4), each regenerating and decaying by its own rate.

Implemented in slice 0.5 ([ADR 0095](decisions/0095-classes-and-per-player-kits.md)): a file for every class (`playable = false` for the eight without a kit yet), kits shared by reference (`includes`), and per-player classes: each fighter has a class, its resources and health pool, and casts only from its kit; the server gives each seat its class (default `test`).

Implemented in slice 0.6 ([ADR 0096](decisions/0096-spell-aware-combat-events.md)): the optional `vfx` key (`lightning`, Pulse's), which the client reads by the spell each combat event names.

Not yet: the proposed fields and effects this draft lists but the loader rejects. Data is embedded at build time; a development reload between matches is future work.

Before implementing the rest, the team should review:

1. Ability field names and supported effect types.
2. Resource identifiers and class/spec restrictions.
3. Cone targeting and conditional casting.
4. DoT and summon behavior.
5. Casting, cooldown, and DR rules.
