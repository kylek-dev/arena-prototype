# Class mechanics matrix

This file maps every mechanic the nine class kits need to the plan slice that
builds it. It was written on 2026-12-12 for slice 0.1 of
[CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md). The sources are the "New mechanics"
sections of the kit files in [docs/classes/](../docs/classes/TEMPLATE.md) and
the template's rules (area limits, auto attacks, Break Free, Tuning). Duplicate
bullets from different classes are merged into one row. "Status today" was
checked against `crates/arena-sim/src` on this date. **none** means no code.
**partial** means some code exists and is in use. **written-but-unwired** means
code exists but no match calls it. No kit design is changed here.

Class abbreviations: **GL** Gladiator, **NB** Nightblade, **SW** Sunwarden,
**NE** Necromancer, **PD** PlagueDoctor, **RC** Riftcaller, **WK** Wildkeeper,
**BB** Bloodbinder, **TS** Tidesinger. Paths are relative to
`crates/arena-sim/src/`.

## Matrix

### Phase 0 (data and plumbing)

| # | Mechanic | Definition | Needed by (abilities) | Status today | Slice |
|---|---|---|---|---|---|
| M01 | Per-class resources | A fighter holds all of its class's resources at once. Each has its own max, round start value, regeneration and decay from data. Adds Zeal, Flux, Cadence and Souls. | NB Energy + Dread; PD Mana (2/s) + Toxicity; NE Suffering + Souls (Ledger of Souls); SW Zeal; RC Flux; TS Cadence; WK start 60, regen 1/s; BB start 20 | partial: `classes.rs` lists resources (no Zeal, Flux, Cadence or Souls); `arena.rs` `Combatant` has one `resource`; one global regen in `spells.rs` | 0.4 |

### Phase 1 (missing mechanics)

| # | Mechanic | Definition | Needed by (abilities) | Status today | Slice |
|---|---|---|---|---|---|
| M02 | Diminishing returns per unit | Tracked per target and CC kind. The second application lasts half as long and the third does nothing. Each unit hit by area CC tracks its own DR. | All CC (template rule); per-unit area: NB Nightburst; NE Choir of the Unburied, Gravemire; BB Vertigo Bloom, Congealing Pool | done in 1.1 (ADR 0098): `diminishing.rs`, per target and DR kind, mapping and steps in `combat.toml` | 1.1 |
| M03 | Displacement DR kind | Knockbacks, pulls and enemy teleports share one DR kind: the second moves half as far, the third does not move the unit. | GL Broadside; SW Chain Haul; RC Repulse Seam, Seam Collapse, Misplace; WK Heaving Roots; TS Spindrift Ring, Rolling Breaker, Dragging Eddy | done: state in 1.1 (`DrKind::Displacement`, hashed, on the wire); applied in 1.7 to an enemy's knockbacks, pulls, teleports and swaps (half, then none, `DisplacementResisted`; ADR 0106) | 1.1 (used by 1.7) |
| M04 | Conditions and conditional amounts | Cast gates and effect branches that read target or caster state (health %, has an aura, stunned, behind, pet near, has a bond). Each branch can carry its own amount, or the amount can scale with a count. | GL Decapitate (>80% or <20%, two values); NB Dusk Verdict (behind bonus); NE Clutching Dead (Ghoul near); PD Mercy Dose (per strain), Virulent Load (both strains); WK Heartwood Mend on Seedbloom; BB Opened Artery, Threadwalk (has Kinbond); TS Drawn Ashore (health gate) | done in 1.1 (ADR 0098): `conditions` gates, `Conditional` branches and `scale` on real auras; behind, pet near and bond conditions wait for slices 1.11, 1.10 and 1.12 | 1.1 |
| M05 | Melee auto attacks per class | Swing time, damage and resource per swing come from class data. Swings stop while casting, while disarmed and under loss of control. | GL Two-Handed Arc (3 s); NB Paired Blades (1 s, Energy); SW forge hammer (1 s, Zeal) | done in 1.2 (ADR 0099): `auto_attacks.rs` + arena phase 4; swing time, damage and `OnSwing` gains from class data; automatic engagement (last enemy cast at or swung at, else the nearest in reach under no incapacitate; no swings in the hub); exercised by the `test_melee` fixture until the melee kits | 1.2 |
| M06 | Weapon-blow tag | A data tag, separate from damage category, decides whether Disarm or Silence stops an ability. | NB Blade vs Umbral abilities; SW Weapon-school abilities; GL Martial abilities | done in 1.2 (ADR 0099): the ability `weapon` tag (`Spell::is_weapon_blow`), read by `Controls::blocks`; `haft_strike` tagged | 1.2 |
| M07 | Area shapes | Shapes: around caster, ground circle, cone, line, around target, around another unit or object, chain. Lines may hit only the first target. | GL Broadside (cone), Millwheel, Vaulting Strike; NB Twilight Reel, Nightburst, Pall of Night; SW Kiln Flash, Molten Vigil splash, Hearthring; NE Reaper's Crescent (cone), Choir, Carrion Bloom (around Ghoul), Gravemire; PD Fume Flask, Censer Vault, Choke Spores (cone), Resin Bloom; RC Repulse Seam, Ashfall Breach, Bent Haven, Seam Collapse (around Tears); WK Pack Oath (around hound), Bristling Howl, Heaving Roots, Sheltering Canopy; BB Communion of Blood, Vertigo Bloom, Crimson Font, Congealing Pool; TS Spindrift Ring, Floodtide Canticle, Brimwater, Clearing Refrain, Rolling Breaker (line) | done in 1.3a (ADR 0100): `area.rs`, around caster, around target, cone, line (a cap of 1 for first target only), chain; the "around another unit" hook waits for summons (1.10); ground circle (`AtPoint`) done in 1.3b (ADR 0101) | 1.3 |
| M08 | Area target caps and selection | Caps of 3 (or fewer) per use. Picks nearest to the centre, caster or unit first. Per-unit filters (carries the caster's debuff, excludes the hound). Zone caps count across the whole zone or across several centres, filled first to enter, with slots that free up. | GL Millwheel (debuff filter); NB Twilight Reel; SW Kiln Flash; NE Gravemire; PD Censer Vault (first to enter); RC Seam Collapse (across all Tears), Bent Haven; WK Pack Oath (excludes hound); BB Congealing Pool; TS Dragging Eddy (slots), Clearing Refrain (2) | partial in 1.3a (ADR 0100): per-ability caps within `area_caps`, nearest first (ties by actor), condition filters, area CC DR per unit; 1.3c (ADR 0102): zone-wide caps with `Nearest` or `FirstIn` slots that free on leaving; not yet: per-side caps in a `Both` zone, slots freed when an effect ends, caps across several centres, per-cast application caps; unit-kind filters in 1.10 | 1.3 |
| M09 | Ground-point targeting | Aim at a world point, send it in the command, and check range to the point. | GL Vaulting Strike; NB Pall of Night; NE Gravemire; PD Fume Flask; RC Score the Air, Ashfall Breach, Bent Haven; BB Crimson Font, Congealing Pool; TS Brimwater, Clearing Refrain, Dragging Eddy | done in 1.3b (ADR 0101): the `Ground` target type with an `AtPoint` circle, `CastAt` on the wire, the server's range, open floor and sight checks for the point (`InvalidPoint`), and the client's aiming reticle; ground lines or cones and a minimum range wait for kits that need them | 1.3 |
| M10 | Telegraphs and delayed effects | A marker sent to clients, then a delay before the area acts. The marker can change (for example change colour when it will deal damage). | GL Vaulting Strike; NE Gravemire (1 s), Carrion Bloom; RC Seam Collapse (0.4 s), Ashfall Breach (1 s); WK Bristling Howl (0.4 s); BB Crimson Font, Congealing Pool (1 s); TS cast markers | done in 1.3c (ADR 0102): `delay_ms` with the area picking units where they stand when it acts, a marker in the caster's state on the wire with a `warn_ms` warning phase, `AreaResolved`, client decals; not yet: areas anchored on a unit (Carrion Bloom, Bristling Howl; 1.10), cone and line decals | 1.3 |
| M11 | Ground zones | Lasting areas with per-tick effects, an aura while inside, enter and leave effects, once-per-cast entry effects, ally-only or enemy-only effects, and an end-of-zone trigger. | NB Pall of Night; SW Hearthring; NE Gravemire slow; PD Fume Flask, Censer Vault patch; RC Ashfall Breach, Bent Haven; WK Sheltering Canopy; BB Crimson Font, Congealing Pool; TS Dragging Eddy | done in 1.3c (ADR 0102): circle zones with `Tick`, `Inside` (lingering or not), `Enter`, `FirstEnter`, `Leave` and `End` rules, a side per rule, slots, replacement by a new cast, zones outliving the caster, zone CC with per-unit DR; not yet: per-side caps (Bent Haven), per-cast application caps (Congealing Pool), a pull at the end (1.7) | 1.3 |
| M12 | Friendly target rules | Picks the lowest-health ally in a radius. Adds a "Friendly (not self)" target type. | SW Sun Tithe; BB Vital Offering, Opened Artery, Clotting Ward, Kinbond, Threadwalk | done in 1.3a (ADR 0100): `FriendlyNotSelf` target type; lowest-health ally in a radius as an area with `order = "LowestHealth"` (Sun Tithe's proc itself waits for 1.4/1.13) | 1.3 |
| M13 | Absorb shields | Absorb damage before health. Has a duration, stacks additively up to a cap per unit, has a consume order, can be scaled by an input, and can be purged. | GL Guardbreaker (removes); SW Tempered Hide, Sun Tithe; NE Ossuary Mantle (per summon); PD Waxed Coat; RC Pare Away (removes); WK Lichen Mantle; BB Clotting Ward; TS Breakwater Veil | done in 1.4 (ADR 0103): `Shield` auras holding an amount (`Aura.amount`, hashed, on the wire), scaled by caster or target maximum health, caster missing health or a percent per summon, stacking additively to `shields.max_absorb_percent`, per-shield `stack` (`Replace` or `Add`, Sun Tithe) and `max_percent` (Sun Tithe 20%, Ossuary Mantle 34%), drained in `shields.consume_order` (a recast drains as the newest), `Absorbed` events, `RemoveShields` (now `Purge`, 1.6); not yet: the summon count itself (1.10 supplies it; 0 until then) | 1.4 |
| M14 | Shield break triggers | An effect fires when a shield is depleted or broken (a resource gain or another effect). | WK Lichen Mantle; BB Clotting Ward; TS Breakwater Veil | done in 1.4 (ADR 0103): `on_depleted` and `on_removed` triggers to the caster or the bearer, helpful effects and `GainResource`; expiry fires nothing | 1.4 |
| M15 | Healing reduction | A debuff that cuts healing received by a percentage. Other abilities can refresh it, and spread copies have a capped duration. | GL Serrated Draw; NB Gloomscar; SW Slagburn; NE Hollow Brand (pet hits refresh); PD Wasting Ague; RC Sundering Lance (Unravelled); BB Thinned Blood | done in 1.4 (ADR 0103): `HealingTaken` auras (reductions do not stack, clamped by `min_healing_percent`), `RefreshAura`, a `spread_max_ms` field; spreading itself in 1.13 | 1.4 |
| M16 | Healing-done modifier | Raises or lowers healing done, optionally scaled by the caster's missing health. | BB Bled Thin | done in 1.4 (ADR 0103): `HealingDone` auras and passives with a `missing_health` bonus, clamped by the healing limits | 1.4 |
| M17 | Filtered damage modifiers | Damage done or taken modifiers limited to one category, or applying to everyone except one source. | GL Champion's Challenge; SW Molten Vigil, White Heat (Radiant done); NE Unleash the Starved (Pet taken +15%) | done in 1.4 (ADR 0103): `category` and `except_caster` filters on `DamageDone` and `DamageTaken`, `Pet` as the pet hook until 1.10; `Radiant` added in 1.8 (ADR 0107) | 1.4 |
| M18 | Damage and CC immunity | Immune to damage and new harmful effects. Optional extras: untargetable, cannot act, DoTs paused, early cancel, ends on a hostile action. | NB Become the Dark; NE Sealed Phylactery; RC Interstice; WK Sink to the Roots; TS Sink Beneath | done in 1.5 (ADR 0104): `Immunity` auras with `to` (`Damage`, `Harmful`, `Control`, `RootsAndSlows`), `untargetable` (casts refused, areas and swings pass it, engagements drop), `cannot_cast`, `cannot_move`, `pause_periodic` (DoTs neither pulse nor run down), `cancel_on_recast` and `ends_on_hostile`; refused CC counts no DR; `Immune` events; not yet: pets (1.10), displacement immunity (1.7) | 1.5 |
| M19 | Damage-category immunity | Immune to one damage category. Removes all of the bearer's own DoTs, bleeds included (the kit text; user decision 2026-12-12, ADR 0105). | PD Mithridate | done in 1.5 (ADR 0104): `Immunity { category }` (blows of that category deal nothing, `Immune`), `RemovePeriodicDamage` (all, bleeds included, or one category's); Mithridate's fixture `test_antidote` takes all | 1.5 |
| M20 | Root and slow removal with immunity | Removes roots and slows, then grants immunity to them for a duration. Can also apply to the caster's pets. | GL Unchained; NB Moonrun; SW Kindled Stride; NE Funeral March (+pets), Ashen Flight; PD Quicksilver Tonic; RC Frictionless, Stepthrough; WK Loping Stride; BB Quickened Pulse; TS Flowing Stride | done in 1.5 (ADR 0104): `RemoveControls { controls, slows }` (after the tick's auras land) and `Immunity { to = ["RootsAndSlows"] }`; not yet: the pets hook (1.10) | 1.5 |
| M21 | Break Free (shared) | Instant, off the GCD, 120 s cooldown. Removes stun, incapacitate and fear. | All nine | done in 1.5 (ADR 0104): `break_free` in `combat.toml` `shared_abilities`, closing every playable kit (`test`, `test_melee`, `plaguedoctor` today), `usable_while` stun, incapacitate, fear, silence and lockout (the last two proposed: no school); bots press it (`BREAK_FREE_REACTION_TICKS` after they first saw the loss of control); not yet: its default bar slot (2.x) | 1.5 |
| M22 | Facing arcs and frontal parry | Front and rear 180° checks from facing. A parry negates melee damage from the front and counts as a parry event. | GL Champion's Guard (front); NB Dusk Verdict, Dread gain (behind) | front and parry done in 1.5 (ADR 0104): `area::in_arc`, `in_front` and `behind` (integer, the side line in front), the `Parry { arc_degrees }` aura negating enemy weapon abilities and swings from the arc (`Parried` events); "behind" conditions wait for 1.11 | 1.5 (front, parry); 1.11 (behind) |
| M23 | Usable while controlled or moving | Per-ability flags: usable while stunned, while silenced, or while moving. | NE Sealed Phylactery (stunned); WK Mossguard (stunned), hound commands (silenced), Sap Draught (moving) | stunned and silenced done in 1.8 (ADR 0107): `usable_while` (since 1.5, ADR 0104) with `Lockout` now passing any lockout of the ability's school (refused on a schoolless one); fixtures `test_seal` (stunned) and `test_command` (silenced, a hound command's shape until pets in 1.10); usable while moving (Sap Draught) stays in 1.13 | 1.8 |
| M24 | Offensive purge with priority | Removes enemy buffs in a set order: absorbs, then HoTs, then other buffs. Variants take the newest, or all absorbs plus one buff. | GL Guardbreaker; SW Scour; NE Rend the Ward; PD Lye Wash; RC Pare Away (newest); WK Gnaw Away | done in 1.6 (ADR 0105): `Purge { types, priority, max, order, on_each }` (shields, heals over time, buffs; newest first; two purges for "all absorbs plus one buff"), replacing `RemoveShields`; refused by harmful immunity; not yet: Rend the Ward's Soul (1.9), Gnaw Away's hound (1.10) | 1.6 |
| M25 | Dispel types and cleanse | Harmful effects carry a dispel type (magic, poison, curse, bleed) or a damage category. A cleanse removes effects by type, or N effects of any type. It may include roots and slows but never loss of control or silence. It can trigger once per removed effect. | SW Burn Clean; PD Purging Salts; WK Draw Out the Venom; TS Clearwater Rinse, Clearing Refrain | done in 1.6 (ADR 0105): dispel types on every aura (ability or effect `dispel`; physical/martial `None` or `Bleed`, healing reduction `None`, buffs `Magic` or `None`, checked by the loader), `Cleanse { types, categories, roots_and_slows, include_control, max, order, on_each }`; crowd control follows its type (the user's decision replaces "never loss of control or silence"; `include_control = false` for "not crowd control"); bleeds only when named; not yet: Cadence (1.9), Floodtide's channel trigger (1.13) | 1.6 |
| M26 | Debuff transfer | A cleanse that moves harmful non-control effects onto the caster at half duration. | BB Shoulder the Wound | done in 1.6 (ADR 0105): `Cleanse { transfer_percent }` moves taken auras onto the caster at that percent of their time, original caster kept; with `include_healing_reduction` (decided 2026-12-12, built in 1.8) healing reductions move too, while no plain cleanse takes them | 1.6 |
| M27 | Knockback | Pushes units away from the caster or a point, stops at walls, and uses Displacement DR. | GL Broadside; RC Repulse Seam; WK Heaving Roots; TS Spindrift Ring, Rolling Breaker | done in 1.7: `Knockback` from the caster, an area's centre or along the facing, a timed move stopped by walls (ADR 0106) | 1.7 |
| M28 | Pulls | Pulls an enemy or an ally to the caster, pulls units to a point, or pulls the caster to a target. Stops at walls. | SW Chain Haul, Rescue Chain, Chainvault; RC Seam Collapse; TS Dragging Eddy, Drawn Ashore | done in 1.7: `Pull` to the caster, to a point in front of it or to an area's centre (zone `End` rules too), `Charge` for the caster to a target, an enemy or a friend (`EnemyOrFriendly`, Chainvault); Tears (1.14) not yet (ADR 0106) | 1.7 |
| M29 | Charge, leap and dash | Moves along the ground to a target, leaps to a point or in the movement direction, or dashes with untargetability or root removal. Includes companion leaps. | GL Headlong, Vaulting Strike; NE Ashen Flight; PD Censer Vault; WK Bowl Over, Stand Over (hound); TS Wavecrest Glide | done in 1.7: `Charge` (follows, stopped by roots), `Leap` (point or movement direction), `Dash` (untargetable, `blocked_by_root`), minimum ranges (`min_range_mm`, `TooClose`); companion leaps wait for 1.10 (ADR 0106) | 1.7 |
| M30 | Teleports | Self to a point or Tear, forward stopped by walls, behind a target, enemy to a point, swap two units, to an ally, to the companion, or swap with the companion. | NB Shadeslip; RC Stepthrough, Misplace, Crossing Seam; WK Trade Ground, Sink to the Roots; BB Threadwalk | done in 1.7: `Teleport` to a point, forward, behind (facing, beside it at a wall) or beside a target of either side (`EnemyOrFriendlyNotSelf`, Shadeslip), `TeleportTarget`, `Swap`, landing on open floor; Tears (1.14) and the companion (1.10) not yet (ADR 0106) | 1.7 |
| M31 | Displacement immunity | Immune to knockbacks and pulls for a duration. | TS Hollow of the Wave | done in 1.7: `Immunity { to = ["Displacement"] }` refuses an enemy's knockbacks, pulls, teleports and swaps without counting DR (ADR 0106) | 1.7 |
| M32 | Spell schools and per-school lockout | Each ability names a school. An interrupt locks out only that school, for a lockout length set per ability. | GL Martial (Pommel Crack); NB Blade/Umbral (Severed Word); SW Radiant, Weapon (Chainbite); NE Shadow, Necromancy (Hush of the Grave); PD Alchemy, Nature (Throat Needle); RC Arcane, Rift (Unthread); WK Beast, 3 s (Sharp Bark); BB Blood (Curdle); TS Tide, Song (Drowned Note) | done in 1.8 (ADR 0107): `[[schools]]` in `combat.toml` (proposed list, `physical` flag), a required `school` on every ability (`None` for Break Free); an interrupt locks the stopped spell's school for the interrupter's `lockout_ms`, each school on its own timer (`schools.rs` `Lockouts`); physical schools count as martial for dispels. Decided 2026-12-12, built in 1.9 (ADR 0107, ADR 0108): a silence never stops Martial (`silence_exempt`), interrupts never lock Weapon (`lockable = false`), and an effect may name its own school (Crucible Blow, `test_crucible`). Not schools: BB's "shared lockout" for Exchanged Hearts and Opened Artery is a shared cooldown (kit question); TS's "test a shared 1 s lockout" is an undecided kit question | 1.8 |
| M33 | New damage categories | Adds Radiant, Arcane and Water. Categories come from data. | SW (Radiant); RC (Arcane); TS (Water) | done in 1.8 (ADR 0107): `Radiant`, `Arcane` and `Water` added to `DamageCategory`, which stays a closed list in the engine (immunities, modifiers and cleanses name categories); schools come from data | 1.8 |
| M34 | Resource gain triggers | Gains fired by events: weapon blows dealt or taken, parries, CC landed, interrupts, damage taken (self or a nearby ally), DoT ticks, strain jumps, zone ticks, pet hits, pet deaths, purges, each enemy hit, each unit displaced, health lost (capped per source), heal ticks that restore health, and completed spells. | GL Spectacle, Grit; SW Zeal rules, Slagskin; NE Ledger of Souls; PD Toxicity; RC Restless Space; WK LifeEssence; BB Lifeprice, Exchanged Hearts cap; TS Cadence | done in 1.9 (ADR 0108): gain rules on a resource's `gains` or a `ResourceGain` passive, read from the tick's events after everything lands (`resources.rs` `earned`): swings, hits per enemy (capped per cast), weapon blows dealt and taken, parries, CC landed, interrupts, damage taken (count or per % of health), allies hurt nearby (per %, range), health lost (per %, health costs included), DoT and heal ticks (`every_pulse`), zone ticks, dispels, units moved, spells completed, beats; filters `abilities`, `while_aura`, `unless_aura` (Gravetide's every-tick Soul over Soulwither's every-second as two rules); weapon blows judged per weapon effect, swings left to `OnSwing` and `OnSwingTaken` (enemy swings that strike); `GainResource` in abilities goes to the caster. Not yet: strain jumps (1.13), pet hits and deaths (1.10), Exchanged Hearts' per-source cap of 30 (1.12), Sunwarden's 5 Zeal a second (1.13) | 1.9 |
| M35 | Resource decay and out-of-combat state | A resource drains after N s without a gain, without damage dealt, or without a completed spell. Adds an out-of-combat state and a per-round reset; some auras pause the decay. | GL Momentum; NB Dread; SW Zeal; NE Suffering, Souls; PD Toxicity; RC Flux; BB Blood; TS Cadence (paused by Sink Beneath) | done in 1.9 (ADR 0108): decay `when` `NoGain`, `NoDamageDealt`, `NoSpellCompleted` (`after_ms`) or `OutOfCombat` (`resources.out_of_combat_ms`, 6 s proposed), a per-fighter hold per resource on the wire, restarted by its event, full at round start; `ResourceRates { pause_decay }`. Toxicity waits on no damage dealt (its strain ticks are damage; a direct hit also restarts it, proposed) | 1.9 |
| M36 | Spend-all finishers | Spends all of a resource above a minimum. Damage, DoT total, stun length or heal scales with the amount spent. | NB Quiet Severance, Hollow Rend, Hiltfall, Feast of Fear | done in 1.9 (ADR 0108): ability `spend_all = { resource, min }`, refused below `min`; `per_spent` on `Damage`, `Heal`, `DamageOverTime` (per pulse, held by the aura) and `per_spent_steps = [{ at_least, add_ms }]` on `ApplyCC` (the highest step reached: Hiltfall's 3/4/5 s), integer maths | 1.9 |
| M37 | Health costs | Paid in caster health. Checked at cast start, charged at completion, never lethal, and not reduced by absorbs. | BB Lifeprice (Vital Offering and the other health-cost spells) | done in 1.9 (ADR 0108): `health_cost` checked at start and completion, charged at completion past shields, a cast it would kill refused; feeds `OnHealthLost` Blood | 1.9 |
| M38 | Resource thresholds | A passive effect applies while a resource is at or above a value. Can include a non-lethal self DoT. | SW White Heat (60 Zeal); RC Brimming (80 Flux) | done in 1.9 (ADR 0108): `Threshold { resource, at_least, ability }` passive holding a `passive` ability's auras (shown as buffs; its DoT `non_lethal`) | 1.9 |
| M39 | Gain and regen modifiers | Auras that multiply resource gains or regeneration. | GL Roar of the Stands; NB Moonless Hour; SW Molten Vigil | done in 1.9 (ADR 0108): `ResourceRates` aura (`gain_percent`, `regen_percent`, clamped by `[resources]`, `pause_decay`); gains from rules and abilities both scale. Sink Beneath's "stops gains" is `gain_percent = -100` | 1.9 |
| M40 | Beat tracking | Remembers the school and completion tick of the last on-GCD spell. Completing a spell of the other school within 3 s grants Cadence. The beat state goes on the wire. | TS Call and Response | done in 1.9 (ADR 0108): `OnBeat` rule with `window_ms`; each fighter's beat (school and ticks left) hashed and on the wire, broken by an interrupt; off-GCD spells neither trigger nor reset it | 1.9 |
| M41 | Summon units | A unit registry in data. Each summon has its own health and lifetime and dies with its owner. Caps per owner (oldest replaced), cap modifiers, count per enemy hit. Units that are not players go on the wire. | NE Ghoul (Reaper's Crescent, Gravetide) | written-but-unwired: `spells.rs` `SpellEffect::Summon`, `SummonId` (no variants) | 1.10 |
| M42 | Mirror summon | An untargetable shade repeats the owner's builder and finisher hits on one target at a fraction of the damage. | NB Umbral Double | none | 1.10 |
| M43 | Pet AI and commands | Pets follow the owner's target, avoid enemies the owner has feared, fall back to the nearest enemy and return to the owner. Commands: attack a target, attack speed, guard an ally. | NE The Hollow Host, Unleash the Starved, Grave Wardens | none | 1.10 |
| M44 | Persistent companion | One per owner, with 100% of the reference health pool and damage reduction (more against area). Regrows 25 s after death. Orders: Heel, Guard, Harry. 40 m leash. | WK The Rootbound Hound, Send the Hound | none | 1.10 |
| M45 | Companion-relayed abilities | The owner casts, and the effect resolves from the companion's position and line of sight. Usable while the owner is silenced. Heal relay shown with a thread. | WK Through the Hound, Bowl Over, Stand Over, Bristling Howl, Pack Oath | none | 1.10 |
| M46 | Consume own summons | Summons are spent as a cost, and the effect scales with the count. Some abilities need at least one summon. | NE Ossuary Mantle, Carrion Bloom, Unleash the Starved | none | 1.10 |
| M47 | Stealth | Untargetable beyond a detection radius, with a shimmer inside it. Breaks on damage dealt, a hostile ability, or damage taken after a 1 s grace. In-combat duration cap and slowed movement; some abilities keep stealth. Entering it drops enemy targets and fails casts aimed at the user. | NB Draw the Veil, Shroud the Eyes, Shadeslip, Moonrun | none | 1.11 |
| M48 | Ambush bonus | The first ability used from stealth gets bonus damage and resource. | NB From the Dark | none | 1.11 |
| M49 | Persistent bond | A lasting link between two units, with a 40 m leash, a break timer, a visible tether, and recast to move it. | BB Kinbond | none | 1.12 |
| M50 | Damage redirect and transfer | Moves a share of an ally's incoming damage to another unit (caster, summons or companion), before reductions where stated. | NB Shade Pact; NE Grave Wardens; WK Guard order, Stand Over; BB Kinbond | none | 1.12 |
| M51 | Damage sharing | Damage is split evenly across a linked group. | BB Communion of Blood | none | 1.12 |
| M52 | Heal echo and overheal transfer | A heal is copied at a percentage to linked units, and overheal flows to the bonded unit. Health-cost heals never reach the caster. | BB Communion of Blood, Kinbond, Lifeprice | none | 1.12 |
| M53 | Health swap | Two units swap health. | BB Exchanged Hearts | none | 1.12 |
| M54 | Leech | Heals the caster for a percentage of damage dealt. | BB Vein Hook | none | 1.12 |
| M55 | Event triggers (procs) | Effects fired by events: hit taken, parry, CC landed, interrupt landed, damage dealt turned into a shield, and an on-hit aura that hits back once per attacker. | GL Spectacle, Grit, Champion's Challenge, Champion's Guard (each parry grants 10 Momentum); SW Sun Tithe, Slagskin; PD Quarantine Shroud | none (the `Parried` event exists since 1.5, ADR 0104; Champion's Guard's parry → 10 Momentum waits for this row) | 1.13 |
| M56 | Auras that modify abilities | A buff changes another ability: turns on an effect, multiplies values, makes a cast instant, or adds a splash. | GL Roar of the Stands (Vaulting Strike); NB Shroud the Eyes (instant while Veiled); SW Molten Vigil (Searbrand splash, tithe rate) | written-but-unwired: `spells.rs` passive modifiers (`IncreaseSpellDamage`, `AllowCastingWhileMoving`, `ModifyGcd`, ...) | 1.13 |
| M57 | Cost modifiers and substitution | An aura halves one resource's costs, or lets health costs be paid in another resource. | PD Plague Bell; RC Seamrend; BB Ichor Carapace | none | 1.13 |
| M58 | Cooldown changes and refunds | Shortens a cooldown, lets one cast ignore its cooldown, or refunds a resource on a kill within 1 s. | NB Shade Pact (Shadeslip); RC Seamrend (Score the Air), Fold Shut | none | 1.13 |
| M59 | Channels | Channelled casts with pulses and an on-completion effect. Optional movement at reduced speed, a start condition, and pulses that follow the caster. | GL Millwheel; TS Floodtide Canticle | partial: `combat_state.rs` timed casts (no pulses); `casting.rs` `can_cast_while_moving` | 1.13 |
| M60 | Spreading DoT | The aura jumps every few seconds to the nearest unaffected enemy within a radius and line of sight, copying the remaining duration. Host cap of 3; buffs can change the jump rate and radius. | PD Catching Fever (Plague Bell) | none | 1.13 |
| M61 | Consume a DoT | Removes the caster's DoT and deals its remaining damage at once, with a multiplier. | PD Caustic Rupture | none | 1.13 |
| M62 | Tears (ground anchors) | Owned ground objects visible to all, lasting 15 s. Capped (oldest replaced), looked up newest first, and consumed by abilities. | RC Score the Air, Seam Collapse, Stepthrough, Misplace | none | 1.14 |
| M63 | Aura uniqueness and interactions | An aura that can be on only one target at a time per caster. Landing an effect cures the caster's own auras on that target. Spreading skips units under the caster's incapacitate. | BB Bloodless Swoon; PD Slumber Phial, Catching Fever | partial: `auras.rs` (one caster's aura from one spell refreshes) | 1.15 (new) |
| M64 | Fear variants | A fear that breaks after a damage threshold (15% after 0.5 s), and a fear that runs from a unit other than the caster. | NE Dread Visitation; WK Bristling Howl (from the hound) | partial: `arena.rs` `flee` (from the caster); incapacitate breaks on any damage | 1.15 (new) |
| M65 | Pre-round casting | Casting before the round starts, if the game adds a preparation phase. | BB Kinbond | none | none: user decision pending (BACKLOG); default is cast during the round |

## Slices added to the plan

For Phase 1 of [CLASS-KITS-PLAN.md](CLASS-KITS-PLAN.md):

- **1.15 Aura rules and fear variants.** An aura that can be on only one
  target per caster (a new cast ends the old one), effects that cure the
  caster's own auras on landing, spreading that skips units under the
  caster's incapacitate, a fear that breaks after a damage threshold with a
  grace time, and a fear that runs from a unit other than the caster (a
  companion). Rows M63 and M64.
### Deferred

- **Pre-round preparation phase (M65).** A short phase before each round in
  which chosen abilities (Bloodbinder Kinbond) can be cast. The kit says "if
  the game adds a preparation phase", so it waits for the user's decision
  (question in `planning/BACKLOG.md`); until then Kinbond is cast during the
  round. Not a slice.

### Scope notes for existing slices

These rows widen an existing slice's text. The plan's Phase 1 note makes
each slice build the rows mapped to it, including these:

- **1.1** also covers per-branch and count-scaled amounts in conditions (M04).
- **1.3** also covers friendly target rules: the lowest-health ally in a
  radius, and "Friendly (not self)" (M12).
- **1.4** also covers healing-done modifiers scaled by missing health (M16)
  and damage modifiers filtered by category or source (M17).
- **1.5** also covers damage-category immunity (M19) and the front facing arc
  with parry (M22). 1.11 reuses the arc check for "behind".
- **1.7** also covers displacement immunity (M31).
- **1.8** also covers the new damage categories Radiant, Arcane and Water
  (M33), and the "usable while stunned or silenced" flags in data (M23;
  casting while moving stays in 1.13).
- **1.9** also covers beat tracking (M40) and gain or regen modifiers (M39).
  1.9 owns resource gains (M34); non-resource procs stay in 1.13 (M55).
- **1.13** also covers cost modifiers and cost substitution (M57).

## Coverage check

Each "New mechanics" bullet is numbered in file order, and every bullet maps
to at least one row.

| Class | Bullets | Unmatched | Bullet → rows |
|---|---|---|---|
| Gladiator | 15 | 0 | 1 M07 M08 M09 · 2 M34 M35 · 3 M04 · 4 M05 · 5 M59 M07 · 6 M56 M39 · 7 M29 M10 M09 · 8 M27 M03 · 9 M22 · 10 M13 M24 · 11 M15 · 12 M17 · 13 M55 M34 · 14 M21 M20 · 15 M32 M06 |
| Nightblade | 20 | 0 | 1 M01 M35 · 2 M36 · 3 M07 M08 M02 · 4 M11 · 5 M47 · 6 M47 · 7 M56 · 8 M48 · 9 M22 · 10 M30 · 11 M42 · 12 M18 · 13 M20 · 14 M15 · 15 M50 · 16 M58 · 17 M39 · 18 M05 · 19 M06 M32 · 20 M21 |
| Sunwarden | 18 | 0 | 1 M05 M06 · 2 M01 M34 M35 · 3 M33 M17 · 4 M32 M06 · 5 M07 M08 M11 · 6 M03 · 7 M13 · 8 M55 M13 · 9 M12 · 10 M38 · 11 M56 M39 · 12 M28 · 13 M20 · 14 M15 · 15 M24 · 16 M25 · 17 M21 · 18 M55 M34 |
| Necromancer | 26 | 0 | 1 M07 M09 M11 · 2 M08 · 3 M10 · 4 M41 · 5 M43 · 6 M41 · 7 M41 · 8 M41 · 9 M01 · 10 M34 · 11 M35 · 12 M46 · 13 M43 · 14 M04 · 15 M64 · 16 M02 · 17 M17 · 18 M13 M46 · 19 M18 M23 · 20 M29 M20 · 21 M20 · 22 M15 · 23 M24 · 24 M50 · 25 M32 · 26 M21 |
| PlagueDoctor | 19 | 0 | 1 M07 M09 M11 · 2 M08 · 3 M60 · 4 M01 M35 · 5 M34 · 6 M61 · 7 M04 · 8 M15 · 9 M13 · 10 M19 · 11 M24 · 12 M25 · 13 M29 · 14 M20 · 15 M55 · 16 M57 · 17 M63 · 18 M21 · 19 M32 |
| Riftcaller | 22 | 0 | 1 M33 · 2 M32 · 3 M01 M34 M35 · 4 M38 · 5 M62 · 6 M09 · 7 M07 M11 · 8 M08 · 9 M10 · 10 M30 · 11 M27 · 12 M28 · 13 M03 · 14 M15 · 15 M24 · 16 M13 · 17 M18 · 18 M20 · 19 M21 · 20 M58 · 21 M58 M57 · 22 M34 |
| Wildkeeper | 20 | 0 | 1 M07 M08 M10 M11 · 2 M44 · 3 M44 · 4 M45 M23 M32 · 5 M45 · 6 M29 M45 · 7 M30 · 8 M13 M14 · 9 M50 · 10 M18 · 11 M27 M03 · 12 M25 M24 · 13 M20 · 14 M11 · 15 M64 · 16 M23 · 17 M01 M34 · 18 M04 · 19 M32 · 20 M21 |
| Bloodbinder | 24 | 0 | 1 M07 M02 · 2 M08 · 3 M11 M10 · 4 M37 · 5 M34 · 6 M35 M01 · 7 M12 M52 · 8 M13 M14 · 9 M49 · 10 M50 · 11 M51 · 12 M52 · 13 M52 · 14 M53 · 15 M54 · 16 M16 · 17 M15 · 18 M26 · 19 M63 · 20 M30 M04 · 21 M20 · 22 M57 · 23 M21 · 24 M65 |
| Tidesinger | 16 | 0 | 1 M01 M34 M35 · 2 M40 · 3 M33 · 4 M32 · 5 M07 M08 M10 · 6 M11 M08 · 7 M59 · 8 M13 M14 · 9 M27 M28 M03 · 10 M31 · 11 M29 · 12 M18 · 13 M20 · 14 M25 · 15 M21 · 16 M04 |
| **Total** | **180** | **0** | |

## Shared foundations

These are the mechanics needed by the most classes, so their slices unblock
the most kits. Counts are classes whose kits use the mechanic.

| Rank | Mechanic (rows) | Classes | Slice |
|---|---|---|---|
| 1 | Break Free (M21) | 9 | 1.5 |
| 1 | Root and slow removal with immunity (M20) | 9 | 1.5 |
| 1 | Area shapes and target caps (M07, M08) | 9 | 1.3 |
| 1 | Diminishing returns per unit (M02) | 9 (all CC) | 1.1 |
| 1 | Spell schools and per-school lockout (M32) | 9 | 1.8 |
| 1 | Per-class resources (M01) | 9 | 0.4 |
| 1 | Resource gain triggers and decay (M34, M35) | 9 | 1.9 |
| 1 | Ground zones and ground targeting (M09, M11) | 9 | 1.3 |
| 9 | Absorb shields (M13) | 8 (all but NB) | 1.4 |
| 10 | Healing reduction (M15) | 7 | 1.4 |
| 10 | Conditions and conditional amounts (M04) | 7 | 1.1 |
| 12 | Telegraphs (M10) | 6 | 1.3 |
| 12 | Offensive purge (M24) | 6 | 1.6 |
| 14 | Displacement DR and knockback/pull (M03, M27, M28) | 5 | 1.1, 1.7 |
| 14 | Damage and CC immunity (M18) | 5 | 1.5 |
| 14 | Charge, leap and dash (M29) | 5 | 1.7 |

Slices 1.3, 1.5, 1.1 and 0.4 carry the mechanics every class needs, so the
Gladiator pilot cannot finish without them. Gladiator also needs 1.2, 1.4,
1.6, 1.7, 1.8, 1.9 and 1.13 (M05, M13, M24, M27, M29, M32, M34, M55, M56, M59),
but not 1.10, 1.11, 1.12, 1.14 or 1.15.
