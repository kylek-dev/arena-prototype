# ADR 0127: Class weapons, swing arcs, look tints and clips in the visuals registry

Date: 2026-12-13. **Status: proposed (implemented on `auto/gladiator-visuals`, Phase 3 Gladiator step e, extended for the Nightblade on `auto/nightblade-visuals`, its step e, for the Sunwarden on `auto/sunwarden-visuals`, its step e, for the Necromancer and its Ghouls on `auto/necromancer-visuals`, its step e, for the Riftcaller and its Tears on `auto/riftcaller-visuals`, its step e, for the PlagueDoctor on `auto/plaguedoctor-visuals`, its step e, and for the Bloodbinder on `auto/bloodbinder-visuals`, its step e, for the Tidesinger on `auto/tidesinger-visuals`, its step e, of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)); the looks are pending the user's review ([UI-REVIEW.md](../UI-REVIEW.md)); two points were decided by the user on 2026-12-13 (see "Decided").** Extends [ADR 0122](0122-spell-visuals-registry.md) (the visuals registry). Builds on [ADR 0053](0053-finished-character-kits.md) (finished kits, the greatsword in `socket_weapon_r`), [ADR 0099](0099-melee-auto-attacks.md) (weapon swings), [ADR 0104](0104-immunity-break-free-and-parry.md) (parries), [ADR 0106](0106-movement.md) (displacements) and [ADR 0125](0125-attack-input-per-class.md) (the attack input).

## Context

Step e of each class asks for "the class's spell looks in the registry, its weapon in hand where it has one, cast and attack clips mapped". The Gladiator, the pilot, showed four gaps in ADR 0122's registry:

- Every Gladiator ability is Martial, so every look was tinted the same sand and gold: a bleed, a sand toss, a parry glint and the crowd's gold dust could not differ in colour.
- A greatsword strike had nothing to draw but a hand flash and a burst (or a projectile flying from the hand, which reads as a spell). Weapon swings, the class's main damage, drew nothing at all.
- No clip played for an instant ability or a weapon swing: the character stood or ran through every strike. Only timed casts, channels and a caster's basic spell played the cast clip.
- An instant move that neither damages nor lays an aura (Broadside's knockback, Headlong's charge) sent no event the visuals used, so it showed nothing on its caster.

The weapon was already in hand: every finished kit held the Gladiator's greatsword (ADR 0053), whatever its class.

## Decision

- **`tint` on a look:** `{ core, glow }`, two palette swatches replacing its school's, checked against `docs/palette.json` like the schools'. Without it a look keeps its school's swatches.
- **A `swing` part:** a weapon's arc around its caster, one ribbon facing the camera: `arc` degrees centred on the facing, `radius` out from the body at `height`, its plane turned `tilt` degrees about the facing (0 sweeps level from the right, 90 chops down from overhead, 180 sweeps back from the left), lasting `duration_ms`: its leading edge crosses the arc in the first 45% of that, then it fades. With `spin` (turns a second) it instead turns about the caster for as long as the spell's channel runs, drawn from the state like the cast glow. Additive and unlit in the one mesh; `limits.swings` caps both the swept arcs kept at once (the oldest goes) and the turning arcs drawn a frame; a hidden caster draws none.
- **`clip` on a look:** `"attack"` (the kits' Attack clip) or `"cast"` (the Cast clip), played by the caster's character on an instant cast of the spell or on a weapon swing. The visuals keep the last clip asked of each unit with its tick (`Effects::gesture`); `character_animation` plays each asking tick's clip once (never again after a reset), the strike for its authored length at 1.3× speed, below airborne and timed casts and above landing and locomotion in priority; the newest gesture replaces an older one, and the stored requests are forgotten when the network world is replaced (a new match or hub world, or a hub slot taken by someone else). Timed casts and channels play the cast clip as before; charges and leaps play the run from their movement.
- **Instant casts show from more events:** besides hits, heals, auras, controls, interrupts and completions (ADR 0122), a `Displaced` names its mover (`Shown::Displaced.actor`, from the wire's `actor`), so a knockback, a charge or a leap flashes, sweeps and asks its clip on the mover once a tick, however many units it moves.
- **A parry glint:** `Parried` bursts the `impact` of the parrier's parry stance look (the aura with a `Parry` effect) on the parrier; a parried weapon swing still sweeps its arc, with no burst on the target.
- **Per class, `[classes.<id>]`:** `weapon`, the model held in the right-hand socket (a `weapons/<name>.glb` served path); `swing`, the look each weapon swing (auto attack) draws, tinted by its own `tint` or else the schoolless swatches. A swing look is refused for a class whose `auto_attack.weapon` is `none`. A class without a `weapon` holds nothing; an optional `[held] default` would give every such class one model (the shipped file names none). `held_weapon::attach` picks the model by the fighter's class from the registry when its kit is ready (one handle per model).
- **The Gladiator** gets 20 looks of its own (every ability and its swings): strikes sweep the greatsword and play the strike clip (Sweeping Cut level, Crowd-Pleaser overhead in gold, Decapitate a steep cut edged in crimson, Heel Cutter low, Serrated Draw a backhand, Pommel Crack and Skull Ringer short, Guardbreaker with the widest shatter, Broadside a wide flat swat with trails behind the thrown); Millwheel turns its arc for the channel; Roar of the Stands, Champion's Guard, Grit, Victor's Draught, Unchained and Champion's Challenge play the cast gesture with motes (gold dust, two crossing steel glints, iron motes, rising heals, quick pale motes at the feet, an ember mark over the challenged head); Fistful of Sand tosses a pale sand orb and leaves grit at eye level; Headlong and Vaulting Strike leave trails (the vault also its landing glyph and burst). Its weapon is the greatsword it already held, and now it alone holds one.

## Proposed (user to confirm)

- Every look's numbers and tints (no browns: sand is `sand-7`/`sand-8` and the pale golds; bleeds `ember-3`/`ember-2`; steel the light stones).
- The strike clip is the kits' unarmed Attack (a punch) at 1.3×: the greatsword is swung one-handed by a punch until two-handed clips exist (ADR 0053's next step). The strike plays full-body, so a Gladiator striking on the run slides in the strike pose, as a caster's cast clip already does.

## Decided (the user, 2026-12-13)

- **A class without a weapon of its own goes empty-handed.** Only classes mapped in the registry hold a model: today the Gladiator, its greatsword. Every other class (the casters, the default `test` class and so browser practice, the classes still without kits) holds nothing; until now every finished kit held the greatsword (ADR 0053). `[held] default` is left unset.
- **The clip order:** the **two-handed swing** is made first (it serves the auto attack and most strikes); the other missing clips below follow in no set order.

## Consequences

- A class's step e is data: its looks, `tint`s, `clip`s and `[classes.<id>]` entry; the client's tests check them at once.
- **Missing clips, recorded for the art backlog** (the two-handed swing first, the user's decision; the rest unordered): a two-handed swing for the auto attack and most strikes, an overhead chop, a spin for Millwheel (the channel plays the cast clip), a leap for Vaulting Strike (a leap has no height in the rules and plays the run; no visual arc either), a charge for Headlong (it plays the run), a roar or shout for Roar of the Stands, a guard pose for Champion's Guard, and a drink for Victor's Draught (each plays the cast gesture).
- Each held weapon remembers its model; when its fighter's class (from the snapshot drawn) maps to another model, it is removed and its socket filled again with the right one.
- `Displaced` now flashes the mover of every instant move, for every class (Test Shove and the other fixtures too).
- No wire, rules or data-version change beyond the Gladiator's `vfx_id`s (the registry is not hashed, ADR 0122); the client's `Shown::Displaced` carries the mover the wire already sent.

## The Nightblade (Phase 3 Nightblade step e, 2026-12-13, proposed)

- **Its looks are data, with one new part option.** 23 looks of its own (its 22 abilities and its weapon swings, `nightblade-blades`): Blade strikes sweep short, quick steel arcs (`night-12`/`night-10`; Quiet Severance a thin line seamed in `ember-3`, Dusk Verdict a falling blow in `ember-4` into violet, Severed Word cold grey, Hiltfall a white overhead chop with stars over the stunned head) and play the strike clip; Umbral techniques are violet-black and moonlight (the arcane swatches, `arcane-6` and `sky-7` for moonlight, `sky-2` for night's blue) and play the cast gesture; Twilight Reel sweeps a 340° spin, Nightburst a low 360° ring. Additive parts cannot draw dark smoke, so its "black" smoke is dim deep violet motes, and the stealth shimmer (ADR 0112) stays the Veil's look.
- **A `crescent` projectile shape and `returns`.** (The shape was removed on 2026-12-18: Crescent Toss draws its blade as a cinematic look now, ADR 0132, and no other look used it. `returns` stays.) Crescent Toss's blade is a short arc spinning flat as it flies (`shape = "crescent"`), and with `returns = true` a projectile flies back from the target to its caster's hand once it lands, bursting nothing on the way back. The way back is a projectile like any other: it needs both ends shown, so it vanishes when either slips into hiding (a thrower drawing the Veil).
- **A pair in hand (amended 2026-12-18).** The Nightblade first went empty-handed for want of a model. The user made one, the Moonlit Voidblade (provenance in [assets/README.md](../../assets/README.md)), and `[classes.nightblade]` names it twice: `weapon` in the right hand and the new `weapon_left` in the left (`socket_weapon_l`, ADR 0053). Both grip sockets share their axes, so one model serves both. `weapon_left` needs a `weapon`; only the Nightblade has one. Sheathed, the pair crosses on the back in a pose of its own, fitted to both bodies' backs (`BACK_PAIR` in `held_weapon.rs`); a single weapon keeps the greatsword's.
- **Clips.** Blade strikes, thrown blades and the weapon swings ask the Attack clip (the unarmed punch at 1.3×); Hollow Rend too; the shadow techniques, the Veil and the self guards ask the Cast gesture; Shadeslip and Moonrun ask none (no blink or sprint clip; the run plays from the movement). Missing, after the two-handed swing: a one-handed slash alternating hands, a throw, a stealth crouch, a blink, a sprint, a crossed-blade guard and a spin (Twilight Reel, shared with Millwheel).
- **Data version.** The class file changes only its `vfx_id`s, which are hashed with combat data, so the data version moves as it did for the Gladiator; tints, clips and held models stay in the client-only visuals file.
- **Hiding is unchanged.** Every look goes through the same gates: a unit hidden from the viewer draws no flash, arc, gesture, flight, motes or streak, and only what lands on a shown unit bursts there. So a Veiled Nightblade's Shroud the Eyes, Shadeslip and Moonrun (which keep the Veil) show the shrouded enemy only the burst and the shroud on its own head; the Veil's faint smoke, Become the Dark's motes and Moonless Hour's halo show to whoever sees the Nightblade (itself, its allies, an enemy within the Veil's few steps). Umbral Double's shade repeats a blow by drawing that ability's look on the shade, only where the shade is seen, and swings no weapon of its own; Pall of Night's star follows its ring, which everyone sees where it was laid, a hidden owner's included (ADR 0112: a hidden fighter keeps its own areas), so it shows where the zone is, never where the Nightblade stands.

## The Sunwarden (Phase 3 Sunwarden step e, 2026-12-13, proposed)

- **Its looks are data.** 25 looks of its own: its 22 abilities, its two
  passive abilities and its weapon swings (`sunwarden-hammer`). Hammer
  blows sweep hot-iron arcs (`stone-7` into `gold-3`/`gold-4`) and play the
  strike clip, Anvilfall and Sundown from overhead (Sundown the biggest
  arc and burst, Anvilfall sparks over the stunned head); chain abilities
  are cold iron with an orange edge (`night-11` into `ember-4`) and fly a
  fast, long-tailed shard as the chain (no chain model) with the strike
  clip, Chain Haul, Chainvault and Rescue Chain leaving a ribbon on the
  unit moved; Radiant arts are white heat and gold (`sand-8`, the gold
  ramp's light end), molten ones ember (Molten Vigil's glow about the
  hammer and arms, Crucible Blow's spill); Slagskin and Slagburn are a red
  crack glowing through dim grey. Radiant self arts, Ember Mend, Burn
  Clean, Kiln Flash and Hearthring play the cast gesture; Kindled Stride
  none (no sprint clip). Kiln Flash, a timed cast, draws its swelling
  glow while cast and a burst and a dazzle on each enemy caught (a timed
  cast sweeps no arc).
- **Passives may name a look.** A passive ability's auras and procs drew
  nothing (slice 2.3: a passive's state is no event to show). The kit file
  makes two passive tells visible, so a passive ability that names a
  `vfx_id` now draws that look like any ability, and one without still
  draws nothing (the test classes' passives are unchanged): Sun Tithe
  flies a faint thin gold mote from the Sunwarden to each ally it shields
  and turns slow gold motes about the bearer while the shield holds;
  White Heat turns two white motes about the hammer hand while it holds 60
  Zeal. Neither has a cast glow, an arc or a clip, so a passive still
  never flashes or gestures.
- **Empty-handed.** No hammer or chain model exists, so
  `[classes.sunwarden]` names only its swing look and the Sunwarden holds
  nothing, never the greatsword ([ART-PRODUCTION.md](../ART-PRODUCTION.md)).
- **Data version.** The class file changes only its `vfx_id`s (hashed with
  combat data, so the data version moves as for the other classes); tints,
  clips and the swing stay in the client-only visuals file.
- **Hiding is unchanged.** Every look goes through the same gates: a
  thread needs both its ends shown, motes their bearer, and a hidden
  Sunwarden draws no flash, arc or clip.

## The Necromancer (Phase 3 Necromancer step e, 2026-12-14, proposed)

- **Its looks are data.** 21 looks of its own, one per ability. Shadow
  arts are bone over grave violet (`obsidian-12`/`-11` cores, `arcane-1`
  to `-3` glows: greyer than the Nightblade's violet), Necromancy
  soul-light teal (`teal-3` to `-5`, or bone over teal), Rend the Ward the
  pale gold of the ward it tears. Reaper's Crescent sweeps a 90° scythe arc
  3.2 m out and plays the strike clip; Choir of the Unburied a pale ring at
  head height through its 8 m; every other spell plays the cast gesture
  but Ashen Flight and Funeral March (no dash or sprint clip). Gravetide
  crowns the head with drifting ash for 15 s (told apart from the
  Nightblade's still halo by its drift and colour); Gravemire and Carrion
  Bloom draw glyphs in their circles, brightest in the warning. The
  Necromancer is a caster with no weapon of its own: no `[classes]`
  entry, so it holds nothing and swings nothing.
- **The palette rule is tested, and so are look-alikes.** Every Shadow
  ability but Rend the Ward has an obsidian core and an arcane glow, and
  every Necromancy ability a teal core or an obsidian core over a teal
  glow. After review (2026-12-14: Soulwither read like the Nightblade's
  Hollow Rend, Choir of the Unburied's fear like its Hiltfall stun), no
  lasting mark of the Necromancer's may be near another class's in both
  colour (each swatch within 90 of 255 in sRGB) and motion (fewer than
  two of mote count, radius, height, spin and bob apart). Soulwither is
  now a narrow rising column of bone over violet, Choir a wide, loose
  ring of wailing faces turning backwards. The same measure finds older
  pairs among the other classes (left to their review, UI-REVIEW.md).
- **Summoned units may name looks** (new: the registry's `units` table,
  keyed by the combat data's unit id). `swing` is the look each of the
  unit's swings draws (its arc on the unit, its burst on the target, its
  clip on the unit), `rise` the burst drawn on it as it rises (on
  `Summoned`, now passed to the client's visuals), and `body` a look whose
  motes circle it for as long as it stands (its mark until it has a
  model). It takes an aura slot only after every unit's real auras have
  theirs, its own unit's and the frame's, so a Ghoul's eyes never hide a
  curse or a shield. A unit without an entry draws
  none of these, so the Nightblade's shade still swings nothing of its
  own. Each is checked: the unit exists, the look exists and has the part
  it needs (every unit swings: the combat data refuses a unit whose
  `attack.swing_ms` is 0). The Ghoul: a short claw arc in bone and teal,
  a soul-light burst as it rises, two faint teal eyes. Its body stays the placeholder summon body (no Ghoul
  model; a Meshy model is the user's call).
- **A summon's blow restarting its owner's aura draws no cast.** The
  Hollow Host restarts Hollow Brand on each Ghoul claw (`AuraRefreshed`
  from the Necromancer). Drawn as a laid aura, that made the Necromancer
  flash, gesture and fly a projectile for every claw. A refresh of
  `actor`'s spell on a unit one of `actor`'s summons swung at in the same
  tick now only bursts on the bearer at the look's `periodic` scale (once a
  tick), and only if the look has one; any other refresh draws as before.
  So the client tells refreshes from new auras (`Shown::Applied`'s
  `refreshed`). A recast on an already branded unit in a tick a Ghoul
  claws it draws the same small flare (the brand needs no recast while
  Ghouls claw).
- **Summons an ability eats fly to its caster.** On `Despawned` with
  `Consumed` (now passed to the client's visuals), a unit whose owner cast
  an ability with `summons.consume` this tick streaks from where it was
  last drawn to its owner along that ability's `trail` (Ossuary Mantle's
  bone ribbon), when the viewer sees the owner. A unit an area spends
  (Carrion Bloom's burst) draws nothing more than the area's own look.
- **Data version.** The class file changes its `vfx_id`s and tooltips
  (hashed with combat data, so the data version moves); tints, clips and
  the unit looks stay in the client-only visuals file. No protocol
  change: `Summoned` and `Despawned` were already sent.
- **Hiding is unchanged.** A hidden Ghoul draws no claw arc, gesture,
  rising burst or eyes; its target still bursts; a streak needs its owner
  shown.

## The Riftcaller (Phase 3 Riftcaller step e, 2026-12-14, proposed)

- **Its looks are data.** 22 looks of its own, one per ability, and one
  for Brimming's hidden ability (a passive naming a look draws it, as the
  Sunwarden's White Heat). Rifts are cold white-blue seams (`sky-7`/`-8`
  cores over `sky-1` to `-4` glows: colder and bluer than the Nightblade's
  violet and the Necromancer's bone); its arcane fire keeps a white or
  ember core over an ember glow (Rift Bolt, Sundering Lance, Seam Collapse,
  Fold Shut, Seamrend, Brimming), and Ashfall Breach rains ember over amber
  (`ember-5` over `gold-3`). The kit's words are violet-white seams in
  amber: violet stays in the Tear's glow alone (proposed, to confirm).
  Every spell plays the cast gesture but Stepthrough and Frictionless (no
  step or sprint clip). No `[classes]` entry: it holds nothing and swings
  nothing. The palette rule is tested (seams `sky-6` to `-8` over a sky
  glow, fire over an ember glow), and its lasting marks join the
  Necromancer's in the cross-class look-alike test (its 22 marks against
  every other playable class's: none near in both colour and motion; since
  the merge with the PlagueDoctor's step e, a run of the shared helper of
  its own, the PlagueDoctor's marks included).
- **Moves read by their parts, with no new code.** A teleport or swap
  streaks along its look's `trail` from where its unit left to where it
  landed (Stepthrough, Misplace's enemy, both units of Crossing Seam); a
  knockback or pull draws its ribbon from the state (Repulse Seam, Seam
  Collapse). Misplace's streak is the kit's widest and brightest.
- **Anchors may name a look** (new: the registry's `anchors` table, keyed
  by the combat data's anchor id; `look` names a look of `vfx`). The
  anchor marker keeps its edge in its side's colour (teal for the viewer's
  team, ember for the other, ADR 0117) and draws a narrower core inside it
  in the look's core colour, its diamonds turned 45° from the edge's so no
  face of the core lies on an edge face (blended, drawn after the edge).
  The look's motes drift about each anchor. An anchor kind without an
  entry draws its edge alone (the test kit's Tear). Every viewer sees
  every anchor and its motes, a hidden owner's included, as the rules show
  anchors to both teams. Checked: the anchor exists and the look exists;
  an anchor has no school, so a look without a tint takes the schoolless
  swatches.
- **A flaring anchor shows its spell's ring.** While an anchor flares (an
  `AroundAnchors` area's delay, ADR 0117), the flaring spell's `ground`
  glyph is drawn round it at that spell's radius and the glyph's warning
  brightness: Seam Collapse's five-pointed ember glyph in each Tear's 5 m.
  It counts toward the `ground` glyph cap.
- **Data version.** The class file changes its `vfx_id`s, tooltips and
  guide (hashed with combat data, so the data version moves); tints,
  clips and the anchor look stay in the client-only visuals file. No
  protocol change.

## The PlagueDoctor (Phase 3 PlagueDoctor step e, 2026-12-14, proposed)

- **Its looks are data.** 21 looks of its own, one per ability. Poison is
  sickly green (pale `leaf` cores over deep `leaf` glows), bile yellow
  over green for Bile Needle, Choke Spores and Contaminated (`gold-5`),
  alchemy amber over green (`gold-4` over `leaf-2`). No brown (the kit's
  ochre spores are drawn bile yellow), no teal or bone (the Necromancer's)
  and no violet glow (the Nightblade's), all tested. Every spell plays the
  cast gesture but Censer Vault (no clip; the run plays from the
  movement). The PlagueDoctor is a caster with no weapon of its own: no
  `[classes]` entry, so it holds nothing and swings nothing.
- **Look-alikes are tested for it too.** The Necromancer's cross-class
  test (no lasting mark near another class's in both colour and motion)
  is now one helper run for both classes; the Necromancer's Clutching
  Dead and Funeral March and the Nightblade's Hollow Rend and Pall of
  Night shaped the PlagueDoctor's sleep, root, smoke and shield marks.
- **A strain's jump draws its thread** (new: `Spread`, already on the
  wire, now passed to the client's visuals). On `Spread`, a ribbon of the
  strain's `trail` part runs from the carrier to the new host when the
  viewer sees both, and the copy's `AuraApplied` that follows draws no
  cast. A look's `trail` thus also means a strain's thread.
- **An aura laid without a cast draws no cast.** Before, every aura event
  made its caster flash, play its clip and fly a projectile. Now an aura
  whose effect number is one of its spell's zone rules (the Censer smoke's
  slow; also the Necromancer's Gravemire mire), one a proc lays on the
  unit that set it off (`to = "Other"`: Contaminated), one a zone of the
  caster's lays for another ability (`ApplyAura` in a live zone: Fume
  Flask's Sallow Fever), or a jumped copy only bursts on its bearer at the
  look's `periodic` scale, once a tick. The client needs the aura's effect
  number for this (`Shown::Applied` now carries it; controls carry none).
  A direct cast of the same ability bursts with its own blow first, so a
  Toxic Dart thrown into the cloud still flies and flashes.
- **A proc's aura on another unit may have its own look** (new: the
  registry's `procs` table, keyed by ability id). It is drawn, motes and
  landing burst, on the unit that set the proc off, in place of the
  ability's own look: Quarantine Shroud names `contaminated`, so the
  striker's mark is not the ally's veil. Checked: the ability exists, has
  a proc with `to = "Other"`, and the look exists with an `aura` part.
- **Data version.** The class file changes its `vfx_id`s, tooltips and
  guide (hashed with combat data, so the data version moves); tints,
  clips and the `procs` look stay in the client-only visuals file. No
  protocol or rules change.
- **Hiding is unchanged.** A thread needs both its ends shown; a flare
  its bearer; a hidden striker draws no Contaminated motes.

## The Bloodbinder (Phase 3 Bloodbinder step e, 2026-12-14, proposed)

- **Its looks are data.** 23 looks of its own, one per ability, in
  crimson and dark garnet with pale bone-white highlights: heals, wards
  and bonds a crimson core over a deep garnet glow (`ember-3` over
  `ember-1`), the brightest heals and the swap a pale blood-white core
  (`ember-6`) over garnet, damage and control dark garnet (`ember-2` over
  `ember-1`) or bone-white (`obsidian-12`) over garnet for the hook, the
  interrupt, the swoon and the hardened-blood plates. It never uses the
  Sunwarden's orange and salmon embers (`ember-4`, `-5`), gold, sky, teal,
  leaf or violet (tested). Every spell plays the cast gesture but
  Threadwalk and Quickened Pulse (no step or sprint clip). No `[classes]`
  entry: it holds nothing and swings nothing. Its 13 lasting marks join
  the cross-class look-alike test; Quickened Pulse's racing motes were
  moved apart from the Sunwarden's Chain Haul, and its bleeds' motion
  (drops falling at the chest, a thin trickle, a heavy ring at the feet)
  apart from the Gladiator's ember bleeds.
- **A link moving health pulses along it** (new: `Transferred`, already
  on the wire, now passed to the client's visuals). On a transfer naming
  its link ability (Kinbond's share of a blow, a bond's overheal,
  Communion of Blood's split and echo, Exchanged Hearts' swap), a streak
  of that ability's `trail` runs from the event's `from` to its `to`, once
  a tick per pair: a share of a blow from the struck unit to the one that
  takes the share, a heal's echo or a bond's overheal from the unit healed
  to the one that gains it, the swap from the unit that lost health to the
  one that gained it, when the viewer sees both. A
  transfer without a link ability, or a link look without a trail (Grave
  Wardens' guard), draws nothing. The bond tether itself
  (`bond_tether.rs`, ADR 0113) is unchanged: a side-coloured line both
  teams see, teal for the viewer's team and ember for the other; the
  pulses and the bearer's motes carry the class's colour.
- **A health cost bleeds on its payer** (new: the registry's `costs`
  table, `health = "<look>"`, for every class). As a cast completes whose
  definition as its caster casts it costs health (`Fighter::spell`, so
  Ichor Carapace, paying in Blood, leaves none), the look's `impact`
  bursts at the caster's chest, once a tick per spell, when the viewer
  sees it: `lifeprice`, a small crimson bleed. Checked: the look exists
  and has an `impact` part. No look named, no burst.
- **Vein Hook returns.** A look's `returns` (the Nightblade's crescent) is
  used on a shard for the first time: the bone hook flies back to the hand
  with the life it leeches.
- **Data version.** The class file changes its `vfx_id`s, tooltips and
  guide (hashed with combat data, so the data version moves); tints,
  clips, the pulses and the `costs` look stay in the client-only visuals
  file. No protocol or rules change.
- **Hiding is unchanged.** A pulse needs both its ends shown, a cost's
  bleed its payer.

## The Tidesinger (Phase 3 Tidesinger step e, 2026-12-14, proposed)

- **Its looks are data.** 22 looks of its own, one per ability, in the
  sea's deep blue-green and foam white with pearl highlights: every glow
  the deep sea (`cerulean-1`), the slate swell (`stone-1`) or the abyss
  (`teal-1`), under a foam-white (`night-12`), spray (`stone-7`),
  sea-foam (`teal-5`) or pearl-nacre (`arcane-6`) core. It never uses a
  sky swatch (the Riftcaller's cold white-blue) or the Necromancer's teal
  glows (`teal-2`, `-3`), ember, gold or leaf (tested). Every spell plays
  the cast gesture but Wavecrest Glide, Flowing Stride (the run plays from
  the movement) and Sink Beneath (no melt clip). No `[classes]` entry: it
  holds nothing and swings nothing. Its 11 lasting marks join the
  cross-class look-alike test; Breakwater Veil's wall, Sunken Bell's rings,
  Saltlash's salt and Shoalsleep Air's motes were moved apart in motion
  from the Necromancer's Ossuary Mantle, Funeral March and Dread
  Visitation, the PlagueDoctor's Slumber Phial, the Bloodbinder's
  Bloodless Swoon and the Riftcaller's Bent Haven, whose glows sit near
  its own.
- **Its peels read as water moving.** Spindrift Ring sweeps a 360° ring of
  foam round her; Floodtide Canticle turns a column of water about her
  for as long as she sings (a channelled swing's `spin`); Rolling Breaker,
  Dragging Eddy's end-of-zone pull, Drawn Ashore and Wavecrest Glide leave
  a ribbon behind each unit moved (the `trail` part, from the state);
  Dragging Eddy turns a fast six-armed whirlpool glyph in its circle.
- **A timed cast shows its footprint** (new, for every class:
  `ground_areas::casting`). While a timed cast runs whose spell's area is
  a circle at its ground point or a line, its footprint lies on the
  ground as a telegraph in the side's colour (teal for the viewer's team,
  ember for the other, ADR 0102): Brimwater's 8 m ring where it will land
  (with its look's glyph inside, `spell_vfx`), Rolling Breaker's 18 m ×
  4 m strip from the caster toward its target (else along its facing).
  Today no other class has such a cast (the test fixture's Ground Mend
  does). Built from the cast state already on the wire (`point`,
  `target`); a hidden caster's cast draws none. A line's frame and fill
  are new meshes in `ground_areas.rs`; a line's lasting area and cone
  telegraphs are still not drawn.
- **The beat is shown** (new: the registry's `tempo` table, `beat =
  "<look>"`, for every class). While a fighter's beat is open (its last
  on-GCD spell's school and the ticks left, already on the wire, ADR
  0108), the look's motes lie under it, pulsing, for every viewer who
  sees it: `on-the-beat`, a wide ring of eight pearl droplets (the kit's
  "pulsing ring of droplets under her, visible to everyone"). Checked: the
  look exists and has an `aura` part. No look named, no ring.
- **Data version.** The class file changes its `vfx_id`s, three tooltips
  and the guide (hashed with combat data, so the data version moves);
  tints, clips, the footprints and the beat look stay client-side. No
  protocol or rules change.
- **Hiding is unchanged.** The beat ring and a cast's footprint need their
  unit shown.

## The Wildkeeper (Phase 3 Wildkeeper step e, 2026-12-15, proposed)

- **Looks** for all 21 abilities and Harry's bite (`assets/data/visuals.toml`, the Wildkeeper section): the deep woods, a pale lichen (`leaf-6`, `-7`), pollen or sap gold (`gold-5`, `-6`) or pale heartwood (`sand-7`) core over a deep moss shade (`leaf-1`), amber sap (`gold-3`) or black bark (`night-5`); no mid-green glow (the PlagueDoctor's), teal, sky or violet, nothing brown. Its lasting marks are checked against every other class's in colour and motion (`marks_apart`); five were moved apart from the Bloodbinder's, Necromancer's, PlagueDoctor's, Sunwarden's and Tidesinger's.
- **The hound acts:** its commands (Sharp Bark, Bowl Over, Bristling Howl, Gnaw Away, Stand Over, Send the Hound) burst on their target with no flight from the keeper's hand; its leaps leave a ribbon behind it (their `trail`, from the motion state). Stand Over's link pulses from the friend to the hound along the same `trail` each time the hound takes a share of a blow (the Bloodbinder's link pulse, ADR 0113).
- **A companion's orders** (new, the registry's `units` entry: `guard_sign`, `harry_sign`, `guard`, `harry`, `heel`, only for a unit with `companion`). Everyone who sees a companion sees its order as a sign above it, `guard_sign`'s motes while it guards and `harry_sign`'s while it harries (an `Attack` order), nothing at heel (the kit file's counterplay: the order "is shown above it"). Its owner (the viewer, actor 0) also sees the order's look's motes circle the unit it marks, and as a new order is given its burst there (Heel: on the companion, only when called: an order that ran out by itself, its time up or its unit fallen, hidden or beyond the leash, returns it to heel unburst). Read from each unit's order, already on the wire; a companion first seen, regrown or replaced bursts nothing, and a replaced world forgets what it saw. Checked: the signs, `guard` and `harry` have an `aura`, `heel` an `impact`. Its signs and rings join its class's lasting marks in `marks_apart`.
- **Zone pulses** (for every class): a direct blow of a spell whose own effects neither hit nor heal while its zone's rules do (Pack Oath, Crimson Font, Ashfall Breach, Fume Flask) is a pulse of its zone. Such an instant spell sends no `CastCompleted`, so a pulse within its zone's first interval (by the zone the arena holds) is the cast's gesture: the caster's flash, swing and clip and the full blow, as before. Every later pulse bursts at the look's `periodic` scale on the unit it reaches, with no flash, swing or clip (before, the caster gestured every pulse). Ashfall Breach's look gains a `periodic` for its embers each second.
- **Clips:** every spell and command plays the cast gesture but Sink to the Roots, Trade Ground and Loping Stride (none); the hound's bite plays the strike on its placeholder body. **Held item:** none (empty-handed, no weapon swings).
- **Data version.** The class file changes its `vfx_id`s, tooltips and guide (hashed), so the data version moves; the looks stay client-side. No protocol or rules change.

## Alternatives considered

- **Tints per ability in the class file.** Colour is presentation; the class files are hashed combat data (ADR 0122).
- **Keying swing looks and models by weapon kind (`two_handed`).** Two classes with the same kind of weapon (the Nightblade and the Sunwarden are both one-handed) would share one look and one model; by class each has its own.
- **Driving clips from cooldown edges, as the basic spell's cast clip is.** Abilities without a cooldown (Heel Cutter, Serrated Draw) never show an edge, and an enemy's cooldowns are not on the wire (ADR 0109); the events every viewer receives are.
- **A projectile or a ground glyph for strikes.** They read as spells; a blade's arc reads as a blade.

## The casters hold weapons (amended 2026-12-27)

- **Each caster names a `weapon`** and no `swing`: scythe, bell staff, crook, vial cane, needle, split staff (`assets/README.md`, "Class weapons"). They still have no auto attack, damage or swing of the weapon; every spell plays the clip it played with empty hands. This replaces "empty-handed" in the class sections above.
- **They stand up in the hand** (`[weapons.<name>] carry`, `staff_carry.rs`). The gaits, casts and jumps were posed with empty hands: a staff in that fist lies level standing, swings through 80 degrees on the run and goes 35 cm into the ground on her landing. After each frame's pose the right hand turns about its wrist, 45 degrees at most, towards one direction before the bearer, and then lays the weapon down as far as its foot needs to stay 4 cm off the ground. Swung weapons have no `carry`.
- **On the back** a staff hangs head up over the right shoulder (`back` with a `tilt` past 180); the needle hangs point down, as a sword does. The scythe's blade is turned to the right, away from the head: turned the other way it arched over the bearer. It hangs 33 cm lower since the user saw it in the game ("sits too high on the back and should be lower"), its foot down by the left hip; accepted in the game on 2026-12-27, as was the crook's smaller curl.
- **The middle of a staff lies on the spine** (the user, of the bell staff: it "sits a bit off-center in the back"). Seen from behind, the middle between its head's top and its foot is on the spine or up to 6 cm to the bearer's left, between the shoulder blades and the middle of the back, so about as much shows past the right shoulder as past the left hip. `grip` places the hand's place on the shaft, not the middle: a staff held near its head, set by its grip, hangs too low and too far left. The bell staff's middle was 20 cm off. The user accepted its new place in the game on 2026-12-28, and the split staff where it is.
- **In the hand** the split staff is turned 100 degrees about its own length (`ROLL` in `scripts/finished_kit/weapon_hold.py`), so the camera behind sees both blades; as the others are held it saw them edge on.
- **Measured** by `scripts/weapons/weapon_clear.py` through the kits' clips on both human bodies' bare skin; outfits and hair are not in it. In the cast clips a shaft can still brush the right leg, by up to about 6 cm.
