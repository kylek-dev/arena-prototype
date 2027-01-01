# Ability data: renewal, choices, counters and other rules of the class redesign (§4.15)

The rules the redesigned kits are written with ([ADR 0231](../decisions/0231-nine-classes-nine-ways-to-fight.md)). The Necromancer's and the Sunwarden's kits are written with them (`assets/data/classes/necromancer.toml`, `sunwarden.toml`); each has a fixture in `assets/data/classes/test_melee.toml` and tests in `crates/arena-sim/src/arena/kit_rules_tests.rs`. Several give a buff kept as a `passive = true` ability of its own, so it has one icon however many things put it on: `ApplyAura` names it, from an ability's own effects, a proc (never damage over time there) or a renewal.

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

### Marks and delayed curses

`Mark { duration_ms }` is a debuff that does nothing by itself. A blow asks for the caster's own (`TargetHasAura` with `own = true`), says what it gains, and uses it up with `ConsumeAura` (its `percent` default 100, only for damage over time). A blow that is parried or refused leaves the mark. Two of the caster's blows landing in the same tick both gain.

```toml
# Searbrand
effects = [{ type = "Damage", amount = 2_800, categories = ["Fire"] }, { type = "Mark", duration_ms = 6_000 }]
# Anvil Blow
effects = [{ type = "Conditional", condition = { type = "TargetHasAura", ability = "searbrand", own = true },
  then = [{ type = "Damage", amount = 2_200, categories = ["Physical"] }, { type = "ConsumeAura", ability = "searbrand" }],
  else = [{ type = "Damage", amount = 1_000, categories = ["Physical"] }] }]
```

With `amount`, `percent` or both (and then `categories`) it is a delayed curse: as its time runs out it deals `amount` plus `percent` of the damage its caster dealt the bearer since it landed, absorbed or not, damage over time included, summons and friends not. It lands like a pulse of damage over time (shields and immunities apply, no critical strike). The caster's and the bearer's modifiers change `amount` only: the share is of damage that already had them, so nothing changes it again, the bearer's defense included. Cast again it starts over. A dispel ends it without damage and gives its caster `on_dispel` (`GainResource`, `ApplyAura`), even one that carries effects onto the dispeller. The sum is the aura's `amount`. In tooltips `{total}` reads `amount` and `{percent}` the share.

```toml
effects = [{ type = "Mark", duration_ms = 8_000, amount = 1_500, percent = 20, categories = ["Shadow"], on_dispel = [{ type = "GainResource", resource = "Souls", amount = 1 }] }]
```

### Values that follow a resource

- **Stance**: `effects = [{ type = "Stance", rest = "boneplate" }]` on a `Self` ability puts a buff without a time on its caster; cast again (for the same cost) it comes off. Give it `no_cancel = true` when leaving it must cost what casting it does. Other rules ask for it: `while_aura`, `unless_aura`, `CasterHasAura`. `rest` (optional) names a passive ability with the same effect: units show its icon while the stance is off, so one of the two always shows.
- **Damage by what is held**: the class passive `ResourcePower { resource, every, damage_done, damage_taken, while_aura, unless_aura }` changes the fighter's damage dealt (spells, pulses and swings) and damage taken from others by that percent for every whole `every` it holds as the tick begins. It adds to the other modifiers before their limits.
- **A burn above a threshold**: `health_percent` on a passive ability's `DamageOverTime` (`amount = 0`, `non_lethal = true`) makes each pulse that percent of the fighter's maximum health; a `Threshold` passive holds it on, and its `unless_aura` switches it off.
- **A floor**: `ResourceRates` takes `min_held`: costs, decay and a finisher's spending leave at least that much (one holding less loses nothing). The cost must still be held, and a finisher still counts all it held.
- **Stronger above a threshold, or a minimum not spent**: `CasterResource`, above.

```toml
[[passives]]
effects = [
  { type = "ResourcePower", resource = "Souls", every = 1, damage_done = 3, while_aura = "coldstare" },
  { type = "ResourcePower", resource = "Souls", every = 1, damage_taken = -3, unless_aura = "coldstare" },
  # Heat above 80 burns; not during Molten Vigil.
  { type = "Threshold", resource = "Heat", at_least = 81, ability = "overheat", unless_aura = "molten_vigil" },
]
# The passive ability overheat:
effects = [{ type = "DamageOverTime", amount = 0, health_percent = 1, duration_ms = 1_000, tick_interval_ms = 1_000, categories = ["Fire"], non_lethal = true }]
# Molten Vigil:
effects = [{ type = "ResourceRates", resource = "Heat", duration_ms = 12_000, min_held = 80 }]
```

### More from the caster's own auras

- **Damage by percent for each**: `scale` takes `percent` in place of `per_aura`: that percent of `amount` for each listed ability whose aura the caster has on the target. `max` is optional.
- **An extra pulse**: `TickAura { ability }` lands one pulse of the caster's damage over time of that ability at once, its time untouched. It is a pulse for gain rules and procs.
- **A gain for each bearer**: the gain trigger `OnBearing` (`every_ms`, `abilities`) grants for every `every_ms` an enemy bears the fighter's aura of one of them. Each enemy has its own clock: a recast does not reset it, a gap stops it, death forgets it.
- **Curses that wait for the caster's fear**: `pause_own_periodic = true` on an `ApplyCC`: while it holds a unit, its caster's own damage over time and delayed curses there neither pulse nor count down. Other casters' go on and may break it.

```toml
effects = [{ type = "Damage", amount = 4_400, categories = ["Shadow"], scale = { percent = 25, auras = ["soulwither", "burden", "knell"] } }]
effects = [{ type = "Damage", amount = 1_000, categories = ["Shadow"] }, { type = "TickAura", ability = "soulwither" }]
gains = [{ trigger = "OnBearing", amount = 1, every_ms = 8_000, abilities = ["soulwither"] }]
effects = [{ type = "ApplyCC", category = "Fear", duration_ms = 6_000, pause_own_periodic = true }]
```

### Counters that grow with play

`Levels` is the only effect of a `passive` ability, put in force by the class passive `Levels { ability }`. Its buff shows while it has any level; nobody can cancel or dispel it, and it ends with its bearer. The tick counts it last: losses, then gains.

- **What a level gives**: `cast_speed_percent`, `damage_done_percent` and `shield_percent` are lists with one number for each level (the whole at that level, not a step). Cast speed shortens casts and the global cooldown as the build's does, but a spell that applies crowd control keeps its cast time. At `max`, `top` changes abilities as `each` does.
- **What raises it** (`gain`): `Kept { abilities, every_ms }`, a level for every `every_ms` in which some enemy always bore one of those auras (a gap starts the time over); `Vented { resource, at_least, abilities }`, a level for each cast of one of them that takes some of the resource (one made free does not count) from `at_least` or more; `Used { abilities }`, one of the `per_level` uses a level takes.
- **What lowers it** (`lose`, each by `levels`): `RanOut { abilities, last }`, such an aura ran out of time on an enemy (`last`: and no other enemy bears one; a dispel or a death costs nothing); `Interrupted`; `Reached { resource, at_least }`, the resource rose to it.
- **`duration_ms`**: all levels go that long after the last gain. Left out, they stay.
- A `splash` may say `bearing = "ability"`: it reaches only enemies with the caster's own aura of it.

```toml
# The Dirge.
effects = [{ type = "Levels", max = 5, cast_speed_percent = [4, 8, 12, 16, 20], top = [{ ability = "pallid_bolt", splash = { radius_mm = 30_000, max_targets = 1, percent = 100, bearing = "soulwither" } }], gain = [{ on = "Kept", abilities = ["soulwither"], every_ms = 12_000 }], lose = [{ on = "RanOut", abilities = ["soulwither"], levels = 1 }, { on = "Interrupted", levels = 1 }] }]
# Tempering.
effects = [{ type = "Levels", max = 5, damage_done_percent = [5, 10, 15, 20, 25], shield_percent = [5, 10, 15, 20, 25], gain = [{ on = "Vented", resource = "Heat", at_least = 81, abilities = ["slagwave"] }], lose = [{ on = "Reached", resource = "Heat", at_least = 100, levels = 2 }] }]
# Stolen Shadow: five cuts a stage, all gone after 20 s without one.
effects = [{ type = "Levels", duration_ms = 20_000, max = 3, per_level = 5, damage_done_percent = [10, 20, 50], gain = [{ on = "Used", abilities = ["twinfang_cut"] }] }]
```

**For the page.** The aura's `amount` in the snapshot is the counter's points (`per_level` a level). The client hands the page its `level` (none below the first) and, where a level takes more than one point, `count`, the points toward the next; the icon shows them in its corner, on every frame. `max` is at most 9, what the corner holds. A delayed curse's `amount` is the damage it has counted, which the page does not show.

### When an ally is in danger

The proc trigger `OnAllyLow` (`below_percent`, `range_mm`) fires for its bearer when an ally that near falls below that share of its health and lives. One already below does not fire it by being struck again or by walking into range. `cooldown_ms` is the proc's own wait; a fall during the wait is not made up for.

```toml
effects = [{ type = "Proc", on = "OnAllyLow", below_percent = 35, range_mm = 20_000, cooldown_ms = 20_000, effects = [{ type = "ApplyAura", ability = "white_heat", effect = 0 }] }]
```

### A slow on running away

`fleeing_degrees` on a slowing `MovementSpeed`: it slows only steps within an arc that wide around the direction straight away from its caster, judged by the server each tick from the step taken (not from where the unit looks) and both places as the tick's moves began. The unit counts as slowed all the same, so what frees from slows takes it off. Summons choosing their own steps ignore it; being moved does too.

```toml
effects = [{ type = "MovementSpeed", percent = -40, duration_ms = 12_000, fleeing_degrees = 120 }]
```

### Hits that other hits add

Two fields of an ability, beside its `effects`:

- **`on_spent = { resource, damage, categories }`** on an `Enemy` ability that leaves an aura: while an enemy bears the caster's aura of it, each point of `resource` the caster's own cast at that enemy pays (a finisher's, all it spent) deals `damage` more. It is one blow of the aura's ability for the whole sum, so it shows under its name. A free cast adds nothing, nor does a cast at someone else, an area or a channel.
- **`zone_share = { zone, percent, max_targets }`** on an `Enemy` ability with `Damage`: cast at an enemy holding a place in the caster's ground zone of `zone`, its damage also reaches the others there at `percent`. Conditions are judged on each. Only damage is shared, never its other effects. `max_targets` is within `area_caps.damage`; the share is not held to area damage's shortest cooldown, since the zone is its limit.

```toml
# Unleash the Starved: the Ghoul is a curse of 6 s that nobody can target.
on_spent = { resource = "Souls", damage = 900, categories = ["Shadow"] }
effects = [{ type = "DamageOverTime", amount = 1_000, duration_ms = 6_000, tick_interval_ms = 1_000, categories = ["Shadow"] }]
# Soul Spike.
zone_share = { zone = "gravemire", percent = 50, max_targets = 3 }
```

### Moved once, then left standing

`diminishing_returns.displacement` in `combat.toml` gives the `Displacement` kind its own steps and window. With the line below, after an enemy has moved a unit no enemy moves it again for 15 s; a refused move does not put that off. A unit's own moves and its allies' are not counted and not stopped. The line stands commented out until the new kits come.

```toml
displacement = { steps_percent = [100, 0], reset_window_ms = 15_000 }
```
