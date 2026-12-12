# Bloodbinder

**Role:** Healer · **Status:** Proposal, 2026-12-12 (revised: area limits)
**Resource:** Blood (0–100). Each round starts at 20 Blood. The Bloodbinder
gains 1 Blood for every 1% health it loses for any reason: health paid for its
own spells, enemy damage, and damage moved onto it by its bonds. Vein Hook
also generates Blood, and a Clotting Ward that is fully used up refunds some.
Blood pays for the strongest heals, the hard crowd control and the self-heal.
After 8 s with no Blood gained, Blood decays by 3 per second, so it cannot be
banked between fights. Many cheap spells cost **health** instead of a
resource (see the Lifeprice passive).
**Range:** mid, 30 m for most heals and attacks; 20–25 m for the stun,
interrupt and health swap; 7 m for its pulse around the caster.
**Damage categories / schools:** Blood damage only. Every spell is in the
Blood school; defensives, mobility and the shared CC break have no school and
cannot be locked out.

## Identity

The Bloodbinder heals with its own life. Its cheap heals cost health, not
mana, and every point of health it pays becomes Blood, which funds its large
heals, its stun and its self-heal. A good Bloodbinder spends itself low on
purpose and climbs back with Blood, so its health bar works as a second
resource bar. The lower it gets, the stronger its healing (Bled Thin), and the
easier it is to kill.

Its signature mechanic is the **bond**: a visible red thread between the
Bloodbinder and allies that moves damage and healing between them. Kinbond
links it to one ally for the whole fight, takes a fifth of the damage that
ally takes, and sends overhealing across the link in both directions.
Communion of Blood binds the Bloodbinder and up to two allies for a few
seconds so that focused burst is split evenly. Exchanged Hearts swaps two health bars outright. No
other class moves health between units: the Wildkeeper heals with nature and
a beast, and the Tidesinger cleanses and heals with water and song.

The Bloodbinder is at its best against single-target burst: it can spread a
kill attempt across the team and turn the damage it takes into Blood. Its
weakness is attrition. Its health carries the team's healing, its cheap heals
cannot heal itself, and its only quick self-heal costs Blood. Sustained
pressure on the Bloodbinder, healing reduction and cutting the bond (range,
line of sight, or killing the partner) leave it short of both health and
Blood.

## Kit summary

| Category | Count (range) | Abilities |
|---|---|---|
| Healing & Throughput | 8 (5–8) | Builder ×2: Vital Offering, Crimson Font · Big Heal: Red Wellspring · Major Healing Cooldown: Communion of Blood · Mini Healing Cooldown: Clotting Ward · Emergency Save: Opened Artery · Damage ×2: Vein Hook, Bursting Vessels |
| Crowd Control & Disruption | 6 (5–9) | Interrupt: Curdle · Hard Stun: Heartseize · Long CC: Bloodless Swoon · Micro-CC: Vertigo Bloom · Snare: Leaden Veins · Root: Congealing Pool |
| Defensives & Anti-CC | 4 (3–6) | CC Break: Break Free (shared) · Major: Ichor Carapace · Minor: Coagulant Skin · Self-Sustain: Reclaim the Spilled |
| Mobility & Positioning | 2 (2–4) | Gap Closer / Escape: Threadwalk · Sprint: Quickened Pulse |
| Buffs, Debuffs & Team Utility | 4 (3–6) | Healing Reduction: Thinned Blood · Cleanse: Shoulder the Wound · Peel ×2: Kinbond, Exchanged Hearts |

Every subcategory range is met: builder 2 (1–2), big heal 1 (1–2), major 1
(1–2), mini 1 (1–2), emergency 1 (0–1), damage 2 (1–2); interrupt 1, hard
stun 1, long CC 1 (0–1), micro-CC 1 (1–2), snare 1, root 1 (1–2); CC break 1,
major defensive 1 (1–2), minor 1 (1–2), self-sustain 1; escape 1 (1–2),
sprint 1; healing reduction 1 (0–1), purge 0 (0–1), cleanse 1 (0–2), peel 2
(1–2).

**Totals:** 24 actives (23 class abilities plus the shared CC break) and 2
passives (Lifeprice, Bled Thin). **Area abilities (4),** within the healer
limits in TEMPLATE.md:
- **Area heals (2 of 1–2, at most 3 allies each):** Crimson Font, Communion
  of Blood (heal and damage-sharing link).
- **Area crowd control (2 of 0–3, at most 3 enemies each):** Vertigo Bloom
  (incapacitate), Congealing Pool (root).
- **Team zone:** none (Communion of Blood is a link, not a zone).
- **Area damage:** none, as for every healer; Bursting Vessels is single
  target.

## Abilities

### Healing & Throughput

### Vital Offering
- **Category:** Healing & Throughput: Efficient Heal / Builder
- **Cast:** 1.5 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** 6% health (generates 6 Blood through Lifeprice)
- **Range / target:** 30 m, Friendly (not self)
- **Area:** single target
- **Effects:** heals the ally for 16%. Blood school.
- **Use:** the bread-and-butter heal: trades the Bloodbinder's health for
  more of the ally's, and fills the Blood bar for Red Wellspring.
- **Icon brief:** an open palm with a thin stream of dark red blood rising
  from the wrist into a glowing droplet, warm crimson on black.

### Crimson Font
- **Category:** Healing & Throughput: Efficient Heal / Builder (secondary:
  area heal)
- **Cast:** instant · **Cooldown:** 10 s · **GCD:** normal
- **Cost:** 5% health (generates 5 Blood)
- **Range / target:** 30 m, Ground
- **Area:** ground circle 5 m (zone 6 s); at most 3 allies standing in it,
  nearest to the centre first; the Bloodbinder never takes a place, since its
  own pool does not heal it; visible red pool, friendly so no warning is
  needed
- **Effects:** opens a pool of the Bloodbinder's blood. Each ally in the pool
  is healed 2.5% per second for up to 6 s (15% total). The Bloodbinder is not
  healed by its own pool. Blood school.
- **Use:** instant healing while moving; place it where the team will stand
  or kite through; the main tool against spread damage.
- **Icon brief:** a round stone basin brimming with glowing crimson liquid,
  ripples on the surface, seen from above.

### Red Wellspring
- **Category:** Healing & Throughput: Big Heal
- **Cast:** 2.5 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** 40 Blood
- **Range / target:** 30 m, Friendly (self allowed)
- **Area:** single target
- **Effects:** heals the target for 32%. It costs Blood rather than health, so
  it can heal the Bloodbinder. Blood school.
- **Use:** the answer to a burst window when the Bloodbinder is free to cast;
  also how it climbs back after paying a lot of health.
- **Icon brief:** a fountain of deep red light bursting up from cracked
  stone, bright core, dark edges.

### Communion of Blood
- **Category:** Healing & Throughput: Major Healing Cooldown (secondary:
  area heal, team utility)
- **Cast:** instant · **Cooldown:** 150 s · **GCD:** normal
- **Cost:** 10% health (generates 10 Blood)
- **Range / target:** Self
- **Area:** around caster 30 m; the Bloodbinder plus at most 2 allies in
  line of sight, nearest first (3 linked units at most, the Bloodbinder
  included); not telegraphed (friendly)
- **Effects:**
  1. Heals each linked ally (at most 2; not the Bloodbinder) for 15%.
  2. For 8 s, links the Bloodbinder and those allies. Damage dealt to any
     linked unit is split evenly between all living linked units within
     40 m of each other, after the struck unit's own damage reductions; each
     share then goes through the receiving unit's reductions and absorbs.
  3. For the same 8 s, every Blood-cost heal the Bloodbinder casts on one
     linked unit also heals each other linked unit for 40% of the amount.
     Health-cost heals do not echo to the Bloodbinder (Lifeprice).
  Blood school.
- **Use:** pressed into the enemy's major burst: a kill attempt on one ally
  becomes a third of the damage on three bars. Useless against evenly spread
  area damage.
- **Icon brief:** three hands clasped around a single glowing heart, red
  threads binding their wrists, solemn and dark.

### Clotting Ward
- **Category:** Healing & Throughput: Mini Healing Cooldown
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 8% health (generates 8 Blood)
- **Range / target:** 30 m, Friendly (not self)
- **Area:** single target
- **Effects:** places a shield of hardened blood on the ally that absorbs the
  next 20% damage for 8 s. If the shield is used up completely, the
  Bloodbinder gains 10 Blood. Blood school.
- **Use:** an instant answer to a mini-burst or a melee swap; the refund
  rewards casting it right before the hit.
- **Icon brief:** a shield shape made of dark, crusted scarlet scales over a
  silhouetted figure, glossy highlights.

### Opened Artery
- **Category:** Healing & Throughput: Emergency Save
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** off
- **Cost:** 20% health (generates 20 Blood)
- **Range / target:** 30 m, Friendly (not self); target must be below 30%
  health
- **Effects:** the Bloodbinder opens its own vein and pours life into the
  ally, healing them for 35% at once. Blood school.
- **Use:** the "they are about to die" button; usable mid-cast and mid-GCD,
  and it leaves the Bloodbinder with 20 Blood for a follow-up.
- **Icon brief:** a slashed wrist pouring a bright red arc into a dim,
  fading heart shape that flares back to life.

### Vein Hook
- **Category:** Healing & Throughput: damage (Filler)
- **Cast:** 1.5 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 8 Blood
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** deals 8% Blood damage and heals the Bloodbinder for 50% of the
  damage dealt (4% at base). Blood school.
- **Use:** pressure between heals in 2v2; the only way to build Blood without
  losing health, and a little self-sustain while nobody needs healing.
- **Icon brief:** a curved barbed hook of solid blood sinking into a dark
  silhouette, droplets flying back toward the viewer.

### Bursting Vessels
- **Category:** Healing & Throughput: damage (Mini-Burst)
- **Cast:** instant · **Cooldown:** 12 s · **GCD:** normal
- **Cost:** 20 Blood
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** bursts the veins of one enemy: deals 12% Blood damage, then
  applies a bleed of 1% Blood damage per second for 6 s. Blood school.
- **Use:** an instant spike on the kill target during the team's push, at
  the price of Blood that could have been a big heal. Its bleed breaks
  Bloodless Swoon, so keep it off the swooning enemy.
- **Icon brief:** red veins on a dark silhouette's arm bursting outward in a
  starburst of droplets, harsh red on black.

### Crowd Control & Disruption

### Curdle
- **Category:** Crowd Control & Disruption: Interrupt / Spell Lock
- **Cast:** instant · **Cooldown:** 24 s · **GCD:** off
- **Cost:** 4% health (generates 4 Blood)
- **Range / target:** 25 m, Enemy
- **Area:** single target
- **Effects:** cancels the target's current cast and locks out the school of
  that spell for 4 s. Blood school (the Curdle itself).
- **Use:** stops an enemy healer's big heal or a caster's hard cast; usable
  while casting.
- **Icon brief:** a throat silhouette with a thick dark red clot in it, a
  broken glowing rune in front, harsh and tense.

### Heartseize
- **Category:** Crowd Control & Disruption: Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** 25 Blood
- **Range / target:** 20 m, Enemy
- **Area:** single target
- **Effects:** grips the target's heart: Stun 4 s. Blood school.
- **Use:** on the kill target so they cannot press a defensive, or on the
  enemy healer to land a kill elsewhere.
- **Icon brief:** a clawed hand of red mist clenched around a beating heart,
  deep crimson with a cold black background.

### Bloodless Swoon
- **Category:** Crowd Control & Disruption: Spammable / Long-Duration CC
- **Cast:** 1.7 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** 15 Blood
- **Range / target:** 30 m, Enemy
- **Area:** single target; only one target can be swooning from this
  Bloodbinder at a time (a new cast ends the old one)
- **Effects:** drains the colour from the target's face: Incapacitate 7 s;
  any damage breaks it. Blood school.
- **Use:** on the enemy healer during a push; costs Blood, so it competes
  with the Bloodbinder's own heals.
- **Icon brief:** a pale, drained face with closed eyes, faint red mist
  leaving it upward, grey and crimson tones.

### Vertigo Bloom
- **Category:** Crowd Control & Disruption: Instant / Micro-CC (secondary:
  area crowd control)
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** normal
- **Cost:** 10% health (generates 10 Blood)
- **Range / target:** Self
- **Area:** around caster 7 m; at most 3 enemies in range, nearest first;
  not telegraphed, the short range is the counterplay
- **Effects:** drops the blood pressure of everyone nearby: Incapacitate 3 s
  on each enemy hit; any damage breaks it on that unit. Each enemy hit has its
  own Incapacitate diminishing returns, shared with Bloodless Swoon. Blood
  school.
- **Use:** peels melee off the Bloodbinder or its partner, or stops two
  enemies at once to cast a Red Wellspring. Shorter and on a longer cooldown
  than Bloodless Swoon because it can hit three enemies.
- **Icon brief:** a red flower of light blooming outward in a ring, figures
  at its edge reeling, dizzy spiral lines.

### Leaden Veins
- **Category:** Crowd Control & Disruption: Snare / Slow
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 4% health (generates 4 Blood)
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** thickens the target's blood: movement speed reduced by 50% for
  6 s. Blood school.
- **Use:** keeps a melee off the partner or a caster from reaching cover;
  its health cost limits spamming.
- **Icon brief:** a leg wrapped in heavy dark-red veins like iron chains,
  dragging, grey metal sheen.

### Congealing Pool
- **Category:** Crowd Control & Disruption: Root (secondary: area crowd
  control)
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 15 Blood
- **Range / target:** 30 m, Ground
- **Area:** ground circle 5 m (zone 4 s); at most 3 enemies rooted per
  cast; telegraphed: a dark puddle spreads for 1 s before it sets
- **Effects:** after the 1 s warning, Root 3 s on the enemies inside, nearest
  to the centre first. For the rest of the 4 s zone, an enemy who walks in is
  rooted for 3 s while the cast has rooted fewer than 2; each enemy can be
  rooted once per cast. Each unit has its own Root diminishing returns. Blood
  school.
- **Use:** lay it under a melee chasing the healer, or in a doorway the
  enemy must cross; readable, so it is best on units already committed.
- **Icon brief:** a thick, glossy red puddle with grasping tendrils rising
  around a boot, top-down, dark and sticky.

### Defensives & Anti-CC

### Break Free (shared)
- **Category:** Defensives & Anti-CC: Universal CC Break
- **Cast:** instant · **Cooldown:** 90–120 s (set by the shared ability) ·
  **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** the common ability every class shares; clears all
  loss-of-control effects. Name, numbers and icon come from the shared kit.
  No school.
- **Use:** breaks the stun or fear that would let the enemy finish the
  Bloodbinder's partner.
- **Icon brief:** set by the shared ability.

### Ichor Carapace
- **Category:** Defensives & Anti-CC: Major Defensive
- **Cast:** instant · **Cooldown:** 180 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** the Bloodbinder's blood hardens into a dark shell for 6 s: it
  takes 60% less damage (including damage moved to it by bonds), and its
  health costs are paid in Blood instead, 1 Blood for each 1% health. Usable while casting. No
  school.
- **Use:** traded against the enemy's major burst when the Bloodbinder is
  the target, or when Kinbond and Communion are pouring damage onto it.
- **Icon brief:** a hunched figure encased in a black-red glassy carapace,
  cracks of red light, heavy and armoured.

### Coagulant Skin
- **Category:** Defensives & Anti-CC: Minor Defensive / Wall
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** takes 30% less damage for 8 s. No school.
- **Use:** answers a mini-burst; also covers a few casts of Vital Offering
  while the Bloodbinder is low.
- **Icon brief:** a forearm whose skin has thickened into dark red plates,
  a blade glancing off it, sparks.

### Reclaim the Spilled
- **Category:** Defensives & Anti-CC: Self-Sustain / Off-Heal
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 30 Blood
- **Range / target:** Self
- **Area:** single target
- **Effects:** draws spilled blood back into the body: heals the Bloodbinder
  for 18%. Blood school.
- **Use:** the instant self-heal while kiting; turns the damage just taken
  (now Blood) back into health.
- **Icon brief:** droplets of blood rising from the ground and streaming
  back into an open palm, swirling upward.

### Mobility & Positioning

### Threadwalk
- **Category:** Mobility & Positioning: Gap Closer / Escape
- **Cast:** instant · **Cooldown:** 25 s · **GCD:** off
- **Cost:** 5% health (generates 5 Blood)
- **Range / target:** the Kinbond ally, up to 35 m, line of sight required
- **Area:** single target
- **Effects:** the Bloodbinder travels along the bond and appears beside its
  Kinbond partner. Cannot be used without an active Kinbond. No school.
- **Use:** escape from melee to a partner who can peel, or reach a partner
  who ran out of range; only as good as the bond.
- **Icon brief:** a figure dissolving into a red thread that streaks across
  dark space to a second figure, motion lines.

### Quickened Pulse
- **Category:** Mobility & Positioning: Sprint / Snare Immunity
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** off
- **Cost:** 6% health (generates 6 Blood)
- **Range / target:** Self
- **Area:** single target
- **Effects:** removes slows and roots on the Bloodbinder; for 4 s it moves
  50% faster and cannot be slowed or rooted. No school.
- **Use:** break a slow and reach a pillar or a partner; pairs with
  Threadwalk when the bond is out of line of sight.
- **Icon brief:** a running silhouette with a bright pulsing heart, speed
  streaks in red, energetic.

### Buffs, Debuffs & Team Utility

### Thinned Blood
- **Category:** Buffs, Debuffs & Team Utility: Healing Reduction Debuff
  (secondary: damage over time)
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 10 Blood
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** for 12 s the target bleeds 1% Blood damage per second and
  receives 30% less healing. Blood school.
- **Use:** kept on the kill target so a push can land; its bleed also breaks
  Bloodless Swoon, so do not use both on one enemy.
- **Icon brief:** a pale, watery red droplet splitting apart, a cracked
  green cross fading behind it.

### Shoulder the Wound
- **Category:** Buffs, Debuffs & Team Utility: Defensive Cleanse
- **Cast:** instant · **Cooldown:** 8 s · **GCD:** normal
- **Cost:** 3% health (generates 3 Blood)
- **Range / target:** 30 m, Friendly (not self)
- **Area:** single target
- **Effects:** moves up to two harmful non-control effects (damage over time,
  slow, healing reduction, damage-taken increase) from the ally onto the
  Bloodbinder, with their remaining duration halved. It does not move or
  remove crowd control. Blood school.
- **Use:** pulls a bleed or a healing reduction off the kill target; the
  Bloodbinder pays for it in health and, if damage over time, in Blood
  gained.
- **Icon brief:** black, oily threads being pulled out of an ally's chest
  into the Bloodbinder's raised hand, red glow at the joining point.

### Kinbond
- **Category:** Buffs, Debuffs & Team Utility: Teammate Peel / External
  Utility (signature)
- **Cast:** instant · **Cooldown:** 5 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Friendly (not self)
- **Area:** single target
- **Effects:** ties a red thread between the Bloodbinder and one ally. The
  bond lasts until it is cast on another ally, either unit dies, or the two
  are more than 40 m apart for 3 s. While it lasts:
  1. 20% of every hit the ally takes is moved to the Bloodbinder before the
     ally's reductions and absorbs; the Bloodbinder's own reductions apply to
     its share, and its share gives Blood as usual.
  2. Overhealing on either unit flows to the other, except overhealing from
     the Bloodbinder's own health-cost heals (Lifeprice).
  It can be cast before the round starts. Blood school.
- **Use:** put it on the partner the enemy will hit; it softens every hit
  they take, feeds Blood, enables Threadwalk, and returns spare healing to
  the Bloodbinder.
- **Icon brief:** two wrists bound by a single glowing red thread, knotted in
  the middle, intimate and ominous.

### Exchanged Hearts
- **Category:** Buffs, Debuffs & Team Utility: Teammate Peel / External
  Utility
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** 20 m, Friendly (not self), line of sight required
- **Area:** single target
- **Effects:** the Bloodbinder and the ally swap current health. If this
  lowers the Bloodbinder's health, it gains Blood for the loss, at most 30.
  Blood school.
- **Use:** pulls a dying ally up to the Bloodbinder's health, or, when the
  Bloodbinder itself is focused, swaps with a healthy partner. Usable while
  casting.
- **Icon brief:** two hearts trading places along a figure-eight of red
  light, one bright and one dim.

## Passives

### Lifeprice
- **Category:** passive (resource rules)
- **Effects:**
  - Spells with a health cost pay it on completion, like other costs. A spell
    cannot start if its cost would kill the Bloodbinder (it must keep at
    least 1 health).
  - Health costs are not damage: absorbs and damage reductions do not lower
    them, and they do not break incapacitate. They do count as health lost,
    so each 1% of health lost gives 1 Blood.
  - Life paid never comes back: health-cost spells cannot target the
    Bloodbinder, its own Crimson Font does not heal it (nor take one of the
    pool's three places), and its health-cost heals neither echo to it
    (Communion of Blood) nor flow back to it as overhealing (Kinbond).
- **Icon brief:** a set of scales with a heart on one pan and a drop of blood
  on the other, dark gold and red.

### Bled Thin
- **Category:** passive (throughput)
- **Effects:** the Bloodbinder's healing done is increased by 1% for every 4%
  health it is missing, up to +20% at 20% health or less.
- **Use:** rewards playing low; the opponent sees the healing grow and knows
  the Bloodbinder is in kill range.
- **Icon brief:** a gaunt, pale figure whose cupped hands glow brighter red
  as its own outline fades.

## Gameplay loop

**Opener.** Before the round starts, Kinbond the partner most likely to be
focused (usually the melee). The Bloodbinder starts with 20 Blood, so its
first seconds are Vein Hook and Thinned Blood on the enemy kill target, with
Crimson Font under the partner when the first hits land. Every health-cost
heal refills Blood, and the Bloodbinder settles around 70–80% health with
30–50 Blood.

**Enemy burst window.** When the enemy commits on the partner, Kinbond
already takes 20% of each hit. Clotting Ward goes on first, then Vital
Offering casts, paying health. At 40 Blood a Red Wellspring lands the big
heal. If the enemy presses its major burst, Communion of Blood splits the
damage three ways; if the ally still drops below 30%, Opened Artery or
Exchanged Hearts saves them. Curdle stops the enemy healer's response, and
Vertigo Bloom or Congealing Pool peels up to two melee.

**Own burst window.** With Blood to spare, the Bloodbinder supports its
team's push: Bloodless Swoon on the enemy healer, Heartseize on the kill
target when their partner's damage cooldowns are up, Bursting Vessels on the
kill target, Thinned Blood kept on the target. All of its pressure is single
target: it has no area damage. Every Blood spent
on offence is a big heal not available, so the push has to be timed.

**Defensive trade.** When the enemy turns on the Bloodbinder, its health is
both its life and its healing budget. Damage taken becomes Blood:
Reclaim the Spilled and a self Red Wellspring turn it back into health.
Coagulant Skin answers a mini-burst; Ichor Carapace answers a major one and
also makes the next few health-cost spells cost Blood. Quickened Pulse and
Threadwalk reach a pillar or the partner.

**Reset.** Blood decays after 8 s without gain, so it is spent rather than
saved: Red Wellspring on whoever is lowest, Reclaim the Spilled on itself.
Kinbond's overheal flow tops the Bloodbinder up from any other healer's spare
healing.

## Strengths, weaknesses and counterplay

**Strengths.** Very good against single-target burst: Kinbond, Communion of
Blood and Exchanged Hearts spread or move the damage, and damage taken turns
into Blood. Strong throughput when it is allowed to play low (Bled Thin).
Two area crowd control tools for peeling melee, each catching at most two
enemies. A cleanse that also works on healing reduction.

**Weaknesses.** Its health is its mana: a team that pressures the
Bloodbinder steadily, rather than bursting its partner, drains both its
health and its healing. Cheap heals cannot heal itself, so its self-sustain
depends on Blood, Vein Hook and the bond. Communion does nothing against
evenly spread area damage. Threadwalk needs the bond. Only one ordinary
escape. No area damage: its offence is single target and costs Blood.

**Counterplay.**
- **Read the thread.** Kinbond is a visible red line; break it by pulling the
  pair more than 40 m apart, or kill the partner to remove Threadwalk and the
  overheal flow.
- **Read the health bar.** A low Bloodbinder heals more (Bled Thin) but is in
  kill range; switching to it while it is low punishes the playstyle.
- **Watch the Blood bar.** Red Wellspring, Heartseize and Reclaim need Blood;
  a Bloodbinder at under 25 Blood has no stun and no instant self-heal.
- **Cast bars.** Red Wellspring (2.5 s) and Bloodless Swoon (1.7 s) are the
  interrupt targets. Interrupting locks the whole Blood school.
- **Communion of Blood** shows a red web over the Bloodbinder and up to two
  allies for 8 s: hold burst until it ends, or switch to area damage.
- **Healing reduction and pressure** on the Bloodbinder's partner make every
  health point it spends worth less.
- **Telegraphs.** Congealing Pool spreads for 1 s before it roots: step out.
  Vertigo Bloom reaches only 7 m: melee who stay at the edge or come in with
  a CC break ready take less risk. Each catches at most three enemies, so
  spreading out keeps a third free.

## New mechanics

- **Area resolution:** around caster (Communion of Blood 30 m, Vertigo Bloom
  7 m) and ground circle (Crimson Font 5 m, Congealing Pool 5 m), with
  per-unit diminishing returns.
- **Area target caps:** nearest to the centre first; area heals at most 3
  allies (Crimson Font; Communion of Blood 3 linked units including the
  Bloodbinder), area crowd control at most 3 enemies (Vertigo Bloom,
  Congealing Pool, counted across the whole zone).
- **Ground zones:** a lasting circle that heals up to 3 units in it each tick
  (Crimson Font) or roots units on entry once per cast up to the cap
  (Congealing Pool), with a 1 s telegraph before it acts.
- **Health costs:** spell costs paid in caster health, validated at start,
  charged at completion, never lethal, not reduced by absorbs or reductions.
- **Resource gain on health lost:** 1 Blood gained per 1% health lost
  (costs, damage, redirected damage), with a cap per source (Exchanged Hearts).
- **Resource decay after idle time** and a per-round starting value (Blood
  decays 3/s after 8 s without gain; starts at 20).
- **Friendly-but-not-self targeting** and a rule that health-cost healing
  never heals the caster (directly, by echo or by overheal flow).
- **Absorb shields** (Clotting Ward) with an on-depleted trigger that grants
  a resource.
- **Persistent bond / link:** a lasting pair link with a 40 m leash, a break
  timer, a visible tether and recast-to-move behaviour (Kinbond).
- **Damage redirection:** a share of an ally's incoming damage moved to
  another unit before reductions (Kinbond 20%).
- **Damage sharing:** damage split evenly across a linked group (Communion of
  Blood).
- **Heal echo:** a heal on one linked unit copied at a percentage to the
  others (Communion of Blood).
- **Overheal transfer** between bonded units (Kinbond).
- **Health swap** between two units (Exchanged Hearts).
- **Leech:** heal the caster for a percentage of damage dealt (Vein Hook).
- **Healing-done modifier,** including one that scales with the caster's
  missing health (Bled Thin); only DamageDone and DamageTaken exist today.
- **Healing reduction** debuff (Thinned Blood).
- **Debuff transfer:** a cleanse that moves harmful non-control effects onto
  the caster with halved duration (Shoulder the Wound).
- **One-target-at-a-time aura:** casting Bloodless Swoon on a new target ends
  the previous one.
- **Teleport to an ally,** conditional on the caster having a Kinbond
  (Threadwalk); also a caster-has-bond condition.
- **Slow and root removal plus immunity** for a duration (Quickened Pulse).
- **Cost substitution:** health costs paid in Blood while a buff is active
  (Ichor Carapace).
- **Universal CC break** (shared by every class).
- **Pre-round casting** for Kinbond, if the game adds a preparation phase.

## Open questions

- Is 1 Blood per 1% health lost too generous when the Bloodbinder is focused?
  A lower rate for enemy damage (for example 0.5) may be needed so that
  focusing it is not a Blood fountain.
- Is the Kinbond share (20%) right in 3v3, where the Bloodbinder may also be
  hit? Should the share stop while the Bloodbinder is below some health?
- Communion of Blood splitting area damage: does each hit split separately
  (current text) or should area hits not split at all, to avoid confusing
  combat logs?
- Does an interrupt that locks the whole Blood school for 4 s shut the class
  down too hard? An alternative is two schools (mending and rending).
- Exchanged Hearts and Opened Artery in the same save window may be too much
  burst healing; consider a shared lockout.
- Can opponents remove Kinbond with an offensive purge, or only by range and
  death?
- Should Bled Thin show on the HUD (for example a red glow scaling with the
  bonus) so the opponent can read it?
- Congealing Pool's cap of 3 counts walk-ins after it sets: should the cap
  apply only when it sets, with walk-ins free, or is a hard 3 per cast
  clearer to read?
- With Bursting Vessels single target, is 12% damage plus a bleed for 20
  Blood on a 12 s cooldown worth pressing over Red Wellspring, or should it
  be cheaper?
- Is the round-start Blood (20) enough for an opener without health costs, or
  does it push the Bloodbinder into paying health immediately every round?
