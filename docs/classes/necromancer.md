# Soultaker

Players read **Soultaker** (the user, 2027-01-01: the class has no pets any
more). Its id, its files and older documents keep `necromancer`.

**Role:** Caster · **Status:** Redesigned and playable, 2027-01-01 (the
class redesign, [ADR 0231](../decisions/0231-nine-classes-nine-ways-to-fight.md)); the
some new spells borrow sounds, icons or looks (see [Status](#status))
**Resource:** Souls, 0–6, 3 as a round starts. Enemies with your Soulwither
lose them to you. Held, they make you tougher or stronger by your stance;
spent, they hit. They never fade.
**Range:** long, 30 m for spells. Reap needs 8 m.
**Damage category / schools:** Shadow damage. Two interrupt schools:
**Shadow** (bolts, curses, fears, the field, the purge) and **Necromancy**
(bone, the Ghoul, Reap, the defenses, the flight).

## Status

The kit of 18 spells was approved by the user on 2026-12-31
([the approved list](../../planning/class-redesign-spec.txt)); its names,
numbers and wording change only with them.

- **Data:** [`assets/data/classes/necromancer.toml`](../../assets/data/classes/necromancer.toml).
  Its header lists what the approved list left open and how it was filled
  in (proposed).
- **Tests:** `crates/arena-sim/src/arena/necromancer_tests.rs` covers every
  spell's numbers, what plays together and what must not be had for free,
  and measures a minute of damage on a still target
  ([Balance](#balance)). A scripted scenario
  (`crates/arena-headless/src/necromancer.rs`) uses every spell.
- **Bots:** [`assets/data/bots/necromancer.toml`](../../assets/data/bots/necromancer.toml).
- **Looks:** Wall of Flesh, Soul Spike and Unleash the Starved with its Ghoul
  are accepted (the user, 2027-01-01). Coldstare and Boneplate show nothing on
  the body, only an emblem over the head at the swap; how they
  show and Sealed Phylactery's candles are accepted (the user, 2027-01-01).
  The emblems themselves were made again the same day from two pictures the
  user made, and wait for the user's look. Knell, Marrow
  Shard and Ossuary got theirs the same day and wait for it too. Reap, Burden
  and Inflict Dread borrow an older one of the class until theirs are made.
- **Icons:** all their own (2027-01-01, waiting for the user's look) but for
  Reap, Burden and Inflict Dread, which keep older ones of the class.
- **Sounds:** all their own (the newest 2027-01-01, chosen by measurement and
  heard by nobody yet) but for Reap, Burden and Inflict Dread, which borrow
  older ones of the class. Each stance has its sound at the swap, Knell tolls
  twice as it lands, Marrow Shard bursts on Soulwither alone, and Ossuary is heard to rise, and to break or crumble.
- **Gone:** Suffering, every pet, Gravetide, Carrion Bloom, Grave Wardens,
  Clutching Dead, Hollow Brand, Hush of the Grave, Funeral March, Stitch the
  Vessel and The Hollow Host. Their art and sounds are kept.

## How it looks

Grave matter, and nothing borrowed from another class (no ink: that is the
Nightblade's; no fumes: the Plague Doctor's; no blood: the Bloodbinder's; no
teal light: the Tidesinger's):

- **Bone**: old, grey, broken, and never large on or around a body (the user,
  2027-01-01): a nail, splinters, the wall of Ossuary.
- **Soil and clay**: near black, wet, thrown as clods; the floor breaks open.
- **Cloth and linen**: rotten and heavy, torn at the hem. Never a face in it.
- **Breath, ash and dust**: many small clouds that sink. Nothing glows green.
- **Tallow light**: dull, the color of a candle, deep inside things. It is
  the class's one light: bright for a moment on a blow, dim on what lasts.
  Only the stance emblems have their own: ice blue and ember.

The dead are seen by what they do: hands of real shape break the floor and
hold. A curse sits on the body where it acts, faint enough to live with for
its length. Nothing turns with the camera
([ADR 0221](../decisions/0221-effects-stand-in-the-world.md)).

Since the redesign three spells borrow a look, until their own are made: Reap
has Reaper's Crescent's, Burden Weight of Years' and Inflict Dread Dread
Visitation's. The table keeps the rows of spells
that are gone, as the record of looks to reuse.

| Ability | Reads as | Matter | Size | Beats |
|---|---|---|---|---|
| Pallid Bolt | one thin splinter | bone, breath | small | hangs at the hand; flies; snaps to chips |
| Soulwither | a body dried grey | skin, breath | the whole body, faint | spreads from the chest; a breath leaves at each tick |
| Requiem Spike | a coffin nail | iron, bone, soot | 1.7 m, slim | grows out of dust; flies; goes in, soot leaves the back |
| Reaper's Crescent | a torn furrow ahead | soil | the 90° cone | the floor rips open; hands and Ghouls come up |
| Gravetide | a crown of three hands | soil, bone, ash | over the head | the ground heaves; the crown stands for 15 s |
| Unleash the Starved | a Ghoul on its victim | the Ghoul, soil; open skin | beside the target | it climbs out; claws at each bite, and for each Soul spent; four rakes open on the chest; it falls and sinks at the end |
| Carrion Bloom | a servant bursting | rot, bone, soil | its 5 m circle | it swells; the floor cracks; it goes off |
| Hush of the Grave | a hand on the mouth | dead hand, dust | the face | slaps shut; a stopped cast is snuffed in the hands |
| Clutching Dead | arms round a body | dead arms, soil | floor to chest | the floor breaks; they hold; they sink back |
| Dread Visitation | a hanging grave sheet | pale, rotten cloth | head and shoulders | drops over the head; hangs until it ends |
| Choir of the Unburied | hands holding a skull | breath, dead hands | all round, then the head | one breath outward; hands close on each head |
| Weight of Years | legs set in clay | clay | feet to hip | climbs the legs; sheds lumps; cracks off |
| Gravemire | one field of broken ground | slabs, soil, dead hands | its 7 m circle | the floor breaks up; hands come out of its cracks; they hold the shins while it roots; clay stays on the feet while it slows |
| Soul Spike | a thin black spike | soul matter, soot, a pale thread | long as an arm | thrown at once; goes in and is gone; soot leaves the back |
| Knell | a dead crust growing over the body | slag and ash, tallow light in its cracks | from the breast to half the body | laid as a small dark patch; each blow of the caster's makes it grow and flare; after 8 s it bursts off in crust and soot, with one flash |
| Marrow Shard | a splinter thrown like a knife | bone | long as an arm | over in an arc, turning; stands in the breast, crumbles; on Soulwither only, it bursts in the wound and dust goes out of the back |
| Ossuary | a wall of packed bones | ribs, long bones, soil, old iron bands | the rules' box, 3 m high, at any length and turn | the floor cracks; it is driven up in 0.5 s; bones drop and the soil shows at two thirds and at one third of its health; it comes down in pieces and is gone in 1.2 s |
| Coldstare taken | an open eye over the head | bronze with violet and blue enamel, frost, an ice-blue slit iris that glows; cold blue light, smoke | about 70 cm, over the head | the arm goes up; it snaps in, hangs, rises a little, breaks to ash: 1.3 s; nothing stays on the body |
| Boneplate taken | a round shield of bones over the head | bone, bronze bands, red leather, a glowing ember crack; amber light, smoke | about 70 cm, over the head | the same |
| Wall of Flesh | dead flesh grown over the body | pallid flesh, rags | all but the head | scraps slap on; it grows out from the chest; drops off in lumps |
| Sealed Phylactery | grave candles burning down on both shoulders | tallow, small live flames, thin smoke | three a side, up to 27 cm | stuck on in run wax; how tall they are is the time left; they gutter, smoke and crumble, also when it ends early |
| Ossuary Mantle | bone armor standing off the body | bone | trunk and shoulders | servants fall to soot; bones fly in; they drop off |
| Stitch the Vessel | strips winding on | linen, thread | the trunk | six strips, one after another, crossing; pulled shut; a seam fades |
| Ashen Flight | a body of ash | ash | the 14 m way | falls to a heap; ash tears off head, breast and legs along the way; is a body again |
| Funeral March | a black burial cloak | cloth, ash | shoulders to knee | thrown on; streams; footprints of ash |
| Hollow Brand | a burnt hollow | char, ash | the breast | dust is sucked in; the breast burns hollow; dust sinks out |
| Rend the Ward | two hands tearing | dead hands, pale plates | the chest | they grip; they part; the ward falls grey |
| Grave Wardens | borrowed bones | bone | collar, shoulders, back | fly to the ally; lock on; drop off |

The Ghoul is a starved corpse in a torn black cloth ([ADR 0230](../decisions/0230-summoned-units-have-bodies.md)).
It climbs out of a hole hands first, runs head down with its arms low, claws
with the right hand and the left in turn (a scratch and a puff of dust), and
falls on its face and sinks when it is over. The Ghoul of Unleash the Starved
is a picture, not a unit: it has no name plate, nobody can pick it or run
into it, and whoever does not see its victim does not see it.

Sounds are of the same matter, each in layers: dry bone, packed earth, wet
clay, old cloth and dust, and nothing like a wind instrument
([ADR 0135](../decisions/0135-game-audio.md);
`scripts/audio/compositions/necromancer/`).

## Identity

The Necromancer is a pale grave-scholar who keeps an account of every
wound. Soulwither pries Souls loose from its enemies, a slow bell counts
what they are about to pay, and every Soul can be kept or thrown. It plays
as a long-range caster with two rhythms: a curse that must never run out,
and eight seconds of Knell worth saving for.

It is best in long fights, where the voices of the Dirge join in one after
the other, and against healers, whose work its wound cuts by 30%. It has two
long fears and no interrupt, no stun and no pet.

## Kit summary

| Kind | Abilities |
|---|---|
| Kept up | Soulwither |
| Filler | Pallid Bolt |
| Setup and hard hit | Knell, Requiem Spike |
| On the move | Marrow Shard, Soul Spike, Reap |
| Area damage | Gravemire |
| Burst | Unleash the Starved |
| Control | Inflict Dread, Choir of the Unburied, Burden |
| Purge | Rend the Ward |
| Stance | Coldstare (or Boneplate) |
| Defense | Wall of Flesh, Ossuary, Sealed Phylactery, Break Free (shared) |
| Movement | Ashen Flight |

18 class abilities, the shared control break and 3 passives.

## Abilities

The source of every number in play is the
[class file](../../assets/data/classes/necromancer.toml); tune there, not
here. Amounts are against the 30,000 reference pool.

### Damage

### Pallid Bolt

- **Category:** Filler
- **Cast:** 1.5 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target; with five voices of the Dirge also the second enemy
  with your Soulwither
- **Effects:** 1,800 Shadow damage, 20% more if the target has your
  Soulwither. School: Shadow.
- **Dispel:** None (nothing lasts).
- **Use:** fills every gap. Restless Soul makes one instant and double.
- **Icon:** its own.

### Soulwither

- **Category:** Kept up
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** 6,000 Shadow damage over 12 s, 1,000 every 2 s. The bearer
  loses a Soul to you every 8 s, by a clock a recast does not reset. Renewed
  in its last 3 s it keeps the time it had left and gives 1 Soul at once.
  School: Shadow.
- **Dispel:** Curse.
- **Use:** on one enemy at all times, on two for more Souls. Everything else
  hangs on it.
- **Icon:** its own.

### Knell

- **Category:** Setup
- **Cast:** instant · **Cooldown:** 20 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** after 8 s, 1,500 Shadow damage and 20% of the damage you dealt
  to that enemy meanwhile. Dispelled, it deals none and you gain 1 Soul.
  School: Shadow.
- **Dispel:** Curse.
- **Use:** save Souls, Requiem Spike and Marrow Shards for its 8 s.
- **Icon:** its own.

### Requiem Spike

- **Category:** Hard hit
- **Cast:** 2 s cast · **Cooldown:** 10 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** 4,400 Shadow damage, 25% more for each of your curses on the
  target (Soulwither, Knell, Burden). School: Shadow.
- **Dispel:** None (nothing lasts).
- **Use:** cast it with Soulwither and Knell both up.
- **Icon:** its own.

### Marrow Shard

- **Category:** Damage on the move
- **Cast:** instant · **Cooldown:** 10 s, 3 uses · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** 1,200 Shadow damage. If the target has your Soulwither, it
  pulses once more at once; that pulse can break a Soul loose. School:
  Necromancy.
- **Dispel:** None (nothing lasts).
- **Use:** fills Knell, and works on the move.
- **Icon:** its own.

### Soul Spike

- **Category:** Spender, healing reduction
- **Cast:** instant · **Cooldown:** 3 s · **GCD:** normal
- **Cost:** 1 Soul
- **Range / target:** 30 m, Enemy
- **Area:** single target; in your Gravemire up to 3 others in it
- **Effects:** 4,000 Shadow damage, 4,800 to a target with one of your curses,
  and 30% less healing received for 8 s. If the target stands in your
  Gravemire, the others in it take half the damage, not the wound. School:
  Shadow.
- **Dispel:** None (a healing reduction, by rule).
- **Use:** one every 8 s keeps the wound up; the rest go into Knell or the
  Ghoul's target.
- **Icon:** its own.

### Reap

- **Category:** Spender, self-heal
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** 1 Soul
- **Range / target:** 8 m, Enemy
- **Area:** single target
- **Effects:** 2,400 Shadow damage, and heals you for as much as it dealt.
  School: Necromancy.
- **Dispel:** None (nothing lasts).
- **Use:** when they reach you. Restless Soul makes one free.
- **Icon:** Reaper's Crescent's, until its own is made.

### Gravemire

- **Category:** Area damage
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 35 m, Ground
- **Area:** 7 m circle, 3 enemies
- **Effects:** 500 Shadow damage every second for 6 s, 3,000 in all. School:
  Shadow.
- **Dispel:** None (a field on the ground).
- **Use:** under two enemies, then Soul Spike one of them.
- **Icon:** its own.

### Unleash the Starved

- **Category:** Burst
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 40 m, Enemy
- **Area:** single target
- **Effects:** a Ghoul tears at the enemy for 6 s, 1,000 Shadow damage a
  second. Each Soul you spend on that enemy meanwhile makes it bite again for
  900. The Ghoul is the attack's look, not a unit: nobody can target, stun or
  kill it. School: Necromancy.
- **Dispel:** None.
- **Use:** on the partner of the healer you feared, with Souls to spend.
- **Icon:** its own.

### Control

### Inflict Dread

- **Category:** Long control
- **Cast:** 1.8 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** Fear for 8 s; breaks on damage as every fear does. Your own
  curses on that enemy pause meanwhile, or they would end it. School: Shadow.
- **Dispel:** Magic.
- **Use:** on the healer. The long cast is its price: cast it under Sealed
  Phylactery.
- **Icon:** Dread Visitation's, until its own is made.

### Choir of the Unburied

- **Category:** Area control
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** normal
- **Cost:** none
- **Range / target:** Self
- **Area:** 8 m around you, 3 enemies
- **Effects:** Fear for 8 s; breaks on damage. Your own curses do not pause
  for it. School: Shadow.
- **Dispel:** Magic.
- **Use:** when melee has reached you.
- **Icon:** its own.

### Burden

- **Category:** Slow
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 1 Soul
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** 50% slower for 8 s. A curse, so Requiem Spike and Soul Spike
  count it. School: Shadow.
- **Dispel:** Curse.
- **Use:** keeps melee away, for a Soul. Restless Soul makes one free.
- **Icon:** Weight of Years', until its own is made.

### Rend the Ward

- **Category:** Purge
- **Cast:** instant · **Cooldown:** 12 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** removes one magic buff, a shield first, then a heal over time.
  Gives 1 Soul if it removed something (Ledger of Souls). School: Shadow.
- **Dispel:** None (nothing lasts).
- **Use:** on their shields.
- **Icon:** its own.

### Defense

### Break Free (shared)

- **Category:** control break
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Effects:** the shared control break; name and numbers are set in
  `assets/data/combat.toml`, not per class.

### Coldstare

- **Category:** Stance
- **Cast:** instant · **Cooldown:** 3 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** swaps the stance. Boneplate, in which you start: each Soul you
  hold means 3% less damage taken. Coldstare: each Soul you hold means 3% more
  damage dealt. The icon of the stance you are in always shows, on enemies too.
  School: Necromancy.
- **Dispel:** None; it cannot be canceled for free.
- **Use:** Coldstare while you are free to cast, Boneplate when they are on
  you.
- **Icon:** its own. Boneplate, the other stance, has one too; both are the emblems shown at the swap.

### Wall of Flesh

- **Category:** Shield
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Ally or yourself
- **Area:** single target
- **Effects:** absorbs 6,000 damage for 12 s. School: Necromancy.
- **Dispel:** Magic.
- **Use:** on whoever they attack.
- **Icon:** its own.

### Ossuary

- **Category:** Wall
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 20 m, Ground
- **Area:** a wall 8 m wide, across the line from you to the point. While
  aiming, each notch of the mouse wheel turns it 15 degrees.
- **Effects:** bone rises in 0.5 s and stands for 5 s. Nobody can walk or see
  through it, your own team included. It breaks after 6,000 damage ([ADR
  0232](../decisions/0232-walls-that-rise-in-a-fight.md)). School: Necromancy.
- **Dispel:** None.
- **Use:** cut off a heal, or the way to you.
- **Icon:** its own.

### Sealed Phylactery

- **Category:** Major defense
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** for 10 s, 15% less damage taken and nobody can interrupt or
  silence you. Stuns and fears still stop a cast. School: Necromancy.
- **Dispel:** None.
- **Use:** before Inflict Dread, or against their burst.
- **Icon:** its own.

### Movement

### Ashen Flight

- **Category:** Escape
- **Cast:** instant · **Cooldown:** 25 s · **GCD:** normal
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** removes roots and carries you 14 m the way you move, in 0.5 s.
  Nobody can target you on the way. Usable while rooted. School: Necromancy.
- **Dispel:** None.
- **Use:** out of reach, or round a corner.
- **Icon:** its own.

## Passives

### Ledger of Souls

- **Category:** passive (resource rules)
- **Effects:** each enemy with your Soulwither loses a Soul to you every
  8 s, each on its own clock; a gap in the curse stops it. Rend the Ward
  gives one for the buff it takes. Souls above 6 are lost. It also holds the
  two stances' numbers: 3% a Soul.
- **Icon:** its own.

### The Dirge

- **Category:** passive (grows with good play)
- **Effects:** every 12 s in which some enemy always has your Soulwither, a
  voice joins in, up to 5. Each makes your casts 4% faster. With 5, Pallid
  Bolt also hits your second cursed enemy for full damage. Inflict Dread
  keeps its cast time. You lose one when
  Soulwither runs out on an enemy, or when an enemy interrupts you. A
  dispelled Soulwither costs no voice, but the 12 s start over.
- **Icon:** Funeral March's, until its own is made.

### Restless Soul

- **Category:** passive (a proc with a choice)
- **Effects:** each pulse of Soulwither, Marrow Shard's included, has a 15%
  chance to break a Soul loose. For 8 s, one of three: the next Pallid Bolt
  is instant and deals double damage, or the next Reap is free, or the next
  Burden is free. The first one used ends it.
- **Icon:** The Hollow Host's, until its own is made.

## Gameplay loop

**Free to cast.** Soulwither, Knell, then Requiem Spike while both are up.
Fill Knell with Soul Spikes and Marrow Shards. Pallid Bolt fills the gaps.
Renew Soulwither in its last 3 s.

**Under pressure.** Marrow Shard, Soul Spike, Reap and Restless Soul work on
the move. If they are all on you, swap to Boneplate and hold your Souls.

**The big moment.** Sealed Phylactery, a fear nobody can interrupt on the
healer, then the Ghoul on their partner, and every Soul into it.

## Balance

The user's aim: a few buttons reach 50–75% of full play, and moving about
75%. `a_minute_on_a_still_target` in
`crates/arena-sim/src/arena/necromancer_tests.rs` plays a minute with the
real rules, averaged over 20 seeds.

| Play | Damage a second | Of full |
|---|---|---|
| Everything, Soulwither renewed in time | 3,956 | 100% |
| Everything, Soulwither only once it ran out | 3,427 | 86% |
| Everything, on the move | 2,823 | 71% |
| Soulwither, Pallid Bolt, Soul Spike | 2,530 | 63% |
| Soulwither, Pallid Bolt, Requiem Spike | 2,449 | 61% |
| Soulwither, Pallid Bolt | 2,190 | 55% |

All of it in Coldstare. Few buttons land in the aim; moving is 4 points under it
(2027-01-01, after the swap became free). Nobody dodges, hides, heals or
interrupts here; a real fight deals less.

## Strengths, weaknesses and counterplay

**Strong against:** healers, and teams that let a fight run long.

**Weak against:** dispels of curses, quick melee, and interrupts: each costs
a voice of the Dirge.

**How opponents read it:**

- Dispel Soulwither: no Souls, and the Dirge starts its 12 s over.
- Knell is seen by everyone. Shield or hide before its 8 s are over, or
  dispel it and give up a Soul.
- Interrupt Requiem Spike and Inflict Dread. Under Sealed Phylactery only a
  stun or a fear stops them.
- Inflict Dread breaks on damage from the Necromancer's partner.
- Break Ossuary, or walk around it: 8 m is not far.

## Open questions

- The ranges, the length of Wall of Flesh, the pulse of Soulwither and the 3
  seconds between two swaps of stance are proposed (the header of the class
  file).
- Should Choir of the Unburied pause your curses too? The approved list says
  it only for Inflict Dread, so an enemy with Soulwither leaves the Choir at
  its second pulse, after about 4 s of the 8.
- Should the Dirge lose a voice for every enemy Soulwither runs out on
  (as built), or only when nobody has it any more?
