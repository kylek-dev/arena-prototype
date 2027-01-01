# Ability data: goals, file layout and `combat.toml` (§1–2.1)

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

There is one file per class of the roster plus `test` (ADR 0095). `test.toml` holds the four-spell arena kit (Pulse, Rift Bolt, Quell, Mend, tagged `shared_kit`; the PlagueDoctor's until it got its own kit, 2026-12-14) and one effect test spell per kind of effect (ADR 0064); the other eight classes have their header data (health, resources, auto attack) and `playable = false`; each class's kit is written into its file in Phase 3 step a (the Gladiator's first) while it stays `playable = false`, a kit of its own abilities without the shared ones, until its tests and bots exist; it turns playable in step c with its bot priority list in `assets/data/bots/` ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md), [BOTS.md](../BOTS.md)). The Gladiator, the Nightblade and the Sunwarden are playable since 2026-12-13, the Necromancer, the PlagueDoctor and the Riftcaller since 2026-12-14. `test_melee.toml` is a **test fixture** (`fixture = true`, [ADR 0099](../decisions/0099-melee-auto-attacks.md)): it includes the test class's shared kit (`include_tags`), then adds an instant incapacitate of its own (`test_melee_sap`, the last spell of the data, outside the test class's kit) with a one-handed weapon, so tests, `arena-headless --classes` and custom matches can play auto attacks before any melee class has a kit; the class picker and bots never offer it. Every fighter has a class, carries that class's resources and health pool, and casts only from its class's kit; a setup naming no class (tests, the headless runner, `/dev/match`) plays `test`, which keeps them as they were before classes. Since slice 4.1 `test` says `custom_only = true`: custom lobbies offer it, but queues, challenges, the hub, practice and bots do not, and a player who chose nothing plays the Gladiator (`Class::PLAYER_DEFAULT`, proposed; [ADR 0095](../decisions/0095-classes-and-per-player-kits.md) amendment).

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
| `melee_arc_degrees` | integer 1–180, default 180 | The arc in front of a fighter its melee blows need their enemy in ([ADR 0167](../decisions/0167-melee-needs-facing.md)): swings and every `must_face` ability. 180 is its front half, the side line included |
| `backward_percent` | integer 1–100, default 100 | How fast a fighter walks backwards, in percent of the speed it would have ([ADR 0174](../decisions/0174-walking-backwards-is-slow.md)); 50 shipped |
| `backward_arc_degrees` | integer 1–180, default 126 | The arc behind a fighter in which a step it chooses counts as backwards: back, and back and to a side |
| `cast_buffer_ms` | integer, whole ticks, at most 255 ticks | Longest cast buffer (spell queue window, ADR 0058) |
| `haste.step_percent`, `haste.step_ms` | integers, 1–100 and 0–`gcd_ms` | Every full `step_percent` of haste removes `step_ms` from the GCD |
| `modifier_limits.min_speed_percent`, `.max_speed_percent` | 0–100 and 100–1000 | Summed slows and quickening clamp walking speed to this range, in percent of normal |
| `modifier_limits.min_damage_percent`, `.max_damage_percent` | −100–0 and 0–1000 | Summed damage-done and damage-taken modifiers clamp to this range |
| `modifier_limits.min_healing_percent`, `.max_healing_percent` | −100–0 and 0–1000 | Healing-done and healing-taken modifiers clamp to this range (−90 and 200 shipped, proposed; [ADR 0103](../decisions/0103-shields-and-modifiers.md)) |
| `round.preparation_carry_min_ms` | integer, whole ticks, 0–600,000 | The shortest full duration with which an aura cast in the preparation phase carries into the round (60,000, proposed); untimed auras (bonds, stealth) carry, shields and heals over time and shorter auras end as the gates open (`Expired`; the user's decision 2026-12-13) |
| `round.preparation_ms` | integer, whole ticks, 0–60,000 | The preparation phase before each match round: units behind their start rooms' closed gates, friendly spells only, resets as the round starts (15,000, the user's; 0 for none; [ADR 0119](../decisions/0119-preparation-phase.md)) |
| `shields.max_absorb_percent` | integer, 1–1000 | Most all of a unit's shields absorb together, in percent of its maximum health (50, proposed) |
| `shields.consume_order` | `Oldest`, `Newest`, `Smallest` or `SoonestToExpire` | Which shield a blow drains first; ties go to the one that landed first (`Oldest`, proposed) |
| `crit.enabled` | boolean | Whether every fighter strikes critically by the global chance below; `false` as shipped, so only stat points give any (`stats`; [ADR 0098](../decisions/0098-diminishing-returns-conditions-and-passives.md)) |
| `crit.chance_percent` | integer, 0–100 | When enabled, the chance that a direct damage effect or a weapon swing strikes critically, rolled from the match seed; the dealer's stat points add to it |
| `crit.damage_percent` | integer, 100–1000 | A critical strike deals this percentage of the damage |
| `stats.points` | integer, 0–255 | Stat points every player spreads over cast speed, critical strikes, defense and Ruin (30, proposed; [ADR 0168](../decisions/0168-stat-points.md)). `[stats]` may be left out: no points then |
| `stats.cast_speed_permille` | integer; times `points` at most 1000 | Cast speed a point gives, in permille (5, so 15% at most, proposed). A timed cast takes `ceil(ticks × 1000 / (1000 + permille))`; the same percentage joins the haste that shortens the global cooldown. A channel keeps its length, a swing its time |
| `stats.crit_permille` | integer; times `points` at most 1000 | Critical strike chance a point gives, in permille (10, so 30% at most, proposed): direct spell damage, weapon swings and direct heals, never pulses or damage to oneself |
| `stats.defense_permille` | integer; times `points` at most 900 | Damage a point takes off every blow and pulse from others, in permille (5, so 15% at most, proposed), before shields |
| `stats.ruin_permille` | integer; times `points` at most 1000 | Damage a point of Ruin adds to every blow and pulse on others, in permille (5, so 15% at most, proposed), after damage modifiers and before the critical strike; never heals ([ADR 0165](../decisions/0165-ruin.md)) |
| `stats.default_build` | `{ cast_speed, crit, defense, ruin }` in points, together at most `points` | The build of a player who chose none (10/10/10/0, proposed) |
| `resilience.enabled` | boolean | Whether resilience reduces hits in matches; `false` shipped |
| `resilience.reduction_percent` | integer, 0–100 | Most damage one resilience proc prevents |
| `resilience.proc_chance_percent` | integer, 0–100 | Chance that resilience reduces a hit |
| `diminishing_returns.steps_percent` | list of 0–100, never rising, ending at 0, at most 255 | Duration of the 1st, 2nd, 3rd... application of one DR kind on one target within the window; later applications use the last step |
| `diminishing_returns.reset_window_ms` | integer > 0 | The window resets this long after the last application that landed (20 s, a proposed default for the user to tune) |
| `diminishing_returns.kinds.stun`, `.incapacitate`, `.fear`, `.silence`, `.root`, `.disarm` | DR kind | The DR kind (§8) each crowd control counts toward: `Stun`, `Incapacitate`, `Fear`, `Silence`, `Root` or `Disarm` (not `Displacement`) |
| `controls.stun`, `.incapacitate`, `.fear`, `.silence`, `.root`, `.disarm` | `{ motion, breaks, periodic_percent, immune }` | How each crowd control category behaves unless an ability overrides it (§8.2, [ADR 0118](../decisions/0118-control-behaviour-and-aura-rules.md)): `motion` (stun, incapacitate, fear: `Still` or `Flee`; root: `Still`; silence, disarm: `Free`), `breaks` (`{ type = "Never" }`, `{ type = "AnyDamage" }` or `{ type = "Threshold", percent = 1–100, grace_ms }`) and `immune` (optional, as an `ApplyCC`'s). Shipped (the user's rule, 2026-12-12): stun and silence and disarm never break, incapacitate on any damage, fear and root past 15% after 0.5 s (numbers proposed); `periodic_percent` (default 0, the user's decision 2026-12-21, rules 61): damage over time breaks the control only once it has struck that share of the unit's health (incapacitate 5, fear 5, root 8; proposed); a unit's own damage never breaks or counts toward breaking the controls on it (Brimming's burn; ADR 0118 amended, proposed, `RULES_VERSION` 45); fear flees |
| `area_caps.damage`, `.crowd_control`, `.heal` | integer, 1 to the roster size (44) | Most units one area ability affects (TEMPLATE.md "Area effects"): an ability's `area.max_targets` may not exceed the cap of anything it does (§3.2) |
| `area_caps.min_damage_cooldown_ms` | integer, whole ticks | Shortest cooldown of an area damage ability (one whose area may damage more than one enemy): no spammable area damage. 8 s since the class redesign (Chainsweep), was 15 s ([ADR 0100](../decisions/0100-area-shapes-caps-and-friendly-rules.md)) |
| `resources.out_of_combat_ms` | integer, whole ticks, at most 60,000 | A fighter is **out of combat** once it has neither dealt damage to an enemy nor taken damage from one for this long; health and faster resources come back only then ([ADR 0191](../decisions/0191-regeneration-in-and-out-of-combat.md): crowd control between enemies, a summon's blows and helping a friend in combat count too), and a resource whose decay waits `OutOfCombat` decays only then (that reads the fighter's own damage alone) (6,000, proposed; [ADR 0108](../decisions/0108-resource-systems.md)) |
| `health_regen.match_permille`, `.world_permille`, `.every_ms` | integers 0–100; whole ticks, at most 1,000 | Permille (5 is 0.5%) of maximum health a player regains a second out of combat, in a match and in hub worlds and local practice, in steps of `every_ms` ([ADR 0191](../decisions/0191-regeneration-in-and-out-of-combat.md)): never in stealth, changed by healing-taken modifiers, without an event; summons and practice posts regain none. Leave the table out for none |
| `resources.min_rate_percent`, `.max_rate_percent` | −100–0 and 0–1000 | `ResourceRates` auras on one resource sum their gain and regeneration percentages, then clamp to this range (−100 stops it; −100 and 200 shipped, proposed) |
| `[[schools]]` | `id` (a capitalised word, not `None`, unique), `physical` (boolean, default false), `silence_exempt` (default false), `lockable` (default true); 1–16 of them | The spell schools in order ([ADR 0107](../decisions/0107-spell-schools-and-lockouts.md)): what every ability's `school` names and an interrupt locks. A `physical` school's abilities are physical or martial for dispels (§4.7); a silence never stops a `silence_exempt` school's abilities (Martial); an interrupt stops a cast of a school with `lockable = false` but locks nothing (Weapon; both decided 2026-12-12). Shipped (proposed): Martial, Blade and Weapon (physical), Umbral, Radiant, Shadow, Necromancy, Alchemy, Nature, Arcane, Rift, Beast, Blood, Tide, Song, Lifeblood (the sixteenth, the last the limit allows: the Bloodbinder's heals, beside its Blood damage and control) |
| `[[shared_abilities]]` | abilities (§3), default none | Abilities every playable class has, closing its kit after its own ([ADR 0104](../decisions/0104-immunity-break-free-and-parry.md)): Break Free (`break_free`). Their spell ids follow every class file's; they cost nothing (`resource = "None"`), belong to no class (`class: null` in the page's tables) and count toward the kit limit |

Diminishing returns apply in matches from slice 1.1; the global crit chance and resilience only when enabled; area caps from slice 1.3a (§3.2).
