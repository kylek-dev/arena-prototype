# Ability data: class files (§2.2)

### 2.2 Class Files: `classes/<class>.toml`

| Key | Type | Meaning |
|---|---|---|
| `id` | string | A roster id: `gladiator`, `nightblade`, `sunwarden`, `necromancer`, `plaguedoctor`, `riftcaller`, `wildkeeper`, `bloodbinder`, `tidesinger`, `test` or `test_melee` |
| `name` | string | Display name |
| `role` | `melee`, `caster` or `healer` | The class's one role (ADR 0091) |
| `colour` | string | Class colour: a swatch id in `docs/palette.json` (the roster in `docs/classes/TEMPLATE.md`) |
| `emblem` | string, optional | The class emblem's painted icon ([ADR 0120](../decisions/0120-icon-ids-and-the-icon-pipeline.md), amended in Phase 3 step d), in the `icon_id` form (§3) and unique among every icon of the data; prepared like an ability's icon into `assets/icons/spells/<emblem>-{128,256}.webp`. The class picker and the class guide show it beside the class's name once prepared, the name alone until then. A class gets it with its icons (step d of its kit) |
| `health_pool` | integer, 1–4,000,000 | Health of a fighter of this class, its own pool (pools may differ between classes, a balance lever decided 2026-12-12; the values are set in Phase 3a, 30,000 for now). Kit percentages are written against the 30,000 reference pool (`summons.reference_health`); effects sized by a unit's health read its own pool ([ADR 0094](../decisions/0094-health-at-scale.md)) |
| `summary` | string, at most 200 characters | One sentence for the class picker: the first sentence of the Identity section of `docs/classes/<class>.md` ([ADR 0097](../decisions/0097-class-choice.md)) |
| `[guide]` | table | The in-game class guide, below ([ADR 0124](../decisions/0124-class-guide.md)) |
| `[[resources]]` | array of tables | The class's resources, below: at most 4, each fighter carries all of them in this order |
| `[auto_attack]` | table | Weapon swings, below |
| `attack` | `{ weapon = true, icon_id? }` or `{ spell = "<id>" }`, optional | What the attack input does ([ADR 0125](../decisions/0125-attack-input-per-class.md), the user's decision 2026-12-13). `weapon = true`: it engages the target with the class's weapon, with no cast, cost or GCD; the swings follow it whenever it is in reach (`[auto_attack]`, below); the class needs `[auto_attack]`. `spell`: it casts that basic spell of the kit, which must target an enemy; a class with a weapon may not name one. Exactly one of the two. A weapon attack may name its painted icon in `icon_id` (the ability `icon_id` form, §3); the action bar shows it once prepared, a symbol until then. Required on a playable class; the default class's must be a spell. A weapon's attack is refused `NoSwings` where auto attacks are off, `Preparation` before the gates open, and as an invalid target at oneself, a friend or a fallen or hidden unit |
| `playable` | boolean, default `true` | Whether a seat may play the class. `false` for a class whose kit is not built yet: it needs no abilities, and the server, headless runner and wire all refuse it ([ADR 0095](../decisions/0095-classes-and-per-player-kits.md)) |
| `fixture` | boolean, default `false` | A test fixture ([ADR 0099](../decisions/0099-melee-auto-attacks.md)): a class a seat may play (it cannot also say `playable = false`, and the default class is never one) that the class picker and bots leave out; the door still seats it when asked by id. Only `test_melee` |
| `includes` | list of class ids, default empty | Classes whose abilities this class's kit shares by reference, before its own: `test_melee` includes `test`. One level only (an included class includes nothing itself); not itself, not twice, only classes with a file |
| `custom_only` | boolean, default `false` | Kept for custom matches (slice 4.1, [ADR 0095](../decisions/0095-classes-and-per-player-kits.md) amendment): a class a seat may play (it cannot also say `playable = false` or `fixture = true`) that only custom lobbies offer; queues, challenges, hub worlds, practice and bots leave it out, and the player default is never one. Only `test` |
| `include_tags` | list of tags, default empty | With `includes`: only the included abilities carrying one of these tags join the kit, and the included classes' passives do not (`test_melee` takes the test class's `shared_kit`, not its test spells). Each tag carried by an included ability, none twice |
| `[[abilities]]` | array of tables | The class's own abilities (§3); a class's **kit** is its included classes' abilities, in `includes` order, then its own |
| `[[passives]]` | array of tables, default empty | Always-on modifiers of the class's kit, below ([ADR 0098](../decisions/0098-diminishing-returns-conditions-and-passives.md)); an included class's passives apply too, first |

Each `[[passives]]` entry has an `id` (unique across all classes), a `name`, an `icon_id` (its painted icon in the ability `icon_id` form, §3, unique among every icon of the data; required on a playable roster class's passives, optional on the test classes'; the class guide lists the passive with it, or a text symbol while it is not prepared, [ADR 0120](../decisions/0120-icon-ids-and-the-icon-pipeline.md) as amended), a `text` (what it does, in plain words without placeholders, shown beside it; presentation only, `passive_texts_match_the_data` holds its numbers to the data; left out by a passive that only bears a passive ability of its own name, such as Brimming, whose tooltip the page shows instead) and one to four `effects`; or, marked `kit_rule = true`, none: a passive whose rule lives on its kit's abilities (the Wildkeeper's Through the Hound, the `relay` of its four single-target heals; an empty list without the flag, or the flag with effects, is refused; rules version 48, [ADR 0098](../decisions/0098-diminishing-returns-conditions-and-passives.md) amended):

| Type | Fields | Description |
|---|---|---|
| `SpellDamage` | `ability`, `percent` | The ability (in the kit) deals `percent` more damage, 1 to `modifier_limits.max_damage_percent` |
| `CategoryDamage` | `category`, `percent` | Damage of that damage category deals `percent` more, same range |
| `CastWhileMoving` | `ability` | The ability (in the kit) can be cast while moving |
| `GlobalCooldown` | `percent` | The kit's global cooldown is `percent` of normal, 50–200, not 100; at most one per kit |
| `HealingDone` | `percent` (default 0), `missing_health` (optional) | The class heals for `percent` more, plus the missing-health bonus (§4.5); `percent` is 0 only with `missing_health` ([ADR 0103](../decisions/0103-shields-and-modifiers.md)) |
| `ResourceGain` | `resource`, `gain` (a gain rule, below) | A gain rule of the class's `resource`, as in its `gains` ([ADR 0108](../decisions/0108-resource-systems.md)): a passive such as Call and Response or Restless Space |
| `Threshold` | `resource`, `at_least`, `ability` | While the class's `resource` is `at_least` (1 to its `max`) or more, the fighter bears the auras of `ability`, a `passive` ability of its kit (§3); below, they come off (`AuraRemoved`, `Expired`). Brimming, White Heat ([ADR 0108](../decisions/0108-resource-systems.md)) |
| `AmbushDamage` | `percent`, 1 to the largest damage modifier | An **ambush** (the instant hostile ability whose use breaks the fighter's stealth, §4.9) deals `percent` more damage, joining its damage-done modifiers; its damage over time holds each pulse raised by `percent` (amended in Nightblade step a: Hollow Rend's wound). Summed over the class's passives. From the Dark ([ADR 0112](../decisions/0112-stealth.md)) |
| `ResourcePower` | `resource`, `every`, `damage_done`, `damage_taken`, `while_aura`, `unless_aura` (the last four optional) | Damage dealt and taken change by that percent for every whole `every` of the resource held (§4.15) |
| `Levels` | `ability` | Puts the counter of `ability`, a `passive` ability of the kit whose one effect is `Levels`, in force (§4.15) |
| `TargetAurasDamage` | `auras` (abilities of the kit, each leaving an aura; not empty, not repeated), `percent` (1 to the largest damage modifier), `category` (optional) | The class deals `percent` more damage (only of `category`, if given) to a unit bearing its own auras of every one of `auras`, pulses of damage over time included; summed with its other damage bonuses. Virulent Load (the PlagueDoctor, [ADR 0098](../decisions/0098-diminishing-returns-conditions-and-passives.md) amended; rules version 44) |
| `AmbushUnparried` | — | No parry takes the fighter's ambushes' weapon blows (the same blow out of stealth is parried as usual). From the Dark, the user's decision 2026-12-14 (rules version 40) |

Damage bonuses that apply to a hit are summed and join the caster's `DamageDone` auras as one modifier, the total clamped to `modifier_limits`; healing bonuses join its `HealingDone` auras the same way.

Each `[[resources]]` entry:

| Key | Type | Meaning |
|---|---|---|
| `id` | string | A resource name (`Mana`, `Energy`, `Rage`, `Toxicity`, `Momentum`, `Dread`, `Blood`, `Suffering`, `LifeEssence`, `Heat`, `Flux`, `Cadence`, `Souls`) |
| `max` | integer, 1–4,000,000 | Most the fighter holds (kits keep resources small, 100 or less) |
| `start` | integer ≤ `max` | What a fresh fighter starts with |
| `regen` | `{ amount, every_ms }`, optional | Passive regeneration: `amount` (1–`max`) every `every_ms` |
| `regen_out_of_combat` | `{ amount, every_ms }`, optional | The regeneration that takes the place of `regen` out of combat (`resources.out_of_combat_ms`; [ADR 0191](../decisions/0191-regeneration-in-and-out-of-combat.md)). Default the same |
| `decay` | `{ amount, every_ms, when, after_ms }`, optional | Passive decay, applied after regeneration while the fighter lives, at every multiple of `every_ms` of the match clock. `when` (default `Always`) says what it waits for ([ADR 0108](../decisions/0108-resource-systems.md)): `NoGain` (`after_ms` without a gain of the resource), `NoDamageDealt` (`after_ms` without dealing damage to an enemy), `NoBlowDealt` (the same for swings and spells' direct hits alone: pulses of damage over time do not hold it up; the Sunwarden's Heat), `NoSpellCompleted` (`after_ms` without completing a spell) or `OutOfCombat` (`resources.out_of_combat_ms` without dealing or taking damage; no `after_ms`). `after_ms` is whole ticks, at most 60,000, and not with `Always` and `OutOfCombat`. A round starts inside every wait. A `ResourceRates` aura may pause it |
| `gains` | list of gain rules, default none | What grants the resource: each a rule below. `ResourceGain` passives add more |

A **gain rule** ([ADR 0108](../decisions/0108-resource-systems.md)) is `{ trigger, amount, ... }`: each time the trigger fires in a tick, the fighter whose class holds the rule gains `amount` (1 to the resource's `max`), after the tick's damage, healing, auras, removals and moves, scaled by its `ResourceRates` auras. "Enemy" and "ally" are the fighter's; a fighter down as the tick began gains nothing. Triggers:

| Trigger | Fires for each |
|---|---|
| `OnSwing` | Weapon swing of the fighter that lands, is parried or meets an immunity (a class with a weapon; ADR 0099) |
| `OnHit` | Enemy one of its spells strikes (once per spell and enemy each tick, shields or not): an area's "per enemy hit". A part a link moved to another unit is no hit of its own (§4.10); so for `OnSwingTaken` and `OnPetHit` |
| `OnSwingTaken` | Enemy weapon swing that strikes the fighter (not one it parries or an immunity meets) |
| `OnWeaponBlowDealt`, `OnWeaponBlowTaken` | Weapon blow it deals to, or takes from, an enemy: a `weapon` effect that struck, once per spell and unit a tick. Swings are `OnSwing`'s and `OnSwingTaken`'s, never these; a parried blow is none even when the same spell's hit of another school lands |
| `OnParry` | Blow it parried |
| `OnControlLanded` | Crowd control it landed on an enemy (`ControlApplied`) |
| `OnInterrupt` | Enemy cast it interrupted |
| `OnDamageTaken` | Blow from an enemy; with `every_percent`, `amount` per full `every_percent` of its maximum health those blows took |
| `OnAllyDamagedNearby` | Full `every_percent` of an ally's maximum health that enemies took while the ally stood within `range_mm` (required) |
| `OnHealthLost` | Full `every_percent` (required) of its maximum health it lost for any reason, health costs and health swaps included (Blood); `caps = [{ ability, max }]` (each an ability the rule counts, once, `max` 1 to the resource's maximum) caps what health lost to that ability grants in one tick (Exchanged Hearts' 30, [ADR 0113](../decisions/0113-links-and-bonds.md)) |
| `OnBearing` | Every `every_ms` an enemy bears the fighter's aura of one of `abilities` (both needed), each enemy by its own clock (§4.15) |
| `OnDotTick`, `OnHealTick`, `OnZoneTick` | Pulse of its damage over time on an enemy, of its heal over time that healed, or of its zone that hit; on `OnDotTick` and `OnHealTick`, `every_pulse` (2 or more) keeps every n-th pulse of the aura (an aura extended past its duration has no pulse count and is skipped) |
| `OnDispel` | Aura its dispel took |
| `OnUnitMoved` | Enemy its spell moved (`Displaced`) |
| `OnSpellCompleted` | Spell it completed (an instant, or a timed cast's end) |
| `OnBeat` | Spell it completed **on the beat** (Call and Response): an on-GCD spell with a school, completing within `window_ms` (required, at most 60,000; exactly `window_ms` later counts) of the completion of its last on-GCD spell of another school. Off-GCD spells neither trigger nor reset the beat; an interrupt breaks it |
| `OnAmbush` | Ambush it made (§4.9): the instant hostile ability whose use broke its stealth ([ADR 0112](../decisions/0112-stealth.md)) |
| `OnSpellFromBehind` | Spell it used at an enemy target from that target's rear half (its facing's back 180°, the side line in front) as the tick began: an instant as it is used, a timed cast as it completes; a finisher's gain lands after its spend, so it refunds ([ADR 0112](../decisions/0112-stealth.md)) |

Optional fields: `abilities` (only events of these spells of the kit count; health lost counts only those spells' blows and health costs), `max_per_cast` (the most one spell's events grant in one tick, on `OnHit`, `OnControlLanded`, `OnInterrupt`, `OnUnitMoved`, `OnDispel`, `OnZoneTick`), `while_aura` (only while the fighter bears that ability's aura: Grit, Slagskin), `unless_aura` (only while it bears none; with a `while_aura` rule on the same trigger it expresses an override: Soulwither's every second pulse, every pulse under Gravetide). Counts of health shares lie on a grid of whole shares, so many small losses add up as one large one would. `OnStrainJump` (slice 1.13c, [ADR 0116](../decisions/0116-spreading-and-consuming-damage-over-time.md)) counts each jump of one of the fighter's spreading strains to a new host; `abilities` names the strains that count.

`[auto_attack]`: `weapon = "none"` for casters and healers; melee classes use `"one_handed"` or `"two_handed"` with `swing_ms` and `damage`. Played from slice 1.2 ([ADR 0099](../decisions/0099-melee-auto-attacks.md)): the attack input, or a hostile cast at the selected enemy, turns a player's auto attack on at it. It goes with the selection to another enemy and ends with nobody (or no enemy) selected, until the next attack or cast (ADR 0099 amended 2026-12-18). It swings at that enemy while it is alive, within `melee_reach_mm` and in sight, and at nobody else, in matches and the hub alike. A swing never hits a unit under a control that takes control away and that damage may break (an incapacitate or a fear by default; not a stun or a root, decided 2026-12-13, ADR 0118), whoever cast it (the user's decision, 2026-12-12): the swings pause until it ends; a spell may break it on purpose, and casting such a control at the enemy turns the auto attack off. A swing comes once every `swing_ms` (in whole ticks) and deals `damage` changed by the attacker's damage-done and the target's damage-taken auras, then by a critical strike and the target's defense (stat points, ADR 0168; no passives, never missing, no cleave), each swing granting the class's `OnSwing` resources. The timer starts ready (the first swing lands the tick an enemy is in reach), restarts on each swing and counts down every tick, in reach or not. Swings stop while the fighter casts a timed spell, is disarmed or has lost control (stunned, incapacitated or feared); a silence, root, interrupt lockout or moving does not stop them. They are a `Hit` with source `AutoAttack`, never land on a unit under such a control (they keep hitting rooted and stunned units), and can kill.

`[guide]`: the in-game class guide ([ADR 0124](../decisions/0124-class-guide.md)), shortened for the screen from the class file in `docs/classes/` (its Identity, Resource, Gameplay loop and Strengths, weaknesses and counterplay sections), never new design. The guide window shows it under the class's name in its class colour, then every ability of the kit with its icon and tooltip (§3.3) filled at the class's pool.

| Key | Type | Meaning |
|---|---|---|
| `role` | string, at most 240 characters | Its role: where it fights and what it is best at |
| `resource` | string, at most 240 characters | Its resources: how each is gained and spent, and whether it decays |
| `opener`, `burst`, `defensive`, `reset` | strings, at most 240 characters each | How to play (the class file's Gameplay loop): the opener, the burst window, the defensive trade and the reset |
| `strengths`, `weaknesses`, `counterplay` | lists of at most 4 strings of at most 100 characters | What it is strong against, weak against, and how to beat it |
| `checked` | boolean, default `false` | The text was checked against the abilities in this file (Phase 3 step f); until then the window says it describes the planned kit. Only a playable class may say `true` |

Every part is required on a playable class (empty parts are allowed on a class with `playable = false`, which Phase 3a fills; the nine roster classes have theirs already). Test classes carry a short guide of their own, `checked = true`.

Example:

```toml
id = "plaguedoctor"
name = "PlagueDoctor"
role = "caster"
colour = "ochre-1"
health_pool = 100
attack = { spell = "pulse" }
summary = "A masked physician who carries the sickness instead of curing it."

[guide]
role = "Long-range pressure caster: ..."
resource = "Mana (0–100) starts full and pays for ..."
opener = "From 30 m, Toxic Dart the nearest enemy ..."
burst = "Slumber Phial the healer, ..."
defensive = "Mithridate against a major burst, ..."
reset = "Kite behind a pillar ..."
strengths = ["Teams that stack, where strains jump freely"]
weaknesses = ["Spread-out teams with a fast cleanser"]
counterplay = ["Interrupt Caustic Rupture"]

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
