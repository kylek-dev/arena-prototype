# Necromancer

**Role:** Caster · **Status:** Built and playable, 2026-12-14 (Phase 3
slices 1 and 3: steps a–c and e–g; icons, step d, in their own slice,
2026-12-16; see [Status](#status))
**Resource:** Suffering (primary, 0–100) and Souls (secondary, 0–5).
Suffering is gained from Pallid Bolt, Soulwither and every ghoul claw that
lands, and from each ghoul the enemy kills; it is spent by Requiem Spike,
Reaper's Crescent and the curses. It starts each round at 0 and drains
5 a second after 6 s out of combat. Souls are torn out by Soulwither ticks
and Rend the Ward and are spent to raise Ghouls and to heal. A round starts
with 2 Souls; out of combat one Soul fades every 6 s. Neither resource
regenerates passively.
**Range:** long, 30 m for spells; the Ghouls fight at melee reach (3 m,
combat.toml's `melee_reach_mm`, the user's decision 2026-12-21) at the
target. Reaper's Crescent (10 m cone) pulls the Necromancer forward for its
summons.
**Damage categories / schools:** Shadow (the Necromancer's spells), Pet
(Ghoul claws). Two interrupt schools: **Shadow** (bolts, curses, fear, the
root field, the interrupt) and **Necromancy** (raising, commanding,
bursting and consuming Ghouls, and the self-heal).

## Status

Built in Phase 3 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)
with the faster recipe (2026-12-14). What is implemented:

- **Data** (step a): [`assets/data/classes/necromancer.toml`](../../assets/data/classes/necromancer.toml)
  holds all 21 class abilities, Suffering and Souls, the passives Ledger of
  Souls and The Hollow Host (with the hidden ability `hollow_host`), the
  Ghoul unit, Pallid Bolt as its attack and the guide, with the user's
  decisions of 2026-12-14 (dispel types, Clutching Dead 2.5 s or 3 s,
  Unleash the Starved 50% faster, Weight of Years as written).
- **Behaviour tests and scenario** (step b):
  `crates/arena-sim/src/arena/necromancer_tests.rs` covers every ability
  and the decided rules; a scripted headless scenario
  (`crates/arena-headless/src/necromancer.rs`) uses every ability.
- **Bots** (step c): [`assets/data/bots/necromancer.toml`](../../assets/data/bots/necromancer.toml)
  ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md)), with a
  proof against the Sunwarden. The class is playable.
- **Looks, sounds and clips** (step e, redone 2026-12-30): every ability
  draws a look of its own in
  [`assets/data/visuals/necromancer/`](../../assets/data/visuals/necromancer/),
  described in [How it looks](#how-it-looks)
  ([ADR 0226](../decisions/0226-the-necromancers-grave-matter.md)).
  Reaper's Crescent plays the Attack clip; Ashen Flight and Funeral March
  play none; every other spell plays the Cast clip. The Ghoul has looks of its
  own (the `units` table, [ADR 0127](../decisions/0127-class-weapons-swings-tints-and-clips.md)'s
  Necromancer section) and uses the placeholder summon body. A claw that
  starts Hollow Brand over flares the brand small instead of making the
  Necromancer cast. The Necromancer holds its scythe and never swings it.
  Pending the user's look.
- **Tooltips and guide** (step f): every tooltip is a template filled from
  the data, its numbers included (nine placeholders added and `{then}` and
  `{else}` reading a branch's control time,
  [ADR 0121](../decisions/0121-tooltips-from-data.md)'s amendment); a page
  test snapshots every filled tooltip
  (`tests/domain/necromancer-tooltips.test.ts`). The in-game guide
  ([ADR 0124](../decisions/0124-class-guide.md)) was checked against the
  data (`checked = true`): its Resource line lists every Suffering and
  Soul gain, and `the_necromancer_guide_matches_its_data` fails when a
  retune leaves a typed number stale. Pending human review.
- **Icons** (step d): 24 of 24 painted, none pending: the 21 abilities,
  the passives Ledger of Souls and The Hollow Host and the class emblem (a
  bone quill dripping violet soul-ink), which the class picker and the
  guide header show. All were made with Meshy's image-to-image
  (nano-banana-2-1) from prompts written to the style brief, with the same
  three style references as the other classes' icons
  ([assets/provenance/icons-necromancer.md](../../assets/provenance/icons-necromancer.md), Necromancer icons). Pending
  human review.

Not built: a Ghoul model (the Ghoul is the smaller placeholder body with
its soul-light eyes), the five Soul flames over the resource bar (Souls
show on the second-resource bar), and the Necromancer's own clips (see
Open questions).

## How it looks

Grave matter, and nothing borrowed from another class (no ink: that is the
Nightblade's; no fumes: the Plague Doctor's; no blood: the Bloodbinder's; no
teal light: the Tidesinger's):

- **Bone**: old, grey, broken. Solid things with a place and a direction.
- **Soil and clay**: near black, wet, thrown as clods; the floor breaks open.
- **Cloth and linen**: rotten and heavy, torn at the hem. Never a face in it.
- **Breath, ash and dust**: many small clouds that sink. Nothing glows green.
- **Tallow light**: dull, the color of a candle, deep inside things. It is
  the class's one light: bright for a moment on a blow, dim on what lasts.

The dead are seen by what they do: hands of real shape break the floor and
hold. A curse sits on the body where it acts, faint enough to live with for
its length. Nothing turns with the camera
([ADR 0221](../decisions/0221-effects-stand-in-the-world.md)).

| Ability | Reads as | Matter | Size | Beats |
|---|---|---|---|---|
| Pallid Bolt | one thin splinter | bone, breath | small | hangs at the hand; flies; snaps to chips |
| Soulwither | a body dried grey | skin, breath | the whole body, faint | spreads from the chest; a breath leaves at each tick |
| Requiem Spike | a giant coffin nail | iron, bone, soot | long as a body | grows out of dust; flies; goes in, soot leaves the back |
| Reaper's Crescent | a torn furrow ahead | soil | the 90° cone | the floor rips open; hands and Ghouls come up |
| Gravetide | a crown of three hands | soil, bone, ash | over the head | the ground heaves; the crown stands for 15 s |
| Unleash the Starved | four rakes down | open skin, bone | the chest | raked in one stroke; crumbs fall while it lasts |
| Carrion Bloom | a servant bursting | rot, bone, soil | its 5 m circle | it swells; the floor cracks; it goes off |
| Hush of the Grave | a hand on the mouth | dead hand, dust | the face | slaps shut; a stopped cast is snuffed in the hands |
| Clutching Dead | arms round a body | dead arms, soil | floor to chest | the floor breaks; they hold; they sink back |
| Dread Visitation | a hanging grave sheet | pale, rotten cloth | head and shoulders | drops over the head; hangs until it ends |
| Choir of the Unburied | hands holding a skull | breath, dead hands | all round, then the head | one breath outward; hands close on each head |
| Weight of Years | legs set in clay | clay | feet to hip | climbs the legs; sheds lumps; cracks off |
| Gravemire | one field of broken ground | slabs, soil, dead hands | its 7 m circle | the floor breaks up; hands come out of its cracks; they hold the shins while it roots; clay stays on the feet while it slows |
| Sealed Phylactery | a cage of bone staves | bone, wax, light | the whole body | slams shut; a light burns between the staves; breaks from inside |
| Ossuary Mantle | bone armor standing off the body | bone | trunk and shoulders | servants fall to soot; bones fly in; they drop off |
| Stitch the Vessel | strips winding on | linen, thread | the trunk | six strips, one after another, crossing; pulled shut; a seam fades |
| Ashen Flight | a body of ash | ash | the 14 m way | falls to a heap; ash tears off head, breast and legs along the way; is a body again |
| Funeral March | a black burial cloak | cloth, ash | shoulders to knee | thrown on; streams; footprints of ash |
| Hollow Brand | a burnt hollow | char, ash | the breast | dust is sucked in; the breast burns hollow; dust sinks out |
| Rend the Ward | two hands tearing | dead hands, pale plates | the chest | they grip; they part; the ward falls grey |
| Grave Wardens | borrowed bones | bone | collar, shoulders, back | fly to the ally; lock on; drop off |

The Ghoul claws with a scratch and a puff of dust, and rises arm first out of
a hole. It has no model: a black grave cloth hangs over the stand-in body
until there is one.

Sounds are of the same matter, each in layers: dry bone, packed earth, wet
clay, old cloth and dust, and nothing like a wind instrument
([ADR 0135](../decisions/0135-game-audio.md);
`scripts/audio/compositions/necromancer/`).

## Identity

The Necromancer is a pale grave-scholar who keeps an account of every
wound. Suffering gathers from enemies who hurt; Souls are pried loose by a
slow rot; Souls buy Ghouls, short-lived starving dead that sprint to the
target and claw. The class plays as a long-range caster with a small,
disposable army: set the rot, cast bolts, cut a cone to raise Ghouls, then
spend those Ghouls as damage, shields, bodyguards or a stun.

It is best at sustained pressure on two fronts: the caster's bolts and the
Ghouls' claws must both be answered, and a team that ignores the Ghouls
loses its healer's attention to Hollow Brand. Its weakness is setup and
exposure. Ghouls take Souls, Souls take time, and the Crescent that raises
them needs the Necromancer within 10 m of the enemy and comes only every
15 s. Its area tools are capped (damage reaches at most three enemies,
control at most three), so it shapes fights but never locks a whole team.
Enemy area damage wipes the 20%-health army, a stopped Soulwither starves it, and a Necromancer caught without
Ghouls has a thin defensive kit.

The signature mechanic is the **ghoul ledger**: Ghouls are a spendable
resource, not just pets. Every defensive and utility button reads "how many
Ghouls do I have?": Ossuary Mantle eats them for an absorb, Carrion Bloom
bursts one as an area blast, Grave Wardens sends them to soak an ally's
damage, and Clutching Dead stuns longer when a Ghoul is already holding the
target. No other class pays for its tools with its own summons.

## Kit summary

| Category | Count | Abilities |
|---|---|---|
| Filler / Builder (1–2) | 2 | Pallid Bolt, Soulwither |
| Core Spender (1–2) | 2 | Requiem Spike, Reaper's Crescent (area damage) |
| Major Burst Cooldown (1–2) | 1 | Gravetide |
| Mini-Burst / Setup (1–2) | 2 | Unleash the Starved, Carrion Bloom (area damage) |
| Execute (0–1) | 0 | none (sustained class; kills come from Hollow Brand and Gravetide) |
| **Damage & Burst (5–8)** | **7** | |
| Interrupt (1) | 1 | Hush of the Grave |
| Hard Stun (1) | 1 | Clutching Dead |
| Spammable / Long CC (0–1) | 1 | Dread Visitation |
| Instant / Micro-CC (1–2) | 1 | Choir of the Unburied (area CC) |
| Snare / Slow (1) | 1 | Weight of Years |
| Root / Knockback / Pull (1–2) | 1 | Gravemire (area CC) |
| **Crowd Control & Disruption (5–9)** | **6** | |
| Universal CC Break (1) | 1 | Break Free (shared) |
| Major Defensive / Immunity (1–2) | 1 | Sealed Phylactery |
| Minor Defensive / Wall (1–2) | 1 | Ossuary Mantle |
| Self-Sustain (1) | 1 | Stitch the Vessel |
| **Defensives & Anti-CC (3–6)** | **4** | |
| Gap Closer / Escape (1–2) | 1 | Ashen Flight |
| Sprint / Snare Immunity (1) | 1 | Funeral March |
| **Mobility & Positioning (2–4)** | **2** | |
| Healing Reduction (0–1) | 1 | Hollow Brand |
| Offensive Purge (0–1) | 1 | Rend the Ward |
| Defensive Cleanse (0–2) | 0 | none |
| Teammate Peel (1–2) | 1 | Grave Wardens |
| **Buffs, Debuffs & Utility (3–6)** | **3** | |

**Totals:** 22 actives (21 class abilities plus the shared CC break),
2 passives (Ledger of Souls, The Hollow Host). **Area abilities (4),
within the caster limits:**

- **Area damage (2 of 1–2):** Reaper's Crescent (cone 10 m / 90°, max
  3 enemies, 15 s), Carrion Bloom (5 m around a Ghoul, max 3 enemies, 30 s).
  No area filler; both cooldowns are 15 s or more.
- **Area crowd control (2 of 0–3):** Choir of the Unburied (Fear 3 s, 8 m
  around the caster, max 3 enemies, 45 s; the single-target Dread
  Visitation fears 6 s), Gravemire (Root 2 s then a 50% slow zone, 7 m
  ground circle, max 3 enemies, 40 s).
- **Team zone (0 of 0–1):** none.

## Abilities

**Numbers:** the amounts below are the design intent, written as
percentages of the 30,000 reference pool. The source of every number in
play is [`assets/data/classes/necromancer.toml`](../../assets/data/classes/necromancer.toml)
(the bots' thresholds in [`assets/data/bots/necromancer.toml`](../../assets/data/bots/necromancer.toml);
shared rules such as the global cooldown, diminishing returns, control
breaks and melee reach in [`combat.toml`](../../assets/data/combat.toml)):
tune there, not here. The data matches this file as of 2026-12-14, with
the differences listed under Open questions; where they ever differ, the
data is what plays.

### Damage & Burst Kit

### Pallid Bolt

- **Category:** Filler / Builder
- **Cast:** 1.5 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 15 Suffering
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** 7% Shadow damage. School: Shadow.
- **Dispel:** None (nothing lasts).
- **Use:** the default cast between setups; three bolts fund a Requiem Spike.
- **Icon brief:** a thin bone-white shard trailing grey-violet smoke against black, cold and quiet.

### Soulwither

- **Category:** Filler / Builder (secondary: Souls generator)
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 10 Suffering on cast; generates Souls as it ticks
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** Shadow damage over time, 2.5% every 2 s for 12 s (15% total).
  Every second tick (4 s, 8 s, 12 s) grants 1 Soul, so a full run yields
  3 Souls. During Gravetide every tick grants a Soul. Reapplying refreshes
  the duration (one aura per caster). School: Shadow. Evolves the
  Soulwither example in ABILITIES.md (formerly "Soul Rot", renamed for
  originality).
- **Dispel:** Curse (a curse, the user's decision 2026-12-14).
- **Use:** keep it on one or two enemies at all times; it is the Soul supply
  that the whole kit runs on, and it is castable while moving.
- **Icon brief:** a translucent violet soul being pulled thread by thread out of a greying, cracked ribcage.

### Requiem Spike

- **Category:** Core Spender / Hard-Hitter
- **Cast:** 2 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** 40 Suffering
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** 16% Shadow damage; 20% instead if the target bears your
  Soulwither (Conditional: target has effect). School: Shadow.
- **Dispel:** None (nothing lasts).
- **Use:** the hard hit that forces a defensive; land it when the target is
  stunned by Clutching Dead or rooted in Gravemire.
- **Icon brief:** a long black-iron spike wound with funeral ribbon, driving downward through pale mist.

### Reaper's Crescent

- **Category:** Core Spender (secondary: summon, area damage)
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** 30 Suffering; plus 1 Soul per Ghoul raised
- **Range / target:** Cone 90°
- **Area:** cone 10 m / 90°; at most 3 enemies, nearest to the
  Necromancer first; not telegraphed (instant), but the scythe sweep is
  visible.
- **Effects:** 8% Shadow damage to each enemy hit (up to 3). Then raises
  Ghouls beside the enemies hit: one per enemy hit, minimum two if any enemy
  was hit, so two or three (the 3-enemy cap is also the Ghoul maximum). Each Ghoul costs 1 Soul; Ghouls the Necromancer
  cannot pay for are skipped. If no enemy is hit, no Ghouls rise but the
  Suffering is still spent. School: Necromancy. Evolves the older "Grim
  Harvest" example, renamed.
- **Dispel:** None (nothing lasts on the enemies; the Ghouls are units).
- **Use:** step in, sweep, and step back out; the main way to raise the
  army, once every 15 s. In team fights it reaches up to three enemies, but
  its value is the Ghouls more than the 8% damage.
- **Icon brief:** a pale spectral scythe blade cutting a crescent of violet light, small grasping hands rising in its wake.

### Gravetide

- **Category:** Major Burst Cooldown
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target (self buff)
- **Effects:** raises 2 Ghouls at the Necromancer's side at no Soul cost.
  For 15 s: Shadow damage done +20%; Ghoul cap raised from 4 to 6; every
  Soulwither tick grants a Soul. A visible violet-black crown of drifting
  ash marks the buff. School: Necromancy.
- **Dispel:** Magic (a buff, the user's decision 2026-12-14).
- **Use:** the team's kill window; press it right after a Crescent with
  Soulwither up, then Crescent again as its 15 s cooldown returns near the
  end of the buff for a full army, and Unleash the Starved on the kill
  target.
- **Icon brief:** a tide of pale hands and skulls cresting like a wave under a black sky, violet foam.

### Unleash the Starved

- **Category:** Mini-Burst / Setup Cooldown
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** off
- **Cost:** none (requires at least one Ghoul)
- **Range / target:** 40 m, Enemy
- **Area:** single target
- **Effects:** every Ghoul you control switches to the target and attacks
  50% faster for 6 s (the user's decision 2026-12-14, was twice as fast);
  the target takes +15% Pet damage for 6 s (a DamageTaken debuff, Pet
  category only). School: Necromancy.
- **Dispel:** Curse for the debuff (a curse, the user's decision
  2026-12-14); the attack order is no aura.
- **Use:** the spike between Gravetides; pair it with Clutching Dead or a
  partner's stun so the target cannot run from the pack.
- **Icon brief:** a ghoul's open jaw in silhouette, teeth bone-white, eyes two violet points, straining forward.

### Carrion Bloom

- **Category:** Mini-Burst / Setup Cooldown (secondary: area damage, ghoul consumption)
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** consumes 1 Ghoul; generates 10 Suffering per enemy hit (max 30)
- **Range / target:** your Ghoul nearest to your current enemy target, any
  distance within 40 m of you
- **Area:** around the Ghoul, radius 5 m; at most 3 enemies, nearest to
  the Ghoul first; telegraphed: the Ghoul swells and glows for 0.5 s before
  it bursts.
- **Effects:** after 0.5 s the Ghoul bursts for 10% Shadow damage to up to
  3 enemies within 5 m of it. A Ghoul killed during the 0.5 s does not burst.
  School: Necromancy.
- **Dispel:** None (nothing lasts).
- **Use:** turn a Ghoul that is about to expire, or one sitting between
  stacked enemies, into burst on a 30 s cooldown; enemies who watch for the swell can step
  out.
- **Icon brief:** a bloated grey husk splitting open into a burst of violet petals and bone fragments.

### Crowd Control & Disruption

### Hush of the Grave

- **Category:** Interrupt / Spell Lock
- **Cast:** instant · **Cooldown:** 24 s · **GCD:** off
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** interrupts the target's cast and locks out that spell's
  school for 4 s. School: Shadow.
- **Dispel:** None (the lockout is no aura).
- **Use:** stop a big heal or a hard cast; long range, so the Necromancer
  can kick from behind its Ghouls.
- **Icon brief:** a skeletal finger pressed to grey lips, a ring of violet silence around it.

### Clutching Dead

- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** hands erupt from the ground and hold the target: Stun 2.5 s.
  If one of your Ghouls stands beside the target (within 5 m, past the
  melee reach a clawing Ghoul stands in; proposed), that Ghoul grapples too and
  the stun lasts 3 s (the user's decision 2026-12-14, was 4 s); the
  grappling Ghoul does not claw while it holds. School: Necromancy (so a Necromancy lockout blocks it).
- **Dispel:** Magic (crowd control, the user's decision 2026-12-14).
- **Use:** lock the kill target for Requiem Spike and Unleash the Starved;
  get a Ghoul onto the target first for the long version.
- **Icon brief:** bone-white hands bursting from cracked black earth, gripping an ankle, faint violet glow.

### Dread Visitation

- **Category:** Spammable / Long-Duration CC
- **Cast:** 1.8 s cast (1.75 s is no whole number of ticks; proposed) ·
  **Cooldown:** none · **GCD:** normal
- **Cost:** 15 Suffering
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** Fear 6 s (the target runs from the Necromancer). The fear
  breaks once the target has taken 15% damage after the first 0.5 s;
  Soulwither ticks and Ghoul claws count, so Ghouls hold off feared targets
  (see The Hollow Host). Shares Fear diminishing returns with Choir of the
  Unburied. School: Shadow.
- **Dispel:** Magic (crowd control).
- **Use:** remove the enemy healer for a burst on their partner; the cost
  is that Soulwither should not be on that healer.
- **Icon brief:** a hooded, faceless shape leaning over a sleeper's bed, violet candle guttering.

### Choir of the Unburied

- **Category:** Instant / Micro-CC (secondary: area crowd control)
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** none
- **Range / target:** Self
- **Area:** around caster, radius 8 m; at most 3 enemies, nearest to the
  Necromancer first; not telegraphed (instant), the wail shows as a pale
  ring.
- **Effects:** Fear 3 s on up to 3 enemies within 8 m (half of Dread
  Visitation's 6 s). Each unit hit gets its
  own diminishing returns, shared with Dread Visitation (a target feared by
  Dread Visitation shortly before gets 1.5 s). Breaks on the same 15%-damage
  rule. School: Shadow.
- **Dispel:** Magic (crowd control).
- **Use:** peel melee that reached the Necromancer, or scatter three enemies
  stacked on a partner; shorter than the single-target fear and on a 45 s
  cooldown because it can hit three at once, and a fourth enemy is never
  caught.
- **Icon brief:** a ring of open-mouthed translucent faces rising from graves, sound shown as pale rippling lines.

### Weight of Years

- **Category:** Snare / Slow
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 5 Suffering
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** movement speed −50% for 8 s. School: Shadow.
- **Dispel:** Curse (a curse, the user's decision 2026-12-14).
- **Use:** keep melee off while kiting, or stop a caster reaching a pillar;
  castable while moving.
- **Icon brief:** an hourglass of grey sand chained to a bare foot, cold violet light at the chain.

### Gravemire

- **Category:** Root / Knockback / Pull (secondary: area crowd control, snare)
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 35 m, Ground
- **Area:** ground circle, radius 7 m; at most 3 enemies, nearest to the
  centre first; telegraphed: grasping hands and a dark ring show for 1 s
  before it closes. Lingers as a zone for 4 s.
- **Effects:** after 1 s, Root 2 s on up to 3 enemies inside. The ground
  then stays a mire for 4 s: at most 3 enemies in it at a time (nearest the
  centre first) move 50% slower. The kit's only root, kept short (2 s) on a
  40 s cooldown; the mire is weaker than Weight of Years (8 s, single
  target). Root diminishing returns per unit hit. School: Shadow.
- **Dispel:** Magic (crowd control: the root and the mire's slow).
- **Use:** pin three enemies on an open floor for a Crescent sweep, or drop it
  behind the Necromancer while retreating; alert enemies can leave during
  the 1 s warning.
- **Icon brief:** black mud circle full of reaching pale arms, mist curling over the rim.

### Defensives & Anti-CC

### Break Free (shared)

- **Category:** Universal CC Break
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** off
- **Effects:** the shared CC break from the common kit (TEMPLATE.md); name
  and numbers are set there, not per class.
- **Icon brief:** set by the shared kit.

### Sealed Phylactery

- **Category:** Major Defensive / Immunity
- **Cast:** instant · **Cooldown:** 180 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** the Necromancer's life retreats into a phylactery: for up to
  5 s, immune to damage and new harmful effects, but cannot move, cast or
  attack. Ghouls keep fighting and still obey Unleash the Starved if it was
  pressed before. Pressing it again ends it early. Usable while stunned.
  School: Necromancy.
- **Dispel:** None (the user's decision 2026-12-14: it cannot be purged).
- **Use:** answers the enemy's major burst; the Ghouls keep pressure while
  the Necromancer is sealed.
- **Icon brief:** a small cracked crystal vial bound in iron bands, a violet flame trapped inside.

### Ossuary Mantle

- **Category:** Minor Defensive / Wall (secondary: ghoul consumption)
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** normal
- **Cost:** consumes up to 3 of your Ghouls (nearest first)
- **Range / target:** Self
- **Area:** single target
- **Effects:** absorb shield of 10% plus 8% per Ghoul consumed (max 34%) for
  12 s. Consumed Ghouls dissolve into bone plates around the caster.
  School: Necromancy.
- **Dispel:** Magic (a buff: the shield).
- **Use:** trade the army for survival against a mini-burst; using it with
  no Ghouls still gives 10%.
- **Icon brief:** a cloak of overlapping rib and skull plates around a dark figure, pale bone on black.

### Stitch the Vessel

- **Category:** Self-Sustain / Off-Heal
- **Cast:** 1.5 s cast · **Cooldown:** 20 s · **GCD:** normal
- **Cost:** 2 Souls
- **Range / target:** Self
- **Area:** single target
- **Effects:** heals the Necromancer for 16%. School: Necromancy (an
  interrupt here locks the Ghoul buttons too).
- **Dispel:** None (nothing lasts).
- **Use:** behind a pillar when the healer is controlled; costs the Souls
  that would have become Ghouls.
- **Icon brief:** a needle trailing violet soul-thread, sewing closed a pale wound.

### Mobility & Positioning

### Ashen Flight

- **Category:** Gap Closer / Escape
- **Cast:** instant · **Cooldown:** 25 s · **GCD:** normal
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** the Necromancer becomes a cloud of grave ash and travels
  14 m in the movement direction over 0.5 s, untargetable while in flight.
  It moves along the ground path (walls stop it); it is not a teleport.
  Removes roots on use. School: Necromancy.
- **Dispel:** None (the flight cannot be purged).
- **Use:** in for a Crescent and back out, or out of melee reach around a
  pillar.
- **Icon brief:** a figure dissolving into a streak of grey ash and embers drifting sideways, violet edges.

### Funeral March

- **Category:** Sprint / Snare Immunity
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** off
- **Cost:** none
- **Range / target:** Self (and your Ghouls)
- **Area:** single target (applies to the caster and its own Ghouls only)
- **Effects:** removes roots and slows; for 4 s, movement speed +40% and
  immune to roots and slows. Your Ghouls get the same buff. School:
  Necromancy.
- **Dispel:** Magic (a buff, the user's decision 2026-12-14).
- **Use:** cross the arena to reach a pillar, or keep the Ghouls on a
  kiting target.
- **Icon brief:** a slow procession of hooded silhouettes walking fast across a grey field, banners trailing.

### Buffs, Debuffs & Team Utility

### Hollow Brand

- **Category:** Healing Reduction Debuff
- **Cast:** instant · **Cooldown:** none · **GCD:** normal
- **Cost:** 15 Suffering
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** healing received −30% for 10 s. Each Ghoul claw on the
  branded target refreshes the duration. School: Shadow.
- **Dispel:** None (a healing reduction, the user's decision
  2026-12-14).
- **Use:** kept on the kill target; with Ghouls on it, the brand never
  drops.
- **Icon brief:** a hollow circular brand burned grey into pale skin, its centre empty and black.

### Rend the Ward

- **Category:** Offensive Purge / Strip
- **Cast:** instant · **Cooldown:** 12 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** removes one beneficial effect from the target: an absorb
  shield first, then a heal over time, then any other buff. If something
  was removed, gain 1 Soul. School: Shadow.
- **Dispel:** None (nothing lasts).
- **Use:** tear a shield off the kill target before Requiem Spike, or feed
  a Soul short Crescent.
- **Icon brief:** skeletal fingers tearing a glowing pale-gold ward apart, shards turning grey as they fall.

### Grave Wardens

- **Category:** Teammate Peel / External Utility
- **Cast:** instant · **Cooldown:** 60 s · **GCD:** off
- **Cost:** none
- **Range / target:** 40 m, Friendly (ally other than the Necromancer)
- **Area:** single target
- **Effects:** up to 2 of your Ghouls run to the ally and guard them for
  8 s: 40% of damage the ally takes is redirected to the guarding Ghouls,
  split evenly. Ends early when both guards die. If you have no Ghoul, one
  rises beside the ally at no Soul cost. Guarding Ghouls still claw enemies
  in reach. School: Necromancy.
- **Dispel:** Magic (a buff, the user's decision 2026-12-14): the ally
  bears the guard's mark while it lasts, and purging the mark ends the
  guard.
- **Use:** save a partner who has spent their own defensives; the cost is
  Ghouls pulled off offence.
- **Icon brief:** two hunched ghouls standing shoulder to shoulder before a kneeling ally, pale shield-light between them.

## Passives

### Ledger of Souls

- **Category:** passive (resource rules)
- **Effects:** defines Souls as a secondary resource, maximum 5, start of
  round 2, gains beyond 5 are lost. Gained by Soulwither ticks and Rend the
  Ward; spent by Reaper's Crescent and Stitch the Vessel. Out of combat one
  Soul fades every 6 s. Souls are shown as five small violet flames above
  the resource bar, visible to enemies who target the Necromancer.
- **Icon brief:** an open ledger with five violet flames burning on its page instead of ink.

### The Hollow Host

- **Category:** passive (Ghoul rules; Pet category)
- **Effects:** a Ghoul has 20% of the reference health pool as max health (its own bar), runs at 7.2 m/s,
  reaches melee reach (3 m, `reach_mm = "melee"`) and claws for 2% Pet damage every 1.5 s; each claw that lands
  gives the Necromancer 2 Suffering. A Ghoul lasts 20 s. At most 4 Ghouls
  (6 in Gravetide); raising one over the cap dissolves the oldest. When
  enemies kill a Ghoul the Necromancer gains 10 Suffering. All Ghouls die
  with the Necromancer.
  **Ghoul behaviour:** attack the Necromancer's current enemy target; if it
  has none, or that target is under a Fear from the Necromancer, attack the
  nearest other enemy; with no valid enemy, return to the Necromancer.
  Ghouls are targetable units, take area damage, and suffer crowd control
  with their own diminishing returns. Ghouls deal only single-target claws:
  no cleave or splash, so the army adds no area damage to the kit.
- **Icon brief:** a crouched ghoul silhouette in pale bone, ribs showing, one violet eye, on charcoal.

## Gameplay loop

**Opener.** Soulwither the healer and the kill target from range (two
Souls supplies in flight), Pallid Bolt the kill target. At the first Soul
tick, Ashen Flight in, Reaper's Crescent both enemies (2 Souls from the
start of round plus the first tick: two or three Ghouls), and step back out
of the cone range; the next Crescent is 15 s away. Hollow Brand the kill
target; Ghoul claws now keep it up.

**Mini window (every 30–45 s).** Gravemire on the pair, Clutching Dead on
the kill target while a Ghoul is on it (3 s stun), Unleash the Starved,
Requiem Spike into the stun. Carrion Bloom a Ghoul that is about to expire
next to both enemies.

**Major window (every 2 minutes).** Dread Visitation the healer (Ghouls
leave them alone), Crescent, then Gravetide (two free Ghouls), Soulwither
the kill target, and a second Crescent as its 15 s cooldown returns near
the end of the buff to fill the 6-Ghoul cap; Unleash the Starved, Requiem
Spike chains on Suffering from the claws. Hush of the Grave stops the healer's
first heal after the fear.

**Defensive trade.** Against a mini-burst, Ossuary Mantle eats the Ghouls
for up to 34% absorb. Against a major burst, Sealed Phylactery while the
army keeps clawing. When a partner is the target, Grave Wardens sends the
Ghouls to soak instead. Melee on the Necromancer: Choir of the Unburied
fears the three nearest for 3 s.

**Reset.** Behind a pillar, Stitch the Vessel with two Souls, Funeral March
across the floor, reapply Soulwither on the way back to rebuild Souls.

## Strengths, weaknesses and counterplay

**Strong against:** healers and single-target classes. Hollow Brand plus
Ghoul refreshes keeps healing reduced; two pressure sources (caster and
Ghouls) split the enemy's attention and line-of-sight play (Ghouls walk
around pillars). Strong in long fights where the Soul economy builds.
Its area tools are capped and slow (area damage at most 3 enemies on 15 s
or longer cooldowns, area control at most 3), so it controls three enemies
at a time, never a whole team.

**Weak against:** area damage that wipes 20%-health Ghouls, which also
feeds the Necromancer 10 Suffering each, so the trade is not free; fast
melee that reaches it while Choir of the Unburied is on cooldown; spread
teams (Crescent then reaches one enemy and raises two Ghouls); teams that interrupt
Stitch the Vessel to lock Necromancy (no Crescent, no Mantle, no stun, no
Wardens for 4 s). Purging or outranging Soulwither starves the army. The
class has no execute and a slow opener.

**How opponents read it:**

- The violet Soul flames over its resource bar show whether a Crescent can
  raise Ghouls; at 0–1 Souls the Necromancer is weak.
- Gravetide shows a visible ash crown for 15 s: trade a defensive or break
  line of sight.
- Reaper's Crescent hits the three nearest enemies in its cone and then is
  down for 15 s: punish the Necromancer in the gap after it steps in.
- A Ghoul swelling and glowing for 0.5 s is a Carrion Bloom: step 5 m away.
- Gravemire shows its ring for 1 s before rooting and roots only the three
  enemies nearest its centre: walk out, or stand off-centre behind a
  partner.
- Choir of the Unburied fears only the three nearest enemies within 8 m: a
  fourth unit standing farther back (a Ghoul or a pet counts) stays free.
- A Ghoul beside you (within 5 m) means Clutching Dead stuns 3 s, not 2.5 s: kill
  or outrun that Ghoul before the Necromancer's window.
- Cast bars: Pallid Bolt (1.5 s) and Requiem Spike (2 s) are Shadow; Stitch
  the Vessel is Necromancy and the most valuable interrupt.
- Dread Visitation breaks after 15% damage, so the Necromancer's team must
  keep Soulwither and Ghouls off the feared healer; a healer feared with
  Soulwither on them breaks out within a few ticks.

## New mechanics

- **Area resolution** with these shapes: cone (Reaper's Crescent, 10 m /
  90°), around caster (Choir of the Unburied, 8 m), around a unit other than
  the caster (Carrion Bloom, 5 m around a Ghoul), ground circle with a delay
  and a lingering zone (Gravemire, 7 m, 1 s telegraph, 4 s zone).
- **Area target caps, nearest first:** 3 enemies for area damage (Crescent
  nearest the caster, Bloom nearest the Ghoul), 3 for area control (Choir
  nearest the caster, Gravemire nearest the centre), including a cap on how
  many enemies a lingering zone affects at once (Gravemire's slow).
- **Telegraph markers** for delayed areas (Gravemire ring, Carrion Bloom
  swell), sent to clients.
- **Ghoul summon unit** (`SummonId::Ghoul`): `SummonId` has no variants and
  `Summon` is not resolved today.
- **Pet AI:** follow the owner's target, avoid targets the owner has feared,
  fall back to the nearest enemy, return to owner; melee pathing at run
  speed.
- **Summons with their own max health** below 100% of the reference pool (Ghoul: 20%) and a fixed
  lifetime (20 s); summons die with their owner.
- **Summon cap per owner** with oldest-replaced rule, and a cap modifier
  (Gravetide: 4 → 6).
- **Per-target-hit summon with per-unit resource cost and minimum count**
  (Reaper's Crescent, two to three, bounded by its 3-enemy cap), as sketched
  in ABILITIES.md 4.4.
- **Secondary resource Souls** (new `Resource` variant, max 5, start 2,
  out-of-combat fade) alongside `Resource::Suffering`.
- **Resource gain triggers:** on DoT tick (every second tick), on pet hit,
  on own pet killed by an enemy, on successful purge, per enemy hit by an
  area (capped by the area's target cap).
- **Out-of-combat state and resource decay** (Suffering −5/s, Souls −1 per
  6 s).
- **Consume own summons** as a cost (Ossuary Mantle, Carrion Bloom) with a
  "requires at least one summon" check (Unleash the Starved).
- **Pet commands:** force all pets onto a target, pet attack-speed buff,
  send pets to guard an ally.
- **Conditional on a pet near the target** (Clutching Dead stun length).
- **Fear that breaks after a damage threshold** (15% damage after 0.5 s).
- **Diminishing returns per unit for area crowd control** (each unit hit by
  Choir of the Unburied or Gravemire tracks its own DR).
- **DamageTaken modifier limited to one damage category** (Pet +15%).
- **Absorb shields** scaled by consumed summons (Ossuary Mantle).
- **Immunity with self-lockout** (Sealed Phylactery: no damage, no new
  harmful effects, cannot act, early cancel, usable while stunned).
- **Dash with untargetability** along the ground path (Ashen Flight); remove
  roots on use.
- **Root/slow removal and immunity** (Funeral March), applied to the owner's
  pets as well.
- **Healing reduction** debuff, refreshed by pet hits (Hollow Brand).
- **Offensive purge** with priority order (absorb, then HoT, then buff).
- **Damage transfer** from an ally to summons (Grave Wardens, 40% split).
- **Interrupt schools:** define Shadow and Necromancy as separate lockout
  schools.
- **Universal CC break** (shared common ability).

## Open questions

- Is the Soul economy right? A full Soulwither gives 3 Souls per 12 s per
  target; in 2v2 two targets give 6, enough for a Crescent every 15 s
  cooldown.
  1v1 may starve; the minimum-two Ghouls rule on Crescent may need a third
  Soul source.
- Ghoul numbers: 20% health and 2% damage per 1.5 s (about 1.3% damage a
  second each, 4% a second for three) may make Ghouls either paper or the
  whole kit. Tune against the first area spells of other classes.
- Does the 10 m Crescent cone put a 30 m caster in too much danger, or is
  that the right price for the army? A longer cone (12 m) is the first knob.
- With Crescent at 15 s and Ghouls lasting 20 s, the steady army is about
  four Ghouls; is that enough, or should Ghouls last longer (25 s) rather
  than the cooldown coming down (area damage must stay at 15 s or more)?
- Should Ghouls count as targets for other classes' area caps? If they do,
  a Ghoul can soak a capped area hit meant for a player (nearest first);
  if not, caps should pick players before summons. **Proposed default
  (ADR 0110):** they count, nearest first, like any unit. Same question for
  the enemy's Suffering-style resource gains (free resource for melee).
  **Proposed default (ADR 0110):** a claw is a swing, so an enemy it
  strikes gains its swing-taken resource (`OnSwingTaken`).
- Should Gravemire's capped slow follow the three units it rooted, or any three
  enemies nearest the centre while the zone lasts (current text)?
  **Proposed default:** the three nearest the centre while the mire lasts.
- Fear breaking at 15% damage: should Ghouls refuse to attack any feared
  enemy, including fears from a partner? **Proposed default (ADR 0110):**
  yes: unordered, Ghouls leave alone any enemy under a control damage
  breaks, whoever cast it; Unleash the Starved may break a partner's, never
  the Necromancer's own.
- Is Clutching Dead's longer stun with a Ghoul too strong next to a
  6-Ghoul Gravetide where one is almost always adjacent? **Decided (the
  user, 2026-12-14):** 2.5 s, 3 s with a Ghoul beside the target.
  **Proposed default:** "beside" is within 5 m, past the melee reach a clawing
  Ghoul stands in (it stops just inside that reach, so the kit's 3 m held
  only for a Ghoul risen there).
- Should Sealed Phylactery stop Ghouls too, so it is a pure stall rather
  than a free 5 s of pet damage? **Proposed default:** no, the Ghouls fight
  on while it is sealed.
- Does the class need an execute after all, or is Hollow Brand plus
  Gravetide enough to finish through healing?
- Is Grave Wardens' damage transfer readable to the enemy (do they see
  their hits landing on Ghouls)?
- **Proposed defaults of slice 1 (2026-12-14, user to tune):** Sealed
  Phylactery is usable while stunned only (the kit's words), not while
  incapacitated or feared; Carrion Bloom's 40 m reaches the Ghoul (as the
  kit says) and its enemy target too (an enemy-target ability's range
  reaches its target); the bots' proof opponent is the Sunwarden (the
  Gladiator has nothing Rend the Ward may take); health
  30,000 (the reference); Dread Visitation's cast 1.8 s (1.75 s is no
  whole number of ticks); Reaper's Crescent aims along the facing; a claw
  counts for Suffering and Hollow Brand when it strikes (one a shield
  absorbs counts, one parried or refused by an immunity does not); Ossuary
  Mantle eats the nearest Ghouls first; Grave Wardens targets allies only;
  Rend the Ward gives a Soul only when it removes something; a Ghoul fights
  up to 40 m from its owner (Unleash the Starved's range) and idles 3 m
  from it; a guarding Ghoul takes its share within 10 m of the ally;
  Gravemire's ring and Carrion Bloom's swell show for their whole delay.
  The bot list (assets/data/bots/necromancer.toml) and every threshold in
  it are proposed.
- **Proposed defaults of slice 3 (2026-12-14, user to review):**
  - *Palette.* Shadow arts are bone over grave violet (`obsidian-10` to `-12`
    over `arcane-1` to `-3`), Necromancy soul-light teal (`teal-3` to `-5`
    over `teal-2`/`-3`, or bone over teal), Rend the Ward pale gold. The
    kit's icon briefs say violet for the Souls and the Ghouls' eyes; teal
    keeps the Necromancer apart from the Nightblade's violet. Violet
    everywhere instead?
  - *Ghoul look.* No model: the Ghoul is the placeholder summon body (its
    team's colour, 0.75 scale) with two faint teal eye motes, a short claw
    arc in bone and teal, and a soul-light burst as it rises.
    **Ghoul model (Meshy, ask):** a crouched, starved ghoul would need a
    paid Meshy generation and rigging; not called.
  - *Ghoul claw refreshing Hollow Brand.* The Hollow Host's refresh only
    flares the brand small on its bearer (Hollow Brand's `periodic` burst);
    the Necromancer does not flash or gesture for each claw. A recast of
    Hollow Brand on an already branded target in a tick one of its Ghouls
    claws it draws the same small flare instead of the cast.
  - *Ossuary Mantle.* Each Ghoul it eats streaks to the Necromancer as a
    bone ribbon, then bone plates circle the chest while the shield holds.
    A Ghoul spent by Carrion Bloom draws only the burst on the enemies it
    hits and its circle's glyph.
  - *Ledger of Souls* draws no look of its own: Soulwither's small burst on
    each pulse and the second-resource bar show the Souls.
  - **Soul flames display:** the kit wants five violet Soul flames above
    the resource bar, visible to enemies; Souls show on the existing
    second-resource bar for now (no pip style was added).
  - *Clips.* Every spell plays the cast gesture, Reaper's Crescent the
    strike (a scythe sweep), Ashen Flight and Funeral March none. Missing:
    a scythe sweep, a two-handed raising gesture (Gravetide, Grave Wardens),
    an ash dash and a march.
  - *Tooltips.* Soulwither's "every second pulse" names the Ledger of
    Souls' rule in words (a passive's `every_pulse` has no placeholder);
    Ossuary Mantle's shield reads "3,000 plus 2,400 per summon consumed,
    up to 7,200 more" (the shared wording for a per-summon shield, which
    read "at most 7,200" before review).
