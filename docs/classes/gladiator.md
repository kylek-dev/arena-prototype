# Gladiator

**Role:** Melee · **Status:** Built and playable, 2026-12-13 (Phase 3 pilot,
steps a–g; see [Status](#status)); proposed 2026-12-12 (revised: area limits)
**Resource:** Momentum (0–100, starts at 0). Gained by landing weapon blows
(+8), by builder abilities and its gap closer Headlong (Vaulting Strike
builds none), by being struck by enemy weapon blows or melee abilities (+3
per hit) and by landing control in front of the crowd (passive Spectacle). Spent on hard hits, control and self-heal. Decays
by 10 per second after 6 s without dealing or taking damage, so a Gladiator
who disengages loses the charge built up in the fight.
**Auto attacks:** two-handed greatsword: every 3 s for 3% Physical damage,
+8 Momentum per swing (passive Two-Handed Arc).
**Range:** melee reach, 3 m (`range_mm = "melee"`, combat.toml's `melee_reach_mm`; 3 m since the user's decision 2026-12-21, was 5 m); Broadside's cone reaches 6 m (the user's decision 2026-12-14, was 4 m) and Fistful of Sand 5 m (now equal to it);
gap closers reach 25 m.
**Damage categories / schools:** all damage is Physical. All abilities belong
to the **Martial** school for interrupt lockouts (see Open questions).

## Status

Built in Phase 3 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)
as the pilot (2026-12-13). What is implemented:

- **Data** (step a): [`assets/data/classes/gladiator.toml`](../../assets/data/classes/gladiator.toml)
  holds all 19 class abilities, the passive Spectacle, Two-Handed Arc as
  its `[auto_attack]`, the Momentum rules and its health pool (33,000,
  proposed); the shared Break Free closes the kit. Every lasting effect is
  undispellable (Martial); Guardbreaker uses `BreakShields`.
- **Rules and tests** (step b): the attack input swings the greatsword for a
  class with a weapon ([ADR 0125](../decisions/0125-attack-input-per-class.md));
  24 behaviour tests cover every ability and the kit's signature rules, and
  `cargo run -p arena-headless` plays a scripted Gladiator scenario.
- **Bots and playability** (step c): bots play the kit from
  [`assets/data/bots/gladiator.toml`](../../assets/data/bots/gladiator.toml)
  ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md)); a seed-swept
  proof sees every ability used. The class is **playable**: the class picker
  offers it and bots pick it.
- **Icons** (step d): 22 of 22 painted, none pending: the 19 abilities,
  the weapon attack (Two-Handed Arc), the passive Spectacle and the class
  emblem, which the class picker and the guide header now show. The last
  7 (Vaulting Strike, Serrated Draw, Guardbreaker, Champion's Challenge,
  Spectacle, the emblem and a reworked Champion's Guard) were made by the
  user in the Gemini web app from the same prompts and references
  ([assets/provenance/icons-gladiator.md](../../assets/provenance/icons-gladiator.md), part 3). Pending human
  review.
- **Looks** (step e): every ability and the swings have a look of their own
  in `assets/data/visuals/gladiator/`, and the Gladiator alone holds its
  greatsword ([ADR 0127](../decisions/0127-class-weapons-swings-tints-and-clips.md)).
  Since 2026-12-28 every ability shows what it does: blood, dust, sparks
  and broken floor on the one struck, no sweep and no glow (these 12
  approved by the user that day). Crowd-Pleaser on a stunned target, Guardbreaker
  on a shield and Pommel Crack on a cast show more, and only then
  ([ADR 0219](../decisions/0219-a-blow-shows-what-else-it-did.md)). The other
  7 followed and were approved the same day: petals and jumping
  dust for Roar of the Stands, sand in the eyes, a half circle of broken
  floor before Champion's Guard, a pale stone crust for Grit, a raised
  cup and steam for Victor's Draught, burst irons for Unchained, and a
  greatsword hung over the one challenged.
  None of it turns with the camera: wounds lie on the body, cuts and
  furrows stand in the world
  ([ADR 0221](../decisions/0221-effects-stand-in-the-world.md), proposed).
  The clips are placeholders: strikes and swings play the kits' unarmed
  Attack at 1.3×, shouts and stances the Cast gesture. Pending human review.
- **Tooltips and guide** (step f): every ability's tooltip is a template
  filled from the data, its numbers included (placeholders added for gains,
  conditional amounts, health windows, the purge and a channel's speed, [ADR 0121](../decisions/0121-tooltips-from-data.md)'s
  amendment); a page test snapshots every filled tooltip. The in-game guide
  ([ADR 0124](../decisions/0124-class-guide.md)) was checked against the
  data (`checked = true`). Pending human review.

Not built: two-handed animation clips, Vaulting Strike's colour-changing
landing marker.

## Identity

The Gladiator is the arena's champion: a fighter in scarred plate swinging a
two-handed greatsword, playing to the stands. With no shield, the greatsword
is both weapon and guard: it hacks, it sweeps enemies back, and it parries
blows from the front. The Gladiator wants to be in the thick of the fight,
trading hits with one opponent at a time, because every blow given or taken
builds Momentum.

Its signature is the **bookend**. Decapitate only works on a target above 80%
or below 20% health, so the Gladiator hits hardest at the very start of a
fight (a fresh opponent caught unprepared) and at the very end (a beaten one
finished in front of the crowd). Between the bookends it grinds one target
down, punishes healing and shields, and peels for its team with a knockback
and a challenge. Its Spectacle passive rewards showmanship: landing an
interrupt, a stun, a blind or a knockback fuels the next hit. Its area damage
is rare and earned: Millwheel only catches enemies the Gladiator has already
marked, and Vaulting Strike only crashes down on a group during Roar of the
Stands.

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
2 passives (Two-Handed Arc, Spectacle). **Area abilities (3):**
- **Area damage (2, melee limit 1–2):** Millwheel (around caster 6 m; only
  the main target and enemies carrying one of the Gladiator's debuffs; cap 3;
  35 s), Vaulting Strike (landing circle 3 m; only during Roar of the Stands;
  cap 3; 45 s).
- **Area crowd control (1, melee limit 0–1):** Broadside (cone knockback, cap
  3, Displacement diminishing returns).
- **Team zone:** none.

No spammable area damage: the filler and the weapon blows hit one target.

## Abilities

**Numbers:** the amounts below are the design intent, written as
percentages of the 30,000 reference pool. The source of every number in
play is [`assets/data/classes/gladiator.toml`](../../assets/data/classes/gladiator.toml)
(shared rules such as the global cooldown, diminishing returns and the
6 s out-of-combat wait in [`combat.toml`](../../assets/data/combat.toml)):
tune there, not here. The data matches this file as of 2026-12-13, with the
additions listed under Open questions; where they ever differ, the data is
what plays.

### Damage & Burst

### Sweeping Cut
- **Category:** Filler / Builder
- **Cast:** instant · **Cooldown:** 4.5 s · **GCD:** normal
- **Cost:** generates 15 Momentum
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** 6% Physical damage.
- **Dispel:** None (physical: a weapon blow, nothing lasts).
- **Use:** the bread-and-butter swing that fills the bar between spenders.
- **Icon brief:** a greatsword blade trailing a pale arc of sand, warm ochre
  on dark stone, motion-blurred and confident.

### Crowd-Pleaser
- **Category:** Core Spender / Hard-Hitter
- **Cast:** instant · **Cooldown:** 6 s · **GCD:** normal
- **Cost:** 40 Momentum
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** 14% Physical damage. If the target is stunned, 18% instead
  (Conditional: target stunned).
- **Dispel:** None (physical: a weapon blow, nothing lasts).
- **Use:** the main spender; save it for Skull Ringer to force a defensive.
- **Icon brief:** a two-handed overhead blow seen from below, blade
  silhouetted against a bright arena sky, gold highlights.

### Roar of the Stands
- **Category:** Major Burst Cooldown
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target (unlocks Vaulting Strike's landing damage)
- **Effects:** buff for 12 s: +20% damage done; Momentum gains doubled;
  Vaulting Strike deals area damage on landing while the buff lasts. Dust
  and sparks jumping off the floor, thrown petals and a crowd roar mark it.
- **Use:** the team's main attack window; open it after the enemy healer is
  controlled or a major defensive is spent.
- **Icon brief:** a raised greatsword above a roaring crowd of tiny
  silhouettes, gold and crimson banners, triumphant.

### Millwheel
- **Category:** Mini-Burst / Setup Cooldown (secondary: situational area
  damage)
- **Cast:** channel 3 s (can move at 70% speed) · **Cooldown:** 35 s · **GCD:** normal
- **Cost:** 30 Momentum
- **Range / target:** Self; needs the current enemy target within 6 m to start (the user's decision 2026-12-14, was 4 m)
- **Area:** around caster 6 m (the user's decision 2026-12-14, was 4 m); hits the current target plus up to 2 other
  enemies that carry one of the Gladiator's debuffs (Heel Cutter's slow,
  Serrated Draw or Champion's Challenge), nearest first; cap 3; not
  telegraphed, but the spin is plainly visible for its whole duration and
  the qualifying debuffs show on the enemies
- **Effects:** 4 pulses, one every 0.75 s, each dealing 3% Physical damage
  to each qualifying enemy within 6 m (12% per enemy in total). Unmarked
  enemies other than the current target are not hit. Interrupting or
  stunning the Gladiator ends the channel.
- **Dispel:** None (physical: weapon blows, nothing lasts).
- **Use:** pressure between Roar windows on the kill target; it reaches a
  second enemy only if the Gladiator set it up first, for example the
  challenged attacker drawn onto it by Champion's Challenge or a slowed
  melee near the healer.
- **Icon brief:** a top-down spinning greatsword leaving a ring of sand,
  bronze and dust grey, dizzying motion.

### Decapitate
- **Category:** Execute / Finisher (secondary: opener)
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** 30 Momentum
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** usable only when the target is above 80% or below 20%
  health. Above 80%: 16% Physical damage. Below 20%: about 17% Physical
  damage (5,000; the user's decision after the Nightblade measurement,
  2026-12-13; was 22%, 6,600).
- **Dispel:** None (physical: a weapon blow, nothing lasts).
- **Use:** the bookend: open a fight on a fresh target with Headlong,
  Sweeping Cut, Decapitate; finish a beaten one through healing.
- **Icon brief:** a greatsword edge level with a helmet's neckline, a
  thin red line, stark black and steel.

### Crowd Control & Disruption

### Pommel Crack
- **Category:** Interrupt / Spell Lock
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** off
- **Cost:** none
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** 2% Physical damage; interrupts the current cast and locks
  out that spell's school for 3 s.
- **Dispel:** None (physical: a weapon blow; the lockout is not an effect).
- **Use:** stop a big heal or a crowd-control cast; it is on a short
  cooldown, so press it often.
- **Icon brief:** a heavy round pommel striking a gauntleted wrist, sparks,
  iron grey with a white flash.

### Skull Ringer
- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** 20 Momentum
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** 3% Physical damage and a 4 s Stun.
- **Dispel:** None (a martial stun is never dispellable).
- **Use:** lock the kill target during Roar of the Stands so it cannot press
  defensives; follow with Crowd-Pleaser.
- **Icon brief:** a hilt cracking against a dented helm, concentric ringing
  lines, cold steel blue.

### Fistful of Sand
- **Category:** Instant / Micro-CC
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 5 m, Enemy
- **Area:** single target
- **Effects:** Incapacitate (blinded) for 3 s; any damage breaks it.
- **Dispel:** None (a martial blind is never dispellable).
- **Use:** peel an attacker off a teammate, or blind the healer before a
  Roar window. Millwheel can break it if the blinded enemy carries one of
  the Gladiator's debuffs, so blind an unmarked enemy.
- **Icon brief:** a gloved hand flinging a spray of golden sand towards the
  viewer, gritty and underhanded.

### Heel Cutter
- **Category:** Snare / Slow
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 10 Momentum
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** 3% Physical damage; 50% movement slow for 8 s.
- **Dispel:** None (a physical slow is never dispellable).
- **Use:** keep a kiting caster in reach; refresh it before it expires. A
  slowed second enemy also qualifies for Millwheel.
- **Icon brief:** a low greatsword swipe at an armoured heel, a smear of
  red in the sand, low camera angle.

### Broadside
- **Category:** Root / Knockback / Pull (area crowd control)
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 6 m, Cone 120° (the user's decision 2026-12-14, was 4 m)
- **Area:** cone 6 m/120°; up to 3 enemies (nearest to the caster first);
  not telegraphed (instant, readable from the caster's facing)
- **Effects:** knockback of 5 m directly away from the caster; no damage.
  Knockbacks share the Displacement diminishing returns kind: each enemy
  hit gets its own diminishing returns, so a second displacement within the
  window moves it 2.5 m and a third does not move it.
- **Dispel:** None (a physical knockback; nothing lasts).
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
- **Effects:** 6 s guard stance; the floor breaks in a half circle before the Gladiator and
  sparks fly off the blade on the guarded side: weapon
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
- **Effects:** heals 7% instantly and about 7% more over 8 s (heal over
  time; the user's decision 2026-12-14: every Gladiator self-heal 30% lower,
  was 10% and 10%; 262 a second, 2,096 in all).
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
- **Category:** Gap Closer / Escape (secondary: situational area damage)
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 6–18 m, Ground
- **Area:** ground circle 3 m at the landing point, only during Roar of the
  Stands; up to 3 enemies (nearest to the centre first); telegraphed by a
  landing marker shown during the 0.6 s flight (gold when it will deal
  damage)
- **Effects:** leaps to the chosen point over low obstacles. Outside Roar
  of the Stands it deals no damage. During Roar of the Stands, on landing,
  4% Physical damage to up to 3 enemies within 3 m.
- **Dispel:** None (physical landing damage; nothing lasts).
- **Use:** escape a melee or a zone at any time; during Roar, land on the
  enemy group around their healer to open the window. Enemies who read the
  gold marker can step out.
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
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** 4% Physical damage; debuff for 10 s: healing received
  reduced by 35%.
- **Dispel:** None (physical, and healing reduction is never dispellable).
- **Use:** keep it on the kill target before and during every burst
  window.
- **Icon brief:** the serrated back edge of a greatsword dragged across
  mail, ragged red line, dark crimson tone.

### Guardbreaker
- **Category:** Offensive Purge / Strip
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 20 Momentum
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** breaks every absorb shield on the target, whatever its
  dispel type (a shield break, not a dispel), and purges one Magic buff
  drawn at random from its purgeable buffs, then deals 6% Physical damage.
- **Dispel:** None (physical: a weapon blow, nothing lasts).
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
- **Effects:** debuff for 6 s, shown above the target as a greatsword hung
  point down: the target deals 30% less damage to everyone except the
  Gladiator. Each of its hits on the Gladiator grants 5 Momentum. The
  challenged enemy qualifies for Millwheel.
- **Dispel:** None (a martial debuff is never dispellable).
- **Use:** call out the enemy bursting a teammate: it must fight you or do
  much less damage.
- **Icon brief:** a greatsword pointed straight at the viewer, a thrown
  gauntlet on the sand, bold red and gold.

## Passives

### Two-Handed Arc
- **Category:** passive (weapon blows)
- **Area:** single target
- **Effects:** the Gladiator's weapon blows swing every 3 s for 3% Physical
  damage (the two-handed rate in TEMPLATE.md) and grant 8 Momentum. Slow,
  heavy blows on one target; no cleave.
- **Icon brief:** a greatsword's long arc passing through a single
  silhouette, muted bronze.

### Spectacle
- **Category:** passive (resource)
- **Area:** single target
- **Effects:** the crowd rewards a show: an interrupt that stops a cast
  (Pommel Crack), a Skull Ringer stun, a Fistful of Sand blind that lands,
  or a Broadside that moves at least one enemy grants 10 extra Momentum
  (once per use, not per enemy). Diminishing returns that make the control
  do nothing (immune) grant nothing.
- **Icon brief:** tiers of arena seats with raised arms, warm torchlight,
  a sense of noise.

## Gameplay loop

**Opener.** Headlong onto a fresh target (+20 Momentum), Sweeping Cut
(+15), then Decapitate while the target is still above 80%: 16% damage
before the enemy has spent anything. Serrated Draw follows so the healer's
answer is weaker.

**Grind.** Weapon blows, Sweeping Cut and incoming hits keep Momentum
flowing. Heel Cutter holds a kiter, Pommel Crack stops heals (and feeds
Spectacle), Guardbreaker strips a shield, and Crowd-Pleaser spends the
Momentum. Every 35 s Millwheel spikes the kill target; it reaches a second
enemy only if that enemy is slowed, challenged or under Serrated Draw.

**Burst window.** Fistful of Sand blinds the healer (+10 Momentum from
Spectacle), Roar of the Stands, and Vaulting Strike lands on the kill
target's group for the window's one area hit. Skull Ringer on the kill
target, Crowd-Pleaser into the stun, and Decapitate when the target drops
below 20%.

**Defensive trade.** Against a melee burst the Gladiator faces it with
Champion's Guard; against casters it uses Grit and Victor's Draught, with
Broadside or Champion's Challenge to save a teammate.

**Reset.** If pushed away, Momentum decays after 6 s. Unchained or Vaulting
Strike gets the Gladiator back in before it bleeds out; otherwise it starts
the next push from Headlong again.

## Strengths, weaknesses and counterplay

**Strong against:** shield and absorb healers (Guardbreaker); other melee
(Champion's Guard parries them from the front, Broadside swats them away,
Champion's Challenge punishes their burst); casters who rely on long casts
(Pommel Crack on a short cooldown); fights that drag on near a low health
target (Decapitate executes).

**Weak against:** sustained kiting with roots and slows after Unchained is
spent; casters who fight from range behind blockers; teams that swap
targets often, because its pressure is single target and its area damage
needs debuffs or Roar; teams that keep their kill target in the 20–80% band
and never give Decapitate a window.

**How to read and answer it:**
- The Momentum bar is visible to opponents; at 40 or more a Crowd-Pleaser
  is ready.
- Roar of the Stands shows a gold dust aura and a crowd roar: spend a
  defensive or break line of sight for 12 s, and spread out, because
  Vaulting Strike now lands with damage.
- Champion's Guard shows the blade held crosswise: attack from behind, use
  spells, or simply wait 6 s.
- Millwheel is a visible spin: only the Gladiator's target and enemies
  showing its slow, Serrated Draw or challenge marker are hit, so marked
  enemies step out of its 6 m radius.
- Vaulting Strike shows its landing marker during the flight, gold when it
  will deal damage.
- Broadside is a 6 m cone from the front and moves at most three enemies:
  stay out of the Gladiator's facing near ledges and blockers.
- Healers can top a target above 20% to close the execute window; a
  fresh target can take a small hit before the opener to close the 80%
  window.

## New mechanics

- **Area resolution:** cone with a 3-enemy cap (Broadside); around caster
  with a per-enemy filter "carries one of the caster's listed debuffs" plus
  the current target and a 3-enemy cap (Millwheel); ground circle at a
  landing point gated by a caster aura, 3-enemy cap (Vaulting Strike);
  nearest-first choice.
- **Momentum generation rules:** gain on weapon blows dealt, on being hit by
  weapon blows and melee abilities, on parries, and on control that lands
  (Spectacle); a decay of 10 per second after 6 s out of combat.
- **Two-sided health condition with per-branch values:** above 80% OR below
  20%, with different damage on each branch (Decapitate).
- **Per-class weapon blows:** swing interval, damage and resource gain set
  by the class (Two-Handed Arc).
- **Channel while moving** with periodic area pulses that follow the caster
  (Millwheel), and a start condition on the current target's distance.
- **Aura that modifies other abilities:** turns on Vaulting Strike's
  landing damage and multiplies resource gains (Roar of the Stands).
- **Charge to a target** along the ground (Headlong) and **leap to a ground
  point** with a visible landing marker that changes colour when it will
  deal damage (Vaulting Strike).
- **Knockback** away from the caster with the shared Displacement
  diminishing returns kind (Broadside).
- **Frontal parry:** facing check that negates melee damage from the front
  (Champion's Guard).
- **Absorb shields and breaking every one whatever its dispel type, plus
  purging one random buff** (Guardbreaker).
- **Healing reduction** debuff (Serrated Draw).
- **Target-conditional damage modifier:** less damage to everyone except
  the caster of the debuff (Champion's Challenge).
- **Event triggers (procs):** Momentum on each hit taken under Grit or under
  Champion's Challenge, on each parry, and on a successful interrupt, stun,
  blind or knockback (Spectacle).
- **Universal CC break** (Break Free) and **root/slow removal with
  immunity** (Unchained).
- **Martial spell school** for interrupt lockouts and silence rules.

## Open questions

- ~~Should Silence stop Martial abilities?~~ Decided 2026-12-12: no.
  Silence allows weapon blows and Martial abilities.
- ~~What does the attack input do for a class without a basic spell?~~
  Decided 2026-12-13: for a class with a weapon, the attack input starts
  its auto attack; casters keep a per-class basic spell. Built in step b
  ([ADR 0125](../decisions/0125-attack-input-per-class.md)): the
  Gladiator's `attack = { weapon = true }` engages its target with the
  greatsword. Playable since step c (2026-12-13), when its bots learned the
  kit from a priority list in data
  ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md),
  `assets/data/bots/gladiator.toml`). Balance information from the bot
  proof (seeds 1 to 4, 2026-12-13), not judged: its bots lost every 1v1
  (16 of 16, about 13 s) and every 2v2 (16 of 16, about 15 s) against the
  test class's bots, whose shared four-spell kit is not a roster kit; 1v1
  mirrors end in mutual draws.
- ~~How do Guardbreaker's shield break and purge work?~~ Decided
  2026-12-13: it breaks every absorb shield whatever its dispel type (a
  shield break, not a dispel) and purges one Magic buff drawn at random.
- ~~How many enemies does Broadside move?~~ Decided 2026-12-13: at most 3.
- ~~Balance against the test class (its bots lost every match to the test
  class's Pulse)?~~ Decided by the user after the Nightblade measurement
  (2026-12-13): the shared Pulse 7,500 to 1,500, and Decapitate's execute
  6,600 to 5,000. Re-measured with `cargo run -p arena-headless --
  balance` ([BALANCE.md](../BALANCE.md)), seeds 1 to 4, not judged: the
  Gladiator now wins every 1v1 and 2v2 against the test class (was none)
  and 11 of 16 in each format against the Nightblade (was all); 1v1
  mirrors still end in mutual draws. So the proof still sees Vaulting
  Strike in 1v1, its bot rule also closes a 6–8 m gap Headlong cannot
  (proposed, `assets/data/bots/gladiator.toml`).
- ~~Does Vaulting Strike build Momentum like Headlong?~~ Decided
  2026-12-13: no; only Headlong does.
- ~~What do classes without a weapon hold, and which clip comes first?~~
  Decided 2026-12-13: they hold nothing; the two-handed swing is the first
  clip to make ([ADR 0127](../decisions/0127-class-weapons-swings-tints-and-clips.md)).

Found while building (2026-12-13), open for the user:

- **Health pool:** 33,000, 10% above the 30,000 reference, proposed in
  step a because the Gladiator stands and trades blows in melee with no
  full immunity (Champion's Guard turns only melee from the front).
- **Bot thresholds:** every threshold in `assets/data/bots/gladiator.toml`
  (when to interrupt, how much Momentum to bank before Roar of the Stands,
  to keep debuffs up and to spend, the health at which each defensive is
  pressed) is proposed ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md)).
- **Engaging while controlled:** a stunned or controlled Gladiator may
  still switch its weapon's target with the attack input; the swings wait
  for the control to end (proposed default,
  [ADR 0125](../decisions/0125-attack-input-per-class.md)).
- **Numbers the kit does not give**, proposed in the data: Headlong's pace
  (30 m/s) and where it stops (1.5 m short of the target), and Broadside's
  0.3 s flight.
- **Missing clips:** strikes and swings play the unarmed Attack (a punch)
  at 1.3× and shouts and stances the Cast gesture until clips exist: a
  two-handed swing (first), an overhead chop, a spin for Millwheel, a leap
  with height for Vaulting Strike, a charge for Headlong, a roar, a guard
  pose and a drink ([ADR 0127](../decisions/0127-class-weapons-swings-tints-and-clips.md)).
  The looks' numbers and tints are proposed there too.
- **Vaulting Strike's marker and height:** the kit's landing marker "gold
  when it will deal damage" is not built: the landing glyph of its look is
  gold on every leap, empowered or not. A leap also has no height in the
  rules: it follows the ground path and walls stop it (there are no low
  obstacles to clear yet, [ADR 0106](../decisions/0106-movement.md)), and
  it plays the run clip with no arc.
- **Icons:** all 22 are painted; the open points are for review
  ([ui-review/class-gladiator.md](../ui-review/class-gladiator.md)): Two-Handed Arc and Sweeping Cut look
  alike at 40 px, the greatsword is painted short in most icons, and
  Vaulting Strike, Champion's Challenge and the emblem share an upright
  planted sword.
- ~~**Passive text:** Spectacle has no tooltip.~~ Done 2026-12-25: the
  guide says what it does (ADR 0121 as amended). Two-Handed Arc is the
  attack slot's icon.
- **Guide numbers are typed:** the guide has no placeholders, so retuning
  Momentum, Decapitate's windows or Crowd-Pleaser's cost means editing the
  guide too; a test (`the_gladiator_guide_matches_its_data`) fails until
  it is.

Design questions from the proposal, for playtests:

- Is the 80% opener window too strong at the start of every round, when every
  target is above 80%? A fixed opener of Headlong, Sweeping Cut and
  Decapitate deals about 22% damage in two seconds.
- Is Millwheel's debuff filter readable enough for opponents, and is
  marking a second enemy worth the GCD and Momentum, or will players only
  ever spin on the kill target?
- Is Vaulting Strike's Roar-only landing damage worth its complexity, or
  should the Gladiator keep a single area damage ability (Millwheel)?
- Does Spectacle feed too much Momentum during a control chain? Compare 10
  per landed control against 5 in playtests.
- Does Momentum from being hit make the Gladiator too forgiving to focus?
  Compare 3 per hit against 0 in playtests.
- Champion's Guard parries only melee: is the Gladiator too weak into a
  double-caster team without a stronger spell defensive?
- Is 20 actives too many for a melee class? Serrated Draw could fold into
  Crowd-Pleaser if the button count feels heavy.
