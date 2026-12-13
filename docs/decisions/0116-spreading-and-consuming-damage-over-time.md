# ADR 0116: Spreading and consuming damage over time

Date: 2026-12-12. **Status: proposed (implemented on `auto/mech-dot-spread`, slice 1.13c of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)).** Builds on [ADR 0064](0064-effects-buffs-and-debuffs.md) (auras and their pulses), [ADR 0103](0103-shields-and-modifiers.md) (`HealingTaken`'s `spread_max_ms`, the damage pipeline), [ADR 0104](0104-immunity-break-free-and-parry.md) (immunity), [ADR 0108](0108-resource-systems.md) (gain rules, a finisher's own pulse), [ADR 0110](0110-summons-and-pet-ai.md) (summons), [ADR 0112](0112-stealth.md) (hidden units) and [ADR 0114](0114-procs-and-modifiers.md) (`ModifyAbilities`). Mechanics M60 and M61, and the strain-jump trigger of M34, of [CLASS-MECHANICS.md](../../planning/CLASS-MECHANICS.md).

## Context

The PlagueDoctor's Catching Fever makes its two strains (Toxic Dart's Sallow Fever, Wasting Ague) jump every 3 s from each infected enemy to the nearest uninfected enemy within 5 m in line of sight, copying the time left (Wasting Ague's copies at most 5 s), at most three enemies per strain; enemy summons count; cleansing a carrier cures only it; each jump gives 5 Toxicity. Plague Bell makes it pulse every 1 s and reach 8 m without raising the cap. Caustic Rupture consumes Sallow Fever on its target and deals its remaining damage at once, +50%, and is usable without it.

## Decision

### The spread

An ability's optional `spread = { every_ms, radius_mm, max_hosts, copy_max_ms? }` makes its debuffs a **strain** (Catching Fever is this rule on each strain ability, not an ability of its own). Validation: a pulse of whole ticks, a reach of 1 to the longest range, 2 to `area_caps.damage` hosts, a cast ability leaving debuffs on enemies (`Enemy`, or an area on `Enemies`), and no crowd control (each jump would count toward diminishing returns).

- **The pulse is the match clock.** After the tick's auras, cleanses and consumes land (phase 4c, before moves), on each tick that is a multiple of the pulse the strains spread, casters in actor order and each caster's strains in spell order. No per-aura timer: nothing new is hashed or sent, and a restored match spreads on exactly as the original. A copy made this tick waits for the next pulse, so a strain moves one hop a pulse.
- **Carriers and the pick.** The hosts are the living enemies of the caster bearing its debuffs of the strain. Each host not hidden from the caster's team, in actor order, while fewer than `max_hosts` hosts live, passes one copy to the nearest living enemy within the reach (squared distance, integer) and in sight that bears none, ties to the lower actor. Passed by: units untargetable, units hidden from every living unit of the caster's team (stealth judged as targeting is), and units immune to every one of the copies; a hidden carrier passes nothing on. Enemy summons are hosts and candidates and take places under the cap. A fallen caster's strains no longer spread (they run out where they are).
- **The copy.** Each of the carrier's debuffs of the strain lands on the new host with the carrier's time left and amount (a finisher's pulse, ADR 0108), at most `copy_max_ms` and the effect's own `spread_max_ms`; a copy an immunity refuses is left off. Copies are ordinary auras: refreshed, dispelled, cleansed or consumed on their own host only, decaying and pulsing on their own.
- **Cap.** It counts living hosts, so a copy running out frees its place. No jump lands while it is full. A direct cast at a new enemy while it is full moves the strain (decided by the user, 2026-12-12): it comes off the caster's **last direct target** (the unit most recently given the strain by a direct cast, not a jump) with `AuraRemoved` reason `Replaced`, then lands on the new target. If that unit no longer bears it (dead, cured, run out), the host whose strain has the least time left loses it instead, ties to the lower actor (also decided by the user). A recast on a unit that bears it is a plain refresh and removes nothing. A cast none of whose auras land (an immune target) changes nothing. The last direct target is a `LastDirect` entry in the caster's ledger (ADR 0114: hashed, restored with the fighter, never on the wire), kept while the cast's aura could last and replaced by each direct cast that lands; a full ledger forgets it, and the least time left decides. The check runs in phase 4c just before the tick's auras land, casts in the order their auras were queued; this tick's earlier casts count as hosts.
- **Modifiers.** `ModifyAbilities` takes `spread = { every_ms?, radius_mm? }` for the abilities it names (each must spread). The strain then pulses on the shortest pulse and reaches the longest reach among its rule and its caster's modifiers; the cap never changes.
- **Gains.** `OnStrainJump` (reserved since ADR 0108) counts each jump of the fighter's strains named in `abilities`.
- **Event.** `Spread { actor, from, to, spell }` precedes the copies' `AuraApplied`.
- The client replay (`Arena::set_replaying`) does not spread; the server's snapshot carries the copies.

### The consume

`ConsumeAura { ability, percent }` (1 to 500; `ability` must deal damage over time; `Enemy` only, not in a zone rule):

- **Amount.** The caster's auras of `ability` on the target are read as the tick began; the damage their pulses have left after this tick (this tick's pulse still lands in phase 4p) is summed, before modifiers (`Aura::remaining_damage`: the pulses left times the pulse, a finisher's own if it has one), and taken at `percent`, rounded down.
- **Current modifiers, no snapshot.** The burst is a blow of the consuming spell in the strain's damage categories (its first damage over time's): the caster's damage-done and the bearer's damage-taken auras, the cast's `amount_percent` modifier, crit rolls and shields apply as they stand now, as they do to every pulse. Nothing about the moment the strain was cast is stored.
- **Removal.** The auras counted (by effect: not one first landing this tick) come off after the tick's auras land (`AuraRemoved` reason `Consumed`; no `Dispelled`, so no `OnDispel` gain). Only on the target: copies elsewhere stay.
- **Immune.** A target immune to the burst keeps the strain (`Immune` is sent, nothing is removed).
- **Absent.** Without the aura it does nothing, and the ability's other effects land (Caustic Rupture is usable without Sallow Fever). A `conditions` entry (`TargetHasAura`) makes an ability unusable without it instead.

### Wire and HUD

Protocol 37: `WireEvent::Spread` (variant 26), refused naming one unit twice or a spell without `spread`, and kept from a recipient either unit is hidden from; `WireAuraRemoval::Consumed` (5), refused for a spell no spell consumes (in any leaf: a branch or a channel's completion too). Rules 31. The generated spell table carries `spread`, `ConsumeAura` and a modifier's `spread`. No new HUD: jumps show in the copies' auras on the frames and nameplates, and the burst as a hit of the consuming spell in combat text. The client, bot and telemetry ignore `Spread`.

## Not expressed

- Spreading skips units under the caster's incapacitate, and Slumber Phial cures the caster's own strains: M63, slice 1.15.
- Fume Flask's enemies "catch Sallow Fever on entering and each second": a zone applying another ability's aura (Toxic Dart's) needs an effect that does not exist yet; a strain of Fume Flask's own would be a separate strain for the cap and Caustic Rupture. When it comes, `WireEvent::reveals` must treat such auras as an area spell's (an aura of Toxic Dart a zone put on a hidden unit tells where it stood).

## Consequences

Fixtures on `test_melee`: `test_fever` (a spreading poison and healing reduction, each with a copy cap), `test_rupture` (a hit and, in a `TargetHasAura` branch, a consume at 150%), `test_toll` (a modifier quickening the pulse and widening the reach), and a Strain gain of 5 Energy per Test Fever jump. The fixture kit has 116 abilities of its limit of 120. The headless spread scenario runs two jumps, the Energy they give and a consume.
