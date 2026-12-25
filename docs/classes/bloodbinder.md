# Bloodbinder

**Role:** Healer · **Status:** Built and playable, 2026-12-14 (Phase 3
slices 1 and 3: steps a–c and e–g; icons, step d, in their own slice,
2026-12-17; see [Status](#status)). Proposal 2026-12-12 (revised:
area limits). Numbers and decisions proposed while the user slept are
listed under Open questions, to confirm.
**Resource:** Blood (0–100). Each round starts at 20 Blood. The Bloodbinder
gains 1 Blood for every 1% health it pays for its own spells, and 1 for
every 2% it loses to enemies, damage moved onto it by its bonds included
(proposed, to confirm). Vein Hook
also generates Blood, and a Clotting Ward that is fully used up refunds some.
Blood pays for the strongest heals, the hard crowd control and the self-heal.
After 8 s with no Blood gained, Blood decays by 3 per second, so it cannot be
banked between fights. Many cheap spells cost **health** instead of a
resource (see the Lifeprice passive).
**Range:** mid, 30 m for most heals and attacks; 20–25 m for the stun,
interrupt and health swap; 7 m for its pulse around the caster.
**Damage categories / schools:** Blood damage only. Two lockout schools
(proposed, to confirm): **Lifeblood** (the heals, saves, bonds, cleanse and
self-heal) and **Blood** (damage, control and Thinned Blood). An interrupt on
a heal locks Lifeblood only, so the Bloodbinder keeps its control, and the
reverse. Defensives, mobility and the shared CC break have no school and
cannot be locked out.

## Status

Built in Phase 3 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)
with the faster recipe (2026-12-14). What is implemented:

- **Data** (step a): [`assets/data/classes/bloodbinder.toml`](../../assets/data/classes/bloodbinder.toml)
  holds all 23 class abilities, Blood, the passives Lifeprice (three
  `ResourceGain` rules), Bled Thin and Arterial Surge (its proc a hidden
  ability, 2026-12-21), Vein Hook as its attack and the
  guide, with the defaults taken while the user
  slept (see Open questions). The Lifeblood school is the sixteenth in
  `assets/data/combat.toml`.
- **Engine** ([ADR 0113](../decisions/0113-links-and-bonds.md),
  amended): a heal of a spell with a health cost never lands on its caster,
  and its ground zone gives the caster no place (Lifeprice outside the
  links: Crimson Font, Communion of Blood); rules version 46. Since rules
  61 (ADR 0113 amended 2026-12-21) an ability with `heals_caster` is
  exempt: Crimson Font heals its caster and gives it a place.
- **Behaviour tests and scenario** (step b):
  `crates/arena-sim/src/arena_bloodbinder_tests.rs` covers every ability and
  the slice 1 rules; a scripted headless scenario
  (`crates/arena-headless/src/bloodbinder.rs`) uses every ability.
- **Bots** (step c): [`assets/data/bots/bloodbinder.toml`](../../assets/data/bots/bloodbinder.toml)
  ([ADR 0126](../decisions/0126-data-driven-bot-priorities.md)), with new
  bond conditions (`HasBond`, `LacksBond`, `PartnerBeyond`), an opt-in
  `close_in` per rule (Heartseize closes to 16 m) and a proof
  against the Necromancer that uses every ability in 1v1 and 2v2 (the
  ally-only abilities, Crimson Font and Communion of Blood among them, in
  2v2). The class is playable.
- **Looks and clips** (step e): every ability draws a look of its own in
  [`assets/data/visuals.toml`](../../assets/data/visuals.toml) (its
  Bloodbinder section, [ADR 0127](../decisions/0127-class-weapons-swings-tints-and-clips.md)),
  in crimson and dark garnet with bone-white highlights (`ember-1` to `-3`
  and `ember-6`, `obsidian-12`; never the Sunwarden's orange embers).
  **Links pulse:** each time a link moves health (Kinbond's share of a
  blow, a bond's overheal, Communion of Blood's split and echo, Exchanged
  Hearts' swap) a crimson streak runs along it (a share of a blow from
  the struck unit to the one taking it, an echo or overheal from the unit
  healed to the one gaining it, the swap from loser to gainer), seen by
  both teams; the bond itself
  is a cord of blood faintly edged in its side's colour (teal for the viewer's
  team, ember for the other, [ADR 0113](../decisions/0113-links-and-bonds.md)).
  **Health costs bleed:** a cast paid in health bursts a small crimson
  bleed at the Bloodbinder's chest as it completes (none while Blood
  Tithe pays in Blood; the registry's new `[costs]`, for any class).
  Bursting Vessels and Thinned Blood drip on each bleed tick; Crimson Font
  and Congealing Pool draw glyphs in their rings (the pool's brightest as
  it sets). **Blood's bar** is garnet (`ember-2`, darker than a low
  health bar's crimson) and marks 10, the least Blood any
  spell costs (Thinned Blood), lit once Blood reaches it. Every spell
  plays the Cast clip but Threadwalk and Quickened Pulse (no clip; the
  run plays from the movement). The Bloodbinder holds nothing. Pending
  human review.
- **Tooltips and guide** (step f): every tooltip is a template filled from
  the data, its numbers included (nine placeholders added for health
  costs, zone heals, leeches, links, shield refunds, paid costs and
  cleanse transfers, [ADR 0121](../decisions/0121-tooltips-from-data.md)'s
  amendment); every health-cost spell's tooltip states its health cost
  ("Costs 1,800 health." or its own amount, Vital Offering's with "which
  becomes Blood") and lists it first in the facts. A page test snapshots every filled tooltip
  (`tests/domain/bloodbinder-tooltips.test.ts`). The in-game guide
  ([ADR 0124](../decisions/0124-class-guide.md)) was checked against the
  data (`checked = true`): its Resource line lists every Blood gain, the
  decay and every spender's cost, and `the_bloodbinder_guide_matches_its_data`
  fails when a retune leaves a typed number stale. Pending human review.
- **Icons** (step d): 26 of 27 painted: the 23 abilities, the passives
  Lifeprice and Bled Thin and the class emblem; Arterial Surge (2026-12-21)
  shows a copy of Vein Hook's icon until one is painted. The emblem (a dark
  iron needle threaded with a glowing crimson thread) is what the class picker
  and the guide header show. All were made with Meshy's image-to-image
  (nano-banana-2-1) from prompts written to the style brief, with the same
  three style references as the other classes' icons
  ([assets/README.md](../../assets/README.md), Bloodbinder icons). Pending
  human review.

Not built: the Bloodbinder's own clips, a held item, and a HUD tell for
Bled Thin (see Open questions).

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
but Crimson Font cannot heal itself, and its only quick self-heal costs Blood. Sustained
pressure on the Bloodbinder, healing reduction and cutting the bond (range,
line of sight, or killing the partner) leave it short of both health and
Blood.

## How it looks

Second-generation looks (ADR 0130, 0132), built 2026-12-23 and reworked
the same day from the user's notes on every video (round 2: previews
approved by the user, then shipped); open them with `?vfxlab=bloodbinder` (docs/BROWSER.md). **Blood that obeys**: everything the Bloodbinder makes is
blood, the Bloodbinder's own or its target's, and blood is heavy. It
**falls, beads, pools, stretches into threads and sets hard**. It never
burns, never rises like flame and never glows on its own like a lamp: its
light is the wet crimson rim of a dark body, and only a strike's heart goes
white.

**Colour.** Crimson `ember-3` over dark garnet `ember-1`/`ember-2`, a
white-hot heart (`hot = "white"`) for one or two frames of a strike, and
real dark beside it (`obsidian-1` to `-3`, painted with `blend = "alpha"`).
Bone white `obsidian-12` only as a thin accent: a glint running along a
thread, the needle's point. Never orange or gold (`ember-4`, `ember-5`,
`gold-*`: the Sunwarden's embers and the Riftcaller's fire), never wine
pink (`ember-6` only as the tiniest hot speck, if at all), never brown.

**Three matters**, and nothing borrowed from another class (no glass, panes
or seams in the air: the Riftcaller's; no ink smoke or steel strands: the
Nightblade's; no flame sprites or fire sheets anywhere):

- **Liquid**: dark garnet bodies with a lit crimson rim (`cover` 0.3 to
  0.5 so it reads on the pale sunlit floor), drops with gravity that splash
  and spatter, streams (`ribbon-ink` tinted, not `ribbon-fire`), pools with
  a glossy surface. Heals and damage.
- **Thread**: thin crimson strands, taut, with a bone-white glint running
  along them; the class emblem is a needle threaded with blood. Links,
  bonds, a heal's delivery, Threadwalk.
- **Clot**: blood gone dark and hard: crusted, cracked, scab-like (the
  rough kit: `chunk`, `crumble`, `splinters`, `broken_ring`, `broken_dome`,
  `facet`), near-black garnet with crimson in the cracks. Control and
  defence.

**By kind** (from the taste rules): a **heal** is blood *given*: it leaves
the Bloodbinder (wrist, palm, chest) and soaks *into* the ally, closing
inward, warm, on a heartbeat. **Damage** is blood *torn out*: it bursts
outward from the target, flung drops, spatter on the floor, one or two
white frames. **Control** is blood *stopped*: dark, still, clotting and
closing in, almost no light, and it sits where it acts (a seized heart at
the chest, a drained face, heavy legs, set feet). **Defence** is blood
*hardened* round the body: low, open, the face and feet still seen.
**Movement** is a thread, not a burst. Health costs keep their small
crimson bleed at the chest (`lifeprice`).

The rules' ground rings stay the side's own (teal a friend's, ember an
enemy's), but Crimson Font and Congealing Pool draw only their outline
(`decal = "outline"`, ADR 0102): the blood pool fills the circle. The links
draw their own line (`tether`, ADR 0113): Kinbond a sagging cord of blood
with pulses running from the Bloodbinder to the friend, faintly edged in its
side's colour, Communion of Blood none (the swirl round both bodies shows the
bond, the ring at the waist faintly edged in the side's colour; where other auras crowd
the swirl off a body, the plain side-coloured line stands in). Blood Tithe and Coagulant
Skin are drawn on the body itself (`skin`, ADR 0171): veins on the skin, a
hardened armour on the arms and legs. Vital Offering's and Vein Hook's
casts sit at the caster's real palm (`at = "palm"`, ADR 0134), following
the hand through the gesture.

| Ability | Reads as (three words) | Matter | Size | Beats: gather → strike → left |
|---|---|---|---|---|
| Lifeprice (health cost) | side of chest bleeds | liquid | tiny | → a white-hot nick and a torn wound mark at the side of the chest → a wet spurt with glints, drops running down and falling, gone in 0.7 s |
| Vital Offering | gob given away | liquid | small | blood spirals into a beating bead held just in front of the casting palm (`at = "palm"`, following the hand), a ring spinning round it → a spinning gob dragging a torn rope of blood leaves the palm for the ally → it splats and soaks in spiralling, a torn ring closing on the chest, one warm white beat |
| Crimson Font | spring wells up | liquid | low, the circle | a flick from the hand → blood wells into a large ragged pool reaching the zone's thin teal outline (no fill) → for 6 s the pool breathes and slowly turns, torn currents swirl, veins pulse on a heartbeat, a spring wells at its centre and drops rise off it; beads swirl up each ally it heals; it sinks away |
| Red Wellspring | blood column rises | liquid | big | blood drawn up into a beating bead over the raised hand through the cast → bloodlines rise from a welling at the target's feet with torn blood rings spiralling up over them, glints running up, a white heart → the lines fall back as drops; slow rings rise off the shrinking pool for a second (no framing beams) |
| Communion of Blood | blood bound in | thread, liquid | big | drops pulled into the chest, closing in a knot, white beat → a thread snaps to each ally → a glowing swirl round each bound body for the 8 s: thick torn loops with a crimson core, a rising spiral, a waist ring swelling on each heartbeat with a faint soft edge in the side's colour, circling sparks; no line between them |
| Clotting Ward | clot plates orbit | clot | medium | a short arc of droplets to the friend → five large clot plates swoop in to the waist, white-hot in their cracks → each plate breathes on its own clock with glowing crimson seams, beads swirling between, for 8 s; flung outward as they crumble |
| Opened Artery | vein torn open | liquid | big, fast | a torn ring bursts at the wrist → a thick torn jet with a hot head and rushing streaks to the ally, white heart → the ally's heart restarts: three crimson throbs, a torn ring of blood pulsing out with each |
| Vein Hook | barbed thread yanks | thread, liquid | small | a dark bead swells just in front of the casting palm through the cast, following the hand, barbed threads whirling round it and a bone barb turning inside → it lashes out from the palm, a white pinch, a gout torn out → the lash flies back to the hand with the blood |
| Arterial Surge (ready) | shard circles waist | clot | small, lasting | one dark clot shard, white-hot in its cracks, circles the waist in a steady tilted orbit with a torn crimson wake and two trailing chips, swelling on a two-beat heart while the next Vein Hook is empowered |
| Bursting Vessels | body bursts outward | liquid | medium-big | a squeeze at the hand → a thread snaps, the body swells dark, its veins flash crimson and it bursts in a directed spray with glowing drops, a white flash and light → burst-vessel marks throb on ribs, thigh and back with heavy drips, spurting on each bleed tick |
| Curdle | cast cut off | clot | small, sharp | a clench → a thick torn lash, the target's hands burst white and clotted splinters fly → a clotted vessel on the hand for the 4 s lockout that never sits still: it swells and shrinks unevenly, veins flaring, its core pulsing, blood pouring and stringing off it; it crumbles at the end |
| Heartseize | clot grips heart | clot | unmistakable | a closing fist, a thread → a burst of clot with a white jolt and fingers clenching in level from below the chest → a big pulsing clot on the heart, front and back, for the whole 3 s, fingers clenching, blood pouring down to the feet (the face clear); it cracks apart with a last gush |
| Bloodless Swoon | colour drains away | liquid (drained) | unmistakable | a pale thread from the target to the hand grows with the cast → one white snap, a drain burst → a pulsing grey pallor, large turning pale veils, a pale mist spiralling up the body, drifting motes and dark drops falling, for the 6 s; face clear |
| Vertigo Bloom | blood spirals inward | liquid, clot | medium, 7 m | → a large bloom of dark ribbons spirals inward over the floor round the caster, a pulsing heart at its centre and petals opening upward → on each enemy a white frame and two reeling rings above the head that swell and shrink, petals and sparks orbiting opposite ways, for the 3 s |
| Leaden Veins | legs weighed down | clot, liquid | small, lasting | → drops pour down the body, veins flare, a white thud at the shins → a swelling clot sheath on both lower legs with broken clot cuffs turning like chains, cold glints sliding down, drips and a dragging smear, for the 6 s; cracks off at the end |
| Congealing Pool | pool sets hard | liquid → clot | low, the circle | a dark puddle spreads under the warning ring, tendrils grasping up → one white crack as it sets into a large crusted pool inside the zone's soft outline (no fill): counter-turning swirls, bubbles, moving gloss, cracks seeping in and out → spikes clench round each rooted unit's ankles, dripping; the crust cracks and crumbles as it ends |
| Blood Tithe | veins carry the cost | liquid, clot | medium, lasting | a beat of veins across the back, white heart → raised blood veins crawl out from the chest over the skin of chest, shoulders, arms and neck, the skin round them stained and hardened, pulsing on a heartbeat while the stance holds; they crumble off at the end |
| Coagulant Skin | limbs forged in blood | clot | arms and legs, lasting | blood wells at the feet → forged armour of hardened blood crawls up the arms and legs (hands and feet as gauntlets and sabatons; the clothed torso, neck and head bare), white-hot cracks on shins and knees and at the casting hand as it sets → long bevelled plates of lacquered garnet-black with forged rims and fine grain, dark cracks with a thin wet crimson thread in the open ones, a tight white glint, for 8 s; each plate glows at its edge and breaks off |
| Reclaim the Spilled | spilt blood returns | liquid | medium | rough stains seep in round the caster's side, one after another → heavy brush-stroke streams rise off them and spiral into the chest with glints, a torn ring closing in, white heart → gone |
| Threadwalk | body tears along | thread | medium | coils unwind at the start → a ragged ribbon of droplets and splinters with a hot crimson core along the path, raining to the floor → a near-white frame and a crown of blood splashing up where the body lands |
| Quickened Pulse | bloody strides race | liquid | low, lasting | a splash at the feet, white-hot veins flaring up the calves → a whirl of blood drops races round the shins with the runner, dark smears off the heels, spatter on each stride and stains left along the run for the sprint |
| Thinned Blood | wounds run thin | liquid (thin) | small, lasting | a pale bead wrung in the fist → one torn dark lash, a white heart on the body → four small open wounds (ribs, upper arm, thigh, back), each a dark mouth with a pulsing wet lip and a thin steady pour falling into small splats, gushing on each tick, for 12 s; face clear |
| Shoulder the Wound | wounds pulled across | clot, thread | medium | a fine bone-white line flicks to the friend → dark clots crack off its wounds and are reeled back in clumps → wounds tear open on the Bloodbinder's thigh and shoulder, a bone-white split, an opening that grows and a gush that settles into a pour |
| Kinbond | needle stitches bond | thread | medium | a bone needle glint at the fingertip → a white needle streak stitches a torn crimson thread to the ally, a glowing knot at each end where the cord meets the body → a sagging cord of blood (the link's own line), a faint soft edge of the side's colour behind it, with pulses running along it while the bond holds |
| Exchanged Hearts | hearts trade places | liquid | big | a dark heart swells from each chest, beating twice with a glow inside → two torn ropes twist round each other across, one beaded with glowing drops → each heart sinks into the other with a white frame, a ring of drops thrown out round each chest |

**Where it falls short** (round 2, from the preview makers' own notes):
Communion of Blood's swirl, Leaden Veins and Quickened Pulse are still small
at the game camera, and the blood cord is thin there; Blood Tithe reads more
as markings than armour; Coagulant Skin's finest detail is below a pixel
at 720p (it reads as glossy bevelled plates), its limbs read dark at the
game camera, and it ends in a straight line at the top of the arm; at full
size Vital Offering's bead is larger than the hand. Not filmable in the
lab: Crimson Font's per-ally heal (nobody stands in it), the links' pulses,
and Arterial Surge (its beat comes every 10 s of the world's clock, the
lab's rounds are shorter); a preview put its mark on another aura. Engine
needs: an aura for Curdle's school lockout, and more than four curve keys
(or a sprite that loops in a moment played once) for a true two-beat
pulse.

## Kit summary

| Category | Count (range) | Abilities |
|---|---|---|
| Healing & Throughput | 8 (5–8) | Builder ×2: Vital Offering, Crimson Font · Big Heal: Red Wellspring · Major Healing Cooldown: Communion of Blood · Mini Healing Cooldown: Clotting Ward · Emergency Save: Opened Artery · Damage ×2: Vein Hook, Bursting Vessels |
| Crowd Control & Disruption | 6 (5–9) | Interrupt: Curdle · Hard Stun: Heartseize · Long CC: Bloodless Swoon · Micro-CC: Vertigo Bloom · Snare: Leaden Veins · Root: Congealing Pool |
| Defensives & Anti-CC | 4 (3–6) | CC Break: Break Free (shared) · Major: Blood Tithe · Minor: Coagulant Skin · Self-Sustain: Reclaim the Spilled |
| Mobility & Positioning | 2 (2–4) | Gap Closer / Escape: Threadwalk · Sprint: Quickened Pulse |
| Buffs, Debuffs & Team Utility | 4 (3–6) | Healing Reduction: Thinned Blood · Cleanse: Shoulder the Wound · Peel ×2: Kinbond, Exchanged Hearts |

Every subcategory range is met: builder 2 (1–2), big heal 1 (1–2), major 1
(1–2), mini 1 (1–2), emergency 1 (0–1), damage 2 (1–2); interrupt 1, hard
stun 1, long CC 1 (0–1), micro-CC 1 (1–2), snare 1, root 1 (1–2); CC break 1,
major defensive 1 (1–2), minor 1 (1–2), self-sustain 1; escape 1 (1–2),
sprint 1; healing reduction 1 (0–1), purge 0 (0–1), cleanse 1 (0–2), peel 2
(1–2).

**Totals:** 24 actives (23 class abilities plus the shared CC break) and 3
passives (Lifeprice, Bled Thin, Arterial Surge). **Area abilities (4),** within the healer
limits in TEMPLATE.md:
- **Area heals (2 of 1–2, at most 3 allies each):** Crimson Font, Communion
  of Blood (heal and damage-sharing link).
- **Area crowd control (2 of 0–3, at most 3 enemies each):** Vertigo Bloom
  (incapacitate), Congealing Pool (root).
- **Team zone:** none (Communion of Blood is a link, not a zone).
- **Area damage:** none, as for every healer; Bursting Vessels is single
  target.

## Abilities

**Numbers:** the amounts below are the design intent, written as
percentages of the 30,000 reference pool. The source of every number in
play is [`assets/data/classes/bloodbinder.toml`](../../assets/data/classes/bloodbinder.toml)
(the bots' thresholds in [`assets/data/bots/bloodbinder.toml`](../../assets/data/bots/bloodbinder.toml);
shared rules such as the global cooldown, diminishing returns and control
breaks in [`combat.toml`](../../assets/data/combat.toml)): tune there, not
here. The data matches this file as of 2026-12-14, with the differences
listed under Open questions; where they ever differ, the data is what
plays.

### Healing & Throughput

### Vital Offering
- **Category:** Healing & Throughput: Efficient Heal / Builder
- **Cast:** 1.5 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** 6% health (generates 6 Blood through Lifeprice)
- **Range / target:** 30 m, Friendly (not self)
- **Area:** single target
- **Effects:** heals the ally for 16%. Lifeblood school.
- **Dispel:** None (nothing lasts).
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
  nearest to the centre first; the Bloodbinder takes a place like any ally
  (the user's request of 2026-12-21); visible red pool, friendly so no
  warning is needed
- **Effects:** opens a pool of the Bloodbinder's blood. Each ally in the pool,
  the Bloodbinder included, is healed 2.5% per second for up to 6 s (15%
  total). It is the one health-cost heal that reaches its caster
  (`heals_caster`, an exception to Lifeprice). Lifeblood school.
- **Dispel:** None (a ground pool, not an aura).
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
  it can heal the Bloodbinder. Lifeblood school.
- **Dispel:** None (nothing lasts).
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
  Lifeblood school.
- **Dispel:** None: enemies cannot purge the link (proposed, to confirm).
- **Use:** pressed into the enemy's major burst: a kill attempt on one ally
  becomes a third of the damage on three bars. Useless against evenly spread
  area damage.
- **Icon brief:** three hands clasped around a single glowing heart, red
  threads binding their wrists, solemn and dark.

### Clotting Ward
- **Category:** Healing & Throughput: Mini Healing Cooldown
- **Cast:** instant · **Cooldown:** 30 s · **GCD:** normal
- **Cost:** 8% health (generates 8 Blood)
- **Range / target:** 30 m, Friendly, itself included (the user's request
  of 2026-12-21)
- **Area:** single target
- **Effects:** places a shield of hardened blood on the friend that absorbs the
  next 20% damage for 8 s. If the shield is used up completely, the
  Bloodbinder gains 10 Blood. Lifeblood school.
- **Dispel:** Magic.
- **Use:** an instant answer to a mini-burst or a melee swap; the refund
  rewards casting it right before the hit.
- **Icon brief:** a shield shape made of dark, crusted scarlet scales over a
  silhouetted figure, glossy highlights.

### Opened Artery
- **Category:** Healing & Throughput: Emergency Save
- **Cast:** instant · **Cooldown:** 90 s · **GCD:** off
- **Cost:** 18% health, 5,400 (10% less than 6,000, the user's request of
  2026-12-21; generates 18 Blood)
- **Range / target:** 30 m, Friendly (not self); target must be strictly
  below 30% health (proposed, to confirm); shares its cooldown with
  Exchanged Hearts (proposed, to confirm)
- **Effects:** the Bloodbinder opens its own vein and pours life into the
  ally, healing them for 52.5% (15,750) at once: 50% more than 10,500, the
  user's request of 2026-12-21. Lifeblood school.
- **Dispel:** None (nothing lasts).
- **Use:** the "they are about to die" button; usable mid-cast and mid-GCD,
  and it leaves the Bloodbinder with 18 Blood for a follow-up.
- **Icon brief:** a slashed wrist pouring a bright red arc into a dim,
  fading heart shape that flares back to life.

### Vein Hook
- **Category:** Healing & Throughput: damage (Filler)
- **Cast:** 1.5 s cast · **Cooldown:** none · **GCD:** normal
- **Cost:** generates 8 Blood
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** deals 8.4% Blood damage (2,520: 40% more than its first
  1,800, the user's request of 2026-12-21) and heals the Bloodbinder for 50%
  of the damage dealt, or 150% (three times as much) when Arterial Surge
  readied it, which also makes it instant. Blood school.
- **Dispel:** None (nothing lasts).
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
- **Dispel:** Bleed (its bleed).
- **Use:** an instant spike on the kill target during the team's push, at
  the price of Blood that could have been a big heal.
- **Icon brief:** red veins on a dark silhouette's arm bursting outward in a
  starburst of droplets, harsh red on black.

### Crowd Control & Disruption

### Curdle
- **Category:** Crowd Control & Disruption: Interrupt / Spell Lock
- **Cast:** instant · **Cooldown:** 24 s · **GCD:** off
- **Cost:** none (every interrupt is free, the user's request of 2026-12-21)
- **Range / target:** 25 m, Enemy
- **Area:** single target
- **Effects:** cancels the target's current cast and locks out the school of
  that spell for 4 s. Blood school (the Curdle itself).
- **Dispel:** None (the lockout is not an aura).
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
- **Effects:** grips the target's heart: Stun 3 s (proposed, to confirm).
  Blood school.
- **Dispel:** Magic (proposed, to confirm).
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
- **Effects:** drains the colour from the target's face: Incapacitate 6 s
  (was 7 s, the user's request of 2026-12-21). It breaks as every
  incapacitate does: a direct hit at once, damage over time (anyone's,
  the Bloodbinder's own bleeds included) once it has struck 5% of the
  target's health. Blood school.
- **Dispel:** Magic (proposed, to confirm).
- **Use:** on the enemy healer during a push; costs Blood, so it competes
  with the Bloodbinder's own heals.
- **Icon brief:** a pale, drained face with closed eyes, faint red mist
  leaving it upward, grey and crimson tones.

### Vertigo Bloom
- **Category:** Crowd Control & Disruption: Instant / Micro-CC (secondary:
  area crowd control)
- **Cast:** instant · **Cooldown:** 40 s · **GCD:** normal
- **Cost:** 10 Blood (crowd control costs Blood, never health: the user's
  request of 2026-12-21; it was 10% health)
- **Range / target:** Self
- **Area:** around caster 7 m; at most 3 enemies in range, nearest first;
  not telegraphed, the short range is the counterplay
- **Effects:** drops the blood pressure of everyone nearby: Incapacitate 3 s
  on each enemy hit; a direct hit breaks it on that unit, damage over time
  once it reaches 5% of that unit's health. Each enemy hit has its
  own Incapacitate diminishing returns, shared with Bloodless Swoon. Blood
  school.
- **Dispel:** Magic (proposed, to confirm).
- **Use:** peels melee off the Bloodbinder or its partner, or stops two
  enemies at once to cast a Red Wellspring. Shorter and on a longer cooldown
  than Bloodless Swoon because it can hit three enemies.
- **Icon brief:** a red flower of light blooming outward in a ring, figures
  at its edge reeling, dizzy spiral lines.

### Leaden Veins
- **Category:** Crowd Control & Disruption: Snare / Slow
- **Cast:** instant · **Cooldown:** 12 s (proposed, to confirm) · **GCD:** normal
- **Cost:** 4 Blood (crowd control costs Blood, never health: the user's
  request of 2026-12-21; it was 4% health)
- **Range / target:** 30 m, Enemy
- **Area:** single target
- **Effects:** thickens the target's blood: movement speed reduced by 50% for
  6 s (proposed, to confirm). Blood school.
- **Dispel:** Magic (proposed, to confirm).
- **Use:** keeps a melee off the partner or a caster from reaching cover;
  its cooldown and Blood cost limit spamming.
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
  rooted for 3 s until the cast has rooted 3 (three places per cast); each
  enemy can be rooted once per cast (proposed, to confirm). Each unit has its own Root diminishing returns. Blood
  school.
- **Dispel:** Magic: the root (proposed, to confirm).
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
- **Dispel:** None (nothing lasts).
- **Use:** breaks the stun or fear that would let the enemy finish the
  Bloodbinder's partner.
- **Icon brief:** set by the shared ability.

### Blood Tithe
- **Category:** Defensives & Anti-CC: Major Defensive (was Ichor Carapace,
  renamed and its damage reduction removed, the user's request of
  2026-12-21)
- **Cast:** instant · **Cooldown:** 180 s, its own · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** for 6 s the Bloodbinder's health costs are paid in Blood
  instead, 1 Blood for each 1% health. It reduces no damage. Usable while
  casting. No school.
- **Dispel:** None (proposed, to confirm).
- **Use:** keeps the heals flowing without paying health when the
  Bloodbinder is too low to spend its life but has Blood banked.
- **Icon brief:** a hunched figure encased in a black-red glassy carapace,
  cracks of red light, heavy and armoured.

### Coagulant Skin
- **Category:** Defensives & Anti-CC: Minor Defensive / Wall
- **Cast:** instant · **Cooldown:** 60 s, two charges (the user's request
  of 2026-12-21) · **GCD:** off
- **Cost:** none
- **Range / target:** Self
- **Area:** single target
- **Effects:** takes 30% less damage for 8 s. No school.
- **Dispel:** Magic (proposed, to confirm).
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
  for 12.6% (3,780, proposed, to confirm). Lifeblood school.
- **Dispel:** None (nothing lasts).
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
  Kinbond partner, on the ground, also mid-jump. Cannot be used without an
  active Kinbond. No school.
- **Dispel:** None (nothing lasts).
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
- **Dispel:** Magic (proposed, to confirm).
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
- **Dispel:** Bleed for the bleed; None for the healing cut (proposed, to confirm).
- **Use:** kept on the kill target so a push can land.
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
  remove crowd control. Lifeblood school.
- **Dispel:** None (nothing lasts on the ally).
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
  It can be cast before the round starts. Recast after 5 s (proposed, to
  confirm). Lifeblood school.
- **Dispel:** Magic: an enemy purge cuts the bond (proposed, to confirm).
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
  It shares its cooldown with Opened Artery: either starts the other's
  (proposed, to confirm).
  Lifeblood school.
- **Dispel:** None (nothing lasts).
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
    them, damage-taken increases do not raise them, and they never break the
    Bloodbinder's own crowd control (a root that damage breaks holds). They
    do count as health lost: each 1% of health paid gives 1 Blood.
  - Health lost to enemies (blows, bleeds and damage moved onto it by its
    bonds) gives 1 Blood for every 2% (proposed, to confirm).
  - Life paid never comes back: its health-cost heals do not land on the
    Bloodbinder, neither echo to it (Communion of Blood) nor flow back to
    it as overhealing (Kinbond). Two exceptions, the user's requests of
    2026-12-21: Crimson Font heals it (and gives it one of the pool's
    three places), and Clotting Ward (a shield, not a heal) may go on it.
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

### Arterial Surge
- **Category:** passive (throughput; the user's request of 2026-12-21)
- **Effects:** every 10 s of the world's clock (not a cooldown from its
  last use, and whatever the Bloodbinder is doing) it readies its next Vein
  Hook within 15 s: that Vein Hook is instant and heals the Bloodbinder
  three times as much (150% of the damage it deals). Casting it spends the
  surge; one spent just before a beat comes back moments later, and one
  held is refreshed by the next beat. Vein Hook's action bar slot glows
  while it is ready. The 10 s and 15 s are proposed, to tune.
- **Use:** watch for the glow and weave the instant hook in while moving or
  between heals; spend it before the beat to get two in quick succession.
- **Icon brief:** not painted yet; it shows Vein Hook's icon.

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
Coagulant Skin (two charges) answers a burst; Blood Tithe makes the next
few health-cost spells cost Blood, so it heals without spending its life. Quickened Pulse and
Threadwalk reach a pillar or the partner.

**Reset.** Blood decays after 8 s without gain, so it is spent rather than
saved: Red Wellspring on whoever is lowest, Reclaim the Spilled on itself.
Kinbond's overheal flow tops the Bloodbinder up from any other healer's spare
healing.

## Strengths, weaknesses and counterplay

**Strengths.** Very good against single-target burst: Kinbond, Communion of
Blood and Exchanged Hearts spread or move the damage, and damage taken turns
into Blood. Strong throughput when it is allowed to play low (Bled Thin).
Two area crowd control tools for peeling melee, each catching at most three
enemies. A cleanse that also works on healing reduction.

**Weaknesses.** Its health is its mana: a team that pressures the
Bloodbinder steadily, rather than bursting its partner, drains both its
health and its healing. Its cheap heals but Crimson Font cannot heal itself, so its self-sustain
depends on Blood, Vein Hook and the bond. Communion does nothing against
evenly spread area damage. Threadwalk needs the bond. Only one ordinary
escape. No area damage: its offence is single target and costs Blood.

**Counterplay.**
- **Read the thread.** Kinbond is a visible cord of blood between the
  pair (faintly edged teal on the viewer's side, ember on the other), with crimson pulses running
  along it as it moves damage and healing; break it by pulling the
  pair more than 40 m apart for 3 s, purging it (Magic), or kill the partner to remove Threadwalk and the
  overheal flow.
- **Read the health bar.** A low Bloodbinder heals more (Bled Thin) but is in
  kill range; switching to it while it is low punishes the playstyle.
- **Watch the Blood bar.** Red Wellspring, Heartseize and Reclaim need Blood;
  a Bloodbinder at under 25 Blood has no stun, and under 30 no instant
  self-heal. Its bar marks 10, the cheapest Blood spell.
- **Cast bars.** Red Wellspring (2.5 s) and Bloodless Swoon (1.7 s) are the
  interrupt targets. Interrupting a heal locks the Lifeblood school (heals,
  saves, bonds, cleanse); its damage and control stay (proposed).
- **Communion of Blood** shows crimson motes and pulses over the Bloodbinder and up to two
  allies for 8 s: hold burst until it ends, or switch to area damage.
- **Healing reduction and pressure** on the Bloodbinder's partner make every
  health point it spends worth less.
- **Telegraphs.** Congealing Pool spreads for 1 s before it roots: step out.
  Vertigo Bloom reaches 7 m, which always covers melee reach, so melee
  cannot fight outside it: bait its 40 s cooldown, or come in with a CC break
  ready. Each catches at most three enemies, nearest first; ranged allies who
  stay spread beyond 7 m of the Bloodbinder (5 m of the pool) stay free.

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
- **Resource gain on health lost:** 1 Blood gained per 1% health paid, 1
  per 2% lost to enemies (damage and redirected damage), with a cap per
  source (Exchanged Hearts).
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
  (Blood Tithe).
- **Universal CC break** (shared by every class).
- **Pre-round casting** for Kinbond, if the game adds a preparation phase.

## Open questions

**Proposed while the user slept (2026-12-14), to confirm.** Each is in the
data and its tests; retuning is a data change.

- Blood from enemy damage: 1 per 2% (half the rate of health paid, which
  stays 1 per 1%).
- Red Wellspring as written (40 Blood, 32%, 2.5 s).
- Two schools: Lifeblood (heals, saves, bonds, cleanse, self-heal) and Blood
  (damage, control, Thinned Blood).
- Kinbond is Magic (an enemy purge cuts the bond) and recasts after 5 s.
- Exchanged Hearts and Opened Artery share a cooldown: either starts the
  other's, at its own length.
- Congealing Pool: three places a cast, each enemy rooted at most once a
  cast, walk-ins included.
- Health 30,000; area caps 3; Heartseize's stun 3 s; Leaden Veins 12 s
  cooldown and 6 s slow; Reclaim the Spilled 3,780; Vein Hook 2,520 (was
  1,800) with 50% leech; Bursting Vessels as written; Bloodless Swoon 6 s
  (was 7 s), broken by damage over time past 5% of health, like every
  incapacitate (the user's decision 2026-12-21).
- Dispels: control Magic; bleeds Bleed; Thinned Blood's healing cut None;
  Clotting Ward, Coagulant Skin and Quickened Pulse Magic; Blood Tithe,
  Arterial Surge and Communion of Blood None.
- Health costs are not damage: they never break the Bloodbinder's own
  control and get no damage bonus.
- Opened Artery needs its target strictly below 30%.

### Slice 3 proposed defaults (2026-12-14, to confirm)

Taken while the user slept, each proposed and for the user to confirm or
change ([UI-REVIEW.md](../UI-REVIEW.md) lists where to see them):

- *Palette.* Crimson and dark garnet with bone-white highlights: heals,
  wards and bonds `ember-3` over `ember-1`; the brightest heals and the
  swap `ember-6` over garnet; damage and control `ember-2` over `ember-1`;
  the hook, interrupt, swoon and hardened-blood plates `obsidian-12` (bone)
  over garnet. Never the Sunwarden's orange `ember-4`/`-5`, gold, sky,
  teal, leaf or violet. The Gladiator's bleeds share `ember-3`/`-2`, so the
  Bloodbinder's bleeds differ by motion (tested).
- *The bond's colour.* The kit says "a visible red thread". Settled by
  the user: Kinbond's tether is a cord of blood, with a faint edge in the
  side's colour (teal own team, ember enemy) so both sides read whose it
  is (ADR 0113, amended 2026-12-23 and 2026-12-24).
- *Transfer pulses* are a streak in the link ability's trail: a share of
  a blow runs from the struck unit to the one that takes the share, a
  heal's echo or a bond's overheal from the unit healed to the one that
  gains it, the swap from the unit that lost health to the one that gained
  it; Kinbond the thinnest,
  Communion of Blood wider, Exchanged Hearts the widest; Exchanged Hearts
  draws no burst on either unit (the swap sends no heal or blow event).
- *Health-cost bleed.* A small crimson burst at the chest of whoever
  completes a cast paid in health, for every class (the registry's
  `[costs] health = "lifeprice"`); Lifeprice and Bled Thin draw no look of
  their own.
- *Blood bar.* Blood is the Bloodbinder's only resource, so it sits on the
  first resource bar (garnet `ember-2` with a pale `ember-6` spark, not
  sky, and apart from a low health bar's crimson `ember-3`). Its notch marks **10**, the least
  Blood any spell costs (Thinned Blood); 25 (Heartseize) or 40 (Red
  Wellspring) are the alternatives. The mark is for classes that pay
  spells in health only, so the Gladiator's and the PlagueDoctor's bars
  stay as they were.
- *Bled Thin* has no HUD tell (the question below stays open); the health
  bar is its read.
- *Clips.* Every spell plays the cast gesture; Threadwalk and Quickened
  Pulse none. Missing: a **wrist cut** (the health-cost tell), a
  **two-handed offering** (Vital Offering, Red Wellspring), a **hook
  throw and pull back** (Vein Hook), a **clench** (Heartseize, Curdle), a
  **thread toss** (Kinbond), a **step along the thread** (Threadwalk) and a
  **sprint start** (Quickened Pulse).
- *Held item.* None: it is empty-handed. The repository's CC0 Quaternius
  `Chalice` or `Table_Knife` could become a blood chalice or bloodletting
  knife (recoloured to the palette); no Meshy generation without asking.
- *Tooltips.* Communion of Blood reads "Bind up to 3 allies within 30 m of
  you, yourself included" (it read as four); Opened Artery and Exchanged
  Hearts no longer say "shares its cooldown with …", since the page adds
  "Leaves … on cooldown for at least …" from the data. Lifeprice's rates
  are in the guide's Resource line; Exchanged Hearts' tooltip says "Health
  you lose becomes Blood" without its cap of 30 (a passive's gain numbers
  are not placeholders yet).
- *Guide.* The defensive line (237 of 240 characters) and the resource
  line are dense with numbers; the counterplay names the 40 m and 3 s
  leash, the purge, and the 25 and 30 Blood thresholds.

The questions from the proposal:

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
