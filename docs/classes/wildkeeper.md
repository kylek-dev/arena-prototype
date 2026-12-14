# Wildkeeper

**Role:** Healer · **Status:** Slice 1 built, 2026-12-14 (Phase 3 steps a–c: data in `assets/data/classes/wildkeeper.toml`, behaviour tests, a headless scenario, bots in `assets/data/bots/wildkeeper.toml`; playable; its guide unchecked until step f). Proposal 2026-12-12 (revised: area limits). Numbers and rules decided in slice 1 are listed under Open questions, proposed, to confirm.
**Resource:** LifeEssence, 0 to 100. A round starts at 60. It regenerates
1 per second at all times and does not decay. It is also gained by healing
that lands: each Seedbloom tick that restores health gives 2 (ticks on a
full-health ally give nothing), Briarcut gives 10 when it hits and each
bite from the hound gives 1. Heals, most crowd control and the bramble
attack spend it. A keeper who pre-heals full-health allies builds nothing; one who
mends real damage and keeps the hound working stays fed.
**Range:** mid to long, 30 m for spells. The hound works up to 40 m from
the keeper, so the kit reaches around pillars through it.
**Damage categories / schools:** Nature (the keeper's spells: heals,
Briarcut, Gnawing Brambles, Drowsing Pollen) and Pet (the hound's bites
and leaps). Lockout schools: **Nature** for the keeper's spells and
**Beast** for hound commands. Commands are not spells: a silenced keeper
can still give them, and a Nature lockout does not stop them.

## Identity

The Wildkeeper is a warden of the deep woods who fights beside the
Rootbound Hound, a long-legged hound of black bark and moss with
lichen-green eyes. The keeper heals with sap, seed and lichen and the
hound does the rest: it stands over a wounded ally, harries whoever chases
the team, barks spells apart and carries the keeper's healing where the
keeper cannot see.

The keeper plays as two bodies. The keeper casts from safety and the hound
is placed where it matters: guarding the ally under attack, harrying the
enemy melee or standing at the edge of a pillar to relay heals. The kit is
best at sustained healing across line of sight and at peeling melee off
allies without the keeper leaving cover. Its main heals have cast times,
so a keeper who is chased and interrupted loses output fast.

The weakness is the hound. It has 50% of the reference health pool (15,000; proposed, to confirm), takes 30% less
damage and 50% less from area effects, and can be crowd controlled. While
it is dead or controlled, the interrupt, stun, emergency save, heal relay
and swap are gone. The signature mechanic, **Through the Hound**, lets the
keeper's single-target heals use the hound's position for range and line
of sight. No other class heals from a second body.

## Kit summary

| Category | Range in TEMPLATE | Count | Abilities |
|---|---|---|---|
| Efficient Heal / Builder | 1–2 | 1 | Seedbloom |
| Big Heal | 1–2 | 1 | Heartwood Mend |
| Major Healing Cooldown | 1–2 | 1 | Pack Oath |
| Mini Healing Cooldown | 1–2 | 1 | Lichen Mantle |
| Emergency Save | 0–1 | 1 | Stand Over |
| Damage (healer) | 1–2 | 2 | Briarcut, Gnawing Brambles (both single target) |
| **Healing & Throughput total** | 5–8 | **7** | |
| Interrupt / Spell Lock | 1 | 1 | Sharp Bark |
| Hard Stun | 1 | 1 | Bowl Over |
| Spammable / Long-Duration CC | 0–1 | 1 | Drowsing Pollen |
| Instant / Micro-CC | 1–2 | 1 | Bristling Howl |
| Snare / Slow | 1 | 1 | Send the Hound (secondary: Teammate Peel) |
| Root / Knockback / Pull | 1–2 | 1 | Heaving Roots |
| **Crowd Control total** | 5–9 | **6** | |
| Universal CC Break | 1 | 1 | Break Free (shared) |
| Major Defensive / Immunity | 1–2 | 1 | Sink to the Roots |
| Minor Defensive / Wall | 1–2 | 1 | Mossguard |
| Self-Sustain / Off-Heal | 1 | 1 | Sap Draught |
| **Defensives total** | 3–6 | **4** | |
| Gap Closer / Escape | 1–2 | 1 | Trade Ground |
| Sprint / Snare Immunity | 1 | 1 | Loping Stride |
| **Mobility total** | 2–4 | **2** | |
| Healing Reduction Debuff | 0–1 | 0 | (none; left to the damage classes) |
| Offensive Purge / Strip | 0–1 | 1 | Gnaw Away |
| Defensive Cleanse | 0–2 | 1 | Draw Out the Venom |
| Teammate Peel / External Utility | 1–2 | 1 | Sheltering Canopy (Send the Hound and Stand Over also peel) |
| **Buffs & Utility total** | 3–6 | **3** | |

**Totals:** 22 actives (including the shared CC break), 2 passives (The
Rootbound Hound, Through the Hound). **Area abilities (4),** within the
healer limits:

- **Area heals (1 of 1–2):** Pack Oath (up to 3 allies, the keeper
  included).
- **Area damage:** none (healers have no area damage).
- **Area crowd control (2 of 0–3):** Bristling Howl (fear, up to 3
  enemies), Heaving Roots (knockback and root, up to 3 enemies;
  Displacement diminishing returns).
- **Team zone (1 of at most 1):** Sheltering Canopy (allies inside take
  less damage; it neither heals nor slows, so it has no target cap and is
  not area crowd control).

## Abilities

**Healing & Throughput**

### Seedbloom
- **Category:** Efficient Heal / Builder
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** none; generates 2 LifeEssence per tick that restores health
- **Range / target:** 30 m, Friendly (relayable through the hound)
- **Area:** single target
- **Effects:** Nature heal over time: 2% every 2 s for 12 s (12% total).
  One Seedbloom per ally from this keeper; recasting refreshes it.
- **Dispel:** Magic.
- **Use:** keep it on whoever is taking damage; it is the keeper's
  resource engine, so it pays only when it heals real damage.
- **Icon brief:** a split seed husk with a pale green bud pushing out,
  dew on the shell, soft morning light.

### Heartwood Mend
- **Category:** Big Heal
- **Cast:** 2 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** 25 LifeEssence
- **Range / target:** 30 m, Friendly (relayable through the hound)
- **Area:** single target
- **Effects:** Nature heal for 28%. If the target has Seedbloom from this
  keeper, heals 4% more. Replaces the data-format example "Renewal" (see
  Open questions).
- **Dispel:** None (nothing lasts).
- **Use:** the answer to a burst window when the keeper is free to stand
  still; cast it from cover through the hound.
- **Icon brief:** a cross-section of a living trunk, amber heartwood rings
  glowing gold at the centre, green sap beads at the edge.

### Pack Oath
- **Category:** Major Healing Cooldown (area heal)
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** normal
- **Cost:** 30 LifeEssence
- **Range / target:** Self (centred on the hound; on the keeper if the
  hound is dead)
- **Area:** around the hound 8 m, moves with it, lasts 12 s; up to 3
  allies inside (the keeper included), nearest to the hound first,
  rechecked each tick; the hound itself is not healed and does not take a
  slot; not telegraphed (a visible green ring of moss and fireflies marks
  it)
- **Effects:** every 1 s for 12 s, Nature heal of 2.5% to each of up to 3
  allies inside (up to 30% each). The hound takes 30% less damage for the
  duration instead of being healed.
- **Dispel:** Magic (the ring's heal and the hound's 30%).
- **Use:** traded against the enemy's major burst; send the hound to the
  ally being trained first so the ring sits on them. In 3v3 it covers the
  whole team only if all three stand within 8 m of the hound.
- **Icon brief:** a hound's paw print set in moss, ringed by small
  floating golden motes, deep forest green background.

### Lichen Mantle
- **Category:** Mini Healing Cooldown
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 15 LifeEssence
- **Range / target:** 30 m, Friendly (relayable through the hound)
- **Area:** single target
- **Effects:** absorb shield of 15% for 10 s. If the shield is fully
  consumed, the keeper gains 5 LifeEssence.
- **Dispel:** Magic.
- **Use:** instant cover for the pressure between major cooldowns, or to
  buy time to finish a Heartwood Mend.
- **Icon brief:** a shoulder draped in grey-green lichen like a cloak,
  pale teal edge light, calm mood.

### Stand Over
- **Category:** Emergency Save (secondary: Teammate Peel)
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** normal
- **Cost:** 20 LifeEssence
- **Range / target:** Friendly below 30% health, within 40 m of the hound;
  the hound must be alive and not crowd controlled
- **Area:** single target
- **Effects:** the hound leaps to the ally. On landing: Nature heal of 20%,
  then for 6 s the hound takes 40% of the damage the ally would take
  (damage transfer; the hound's own 30% reduction applies to its share).
- **Dispel:** None: the hound's link cannot be dispelled (proposed, to confirm).
- **Use:** the last-second save; it also puts the hound where the next
  heals can relay.
- **Icon brief:** a bark-and-moss hound braced over a fallen figure,
  teeth bared, green glow beneath them, tense mood.

### Briarcut
- **Category:** Damage (filler, builder) — tagged `damage`
- **Cast:** 1.5 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 10 LifeEssence on hit
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** Nature damage of 7%.
- **Dispel:** None (nothing lasts).
- **Use:** pressure when the team is stable, and the way to refill
  LifeEssence when nobody needs healing.
- **Icon brief:** a whipping thorned briar stem slicing through the frame,
  dark red thorns, green motion streaks.

### Gnawing Brambles
- **Category:** Damage (single target, damage over time) — tagged `damage`
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** normal
- **Cost:** 15 LifeEssence
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** black brambles wrap the target: Nature damage over time of
  2% each second for 6 s (12% total). No slow and no root. One Gnawing
  Brambles per target from this keeper; recasting refreshes it. The wrap
  is a visible aura on the target.
- **Dispel:** Magic.
- **Use:** instant pressure on one enemy while moving or between heals,
  for example on the enemy healer while the partner presses their target.
- **Icon brief:** black brambles coiling tight around a forearm, thorns
  biting in, sickly green light.

**Crowd Control & Disruption**

### Sharp Bark
- **Category:** Interrupt / Spell Lock
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** off
- **Cost:** none
- **Range / target:** Enemy within 20 m of the hound and in its line of
  sight; hound command (Beast school), usable while the keeper is silenced
- **Area:** single target
- **Effects:** interrupts the target's cast and locks out that spell's
  school for 3 s.
- **Dispel:** None (the lockout is no aura).
- **Use:** stop an enemy heal or control spell; keep the hound within
  20 m of the enemy healer to threaten it.
- **Icon brief:** a hound's head mid-bark, a jagged white sound ring
  cracking a glowing rune, sharp contrast.

### Bowl Over
- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** 10 LifeEssence
- **Range / target:** Enemy within 30 m of the hound and in its line of
  sight; hound command (Beast school)
- **Area:** single target
- **Effects:** the hound leaps to the target (visible arc, about 0.3 s)
  and knocks them flat: Stun 3 s, Pet damage of 3%. Fails if the hound
  is crowd controlled.
- **Dispel:** None: a Pet effect (proposed, to confirm).
- **Use:** on the kill target as the partner's burst starts, so they
  cannot press a defensive.
- **Icon brief:** a hound in full leap slamming into a silhouette, dust
  burst, amber impact star.

### Drowsing Pollen
- **Category:** Spammable / Long-Duration CC
- **Cast:** 1.7 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** 15 LifeEssence
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** Nature Incapacitate for 6 s; any damage breaks it.
  Incapacitate diminishing returns.
- **Dispel:** Magic.
- **Use:** on the enemy healer during an offensive push, or on a melee
  player to reset a bad fight.
- **Icon brief:** a cloud of heavy golden pollen drifting from a
  drooping flower, a sleeping eye shape within it, hazy warm light.

### Bristling Howl
- **Category:** Instant / Micro-CC (area)
- **Cast:** instant · **Cooldown:** 50 s · **GCD:** normal
- **Cost:** 10 LifeEssence
- **Range / target:** Self (centred on the hound); hound command (Beast
  school)
- **Area:** around the hound 8 m; up to 3 enemies, nearest to the hound
  first; telegraphed (the hound rears and bristles for 0.4 s first)
- **Effects:** Fear for 3 s, running away from the hound. Each enemy hit
  takes its own Fear diminishing returns.
- **Dispel:** None: a Pet effect (proposed, to confirm).
- **Use:** peel up to two melee off the ally the hound guards; against a
  bigger stack, place the hound so the right two are nearest.
- **Icon brief:** a hound with raised mossy hackles howling upward,
  green-white breath, dark trees behind.

### Send the Hound
- **Category:** Snare / Slow (secondary: Teammate Peel)
- **Cast:** instant · **Cooldown:** 3 s · **GCD:** off
- **Cost:** none
- **Range / target:** 40 m, Enemy or Friendly; hound command (Beast
  school)
- **Area:** single target
- **Effects:** sets the hound's order.
  - On an enemy (**Harry**): the hound runs to them and bites every 2 s
    for 2% Pet damage; each bite slows the target by 50% for 3 s.
  - On an ally (**Guard**): the hound stays within 3 m of them, takes 15%
    of the damage they take (damage transfer, within 10 m of them, after
    their reductions; it counts toward the 80% redirect cap) and bites
    their attackers within melee reach (5 m).
  - On the keeper: the hound returns to **Heel**.
- **Dispel:** None: the hound's orders are no aura to take.
- **Use:** Guard the ally under pressure, or Harry the melee chasing the
  team to keep a constant snare on them.
- **Icon brief:** a keeper's raised hand with a leather leash snapping
  free, a hound's shadow racing ahead, green and brown tones.

### Heaving Roots
- **Category:** Root / Knockback / Pull (area)
- **Cast:** instant · **Cooldown:** 35 s · **GCD:** normal
- **Cost:** 10 LifeEssence
- **Range / target:** Self
- **Area:** around the keeper 6 m; up to 3 enemies, nearest to the keeper
  first; not telegraphed
- **Effects:** roots burst from the ground and throw enemies 7 m away from
  the keeper, then Root them for 2 s where they land. Each enemy hit takes
  its own diminishing returns: Root for the root, and the shared
  Displacement kind for the knockback (the second displacement within the
  window throws 3.5 m, the third does not move them; the root still
  applies with its own diminishing returns).
- **Dispel:** Magic (the root).
- **Use:** the keeper's own peel when melee reaches them; it throws the
  two closest, so a third diver stays on the keeper.
- **Icon brief:** thick roots heaving up in a ring, clods of earth and
  small figures flying outward, warm brown and green.

**Defensives & Anti-CC**

### Break Free (shared)
- **Category:** Universal CC Break
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** the common ability shared by every class: clears all
  loss-of-control effects. Name and numbers are set in the shared kit.
- **Use:** break the stun that opens the enemy's burst.
- **Icon brief:** shared icon, defined with the common kit.

### Sink to the Roots
- **Category:** Major Defensive / Immunity
- **Cast:** instant · **Cooldown:** 180 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self; not usable while stunned
- **Area:** single target
- **Effects:** the keeper sinks into the ground for 4 s: immune to damage
  and crowd control, untargetable, cannot act. Nature heal of 3% each
  second (12%). When it ends, the keeper rises beside the hound if it is
  alive and within 40 m, otherwise where they sank.
- **Dispel:** None (proposed, to confirm).
- **Use:** traded against the enemy's major burst; rising at the hound
  also moves the keeper out of the fight or behind a pillar.
- **Icon brief:** a figure half-sunk into dark soil, roots closing over
  the shoulders, a faint green glow below.

### Mossguard
- **Category:** Minor Defensive / Wall
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self; usable while stunned
- **Area:** single target
- **Effects:** the keeper takes 30% less damage for 8 s.
- **Dispel:** Magic.
- **Use:** traded against the enemy's mini-burst, even from inside a stun.
- **Icon brief:** a forearm wrapped in thick living moss and bark plates,
  deep green, sturdy mood.

### Sap Draught
- **Category:** Self-Sustain / Off-Heal
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** off
- **Cost:** 10 LifeEssence
- **Range / target:** Self
- **Area:** single target
- **Effects:** Nature heal of 12% on the keeper. Usable while moving.
- **Dispel:** None (nothing lasts).
- **Use:** stay alive while kiting without stopping to cast.
- **Icon brief:** a small horn cup brimming with glowing amber sap,
  drops running down the side, warm light.

**Mobility & Positioning**

### Trade Ground
- **Category:** Gap Closer / Escape
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self; the hound must be alive, not crowd
  controlled and within 40 m (line of sight not needed)
- **Area:** single target
- **Effects:** the keeper and the hound swap places instantly.
- **Dispel:** None (nothing lasts).
- **Use:** escape melee by taking the hound's spot behind a pillar, or
  drop the hound onto the chaser.
- **Icon brief:** two silhouettes, a robed figure and a hound, linked by
  a looping green arrow, leaves swirling.

### Loping Stride
- **Category:** Sprint / Snare Immunity
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** normal
- **Cost:** none
- **Range / target:** Self (also affects the hound)
- **Area:** single target
- **Effects:** removes roots and slows from the keeper and the hound; both
  move 60% faster and are immune to roots and slows for 4 s.
- **Dispel:** Magic.
- **Use:** cross the arena to a pillar or get the hound back in place.
- **Icon brief:** a hound and a runner in mid-stride side by side, motion
  lines of blown leaves, bright green.

**Buffs, Debuffs & Team Utility**

### Gnaw Away
- **Category:** Offensive Purge / Strip
- **Cast:** instant · **Cooldown:** 12 s · **GCD:** normal
- **Cost:** 10 LifeEssence
- **Range / target:** Enemy within 6 m of the hound; hound command (Beast
  school)
- **Area:** single target
- **Effects:** the hound tears at the target and removes one Magic absorb
  shield (at random if it bears several), or if it bears none, one Magic
  buff at random (proposed, to confirm). The purge takes Magic auras only:
  every dispellable shield in the game today is Magic, so this is "a
  shield first"; a shield of another dispel type would stay, and like
  every purge it never takes an undispellable (None) aura.
- **Dispel:** None (nothing lasts).
- **Use:** strip a shield or heal over time before the partner's burst.
- **Icon brief:** hound jaws tearing a glowing shield into shards,
  splinters of blue light, aggressive mood.

### Draw Out the Venom
- **Category:** Defensive Cleanse
- **Cast:** instant · **Cooldown:** 10 s · **GCD:** normal
- **Cost:** 10 LifeEssence
- **Range / target:** 30 m, Friendly (relayable through the hound)
- **Area:** single target
- **Effects:** removes all Poison, Blood and Bleed damage-over-time
  effects, roots and slows from the ally (it names Bleed, so it takes
  bleeds). It does not remove Shadow effects, curses or
  other magic (that is the Tidesinger's specialty).
- **Dispel:** None (nothing lasts).
- **Use:** answer poison and bleed pressure, or free a rooted ally.
- **Icon brief:** a green leaf drawing dark droplets out of a wound,
  droplets turning clear, healing mood.

### Sheltering Canopy
- **Category:** Teammate Peel / External Utility (area)
- **Cast:** 1 s cast · **Cooldown:** 120 s · **GCD:** normal
- **Cost:** 20 LifeEssence
- **Range / target:** 30 m, Ground
- **Area:** ground circle 6 m, zone 6 s; every ally inside, no cap (the
  target caps apply to heals and crowd control; this zone does neither);
  visible (a leafy shadow on the ground). The kit's one team zone.
- **Effects:** allies inside take 20% less damage while they stay inside.
  It does not heal and does not slow or affect enemies, so it is not area
  crowd control.
- **Dispel:** Magic.
- **Use:** group mitigation for the ally out of personal defensives, or for
  the whole team when both enemy damage dealers press at once.
- **Icon brief:** broad leaves forming a dome over small figures, dappled
  green light, safe mood.

## Passives

### The Rootbound Hound
- **Category:** passive (companion)
- **Effects:** the keeper always has one Rootbound Hound. It has 50%
  of the reference health pool (15,000; proposed, to confirm), takes 30% less damage (50% less from area effects), runs at
  7.2 m/s and can be healed and crowd controlled (its own diminishing
  returns). Orders: **Heel** (default; follows 3 m behind the keeper and
  bites enemies that hit the keeper in melee), **Guard** and **Harry**
  (see Send the Hound). It returns to Heel if its Harry target dies or is
  more than 40 m from the keeper. If it dies it regrows at the keeper's
  side after 25 s; while it is dead, the keeper's heals are 10% stronger.
- **Icon brief:** portrait of the hound, black bark hide, moss mane,
  lichen-green eyes, forest dusk.

### Through the Hound
- **Category:** passive (signature)
- **Effects:** Seedbloom, Heartwood Mend, Lichen Mantle and Draw Out the
  Venom may target an ally the keeper cannot reach or see, if that ally is
  within 15 m of the hound and in its line of sight and the hound is not
  crowd controlled. Range and line of sight are then checked from the
  hound at cast start and completion. A green thread runs from the keeper
  to the hound to the ally during a relayed cast, and the hound's muzzle
  glows. Only these single-target spells relay; the keeper's one area
  heal, Pack Oath, is already centred on the hound.
- **Icon brief:** a glowing green thread looping from an open hand through
  a hound to a distant figure.

## Gameplay loop

**Opener.** The keeper starts at 60 LifeEssence and sends the hound to
Guard the ally most likely to be opened on, then stays near a pillar. Early
Seedblooms on damaged allies and Briarcut on the enemy healer build
essence; Gnawing Brambles adds instant pressure on one target while the
keeper moves. Drowsing Pollen on the enemy healer sets up the partner's first
push.

**Burst window.** When the team pushes, the keeper Bowls Over the kill
target as the partner's cooldowns start, Sharp Bark stops the enemy
healer's answer and Gnaw Away strips their shield. When the enemy pushes,
the keeper answers with Lichen Mantle, then Heartwood Mend relayed through
the hound, Pack Oath with the hound on the target (it heals at most three
allies, so the team gathers near the hound) and Stand Over if they fall
below 30%.

**Defensive trade.** Mossguard meets the enemy's mini-burst; Sink to the
Roots meets their major burst and lifts the keeper out beside the hound.
Bristling Howl and Heaving Roots each peel at most two melee; Send the
Hound to Harry keeps a 50% snare on one of them.

**Reset.** Trade Ground or Loping Stride gets the keeper back behind cover;
Seedbloom and Briarcut refill essence while cooldowns return. The hound is
moved back to the edge of a pillar so the next heals can relay.

## Strengths, weaknesses and counterplay

**Strengths.** Heals around line of sight through the hound; strong peel
(Guard, Harry, Howl, Roots, Stand Over); hound commands work through
silence and Nature lockout; steady heal over time and a capped group heal
(three allies) that rewards a team grouped around the hound.

**Weaknesses.** Main heals have cast times and can be interrupted; the
keeper has little mobility without the hound; no magic cleanse; essence
runs dry if the keeper only casts big heals. No area damage: all of its
pressure is single target. Its area peel catches at most three enemies, and
repeated Heaving Roots knockbacks lose distance to Displacement
diminishing returns.

**Counterplay.** The hound is the key read and the key target. Stun, fear
or kill it before a burst and the keeper loses the interrupt, stun,
emergency save, relay and swap. Its order is shown above it (shield for
Guard, fang for Harry). A green thread shows a relayed cast: break the
hound's line of sight or control it to stop the heal. Interrupt Heartwood
Mend (2 s cast bar). The hound rears before Bristling Howl and arcs before
Bowl Over, so both can be dodged by stepping away. Spread out against Pack
Oath: allies outside the hound's 8 m ring get nothing, and it heals only
three. A third melee diver is never caught by Howl or Roots. Gnawing
Brambles shows as a thorn wrap on its target. Lock out the Beast school to stop commands for a
moment. Area spells hit the hound for half, so spread damage between the
keeper and the hound wastes less than it seems; focus one of them.

## New mechanics

- Area resolution: around caster, around a companion (moving centre),
  ground circle, a ground zone lasting several seconds (Sheltering
  Canopy), target caps (3 allies for Pack Oath, nearest to the hound and
  excluding it; 3 enemies for Bristling Howl and Heaving Roots, nearest
  first), and telegraph markers.
- Persistent companion: one per keeper, 50% of the reference health pool (15,000), damage reduction
  (including a separate reduction against area effects), death and
  automatic regrowth after 25 s.
- Companion AI and orders: Heel, Guard (follow an ally, bite their melee
  attackers) and Harry (chase and bite an enemy), with a 40 m leash.
- Companion commands: abilities cast by the owner but resolved from the
  companion's position and line of sight, usable while the owner is
  silenced, in a separate Beast lockout school.
- Heal relay: range and line of sight checked from the companion instead
  of the caster (Through the Hound), shown with a visible thread.
- Companion leap to a target (Bowl Over, Stand Over).
- Position swap between owner and companion (Trade Ground), and a teleport
  to the companion at the end of an aura (Sink to the Roots).
- Absorb shields (Lichen Mantle) with an on-consumed resource gain.
- Damage transfer from an ally to the companion (Guard, Stand Over).
- Immunity to damage and crowd control with an untargetable state.
- Knockback (Heaving Roots) with the shared Displacement diminishing
  returns kind.
- Defensive cleanse by type (Poison and Blood effects, roots, slows) and
  offensive purge of one Magic absorb shield, else one Magic buff at random
  (Gnaw Away; `Purge` with `types = ["Magic"]`, `priority = ["Shields", "Buffs"]`, `max = 1`).
- Root and slow immunity (Loping Stride).
- Area aura while standing in a zone (Sheltering Canopy damage taken).
- Fear that runs from a companion rather than the caster.
- Abilities usable while stunned (Mossguard) and while moving (Sap
  Draught as an instant, already fine; flag it in data).
- Resource rules: starting value 60, passive regeneration of 1 per
  second, and generation only from heal ticks that restore health.
- Conditional bonus when the target has the caster's aura (Heartwood
  Mend on Seedbloom; the condition type exists, a bonus amount may not).
- A Beast lockout school and an interrupt lockout of 3 s.
- The shared Universal CC break (common ability).

## Open questions

- Is the hound too easy to kill or control? Tune its 30% reduction, the
  25 s regrowth and the 10% heal bonus while it is dead.
- Should relayed heals be weaker than direct ones, or is the hound's
  exposure enough of a cost?
- Do hound commands working through silence make the keeper too hard to
  shut down?
- Does generating essence only from effective Seedbloom ticks feel bad in
  quiet moments, or is Briarcut and the 1 per second regeneration enough?
- Pack Oath now heals at most 3 allies and not the hound; check in 3v3
  whether 30% each over 12 s is still worth a 120 s cooldown next to the
  other healers' major cooldowns.
- Gnawing Brambles is now a single-target damage over time: does it need
  its 20 s cooldown, or does it overlap Briarcut too much?
- With Bristling Howl and Heaving Roots each reaching 3 enemies, is the
  keeper's area peel too strong in 3v3?
- Sheltering Canopy has no target cap because it neither heals nor
  controls; check that 20% for a whole stacked team is not too strong.
- The data-format example **Renewal** (ABILITIES.md) is the Wildkeeper's
  big heal; this kit renames it Heartwood Mend because "Renewal" matches
  a talent name in another game. The example now uses the new name.
- Guard's 15% damage transfer runs all the time; check whether it makes
  Guard the only order anyone uses.

Decided in slice 1 (2026-12-14, while the user slept), each proposed, to
confirm:

- Harry's bite slows at most once every 6 s (`harry_bite`'s proc
  cooldown).
- The hound has 50% of the reference pool (15,000), not 100%.
- Heartwood Mend heals 5,880 (840 more on its Seedbloom) and Sap Draught
  2,520: about 30% less than the kit's 28% (4%) and 12%.
- Drowsing Pollen lasts 6 s, as written.
- Stand Over can protect the keeper too (the hound leaps to its owner).
- The bot proof's opponent is the Necromancer alone.
- Defaults: health 30,000; area caps 3; Bowl Over stuns 3 s; Sharp Bark
  locks out 3 s, off the global cooldown, from 20 m of the hound in its
  sight; the keeper's Nature effects are Magic, the hound's (Pet) effects,
  Sink to the Roots, Stand Over's link and the hound's orders None; hound
  commands are Beast and usable while silenced; Gnaw Away takes a Magic
  shield first (every dispellable shield is Magic), else one Magic buff at
  random (never an undispellable one); Pack Oath's 30% on the hound adds
  to its own 30% (the zone rule `on_anchor`); Guard's 15% counts toward the
  80% redirect cap; Lichen Mantle absorbs 4,500 and may be cast on the
  keeper; Briarcut 2,100 over a 1.5 s cast.
