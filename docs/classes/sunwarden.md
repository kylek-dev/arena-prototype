# Sunwarden

**Role:** Melee · **Status:** Built and playable, 2026-12-13 (Phase 3
slices 1 and 3: steps a–c and e–g; icons, step d, in their own slice,
2026-12-16; see [Status](#status))
**Resource:** Zeal (new), 0–100, starts each round at 0. Gained by landing
hammer and chain blows and by *witnessing* allies get hurt nearby; spent on
Radiant strikes, the off-heal and the purge. Decays: after 5 s with no Zeal
gained, it falls by 10 per second to 0.
**Auto attacks:** two-handed forge hammer (the chain is used only by
abilities): every 3 s for 3% Physical damage, +9 Zeal per swing (the user's
decision 2026-12-27: heavier and slower, the same a second as the one-handed
1 s, 1% and 3 Zeal before).
**Range:** each ability's own: melee reach with the hammer, 3 m (`range_mm = "melee"`, combat.toml's `melee_reach_mm`; 3 m since the user's decision 2026-12-21, was 5 m); the chain
reaches 5 m (Chainsweep, past melee reach; it too needs the enemy in front), 8 m (Chainbite, Shackle Wrap), 10 m (Hobbling
Chain) and 20 m (Chain Haul, Chainvault, Rescue Chain).
**Damage categories / schools:** Radiant (new category) and Physical.
Schools for lockout: **Radiant** (spells: brands, flash, mend, ring) and
**Weapon** (hammer and chain techniques, which count as weapon blows).

## Status

Built in Phase 3 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)
with the faster recipe (2026-12-13). What is implemented:

- **Data** (step a): [`assets/data/classes/sunwarden.toml`](../../assets/data/classes/sunwarden.toml)
  holds all 22 class abilities, Zeal and its gains, the passives Sun Tithe
  and White Heat (with their passive abilities `sun_tithe` and
  `white_heat`), the forge hammer as its attack and the guide. Balance
  changes the user decided on 2026-12-13 are in it: Sun Tithe halved to
  20% (30% in Molten Vigil) and Shackle Wrap's disarm cut to 2.5 s; and
  those of 2026-12-14: Searbrand's damage 25% lower (13% to 9.75%), Sun
  Tithe shielding allies only (never the Sunwarden, so nothing in 1v1),
  Anvilfall's stun 3 s (from 4 s) and Slagskin's reduction halved to 25%.
- **Behaviour tests and scenario** (step b):
  `crates/arena-sim/src/arena/sunwarden_tests.rs` covers every ability and
  the decided rules; a scripted headless scenario
  (`crates/arena-headless/src/sunwarden.rs`) uses all 22 abilities.
- **Bots** (step c): [`assets/data/bots/sunwarden.toml`](../../assets/data/bots/sunwarden.toml)
  ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md)), with a
  proof that every active ability is used in 1v1 and 2v2 against the
  Nightblade. The class is playable.
- **Looks and clips** (step e, redone 2026-12-28): every ability, both
  passives and the hammer swings draw a look of their own in
  `assets/data/visuals/sunwarden/`; see [Looks](#looks). Hammer blows and
  chain throws play the Attack clip, Radiant self arts and heals the Cast
  clip ([ADR 0127](../decisions/0127-class-weapons-swings-tints-and-clips.md));
  the missing clips are listed in [ART-PRODUCTION.md](../ART-PRODUCTION.md).
  Pending human review.
- **Sounds** (2026-12-28): every ability and the hammer's hit, planned in
  `scripts/audio/plans/sunwarden.toml`
  ([ADR 0135](../decisions/0135-game-audio.md)). Chosen by measurement,
  then approved by the user.
- **Tooltips and guide** (step f): every ability's tooltip is a template
  filled from the data, its numbers included (five placeholders added for
  Sun Tithe's proc and Molten Vigil's splash,
  [ADR 0121](../decisions/0121-tooltips-from-data.md)'s amendment); a page
  test snapshots every filled tooltip
  (`tests/domain/sunwarden-tooltips.test.ts`). The in-game guide
  ([ADR 0124](../decisions/0124-class-guide.md)) was checked against the
  data (`checked = true`): its Resource line now lists every Zeal gain,
  and `the_sunwarden_guide_matches_its_data` fails when a retune leaves a
  typed number stale. Pending human review.
- **Icons** (step d): 26 of 26 painted, none pending: the 22 abilities,
  the weapon attack (the forge hammer), the passives White Heat and Sun
  Tithe and the class emblem (an anvil under a plume of sunfire), which the
  class picker and the guide header show. Thirteen were made with `agy` and
  thirteen by the user in the Gemini web app, all from prompts written to
  the style brief ([assets/provenance/icons-sunwarden.md](../../assets/provenance/icons-sunwarden.md), Sunwarden
  icons). Pending human review.

Not built: clips of its own, and a few words that stay without a number (see
Open questions). The hammer is a model since 2026-12-27; the chain is drawn by
the effects, only while an ability uses it.

## Looks

Iron, slag, chain and buried sunlight: heat that cools from white to black,
smoke and links. No cross, no clean beam, no sweep along the hammer.

| File | Looks |
|---|---|
| `hammer.toml` | Anvil Blow, Searbrand, Crucible Blow, Sundown |
| `slag.toml` | Anvilfall, Slagburn |
| `chain.toml` | Chainsweep, Chain Haul, Chainvault, Rescue Chain, Chainbite, Shackle Wrap, Hobbling Chain |
| `arts.toml` | the other abilities, the passives and the swings, unchanged |

The chain is an emitter of real links between the two bodies
([ADR 0220](../decisions/0220-links-of-iron.md)). What each does shows in where
it takes hold and what stays: Chainbite the throat, nothing; Shackle Wrap the
weapon arm, wound; Hobbling Chain one ankle, dragging.

Nothing in them turns with the camera
([ADR 0221](../decisions/0221-effects-stand-in-the-world.md)): what burns is
burnt into the body's skin or armor, as a hammer's face (Anvil Blow), a sun
(Searbrand), a soft place that sags (Crucible Blow), slag all round (Slagburn)
or a light that sinks from head to soles (Sundown).

What they cost a frame, timed on 2026-12-28 with `arena-proclab --vfx-lab
sundering-lance --bench` (1920x1080, an RTX 3070 Ti through WSL's OpenGL),
against nobody casting: six fighters at once under Rescue Chain's links add
0.8 ms to the game's own work, 0.4 ms to the renderer's and 0.4 ms to the
card's. The pulls were not timed.

Timed on 2026-12-29 with all layers standing in the world, while other work ran
on the computer: the mean of three runs each, before and after. Six fighters
are struck at once, every 1.5 s for a blow (scenes added to the benchmark for
this and not kept). Milliseconds a frame more than with nobody casting:

| Six at once | Game's own work | Renderer | Card |
|---|---|---|---|
| Anvil Blow | 0.1, now 0.2 | 0, now 0.3 | 0, now 0.2 |
| Searbrand | 0.2, now 0.5 | 0.2, now 0.7 | 0.2, now 0.4 |
| Crucible Blow | 0, now 0.3 | -0.1, now 0.3 | 0.2, now 0.4 |
| Slagburn | 0.5, now 0.7 | 0.2, now 0.6 | 0.2, now 0.3 |
| Sundown | 0.2, now 0.5 | 0.1, now 1.7 | 0.5, now 1.0 |

Sundown costs the most because its light lies on every part of the body. It is
a finisher on one enemy, for 1.2 s; six at once is the worst there can be.

## Identity

The Sunwarden is a zealot of the kiln: someone who believes the sun is a
furnace and that a fighter is metal to be tempered in it. They carry a short
forge hammer in one hand and a long, heat-blackened chain in the other. The
hammer brands enemies with white heat; the chain reaches out to drag enemies
in, pull the Sunwarden across the arena, or haul a friend out of danger. They
are a bruiser: they stand in the middle of the fight, trade blows and protect
the people standing next to them.

The class plays as a loop of building Zeal with Physical hammer and chain
blows, then spending it on Radiant strikes. Every point of Radiant damage the
Sunwarden lands pays a tithe: part of it becomes an absorb shield on the most
hurt ally nearby. The Sunwarden also gains Zeal when allies near them take
damage, so the class gets stronger when the enemy team commits to a target
next to them. It is best at holding a fight together around one point:
peeling for a healer, punishing melee that dive its team, and keeping
pressure on a target while its own team stays shielded.

Its weakness is that it needs contact and company. Zeal decays when it is not
hitting, Sun Tithe only reaches allies within 12 m, and almost all of its
damage and protection is Radiant, so a Radiant lockout or a silence turns it
into a slow Physical brawler for a few seconds. It has less raw burst than
the Gladiator and less reach than any caster. **Signature mechanic: Sun
Tithe**, Radiant damage dealt becomes absorb shields on nearby allies. No
other class turns its offence directly into team protection.

## Kit summary

| Category | Count | Abilities |
|---|---|---|
| Damage: Filler / Builder | 2 | Anvil Blow, Chainsweep |
| Damage: Core Spender | 1 | Searbrand |
| Damage: Major Burst Cooldown | 1 | Molten Vigil |
| Damage: Mini-Burst / Setup | 1 | Crucible Blow |
| Damage: Execute | 1 | Sundown |
| **Damage & Burst total** | **6** (range 5–8) | |
| CC: Interrupt | 1 | Chainbite |
| CC: Hard Stun | 1 | Anvilfall |
| CC: Spammable / Long CC | 0 | none |
| CC: Instant / Micro-CC | 2 | Kiln Flash, Shackle Wrap |
| CC: Snare | 1 | Hobbling Chain |
| CC: Root / Knockback / Pull | 1 | Chain Haul |
| **Crowd Control total** | **6** (range 5–9) | |
| Def: Universal CC Break | 1 | Break Free (shared) |
| Def: Major Defensive | 1 | Slagskin |
| Def: Minor Defensive | 1 | Tempered Hide |
| Def: Self-Sustain / Off-Heal | 1 | Ember Mend |
| **Defensives total** | **4** (range 3–6) | |
| Mob: Gap Closer / Escape | 1 | Chainvault |
| Mob: Sprint / Snare Immunity | 1 | Kindled Stride |
| **Mobility total** | **2** (range 2–4) | |
| Util: Healing Reduction | 1 | Slagburn |
| Util: Offensive Purge | 1 | Scour |
| Util: Defensive Cleanse | 1 | Burn Clean |
| Util: Teammate Peel | 2 | Rescue Chain, Hearthring |
| **Team Utility total** | **5** (range 3–6) | |

**Totals:** 23 actives (22 class abilities plus the shared CC break) and 2
passives (Sun Tithe, White Heat). **Area abilities (3):** area damage (1):
Molten Vigil (only during the burst cooldown, Searbrand splashes around its
target, at most 2 extra enemies); area CC (1): Kiln Flash (around caster
6 m, at most 3 enemies); team zone (1): Hearthring (ground circle, allies
take less damage; no effect on enemies). Every other ability is single
target.

## Abilities

**Numbers:** the amounts below are the design intent, written as
percentages of the 30,000 reference pool. The source of every number in
play is [`assets/data/classes/sunwarden.toml`](../../assets/data/classes/sunwarden.toml)
(the bots' thresholds in [`assets/data/bots/sunwarden.toml`](../../assets/data/bots/sunwarden.toml);
shared rules such as the global cooldown, diminishing returns and control
breaks in [`combat.toml`](../../assets/data/combat.toml)): tune there, not
here. The data matches this file as of 2026-12-13, with the differences
listed under Open questions; where they ever differ, the data is what
plays.

### Damage & Burst Kit

### Anvil Blow
- **Category:** Filler / Builder
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 20 Zeal
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** 5% Physical damage. School: Weapon (a weapon blow; Disarm
  blocks it).
- **Dispel:** None (physical: a weapon blow, nothing lasts).
- **Use:** the default button between Radiant strikes; two blows fund one
  Searbrand.
- **Icon brief:** a squat forge hammer striking an anvil-shaped shower of
  orange sparks, dark iron background, heavy and plain.

### Chainsweep
- **Category:** Filler / Builder
- **Cast:** instant · **Cooldown:** 8 s · **GCD:** normal
- **Cost:** generates 15 Zeal, or 25 if the target is slowed or rooted
- **Range / target:** 5 m, Enemy
- **Area:** single target
- **Effects:** the chain sweeps low across one enemy's legs: 5% Physical
  damage. If the target is slowed or rooted (Conditional, target has
  effect), it generates 25 Zeal instead of 15. School: Weapon.
- **Dispel:** None (physical: a weapon blow, nothing lasts).
- **Use:** builds Zeal from just outside hammer reach; pairs with Hobbling
  Chain or Chain Haul's root to refill Zeal quickly on one target.
- **Icon brief:** a blackened chain whipping low across the ground at a
  pair of legs, motion streaks in dull gold, side view.

### Searbrand
- **Category:** Core Spender / Hard-Hitter
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 35 Zeal
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target; only during Molten Vigil, a splash around the
  target 3 m (at most 2 extra enemies, see Molten Vigil)
- **Effects:** 9.75% Radiant damage (the user's decision 2026-12-14: 25%
  less, from 13%). Sun Tithe turns 20% of it into an absorb shield on an
  ally. School: Radiant.
- **Dispel:** None (nothing lasts).
- **Use:** the main hit; pressing it both forces the enemy to react and
  shields the Sunwarden's own team.
- **Icon brief:** a hammer face pressed into dark metal, leaving a
  white-hot sun-shaped brand, glow bleeding into black.

### Molten Vigil
- **Category:** Major Burst Cooldown (secondary: area damage)
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** only while active, Searbrand also hits enemies within 3 m of
  its target (around target 3 m) for 50% damage; at most 2 extra enemies
  (3 in all), nearest to the main target first. This is the kit's only area
  damage, and it is gated by this 120 s cooldown. Not telegraphed beyond
  the visible molten aura, which tells enemies to spread out.
- **Effects:** for 15 s: Radiant damage done +20%; Zeal generated +50%; Sun
  Tithe converts 30% instead of 20%. A molten glow covers the hammer and
  the Sunwarden's arms (visible buff). School: Radiant.
- **Dispel:** Magic (a Radiant buff, the user's decision 2026-12-13).
- **Use:** opens the team's main kill window; the extra shielding also
  covers the counter-burst that follows.
- **Icon brief:** a hammer held upright, its head dripping molten gold,
  ringed by a pale sun disc, intense white-yellow on deep red.

### Crucible Blow
- **Category:** Mini-Burst / Setup Cooldown
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** normal
- **Cost:** generates 30 Zeal
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** 8% Physical damage, then 8% Radiant damage. The target takes
  10% more damage from all sources for 6 s (debuff). Two effects with
  their own schools: Weapon for the blow, Radiant for the second hit.
- **Dispel:** Magic for the debuff (in its own Radiant school, the user's
  decision 2026-12-13); the weapon blow leaves nothing else.
- **Use:** pressed after a stun or with a teammate's cooldown to spike a
  target between Molten Vigil windows; refills Zeal at once.
- **Icon brief:** a cracked stone crucible split by a hammer, molten metal
  spilling out, orange and charcoal.

### Sundown
- **Category:** Execute / Finisher
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** 30 Zeal
- **Range / target:** melee reach (3 m), Enemy; only usable when the target is below 30%
  health (Conditional, target health below)
- **Area:** single target
- **Effects:** 18% Radiant damage. School: Radiant.
- **Dispel:** None (nothing lasts).
- **Use:** closes a kill through healing once Slagburn has cut it.
- **Icon brief:** a hammer silhouette against a sun half sunk below a
  dark horizon, crimson and gold.

### Crowd Control & Disruption

### Chainbite
- **Category:** Interrupt / Spell Lock
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** off
- **Cost:** none
- **Range / target:** 8 m, Enemy
- **Area:** single target
- **Effects:** the chain's hooked end snaps at the target: interrupts the
  current cast and locks out that spell's school for 3 s. School: Weapon.
- **Dispel:** None (a weapon technique; the lockout is no aura).
- **Use:** stops a heal or a big cast from just outside melee reach.
- **Icon brief:** a hooked chain end biting into a glowing rune mid-air,
  rune shattering, steel grey with a burst of white.

### Anvilfall
- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** none
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** an overhead hammer blow: 3% Physical damage and a 3 s Stun
  (the user's decision 2026-12-14, down from 4 s). School: Weapon.
- **Dispel:** None (physical: a weapon blow's stun).
- **Use:** locks the kill target out of its defensives at the start of
  Molten Vigil or Crucible Blow.
- **Icon brief:** a hammer coming straight down like a falling anvil,
  impact ring and dust, heavy black and amber.

### Kiln Flash
- **Category:** Instant / Micro-CC (secondary: area CC, peel)
- **Cast:** 0.4 s cast · **Cooldown:** 60 s · **GCD:** normal
- **Cost:** none
- **Range / target:** Self
- **Area:** around caster 6 m; at most 3 enemies, nearest first;
  telegraphed by the cast bar and a swelling white glow on the Sunwarden.
  The kit's only area crowd control.
- **Effects:** a blinding pulse of furnace light: Incapacitate for 2.5 s
  (any damage breaks it) on each enemy hit. Each unit hit gets its own DR in
  the Incapacitate kind. Weaker than the single-target micro-CC: as long
  as Shackle Wrap's 2.5 s but broken by any damage and on a longer
  cooldown (60 s against 40 s).
  School: Radiant.
- **Dispel:** Magic (a Radiant control).
- **Use:** peels a dive off a healer, or stops up to three attackers long
  enough to reset; teammates must hold damage on the flashed units (any
  damage breaks it, the Sunwarden's own Slagburn ticks too, the user's
  decision 2026-12-13).
- **Icon brief:** a figure with a raised hammer flaring pure white, rays
  breaking outward, washed-out yellow over black.

### Shackle Wrap
- **Category:** Instant / Micro-CC
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 8 m, Enemy
- **Area:** single target
- **Effects:** the chain coils the target's weapon arm: Disarm for 2.5 s
  (no weapon blows; the user's decision 2026-12-13, down from 4 s).
  School: Weapon.
- **Dispel:** None (physical: a weapon technique's disarm).
- **Use:** shuts down a melee attacker's burst on an ally, or answers an
  enemy Gladiator's window.
- **Icon brief:** a chain wrapped tightly around a gauntleted forearm,
  sword falling away, cold iron with a faint orange edge.

### Hobbling Chain
- **Category:** Snare / Slow
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 5 Zeal
- **Range / target:** 10 m, Enemy
- **Area:** single target
- **Effects:** 2% Physical damage; movement speed reduced 50% for 6 s.
  School: Weapon.
- **Dispel:** None (physical: a weapon blow's slow).
- **Use:** keeps a kiting caster in hammer range or slows a diver chasing
  the healer.
- **Icon brief:** a chain lashed around a running ankle, links dragging in
  the dust, muted grey and rust.

### Chain Haul
- **Category:** Root / Knockback / Pull
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 20 m, Enemy, needs line of sight
- **Area:** single target
- **Effects:** pulls the target to a point 2 m in front of the Sunwarden
  (forced movement over 0.3 s; the pull uses the shared Displacement DR
  kind), then roots them for 1 s (Root DR). School: Weapon.
- **Dispel:** None (physical: the pull and its root).
- **Use:** drags a caster out from behind a pillar, or yanks a diver off a
  healer into the Sunwarden's team.
- **Icon brief:** a taut chain hauling a stumbling silhouette forward,
  strong diagonal composition, iron and ember tones.

### Defensives & Anti-CC

### Break Free (shared)
- **Category:** Universal CC Break
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** clears all loss-of-control effects. This is the common
  ability shared by every class; its name, art and exact numbers are set by
  the shared kit, not here.
- **Use:** breaks a stun or fear that would let the enemy finish a burst.
- **Icon brief:** set by the shared kit.

### Slagskin
- **Category:** Major Defensive
- **Cast:** instant · **Cooldown:** 180 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** for 8 s: damage taken reduced 25% (the user's decision
  2026-12-14, halved from 50%); each enemy hit taken
  generates 3 Zeal. The skin turns to black, cracked slag (visible buff).
  School: Radiant.
- **How it looks** (2026-12-25, pending the user's look): a front of fire
  climbs the body from the feet in about half a second and leaves black,
  broken rock with fire drifting in its cracks; flames tear off shoulders,
  forearms and calves and trail behind a run; coals lie round the feet. It
  starts hard and burns lower after 1.5 s. Each direct enemy hit flares the
  cracks on the side it came from (all over, if the attacker is hidden from
  the viewer). It ends cooling from the feet up, and the crust falls off
  ([ADR 0171](../decisions/0171-skins-drawn-on-the-body.md) as amended).
- **Dispel:** Magic (a Radiant buff).
- **Use:** traded against the enemy's major burst; the Zeal it builds lets
  the Sunwarden answer with Searbrands and their shields.
- **Icon brief:** a face and shoulders crusted in dark slag, glowing red
  seams, smoke, mostly black with hot cracks.

### Tempered Hide
- **Category:** Minor Defensive / Wall
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** absorb shield of 15% max health for 8 s. School: Radiant.
- **Dispel:** Magic (a Radiant shield).
- **Use:** traded against a mini-burst, or pressed early when diving into
  three enemies.
- **Icon brief:** a hammered metal plate with a quench-mist rising off it,
  blue-steel and pale gold.

### Ember Mend
- **Category:** Self-Sustain / Off-Heal
- **Cast:** 1.5 s cast · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** 25 Zeal
- **Range / target:** 20 m, Friendly (includes self)
- **Area:** single target
- **Effects:** heals 14% of max health. School: Radiant.
- **Dispel:** None (an instant heal, nothing lasts).
- **Use:** stabilises the Sunwarden or an ally behind cover while the
  healer is crowd-controlled; the cast can be interrupted.
- **Icon brief:** a gauntleted hand cupping a single warm ember over a
  wound, soft orange on deep brown-black.

### Mobility & Positioning

### Chainvault
- **Category:** Gap Closer / Escape
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** normal
- **Cost:** generates 10 Zeal
- **Range / target:** 20 m, Enemy or Friendly, needs line of sight
- **Area:** single target
- **Effects:** the chain hooks the target and the Sunwarden is pulled to a
  point beside them over 0.4 s (forced self-movement). No damage. School:
  Weapon.
- **Dispel:** None (nothing lasts).
- **Use:** on an enemy, a gap closer; on an ally, an escape that also puts
  the Sunwarden where it can protect them.
- **Icon brief:** a figure flying along a taut chain toward a distant hook,
  speed lines, iron grey and sunset orange.

### Kindled Stride
- **Category:** Sprint / Snare Immunity
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** removes roots and slows; for 4 s movement speed +40% and
  immune to roots and slows. Glowing footprints (visible). School: Radiant.
- **Dispel:** Magic (a Radiant buff).
- **Use:** breaks a kite or reaches a teammate in trouble.
- **Icon brief:** a boot leaving burning footprints on dark stone, flames
  trailing back, gold and ember red.

### Buffs, Debuffs & Team Utility

### Slagburn
- **Category:** Healing Reduction Debuff
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 15 Zeal
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** Radiant damage over time, 1% every 2 s for 12 s (6% total);
  healing received reduced 30% for 12 s (debuff). Ticks feed Sun Tithe.
  School: Radiant.
- **Dispel:** Magic for the burn; the healing reduction is None (no healing
  reduction is ever dispellable).
- **Use:** kept on the kill target for the whole push.
- **Icon brief:** a smouldering black crust spreading over skin, faint red
  glow underneath, drab and sickly.

### Scour
- **Category:** Offensive Purge / Strip
- **Cast:** instant · **Cooldown:** 12 s · **GCD:** normal
- **Cost:** 10 Zeal
- **Range / target:** 8 m, Enemy
- **Area:** single target
- **Effects:** 3% Radiant damage, then removes one beneficial aura from the
  target: absorb shields first, then heal-over-time, then other buffs
  (at random within each group). School: Radiant.
- **Dispel:** None (nothing lasts).
- **Use:** strips a shield or a HoT before Searbrand or Sundown lands.
- **Icon brief:** a lash of white flame peeling a translucent shield off a
  silhouette like a shell, bright on dark blue.

### Burn Clean
- **Category:** Defensive Cleanse
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 20 m, Friendly (includes self)
- **Area:** single target
- **Effects:** removes one harmful damage-over-time aura (Poison, Blood,
  Shadow, Nature or Bleed: the flame cauterises a wound) from the target,
  chosen at random. School: Radiant.
- **Dispel:** None (nothing lasts).
- **Use:** burns off a dangerous DoT or a contagion before it spreads; a
  slow cleanse compared with a healer's.
- **Icon brief:** green rot curling away in a clean white flame on an open
  palm, white, gold and fading green.

### Rescue Chain
- **Category:** Teammate Peel / External Utility
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 20 m, Friendly (not self), needs line of sight
- **Area:** single target
- **Effects:** the chain wraps the ally and hauls them to a point beside
  the Sunwarden over 0.4 s (forced movement); for 4 s they take 20% less
  damage. It does not break crowd control on its own. A friendly move: it
  does not use the enemy Displacement DR. School: Weapon.
- **Dispel:** None (a weapon technique: its damage reduction is physical).
- **Use:** pulls a stunned or cornered healer out of a burst and into the
  Sunwarden's reach, where Sun Tithe and Hearthring cover them.
- **Icon brief:** a chain looped around an ally's waist, pulling them back
  toward a hammer-bearer, protective arc, warm gold on grey.

### Hearthring
- **Category:** Teammate Peel / External Utility (secondary: team zone)
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 20 m, Ground
- **Area:** ground circle 6 m (zone 8 s); the kit's one team zone; affects
  allies inside only (no effect on enemies, so it is not area CC);
  telegraphed: the ring is drawn on the ground for its whole duration.
- **Effects:** allies inside take 20% less damage. The effect applies
  while inside and ends 0.5 s after leaving. School: Radiant.
- **Dispel:** Magic (the ring's Radiant protection on each ally inside).
- **Use:** placed on the healer or on the fight's centre during the
  enemy's burst; the Sunwarden's team holds the ring, and Rescue Chain can
  haul a stranded ally into it.
- **Icon brief:** a ring of embers glowing on flagstones, figures inside
  lit warm, outside in shadow, top-down, gold on black.

## Passives

### Sun Tithe
- **Category:** passive (signature; team protection)
- **Range / target:** the friendly unit with the lowest health percentage
  within 12 m of the Sunwarden, never the Sunwarden itself: with no ally
  in range (in 1v1, always) it shields no one (the user's decision
  2026-12-14; it fell back to the Sunwarden before).
- **Effects:** 20% of all Radiant damage the Sunwarden deals (30% during
  Molten Vigil; the user's decision 2026-12-13, halved from 40% and 60%)
  becomes an absorb shield on that unit. The shield lasts 8 s,
  new tithes add to it, and it holds at most 20% max health per unit. A
  faint gold thread from the Sunwarden to the shielded ally shows each
  tithe (visible). Tithe comes almost entirely from single-target Radiant
  hits (Searbrand, Crucible Blow, Sundown, Slagburn ticks, Scour), so it
  does not depend on hitting several enemies; the Molten Vigil splash also
  tithes, which only adds shielding during the burst window.
- **Dispel:** Magic (its shields are Radiant, the user's decision
  2026-12-13); the passive itself cannot be removed.
- **Use:** stay near allies and land Radiant strikes; the enemy can reduce
  it by spreading the Sunwarden's team, purging the shields or locking out
  Radiant.
- **Icon brief:** a small sun disc above an open hand, thin gold threads
  running from it to distant figures, gold on deep navy.

### White Heat
- **Category:** passive (resource-gated buff)
- **Effects:** while Zeal is 60 or more, Radiant damage done +10%. The
  hammer head glows white while it lasts (visible), so opponents can see
  when the next Searbrand is dangerous.
- **Dispel:** None (a passive's buff).
- **Use:** rewards keeping Zeal high instead of spending it the moment it
  reaches 35, and gives decay a cost.
- **Icon brief:** a hammer head glowing white-hot at the edges, heat
  shimmer, white and yellow on charcoal.

## Gameplay loop

**Opener.** The Sunwarden enters with Chainvault (onto an enemy, or onto an
ally standing near the target) and lands Anvil Blow and Hobbling Chain to
reach 35 Zeal. Slagburn goes on the kill target early. Chain Haul is held
to pull a caster or healer out of cover, not used for the approach.

**Burst window.** With a partner ready: Anvilfall on the target, Molten
Vigil (off GCD), Crucible Blow, then Searbrand as often as Zeal allows,
keeping Zeal above 60 for White Heat where possible. Scour removes a shield
before the big hits; Sundown finishes below 30%. While this happens, Sun
Tithe pours shields onto the lowest ally nearby, so the enemy's counter-
burst lands on a shielded team. If other enemies stand within 3 m of the
target, the Vigil splash also catches up to two of them; this is the only
time the Sunwarden deals area damage, so the window stays a single-target
kill attempt.

**Defensive trade.** When the enemy's major burst lands, the Sunwarden
chooses between itself and its team. On itself: Slagskin (which also feeds
Zeal) or Tempered Hide for a smaller trade. On the team: Hearthring over the
target, Rescue Chain to pull them in, Kiln Flash to incapacitate up to three
attackers, Shackle Wrap on a melee diver, Chainbite on a key cast.

**Reset.** Between windows the Sunwarden keeps Zeal alive with Anvil Blow
and Chainsweep (decay starts after 5 s idle; Chainsweep on a slowed target
refills fastest), uses Ember Mend behind cover
if the healer is controlled, Burn Clean on a dangerous DoT, and keeps
Slagburn up. Allies taking damage near it keep Zeal flowing, so the class
does not fall far behind in a long fight.

## Strengths, weaknesses and counterplay

**Strengths.** Very good at protecting a healer or a caster partner from
melee dives: pulls, disarm, incapacitate, a damage-reduction zone and
shields all point the same way. Steady single-target pressure with healing
reduction and a purge. Has reach for a melee class (5–10 m lashes, 20 m
hauls and vault).

**Weaknesses.** Lower single-target burst than the Gladiator, and slower
to start (needs Zeal). Little area damage: outside Molten Vigil it cannot
punish a stacked team, and Kiln Flash catches at most three enemies. Almost
all damage and protection is Radiant, so a Radiant lockout or a silence
reduces it to Anvil Blow, Chainsweep and its chain tools. Disarm stops
its weapon blows and chain techniques. Sun Tithe needs allies within 12 m; a split team loses most of its value. Zeal decays,
so being kited or crowd-controlled for long costs resources.

**What it beats.** Melee teams that dive one target (Gladiator,
Nightblade) and short-range casters who must stand near its team. **What
beats it.** Long-range casters who kite and separate it from allies
(Riftcaller-style displacement), and teams with purges or many interrupts
that can strip tithe shields and lock out Radiant.

**Reading its threats.** A white-glowing hammer means 60+ Zeal and White
Heat: expect Searbrand. The molten arm glow is Molten Vigil: trade a
defensive or move out of the 3 m splash. Slag skin means Slagskin: switch
target or wait it out. Kiln Flash has a 0.4 s cast and swelling glow:
interrupt it or step out of 6 m. Hearthring is drawn on the ground for its
whole duration: switch to a target outside it or wait 8 s. Gold threads show which ally
is being shielded and how often, a cue for purges.

## New mechanics

- **Melee auto attacks** at the two-handed rate (TEMPLATE.md), granting Zeal
  per swing; Disarm stops them.
- **Zeal resource:** gain on hits, gain from damage taken by allies within
  12 m (1 Zeal per 2% health, at most 5 per second), gain from damage taken
  by self (Slagskin), decay of 10 per second after 5 s without gain, reset
  to 0 per round.
- **Radiant damage category,** plus a Radiant DamageDone modifier.
- **Schools for lockout:** Radiant and Weapon schools; Weapon abilities
  count as weapon blows (blocked by Disarm, allowed under Silence).
- **Area resolution:** around caster with a target cap, nearest first
  (Kiln Flash 6 m, 3 enemies), around target splash with a target cap
  (Molten Vigil 3 m, 2 extra), ground circle zone with enter/leave effects
  on allies only (Hearthring 6 m, 8 s).
- **Displacement DR kind** for the Chain Haul pull (shared with other
  knockbacks and pulls).
- **Absorb shields** with a duration, additive stacking and a cap per unit.
- **Damage-to-shield proc (Sun Tithe):** a percentage of the caster's
  Radiant damage becomes a shield on the lowest-health ally in range.
- **Smart friendly target selection** (lowest health percentage in radius).
- **Resource-gated passive buff** (White Heat at 60+ Zeal).
- **Buffs that modify other abilities** (Molten Vigil: resource generation,
  tithe rate, Searbrand splash).
- **Forced movement:** pull an enemy to the caster (Chain Haul), pull an
  ally to the caster (Rescue Chain), pull the caster to a target
  (Chainvault).
- **Snare and root immunity and removal** (Kindled Stride).
- **Healing reduction** debuff (Slagburn).
- **Offensive purge** with a removal priority (Scour).
- **Defensive cleanse** of DoT auras by category (Burn Clean).
- **Shared universal CC break.**
- **Damage-taken-triggered effects** (Slagskin Zeal per hit).

## Open questions

- Is Sun Tithe at 20% (30% in Vigil; halved from 40% and 60% by the
  user's decision 2026-12-13) with a 20% cap too much free shielding in
  3v3, where it always finds a target? Compare with a 2v2 value or an
  internal cooldown per ally.
- Does Witness Zeal (from allies being hurt) reward the enemy for ignoring
  the Sunwarden? Watch whether teams just tunnel its partner.
- Kiln Flash: 2.5 s area incapacitate on a 60 s cooldown, or 2 s and 60 s?
  With a cap of 3 it must stay weaker than Shackle Wrap; check whether it
  is too strong against a full team dive. Shackle Wrap's disarm is now
  2.5 s too (2026-12-13), so only the damage break and the longer cooldown
  keep Kiln Flash the weaker; is that enough, or should it drop to 2 s?
- ~~Molten Vigil splash: Searbrand has no cooldown, so the splash can land
  several times in 15 s. If that reads as spammable area damage, limit it
  to one splash every 3 s or the first three Searbrands.~~ Decided
  2026-12-13: every Searbrand in the Vigil splashes.
- Hearthring lost its slow: is 20% less damage alone worth 120 s, or
  should the cooldown drop to 90 s?
- Should Rescue Chain's friendly pull share a DR with enemy displacement,
  so a haul cannot be chained with an enemy knockback on the same ally?
- ~~Should Rescue Chain be allowed on a stunned ally, or does pulling a
  stunned healer out of a burst remove too much counterplay?~~ Decided
  2026-12-13: yes, a stunned ally is pulled; a root still holds it.
- Proposed default (2026-12-13): Sun Tithe may shield an allied summon
  or companion when it is the lowest-health ally in reach (summons count
  as allies, as they do for Witness). Keep it, or tithe players only?
- Is the Radiant lockout too punishing (almost the whole kit) or the right
  counterplay? A 3 s lockout may need to be shorter against this class.
- Is Chain Haul plus Anvilfall plus Molten Vigil too reliable a kill combo
  against casters? Consider a longer Chain Haul cooldown.
- Zeal decay timing (5 s, 10 per second) against the 20 m kite pattern of
  casters: tune with real matches.
- ~~Weapon school: should a Weapon lockout from an interrupt exist?~~
  Decided 2026-12-12: no; Disarm covers weapon blows.

Found while building the looks, tooltips and guide (2026-12-13), open for
the user:

- **Passive looks (proposed).** The kit file calls Sun Tithe's gold thread
  and White Heat's white hammer visible; the client drew nothing for a
  passive ability before. A passive that names a look of its own now
  draws it (ADR 0127, the Sunwarden section); one without still draws
  nothing. Sun Tithe's thread and shield motes may be busy with Slagburn
  ticking every 2 s: keep, dim or drop?
- **Words without a number.** Hearthring's "briefly after leaving" is
  0.5 s in the data, and Molten Vigil's tooltip says "Sun Tithe absorbs
  more" (Sun Tithe's own tooltip gives 30%); Searbrand's says it "also
  hits enemies near your target" in the Vigil (the Vigil's tooltip
  gives 50%, 2 enemies and 3 m). Each could gain a placeholder later.
- **The guide's Resource line** lists every Zeal gain in 237 of its 240
  characters, so it no longer says what Zeal pays for (Radiant strikes,
  the off-heal and the purge); the Witness cap of 5 a second is left out.
  Readable, or too dense?
