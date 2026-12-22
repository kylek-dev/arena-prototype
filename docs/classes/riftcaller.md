# Riftcaller

**Role:** Caster · **Status:** Built and playable, 2026-12-14 (Phase 3
slices 1 and 3: steps a–c and e–g; icons, step d, in their own slice,
2026-12-17; see [Status](#status)). Proposal 2026-12-12 (revised: area limits). Numbers
proposed while the user slept are listed under Open questions, to confirm.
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

## Status

Built in Phase 3 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)
with the faster recipe (2026-12-14). What is implemented:

- **Data** (step a): [`assets/data/classes/riftcaller.toml`](../../assets/data/classes/riftcaller.toml)
  holds all 22 class abilities, Flux, the passives Restless Space and
  Brimming (with the hidden ability `brimming`), the Tear anchor, Rift Bolt
  as its attack and the guide, with the defaults taken while the user
  slept (see Open questions).
- **Behaviour tests and scenario** (step b):
  `crates/arena-sim/src/arena_riftcaller_tests.rs` covers every ability and
  the slice 1 rules; a scripted headless scenario
  (`crates/arena-headless/src/riftcaller.rs`) uses every ability.
- **Bots** (step c): [`assets/data/bots/riftcaller.toml`](../../assets/data/bots/riftcaller.toml)
  ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md)), with a
  proof against the Sunwarden and the default class. The class is playable.
- **Looks and clips** (step e; redrawn 2026-12-17 as the pilot of the
  second-generation spell visuals, [ADR 0130](../decisions/0130-spell-vfx-v2.md)):
  every ability, Brimming and the Tear draw a look of their own in
  [`assets/data/visuals.toml`](../../assets/data/visuals.toml) (its
  Riftcaller section: `[fx.*]` looks running `[emitters.rc-*]`), made of
  painted sprites, particles and mesh effects. Colours follow the icons
  (`/home/kskel/dev/pitborn-gen/icons/riftcaller/PROMPTS.md`): rifts are cold
  white-blue seams (`sky-7`/`-8` over `sky-2` to `-4`), its arcane fire a
  white core over an ember glow with gold sparks (Rift Bolt, Sundering
  Lance, Seam Collapse, Fold Shut, Seamrend, Brimming), Ashfall Breach
  rains ember over amber, and violet shows only inside a Tear. The roles
  read apart by shape: damage burns (fire, sparks, flares), control binds
  the target (cracks, rings, a shell, a veil), defences wrap the caster
  (plates of broken glass, stitches), moves go through a cut in space,
  utility marks ground or ally (circles, a dome, panes, a shatter).
  - *Rift Bolt*: a knot of fire gathers in the palm and a cold cut opens
    ahead of it; a white-hot dart in a rag of flame; a short punch of fire
    out behind the target, six straight white cuts splitting past it, a
    thin grey puff and falling embers, all gone in a second.
  - *Score the Air*: one clean white-blue slash of the hand, the air bending
    behind it; the Tear is cut open where it points.
  - *Sundering Lance* (ADR 0132): a burning rip torn upright between the
    hands as the 2 s cast fills; a white-hot spear trailing fire; a short
    flash, then burnt orange fire, dark glass and stone out behind the
    target, cold smoke, and a molten crack along the floor; frayed ember
    seams at the chest while Unravelled lasts.
  - *Seam Collapse*: for its 0.4 s each Tear swells and blazes, its true
    5 m marked on the floor in its owner's side's colour while dust, grit
    and cinders are dragged in across it; then it is crushed to one burning
    line that bursts outward in glass and stone and leaves the floor split;
    a smaller snap on each one caught, dust where they were dragged.
  - *Seamrend*: the caster splits open along one tall white line, fire and
    sparks thrown off it and a wave of bent air going out; then three tall
    bright seams stand open round the body and turn slowly, each in its own
    glow, over a cracked floor with low smoky licks, for the 12 s. The legs
    stay in view.
  - *Ashfall Breach*: a ragged black wound tears open in the air over the
    circle, fire smouldering deep inside it and smoke boiling out; burning
    rock, black ash and rags of fire fall out of it for the 4 s, the floor
    cracking with heat where they land. The side-coloured ring is the clean
    line at the true 4 m edge, a burnt line smouldering just inside it. Each
    second a fall of fire comes down on each enemy struck.
  - *Fold Shut*: while the 1 s cast fills, tall cold tears and bent panes
    of air draw in on the target from all round; then space snaps shut
    along one thin upright line of white light through it, fire shearing
    off its edges; a thread of light hangs a moment over the split floor.
  - *Unthread*: a hair of white light drawn tight from the hand to the
    target, the thinnest, fastest flight of the kit; the cast is cut across
    by one frayed level line, chips of black glass off it and its threads
    thrown loose, the line tearing away behind. The lockout itself draws no
    mark (it is no aura).
  - *Pocket Fold*: a crystal falls in on the target and locks; it stands
    in a crystal of cracked, dirty black glass with holes in it,
    splinters hanging off it and a point over its head, for the 3 s stun,
    the loudest mark of the kit's control. Who is inside stays clear.
  - *Elsewhere*: nothing flies: glass slivers and bent air gather small
    between the hands while a ragged black tear draws in round the target
    as the 1.7 s cast fills; the hands clench and it snaps shut. The target
    stands half in the torn dark, broken glass round its edge, while
    incapacitated.
  - *Soundless Rift*: big black glass thorns slam in round the shoulders,
    points to the throat, and a torn dark gag shuts over the mouth. The
    broken collar, cold at its edges with dead air dark behind the head,
    shows the 3 s silence from afar; the eyes stay clear.
  - *Stretched Mile*: the floor from caster to target is pulled into one long
    dark seam that fades where it lies; while slowed, dark seams with thin
    lit cracks lie drawn out ahead of the target, the way it faces.
  - *Repulse Seam*: a black seam tears open on the caster and a ragged front of
    black glass and dark dust runs out through the whole 6 m, bent air
    with it, cracks lighting across the floor; those thrown trail torn
    glass and dust, and a broken ring drags at their feet while slowed.
  - *Misplace*: a wound of black glass snaps open and shut on the enemy
    where it stood, and the Tear shuts behind it as it comes out, dust and
    broken glass drawn in at the one and thrown out at the other; split
    floor and standing glass about its feet while rooted.
  - *Interstice*: the air breaks and the caster stands before a ragged black
    hole in it, plates of dark glass with thin cold edges standing out all
    round and slivers hanging about the body: "cannot be hit" from either
    side. It always lies behind the body, never over it. As it ends the
    hole falls in on itself and the plates snap and drop.
  - *Warp Mantle*: one cut drawn round the caster, from which three
    knapped blades of rough black glass open and turn for the 8 s, no two
    alike, low and narrow with wide gaps between them: guarded, not sealed. They shatter when it ends or is
    taken.
  - *Reknit*: a small dark jagged wound on the body, pulled shut by four short
    bright stitches one after another, smaller on each pulse; the scar
    glimmers faintly while it heals over time. Nothing circles the body.
  - *Stepthrough*: the same going through, on the caster.
  - *Frictionless*: a thin ring slips out across the floor; two cold arcs skim
    round the feet for the 5 s, glints left lying on the stone behind.
  - *Pare Away*: a flat white crescent, thin as paper; a husk of black
    glass opens off the target in three rough leaves and breaks up, slivers
    falling. Draws only when it takes something.
  - *Crossing Seam*: the air tears open behind each of the two, plates and
    splinters of glass breaking off and grit dragged along between them,
    gone in half a second; two leaning splinters of dark glass go round the
    ally while it takes less damage.
  - *Bent Haven*: the floor broken up in slabs of glass along the true 5 m
    edge, and faint ragged panes of it standing round, the middle of the
    floor left clear; two low splinters and a few
    rising flecks about each unit it holds. It comes together piece by
    piece as it opens; as it ends panes and slabs break up and drop.
  - *Brimming*: power held in: dim seams breathing on the chest, the back
    and the forearms, a warm light on the body and a few slow embers. No
    flames, and nothing over the face; the quietest of the kit's fire looks.
  - **Tears** ([ADR 0136](../decisions/0136-the-tear.md)): each hangs as a
    slim wound of broken black glass, as tall as a player, a violet starlit
    night with mist inside it that has depth as the camera moves; its razor
    edge, the glow under it and four short cracks in the floor are its
    side's colour (teal for the viewer's team, ember for the other);
    splinters hang about it and dust drifts in. Every viewer sees every
    Tear.
  Every spell plays the Cast clip but Stepthrough and Frictionless (no
  clip; the run plays from the movement). The Riftcaller holds nothing (a
  caster with no weapon of its own). **Flux's bar marks 80** (Brimming's
  threshold). Try them in the VFX lab: `?vfxlab=riftcaller` on the web
  build, or `cargo run -p arena-proclab -- --vfx-lab riftcaller --window`;
  `--vfx-lab sundering-lance --film DIR` films one look (ADR 0130).
  Pending human review.
- **Tooltips and guide** (step f): every tooltip is a template filled from
  the data, its numbers included (eleven placeholders added for anchors,
  cast gains, zone rules, thresholds and ability changes,
  [ADR 0121](../decisions/0121-tooltips-from-data.md)'s amendment); a page
  test snapshots every filled tooltip
  (`tests/domain/riftcaller-tooltips.test.ts`). The in-game guide
  ([ADR 0124](../decisions/0124-class-guide.md)) was checked against the
  data (`checked = true`): its Resource line lists every Flux gain, the
  drain and every spender's cost, and `the_riftcaller_guide_matches_its_data`
  fails when a retune leaves a typed number stale. Pending human review.
- **Icons** (step d): 25 of 25 painted, none pending: the 22 abilities,
  the passives Restless Space and Brimming and the class emblem (a slender
  knife whose edge has just cut the air open), which the class picker and
  the guide header show. All were made with Meshy's image-to-image
  (nano-banana-2-1) from prompts written to the style brief, with the same
  three style references as the other classes' icons
  ([assets/README.md](../../assets/README.md), Riftcaller icons). Pending
  human review.

Not built: the Riftcaller's own clips, and
Brimming's crackle sound (see Open questions).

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
Tear. Seam Collapse uses all of them, but still catches at most 3 enemies.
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
- **Area damage (2 of 1–2):** Seam Collapse (15 s, max 3 enemies), Ashfall
  Breach (40 s, max 3 enemies).
- **Area crowd control (3 of 0–3):** Seam Collapse (pull, max 3), Repulse
  Seam (knockback and slow, max 3), Bent Haven (enemy slow, max 3).
- **Team zone (1 of at most 1):** Bent Haven (counted as area crowd control
  because it slows enemies).

Score the Air no longer deals damage; it only places a Tear and builds Flux.

## Abilities

**Numbers:** the amounts below are the design intent, written as
percentages of the 30,000 reference pool. The source of every number in
play is [`assets/data/classes/riftcaller.toml`](../../assets/data/classes/riftcaller.toml)
(the bots' thresholds in [`assets/data/bots/riftcaller.toml`](../../assets/data/bots/riftcaller.toml);
shared rules such as the global cooldown, diminishing returns and control
breaks in [`combat.toml`](../../assets/data/combat.toml)): tune there, not
here. The data matches this file as of 2026-12-14, with the differences
listed under Open questions; where they ever differ, the data is what
plays.

### Damage & Burst

### Rift Bolt
- **Category:** Filler / Builder
- **Cast:** 1.5 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 15 Flux
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** 2,100 Arcane damage (7%; proposed, to confirm: was 10%).
  School: Arcane. This adopts the test kit's Rift Bolt. As a class builder
  its damage drops, its 2 s cooldown and 35 resource cost are removed, and
  its range grows from 12 m to 30 m. It is the class's attack input
  (basic attack). Its data id is `riftcaller_rift_bolt`: the test kit keeps
  `rift_bolt`.
- **Dispel:** None (nothing lasts).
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
- **Dispel:** None (the Tear is no aura; enemies cannot close it, proposed, to confirm).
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
- **Effects:** 24% Arcane damage. Applies **Unravelled** for 8 s: the target
  receives 25% less healing. School: Arcane.
- **Dispel:** None: Unravelled is a healing reduction (proposed, to confirm).
- **Use:** the main hit that forces a defensive. Cast it into a stun or
  incapacitate on the healer so Unravelled lands.
- **Icon brief:** a long lance of folded space, violet core and amber
  burning tip, splitting a dark background in two.

### Seam Collapse
- **Category:** Core Spender / Hard-Hitter (secondary: Pull, area)
- **Cast:** instant · **Cooldown:** 15 s · **GCD:** normal
- **Cost:** 30 Flux
- **Range / target:** Self (acts on all of the caster's Tears; no range limit)
- **Area:** around each Tear 5 m; at most 3 enemies in total across all
  Tears (area damage and area CC cap), nearest to a Tear first;
  telegraphed. Tears flare for 0.4 s before they collapse, and Tears are
  always visible.
- **Effects:** After 0.4 s, every Tear collapses. Up to 3 enemies within
  5 m of a Tear take 14% Arcane damage and are pulled to that Tear's centre.
  A unit near two Tears is hit once, by the nearest. The pull uses
  Displacement DR per unit: a second displacement within the window pulls
  half as far, a third does not move the unit (the damage still lands).
  All Tears are consumed, even during Seamrend with 3 Tears out. School:
  Rift.
- **Dispel:** None (nothing lasts).
- **Use:** pull a melee back off your healer onto a Tear you placed
  earlier, or catch three enemies standing near your Tears. The pull is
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
- **Effects:** For 12 s: +20% Arcane damage done (not Fold Shut's,
  proposed, to confirm), Flux costs halved,
  maximum Tears 3, and Score the Air's cooldown drops to 4 s. A visible
  aura: the caster's outline splits into bright seams. School: Rift.
- **Dispel:** Magic (a buff: every Rift and Arcane effect is Magic, Seamrend included; proposed, to confirm).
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
  1 s, enemies inside take 4% Arcane damage every 1 s for 4 ticks (16%
  total). No crowd control. School: Arcane.
- **Dispel:** None (nothing lasts).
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
- **Effects:** 5,000 Arcane damage (about 17%; proposed, to confirm: was
  20%). If the target dies within 1 s, the 30 Flux is refunded. Seamrend's
  and Brimming's bonuses do not raise it (proposed, to confirm). School:
  Arcane.
- **Dispel:** None (nothing lasts).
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
- **Dispel:** None (the lockout is no aura).
- **Use:** stop a big heal or a hard CC cast. A long cooldown, so save it.
- **Icon brief:** a glowing thread pulled loose from a spell sigil, the
  sigil unravelling in violet strands.

### Pocket Fold
- **Category:** Hard Stun
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 20 m, Enemy
- **Area:** single target
- **Effects:** The target is folded into a pocket of space: **Stun** 3 s
  (stun DR; proposed, to confirm: was 4 s). It can still take damage. School: Rift.
- **Dispel:** Magic (crowd control).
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
  4 s (incapacitate DR; any damage breaks it; proposed, to confirm: was
  6 s). No cooldown. School: Rift.
- **Dispel:** Magic (crowd control).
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
- **Dispel:** Magic (crowd control).
- **Use:** a second stop for casts after Unthread, or a chain into Elsewhere
  or Pocket Fold.
- **Icon brief:** an open mouth behind a thin violet seam, with sound waves
  cut off at the seam's edge.

### Stretched Mile
- **Category:** Snare / Slow
- **Cast:** instant · **Cooldown:** 12 s (proposed, to confirm: was none) · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** The space around the target stretches: 50% movement slow for
  6 s (proposed, to confirm: was 8 s). School: Rift.
- **Dispel:** Magic (a slow).
- **Use:** keep a melee from reaching you, or keep a caster from reaching a
  pillar.
- **Icon brief:** a running figure on a road that stretches into the
  distance, with warped violet perspective lines.

### Repulse Seam
- **Category:** Root / Knockback / Pull (secondary: Snare, area)
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** normal
- **Cost:** none
- **Range / target:** Self
- **Area:** around caster 6 m; at most 3 enemies, nearest first; not
  telegraphed (instant peel; the long cooldown makes up for it)
- **Effects:** Space bursts outward. Up to 3 enemies within 6 m are knocked
  back 6 m away from the caster and slowed 50% for 3 s. The knockback uses
  Displacement DR per unit (second within the window: 3 m; third: no
  movement); the slow is shorter than Stretched Mile's and, like other
  slows, has no DR. Each enemy moved grants Flux through Restless Space.
  School: Rift.
- **Dispel:** Magic (the slow).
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
  is consumed, and stands on the ground there, also out of a jump. It is then **Rooted** 2 s (root DR). Line of sight is
  checked from the caster to the target only. The teleport counts as a
  displacement (Displacement DR): at the second step the target lands
  halfway to the Tear, at the third it does not move and the Tear is not
  consumed; the root still applies under its own DR. School: Rift.
- **Dispel:** Magic (the root).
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
- **Dispel:** None.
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
- **Dispel:** Magic (a buff, proposed, to confirm; enemies cannot target it); its own slow None.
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
- **Dispel:** Magic (a buff).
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
- **Effects:** Heals 2,520 at once, then 420 every 1 s for 4 s (1,680
  total, a heal over time): 30% less than the proposal's 12% and 2% a
  second (proposed, to confirm). School: Rift.
- **Dispel:** Magic (the heal over time).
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
  walls. Either way it lands on the ground, also mid-jump. It can be used
  while rooted and removes roots. School: Rift.
- **Dispel:** None (nothing lasts).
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
- **Dispel:** Magic (a buff).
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
- **Effects:** Removes the target's Magic absorb shield if it has one, or
  else one Magic buff chosen at random (Magic only, proposed, to confirm).
  School: Arcane.
- **Dispel:** None (nothing lasts).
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
- **Effects:** The caster and the ally swap places, both on the ground,
  also mid-jump. The ally takes 25% less damage for 4 s. School: Rift.
- **Dispel:** Magic (the ally's buff).
- **Use:** pull a healer out of a melee's reach by taking their spot, ideally
  with Warp Mantle or Repulse Seam ready.
- **Icon brief:** two figures crossing through a single violet seam in
  opposite directions, outlined in white and amber.

### Bent Haven
- **Category:** Teammate Peel / External Utility (area)
- **Cast:** instant · **Cooldown:** 120 s · **GCD:** normal
- **Cost:** none
- **Range / target:** 30 m, Ground
- **Area:** ground circle 5 m, zone 6 s; the kit's one team zone; it
  reaches at most 3 allies and 3 enemies at a time (a cap a side, proposed,
  to confirm), nearest to the centre first; telegraphed (a visible dome of
  bent light for its whole duration)
- **Effects:** Up to 3 allies inside take 20% less damage. Up to 3 enemies
  inside move 40% slower (weaker than Stretched Mile's 50%; slows have no DR).
  Neither effect stays after the unit leaves the zone. Because it slows
  enemies, it counts as area crowd control. School: Rift.
- **Dispel:** Magic (the allies' buff and the enemies' slow while inside).
- **Use:** a safe spot for a teammate who has used their defensives, or for
  your team during the enemy's burst.
- **Icon brief:** a shallow dome of warped space over stone, with figures
  inside slightly blurred and protected.

## Passives

### Restless Space
- **Category:** passive (resource rules)
- **Effects:** Each enemy the Riftcaller moves with Repulse Seam, Seam
  Collapse or Misplace grants 8 Flux, at most 24 per ability use (the area
  crowd control cap is 3 enemies, so the 24 never binds on its own). A unit counts only if it actually moves:
  a half-distance move under Displacement DR still grants 8, but a unit
  that does not move (third displacement, or immune) grants nothing.
- **Use:** displacement feeds damage, so the control plays and the damage
  plays share one rhythm.
- **Icon brief:** small amber motes drifting from a displaced figure toward
  a violet rift.

### Brimming
- **Category:** passive (resource threshold)
- **Effects:** While Flux is 80 or more, Sundering Lance and Seam Collapse
  deal 15% more damage (Fold Shut not, proposed, to confirm). The caster takes 1% Arcane damage a second,
  which cannot kill it (it stops at 1 health). A visible crackling aura shows the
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
- **Area target caps:** nearest-first caps per use (Seam Collapse 3 across
  all Tears, Repulse Seam 3, Ashfall Breach 3 per tick) and per zone at a
  time (Bent Haven: 3 allies and 3 enemies, a cap a side).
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
- **Offensive purge:** remove an absorb, or else a random buff (Pare Away).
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

### Slice 1 decisions and proposed defaults (2026-12-14, to confirm)

The orchestrated slice 1 applied these, each proposed and for the user to
confirm:

- Rift Bolt 2,100 (was 3,000), the attack input (basic attack); range 30 m.
- Stretched Mile: 12 s cooldown, 6 s slow.
- Elsewhere: 4 s incapacitate, no cooldown.
- Pocket Fold: 3 s stun.
- Reknit 30% lower: 2,520 at once and 420 a second for 4 s.
- Fold Shut 5,000.
- Interstice slows its caster 50%; that slow is undispellable (None).
- Dispel: every Rift and Arcane effect is Magic, Seamrend included;
  Unravelled is None.
- Enemies cannot close Tears.
- Seamrend and Brimming both apply to Sundering Lance and Seam Collapse
  (they multiply); Fold Shut takes neither.
- Bent Haven: 3 allies and 3 enemies at a time (a cap a side, `per_side`
  in the data, an engine addition).
- Pare Away: a shield first, else one random buff; Magic only.
- Restless Space: at most 24 Flux a use (3 enemies of 8). The cap never
  binds: each of its abilities moves at most 3 enemies (Seam Collapse's
  and Repulse Seam's area caps, Misplace's single target), so it states
  what the area caps already give.
- Misplace is under the Displacement diminishing returns.
- Ashfall Breach stays an area spell.
- Damage-taken modifiers add up, then the engine's limit (−90% to +200%,
  `combat.toml` `modifier_limits`) applies: Bent Haven (20%), Warp Mantle
  (30%) and Crossing Seam (25%) together lower damage taken by 75%, but
  only with two Riftcallers: Crossing Seam guards another unit, never its
  caster. One Riftcaller reaches 50% on itself (Bent Haven and Warp
  Mantle) and 45% on an ally (Bent Haven and Crossing Seam).
- A unit's own damage never breaks or wears down the controls on it, for
  every class: Brimming's burn leaves a stun or incapacitate on the
  Riftcaller as it is. And its own damage-done changes do not raise the
  damage it deals itself: Seamrend does not raise Brimming's burn.
- Score the Air's Flux comes as it is cast (a gain rule on completion),
  since a ground ability's own gain counts the units it reaches.
- Ashfall Breach's first pulse lands 1 s after the cast (the zone's first
  interval), with no separate telegraph delay.
- Health 30,000 (300 per 1%).

- The bot proof plays the Sunwarden and the default class: against the
  Sunwarden alone Fold Shut never fires (no run brings it below 30%), so
  the execute is proved against the default class. To confirm or replace.

### Slice 3 proposed defaults (2026-12-14, to confirm)

Taken while the user slept, each proposed and for the user to confirm or
change ([UI-REVIEW.md](../UI-REVIEW.md) lists where to see them):

- *Palette.* Rifts are cold white-blue (`sky-7`/`-8` over `sky-1` to
  `-4`) and its arcane fire white or ember over ember (`ember-3` to `-5`);
  Ashfall Breach ember over amber (`ember-5` over `gold-3`). The kit's
  Identity and icon briefs say violet-white seams burning in amber; violet
  is kept only in the Tear's glow (`arcane-4`), so the Riftcaller stays
  apart from the Nightblade's violet and the Necromancer's grave violet.
  Violet seams everywhere instead?
- *Tears.* No model: the shared anchor sliver, its edge in the viewer's
  side colour (teal own, ember enemy, as before), a white-blue core in the
  Tear's look turned 45° inside it (no shared plane, so no flicker) and
  three sparks drifting about it; a flaring Tear grows and brightens as
  before. Seen at full brightness by both teams at any distance (the Open
  question above stays open; full visibility is the counterplay).
  **Tear model or effect (ask):** a hanging seam of light would be its own
  effect or a Meshy-free procedural mesh; not built.
- *Seam Collapse's ring.* While Tears flare, Seam Collapse's glyph burns
  at its 5 m radius round each flaring Tear, at its warning brightness
  (the kit's "step out of 5 m"). Tears flare only for Seam Collapse.
- *Brimming.* The hidden ability names a look, so its aura crackles
  (quick ember sparks about the head and shoulders) while Flux is 80 or
  more; its 1% burn ticks draw nothing more. **Flux bar mark:** Flux is the
  Riftcaller's only resource, so it sits on the first resource bar, not
  the second; a notch at 80 (any class's threshold passive marks its
  resource's bar, read from the data: the Sunwarden's bar now marks White
  Heat's 60 Zeal too) lights once Flux reaches it.
- *Restless Space* draws no look of its own: the knockback and pull
  ribbons, Misplace's streak and the Flux bar show it.
- *Bent Haven.* One look for both sides: its glyph in the 5 m ring and a
  few motes at the waist of every unit it holds, ally or enemy (the
  aura's dispel colour option still tells buff from debuff).
- *Clips.* Every spell plays the cast gesture; Stepthrough and
  Frictionless none (no step or sprint clip). Missing: a **rift tear**
  (two hands pulling the air apart: Score the Air, Seamrend, Misplace), a
  **push** (Repulse Seam), a **step through** (Stepthrough) and a **slide**
  (Frictionless).
- *Tooltips.* Score the Air says "more during Seamrend" (the raised cap
  is Seamrend's own `{anchor_cap}`); Fold Shut's "If it dies within a
  second, the Flux comes back" was dropped, since the page already adds
  "Its cost comes back if its target dies within 1 s" from the data. A
  ground spell that only opens an anchor shows no radius or Area fact
  (Score the Air: "Ground target."). Pare Away's purge is in words ("takes
  a Magic shield first; otherwise one random Magic buff", a page test keeps
  its data to that). Interstice names each part's dispel type ("for 4
  seconds (Magic) … 50% slower (undispellable)"), and a facts block whose
  auras differ in type says what each covers ("Magic (immunity), Cannot be
  dispelled (slow)"; the Sunwarden's Slagburn now reads "Magic (damage over
  time), Cannot be dispelled (healing reduction)").
- *Guide.* "Every 2 minutes" is Seamrend's cooldown; "with 2 Tears out"
  and the burst order are the kit file's advice, not data.
