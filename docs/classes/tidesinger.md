# Tidesinger

**Role:** Healer · **Status:** Built and playable, 2026-12-14 (Phase 3
slices 1 and 3: steps a–c and e–g; icons, step d, in their own slice,
2026-12-17; see [Status](#status)). Proposal 2026-12-12 (revised:
area limits). Numbers and decisions proposed while the user slept are
listed under Open questions, to confirm.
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

## Status

Built in Phase 3 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)
with the faster recipe (2026-12-14). What is implemented:

- **Data** (step a): [`assets/data/classes/tidesinger.toml`](../../assets/data/classes/tidesinger.toml)
  holds all 22 class abilities, Cadence, the passive Call and Response (an
  `OnBeat` gain rule), Saltlash as its attack and the guide, with the
  defaults taken while the user slept (see Open questions). The numbers there are the source; the percentages below are
  the design, at 300 health per 1%. No new engine mechanic was needed:
  Tide and Song were already schools, Water a damage category, and the
  channel, zone, displacement, cleanse and immunity rules were built in
  Phase 1 with this kit's shapes.
- **Behaviour tests and scenario** (step b):
  `crates/arena-sim/src/arena/tidesinger_tests.rs` covers every ability,
  the beat and the decisions; a scripted headless scenario
  (`crates/arena-headless/src/tidesinger.rs`) uses every ability.
- **Bots** (step c): [`assets/data/bots/tidesinger.toml`](../../assets/data/bots/tidesinger.toml)
  ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md)), with a new
  `OnBeat` condition (the rule's spell would land on the beat), and a proof
  against the Necromancer in 1v1 and 2v2. The class is playable.
- **Looks and clips** (step e, redone 2026-12-30): every ability and the open
  beat draw a look of their own in `assets/data/visuals/tidesinger/`
  ([ADR 0225](../decisions/0225-sea-water.md)); see [Looks](#looks). While
  Brimwater or Rolling Breaker is cast, its 8 m ring or 18 m strip lies on the
  ground in the side's colour
  ([ADR 0102](../decisions/0102-telegraphs-and-ground-zones.md)). The beat is
  drawn for every viewer (`[tempo]`,
  [ADR 0108](../decisions/0108-resource-systems.md)). Cadence's bar is
  cerulean (`cerulean-1`) and marks 10, the least any spell costs (Saltmouth).
  Every spell plays the Cast clip but Wavecrest Glide, Flowing Stride and Sink
  Beneath (no clip). The Tidesinger holds a bell staff. Accepted 2026-12-31.
- **Sounds** (2026-12-30): every ability, planned in
  `scripts/audio/plans/tidesinger.toml`
  ([ADR 0135](../decisions/0135-game-audio.md)). Chosen by measurement,
  accepted by the user 2026-12-31.
- **Tooltips and guide** (step f): every tooltip is a template filled from
  the data, its numbers included (seven placeholders added for a zone's
  lingering slow, pull and dispel, a broken shield's speed, and a
  cleanse's reward per effect, [ADR 0121](../decisions/0121-tooltips-from-data.md)'s
  amendment). A page test snapshots every filled tooltip
  (`tests/domain/tidesinger-tooltips.test.ts`). The in-game guide
  ([ADR 0124](../decisions/0124-class-guide.md)) was checked against the
  data (`checked = true`): its Resource line carries Cadence's start,
  Lilting Rill's gain, the beat and the decay, and
  `the_tidesinger_guide_matches_its_data` fails when a retune leaves a
  typed number stale. Pending human review.
- **Icons** (step d): 24 of 24 painted, none pending: the 22 abilities,
  the passive Call and Response and the class emblem (a spiral conch with
  a mother-of-pearl mouth), which the class picker and the guide header
  show. All were made with Meshy's image-to-image (nano-banana-2-1) from
  prompts written to the style brief, with the same three style references
  as the other classes' icons ([assets/provenance/icons-tidesinger.md](../../assets/provenance/icons-tidesinger.md),
  Tidesinger icons); Hollow of the Wave was remade once. Pending human
  review.

Not built: the Tidesinger's own clips and a beat tell on the page (see Open
questions).

**Numbers:** the amounts below are the design intent, written as
percentages of the 30,000 reference pool. The source of every number in
play is [`assets/data/classes/tidesinger.toml`](../../assets/data/classes/tidesinger.toml)
(the bots' thresholds in [`assets/data/bots/tidesinger.toml`](../../assets/data/bots/tidesinger.toml);
shared rules such as the global cooldown, diminishing returns and control
breaks in [`combat.toml`](../../assets/data/combat.toml)): tune there, not
here. The data matches this file as of 2026-12-14, with the differences
listed under Open questions; where they ever differ, the data is what
plays.

## Looks

Real sea water: heavy, cold, black-green in its depth and dirty white where it
breaks, with silt, salt and shell in it, and runoff that drains away over the
stones. No clean blue light, no jelly, no bubble round a body. The song shows
in what it does to water: drops jump, fog thickens, a drowned bell comes down.
What helps rises from the floor and runs down the skin; what harms comes from
the side or from above and stays as salt. Water that heals is
lighter and has more foam than water that harms; none of it glows. What lasts
on a body is open: no closed band of water stands round anybody.

| File | Looks |
|---|---|
| `water.toml` | Mounting Swell, Sunken Bell, Rolling Breaker, Dragging Eddy |
| `heals.toml` | Lilting Rill, Brimwater, Floodtide Canticle, Drawn Ashore, Freshet |
| `walls.toml` | Breakwater Veil, Hollow of the Wave |
| `song.toml` | Saltlash, Drowned Note, Shoalsleep Air, Saltmouth, Spindrift Ring |
| `body.toml` | Sink Beneath, Nacre Mantle, Wavecrest Glide, Flowing Stride, Clearwater Rinse, Clearing Refrain, the open beat |

| Ability | Outline | Matter | Size | Beats |
|---|---|---|---|---|
| Lilting Rill | runs of water on the body | thin foamy water | the skin and clothes | a low wave laps at one foot at each beat; runs climb the skin; let go |
| Mounting Swell | swell to chest | dark water, foam | 1.6 m wide | stands up round the singer's feet; lifts round the ally, falls; drains |
| Brimwater | mound over the feet | welling water | 8 m circle | the circle fills; wells up over the feet of each one healed; seeps away |
| Floodtide Canticle | low swells to each ally | rolling water, foam | knee high | water wells up under the singer; at each pulse a swell runs from the singer to each ally and laps up on that side; sinks |
| Breakwater Veil | two waves standing, gaps between | heavy water, foam | thigh high | slam up; stand on two sides, drops running off the body; fall outward |
| Drawn Ashore | wave behind ally | one wide breaker | 2.6 m wide | rears on one side; carries the ally in; breaks low and drains |
| Saltlash | thrown wet rope | brine, then salt | 3 to 4 m long | cracks out; bursts on the chest; salt dries white on the legs, to the hips, while slowed |
| Drowned Note | drops along line | jumping drops, foam | knee high | drops jump in a line to the enemy; the water bursts at the feet, foam out of the throat; gone |
| Sunken Bell | bell over head | verdigris, sea water | 1 m bell | drops; hangs and pours while stunned; lifts off |
| Shoalsleep Air | fog at knees, shoulders | sea fog, slow water | 1.5 m wide | gathers; lies low and slow while they sleep; blows off |
| Saltmouth | white head | crust of salt | face, throat, shoulders | grows on; stays while silenced; crumbles |
| Dragging Eddy | wheel of furrows | foam, grit | 7 m circle | breaks open; turns inward; goes down the middle with a spout |
| Spindrift Ring | wall of spray | spray, foam | out to 8 m | leaps up; tears outward as mist; breaks on each victim |
| Rolling Breaker | one level wave | tons of water | 4 m wide | rears; runs the strip; breaks on the first body |
| Sink Beneath | dark figure, ragged pool | deep still water | 2.5 m pool | goes under; stands dark in the pool; comes up |
| Nacre Mantle | overlapping shells | old mother-of-pearl, silt | chest, back, shoulders, upper arms | close over the body; stay; break loose and fall |
| Freshet | wave heaving up one side | spring water, spray | waist to chest | heaves up, a lesser one opposite; thrown off the body, gone to spray; wet stones |
| Wavecrest Glide | crest under feet | small breaker | 2 m wide | picks up; carries; collapses at the stop |
| Flowing Stride | wet footprints, spray behind | fast shallow water | feet, wake | breaks loose; prints and spray thrown back; lets go |
| Clearwater Rinse | bucket from above | one sheet of water | head to floor | drops; washes down; dirt runs off |
| Clearing Refrain | rods of rain | hard short rain | 1.5 m each | falls on each one it cleansed; wets the floor; stops |
| Hollow of the Wave | wave over head | one standing breaker | 2.5 m high | rears at the ally's left; hangs; falls |
| The open beat | wet jumping stones | film of water | under the feet | as long as the beat is open |

The controls are told apart by where they sit: a stun has the bell over the
head and a body stopped dead, sleep has fog at the knees and off the shoulders,
silence a white head, a slow white legs (Saltlash) or water at the shins
(Dragging Eddy).

The water is a paint of its own on shapes made in code
([ADR 0225](../decisions/0225-sea-water.md)). Nothing turns with the camera
([ADR 0221](../decisions/0221-effects-stand-in-the-world.md)).

What they cost, timed on 2026-12-30 with `arena-proclab --vfx-lab
sundering-lance --bench` (1920x1080, through WSL's OpenGL) with scenes of this
class added for it and not kept. All six fighters cast the spell at once,
every 7 s. Milliseconds a frame more than with nobody casting, the mean over
the 7 s, one run each while other work ran on the computer (differences of
0.3 or less are noise):

| Six at once | Game's own work | Renderer | Card |
|---|---|---|---|
| Dragging Eddy | -0.1, now 0.2 | 0.2, now 0.1 | 0.4, now 0.9 |
| Hollow of the Wave | 0.2, now 0.3 | 0.2, now 0.1 | 0.2, now 0.2 |
| Breakwater Veil | 0.1, now 0.3 | 0.1, now 0.1 | 0.2, now 0.1 |
| Nacre Mantle | now 0.3 | now 0.1 | now 0.1 |
| Floodtide Canticle | 0.4, now 0.2 | 0.6, now 0.1 | 0.4, now 0.1 |
| Rolling Breaker | 0.2, now 0.1 | 0.3, now -0.1 | 0.1, now 0.2 |
| Spindrift Ring | 0.1, now 0.1 | 0.1, now 0.0 | 0.1, now 0.1 |

The shapes are bent on the processor each frame. The first version of the
water took 2.1 for six eddies: it worked out each face's distance again at
every comparison while sorting them from far to near. It now sorts in 128
steps and does not sort lying water. Breakwater Veil lost its wet skin, which
drew the body a second time (1.3 for the renderer) and was hardly seen. One
Hollow of the Wave adds 0.1, 0.1 and 0.1. The browser was not timed.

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
- **Area crowd control (3 of 0–3, cap 3 enemies; Spindrift Ring 2):**
  Rolling Breaker (line push), Dragging Eddy (slow zone and pull),
  Spindrift Ring (knockback of the 2 nearest).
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
- **Dispel:** Magic (the heal over time; proposed, to confirm).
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
- **Dispel:** None (nothing lasts).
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
- **Dispel:** None (nothing lasts).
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
- **Dispel:** None (nothing lasts).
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
- **Range note:** allies only, never herself (proposed, to confirm).
- **Effects:** Tide school. Absorb shield of 18% for 8 s. When the shield
  is fully consumed, the ally gains 30% movement speed for 3 s.
- **Dispel:** Magic: the shield and its speed (proposed, to confirm).
- **Use:** instant protection between major cooldowns; the speed burst
  helps the ally escape the attacker that broke it.
- **Icon brief:** a curved wall of water shielding a small figure, spray
  bursting off its face, steel blue.

### Drawn Ashore
- **Category:** Emergency Save (secondary: Pull)
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** normal
- **Cost:** 15 Cadence
- **Range / target:** 30 m, Friendly (not self); only usable when the ally
  is strictly below 30% health (proposed, to confirm)
- **Area:** single target
- **Effects:** Tide school. Heals 20%, then a wave carries the ally up to
  10 m toward the Tidesinger over 0.5 s (stops at walls and obstacles).
- **Dispel:** None (nothing lasts).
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
- **Effects:** Tide school. 8% Water damage and 30% slow for 2 s (proposed,
  to confirm: was 3 s).
- **Dispel:** Magic: the slow (proposed, to confirm).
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
- **Dispel:** None (the lockout is not an aura).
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
- **Dispel:** Magic (proposed, to confirm).
- **Use:** lands on the kill target so they cannot use defensives during
  her partner's burst, or on a melee to buy a free cast.
- **Icon brief:** a barnacled bronze bell underwater with rings of sound
  rippling out, murky green, ominous.

### Shoalsleep Air
- **Category:** Long-Duration CC
- **Cast:** 1.7 s cast (proposed, to confirm: 1.75 s is not a whole number
  of ticks) · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 5 Cadence
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** Song school. Incapacitate 6 s (proposed, to confirm: was
  7 s; any damage breaks it;
  Incapacitate DR). The target sways as if rocked by the sea.
- **Dispel:** Magic (proposed, to confirm).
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
- **Dispel:** Magic (proposed, to confirm).
- **Use:** stops a caster mid-setup or chains after Drowned Note.
- **Icon brief:** a mouth filled with seawater and salt foam, grey-white,
  choking.

### Dragging Eddy
- **Category:** Snare / Slow (area crowd control; secondary: Pull)
- **Cast:** instant · **Cooldown:** 12 s · **GCD:** normal
- **Cost:** 15 Cadence
- **Range / target:** 35 m, Ground
- **Area:** ground circle 7 m, zone 6 s; cap 3 enemies, the three nearest
  the centre at each moment (proposed, to confirm: was the first three
  inside); telegraphed: a visible whirlpool on the ground for the whole
  zone
- **Effects:** Tide school. Up to 3 enemies inside are slowed 50% (lingers
  1 s after leaving). When the zone ends, those still inside are pulled
  3 m toward the centre (Displacement DR).
- **Dispel:** Magic: the slow (proposed, to confirm).
- **Use:** keeps melee off the healer or pins casters away from a pillar;
  enemies can walk out, slowly.
- **Icon brief:** a spiralling whirlpool seen from above, dark centre and
  pale foam arms, hypnotic.

### Spindrift Ring
- **Category:** Root / Knockback / Pull (area crowd control)
- **Cast:** instant · **Cooldown:** 25 s · **GCD:** normal
- **Cost:** 20 Cadence
- **Range / target:** Self
- **Area:** around caster 8 m; cap 2 enemies, nearest first (proposed, to
  confirm: the header's "cap 3" fixed); not telegraphed (instant), but
  short range
- **Effects:** Tide school. Pushes the 2 nearest enemies within 8 m 8 m
  away from the caster. No damage. Displacement DR, each unit its own: the
  second displacement within the window moves half as far, the third does
  not move the unit.
- **Dispel:** None (a push, not an aura).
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
- **Effects:** Tide school. Cast at an enemy within 18 m: 8% Water damage to
  that enemy only (proposed, to confirm: the cast target, not "the first
  in the line"), then pushes up to 3 enemies in the line toward it, nearest
  first, 5 m away from the caster (Displacement DR, each unit its own).
- **Dispel:** None (a hit and a push).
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
- **Dispel:** None (nothing lasts).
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
  crowd control for 4 s, moves at 60% speed (40% slower), and cannot cast,
  attack or gain Cadence (decay is paused).
- **Dispel:** None: it cannot be purged (proposed, to confirm).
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
- **Dispel:** Magic (proposed, to confirm).
- **Use:** traded against a mini-burst; usable while casting.
- **Icon brief:** shimmering mother-of-pearl plates over a shoulder,
  iridescent pink-white on blue, elegant.

### Freshet
- **Category:** Self-Sustain / Off-Heal
- **Cast:** instant · **Cooldown:** 45 s · **GCD:** off
- **Cost:** 15 Cadence
- **Range / target:** Self
- **Area:** single target
- **Effects:** Tide school. Heals herself 10% (3,000; proposed, to confirm:
  was 15%).
- **Dispel:** None (nothing lasts).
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
- **Dispel:** None (nothing lasts).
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
- **Dispel:** Magic (proposed, to confirm).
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
- **Dispel:** None (nothing lasts).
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
- **Dispel:** None (nothing lasts).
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
- **Dispel:** Magic (proposed, to confirm).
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
- Watch the beat ring under her (a ring of pearl droplets while her next
  spell of the other school would be on the beat) and her Cadence bar.
  Interrupt Tide when she has high Cadence; interrupt Song when she
  starts Floodtide Canticle.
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
- **Slice 1 decisions, proposed, to confirm** (applied 2026-12-14 while
  the user slept; each is open until the user confirms it): Shoalsleep
  Air 6 s, no cooldown, 1.7 s cast; Freshet heals 3,000; Breakwater Veil
  on allies only; Saltlash's slow lasts 2 s; Rolling Breaker damages only
  its cast target (`IsCastTarget`) and pushes up to 3; Clearwater Rinse as
  written (3 effects every 8 s) and Clearing Refrain kept; Spindrift Ring
  pushes 2 (the header's "cap 3" fixed); dispels: controls and slows
  Magic, buffs Magic, Sink Beneath none; Drawn Ashore on a friend only,
  strictly below 30%, 10 m; Sink Beneath immune to damage and control,
  no casting, 40% slower, no Cadence gain, decay paused; Floodtide
  Canticle heals the singer and her 2 nearest allies standing, and sung
  to the end rinses one effect each and gives 20 Cadence; cleanses never
  lift crowd control; Dragging Eddy holds the nearest 3, its slow lingers
  1 s, and it pulls to the centre at its end; beat window 3 s, decay
  10/s; no new school (Tide and Song).
- **Default numbers, proposed, to confirm:** health 30,000; 300 per 1% of
  it: Lilting Rill 4,500 over 9 s, Mounting Swell 8,400, Brimwater 4,200
  per ally, Floodtide Canticle 1,200 × 8, Breakwater Veil 5,400, Drawn
  Ashore 6,000, Saltlash 2,400, Rolling Breaker 2,400, Clearwater Rinse
  900 per effect taken. The bot thresholds in
  `assets/data/bots/tidesinger.toml` are proposed too.
- Nacre Mantle's "usable while casting" is not supported: the rules refuse
  any cast while one is under way (`AlreadyCasting`), off the global
  cooldown or not. It is usable between casts; allowing it mid-cast needs
  an engine change and a decision.
- ~~Some tooltips cannot name every number yet (Breakwater Veil's speed,
  Dragging Eddy's dispel and pull, Clearwater Rinse's heal and Cadence per
  effect).~~ Done in slice 3: seven placeholders name them. Still in
  words: Floodtide Canticle's completion rinse ("one harmful effect"; a
  channel's `on_complete` has no placeholder).
- **Balance, information only** (bots, release build, seeds 1–8, 4
  matches a seed, 180 s; Tidesinger wins–losses–draws, mean match
  length, 1v1 then 2v2): Gladiator 0–32–0 (44 s), 0–32–0 (94 s);
  Nightblade 0–32–0 (33 s), 0–32–0 (77 s); Sunwarden 0–32–0 (42 s),
  0–32–0 (85 s); Necromancer 3–2–27 (177 s), 1–4–27 (174 s); PlagueDoctor
  32–0–0 (119 s), 32–0–0 (107 s); Riftcaller 29–0–3 (141 s), 32–0–0
  (115 s); Bloodbinder 0–0–32 (180 s), 0–0–32 (180 s). The melee classes
  kill her in under a minute in 1v1; against casters she outlasts. Her
  timed casts complete 60–80% of the time (1v1: Brimwater 82%, Floodtide
  83%, Mounting Swell 66%, Shoalsleep Air 65%, Rolling Breaker 63%). Its
  bot sleeps only where diminishing returns allow (`TargetDrAllows`):
  Shoalsleep Air starts per match fell from 5.8 to 4.2 in 1v1 and from
  45 to 15 in 2v2.

### Slice 3 proposed defaults (2026-12-14, to confirm)

Taken while the user slept, each proposed and for the user to confirm or
change ([ui-review/class-tidesinger.md](../ui-review/class-tidesinger.md) lists where to see them):

- *Palette.* The sea: glows deep cerulean (`cerulean-1`, the main one),
  slate (`stone-1`) or abyss (`teal-1`); cores foam white (`night-12`),
  spray (`stone-7`), sea-foam (`teal-5`) or pearl-nacre (`arcane-6`).
  Tide mostly foam and sea-foam over cerulean, Song mostly pearl over
  cerulean or slate. No sky (the Riftcaller's), no `teal-2`/`-3` glow (the
  Necromancer's), ember, gold or leaf. The palette has no true pearl: the
  pale lilac-white `arcane-6` stands in for nacre (open: a warmer
  `sand-8`?). Where its dark glows sit near another class's colours, the
  motion differs (tested).
- *Cast footprints* use the shared telegraph language (the side's colour:
  teal own team, ember enemy) rather than the kit's "rippling ring" and
  "foam strip" in sea colours, so opponents read every cast the same way;
  Brimwater's glyph inside its ring carries the class colour. The strip
  has no glyph. A foam-coloured strip instead?
- *The beat ring* is drawn under every Tidesinger whose beat is open, for
  every viewer, as the kit says ("visible to everyone"); eight pearl
  droplets about 1 m out, pulsing twice a second. The kit's proposed
  droplets on her nameplate are not built; nor is a beat tell on the
  page's Cadence bar (the beat is not in the bridge's unit snapshot: a
  bridge change).
- *Cadence bar.* Cadence is her only resource, so it sits on the first
  resource bar in cerulean (`cerulean-1`, a sea-foam `teal-5` spark),
  apart from the health bar's green and low ember and a shield's sky
  stripes. Its notch marks **10**, the least Cadence any spell costs
  (Saltmouth); 25 (Mounting Swell, her main heal) is the alternative. The
  mark is for classes keeping a beat only, so other bars stay as they were.
- *Floodtide Canticle* is a turning column of foam (a channelled swing,
  300° at 1.3 m), not a tall rising pillar: a taller effect needs a new
  part.
- *Sink Beneath* is nine dark motes lying flat about her feet, her model
  still standing; a water surface she melts into (a procedural disc) and
  a melt clip are proposed, not made.
- *Clips.* Every spell plays the cast gesture; Wavecrest Glide, Flowing
  Stride and Sink Beneath none. Missing: a **sung cast** (the Song
  spells), a **two-handed sweep** (Spindrift Ring, Rolling Breaker), a
  **beckon** (Drawn Ashore), a **whip crack** (Saltlash), a **melt** (Sink
  Beneath), a **surf ride** (Wavecrest Glide) and a **splashing run
  start** (Flowing Stride).
- *Held item.* A bell staff since 2026-12-27; it has no clips of its own.
- *Tooltips.* Breakwater Veil, Dragging Eddy and Clearwater Rinse now name
  their numbers; Floodtide Canticle's doubled "pulses" fixed. Call and
  Response's text in the guide names the beat (3 seconds, 8 Cadence;
  2026-12-25), as the Resource line does (3 s, +8).
- *Guide.* Its Resource, Burst and Defensive lines now carry the data's
  numbers (Cadence 0–100 from 30, Lilting Rill +12, the beat's 3 s and
  +8, the 4 s pause and 10 a second decay, Mounting Swell's 25, Floodtide's
  4 s, Nacre Mantle 30% for 8 s, Sink Beneath 4 s, Clearwater Rinse 3
  effects every 8 s); its Defensive line is 231 of 240 characters.
