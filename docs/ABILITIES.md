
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

There is one file per class of the roster plus `test` (ADR 0095). `test.toml` holds the four-spell arena kit (Pulse, Rift Bolt, Quell, Mend, tagged `shared_kit`; the PlagueDoctor's until it got its own kit, 2026-12-14) and one effect test spell per kind of effect (ADR 0064); the other eight classes have their header data (health, resources, auto attack) and `playable = false`; each class's kit is written into its file in Phase 3 step a (the Gladiator's first) while it stays `playable = false`, a kit of its own abilities without the shared ones, until its tests and bots exist; it turns playable in step c with its bot priority list in `assets/data/bots/` ([ADR 0126](decisions/0126-data-driven-bot-priorities.md), [BOTS.md](BOTS.md)). The Gladiator, the Nightblade and the Sunwarden are playable since 2026-12-13, the Necromancer, the PlagueDoctor and the Riftcaller since 2026-12-14. `test_melee.toml` is a **test fixture** (`fixture = true`, [ADR 0099](decisions/0099-melee-auto-attacks.md)): it includes the test class's shared kit (`include_tags`), then adds an instant incapacitate of its own (`test_melee_sap`, the last spell of the data, outside the test class's kit) with a one-handed weapon, so tests, `arena-headless --classes` and custom matches can play auto attacks before any melee class has a kit; the class picker and bots never offer it. Every fighter has a class, carries that class's resources and health pool, and casts only from its class's kit; a setup naming no class (tests, the headless runner, `/dev/match`) plays `test`, which keeps them as they were before classes. Since slice 4.1 `test` says `custom_only = true`: custom lobbies offer it, but queues, challenges, the hub, practice and bots do not, and a player who chose nothing plays the Gladiator (`Class::PLAYER_DEFAULT`, proposed; [ADR 0095](decisions/0095-classes-and-per-player-kits.md) amendment).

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
| `melee_reach_mm` | integer > 0 | How close a melee fighter must stand to swing, and the range of every ability whose `range_mm` is `"melee"` (3,000 since the user's decision 2026-12-21; was 5,000) |
| `melee_arc_degrees` | integer 1–180, default 180 | The arc in front of a fighter its melee blows need their enemy in ([ADR 0167](decisions/0167-melee-needs-facing.md)): swings and every `must_face` ability. 180 is its front half, the side line included |
| `backward_percent` | integer 1–100, default 100 | How fast a fighter walks backwards, in percent of the speed it would have ([ADR 0174](decisions/0174-walking-backwards-is-slow.md)); 50 shipped |
| `backward_arc_degrees` | integer 1–180, default 126 | The arc behind a fighter in which a step it chooses counts as backwards: back, and back and to a side |
| `cast_buffer_ms` | integer, whole ticks, at most 255 ticks | Longest cast buffer (spell queue window, ADR 0058) |
| `haste.step_percent`, `haste.step_ms` | integers, 1–100 and 0–`gcd_ms` | Every full `step_percent` of haste removes `step_ms` from the GCD |
| `modifier_limits.min_speed_percent`, `.max_speed_percent` | 0–100 and 100–1000 | Summed slows and quickening clamp walking speed to this range, in percent of normal |
| `modifier_limits.min_damage_percent`, `.max_damage_percent` | −100–0 and 0–1000 | Summed damage-done and damage-taken modifiers clamp to this range |
| `modifier_limits.min_healing_percent`, `.max_healing_percent` | −100–0 and 0–1000 | Healing-done and healing-taken modifiers clamp to this range (−90 and 200 shipped, proposed; [ADR 0103](decisions/0103-shields-and-modifiers.md)) |
| `round.preparation_carry_min_ms` | integer, whole ticks, 0–600,000 | The shortest full duration with which an aura cast in the preparation phase carries into the round (60,000, proposed); untimed auras (bonds, stealth) carry, shields and heals over time and shorter auras end as the gates open (`Expired`; the user's decision 2026-12-13) |
| `round.preparation_ms` | integer, whole ticks, 0–60,000 | The preparation phase before each match round: units behind their start rooms' closed gates, friendly spells only, resets as the round starts (15,000, the user's; 0 for none; [ADR 0119](decisions/0119-preparation-phase.md)) |
| `shields.max_absorb_percent` | integer, 1–1000 | Most all of a unit's shields absorb together, in percent of its maximum health (50, proposed) |
| `shields.consume_order` | `Oldest`, `Newest`, `Smallest` or `SoonestToExpire` | Which shield a blow drains first; ties go to the one that landed first (`Oldest`, proposed) |
| `crit.enabled` | boolean | Whether every fighter strikes critically by the global chance below; `false` as shipped, so only stat points give any (`stats`; [ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md)) |
| `crit.chance_percent` | integer, 0–100 | When enabled, the chance that a direct damage effect or a weapon swing strikes critically, rolled from the match seed; the dealer's stat points add to it |
| `crit.damage_percent` | integer, 100–1000 | A critical strike deals this percentage of the damage |
| `stats.points` | integer, 0–255 | Stat points every player spreads over cast speed, critical strikes, defense and Ruin (30, proposed; [ADR 0168](decisions/0168-stat-points.md)). `[stats]` may be left out: no points then |
| `stats.cast_speed_permille` | integer; times `points` at most 1000 | Cast speed a point gives, in permille (5, so 15% at most, proposed). A timed cast takes `ceil(ticks × 1000 / (1000 + permille))`; the same percentage joins the haste that shortens the global cooldown. A channel keeps its length, a swing its time |
| `stats.crit_permille` | integer; times `points` at most 1000 | Critical strike chance a point gives, in permille (10, so 30% at most, proposed): direct spell damage, weapon swings and direct heals, never pulses or damage to oneself |
| `stats.defense_permille` | integer; times `points` at most 900 | Damage a point takes off every blow and pulse from others, in permille (5, so 15% at most, proposed), before shields |
| `stats.ruin_permille` | integer; times `points` at most 1000 | Damage a point of Ruin adds to every blow and pulse on others, in permille (5, so 15% at most, proposed), after damage modifiers and before the critical strike; never heals ([ADR 0165](decisions/0165-ruin.md)) |
| `stats.default_build` | `{ cast_speed, crit, defense, ruin }` in points, together at most `points` | The build of a player who chose none (10/10/10/0, proposed) |
| `resilience.enabled` | boolean | Whether resilience reduces hits in matches; `false` shipped |
| `resilience.reduction_percent` | integer, 0–100 | Most damage one resilience proc prevents |
| `resilience.proc_chance_percent` | integer, 0–100 | Chance that resilience reduces a hit |
| `diminishing_returns.steps_percent` | list of 0–100, never rising, ending at 0, at most 255 | Duration of the 1st, 2nd, 3rd... application of one DR kind on one target within the window; later applications use the last step |
| `diminishing_returns.reset_window_ms` | integer > 0 | The window resets this long after the last application that landed (20 s, a proposed default for the user to tune) |
| `diminishing_returns.kinds.stun`, `.incapacitate`, `.fear`, `.silence`, `.root`, `.disarm` | DR kind | The DR kind (§8) each crowd control counts toward: `Stun`, `Incapacitate`, `Fear`, `Silence`, `Root` or `Disarm` (not `Displacement`) |
| `controls.stun`, `.incapacitate`, `.fear`, `.silence`, `.root`, `.disarm` | `{ motion, breaks, periodic_percent, immune }` | How each crowd control category behaves unless an ability overrides it (§8.2, [ADR 0118](decisions/0118-control-behaviour-and-aura-rules.md)): `motion` (stun, incapacitate, fear: `Still` or `Flee`; root: `Still`; silence, disarm: `Free`), `breaks` (`{ type = "Never" }`, `{ type = "AnyDamage" }` or `{ type = "Threshold", percent = 1–100, grace_ms }`) and `immune` (optional, as an `ApplyCC`'s). Shipped (the user's rule, 2026-12-12): stun and silence and disarm never break, incapacitate on any damage, fear and root past 15% after 0.5 s (numbers proposed); `periodic_percent` (default 0, the user's decision 2026-12-21, rules 61): damage over time breaks the control only once it has struck that share of the unit's health (incapacitate 5, fear 5, root 8; proposed); a unit's own damage never breaks or counts toward breaking the controls on it (Brimming's burn; ADR 0118 amended, proposed, `RULES_VERSION` 45); fear flees |
| `area_caps.damage`, `.crowd_control`, `.heal` | integer, 1 to the roster size (44) | Most units one area ability affects (TEMPLATE.md "Area effects"): an ability's `area.max_targets` may not exceed the cap of anything it does (§3.2) |
| `area_caps.min_damage_cooldown_ms` | integer, whole ticks | Shortest cooldown of an area damage ability (one whose area may damage more than one enemy): no spammable area damage. 15 s, proposed ([ADR 0100](decisions/0100-area-shapes-caps-and-friendly-rules.md)) |
| `resources.out_of_combat_ms` | integer, whole ticks, at most 60,000 | A fighter is **out of combat** once it has neither dealt damage to an enemy nor taken damage from one for this long; health and faster resources come back only then ([ADR 0191](decisions/0191-regeneration-in-and-out-of-combat.md): crowd control between enemies, a summon's blows and helping a friend in combat count too), and a resource whose decay waits `OutOfCombat` decays only then (that reads the fighter's own damage alone) (6,000, proposed; [ADR 0108](decisions/0108-resource-systems.md)) |
| `health_regen.match_permille`, `.world_permille`, `.every_ms` | integers 0–100; whole ticks, at most 1,000 | Permille (5 is 0.5%) of maximum health a player regains a second out of combat, in a match and in hub worlds and local practice, in steps of `every_ms` ([ADR 0191](decisions/0191-regeneration-in-and-out-of-combat.md)): never in stealth, changed by healing-taken modifiers, without an event; summons and practice posts regain none. Leave the table out for none |
| `resources.min_rate_percent`, `.max_rate_percent` | −100–0 and 0–1000 | `ResourceRates` auras on one resource sum their gain and regeneration percentages, then clamp to this range (−100 stops it; −100 and 200 shipped, proposed) |
| `[[schools]]` | `id` (a capitalised word, not `None`, unique), `physical` (boolean, default false), `silence_exempt` (default false), `lockable` (default true); 1–16 of them | The spell schools in order ([ADR 0107](decisions/0107-spell-schools-and-lockouts.md)): what every ability's `school` names and an interrupt locks. A `physical` school's abilities are physical or martial for dispels (§4.7); a silence never stops a `silence_exempt` school's abilities (Martial); an interrupt stops a cast of a school with `lockable = false` but locks nothing (Weapon; both decided 2026-12-12). Shipped (proposed): Martial, Blade and Weapon (physical), Umbral, Radiant, Shadow, Necromancy, Alchemy, Nature, Arcane, Rift, Beast, Blood, Tide, Song, Lifeblood (the sixteenth, the last the limit allows: the Bloodbinder's heals, beside its Blood damage and control) |
| `[[shared_abilities]]` | abilities (§3), default none | Abilities every playable class has, closing its kit after its own ([ADR 0104](decisions/0104-immunity-break-free-and-parry.md)): Break Free (`break_free`). Their spell ids follow every class file's; they cost nothing (`resource = "None"`), belong to no class (`class: null` in the page's tables) and count toward the kit limit |

Diminishing returns apply in matches from slice 1.1; the global crit chance and resilience only when enabled; area caps from slice 1.3a (§3.2).

### 2.2 Class Files: `classes/<class>.toml`

| Key | Type | Meaning |
|---|---|---|
| `id` | string | A roster id: `gladiator`, `nightblade`, `sunwarden`, `necromancer`, `plaguedoctor`, `riftcaller`, `wildkeeper`, `bloodbinder`, `tidesinger`, `test` or `test_melee` |
| `name` | string | Display name |
| `role` | `melee`, `caster` or `healer` | The class's one role (ADR 0091) |
| `colour` | string | Class colour: a swatch id in `docs/palette.json` (the roster in `docs/classes/TEMPLATE.md`) |
| `emblem` | string, optional | The class emblem's painted icon ([ADR 0120](decisions/0120-icon-ids-and-the-icon-pipeline.md), amended in Phase 3 step d), in the `icon_id` form (§3) and unique among every icon of the data; prepared like an ability's icon into `assets/icons/spells/<emblem>-{128,256}.webp`. The class picker and the class guide show it beside the class's name once prepared, the name alone until then. A class gets it with its icons (step d of its kit) |
| `health_pool` | integer, 1–4,000,000 | Health of a fighter of this class, its own pool (pools may differ between classes, a balance lever decided 2026-12-12; the values are set in Phase 3a, 30,000 for now). Kit percentages are written against the 30,000 reference pool (`summons.reference_health`); effects sized by a unit's health read its own pool ([ADR 0094](decisions/0094-health-at-scale.md)) |
| `summary` | string, at most 200 characters | One sentence for the class picker: the first sentence of the Identity section of `docs/classes/<class>.md` ([ADR 0097](decisions/0097-class-choice.md)) |
| `[guide]` | table | The in-game class guide, below ([ADR 0124](decisions/0124-class-guide.md)) |
| `[[resources]]` | array of tables | The class's resources, below: at most 4, each fighter carries all of them in this order |
| `[auto_attack]` | table | Weapon swings, below |
| `attack` | `{ weapon = true, icon_id? }` or `{ spell = "<id>" }`, optional | What the attack input does ([ADR 0125](decisions/0125-attack-input-per-class.md), the user's decision 2026-12-13). `weapon = true`: it engages the target with the class's weapon, with no cast, cost or GCD; the swings follow it whenever it is in reach (`[auto_attack]`, below); the class needs `[auto_attack]`. `spell`: it casts that basic spell of the kit, which must target an enemy; a class with a weapon may not name one. Exactly one of the two. A weapon attack may name its painted icon in `icon_id` (the ability `icon_id` form, §3); the action bar shows it once prepared, a symbol until then. Required on a playable class; the default class's must be a spell. A weapon's attack is refused `NoSwings` where auto attacks are off, `Preparation` before the gates open, and as an invalid target at oneself, a friend or a fallen or hidden unit |
| `playable` | boolean, default `true` | Whether a seat may play the class. `false` for a class whose kit is not built yet: it needs no abilities, and the server, headless runner and wire all refuse it ([ADR 0095](decisions/0095-classes-and-per-player-kits.md)) |
| `fixture` | boolean, default `false` | A test fixture ([ADR 0099](decisions/0099-melee-auto-attacks.md)): a class a seat may play (it cannot also say `playable = false`, and the default class is never one) that the class picker and bots leave out; the door still seats it when asked by id. Only `test_melee` |
| `includes` | list of class ids, default empty | Classes whose abilities this class's kit shares by reference, before its own: `test_melee` includes `test`. One level only (an included class includes nothing itself); not itself, not twice, only classes with a file |
| `custom_only` | boolean, default `false` | Kept for custom matches (slice 4.1, [ADR 0095](decisions/0095-classes-and-per-player-kits.md) amendment): a class a seat may play (it cannot also say `playable = false` or `fixture = true`) that only custom lobbies offer; queues, challenges, hub worlds, practice and bots leave it out, and the player default is never one. Only `test` |
| `include_tags` | list of tags, default empty | With `includes`: only the included abilities carrying one of these tags join the kit, and the included classes' passives do not (`test_melee` takes the test class's `shared_kit`, not its test spells). Each tag carried by an included ability, none twice |
| `[[abilities]]` | array of tables | The class's own abilities (§3); a class's **kit** is its included classes' abilities, in `includes` order, then its own |
| `[[passives]]` | array of tables, default empty | Always-on modifiers of the class's kit, below ([ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md)); an included class's passives apply too, first |

Each `[[passives]]` entry has an `id` (unique across all classes), a `name`, an `icon_id` (its painted icon in the ability `icon_id` form, §3, unique among every icon of the data; required on a playable roster class's passives, optional on the test classes'; the class guide lists the passive with it, or a text symbol while it is not prepared, [ADR 0120](decisions/0120-icon-ids-and-the-icon-pipeline.md) as amended), a `text` (what it does, in plain words without placeholders, shown beside it; presentation only, `passive_texts_match_the_data` holds its numbers to the data; left out by a passive that only bears a passive ability of its own name, such as Brimming, whose tooltip the page shows instead) and one to four `effects`; or, marked `kit_rule = true`, none: a passive whose rule lives on its kit's abilities (the Wildkeeper's Through the Hound, the `relay` of its four single-target heals; an empty list without the flag, or the flag with effects, is refused; rules version 48, [ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md) amended):

| Type | Fields | Description |
|---|---|---|
| `SpellDamage` | `ability`, `percent` | The ability (in the kit) deals `percent` more damage, 1 to `modifier_limits.max_damage_percent` |
| `CategoryDamage` | `category`, `percent` | Damage of that damage category deals `percent` more, same range |
| `CastWhileMoving` | `ability` | The ability (in the kit) can be cast while moving |
| `GlobalCooldown` | `percent` | The kit's global cooldown is `percent` of normal, 50–200, not 100; at most one per kit |
| `HealingDone` | `percent` (default 0), `missing_health` (optional) | The class heals for `percent` more, plus the missing-health bonus (§4.5); `percent` is 0 only with `missing_health` ([ADR 0103](decisions/0103-shields-and-modifiers.md)) |
| `ResourceGain` | `resource`, `gain` (a gain rule, below) | A gain rule of the class's `resource`, as in its `gains` ([ADR 0108](decisions/0108-resource-systems.md)): a passive such as Call and Response or Restless Space |
| `Threshold` | `resource`, `at_least`, `ability` | While the class's `resource` is `at_least` (1 to its `max`) or more, the fighter bears the auras of `ability`, a `passive` ability of its kit (§3); below, they come off (`AuraRemoved`, `Expired`). Brimming, White Heat ([ADR 0108](decisions/0108-resource-systems.md)) |
| `AmbushDamage` | `percent`, 1 to the largest damage modifier | An **ambush** (the instant hostile ability whose use breaks the fighter's stealth, §4.9) deals `percent` more damage, joining its damage-done modifiers; its damage over time holds each pulse raised by `percent` (amended in Nightblade step a: Hollow Rend's wound). Summed over the class's passives. From the Dark ([ADR 0112](decisions/0112-stealth.md)) |
| `TargetAurasDamage` | `auras` (abilities of the kit, each leaving an aura; not empty, not repeated), `percent` (1 to the largest damage modifier), `category` (optional) | The class deals `percent` more damage (only of `category`, if given) to a unit bearing its own auras of every one of `auras`, pulses of damage over time included; summed with its other damage bonuses. Virulent Load (the PlagueDoctor, [ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md) amended; rules version 44) |
| `AmbushUnparried` | — | No parry takes the fighter's ambushes' weapon blows (the same blow out of stealth is parried as usual). From the Dark, the user's decision 2026-12-14 (rules version 40) |

Damage bonuses that apply to a hit are summed and join the caster's `DamageDone` auras as one modifier, the total clamped to `modifier_limits`; healing bonuses join its `HealingDone` auras the same way.

Each `[[resources]]` entry:

| Key | Type | Meaning |
|---|---|---|
| `id` | string | A resource name (`Mana`, `Energy`, `Rage`, `Toxicity`, `Momentum`, `Dread`, `Blood`, `Suffering`, `LifeEssence`, `Zeal`, `Flux`, `Cadence`, `Souls`) |
| `max` | integer, 1–4,000,000 | Most the fighter holds (kits keep resources small, 100 or less) |
| `start` | integer ≤ `max` | What a fresh fighter starts with |
| `regen` | `{ amount, every_ms }`, optional | Passive regeneration: `amount` (1–`max`) every `every_ms` |
| `regen_out_of_combat` | `{ amount, every_ms }`, optional | The regeneration that takes the place of `regen` out of combat (`resources.out_of_combat_ms`; [ADR 0191](decisions/0191-regeneration-in-and-out-of-combat.md)). Default the same |
| `decay` | `{ amount, every_ms, when, after_ms }`, optional | Passive decay, applied after regeneration while the fighter lives, at every multiple of `every_ms` of the match clock. `when` (default `Always`) says what it waits for ([ADR 0108](decisions/0108-resource-systems.md)): `NoGain` (`after_ms` without a gain of the resource), `NoDamageDealt` (`after_ms` without dealing damage to an enemy), `NoSpellCompleted` (`after_ms` without completing a spell) or `OutOfCombat` (`resources.out_of_combat_ms` without dealing or taking damage; no `after_ms`). `after_ms` is whole ticks, at most 60,000, and only with the first three. A round starts inside every wait. A `ResourceRates` aura may pause it |
| `gains` | list of gain rules, default none | What grants the resource: each a rule below. `ResourceGain` passives add more |

A **gain rule** ([ADR 0108](decisions/0108-resource-systems.md)) is `{ trigger, amount, ... }`: each time the trigger fires in a tick, the fighter whose class holds the rule gains `amount` (1 to the resource's `max`), after the tick's damage, healing, auras, removals and moves, scaled by its `ResourceRates` auras. "Enemy" and "ally" are the fighter's; a fighter down as the tick began gains nothing. Triggers:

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
| `OnHealthLost` | Full `every_percent` (required) of its maximum health it lost for any reason, health costs and health swaps included (Blood); `caps = [{ ability, max }]` (each an ability the rule counts, once, `max` 1 to the resource's maximum) caps what health lost to that ability grants in one tick (Exchanged Hearts' 30, [ADR 0113](decisions/0113-links-and-bonds.md)) |
| `OnDotTick`, `OnHealTick`, `OnZoneTick` | Pulse of its damage over time on an enemy, of its heal over time that healed, or of its zone that hit; on `OnDotTick` and `OnHealTick`, `every_pulse` (2 or more) keeps every n-th pulse of the aura (an aura extended past its duration has no pulse count and is skipped) |
| `OnDispel` | Aura its dispel took |
| `OnUnitMoved` | Enemy its spell moved (`Displaced`) |
| `OnSpellCompleted` | Spell it completed (an instant, or a timed cast's end) |
| `OnBeat` | Spell it completed **on the beat** (Call and Response): an on-GCD spell with a school, completing within `window_ms` (required, at most 60,000; exactly `window_ms` later counts) of the completion of its last on-GCD spell of another school. Off-GCD spells neither trigger nor reset the beat; an interrupt breaks it |
| `OnAmbush` | Ambush it made (§4.9): the instant hostile ability whose use broke its stealth ([ADR 0112](decisions/0112-stealth.md)) |
| `OnSpellFromBehind` | Spell it used at an enemy target from that target's rear half (its facing's back 180°, the side line in front) as the tick began: an instant as it is used, a timed cast as it completes; a finisher's gain lands after its spend, so it refunds ([ADR 0112](decisions/0112-stealth.md)) |

Optional fields: `abilities` (only events of these spells of the kit count; health lost counts only those spells' blows and health costs), `max_per_cast` (the most one spell's events grant in one tick, on `OnHit`, `OnControlLanded`, `OnInterrupt`, `OnUnitMoved`, `OnDispel`, `OnZoneTick`), `while_aura` (only while the fighter bears that ability's aura: Grit, Slagskin), `unless_aura` (only while it bears none; with a `while_aura` rule on the same trigger it expresses an override: Soulwither's every second pulse, every pulse under Gravetide). Counts of health shares lie on a grid of whole shares, so many small losses add up as one large one would. `OnStrainJump` (slice 1.13c, [ADR 0116](decisions/0116-spreading-and-consuming-damage-over-time.md)) counts each jump of one of the fighter's spreading strains to a new host; `abilities` names the strains that count.

`[auto_attack]`: `weapon = "none"` for casters and healers; melee classes use `"one_handed"` or `"two_handed"` with `swing_ms` and `damage`. Played from slice 1.2 ([ADR 0099](decisions/0099-melee-auto-attacks.md)): the attack input, or a hostile cast at the selected enemy, turns a player's auto attack on at it. It goes with the selection to another enemy and ends with nobody (or no enemy) selected, until the next attack or cast (ADR 0099 amended 2026-12-18). It swings at that enemy while it is alive, within `melee_reach_mm` and in sight, and at nobody else, in matches and the hub alike. A swing never hits a unit under a control that takes control away and that damage may break (an incapacitate or a fear by default; not a stun or a root, decided 2026-12-13, ADR 0118), whoever cast it (the user's decision, 2026-12-12): the swings pause until it ends; a spell may break it on purpose, and casting such a control at the enemy turns the auto attack off. A swing comes once every `swing_ms` (in whole ticks) and deals `damage` changed by the attacker's damage-done and the target's damage-taken auras, then by a critical strike and the target's defense (stat points, ADR 0168; no passives, never missing, no cleave), each swing granting the class's `OnSwing` resources. The timer starts ready (the first swing lands the tick an enemy is in reach), restarts on each swing and counts down every tick, in reach or not. Swings stop while the fighter casts a timed spell, is disarmed or has lost control (stunned, incapacitated or feared); a silence, root, interrupt lockout or moving does not stop them. They are a `Hit` with source `AutoAttack`, never land on a unit under such a control (they keep hitting rooted and stunned units), and can kill.

`[guide]`: the in-game class guide ([ADR 0124](decisions/0124-class-guide.md)), shortened for the screen from the class file in `docs/classes/` (its Identity, Resource, Gameplay loop and Strengths, weaknesses and counterplay sections), never new design. The guide window shows it under the class's name in its class colour, then every ability of the kit with its icon and tooltip (§3.3) filled at the class's pool.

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

## 3. Ability Fields

Implemented (every field required unless marked optional):

| Field | Type | Description |
|---|---|---|
| `id` | string | Unique, stable ability identifier across all class files: code, saved action bars and the page name a spell by it. Each id is defined exactly once; the default class's `attack` names its basic spell (`pulse`), which client helpers and tests read as the attack. Its **spell index**, the number the rules' tables and the wire use, is its position in the data: the class files in order (`arena_sim::data::CLASSES`), then each file's abilities in the order written, from 0 ([ADR 0093](decisions/0093-one-spell-list.md)); at most 1024 abilities in all |
| `name` | string | Display name |
| `target_type` | string | `Enemy`, `Friendly` (a friend or oneself), `FriendlyNotSelf` (a friend, never oneself: a cast at oneself is refused as an invalid target), `EnemyOrFriendly` or `EnemyOrFriendlyNotSelf` (a unit of either side, §3.1), `Self`, `Ground`, or `BondPartner` (the caster's bond partner whatever the cast names, refused `NoBond` without one; a friend for range and sight, §4.10) |
| `resource` | string | A resource of the class, or `None` |
| `resource_cost` | integer | Amount consumed: 1 to the resource's `max`, or 0 with `None` |
| `health_cost` | integer, default 0 | Health paid ([ADR 0108](decisions/0108-resource-systems.md)): checked as the cast starts and as it completes, taken when it completes, straight from health (shields and modifiers never lower it). Never lethal: a cast it would kill is refused (`NotEnoughResource`), or stopped at completion. 1 to the class's pool less 1; class abilities only. Lost health feeds `OnHealthLost` (Blood) |
| `spend_all` | `{ resource, min, refund }`, optional | A **finisher** ([ADR 0108](decisions/0108-resource-systems.md)): refused below `min` (1 to the resource's `max`), it spends all of the class's `resource` (not its `resource`) when it lands, and each effect's `per_spent` (§4) scales by the points spent. `refund = { resource, amount, per }` (optional) gives back `amount` of another class resource for every `per` points spent, rounded down, up to its `max`, as the costs are paid (no gain rule or modifier changes it; a refused cast gives nothing): the Nightblade's finishers, 1 Energy per 4 Dread (the user's decision 2026-12-14) |
| `passive` | boolean, default `false` | Never cast: its auras are held by a `Threshold` passive ([ADR 0108](decisions/0108-resource-systems.md)). `Self`, instant, `gcd = "Off"`, free, no cooldown, area or conditions, only auras; its damage over time is `non_lethal` |
| `cast_time_ms` | integer | Casting time; 0 means instant |
| `cooldown_ms` | integer | The ability's own cooldown |
| `gcd` | string | `Normal` (the global cooldown after haste), `Off`, or `Custom` |
| `gcd_ms` | integer, optional | Only with `gcd = "Custom"`: the ability's own global cooldown, at most twice `gcd_ms` in `combat.toml` |
| `range_mm` | integer or `"melee"` | Maximum range; 0 for `Self` (except a `Self` ability with an `Always` relay: how far its companion may be), 1–65,535 otherwise. `"melee"` is `melee_reach_mm`, put in its place as the data loads, so one number tunes every melee ability's reach (the user's decision 2026-12-14) |
| `relay` | `{ unit, mode = "Always" \| "Fallback", range_mm = 0 }`, optional | Resolved through the caster's companion ([ADR 0111](decisions/0111-companion-relays-and-mirror.md), §4.4): `Always` from the companion's place and sight (refused `NoCompanion` without one in control), `Fallback` from it only when the caster does not reach or see the target, within `range_mm` of the companion |
| `min_range_mm` | integer, default 0 | Minimum range ([ADR 0106](decisions/0106-movement.md)): a target or ground point nearer than this is refused `TooClose`, at the start of the cast and again when a cast time ends (Headlong 8 m, Vaulting Strike 6 m). Below `range_mm`; not on a `Self` ability |
| `must_face` | boolean, default `false` | The caster must have its target within `melee_arc_degrees` ([ADR 0167](decisions/0167-melee-needs-facing.md)), or the cast is refused `NotFacing`, at its start and again when a cast time ends. Always so with `range_mm = "melee"` on an `Enemy` ability; set it for a melee blow with its own distance (Chainsweep). Only on `Enemy` abilities |
| `one_target` | boolean, default `false` | Its auras are on one unit at a time per caster (§8.2, M63: Bloodless Swoon): when one lands, the caster's auras of the ability on any other unit end (`AuraRemoved` reason `Cancelled`) |
| `keeps_stealth` | boolean, default `false` | Using it never breaks its caster's stealth, nor does its damage, and it is never an ambush (§4.9; Shroud the Eyes, Shadeslip) |
| `instant_in_stealth` | boolean, default `false` | Instant while its caster is stealthed (§4.9; Shroud the Eyes). Only on a timed ability |
| `combat_cooldown_ms` | integer, whole ticks, optional | Its cooldown when cast in combat (§4.9; `resources.out_of_combat_ms`), over `cooldown_ms` out of combat (Draw the Veil: none out of combat, 120 s in). Only on an instant ability |
| `no_cancel` | bool, default false | Its bearer may never cancel its auras ([ADR 0146](decisions/0146-cancel-buffs-interact-and-the-veil-toggle.md)). Without it, a unit may cancel (right-click off) any buff on itself, whoever cast it, but never a debuff, a link, a guard mark or a passive's aura |
| `toggle` | table, optional | `{ after_ms, cooldown_ms, icon_id? }` ([ADR 0146](decisions/0146-cancel-buffs-interact-and-the-veil-toggle.md)): pressed again in its own stealth, once it has lasted `after_ms`, it leaves that stealth (refused `Cooldown` sooner) and waits `cooldown_ms` instead of `cooldown_ms`/`combat_cooldown_ms`. `icon_id` (optional) is an icon another ability already paints, shown in its slot while it is on; without it the slot shows its own icon marked active. Only on an instant `Self` ability with a `Stealth` effect, without charges or a channel (Draw the Veil: 1 s, 2 s) |
| `cast_while_moving` | boolean | Whether moving does not stop a timed cast or channel (forced moves included); instants ignore it, being usable on the move already. The one flag for M23's "usable while moving" ([ADR 0115](decisions/0115-channels-and-casting-while-moving.md)) |
| `channel` | `{ pulses, move_percent?, follow = true, on_complete = [] }`, optional | Makes the timed cast a channel (§4.12, [ADR 0115](decisions/0115-channels-and-casting-while-moving.md)): its effects act `pulses` times (1–30) evenly over `cast_time_ms`, its caster walks at `move_percent` of its speed (only with `cast_while_moving`), its area follows the caster or (`follow = false`, around the caster only) stays where it began, and `on_complete` acts once after a full run |
| `spread` | `{ every_ms, radius_mm, max_hosts, copy_max_ms? }`, optional | Makes the ability's debuffs a spreading strain (§4.13, [ADR 0116](decisions/0116-spreading-and-consuming-damage-over-time.md)): every `every_ms` of the match clock each enemy bearing the caster's auras of it passes them to the nearest enemy within `radius_mm` in sight without them, while fewer than `max_hosts` (2 to `area_caps.damage`) living enemies bear them; a copy keeps the carrier's time left, at most `copy_max_ms` (and an effect's own `spread_max_ms`). A cast ability leaving debuffs on enemies (`Enemy`, or an area on `Enemies`) and no crowd control |
| `school` | string | The ability's spell school ([ADR 0107](decisions/0107-spell-schools-and-lockouts.md)): one of `combat.toml`'s `[[schools]]`, or `"None"` for a schoolless ability (Break Free), which no lockout stops. An interrupt locks the school of the cast it stops; spells of other schools stay castable. A physical school makes the ability physical or martial for dispels (§4.7) |
| `usable_while` | list of `Stun`, `Incapacitate`, `Fear`, `Silence`, `Lockout`, default none | What does not stop the ability ([ADR 0104](decisions/0104-immunity-break-free-and-parry.md)): those crowd controls, and `Lockout`, any interrupt lockout of its school ([ADR 0107](decisions/0107-spell-schools-and-lockouts.md); only on an ability with a school, since no lockout stops a schoolless one). Break Free has the four crowd controls and no school; Sealed Phylactery stun, incapacitate and fear; a hound's command (the fixture `test_command`) `Silence`. Each listed once |
| `dispel` | `Magic`, `Poison`, `Curse`, `Bleed` or `None`; required unless each aura's effect names its own | The dispel type of every aura the ability leaves ([ADR 0105](decisions/0105-dispels.md), §4.7); an effect that leaves an aura may name its own `dispel`, over the ability's. Every aura has one: a debuff any of the five, a buff `Magic` or `None`. Physical and martial abilities (a `weapon`, `Physical` damage or a physical school) are `None` or `Bleed`; a healing reduction is `None` |
| `weapon` | boolean, default `false` | A **weapon blow** ([ADR 0099](decisions/0099-melee-auto-attacks.md)): a disarm stops it and a silence does not. Without it the ability is a spell: a silence stops it and a disarm does not. Before slice 1.2 any ability with `Physical` damage counted as a weapon blow; `haft_strike`, the only one, is now tagged |
| `effects` | array of tables | Effects applied when the ability succeeds (§4), one to four (a `Conditional` counts the effects of its branches): to its target, or with an `area` to each unit the area picks |
| `area` | table, optional | The units the effects reach instead of the target alone (§3.2, [ADR 0100](decisions/0100-area-shapes-caps-and-friendly-rules.md)) |
| `conditions` | array of tables, optional | Conditions that must all hold for the cast to start and complete (§5); a failed one refuses the cast |
| `vfx_id` | string, optional | Its spell visual ([ADR 0122](decisions/0122-spell-visuals-registry.md)); presentation only, the rules never read it. A key of the client's visuals registry, `assets/data/visuals.toml`, in the icon id's form (lowercase ASCII letters and digits in words joined by single hyphens, starting with a letter, at most 40 characters); several abilities may share one, and the client's tests fail on an id the registry lacks. A look is built from reusable parts (cast glow, weapon swing arc, projectile or lightning beam, impact, aura motes, ground glyph, movement trail) tinted by the ability's school or by the look's own `tint`, and may ask its caster's character for a clip ([ADR 0127](decisions/0127-class-weapons-swings-tints-and-clips.md)). Without one the ability draws its school's default look (`fallback` in the registry's `[schools]`). Combat events name the spell, so the client picks the look by spell, never by amount ([ADR 0096](decisions/0096-spell-aware-combat-events.md)). Pulse's is `lightning`. Replaces slice 0.6's `vfx` key, which is now refused |
| `icon_id` | string; required on a playable roster class's abilities and shared abilities, optional on the test classes' | Its painted icon ([ADR 0120](decisions/0120-icon-ids-and-the-icon-pipeline.md)); presentation only, the rules never read it. Lowercase ASCII letters and digits in words joined by single hyphens, starting with a letter, at most 40 characters (`rift-bolt`), one ability's alone. The generated `assets/icons/manifest.json` lists every one; `scripts/prepare_icons.py` turns the master `assets/icons/source/<class>/<icon_id>.png` or `.jpg` (`shared/` for a shared ability) into `assets/icons/spells/<icon_id>-{128,256}.webp`, and the page shows it by the table's `icon`, or the spell's text symbol while it is not prepared. Style brief: [ART-PRODUCTION.md](ART-PRODUCTION.md) "Spell icons" |
| `tooltip` | string, optional | Its tooltip text ([ADR 0121](decisions/0121-tooltips-from-data.md)); presentation only, the rules never read it. Plain words with `{placeholders}` the page fills from the ability's own numbers (§3.3), so retuning a number never leaves the text stale; at most 600 bytes. Without one the page describes the ability from its effects. Either way the tooltip closes with a facts block built from the data |

Proposed, not accepted by the loader yet (unknown fields are rejected): `class` (the file says it), `spec`, `needs_los` (every ability needs line of sight today), `animation_clip`. The draft's `condition` table is implemented as `conditions` (§5), its `Cone` target type and `cone_angle` as an `area` with a `Cone` shape (§3.2), its `Ally` as `Friendly` and `FriendlyNotSelf`, and its `Ground` target is implemented with an `AtPoint` area (§3.1, §3.2).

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

Implemented: `Enemy` (an enemy unit), `Friendly` (a friendly unit or oneself), `FriendlyNotSelf` (a friendly unit other than the caster, slice 1.3a), `Self` (the caster), `Ground` (a point on the floor, slice 1.3b), and since slice 1.7 `EnemyOrFriendly` (a unit of either side, oneself included: Chainvault) and `EnemyOrFriendlyNotSelf` (either side, never oneself: Shadeslip). The draft's `Cone` is an area shape (§3.2), not a target type.

A two-sided ability ([ADR 0106](decisions/0106-movement.md)) is single target (no `area`) and carries only effects that make sense on either side: moves of the caster (`Charge`, `Teleport` behind or beside), and with `EnemyOrFriendlyNotSelf` a `TeleportTarget` or `Swap`; an effect only harmful (`ApplyCC`, a debuff, damage) or only helpful (a heal, a buff) is refused, as on the other side's types. Effects stay side-aware: an enemy's `TeleportTarget` or swap counts its Displacement diminishing returns and a friend's does not, and casting it is a hostile action (ending an `ends_on_hostile` immunity, §4.6) only at an enemy.

A `Ground` ability is cast at a point, not a unit ([ADR 0101](decisions/0101-ground-point-targeting.md)). It needs an `area` with the `AtPoint` shape and reaches the units that area picks around the point; its `conditions` cannot read a target (filter the units with `area.filters`). The cast names the point in whole millimetres on the floor (`x`, `z`; the floor is flat), and the server checks, at the start of the cast and again when a cast time ends:

1. Range: the point is within `range_mm` of the caster (a point exactly at the range is in range). Refused `OutOfRange`.
2. The floor: the point is open floor a unit could stand on (inside the arena's edges, clear of pillars and blocks). Refused `InvalidPoint` ("Can't target that location").
3. Line of sight from the caster to the point (pillars and walls block it, as for casts at units). Refused `LineOfSight`.

A point is never sent with a unit spell and a ground spell is never sent without one; such a message, or a point more than 1,000 m from the centre, is malformed and refused when decoded. The client aims a ground spell with a reticle the size of its area (ADR 0101).

The client supplies its target and facing, but the server determines which units are actually hit.

### 3.2 Areas

Implemented in slice 1.3a ([ADR 0100](decisions/0100-area-shapes-caps-and-friendly-rules.md)). An ability with an `area` applies each of its effects to each unit the area picks, in the order picked, instead of to its target alone; the target (or the caster, for `Self`) is still validated as usual (range, sight, side) and places or aims the area. Example, a nova that stuns the three nearest enemies within 6 m:

```toml
[abilities.area]
shape = { type = "AroundCaster", radius_mm = 6_000 }
affects = "Enemies"
max_targets = 3
```

| Field | Type | Meaning |
|---|---|---|
| `shape` | table | One of the shapes below, by `type` |
| `affects` | `Enemies`, `Allies` or `Both` | The caster's enemies; its allies, the caster included; or everyone. Harmful effects (damage, damage over time, crowd control, interrupts, slows, negative `DamageDone`, positive `DamageTaken`) need `Enemies` and heals need `Allies`, whatever the target type; `Both` is only for buffs |
| `max_targets` | integer | Most units the area affects, at least 1 and at most the `area_caps` (§2.1) of what it does: `damage` with `Damage` or `DamageOverTime`, `crowd_control` with `ApplyCC`, `Interrupt` or a slow (negative `MovementSpeed`), `heal` with `Heal` or `HealOverTime`; an area doing none of these is capped by the roster size (44), allies and enemies together for `Both`. A cap of 1 hits only the first unit (a line that stops at the first enemy) |
| `order` | `Nearest` (default) or `LowestHealth` | Which units come first when more are inside than `max_targets`: nearest to the centre, or the lowest health fraction (then nearest). `LowestHealth` with `max_targets = 1` and `Allies` is "the lowest-health ally within the radius" |
| `filters` | list of conditions, default none | §5 conditions each unit must meet, read with the unit as the target: `{ type = "TargetHasAura", ability = "x", own = true }` keeps only units carrying the caster's own aura of `x`; `{ type = "IsCastTarget" }` (only here, on an ability cast at a unit, not in a telegraph or zone) holds for the unit the cast names, which then comes first (§4.12, [ADR 0115](decisions/0115-channels-and-casting-while-moving.md)) |

| Shape `type` | Fields | Reaches |
|---|---|---|
| `AroundCaster` | `radius_mm` | Units within the radius of the caster |
| `AroundTarget` | `radius_mm` | Units within the radius of the target, the target first; not on `Self` abilities |
| `AroundSummon` | `unit`, `radius_mm`, `consume = false` | Units within the radius of the caster's living `unit` nearest the target within the ability's range (refused, `NoSummons`, with none), never that unit; the range is the unit's from the caster, the target needs none; a telegraph or zone follows it and ends unacted if it falls (a relayed ring instead carries on around its caster); `consume` spends it as the area acts (Carrion Bloom). Instant unit-target abilities only ([ADR 0111](decisions/0111-companion-relays-and-mirror.md)) |
| `AtPoint` | `radius_mm` | Units within the radius of the point the cast names; only and always on `Ground` abilities (§3.1), which take no other shape |
| `Cone` | `radius_mm`, `angle_degrees` (1–180, the full width), `aim` | Units within the radius of the caster and at most half the angle from the aim (180° is the half-plane ahead) |
| `Line` | `length_mm`, `width_mm`, `aim` | Units in the rectangle `length_mm` long and `width_mm` wide that starts at the caster and runs along the aim |
| `Chain` | `jump_radius_mm` | The target, then again and again the unit nearest the last one within the jump radius, never one already hit, until `max_targets` (so `max_targets − 1` jumps) or none is in reach; `affects` must be the target's side (`Enemies` for `Enemy`, `Allies` otherwise), `order` must be `Nearest`, not on `Self` abilities |

`aim` is `Facing` (the caster's facing as the spell resolves) or `Target` (from the caster toward its target, the facing if they stand on one spot; not on `Self` abilities). Distances are 1 to 65,535 mm.

How the units are picked, against the state before the tick's damage like every other effect:

1. Every living unit on the affected side (the caster's team by actor parity in a match, by slot in a hub world) that meets every filter.
2. Those inside the shape (a unit is its position, as for ranges; on an edge counts as inside, within rounding: a cone's half angle to about 0.005°, an aimed direction to about 1/16384 of the distance across a diagonal) and in line of sight of where the area starts: the centre of a circle (the point for `AtPoint`), the caster for a cone or a line, the last link for a chain (pillars and walls block it, as for casts).
3. In order: the target of `AroundTarget` first, then by `order`, ties to the nearer to the centre, then to the lower actor index; at most `max_targets`.

Each picked unit takes every effect as if it were the spell's target: a `Conditional` decides for that unit, a scaled amount counts that unit's auras, each crowd control counts toward that unit's own diminishing returns (§8), and each hit, heal and aura is its own combat event (`Hit`, `Healed`, `AuraApplied`, `ControlApplied`) naming the spell. Geometry is integer only (ADR 0100). Not yet: areas around another unit such as a summon (the shape hook exists; not in slice 1.10b, §4.4). The main target and the others apart: a `Conditional` on `IsCastTarget` (§5) gives the unit the cast names its `then` effects and every other unit its `else` (Twilight Reel's 8% and 4%).

#### 3.2.1 Telegraphs and zones

Implemented in slice 1.3c ([ADR 0102](decisions/0102-telegraphs-and-ground-zones.md)). An area may act after a delay, drawn on the ground meanwhile (a telegraph), and may leave a lasting zone. Example, a flare that lands a second after the cast, then a mire that slows enemies inside it for 4 s:

```toml
[abilities.area]
shape = { type = "AtPoint", radius_mm = 6_000 }
affects = "Enemies"
max_targets = 3
delay_ms = 1_000
warn_ms = 300

[abilities.area.zone]
duration_ms = 4_000

[[abilities.area.zone.rules]]
when = "Inside"
effects = [{ type = "MovementSpeed", percent = -50, duration_ms = 1_000 }]
```

| Field | Type | Meaning |
|---|---|---|
| `delay_ms` | integer, default 0 | The area acts this long after the cast lands (whole ticks, at most 10,000), on the units inside it then; meanwhile clients draw a marker. Not on a `Chain` |
| `warn_ms` | integer, default 0 | The last part of the delay drawn as a warning; at most `delay_ms` |
| `zone.duration_ms` | integer | After acting the area stays this long (whole ticks, 1 to 60,000). A zone is a circle |
| `zone.interval_ms` | integer | How often `Tick` rules fire; needed with a `Tick` rule and only then, and the duration must be a whole number of intervals (the last pulse is on the final tick) |
| `zone.slots` | `Nearest` (default) or `FirstIn` | Who holds the zone's `max_targets` slots: each tick the eligible units nearest the centre, or the first to enter, keeping their slot while they stay eligible, a free slot going to the next unit in area order |
| `zone.per_side` | bool, default false | Only on a `Both` area: its `max_targets` caps allies and enemies apart, so up to that many of each hold slots (the Riftcaller's Bent Haven, 3 allies and 3 enemies; proposed, to confirm). Each side's slots go by `slots` within that side |
| `zone.rules` | list | At least one `{ when, affects, linger, on_anchor, effects }` |
| `when` | `Tick`, `Inside`, `Enter`, `FirstEnter`, `Leave` or `End` | Every interval on each holder; auras held while inside; on gaining a slot (each time); on gaining one for the first time this cast; on losing one alive (walking out, or nearer units taking it in a `Nearest` zone; not on falling); on each holder when the zone ends |
| `affects` | `Enemies`, `Allies` or `Both`, default the area's | The side the rule reaches; may narrow a `Both` area, never widen one. The side checks of §3.2 apply per rule |
| `linger` | bool, default false | Only on `Inside`: the aura stays its own full `duration_ms` after leaving or the zone's end. Otherwise an `Inside` aura comes off then, and its `duration_ms` is only how long it is refreshed to while inside (started over once half of it has gone) |
| `on_anchor` | bool, default false | Only on an `Inside` rule that does not `linger`, in a zone centred on a unit (an `AroundSummon` shape, or `AroundCaster` with a `relay`): the rule acts on that unit alone while the zone is centred on it, never on the units holding slots, and takes no slot. Pack Oath's 30% less damage taken on the Wildkeeper's hound (rules version 48, [ADR 0102](decisions/0102-telegraphs-and-ground-zones.md) amended). Such a rule is no team zone |
| `effects` | list | `Inside` rules hold only `MovementSpeed`, `DamageDone` and `DamageTaken`; no rule holds `Conditional` or `Interrupt` |

An ability with a zone may have no `effects` of its own. The zone's effects count as the ability's for the caps (a zone's slow is area crowd control), the area damage cooldown and the effect limit (8 per ability, its own first). A kit holds at most 4 telegraphed or zone abilities (counting `includes`), and at most one team zone: a zone with a rule giving allies a negative `DamageTaken`. The area is fixed where it lands; a new cast of the same spell replaces it (without its `End` rules); it outlives its caster. `Tick` hits and heals are periodic (as damage over time); everything else is the spell's. Crowd control in a zone diminishes per unit (§8).

### 3.3 Tooltip Templates

An ability's `tooltip` ([ADR 0121](decisions/0121-tooltips-from-data.md)) names its numbers with placeholders instead of typing them, and the page (`web/src/domain/abilities/tooltip-template.ts`) fills them from the generated spell table:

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
| `{then}`, `{else}` | a `Conditional`'s amount when its condition holds, and otherwise: its branch's damage, else its healing, else its `GainResource` with the resource's name, else its `ApplyCC`'s time | `5,400`, `4,200`, `40 Dread`, `3 seconds` |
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
| `{cast_gain}`, `{threshold}` | a class resource gain `OnSpellCompleted` naming the ability, and the resource at which a passive's `Threshold` turns the ability's auras on, with the resource's name | `10 Flux`, `80 Flux` |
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

## 4. Effect Types

Each ability contains one or more `[[abilities.effects]]` entries.

Effects are processed in their listed order.

Implemented effect types (`type` selects one; unknown types and fields are rejected):

| Type | Fields | Description |
|---|---|---|
| `Damage` | `amount`, `categories` | Instant damage; `categories` lists one or two of `Physical`, `Shadow`, `Poison`, `Blood`, `Nature`, `Pet`, `Radiant`, `Arcane`, `Water` (the last three from slice 1.8: a closed list in the engine, since immunities, modifiers and cleanses name categories; [ADR 0107](decisions/0107-spell-schools-and-lockouts.md)) (a weapon blow is the ability's `weapon` tag, §3, not its category). `leech_percent` (0–300, default 0; 300 since 2026-12-21, Arterial Surge's empowered Vein Hook) heals the caster for that percent of what the blow dealt after reductions (§4.10). `Enemy` only |
| `Heal` | `amount` | Instant healing up to maximum health. Not on `Enemy` |
| `DamageOverTime` | `amount`, `duration_ms`, `tick_interval_ms`, `categories`, `non_lethal` (default false) | `amount` every tick interval; the duration must be a whole number of intervals. `Enemy` only, except on a `passive` ability, whose damage over time is on its bearer and must be `non_lethal`: a pulse never takes the last health point (Brimming) |
| `HealOverTime` | `amount`, `duration_ms`, `tick_interval_ms` | `amount` every tick interval. Not on `Enemy` |
| `ApplyCC` | `category`, `duration_ms`, `after_move` (default false), `per_spent_steps` (default none), `motion`, `flee_from`, `breaks`, `immune` (default the category's), `cure_own_periodic` (default false) | Crowd control: `Stun`, `Incapacitate`, `Fear`, `Silence`, `Root` or `Disarm` (the category: its diminishing returns and what it stops). How it behaves is the category's default (`controls` in `combat.toml`) or its own overrides (§8.2). `Enemy` only. With `after_move = true` (an ability with a `Knockback` or `Pull`) it is timed from the move's landing, not the cast (§4.8). A finisher's lasts longer by the highest of its `per_spent_steps = [{ at_least, add_ms }]` it spent at least `at_least` for (before diminishing returns; at most 4 steps, each `at_least` above the last and the finisher's `min`, each `add_ms` more than the last, at most 60,000): Hiltfall's 3, 4 or 5 s |
| `MovementSpeed` | `percent`, `duration_ms` | Movement speed changed by `percent` (not 0, within the speed limits in `modifier_limits`, −70 to 100 today; negative slows) |
| `DamageDone` | `percent`, `duration_ms`, `category` (optional), `except_caster` (default false), `except_ability` (optional) | Damage the bearer deals changed by `percent` (not 0, within the damage limits in `modifier_limits`); with `category`, only blows of that category; with `except_caster`, not blows to the aura's caster; with `except_ability`, not that ability's own blows (Seamrend's Arcane bonus leaves Fold Shut alone) (§4.5) |
| `DamageTaken` | `percent`, `duration_ms`, `category`, `except_caster`, `school` (optional: see "Finishers and own schools") | Damage the bearer takes changed by `percent` (same limits and filters; `except_caster`: not blows from the aura's caster) |
| `HealingDone` | `percent` (default 0), `duration_ms`, `missing_health` (optional) | Healing the bearer does changed by `percent`, plus the missing-health bonus (§4.5); `percent` is 0 only with `missing_health` |
| `HealingTaken` | `percent`, `duration_ms`, `spread_max_ms` (optional) | Healing the bearer receives changed by `percent` (negative: a healing reduction, a debuff); `spread_max_ms` caps a spread copy (§4.13) |
| `Shield` | `amount`, `duration_ms`, `scale`, `stack`, `max_percent`, `on_depleted`, `on_removed` (all but `duration_ms` optional) | Absorbs damage before health (§4.5). Not on `Enemy`, not in a `Conditional` or a zone rule |
| `Purge` | `types` (`Magic`), `priority` (tiers `Shields`, `HealsOverTime`, `Buffs`), `max` (optional, 1–16), `order` (`Random`, the default, `Newest` or `Oldest`), `on_each` (optional) | Takes the target's buffs of its `types`, by tier in `priority` order, at most `max` in all (§4.7). Stripped shields fire their `on_removed`. `Enemy` only, not in a `Conditional` or a zone rule. Replaces slice 1.4's `RemoveShields` |
| `BreakShields` | none | Breaks every absorb shield on the target whatever its dispel type (not a dispel, §4.7): each ends `Broken` and fires its `on_removed`. `Enemy` only, not in a `Conditional` or a zone rule; harmful immunity refuses it |
| `RefreshAura` | `ability` | Starts the caster's own auras of `ability` (which must leave one) on the target over at their full time; never crowd control |
| `ApplyAura` | `ability`, `effect` (counted from 0 among its effects, a `Conditional`'s branches in its place) | Lands the aura that `ability`'s effect leaves, as if `ability` had put it on: the same aura, refreshing either's ([ADR 0118](decisions/0118-control-behaviour-and-aura-rules.md), Fume Flask giving Toxic Dart's Sallow Fever). Only damage or healing over time (not a finisher's), a slow or a modifier; harmful ones reach enemies only, helpful ones friends only. In a ground zone's `Enter` or `Tick` rule, or in the ability's own effects (a `Conditional`'s branches too; not a proc's or trigger's), on an ability at an enemy or an area on enemies for a harmful aura (Hollow Rend putting on the Nightblade's own Gloomscar, never a second one; amended in Nightblade step a). Harmful immunity refuses it. Its events on a hidden unit are withheld as an area spell's |
| `ConsumeAura` | `ability`, `percent` (1–500) | Takes the caster's auras of `ability` (which must deal damage over time) off the target and deals what their pulses had left at once, at `percent` of it (§4.13). Does nothing when the target bears none. `Enemy` only, not in a zone rule |
| `GainResource` | `resource`, `amount` | The caster gains `amount` of a resource of its class ([ADR 0108](decisions/0108-resource-systems.md)): once for each unit the ability reaches (an area's "per enemy hit"), scaled by its `ResourceRates` auras. In a shield trigger or an `on_each`, the trigger's recipient, which is the caster. Not on a shared ability |
| `ResourceRates` | `resource`, `duration_ms`, `gain_percent` (default 0), `regen_percent` (default 0), `pause_decay` (default false) | A buff ([ADR 0108](decisions/0108-resource-systems.md)): the bearer's gains (from rules and abilities) of `resource` change by `gain_percent` and its regeneration by `regen_percent` (summed over its auras, clamped to `resources.min_rate_percent` and `max_rate_percent`, rounded down), and with `pause_decay` it does not decay. Roar of the Stands (+100), Molten Vigil (+50), Sink Beneath (−100, paused). Not on `Enemy`; changes something |
| `Interrupt` | `lockout_ms` | Interrupts a timed cast and locks the target out of that spell's school for `lockout_ms` (the interrupter's, [ADR 0107](decisions/0107-spell-schools-and-lockouts.md)); other schools stay castable, a schoolless cast locks nothing, and a second lock on a school keeps the longer time. `Enemy` only |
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
| `Conditional` | `condition`, `then`, `else` (optional) | When the spell lands, `then`'s effects if the condition (§5) holds for its caster and target, else `else`'s. Branches hold no `Conditional` and no `Interrupt`; `then` is not empty ([ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md)) |

**Finishers and own schools** ([ADR 0108](decisions/0108-resource-systems.md), [ADR 0107](decisions/0107-spell-schools-and-lockouts.md)): on a `spend_all` ability, `Damage`, `Heal` and `DamageOverTime` take `per_spent` (0 to 4,000 per point; `amount` may then be 0): the amount, or each pulse, grows by `per_spent` times the points spent, in integer maths (Quiet Severance, Hollow Rend, Feast of Fear). `Damage` and `DamageOverTime` may name their own `school` (decided 2026-12-12), over the ability's, and so may `DamageTaken` (for its dispel rule only: Crucible Blow's Magic debuff after its weapon blow, the Sunwarden's decision 2026-12-13): an effect in a school of its own that is not physical is no weapon blow (a parry sees only the blow), and the dispel physical test reads its school; the cast's lockout and beat stay the ability's school (Crucible Blow: a Physical weapon blow, then a Radiant hit).

`Damage` and `Heal` take an optional `scale = { per_aura, auras, max }`: the amount grows by `per_aura` for each ability in `auras` (each leaving an aura, listed once) whose aura the caster has on the target, at most `max` (from `amount` to 4,000,000). Example, 4,200 plus 900 per Blight or Hobble, at most 5,700:

```toml
effects = [{ type = "Damage", amount = 4_200, categories = ["Poison"], scale = { per_aura = 900, auras = ["blight", "hobble"], max = 5_700 } }]
```

A spell's **leaves** are its effects with each `Conditional` replaced by its `then` effects and then its `else` effects; an aura's effect index on the wire is its place among the leaves.

Amounts are 1–4,000,000 (a periodic effect's total too); health and amounts are 32-bit and the math saturates, so the cap keeps every sum far from overflow ([ADR 0094](decisions/0094-health-at-scale.md)). Write them against the 30,000 reference pool: 7,500 is a quarter of a fighter's health. `Summon` is §4.4 (slice 1.10b; `GenerateResource` became gain rules and `GainResource`, slice 1.9); `Absorb` is `Shield` (§4.5).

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

### 4.4 Summoning

Implemented in slice 1.10b ([ADR 0110](decisions/0110-summons-and-pet-ai.md), proposed). A class file lists the units its abilities raise in `[[units]]`; every class's units form one registry, in file order (a unit's number on the wire). A unit's `attack.reach_mm` is millimetres or `"melee"`, combat.toml's `melee_reach_mm` put in its place as the data loads (the user's decision 2026-12-14: summons fight at melee reach, as fighters do).

```toml
[[units]]
id = "ghoul"
name = "Ghoul"
health_percent = 20          # of `summons.reference_health` (combat.toml)
damage_taken_percent = 0     # its own damage taken, within modifier_limits
speed_percent = 100          # of a fighter's walking speed
lifetime_ms = 20_000
cap = 4                      # most one owner has at once (1–12)
cap_raised_by = [{ ability = "gravetide", add = 2 }]  # while the owner bears its aura
leash_mm = 30_000            # how far from its owner it fights
follow_mm = 3_000            # how close it keeps to its owner, idle
model = "ghoul"              # a visual id for the client
school = "Necromancy"        # or "None"
attack = { reach_mm = "melee", swing_ms = 1_500, damage = 600, categories = ["Pet"] }   # reach: millimetres or "melee"
guard = { percent = 40, stage = "AfterReductions", range_mm = 10_000 }   # optional (§4.10)
```

`guard` (optional; not on a mirror or an untargetable unit): units of this kind guarding an ally within `range_mm` (1 to the longest range) of it take `percent` (1–100) of each blow on it between them, split evenly among an owner's guards of the kind ([ADR 0113](decisions/0113-links-and-bonds.md)).

`combat.toml` holds `[summons]`: `reference_health` (a unit's `health_percent` is of it) and `max_per_team` (living summons a team may have, 0–19, so the roster stays within 44 places).

Effects:

- `{ type = "Summon", unit, count = 1, at = "Caster" | "Target" | "Point", cost, min_total = 0 }` raises `count` units beside the caster, beside each unit the ability reaches (an area raises one beside each enemy hit, up to its cap) or at a `Ground` spell's point. Past the unit's cap the owner's oldest of the kind is replaced; past `max_per_team` the owner's oldest summon of any kind (with none, nothing rises). Summons rise only in matches. `cost = { resource, amount }` (a resource of the class) is paid by each unit as it rises; one its owner cannot pay for does not rise and replaces nothing. With `at = "Target"` and an area, `min_total` is the fewest that rise in all when the area picks anyone, the extras beside the first unit picked (Reaper's Crescent: one beside each enemy hit, two if it hits one, each for 1 Soul).
- `{ type = "CommandSummons", unit, order = "Attack" | "Guard" | "Hold" | "ByTarget", duration_ms, swing_percent = 0, max, within_mm }` gives the caster's living units of that kind (at most `max`, only those within `within_mm` of the target, nearest the target first) an order for `duration_ms`: `Attack` an enemy target (an `Enemy` ability), swinging `swing_percent` faster; `Guard` an ally (a `Friendly` or `FriendlyNotSelf` ability), keeping to it; `Hold` an enemy, standing on it without swinging (Clutching Dead's grapple); `ByTarget` a companion only: Harry an enemy, Guard an ally, Heel on the caster (Send the Hound, an `EnemyOrFriendly` ability). A companion's order with `duration_ms = 0` lasts until another ([ADR 0111](decisions/0111-companion-relays-and-mirror.md)). With `mark = true` (a timed `Guard` only) the ally bears a mark, an aura of the ability's dispel type, for the order's duration, and the order ends for the caster's units guarding it once the mark goes, purged, run out or pushed out (Grave Wardens, [ADR 0110](decisions/0110-summons-and-pet-ai.md) amended, `RULES_VERSION` 43).

An ability's `summons = { unit, at_least = 0, consume = 0, consume_all = false, share = false }` needs at least `at_least` of the caster's living units of that kind (else it is refused, `NoSummons`) and spends `consume` of them (or every one), nearest the caster first, as it is cast; such an ability is instant. A `PerSummon` shield scale counts the units the cast spent, as they stood when the tick began (one killed in the same tick counts, then dies). With `share = true` (a `Self` ability without an area), its effects on the caster land on each of the caster's living units of that kind too (Funeral March). The conditions `CasterSummons` and `SummonWithin` (§5) test the caster's units in a `Conditional` or an area's `filters`: Clutching Dead's longer stun with a Ghoul near, Grave Wardens' Ghoul that rises when there is none.

Summons are fighters of their owner's team: they are targeted, take area effects and count for area caps, take crowd control with their own diminishing returns, and their claws are `Source::AutoAttack` blows of the unit's categories. They have no spells, resources or cooldowns. The pet AI: an order first; else the enemy its owner chose (cast at), last cast at, or swings at; else the nearest enemy player, then the nearest enemy summon, within `leash_mm` of its owner; never an enemy its owner holds under a fear or an incapacitate, and, unless ordered to attack it, none under any control that damage breaks; with none, back to its owner. They die with their owner, dissolve at the end of their lifetime (`Despawned`, not `Died`), and never decide a round. The gain triggers `OnPetHit` (a claw of one of the fighter's summons that struck an enemy) and `OnPetDeath` (one killed by an enemy) are live.

**Companions** (slice 1.10c, [ADR 0111](decisions/0111-companion-relays-and-mirror.md), proposed). A unit with `companion = { regrow_ms, area_taken_percent = 0 }` (and `lifetime_ms = 0`, `cap = 1`, no `cap_raised_by`) is its owner's persistent companion. A class passive `{ type = "Companion", unit }` (at most one a class) raises it as the round starts; a `Summon` may raise one too. It takes `area_taken_percent` instead of its `damage_taken_percent` from a blow of a spell with an area; killed, it keeps its place and stands again beside its owner `regrow_ms` later (`Regrown`); gone without dying (its owner fell, it was consumed or replaced) it does not. Unordered it heels: follows its owner and bites the nearest enemy engaged with its owner within the owner's melee reach. Harried at an enemy (`Attack`), it lets go once that enemy is past `leash_mm` from its owner; guarding an ally who falls, it returns to heel.

**Relays.** An ability's `relay = { unit, mode = "Always" | "Fallback", range_mm = 0 }` resolves through the caster's companion (`unit`, a companion). `Always`: range and sight are measured from the companion, which must stand in control (not stunned, incapacitated or feared), else the cast is refused, `NoCompanion`; on a `Self` ability `range_mm` (the ability's) is how far the companion may be (Trade Ground). `Fallback`: the caster's own range and sight first, else the companion's within `relay.range_mm` (Through the Hound). A relayed `AroundCaster` area is centred on the companion (Pack Oath; a `Fallback` one on the caster while it is down). Not on `Ground` abilities. Companion moves (§4.8) need a relay.

**Mirrors.** A unit with `mirror = { percent, abilities, categories }` and `untargetable = true` (no one, enemy or ally, can target it or pick it in areas) rises with `at = "Target"` bound to that target (Umbral Double): it neither moves nor swings, and each `Hit` of one of its owner's `abilities` (each dealing direct damage) on that target is followed by its own `Hit` of `percent` of the dealt damage, of the mirror's own `categories` (Umbral Double's Shadow: an immunity to them refuses the copy, `Immune`, and the target's taken modifiers for them apply to what a link moves; amended in Nightblade step a). An area's blow is repeated only on the unit its cast names (Twilight Reel's main target). It fades when the target is down or farther than its `leash_mm` from the owner.

Since slice 1.13a (§4.11): auras refreshed by claws (Hollow Brand) and a bite that slows (Harry) are `OnPetHit` procs; an aura-end trigger (Sink to the Roots) is an `OnExpire` proc; `HealingDone { companion_down = true }` holds while the companion waits to regrow.

### 4.5 Shields and Modifiers

Implemented in slice 1.4 ([ADR 0103](decisions/0103-shields-and-modifiers.md)).

**The pipeline.** Damage: base (with its count scale) → the dealer's damage done (its auras whose filter passes, plus passives; summed, clamped) → the taker's damage taken (filtered, summed, clamped) → the dealer's Ruin ([ADR 0165](decisions/0165-ruin.md)) → crit (the dealer's stat points, and the global chance when enabled) and resilience when enabled → the taker's defense ([ADR 0168](decisions/0168-stat-points.md); a part a link moves meets its receiver's defense, not the struck unit's) → shields → health. Healing: base → the healer's healing done (auras with their missing-health bonuses, plus passives; summed, clamped) → the target's healing taken (every increase and every reduction summed, like damage taken, then clamped: they all stack, the user's decision 2026-12-12) → health. Modifiers read the state before the tick's damage.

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

Implemented in slice 1.5 ([ADR 0104](decisions/0104-immunity-break-free-and-parry.md)).

**Immunity.** An `Immunity` is a buff aura for `duration_ms` whose rules join those of every other immunity on the bearer. `to` lists what it is immune to: `Damage` (every blow, pulse and swing deals nothing), `Harmful` (every new harmful effect from an enemy: its debuffs, crowd control and slows included, its interrupts and shield strips, and its refreshes), `Control` (every crowd control), `RootsAndSlows` (roots and slows) and, since slice 1.7, `Displacement` (an enemy's knockbacks, pulls, teleports and swaps, §4.8; `Harmful` and `Control` refuse those too); `category` makes blows of that one damage category deal nothing (not with `Damage`). A refused blow sends `Immune` instead of a `Hit` (so no shield drains and no incapacitate breaks); refused crowd control sends `ControlResisted` with reason `Immune` and counts no diminishing returns; another refused effect sends `Immune`. Effects already on the bearer keep running; buffs and the bearer's own effects always land. An immunity needs `to`, a `category` or `untargetable`. Its other rules:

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

Implemented in slice 1.6 ([ADR 0105](decisions/0105-dispels.md)); the kit rules are in `docs/classes/TEMPLATE.md` ("Dispels").

**Dispel types.** Every aura has one: `Magic`, `Poison`, `Curse`, `Bleed`, or `None` when nothing may take it. The ability names it (`dispel`) for all its auras, and an effect that leaves an aura may name its own (`dispel = "None"` on a healing reduction in a Magic ability). A debuff may be any of the five, a buff only `Magic` or `None`. The loader refuses:

- a physical or martial ability's type other than `None` or `Bleed`. Physical or martial means `weapon = true`, `Physical` damage (direct or over time) or a `school` marked `physical = true` in `combat.toml` (§3, [ADR 0107](decisions/0107-spell-schools-and-lockouts.md)), so a martial shout, stance or damage-free stun is recognised by its school. Bleeds are the one physical exception;
- a healing reduction (a negative `HealingTaken`) with any type but `None`; the rules also treat every healing reduction as `None`.

**Cleanse** (helpful, on a friend, untargetable friends included). It takes a debuff when its type is not `None` and:

- its type is in `types`, or it is damage over time of one of `categories`, or, with `roots_and_slows`, it is a root or a slow (a negative `MovementSpeed`), whatever its type;
- a bleed only when `types` names `Bleed`: a cleanse of every other type, or of the `Blood` category, leaves bleeds;
- crowd control (stun, incapacitate, fear, silence, root, disarm) follows its type like any debuff, so a Magic stun is cleansed and a physical stun never is; `include_control = false` leaves crowd control (a root still goes to `roots_and_slows`).

It takes at most `max` (all without it). When `max` leaves some of its matches behind it picks which at random (the user's decision, 2026-12-12) from the match's seeded random, the one crits roll from: the same seed, tick, caster, target and spell always take the same auras, on every client and in replays (the spell counts by its data id, not its index, so adding abilities to the data never changes a draw: `RULES_VERSION` 35); when it can take them all it does, newest first. `order = "Newest"` or `"Oldest"` takes them in that order instead (landing order, a refresh keeping its place). It acts after the tick's auras land, so a debuff landing in the same tick goes too. Each aura taken sends `AuraRemoved` (`Dispelled`) then `Dispelled`, and fires `on_each`: `{ to = "Bearer" | "Caster", effects = [...] }` with a `Heal` (no `scale`) or a `GainResource` (to the `Caster`), once per aura. Clearwater Rinse is `{ type = "Cleanse", types = ["Magic", "Poison", "Curse", "Bleed"], roots_and_slows = true, max = 3, on_each = [...] }`; Purging Salts `categories = ["Poison", "Nature"]` and a second `Cleanse` with `roots_and_slows = true, max = 1`.

**Transfer.** With `transfer_percent` (a `FriendlyNotSelf` ability without an area) the cleanse moves what it takes onto its caster: the aura keeps its spell, effect and original caster (who stays its source), with `transfer_percent` of its remaining time (rounded down; 0 ends it). A move sends the removal events on the friend, then `AuraApplied` (or `AuraRefreshed`, the longer time kept, when the original caster's same aura is already there) on the caster. Nothing moves onto a fallen caster, and an aura the caster's immunity would refuse is not taken. With `include_healing_reduction = true` a transfer takes healing reductions too (picked with the rest, within `max`): it is a transfer, not a dispel, so a healing reduction stays `None` and no plain cleanse or purge takes it; the flag needs `transfer_percent` (decided 2026-12-12). Shoulder the Wound ("non-control effects", healing reduction included): `{ type = "Cleanse", types = ["Magic", "Poison", "Curse", "Bleed"], include_control = false, max = 2, transfer_percent = 50, include_healing_reduction = true }`.

**Purge** (harmful, on an enemy). `types` names the buff types it takes (`Magic`: a buff is `Magic` or `None`). `priority` lists tiers once each: `Shields`, `HealsOverTime`, `Buffs` (every buff). It takes from the first tier until it is empty, then the next, at most `max` in all (every listed one without it); within a tier it cannot take in full it picks at random as a cleanse does (decided with the cleanse rule, 2026-12-12; `order` as for a cleanse). Purges act before the tick's blows, so a stripped shield absorbs nothing; each sends `AuraRemoved` (`Dispelled`) and `Dispelled`, a shield fires its `on_removed`, and `on_each` (to the `Caster` only) fires per aura. An enemy immune to harmful effects refuses it (`Immune`). Every Magic shield, then one other buff at random, is two purges (the fixture's `test_guardbreak`):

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

### 4.8 Movement

Implemented in slice 1.7 ([ADR 0106](decisions/0106-movement.md)); matrix rows M03 and M27–M31.

**Timed moves.** A knockback, pull, charge, leap or dash moves its unit along the ground over time: each tick it goes one step toward its goal, walked in pieces of at most 200 mm (as a teleport's path is, so a 4 m step never passes through a 650 mm wall or a 1 m pillar), sliding along the faces of walls and pillars it grazes, and ends on arrival, when a piece makes less than half its length (a wall or a pillar stops it), or when its time runs out (at most 3 s). Its pace is `speed_mm_per_s` (1,000–120,000, the step `speed / 30` per tick) or `duration_ms` (whole ticks, at most 3,000: the move covers its full length in that time), exactly one of them, and no path may take longer than 3 s or go faster than 120 m/s. The move lives on the unit (in its state, the state hash and the snapshot), so a restore continues it exactly. While it lasts:

- the unit's own walking, jumping and fear running are ignored, and it counts as moving, so a cast that needs stillness is interrupted (`Moved`) and one may only be cast if `cast_while_moving`;
- zones see its position each tick, so it enters and leaves them on the way (their `Enter`, `FirstEnter`, `Inside` and `Leave` rules fire as for walking);
- a root that lands as or after the move begins does not stop a knockback or a pull (Chain Haul pulls, then roots); crowd control marked `after_move` that the same cast puts on the moved unit gets the move's planned ticks added when the move starts, so it lasts its full time after the landing (Chain Haul's 1 s root; a resisted move adds nothing, and a wall that ends the move early leaves the extra time on); a charge, leap or dash whose ability a root stops (`blocked_by_root`, the default for them) ends where it is when a root or lost control holds its unit;
- a new timed move replaces it; a teleport ends it; death ends it.

**Knockback** (`from`): straight away from the caster, from the area's centre (an `AtPoint`, `AroundTarget` or zone centre; the caster's position otherwise), or along the caster's facing (Rolling Breaker's line). **Pull** (`to`): toward the caster ending `stop_mm` short of it, to the point `stop_mm` in front of the caster (Chain Haul), or toward the area's centre ending `stop_mm` short (Seam Collapse, Dragging Eddy's `End` rule); at most `distance_mm` either way. A zone's knockback or pull may sit in any rule but `Inside`.

**Charge:** the goal is the target's position each tick less `stop_mm`, so it follows a target that runs; at a speed it runs until it arrives (at most 3 s); it ends at once if the target falls or turns untargetable to it. **Leap** (`Point`): to the cast's ground point along the ground path; walls and pillars stop it (the arena has no low obstacles, so "over low obstacles" adds nothing yet). **Leap** or **Dash** (`Movement`): `distance_mm` in the direction the caster walked this tick, else along its facing (`standing = "Facing"`) or straight back (`"Backward"`, Censer Vault). With `untargetable`, enemies cannot target the unit while it flies (as an untargetable immunity, §4.6). Its landing damage is a separate telegraph: Vaulting Strike's circle is the ability's `AtPoint` area with `delay_ms` equal to the flight; Censer Vault's smoke is an `AroundCaster` zone, placed at the take-off point.

**Teleports** land at once, as far as walls let them from where the traveller starts (never inside a wall or a pillar): `Point` at the cast's ground point (already checked for open floor and sight), `Forward` `distance_mm` along the caster's facing (Stepthrough's fallback), `BehindTarget` `offset_mm` behind its target's back, turning to face it wherever it lands (Shadeslip), `BesideTarget` `offset_mm` from its target toward the caster (to an ally). When walls leave no room there for the two bodies apart (a target with its back to a wall), it lands on the target's left or right flank, else on the caster's side, else wherever has the most room; it never lands on the target. `TeleportTarget` puts the target `offset_mm` in front of the caster (Misplace until Tears exist, slice 1.14). `Swap` trades the caster's and its target's places. With a relayed companion ([ADR 0111](decisions/0111-companion-relays-and-mirror.md)): `Leap { to = "Target", stop_mm, by = "Companion" }` leaps the companion to the target, `stop_mm` short (Bowl Over); `Teleport { to = "Companion", offset_mm }` puts the caster beside its companion (a `Self` ability); `Swap { with = "Companion" }` trades the caster's and its companion's places (a `Self` ability); with no companion in control they do nothing. Every teleport and swap puts each unit it moves, caster, target, ally or companion, on the floor where it lands: momentum, any timed move and any jump are over, and the unit may jump again on the next tick (the user's requests of 2026-12-15 for Shadeslip and 2026-12-18 for all of them, rules version 55; no option). Teleports and swaps are usable while rooted unless `blocked_by_root = true`; a charge, leap or dash is refused while rooted (`Rooted`) unless `blocked_by_root = false` (Ashen Flight, which also carries `RemoveControls { controls = ["Root"] }`), and while a timed move still carries the caster (`Moving`).

**Diminishing returns and immunity** (M03, M31). An enemy's knockback, pull, `TeleportTarget` or swap counts toward the target's `Displacement` diminishing returns (§8.1): the second within the window moves it half as far (a timed move's goal and length halved, its pace kept; a teleport lands halfway, or as near it as the walls allow, walked there from its full landing and from where the target stood, the nearer kept: never inside walls around that point, a building's interior), the third not at all (`DisplacementResisted`, reason `Diminished`). **Roots stop knockbacks and pulls** (the user's decision, 2026-12-12): a unit that held a root as the tick began is not moved by anyone's knockback or pull, a friend's included (`DisplacementResisted`, reason `Rooted`), which counts no diminishing returns; a pull's own `after_move` root lands in the same tick and so does not refuse it. Teleports and swaps, an enemy's included, still move a rooted unit. Displacement immunity (`Immunity { to = ["Displacement"] }`, Hollow of the Wave), crowd control immunity and harmful immunity refuse it (`DisplacementResisted`, reason `Immune`) and it counts nothing; a refused move still lets the ability's other effects land (Misplace's root under its own diminishing returns). A friend's pull, teleport or swap and the caster's own moves count neither. A charge counts none (it moves the caster).

**Order.** Moves are queued as the tick's casts resolve and applied after its damage and auras, in queue order (completed timed casts, then new casts, each by actor index), so command order never changes them; each reads the positions as they stand when it applies (after the tick's steps of timed moves and walking), and a unit that fell this tick is not moved. Each sends `Displaced` (`actor` the caster, `target` the unit moved, `from`, `to` its goal); a swap sends one per unit. A hub's training enemies stand on their posts ([ADR 0075](decisions/0075-training-dummies-stand-still.md)): nothing moves them, a swap with one does nothing, and no `Displaced` or diminishing returns is recorded.

**Minimum range.** `min_range_mm` (§2) refuses a target or ground point too near (`TooClose`): a charge or leap needs its run-up. The reticle shows such a point as invalid.

```toml
# Broadside: a 120° cone, 5 m straight back, at most 3 enemies.
effects = [{ type = "Knockback", from = "Caster", distance_mm = 5_000, duration_ms = 300 }]
# Chain Haul: pulled 2 m in front of the caster over 0.3 s, then rooted
# for 1 s from the landing.
effects = [
  { type = "Pull", to = "CasterFront", stop_mm = 2_000, distance_mm = 25_000, duration_ms = 300 },
  { type = "ApplyCC", category = "Root", duration_ms = 1_000, after_move = true },
]
# Ashen Flight: 14 m over 0.5 s, untargetable, usable while rooted.
effects = [
  { type = "Dash", distance_mm = 14_000, duration_ms = 500, untargetable = true, blocked_by_root = false },
  { type = "RemoveControls", controls = ["Root"] },
]
# Shadeslip (target_type = "EnemyOrFriendlyNotSelf"): 1.5 m behind the
# target, facing it, on the ground even when cast mid-jump.
effects = [{ type = "Teleport", to = "BehindTarget", offset_mm = 1_500 }]
# Headlong (range_mm = 25_000, min_range_mm = 8_000): a charge with a run-up.
effects = [{ type = "Charge", stop_mm = 1_500, speed_mm_per_s = 30_000 }]
```

### 4.9 Stealth

Implemented in slice 1.11 ([ADR 0112](decisions/0112-stealth.md)).

A `Stealth` aura hides its bearer from every enemy farther than `detection_mm` (centre to centre; the edge sees): such an enemy cannot cast at it (`Untargetable`; a timed cast at it fails as it would complete), its weapon passes it by and drops its engagement, its summons leave it alone, server-side bots ignore it, and the server sends that enemy nothing of where it is or what it does, nor what an area or ground zone does to it (each recipient's own view; [ADR 0112](decisions/0112-stealth.md)). The bearer's own ground zones stay visible to everyone. An enemy within the radius sees it (the client draws a shimmer) and may target it; teammates and spectators always see it. Areas still reach it (a hit after its grace breaks it). Entering stealth drops every enemy's aim at the bearer, near or far: their weapon engagements with it, their summons' focus and attack or hold orders on it, their selection of it (on the clients), and their casts at it then under way, which fail `Untargetable` as they would complete. An enemy within the radius may target it again afterwards. A stealthed weapon does not swing. Movement is `speed_percent` slower, as a slow.

It lasts `duration_ms` (absent: until broken, at most the round) when drawn out of combat and `combat_duration_ms` when drawn in combat. A player's fighter is **in combat** for `resources.out_of_combat_ms` after it dealt damage to an enemy or took damage from one, or put crowd control on an enemy or had an enemy's put on it, or while its summon or companion did or suffered either; healing or strengthening a friend in combat holds it there as long as that friend ([ADR 0191](decisions/0191-regeneration-in-and-out-of-combat.md); summons themselves never are); this timer is hashed and on the wire. It breaks (`AuraRemoved`, `Broken`) when its bearer:

- uses a hostile ability (at an enemy, or whose area reaches enemies), unless the ability `keeps_stealth`: a timed one as it starts;
- deals damage to an enemy, unless it is damage over time (Hollow Rend works on while the Nightblade resets) or comes from an ability that `keeps_stealth`;
- takes damage from an enemy, a shield taking it or not, once `grace_ms` has passed since it was put on (its own or a friend's damage never breaks it).

The instant hostile ability whose use breaks stealth is an **ambush**: an `AmbushDamage` passive raises its damage (its percent adds to the blow's other damage-done modifiers, the sum within `modifier_limits`), and `OnAmbush` gain rules fire. A timed cast breaks stealth as it starts and is no ambush; an ability that keeps stealth is never one. Draw the Veil, Shroud the Eyes and Dusk Verdict:

```toml
# Draw the Veil
cooldown_ms = 0
combat_cooldown_ms = 120_000
effects = [{ type = "Stealth", combat_duration_ms = 6_000, detection_mm = 2_500, grace_ms = 1_000, speed_percent = -15 }]
# Shroud the Eyes
cast_time_ms = 1_500
keeps_stealth = true
instant_in_stealth = true
# Dusk Verdict
effects = [{ type = "Conditional", condition = { type = "Any", conditions = [{ type = "CasterBehind" }, { type = "CasterStealthed" }] }, then = [{ type = "Damage", amount = 5_280, categories = ["Physical"] }], else = [{ type = "Damage", amount = 3_960, categories = ["Physical"] }] }]
```

### 4.10 Links and Bonds

Implemented in slice 1.12 ([ADR 0113](decisions/0113-links-and-bonds.md), proposed).

A `Link` effect puts a helpful aura on each unit its ability reaches; the caster is the link's other end. Its parts:

- **Bond**: `one_per_caster` keeps the caster's link of that ability on one unit (a cast on another moves it: `AuraRemoved`, `Cancelled`). With `leash`, it breaks (`Broken`) once its ends have stood farther apart than `range_mm` for `break_ms`, and as its caster falls.
- **Redirect**: `percent` of each blow on the bearer goes to the caster or its companion, taken before the bearer's modifiers and shields (`BeforeReductions`; the receiver's own damage-taken applies, and the dealer's damage-done) or after them (`AfterReductions`). A summon's `guard` share works the same for the ally it guards. All redirects and guards on one blow together move at most `[links] max_redirect_percent` (combat.toml) of it.
- **Share**: a blow on a bearer is split evenly across every living bearer of the same caster's link within `reach_mm` of the struck unit, after the struck unit's reductions; the remainder of the division stays on the struck unit.
- **Echo**: the caster's heals on one bearer (direct or over time) heal each other bearer in reach for `echo_percent` of the amount after the caster's healing-done (the healed bearer's healing-taken does not shrink it), each through its own healing-taken.
- **Overheal**: healing past full on the bearer flows to the caster, and on the caster to the bearer.

A heal of a spell with a health cost never reaches its caster (Lifeprice): not through a link, not directly (Communion of Blood heals the allies it links, not the Bloodbinder), and its ground zone gives the caster no place (rules 46, ADR 0113 amended). An ability with `heals_caster` (Crimson Font since rules 61, the user's request of 2026-12-21) is exempt: its heals reach its caster and its zone gives the caster a place. Under a `pay_health_in` buff the spell is paid in the resource and its heals may reach the caster directly and through links; a zone reads the ability's data cost. Moved damage or healing never moves again. A unit's own blow on itself is never moved, and a never-lethal blow fells none of its receivers. A link lasting until broken shows no clock on its frame. Each moved part is a `Transferred` event before the receiver's own `Hit`, `Immune` or `Healed`, credited to the dealer or healer; shields and immunity on the receiver apply to its part. The order in a blow: before-stage redirects, then modifiers, crits and resilience, then after-stage redirects and guards, then the share, then each unit's shields.

`SwapHealth` swaps the caster's and the target's health (or their shares of maximum health) after the tick's damage and healing, each clamped to its own maximum and never below 1; shields stay, and what either loses counts for `OnHealthLost`. A `Damage` effect's `leech_percent` heals the caster for that share of the blow after reductions, before shields. `BondPartner` abilities go to the caster's bond partner.

```toml
# Kinbond
target_type = "FriendlyNotSelf"
effects = [{ type = "Link", leash = { range_mm = 40_000, break_ms = 3_000 }, one_per_caster = true, redirect = { percent = 20, stage = "BeforeReductions", to = "Caster" }, overheal = true }]
# Communion of Blood (with an area around the caster, allies)
effects = [{ type = "Link", duration_ms = 8_000, share = true, echo_percent = 40, reach_mm = 40_000 }]
# Exchanged Hearts
effects = [{ type = "SwapHealth" }]
# Threadwalk
target_type = "BondPartner"
effects = [{ type = "Teleport", to = "BesideTarget", offset_mm = 1_500 }]
```

### 4.11 Procs and Ability Modifiers

Implemented in slice 1.13a ([ADR 0114](decisions/0114-procs-and-modifiers.md), proposed).

A `Proc` effect is an event trigger: an aura for `duration_ms` on the unit the ability reaches, or, without `duration_ms` in a `passive = true` ability named by a class passive `{ type = "Proc", ability }`, always on. Each event of its kind fires its `effects` once:

| `on` | Event | Bearer | Other unit |
|---|---|---|---|
| `OnHitTaken` | an enemy blow strikes the bearer (a shield taking it or not) | struck unit | dealer |
| `OnDamageDealt` | the bearer's blow strikes an enemy | dealer | struck enemy |
| `OnParry` | the bearer parries a blow | parrier | attacker |
| `OnControlLanded` | the bearer's crowd control lands on an enemy (not refused or diminished to nothing) | caster | enemy |
| `OnInterrupt` | the bearer interrupts an enemy cast | interrupter | stopped caster |
| `OnPetHit` | a swing of one of the bearer's summons strikes an enemy | owner | struck enemy |
| `OnExpire` | its own aura runs out of time (not a dispel, a break or a cancel) | bearer | bearer |
| `OnBeat` | the world's clock: every tick its `cooldown_ms` divides, after the first (a passive's only; 2026-12-21, Arterial Surge) | bearer | bearer |

Filters: `abilities` (the event's spell), `category` (the blow's own damage effect deals it, or the swing's kind), `direct` (no damage over time), `units` and `order` (`OnPetHit`), `while_aura` and `unless_aura` (on the bearer). `cooldown_ms` is an internal cooldown per bearer (for `OnBeat`, the beat itself); `once_per_unit` fires once per other unit for each aura, starting over when the aura is refreshed. `to` is `Bearer` (default), `Other`, `LowestHealthAlly` (the living friend within `range_mm` of the bearer, not the bearer, with the lowest share of health after the tick's damage; the bearer when none), or `LowestHealthAllyNotSelf` (the same friend, but never the bearer: with none in reach the proc does not fire, its internal cooldown unspent; Sun Tithe since the user's decision 2026-12-14, rules version 40). Effects: auras, `Heal`, `GainResource` (to the proc's caster), `RefreshAura`, `ReduceCooldown`, and shields, which may take `scale = { type = "Trigger", percent }` of the blow that fired them (absorbed part included); an `OnExpire` proc fires only heals, gains and helpful auras, and may hold `Teleport { to = "Companion" }`, which needs the proc's `range_mm` (the companion must stand that close, else the bearer stays). No damage (direct or over time), moves, procs or ability modifiers, except (not on `OnExpire`) a `consume` `ModifyAbilities` on the bearer with no `cooldown_ms` of its own (2026-12-21, Arterial Surge): what a proc fires never fires a proc, so procs go one level deep. Procs answer the tick's events once, after shields drain and before health falls, and what they fire lands the same tick (an `OnExpire` proc as its aura ends). A bearer the tick's damage fells fires nothing.

A `ModifyAbilities` buff changes its bearer's own abilities while it lasts: those in `abilities` or carrying one of their `tags` (an ability's `tags`, lowercase words; every ability when it names neither). `instant` casts them at once; `amount_percent` changes their direct damage, heals and shields (not what their procs fire); `cost_percent` their resource costs (`resource`: only that one's; summed, rounded down); `cooldown_ms` replaces their cooldown when shorter, and cuts a running one to it as the buff lands (never for an ability with charges, which keeps its own recharge; naming one is an error); `splash = { radius_mm, max_targets, percent }` repeats a single-target cast's damage at `percent` on the nearest other enemies within `radius_mm` of its target; `pay_health_in = { resource, per_percent }` pays a health cost in the resource instead (`per_percent` per 1% of `summons.reference_health`, rounded up), before cost changes. `consume = true` (needs `abilities` or `tags`): the first of its abilities its bearer completes spends it (`AuraRemoved` `Consumed`), that cast still changed by it; one landing or refreshed in the same tick waits for the next cast (2026-12-21). A `Conditional` whose condition is `{ type = "Empowered" }` takes its `then` branch while such a buff names the ability.

Cooldowns: `charges` (2 to 5) holds that many uses, each recharging over `cooldown_ms` one after another; `shared_cooldown = { abilities, ms }` makes those abilities wait at least `ms` as it is cast (one with charges has none for that long); `refund_on_kill = { within_ms }` gives back its resource cost if its enemy target dies that soon; `free_at_aura = "id"` lets one cast at a unit bearing the caster's aura of that ability go free of the cooldown, neither waiting for it nor starting it, whether or not it is cooling down (rules 52, ADR 0114 amended 2026-12-16) (once per aura; a refreshed aura allows another), leaving the cooldown running. `ReduceCooldown { abilities, by_ms | reset = true }` shortens or ends cooldowns (every charge back) of the unit it reaches, on a `Self` ability or in a proc.

Gain rules (§4.3): `per_second` caps what one rule grants in a second of the match clock (before `ResourceRates`; one such rule a resource); `from_aura = "id"` counts only blows from a dealer bearing the fighter's aura of that ability (`OnDamageTaken`, `OnSwingTaken`, `OnWeaponBlowTaken`).

What the rules remember for these (internal cooldowns, units fired on, free casts spent, refunds waiting, a capped second) is each fighter's ledger: in the state hash, never in a snapshot (a player who joins again is told its spent free casts, `FreeCastsSpent`).

```toml
# Sun Tithe (a passive ability named by { type = "Proc", ability = "sun_tithe" })
effects = [{ type = "Proc", on = "OnDamageDealt", category = "Radiant", to = "LowestHealthAllyNotSelf", range_mm = 12_000, unless_aura = "molten_vigil", effects = [{ type = "Shield", amount = 0, duration_ms = 8_000, scale = { type = "Trigger", percent = 20 }, stack = "Add", max_percent = 20 }] }]
# Quarantine Shroud
effects = [{ type = "Proc", duration_ms = 8_000, on = "OnHitTaken", to = "Other", direct = true, once_per_unit = true, effects = [{ type = "DamageDone", percent = -20, duration_ms = 4_000 }] }]
# Plague Bell
effects = [{ type = "ModifyAbilities", duration_ms = 8_000, resource = "Mana", cost_percent = -50 }]
# Shadeslip
free_at_aura = "shade_pact"
```

### 4.12 Channels

Implemented in slice 1.13b ([ADR 0115](decisions/0115-channels-and-casting-while-moving.md), proposed).

A `channel` turns a timed cast into a channel lasting its `cast_time_ms`. Its costs (health included), its cooldown and the GCD are paid as it starts, and nothing is refunded if it ends early. Its `effects` act `pulses` times, evenly, the last as it ends; each pulse picks its units again through the ability's `area`, so line of sight, range and caps are judged per pulse (a channel without an area must be `Self`). After a full run, and only then, `on_complete` acts once through the same area and the cast counts as completed (`CastCompleted`, `OnSpellCompleted` gains, beats). Gains on blows and heals, procs and stealth breaks follow each pulse's own events.

Each tick only its caster is checked: alive, not stunned, incapacitated, feared, silenced, locked out of its school, disarmed (a weapon blow) or unable to act, and still unless `cast_while_moving`. Target, range and conditions hold at the start only (Millwheel's "target within 6 m to start" is an `Enemy` ability with `range_mm = 6_000`). Interrupts end it and lock its school. Another accepted cast ends it (`Cancelled`) and goes off at once; a refused press leaves it running; within its last cast-buffer window a press is held as for any cast. `move_percent` slows its caster's walk while it lasts; `follow = false` keeps an area around the caster where the channel began. Validation refuses channels without a cast time, passive ones, and channels with `spend_all`, summons, a relay, `instant_in_stealth`, moves, a delayed or zone area, or an area around a summon; `ModifyAbilities { instant }` never makes one instant.

```toml
# Millwheel
cast_time_ms = 3_000
cast_while_moving = true
channel = { pulses = 4, move_percent = 70 }
area = { shape = { type = "AroundCaster", radius_mm = 6_000 }, affects = "Enemies", max_targets = 3 }
# Floodtide Canticle (its 20 Cadence: a gain rule { trigger = "OnSpellCompleted", abilities = ["floodtide_canticle"] })
cast_time_ms = 4_000
channel = { pulses = 8, on_complete = [{ type = "Cleanse", types = ["Magic", "Poison", "Curse", "Bleed"], include_control = false, max = 1 }] }
```

An area filter `{ type = "IsCastTarget" }` holds for the unit the cast names; where an area's filters name it the target takes the first place, so the cap never leaves it out. Only in an area's `filters` (in an `Any` or `All` too) of an ability cast at a unit, never in a telegraph or zone, or on its own as a `Conditional`'s `condition` on such an ability acting as it lands (no telegraph, zone or channel): the cast's target takes `then`, every other unit `else` (Twilight Reel, amended in Nightblade step a). Millwheel's area: `filters = [{ type = "Any", conditions = [{ type = "IsCastTarget" }, { type = "TargetHasAura", ability = "heel_cutter", own = true }, …] }]`. A channel runs on when its target dies or slips into stealth: its pulses pick their units through the area. Any press the cast path accepts ends it, an off-GCD one too (a proposed default).

### 4.13 Spreading and Consuming Damage over Time

Implemented in slice 1.13c ([ADR 0116](decisions/0116-spreading-and-consuming-damage-over-time.md), proposed).

An ability with `spread` is a strain. On every tick of the match clock that is a multiple of its pulse, for each caster in actor order, each enemy bearing the caster's debuffs of it (a carrier, in actor order) passes a copy to the nearest other living enemy within the reach and in sight that bears none (ties to the lower actor): one jump per carrier per strain per pulse, and new hosts pass it on from the next pulse. Jumps stop while `max_hosts` living enemies bear it. A direct cast at a new enemy while the cap is full moves the strain: it comes off the caster's last direct target (the unit it last cast the strain at, remembered in its ledger), or, when that unit no longer bears it, off the host with the least time left (ties to the lower actor), `AuraRemoved` reason `Replaced`, before the new target gets it; a recast on a host only refreshes. A copy keeps the carrier's time left and amount, at most `copy_max_ms` and the effect's own `spread_max_ms`; a copy of 0 is not made. Units immune to every copy, untargetable, or stealthed beyond the sight of every living unit of the caster's team are passed by, and a carrier hidden so passes nothing on; enemy summons carry and catch it (and hold places under the cap). A fallen caster's strains no longer spread. Each jump sends `Spread { actor, from, to, spell }` before the copies' `AuraApplied`, and counts for `OnStrainJump` gains. A cleanse, dispel or consume of one host takes only its copy.

`ModifyAbilities` takes `spread = { every_ms?, radius_mm? }` for the abilities it names (each with `spread`): a modified strain pulses on the shortest pulse and reaches the longest reach among its rule and its caster's modifiers; the cap never changes.

`ConsumeAura { ability, percent }` takes the caster's auras of `ability` that it counted off the target (`AuraRemoved` reason `Consumed`, after the tick's auras land; a target immune to the burst keeps them) and deals, at once, `percent` of the damage their pulses had left after this tick (this tick's pulse still lands), before modifiers, rounded down. The burst is a blow of the consuming spell in the strain's damage categories: the caster's and bearer's current damage modifiers, the cast's `amount_percent` and shields apply to it as to any blow (not those of the moment the strain was cast). Without the aura it does nothing, so the ability's other effects still land; a `conditions` entry (`TargetHasAura`) makes it unusable instead.

```toml
# Sallow Fever (Toxic Dart's debuffs)
spread = { every_ms = 3_000, radius_mm = 5_000, max_hosts = 3 }
# Plague Bell
effects = [{ type = "ModifyAbilities", duration_ms = 12_000, abilities = ["toxic_dart", "wasting_ague"], spread = { every_ms = 1_000, radius_mm = 8_000 } }]
# Caustic Rupture
effects = [{ type = "Damage", amount = 3_600, categories = ["Poison"] }, { type = "ConsumeAura", ability = "toxic_dart", percent = 150 }]
```

### 4.14 Ground Anchors

Implemented in slice 1.14 ([ADR 0117](decisions/0117-ground-anchors.md), proposed). A class file lists the anchor kinds its abilities open in `[[anchors]]`; every class's kinds form one registry, in file order (a kind's number on the wire).

```toml
[[anchors]]
id = "tear"
name = "Tear"
lifetime_ms = 15_000          # 1 ms to 60 s, whole ticks
cap = 2                       # most one owner holds at once
cap_raised_by = [{ ability = "seamrend", add = 1 }]   # while the owner bears its aura
model = "tear"                # a visual id for the client
```

A fighter holds at most four anchors of all kinds together (`MAX_FIGHTER_ANCHORS`); a kind's cap with every raise stays within it. Anchors are the owner's, lie on open floor, last their lifetime, and everyone sees them, both teams, a stealthed owner's included. A new anchor past its kind's cap (raised by the owner's auras at that moment, or by a raising aura landing on it the same tick) closes the owner's oldest idle anchor of the kind (`Replaced`); flaring anchors neither count toward the cap nor are replaced. Each anchor serves one cast per tick: one a cast used is passed over by later casts that tick. An owner that falls drops its idle anchors at the next tick (`Dropped`); flaring ones still act. The round's end clears them with the rest of the state.

Effects and the ability `anchor` rule:

- `{ type = "OpenAnchor", anchor = "tear", at = "Point" }` opens an anchor once per cast, at the ground point (`Point`, a `Ground` ability), the caster (`Caster`) or the target (`Target`, an ability cast at a unit). Only among the ability's own effects, at most once.
- `anchor = { kind, pick = "Newest", within_mm = 0, from = "Caster", consume = false, required = true }` on an instant ability: the owner's idle anchors of `kind` within `within_mm` (0: anywhere) of the caster or the target (`from = "Target"`). `Newest` takes the newest of those, `All` every one (only with an `AroundAnchors` area). Without one, a `required` rule refuses the cast (`NoAnchor`); `required = false` lets the ability fall back. `consume` closes what it used (`Consumed`). No line of sight is needed to an anchor.
- `{ type = "Teleport", to = "Anchor", distance_mm = 10_000 }` (a `Self` ability) lands the caster on the anchor its rule finds; with none, `distance_mm` forward, stopped by walls (0: stays). The anchor closes only if the caster moved.
- `{ type = "TeleportTarget", to = "Anchor" }` moves the target onto the anchor (no `offset_mm`), under the `Displacement` diminishing returns: halfway on the second step, not at all on the third, which leaves the anchor open (the ability's other effects still land).
- Area shape `{ type = "AroundAnchors", radius_mm }` (needs a rule): the area acts around each anchor the rule finds; a unit within reach of several counts once, by its nearest anchor (the older on a tie), the nearest units to their anchor first and `max_targets` over all of them, each in sight of its anchor. A `Pull` or `Knockback` with `from = "Centre"` uses that unit's anchor. With `delay_ms` (and `consume = true`) the anchors flare for the delay instead of a telegraph (no warning area), then act together and close.

```toml
# Score the Air (target_type = "Ground")
effects = [{ type = "OpenAnchor", anchor = "tear" }]
# Stepthrough
anchor = { kind = "tear", within_mm = 30_000, consume = true, required = false }
effects = [{ type = "Teleport", to = "Anchor", distance_mm = 10_000 }, { type = "RemoveControls", controls = ["Root"] }]
# Misplace
anchor = { kind = "tear", within_mm = 20_000, from = "Target", consume = true }
effects = [{ type = "TeleportTarget", to = "Anchor" }, { type = "ApplyCC", category = "Root", duration_ms = 2_000 }]
# Seam Collapse
anchor = { kind = "tear", pick = "All", consume = true }
area = { shape = { type = "AroundAnchors", radius_mm = 5_000 }, affects = "Enemies", max_targets = 3, delay_ms = 400 }
```

## 5. Conditional Casting

Implemented in slice 1.1 ([ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md)). A condition is a table with a `type`:

| Type | Fields | Holds when |
|---|---|---|
| `TargetHealthAbove` | `percent`, 1–99 | The target's health is above `percent` of its maximum (exactly `percent` does not hold) |
| `TargetHealthBelow` | `percent`, 1–99 | The target's health is below `percent` |
| `TargetHasAura` | `ability`, `own` (default `false`) | The target bears an aura of the ability; with `own = true`, one the caster cast |
| `TargetLacksAura` | `ability`, `own` (default `false`) | It bears none |
| `CasterHasAura` | `ability` | The caster bears an aura of the ability |
| `TargetStunned` | — | The target is stunned |
| `TargetLostControl` | — | The target is stunned, incapacitated or feared |
| `TargetSlowedOrRooted` | — | The target is rooted or slowed (a negative movement speed aura; a stealth's own slower walk is none). Chainsweep's larger Zeal |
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

Starting values, regeneration and decay are in the class file (§2.2); gains, finishers, health costs, thresholds and rate modifiers in §2.2, §3 and §4 ([ADR 0108](decisions/0108-resource-systems.md)). A fresh fighter (each round) starts at `start`, inside every decay's wait.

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
- ~~How ground-target positions are represented.~~ Decided in [ADR 0101](decisions/0101-ground-point-targeting.md): whole millimetres on the flat floor (`x`, `z`), validated for range, open floor and line of sight at the start and the end of a cast.
- Whether DoTs refresh, stack, or overwrite existing applications.
- How temporary shields stack.
- Whether failed secondary effects affect the rest of an ability.
- How interrupted casts interact with cooldowns.

## 8. Crowd Control and Diminishing Returns

Crowd controls: `Stun`, `Incapacitate`, `Fear`, `Silence`, `Root`, `Disarm`. Interrupt lockouts are a separate mechanic with no diminishing returns.

### 8.1 DR Behavior

Implemented in slice 1.1 ([ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md)):

- Diminishing returns are tracked **per target and DR kind**: `Stun`, `Incapacitate`, `Fear`, `Silence`, `Root`, `Disarm` and `Displacement` (an enemy's knockbacks, pulls, teleports and swaps, applied since slice 1.7, §4.8). `diminishing_returns.kinds` in `combat.toml` maps each control to its kind (one kind each today); kinds are independent, and each unit an area effect hits keeps its own state.
- The `n`th application of a kind within the window lasts `steps_percent[n]` of its full duration (`[100, 50, 0]`: full, half, then immune).
- The window is `reset_window_ms` (20 s) from the **last application that landed**; then the kind starts over.
- A caster refreshing its own control at a diminished duration keeps the longer of what is left and the new duration; the refresh still counts.
- An immune application applies nothing, does not count and does not extend the window; the rules send `ControlResisted` (reason `Diminished`).
- Applications landing on the same tick count in the rules' order (completed timed casts, then new casts, each by actor index), never in command arrival order.
- Death clears a fighter's diminishing returns. The state is part of the state hash and the snapshot (protocol 20).

### 8.2 Control Behaviour

Implemented in slice 1.15 ([ADR 0118](decisions/0118-control-behaviour-and-aura-rules.md), proposed; the rule decided by the user 2026-12-12): a control's **category** decides its diminishing returns and what it stops (stun, incapacitate and fear: acting, walking and turning; silence: spells; root: walking; disarm: weapon blows). How it **behaves** is separate: each category's default in `combat.toml` (`[controls.<category>]`), which an `ApplyCC` may override field by field.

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

## 9. Data Validation

The loader (`crates/arena-sim/src/data.rs`, implemented) deserializes the files with Serde and rejects unknown fields and unsupported effect types. Every error names its file (cross-file errors name all the class files); structural errors (malformed TOML, unknown or missing fields, unknown kinds, negative counts) give the line and key, and value errors name the class, the ability or resource and the field.

Implemented checks:

- The TOML parses; no unknown fields anywhere; every required field is present.
- Ability ids are non-empty and unique across all class files; there are at most 1024 abilities in all (`MAX_SPELLS`, ADR 0093).
- Target types, effect types, CC categories, damage categories, roles, weapons and gain triggers are known values.
- Counts, amounts and times are not negative (the parser refuses them); health pools, resource maximums, effect amounts and durations, tick intervals, interrupt lockouts and regeneration rates are above zero.
- Times are whole ticks and at most ten minutes; a periodic effect's duration is a whole number of its tick interval.
- `gcd_ms` only with `gcd = "Custom"`, and then above 0 and at most twice the global cooldown; an instant ability off the global cooldown has a cooldown (else it could fire every tick).
- `Self` abilities have range 0, every other ability a range above 0.
- Damage, damage over time, crowd control and interrupts target an `Enemy`; heals do not. With an `area` its `affects` decides instead: harmful effects need `Enemies` (in an area slows, negative `DamageDone` and positive `DamageTaken` are harmful too), heals `Allies`.
- Areas (§3.2): sizes 1–65,535 mm, cone angles 1–180°, `AroundTarget`, `Chain` and `aim = "Target"` not on `Self` abilities, a chain on its target's side and nearest first, `max_targets` from 1 to the cap of what the ability does (`area_caps`), an area damage ability whose `max_targets` is above 1 with a cooldown of at least `area_caps.min_damage_cooldown_ms`, and filters checked as conditions. TEMPLATE.md's per-role limits on how many area abilities a kit has are a kit-review matter, not a data rule.
- Percent modifiers are not 0 and lie within `modifier_limits`; an ability lists one to four effects.
- Resources: known names, listed once per class, `start` ≤ `max`, regeneration and decay amounts within `max`.
- Every ability cost names a resource of its class (or `None` with cost 0) and is at most that resource's `max`; an included ability's cost must also name a resource of each class that includes it.
- Kits: at most 33 abilities in a class's kit, included classes' and shared abilities counted (`MAX_KIT_ABILITIES`, TEMPLATE.md's category maxima, ADR 0100), 131 for a test fixture (`MAX_FIXTURE_KIT_ABILITIES`, ADR 0104, raised since); a playable class's kit is not empty and holds its attack input's spell; a class with no abilities and no includes says `playable = false`; `includes` follow the rules in §2.2.
- Auto attacks: only melee classes have a weapon; a weapon needs `swing_ms` and `damage`, no weapon takes neither. An `OnSwing` gain needs a weapon.
- Test fixtures: a `fixture` class cannot say `playable = false`, and the default class is not a fixture.
- Custom-only classes: a `custom_only` class cannot say `playable = false` or `fixture = true`; the player default (`Class::PLAYER_DEFAULT`, the Gladiator) must be playable, not a fixture and not custom-only when its file is loaded.
- The attack input (§2.2 `attack`, ADR 0125): a playable class defines it; exactly one of `weapon = true` and `spell`; a weapon needs `[auto_attack]` and a class with a weapon names no spell; a named spell exists, is in the class's kit and targets an enemy; `icon_id` only with `weapon = true`, in the icon form; the default class attacks with a spell.
- The class id is on the roster and used by one file only, the name and summary (at most 200 characters) are not empty, and the class colour is a swatch in `docs/palette.json`.
- The guide (§2.2 `[guide]`): no unknown keys; each text part at most 240 characters (`MAX_GUIDE_TEXT_CHARS`), each list at most 4 points (`MAX_GUIDE_POINTS`) of at most 100 characters (`MAX_GUIDE_POINT_CHARS`), no blank point; every part filled on a playable class; `checked` only on a playable class.
- The default class (`test`, played by a seat given no class) has a file and is playable.
- Global rules: GCD 1–10,000 ms, haste step 1–100 % and at most the GCD, modifier limits in range, melee reach above 0, cast buffer at most 255 ticks, crit damage 100–1000 % and chance 0–100 %, stat points at most 255 with every point in one stat at most 1000 ‰ (defense 900 ‰) and a default build within the budget, resilience 0–100 %, diminishing-returns steps 0–100 %, never rising, ending at 0 and at most 255 of them, reset window above 0, no control mapped to `Displacement`, area caps 1 to the roster size, the area damage cooldown whole ticks.
- Conditions (§5): percentages 1–99, `Any` and `All` not empty, at most three levels of them, named abilities exist and leave an aura. `Conditional` effects: `then` not empty, no `Conditional` or `Interrupt` in a branch, at most four effects counting both branches.
- Scales: `per_aura` 1–4,000,000, `max` from `amount` to 4,000,000, `auras` not empty, listed once, each leaving an aura.
- Immunity, parry and removal (§4.6): helpful only, never conditional or in a zone rule (`Immunity`, `Parry`); an `Immunity` with `to`, a `category` or `untargetable`, `to` listed once, no `category` with `Damage`, `cancel_on_recast` only on a `Self` ability without an area; `arc_degrees` 1–180; `RemoveControls` with `controls` (listed once) or `slows`; `usable_while` only `Stun`, `Incapacitate`, `Fear`, `Silence` or `Lockout`, each once. Shared abilities cost nothing and have ids unique among every class's.
- Dispels (§4.7): every aura has a dispel type (the effect's `dispel`, else the ability's), a buff's `Magic` or `None`; a physical or martial ability (`weapon`, `Physical` damage direct or over time, or a physical school) names only `None` or `Bleed`; a healing reduction is `None`; `Cleanse` helpful and `Purge` and `BreakShields` harmful, none conditional nor in a zone rule; a `Cleanse` with `types`, `categories` or `roots_and_slows`, `types` without `None`, each list without repeats; a `Purge` with `types` (only `Magic`, once) and `priority` (not empty, each tier once); `max` 1–16; `transfer_percent` 1–100 on a `FriendlyNotSelf` ability without an area; `include_healing_reduction` only with `transfer_percent`; `on_each` holds a `Heal` without `scale` or a `GainResource` (to the `Caster`), and a purge's goes to its `Caster`.
- Movement (§4.8): a `Knockback` harmful; a `Knockback` or `Pull` with an area or a unit target, never moving its caster, and one at the `Centre` with an area; exactly one of `speed_mm_per_s` (1,000–120,000) and `duration_ms` (whole ticks, at most 3,000), the longest path (the `distance_mm`, or the range for a charge or a leap to a point) within 3 s and 120 m/s; distances 1 mm to the range limit; a `Charge` on a unit-target ability, a `Leap` to a `Point` on a `Ground` ability, a `Leap` in the `Movement` direction and a `Dash` on a `Self` ability, a `Teleport` `Point` on `Ground`, `Forward` on `Self` (with `distance_mm`) and behind or beside on a unit-target ability (with only `offset_mm`), a `TeleportTarget` or `Swap` on an `Enemy`, `FriendlyNotSelf` or `EnemyOrFriendlyNotSelf` ability without an area; `after_move` only on an `ApplyCC` of an ability with a `Knockback` or `Pull`; `min_range_mm` below `range_mm` and never on `Self`; a two-sided ability without an area and with no effect only harmful or only helpful; at most one move of the caster or `TeleportTarget` per ability; none in a `Conditional`; in a zone rule only a `Knockback` or `Pull`, and not in `Inside`.
- Icons ([ADR 0120](decisions/0120-icon-ids-and-the-icon-pipeline.md)): every icon id (an ability's or passive's `icon_id`, a weapon's `attack.icon_id`, a class's `emblem`) well formed (lowercase words joined by hyphens, at most 40 characters) and unique across all of them; present on every ability and passive of a playable roster class (not `test` or `test_melee`) and on every shared ability; an emblem is optional.
- Tooltips ([ADR 0121](decisions/0121-tooltips-from-data.md), §3.3): not empty, at most 600 bytes, braces paired, every placeholder known and filled by the ability's data (an effect number counts from 1 and names an effect with the value; an ability placeholder takes none).
- Passives (§2.2): ids unique, a name, a `text` (if given) not empty, at most 600 bytes and without braces, one to four effects, abilities in the class's kit, damage percent 1 to `max_damage_percent`, global cooldown 50–200 % and not 100, at most one global cooldown passive per kit (includes counted).

Schools (slice 1.8): `[[schools]]` 1–16, each a capitalised word other than `None`, unique; every ability's `school` names one or `None`; `Lockout` in `usable_while` needs a school.

Still to add with their mechanics: specializations, `GenerateResource` triggers matched to a DoT, the summon unit registry and `max_summons`, and animation and VFX ids once their registries exist.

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

Implemented in slice 0.2 ([ADR 0092](decisions/0092-combat-data-files.md)): the file layout (§2), the global rules (§2.1), the class format (§2.2), the ability fields and effect types marked implemented (§3, §4), the validation in §9 and the data version (§9.1). The rules read every spell number, health, resource, GCD and cast buffer from the data, with the values the code had before; tests in `crates/arena-sim/src/data_tests.rs` check that the shipped files load, and use a frozen fixture (`crates/arena-sim/tests/fixtures/combat-data-0.2/`) for the old values and each kind of bad value, so retuning never breaks them.

Implemented in slice 0.3 ([ADR 0093](decisions/0093-one-spell-list.md)): the data is the one spell list. Spell indices follow the order of the files and their abilities, the wire carries those indices and cooldown lists of any length, `Welcome.data` names the data version, and the page's tables (`web/src/generated/spells.js` and `spells.d.ts`: ids, names, targets, costs, times, ranges and effects) are generated from the data by `crates/arena-sim/tests/spell_tables.rs`, which fails when they are stale. Tooltip numbers are filled from that table into templates (`web/src/domain/abilities/`); the templates move into the data with slice 2.2.

Implemented in slice 0.4 ([ADR 0094](decisions/0094-health-at-scale.md)): 32-bit health and amounts, the class's `health_pool` (30,000 proposed by default, spell amounts scaled to it), and every resource of the class on each fighter (at most 4), each regenerating and decaying by its own rate.

Implemented in slice 0.5 ([ADR 0095](decisions/0095-classes-and-per-player-kits.md)): a file for every class (`playable = false` for the eight without a kit yet), kits shared by reference (`includes`), and per-player classes: each fighter has a class, its resources and health pool, and casts only from its kit; the server gives each seat its class (default `test`).

Implemented in slice 0.6 ([ADR 0096](decisions/0096-spell-aware-combat-events.md)): the optional `vfx` key (`lightning`, Pulse's), which the client reads by the spell each combat event names. Slice 2.3 ([ADR 0122](decisions/0122-spell-visuals-registry.md)) replaced it with `vfx_id`, a key of the visuals registry.

Implemented in slice 1.1 ([ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md)): diminishing returns in matches per target and DR kind (§8, the `kinds` mapping in §2.1), spell conditions as cast gates, `Conditional` effects and count-scaled amounts (§4, §5), class passives (§2.2), and the crit and resilience switches (off). `RULES_VERSION` 13, `PROTOCOL_VERSION` 20.

Implemented in slice 1.2 ([ADR 0099](decisions/0099-melee-auto-attacks.md)): auto attacks (§2.2 `[auto_attack]`) and `OnSwing` gains in matches, the ability `weapon` tag (§3) in place of the Physical rule, and the `fixture` flag with the `test_melee` test class. `RULES_VERSION` 14, `PROTOCOL_VERSION` 21.

Implemented in slice 1.3a ([ADR 0100](decisions/0100-area-shapes-caps-and-friendly-rules.md)): the ability `area` (§3.2: around the caster or the target, cones, lines and chains; caps, order and filters), `area_caps` in use with `min_damage_cooldown_ms` (§2.1), and the `FriendlyNotSelf` target type (§3.1). The area test spells are on the `test_melee` fixture class only, so the default class plays as before. A kit holds at most 33 abilities (§9). `RULES_VERSION` 15, `PROTOCOL_VERSION` 22 (server frames up to 32 KiB; the messages are unchanged).

Implemented in slice 1.3b ([ADR 0101](decisions/0101-ground-point-targeting.md)): the `Ground` target type (§3.1) with the `AtPoint` area shape (§3.2), a cast at a point on the wire (`CastAt`), the server's range, open floor and line of sight checks for the point, the `InvalidPoint` refusal, and the client's aiming reticle. The ground test spells (`test_ground_blast`, `test_ground_mend`, `test_ground_snare`) are on the `test_melee` fixture class only. `RULES_VERSION` 16, `PROTOCOL_VERSION` 23.

Implemented in slice 1.3c ([ADR 0102](decisions/0102-telegraphs-and-ground-zones.md)): telegraphs (`delay_ms`, `warn_ms`) and ground zones (`zone`: duration, interval, slots and rules) on areas (§3.2.1), each caster's areas in its state and on the wire, the `AreaResolved` event, and ground decals in the client. The zone test spells (`test_ground_flare`, `test_ground_mire`, `test_ground_font`, `test_ground_eddy`) are on the `test_melee` fixture class only. `RULES_VERSION` 17, `PROTOCOL_VERSION` 24.

Implemented in slice 1.4 ([ADR 0103](decisions/0103-shields-and-modifiers.md)): shields (`Shield` with scales, stacking to `shields.max_absorb_percent`, the data's consume order, `on_depleted` and `on_removed` triggers), `RemoveShields`, `HealingTaken` (healing reduction, a spread cap for 1.13), `RefreshAura`, `HealingDone` auras and passives with a missing-health bonus, `category` and `except_caster` filters on damage modifiers, the healing limits, and the pipeline in §4.5. `Absorbed` and `Dispelled` are sent; auras carry their amount on the wire. The shield test spells are on the `test_melee` fixture class only. `RULES_VERSION` 18, `PROTOCOL_VERSION` 25.

Implemented in slice 1.5 ([ADR 0104](decisions/0104-immunity-break-free-and-parry.md)): `Immunity` (§4.6: damage, a category, harmful effects, crowd control, roots and slows; untargetable, cannot cast or move, paused damage over time, ended by a recast or a hostile cast), `Parry`, `RemoveControls`, `RemovePeriodicDamage`, the ability's `usable_while`, and `[[shared_abilities]]` in `combat.toml` with Break Free in every playable kit (a deliberate change to default gameplay). `Immune` and `Parried` are sent. The immunity test spells are on the `test_melee` fixture class only. `RULES_VERSION` 19, `PROTOCOL_VERSION` 26.

Implemented in slice 1.6 ([ADR 0105](decisions/0105-dispels.md)): dispel types on every aura (§3, the ability's `dispel` and an effect's own; proposed types for every existing spell; physical, martial and healing-reduction rules checked), `Cleanse` (types, categories, roots and slows, crowd control by type, order, count, per-removal triggers, the transfer) and `Purge` (buff types, tiers in priority, count, order) in §4.7; `Purge` replaces `RemoveShields` (Guardbreaker's fixture migrated). `Dispelled` is sent for every aura a dispel takes; aura tooltips name the dispel type, and an interface option colours aura edges by it. The dispel test spells are on the `test_melee` fixture class only. `RULES_VERSION` 20, `PROTOCOL_VERSION` 27.

Implemented in slice 1.7 ([ADR 0106](decisions/0106-movement.md)): `Knockback`, `Pull`, `Charge`, `Leap`, `Dash`, `Teleport`, `TeleportTarget` and `Swap` (§4.8) as timed moves on the unit or instant landings, wall-aware; the shared `Displacement` diminishing returns and `Immunity { to = ["Displacement"] }` on enemy moves; `blocked_by_root` and the `Rooted` refusal; `min_range_mm` and the `TooClose` refusal; the two-sided `EnemyOrFriendly` and `EnemyOrFriendlyNotSelf` target types; `after_move` crowd control. `Displaced` is sent and `DisplacementResisted` added; each fighter's move in progress is on the wire. The movement test spells are on the `test_melee` fixture class only (the fixture's `test_ground_eddy` gained Dragging Eddy's end pull). `RULES_VERSION` 21, `PROTOCOL_VERSION` 28.

Implemented in slice 1.8 ([ADR 0107](decisions/0107-spell-schools-and-lockouts.md)): spell schools (`[[schools]]` in `combat.toml`, a required `school` on every ability, `"None"` for Break Free; proposed schools for every existing spell); an interrupt locks the stopped spell's school for the interrupter's `lockout_ms`, each school on its own timer, and `usable_while = ["Lockout"]` passes any of them; physical schools count as martial for dispels; damage categories `Radiant`, `Arcane` and `Water`. The action bar greys a locked school's spells with the time left; tooltips name the school. `RULES_VERSION` 22, `PROTOCOL_VERSION` 29.

Implemented in slice 1.9 ([ADR 0108](decisions/0108-resource-systems.md)): gain rules on resources and `ResourceGain` passives (every trigger but the reserved pet and spreading ones), fed by the tick's combat events after everything else lands; `GainResource` in abilities, to the caster; decay that waits (`NoGain`, `NoDamageDealt`, `NoSpellCompleted`, `OutOfCombat` with `resources.out_of_combat_ms`); spend-all finishers with `per_spent` on damage, heals and damage over time and `per_spent_steps` on crowd control; health costs (never lethal, past shields, feeding Blood); `Threshold` passives over `passive` abilities with `non_lethal` damage over time; `ResourceRates` auras (gain and regeneration percentages, decay pause); the beat (`OnBeat`). The class files got their kits' decay waits, the Bloodbinder's Blood per 1% lost, the Sunwarden's Zeal from hurt allies, the Gladiator's Momentum from weapon blows and swings taken and the Tidesinger's Call and Response. Decided 2026-12-12: Martial is `silence_exempt`, Weapon is not `lockable`, and effects may name their own school. Each fighter's holds and beat are hashed and on the wire. The resource test spells are on the `test_melee` fixture class only. `RULES_VERSION` 23, `PROTOCOL_VERSION` 30.

Implemented in slice 1.10b ([ADR 0110](decisions/0110-summons-and-pet-ai.md)): the unit registry (`[[units]]`, `[summons]`), `Summon` and `CommandSummons` (§4.4), the ability `summons` use (needs, consumes; the `NoSummons` refusal), `PerSummon` shields by the count consumed, the server-side pet AI, summons in the roster after the players and on the wire, and the `OnPetHit` and `OnPetDeath` triggers; a `Summon`'s per-unit `cost` and `min_total`, `summons.share`, and the `CasterSummons` and `SummonWithin` conditions. The summon test spells are on the `test_melee` fixture class only. `RULES_VERSION` 24, `PROTOCOL_VERSION` 32.

Implemented in slice 1.10c ([ADR 0111](decisions/0111-companion-relays-and-mirror.md)): the persistent companion (`companion`, the `Companion` passive, regrowth, Heel and Harry), `Hold` and `ByTarget` orders with `within_mm` and orders until replaced, the ability `relay` (`Always`, `Fallback`, the `NoCompanion` refusal), companion leaps, teleports and swaps, `AroundSummon` areas (anchored, consuming, never picking their anchor), the untargetable `mirror`, and summons on the page (tags, plates, a pet frame, click and Tab targeting). The companion test spells are on the `test_melee` fixture class only. `RULES_VERSION` 25, `PROTOCOL_VERSION` 33.

Changed by the user's rule review (2026-12-12, slice 1.10d): healing-taken modifiers all stack (§4.5 pipeline); a cleanse, transfer or purge tier that cannot take every match picks at random from the match's seeded rolls (§4.7); roots stop knockbacks and pulls, not teleports or swaps (§4.8); auto-attack swings never hit a unit under a control damage breaks, pausing on a chosen enemy (`[auto_attack]`); class health pools may differ (`health_pool`). `RULES_VERSION` 26, `PROTOCOL_VERSION` 34 (the `Rooted` resist reason).

Implemented in slice 1.11 ([ADR 0112](decisions/0112-stealth.md)): the `Stealth` effect (detection radius, grace, out-of-combat and in-combat durations, slow; breaks on hostile use, damage dealt and damage taken after the grace), the ability fields `keeps_stealth`, `instant_in_stealth` and `combat_cooldown_ms`, the conditions `CasterStealthed` (a cast gate too) and `CasterBehind`, the `AmbushDamage` passive and the `OnAmbush` and `OnSpellFromBehind` triggers (§4.9); each player's fighter's time left in combat; per-viewer hiding of stealthed enemies beyond detection on the wire; the stealthed self tint, the shimmer and hidden plates on the page. The stealth test spells are on the `test_melee` fixture class only. `RULES_VERSION` 27, `PROTOCOL_VERSION` 35.

Implemented in slice 1.12 ([ADR 0113](decisions/0113-links-and-bonds.md)): the `Link` and `SwapHealth` effects, `leech_percent`, the `BondPartner` target type, units' `guard` shares, gain-rule `caps`, `[links] max_redirect_percent`, the `Transferred` event and `NoBond` rejection, link auras withheld from viewers their caster is hidden from, the client's placeholder tether (§4.10). The link test spells are on the `test_melee` fixture class only. `RULES_VERSION` 28, `PROTOCOL_VERSION` 36.

Implemented in slice 1.13a ([ADR 0114](decisions/0114-procs-and-modifiers.md)): `Proc` effects on auras and `Proc` passives (seven triggers, filters, internal cooldowns, once per unit, the lowest-health ally, `Trigger` shields, one level deep), `ModifyAbilities` (instant, amounts, costs, cooldowns, splash, health paid in a resource, `Empowered`), ability `tags`, `charges`, `shared_cooldown`, `refund_on_kill` and `free_at_aura`, `ReduceCooldown`, gain-rule `per_second` and `from_aura`, `HealingDone { companion_down }`, and each fighter's ledger (§4.11); the unwired passive variants in `spells.rs` are gone. The action bar shows charges and a modified spell; tooltips name charges, shared cooldowns, kill refunds and free casts from the data. The proc test spells are on the `test_melee` fixture class only. `RULES_VERSION` 29, `PROTOCOL_VERSION` 36 (no wire change).

Implemented in slice 1.13b ([ADR 0115](decisions/0115-channels-and-casting-while-moving.md)): channels (§4.12: pulses by count through an area, paid at the start, `on_complete` and completion only on a full run, `move_percent`, `follow`, ended by the caster's controls, silence, lockout, death, moving where it may not, or another accepted cast) and `cast_while_moving` as the one moving flag for timed casts and channels; the client replay keeps a slowing channel so walking while channelling predicts without corrections. The cast bar drains a channel in its own colour, marked between pulses. The channel test spells (`test_millwheel`, `test_floodtide`, `test_wake`, `test_draught`) are on the `test_melee` fixture class only. `RULES_VERSION` 30, `PROTOCOL_VERSION` 36 (no wire change).

Implemented in slice 1.13c ([ADR 0116](decisions/0116-spreading-and-consuming-damage-over-time.md)): spreading strains (§4.13: the ability's `spread`, jumps on the match clock to the nearest enemy in reach and sight, copies within their caps, the host cap, immune, untargetable and hidden units passed by), `ModifyAbilities { spread }`, `OnStrainJump` gains, `ConsumeAura` and the effects' `spread_max_ms`. The `Spread` event and the `Consumed` aura removal are sent; jumps show in the copies' auras and a consume's burst as its spell's hit. The spreading test spells (`test_fever`, `test_rupture`, `test_toll`) are on the `test_melee` fixture class only. `RULES_VERSION` 31, `PROTOCOL_VERSION` 37.

Implemented in slice 1.14 ([ADR 0117](decisions/0117-ground-anchors.md)): ground anchors (§4.14: the `[[anchors]]` registry with lifetimes and raised caps, `OpenAnchor`, the ability `anchor` rule finding the newest or every idle anchor in reach of the caster or the target, `NoAnchor`, `Teleport` and `TeleportTarget` to an anchor, `AroundAnchors` areas with flares, consumption, owner death), each fighter's anchors in its state and on the wire, the `Anchor` event, and a placeholder marker in the client. `RULES_VERSION` 32, `PROTOCOL_VERSION` 38.

Implemented in slice 1.16 ([ADR 0119](decisions/0119-preparation-phase.md), proposed; the phase decided by the user 2026-12-12): the preparation phase before each match round (`[round] preparation_ms` in `combat.toml`, 15 s, at most 60 s, 0 for none; §2.1). Through it every unit stays in its start room behind the closed gate; only friendly spells may be cast (`Spell::friendly_only`: no enemy target, no area or zone reaching enemies, no spread, and no effect it resolves that harms anyone, a heal's rider included; a debuff only on a caster that alone can bear it), a two-sided spell only at a friend and a ground spell only inside the caster's room, else the `Preparation` refusal; auto attacks do not swing. As the round starts every unit's cooldowns (charges full), GCD, lockouts, diminishing returns and swing timer reset and every player's health, resources and resource timing return to their start; long buffs carry on (untimed auras such as Kinbond's bond and stealth, and any lasting at least `round.preparation_carry_min_ms`) while shields, heals over time and shorter auras end (`Expired`); summons, areas, anchors and casts in progress are kept. A match with a phase has no frozen countdown (ADR 0061 amended). `Welcome.preparation_ticks`, the HUD's preparation countdown, bots that only buff in the phase. `RULES_VERSION` 34, `PROTOCOL_VERSION` 40.

Implemented in slice 2.1 ([ADR 0120](decisions/0120-icon-ids-and-the-icon-pipeline.md), proposed): the ability `icon_id` (§3), required on playable roster kits and shared abilities, checked for form and uniqueness (§9); the spell table carries it as `icon` and the generator writes `assets/icons/manifest.json`, which `scripts/prepare_icons.py` prepares from (failing on a missing master). The PlagueDoctor's four spells and Break Free name icons, and two test spells (Blight, Clout) carry the first icons painted to the style brief. No rules or protocol version change (the data version changes, as with any data edit).

Implemented in Phase 3 Gladiator step d ([ADR 0120](decisions/0120-icon-ids-and-the-icon-pipeline.md) as amended, proposed): the passive `icon_id` (§2.2, required on playable roster classes' passives) and the class `emblem` (§2.2, optional), checked with every other icon id for form and uniqueness (§9); the class table carries `emblem` and `passives` (id, name, icon) and the manifest lists weapon attacks', passives' and emblems' icons after the abilities' (each entry says its `kind`). The Gladiator names all of them. No rules or protocol version change.

Implemented in slice 2.2 ([ADR 0121](decisions/0121-tooltips-from-data.md), proposed): the ability `tooltip` (§3, §3.3), checked by the loader (§9); the spell table carries it with each ability's `area` and each control's diminishing returns kind (`dr`); the page fills it at the reading class's pool, describes an ability without one from its effects, and closes every spell tooltip with one facts block (cost with the resource's name, cast or channel, cooldown and charges, range, school, then area, dispel types and diminishing returns). The PlagueDoctor's spells, Break Free and the test spells that had typed-in texts carry templates; numbers typed into `catalog.ts` and the unit frame's Mana assumption are gone (a unit's bar shows its class's first resource). No rules or protocol version change (the data version changes, as with any data edit).

Implemented in slice 2.3 ([ADR 0122](decisions/0122-spell-visuals-registry.md), proposed): the optional ability `vfx_id` (§3) in place of `vfx`, checked for its form by the loader; the client's visuals registry `assets/data/visuals.toml` (parts, school swatches and defaults, caps; outside the hashed combat data) resolves every spell to a look. The PlagueDoctor's spells and many test spells name shared looks; the rest draw their school's default. No rules or protocol version change (the data version changes, as with any data edit).

Changed by the user (2026-12-13, Phase 3a Gladiator): `BreakShields` (§4.7) breaks every absorb shield whatever its dispel type; it is not a dispel ([ADR 0105](decisions/0105-dispels.md)). Guardbreaker is a break and a purge of one buff at random. `RULES_VERSION` 36; no protocol version change.

Changed by the user (2026-12-13, Phase 3 Gladiator step b, [ADR 0125](decisions/0125-attack-input-per-class.md)): the attack input is per class. A class with a weapon engages its target (the swings follow it; no cast, cost or GCD) and a caster casts its own basic spell, the class's `attack` (§2.2), replacing the fixed Pulse; a playable class must define it. The new `NoSwings` refusal. `RULES_VERSION` 37, `PROTOCOL_VERSION` 42 (the `Attack` action and the `NoSwings` rejection).

Implemented in Phase 3a Nightblade (2026-12-13, the user's decisions for the kit): `ApplyAura` in an ability's own effects (§4; Hollow Rend gives the real Gloomscar, [ADR 0118](decisions/0118-control-behaviour-and-aura-rules.md) amended); `IsCastTarget` as a `Conditional`'s condition (§5; Twilight Reel's main target, [ADR 0115](decisions/0115-channels-and-casting-while-moving.md) amended); a mirror's `categories` applied to its copies and an area's copied only on its cast's target (§4.4; [ADR 0111](decisions/0111-companion-relays-and-mirror.md) amended); an ambush's damage over time raised by the ambush percent (§2.2, [ADR 0112](decisions/0112-stealth.md) amended); the tooltip placeholders `{per_spent}` and `{steps}`, and `{then}`/`{else}` reading a branch's `GainResource` (§3.3, [ADR 0121](decisions/0121-tooltips-from-data.md) amended). Fixtures `test_wound`, `test_reel` and `test_shadow_ward` (fixture kit limit 131). `RULES_VERSION` 38; no protocol version change.

Implemented in Phase 3 PlagueDoctor slice 1 (2026-12-14, decisions proposed to the user): the passive effect `TargetAurasDamage` (§2.2; Virulent Load, [ADR 0098](decisions/0098-diminishing-returns-conditions-and-passives.md) amended). The shared arena kit (Pulse, Rift Bolt, Quell, Mend) moved from `plaguedoctor` to the `test` class, tagged `shared_kit`; `test_melee` includes `test` with `include_tags = ["shared_kit"]` (§2.2: its kit is unchanged, [ADR 0095](decisions/0095-classes-and-per-player-kits.md) amended). `RULES_VERSION` 44; no protocol version change.

Not yet: the proposed fields and effects this draft lists but the loader rejects. Data is embedded at build time; a development reload between matches is future work.

Before implementing the rest, the team should review:

1. Ability field names and supported effect types.
2. Resource identifiers and class/spec restrictions.
3. Telegraphs and zones (slice 1.3c, proposed in ADR 0102).
4. DoT and summon behavior.
5. Casting, cooldown, and DR rules.
