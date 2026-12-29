# Nightblade

**Role:** Melee · **Status:** Built and playable, 2026-12-13 (Phase 3,
steps a–g; see [Status](#status)); proposed 2026-12-12 (revised: area limits)
**Resource:** Energy and Dread.
- **Energy** (0–100) regenerates 17 per second (the user's decision
  2026-12-14, was 14; 14 by the decision after the Nightblade measurement,
  2026-12-13, was 10) at all times, and every finisher gives back 1 Energy
  per 4 Dread it spends, rounded down (40 → 10, 100 → 25), up to full (the
  user's decision 2026-12-14); it never
  decays. Builders, crowd control and utility cost Energy. It is the class's
  pace limiter: a Nightblade can spend faster than it regenerates, so it
  pools Energy before an opener or a burst window.
- **Dread** (0–100) starts at 0 each round. Builders, ambushes and
  area hits generate it (Twinfang Cut +20, Twilight Reel +10 per enemy hit
  up to 30, Crescent Toss +10, Nightburst +10 per enemy hit up to 30, ambush
  and rear-strike bonuses from From the Dark). The **builders** are
  Twinfang Cut and Crescent Toss; Twilight Reel and Nightburst are the
  **area hits**; the **finishers** are Quiet Severance, Hollow Rend,
  Hiltfall and Feast of Fear. Finishers need at least 40 Dread and consume
  all of it; their effect scales with the amount spent. After 6 s without
  dealing damage, Dread decays by 10 per second.

**Auto attacks:** paired one-handed blades: every 1 s for 1% Physical
damage, alternating hands, +4 Energy per swing (passive Paired Blades).
**Range:** melee reach, 3 m (`range_mm = "melee"`, combat.toml's `melee_reach_mm`; 3 m since the user's decision 2026-12-21, was 5 m); thrown blades to 20 m; teleport to 25 m.
**Damage categories / schools:** Physical and Shadow damage. Two lockout
schools: **Blade** (weapon techniques; Disarm stops them, Silence does not)
and **Umbral** (shadow techniques; Silence stops them, Disarm does not).
Every Blade ability is a weapon blow (the user's decision 2026-12-13): a
disarm stops Moonrun and Crossed Blades too, and a frontal parry blocks
Crescent Toss; but no parry blocks an ambush (From the Dark, the user's
decision 2026-12-14).

Balance (the user's decisions 2026-12-14): every Nightblade ability's
damage is 10% higher (direct and over time; Hollow Rend's 12 a Dread point
a pulse rounds to 13, +8.3%; Paired Blades' swings are a passive, not an
ability, and unchanged), Energy regenerates 17 a second, and ambushes
cannot be parried.

## Status

Built in Phase 3 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)
after the Gladiator pilot (2026-12-13). What is implemented:

- **Data** (step a): [`assets/data/classes/nightblade.toml`](../../assets/data/classes/nightblade.toml)
  holds all 22 class abilities, the passive From the Dark, Paired Blades as
  its weapon attack and its health pool (30,000, the user's decision
  after the Nightblade measurement; step a proposed 27,000); the shared
  Break Free closes the kit.
- **Rules and tests** (step b): 35 behaviour tests cover every ability, and
  `cargo run -p arena-headless` plays a scripted Nightblade scenario.
- **Bots and playability** (step c): bots play the kit from
  [`assets/data/bots/nightblade.toml`](../../assets/data/bots/nightblade.toml)
  ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md)); a seed-swept
  proof sees every ability used. The class is **playable**.
- **Icons** (step d): 25 of 25 painted, none pending: the 22 abilities, the
  weapon attack (Paired Blades), the passive From the Dark and the class
  emblem, which the class picker and the guide header now show. The user
  made them in the Gemini web app from prompts written to the style brief
  ([assets/provenance/icons-nightblade.md](../../assets/provenance/icons-nightblade.md), Nightblade icons). Pending
  human review.
- **Looks and clips** (step e): every ability and the weapon swings draw a
  look of their own in
  [`assets/data/visuals/nightblade/`](../../assets/data/visuals/nightblade/) (the
  Nightblade group: 24 `[fx.*]` looks of the second generation, redone
  2026-12-18,
  [ADR 0132](../decisions/0132-cinematic-spell-vfx.md)); how they are meant
  to read is in [How it looks](#how-it-looks).
  It holds a pair of curved daggers, the Moonlit Voidblade, one in each
  hand (2026-12-18). Its weapon swings play a dagger slash of their own
  ([ADR 0139](../decisions/0139-weapon-swings-from-captured-moves.md)), and
  while they are drawn its fingers close on the grips
  ([ADR 0140](../decisions/0140-hands-that-hold-the-weapon.md)).
  Strikes and throws play the shared Attack clip and the
  shadow techniques the Cast clip
  ([ADR 0127](../decisions/0127-class-weapons-swings-tints-and-clips.md));
  clips of its own were made and rejected by the user
  ([ADR 0138](../decisions/0138-a-stance-and-strikes-for-drawn-weapons.md)).
  The female stands in three stances of its own, daggers away, drawn and
  ready, draws and sheathes them, and has a face that looks about and blinks
  ([ADR 0143](../decisions/0143-the-accepted-stances-and-a-face-that-moves.md),
  2026-12-19); the male still stands as before. Her slash comes down from
  overhead, its blade drags a dark wake, and a hit stops both bodies for a
  moment ([ADR 0144](../decisions/0144-a-slash-with-weight.md), 2026-12-20).
  While blow follows blow, her left hand cuts in turn, from the side
  ([ADR 0145](../decisions/0145-both-hands-and-a-shoulder-that-holds.md)).
  Pending human review.
- **Shadows** (2026-12-18): in the Veil its own body, gear and daggers are
  drawn dark and see-through
  ([ADR 0112](../decisions/0112-stealth.md), amended), and Umbral Double's
  shade is its owner's own body as a near-black shadow, which strikes as
  its owner's blows are repeated
  ([ADR 0111](../decisions/0111-companion-relays-and-mirror.md), amended).
  Pending human review.
- **Sounds** (2026-12-18): 28 sounds for its 22 abilities, one or two each
  ([ADR 0135](../decisions/0135-game-audio.md)): dark breath, air and soft
  hums, no metal. They were chosen by measurement and no one has heard
  them; pending human review. A landed weapon swing is a realistic stab, the
  user's pick (2026-12-18).
- **Tooltips and guide** (step f): every ability's tooltip is a template
  filled from the data, its numbers included (twelve placeholders added for
  the Veil, the shade, Shade Pact's share, Shadeslip's offset, Moonless
  Hour's regeneration and Pall of Night's zone,
  [ADR 0121](../decisions/0121-tooltips-from-data.md)'s amendment); a page
  test snapshots every filled tooltip
  (`tests/domain/nightblade-tooltips.test.ts`). The in-game guide
  ([ADR 0124](../decisions/0124-class-guide.md)) was checked against the
  data (`checked = true`): its Resource line now lists every Dread and
  Energy gain, and `the_nightblade_guide_matches_its_data` fails when a
  retune leaves a typed number stale. Pending human review.

Not built: its own clips, the shade rising behind its target (it rises beside it), and Pall of
Night's circle hidden while its caster is Veiled.

## Identity

The Nightblade is a shadow skirmisher who fights with a pair of short curved
blades and the dark itself. It wraps itself in the Veil, picks the moment and
the angle of its attack, and turns fear into a resource: every cut and every
ambush builds Dread, which it cashes in for a deep wound, a long stun, a
burning shadow wound or a heal. It is not the heavy hitter in a straight
brawl; that is the Gladiator's job. It wins by choosing when the fight starts.

In play the Nightblade opens from the Veil with crowd control on one enemy and
a burst on another, darts in and out with a teleport, and leaves when the
trade turns against it. It is best at opening kills, locking a healer out of
the fight and peeling with a short area fear and a thrown root. Its clear
weakness is sustained pressure once its Veil, teleport and defensives are
spent: it has little armour, a modest self-heal paid for with Dread, and it
bleeds damage if an opponent keeps damage-over-time effects on it so it
cannot reset. It hits one target at a time; its only area damage is a spin
that reaches enemies standing next to its target.

**Signature mechanic: the Veil.** No other class can become unseen. A
Veiled Nightblade cannot be targeted, starts the fight on its own terms, and
can drop out of an in-progress fight to reset. Combined with Dread, which
rewards attacks from Veil and from behind, it gives the class a rhythm no
other kit has: hide, strike, vanish, strike again.

## How it looks

Two matters, and nothing borrowed from another class (no glass, no panes, no
seams in the air: those are the Riftcaller's):

- **Steel** (Blade): thin, cold strands, `night-12` to white, that sweep with
  the hand and are gone in a fifth of a second. Never a solid crescent.
  The thrown and standing blades, the slab and the moon are solid things in
  the world, with a place and a direction ([ADR 0221](../decisions/0221-effects-stand-in-the-world.md)).
- **Ink** (Umbral): black, torn, dragged upward like wet paper, its edge lit
  `arcane-4` so it shows on the dark floor and the pale one alike. It covers
  what is behind it (`blend = "alpha"`); it never glows. It is a body of soft, near-black
  billows, black in the middle and violet at the torn edges, thrown outward
  fast before they slow and hang; a few wide, curved
  tongues of uneven height climb out of it. Never a row of thin strokes: from
  close by they read as grass or hair.

An ember seam is kept for the two killing blows, Quiet Severance and Dusk
Verdict, and only they cast light. What is pressed all the time is small and
over at once; what holds someone reads for as long as it holds. Control sits
where it acts: a stun over the head, a fear at the back, a root at the feet,
a silence at the throat, a blinding over the eyes. The left hand's swing is
the right's in a mirror.

Since 2026-12-25 an ability shows what it does to the one struck, in matter
modelled for it ([planning/ABILITY-EFFECTS.md](../../planning/ABILITY-EFFECTS.md)),
and draws no swipe: the blade leaves only its weapon's faint trace. A lasting
look starts when the blade or the flight is seen to land, and ends with the
aura. Pending the user's look.

| Ability | Reads as | Matter |
|---|---|---|
| Weapon swings | a faint short trace behind the blade | the weapon's own colours |
| Twinfang Cut | two punctures, one after the other, and what they let out drawn back to the caster | ink |
| Quiet Severance | one bright line across the body, a beat, then it opens and bleeds down | steel, blood |
| Hollow Rend | torn out of the chest toward the caster; a black hole that runs down the leg into a pool while it lasts, and stands for the Gloomscar it leaves | ink |
| Moonless Hour | a black ball with a torn, lit rim over the head, round from every side | ink, steel |
| Umbral Double | the ink leaves the body and stands up beside the foe | ink |
| Twilight Reel | the shadows on the floor wrenched once round, out to its reach; the feet of each one struck pulled with them | ink |
| Dusk Verdict | a slab of black iron falls on the one judged and stands in a floor broken red | iron, blood, ink |
| Severed Word | a ring of signs round the mouth, cut in two; the halves and their bits fall | pale signs, steel, ink |
| Hiltfall | a knock to the skull, the floor breaks, and stones hang still round the head until the stun ends, its bearer still too; then they fall | stone |
| Shroud the Eyes | torn cloth wound over the eyes | ink |
| Nightburst | a wave of ink out along the floor, its crest torn, dark at the back of the feared | ink |
| Crescent Toss | a thin blade out and back on a strand; the shadow dragged at the heels while the slow lasts | steel, ink |
| Pinned Shadows | a dark stake, and the shadow gripping the feet | ink |
| Become the Dark | the body sinks into a cloud of ink that climbs round it | ink |
| Crossed Blades | two dark blades crossed before the chest and two behind the back for as long as it guards | steel |
| Feast of Fear | dark drawn in from all round, sinking into the chest | ink |
| Shadeslip | ink left standing, ink where it lands | ink |
| Draw the Veil | the dark closes from all sides, then almost nothing | ink |
| Moonrun | what held the feet left broken on the floor, dark dragged from the heels | ink |
| Gloomscar | a black seam stitched slantwise over the chest; what would heal it goes out there | ink |
| Shade Pact | the shadow leaves one and stands round the other | ink |
| Pall of Night | a low bank of rolling night round its circle | ink |

## Kit summary

| Category | Subcategory | Count (range) | Abilities |
|---|---|---|---|
| Damage & Burst (7, range 5–8) | Filler / Builder | 1 (1–2) | Twinfang Cut |
| | Core Spender / Hard-Hitter | 2 (1–2) | Quiet Severance, Hollow Rend |
| | Major Burst Cooldown | 1 (1–2) | Moonless Hour |
| | Mini-Burst / Setup | 2 (1–2) | Umbral Double, Twilight Reel |
| | Execute / Finisher | 1 (0–1) | Dusk Verdict |
| Crowd Control & Disruption (6, range 5–9) | Interrupt | 1 (1) | Severed Word |
| | Hard Stun | 1 (1) | Hiltfall |
| | Spammable / Long CC | 1 (0–1) | Shroud the Eyes |
| | Instant / Micro-CC | 1 (1–2) | Nightburst |
| | Snare / Slow | 1 (1) | Crescent Toss |
| | Root / Knockback / Pull | 1 (1–2) | Pinned Shadows |
| Defensives & Anti-CC (4, range 3–6) | Universal CC Break | 1 (1) | Break Free (shared) |
| | Major Defensive / Immunity | 1 (1–2) | Become the Dark |
| | Minor Defensive / Wall | 1 (1–2) | Crossed Blades |
| | Self-Sustain | 1 (1) | Feast of Fear |
| Mobility & Positioning (3, range 2–4) | Gap Closer / Escape | 2 (1–2) | Shadeslip, Draw the Veil |
| | Sprint / Snare Immunity | 1 (1) | Moonrun |
| Buffs, Debuffs & Team Utility (3, range 3–6) | Healing Reduction | 1 (0–1) | Gloomscar |
| | Offensive Purge | 0 (0–1) | none |
| | Defensive Cleanse | 0 (0–2) | none |
| | Teammate Peel / External | 2 (1–2) | Shade Pact, Pall of Night |

**Totals:** 23 actives (22 class abilities plus the shared CC break),
2 passives (From the Dark, Paired Blades). **Area abilities (3):**
- **Area damage (1):** Twilight Reel (around the main target 3 m, at most
  3 enemies, 30 s cooldown, only with a main target in melee reach).
- **Area crowd control (1):** Nightburst (fear around caster 5 m, at most
  3 enemies, 60 s cooldown).
- **Team zone (1):** Pall of Night (ground circle 6 m, allies take less
  damage; no effect on enemies, so not crowd control).

## Abilities

**Numbers:** the amounts below are the design intent, written as
percentages of the 30,000 reference pool. The source of every number in
play is [`assets/data/classes/nightblade.toml`](../../assets/data/classes/nightblade.toml)
(the bots' thresholds in [`assets/data/bots/nightblade.toml`](../../assets/data/bots/nightblade.toml);
shared rules such as the global cooldown, diminishing returns, control
breaks and the stealth rules in [`combat.toml`](../../assets/data/combat.toml)):
tune there, not here. The data matches this file as of 2026-12-13, with the
differences listed under Open questions; where they ever differ, the data
is what plays.

### Damage & Burst

### Twinfang Cut
- **Category:** Filler / Builder
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 30 Energy; generates 20 Dread
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** two quick cuts dealing 5.5% Physical damage in total (the user's decision 2026-12-14: every Nightblade ability's damage +10%). Refreshes
  Gloomscar on the target if it is already there. School: Blade.
- **Dispel:** None (physical: a weapon blow; Gloomscar is None too).
- **Use:** the bread-and-butter press between setups; two casts plus an
  ambush or rear strike fill Dread for a finisher.
- **Icon brief:** two crossed curved daggers leaving pale silver slash trails
  on a near-black ground; crisp and fast.

### Quiet Severance
- **Category:** Core Spender / Hard-Hitter
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 25 Energy and all Dread (at least 40); gives back 1 Energy per 4 Dread spent (the user's decision 2026-12-14)
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** a single deep cut dealing 0.22% Physical damage per Dread
  spent (8.8% at 40 Dread, 22% at 100; the user's decision 2026-12-14: every Nightblade ability's damage +10%). School: Blade.
- **Dispel:** None (physical: a weapon blow, nothing lasts).
- **Use:** the main kill button once the target is stunned or out of
  defensives; spend at full Dread for the biggest hit.
- **Icon brief:** one blade drawn in a thin straight line across a dark
  field, a single bright red-white seam where it passed; silent and severe.

### Hollow Rend
- **Category:** Core Spender / Hard-Hitter (secondary: applies Gloomscar)
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 25 Energy and all Dread (at least 40); gives back 1 Energy per 4 Dread spent (the user's decision 2026-12-14)
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** tears a wound that fills with shadow: damage over time
  totalling 0.26% Shadow damage per Dread spent (10.4% at 40, 26% at 100;
  the user's decision 2026-12-14: every Nightblade ability's damage +10%, rounded to a whole 13 a point a pulse, +8.3%) over 12 s, ticking every 2 s. Applies or refreshes Gloomscar. School:
  Umbral.
- **Dispel:** Magic (the shadow wound is Umbral magic; Gloomscar stays None).
- **Use:** pressure that keeps working while the Nightblade peels, kites or
  resets into the Veil; stronger than Quiet Severance in total but slower
  and cleansable.
- **Icon brief:** a ragged dark violet gash with black smoke seeping out of
  it, edges glowing faintly; ominous.

### Moonless Hour
- **Category:** Major Burst Cooldown
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** for 15 s: +20% damage done, the builders' own Dread is
  doubled (Twinfang Cut 40, Crescent Toss 20; not ambush, rear or area-hit
  Dread, the user's decision 2026-12-13), Energy regenerates 50% faster.
  A visible dark halo hides the moon over the Nightblade. School: Umbral.
- **Dispel:** None (no Nightblade buff can be purged, the user's
  decision 2026-12-13).
- **Use:** the team's main attack window; open it with a stun so two full
  finishers land before the target's major defensive runs out.
- **Icon brief:** a black disc eclipsing a pale moon, a thin silver corona
  around it, two blade tips crossing below.

### Umbral Double
- **Category:** Mini-Burst / Setup Cooldown
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** 20 Energy
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** summons a shade of the Nightblade behind the target for 8 s
  (in the data it rises beside the target for now; see Open questions).
  The shade cannot be targeted or damaged. Each direct hit the Nightblade
  lands on that target with Twinfang Cut, Crescent Toss, Twilight Reel (its
  main target) or Quiet Severance is repeated by the shade at 40% of its
  damage as Shadow damage (Quiet Severance's copy uses the Dread the
  Nightblade spent). Hollow Rend's damage over time is not repeated (the
  user's decision 2026-12-13). The shade fades early if the target leaves
  25 m of the Nightblade. School: Umbral.
- **Dispel:** None (the shade is a summon, not an aura).
- **Use:** the spike between Moonless Hours, timed with a short stun or an
  enemy's spent defensive.
- **Icon brief:** a hooded figure and its translucent violet mirror image
  striking from opposite sides; cold, uneasy.

### Twilight Reel
- **Category:** Mini-Burst / Setup Cooldown (secondary: area damage)
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 30 Energy; generates 10 Dread per enemy hit (at most 30)
- **Range / target:** melee reach (3 m), Enemy (needs a main target in melee reach)
- **Area:** around target 3 m: the main target plus up to 2 other enemies
  within 3 m of it (at most 3 enemies, nearest to the main target first);
  not telegraphed, but only reaches enemies standing close to the target
- **Effects:** usable only with an enemy target in melee reach. The
  Nightblade spins through the target's space, both blades trailing shadow:
  8.8% Shadow damage to the main target and 4.4% Shadow damage to each
  other enemy hit (the user's decision 2026-12-14: every Nightblade ability's damage +10%). School: Umbral.
- **Dispel:** None (direct damage, nothing lasts).
- **Use:** a spike between Moonless Hours when a healer or a teammate stands
  next to the kill target, or a quick Dread refill before Hiltfall. It
  breaks incapacitates, including the Nightblade's own Shroud the Eyes, so
  watch who stands near the target.
- **Icon brief:** a dark violet ring of blade trails around a crouched
  silhouette, motion-blurred, dusk tones.

### Dusk Verdict
- **Category:** Execute / Finisher
- **Cast:** instant · **Cooldown:** 12 s · **GCD:** normal
- **Cost:** 40 Energy
- **Range / target:** melee reach (3 m), Enemy below 30% health
- **Area:** single target
- **Effects:** usable only when the target is below 30% health. Deals 13.2%
  Physical damage, or 17.6% if the Nightblade is behind the target or in
  the Veil (the user's decision 2026-12-14: every Nightblade ability's damage +10%). Does not need or spend Dread. School: Blade.
- **Dispel:** None (physical: a weapon blow, nothing lasts).
- **Use:** secures a kill through healing without waiting for Dread to
  refill; rewards being behind a low target.
- **Icon brief:** a falling blade silhouetted against a deep orange-to-black
  dusk sky; final and heavy.

### Crowd Control & Disruption

### Severed Word
- **Category:** Interrupt / Spell Lock
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** off
- **Cost:** none (every interrupt is free, the user's request of 2026-12-21)
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** a pommel jab to the throat; interrupts the target's cast and
  locks out that spell's school for 4 s. School: Blade.
- **Dispel:** None (physical: a weapon blow; the lockout is not an effect).
- **Use:** stop a healer's big heal or a caster's crowd control; short
  cooldown, but only in melee reach.
- **Icon brief:** a dagger pommel striking a stylised throat line, a
  broken rune fragment scattering; sharp contrast, cold grey.

### Hiltfall
- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 25 Energy and all Dread (at least 40); gives back 1 Energy per 4 Dread spent (the user's decision 2026-12-14)
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** both hilts brought down on the target: Stun for 3 s at 40–69
  Dread, 4 s at 70–99, 5 s at 100. Stun diminishing returns apply. School:
  Blade.
- **Dispel:** None (physical: a weapon blow).
- **Use:** the setup for a burst window: spending Dread on the stun instead
  of damage is the class's key choice.
- **Icon brief:** two dagger hilts slamming together over a skull-shaped
  shadow, star-burst of white impact; heavy.

### Shroud the Eyes
- **Category:** Spammable / Long-Duration CC
- **Cast:** 1.5 s cast, instant from the Veil · **Cooldown:** none · **GCD:** normal
- **Cost:** 30 Energy
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** wraps the target's head in living shadow: Incapacitate for
  6 s; any damage breaks it. On one target at a time: a new Shroud ends the
  old one (the user's decision 2026-12-13). Cast from the Veil it is
  instant and does not break the Veil. Incapacitate diminishing returns
  apply. School: Umbral.
- **Dispel:** Magic (Umbral crowd control).
- **Use:** take the enemy healer out of the opener, or out of a burst
  window by walking to them and casting; the cast in melee reach is easy to
  step away from, so it is strongest from the Veil.
- **Icon brief:** a featureless head swathed in black ribbons of smoke, two
  faint violet slits where eyes were; quiet and eerie.

### Nightburst
- **Category:** Instant / Micro-CC (secondary: area crowd control)
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** normal
- **Cost:** 20 Energy; generates 10 Dread per enemy hit (at most 30)
- **Range / target:** Self
- **Area:** around caster 5 m; at most 3 enemies, nearest first; not
  telegraphed (instant, so it is short and on a long cooldown)
- **Effects:** a pulse of absolute dark: up to 3 enemies within 5 m are
  Feared for 2 s (run from the Nightblade). Each unit hit gets its own fear
  diminishing returns. The Nightblade's only area crowd control. School:
  Umbral.
- **Dispel:** Magic (Umbral crowd control).
- **Use:** peel two melee off a healer, or scatter enemies just before
  Draw the Veil so nobody is watching where the Nightblade goes.
- **Icon brief:** a black starburst exploding outward from a crouched
  figure, thin violet rim light, faces turning away at the edges.

### Crescent Toss
- **Category:** Snare / Slow
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 20 Energy; generates 10 Dread
- **Range / target:** 20 m, Enemy
- **Area:** single target
- **Effects:** throws a spinning blade that returns to the hand: 3.3%
  Physical damage (the user's decision 2026-12-14: every Nightblade ability's damage +10%) and a 50% movement slow for 6 s. School: Blade.
- **Dispel:** None (physical: a weapon blow; its slow is physical too).
- **Use:** keeps a kiting caster in reach, and is the only way to build
  Dread from range.
- **Icon brief:** a crescent-shaped blade mid-spin with a silver arc trail,
  a curved return path drawn back toward the viewer.

### Pinned Shadows
- **Category:** Root / Knockback / Pull
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 25 Energy
- **Range / target:** 20 m, Enemy
- **Area:** single target
- **Effects:** a thrown blade stakes the target's shadow to the ground:
  Root for 3 s. Damage does not break it. Root diminishing returns apply.
  School: Umbral.
- **Dispel:** Magic (Umbral crowd control).
- **Use:** pin a melee away from the Nightblade's healer, or hold a kiting
  caster on the wrong side of a pillar.
- **Icon brief:** a dagger stuck point-down into a pool of shadow, black
  tendrils clutching a pair of boots; top-down view.

### Defensives & Anti-CC

### Break Free (shared)
- **Category:** Universal CC Break
- **Cast:** instant · **Cooldown:** per the common ability (1.5–2 min) · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** uses the shared, class-independent CC break: clears all
  loss-of-control effects. The Nightblade does not design its own version.
- **Use:** answer the opponent's stun into burst.
- **Icon brief:** set by the common ability.

### Become the Dark
- **Category:** Major Defensive / Immunity
- **Cast:** instant · **Cooldown:** 180 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** for 4 s the Nightblade turns to living shadow: immune to all
  damage and to new harmful effects, and moves 30% faster. It cannot attack
  or use hostile abilities; doing so ends the effect early. Effects already
  on it keep running. School: Umbral.
- **Dispel:** None (no Nightblade buff can be purged).
- **Use:** traded against the enemy's major burst, or used to run to a
  pillar and set up Draw the Veil.
- **Icon brief:** a human outline dissolving into black smoke from the
  feet up, only a violet glint of eyes left; stark.

### Crossed Blades
- **Category:** Minor Defensive / Wall
- **Cast:** instant · **Cooldown:** 15 s (was 60 s; the user's decision 2026-12-14) · **GCD:** off
- **Cost:** 15 Energy
- **Range / target:** Self
- **Area:** single target
- **Effects:** for 6 s the Nightblade fights with blades crossed in guard:
  takes 30% less damage. School: Blade.
- **Dispel:** None (no Nightblade buff can be purged).
- **Use:** traded against the enemy's mini-burst; usable while attacking.
- **Icon brief:** two daggers crossed in an X in front of a chest, sparks
  where an incoming blow glances off; steel grey and amber.

### Feast of Fear
- **Category:** Self-Sustain / Off-Heal
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** all Dread (at least 40); gives back 1 Energy per 4 Dread spent (the user's decision 2026-12-14)
- **Range / target:** Self
- **Area:** single target
- **Effects:** the Nightblade drinks the dread it has sown: heals itself for
  0.12% per Dread spent (4.8% at 40, 12% at 100). School: Umbral.
- **Dispel:** None (an instant heal, nothing lasts).
- **Use:** stabilise while the healer is controlled; every heal is a
  finisher or a stun not used.
- **Icon brief:** a cupped hand drawing wisps of pale violet fear out of
  the air into the palm; hungry, quiet.

### Mobility & Positioning

### Shadeslip
- **Category:** Gap Closer / Escape
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** off
- **Cost:** 20 Energy
- **Range / target:** 25 m, Enemy or Friendly (not self)
- **Area:** single target
- **Effects:** steps through the dark and reappears 1.5 m behind the target,
  facing it, on the ground: cast mid-jump, the jump ends there (the user's
  request, 2026-12-15; every teleport's rule since 2026-12-18). Needs line of sight. Does not break the Veil.
  School: Umbral.
- **Dispel:** None (a teleport, nothing lasts).
- **Use:** close on a caster, get behind a target for From the Dark, or
  slip to an ally to escape or to peel.
- **Icon brief:** a figure half-stepped into a vertical slit of darkness,
  a matching slit open far behind a distant silhouette.

### Draw the Veil
- **Category:** Gap Closer / Escape (secondary: opener)
- **Cast:** instant · **Cooldown:** none out of combat, 120 s in combat · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** the Nightblade enters the Veil: enemies cannot see or target
  it beyond 2.5 m (within 2.5 m they see a dark, see-through figure they can target).
  Entering the Veil drops every enemy's target on the Nightblade and makes
  casts aimed at it fail as if line of sight were lost. Movement is 15%
  slower while Veiled. Out of combat the Veil lasts until broken; drawn in
  combat it lasts up to 6 s. It breaks when the Nightblade deals damage or
  uses a hostile ability (except Shroud the Eyes), or when it takes damage
  after the first 1 s. School: Umbral.
- **Dispel:** None (no Nightblade buff can be purged).
- **Use:** the opener before every round, and the reset button: drop out
  of a losing fight, heal, and re-open with an ambush.
- **Icon brief:** a hood being drawn down over a face, the figure fading
  into a dark blue veil of smoke at the edges.

### Moonrun
- **Category:** Sprint / Snare Immunity
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** removes roots and slows; for 4 s moves 60% faster and is
  immune to roots and slows. Does not break the Veil. School: Blade.
- **Dispel:** None (no Nightblade buff can be purged).
- **Use:** break a root to chase, or cross the arena to a pillar.
- **Icon brief:** a running silhouette under a pale crescent moon, long
  stretched shadow streaking behind; cool blues.

### Buffs, Debuffs & Team Utility

### Gloomscar
- **Category:** Healing Reduction Debuff
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 20 Energy
- **Range / target:** melee reach (3 m), Enemy
- **Area:** single target
- **Effects:** marks the target with a shadow scar for 12 s: healing
  received is reduced by 30%. Twinfang Cut refreshes it if it is there;
  Hollow Rend applies or refreshes it (the same Gloomscar, never a second
  one, the user's decision 2026-12-13).
  A healing reduction, so it cannot be dispelled (template "Dispels").
  School: Umbral.
- **Dispel:** None (a healing reduction, template "Dispels").
- **Use:** keep it on the kill target; refresh it for free with the
  builder.
- **Icon brief:** a dark violet scar across a pale hand, a green healing
  glow guttering out where it touches.

### Shade Pact
- **Category:** Teammate Peel / External Utility
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** normal
- **Cost:** 20 Energy
- **Range / target:** 30 m, Friendly (not self)
- **Area:** single target
- **Effects:** binds the Nightblade's shadow to an ally for 6 s: 30% of the
  damage the ally takes is redirected to the Nightblade. While it lasts,
  one Shadeslip to that ally is free of Shadeslip's cooldown: it neither
  waits for it nor starts it, cast ready or cooling down (ADR 0114 amended
  2026-12-16, the user's decision; the action bar shows Shadeslip ready at
  the pacted ally until it is spent). School: Umbral.
- **Dispel:** None (no Nightblade buff can be purged).
- **Use:** save a teammate who has spent their defensives, then slip to
  them to peel with Nightburst or Pinned Shadows.
- **Icon brief:** two silhouettes whose shadows join into one on the
  ground, a thin violet thread between them.

### Pall of Night
- **Category:** Teammate Peel / External Utility (secondary: team zone)
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** normal
- **Cost:** 30 Energy
- **Range / target:** 25 m, Ground
- **Area:** ground circle 6 m (zone 6 s); affects allies inside (at most 3,
  the Nightblade included); visible as a dark mist the moment it lands
- **Effects:** a pall of night settles: allies inside take 25% less damage.
  It does not affect enemies (no slow), so it is the kit's one team zone and
  not crowd control. School: Umbral.
- **Dispel:** None (no Nightblade buff can be purged).
- **Use:** drop it on a healer under melee pressure, or on the team during
  the enemy's burst; it is also where a Nightblade goes to draw the Veil.
  Enemies can still walk in, so pair it with Nightburst or Pinned Shadows to
  peel.
- **Icon brief:** a dome of deep blue mist on the ground with faint stars
  inside and blurred figures sheltering in it; calm, protective.

## Passives

### From the Dark
- **Category:** passive (signature)
- **Effects:** the ability whose use breaks the Veil is an **ambush**
  (abilities that keep the Veil, such as Shroud the Eyes and Shadeslip, are
  not): any ambush deals 50% more damage and no parry blocks it (the
  user's decision 2026-12-14); an ambush with a builder or Dusk
  Verdict also generates 40 extra Dread (not a finisher, the user's
  decision 2026-12-13). Builders, finishers and Dusk Verdict used from
  behind the target (its rear 180°) generate 10 extra Dread (finishers
  refund it after spending).
- **Use:** rewards openers and positioning; Shadeslip and Umbral Double are
  built to put the Nightblade behind its target.
- **Icon brief:** a blade emerging from a wall of pure black, only its edge
  lit; a target's back in soft focus beyond.

### Paired Blades
- **Category:** passive
- **Effects:** auto attacks alternate hands, swinging every 1 s for 1%
  Physical damage (the one-handed rate in TEMPLATE.md), and each swing restores 4 Energy. Swings hit the target only;
  they never cleave.
- **Use:** staying in melee reach keeps Energy flowing; kiting the
  Nightblade starves it.
- **Icon brief:** two short curved blades held in reverse grip, mirrored,
  against a deep indigo ground.

## Gameplay loop

**Opener.** Before the gates open the Nightblade draws the Veil. It walks to
the enemy healer and casts Shroud the Eyes (instant, keeps the Veil), then
Shadeslips behind the damage dealer and ambushes with Twinfang Cut (40 + 20 +
10 Dread from the ambush, builder and rear position: 70). Hiltfall at 70 Dread
stuns for 4 s.

**Burst window.** Inside the stun the Nightblade presses Moonless Hour and
Umbral Double, applies Gloomscar, builds with Twinfang Cut (double Dread) and
spends on Quiet Severance, with the shade echoing each hit. A second finisher
lands as the stun ends; Dusk Verdict takes the target if it drops below 30%.
If the enemy healer or a second enemy stands within 3 m of the target,
Twilight Reel adds a spike and splash damage; if they are spread, it waits.
Severed Word stops the healer's first heal once they wake.

**Defensive trade.** Crossed Blades answers the enemy's mini-burst; Become the
Dark answers their major burst. Shade Pact covers a teammate under pressure,
and Pall of Night protects both; Pinned Shadows or Nightburst keeps the
attackers from following into it. Feast of Fear converts unused Dread into
health when the healer is controlled.

**Reset.** When the trade goes bad, Nightburst scatters the two nearest
enemies, the Nightblade breaks line of sight and draws the Veil in combat,
heals with Feast of Fear if it has Dread, and waits for Energy to refill and
Moonrun or Shadeslip to come back before opening again.

## Strengths, weaknesses and counterplay

**Strengths.** Chooses when fights begin; strong single-target opener; long
stun scaled by Dread; peel from a short area fear and a ranged root; a team
mitigation zone; can reset a fight that is going badly.

**Weaknesses.** Short reach and only one ranged attack; low passive damage
reduction; sustain is a Dread-funded self-heal; little to do once Veil,
Shadeslip and defensives are spent; Energy starves if kept out of melee;
almost no area damage (Twilight Reel only near its target, every 30 s) and
one area crowd control capped at three enemies.

**What beats it.** Damage-over-time classes (PlagueDoctor, Necromancer)
keep it from re-entering the Veil; knockbacks, roots and slows keep it out
of reach (kiting starves Paired Blades); Silence stops its Umbral half,
Disarm its Blade half. Area damage and pulses around a healer reveal or
break a Veiled approach.

**What it beats.** Casters and healers caught without a pillar; teams that
cannot peel for each other; teams that stack on their kill target, which
feeds Twilight Reel; opponents who spend defensives early into its
mini-burst.

**Reading its threats.**
- A Veiled Nightblade shows as a see-through shadow within 2.5 m; guarding a healer
  closely catches the opener.
- Dread is visible as a resource bar on the Nightblade's frame; at 70+ Dread
  expect Hiltfall or Quiet Severance.
- Moonless Hour shows a dark halo; Umbral Double shows a shade beside its
  target (behind it in the design); both say "defensive now".
- Twilight Reel only reaches enemies within 3 m of the Nightblade's target:
  staying spread from a teammate under attack avoids it. Shroud the Eyes
  from outside the Veil has a 1.5 s cast bar.
- Nightburst is the Nightblade's only area crowd control and catches at most
  three enemies; after it, the Nightblade has no area peel for 60 s.
- Hollow Rend's shadow wound is a debuff a healer can cleanse (if Magic);
  Gloomscar cannot be cleansed, so its counter is outhealing it or killing
  the Nightblade.

## New mechanics

- **Second resource per fighter:** Energy and Dread held at once (fighters
  hold one resource today), with per-resource regeneration (Energy 10/s) and
  decay (Dread after 6 s without dealing damage).
- **Spend-all finishers:** consume all of a resource above a minimum and
  scale damage, DoT total, stun duration or heal with the amount spent.
- **Area resolution with target caps:** around target (Twilight Reel 3 m
  around the main target, at most 3 enemies, nearest to the target first,
  needs a main target in melee reach), around caster (Nightburst 5 m, at
  most 3 enemies, nearest first, per-unit fear diminishing returns) and
  ground circle (Pall of Night 6 m, at most 3 allies).
- **Ground zones:** Pall of Night, a 6 s zone applying a damage-taken buff to
  allies while they stand in it (no effect on enemies).
- **Stealth (the Veil):** untargetable beyond a detection radius (2.5 m),
  seen as a shadow inside it, break rules (damage dealt, hostile ability, damage taken
  after 1 s grace), in-combat duration cap, slowed movement, abilities that
  keep it (Shroud the Eyes, Shadeslip, Moonrun).
- **Target drop:** entering the Veil clears enemy targets on the Nightblade
  and fails casts aimed at it.
- **Conditional cast time:** Shroud the Eyes is instant only while Veiled.
- **Ambush bonus:** first ability from stealth gets bonus damage and
  resource.
- **Positional check:** "behind the target" (rear 180° arc) for Dread gain
  and Dusk Verdict's bonus.
- **Teleport behind a target:** Shadeslip (25 m, line of sight, arrive 1.5 m
  behind, facing it).
- **Mirror summon:** Umbral Double, an untargetable shade that repeats the
  owner's builder and finisher hits on one target at a fraction of damage.
- **Damage and harmful-effect immunity** with a "no hostile actions" rule
  that ends it early (Become the Dark).
- **Root and slow removal plus root/slow immunity** (Moonrun).
- **Healing reduction debuff** (Gloomscar, 30%), refreshable by other
  abilities.
- **Damage transfer** from an ally to the caster (Shade Pact, 30%).
- **Cooldown bypass:** Shade Pact lets one Shadeslip to that ally ignore
  its cooldown.
- **Resource-gain and regeneration modifiers:** Moonless Hour doubles Dread
  from builders and raises Energy regeneration by 50%.
- **Per-class auto-attack profile:** Paired Blades swings every 1 s for 1%
  and restores Energy on each swing.
- **Weapon-blow vs spell tagging:** Blade abilities stopped by Disarm,
  Umbral abilities stopped by Silence (if abilities are not tagged this way
  already).
- **Universal CC break** (shared common ability).

## Open questions

Decided by the user (2026-12-13), built in the data
([BACKLOG](../../planning/backlog/2026-12-12-class-kits.md), the Nightblade's decisions):

- ~~Which ability is the ambush, and which ambushes build Dread?~~ Whichever
  ability breaks the Veil: every one deals 50% more, but the 40 Dread goes
  only to the builders and Dusk Verdict, not finishers.
- ~~What does Moonless Hour double?~~ Only the builders' own Dread
  (Twinfang Cut 40, Crescent Toss 20), never ambush, rear or per-enemy
  Dread.
- ~~Does Hollow Rend's Gloomscar stack with the real one?~~ No: it puts on
  the real Gloomscar.
- ~~What does Umbral Double repeat?~~ Direct hits only: Twinfang Cut,
  Crescent Toss, Twilight Reel's main target and Quiet Severance; not
  Hollow Rend's damage over time.
- ~~How many targets can Shroud the Eyes hold?~~ One at a time.
- ~~Can a Nightblade buff be purged?~~ No; harmful effects follow the
  template's dispel rule.
- ~~Which abilities are weapon blows?~~ Every Blade ability: Disarm stops
  all of them (Moonrun and Crossed Blades too) and Silence none; a frontal
  parry blocks Crescent Toss.
- ~~Are the icons good enough?~~ Accepted for now.
- ~~Which balance fixes follow the Nightblade measurement?~~ Decided by
  the user (2026-12-13) and applied in the balance slice: Energy
  regeneration 10 to 14 a second (Twinfang Cut stays 30), health 27,000 to
  30,000, the bot spending Dread from 50 (was 70, 90 into a control) and
  using Moonless Hour and Umbral Double as soon as the target is in reach
  instead of holding them for Hiltfall's stun, which Break Free ended; the
  shared Pulse 7,500 to 1,500 and the Gladiator's Decapitate execute 6,600
  to 5,000. Re-measured with `cargo run -p arena-headless -- balance`
  ([BALANCE.md](../BALANCE.md)), seeds 1 to 4, not judged: against the
  Gladiator the Nightblade now wins 5 of 16 1v1 and 5 of 16 2v2 (was
  none); it wins every match against the test class (was none); its
  bots are short of Twinfang Cut's 30 Energy in 15% of combat (was 69%).

Found while building (2026-12-13), open for the user:

- **Bot thresholds:** every threshold in `assets/data/bots/nightblade.toml`
  (and the bots' search stop distance) is proposed ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md)):
  Break Free after 667 ms of control, Severed Word on casts with 467 ms
  left, Become the Dark under 30%, Feast of Fear under 50%, Crossed Blades
  under 70%, finishers from 50 Dread (the user's decision), Gloomscar at 50
  Energy, Shade Pact on an ally under 50%, Pall of Night under 40%,
  Shadeslip beyond 3 m in the Veil and 8 m out of it, Moonrun beyond 10 m,
  Pinned Shadows beyond melee reach.
- **Balance information** from the bot proof (seeds 1 to 4), not judged:
  the Nightblade's bots lost every match against the Gladiator's (1v1 16
  of 16, about 25 s; 2v2 16 of 16, about 30 s) and against the test
  class's (1v1 16 of 16, about 12 s; 2v2 16 of 16, about 16 s; the
  Gladiator loses those too); 1v1 mirrors end in mutual draws, 2v2 mirrors
  went 9 to 6. The balance slice above answered it (its re-measure is
  there).
- **Missing clips:** its strikes and throws play the
  Attack clip and its shadow techniques the Cast clip until clips exist: a
  one-handed slash alternating hands, a throw, a stealth crouch, a blink,
  a sprint, a crossed-blade guard and a spin
  ([ART-PRODUCTION.md](../ART-PRODUCTION.md)).
- **Pall of Night's visible circle:** its ground circle stays visible to
  enemies while its caster is Veiled
  ([ADR 0112](../decisions/0112-stealth.md) already accepts the hint).
- **The shade beside its target:** Umbral Double's shade rises beside its
  target, not behind it as this file says, because a summon places itself
  at the caster, the target or a point and has no offset behind a unit
  yet; its tooltip says "beside".
- **Other proposed defaults from step a:** Energy starts full; the
  builders are Twinfang Cut and Crescent Toss, so Twilight Reel and
  Nightburst (area hits) get no ambush Dread, no Moonless doubling and no
  rear bonus; rear-bonus Dread for the builders, the finishers except
  Feast of Fear and Dusk Verdict; the shade has 10% health and its hits
  build no Dread; Pall of Night's inside aura refreshes every 1 s and its
  3-ally cap counts summons, nearest the centre first; Shade Pact moves
  damage after the ally's own reductions; Moonrun keeps the Veil; Dusk
  Verdict's Veil bonus stacks with the ambush; Hollow Rend's ticks hold
  off Dread decay; the ambush raises a damage over time's pulses too;
  "behind" is judged as the tick begins; Shadeslip lands behind allies
  too; Nightburst's fear breaks on the default damage threshold (15% after
  0.5 s); an Umbral lockout or a Silence stops Draw the Veil.
- **Tooltip text still typed:** Moonless Hour says the builders "build
  twice the Dread", Umbral Double names the abilities its shade repeats,
  and From the Dark's text (2026-12-25, ADR 0121 as amended) names its
  numbers and abilities; tests check all three against the data. Paired
  Blades is the attack slot's icon.
- **Guide numbers are typed:** the guide has no placeholders, so retuning
  Energy, Dread gains, the finishers' minimum, Hiltfall's steps or Dusk
  Verdict's window means editing the guide too; a test
  (`the_nightblade_guide_matches_its_data`) fails until it is.

Design questions from the proposal, for playtests:

- Is 2.5 m the right Veil detection radius, and should moving faster (for
  example under Moonrun) widen it?
- Should the opening Veil be allowed before the gates open, or should every
  class start visible and the Nightblade draw the Veil after the round
  starts? (Today it may be drawn during the preparation phase, the user's
  decision for slice 1.16.)
- Is a 5 s stun at 100 Dread too long with Moonless Hour active, given the
  current diminishing returns (second stun half, third none)?
- Does Hollow Rend at 24% over 12 s outvalue Quiet Severance at 20% too
  often, or is cleansable damage a fair trade?
- Is Twilight Reel (30 s, 3 m around the main target, at most 3 enemies)
  useful often enough to earn its slot, or should its condition change to
  "only during Moonless Hour" with a shorter cooldown (no less than 15 s)?
- With Pinned Shadows now single target and Pall of Night no longer
  slowing, is Nightburst (3 enemies, 60 s) enough area peel for a class
  whose identity includes peeling?
- Should in-combat Draw the Veil also clear damage-over-time effects, or is
  "DoTs keep you visible" the right counter?
- Is 30% damage transfer on Shade Pact enough to matter, given the
  Nightblade's own low mitigation?
- With only one cast-time ability, does the Nightblade's interrupt lockout
  vulnerability matter at all, and should Umbral lockouts stop Draw the
  Veil?
