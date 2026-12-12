# Riftcaller

**Role:** Caster · **Status:** Proposal, 2026-12-12 (revised: area limits)
**Resource:** Flux (new), 0–100, starts each round at 0. Gained by builders
(Rift Bolt, Score the Air) and by moving enemies with rifts (passive Restless
Space, capped by the area limits and Displacement DR). Spent by spenders, the execute, Pare Away and Reknit. Decays: after
6 s without gaining Flux it drains 5 a second. Above 80 Flux the caster is
**Brimming** (passive): stronger spenders, small self-damage.
**Range:** long. Most spells reach 30 m; Pocket Fold and the self-centred
spells are shorter. Best at 20–30 m behind line-of-sight cover.
**Damage categories / schools:** Arcane (new damage category) for all damage.
Two lockout schools: **Arcane** (damage spells and Pare Away) and **Rift**
(displacement, teleports, crowd control, defensives). An interrupt on a
damage cast locks Arcane only, so the Riftcaller keeps its Rift tools, and
the reverse.

## Identity

The Riftcaller cuts the air open. Its spells are violet-white seams in space
edged with arcane fire, burning in amber. It opens **Tears**, small hanging
rifts placed on the ground. It steps through them, throws enemies into them
and collapses them in bursts of fire. It does not raise the dead or brew
poisons. It moves things: itself, its enemies and its allies.

It plays as a long-range artillery caster that controls space. It builds
Flux with Rift Bolt and Score the Air and places Tears where the fight will
go. Then it spends Flux on heavy casts while it moves the enemy team. It can
drag a healer out of cover onto a Tear, knock a melee off its partner or
swap places with an ally in trouble. It is best at breaking positions: line
of sight, pillar play and melee pressure. Its clear weakness is that its
heavy damage needs casts, and its tools need Tears placed in advance. A
Riftcaller caught with no Tears out and its escapes used is a slow, fragile
target.

**Signature mechanic: Tears.** These are persistent ground anchors that
both teams can see. The Riftcaller has at most 2 at a time (3 during
Seamrend), and each lasts 15 s. Stepthrough and Misplace use the newest
Tear. Seam Collapse uses all of them, but still catches at most 2 enemies.
No other class places anchors that later move units.

Its pressure is single target. Area effects are few and capped: two area
damage spells on long cooldowns, and its displacement obeys the shared
Displacement diminishing returns, so moving the same enemy again soon moves
it half as far, then not at all.

## Kit summary

| Category | Count (range) | Abilities |
|---|---|---|
| Filler / Builder | 2 (1–2) | Rift Bolt, Score the Air |
| Core Spender / Hard-Hitter | 2 (1–2) | Sundering Lance, Seam Collapse |
| Major Burst Cooldown | 1 (1–2) | Seamrend |
| Mini-Burst / Setup Cooldown | 1 (1–2) | Ashfall Breach |
| Execute / Finisher | 1 (0–1) | Fold Shut |
| **Damage & Burst total** | **7 (5–8)** | |
| Interrupt / Spell Lock | 1 (1) | Unthread |
| Hard Stun | 1 (1) | Pocket Fold |
| Spammable / Long-Duration CC | 1 (0–1) | Elsewhere |
| Instant / Micro-CC | 1 (1–2) | Soundless Rift |
| Snare / Slow | 1 (1) | Stretched Mile |
| Root / Knockback / Pull | 2 (1–2) | Repulse Seam, Misplace |
| **Crowd Control total** | **7 (5–9)** | |
| Universal CC Break | 1 (1) | Universal CC Break (shared by all classes) |
| Major Defensive / Immunity | 1 (1–2) | Interstice |
| Minor Defensive / Wall | 1 (1–2) | Warp Mantle |
| Self-Sustain / Off-Heal | 1 (1) | Reknit |
| **Defensives total** | **4 (3–6)** | |
| Gap Closer / Escape | 1 (1–2) | Stepthrough |
| Sprint / Snare Immunity | 1 (1) | Frictionless |
| **Mobility total** | **2 (2–4)** | |
| Healing Reduction Debuff | 0 (0–1) | none as primary; Sundering Lance applies it as a secondary effect |
| Offensive Purge / Strip | 1 (0–1) | Pare Away |
| Defensive Cleanse | 0 (0–2) | none |
| Teammate Peel / External Utility | 2 (1–2) | Crossing Seam, Bent Haven |
| **Utility total** | **3 (3–6)** | |

**Totals:** 23 actives (22 class abilities and the shared CC break), 2
passives (Restless Space, Brimming). **Area abilities (4):**
- **Area damage (2 of 1–2):** Seam Collapse (15 s, max 2 enemies), Ashfall
  Breach (40 s, max 3 enemies).
- **Area crowd control (3 of 0–3):** Seam Collapse (pull, max 2), Repulse
  Seam (knockback and slow, max 2), Bent Haven (enemy slow, max 2).
- **Team zone (1 of at most 1):** Bent Haven (counted as area crowd control
  because it slows enemies).

Score the Air no longer deals damage; it only places a Tear and builds Flux.

## Abilities

### Damage & Burst

### Rift Bolt
- **Category:** Filler / Builder
- **Cast:** 1.5 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 15 Flux
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** 10 Arcane damage. School: Arcane. This adopts the test
  kit's Rift Bolt. As a class builder its damage drops from 40 to 10, its
  2 s cooldown and 35 resource cost are removed, and its range grows from
  12 m to 30 m.
- **Use:** the steady cast between setups. It builds Flux toward a
  Sundering Lance or Seam Collapse.
- **Icon brief:** a narrow violet slit in the dark with an amber ember bolt
  bursting out of it, sharp and fast.

### Score the Air
- **Category:** Filler / Builder (secondary: setup for Tears)
- **Cast:** instant · **Cooldown:** 8 s · **GCD:** normal
- **Cost:** generates 10 Flux
- **Range / target:** 30 m, Ground (line of sight)
- **Area:** single point, no damage and no area effect (the Tear itself is
  visible to both teams)
- **Effects:** Opens a Tear at the point (lasts 15 s; if this exceeds the
  maximum, the oldest Tear closes). It deals no damage. School: Rift.
- **Use:** pre-place Tears near a pillar, behind the enemy healer or along
  your escape route. You can cast it while moving, so it builds Flux on the
  run. It is a builder by resource, not by damage: its 8 s cooldown is fine
  because it hits nobody.
- **Icon brief:** a hand-drawn scratch across empty air, with the seam
  glowing white-violet and amber sparks along its edge.

### Sundering Lance
- **Category:** Core Spender / Hard-Hitter (secondary: Healing Reduction)
- **Cast:** 2 s cast · **Cooldown:** 6 s · **GCD:** normal
- **Cost:** 40 Flux
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** 24 Arcane damage. Applies **Unravelled** for 8 s: the target
  receives 25% less healing. School: Arcane.
- **Use:** the main hit that forces a defensive. Cast it into a stun or
  incapacitate on the healer so Unravelled lands.
- **Icon brief:** a long lance of folded space, violet core and amber
  burning tip, splitting a dark background in two.

### Seam Collapse
- **Category:** Core Spender / Hard-Hitter (secondary: Pull, area)
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** 30 Flux
- **Range / target:** Self (acts on all of the caster's Tears; no range limit)
- **Area:** around each Tear 5 m; at most 2 enemies in total across all
  Tears (area damage and area CC cap), nearest to a Tear first;
  telegraphed. Tears flare for 0.4 s before they collapse, and Tears are
  always visible.
- **Effects:** After 0.4 s, every Tear collapses. Up to 2 enemies within
  5 m of a Tear take 14 Arcane damage and are pulled to that Tear's centre.
  A unit near two Tears is hit once, by the nearest. The pull uses
  Displacement DR per unit: a second displacement within the window pulls
  half as far, a third does not move the unit (the damage still lands).
  All Tears are consumed, even during Seamrend with 3 Tears out. School:
  Rift.
- **Use:** pull a melee back off your healer onto a Tear you placed
  earlier, or catch two enemies standing near your Tears. The pull is
  weaker than Misplace (5 m at most, no root), which pays for its shorter
  cooldown.
- **Icon brief:** two violet rifts folding inward into one bright amber
  point, with lines of force bending toward it.

### Seamrend
- **Category:** Major Burst Cooldown
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** For 12 s: +20% Arcane damage done, Flux costs halved,
  maximum Tears 3, and Score the Air's cooldown drops to 4 s. A visible
  aura: the caster's outline splits into bright seams. School: Rift.
- **Use:** the team's main attack window. Open it with Tears already placed,
  then chain Sundering Lance and Seam Collapse.
- **Icon brief:** a robed silhouette cracked open along glowing seams, white
  light and amber fire pouring through.

### Ashfall Breach
- **Category:** Mini-Burst / Setup Cooldown
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Ground (line of sight)
- **Area:** ground circle 4 m, zone 4 s; at most 3 enemies per tick,
  nearest to the centre first; telegraphed (a rift ring shows for 1 s
  before the first tick)
- **Effects:** A rift opens above the point and rains arcane fire. After
  1 s, enemies inside take 4 Arcane damage every 1 s for 4 ticks (16
  total). No crowd control. School: Arcane.
- **Use:** pressure between Seamrends on a target that stands still
  (rooted by Misplace, stunned, or on a Tear after Seam Collapse). It also
  zones melee off a pillar. Enemies who see the ring can walk out, so it
  rewards control first.
- **Icon brief:** a violet tear in a night sky raining glowing amber ash
  onto cracked stone.

### Fold Shut
- **Category:** Execute / Finisher
- **Cast:** 1 s cast · **Cooldown:** 12 s · **GCD:** normal
- **Cost:** 30 Flux
- **Range / target:** 30 m, Enemy below 30% health (Conditional)
- **Area:** single target
- **Effects:** 20 Arcane damage. If the target dies within 1 s, the 30 Flux
  is refunded. School: Arcane.
- **Use:** finish a target through healing once it drops low.
- **Icon brief:** two edges of space snapping closed like a book, with a
  thin amber line where they meet.

### Crowd Control & Disruption

### Unthread
- **Category:** Interrupt / Spell Lock
- **Cast:** instant · **Cooldown:** 24 s · **GCD:** off
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** Interrupts the current cast and locks out that spell's
  school for 4 s. School: Rift.
- **Use:** stop a big heal or a hard CC cast. A long cooldown, so save it.
- **Icon brief:** a glowing thread pulled loose from a spell sigil, the
  sigil unravelling in violet strands.

### Pocket Fold
- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 20 m, Enemy
- **Area:** single target
- **Effects:** The target is folded into a pocket of space: **Stun** 4 s
  (stun DR). It can still take damage. School: Rift.
- **Use:** on the kill target at the start of Seamrend so it cannot press a
  defensive.
- **Icon brief:** a figure pressed flat inside a small folded square of
  violet light, like a pressed flower.

### Elsewhere
- **Category:** Spammable / Long-Duration CC
- **Cast:** 1.7 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** The target is shunted half out of the world: **Incapacitate**
  6 s (incapacitate DR; any damage breaks it). School: Rift.
- **Use:** take the enemy healer out of the fight during a push. It is a
  cast, so opponents can interrupt it or break line of sight.
- **Icon brief:** a faint, translucent silhouette standing in a violet
  doorway, half there and half gone.

### Soundless Rift
- **Category:** Instant / Micro-CC
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** A rift swallows the sound around the target: **Silence** 3 s
  (silence DR). School: Rift.
- **Use:** a second stop for casts after Unthread, or a chain into Elsewhere
  or Pocket Fold.
- **Icon brief:** an open mouth behind a thin violet seam, with sound waves
  cut off at the seam's edge.

### Stretched Mile
- **Category:** Snare / Slow
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** The space around the target stretches: 50% movement slow for
  8 s. School: Rift.
- **Use:** keep a melee from reaching you, or keep a caster from reaching a
  pillar.
- **Icon brief:** a running figure on a road that stretches into the
  distance, with warped violet perspective lines.

### Repulse Seam
- **Category:** Root / Knockback / Pull (secondary: Snare, area)
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** normal
- **Cost:** none
- **Range / target:** Self
- **Area:** around caster 6 m; at most 2 enemies, nearest first; not
  telegraphed (instant peel; the long cooldown makes up for it)
- **Effects:** Space bursts outward. Up to 2 enemies within 6 m are knocked
  back 6 m away from the caster and slowed 50% for 3 s. The knockback uses
  Displacement DR per unit (second within the window: 3 m; third: no
  movement); the slow is shorter than Stretched Mile's and, like other
  slows, has no DR. Each enemy moved grants Flux through Restless Space.
  School: Rift.
- **Use:** peel melee off yourself or off a healer standing next to you.
  Use it near ledges or pillars to break their line of sight.
- **Icon brief:** a violet ring blasting outward from a central figure, with
  amber sparks thrown to the edges.

### Misplace
- **Category:** Root / Knockback / Pull (secondary: Root)
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy; needs a Tear within 20 m of the target
- **Area:** single target
- **Effects:** The target is teleported to the caster's newest Tear, which
  is consumed. It is then **Rooted** 2 s (root DR). Line of sight is
  checked from the caster to the target only. The teleport counts as a
  displacement (Displacement DR): at the second step the target lands
  halfway to the Tear, at the third it does not move and the Tear is not
  consumed; the root still applies under its own DR. School: Rift.
- **Use:** yank a healer out from behind a pillar into the open, or move a
  melee onto a Tear far from your team. The signature play.
- **Icon brief:** a figure vanishing from one violet rift and stumbling out
  of another, with an arrow of light between the two.

### Defensives & Anti-CC

### Break Free (shared)
- **Category:** Universal CC Break
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** Removes all loss-of-control effects. This is the common
  ability every class shares; the Riftcaller has no special version.
- **Use:** escape a stun or incapacitate during the enemy's burst.
- **Icon brief:** uses the shared CC break icon.

### Interstice
- **Category:** Major Defensive / Immunity
- **Cast:** instant · **Cooldown:** 240 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** The caster steps into the gap between places for 4 s. It is
  immune to damage and crowd control, enemies cannot target it, and its
  damage over time effects do not tick. It cannot cast or attack, and it
  moves at 50% speed. Pressing again ends it early. School: Rift.
- **Use:** answer the enemy's major burst. Walk toward a pillar while
  inside.
- **Icon brief:** a pale figure standing in a thin vertical gap between two
  slabs of dark space, with a soft white glow.

### Warp Mantle
- **Category:** Minor Defensive / Wall
- **Cast:** instant · **Cooldown:** 75 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** Space bends around the caster: 30% less damage taken for 8 s.
  A visible shimmer. School: Rift.
- **Use:** trade it against a mini-burst, or take a hit for an ally after
  Crossing Seam.
- **Icon brief:** a cloak of rippling, lens-like distortion with background
  lines bent around a figure.

### Reknit
- **Category:** Self-Sustain / Off-Heal
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 40 Flux
- **Range / target:** Self
- **Area:** single target
- **Effects:** Heals 12 at once, then 2 every 1 s for 4 s (8 total, a heal
  over time). School: Rift.
- **Use:** stabilise while kiting when your healer is controlled. It costs
  the Flux your next spender needs, which is the trade.
- **Icon brief:** torn violet seams across a chest stitching themselves
  shut with threads of amber light.

### Mobility & Positioning

### Stepthrough
- **Category:** Gap Closer / Escape
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self; uses the newest Tear within 30 m
- **Area:** single target
- **Effects:** The caster teleports to its newest Tear, which is consumed.
  With no Tear in range, it teleports 10 m forward instead, stopped by
  walls. It can be used while rooted and removes roots. School: Rift.
- **Use:** escape melee to a Tear you placed behind a pillar, or reach a
  position you prepared for line of sight.
- **Icon brief:** a foot stepping through a violet doorway hanging in the
  air, with the far side showing a different place.

### Frictionless
- **Category:** Sprint / Snare Immunity
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** Removes roots and slows. For 5 s the caster moves 50% faster
  and is immune to roots and slows. School: Rift.
- **Use:** cross the arena or outrun a melee once Stepthrough is used.
- **Icon brief:** a figure gliding over ground that blurs into smooth violet
  streaks, with no footprints.

### Buffs, Debuffs & Team Utility

### Pare Away
- **Category:** Offensive Purge / Strip
- **Cast:** instant · **Cooldown:** 10 s · **GCD:** normal
- **Cost:** 15 Flux
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** Removes the target's newest buff, or its absorb shield if it
  has one. School: Arcane.
- **Use:** strip a heal over time, a shield or a damage buff before a
  Sundering Lance.
- **Icon brief:** a thin blade of violet light peeling a glowing layer off
  a shield like rind.

### Crossing Seam
- **Category:** Teammate Peel / External Utility
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Friendly (not self), line of sight
- **Area:** single target
- **Effects:** The caster and the ally swap places. The ally takes 25% less
  damage for 4 s. School: Rift.
- **Use:** pull a healer out of a melee's reach by taking their spot, ideally
  with Warp Mantle or Repulse Seam ready.
- **Icon brief:** two figures crossing through a single violet seam in
  opposite directions, outlined in white and amber.

### Bent Haven
- **Category:** Teammate Peel / External Utility (area)
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Ground
- **Area:** ground circle 5 m, zone 6 s; the kit's one team zone; the
  enemy slow reaches at most 2 enemies at a time, nearest to the centre
  first; telegraphed (a visible dome of bent light for its whole duration)
- **Effects:** Allies inside take 20% less damage. Up to 2 enemies inside
  move 40% slower (weaker than Stretched Mile's 50%; slows have no DR).
  Neither effect stays after the unit leaves the zone. Because it slows
  enemies, it counts as area crowd control. School: Rift.
- **Use:** a safe spot for a teammate who has used their defensives, or for
  your team during the enemy's burst.
- **Icon brief:** a shallow dome of warped space over stone, with figures
  inside slightly blurred and protected.

## Passives

### Restless Space
- **Effects:** Each enemy the Riftcaller moves with Repulse Seam, Seam
  Collapse or Misplace grants 8 Flux, at most 16 per ability use (the area
  crowd control cap is 2 enemies). A unit counts only if it actually moves:
  a half-distance move under Displacement DR still grants 8, but a unit
  that does not move (third displacement, or immune) grants nothing.
- **Use:** displacement feeds damage, so the control plays and the damage
  plays share one rhythm.
- **Icon brief:** small amber motes drifting from a displaced figure toward
  a violet rift.

### Brimming
- **Effects:** While Flux is 80 or more, Sundering Lance, Seam Collapse and
  Fold Shut deal 15% more damage. The caster takes 1 Arcane damage a second,
  which cannot reduce it below 1 health. A visible crackling aura shows the
  state to opponents.
- **Use:** a risk to manage. Spend while Brimming for extra damage, but do
  not sit at full Flux.
- **Icon brief:** a cupped pair of hands overflowing with crackling violet
  and amber light.

## Gameplay loop

**Opener:** before contact, cast Score the Air twice: one Tear behind a
pillar for your escape and one near where the enemy healer will stand.
Start with Rift Bolt from 30 m to build Flux, and use Stretched Mile on the
incoming melee.

**Burst window:** with 2 Tears out and around 60 Flux, Misplace the enemy
healer onto a Tear in the open, then cast Elsewhere on them or keep them
in view. Pocket Fold the kill target and press Seamrend. Sundering Lance
applies Unravelled; Score the Air opens a fresh Tear beside the kill
target. Seam Collapse pulls the kill target (and at most one other enemy)
onto the Tears; the healer already has Displacement DR from Misplace, so a
second pull on them moves them only half as far. Drop Ashfall Breach on
the stunned or pulled kill target. Finish with Fold Shut below 30%. Most of
the damage is single target: the two area spells add to the kill, they do
not carry it.

**Defensive trade:** when the enemy melee commits, use Repulse Seam, then
Stepthrough to the escape Tear and Frictionless if it is still on you. Use
Warp Mantle against a mini-burst and Interstice against a major one. If
your healer is controlled, Reknit costs the Flux of a spender. Crossing
Seam takes a peeled ally out of danger.

**Reset:** after the window, Tears are spent and the escape cooldowns are
down. Play behind cover, rebuild Flux with Rift Bolt and place new Tears
before the next 40 s Ashfall Breach.

## Strengths, weaknesses and counterplay

**Strong against:** teams that hold position (pillar play, healers hiding
in cover, melee locked onto one target). Misplace and Seam Collapse break
those positions. Casters without a gap closer struggle to escape its range.

**Weak against:** sustained melee pressure once Stepthrough and Frictionless
are down. Its damage needs long casts (Rift Bolt 1.5 s, Sundering Lance
2 s), so interrupts and line-of-sight play hurt it. Purging Seamrend (if
purgeable) or forcing it to spend Flux on Reknit slows its burst. It is not
a cleave class: its area spells catch 2–3 enemies at most on 15–40 s
cooldowns, and spread-out teams take almost no area damage. Chained
displacement runs into Displacement DR, so after one move an enemy has a
window where the next one is weak.

**Reading it:**
- **Tears** are always visible to both teams. Stand away from them and the
  Riftcaller has no Seam Collapse, no Misplace and a weaker Stepthrough.
  Watch where they are placed: a Tear near you is a threat; a Tear behind
  a pillar is an escape route.
- **Seam Collapse** flares for 0.4 s; step out of 5 m.
- **Ashfall Breach** shows its 4 m ring 1 s before damage.
- **Displacement DR:** after Misplace, Seam Collapse or Repulse Seam moves
  you, the next move within the window is half distance and the third does
  nothing. That is the time to stand your ground near a Tear.
- **Brimming** crackles: 80+ Flux means a spender is coming, which is the
  time to interrupt the Arcane school or press a defensive.
- **Seamrend** shows split seams on the caster: trade a major defensive or
  break line of sight.
- **Interrupt the Arcane school** to stop its damage, or the **Rift school**
  (on an Elsewhere cast) to stop its control. It cannot be locked out of
  both at once by one interrupt.

## New mechanics

- **Arcane damage category:** a new damage category for every Riftcaller
  damage spell.
- **Spell schools Arcane and Rift:** named schools for interrupt lockout.
- **Flux resource:** 0–100, starts at 0, gained by casts and displacement,
  drains 5/s after 6 s without gain.
- **Brimming threshold:** a passive that keys effects to resource ≥ 80,
  including non-lethal self-damage over time.
- **Tears (ground anchors):** persistent caster-owned ground entities
  visible to all, 15 s life, a cap with oldest-replaced, newest-first
  lookup and consumption.
- **Ground targeting:** placing effects at a world point (Score the Air,
  Ashfall Breach, Bent Haven).
- **Area resolution, shapes needed:** around caster (Repulse Seam), ground
  circle zone with ticking damage (Ashfall Breach), ground zone with an
  aura while inside (Bent Haven), around an entity (Seam Collapse around
  each Tear).
- **Area target caps:** nearest-first caps per use (Seam Collapse 2 across
  all Tears, Repulse Seam 2, Ashfall Breach 3 per tick) and per zone at a
  time (Bent Haven's enemy slow 2).
- **Delayed effect / telegraph:** effects that land after a visible delay
  (Seam Collapse 0.4 s, Ashfall Breach 1 s).
- **Teleport:** self to point (Stepthrough), enemy to point (Misplace),
  swapping two units (Crossing Seam), and a forward teleport stopped by
  walls.
- **Knockback:** pushing units away from a point (Repulse Seam).
- **Pull to point:** moving units to a location (Seam Collapse).
- **Displacement DR kind:** knockbacks, pulls and Misplace's enemy teleport
  share one DR kind: half distance on the second, no movement on the
  third.
- **Healing reduction debuff:** Unravelled (25% less healing received).
- **Offensive purge:** remove the newest buff or absorb (Pare Away).
- **Absorb shields:** needed so Pare Away can strip them (owned by other
  kits).
- **Immunity / untargetable state:** Interstice (damage and CC immunity,
  untargetable, damage over time paused, cannot cast).
- **Root and slow immunity, root/slow removal:** Frictionless, and root
  removal on Stepthrough.
- **Universal CC break:** the shared ability.
- **Flux refund on kill:** Fold Shut's conditional refund within 1 s.
- **Cooldown modification by aura:** Seamrend shortens Score the Air's
  cooldown and halves Flux costs.
- **Resource gain per unit displaced:** Restless Space trigger, only for
  units that actually moved.

## Open questions

- Is the 30 m range right for the arena's size and line-of-sight blockers,
  or should Rift Bolt stay near the test kit's 12 m?
- Should Tears be visible to enemies at full brightness, or only faintly
  past some distance? Full visibility is the current counterplay.
- Can enemies close Tears (for example by standing on them for 1 s)? That
  would give melee an answer, but it adds a mechanic.
- Misplace plus Elsewhere on a healer may be too strong. Does Misplace need
  the target to be in line of sight of the Tear, or a longer cooldown?
- Seam Collapse onto one Tear followed by Ashfall Breach still hits 2
  enemies. Is that too much for a niche area kit, or should Ashfall Breach
  become a single-target spell (a rift over one enemy) and leave Seam
  Collapse as the only area damage?
- Should Seam Collapse's damage reach 3 enemies (the area damage cap) while
  its pull stays at 2, or keep one cap of 2 for clarity (current)?
- Should Misplace's teleport share Displacement DR (current), or stay
  outside it as the single-target signature move?
- Is the 6 s Flux decay delay long enough to carry Flux between pillar
  breaks?
- Should Interstice allow movement? Moving while immune is strong in pillar
  maps.
- Is Brimming's self-damage worth its complexity, or should high Flux just
  give the bonus?
- How long is the Displacement DR window? It decides how often Seam
  Collapse (15 s) can follow Misplace or Repulse Seam on the same enemy.
