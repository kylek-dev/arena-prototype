# Ability effects: ribbons, blade wakes and swipes

Every class ability that draws one today, what its data
(`assets/data/classes`) says it does, and what it should show instead.
The user, 2026-12-25: auto attacks stay faint; the important effects are on
the abilities; an effect tells what the ability does, never a coloured swipe
along the blade. Written 2026-12-25; "draws today" is read from
`assets/data/visuals.toml` (moment, count and sprite). Two are done as
samples and liked ("im good with it"); the Nightblade is built since, and
the other classes wait for the user's look at it. "Keep" means a ribbon that
already is the ability's own matter.

"Weapon wake": its clip is a dagger swing, so the weapon's own faint trace
(`nightblade-blades`, in the weapon's colours) is drawn under it too. 9
abilities share it, all the Nightblade's: twinfang_cut, quiet_severance, hollow_rend, twilight_reel, dusk_verdict, severed_word, hiltfall, crescent_toss, pinned_shadows.

Not here: abilities that draw none of these. Summons' natural weapons (the
Ghoul's claw, the hound's bite) also swipe, in tints of their own.

Shared art: `scripts/vfx/render_told.py` makes `cleft`, `pour`, `gobs`,
`wound`, `scar`, `crater`, `stones` and `rubble`, tinted per look, so other
classes can use them. The infusions' blood art (branch `pass/infusions-2`,
`scripts/vfx`) would suit Bursting Vessels, Thinned Blood, Sweeping Cut,
Decapitate and Serrated Draw once it is in main; do not make it twice.

## Bloodbinder

| Ability | Does | Draws today | Should show |
|---|---|---|---|
| Vital Offering | heals an ally 4,800, paid in own health | projectile 1×ribbon-ink | keep: a strand of the caster's blood flies to the ally; no blade in it |
| Red Wellspring | heals 9,600 | projectile 1×ribbon-ink; impact 5×ribbon-ink; impact streak | keep: blood wells up inside the target |
| Communion of Blood | heals 4,500 around, links allies 8 s, blows shared | cast 1×ribbon-ink; trail 2×ribbon-ink; impact 2×ribbon-ink; aura 6×ribbon-ink | keep: veins from body to body; each shared blow should run along them |
| Clotting Ward | absorbs 6,000 for 8 s | impact 1×ribbon-ink; aura 2×ribbon-ink | keep, but the clot should thin and crack as it is used up |
| Opened Artery | heals 15,750 below a health threshold | projectile 2×ribbon-ink; impact 2×ribbon-ink | keep: one hard gush that shuts the target's wounds |
| Vein Hook | 2,520 blood damage, heals the caster | cast 3×ribbon-ink; projectile 3×ribbon-ink; impact streak | keep: a hook goes in and blood is drawn back to the caster |
| Arterial Surge | next Vein Hook instant and tripled | aura 1×ribbon-ink | keep: a vein beating round the caster's arm until it is spent |
| Bursting Vessels | 3,600, then 300 a second for 6 s | impact 2×ribbon-ink; impact streak | vessels split under the skin; one more bursts at each tick |
| Curdle | interrupts, locks the school | impact 2×ribbon-ink | blood clots in the throat: the cast's light goes out behind it |
| Heartseize | stun 3 s | impact 2×ribbon-ink | a fist of clotted blood shut round the chest, still while it lasts |
| Bloodless Swoon | incapacitates 6 s, damage breaks it | cast streak; impact 2×ribbon-ink | colour drains out of the victim into the floor; pours back when it breaks |
| Vertigo Bloom | incapacitates enemies around, 3 s | swing 4×ribbon-ink | keep the pulse outward, lose its arcs: each victim's own ring sways instead |
| Leaden Veins | slows 50% for 6 s | impact 2×ribbon-ink | veins set hard round the legs, dragging on the floor |
| Congealing Pool | a pool that roots those who step in | ground 2×ribbon-ink; ground streak | keep: the pool's strands climb whoever it roots |
| Threadwalk | moves to the bonded ally | trail 6×ribbon-energy/ribbon-ink | keep: pulled along the bond's own thread |
| Thinned Blood | 300 a second for 12 s, healing -30% | cast streak; impact 1×ribbon-ink; impact streak; aura streak; aura_end streak | thin blood that will not stop running, never clotting |
| Shoulder the Wound | moves an ally's harm to the caster | cast streak; projectile 1×ribbon-ink; impact 1×ribbon-ink | keep: the ally's dark goes over to the caster and stays on them |
| Kinbond | a lasting bond; damage moves over | projectile 3×ribbon-ink; trail 3×ribbon-ink; impact 3×ribbon-ink | keep: the cord, thin until a blow runs down it |
| Exchanged Hearts | swaps two health pools | trail 3×ribbon-ink | keep: two streams crossing at the same moment |

## Gladiator

Built 2026-12-28 as the last column says (`assets/data/visuals/gladiator/`).
Since then no layer of it turns with the camera (ADR 0221): wounds lie on the
body, cuts and furrows stand in the world. That rework waits for the user's look.
The user approved all 19, looks and sounds, the same day, and asked for
changes to Champion's Guard, Grit and Victor's Draught; those are built and
wait for the user's look. "Draws today"
is what each drew before.

| Ability | Does | Draws today | Should show |
|---|---|---|---|
| Sweeping Cut | 1,800; +15 resource | swept arc 170° | blood and torn cloth leave the victim along the cut; no arc |
| Crowd-Pleaser | 4,200, or 5,400 on a stunned target | swept arc 150° overhead | a split helm's worth of sparks; on a stunned one the floor breaks under them too |
| Millwheel | spins: 900 to each marked enemy per pulse | swept arc 220° | dust and grit dragged round at the feet, a nick on each one struck |
| Decapitate | 4,800 above, or 5,000 below, a health threshold | swept arc 160° | one dead-straight dark line at the neck, a beat of nothing, then the gout |
| Pommel Crack | 600 and interrupts | swept arc 70° overhead | a blunt knock at the jaw; the cast's light bursts apart in the hands |
| Skull Ringer | 900 and stun 4 s | swept arc 90° overhead | a dented ring of air round the skull, dust shaken loose; must not copy Hiltfall's hanging stone |
| Heel Cutter | 900, slow 50% for 8 s | swept arc 110° | a low nick at the tendon, then blood drops behind each dragged step |
| Broadside | knocks enemies back 5 m, no damage | swept arc 120°; trail | a slab of air and dust shoved off the flat of the sword; furrows where they slide |
| Headlong | charges the target; +20 resource | trail | flagstones cracking under each stride, dust thrown back |
| Vaulting Strike | leaps; the landing deals 1,200 during Roar of the Stands | trail | a kick of dust at take-off, a crater of slabs at the landing |
| Serrated Draw | 1,200, healing -35% for 10 s | swept arc 130° overhead | a ragged wound with torn lips that stays open and wet |
| Guardbreaker | breaks shields, purges, 1,800 | swept arc 140° overhead | the shield itself shatters off the victim in plates; a dull thud when there is none |
| Roar of the Stands | 12 s: +20% damage, Momentum gains doubled, Vaulting Strike's landing hurts | gold burst; 12 motes round the body | the stands stamping: dust and grit jump off the floor round the feet on each beat, petals thrown down |
| Fistful of Sand | enemy within 5 m incapacitated (blinded) 3 s, broken by damage | an orb thrown; 6 motes at the face | a ragged spray of grit from hand to eyes; it cakes the face and runs down it until the blindness ends |
| Champion's Guard | 6 s: parries weapon blows from the front 180°, other damage -30%, +10 Momentum a parry | two glints circling the chest | a half circle of floor broken in front, left where it broke; sparks off the blade on the side it guards, turning with it; steel on steel, seen and heard, at each parry |
| Grit | 6 s: damage taken -30%, +5 Momentum a hit taken | 4 grey motes | feet set; pale grey stone caked on body and armor in a cracked crust, lighter than the floor, shedding, broken off at the end |
| Victor's Draught | heals 2,100, then 262 a second for 8 s | gold burst; 3 rising motes | a gilt cup raised overhead and emptied, pale ale splashing, the cup broken on the floor; a gust of steam with each second's healing; nothing red |
| Unchained | removes roots and slows, immune to them and +30% speed for 5 s | 5 pale motes at the feet | irons burst off the ankles and are left lying; dust kicked off the heels while it runs free |
| Champion's Challenge | enemy within 20 m deals -30% to all but the Gladiator for 6 s; its hits on them give +5 Momentum | an ember mark turning over the head | a gauntlet thrown at its feet, a greatsword hung point down over its head for as long as it is called out |

## Necromancer

Built 2026-12-30 for all 21 abilities and the Ghoul (`assets/data/visuals/necromancer/`,
[ADR 0226](../docs/decisions/0226-the-necromancers-grave-matter.md)); what each shows is the table in
[docs/classes/necromancer.md](../docs/classes/necromancer.md#how-it-looks). Pending the user's look. "Draws today"
below is how the four on this list began.

| Ability | Does | Draws today | Should show |
|---|---|---|---|
| Reaper's Crescent | 2,400 shadow around, raises a Ghoul beside each one hit | swept arc 90° | **done**: the floor torn open ahead, dead hands and the servants coming up in it |
| Choir of the Unburied | fear around, 3 s | swept arc 360° | **done**: one breath outward, then dead hands closed on each victim's head for as long as it flees |
| Ossuary Mantle | eats Ghouls to absorb damage for 12 s | trail | **done**: the eaten Ghouls fall to soot, their bones lock on as armor. One breaking off per blow needs an event for an absorbed blow |
| Ashen Flight | dashes 14 m, frees from controls | trail | **done**: the body falls to ash, goes over the floor as ash and gathers again |

## Nightblade

2026-12-29: every layer that turned with the camera is rebuilt to stand in the world
([ADR 0221](../docs/decisions/0221-effects-stand-in-the-world.md)); the looks, times and colors are meant
to be the same. Wounds lie in the body, blades, slab, stones and moon are solid, ink is soft
billows with wide tongues. Pending the user's look. "Draws today" below is how each began.

| Ability | Does | Draws today | Should show |
|---|---|---|---|
| Twinfang Cut | 1,650 in two cuts, +20 Dread, renews Gloomscar | swing 2×ribbon-energy; impact blade-cut; **weapon wake** | **done**: two punctures, sucked back to the caster (the Dread gained) |
| Quiet Severance | 66 per Dread spent | swing 2×ribbon-energy/ribbon-ink; impact rift-cut; **weapon wake** | **done**: one silent line on the victim, a beat, then the cut opens and bleeds |
| Hollow Rend | 13 shadow per Dread over 12 s, and Gloomscar | impact 1×ribbon-ink; **weapon wake** | **done**: torn out of the chest toward the caster; an open hole that runs down the leg until it ends |
| Twilight Reel | 2,640 to the target, 1,320 around, +10 Dread each | swing 4×ribbon-energy/ribbon-ink; impact blade-cut; **weapon wake** | **done**: the floor's shadows wrenched round once, out to its reach |
| Dusk Verdict | 3,960 below a health threshold, or 5,280 from behind or the Veil | swing 2×ribbon-energy/ribbon-ink; impact blade-cut/rift-cut; **weapon wake** | **done**: a slab of black iron falls on the victim; the floor breaks red under it |
| Severed Word | interrupts, locks the school | swing 1×ribbon-energy; impact rift-cut; **weapon wake** | **done**: the spoken word, a ring of signs, cut in two and dropped. The lockout after it has no event to draw on |
| Hiltfall | stun 3-5 s by Dread, no damage | **weapon wake** | **done**: a knock, the floor breaks, and stones hang still round the head until the stun ends |
| Crescent Toss | 990 at range, slow 50%, +10 Dread | projectile 1×ribbon-ink; projectile blade-cut; impact blade-cut; **weapon wake** | **done**: the thrown blade kept; the victim's shadow drags at the heels while slowed |
| Pinned Shadows | root 3 s | projectile 2×ribbon-energy/ribbon-ink; **weapon wake** | **done**: kept; the root now starts when the stake lands |
| Crossed Blades | damage taken -30% for 6 s | cast blade-cut; aura blade-cut | **done**: crossed steel on the body. Sparks when it is struck need an event for a softened blow |
| Shadeslip | steps behind a unit | cast rift-cut; trail 1×ribbon-ink; trail rift-cut | keep: a slit closes here, opens there |
| Moonrun | frees, immune, +60% speed for 4 s | cast blade-cut | **done**: the broken hold left at the start; dark dragged from the heels |
| Gloomscar | healing -30% for 12 s | impact blade-cut | **done**: a stitched seam across the chest; no white stroke. The least sure to be read as less healing |
| Shade Pact | 30% of an ally's harm moves over for 6 s | projectile 1×ribbon-ink | keep: the ally's shadow joined to the caster's; blows run down it |

## Plague Doctor

| Ability | Does | Draws today | Should show |
|---|---|---|---|
| Toxic Dart | 1,200, then 450 every 2 s | trail | a small dart, then green veins spreading from where it sticks |
| Plague Bell | +20% poison and nature damage, 12 s | swept arc 360° | the bell's toll seen in the smoke round the caster, not a ring |
| Choke Spores | silences in front, 3 s | swept arc 70° | spores packed in the mouth and throat of each victim |
| Resin Bloom | roots around, 3 s | swept arc 360° | resin welling up and setting round the feet |
| Censer Vault | leaps 12 m, leaving smoke | trail | smoke spilled from the swinging censer along the leap |
| Wasting Ague | healing -30%, 300 every 2 s for 10 s | trail | skin greying, breath steaming; a shiver at each tick |

## Riftcaller

2026-12-29: every layer that turned with the camera is rebuilt to stand in the world
([ADR 0221](../docs/decisions/0221-effects-stand-in-the-world.md)); looks, times, colors and sizes are
meant to be the same. Rips stand, bent air and fire are round, glass flies. Pending the user's look.

| Ability | Does | Draws today | Should show |
|---|---|---|---|
| Rift Bolt | 2,100; +15 Flux | projectile 2×ribbon-energy/ribbon-fire; impact 1×ribbon-fire; impact rift-cut | keep: approved kit; the tears are the class's matter, not blades |
| Score the Air | opens a Tear | cast 1×ribbon-energy | keep: the line it scores is the ability |
| Sundering Lance | 7,200, healing -25% for 8 s | projectile 3×ribbon-energy/ribbon-fire; impact 1×ribbon-fire; aura rift-cut | keep (the user's reference) |
| Seamrend | +20% arcane damage, 12 s | aura rift-cut | keep |
| Fold Shut | 5,000 | cast rift-cut | keep: space folds on the victim |
| Unthread | interrupts | projectile 1×ribbon-energy; impact 2×ribbon-energy; impact rift-cut | keep: the cast is unpicked thread by thread |
| Elsewhere | incapacitates 4 s | aura rift-cut | keep: the victim half in another place |
| Soundless Rift | silences 3 s | cast rift-cut | keep |
| Stretched Mile | slow 50% for 6 s | cast rift-cut; projectile 2×ribbon-energy; aura rift-cut | keep: the floor stretches under the feet |
| Repulse Seam | knocks back 6 m, slow 50% | cast rift-cut; swing rift-cut; aura rift-cut | keep |
| Warp Mantle | damage taken -30%, 8 s | cast 1×ribbon-energy | keep |
| Reknit | heals 2,520, then 420 a second for 4 s | impact rift-cut | keep: tears in the body drawn shut |
| Frictionless | frees, immune, +50% speed for 5 s | aura rift-cut | keep |
| Pare Away | purges one Magic buff | cast 1×ribbon-energy; projectile 1×ribbon-energy | keep: the buff peeled off and drawn away |
| Bent Haven | a zone: allies take less, enemies slowed | ground rift-cut; ground_open rift-cut; ground_end rift-cut | keep |
| Brimming | more damage, burns the caster | aura rift-cut | keep |

## Sunwarden

Built 2026-12-28 as the last column says (`assets/data/visuals/sunwarden/`)
and approved by the user that day; the last three, added after it, wait for
their look. "Draws today" is what each drew before.

Redone 2026-12-29 so that no layer turns with the camera (ADR 0221): burns are
in the body's skin (`pattern = "burn"`), flashes are sparks, and smoke and
dust are small clouds. What each shows is unchanged; waits for the user's look.

| Ability | Does | Draws today | Should show |
|---|---|---|---|
| Anvil Blow | 1,500; +20 resource | swept arc 110° | a hammer-face dent of heat on the victim that cools from white to black |
| Chainsweep | 1,500 low; more resource on a slowed one | swept arc 150° | links dragging sparks across the floor and catching the ankles |
| Searbrand | 2,925 radiant | swept arc 90° overhead | a brand burnt into the chest, smoking after the hammer leaves |
| Crucible Blow | 2,400 + 2,400 radiant, target takes +10% for 6 s | swept arc 120° overhead | armour glowing soft where it was hit, for as long as it takes more |
| Sundown | 5,400 radiant below a health threshold | swept arc 150° overhead | the light sinks through the victim into the floor and goes out |
| Anvilfall | 900 and stun 3 s | swept arc 100° overhead | driven down: the floor dished, slag setting round the feet and holding them |
| Chain Haul | pulls the enemy, roots 1 s | trail | the chain itself, taut, hooked in the victim; their heels furrow the floor |
| Chainvault | pulls the caster to a unit | trail | the same chain, the caster at its moving end |
| Slagburn | 300 every 2 s for 12 s, healing -30% | swept arc 80° | slag stuck to the body, dripping, flaring at each tick |
| Rescue Chain | pulls an ally, who takes -20% for 4 s | trail | the chain round the ally's waist, then lying over them as the guard |
| Chainbite | interrupts, locks the school 3 s | thrown shard | the chain's hot end snapped at the throat and gone; the stopped cast breaks |
| Shackle Wrap | disarms 2.5 s | thrown shard | the chain wound up the weapon arm, its weight hanging from it |
| Hobbling Chain | 600; slow 50% for 6 s | thrown shard | a loop on one ankle, the rest dragging behind the heel |

## Tidesinger

Built 2026-12-30 with the class's other sixteen ([ADR 0225](../docs/decisions/0225-sea-water.md)), waiting for the user's look. Every ability's picture: [the class's page](../docs/classes/tidesinger.md#looks).

| Ability | Does | Drew before | Shows |
|---|---|---|---|
| Floodtide Canticle | heals allies around 1,200 | swept arc 300° | **built**: a wall of churning water stands round the singer; at each pulse water rises to the knees of each one healed |
| Drawn Ashore | heals an ally 6,000 and pulls them | trail | **built**: one wide breaker behind the ally carries them in, breaks round them and drains off |
| Dragging Eddy | an eddy on the ground that slows, and pulls those inside to its middle as it ends | trail | **built**: a whirlpool: furrows of foam and grit turn inward; it all goes down the middle and a spout slaps up |
| Spindrift Ring | knocks back 8 m | swept arc 360°; trail | **built**: a wall of spray tears outward, uneven and broken; each victim thrown sheds water |
| Rolling Breaker | 2,400 to the target, knocks back 5 m | trail | **built**: one level breaker rears while cast, runs the strip and breaks on the first body |
| Wavecrest Glide | dashes 12 m | trail | **built**: a small breaker under the feet, which collapses at the stop |

## Wildkeeper

| Ability | Does | Draws today | Should show |
|---|---|---|---|
| Stand Over | the hound leaps to an ally, heals 6,000, takes part of their harm for 6 s | trail | the hound's landing and its shadow over the ally |
| Bowl Over | the hound leaps, 900 and stun 3 s | trail | fur, dust and a body hitting the floor |
| Heaving Roots | knocks back 7 m, roots 2 s | swept arc 360°; trail | roots heaving slabs up under each victim, then holding them |
| Sink to the Roots | immune, heals 900 a second for 4 s, rises beside the hound | trail | earth closing over the caster; it heaves open beside the hound |
| Trade Ground | swaps places with the hound | trail | earth closing over both places at once |
