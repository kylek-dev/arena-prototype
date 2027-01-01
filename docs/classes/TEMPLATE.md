# Class kit template

**Status:** Proposal, 2026-12-12. Class kits are design documents: nothing
here is implemented yet. Numbers are provisional and set by playtests.

A class decides which spells a player can use. Each class has one role and
one kit, described in its own file in this folder. Every kit fills the same
categories below, so kits can be compared side by side and gaps are easy to
see.

## Roster

| Class | Role | Theme | Resource (from `classes.rs`) | File | Class colour |
|---|---|---|---|---|---|
| Gladiator | Melee | Arena champion, two-handed greatsword | Momentum | [gladiator.md](gladiator.md) | `ember-5` |
| Nightblade | Melee | Shadow skirmisher, paired blades, ambush | Energy + Dread | [nightblade.md](nightblade.md) | `arcane-5` |
| Sunwarden | Melee | Radiant zealot with hammer and chain (new) | Zeal (new) | [sunwarden.md](sunwarden.md) | `gold-4` |
| Necromancer | Caster | Death magic, souls and ghouls | Suffering | [necromancer.md](necromancer.md) | `arcane-6` |
| PlagueDoctor | Caster | Toxins, contagion, alchemical darts | Mana + Toxicity | [plaguedoctor.md](plaguedoctor.md) | `ochre-1` |
| Riftcaller | Caster | Spatial rifts, displacement, arcane fire (new) | Flux (new) | [riftcaller.md](riftcaller.md) | `sky-5` |
| Wildkeeper | Healer | Nature warden with a beast companion | LifeEssence | [wildkeeper.md](wildkeeper.md) | `leaf-5` |
| Bloodbinder | Healer | Blood magic: heals paid in life, bonds between allies | Blood | [bloodbinder.md](bloodbinder.md) | `ember-3` |
| Tidesinger | Healer | Water and song: currents, tides, cleansing (new) | Cadence (new) | [tidesinger.md](tidesinger.md) | `teal-4` |

Each class has a **class colour**, a swatch from [docs/palette.json](../palette.json): the colour of its name, its tab and its class picker entry in the game and the docs. Sunwarden, Riftcaller and Tidesinger are working names for new classes. The
code still has healer specialisations (PlagueSurgeon, BloodHealer,
NatureGuardian) from before this roster; one role per class replaces them
once accepted.

## Categories and counts

Each kit has a number of abilities in every category, within the given range.
An ability counts in one primary category; it may name a secondary one (for
example a charge that also roots). Prefer the low end of a range unless the
class identity needs more: the game wants few, meaningful buttons
([GAME.md](../GAME.md)). Suggested total: 20–26 actives plus 0–3 passives.

### Damage & Burst Kit (5–8 abilities)

- **Filler / Builder (1–2):** Low-cooldown or spammable attacks used to generate combat resources and apply steady pressure between setups.
- **Core Spender / Hard-Hitter (1–2):** Primary high-damage abilities used to force enemy defensives once a target is locked down.
- **Major Burst Cooldown (1–2):** A 1.5-to-2-minute offensive amplifier that defines a team's main attack window and forces the opponent to trade a major defensive.
- **Mini-Burst / Setup Cooldown (1–2):** A 30-to-45-second damage spike timed around Diminishing Returns (DR) resets to create pressure between major cooldowns.
- **Execute / Finisher (0–1):** High-damage abilities unlocked only when a target drops below a low health threshold (typically 20%–35%) to secure kills through healing.

**Healers use Healing & Throughput (5–8 abilities) instead,** with the same shape:

- **Efficient Heal / Builder (1–2):** cheap or low-cooldown heals (or heal-over-time) that keep allies topped up and build the resource.
- **Big Heal (1–2):** the main cast-time heal that answers a burst window if the healer is free to cast.
- **Major Healing Cooldown (1–2):** a 1.5-to-3-minute throughput amplifier or group heal traded against the enemy's major burst.
- **Mini Healing Cooldown (1–2):** a 30-to-45-second instant heal or shield for the pressure between major cooldowns.
- **Emergency Save (0–1):** a strong heal or effect usable only when an ally is below 20%–35% health.

Healers also keep **1–2 damage abilities** (listed in this block, tagged
`damage`) so they can pressure in 2v2.

### Crowd Control & Disruption (5–9 abilities)

- **Interrupt / Spell Lock (1):** A 12-to-24-second instant ability (usable outside the global cooldown) that cancels an enemy's cast and locks out that ability category.
- **Hard Stun (1):** A 30-to-60-second stun used on the primary kill target to prevent them from activating defensives during a burst window.
- **Spammable / Long-Duration CC (0–1):** Castable incapacitates or fears (lasting 6–8 seconds) used on an enemy healer to shut down healing during an offensive push.
- **Instant / Micro-CC (1–2):** Short 2-to-4-second disorients, incapacitates, or silences used to peel enemy burst, stop casts, or chain into longer crowd control.
- **Snare / Slow (1):** A spammable or passive ~50% movement speed reduction used to prevent melee fighters from sticking to targets or casters from breaking line-of-sight.
- **Root / Knockback / Pull (1–2):** Positional tools used to peel attackers off a healer, knock enemies off ledges, or yank targets out from behind cover.

### Defensives & Anti-CC (3–6 abilities)

- **Universal CC Break (1):** A 1.5-to-2-minute universal cooldown that immediately clears all loss-of-control effects.
- **Major Defensive / Immunity (1–2):** A 2-to-5-minute emergency button (such as full damage immunity or high parry/dodge) traded directly against an enemy's major burst cooldown.
- **Minor Defensive / Wall (1–2):** A 45-to-90-second flat damage reduction (20%–40%) or absorb shield traded against an enemy's mini-burst.
- **Self-Sustain / Off-Heal (1):** An instant or castable heal used while kiting behind cover to stabilize when the team's healer is incapacitated.

### Mobility & Positioning (2–4 abilities)

- **Gap Closer / Escape (1–2):** Instant teleports, charges, or leaps used aggressively to close distance or defensively to break line-of-sight.
- **Sprint / Snare Immunity (1):** A temporary movement speed burst or root/slow immunity used to cross the map or escape melee pressure.

### Buffs, Debuffs & Team Utility (3–6 abilities)

- **Healing Reduction Debuff (0–1):** A critical debuff (typically reducing healing received by 25%–50%) maintained on the primary target to make kills possible.
- **Offensive Purge / Strip (0–1):** An ability that removes beneficial buffs, absorb shields, or heal-over-time effects from an enemy.
- **Defensive Cleanse (0–2):** Tools to remove harmful magic, poison, curse, or bleed effects from yourself or allies (with healers possessing a fast ~8-second cooldown cleanse). See "Dispels" below: magic crowd control can be cleansed; physical, martial and healing-reduction effects cannot; bleeds only by abilities that name them.
- **Teammate Peel / External Utility (1–2):** Protective abilities (such as damage transfers or group mitigation zones) used to save a teammate who has run out of personal defensives.

The Universal CC Break is one common ability shared by every class,
**Break Free**: instant, off the GCD, 120 s cooldown, no cost, no school;
removes every loss-of-control effect (stun, incapacitate, fear) on the
caster. It does not remove roots, slows or silences: classes answer those
with their own Sprint / Snare Immunity tools. Kits list it as
"Break Free (shared)" and count it in their totals. It is defined once,
in `combat.toml` `[[shared_abilities]]`, and every playable kit closes
with it ([ADR 0104](../decisions/0104-immunity-break-free-and-parry.md)).
Proposed (ADR 0104, for the user): Break Free is also usable while
silenced (data `usable_while`), so a stun with a silence always has a way
out; it has no school, so an interrupt's lockout never stops it
([ADR 0107](../decisions/0107-spell-schools-and-lockouts.md)).

### Dispels (decided 2026-12-12)

Every harmful effect has a **dispel type**: Magic, Poison, Curse, Bleed or
None (cannot be dispelled). Cleanses remove effects by type; purges remove
an enemy's buffs. The rules:

- **Physical and martial effects can never be dispelled.** Weapon blows,
  martial techniques and anything else physical get dispel type None.
- **Bleed is the one physical exception:** it can be removed, but only by
  abilities that name Bleed. A cleanse that removes "any type" does not
  remove bleeds unless it says so.
  A self-defensive that removes "all damage over time" on its caster
  (Mithridate) does remove bleeds: its text covers them (the user's
  decision, 2026-12-12).
- **Magic crowd control can be dispelled.** Crowd control follows its
  dispel type like any other effect, so a Magic stun, incapacitate, fear,
  silence, root or slow can be cleansed. As a generalization, casters' and
  healers' crowd control is usually Magic; a melee class's crowd control
  is Magic only when the effect is magical, and physical or martial crowd
  control is never dispellable. A cleanse may still exclude crowd control
  in its own text, and kits written before this rule keep their wording.
- **Healing reduction has a dispel type like any other effect** (the
  user's decision, 2026-12-31; before, it was always None). Kits written
  before this rule keep None until they are redesigned.
  It can also be **moved**: a transfer that names healing reduction
  (Bloodbinder's Shoulder the Wound) takes it onto the caster (the user's
  decision, 2026-12-12).
- **One spell leaves one buff or debuff, and a dispel removes all of it**
  (the user's decision, 2026-12-31): every part of the same dispel type
  goes together, as one removal.
- **Each type has a colour, and the game always shows it.** A harmful
  effect's icon has a full stone edge lined in its type's colour (all four
  sides, never one edge), and its tooltip names the type in that colour:

  | Type | Colour | Palette swatch |
  |---|---|---|
  | Magic | blue | `sky-5` |
  | Poison | green | `leaf-5` |
  | Curse | purple | `arcane-5` |
  | Bleed | red | `ember-3` |
  | None (cannot be dispelled) | grey | `night-9` |

  The type colour replaces the old ember edge for debuffs and arcane edge
  for crowd control. The colours are proposed and pending the user's
  visual review. **The coloured edges are an interface option** ("Colour
  buffs and debuffs by dispel type", off by default); with it off, edges
  stay as they were (jade buffs, ember debuffs, arcane crowd control).
  The tooltip always names the type, whatever the option.
- **Buffs have a dispel type too:** Magic, or None (cannot be purged).
  Physical and martial buffs are None, like physical debuffs. Purges remove
  buffs by type.
- **Purgeable buffs are marked for players who can purge them.** When the
  option is on and the player's kit has a purge that could remove an
  enemy's buff, that buff's icon edge takes the type colour (Magic blue);
  buffs the player cannot purge keep the jade edge. Players without a purge
  see no mark. The tooltip says "Magic: you can purge this" or "Cannot be
  purged".
- A kit gives each harmful ability's dispel type in its entry (a
  **Dispel:** line); the loader refuses a physical or martial effect with
  a type other than None or Bleed.

### Area effects (limited, decided 2026-12-12)

Area effects are for niche classes and moments, not the default. Most
pressure is single target. Area is a property of an ability, not a
separate category: the abilities above can be area abilities.

| Role | Area damage | Area crowd control |
|---|---|---|
| Melee | 1–2, situational only | 0–1 |
| Caster | 1–2 | 0–3 (casters carry most area control) |
| Healer | 1–2 area **heals** in this slot; no area damage | 0–3 |

- **Area damage** is any ability or passive that damages more than one
  enemy: cleaves, splashes, cones, pulses, ground fields, spreading
  damage over time.
- **No spammable area damage.** No area filler or builder, no passive
  cleave on weapon blows, and every area damage ability has a cooldown of
  at least 15 s.
- **Melee area damage is situational:** it needs a condition or a window
  (only during the class's burst cooldown, only against enemies already
  rooted or debuffed, only near the main target), not a free cleave.
- **Area crowd control** is any area ability that applies crowd control
  or moves enemies: stun, incapacitate, fear, silence, disarm, root,
  knockback, pull, or a field that slows enemies.
- **Target caps:** area damage hits at most 3 enemies; area crowd
  control at most 3; area heals at most 3 allies (the healer included).
  Nearest to the centre first unless the ability says otherwise.
- **Weaker than single target:** area crowd control lasts shorter or has a
  longer cooldown than the class's single-target equivalent; each unit hit
  gets its own diminishing returns.
- **Knockbacks and pulls have diminishing returns,** in a shared
  Displacement kind: the second displacement within the window moves half
  as far, the third does not move the unit.
- **Team zones** (allies inside take less damage) are allowed, at most one
  per kit; if the zone also slows enemies, it counts as area crowd control.
- **Telegraphs:** say whether each area is telegraphed (a visible marker
  or a cast before it lands) so opponents can step out.

Area shapes:

- **Around the caster:** radius in metres (a pulse, a nova, a whirl).
- **Ground circle:** placed at a range, radius in metres; instant or
  lasting a few seconds as a zone.
- **Cone:** from the caster, reach in metres and angle in degrees.
- **Line:** from the caster, length and width in metres.
- **Around the target:** a splash or cleave on units near the main target.
- **Chain:** jumps between nearby units, with a jump count and range.

### Auto attacks (melee only, decided 2026-12-12)

Only melee classes auto attack. Casters and healers do not: their damage
comes from spells.

- A melee fighter swings at its selected enemy while it is within melee
  reach (3 m, combat.toml's `melee_reach_mm`) in line of sight and in front of it ([ADR 0167](../decisions/0167-melee-needs-facing.md)), and is not casting or channelling.
- **Weapon sets the speed:** two-handed weapons swing slower and harder,
  one-handed weapons faster and lighter, at the same damage per second
  (1% of the reference health a second, 300 at 30,000; the current code's
  rate). Starting values, tuned in data:

  | Weapon | Swing | Damage per swing |
  |---|---|---|
  | Two-handed | every 3 s | 3% (900) |
  | One-handed (also paired blades, alternating hands) | every 1 s | 1% (300) |

- Swings are **weapon blows:** Disarm stops them; Silence does not.
  Incapacitate, stun and fear stop them because the fighter has lost
  control.
- A class may have swings build its resource (a fixed amount per swing,
  so faster weapons gain in smaller steps). Kiting a melee class away from
  its target then also starves its resource.
- Swings hit only the selected enemy. No cleave (see Area effects).
- Each melee class file states its weapon and swing in its header.

## Tuning (required when kits are built)

Every gameplay number is data that can be tuned without changing code
(decided 2026-12-12, [ADR 0091](../decisions/0091-class-kits-and-tunable-combat-data.md)).

- **Health pools** are per class, in the tens of thousands. The reference
  pool is **30,000** health; each class sets its own (for example a melee
  class sturdier than a caster). Health is stored as a 32-bit number.
- **Kit percentages become amounts in data.** A kit's "5% damage" is
  written into the ability's data as 1,500 (5% of the reference pool), and
  tuned there from then on. The kit file stays the design intent.
- **What lives in data, not code:**
  - per class: health pool, resources (maximum, starting value,
    regeneration, decay, gains), auto attack weapon, swing time, damage and
    resource per swing;
  - per ability: cast time, cooldown, GCD, cost, range, damage, healing,
    shields, durations, tick intervals, area shape, radius and target cap,
    CC kind and duration, conditions and thresholds;
  - global combat rules: base GCD, melee reach, diminishing-returns steps
    and reset window, area caps, crit and resilience, cast buffer;
  - broad multipliers for damage, healing and health per class, for fast
    balance passes.
- **One source:** the server and the client load the same versioned data
  files (the format in [ABILITIES.md](../ABILITIES.md), extended for classes
  and global rules). The server is authoritative; a match records the data
  version so replays and results can be reproduced.
- **Validated on load:** a bad value (negative, zero duration, unknown kind,
  cap of 0) stops the server from starting the match, with a clear message.
- **Tests do not freeze balance:** behaviour tests use fixture data or read
  the values from the data, so retuning a number does not break them.
- **Reloadable in development** between matches, so a playtest can change
  a number and requeue without a rebuild.

## The game's rules today

Kits use these so they can be built from data later. Source:
`crates/arena-sim/src/` (`spells.rs`, `formulas.rs`, `arena.rs`,
`auto_attacks.rs`), [ABILITIES.md](../ABILITIES.md) and ADR 0064.

- **Time:** 30 ticks a second. Global cooldown 1.15 s; a spell can be
  off the GCD or use a custom GCD. GCD starts with the cast; the cooldown
  starts when the cast completes; an interrupted cast costs nothing.
- **Health:** each class's pool comes from its data file, 30,000 by
  default ([ADR 0094](../decisions/0094-health-at-scale.md)); resources
  stay small (100 or less) and a fighter carries every resource of its
  class (at most 4). Kits write damage, healing and shields as a **percentage of the
  reference health pool**, so they stay right whatever the pool is.
- **Auto attacks:** played from slice 1.2 ([ADR 0099](../decisions/0099-melee-auto-attacks.md)):
  the attack input, or a hostile cast at the selected enemy, turns the auto
  attack on; it follows the selection and ends with nobody selected
  (2026-12-18). It never hits anyone else. It waits while the target is out
  of reach or sight, or under an incapacitate or fear (a control that takes
  the target out of the fight and that damage may break; rooted and stunned
  units are still swung at, decided 2026-12-13), each weapon at its data
  swing time and damage.
  Swings continue while moving; casting, Disarm, stun, incapacitate and
  fear stop them, Silence does not. Abilities are weapon blows by their
  data `weapon` tag. No roster melee class has a kit yet; the
  `test_melee` test fixture plays them.
- **Distances:** millimetres in code; write metres. Melee reach 3 m (the
  user's decision 2026-12-21, was 5 m): a melee ability writes
  `range_mm = "melee"`, never the number. Run
  speed about 7.2 m/s. Test spells reach 6 m (instant) and 12 m (cast).
- **Casting:** casts stop movement unless the spell allows casting while
  moving. Range and line of sight are checked at start and at completion.
- **Targets:** Enemy, Friendly (includes self), Friendly (not self) and
  Self; Ground from the data draft (slice 1.3b).
- **Effects that exist:** Damage, Heal, DamageOverTime, HealOverTime,
  CrowdControl, MovementSpeed (slow or haste), DamageDone and DamageTaken
  modifiers, Summon, GainResource / ReduceResource, Interrupt (lockout),
  Conditional (target health above/below, target has/lacks an effect,
  caster has an effect, target stunned).
- **Schools and lockouts (decided 2026-12-12):** Silence never stops
  Martial abilities. Interrupts never lock out the Weapon school: Disarm is
  the answer to weapon blows. A spell may trigger effects in different
  schools (Crucible Blow: a Weapon blow, then a Radiant hit); each effect
  carries its own school.
- **Control behaviour is separate from the DR category (decided
  2026-12-12).** A control effect names its DR category (stun,
  incapacitate, fear, root, silence, disarm, displacement) and, on its
  own, how it behaves: whether damage breaks it (never, any damage, or
  after a threshold of the unit's health), what the unit does (stands
  still, flees, moves freely) and whether it is immune while held.
  Defaults by category: incapacitate breaks on any damage, fear and root
  break after a damage threshold, stun never breaks. A kit may override
  them: a fear-category effect can hold a unit still, make it immune and
  never break. Roots also stop knockbacks and pulls (not teleports or
  swaps). Auto-attack swings pause on a target under a damage-breakable
  control.
- **Health differs by class (decided 2026-12-12):** each class has its own
  health pool as a balance lever; percentages in kits stay relative to the
  30,000 reference pool.
- **Crowd control kinds:** Stun, Incapacitate (any damage breaks it), Fear
  (runs from the caster), Silence (no spells; weapon blows and Martial
  abilities allowed), Root (no walking), Disarm (no weapon blows). Stun, incapacitate and fear take
  control away. These are the categories' defaults; a control's behaviour
  is separate from its category (decided 2026-12-12, ADR 0118): an
  ability may say whether damage breaks it (never, any damage, or past a
  share of health after a grace; fear and root default to 15% after
  0.5 s, proposed), whether the unit stands still or flees (from the
  caster or another unit), and whether it is immune while held, and it
  still counts toward its category's diminishing returns.
- **Diminishing returns (current formula):** per target and kind, the
  second application lasts half as long, the third does nothing. The reset
  window is not decided. Knockbacks and pulls share a Displacement kind.
- **Damage categories:** Physical, Shadow, Poison, Blood, Nature, Pet,
  Radiant, Arcane, Water (the last three since slice 1.8). Another
  category (for example Frost) is a new mechanic.
- **Interrupt lockout:** an interrupt locks the school of the spell it
  stopped for the interrupter's lockout; other schools stay castable, each
  school's lock runs on its own, and an ability with no school (Break
  Free) is never locked. Every ability names its school; the schools are
  listed in `combat.toml` (proposed list in
  [ADR 0107](../decisions/0107-spell-schools-and-lockouts.md)): Martial,
  Blade and Weapon (physical, so never dispellable), Umbral, Radiant,
  Shadow, Necromancy, Alchemy, Nature, Arcane, Rift, Beast, Blood, Tide,
  Song.
- **Auras:** one caster's aura from one spell refreshes, not stacks.
  Death clears auras.

- **Area effects today:** played from slice 1.3a
  ([ADR 0100](../decisions/0100-area-shapes-caps-and-friendly-rules.md)):
  around the caster, around the target, cone (from the facing or toward
  the target), line (a cap of 1 hits only the first unit) and chain, with
  the target caps and the 15 s area damage cooldown checked on load,
  nearest to the centre first (or lowest health first), per-unit filters,
  and each unit its own diminishing returns. Ground circles cast at a
  point with ground aiming are played from slice 1.3b
  ([ADR 0101](../decisions/0101-ground-point-targeting.md)). Telegraphs
  (a delay, then the area acts on who is inside) and circle ground zones
  (tick, inside, enter, first entry, leave and end effects per side, slots
  filled nearest first or first in, one zone per spell per caster,
  outliving the caster; at most 4 such abilities a kit, and at most one
  team zone, which the loader checks) are played from
  slice 1.3c ([ADR 0102](../decisions/0102-telegraphs-and-ground-zones.md)).
  Areas around a summon or following a unit (1.10), per-side caps inside
  one zone and per-cast application caps are still to come: list those
  under "New mechanics".
- **Shields and modifiers.** Absorb shields (a flat amount or a share of
  maximum or missing health or per summon consumed, stacking up to the
  data's cap per unit, a recast starting the shield over or adding to it
  up to its own cap, drained in the data's order, with effects when
  drained or stripped),
  stripping shields, healing reduction (every one stacks, summed within the healing limits: decided 2026-12-12) and its
  refresh by another ability, healing done scaled by missing health, and
  damage modifiers limited to one category or leaving out their caster are
  played from slice 1.4
  ([ADR 0103](../decisions/0103-shields-and-modifiers.md)). Spreading a
  debuff (1.13) and the summons a shield counts (1.10) are still to come.

Anything else (immunity, knockback, pull, charge, leap,
teleport, stealth, dispel/cleanse of other auras, damage
transfer, charges, procs, CC break) is a **new mechanic**:
use it if the kit needs it, and list it in the class file's "New mechanics"
section so the implementation phase can plan it.

## Originality

Use original names and ideas (AGENTS.md: no Blizzard names, data or
spells). Generic words are fine ("Interrupt", "Stun"), but spell names must
not copy a known game's spell (no "Kidney Shot", "Polymorph",
"Blink", "Divine Shield", "Mortal Strike", and so on). The kit should feel
like this class, not a renamed class from another game.

## Class file format

Each class file follows this outline, in this order.

```markdown
# <Class>

**Role:** Melee | Caster | Healer · **Status:** Proposal, <date>
**Resource:** <name(s)>: how it is gained, spent and whether it decays.
**Range:** where the class fights (melee 3 m, mid 20 m, long 30 m...).
**Auto attacks:** melee only: weapon (one- or two-handed), swing time,
damage, resource per swing. Casters and healers omit this line.
**Damage categories / schools:** ...

## Identity
Two or three short paragraphs: fantasy, how the class plays, what it is
best at, its clear weakness, and the one signature mechanic no other class has.

## Kit summary
Table: category → count → ability names. Check every range in TEMPLATE.md
is met. Totals line: actives, passives, and area abilities (named).

## Abilities
One subsection per ability, grouped by the template categories in order:
### <Ability name>
- **Category:** <template category> (secondary: <optional>)
- **Cast:** instant | <s> cast | channel <s> · **Cooldown:** <s> · **GCD:** normal | off | <s>
- **Cost:** <amount resource> or generates <amount>
- **Range / target:** <m>, Enemy | Friendly | Self | Ground | Cone <deg>
- **Area:** single target | around caster <r> m | ground circle <r> m
  (zone <s>) | cone <m>/<deg> | line <m>×<m> | around target <r> m |
  chain <jumps>×<m>; target cap if any; telegraphed or not
- **Effects:** what it does, in order, with numbers (damage/heal in % of
  max health, durations in s). Name the CC kind and the school.
- **Use:** one or two lines on when and why a player presses it.
- **Icon brief:** one line describing the icon art (subject, colour, mood)
  for the implementation phase. No images now.

## Passives
0–3 passives, same fields where they apply.

## Gameplay loop
How an opener, a burst window, a defensive trade and a reset play out.

## Strengths, weaknesses and counterplay
What beats this class and what it beats; how an opponent reads and answers
its threats (visible auras, cast bars, telegraphs).

## New mechanics
Bulleted list of every mechanic the kit needs that the simulation does not
have yet (see "The game's rules today"), one line each.

## Open questions
Balance or design questions for playtests.
```
