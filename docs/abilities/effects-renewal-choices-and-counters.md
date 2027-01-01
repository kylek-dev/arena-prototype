# Ability data: renewal, choices, counters and other rules of the class redesign (§4.15)

The rules the redesigned kits are written with ([ADR 0231](../decisions/0231-nine-classes-nine-ways-to-fight.md)). No shipped kit uses them yet; each has a fixture in `assets/data/classes/test_melee.toml` and tests in `crates/arena-sim/src/arena/kit_rules_tests.rs`. Several give a buff kept as a `passive = true` ability of its own, so it has one icon however many things put it on: `ApplyAura` names it, from an ability's own effects, a proc (never damage over time there) or a renewal.

### Renewal

`renew = { within_ms, effects }` on an ability: cast again by the same caster while its aura on the target has at most `within_ms` left, the aura gets its full duration on top of what it had, and the caster gets `effects` (`GainResource`, `ApplyAura`) once a cast. Earlier, the recast only starts the aura over. It extends damage and healing over time, slows and modifiers, never crowd control or a shield. Only the ability's own cast renews: not a proc or another ability putting the aura on. A refused or immune target gives nothing. Not for channels, zones, telegraphs or spreading abilities.

```toml
renew = { within_ms = 3_000, effects = [{ type = "GainResource", resource = "Souls", amount = 1 }] }
effects = [{ type = "DamageOverTime", amount = 1_000, duration_ms = 12_000, tick_interval_ms = 2_000, categories = ["Shadow"] }]
```
