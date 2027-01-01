# Sunwarden

**Role:** Melee · **Status:** Redesigned 2026-12-31 from the list the user
approved ([ADR 0231](../decisions/0231-nine-classes-nine-ways-to-fight.md)):
14 spells, was 22. Built as rules; looks, sounds and icons of the new spells
are borrowed for now (see [Status](#status)).
**Resource:** Heat, 0–100, starts each round at 0. Every blow that lands adds
some, and it drops when the Sunwarden stops hitting. Every 10 Heat is 2% more
damage. Above 80 the Sunwarden burns for 1% of its health every 2 seconds.
**Auto attacks:** two-handed forge hammer: every 3 s for 900 Physical damage
and 4 Heat.
**Range:** melee reach with the hammer (3 m, combat.toml's
`melee_reach_mm`), 5 m for Chainsweep, 10 m for Long Shadow, 20 m for Thrown
Hammer and the help for allies.
**Damage categories / schools:** Radiant and Physical; schools **Radiant**
(spells) and **Weapon** (weapon blows, which a disarm stops).

## Status

- **Data:** [`assets/data/classes/sunwarden.toml`](../../assets/data/classes/sunwarden.toml)
  holds every number. What the list left open and was chosen for it is named
  at the top of that file.
- **Tests:** `crates/arena-sim/src/arena/sunwarden_tests.rs` (every spell's
  number, each thing the player weighs, and what could be abused), and
  `sunwarden_balance_tests.rs` beside it (60 s of full play against play with
  few buttons and while kited).
- **Scenario and bots:** `crates/arena-headless/src/sunwarden.rs` and
  [`assets/data/bots/sunwarden.toml`](../../assets/data/bots/sunwarden.toml).
- **Borrowed art:** Unshackle has Kindled Stride's look, sound and icon; Sun
  Tithe its passive's; Long Shadow Hobbling Chain's; Thrown Hammer Scour's look
  and Kiln Flash's icon. New art is wanted for Thrown Hammer and Long Shadow.
- **Gone** (looks, sounds and icons kept in the repository): Chain Haul,
  Chainvault, Rescue Chain, Chainbite, Hobbling Chain, Shackle Wrap, Kiln
  Flash, Scour, Tempered Hide, Ember Mend and Hearthring; the passive Witness
  and Zeal.

## Looks

Iron, slag, chain and buried sunlight: heat that cools from white to black,
smoke and links. No cross, no clean beam, no sweep along the hammer.

| File | Looks |
|---|---|
| `hammer.toml` | Anvil Blow, Searbrand, Crucible Blow, Sundown |
| `slag.toml` | Anvilfall, Slagburn |
| `chain.toml` | Chainsweep and Hobbling Chain (Long Shadow's for now); the looks of the chain spells that are gone |
| `arts.toml` | the other abilities, the passives and the swings |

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
furnace and that a fighter is metal to be tempered in it. They carry a forge
hammer that runs hot and a heat-blackened chain.

Every blow makes the hammer hotter, and the hotter it is the harder it hits.
Too hot, and it burns the one who holds it. Heat is also what protects the
team: venting it shields an ally, frees them or stuns an enemy. So the
Sunwarden lives near the edge at 80 and decides, again and again, whether the
next Heat goes into the enemy or to a friend.

It has no leap, no pull and no interrupt. It walks up and stays, and a chased
enemy is slowed only while it runs. **Signature mechanic: the brand.**
Searbrand leaves one, and the next blow sets it off; which blow decides what
happens.

## Kit summary

| Kind | Abilities |
|---|---|
| Blows that build Heat (4) | Anvil Blow, Chainsweep, Crucible Blow, Thrown Hammer |
| Radiant strikes (3) | Searbrand, Slagburn, Sundown |
| Control (2) | Anvilfall, Long Shadow |
| For the team or oneself (3) | Sun Tithe, Unshackle, Burn Clean |
| Cooldowns (2) | Slagskin, Molten Vigil |

14 class abilities and the shared Break Free; three passives (Heat, Tempering,
White Heat). Area damage: Chainsweep only, up to three enemies in front.

## Abilities

Amounts are written against the 30,000 reference pool. The data is what plays:
tune there, not here.

### Anvil Blow
- **Category:** Filler / Builder
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** adds 6 Heat
- **Range / target:** melee reach, Enemy
- **Effects:** 1,000 Physical damage, or 2,200 on the brand.
- **Dispel:** None (a weapon blow).
- **Use:** the blow between the others; sets the brand off when nothing better is ready.
- **Icon brief:** a squat forge hammer striking an anvil-shaped shower of orange sparks.

### Chainsweep
- **Category:** Builder / Area
- **Cast:** instant · **Cooldown:** 8 s · **GCD:** normal
- **Cost:** adds 10 Heat, once a cast
- **Range / target:** 5 m, Enemy, in front
- **Effects:** 1,900 Physical damage to up to three enemies in the half circle in front, or 3,400 to each of them when the one aimed at has the brand.
- **Dispel:** None (a weapon blow).
- **Use:** the blow for a group.
- **Icon brief:** a blackened chain whipping low across the ground.

### Crucible Blow
- **Category:** Burst Setup
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** normal
- **Cost:** adds 15 Heat
- **Range / target:** melee reach, Enemy
- **Effects:** 3,000 Physical damage, or 4,500 on the brand; for 5 s the enemy takes 10% more damage from everyone (not from this blow).
- **Dispel:** Magic for the debuff (the user's decision 2026-12-13).
- **Use:** the team's big moment.
- **Icon brief:** a cracked stone crucible split by a hammer, molten metal spilling out.

### Searbrand
- **Category:** Hard-Hitter / Setup
- **Cast:** instant · **Cooldown:** 8 s · **GCD:** normal
- **Cost:** needs more than 60 Heat, spends none
- **Range / target:** melee reach, Enemy
- **Effects:** 2,800 Radiant damage and the brand for 6 s: the next blow that lands sets it off. A parried blow and the hammer's own swings leave it.
- **Dispel:** Magic for the brand.
- **Use:** brand, then choose the blow that fits.
- **Icon brief:** a hammer face pressed into dark metal, leaving a white-hot sun-shaped brand.

### Slagburn
- **Category:** Damage over Time / Healing Reduction
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** none; adds 1 Heat a pulse
- **Range / target:** melee reach, Enemy
- **Effects:** 300 Radiant damage a second for 12 s (3,600) and 30% less healing received. Renewed in its last 3 s it keeps the time left and gives White Heat.
- **Dispel:** Magic; one dispel takes the burn and the healing reduction together.
- **Use:** always up, renewed late.
- **Icon brief:** a smouldering black crust spreading over skin.

### Thrown Hammer
- **Category:** Ranged Builder
- **Cast:** instant · **Cooldown:** 6 s · **GCD:** normal
- **Cost:** adds 6 Heat
- **Range / target:** 20 m, Enemy
- **Effects:** 1,200 Physical damage, or 3,600 on the brand.
- **Dispel:** None (a weapon blow).
- **Use:** the blow for someone running.
- **Icon brief:** (wanted) a spinning forge hammer trailing embers; Kiln Flash's until then.

### Sundown
- **Category:** Vent / Finisher
- **Cast:** instant · **Cooldown:** 8 s · **GCD:** normal
- **Cost:** vents 30 Heat
- **Range / target:** melee reach, Enemy
- **Effects:** 2,400 Radiant damage, or 5,400 below 30% health.
- **Dispel:** None (nothing lasts).
- **Use:** the everyday way to spend Heat above 80, and the finish; or keep
  the Heat for Sun Tithe.
- **Icon brief:** a hammer silhouette against a sun half sunk below a dark horizon.

### Long Shadow
- **Category:** Snare
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 10 m, Enemy
- **Effects:** 40% slower for 12 s, only while moving away from the Sunwarden.
- **Dispel:** Magic.
- **Use:** so a kiting enemy cannot simply run.
- **Icon brief:** (wanted) a long black shadow nailed to fleeing heels; Hobbling Chain's until then.

### Sun Tithe
- **Category:** Ally Shield
- **Cast:** instant · **Cooldown:** 10 s · **GCD:** normal
- **Cost:** vents 40 Heat
- **Range / target:** 20 m, Friendly (includes self)
- **Effects:** absorbs 4,500 damage for 8 s, or 6,750 from above 80 Heat. One shield a Sunwarden: a new one takes the place of the last.
- **Dispel:** Magic.
- **Use:** protect instead of finishing.
- **Icon brief:** a small sun disc above an open hand, thin gold threads.

### Unshackle
- **Category:** Ally Freedom
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** off
- **Cost:** vents 30 Heat
- **Range / target:** 20 m, Friendly (includes self)
- **Effects:** removes roots and slows and blocks new ones for 5 s; from above 80 Heat, 30% faster too.
- **Dispel:** Magic.
- **Use:** keep the healer, or oneself, moving.
- **Icon brief:** a boot leaving burning footprints on dark stone.

### Anvilfall
- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** vents all Heat, at least 50
- **Range / target:** melee reach, Enemy
- **Effects:** stuns for 6 s.
- **Dispel:** None (a weapon blow's stun).
- **Use:** long and rare; costs everything held.
- **Icon brief:** a hammer coming straight down like a falling anvil.

### Burn Clean
- **Category:** Defensive Cleanse
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 20 m, Friendly (includes self)
- **Effects:** removes one damage over time effect, a bleed too, at random.
- **Dispel:** None (nothing lasts).
- **Use:** off with the enemy's most dangerous one.
- **Icon brief:** green rot curling away in a clean white flame.

### Slagskin
- **Category:** Major Defensive
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none; adds 3 Heat for each enemy hit
- **Range / target:** Self
- **Effects:** 25% less damage taken for 8 s.
- **Dispel:** Magic.
- **Use:** when they turn on the Sunwarden.
- **Icon brief:** a face and shoulders crusted in dark slag, glowing red seams.

### Molten Vigil
- **Category:** Major Burst Cooldown
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Effects:** for 12 s Heat of 80 or more cannot fall below 80, and the Sunwarden does not burn.
- **Dispel:** Magic.
- **Use:** shield and free the team without losing damage.
- **Icon brief:** a hammer held upright, its head dripping molten gold.

### Break Free (shared)
- **Category:** Universal CC Break
- **Effects:** the common ability every class has; set by the shared kit.

## Passives

### Heat
- **Category:** passive (resource)
- **Effects:** every 10 Heat is 2% more damage. Above 80 the Sunwarden burns
  for 1% of its health every 2 seconds. The burn never takes the last point of
  health, and no bonus of its own raises it.

### Tempering
- **Category:** passive (counter for the match)
- **Effects:** each time Heat is spent from above 80 (Sundown, Sun Tithe,
  Unshackle, Anvilfall), blows and shields grow 5% stronger, up to five
  times. A spell that
  White Heat makes free vents nothing. Reaching 100 Heat takes two levels.

### White Heat
- **Category:** passive (proc)
- **Effects:** each pulse of Slagburn has a 10% chance, a teammate within 20 m
  falling below 35% health gives it at most once every 20 s, and renewing
  Slagburn late gives it for certain. For 8 s one of three: a Searbrand with no
  cooldown and no need of Heat, a free Sun Tithe or a free Unshackle.

## Gameplay loop

**In reach.** Slagburn, then Crucible Blow, Chainsweep and Anvil Blow until
Heat is above 60. Searbrand, then the blow that fits. Renew Slagburn in its
last 3 s. Near 80 go over on purpose, vent at once, and Tempering grows.

**Kited.** Long Shadow so they cannot simply run, Unshackle so they cannot
slow, and a branded Thrown Hammer while closing in.

**The big moment.** Molten Vigil at 80 or more: twelve seconds in which Sun
Tithe, Unshackle and even Anvilfall leave Heat at 80.

## Strengths, weaknesses and counterplay

**Strengths.** Steady damage and healing reduction on one enemy, and a team
that is shielded and freed without the Sunwarden leaving the fight.
**Weaknesses.** No leap, pull or interrupt; protection is paid with damage;
Heat is lost while kited or stunned.

**Counterplay.** Dispel the brand before the next blow. Turn and fight under
Long Shadow. Purge Molten Vigil and Sun Tithe. Hit it when it is hot: it burns
already, and venting to live costs it damage.

## Open questions

- The looks, sounds and icons of Thrown Hammer and Long Shadow.
- In Molten Vigil a vent still tempers, and 100 Heat still cracks Tempering.
  Both follow the list's words; watch whether the first is too easy.
- A weaker Sun Tithe takes the place of a stronger one.
