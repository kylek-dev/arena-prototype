# Ability data: tooltip templates (§3.3)

### 3.3 Tooltip Templates

An ability's `tooltip` ([ADR 0121](../decisions/0121-tooltips-from-data.md)) names its numbers with placeholders instead of typing them, and the page (`web/src/domain/abilities/tooltip-template.ts`) fills them from the generated spell table:

```toml
tooltip = "Test spell · {control}. Stun an opponent for {duration}; {breaks}."
```

A placeholder is `{name}` or `{name.N}`: `N` counts the ability's `effects` from 1 and reads that effect alone (`{damage.2}`: the second effect's damage). A bare effect placeholder reads the first effect with the value, or for `damage`, `heal` and `total` the sum of every such effect. The ability's own placeholders take no number.

| Placeholder | Reads | Shows |
|---|---|---|
| `{range}` | `range_mm`, from `min_range_mm` when set | `6 m`, `8–25 m` |
| `{cast}` | `cast_time_ms` (a channel's length), in words like the text's other times | `1.5 seconds` |
| `{cooldown}` | `cooldown_ms` | `6 seconds`, `2 minutes` |
| `{cost}` | `resource_cost` with the resource's name from the data | `10 Mana`, `1,500 Life Essence` |
| `{school}` | `school` | `Alchemy` |
| `{charges}` | `charges` | `2 charges` |
| `{pulses}` | a channel's `pulses` | `5 pulses` |
| `{move}` | a channel's `move_percent` (100 when unset), only on one with `cast_while_moving = true` | `70%` |
| `{radius}` | the area's radius (not a line or chain) | `5 m` |
| `{cap}` | the area's `max_targets` | `3` |
| `{area}` | the area's shape, side and cap | `up to 3 enemies within 5 m of the point` |
| `{above}`, `{below}` | a cast gate's `TargetHealthAbove` or `TargetHealthBelow` share (inside `Any` and `All` too) | `80%`, `20%` |
| `{aura_gain}` | a gain rule of the ability's class that its aura turns on (`while_aura` or `from_aura` naming it), with the resource's name | `5 Momentum` |
| `{combat_cooldown}` | `combat_cooldown_ms`, the cooldown after a use in combat | `2 minutes` |
| `{zone}`, `{zone_percent}` | a lasting zone's `duration_ms`, and the percentage (without its sign) of the first effect of its rules that has one | `6 seconds`, `25%` |
| `{damage}` | a `Damage` effect's amount | `7,500` |
| `{category}` | a damage effect's categories (direct or over time, a `Conditional`'s branches included) | `Shadow`, `Physical and Shadow` |
| `{heal}` | a `Heal` effect's amount | `9,000` |
| `{absorb}` | a `Shield`'s amount: a share of the caster's maximum health at the reader's class's pool, a share of the target's as a percentage | `9,000`, `10% of the target's maximum health` |
| `{total}`, `{per_tick}`, `{each}` | an over-time effect's total (a bare `{total}` is refused when the ability has both damage and healing over time), each pulse and its pace | `9,000`, `1,500`, `each second` |
| `{duration}` | an effect's time (a lasting effect's before a move's) | `4 seconds` |
| `{percent}` | a modifier's or a consume's percentage, or a `Stealth`'s `speed_percent`, without its sign | `50%` |
| `{control}` | an `ApplyCC`'s kind | `stun` |
| `{dr}` | its diminishing returns kind from `combat.toml` (`Displacement` for a knockback or pull) | `Incapacitate` |
| `{breaks}` | when damage breaks the control (§8.2) | `after the first 0.5 s, damage worth 15% of maximum health breaks it` |
| `{lockout}` | an `Interrupt`'s lockout | `2 seconds` |
| `{distance}` | a knockback's, pull's, leap's, dash's or teleport's distance | `8 m` |
| `{dispel}` | an aura's dispel type: its effect's own, else the ability's (§4.7) | `Magic`, `undispellable` |
| `{gain}` | a `GainResource`'s amount, or the one a `Proc` grants, with the resource's name | `15 Momentum` |
| `{rate}` | a `ResourceRates`' `gain_percent` (not one changing only regeneration), without its sign | `100%` |
| `{purge}` | a `Purge`'s count, types, what it takes (its `priority` tiers, in order) and its `order` | `1 Magic buff at random`, `2 Magic shields or buffs, in that order, newest first` |
| `{then}`, `{else}` | a `Conditional`'s amount when its condition holds, and otherwise: its branch's damage, else its healing, else its `GainResource` with the resource's name, else its `ApplyCC`'s time, else its `Shield` | `5,400`, `4,200`, `40 Dread`, `3 seconds` |
| `{per_spent}` | a finisher's (`spend_all`) growth per point spent on a `Damage`, `Heal` or `DamageOverTime` (all its pulses), with the resource's name | `60 per Dread spent` |
| `{refund}` | a finisher's refund (`spend_all.refund`) | `1 Energy per 4 Dread spent` |
| `{steps}` | a finisher's `ApplyCC` `per_spent_steps`: each step's whole duration and the points it needs | `4 seconds at 70 Dread and 5 seconds at 100 Dread` |
| `{regen}` | a `ResourceRates`' `regen_percent` (not one changing only gains), without its sign | `50%` |
| `{offset}` | a `Teleport`'s or `TeleportTarget`'s `offset_mm` | `1.5 m` |
| `{redirect}` | a `Link`'s `redirect` share | `30%` |
| `{detection}`, `{grace}`, `{combat_duration}` | a `Stealth`'s `detection_mm`, `grace_ms` and `combat_duration_ms` | `2.5 m`, `1 second`, `6 seconds` |
| `{lifetime}`, `{mirror}`, `{leash}` | the unit a `Summon` raises (from its class's `[[units]]`): its `lifetime_ms`, its `mirror`'s `percent` and its `leash_mm`; `{leash}` also a `Link`'s `leash.range_mm` | `8 seconds`, `40%`, `25 m` |
| `{share}`, `{reach}`, `{proc_duration}` | a `Proc`'s shield's `Trigger` share of the blow that fired it, the proc's `range_mm` (or a `Link`'s `reach_mm`) and the time of the first lasting effect it lays | `20%`, `12 m`, `8 seconds` |
| `{stack_cap}` | a stacking `Shield`'s `max_percent`, its own or a `Proc`'s | `20% of the bearer's maximum health` |
| `{splash}` | a `ModifyAbilities`' `splash` | `50% of its damage to up to 2 more enemies within 3 m of its target` |
| `{consume}`, `{delay}`, `{cap_raise}` | the ability's `summons.consume` (`all` for `consume_all`), its area's `delay_ms`, and the `add` of its class's unit whose `cap_raised_by` names it | `3`, `0.5 seconds`, `2` |
| `{count}`, `{summon_cost}`, `{least}` | a `Summon`'s `count` (or a `CommandSummons`' `max`), its `cost` (singular for one) and its `min_total` | `2`, `1 Soul`, `2` |
| `{swing}`, `{within}`, `{guard}` | a `CommandSummons`' `swing_percent`; its `within_mm` or a `SummonWithin` condition's; a `Guard` order's unit's `guard.percent` | `50%`, `5 m`, `40%` |
| `{anchor_life}`, `{anchor_cap}`, `{anchor_within}` | the lifetime and cap of the anchor kind the ability opens (`OpenAnchor`) or uses (`anchor.kind`), the raised cap on an ability its `cap_raised_by` names, and its `anchor.within_mm` | `15 seconds`, `2`, `20 m` |
| `{cast_gain}`, `{threshold}` | a class resource gain `OnSpellCompleted` or `OnHit` naming the ability, and the resource at which a passive's `Threshold` turns the ability's auras on, with the resource's name | `10 Flux`, `80 Flux` |
| `{zone_damage}`, `{zone_each}`, `{zone_slow}` | a lasting zone's first rule damage, how often its `Tick` rules act, its first rule slow without its sign | `1,200`, `each second`, `40%` |
| `{bonus}`, `{cost_change}`, `{cooldown_to}` | a `ModifyAbilities`' `amount_percent` and `cost_percent` without their signs, and its `cooldown_ms` | `15%`, `50%`, `4 seconds` |
| `{spread}`, `{copy}` | the ability's `spread`: its pulse, reach and host cap; its `copy_max_ms` | `every 3 seconds within 5 m, on at most 3 enemies at once`, `5 seconds` |
| `{per_aura}` | a `Damage`'s count scaling, `scale.per_aura` | `900` |
| `{jump}`, `{cost_cut}` | a `ModifyAbilities`' `spread` change (`every second within 8 m`), and its `cost_percent` without its sign | `every second within 8 m`, `50%` |
| `{proc_percent}` | the percent of the first effect a `Proc` lays that has one, without its sign | `20%` |
| `{health_cost}`, `{zone_heal}` | the ability's `health_cost`, and the amount of the first `Heal` among its zone's rules | `1,800 health`, `750` |
| `{leech}`, `{echo}`, `{leash_time}` | a `Damage`'s `leech_percent`, a `Link`'s `echo_percent` and its `leash.break_ms` | `50%`, `40%`, `3 seconds` |
| `{depleted_gain}`, `{pay_rate}` | the resource gain of a `Shield`'s `on_depleted`, and a `ModifyAbilities`' `pay_health_in` | `10 Blood`, `1 Blood per 1% of health` |
| `{cleanse_max}`, `{transfer}` | a `Cleanse`'s `max` and `transfer_percent` | `2`, `50%` |
| `{zone_control}` | how long the first `ApplyCC` among its zone's rules lasts | `3 seconds` |
| `{zone_linger}`, `{zone_pull}`, `{zone_dispel}` | how long the first slow among its zone's rules lasts once laid, how far the first `Pull` or `Knockback` among them moves a unit, and the ability's `dispel` when its zone lays a lasting effect | `1 second`, `3 m`, `Magic` |
| `{depleted_percent}`, `{depleted_time}` | the percent (without its sign) and the time of the first effect a `Shield`'s `on_depleted` lays that has one | `30%`, `3 seconds` |
| `{cleanse_heal}`, `{cleanse_gain}` | the `Heal` and the resource gain a `Cleanse`'s `on_each` gives for each effect it removes | `900`, `5 Cadence` |
| `{relay}`, `{tick_gain}` | a `Fallback` relay's `range_mm` (how near its companion the target may be), and the class resource gain each pulse of the ability's heal over time gives (an `OnHealTick` gain rule naming it) | `15 m`, `2 Life Essence` |
| `{proc_cooldown}` | a `Proc`'s internal `cooldown_ms` | `6 seconds` |

Times show at most two decimals and whole minutes as minutes; distances one decimal; amounts with a comma between thousands; counts take a plural noun unless 1. Amounts in the data are absolute, written against the reference pool (ADR 0094), and show as written.

The loader refuses a template it cannot fill (§9): an unknown placeholder, a stray brace, a number on an ability placeholder, an effect number past the ability's effects or on an effect without the value, and a bare placeholder no effect (or the ability) has.
