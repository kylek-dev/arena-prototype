# PlagueDoctor

**Role:** Caster · **Status:** Proposal, 2026-12-12
**Resource:** Mana + Toxicity.
- **Mana** (0–100) pays for utility, crowd control, defensives and the
  builders. Starts full, regenerates 2 per second, never decays. It is the
  long-fight limit: spamming the builders roughly breaks even, and every
  control or utility button on top drains the pool.
- **Toxicity** (0–100) pays for the damage spenders. Starts at 0. Gained
  from the builders (Bile Needle +12, Toxic Dart +15), from every tick of
  the PlagueDoctor's strains on any enemy (+1 per tick per infected
  enemy) and from each Catching Fever jump (+5). Overflow above 100 is
  lost. After 6 s with no strain ticking and no PlagueDoctor damage
  landing, Toxicity drains 5 per second. Spreading strains across the
  enemy team is the fastest way to fill it.

**Range:** long, 30 m for darts and flasks; 25 m for the stun, interrupt
and purge; close range (6–10 m) for the two area crowd-control spells.
**Damage categories / schools:** Poison and Nature damage. Two spell
schools: **Alchemy** (darts, draughts, flasks, the self-heal; Poison) and
**Nature** (spores, resin, the wasting disease). Locking out one school
leaves the other usable.

## Identity

A masked physician who carries the sickness instead of curing it. The
PlagueDoctor fights from 25–30 m with darts and thrown flasks, seeds two
infections (strains) on the enemy team and lets them travel. It is a
pressure caster: its damage is spread thin across several enemies, then
collected into one target with a Caustic Rupture when that target is
locked down.

The signature mechanic is **Catching Fever**: the PlagueDoctor's strains
jump on their own from an infected enemy to an uninfected enemy standing
within 5 m in line of sight. No other class has damage or debuffs that
spread through the enemy formation. It rewards the PlagueDoctor for
forcing enemies together (roots, a vapour cloud, a healer hugging a
pillar) and rewards opponents who spread out.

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
| Core Spender / Hard-Hitter | 1–2 | 1 | Caustic Rupture |
| Major Burst Cooldown | 1–2 | 1 | Plague Bell |
| Mini-Burst / Setup Cooldown | 1–2 | 1 | Fume Flask |
| Execute / Finisher | 0–1 | 1 | Mercy Dose |
| **Damage & Burst total** | 5–8 | **6** | |
| Interrupt / Spell Lock | 1 | 1 | Throat Needle |
| Hard Stun | 1 | 1 | Rigor Dart |
| Spammable / Long-Duration CC | 0–1 | 1 | Slumber Phial |
| Instant / Micro-CC | 1–2 | 1 | Choke Spores |
| Snare / Slow | 1 | 1 | Numbroot Dart |
| Root / Knockback / Pull | 1–2 | 1 | Resin Bloom |
| **Crowd Control total** | 5–9 | **6** | |
| Universal CC Break | 1 | 1 | Break Free (shared) |
| Major Defensive / Immunity | 1–2 | 1 | Mithridate |
| Minor Defensive / Wall | 1–2 | 1 | Waxed Coat |
| Self-Sustain / Off-Heal | 1 | 1 | Theriac |
| **Defensives total** | 3–6 | **4** | |
| Gap Closer / Escape | 1–2 | 1 | Censer Vault |
| Sprint / Snare Immunity | 1 | 1 | Quicksilver Tonic |
| **Mobility total** | 2–4 | **2** | |
| Healing Reduction Debuff | 0–1 | 1 | Wasting Ague |
| Offensive Purge / Strip | 0–1 | 1 | Lye Wash |
| Defensive Cleanse | 0–2 | 1 | Purging Salts |
| Teammate Peel / External Utility | 1–2 | 1 | Quarantine Shroud |
| **Buffs & Utility total** | 3–6 | **4** | |

**Totals:** 22 actives (including the shared CC break), 2 passives
(Catching Fever, Virulent Load). **Area abilities (5 actives):** Caustic
Rupture (around target, damage), Fume Flask (ground zone, damage), Choke
Spores (cone silence, area CC), Resin Bloom (around caster root, area CC),
Censer Vault (ground patch left behind). The Catching Fever passive also
reaches more than one enemy by spreading strains, and Plague Bell
strengthens it.

## Abilities

### Damage & Burst Kit

#### Bile Needle
- **Category:** Filler / Builder
- **Cast:** 1.6 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** 3 Mana; generates 12 Toxicity
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** deals 6% Poison damage. School: Alchemy.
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
- **Use:** the opener on every enemy and the instant to press while
  moving; keeps Sallow Fever rolling so Catching Fever has something to
  spread.
- **Icon brief:** a feathered brass dart with a green-glass reservoir
  mid-flight, faint green vapour trail, cold and precise.

#### Caustic Rupture
- **Category:** Core Spender / Hard-Hitter (secondary: area damage)
- **Cast:** 1.8 s cast · **Cooldown:** 12 s · **GCD:** normal
- **Cost:** 40 Toxicity
- **Range / target:** 30 m, Enemy
- **Area:** around target 6 m for the splash; no target cap; not
  telegraphed beyond the cast bar and a swelling green glow on the target
- **Effects:** deals 12% Poison damage. If the target carries the
  PlagueDoctor's Sallow Fever, the strain is consumed and its remaining
  damage is dealt at once, increased by 50% (up to 13.5% extra). Then
  every other enemy within 6 m of the target takes 5% Poison damage and
  catches a fresh Sallow Fever. School: Alchemy.
- **Use:** the hard hit that forces a defensive once the target is
  stunned, rooted or slept elsewhere; casting it next to a stacked team
  also reseeds the strain on everyone.
- **Icon brief:** a cracked glass flask bursting outward in a ring of
  green caustic spray, violent and bright against black.

#### Plague Bell
- **Category:** Major Burst Cooldown
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target (self buff; it changes how strains spread)
- **Effects:** for 12 s: the PlagueDoctor's Poison and Nature damage is
  increased by 20%; Catching Fever pulses every 1 s instead of every 3 s
  and reaches 8 m instead of 5 m; Toxicity costs are halved. A tolling
  bell sound and a dark green halo on the caster show the buff to both
  teams.
- **Use:** the team's main attack window: open it with both strains
  already spread, then cast Caustic Rupture twice on the kill target.
- **Icon brief:** a tarnished iron hand bell wrapped in green mist,
  ringing, ominous and still.

#### Fume Flask
- **Category:** Mini-Burst / Setup Cooldown (secondary: area damage)
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** normal
- **Cost:** 25 Toxicity
- **Range / target:** 30 m, Ground
- **Area:** ground circle 6 m (zone 8 s); no target cap; telegraphed (the
  flask lands and a visible green cloud fills the circle)
- **Effects:** enemies inside take 1.5% Poison damage each second (up to
  12%) and catch Sallow Fever on entering and each second they stay
  (refreshing it). Each tick generates 1 Toxicity per enemy hit. School:
  Alchemy.
- **Use:** thrown on a healer's pillar or on a melee who is rooted by
  Resin Bloom, between Plague Bell windows; it denies ground and makes
  stacking expensive.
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
- **Use:** the instant kill shot through healing once a target dips low.
- **Icon brief:** a small black-glass vial on a silver spoon, one drop
  falling, quiet and final.

### Crowd Control & Disruption

#### Throat Needle
- **Category:** Interrupt / Spell Lock
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** off
- **Cost:** 5 Mana
- **Range / target:** 25 m, Enemy
- **Area:** single target
- **Effects:** interrupts the target's cast and locks out that spell's
  school for 4 s. School: Alchemy.
- **Use:** kick the enemy healer's big heal or a caster's hard-hitter.
- **Icon brief:** a thin needle piercing a stylised throat silhouette,
  pale skin tones with a green tip, sharp and quick.

#### Rigor Dart
- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** 10 Mana
- **Range / target:** 25 m, Enemy
- **Area:** single target
- **Effects:** Stun for 4 s (a paralytic that locks every muscle).
  School: Alchemy.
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
- **Use:** sleep the enemy healer for the length of a push. The cost is
  real: it removes your own pressure from that target.
- **Icon brief:** a lavender phial with a drowsy poppy-head stopper
  exhaling soft purple haze, calm and heavy-lidded.

#### Choke Spores
- **Category:** Instant / Micro-CC (secondary: area crowd control)
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** 10 Mana
- **Range / target:** Cone 70°, 10 m reach
- **Area:** cone 10 m / 70°; no target cap; not telegraphed (short reach
  and a visible spore puff are the tell)
- **Effects:** Silence for 3 s on every enemy in the cone (a coughing
  fit: no spells, weapon blows allowed). Each unit hit has its own
  diminishing returns for Silence. School: Nature.
- **Use:** stop two casters at once, or silence a healer and a nearby
  caster to start a push. Shorter than a single-target silence would be,
  because it can hit a whole team.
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
- **Use:** kept on melee chasing the PlagueDoctor or its healer, and on
  casters trying to reach a pillar.
- **Icon brief:** a wooden dart with a gnarled root tip, pale blue numbing
  frost spreading from the wound, sluggish and cold.

#### Resin Bloom
- **Category:** Root / Knockback / Pull (secondary: area crowd control)
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 8 Mana
- **Range / target:** Self
- **Area:** around caster 6 m; no target cap; not telegraphed (amber
  resin visibly bursts from the ground on the units hit)
- **Effects:** Root for 3 s on every enemy within 6 m. Damage does not
  break it. Each unit hit has its own diminishing returns for Root.
  School: Nature.
- **Use:** peel melee off yourself or your healer, then step away; or hold
  a group in place inside a Fume Flask so Catching Fever finds them all.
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
- **Effects:** heals the PlagueDoctor for 15% of max health. School:
  Alchemy.
- **Use:** cast behind a pillar when the team's healer is controlled.
  Locking out Alchemy also locks this heal.
- **Icon brief:** a mortar and pestle holding a glowing amber paste with
  herbs around it, warm and restorative.

### Mobility & Positioning

#### Censer Vault
- **Category:** Gap Closer / Escape (secondary: area, ground patch)
- **Cast:** instant · **Cooldown:** 25 s · **GCD:** off
- **Cost:** 5 Mana
- **Range / target:** Self
- **Area:** a ground circle of 4 m left at the take-off point (zone 5 s);
  no target cap; telegraphed (visible smoke)
- **Effects:** leaps 12 m in the movement direction (backwards when
  standing still). The swung censer leaves a smoke patch where the leap
  started: enemies inside are slowed by 30% and catch Sallow Fever.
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
  Catching Fever keep the 30% but last at most 5 s. School: Nature.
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
  damage for 4 s and catches Sallow Fever. Each enemy can be
  Contaminated once per Shroud. School: Alchemy.
- **Use:** on a teammate under a melee train when their own defensives are
  gone; punishes whoever keeps hitting them.
- **Icon brief:** a translucent green hooded veil draped over a
  silhouette, thin vapour coiling at the hem, quarantined and wary.

## Passives

### Catching Fever
- **Category:** passive (signature)
- **Area:** chain-like spread, 5 m radius per carrier, line of sight
  required; telegraphed (see below)
- **Effects:** every 3 s, each enemy carrying one of the PlagueDoctor's
  strains (Sallow Fever, Wasting Ague) passes each strain to the nearest
  enemy within 5 m in line of sight that does not carry it, one jump per
  carrier per strain per pulse. The copy has the carrier's remaining
  duration and the same tick damage (Wasting Ague copies last at most
  5 s). A strain can be on at most 3 enemies at once from one
  PlagueDoctor. Each jump generates 5 Toxicity. Enemy summons count as
  carriers and hosts. Cleansing a carrier cures only that carrier.
- **Readability:** infected enemies wear a sickly green mist and show a
  faint 5 m ring on the ground, visible to both teams; a thin green thread
  draws between carrier and new host on each jump.
- **Use:** the reason the PlagueDoctor wants enemies close together;
  opponents answer by spreading out and using pillars to break line of
  sight between teammates.

### Virulent Load
- **Category:** passive
- **Effects:** enemies carrying both Sallow Fever and Wasting Ague take
  10% more damage from the PlagueDoctor's Poison abilities.
- **Use:** rewards keeping both strains up on the kill target before a
  burst window.

## Gameplay loop

**Opener.** From 30 m, Toxic Dart the nearest enemy and Wasting Ague the
kill target. If the enemy team starts close together, Catching Fever
carries both strains across in a few pulses, and Toxicity starts filling
from every tick. Bile Needle fills the rest while the opponents decide
whether to spread out (losing mutual support) or keep stacking.

**Setup and mini-burst.** Around 30–45 s windows: Resin Bloom roots the
melee who closed in, Fume Flask goes on top of them, Censer Vault takes
the PlagueDoctor out. The flask reseeds Sallow Fever every second and
pays Toxicity back.

**Burst window.** Slumber Phial the healer (curing your strains on them),
Rigor Dart the kill target, ring Plague Bell, then two Caustic Ruptures
at half cost; Mercy Dose finishes anyone under 30%. Under the bell,
strains jump every second across 8 m, so a second enemy often ends the
window low too.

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
its carry); long fights where healing reduction on every enemy wins the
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
  interrupt cue; interrupting it also stops the area reseed.
- Fume Flask is a visible cloud: leave it; Resin Bloom only reaches 6 m,
  so melee that wait outside it until it is used can stick afterwards.
- Lock the Alchemy school to stop the damage and self-heal; the Nature
  school (roots, silences, slows, Wasting Ague) keeps working, so do not
  expect a full shutdown.
- Slumber Phial cures the PlagueDoctor's strains on its target: a
  sleeping healer is a sign the burst window is starting.

## New mechanics

- **Area resolution** for these shapes: around target (Caustic Rupture
  6 m splash), ground circle zone (Fume Flask 6 m for 8 s; Censer Vault
  patch 4 m for 5 s), cone (Choke Spores 10 m / 70°), around caster
  (Resin Bloom 6 m); ground-target position representation.
- **Spreading damage-over-time (Catching Fever):** periodic jump of an
  aura to the nearest unaffected enemy within a radius and line of sight,
  copying remaining duration, with a per-caster host cap and pulse rate /
  radius that buffs can change.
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

- Is a 3-enemy host cap per strain right in 2v2, where it covers the whole
  team plus a pet? Should 2v2 cap at 2?
- Should Catching Fever pick the nearest enemy, or the one with the fewest
  strains, to make spreading more predictable to read?
- Does Wasting Ague spreading to the healer make healing reduction too
  easy to maintain? Shorter spread copies (5 s) are the first lever.
- Is a 4 s ranged stun at 25 m too strong for a caster that also has a
  7 s spammable incapacitate? Try 3.5 s or 20 m.
- Does Caustic Rupture's consume-and-reseed feel rewarding, or does
  removing Sallow Fever from the main target feel like a loss?
- Mana regen 2/s versus build cost: does the PlagueDoctor run dry in
  long 3v3 rounds, and is that the intended limit?
- Should summons (for example a Necromancer's ghouls) carry strains, or
  is spreading through pets an unreadable side effect?
- Toxicity drain after 6 s: long enough to keep it through a pillar
  reset, short enough to stop pre-filling before a fight?
