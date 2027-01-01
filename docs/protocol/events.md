# Match protocol: events

**Events** ([ADR 0096](../decisions/0096-spell-aware-combat-events.md)) are
`WireEvent` variants in this order; actors are `u8` indices into the
snapshot's fighters, spells `WireSpell` indices, amounts and ticks varints.

| # | Event | Fields | Sent |
| --- | --- | --- | --- |
| 0 | `Jumped` | `actor` | now |
| 1 | `CastStarted` | `actor`, `spell` (a timed spell), `target: Option`, `duration_ticks` (> 0) | now |
| 2 | `CastCompleted` | `actor`, `spell`, `target: Option` | now; for every cast that goes off, an instant one too whatever it reaches (since rules 53; before, instant interrupts only) |
| 3 | `CastInterrupted` | `actor`, `spell` (a timed spell), `reason`, `by: Option<WireInterrupter>` | now; `by` (`actor`, `spell`, `lockout_ticks`) only for an interrupt |
| 4 | `Hit` | `actor`, `target`, `damage: u32`, `source: WireSource`, `critical: bool` (protocol 55: it struck critically, [ADR 0168](../decisions/0168-stat-points.md)) | now |
| 5 | `Healed` | `actor`, `target`, `amount: u32`, `source: WireSource`, `critical: bool` (protocol 55) | now |
| 6 | `Finished` | `WireResult` | now |
| 7 | `Rejected` | `WireRejection` | now, to its actor only |
| 8 | `AuraApplied` | `actor` (caster), `target`, `spell`, `effect: u8`, `duration_ticks` (> 0) | now |
| 9 | `AuraRefreshed` | as `AuraApplied` | now |
| 10 | `AuraRemoved` | `actor`, `target`, `spell`, `effect`, `reason`: `Expired`, `Dispelled`, `Broken`, `Replaced`, `Cancelled`, `Consumed` | now (`Dispelled` since protocol 25, a shield stripped, since protocol 26 crowd control, a slow or damage over time a removal took, and since protocol 27 any aura, a purge or cleanse taking buffs and debuffs, [ADR 0105](../decisions/0105-dispels.md); `Broken` also a shield drained; `Cancelled`, protocol 26, an immunity, or another aura of its spell, ended early by a recast or a hostile action, [ADR 0104](../decisions/0104-immunity-break-free-and-parry.md); `Consumed`, protocol 37, taken by a consume that dealt what it had left, refused for a spell no spell consumes, [ADR 0116](../decisions/0116-spreading-and-consuming-damage-over-time.md)) |
| 11 | `ControlApplied` | `actor`, `target`, `spell`, `control` (`Stun`, `Incapacitate`, `Fear`, `Silence`, `Root`, `Disarm`), `duration_ticks` (> 0) | now, with the aura's own event |
| 12 | `ControlBroken` | `actor` (its caster), `target`, `spell`, `control`, `by: Option<u8>` (whose damage broke it) | now |
| 13 | `Absorbed` | `actor`, `target`, `amount`, `source`, `shield_caster`, `shield` (spell): a shield took `amount` of a blow, sent before the blow's `Hit` (whose `damage` is what reached health) | now (protocol 25, [ADR 0103](../decisions/0103-shields-and-modifiers.md)); refused for 0 or a spell without a shield |
| 14 | `Dispelled` | `actor`, `target`, `spell`, `aura_caster`, `aura` (spell) | now: shields stripped by `RemoveShields` (protocol 25), crowd control, slows and damage over time taken by `RemoveControls` or `RemovePeriodicDamage` (protocol 26, Break Free among them), and since protocol 27 ([ADR 0105](../decisions/0105-dispels.md)) any buff a `Purge` took (which replaces `RemoveShields`) and any debuff a `Cleanse` took, each after its `AuraRemoved` (`Dispelled`); a transfer's moved aura then lands on the cleanse's caster (`AuraApplied` or `AuraRefreshed`, `actor` its original caster). Refused unless `spell` purges and `aura` leaves a buff, `spell` cleanses and `aura` leaves a debuff, or `spell` removes and `aura` leaves crowd control, a slow or damage over time |
| 15 | `Displaced` | `actor`, `target` (the unit that moved: the caster itself for a charge, leap, dash or its own teleport), `spell`, `kind` (`Knockback`, `Pull`, `Teleport`, `Charge`, and since protocol 28 `Leap`, `Dash`), `from: [i32; 2]`, `to: [i32; 2]` (mm): a timed move starting at `from` toward `to` (where a charge's target stood; walls may end it sooner), or a teleport or swap (one event per unit swapped) from `from` to `to` | now (protocol 28, [ADR 0106](../decisions/0106-movement.md)); refused unless `spell` moves that way and both points are within 1,000 m |
| 16 | `Summoned` | `actor` (the player), `unit` (the summon's actor), `spell`, `kind: u16` (its index in the unit registry) | now (protocol 32, [ADR 0110](../decisions/0110-summons-and-pet-ai.md)); refused unless `spell` raises that kind, `actor` is a player and `unit` another actor |
| 17 | `Died` | `actor`, `killer: Option<u8>`, `source: Option<WireSource>` | now; since protocol 41 the auras its death cleared follow as `AuraCleared` |
| 18 | `ControlResisted` | `actor`, `target`, `spell`, `control`, `reason`: `Diminished` (diminishing returns made the target immune) or `Immune` (an immunity refused it, counting no diminishing returns) | now (protocol 20, [ADR 0098](../decisions/0098-diminishing-returns-conditions-and-passives.md); `Immune` since protocol 26) |
| 19 | `AreaResolved` | `actor`, `spell`: the caster's telegraph of a spell with a delay acted (its hits and auras follow) | now (protocol 24, [ADR 0102](../decisions/0102-telegraphs-and-ground-zones.md)); refused for a spell without a delay |
| 20 | `Immune` | `actor`, `target`, `source: WireSource`: `actor`'s blow, pulse or swing did nothing to an immune `target`, or its debuff, interrupt or purge was refused (refused crowd control is a `ControlResisted` instead) | now (protocol 26, [ADR 0104](../decisions/0104-immunity-break-free-and-parry.md)); refused for an `Environment` source, or a spell source that neither damages nor leaves a debuff, interrupts or strips; a `Periodic` one is dropped with the other pulses when a tick is over the event limit |
| 21 | `Parried` | `actor`, `target`, `source: WireSource`: `target`'s parry stance took `actor`'s weapon blow from its front | now (protocol 26); refused unless the source is a damaging weapon ability or an `AutoAttack` from a class with a weapon |
| 22 | `DisplacementResisted` | `actor`, `target`, `spell`, `reason` (`Diminished`, `Immune` or `Rooted`): `actor`'s knockback, pull, enemy teleport or swap did not move `target` (the immune step of its Displacement diminishing returns, or displacement, crowd control or harmful immunity; or, `Rooted`, a root holding `target` against a knockback or a pull, protocol 34) | now (protocol 28, [ADR 0106](../decisions/0106-movement.md)); refused when `actor` is `target` or `spell` makes no knockback, pull or teleport, and a `Rooted` one when `spell` makes no knockback or pull; `Rooted` in a `ControlResisted` is refused |
| 23 | `Despawned` | `actor` (a summon), `why` (`Expired`, `Replaced`, `Consumed`, `OwnerDied`): the summon is gone without being killed (no `Died`) | now (protocol 32); refused for a player |
| 24 | `Regrown` | `actor` (the player), `unit` (its companion): a killed companion stands again beside its owner | now (protocol 33, [ADR 0111](../decisions/0111-companion-relays-and-mirror.md)); refused unless `actor` is a player and `unit` a summon |
| 25 | `Transferred` | `actor` (the dealer or healer), `from`, `to`, `amount: u32`, `kind` (`Redirected` 0, `Shared` 1, `Echoed` 2, `Overhealed` 3, `Swapped` 4), `link: Option<spell>`: a link moved part of a blow or a heal from `from` to `to` (`amount` before the receiver's own modifiers; the receiver's `Hit`, `Immune` or `Healed` follows), or a swap gave `to` `amount` health | now (protocol 36, [ADR 0113](../decisions/0113-links-and-bonds.md)); refused naming one unit twice or moving nothing, a share, echo or overheal by a spell with no `Link`, a redirect by a spell with no `Link` (`None` is a guarding summon's share) or a swap by a spell with no `SwapHealth`; kept from a recipient either unit is hidden from |
| 26 | `Spread` | `actor` (the strain's caster), `from` (a unit bearing it), `to`, `spell`: a spreading strain jumped from `from` to `to`; the copies' `AuraApplied` follow | now (protocol 37, [ADR 0116](../decisions/0116-spreading-and-consuming-damage-over-time.md)); refused naming one unit twice or a spell without `spread`; kept from a recipient either unit is hidden from |
| 27 | `Anchor` | `actor` (the owner), `kind: u8` (the anchor kind's index in the data), `at: [i32; 2]`, `change`: `Opened(spell)` 0, `Expired` 1, `Replaced` 2 (a newer one passed the cap), `Consumed(spell)` 3, `Dropped` 4 (its owner fell): one of `actor`'s ground anchors opened or closed | now (protocol 38, [ADR 0117](../decisions/0117-ground-anchors.md)); refused for a kind the data lacks, a point off the floor, `Opened` by a spell that does not open that kind or `Consumed` by one that does not use and consume it; kept from a recipient a hidden owner is hidden from only when it opened at the owner (`at = "Caster"`) or closed under the owner's teleport onto it (everyone sees the anchors themselves) |
| 28 | `AuraCleared` | `actor` (the aura's caster), `target` (the fallen), `spell`, `effect`, `remaining_ticks: u32` (its ticks left as it fell): an aura the death cleared, one after `target`'s `Died` for each, in the order they landed | now (protocol 41, [ADR 0123](../decisions/0123-combat-log-and-death-recap.md)); refused for an effect its spell does not leave as an aura; not sent to an enemy the fallen was hidden from (stealthed beyond its detection radius) as the tick began or as it fell, which the rules mark per aura (`WireEvent::for_recipient`; such a tick's events are encoded per seat, `differs_by_recipient`); teammates, the fallen, a near enemy and spectators are sent it; a link cast by a unit hidden from the recipient is withheld, as its `AuraRemoved` would be (`WireEvent::reveals`) |
| 29 | `Wall` | `actor` (the owner), `spell`, `change`: `Raised` 0, `Struck { by, amount }` 1, `Broken { by }` 2, `Gone` 3: what happened to the wall `actor`'s `spell` raised | with the class redesign's protocol bump ([ADR 0232](../decisions/0232-walls-that-rise-in-a-fight.md)); refused for a spell that raises none, struck or broken by its owner, or struck for nothing or for more than its health; everyone is sent it |

`WireSource` is `Spell(spell)` (variant 0, a direct effect), `Periodic(spell)`
(1, a pulse of damage or healing over time, or a ground zone's `Tick` rule, protocol 24), `AutoAttack` (2, a weapon
swing, protocol 21, [ADR 0099](../decisions/0099-melee-auto-attacks.md)) or
`Environment` (3, reserved); a pulse of Blight in a `Hit` of 5 from actor 0 to
actor 1 encodes as `[4, 0, 1, 5, 1, blight, 0]`. Decoding refuses (`OverLimit`)
any actor outside the roster, an aura effect its spell does not leave (or an
index of 8 or more since protocol 24; effects are numbered among the spell's leaves, then its zone rules' effects, a
`Conditional`'s branches flattened in place), crowd control its spell does
not apply (applied or resisted), a zero duration,
a spell source whose spell does not do what the event says (a `Spell`
source must deal direct damage for `Hit`, `Absorbed` and `Died`, or direct
healing for `Healed`, a zone rule's included, or a blow with a leech (rules 48: Vein Hook's heal of its caster); a `Periodic` one damage or healing over time, or a zone `Tick` rule's damage or healing), an
interrupter on a cast that was not interrupted or whose spell does not
interrupt or locks out for 0 ticks, an aura `Broken` that is not an
incapacitate or a shield, an aura `Dispelled` that is neither a shield nor crowd control, a slow or damage over time, an aura `Cancelled` whose spell has no immunity that ends early, an `AutoAttack` source from a fighter whose class has no
weapon (the `Hit` or `Absorbed` actor's class, the `Died` killer's, by the
snapshot's fighters) or on a `Healed`, and a `Died` with a killer but no
source or the reverse; spell indices past the data and enum values past their last
are `Malformed`. `Died` names the killing blow: the hit, in event order, that
took the last of the fallen's health (the scoreboard's killing blows count
it). A death clears every aura of the fallen with no `AuraRemoved` each. Every
event except `Rejected` goes to every player and spectator: auras are already
in each fighter's state, so aura events reveal nothing new. Hub leaves and
blocks drop auras silently (the fighter state shows it). A tick busier than 256
events is trimmed for every recipient (`arena_protocol::fit_events`): aura
events first, latest first, then periodic `Hit` and `Healed` (over time and
zone ticks; health is in the state), latest first, then the latest of the
rest, always keeping `Finished`.
