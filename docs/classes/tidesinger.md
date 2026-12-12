# Tidesinger

**Role:** Healer · **Status:** Proposal, 2026-12-12 (revised: area limits)
**Resource:** Cadence (new), 0–100, starts each round at 30. Gained by
Song-school spells and by alternating schools ("on the beat", see the
passive Call and Response). Spent by Tide-school spells. Decays: when no
spell has completed for 4 s, Cadence drops by 10 per second until the next
spell completes, so being stunned, feared or kited out of range drains it.
**Range:** mid range. Heals and cleanses reach 30 m, damage 25 m, peels
work around the caster (8 m).
**Damage categories / schools:** Water (new damage category). Two spell
schools for interrupt lockouts: **Tide** (moving water: big heals, damage,
displacement, Cadence spenders) and **Song** (the voice: heal over time,
cleanses, stun, sleep, interrupt, Cadence builders).

Why Water rather than Frost: the kit is about force and flow (waves that
push, currents that drag, rain that washes effects away), not stillness or
freezing. Frost would suggest roots and shatter combos that belong to a
caster; Water keeps a clear visual language (blue-green, white foam, salt
spray) that cannot be confused with the Wildkeeper's green Nature or the
Bloodbinder's red Blood.

## Identity

The Tidesinger is a sea-chanter who sings the water into motion. Her voice
calls slow healing currents and washing rain; the water itself answers with
heavy swells that heal, and breakers that throw enemies away from her
allies. She has no companion and pays no life: her only currency is
rhythm, kept by alternating sung verses with the water's reply.

She plays as a flowing mid-range healer who keeps moving, weaves instant
Song spells between Tide casts and peels with water: a ring of spray, a
dragging eddy and a line wave that push one or two melee off her partner.
Her area spells are small and niche (heals reach at most three allies,
control at most three enemies) and she has no area damage. She is the best
single-target cleanser in the roster: an 8-second cleanse that removes up
to three harmful effects of any type, backed by a slow sung rain that
rinses one effect from herself and one partner.

Her weakness is sustained single-target burst: her biggest heals cost
Cadence, which decays under crowd control, so a long stun chain leaves her
dry when the burst lands. **Signature mechanic: Call and Response.** Her
spells belong to two schools and she is rewarded for alternating them; an
interrupt locks only one school, so she is never fully silenced by a kick,
but each school alone is thin (Song heals slowly, Tide cannot refill
Cadence).

## Kit summary

| Category | Count | Abilities |
|---|---|---|
| Healing & Throughput (5–8) | 7 | Lilting Rill, Mounting Swell, Brimwater, Floodtide Canticle, Breakwater Veil, Drawn Ashore, Saltlash (damage) |
| · Efficient Heal / Builder (1–2) | 1 | Lilting Rill |
| · Big Heal (1–2) | 2 | Mounting Swell, Brimwater |
| · Major Healing Cooldown (1–2) | 1 | Floodtide Canticle |
| · Mini Healing Cooldown (1–2) | 1 | Breakwater Veil |
| · Emergency Save (0–1) | 1 | Drawn Ashore |
| · Damage (1–2) | 1 | Saltlash |
| Crowd Control & Disruption (5–9) | 7 | Drowned Note, Sunken Bell, Shoalsleep Air, Saltmouth, Dragging Eddy, Spindrift Ring, Rolling Breaker |
| · Interrupt (1) | 1 | Drowned Note |
| · Hard Stun (1) | 1 | Sunken Bell |
| · Long-Duration CC (0–1) | 1 | Shoalsleep Air |
| · Instant / Micro-CC (1–2) | 1 | Saltmouth |
| · Snare / Slow (1) | 1 | Dragging Eddy |
| · Root / Knockback / Pull (1–2) | 2 | Spindrift Ring, Rolling Breaker |
| Defensives & Anti-CC (3–6) | 4 | Break Free, Sink Beneath, Nacre Mantle, Freshet |
| · Universal CC Break (1) | 1 | Break Free (shared) |
| · Major Defensive / Immunity (1–2) | 1 | Sink Beneath |
| · Minor Defensive / Wall (1–2) | 1 | Nacre Mantle |
| · Self-Sustain / Off-Heal (1) | 1 | Freshet |
| Mobility & Positioning (2–4) | 2 | Wavecrest Glide, Flowing Stride |
| · Gap Closer / Escape (1–2) | 1 | Wavecrest Glide |
| · Sprint / Snare Immunity (1) | 1 | Flowing Stride |
| Buffs, Debuffs & Team Utility (3–6) | 3 | Clearwater Rinse, Clearing Refrain, Hollow of the Wave |
| · Healing Reduction (0–1) | 0 | — |
| · Offensive Purge (0–1) | 0 | — |
| · Defensive Cleanse (0–2) | 2 | Clearwater Rinse, Clearing Refrain |
| · Teammate Peel (1–2) | 1 | Hollow of the Wave |

**Totals:** 23 actives (22 class abilities plus the shared CC break),
1 passive (Call and Response). **Area abilities (6):**
- **Area heals (2 of 1–2, cap 3 allies, self included):** Brimwater,
  Floodtide Canticle.
- **Area crowd control (3 of 0–3, cap 3 enemies):** Rolling Breaker (line
  push), Dragging Eddy (slow zone and pull), Spindrift Ring (knockback).
- **Team zone:** none.
- **Other area:** Clearing Refrain (area cleanse, cap 2 allies).
- **Area damage:** none (healer).

## Abilities

### Healing & Throughput

### Lilting Rill
- **Category:** Efficient Heal / Builder
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 12 Cadence
- **Range / target:** 30 m, Friendly
- **Area:** single target
- **Effects:** Song school. Heal over time: 15% over 9 s (2.5% every
  1.5 s). Refreshes, does not stack, on the same ally.
- **Use:** the default press: keep a rill on everyone taking damage while
  moving, and build Cadence for the Tide spells.
- **Icon brief:** a thin silver-blue stream curling in a musical spiral
  around a pale note, light and calm.

### Mounting Swell
- **Category:** Big Heal
- **Cast:** 2 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** 25 Cadence
- **Range / target:** 30 m, Friendly
- **Area:** single target
- **Effects:** Tide school. Heals 28%.
- **Use:** the answer to a burst window when she is free to stand and cast;
  cast it on the beat after a Song spell.
- **Icon brief:** a deep teal wave rising into a tall crest lit from
  within, powerful and reassuring.

### Brimwater
- **Category:** Big Heal (area heal)
- **Cast:** 2.5 s cast · **Cooldown:** 10 s · **GCD:** normal
- **Cost:** 35 Cadence
- **Range / target:** 30 m, Ground
- **Area:** ground circle 8 m, instant; cap 3 allies (self included),
  nearest to the centre first; telegraphed to allies and enemies by a
  rippling ring during the cast
- **Effects:** Tide school. Heals up to 3 allies in the circle for 14%.
- **Use:** the team heal for 3v3 or when cleave hits both partners; place
  it where allies will be when the cast ends.
- **Icon brief:** a round pool overflowing its stone rim, bright
  turquoise water spilling outward in a ring.

### Floodtide Canticle
- **Category:** Major Healing Cooldown (area heal)
- **Cast:** channel 4 s · **Cooldown:** 120 s · **GCD:** normal
- **Cost:** generates 20 Cadence when the channel completes
- **Range / target:** Self
- **Area:** around caster 12 m; cap 3 allies (the singer and the two
  nearest allies in range); visible as a rising column of water around the
  singer for the whole channel
- **Effects:** Song school. Heals up to 3 allies within 12 m for 4% every
  0.5 s (8 pulses, 32% each). If the channel completes, removes one
  harmful effect from each of those allies (any dispel type, not crowd
  control). Interrupting the channel stops further pulses.
- **Use:** traded against the enemy's major burst; the enemy must
  interrupt Song, stun her or break line of sight to stop it.
- **Icon brief:** a singer's open mouth in silhouette with a towering wave
  rising behind, moonlit indigo and white foam, epic.

### Breakwater Veil
- **Category:** Mini Healing Cooldown
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 20 Cadence
- **Range / target:** 30 m, Friendly
- **Area:** single target
- **Effects:** Tide school. Absorb shield of 18% for 8 s. When the shield
  is fully consumed, the ally gains 30% movement speed for 3 s.
- **Use:** instant protection between major cooldowns; the speed burst
  helps the ally escape the attacker that broke it.
- **Icon brief:** a curved wall of water shielding a small figure, spray
  bursting off its face, steel blue.

### Drawn Ashore
- **Category:** Emergency Save (secondary: Pull)
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** normal
- **Cost:** 15 Cadence
- **Range / target:** 30 m, Friendly (not self); only usable when the ally
  is below 30% health
- **Area:** single target
- **Effects:** Tide school. Heals 20%, then a wave carries the ally up to
  10 m toward the Tidesinger over 0.5 s (stops at walls and obstacles).
- **Use:** pulls a dying partner out of a melee's reach or back into line
  of sight while healing them.
- **Icon brief:** a wave carrying a limp figure onto a pale beach, warm
  dawn light on cold water, hopeful.

### Saltlash
- **Category:** Damage (filler)
- **Cast:** instant · **Cooldown:** 5 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 25 m, Enemy
- **Area:** single target
- **Effects:** Tide school. 8% Water damage and 30% slow for 3 s.
- **Use:** free pressure in 2v2 and an easy Tide press to keep the beat
  between Song spells.
- **Icon brief:** a whip of seawater cracking with salt crystals flying,
  sharp grey-green.

### Crowd Control & Disruption

### Drowned Note
- **Category:** Interrupt
- **Cast:** instant · **Cooldown:** 24 s · **GCD:** off
- **Cost:** none
- **Range / target:** 25 m, Enemy
- **Area:** single target
- **Effects:** Song school. Interrupts the current cast and locks the
  interrupted spell's school for 3 s.
- **Use:** the stop on an enemy healer's big heal or a caster's hard cast;
  longer cooldown than a melee interrupt.
- **Icon brief:** a finger to lips made of dark water, bubbles rising,
  deep navy, silent.

### Sunken Bell
- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 20 m, Enemy
- **Area:** single target
- **Effects:** Song school. Stun 3 s: a drowned bell rings inside the
  target's head (Stun DR).
- **Use:** lands on the kill target so they cannot use defensives during
  her partner's burst, or on a melee to buy a free cast.
- **Icon brief:** a barnacled bronze bell underwater with rings of sound
  rippling out, murky green, ominous.

### Shoalsleep Air
- **Category:** Long-Duration CC
- **Cast:** 1.75 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 5 Cadence
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** Song school. Incapacitate 7 s (any damage breaks it;
  Incapacitate DR). The target sways as if rocked by the sea.
- **Use:** puts the enemy healer to sleep for a push, or the off target to
  play two against one.
- **Icon brief:** a closed eye resting on a gentle swell under a crescent
  moon, soft lavender and blue, drowsy.

### Saltmouth
- **Category:** Instant / Micro-CC
- **Cast:** instant · **Cooldown:** 25 s · **GCD:** normal
- **Cost:** 10 Cadence
- **Range / target:** 20 m, Enemy
- **Area:** single target
- **Effects:** Tide school. Silence 3 s (no spells, weapon blows allowed;
  Silence DR).
- **Use:** stops a caster mid-setup or chains after Drowned Note.
- **Icon brief:** a mouth filled with seawater and salt foam, grey-white,
  choking.

### Dragging Eddy
- **Category:** Snare / Slow (area crowd control; secondary: Pull)
- **Cast:** instant · **Cooldown:** 12 s · **GCD:** normal
- **Cost:** 15 Cadence
- **Range / target:** 35 m, Ground
- **Area:** ground circle 7 m, zone 6 s; cap 3 enemies (the first three
  inside, nearest to the centre when placed; a slot frees when an enemy
  leaves); telegraphed: a visible whirlpool on the ground for the whole
  zone
- **Effects:** Tide school. Up to 3 enemies inside are slowed 50% (lingers
  1 s after leaving). When the zone ends, those still inside are pulled
  3 m toward the centre (Displacement DR).
- **Use:** keeps melee off the healer or pins casters away from a pillar;
  enemies can walk out, slowly.
- **Icon brief:** a spiralling whirlpool seen from above, dark centre and
  pale foam arms, hypnotic.

### Spindrift Ring
- **Category:** Root / Knockback / Pull (area crowd control)
- **Cast:** instant · **Cooldown:** 25 s · **GCD:** normal
- **Cost:** 20 Cadence
- **Range / target:** Self
- **Area:** around caster 8 m; cap 3 enemies, nearest first; not
  telegraphed (instant), but short range
- **Effects:** Tide school. Pushes the 2 nearest enemies within 8 m 8 m
  away from the caster. No damage. Displacement DR, each unit its own: the
  second displacement within the window moves half as far, the third does
  not move the unit.
- **Use:** the peel when two melee collapse on her; can knock enemies off
  ledges or out of a teammate's line of sight.
- **Icon brief:** a ring of spray exploding outward from a central figure,
  white mist on blue, explosive.

### Rolling Breaker
- **Category:** Root / Knockback / Pull (area crowd control; secondary:
  damage on the first enemy only)
- **Cast:** 1.5 s cast · **Cooldown:** 24 s · **GCD:** normal
- **Cost:** 20 Cadence
- **Range / target:** Line from the caster in the facing direction
- **Area:** line 18 m × 4 m; cap 3 enemies, nearest to the caster first;
  telegraphed by a foam strip on the ground during the cast
- **Effects:** Tide school. 8% Water damage to the first enemy in the line
  only, then pushes the first 3 enemies 5 m away from the caster along the
  line (Displacement DR, each unit its own).
- **Use:** a ranged peel: clears a melee off a partner who is out of
  Spindrift Ring's reach; the telegraph lets alert opponents sidestep.
- **Icon brief:** a long breaking wave rolling left to right across the
  frame, foam churning, slate and white.

### Defensives & Anti-CC

### Break Free (shared)
- **Category:** Universal CC Break
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** the common roster-wide ability: removes all loss-of-control
  effects. Tidesinger visual: water sloughs off her in a sheet.
- **Use:** breaks the stun that would drain her Cadence during the enemy's
  burst.
- **Icon brief:** uses the shared icon; class variant: chains dissolving
  into falling water.

### Sink Beneath
- **Category:** Major Defensive / Immunity
- **Cast:** instant · **Cooldown:** 180 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** Tide school. She melts into a pool: immune to all damage and
  crowd control for 4 s, moves at 60% speed, and cannot cast, attack or
  gain Cadence (decay is paused).
- **Use:** traded against the enemy's major burst when she is the target;
  it costs four seconds of healing.
- **Icon brief:** a figure dissolving downward into a still dark pool,
  only ripples left, black-blue, serene.

### Nacre Mantle
- **Category:** Minor Defensive / Wall
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** Tide school. Takes 30% less damage for 8 s.
- **Use:** traded against a mini-burst; usable while casting.
- **Icon brief:** shimmering mother-of-pearl plates over a shoulder,
  iridescent pink-white on blue, elegant.

### Freshet
- **Category:** Self-Sustain / Off-Heal
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** off
- **Cost:** 15 Cadence
- **Range / target:** Self
- **Area:** single target
- **Effects:** Tide school. Heals herself 15%.
- **Use:** a self heal she can press on top of a cast on her partner
  (not during a cast), or while kiting.
- **Icon brief:** a spring of clear fresh water bursting from rock into
  cupped hands, bright cyan, refreshing.

### Mobility & Positioning

### Wavecrest Glide
- **Category:** Gap Closer / Escape
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** Tide school. Rides a wave 12 m in her movement direction
  (facing if standing) over 0.4 s; stops at walls.
- **Use:** breaks line of sight behind a pillar or reaches a partner who
  drifted out of range.
- **Icon brief:** a figure surfing the lip of a curling wave, motion
  streaks, bright aqua.

### Flowing Stride
- **Category:** Sprint / Snare Immunity
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** Song school. Removes roots and slows on herself, then 40%
  movement speed and immunity to roots and slows for 5 s.
- **Use:** escapes melee pressure or crosses the arena to a partner.
- **Icon brief:** bare feet splashing across shallow water leaving a
  trail of notes, light teal, swift.

### Buffs, Debuffs & Team Utility

### Clearwater Rinse
- **Category:** Defensive Cleanse
- **Cast:** instant · **Cooldown:** 8 s · **GCD:** normal
- **Cost:** generates 5 Cadence per effect removed
- **Range / target:** 30 m, Friendly
- **Area:** single target
- **Effects:** Song school. Removes up to 3 harmful effects of any dispel
  type (magic, poison, curse, bleed), plus roots and slows (each counts
  toward the 3). Does not remove stun, fear, incapacitate or silence.
  Heals 3% for each effect removed.
- **Use:** the strongest single-target cleanse in the roster: wipes a
  damage-over-time setup or frees a rooted partner every 8 s.
- **Icon brief:** a clear stream pouring over a stained hand, the dark
  stain washing away, crystal blue and white.

### Clearing Refrain
- **Category:** Defensive Cleanse (area)
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Ground
- **Area:** ground circle 8 m, instant; cap 2 allies (self included),
  nearest to the centre first; not telegraphed (helpful only)
- **Effects:** Song school. A sung rain falls on the circle. Removes 1
  harmful effect from each of up to 2 allies: any dispel type (magic,
  poison, curse, bleed), or a root or slow. Does not remove loss-of-control
  effects (stun, incapacitate, fear) or silence.
- **Use:** a backup when she and her partner are both carrying a damage
  over time or root and Clearwater Rinse is on cooldown; much weaker than
  the single-target Rinse, which stays her main cleanse.
- **Icon brief:** soft silver rain falling from a single sung note above a
  circle, clouds parting, gentle light.

### Hollow of the Wave
- **Category:** Teammate Peel / External Utility
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Friendly
- **Area:** single target
- **Effects:** Tide school. The ally stands in the curl of a wave: takes
  30% less damage and is immune to knockbacks and pulls for 6 s.
- **Use:** saves a partner who has used their own defensives, or keeps
  them from being knocked off a ledge.
- **Icon brief:** a small figure sheltered inside the hollow tube of a
  breaking wave, sunlit green through the water, protective.

## Passives

### Call and Response
- **Category:** Passive (signature, resource)
- **Effects:** when a Tidesinger spell completes within 3 s after a spell
  of the other school completed, it is **on the beat** and grants 8
  Cadence. Off-GCD spells neither trigger nor reset the beat. The beat is
  shown as a pulsing ring of droplets under her, visible to everyone, so
  opponents can see when she is in rhythm.
- **Use:** rewards weaving Song and Tide (Lilting Rill → Mounting Swell →
  Clearwater Rinse → Saltlash); an interrupt on either school breaks the
  rhythm as well as the cast.
- **Icon brief:** two interlocking waves forming a musical rest sign,
  blue and silver, balanced.

## Gameplay loop

**Opener.** She starts at 30 Cadence. Lilting Rill on her partner, then
Saltlash on the enemy healer (on the beat, +8), then Rill on herself. When
her partner commits, she places Dragging Eddy under the enemy melee and
holds Sunken Bell for the kill target, or casts Shoalsleep Air on the enemy
healer for her partner's push.

**Burst window (enemy attacks).** She keeps rills rolling, weaves Mounting
Swell on the beat after each Song spell, and uses Breakwater Veil on the
target. When the enemy commits its major burst, she channels Floodtide
Canticle; if they interrupt Song, she continues with Tide heals (Mounting
Swell, Brimwater) from stored Cadence. Spindrift Ring (close) or Rolling
Breaker (at range) pushes one or two melee off the target; Drawn Ashore
pulls a dying partner out of reach.

**Defensive trade.** If she is the target: Nacre Mantle against a
mini-burst, Sink Beneath against a major one, Freshet on top. Wavecrest
Glide and Flowing Stride take her behind pillars. Clearwater Rinse every
8 s keeps her partner free of damage-over-time and roots; Clearing Refrain
rinses one more effect from both of them when Rinse is on cooldown. Fears
and stuns are left to each player's Break Free.

**Reset.** Between windows she rebuilds Cadence with Rill and Saltlash on
the beat and does not let it decay: standing idle out of combat range for
4 s starts the drain, so she keeps pressing cheap spells. She waits for
Floodtide Canticle and Sink Beneath before taking the next fight.

## Strengths, weaknesses and counterplay

**Strengths.**
- Best single-target cleanser: damage-over-time classes (PlagueDoctor,
  Necromancer) and root-and-kite plans lose value against her.
- Two schools: a single interrupt does not stop her healing.
- Peels: three small area peels (Rolling Breaker, Spindrift Ring, Dragging
  Eddy), each moving or slowing up to three enemies, are strong against
  double-melee teams.

**Weaknesses.**
- Lower single-target healing than other healers: her big heals cost
  Cadence and her instant heal is a slow heal over time.
- Cadence decays under crowd control: a long stun or fear chain leaves her
  without Tide spells when the burst lands.
- Her group heal is a 4-second channel that must stand still.
- Niche area: no area damage, area heals reach at most three allies and
  area peels at most three enemies; her area cleanse takes one effect from
  two allies every 60 s and never lifts crowd control.
- Displacement shares one DR, so her peels lose strength if she uses them
  back to back.

**Counterplay.**
- Watch the beat ring and her Cadence (proposed: visible to enemies as
  droplets on her nameplate). Interrupt Tide when she has high Cadence;
  interrupt Song when she starts Floodtide Canticle.
- Stun or fear her early in your burst to start Cadence decay, and bait
  Clearwater Rinse with a cheap debuff before applying the real one (8 s
  window).
- Step out of the Rolling Breaker foam strip and the Brimwater ring; leave
  Dragging Eddy before it ends to avoid the pull.
- Fight on open ground without ledges, and keep melee spread so Spindrift
  Ring hits one target, not two; in 3v3 a third enemy is never moved.
- Lean on loss-of-control effects: her cleanses do not remove stun,
  incapacitate or fear.

## New mechanics

- **Cadence resource:** 0–100, starts at 30, gained per spell, spent per
  spell, decays 10/s after 4 s without a completed spell, decay paused by
  Sink Beneath.
- **On-the-beat tracking (Call and Response):** remembers the school and
  completion tick of the last on-GCD spell; grants Cadence when the next
  one of the other school completes within 3 s; visible beat indicator.
- **Water damage category.**
- **Spell schools Tide and Song** for interrupt lockouts (a class with two
  schools).
- **Area effects:** around caster (Spindrift Ring, Floodtide Canticle),
  ground circle (Brimwater, Clearing Refrain), line (Rolling Breaker, with
  a first-target-only damage component); target caps chosen nearest to
  the centre or caster first (3 allies for heals, 3 enemies for crowd
  control, 2 allies for the cleanse); telegraph markers during casts.
- **Ground zones:** persistent area with per-tick effects, a capped number
  of affected enemies (slots that free when an enemy leaves) and an
  end-of-zone trigger (Dragging Eddy).
- **Channelled spells with pulses** and an on-completion effect (Floodtide
  Canticle).
- **Absorb shields** with an on-break trigger (Breakwater Veil).
- **Knockback away from a point** (Spindrift Ring, Rolling Breaker), **pull
  toward a point** (Dragging Eddy) and **pull an ally toward the caster**
  (Drawn Ashore), stopping at walls; a shared **Displacement DR** kind for
  knockbacks and pulls (second within the window moves half as far, third
  does not move the unit).
- **Immunity to displacement** (Hollow of the Wave).
- **Dash** in the movement direction (Wavecrest Glide).
- **Full damage and crowd control immunity** with a self cast lockout
  (Sink Beneath).
- **Root and slow immunity** and removal of movement impairments
  (Flowing Stride).
- **Dispel types** on harmful effects (magic, poison, curse, bleed), a
  **cleanse** that removes N effects of any type, can include roots/slows,
  excludes loss-of-control effects and silence, and triggers per removed
  effect (heal, Cadence).
- **Shared universal CC break** (common ability).
- **Conditional cast requirement on the target's health** (Drawn Ashore;
  the Conditional effect exists, a cast gate may not).

## Open questions

- Is an 8-second cleanse of three effects too strong against
  damage-over-time classes? Alternative: 2 effects, or 10 s.
- Clearing Refrain at 2 allies, 1 effect and 60 s: still worth a button,
  or should it be cut (Defensive Cleanse allows 0–2) now that Floodtide
  Canticle also rinses one effect from up to 3 allies?
- ~~Does the two-school split make her too hard to lock out?~~ Decided
  2026-12-12: no shared lockout; her schools stay separate, and enemies
  answer the switch with stuns or silences.
- Is the 3 s beat window readable and achievable with a 1.15 s GCD and
  2–2.5 s casts, or should it be 3.5 s?
- Cadence decay of 10/s after 4 s: punishing enough to reward stuns, or
  too harsh when she must break line of sight?
- Should the enemy see her Cadence value, or only the beat ring?
- Two area heals capped at 3: does Brimwater still earn its slot, or does
  Floodtide Canticle cover team healing well enough?
- Is a 50% slow zone on a 12 s cooldown (Dragging Eddy) too strong next to
  her single-target slow (Saltlash, 30%), given the template asks area
  control to be weaker than single target?
- Displacement DR reset window and whether knockbacks into walls or off
  ledges need extra rules. Three displacement peels share one DR: does
  that make them too weak back to back?
