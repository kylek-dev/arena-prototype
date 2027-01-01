# Ability data: renewal, choices, counters and other rules of the class redesign (§4.15)

The rules the redesigned kits are written with ([ADR 0231](../decisions/0231-nine-classes-nine-ways-to-fight.md)). No shipped kit uses them yet; each has a fixture in `assets/data/classes/test_melee.toml` and tests in `crates/arena-sim/src/arena/kit_rules_tests.rs`. Several give a buff kept as a `passive = true` ability of its own, so it has one icon however many things put it on: `ApplyAura` names it, from an ability's own effects, a proc (never damage over time there) or a renewal.

### Renewal

`renew = { within_ms, effects }` on an ability: cast again by the same caster while its aura on the target has at most `within_ms` left, the aura gets its full duration on top of what it had, and the caster gets `effects` (`GainResource`, `ApplyAura`) once a cast. Earlier, the recast only starts the aura over. It extends damage and healing over time, slows and modifiers, never crowd control or a shield. Only the ability's own cast renews: not a proc or another ability putting the aura on. A refused or immune target gives nothing. Not for channels, zones, telegraphs or spreading abilities.

```toml
renew = { within_ms = 3_000, effects = [{ type = "GainResource", resource = "Souls", amount = 1 }] }
effects = [{ type = "DamageOverTime", amount = 1_000, duration_ms = 12_000, tick_interval_ms = 2_000, categories = ["Shadow"] }]
```

### A proc with a choice

`each = [{ ability, … }]` on a `ModifyAbilities` changes each ability it names its own way, in place of `abilities`, `tags` and the changes beside them: `instant`, `amount_percent`, `cost_percent`, `splash` as in §4.11, `no_cooldown` (it neither waits for its cooldown nor starts it) and `no_conditions` (its cast gates need not hold). With `consume = true` the first of them used spends the buff: one aura, one icon. A `Proc` takes `chance_percent` (1–100, default 100; not with `OnExpire`), rolled from the match's seed for each event it answers, before its `cooldown_ms` starts.

```toml
# On the bearer: 15% of Soulwither's pulses give the buff.
{ type = "Proc", on = "OnDamageDealt", abilities = ["soulwither"], chance_percent = 15, effects = [{ type = "ApplyAura", ability = "restless_soul", effect = 0 }] }
# The passive ability restless_soul:
effects = [{ type = "ModifyAbilities", duration_ms = 8_000, consume = true, each = [
  { ability = "pallid_bolt", instant = true, amount_percent = 100 },
  { ability = "reap", cost_percent = -100 },
  { ability = "searbrand", no_cooldown = true, no_conditions = true },
] }]
```

A minimum that is not spent, or a stronger effect above a threshold, is the condition `CasterResource` (§5):

```toml
conditions = [{ type = "CasterResource", resource = "Heat", at_least = 60 }]
```
