# Ability data: shields, modifiers, immunity, parry and dispels (§4.5–4.7)

### 4.5 Shields and Modifiers

Implemented in slice 1.4 ([ADR 0103](../decisions/0103-shields-and-modifiers.md)).

**The pipeline.** Damage: base (with its count scale) → the dealer's damage done (its auras whose filter passes, plus passives; summed, clamped) → the taker's damage taken (filtered, summed, clamped) → the dealer's Ruin ([ADR 0165](../decisions/0165-ruin.md)) → crit (the dealer's stat points, and the global chance when enabled) and resilience when enabled → the taker's defense ([ADR 0168](../decisions/0168-stat-points.md); a part a link moves meets its receiver's defense, not the struck unit's) → shields → health. Healing: base → the healer's healing done (auras with their missing-health bonuses, plus passives; summed, clamped) → the target's healing taken (every increase and every reduction summed, like damage taken, then clamped: they all stack, the user's decision 2026-12-12) → health. Modifiers read the state before the tick's damage.

**Shields.** A `Shield` holds `amount`, plus its `scale` if any: `{ type = "CasterMaxHealth", percent }`, `TargetMaxHealth`, `CasterMissingHealth` (percent 1–100) or `{ type = "PerSummon", percent_per, max_percent }` (`percent_per` of the caster's maximum health per summon the cast consumed, at most `max_percent`; §4.4). A recast of the caster's own shield starts it over (`stack = "Replace"`, the default) or adds to what is left (`stack = "Add"`), its time starting over and the shield moving to the end of the list; `max_percent` (1–1000) caps that one shield in percent of the bearer's maximum health. Sun Tithe, adding up to 20%: `stack = "Add", max_percent = 20`. Shields together stack additively up to `shields.max_absorb_percent` of the bearer's maximum health; one landing past it holds only the room left and, with none, does not land. Blows drain them in `shields.consume_order`, each drained part reported as `Absorbed` before the blow's `Hit`, whose damage is what reached health. A shield drained to nothing ends `Broken` and fires `on_depleted`; one stripped by a `Purge` (§4.7; `RemoveShields` until slice 1.6) ends `Dispelled` and fires `on_removed`, one a `BreakShields` takes ends `Broken` and fires `on_removed`; expiry fires nothing. A shield drained or stripped in the tick its bearer falls fires nothing. A trigger is `{ to = "Caster" | "Bearer", effects = [...] }` with helpful effects, or `GainResource` (to the `Caster` only):

```toml
[[abilities.effects]]
type = "Shield"
amount = 3_000
duration_ms = 8_000
on_depleted = { to = "Caster", effects = [{ type = "GainResource", resource = "Energy", amount = 10 }] }
on_removed = { to = "Bearer", effects = [{ type = "MovementSpeed", percent = 30, duration_ms = 3_000 }] }
```

A shield's trigger effects follow it among the spell's leaves (§4), `on_depleted` first.

**Missing-health bonus.** `missing_health = { every_percent, percent, max_percent }` (on `HealingDone` auras and passives) adds `percent` for each whole `every_percent` of the healer's health missing, at most `max_percent`. Bled Thin, +1% per 4% missing up to +20%:

```toml
effects = [{ type = "HealingDone", duration_ms = 10_000, missing_health = { every_percent = 4, percent = 1, max_percent = 20 } }]
```

**Filters.** `category` limits a `DamageDone` or `DamageTaken` to one damage category (`Pet` is a summon's claws when its unit says so, §4.4). `except_caster = true` leaves out blows to (done) or from (taken) the aura's caster: Champion's Challenge, "deals 30% less damage to everyone but you", is `{ type = "DamageDone", percent = -30, duration_ms = 6_000, except_caster = true }`. `except_ability = "<id>"` (a `DamageDone` only, naming an ability some class file defines) leaves out that ability's direct blows: Seamrend's `{ type = "DamageDone", percent = 20, duration_ms = 12_000, category = "Arcane", except_ability = "fold_shut" }`. Damage-done and damage-taken changes from different auras add up before the limits apply (Bent Haven 20%, Warp Mantle 30% and Crossing Seam 25% less: 75% less, from two Riftcallers).

### 4.6 Immunity, Removal and Parry

Implemented in slice 1.5 ([ADR 0104](../decisions/0104-immunity-break-free-and-parry.md)).

**Immunity.** An `Immunity` is a buff aura for `duration_ms` whose rules join those of every other immunity on the bearer. `to` lists what it is immune to: `Damage` (every blow, pulse and swing deals nothing), `Harmful` (every new harmful effect from an enemy: its debuffs, crowd control and slows included, its interrupts and shield strips, and its refreshes), `Control` (every crowd control), `RootsAndSlows` (roots and slows) and, since slice 1.7, `Displacement` (an enemy's knockbacks, pulls, teleports and swaps, §4.8; `Harmful` and `Control` refuse those too), and `InterruptsAndSilences` (an enemy's interrupts, so no lockout either, and silences; stuns, fears and blows land and can still end a cast: the Necromancer's Sealed Phylactery, ADR 0231); `category` makes blows of that one damage category deal nothing (not with `Damage`). A refused blow sends `Immune` instead of a `Hit` (so no shield drains and no incapacitate breaks); refused crowd control sends `ControlResisted` with reason `Immune` and counts no diminishing returns; another refused effect sends `Immune`. Effects already on the bearer keep running; buffs and the bearer's own effects always land. An immunity needs `to`, a `category` or `untargetable`. Its other rules:

- `untargetable`: enemies cannot cast at the bearer (`Untargetable`, a timed cast at it ends), their areas never pick it (it takes no place under the cap; an immune unit does, and takes nothing), and a zone it is in keeps its presence and slot but no rule reaches it until it is targetable again (no `Leave`, and no `Enter` after), their swings pass it by and their weapons' engagement with it drops. Allies still target it.
- `cannot_cast`: the bearer cannot cast (`CannotAct`) or swing. `cannot_move`: it cannot walk or jump.
- `pause_periodic`: damage over time on the bearer neither pulses nor runs down while it lasts.
- `cancel_on_recast` (a `Self` ability without an area): casting the ability again while its caster holds its immunity ends every aura that spell left on it (`AuraRemoved` with reason `Cancelled`), whatever else stops casts, with no cooldown or cost.
- `ends_on_hostile`: a hostile cast (one at an enemy, or whose area reaches enemies) ends the immunity with the spell's other auras (`Cancelled`); the bearer's weapon does not swing meanwhile.

Every check reads the state as the tick's combat began: an immunity landing this tick protects from the next. Become the Dark:

```toml
effects = [
  { type = "Immunity", duration_ms = 4_000, to = ["Damage", "Harmful"], ends_on_hostile = true },
  { type = "MovementSpeed", percent = 30, duration_ms = 4_000 },
]
```

**Removal.** `RemoveControls { controls, slows }` and `RemovePeriodicDamage { category }` act after the tick's auras land, so a control landing in the same tick goes too; each aura taken sends `AuraRemoved` (`Dispelled`) and `Dispelled`. Break Free is `{ type = "RemoveControls", controls = ["Stun", "Incapacitate", "Fear"] }` with `usable_while` the same three, `Silence` and `Lockout`; Unchained is `RemoveControls { controls = ["Root"], slows = true }` and `Immunity { to = ["RootsAndSlows"] }`; Mithridate `RemovePeriodicDamage {}` (every damage over time, bleeds included, as its kit text says: a removal, not a dispel, so the Bleed rule does not apply; user decision 2026-12-12, ADR 0105) and `Immunity { category = "Poison" }`. `category` narrows a removal to one category's damage over time for a kit that names one.

**Parry.** A `Parry` aura makes enemy weapon blows (abilities with `weapon = true` and swings) from within `arc_degrees` of the bearer's facing deal nothing (`Parried`); other damage lands. `arc_degrees = 180` is the front half, its side line included. Immunity is judged first, then the parry, then shields.

### 4.7 Dispels

Implemented in slice 1.6 ([ADR 0105](../decisions/0105-dispels.md)); the kit rules are in `docs/classes/TEMPLATE.md` ("Dispels").

**Dispel types.** Every aura has one: `Magic`, `Poison`, `Curse`, `Bleed`, or `None` when nothing may take it. The ability names it (`dispel`) for all its auras, and an effect that leaves an aura may name its own (`dispel = "None"` on a healing reduction in a Bleed ability). A debuff may be any of the five, a buff only `Magic` or `None`. The loader refuses:

- a physical or martial ability's type other than `None` or `Bleed`. Physical or martial means `weapon = true`, `Physical` damage (direct or over time) or a `school` marked `physical = true` in `combat.toml` (§3, [ADR 0107](../decisions/0107-spell-schools-and-lockouts.md)), so a martial shout, stance or damage-free stun is recognised by its school. Bleeds are the one physical exception.

A healing reduction (a negative `HealingTaken`) has a type like any other effect (the user's decision, 2026-12-31).

**One spell, one removal.** What one spell of one caster left on a unit is one buff or debuff: a cleanse or purge that takes one of these auras takes the others of the same dispel type too, even those its rule would not match alone. It counts once toward `max`, draws once, sends one `Dispelled` (and an `AuraRemoved` per aura) and fires `on_each` once. Auras of another type or another caster stay, and crowd control stays with `include_control = false`. A transfer moves auras one by one.

**Cleanse** (helpful, on a friend, untargetable friends included). It takes a debuff when its type is not `None` and:

- its type is in `types`, or it is damage over time of one of `categories`, or, with `roots_and_slows`, it is a root or a slow (a negative `MovementSpeed`), whatever its type;
- a bleed only when `types` names `Bleed`: a cleanse of every other type, or of the `Blood` category, leaves bleeds;
- crowd control (stun, incapacitate, fear, silence, root, disarm) follows its type like any debuff, so a Magic stun is cleansed and a physical stun never is; `include_control = false` leaves crowd control (a root still goes to `roots_and_slows`).

It takes at most `max` (all without it). When `max` leaves some of its matches behind it picks which at random (the user's decision, 2026-12-12) from the match's seeded random, the one crits roll from: the same seed, tick, caster, target and spell always take the same auras, on every client and in replays (the spell counts by its data id, not its index, so adding abilities to the data never changes a draw: `RULES_VERSION` 35); when it can take them all it does, newest first. `order = "Newest"` or `"Oldest"` takes them in that order instead (landing order, a refresh keeping its place). It acts after the tick's auras land, so a debuff landing in the same tick goes too. Each removal sends `AuraRemoved` (`Dispelled`) then `Dispelled`, and fires `on_each`: `{ to = "Bearer" | "Caster", effects = [...] }` with a `Heal` (no `scale`) or a `GainResource` (to the `Caster`), once per removal. Clearwater Rinse is `{ type = "Cleanse", types = ["Magic", "Poison", "Curse", "Bleed"], roots_and_slows = true, max = 3, on_each = [...] }`; Purging Salts `categories = ["Poison", "Nature"]` and a second `Cleanse` with `roots_and_slows = true, max = 1`.

**Transfer.** With `transfer_percent` (a `FriendlyNotSelf` ability without an area) the cleanse moves what it takes onto its caster: the aura keeps its spell, effect and original caster (who stays its source), with `transfer_percent` of its remaining time (rounded down; 0 ends it). A move sends the removal events on the friend, then `AuraApplied` (or `AuraRefreshed`, the longer time kept, when the original caster's same aura is already there) on the caster. Nothing moves onto a fallen caster, and an aura the caster's immunity would refuse is not taken. With `include_healing_reduction = true` a transfer takes healing reductions too (picked with the rest, within `max`): whatever their type; without the flag it leaves them. The flag needs `transfer_percent` (decided 2026-12-12). Shoulder the Wound ("non-control effects", healing reduction included): `{ type = "Cleanse", types = ["Magic", "Poison", "Curse", "Bleed"], include_control = false, max = 2, transfer_percent = 50, include_healing_reduction = true }`.

**Purge** (harmful, on an enemy). `types` names the buff types it takes (`Magic`: a buff is `Magic` or `None`). `priority` lists tiers once each: `Shields`, `HealsOverTime`, `Buffs` (every buff). It takes from the first tier until it is empty, then the next, at most `max` in all (every listed one without it); within a tier it cannot take in full it picks at random as a cleanse does (decided with the cleanse rule, 2026-12-12; `order` as for a cleanse). Purges act before the tick's blows, so a stripped shield absorbs nothing; each sends `AuraRemoved` (`Dispelled`) and `Dispelled`, a shield fires its `on_removed`, and `on_each` (to the `Caster` only) fires per removal. An enemy immune to harmful effects refuses it (`Immune`). Every Magic shield, then one other buff at random, is two purges (the fixture's `test_guardbreak`):

```toml
effects = [
  { type = "Purge", types = ["Magic"], priority = ["Shields"] },
  { type = "Purge", types = ["Magic"], priority = ["Buffs"], max = 1 },
  { type = "Damage", amount = 1_800, categories = ["Physical"] },
]
```

**Shield break** (`BreakShields`, harmful, on an enemy; no fields). It takes every absorb shield on the target whatever its dispel type, a `None` shield too: it is not a dispel, so dispel types do not limit it (the user's decision, 2026-12-13). It acts with the purges, in the order queued, before the tick's blows; each shield sends `AuraRemoved` (`Broken`, no `Dispelled`) and fires its `on_removed`. An enemy immune to harmful effects refuses it (`Immune`). `Enemy` only, not in a `Conditional` or a zone rule. Guardbreaker, every absorb shield and then one buff drawn at random (the fixture's `test_shatter`):

```toml
effects = [
  { type = "BreakShields" },
  { type = "Purge", types = ["Magic"], priority = ["Buffs"], max = 1 },
  { type = "Damage", amount = 1_800, categories = ["Physical"] },
]
```

**On the HUD.** Each aura's tooltip names its type ("Magic", "Cannot be dispelled"); an enemy's buff says "Magic, purgeable" when the player's kit has a purge of that type, "Magic" when not, and "Cannot be purged" for `None`. The interface option "Color buffs and debuffs by dispel type" (off by default) edges each debuff in its type's colour, and an enemy's buff the player can purge in Magic's.
