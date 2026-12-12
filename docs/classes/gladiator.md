# Gladiator

**Role:** Melee · **Status:** Proposal, 2026-12-12
**Resource:** Momentum (0–100, starts at 0). Gained by landing weapon blows
(+8), by builder and gap-closer abilities, by being struck by enemy weapon
blows or melee abilities (+3 per hit) and by hitting several enemies at once
(passive Spectacle). Spent on hard hits, control and self-heal. Decays by 10
per second after 6 s without dealing or taking damage, so a Gladiator who
disengages loses the charge built up in the fight.
**Range:** melee 2 m; cones reach 4–5 m; gap closers reach 25 m.
**Damage categories / schools:** all damage is Physical. All abilities belong
to the **Martial** school for interrupt lockouts (see Open questions).

## Identity

The Gladiator is the arena's champion: a fighter in scarred plate swinging a
two-handed greatsword in wide arcs, playing to the stands. With no shield, the
greatsword is both weapon and guard: it cleaves, it sweeps enemies back, and
it parries blows from the front. The Gladiator wants to be in the thick of a
team fight, trading hits, because every blow given or taken builds Momentum.

Its signature is the **bookend**. Decapitate only works on a target above 80%
or below 20% health, so the Gladiator hits hardest at the very start of a
fight (a fresh opponent caught unprepared) and at the very end (a beaten one
finished in front of the crowd). Between the bookends it grinds with sweeping
cleaves, punishes healing and shields, and peels for its team with knockbacks
and a challenge. Its Spectacle passive rewards hitting several enemies at
once, which no other melee kit does: the Gladiator is the team-fight cleaver,
not an assassin.

Its weakness is reach and patience. It has one gap closer, one leap and one
snare-break, so careful kiting and roots starve it; its Momentum decays when
it is pushed off its targets; and its strongest burst is predictable, because
opponents can see the 80% and 20% windows coming.

## Kit summary

| Category | Count (range) | Abilities |
|---|---|---|
| Filler / Builder | 1 (1–2) | Sweeping Cut |
| Core Spender / Hard-Hitter | 1 (1–2) | Crowd-Pleaser |
| Major Burst Cooldown | 1 (1–2) | Roar of the Stands |
| Mini-Burst / Setup Cooldown | 1 (1–2) | Millwheel |
| Execute / Finisher | 1 (0–1) | Decapitate |
| **Damage & Burst total** | **5 (5–8)** | |
| Interrupt / Spell Lock | 1 (1) | Pommel Crack |
| Hard Stun | 1 (1) | Skull Ringer |
| Spammable / Long CC | 0 (0–1) | none |
| Instant / Micro-CC | 1 (1–2) | Fistful of Sand |
| Snare / Slow | 1 (1) | Heel Cutter |
| Root / Knockback / Pull | 1 (1–2) | Broadside |
| **CC & Disruption total** | **5 (5–9)** | |
| Universal CC Break | 1 (1) | Break Free (shared by every class) |
| Major Defensive / Immunity | 1 (1–2) | Champion's Guard |
| Minor Defensive / Wall | 1 (1–2) | Grit |
| Self-Sustain / Off-Heal | 1 (1) | Victor's Draught |
| **Defensives total** | **4 (3–6)** | |
| Gap Closer / Escape | 2 (1–2) | Headlong, Vaulting Strike |
| Sprint / Snare Immunity | 1 (1) | Unchained |
| **Mobility total** | **3 (2–4)** | |
| Healing Reduction | 1 (0–1) | Serrated Draw |
| Offensive Purge / Strip | 1 (0–1) | Guardbreaker |
| Defensive Cleanse | 0 (0–2) | none |
| Teammate Peel / External | 1 (1–2) | Champion's Challenge |
| **Utility total** | **3 (3–6)** | |

**Totals:** 20 actives (19 class abilities plus the shared Break Free),
2 passives (Two-Handed Arc, Spectacle). **Area abilities (6):** Sweeping Cut
(cone damage), Millwheel (around-caster damage), Vaulting Strike
(ground-circle damage), Fistful of Sand (cone incapacitate), Broadside (cone
knockback), and the passive Two-Handed Arc (cleave around the target).
Area damage and area crowd control requirements are both met.

## Abilities

### Damage & Burst

### Sweeping Cut
- **Category:** Filler / Builder
- **Cast:** instant · **Cooldown:** 4.5 s · **GCD:** normal
- **Cost:** generates 15 Momentum (plus Spectacle)
- **Range / target:** 4 m, Cone 120°
- **Area:** cone 4 m/120° in front of the caster; hits every enemy in it, no
  cap; not telegraphed (instant, readable from the caster's facing)
- **Effects:** 5 Physical damage to each enemy in the cone. During Roar of
  the Stands the shape becomes around caster 4 m (a full circle).
- **Use:** the bread-and-butter swing; aim it so it catches the kill target
  and a second enemy for extra Momentum.
- **Icon brief:** a greatsword blade trailing a pale arc of sand, warm ochre
  on dark stone, motion-blurred and confident.

### Crowd-Pleaser
- **Category:** Core Spender / Hard-Hitter
- **Cast:** instant · **Cooldown:** 6 s · **GCD:** normal
- **Cost:** 40 Momentum
- **Range / target:** 2 m, Enemy
- **Area:** single target (the Two-Handed Arc passive cleaves it)
- **Effects:** 14 Physical damage. If the target is stunned, 18 instead
  (Conditional: target stunned).
- **Use:** the main spender; save it for Skull Ringer to force a defensive.
- **Icon brief:** a two-handed overhead blow seen from below, blade
  silhouetted against a bright arena sky, gold highlights.

### Roar of the Stands
- **Category:** Major Burst Cooldown
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target (changes Sweeping Cut's shape)
- **Effects:** buff for 12 s: +20% damage done; Momentum gains doubled;
  Sweeping Cut becomes a full circle around the caster (4 m). A visible
  gold dust aura and a crowd roar mark it.
- **Use:** the team's main attack window; open it after the enemy healer is
  controlled or a major defensive is spent.
- **Icon brief:** a raised greatsword above a roaring crowd of tiny
  silhouettes, gold and crimson banners, triumphant.

### Millwheel
- **Category:** Mini-Burst / Setup Cooldown
- **Cast:** channel 3 s (can move at 70% speed) · **Cooldown:** 35 s · **GCD:** normal
- **Cost:** 30 Momentum
- **Range / target:** Self
- **Area:** around caster 4 m; hits every enemy, no cap; not telegraphed,
  but the spin is plainly visible for its whole duration
- **Effects:** 4 pulses, one every 0.75 s, each dealing 3 Physical damage
  to every enemy within 4 m (12 per enemy in total). Interrupting or
  stunning the Gladiator ends the channel.
- **Use:** pressure between Roar windows, timed when two enemies stack on a
  healer or a pillar; the multi-hit feeds Spectacle.
- **Icon brief:** a top-down spinning greatsword leaving a ring of sand,
  bronze and dust grey, dizzying motion.

### Decapitate
- **Category:** Execute / Finisher (secondary: opener)
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** 30 Momentum
- **Range / target:** 2 m, Enemy
- **Area:** single target
- **Effects:** usable only when the target is above 80% or below 20%
  health. Above 80%: 16 Physical damage. Below 20%: 22 Physical damage.
- **Use:** the bookend: open a fight on a fresh target with Headlong,
  Sweeping Cut, Decapitate; finish a beaten one through healing.
- **Icon brief:** a greatsword edge level with a helmet's neckline, a
  thin red line, stark black and steel.

### Crowd Control & Disruption

### Pommel Crack
- **Category:** Interrupt / Spell Lock
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** off
- **Cost:** none
- **Range / target:** 2 m, Enemy
- **Area:** single target
- **Effects:** 2 Physical damage; interrupts the current cast and locks
  out that spell's school for 3 s.
- **Use:** stop a big heal or a crowd-control cast; it is on a short
  cooldown, so press it often.
- **Icon brief:** a heavy round pommel striking a gauntleted wrist, sparks,
  iron grey with a white flash.

### Skull Ringer
- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** 20 Momentum
- **Range / target:** 2 m, Enemy
- **Area:** single target
- **Effects:** 3 Physical damage and a 4 s Stun.
- **Use:** lock the kill target during Roar of the Stands so it cannot press
  defensives; follow with Crowd-Pleaser.
- **Icon brief:** a hilt cracking against a dented helm, concentric ringing
  lines, cold steel blue.

### Fistful of Sand
- **Category:** Instant / Micro-CC
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 5 m, Cone 90°
- **Area:** cone 5 m/90°; up to 3 enemies (nearest first); not telegraphed
- **Effects:** Incapacitate (blinded) for 3 s; any damage breaks it. Each
  enemy hit gets its own diminishing returns for Incapacitate.
- **Use:** peel two attackers off a teammate, or blind the healer before a
  Roar window. The Gladiator's own cleaves break it, so aim it away from
  the kill target.
- **Icon brief:** a gloved hand flinging a spray of golden sand towards the
  viewer, gritty and underhanded.

### Heel Cutter
- **Category:** Snare / Slow
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 10 Momentum
- **Range / target:** 2 m, Enemy
- **Area:** single target
- **Effects:** 3 Physical damage; 50% movement slow for 8 s.
- **Use:** keep a kiting caster in reach; refresh it before it expires.
- **Icon brief:** a low greatsword swipe at an armoured heel, a smear of
  red in the sand, low camera angle.

### Broadside
- **Category:** Root / Knockback / Pull
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 4 m, Cone 120°
- **Area:** cone 4 m/120°; hits every enemy in it, no cap; not telegraphed
- **Effects:** 3 Physical damage and a knockback of 5 m directly away from
  the caster.
- **Use:** swat melee attackers off a healer, push enemies out of a
  team's zone or across a line-of-sight blocker.
- **Icon brief:** the flat of a broad blade striking like a door slamming,
  figures flung backwards, dusty brown-grey and white impact lines.

### Defensives & Anti-CC

### Break Free (shared)
- **Category:** Universal CC Break
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** removes every loss-of-control effect (stun, incapacitate,
  fear) on the caster. The shared common ability, defined once in
  TEMPLATE.md.
- **Use:** answer the enemy's control chain during their burst window.
- **Icon brief:** shared icon (designed once for all classes).

### Champion's Guard
- **Category:** Major Defensive / Immunity
- **Cast:** instant · **Cooldown:** 150 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** 6 s guard stance, visible as the blade held crosswise: weapon
  blows and melee abilities from enemies in front (180°) are parried and
  deal no damage; all other damage taken is reduced by 30%. Each parry
  grants 10 Momentum.
- **Use:** trade it against an enemy melee burst; turn to face the threat.
  Casters and attackers from behind still get through.
- **Icon brief:** a greatsword held crosswise as a barrier, glints of
  deflected blows, polished steel on deep blue.

### Grit
- **Category:** Minor Defensive / Wall
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** 30% less damage taken for 6 s; each hit taken during it grants
  5 extra Momentum.
- **Use:** answer a mini-burst; taking hits under Grit refuels a Crowd-Pleaser.
- **Icon brief:** a clenched jaw behind a scarred visor, sweat and dust,
  muted bronze.

### Victor's Draught
- **Category:** Self-Sustain / Off-Heal
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** 40 Momentum
- **Range / target:** Self
- **Area:** single target
- **Effects:** heals 10% instantly and 10% more over 8 s (heal over time).
- **Use:** stabilise when the healer is controlled; costs the Momentum that
  would have been a Crowd-Pleaser.
- **Icon brief:** a battered tin flask raised in salute, liquid catching
  the light, warm amber.

### Mobility & Positioning

### Headlong
- **Category:** Gap Closer / Escape
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** normal
- **Cost:** generates 20 Momentum
- **Range / target:** 8–25 m, Enemy
- **Area:** single target
- **Effects:** rushes to the target along the ground (stopped by blockers
  and roots). Cannot be used while rooted.
- **Use:** open a fight on a fresh target, or follow one that kited away.
- **Icon brief:** a plated figure sprinting forward with the greatsword
  trailing low, sand kicked up, horizontal speed lines.

### Vaulting Strike
- **Category:** Gap Closer / Escape (secondary: area damage)
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 6–18 m, Ground
- **Area:** ground circle 4 m at the landing point; hits every enemy, no
  cap; telegraphed by a landing marker shown during the 0.6 s flight
- **Effects:** leaps to the chosen point over low obstacles; on landing,
  4 Physical damage to every enemy within 4 m.
- **Use:** escape a melee or a zone, or land on a clump of enemies around
  their healer. Enemies who read the marker can step out.
- **Icon brief:** a gladiator mid-leap with the greatsword point down, a
  cracked ring of sand below, dramatic upward angle.

### Unchained
- **Category:** Sprint / Snare Immunity
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** removes roots and slows; immune to roots and slows for 5 s;
  +30% movement speed for 5 s.
- **Use:** break a kite or a root zone so the Gladiator can stay on target.
- **Icon brief:** a broken iron shackle with snapped chain links flying,
  rust and bright steel.

### Buffs, Debuffs & Team Utility

### Serrated Draw
- **Category:** Healing Reduction Debuff
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 10 Momentum
- **Range / target:** 2 m, Enemy
- **Area:** single target
- **Effects:** 4 Physical damage; debuff for 10 s: healing received
  reduced by 35%.
- **Use:** keep it on the kill target before and during every burst
  window.
- **Icon brief:** the serrated back edge of a greatsword dragged across
  mail, ragged red line, dark crimson tone.

### Guardbreaker
- **Category:** Offensive Purge / Strip
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 20 Momentum
- **Range / target:** 2 m, Enemy
- **Area:** single target
- **Effects:** removes every absorb shield and the most recently applied
  buff from the target, then deals 6 Physical damage.
- **Use:** tear off a healer's shield or an external save before the
  Crowd-Pleaser lands.
- **Icon brief:** a greatsword point shattering a translucent shield into
  glass-like shards, cool cyan against steel.

### Champion's Challenge
- **Category:** Teammate Peel / External Utility
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 20 m, Enemy
- **Area:** single target
- **Effects:** debuff for 6 s, shown above the target as a crossed-swords
  marker: the target deals 30% less damage to everyone except the
  Gladiator. Each of its hits on the Gladiator grants 5 Momentum.
- **Use:** call out the enemy bursting a teammate: it must fight you or do
  much less damage.
- **Icon brief:** a greatsword pointed straight at the viewer, a thrown
  gauntlet on the sand, bold red and gold.

## Passives

### Two-Handed Arc
- **Category:** passive (area damage: around target)
- **Area:** around target 2 m; one extra enemy (nearest to the target)
- **Effects:** the Gladiator's weapon blows swing every 3 s for 3 Physical
  damage (instead of the default 2 s for 2) and grant 8 Momentum. Weapon
  blows and Crowd-Pleaser also hit one other enemy within 2 m of the
  target for 50% of the damage.
- **Icon brief:** a greatsword's long arc passing through two silhouettes,
  muted bronze.

### Spectacle
- **Category:** passive (resource)
- **Effects:** when an ability or weapon blow hits two or more enemies, the
  Gladiator gains 5 extra Momentum for each enemy beyond the first, up to
  10 extra per use.
- **Icon brief:** tiers of arena seats with raised arms, warm torchlight,
  a sense of noise.

## Gameplay loop

**Opener.** Headlong onto a fresh target (+20 Momentum), Sweeping Cut
(+15, more if it catches a second enemy), then Decapitate while the target
is still above 80%: 16 damage before the enemy has spent anything. Serrated
Draw follows so the healer's answer is weaker.

**Grind.** Weapon blows, Sweeping Cut and incoming hits keep Momentum
flowing. Heel Cutter holds a kiter, Pommel Crack stops heals, Guardbreaker
strips a shield, and Crowd-Pleaser spends the Momentum. Every 35 s,
Millwheel punishes enemies who stand together.

**Burst window.** Fistful of Sand blinds the healer (and the off-target, if
the cone catches it), Roar of the Stands, Skull Ringer on the kill target,
Crowd-Pleaser into the stun, Sweeping Cut now hits all around, and
Decapitate when the target drops below 20%.

**Defensive trade.** Against a melee burst the Gladiator faces it with
Champion's Guard; against casters it uses Grit and Victor's Draught, with
Broadside or Champion's Challenge to save a teammate.

**Reset.** If pushed away, Momentum decays after 6 s. Unchained or Vaulting
Strike gets the Gladiator back in before it bleeds out; otherwise it starts
the next push from Headlong again.

## Strengths, weaknesses and counterplay

**Strong against:** teams that stand together (cleaves, Millwheel,
Spectacle); shield and absorb healers (Guardbreaker); other melee
(Champion's Guard parries them from the front, Broadside swats them away);
fights that drag on near a low health target (Decapitate executes).

**Weak against:** sustained kiting with roots and slows after Unchained is
spent; casters who fight from range behind blockers; spread-out teams that
deny Spectacle; teams that keep their kill target in the 20–80% band and
never give Decapitate a window.

**How to read and answer it:**
- The Momentum bar is visible to opponents; at 40 or more a Crowd-Pleaser
  is ready.
- Roar of the Stands shows a gold dust aura and a crowd roar: spend a
  defensive or break line of sight for 12 s.
- Champion's Guard shows the blade held crosswise: attack from behind, use
  spells, or simply wait 6 s.
- Millwheel is a visible spin: step out of its 4 m radius.
- Vaulting Strike shows its landing marker during the flight.
- Fistful of Sand is a 5 m cone from the front: stay out of the
  Gladiator's facing, or damage the blinded ally to wake it.
- Healers can top a target above 20% to close the execute window; a
  fresh target can take a small hit before the opener to close the 80%
  window.

## New mechanics

- **Area resolution:** cone (Sweeping Cut, Fistful of Sand, Broadside),
  around caster (Sweeping Cut during Roar, Millwheel), ground circle at a
  landing point (Vaulting Strike) and around target with a one-enemy cap
  (Two-Handed Arc); target caps with nearest-first choice.
- **Momentum generation rules:** gain on weapon blows dealt, on being hit by
  weapon blows and melee abilities, on parries, and per extra enemy hit
  (Spectacle); a decay of 10 per second after 6 s out of combat.
- **Two-sided health condition with per-branch values:** above 80% OR below
  20%, with different damage on each branch (Decapitate).
- **Per-class weapon blows:** swing interval, damage, resource gain and
  cleave set by the class (Two-Handed Arc).
- **Channel while moving** with periodic area pulses that follow the caster
  (Millwheel).
- **Aura that modifies other abilities:** changes Sweeping Cut's shape and
  multiplies resource gains (Roar of the Stands).
- **Charge to a target** along the ground (Headlong) and **leap to a ground
  point** with a visible landing marker (Vaulting Strike).
- **Knockback** away from the caster (Broadside); its diminishing returns
  rule.
- **Frontal parry:** facing check that negates melee damage from the front
  (Champion's Guard).
- **Absorb shields and their removal, plus purging one buff** (Guardbreaker).
- **Healing reduction** debuff (Serrated Draw).
- **Target-conditional damage modifier:** less damage to everyone except
  the caster of the debuff (Champion's Challenge).
- **Event triggers (procs):** Momentum on each hit taken under Grit or under
  Champion's Challenge, and on each parry.
- **Universal CC break** (Break Free) and **root/slow removal with
  immunity** (Unchained).
- **Martial spell school** for interrupt lockouts and silence rules.

## Open questions

- Should Silence and interrupt lockouts stop Martial abilities, or only
  weapon blows via Disarm? The current rule says Silence allows weapon blows;
  Martial abilities sit between the two.
- Is the 80% opener window too strong at the start of every round, when every
  target is above 80%? A fixed opener of Headlong, Sweeping Cut and
  Decapitate deals about 21 damage in two seconds.
- Fistful of Sand is broken by the Gladiator's own Sweeping Cut and
  Two-Handed Arc cleave. Is that an interesting skill test or a trap for new
  players?
- Does Momentum from being hit make the Gladiator too forgiving to focus?
  Compare 3 per hit against 0 in playtests.
- Does knockback share a diminishing returns category with other
  displacement, or have none?
- Champion's Guard parries only melee: is the Gladiator too weak into a
  double-caster team without a stronger spell defensive?
- Is 20 actives too many for a melee class? Serrated Draw could fold into
  Crowd-Pleaser if the button count feels heavy.
