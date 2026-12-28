# PlagueDoctor

**Role:** Caster · **Status:** Built and playable, 2026-12-14 (Phase 3
slices 1 and 3: steps a–c and e–g; icons, step d, in their own slice,
2026-12-16; see [Status](#status)). The changes below marked "proposed, to confirm" were
taken as recommended while the user was away; see Open questions.
**Resource:** Mana + Toxicity.
- **Mana** (0–100) pays for utility, crowd control, defensives and the
  strains. Starts full, regenerates 1.5 per second in combat and 5 out of
  it ([ADR 0191](../decisions/0191-regeneration-in-and-out-of-combat.md);
  2 at all times until 2026-12-24), never decays. It is the
  long-fight limit: every strain, control or utility button drains the
  pool, while Bile Needle, the basic spell, is free (proposed, to
  confirm).
- **Toxicity** (0–100) pays for the damage spenders. Starts at 0. Gained
  from the builders (Bile Needle +12, Toxic Dart +15), from every tick of
  the PlagueDoctor's strains on any enemy (+1 per tick per infected
  enemy) and from each Catching Fever jump (+5). Overflow above 100 is
  lost. After 6 s with no strain ticking and no PlagueDoctor damage
  landing, Toxicity drains 5 per second. Spreading strains across the
  enemy team is the fastest way to fill it.

**Range:** long, 30 m for darts and flasks; 25 m for the stun, interrupt
and purge; close range (6–10 m) for Choke Spores and Resin Bloom.
**Damage categories / schools:** Poison and Nature damage. Two spell
schools: **Alchemy** (darts, draughts, flasks, the self-heal; Poison) and
**Nature** (spores, resin, the wasting disease). Locking out one school
leaves the other usable.

## Status

Built in Phase 3 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)
with the faster recipe (2026-12-14). What is implemented:

- **Data** (step a): [`assets/data/classes/plaguedoctor.toml`](../../assets/data/classes/plaguedoctor.toml)
  holds all 21 class abilities, Mana and Toxicity, the passives Catching
  Fever and Virulent Load, Bile Needle as its attack and the guide, with
  the recommendations taken on 2026-12-14 (Open questions 1–7).
- **Behaviour tests and scenario** (step b):
  `crates/arena-sim/src/arena/plaguedoctor_tests.rs` covers every ability
  and the decided rules; a scripted headless scenario
  (`crates/arena-headless/src/plaguedoctor.rs`) uses every ability.
- **Bots** (step c): [`assets/data/bots/plaguedoctor.toml`](../../assets/data/bots/plaguedoctor.toml)
  ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md)), with a
  proof against the Necromancer. The class is playable.
- **Looks and clips** (step e): every ability draws a look of its own in
  [`assets/data/visuals/plaguedoctor.toml`](../../assets/data/visuals/plaguedoctor.toml) (the
  PlagueDoctor section): poison in sickly green (pale `leaf` cores over
  deep `leaf` glows, bile yellow `gold-5` for the darts and spores),
  alchemy in amber over green (`gold-4` over `leaf-2`); no brown, none of
  the Necromancer's teal or the Nightblade's violet glow. The strains are
  its main tell: Sallow Fever a green mist drifting about the chest,
  Wasting Ague grey-green motes withering low about the legs. Each
  Catching Fever jump draws a thin thread of the strain's colour from the
  carrier to the new host; a jumped copy, Fume Flask's Sallow Fever and the
  Censer Vault smoke's slow only flare on their bearer (no flash, clip or
  flight from the PlagueDoctor). Contaminated has its own look (bile-yellow
  motes about the striker's hands), apart from the Shroud's veil on the
  ally (the registry's new `procs` table,
  [ADR 0127](../decisions/0127-class-weapons-swings-tints-and-clips.md)'s
  PlagueDoctor section). Fume Flask and Censer Vault draw glyphs in their
  circles; Resin Bloom an amber ring low around the caster; Plague Bell a
  wide toll ring and a dark green halo. Every spell plays the Cast clip but
  Censer Vault (none; the run plays from the movement). It holds a
  vial cane.
  Toxicity shows on the unit frames' second-resource bar. Pending human
  review.
- **Tooltips and guide** (step f): every tooltip is a template filled from
  the data, its numbers included (seven placeholders added,
  [ADR 0121](../decisions/0121-tooltips-from-data.md)'s amendment); a page
  test snapshots every filled tooltip
  (`tests/domain/plaguedoctor-tooltips.test.ts`). The in-game guide
  ([ADR 0124](../decisions/0124-class-guide.md)) was checked against the
  data (`checked = true`): its lines carry the data's numbers, and
  `the_plaguedoctor_guide_matches_its_data` fails when a retune leaves a
  typed number stale. Pending human review.
- **Icons** (step d): 24 of 24 painted, none pending: the 21 abilities,
  the passives Catching Fever and Virulent Load and the class emblem (an
  alchemist's still dripping bile-green distillate), which the class picker
  and the guide header show. All were made with Meshy's image-to-image
  (nano-banana-2-1) from prompts written to the style brief, with the same
  three style references as the other classes' icons
  ([assets/provenance/icons-plaguedoctor.md](../../assets/provenance/icons-plaguedoctor.md), PlagueDoctor icons). Pending
  human review.

Not built: the faint 5 m ground ring under infected enemies and the
Plague Bell's toll sound (both in the kit's Readability text), a held
flask, censer or bell, a flight for Fume Flask's throw, a finisher-style
mark on the Toxicity bar, and the PlagueDoctor's own clips (see Open
questions).

## Identity

A masked physician who carries the sickness instead of curing it. The
PlagueDoctor fights from 25–30 m with darts and thrown flasks, seeds two
infections (strains) on the enemy team and lets them travel. It is a
pressure caster: its strains spread thin across up to three enemies,
then the PlagueDoctor collects them into one target with a single-target
Caustic Rupture when that target is locked down. Apart from the spreading
strains and one Fume Flask on a long cooldown, its damage is single
target.

The signature mechanic is **Catching Fever**: the PlagueDoctor's strains
jump on their own from an infected enemy to an uninfected enemy standing
within 5 m in line of sight, at most three enemies per strain. No other
class has damage or debuffs that spread through the enemy formation. It
rewards the PlagueDoctor for forcing enemies together (a two-enemy root,
a vapour cloud, a healer hugging a pillar) and rewards opponents who
spread out.

It is best at long fights against teams that stack, at keeping healing
reduction on everyone, and at punishing melee that stand on their
healer. Its weaknesses: most of its burst needs cast time (Bile Needle,
Caustic Rupture), so interrupts and line-of-sight hurt it; it has one
short escape and no immunity; and against a spread-out team with a fast
cleanser its damage falls back to plain single-target darts.

## Kit summary

| Category | Range in TEMPLATE | Count | Abilities |
|---|---|---|---|
| Filler / Builder | 1–2 | 2 | Bile Needle, Toxic Dart |
| Core Spender / Hard-Hitter | 1–2 | 1 | Caustic Rupture (single target) |
| Major Burst Cooldown | 1–2 | 1 | Plague Bell |
| Mini-Burst / Setup Cooldown | 1–2 | 1 | Fume Flask (area damage) |
| Execute / Finisher | 0–1 | 1 | Mercy Dose |
| **Damage & Burst total** | 5–8 | **6** | |
| Interrupt / Spell Lock | 1 | 1 | Throat Needle |
| Hard Stun | 1 | 1 | Rigor Dart |
| Spammable / Long-Duration CC | 0–1 | 1 | Slumber Phial |
| Instant / Micro-CC | 1–2 | 1 | Choke Spores (area CC) |
| Snare / Slow | 1 | 1 | Numbroot Dart |
| Root / Knockback / Pull | 1–2 | 1 | Resin Bloom (area CC) |
| **Crowd Control total** | 5–9 | **6** | |
| Universal CC Break | 1 | 1 | Break Free (shared) |
| Major Defensive / Immunity | 1–2 | 1 | Mithridate |
| Minor Defensive / Wall | 1–2 | 1 | Waxed Coat |
| Self-Sustain / Off-Heal | 1 | 1 | Theriac |
| **Defensives total** | 3–6 | **4** | |
| Gap Closer / Escape | 1–2 | 1 | Censer Vault (area CC: smoke patch) |
| Sprint / Snare Immunity | 1 | 1 | Quicksilver Tonic |
| **Mobility total** | 2–4 | **2** | |
| Healing Reduction Debuff | 0–1 | 1 | Wasting Ague |
| Offensive Purge / Strip | 0–1 | 1 | Lye Wash |
| Defensive Cleanse | 0–2 | 1 | Purging Salts |
| Teammate Peel / External Utility | 1–2 | 1 | Quarantine Shroud |
| **Buffs & Utility total** | 3–6 | **4** | |

**Totals:** 22 actives (including the shared CC break), 2 passives
(Catching Fever, Virulent Load). **Area abilities** (Caster limits: area
damage 1–2, area CC 0–3):
- **Area damage (2):** Catching Fever (passive; spreads the strains, at
  most 3 enemies per strain; Plague Bell speeds it up but does not raise
  the cap) and Fume Flask (ground zone, 40 s cooldown, at most 3
  enemies).
- **Area CC (3):** Choke Spores (cone silence, at most 3 enemies), Resin
  Bloom (root around the caster, at most 3 enemies), Censer Vault's smoke
  patch (slow, at most 3 enemies).
- **Team zone:** none.

Everything else is single target, including Caustic Rupture.

## Abilities

**Numbers:** the amounts below are the design intent, written as
percentages of the 30,000 reference pool. The source of every number in
play is [`assets/data/classes/plaguedoctor.toml`](../../assets/data/classes/plaguedoctor.toml)
(the bots' thresholds in [`assets/data/bots/plaguedoctor.toml`](../../assets/data/bots/plaguedoctor.toml);
shared rules such as the global cooldown, diminishing returns, control
breaks and area caps in [`combat.toml`](../../assets/data/combat.toml)):
tune there, not here. The data matches this file as of 2026-12-14, with
the differences listed under Open questions; where they ever differ, the
data is what plays.

### Damage & Burst Kit

#### Bile Needle
- **Category:** Filler / Builder
- **Cast:** 1.6 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** none (proposed, to confirm: was 3 Mana); generates 12
  Toxicity
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** deals 6% Poison damage. School: Alchemy.
- **Dispel:** None (nothing lasts).
- **Use:** the spammable cast between setups; builds Toxicity for Caustic
  Rupture. Weak while being chased, since the cast stops movement.
- **Icon brief:** a long glass needle dripping yellow-green bile against a
  dark leather background, sickly and sharp.

#### Toxic Dart
- **Category:** Filler / Builder
- **Cast:** instant · **Cooldown:** 6 s · **GCD:** normal
- **Cost:** 10 Mana; generates 15 Toxicity
- **Range / target:** 30 m, Enemy
- **Area:** single target (its strain spreads by Catching Fever)
- **Effects:** deals 4% Poison damage, then applies **Sallow Fever**, a
  Poison damage-over-time strain: 1.5% every 2 s for 12 s (9% total).
  Refreshing it on the same target resets the duration. School: Alchemy.
- **Dispel:** Poison (Sallow Fever).
- **Use:** the opener on every enemy and the instant to press while
  moving; keeps Sallow Fever rolling so Catching Fever has something to
  spread.
- **Icon brief:** a feathered brass dart with a green-glass reservoir
  mid-flight, faint green vapour trail, cold and precise.

#### Caustic Rupture
- **Category:** Core Spender / Hard-Hitter
- **Cast:** 1.8 s cast · **Cooldown:** 12 s · **GCD:** normal
- **Cost:** 40 Toxicity
- **Range / target:** 30 m, Enemy
- **Area:** single target (the cast bar and a swelling green glow on the
  target are the tell)
- **Effects:** deals 12% Poison damage. If the target carries the
  PlagueDoctor's Sallow Fever, the strain is consumed and its remaining
  damage is dealt at once, increased by 50% (up to 13.5% extra). The
  rupture stays on the target: nearby enemies take nothing and catch no
  strain. School: Alchemy.
- **Dispel:** None (nothing lasts).
- **Use:** the hard hit that forces a defensive once the target is
  stunned, rooted or slept elsewhere. Consuming the strain leaves the
  target clean until Toxic Dart or a Catching Fever jump reinfects it.
- **Icon brief:** a cracked glass flask bursting inward on a single
  silhouette in green caustic spray, violent and bright against black.

#### Plague Bell
- **Category:** Major Burst Cooldown
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target (self buff; it changes how strains spread)
- **Effects:** for 12 s: the PlagueDoctor's Poison and Nature damage is
  increased by 20%; Catching Fever pulses every 1 s instead of every 3 s
  and reaches 8 m instead of 5 m (the cap of 3 enemies per strain does
  not change); Toxicity costs are halved (rounding down: Fume Flask's 25 costs 12;
  proposed, to confirm). A tolling
  bell sound and a dark green halo on the caster show the buff to both
  teams.
- **Dispel:** Magic (a buff).
- **Use:** the team's main attack window: open it with both strains
  already spread, then one half-cost Caustic Rupture on the kill target
  (its 12 s cooldown fits one in the bell) and Mercy Dose to finish
  (proposed, to confirm: was "Caustic Rupture twice").
- **Icon brief:** a tarnished iron hand bell wrapped in green mist,
  ringing, ominous and still.

#### Fume Flask
- **Category:** Mini-Burst / Setup Cooldown (secondary: area damage)
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** normal
- **Cost:** 25 Toxicity
- **Range / target:** 30 m, Ground
- **Area:** ground circle 6 m (zone 8 s); at most 3 enemies each tick,
  nearest to the centre first; telegraphed (the flask lands and a
  visible green cloud fills the circle). One of the kit's two area damage
  abilities; the 40 s cooldown keeps it from being spammed.
- **Effects:** up to 3 enemies inside take 1.5% Poison damage each second
  (up to 12%) and catch Sallow Fever on entering and each second they
  stay (refreshing it). Each tick generates 1 Toxicity per enemy hit (at
  most 3). School: Alchemy.
- **Dispel:** Poison (the Sallow Fever it leaves).
- **Use:** thrown on a healer's pillar or on the melee rooted by Resin
  Bloom, between Plague Bell windows; it denies ground and makes stacking
  expensive.
- **Icon brief:** a round stoppered flask tumbling through the air
  trailing thick green fumes, heavy and menacing.

#### Mercy Dose
- **Category:** Execute / Finisher
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** 30 Toxicity
- **Range / target:** 30 m, Enemy; usable only on a target below 30%
  health
- **Area:** single target
- **Effects:** deals 14% Poison damage, plus 3% for each of the
  PlagueDoctor's strains on the target (Sallow Fever, Wasting Ague; up to
  20% total). School: Alchemy.
- **Dispel:** None (nothing lasts).
- **Use:** the instant kill shot through healing once a target dips low.
- **Icon brief:** a small black-glass vial on a silver spoon, one drop
  falling, quiet and final.

### Crowd Control & Disruption

#### Throat Needle
- **Category:** Interrupt / Spell Lock
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** off
- **Cost:** none (every interrupt is free, the user's request of 2026-12-21)
- **Range / target:** 25 m, Enemy
- **Area:** single target
- **Effects:** interrupts the target's cast and locks out that spell's
  school for 4 s. School: Alchemy.
- **Dispel:** None (the lockout is no aura).
- **Use:** kick the enemy healer's big heal or a caster's hard-hitter.
- **Icon brief:** a thin needle piercing a stylised throat silhouette,
  pale skin tones with a green tip, sharp and quick.

#### Rigor Dart
- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** 10 Mana
- **Range / target:** 25 m, Enemy
- **Area:** single target
- **Effects:** Stun for 3 s (a paralytic that locks every muscle;
  proposed, to confirm: was 4 s). School: Alchemy.
- **Dispel:** Magic (crowd control).
- **Use:** on the kill target at the start of a burst window so it cannot
  press defensives while Caustic Rupture lands.
- **Icon brief:** a grey-violet dart sunk into a stiffened, frost-pale
  hand with clenched fingers, frozen and tense.

#### Slumber Phial
- **Category:** Spammable / Long-Duration CC
- **Cast:** 1.7 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** 12 Mana
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** Incapacitate for 7 s (any damage breaks it). On landing,
  the PlagueDoctor's own strains on the target are cured so they do not
  break it, and Catching Fever does not jump onto a unit under the
  PlagueDoctor's incapacitate. Other players' damage-over-time effects
  still break it. School: Alchemy.
- **Dispel:** Magic (crowd control).
- **Use:** sleep the enemy healer for the length of a push. The cost is
  real: it removes your own pressure from that target.
- **Icon brief:** a lavender phial with a drowsy poppy-head stopper
  exhaling soft purple haze, calm and heavy-lidded.

#### Choke Spores
- **Category:** Instant / Micro-CC (secondary: area crowd control)
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** 10 Mana
- **Range / target:** Cone 70°, 10 m reach
- **Area:** cone 10 m / 70°; at most 3 enemies, nearest to the caster
  first; not telegraphed (short reach and a visible spore puff are the
  tell)
- **Effects:** Silence for 3 s on up to 3 enemies in the cone (a coughing
  fit: no spells, weapon blows allowed). Each unit hit has its own
  diminishing returns for Silence. School: Nature.
- **Dispel:** Magic (crowd control).
- **Use:** stop up to three casters at once, or silence a healer and a nearby
  caster to start a push. Shorter than the kit's single-target control
  (Rigor Dart 3 s on the same 45 s cooldown, Slumber Phial 7 s), because
  it can catch three enemies.
- **Icon brief:** a fan of ochre spores bursting from a split seed pod,
  choking yellow-brown cloud, dry and harsh.

#### Numbroot Dart
- **Category:** Snare / Slow
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 6 Mana
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** deals 2% Nature damage and slows movement by 50% for 6 s.
  School: Nature.
- **Dispel:** Magic (crowd control: the slow).
- **Use:** kept on melee chasing the PlagueDoctor or its healer, and on
  casters trying to reach a pillar.
- **Icon brief:** a wooden dart with a gnarled root tip, pale blue numbing
  frost spreading from the wound, sluggish and cold.

#### Resin Bloom
- **Category:** Root / Knockback / Pull (secondary: area crowd control)
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 8 Mana
- **Range / target:** Self
- **Area:** around caster 6 m; at most 3 enemies, nearest first; not
  telegraphed (amber resin visibly bursts from the ground on the units
  hit)
- **Effects:** Root for 3 s on up to 3 enemies within 6 m. Damage does
  not break it. Each unit hit has its own diminishing returns for Root.
  School: Nature.
- **Dispel:** Magic (crowd control).
- **Use:** peel up to three melee off yourself or your healer, then step
  away; or hold two enemies in place inside a Fume Flask so Catching
  Fever can pass between them.
- **Icon brief:** sticky amber resin erupting in a ring around a pair of
  boots, honey-gold and glossy.

### Defensives & Anti-CC

#### Break Free (shared)
- **Category:** Universal CC Break
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** removes every loss-of-control effect (stun, incapacitate,
  fear) on the caster. The shared common ability, defined once in
  TEMPLATE.md.
- **Use:** answer the enemy's hard stun during their burst.
- **Icon brief:** shared icon, decided with the common ability.

#### Mithridate
- **Category:** Major Defensive / Immunity
- **Cast:** instant · **Cooldown:** 180 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** removes all damage-over-time effects on the PlagueDoctor,
  then for 8 s: damage taken reduced by 50% and immune to Poison damage.
  School: Alchemy.
- **Dispel:** None (it cannot be purged).
- **Use:** traded against the enemy's major burst cooldown; strongest
  against other poisoners and bleed-heavy melee.
- **Icon brief:** a cracked clay jar of dark antidote paste with a
  serpent coiled around it, protective, deep green and gold.

#### Waxed Coat
- **Category:** Minor Defensive / Wall
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** off
- **Cost:** 10 Mana
- **Range / target:** Self
- **Area:** single target
- **Effects:** an absorb shield of 15% of max health for 10 s (the
  physician's waxed oilskin coat sheds the blows). School: Alchemy.
- **Dispel:** Magic (a buff: the shield).
- **Use:** traded against a mini-burst or used to finish a Bile Needle
  cast under pressure.
- **Icon brief:** the shoulder of a long black waxed coat with water-like
  sheen and droplets beading off, sturdy and dark.

#### Theriac
- **Category:** Self-Sustain / Off-Heal
- **Cast:** 1.5 s cast · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** 20 Mana
- **Range / target:** Self
- **Area:** single target
- **Effects:** heals the PlagueDoctor for 10% of max health (3,000;
  proposed, to confirm: was 15%). School: Alchemy.
- **Dispel:** None (nothing lasts).
- **Use:** cast behind a pillar when the team's healer is controlled.
  Locking out Alchemy also locks this heal.
- **Icon brief:** a mortar and pestle holding a glowing amber paste with
  herbs around it, warm and restorative.

### Mobility & Positioning

#### Censer Vault
- **Category:** Gap Closer / Escape (secondary: area crowd control,
  ground patch)
- **Cast:** instant · **Cooldown:** 25 s · **GCD:** off
- **Cost:** 5 Mana
- **Range / target:** Self
- **Area:** a ground circle of 4 m left at the take-off point (zone 5 s);
  at most 3 enemies slowed at a time, the first to enter; telegraphed
  (visible smoke)
- **Effects:** leaps 12 m in the movement direction (backwards when
  standing still). The swung censer leaves a smoke patch where the leap
  started: up to 3 enemies inside are slowed by 30% while they stay
  (weaker than Numbroot Dart's 50%). The smoke deals no damage and
  spreads no strain.
- **Dispel:** Magic (the smoke's slow).
- **Use:** break away from melee and make them chase through the smoke,
  or reach a pillar after being forced into the open.
- **Icon brief:** a swinging brass censer on a chain trailing grey-green
  smoke in an arc, dynamic and airborne.

#### Quicksilver Tonic
- **Category:** Sprint / Snare Immunity
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** off
- **Cost:** 8 Mana
- **Range / target:** Self
- **Area:** single target
- **Effects:** removes roots and slows on the caster, then for 4 s:
  movement speed +50% and immune to roots and slows. School: Alchemy.
- **Dispel:** Magic (a buff).
- **Use:** cross the arena to a pillar, or escape a root before a melee
  closes in.
- **Icon brief:** a small vial of liquid silver splashing upward, bright
  metallic sheen on dark blue, quick and restless.

### Buffs, Debuffs & Team Utility

#### Wasting Ague
- **Category:** Healing Reduction Debuff
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 8 Mana
- **Range / target:** 30 m, Enemy
- **Area:** single target (it is a strain, so it spreads by Catching Fever)
- **Effects:** applies **Wasting Ague**, a Nature strain for 10 s: healing
  received reduced by 30% and 1% Nature damage every 2 s. Copies spread by
  Catching Fever keep the 30% but last at most 5 s. Cleansing it (a
  Poison cleanse, or one of Nature damage over time) takes the damage over
  time and leaves the healing cut, which is undispellable like every
  healing reduction (proposed, to confirm). School: Nature.
- **Dispel:** Poison for the damage over time; None for the healing
  cut (proposed, to confirm).
- **Use:** kept on the kill target; when the enemy team stacks, it walks
  onto the healer too.
- **Icon brief:** a withered grey-green hand with cracked skin and a faint
  sickly glow, wasting and dry.

#### Lye Wash
- **Category:** Offensive Purge / Strip
- **Cast:** instant · **Cooldown:** 10 s · **GCD:** normal
- **Cost:** 12 Mana
- **Range / target:** 25 m, Enemy
- **Area:** single target
- **Effects:** deals 3% Poison damage and removes one buff from the
  target: absorb shields first, then heal-over-time effects, then other
  magic buffs. School: Alchemy.
- **Dispel:** None (nothing lasts).
- **Use:** burn a shield off the kill target before Caustic Rupture, or
  strip a heal-over-time during a push.
- **Icon brief:** a splash of white caustic lye eating through a glowing
  golden shield edge, hissing and corrosive.

#### Purging Salts
- **Category:** Defensive Cleanse
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** 10 Mana
- **Range / target:** 30 m, Friendly (includes self)
- **Area:** single target
- **Effects:** removes all Poison and Nature damage-over-time effects and
  one slow or root from the target. School: Alchemy.
- **Dispel:** None (nothing lasts).
- **Use:** clean an ally of enemy poisons or free a rooted healer; the
  PlagueDoctor understands toxins from both sides.
- **Icon brief:** coarse white salt crystals pouring from a paper sachet
  over a green stain that fades, clean and bright.

#### Quarantine Shroud
- **Category:** Teammate Peel / External Utility
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** 12 Mana
- **Range / target:** 30 m, Friendly (not self)
- **Area:** single target (it reacts to any enemy that strikes the ally)
- **Effects:** wraps an ally in green vapour for 8 s. Any enemy that hits
  the ally with a weapon blow or spell is **Contaminated**: deals 20% less
  damage for 4 s. Contamination deals no damage and applies no strain,
  so the Shroud does not become a third area damage source. Each enemy
  can be Contaminated once per Shroud. School: Alchemy.
- **Dispel:** Magic (the shroud and the Contamination).
- **Use:** on a teammate under a melee train when their own defensives are
  gone; punishes whoever keeps hitting them.
- **Icon brief:** a translucent green hooded veil draped over a
  silhouette, thin vapour coiling at the hem, quarantined and wary.

## Passives

### Catching Fever
- **Category:** passive (signature; counts as one of the kit's two area
  damage abilities)
- **Area:** chain-like spread, 5 m radius per carrier, line of sight
  required; at most 3 enemies per strain; telegraphed (see below)
- **Effects:** every 3 s, each enemy carrying one of the PlagueDoctor's
  strains (Sallow Fever, Wasting Ague) passes each strain to the nearest
  enemy within 5 m in line of sight that does not carry it, one jump per
  carrier per strain per pulse. The copy has the carrier's remaining
  duration and the same tick damage (Wasting Ague copies last at most
  5 s). A strain can be on at most 3 enemies at once from one
  PlagueDoctor (the area damage cap); no ability or buff raises it. When
  a strain is already on 3 enemies and the PlagueDoctor casts it directly
  on a fourth, the strain leaves the enemy it last cast it on directly
  (not one it reached by a jump) and lands on the new target; if that
  enemy no longer carries it, the copy with the least time left goes
  instead. Recasting a strain on an enemy that already carries it only
  refreshes it. Each jump generates 5 Toxicity. Enemy summons count as carriers and hosts
  and take up a place in the cap. Cleansing a carrier takes only that
  carrier's copy, and leaves Wasting Ague's healing cut (proposed, to
  confirm: was "cures it").
- **Readability:** infected enemies wear a sickly green mist and show a
  faint 5 m ring on the ground, visible to both teams; a thin green thread
  draws between carrier and new host on each jump.
- **Use:** the reason the PlagueDoctor wants enemies close together;
  opponents answer by spreading out and using pillars to break line of
  sight between teammates.

### Virulent Load
- **Category:** passive
- **Effects:** enemies carrying both of the PlagueDoctor's own Sallow
  Fever and Wasting Ague take 10% more Poison damage from it, Sallow
  Fever's ticks included (proposed, to confirm). Data: the passive effect
  `TargetAurasDamage` (RULES_VERSION 44).
- **Use:** rewards keeping both strains up on the kill target before a
  burst window.

## Gameplay loop

**Opener.** From 30 m, Toxic Dart the nearest enemy and Wasting Ague the
kill target. If the enemy team starts close together, Catching Fever
carries both strains across in a few pulses, and Toxicity starts filling
from every tick. Bile Needle fills the rest while the opponents decide
whether to spread out (losing mutual support) or keep stacking.

**Setup and mini-burst.** Around 30–45 s windows: Resin Bloom roots up
to three melee who closed in, Fume Flask goes on top of them, Censer Vault
takes the PlagueDoctor out and its smoke slows up to three chasers. The
flask reseeds Sallow Fever every second on up to three enemies and pays
Toxicity back. Between flasks, the only spreading damage is Catching
Fever; everything the PlagueDoctor presses is single target.

**Burst window.** Slumber Phial the healer (curing your strains on them),
Rigor Dart the kill target, ring Plague Bell, then a half-cost Caustic
Rupture on the kill target; Mercy Dose finishes anyone under 30%.
Under the bell, strains jump every second across 8 m (still at most three
hosts), so a second enemy often ends the window low too.

**Defensive trade.** Against the enemy's major burst, Mithridate (cleans
DoTs, halves damage); against a mini-burst, Waxed Coat. Quarantine Shroud
goes on whichever teammate is being trained. Choke Spores silences a
healer and a caster together when the PlagueDoctor's team is the one
under pressure.

**Reset.** Kite behind a pillar with Numbroot Dart and Quicksilver Tonic,
Theriac to stabilise, keep Toxic Dart and Wasting Ague rolling so
Toxicity is full for the next Plague Bell.

## Strengths, weaknesses and counterplay

**Beats:** teams that stack (melee cleaving together, a healer standing on
its carry); long fights where healing reduction on up to three enemies wins the
attrition; heavy-heal compositions (Wasting Ague spreads, Lye Wash strips
shields and heals over time).

**Loses to:** spread-out teams with a fast cleanser; interrupt-heavy
opponents (Bile Needle, Caustic Rupture, Slumber Phial and Theriac are
casts, and an Alchemy lockout takes the damage and the self-heal at once);
sustained melee pressure once Censer Vault and Resin Bloom are spent.

**How to read and answer it:**
- The green mist and the 5 m ground ring on infected allies show exactly
  where Catching Fever can jump: step out of each other's rings or put a
  pillar between you. Cleanse the first carrier early.
- Plague Bell is audible and visible (bell toll, green halo): trade a
  defensive or break line of sight for its 12 s.
- Caustic Rupture's cast bar and the swelling glow on the target are the
  interrupt cue; it only hits the one target.
- Fume Flask is a visible cloud on a 40 s cooldown that hurts at most
  three enemies: leave it, and once it is spent there is no area damage
  but the strains. Resin Bloom only reaches 6 m and roots at most three:
  melee that wait outside it until it is used, or a fourth unit, can
  stick afterwards. Choke Spores and the Censer Vault smoke also catch at
  most three.
- Lock the Alchemy school to stop the damage and self-heal; the Nature
  school (roots, silences, slows, Wasting Ague) keeps working, so do not
  expect a full shutdown.
- Slumber Phial cures the PlagueDoctor's strains on its target: a
  sleeping healer is a sign the burst window is starting.

## New mechanics

- **Area resolution** for these shapes: ground circle zone (Fume Flask
  6 m for 8 s; Censer Vault patch 4 m for 5 s), cone (Choke Spores 10 m /
  70°), around caster (Resin Bloom 6 m); ground-target position
  representation.
- **Area target caps:** nearest to the centre (or caster) first, 3 for
  Fume Flask ticks, Choke Spores and Resin Bloom; for the Censer
  Vault zone, at most 3 enemies affected at a time, the first to enter.
- **Spreading damage-over-time (Catching Fever):** periodic jump of an
  aura to the nearest unaffected enemy within a radius and line of sight,
  copying remaining duration, with a fixed per-caster host cap of 3 and
  pulse rate / radius that buffs can change.
- **Second resource pool and per-resource rules:** Mana and Toxicity side
  by side, Mana regenerating 2/s (today one shared regen of 10/s),
  Toxicity starting at 0 and draining after 6 s idle.
- **Resource gain on triggers:** per damage-over-time tick on any host, per
  strain jump, per zone tick (the draft data's `OnDotTick`, extended).
- **Consume an aura:** remove the caster's DoT and deal its remaining
  damage at once with a multiplier (Caustic Rupture).
- **Damage scaling by aura count:** bonus per caster strain on the target
  (Mercy Dose) and "target has both auras" bonus (Virulent Load).
- **Healing reduction** (Wasting Ague), with a capped duration for spread
  copies.
- **Absorb shields** (Waxed Coat).
- **Damage-category immunity** (Mithridate immune to Poison damage) and
  self-removal of DoTs.
- **Offensive purge** with a removal priority (absorbs, then HoTs, then
  other buffs) (Lye Wash).
- **Defensive cleanse** by damage category plus one slow or root
  (Purging Salts).
- **Leap** in the movement direction (Censer Vault).
- **Root and slow immunity / removal** (Quicksilver Tonic).
- **Reactive aura (on-hit trigger):** an ally aura that applies effects to
  whoever hits the bearer, once per attacker (Quarantine Shroud).
- **Cost modifier aura:** halve one resource's costs for a duration
  (Plague Bell).
- **Aura interaction rules:** Slumber Phial cures the caster's own strains
  on landing, and spreading skips units under the caster's incapacitate.
- **Universal CC break** (shared Break Free).
- **Spell schools** Alchemy and Nature defined for interrupt lockouts.

## Open questions

Taken as recommended on 2026-12-14 while the user was away (Phase 3 slice
1), each **proposed, to confirm**:

1. Cleansing Wasting Ague's damage over time leaves its healing cut (the
   healing reduction is undispellable); was "cleansing a carrier cures it".
2. Plague Bell fits one Caustic Rupture plus Mercy Dose; was "Caustic
   Rupture twice".
3. Rigor Dart's stun is 3 s; was 4 s.
4. Virulent Load raises Sallow Fever's ticks too (a new data-driven
   passive effect, `TargetAurasDamage`: +X% damage of a category against a
   target bearing the dealer's own auras of every listed ability).
5. Spreading stays as written (the class's signature exception to area
   caps); to be measured with the balance tool.
6. Theriac heals 10% (3,000); was 15%.
7. Bile Needle, the basic spell, costs no Mana (like the Necromancer's
   Pallid Bolt; at 3 Mana a cast it starved the kit, which lost every
   measured match). Mana regenerated 2 a second then (ADR 0191 now). The alternative:
   keep the 3 Mana and regenerate 5 a second.

Defaults taken where the text left a number open (also to confirm):
health 30,000; the attack input casts Bile Needle; Mana regenerates 2 a
second (now by ADR 0191); area crowd control caps at 3; strains pulse every 3 s within 5 m
to at most 3 hosts, Wasting Ague copies lasting 5 s at most; Toxicity +5
per jump, +1 per strain tick, +1 per Fume Flask tick and enemy (3 at
most); dispels as listed under each ability (Sallow Fever Poison; crowd
control, Contamination and buffs Magic; Mithridate undispellable);
halved costs round down; summons carry strains and count toward the cap.

Proposed defaults of slice 3 (2026-12-14, looks, tooltips and guide; user
to review, each **proposed, to confirm**):

- *Palette.* Poison sickly green (`leaf-5` to `-7` over `leaf-2`/`-3`),
  bile yellow over green for Bile Needle, Choke Spores and Contaminated
  (`gold-5`), alchemy amber over green (`gold-4` over `leaf-2`: Resin
  Bloom, Theriac; Mithridate gold over green). The kit's ochre spores are
  drawn bile yellow (ochre is a brown swatch, ADR 0122); the lavender
  sleep (`arcane-5`) and the numbing blue (`sky-5`) keep a green glow, so
  no PlagueDoctor look borrows the Necromancer's teal or the Nightblade's
  violet glow.
- *Strain marks.* Sallow Fever: six green motes drifting slowly about the
  chest; Wasting Ague: five grey-green motes low about the legs turning
  the other way. Both puff small on each tick. Is the difference enough at
  range, with both on one enemy?
- *Catching Fever's thread.* Each jump draws a thin ribbon in the
  strain's colour from the carrier to the new host for 0.7 s, when the
  viewer sees both; the copy only flares on its host (no flash, clip or
  flight from the PlagueDoctor). The kit's faint **5 m ground ring** under
  every infected enemy is not drawn (it needs a per-unit ring, not an area
  ring); the guide's counterplay says "stand more than 5 m apart (the
  green mist)" instead of "out of each other's rings".
- *Zone and proc auras draw no cast.* An aura a zone lays (Fume Flask's
  Sallow Fever, the Censer smoke's slow) or a reactive proc lays on the
  striker (Contaminated) used to make the PlagueDoctor flash, play the
  cast clip and fly a projectile at each bearer every time; now they only
  flare on the bearer. This applies to every class (the Necromancer's
  Gravemire mire slow included); a direct cast of the same ability inside
  the zone still flies and flashes.
- *Contaminated's own look.* Three bile-yellow motes close about the
  striker's hands, turning backwards, and a small burst as it lands; the
  Shroud on the ally is a loose ring of ten pale green motes bobbing from
  hem to shoulder.
- *Fume Flask's throw.* An instant ground cast sends no event, so the
  throw draws no flight or flash; the cloud's nine-pointed glyph appears
  where it lands. A flask flight would need a cast event for ground
  spells (a small protocol change).
- *Plague Bell.* A wide toll ring at chest height (the 8 m reach drawn at
  4 m) and a dark green halo over the head for 12 s; **no bell sound**
  (no spell audio exists yet).
- *Toxicity bar.* Toxicity shows on the unit frames' second-resource bar;
  it has no mark (the mark is a spend-all finisher's least, and the
  PlagueDoctor's spenders have fixed costs). A mark at Caustic Rupture's
  40 is possible: confirm.
- *Held item and clips.* A vial cane since 2026-12-27; no flask, censer or bell
  model is shipped. The repository's CC0 Quaternius props include potions
  (`assets/quaternius/props/Exports/glTF/Potion_1.gltf`, `Potion_4.gltf`)
  that could become a held flask through the finished-weapon build in
  palette colours (no Meshy); not done. Every spell plays the cast gesture
  and Censer Vault none. **Missing clips:** a throw (darts, flasks), a
  censer swing and leap, a bell ring, a drink (Quicksilver Tonic,
  Mithridate) and a spore-pod burst.
- *Tooltips.* Seven placeholders state the numbers that were words:
  `{spread}` ("every 3 seconds within 5 m, on at most 3 enemies at once"),
  `{copy}`, `{zone_damage}`, `{per_aura}`, `{jump}`, `{cost_cut}` and
  `{proc_percent}`. "Magic (Magic)" now reads "(Magic)"; Fume Flask and
  Censer Vault no longer say "within 6 m of you" for a cloud or a patch
  left behind. Plague Bell says "rounded down" for the halved costs.

Considered after a second review and not applied (offered to the user):
Slumber Phial 6 s, Numbroot Dart a 12 s cooldown, Mercy Dose capped at
5,000.

Still open:

- Is a 3-enemy host cap per strain right in 2v2, where it covers the whole
  team plus a pet? Should 2v2 cap at 2?
- Should Catching Fever pick the nearest enemy, or the one with the fewest
  strains, to make spreading more predictable to read?
- Does Wasting Ague spreading to the healer make healing reduction too
  easy to maintain? Shorter spread copies (5 s) are the first lever.
- Is a ranged stun at 25 m too strong for a caster that also has a 7 s
  spammable incapacitate? **Proposed, to confirm:** 3 s (was 4 s).
- Now that Caustic Rupture is single target, does consuming Sallow Fever
  feel rewarding, or like a loss with no reseed to make up for it? If it
  feels bad, leave a fresh strain on the target instead of adding a
  splash back.
- Catching Fever has no cooldown, and Toxic Dart can restart a strain
  every 6 s. Does that make the spread feel like spammable area damage?
  Levers: a per-strain jump cooldown, or spread copies that cannot jump
  again.
- Fume Flask plus Catching Fever both cap at 3 enemies: in 3v3 they can
  cover the whole team. Is a 40 s flask still niche enough, or should its
  cap be 2?
- Mana regen 2/s versus build cost: does the PlagueDoctor run dry in
  long 3v3 rounds, and is that the intended limit?
- Should summons (for example a Necromancer's ghouls) carry strains, or
  is spreading through pets an unreadable side effect?
- Toxicity drain after 6 s: long enough to keep it through a pillar
  reset, short enough to stop pre-filling before a fight?
