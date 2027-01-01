# Ability data: conditions, resources, casting and crowd control (§5–8)

## 5. Conditional Casting

Implemented in slice 1.1 ([ADR 0098](../decisions/0098-diminishing-returns-conditions-and-passives.md)). A condition is a table with a `type`:

| Type | Fields | Holds when |
|---|---|---|
| `TargetHealthAbove` | `percent`, 1–99 | The target's health is above `percent` of its maximum (exactly `percent` does not hold) |
| `TargetHealthBelow` | `percent`, 1–99 | The target's health is below `percent` |
| `TargetHasAura` | `ability`, `own` (default `false`) | The target bears an aura of the ability; with `own = true`, one the caster cast |
| `TargetLacksAura` | `ability`, `own` (default `false`) | It bears none |
| `CasterHasAura` | `ability` | The caster bears an aura of the ability |
| `CasterResource` | `resource` (of the class), `at_least` (default 0), `at_most` (default none; one of them is needed) | The caster holds that much of it. As a cast gate it is a minimum the cast does not spend; in an effect it reads what was held before the cast paid |
| `TargetStunned` | — | The target is stunned |
| `TargetLostControl` | — | The target is stunned, incapacitated or feared |
| `CastTargetHasAura` | `ability` | The unit the cast names bears the caster's own aura of `ability`, whichever unit of the area is struck: Chainsweep burns everyone in front when its target has the brand ([ADR 0231](../decisions/0231-nine-classes-nine-ways-to-fight.md)). Only a `Conditional`'s own condition, on an ability cast at a unit acting as it lands |
| `TargetSlowedOrRooted` | — | The target is rooted or slowed (a negative movement speed aura; a stealth's own slower walk is none). No shipped kit asks it now |
| `CasterStealthed` | — | The caster is stealthed (§4.9): a cast gate for an ability usable only from stealth (refused `InvalidTarget` on the wire otherwise), or a branch |
| `CasterBehind` | — | The caster stands in the target's rear half (its facing's back 180°, the side line in front) as the tick began. Not a cast gate. Dusk Verdict's bonus |
| `CasterSummons` | `unit`, `at_least` (default 0), `at_most` (default none; one of them is needed) | The caster has `at_least` to `at_most` living units of that kind (§4.4); `at_most = 0` is "has none". Not a cast gate |
| `SummonWithin` | `unit`, `within_mm` | One of the caster's living units of that kind stands within `within_mm` of the target, centre to centre (§4.4). Not a cast gate |
| `Any` | `conditions` | One of the listed conditions holds (not empty) |
| `All` | `conditions` | Every one holds (not empty) |

`Any` and `All` nest at most three levels deep, with plain conditions at the fourth; every ability they name must exist and leave an aura. They read the fighters' real auras and health.

**Cast gates**: an ability's `conditions` must all hold when the cast starts and when it completes, or the cast is refused (`InvalidTarget` on the wire). The Gladiator's Decapitate shape, usable above 80% or below 20% health:

```toml
conditions = [{ type = "Any", conditions = [{ type = "TargetHealthAbove", percent = 80 }, { type = "TargetHealthBelow", percent = 20 }] }]
```

**Per-branch effects** (§4 `Conditional`) resolve when the spell lands, against the state before that tick's combat:

```toml
[[abilities.effects]]
type = "Conditional"
condition = { type = "TargetHealthAbove", percent = 80 }
then = [{ type = "Damage", amount = 4_800, categories = ["Shadow"] }]
else = [{ type = "Damage", amount = 6_600, categories = ["Shadow"] }]
```

The test class's `test_verdict`, `test_mercy` and `test_tend` are fixtures of these shapes, not kit design.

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

Starting values, regeneration and decay are in the class file (§2.2); gains, finishers, health costs, thresholds and rate modifiers in §2.2, §3 and §4 ([ADR 0108](../decisions/0108-resource-systems.md)). A fresh fighter (each round) starts at `start`, inside every decay's wait.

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
runs through this flow on the tick that wait ends; see [ADR 0058](../decisions/0058-cast-buffer.md).

The client never decides authoritative damage, healing, CC duration, or resource changes.

### 7.1 Open Casting Decisions

The team still needs to decide:

- ~~Whether cooldowns and GCD start at cast start or completion.~~ Decided for the current kit in [ADR 0048](../decisions/0048-server-authoritative-casting-and-resources.md): GCD at start, personal cooldown on completion; a cast that does not complete refunds its GCD.
- ~~When resources are spent and whether interrupted casts receive refunds.~~ Decided for the current kit in [ADR 0048](../decisions/0048-server-authoritative-casting-and-resources.md): costs are checked at cast start and charged at completion, so interrupted casts spend nothing.
- ~~Whether range and LoS are rechecked at cast completion.~~ Decided in [ADR 0048](../decisions/0048-server-authoritative-casting-and-resources.md): yes.
- ~~How ground-target positions are represented.~~ Decided in [ADR 0101](../decisions/0101-ground-point-targeting.md): whole millimetres on the flat floor (`x`, `z`), validated for range, open floor and line of sight at the start and the end of a cast.
- Whether DoTs refresh, stack, or overwrite existing applications.
- How temporary shields stack.
- Whether failed secondary effects affect the rest of an ability.
- How interrupted casts interact with cooldowns.

## 8. Crowd Control and Diminishing Returns

Crowd controls: `Stun`, `Incapacitate`, `Fear`, `Silence`, `Root`, `Disarm`. Interrupt lockouts are a separate mechanic with no diminishing returns.

### 8.1 DR Behavior

Implemented in slice 1.1 ([ADR 0098](../decisions/0098-diminishing-returns-conditions-and-passives.md)):

- Diminishing returns are tracked **per target and DR kind**: `Stun`, `Incapacitate`, `Fear`, `Silence`, `Root`, `Disarm` and `Displacement` (an enemy's knockbacks, pulls, teleports and swaps, applied since slice 1.7, §4.8). `diminishing_returns.kinds` in `combat.toml` maps each control to its kind (one kind each today); kinds are independent, and each unit an area effect hits keeps its own state.
- The `n`th application of a kind within the window lasts `steps_percent[n]` of its full duration (`[100, 50, 0]`: full, half, then immune).
- The window is `reset_window_ms` (20 s) from the **last application that landed**; then the kind starts over.
- `diminishing_returns.displacement` (`steps_percent`, `reset_window_ms`) may give being moved steps and a window of its own ([ADR 0231](../decisions/0231-nine-classes-nine-ways-to-fight.md)). It is left out today, so `Displacement` follows the steps above.
- A caster refreshing its own control at a diminished duration keeps the longer of what is left and the new duration; the refresh still counts.
- An immune application applies nothing, does not count and does not extend the window; the rules send `ControlResisted` (reason `Diminished`).
- Applications landing on the same tick count in the rules' order (completed timed casts, then new casts, each by actor index), never in command arrival order.
- Death clears a fighter's diminishing returns. The state is part of the state hash and the snapshot (protocol 20).

### 8.2 Control Behaviour

Implemented in slice 1.15 ([ADR 0118](../decisions/0118-control-behaviour-and-aura-rules.md), proposed; the rule decided by the user 2026-12-12): a control's **category** decides its diminishing returns and what it stops (stun, incapacitate and fear: acting, walking and turning; silence: spells; root: walking; disarm: weapon blows). How it **behaves** is separate: each category's default in `combat.toml` (`[controls.<category>]`), which an `ApplyCC` may override field by field.

- `motion`: `Still` (stands; a stun, incapacitate or fear may hold still, a root always does), `Flee` (a stun, incapacitate or fear runs from `flee_from`), `Free` (silence and disarm only). A fleeing unit held still by another control stands. `flee_from = "Companion"` (an ability with a `relay`) runs from the companion it resolves through while that one stands, else from the caster (Bristling Howl's hound); the default `Caster` runs from the caster, also after it falls (from where it fell).
- `breaks`: `Never`; `AnyDamage` (every blow that strikes, a shield taking it or not, damage over time included unless the category has a `periodic_percent`, below); `Threshold { percent, grace_ms }`: blows struck after the first `grace_ms` from the landing are counted (shields taking them or not, damage over time included, from anyone), and it breaks when the count reaches `percent` of the bearer's maximum health. `AuraRemoved` reason `Broken` and `ControlBroken`, crediting the first unit whose blow struck that tick. While counting, the aura's `amount` holds the count (in its grace, the grace's end, marked with the top bit).
- `periodic_percent` (on the category, default 0; the user's decision 2026-12-21, rules 61): damage over time breaks the control only once it has struck that share of the bearer's maximum health. With `AnyDamage` a direct blow still breaks it at once and the aura's `amount` counts the pulses; with a `Threshold` a pulse counts `percent / periodic_percent` times over toward the threshold. Shipped: incapacitate 5, fear 5, root 8.
- `immune`: what the held unit is immune to while held, as an `Immunity`'s `to` (`Damage`, `Harmful`, `Control`, `RootsAndSlows`, `Displacement`), `category`, `untargetable` and `pause_periodic`; its caster is an enemy too, so an untargetable hold cannot be reached by its caster either.
- `cure_own_periodic`: landing takes the caster's own strains off the unit (each of its damage over time there, with the rest of that spell's auras; `AuraRemoved` reason `Dispelled`), so they do not break the control (Slumber Phial); others' still do.
- Swings pause on (ADR 0099) and pets leave alone (ADR 0110) a unit under a control that takes control away and that damage may break: an incapacitate and a fear by default, not a stun, a root or an unbreakable hold (decided by the user, 2026-12-13).
- A strain (§4.13) passes by a unit under its caster's control that any damage breaks.

```toml
# A fear-category hold: still, immune, never broken (it counts as Fear)
{ type = "ApplyCC", category = "Fear", duration_ms = 4_000, motion = "Still", breaks = { type = "Never" }, immune = { to = ["Damage", "Harmful"], untargetable = true } }
# Dread Visitation: the Fear default (15% after 0.5 s)
{ type = "ApplyCC", category = "Fear", duration_ms = 6_000 }
# Bristling Howl (relayed through the hound)
{ type = "ApplyCC", category = "Fear", duration_ms = 3_000, flee_from = "Companion" }
# Pinned Shadows, Resin Bloom
{ type = "ApplyCC", category = "Root", duration_ms = 3_000, breaks = { type = "Never" } }
# Slumber Phial (Bloodless Swoon adds `one_target = true` on the ability)
{ type = "ApplyCC", category = "Incapacitate", duration_ms = 7_000, cure_own_periodic = true }
# Fume Flask's zone rule
{ when = "Tick", effects = [{ type = "Damage", amount = 450, categories = ["Poison"] }, { type = "ApplyAura", ability = "toxic_dart", effect = 1 }] }
```

### 8.2 Open DR Decisions

Proposed defaults for the user to tune: the steps and window, the window counting from the last landing rather than from expiry, and one DR kind per control.

Exact values will be determined through playtesting rather than copied directly from another game.
