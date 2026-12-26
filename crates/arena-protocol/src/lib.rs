//! Match wire protocol (ADR 0044, ADR 0048, `docs/PROTOCOL.md`).
//!
//! Every WebSocket binary frame holds exactly one message encoded with
//! `postcard`. Decoding is strict and bounded: oversized frames, trailing
//! bytes, unknown variants and over-long or out-of-bounds fields are errors,
//! never panics. Clients send intent only; nothing here lets a client name an
//! actor or claim a position, health, resource, cast progress or cooldown.
//! The JSON rendering is for diagnostics and is never accepted on the wire.

pub mod cooldowns;
pub mod delta;
pub mod prediction;

pub use cooldowns::WireCooldowns;

use arena_sim::anchors::{Anchor, AnchorKind, Flare, MAX_FIGHTER_ANCHORS};
use arena_sim::arena::{
    ActiveCastState, ActorInput, Arena, ArenaEvent, AuraRemoval, Axes, BufferedCast, CastAction,
    Combatant, Displacement, Engaged, InterruptReason, Interrupter, MAX_PREPARATION_TICKS,
    MAX_ROSTER, MAX_ROUND_TICKS, Occupant, Position, Rejection, Resisted, Resources, RoundResult,
    Rules, Slot, Source, ground_point_in_bounds, max_cast_buffer_ticks,
};
use arena_sim::auras::{Aura, Auras, MAX_AURAS, MAX_SPELL_EFFECTS, aura_spec};
use arena_sim::classes::Class;
use arena_sim::diminishing::{DR_KINDS, Diminishing, DrEntry, DrKind};
use arena_sim::resources::{Beat, Tempo};
use arena_sim::schools::{Lockouts, School};
use arena_sim::spells::{Control, MAX_RESOURCES, SpellEffect, SpellId};
use arena_sim::stats::StatPoints;
use arena_sim::zones::{GroundArea, MAX_FIGHTER_AREAS, Stage};
use serde::{Deserialize, Serialize};

/// Bumped on any incompatible change to a message layout. `Hello` stays
/// variant 0 with `protocol` as its first field forever, so a server can
/// always read the version of a client it no longer understands.
/// 2: `Welcome.round_ticks` and `WireResult::TimeLimitDraw`.
/// 3: `InputFrame.action` (`WireAction`), casting/resource fields on `FighterState`,
///    and cast/interrupt/heal events & rejections.
/// 4: `InputFrame.view_tick` for bounded server-side targeting lag compensation (ADR 0049).
/// 5: `FighterScore` and `Snapshot.scoreboard` for server-authoritative end-of-match totals.
/// 6: `WireAppearance` on `ClientMessage::Hello` and `ServerMessage::Appearances` per-seat relay.
/// 7: `Welcome.spectator` for watch-only delayed spectator connections.
/// 8: `WireAppearance.facial_hair_color`, and up to 24 part groups for the armour slots (ADR 0053).
/// 9: `ServerMessage::Handles`: each seat's server-set `Name#1234` handle.
/// 10: `ServerMessage::Tags`: each seat's server-set tags (the admin tag).
/// 11: `InputFrame.cast_buffer` and `FighterState.buffered_cast` (ADR 0058).
/// 12: hub worlds (ADR 0057): `Welcome.hub`, `Snapshot.roster`, and the
///     `Member`/`MemberLeft` relay of who holds each fighter id.
/// 13: `ServerMessage::WorldDelta`: hub world snapshots as deltas against
///     the previous one sent on the connection (ADR 0057's last step).
/// 14: `ServerMessage::Countdown`: a match holds everyone for a countdown
///     once every seat has joined (ADR 0061).
/// 15: effects, buffs and debuffs (ADR 0064): `FighterState.auras`, the test
///     spells in `WireSpell`, `Stunned`/`Disarmed` rejections and interrupt
///     reasons, and a `u32` cooldown mask with an aura bit in deltas.
/// 16: one spell list from the combat data (ADR 0093): `WireSpell` is the
///     spell's data index (a varint, checked against the data), cooldowns
///     are lists of the spells cooling down (`(gap, ticks)` pairs) in
///     snapshots and deltas instead of a fixed array and a `u32` mask, and
///     `Welcome.data` carries the combat data version.
/// 17: health and resources at scale (ADR 0094): `FighterState.health`,
///     `Hit.damage` and `Healed.amount` are `u32`, and `FighterState.resources`
///     (a list of every resource of the class, at most `MAX_RESOURCES`)
///     replaces the single `resource`, in snapshots and deltas.
/// 18: classes and per-player kits (ADR 0095): `FighterState.class` (the
///     class's index, checked against the classes the data can seat) in
///     snapshots and in deltas (`MASK_CLASS`), and the `NotInKit` rejection.
/// 19: spell-aware combat events (ADR 0096): `Hit` and `Healed` carry a
///     `WireSource` (spell, periodic pulse, auto attack or environment),
///     `CastInterrupted.by` names the interrupter's spell and lockout, and
///     new events follow `Rejected`: aura applied, refreshed and removed,
///     crowd control applied and broken, absorbed, dispelled, displaced,
///     summoned and died.
/// 20: diminishing returns (ADR 0098): `FighterState.diminishing` (each DR
///     kind with a running window) in snapshots and in deltas (`MASK_DR`, a
///     `u32` mask), and the `ControlResisted` event after `Died`.
/// 21: melee auto attacks (ADR 0099): `FighterState.swing_remaining` (the
///     swing timer) and `FighterState.engaged` (the enemy the weapon is
///     engaged with) in snapshots and in deltas (`MASK_SWING`,
///     `MASK_ENGAGED`); `AutoAttack`
///     hits are sent, and decoding accepts one (and a killing blow or
///     absorb naming it) only from a fighter whose class has a weapon, and
///     never as a heal. The `test_melee` class (index 10) is on the wire.
/// 22: server frames up to 32 KiB (`MAX_SERVER_FRAME`, was 16 KiB): a full
///     hub world with full kits cooling down outgrew 16 KiB (ADR 0100).
/// 23: ground-point targeting (ADR 0101): `WireAction::CastAt` (a ground
///     spell and a `WirePoint`, refused for any other spell, as is a `Cast`
///     of a ground spell), a `point` after `target` on `WireCast` and
///     `WireBufferedCast` (in snapshots and deltas), and the `InvalidPoint`
///     rejection after `NotInKit`.
/// 24: telegraphs and ground zones (ADR 0102): each fighter's `areas` after
///     `engaged` (in snapshots, and in deltas behind `MASK_AREAS`), and the
///     `AreaResolved` event after `ControlResisted`.
/// 25: shields and modifiers (ADR 0103): each aura carries an `amount` after
///     `remaining_ticks` (what a shield still holds, 0 for other auras; in
///     snapshots and deltas), and `Absorbed`, `Dispelled` (of shields) and
///     `AuraRemoved` with reason `Broken` for a drained shield are sent.
/// 26: immunity, removal and parry (ADR 0104): the `Immune` and `Parried`
///     events after `AreaResolved`, `AuraRemoval::Cancelled` (an immunity
///     ended by a recast or a hostile action), the `Untargetable` and
///     `CannotAct` rejections after `InvalidPoint`, the `Untargetable`
///     interrupt reason after `Disarmed`, `ControlResisted` with reason
///     `Immune`, and `Dispelled` (with `AuraRemoved` reason `Dispelled`)
///     for crowd control, slows and damage over time a removal took.
/// 27: dispels (ADR 0105): `Dispelled` (with `AuraRemoved` reason
///     `Dispelled`) for any buff a purge took and any debuff a cleanse took,
///     and `AuraApplied`/`AuraRefreshed` for an aura a transfer moved onto
///     its caster; decoding accepts those (a `Dispelled` of a buff from a
///     purge, of a debuff from a cleanse). The byte layout is unchanged.
/// 28: movement (ADR 0106): each fighter's timed move (`motion`, a
///     `WireMotion`) after `areas` (in snapshots, and in deltas behind
///     `MASK_MOTION`), `Leap` and `Dash` displacements, `Displaced` sent
///     (decoding accepts one only from a spell that moves that way, with
///     its points on the floor's bounds), the `DisplacementResisted` event
///     after `Parried`, and the `Rooted` rejection after `CannotAct`.
/// 29: spell schools (ADR 0107): each fighter's `lockouts` (every locked
///     school and its ticks left, `WireLockouts`) in place of the one
///     `lockout_remaining`, in snapshots and in deltas (`MASK_LOCKOUT`
///     carries the list); decoding refuses a school the data lacks or one
///     outside the fighter's kit. `CastInterrupted` is unchanged: the
///     locked school is the stopped spell's.
/// 30: resource systems (ADR 0108): each fighter's resource timing
///     (`tempo`, a `WireTempo`: the hold on each waiting decay, trailing
///     zeros dropped, and the beat's school and ticks left) after `motion`,
///     in snapshots and in deltas behind `MASK_TEMPO`; decoding refuses
///     more holds than `MAX_RESOURCES`, a school the data lacks and a beat
///     of 0 ticks. An interrupt of a cast in a school no interrupt locks
///     (Weapon) locks nothing.
/// 31: owner-only kit state (ADR 0109): only the recipient's own fighter
///     carries its cooldowns and buffered cast; every other fighter is sent
///     concealed (its attack spell's cooldown only, no buffered cast), and
///     decoding refuses a snapshot (or a delta's result) with more than one
///     fighter in full. `Snapshot.hash` is the hash of the state with every
///     fighter concealed (`shared_hash`), the same for every recipient. The
///     byte layout is unchanged.
/// 32: summons (ADR 0110): a match snapshot holds its players, then their
///     summons (at most `MAX_MATCH_FIGHTERS`, a summon on its owner's
///     team's parity); each `FighterState` carries `unit` (a summon's kind,
///     owner, birth and expiry ticks, order, haste and focus) after
///     `tempo`, and deltas behind `MASK_UNIT`; the scoreboard has one score
///     a player; `Summoned` names the raised unit and `Despawned` (a new
///     last event) says why a summon left without dying. A summon holds
///     nothing only its owner is sent, so the one-fighter-in-full rule
///     stands.
/// 33: companions, relays and mirrors (ADR 0111): a `Hold` order (a summon
///     that stands on its target and never swings) after `Guard`; each
///     area carries the unit it follows (`anchor`, an actor or none) after
///     `entered`; the `NoCompanion` rejection after `NoSummons`; and the
///     `Regrown` event (a player's killed companion stands again) after
///     `Despawned`. A companion waiting to regrow is a summon of no health
///     whose `expires` is the tick it regrows.
/// 34: the user's rule review (2026-12-12): the `Rooted` resist reason
///     after `Immune`, sent in a `DisplacementResisted` when a root held its
///     target against a knockback or a pull (decoding refuses it in a
///     `ControlResisted`, and from a spell that only teleports).
/// 35: stealth (ADR 0112): each `FighterState` carries `hidden` after
///     `connected` (a stealthed enemy of the recipient beyond its
///     detection radius, sent in its hidden form: class, health,
///     resources, diminishing returns, tempo, summon state and areas,
///     everything else zero; decoding refuses a hidden fighter not in
///     that form), and deltas flip it behind `MASK_HIDDEN_FLIP`; a
///     recipient's areas never hold a unit hidden from it, nor its events a
///     hidden unit's jumps, casts or displacements; `WireTempo` ends with
///     the fighter's ticks left in combat; `AuraRemoved` may be `Broken`
///     for a stealth aura; `Snapshot.hash` takes every stealthed fighter
///     (and every one sent hidden) in hidden form.
/// 36: links and bonds (ADR 0113): the `Transferred` event after
///     `Regrown` (a link moved part of a blow or heal, or a swap gave
///     health; refused naming one unit twice, nothing, or a spell without
///     a link or swap, and kept from a recipient that cannot see either
///     unit), its `WireTransfer` kind, the `NoBond` rejection after
///     `NoCompanion`; `AuraRemoved` may be `Broken` for a leashed link and
///     `Cancelled` for a bond that moved; a recipient's fighters, and the
///     shared hash, carry no link cast by a unit hidden from it.
/// 37: spreading and consuming damage over time (ADR 0116): the `Spread`
///     event after `Transferred` (a strain jumped from one unit to
///     another; refused naming one unit twice or a spell that does not
///     spread, and kept from a recipient that cannot see either unit);
///     `AuraRemoved` may be `Consumed` for an aura some spell consumes.
/// 38: ground anchors (ADR 0117): each `FighterState` carries `anchors`
///     after `unit` (at most four `(kind, x, z, remaining_ticks, flare)`,
///     oldest first, kept in a hidden form), deltas send them behind
///     `MASK_ANCHORS` when they differ from plain countdown; the `Anchor`
///     event after `Spread` (opened, expired, replaced, consumed or
///     dropped; refused for a kind the data does not define or a spell
///     that does not open or use it; kept from a recipient a hidden owner
///     is hidden from only when it opened at the owner or closed under its
///     teleport); the `NoAnchor`
///     rejection after `NoBond`.
/// 39: control behaviour (ADR 0118): a control aura's `amount` is its
///     damage threshold's state (the grace's end, marked with the top bit,
///     or the damage counted), 0 for other controls; `AuraRemoved` may be
///     `Broken` for any control damage may break and `Cancelled` for an
///     aura on one unit at a time per caster; an aura another spell's area
///     lands is withheld on a hidden unit as an area spell's. The byte
///     layout is unchanged.
/// 40: the preparation phase (ADR 0119): `Welcome.preparation_ticks`
///     after `round_ticks` (at most `MAX_PREPARATION_TICKS`, 0 for a hub
///     world) and the `Preparation` rejection after `NoAnchor`.
/// 41: death recap (ADR 0123): the `AuraCleared` event after `Anchor`,
///     one after a `Died` for each aura the death cleared (caster, the
///     fallen, spell, effect and ticks left; refused for an effect its
///     spell does not leave as an aura; not sent to an enemy the fallen
///     was hidden from in stealth, and a link cast by a unit hidden from
///     the recipient is withheld like its `AuraRemoved`).
/// 42: the attack input per class (ADR 0125): `WireAction::Attack` after
///     `CastAt` (a target, no spell: the server resolves the sender's
///     class's `attack`, engaging its weapon or casting its basic spell)
///     and the `NoSwings` rejection after `Preparation`.
/// 43: class choice outside matches (ADR 0128): `Hello.class` (an
///     `Option<WireClass>` after `appearance`) and `ClientMessage::SetClass`
///     (variant 3, a `WireClass`), which a hub world applies (a join as the
///     class, then a swap at most once a cooldown) and a match ignores.
/// 44: the test kit leaves normal play (slice 4.1 of the class kits plan,
///     ADR 0095 amendment): the `ClassNotOffered` error code after
///     `Replaced`, with which a hub world refuses a `Hello.class` or
///     `SetClass` naming a class it does not offer (custom-only, a test
///     fixture or not playable) and closes the connection.
/// 45: pets and healing dummies in hub worlds (ADR 0110 and ADR 0075
///     amended, 2026-12-15): `WireOccupant::Summon` (a player's summon or
///     companion, its fighter's `unit` naming its owner's slot) and
///     `WireOccupant::HealingDummy` after `TrainingEnemy`; a hub world
///     holds up to 64 fighters (`MAX_WORLD_FIGHTERS`; 20 players, 8 posts,
///     36 places for pets), a match still 44 (`MAX_MATCH_FIGHTERS`).
/// 46: a look change applies at once in hub worlds (ADR 0057 amended
///     2026-12-17): `ClientMessage::SetLook` (variant 4, a
///     `WireAppearance` checked as `Hello.appearance` is), which a hub
///     world relays to everyone as a fresh `Member` at most once a
///     cooldown and a match ignores (a match's look stays locked at join).
/// 47: a hub world's snapshot may show a player engaged with a training
///     enemy it chose (ADR 0099 amended 2026-12-18). The layout is the
///     same, but an older decoder's roster check refuses such a snapshot.
/// 48: `ServerMessage::FreeCastsSpent` (variant 11): right after `Welcome`,
///     a player who joins again hears which of its free casts it already
///     spent (ADR 0114 amended 2026-12-18), so its action bar shows the
///     cooldown the server still holds.
/// 49: `InputFrame.target` (an `Option<u8>`, last): the unit the player has
///     selected, which its auto attack follows (ADR 0099 amended
///     2026-12-18).
/// 50: `InputFrame.cancel_aura` (an `Option<WireSpell>`, last): the sender
///     cancels its own buffs of that spell (ADR 0146); decoding accepts
///     `AuraRemoved` with reason `Cancelled` for any aura its bearer may
///     cancel, and for a toggle's stealth.
/// 51: cosmetics (ADR 0151, ADR 0150 amended): `Member.cosmetics` (display
///     name, equipped title and weapon glows worn, as ids) after
///     `appearance`, `ServerMessage::Cosmetics` (variant 12, per seat in
///     matches), `ClientMessage::Restyle` (variant 5, a fresh hub ticket
///     whose cosmetics a hub world relays at once), and larger limits:
///     `MAX_TICKET` 1,280 bytes and `MAX_CLIENT_FRAME` 2 KiB.
/// 52: a tank dummy in hub worlds (the user's request of 2026-12-21):
///     `WireOccupant::TankDummy` after `HealingDummy`, a training enemy
///     that swings at the nearest enemy in its reach.
/// 53: `AuraRemoved` may be `Consumed` for an ability modifier a cast
///     spends (`consume`, the user's request of 2026-12-21: Arterial
///     Surge's Vein Hook); the layout is the same, but an older decoder
///     refuses it.
/// 54: stat points (ADR 0168): `Hello.stats` (an `Option<WireStats>`,
///     last), `ClientMessage::SetStats` (variant 6), which a hub world
///     applies and a match ignores, and `FighterState.stats` (after
///     `anchors`; delta mask bit 25).
/// 55: `Hit.critical` and `Healed.critical` (a `bool`, last): the blow or
///     heal struck critically (ADR 0168), for the combat log.
/// 56: Ruin (ADR 0165): a fourth byte, last, in every `WireStats`
///     (`Hello.stats`, `SetStats`, `FighterState.stats`) and signed build.
/// 57: `WireRejection::NotFacing` and `WireInterruptReason::NotFacing`,
///     each last (ADR 0167).
/// 58: `WireAppearance.brow_color` (after `facial_hair_color`) and
///     `WireAppearance.muscle` (a percent, after `build`) (ADR 0181).
/// 59: the fair start (ADR 0201): `ClientMessage::Loaded` (variant 7), once
///     a connection, when the client has the match's map on the screen, and
///     `ServerMessage::Loading` (variant 13), who has.
pub const PROTOCOL_VERSION: u16 = 59;
/// Bumped whenever a rules change could alter a replayed outcome.
/// 2: rounds end in a draw after twenty minutes (`MAX_ROUND_TICKS`).
/// 3: time-limit draws are distinct from mutual-elimination draws and round limits are explicit.
/// 4: server-authoritative casting, GCD, per-spell cooldowns, resources, and interrupts.
/// 5: bounded server-side target-position history rewind for cast starts (ADR 0049).
/// 6: timed casts charge resource and health costs on completion, not at start (ADR 0048).
/// 7: a timed cast that does not complete refunds the GCD it started (ADR 0048).
/// 8: cast intents near the end of the GCD or a cast are buffered (ADR 0058).
/// 9: effects, buffs and debuffs: timed auras, crowd control, movement and
///    damage modifiers, and the test spells (ADR 0064).
/// 10: spells are the combat data's abilities, numbered by their order in the
///    data (ADR 0093); a replay needs the same data version (`Welcome.data`).
/// 11: health and amounts at scale (ADR 0094): 30,000 health and spell
///    amounts ×300, 32-bit health, and every resource of the class with its
///    own regeneration and decay.
/// 12: classes and per-player kits (ADR 0095): each fighter has a class, its
///    health and resources are its class's, it may cast only its class's kit,
///    and the state hash covers the class.
/// 13: diminishing returns per target and DR kind, spell conditions and
///    conditional or count-scaled amounts, class passives, and crits and
///    resilience behind a data switch (off); the state hash covers the DR
///    state (ADR 0098).
/// 14: melee auto attacks (ADR 0099): a class with a weapon swings on its
///    swing timer at the enemy it is engaged with (the last it cast at or
///    swung at), else the nearest in melee reach under no incapacitate
///    (stopped by casting, disarms and lost control; none in a hub world),
///    each swing granting its `OnSwing` resources; abilities are weapon
///    blows by their data `weapon` tag, not by Physical damage; the state
///    hash covers the swing timer and the engagement.
/// 15: area abilities (ADR 0100): an ability's area (around the caster or
///    its target, a cone, a line or a chain) applies its effects to each
///    unit it picks, nearest first within the data's caps and filters, with
///    sight from the area's centre; "Friendly (not self)" targets; the melee
///    fixture's area test spells.
/// 16: ground-point targeting (ADR 0101): a `Ground` ability is cast at a
///    point within its range of the caster, on open floor and in the
///    caster's sight (checked again when a timed cast completes); its
///    `AtPoint` circle picks units around the point by the area rules; the
///    state hash covers a cast's point; the melee fixture's ground spells.
/// 17: telegraphs and ground zones (ADR 0102): an area may act after a
///    delay (a marker meanwhile) and leave a lasting zone with slots and
///    rules (tick, inside aura, enter, first entry, leave, end), each
///    caster's areas in its state and the state hash; the melee fixture's
///    zone spells.
/// 18: absorb shields and modifiers (ADR 0103): shields drain before health
///    in event order (capped per unit, consumed in the data's order) with
///    depletion and removal triggers, shield removal, healing-done and
///    healing-taken modifiers, damage modifiers filtered by category or
///    caster, aura refreshes; a hit's health damage is capped after its
///    shields; the state hash covers what each shield holds; the melee
///    fixture's shield and modifier spells.
/// 19: immunity, removal, Break Free and parry (ADR 0104): immunity auras
///    (damage, a damage category, harmful effects, crowd control, roots and
///    slows; untargetable, cannot act or move, paused damage over time,
///    ended by a recast or a hostile action), refused crowd control counts
///    no diminishing returns, removal of crowd control, slows and damage
///    over time, abilities usable while stunned, incapacitated or feared,
///    the shared Break Free in every playable kit, and the frontal parry
///    stance; the melee fixture's immunity spells.
/// 20: dispels (ADR 0105): every aura has a dispel type (physical and
///    martial `None` or `Bleed`, healing reduction `None`, buffs `Magic` or
///    `None`); cleanses take a friend's debuffs by type, damage category,
///    roots and slows (crowd control follows its dispel type; never `None`,
///    bleeds only when named), newest first up to a count, firing a trigger
///    per aura taken, and may move them onto the caster at part of their
///    time; purges take an enemy's buffs of their types by priority
///    (shields, heals over time, other buffs), replacing the shield strip;
///    the melee fixture's dispel spells.
/// 21: movement (ADR 0106): knockbacks and pulls move a unit over time
///    (wall-aware, blocking its own walking and counting as moving),
///    enemies' share one Displacement diminishing returns kind and
///    displacement immunity refuses them; charges, leaps and dashes move
///    the caster the same way (a dash may be untargetable, rooted casters
///    may not charge or leap); teleports to a point, forward, behind or
///    beside a target, an enemy to a point and swaps land at once on open
///    floor; the state hash covers each fighter's move in progress; the
///    melee fixture's movement spells.
/// 22: spell schools (ADR 0107): an interrupt locks only the stopped
///    spell's school (none for a schoolless spell) for the interrupter's
///    lockout, each school on its own timer; other schools and schoolless
///    abilities stay castable; a physical school's abilities are never
///    dispellable; the damage categories Radiant, Arcane and Water; the
///    PlagueDoctor's Mend in another school than its damage; the state
///    hash covers each school's timer; the melee fixture's school spells.
/// 23: resource systems (ADR 0108): resources gain from combat events by
///    data rules (swings move into them), an ability's resource gain is its
///    caster's, decay may wait for no gain, no damage dealt, no completed
///    spell or out of combat, spend-all finishers scale per point spent,
///    health costs feed Blood, threshold auras, gain and regeneration
///    modifiers, the beat; a silence never stops a `silence_exempt` school
///    (Martial), an interrupt never locks a school that is not `lockable`
///    (Weapon), and an effect may name its own school; the class kits'
///    decay waits; the state hash covers each fighter's holds and beat;
///    the melee fixture's resource spells.
/// 24: summons and the pet AI (ADR 0110): non-player units in the roster
///    after the players, raised by `Summon` beside the caster, each enemy
///    hit or a point, capped per owner (the oldest replaced, an aura may
///    raise a cap) and per team; they follow their owner's target, never
///    break their owner's fear or incapacitate, fall back to the nearest
///    enemy and return beyond their leash; attack and guard orders; spells
///    that need or consume summons (`NoSummons`); `PerSummon` shields by
///    the count consumed; pet hit and death gains; summons die with their
///    owner, dissolve at their lifetime's end and never decide a round;
///    the state hash covers each summon's state; the melee fixture's
///    summon spells.
/// 25: companions, relays and mirrors (ADR 0111): a persistent companion
///    per owner (a class passive raises it as the round starts) that takes
///    less damage from areas, regrows after it is killed, heels, harries
///    within its leash, guards or holds; abilities relayed from the
///    companion's position and sight (always, or as a fallback); companion
///    leaps, teleports to it and swaps with it; areas centred on (and
///    following) a summon, never picking it, that may spend it; the
///    untargetable mirror that repeats its owner's listed blows at a share;
///    orders until replaced and only within a distance; the state hash
///    covers each area's anchor; the melee fixture's companion spells.
/// 26: the user's rule review (2026-12-12): healing-taken increases and
///    reductions all stack (summed, then clamped); a cleanse, transfer or
///    purge tier that cannot take every match picks at random from the
///    match's seeded rolls; a root held as the tick began refuses
///    knockbacks and pulls (anyone's, no DR counted); swings never hit a
///    unit under a control damage breaks, pausing on a chosen enemy; the
///    damage break, swings and pets read a control's breaks-on-damage
///    property.
/// 27: stealth (ADR 0112): a stealth aura the bearer's enemies beyond its
///    detection radius cannot see or target (areas still hit), that slows
///    and lasts until broken or a combat cap; it breaks on a hostile
///    ability (unless it keeps stealth), on damage dealt (not over time)
///    and on an enemy's damage taken after a grace; entering it drops
///    enemies' engagements and summons' aims and fails their casts then
///    under way, near or far; a stealthed weapon does not swing; each
///    player's fighter has a time left in combat (hashed) after damage or
///    crowd control given or taken; abilities
///    instant in stealth, with a combat cooldown, or needing stealth; an
///    ambush's bonus damage and gain; casts from behind a target (a
///    condition and a gain); the melee fixture's stealth spells.
/// 28: links and bonds (ADR 0113): link auras that redirect a share of
///    each blow on their bearer (before or after its reductions) to their
///    caster or its companion, split blows evenly across a group, echo the
///    caster's heals to the group, and flow overheal across a bond; a bond
///    is on one unit per caster and breaks past its leash for its break
///    time or when its caster falls; guarding summons take a share of the
///    blows on their ally; health swaps (clamped, never lethal, counted as
///    health lost with a per-source cap); leech; spells at the bond
///    partner; the melee fixture's link spells and its units' guard shares.
/// 29: procs and modifiers (ADR 0114): event triggers on auras and class
///    passives (hits taken and dealt, parries, controls and interrupts
///    landed, pet swings, an aura running out) with internal cooldowns,
///    once per attacker, the lowest-health ally and shields sized by the
///    blow, one level deep; buffs that make abilities instant, stronger,
///    empowered or splashing, change their costs and cooldowns or pay
///    health costs in a resource; charges, shared cooldowns, cooldown
///    resets and reductions, one free cast per marking aura and refunds on
///    a kill; a per-second gain cap and gains from marked dealers; heals
///    stronger while the companion is down; the rules' per-fighter ledger
///    (hashed, never sent); the melee fixture's proc spells.
/// 30: channels and casting while moving (ADR 0115): timed casts whose
///    effects act in even pulses through an area, costs, cooldown and GCD
///    paid as they start, effects on completion only after a full run,
///    the caster's walk slowed while a moving channel lasts, pulses at the
///    start position or following the caster, ended by the caster's own
///    loss of control, silence, lockout, death, moving where it may not,
///    or another accepted cast; the melee fixture's channel spells.
/// 31: spreading and consuming damage over time (ADR 0116): a strain's
///    debuffs copy themselves on its pulse (on the match clock) from each
///    carrier to the nearest enemy in reach and sight without them, ties
///    to the lower actor, the copy keeping its time left within its caps,
///    while fewer than its cap of living enemies bear it; immune,
///    untargetable and hidden units passed by; modifiers quicken the pulse
///    and widen the reach; Strain gains per jump; consumes take a strain
///    off a target and deal its pulses left at once at a multiplier; the
///    melee fixture's spreading spells.
/// 32: ground anchors (ADR 0117): abilities open owned anchors (at the
///    point, the caster or the target) that last their kind's lifetime,
///    the oldest replaced past the kind's cap (raised by auras); abilities
///    find the newest idle anchor in reach of the caster or the target, or
///    all of them, and refuse without one (`NoAnchor`) unless they fall
///    back; teleports to the newest anchor (forward when none, consumed
///    only when the unit moved), targets moved to one, and areas that
///    flare every anchor, then act around each (one unit at most once, by
///    its nearest anchor, the area's cap over all of them) and close them;
///    a fallen owner's idle anchors close; the melee fixture's anchor
///    spells.
/// 33: control behaviour apart from the DR category (ADR 0118, the
///    user's decision 2026-12-12): category defaults in data (fear and
///    root now break past 15% of health after 0.5 s, proposed) with
///    per-ability overrides of motion, breaking and immunity while held;
///    flight from the caster's companion; swings and pets hold off
///    controls that take control away and that damage may break; auras
///    on one unit at a time per caster; landing curing the caster's own
///    damage over time; strains passing by the caster's incapacitate;
///    zones landing another ability's aura; the melee fixture's control
///    spells.
/// 34: the preparation phase before a round (ADR 0119, the user's
///    decision 2026-12-12): a match may open with `preparation_ticks`
///    (15 s in the data) in which every unit standing in a start room
///    stays behind its closed gate, only friendly spells may be cast (the
///    `Preparation` rejection) and no weapon swings; the round clock runs
///    after it; as the gates open every cooldown, the GCD, lockouts,
///    diminishing returns and swing timers reset and players return to
///    full health and their class's starting resources, auras and summons
///    kept; links and stealth "until broken" outlast the longest phase and
///    round together.
/// 35: seeded rolls (crits, resilience and the random picks of removals
///    that cannot take everything) are keyed on the spell's stable data
///    id instead of its index, so abilities added to the data ahead of a
///    spell no longer change its rolls.
/// 36: `BreakShields` breaks every absorb shield on an enemy whatever its
///    dispel type (not a dispel; harmful immunity refuses it).
/// 37: the attack input is per class (ADR 0125, the user's decision
///    2026-12-13): a class with a weapon engages its target, with no cast,
///    so its swings go to it; a caster casts its class's basic spell
///    (`attack` in its class file) instead of the fixed `pulse`. The melee
///    fixture's attack input no longer casts Pulse.
/// 38: the Nightblade's mechanics (Phase 3a): an ability's own effects may
///    put on another ability's aura (`ApplyAura`, ADR 0118 amended); a
///    `Conditional` on `IsCastTarget` gives the unit a cast names its own
///    branch of an area (ADR 0115 amended); a mirror's copies are its own
///    damage categories, refused by an immunity to them, and an area's
///    only on its cast's target (ADR 0111 amended); an ambush's damage
///    over time holds its pulse raised by the ambush bonus (ADR 0112
///    amended).
/// 39: the Sunwarden's mechanics (Phase 3 slice 1): the condition
///    `TargetSlowedOrRooted` (Chainsweep's larger gain, ADR 0098 amended),
///    and a `DamageTaken` in a school of its own, whose dispel type is
///    judged by that school (Crucible Blow's Radiant debuff, ADR 0107
///    amended).
/// 40: the user's second balance pass (2026-12-14): a proc reaching the
///    lowest-health ally never its bearer (`LowestHealthAllyNotSelf`,
///    nobody when no ally is near; Sun Tithe, ADR 0114 amended) and
///    ambushes no parry takes (`AmbushUnparried`, the Nightblade; ADR 0112
///    amended).
/// 41: melee reach 5 m (the user's decision 2026-12-14, was 2 m) and
///    abilities and summons' attacks whose range is `"melee"` reaching it
///    (ADR 0099 changed): swings, the companion's heel bite, every melee
///    ability and pet; and a finisher's refund (`spend_all.refund`, the
///    Nightblade's 1 Energy per 4 Dread spent, ADR 0108 amended).
/// 42: the class stack (39 to 41) joined with the hub class change (ADR
///    0128, numbered 39 on its own branch): a hub world's player may change
///    class between ticks, starting over as a fresh fighter of the new
///    class where they stand, their zones, anchors and auras on others
///    ending; a fallen hub fighter stands up as the class it plays, not the
///    default class.
/// 43: a guard order's mark (`CommandSummons` `mark`, the Necromancer's
///    Grave Wardens, ADR 0110 amended): the guarded ally bears an aura of
///    the ability's dispel type for the order's duration, and the guard
///    ends once it goes (purged, run out or pushed out).
/// 44: damage raised against a unit bearing the dealer's own auras of
///    every listed spell (`TargetAurasDamage`, the PlagueDoctor's Virulent
///    Load: +10% Poison damage, strain ticks included, against a target
///    carrying both its strains; ADR 0098 amended).
/// 45: a zone capped a side (`per_side`, the Riftcaller's Bent Haven, ADR
///    0102 amended): a `Both` area's `max_targets` caps allies and enemies
///    apart; and a damage-done bonus that leaves one ability alone
///    (`DamageDone` `except_ability`, Seamrend and Fold Shut, ADR 0103
///    amended); a unit's own damage neither breaks the controls on it
///    (ADR 0118 amended) nor is raised by its damage-done changes (ADR
///    0103 amended): Brimming's burn.
/// 46: Lifeprice (the Bloodbinder's kit, ADR 0113 amended): a heal of a
///    spell with a health cost never lands on its caster directly
///    (Communion of Blood's own heal), as it never did through a link,
///    and a ground zone of an ability with a health cost (its data cost,
///    however one cast was paid) gives its caster no place (Crimson Font);
///    a sixteenth school, Lifeblood (ADR 0107).
/// 47: the Tidesinger's kit (Phase 3 slice 1): its abilities fill its
///    class file and it becomes playable, moving the test classes' spell
///    indices; no rule changed (its channel, zone, displacement, cleanse
///    and immunity shapes were built in Phase 1).
/// 48: the Wildkeeper's kit (Phase 3 slice 1; 46 on its own branch,
///    renumbered when it joined the Tidesinger's line): its abilities fill
///    its class file, moving the spell indices after it (the Bloodbinder's,
///    the Tidesinger's and the test classes'); a zone rule for the unit
///    the zone sits on (`on_anchor`, Pack Oath's 30% on the hound, ADR 0102
///    amended); a passive marked `kit_rule` with no modifier (Through the
///    Hound, ADR 0098 amended); a companion's move to its owner (Stand Over on the keeper
///    itself, ADR 0111 amended); a leap that chases a unit (the hound's
///    Bowl Over and Stand Over) is a valid motion on the wire and in a
///    restored state, as a charge was; a blow's leech heal (Vein Hook) is a
///    valid `Healed` under its spell (refused before, found by the network
///    bot test once the Bloodbinder was picked).
/// 49: a hub world's training enemies never fall: a blow that would bring
///    one to 0 health leaves it 1, and one out of combat (ADR 0112) heals
///    to full (the user's request of 2026-12-15; they fell and stood up at
///    full 5 s later before).
/// 50: Shadeslip lands on the ground: a `Teleport` with `grounded = true`
///    ends the caster's jump where it lands (height and rise or fall 0),
///    so it may jump again on the next tick (the user's request of
///    2026-12-15; cast mid-jump it reappeared in the air before).
/// 51: summons in hub worlds (ADR 0110 amended, the user's report of
///    2026-12-15): a player's summons and companion rise there, each in a
///    slot of its own (`Occupant::Summon`, a fresh id), within each
///    player's limit (`summons.max_per_team`, proposed), sharing a full
///    roster fairly and giving way to arriving players; they go with a
///    leaver or a class change, a gone one's slot falls vacant as the next
///    tick begins, and pets (never players) swing there. Healing dummies
///    (ADR 0075 amended, the user's request of 2026-12-15): four friendly
///    posts at 1 health that drop back to 1 a second after heals fill
///    them (`hub.healing_dummy_reset_ms`). A hub world holds 20 players
///    (was 40) and 64 fighters (was 44).
/// 52: a free cast (ADR 0114 amended, the user's decision of 2026-12-16)
///    neither waits for its cooldown nor starts it, so one Shadeslip to
///    the unit under the caster's Shade Pact is free whether or not
///    Shadeslip was cooling down (a ready one started it before); and a
///    hub world's training enemies stand along the south edge of the
///    training yard, each under its healing dummy, facing it (ADR 0075
///    amended, the user's request of 2026-12-16).
/// 53: every instant cast that goes off sends `CastCompleted`, as timed ones
///    and interrupts did, so one that reaches nobody (Repulse Seam with
///    no enemy near) still shows and sounds (the user's report of
///    2026-12-18).
/// 54: a hub world's player with a weapon auto attacks the training enemy
///    it chose, by the attack input or by a cast at it, never one it only
///    stands near (ADR 0099 amended, the user's report of 2026-12-18; no
///    player's weapon swung in a hub world before).
/// 55: every teleport and swap puts each unit it moves on the ground, out
///    of any jump, as Shadeslip does since 50 (the user's request of
///    2026-12-18); the `grounded` option is gone.
/// 56: an aura with no time left frees no cast: on Shade Pact's last tick a
///    second Shadeslip to the ally was free (ADR 0114 amended 2026-12-18).
/// 57: a weapon never picks an enemy by itself: a player's auto attack is
///    turned on by the attack input or a hostile cast at the unit it has
///    selected, follows that selection (`ActorInput::selected`) and ends
///    when nobody is (ADR 0099 amended, the user's request of 2026-12-18).
/// 58: blocks have tops (ADR 0141, the user's request of 2026-12-19): feet
///    at or above a block's top pass over it, land and stand on it, walk
///    and jump there and fall off its edge; the hub town's furniture below
///    a jump's apex can be stood on, each part at its own height (a
///    bench's seat below its back), and its tops enter the map digest. A
///    body stands on a block within half its radius. A standing jump moves
///    at half pace while a direction is held. A swap puts each unit on the
///    highest surface at the other's place.
/// 59: a unit cancels its own buffs (ADR 0146, `ActorInput::cancel_aura`,
///    phase 3b): those of the spell it names that it may cancel, whoever
///    cast them, before combat; and a toggle (Draw the Veil) pressed again
///    in its own stealth ends it once it has lasted the toggle's
///    `after_ms` (refused `Cooldown` sooner), then waits the toggle's
///    cooldown instead of its own.
/// 60: a hub world has a tank dummy (the user's request of 2026-12-21): a
///    training enemy in the middle of the training yard that, every
///    `hub.tank_dummy_swing_ms` of the world's clock, strikes the nearest
///    enemy within `hub.tank_dummy_reach_mm` for `hub.tank_dummy_damage`
///    Physical damage.
/// 61: the Bloodbinder retuned (the user's requests of 2026-12-21): Ichor
///    Carapace is Blood Tithe, with no damage reduction; Coagulant Skin has
///    two charges; Vertigo Bloom and Leaden Veins cost Blood, not health;
///    Vein Hook deals 40% more and Arterial Surge (an `OnBeat` proc, every
///    10 s of the world's clock) readies one instant Vein Hook healing three times
///    as much, spent by that cast (a `consume` modifier, which a proc may
///    now fire; leech up to 300%); and a healing dummy's reset keeps the
///    bonds on it. Then Crimson Font heals its caster (`heals_caster`),
///    Clotting Ward may shield it, Opened Artery heals 15,750 for 5,400
///    health, Bloodless Swoon lasts 6 s; and damage over time breaks an
///    incapacitate, fear or root only past the category's
///    `periodic_percent` of health (5%, 5%, 8%; ADR 0118 amended).
/// 62: a `consume` modifier landing while a timed cast of its ability is
///    under way neither empowers that cast nor is spent by it (the user's
///    report of 2026-12-21: an Arterial Surge mid-Vein Hook).
/// 63: every interrupt costs nothing and is off the global cooldown (the
///    user's request of 2026-12-21): Curdle no longer costs health, Severed
///    Word no Energy, Throat Needle and Quell no Mana; the data refuses an
///    interrupt with a cost or on the global cooldown.
/// 64: stat points (ADR 0168) quicken casts and the global cooldown, strike
///     critically and lessen damage taken; a fighter without points plays
///     as before.
/// 65: direct heals strike critically too (ADR 0168).
/// 66: Ruin, the fourth stat (ADR 0165), raises the damage dealt to others.
/// 67: melee reach is 4 m (was 5 m; the user's decision 2026-12-21).
/// 68: melee reach is 3 m, and swings and melee abilities need their enemy
///     in front of the fighter (ADR 0167).
/// 69: the hub's fountain, planters, flower boxes, hedges and hay stand as
///     high as they look and can be jumped onto; a body that dropped past
///     an edge can always step away from it (ADR 0169).
/// 70: walking backwards is half as fast (ADR 0174).
/// 71: a jump rises 1.56 m (was 1.32 m) and lasts two ticks longer
///     (ADR 0175).
/// 72: a player who runs straight into something stops at it and is not
///     pushed aside; what they graze they still glide past (ADR 0190).
/// 73: health comes back out of combat, resources may regenerate at another
///     rate there, and helping a friend in combat or a summon's fight holds
///     a player in combat (ADR 0191).
/// 75: the hub is the close of the Black Minster, a new and smaller map
///     (ADR 0195).
/// 76: in the hub a body stops at the stone it faces: the forge's bay, the
///     mirror's niche, the gate's and the minster's fronts and the altar's
///     steps are walked up to their walls (ADR 0195 amended).
pub const RULES_VERSION: u32 = 76;
/// Largest frame a client may send (2 KiB since protocol 51: a `Hello`
/// carries a ticket of up to [`MAX_TICKET`] and a look).
pub const MAX_CLIENT_FRAME: usize = 2048;
/// Largest frame the server sends (protocol 22, ADR 0100): a full hub
/// world with full kits cooling down was about 17 KiB at worst then, and
/// 30,503 bytes with every fighter's fixture kit of 74 abilities cooling
/// down at protocol 30 (32,291 counting two-byte spell indices). Since
/// protocol 31 only the recipient's own kit is sent (ADR 0109): one
/// player's view of a full world, with a move, every lockable school
/// locked and the longest resource timing on every fighter, is 19,065
/// bytes (20,597 counting two-byte spell indices, measured by
/// `the_largest_world_snapshot_fits_a_frame`); a full 3v3 snapshot is far
/// smaller. At protocol 33 (ADR 0111: an anchor on every area) they are
/// 19,485 (21,017) bytes, and the largest match with summons, a companion
/// on every player among them, 17,715 (19,247). At protocol 38 (ADR 0117:
/// four flaring ground anchors at the far corner on every player) they
/// are 22,704 (24,412) and 18,381 (20,089). At protocol 45 (ADR 0110
/// amended: a world of 64, 20 players, 8 practice posts and 36 pets; each
/// post with a full set of the widest shields, every diminishing-returns
/// window, lockouts, tempo and anchors, at full health and waiting; each
/// pet with what a unit may hold: full shields, every window and a move)
/// the largest world is 28,853 (30,741) bytes, 2,027 under the limit, and
/// the largest match with summons 20,498 (22,206). The server never sends
/// a larger frame.
pub const MAX_SERVER_FRAME: usize = 32 * 1024;
/// Largest join ticket accepted in `Hello` (and `Restyle`): 1,280 bytes
/// since protocol 51, when tickets began to carry the holder's
/// [`Cosmetics`] (at worst about 1,100 bytes with a glow on both hands of
/// every class; ADR 0151).
pub const MAX_TICKET: usize = 1280;
/// Longest pre-round countdown a server announces: a minute.
pub const MAX_COUNTDOWN_TICKS: u16 = 60 * arena_sim::TICKS_PER_SECOND as u16;
/// Most fighters a match snapshot may describe (3v3).
pub const MAX_FIGHTERS: usize = 6;
const _: () = assert!(MAX_FIGHTERS == arena_sim::map::MAX_TEAM * 2);
/// Most fighters a hub world's snapshot may describe (ADR 0057).
pub const MAX_WORLD_FIGHTERS: usize = MAX_ROSTER;
/// Most fighters a match's snapshot holds (ADR 0110): its players and
/// their summons, within the match roster (44, unchanged when the hub's
/// grew to 64).
pub const MAX_MATCH_FIGHTERS: usize = arena_sim::arena::MAX_MATCH_ROSTER;
const _: () = assert!(MAX_WORLD_FIGHTERS <= u8::MAX as usize);
/// Most events one snapshot may carry; the server sends more snapshots
/// rather than exceed it.
pub const MAX_EVENTS: usize = 256;
/// Maximum byte length of any identifier inside [`WireAppearance`].
pub const MAX_APPEARANCE_ID: usize = 32;
/// Maximum part-group choices inside [`WireAppearance`].
pub const MAX_APPEARANCE_GROUPS: usize = 24;
/// Maximum material-variant choices inside [`WireAppearance`].
pub const MAX_APPEARANCE_VARIANTS: usize = 8;

/// Bounded, identifier-only character appearance choice sent with `Hello` and
/// relayed per seat in [`ServerMessage::Appearances`]. Never carries asset
/// paths, floats, or simulation state; clients validate identifiers against
/// their local kit catalog and fall back to defaults for unknown values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireAppearance {
    pub ancestry: String,
    pub body: String,
    pub skin_tone: String,
    pub hair_color: String,
    /// Beard and stubble colour; clients send the hair colour until one is chosen.
    pub facial_hair_color: String,
    /// Eyebrow colour (protocol 58); clients send the hair colour until one is chosen.
    pub brow_color: String,
    pub eyes: String,
    /// Race build morph weight in percent (`0..=100`, mapped to `0.0..=1.0`).
    pub build: u8,
    /// Muscle in percent (`0..=100`, protocol 58, ADR 0181): how far a body
    /// that has the shape is drawn toward it. Never read by the rules.
    pub muscle: u8,
    /// `(group_id, option_id)` pairs (unique keys, at most [`MAX_APPEARANCE_GROUPS`]).
    pub groups: Vec<(String, String)>,
    /// `(material_slot, variant_id)` pairs (unique keys, at most [`MAX_APPEARANCE_VARIANTS`]).
    pub variants: Vec<(String, String)>,
}

impl WireAppearance {
    /// Strict ASCII identifier check: never permits path separators, dots, whitespace, or empty strings.
    pub fn is_valid_id(id: &str) -> bool {
        !id.is_empty()
            && id.len() <= MAX_APPEARANCE_ID
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }

    /// Validates all identifier lengths, character sets, counts, uniqueness, and morph bounds.
    pub fn is_valid(&self) -> bool {
        if !Self::is_valid_id(&self.ancestry)
            || !Self::is_valid_id(&self.body)
            || !Self::is_valid_id(&self.skin_tone)
            || !Self::is_valid_id(&self.hair_color)
            || !Self::is_valid_id(&self.facial_hair_color)
            || !Self::is_valid_id(&self.brow_color)
            || !Self::is_valid_id(&self.eyes)
            || self.build > 100
            || self.muscle > 100
            || self.groups.len() > MAX_APPEARANCE_GROUPS
            || self.variants.len() > MAX_APPEARANCE_VARIANTS
        {
            return false;
        }
        let valid_pairs = |pairs: &[(String, String)]| {
            for (i, (k, v)) in pairs.iter().enumerate() {
                if !Self::is_valid_id(k) || !Self::is_valid_id(v) {
                    return false;
                }
                if pairs[..i].iter().any(|(prev, _)| prev == k) {
                    return false;
                }
            }
            true
        };
        valid_pairs(&self.groups) && valid_pairs(&self.variants)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientMessage {
    /// Must stay variant 0; see [`PROTOCOL_VERSION`].
    Hello {
        protocol: u16,
        ticket: Vec<u8>,
        /// Optional locked character look choice for this seat. Boxed so the
        /// per-tick `Input` messages stay small; the wire bytes are the same.
        appearance: Option<Box<WireAppearance>>,
        /// The class the player chose (ADR 0128): a hub world seats them
        /// as it, and refuses a class it does not offer with
        /// `ClassNotOffered` (protocol 44); a match ignores it.
        class: Option<WireClass>,
        /// The build the player chose (ADR 0168): a hub world seats them
        /// with it, none being the default build; a match plays the build
        /// its ticket names and ignores it.
        stats: Option<WireStats>,
    },
    Input(InputFrame),
    Ping {
        nonce: u32,
    },
    /// The class this player chose (ADR 0128): a hub world swaps their
    /// fighter to it at once when it offers the class, and otherwise
    /// closes the connection with `ClassNotOffered` (protocol 44); a match
    /// plays the class its ticket names and ignores it.
    SetClass {
        class: WireClass,
    },
    /// The look this player changed to (protocol 46, ADR 0057 amended
    /// 2026-12-17): a hub world relays it to everyone as the player's
    /// fresh `Member` entry, at most once a cooldown (the latest look
    /// winning); a match keeps the look locked at join and ignores it.
    /// Checked as `Hello.appearance` is. Boxed so the per-tick `Input`
    /// messages stay small; the wire bytes are the same.
    SetLook {
        appearance: Box<WireAppearance>,
    },
    /// The player's cosmetics changed (protocol 51, ADR 0151): a fresh hub
    /// ticket from the front door for the same world and player, whose
    /// signed display name, title and weapon glows a hub world relays to
    /// everyone as the player's fresh `Member` entry. A ticket for another
    /// world or player, or one that does not verify, is ignored; a match
    /// ignores it (cosmetics stay as the seat joined).
    Restyle {
        ticket: Vec<u8>,
    },
    /// The build this player changed to (protocol 54, ADR 0168): a hub
    /// world applies it; a match ignores it.
    SetStats {
        stats: WireStats,
    },
    /// This connection's client has loaded the match's map and can see it
    /// (protocol 59, ADR 0201). It only decides when a waiting match starts:
    /// nothing is gained by saying it too early. Ignored in a hub world,
    /// from a spectator, and once the match runs.
    Loaded,
}

/// Wire identifier for a spell: its [`SpellId`] index in the combat data
/// (ADR 0093), a varint. Decoding refuses an index the data does not define,
/// so a decoded `WireSpell` always names a real spell. Server and client
/// embed the same data (`Welcome.data` names its version).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireSpell(u16);
impl Serialize for WireSpell {
    /// The index on the wire; the data id in the JSON debug dump.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match SpellId::from_index(usize::from(self.0)) {
            Some(spell) if serializer.is_human_readable() => serializer.serialize_str(spell.key()),
            _ => serializer.serialize_u16(self.0),
        }
    }
}
impl WireSpell {
    /// The spell's index in the combat data.
    pub const fn index(self) -> u16 {
        self.0
    }

    /// The embedded spell with data id `key` ([`SpellId::named`]).
    #[track_caller]
    pub fn named(key: &str) -> Self {
        SpellId::named(key).into()
    }
}
impl<'de> Deserialize<'de> for WireSpell {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let index = u16::deserialize(deserializer)?;
        SpellId::from_index(usize::from(index))
            .map(Self::from)
            .ok_or_else(|| {
                serde::de::Error::invalid_value(
                    serde::de::Unexpected::Unsigned(u64::from(index)),
                    &"a spell index the combat data defines",
                )
            })
    }
}
impl From<WireSpell> for SpellId {
    fn from(spell: WireSpell) -> Self {
        Self::from_index(usize::from(spell.0)).expect("decoded spells are in range")
    }
}
impl From<SpellId> for WireSpell {
    fn from(spell: SpellId) -> Self {
        Self(spell.index() as u16)
    }
}

/// A point on the floor in millimetres, for a ground cast (ADR 0101): two
/// zigzag varints. Decoding refuses a coordinate beyond
/// [`MAX_GROUND_COORD`](arena_sim::arena::MAX_GROUND_COORD) either way, so
/// a decoded point is always in bounds; the rules then judge it against the
/// map and the caster's range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct WirePoint {
    pub x: i32,
    pub z: i32,
}
impl<'de> Deserialize<'de> for WirePoint {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename = "WirePoint")]
        struct Raw {
            x: i32,
            z: i32,
        }
        let Raw { x, z } = Raw::deserialize(deserializer)?;
        let point = Position { x, z };
        if ground_point_in_bounds(point) {
            Ok(Self { x, z })
        } else {
            Err(serde::de::Error::custom(
                "a ground point beyond MAX_GROUND_COORD",
            ))
        }
    }
}
impl From<Position> for WirePoint {
    fn from(point: Position) -> Self {
        Self {
            x: point.x,
            z: point.z,
        }
    }
}
impl From<WirePoint> for Position {
    fn from(point: WirePoint) -> Self {
        Self {
            x: point.x,
            z: point.z,
        }
    }
}

/// One combat intent carried in an [`InputFrame`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireAction {
    #[default]
    None,
    Cast {
        spell: WireSpell,
        target: Option<u8>,
    },
    CancelCast,
    /// A ground spell cast at a point on the floor (protocol 23, ADR 0101).
    /// Decoding refuses it for any other spell, and a `Cast` of a ground
    /// spell (which needs a point).
    CastAt {
        spell: WireSpell,
        point: WirePoint,
    },
    /// The attack input at a target (protocol 42, ADR 0125): the server
    /// resolves the sender's class's `attack` (its weapon engages the
    /// target, or its basic spell is cast at it).
    Attack {
        target: u8,
    },
}
impl WireAction {
    /// Whether this action names a point exactly when its spell is a
    /// ground spell (ADR 0101).
    pub fn is_valid(self) -> bool {
        match self {
            Self::None | Self::CancelCast | Self::Attack { .. } => true,
            Self::Cast { spell, .. } => !SpellId::from(spell).targets_ground(),
            Self::CastAt { spell, .. } => SpellId::from(spell).targets_ground(),
        }
    }
}

/// One input message. Several may arrive between ticks; the server merges
/// them into the sender's slot with [`InputFrame::merge_into`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputFrame {
    /// Increases by one per message; repeats and regressions are dropped.
    pub seq: u32,
    /// Planar axes, each in ±1000; the rules reject anything else.
    pub movement: [i16; 2],
    /// Binary angle, as `Combatant::facing`.
    pub facing: u16,
    pub jump: bool,
    /// Spell cast or explicit cast cancellation for this tick.
    pub action: WireAction,
    /// Authoritative server tick of the remote fighters rendered on the client
    /// when this intent was generated (`0` = unspecified / present tick only).
    /// Never trusted directly: the server clamps it monotonically to at most
    /// `MAX_LAG_COMP_TICKS` behind the current tick and validates only against
    /// server-recorded target positions.
    pub view_tick: u64,
    /// The player's cast buffer in ticks for this frame's `Cast` (`0` = off;
    /// the rules cap it at `max_cast_buffer_ticks()`).
    pub cast_buffer: u8,
    /// The unit the player has selected, if any (protocol 49): its auto
    /// attack follows it, and ends without one (ADR 0099 amended 2026-12-18).
    pub target: Option<u8>,
    /// Cancel the sender's own buffs of this spell (protocol 50, ADR
    /// 0146): a right-click on one of its buffs. The rules end only what
    /// its bearer may cancel.
    pub cancel_aura: Option<WireSpell>,
}
impl InputFrame {
    /// Convenience action for the default Pulse attack against `target`.
    pub fn pulse(target: u8) -> WireAction {
        WireAction::Cast {
            spell: WireSpell::named("pulse"),
            target: Some(target),
        }
    }

    /// Folds this frame into the slot for the next tick: the latest movement,
    /// facing, selection and non-empty combat action win, and a jump from any
    /// frame is kept, so a one-shot press is never lost between ticks and the
    /// rules still see at most one command of each kind.
    pub fn merge_into(&self, slot: &mut ActorInput) {
        slot.movement = Some(Axes {
            x: self.movement[0],
            z: self.movement[1],
        });
        slot.facing = Some(self.facing);
        slot.jump |= self.jump;
        slot.selected = Some(self.target.map(usize::from));
        // The latest cancel wins, and a frame without one keeps an earlier
        // frame's (a press is never lost between ticks).
        if let Some(spell) = self.cancel_aura {
            slot.cancel_aura = Some(spell.into());
        }
        match self.action {
            WireAction::None => {}
            WireAction::Cast { spell, target } => {
                slot.action = Some(CastAction::Cast {
                    spell: spell.into(),
                    target: target.map(usize::from),
                });
                slot.cast_buffer_ticks = self.cast_buffer.min(max_cast_buffer_ticks());
            }
            WireAction::CastAt { spell, point } => {
                slot.action = Some(CastAction::CastAt {
                    spell: spell.into(),
                    point: point.into(),
                });
                slot.cast_buffer_ticks = self.cast_buffer.min(max_cast_buffer_ticks());
            }
            WireAction::CancelCast => {
                slot.action = Some(CastAction::Cancel);
            }
            // A caster's attack casts its basic spell, so the buffer
            // applies to it as to any cast.
            WireAction::Attack { target } => {
                slot.action = Some(CastAction::Attack {
                    target: usize::from(target),
                });
                slot.cast_buffer_ticks = self.cast_buffer.min(max_cast_buffer_ticks());
            }
        }
    }
}

/// Shortest handle name.
pub const MIN_HANDLE_NAME: usize = 3;
/// Longest handle name, in ASCII characters.
pub const MAX_HANDLE_NAME: usize = 16;
/// Handle numbers run `1..=MAX_HANDLE_NUMBER`, shown with four digits.
pub const MAX_HANDLE_NUMBER: u16 = 9999;

/// A player's `Name#1234` handle (social-identity step 3): a name the player
/// chose (ASCII letters and digits, starting with a letter) and a number the
/// front door assigned so the pair is unique. Fixed size so tickets stay
/// `Copy`; always set by the server, never by a client.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Handle {
    /// The name's bytes, then zeros.
    name: [u8; MAX_HANDLE_NAME],
    pub number: u16,
}

impl Handle {
    /// `None` unless `name` is 3–16 ASCII letters and digits starting with a
    /// letter, and `number` is `1..=9999`.
    pub fn new(name: &str, number: u16) -> Option<Self> {
        let bytes = name.as_bytes();
        if !(MIN_HANDLE_NAME..=MAX_HANDLE_NAME).contains(&bytes.len()) {
            return None;
        }
        let mut stored = [0; MAX_HANDLE_NAME];
        stored[..bytes.len()].copy_from_slice(bytes);
        let handle = Self {
            name: stored,
            number,
        };
        handle.is_valid().then_some(handle)
    }

    pub fn name(&self) -> &str {
        let len = self
            .name
            .iter()
            .position(|b| *b == 0)
            .unwrap_or(MAX_HANDLE_NAME);
        std::str::from_utf8(&self.name[..len]).unwrap_or("")
    }

    /// Whether a decoded handle keeps the rules: a valid name, zero padding
    /// only after it, and a number in range.
    pub fn is_valid(&self) -> bool {
        let len = self
            .name
            .iter()
            .position(|b| *b == 0)
            .unwrap_or(MAX_HANDLE_NAME);
        (MIN_HANDLE_NAME..=MAX_HANDLE_NAME).contains(&len)
            && self.name[0].is_ascii_alphabetic()
            && self.name[..len].iter().all(u8::is_ascii_alphanumeric)
            && self.name[len..].iter().all(|b| *b == 0)
            && (1..=MAX_HANDLE_NUMBER).contains(&self.number)
    }
}

impl std::fmt::Display for Handle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}#{:04}", self.name(), self.number)
    }
}

impl std::fmt::Debug for Handle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

/// A player's display name (ADR 0151): the name the game world shows for
/// them instead of their `Name#1234` handle. The same characters and length
/// as a handle's name (3–16 ASCII letters and digits starting with a
/// letter), so it can never read as a handle (no `#`) or as a title (no
/// spaces), but it need not be unique. Always set by the front door, never
/// by a client; fixed size, like [`Handle`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DisplayName {
    /// The name's bytes, then zeros.
    name: [u8; MAX_HANDLE_NAME],
}

impl DisplayName {
    /// `None` unless `name` keeps a handle name's rules.
    pub fn new(name: &str) -> Option<Self> {
        Handle::new(name, 1).map(|handle| Self { name: handle.name })
    }

    pub fn as_str(&self) -> &str {
        let len = self
            .name
            .iter()
            .position(|b| *b == 0)
            .unwrap_or(MAX_HANDLE_NAME);
        std::str::from_utf8(&self.name[..len]).unwrap_or("")
    }

    /// Whether a decoded name keeps the rules (as [`Handle::is_valid`]).
    pub fn is_valid(&self) -> bool {
        Handle {
            name: self.name,
            number: 1,
        }
        .is_valid()
    }
}

impl From<Handle> for DisplayName {
    /// A handle's name part: every account's display name until it picks
    /// another, and every guest's (`Guest`).
    fn from(handle: Handle) -> Self {
        Self { name: handle.name }
    }
}

impl std::fmt::Display for DisplayName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::fmt::Debug for DisplayName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

/// Longest cosmetic item id on the wire (a title or a weapon glow,
/// `economy/catalogue.json`).
pub const MAX_ITEM_ID: usize = 32;
/// Most weapons a player wears a glow on: both hands of every class.
pub const MAX_WORN_GLOWS: usize = 2 * Class::ALL.len();

/// Whether `id` may be a cosmetic item's id on the wire: 1 to
/// [`MAX_ITEM_ID`] lowercase ASCII letters, digits and `-`, starting with
/// a letter. Ids only: what an id looks like is the client's data, and an
/// id it does not know shows nothing.
pub fn is_item_id(id: &str) -> bool {
    (1..=MAX_ITEM_ID).contains(&id.len())
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A weapon glow (ADR 0150, "Infusion" in game) a player wears on one
/// hand of one class's weapons.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WornGlow {
    pub class: WireClass,
    /// The off hand; else the main hand.
    pub off: bool,
    /// The glow's item id.
    pub glow: String,
}

/// What other players see of a player beyond their look (ADR 0151, ADR
/// 0150 amended): the display name, the equipped title and the weapon
/// glows worn, as ids. Set by the front door from the account's own
/// records and signed into the ticket, never a client's claim. Cosmetic
/// only: nothing here reaches the rules.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cosmetics {
    /// `None` for a seat joined by a link that names nobody.
    pub name: Option<DisplayName>,
    /// The equipped title's item id.
    pub title: Option<String>,
    /// At most one glow per class and hand, at most [`MAX_WORN_GLOWS`].
    pub glows: Vec<WornGlow>,
}

impl Cosmetics {
    /// Whether decoded cosmetics keep the limits: a valid name, item ids,
    /// and at most one glow per class and hand.
    pub fn is_valid(&self) -> bool {
        self.name.as_ref().is_none_or(DisplayName::is_valid)
            && self.title.as_deref().is_none_or(is_item_id)
            && self.glows.len() <= MAX_WORN_GLOWS
            && self.glows.iter().enumerate().all(|(i, worn)| {
                is_item_id(&worn.glow)
                    && !self.glows[..i]
                        .iter()
                        .any(|before| before.class == worn.class && before.off == worn.off)
            })
    }

    /// The same, wearing only the glows of `class`'s weapons (a match seat
    /// plays one class: the others' glows would never show).
    pub fn for_class(&self, class: Class) -> Self {
        Self {
            name: self.name,
            title: self.title.clone(),
            glows: self
                .glows
                .iter()
                .filter(|worn| worn.class.0 == class)
                .cloned()
                .collect(),
        }
    }
}

/// Marks shown next to a seat's handle, set by the front door from deploy
/// configuration and signed into the ticket (social-identity step 5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Tags {
    /// The account holds the admin role.
    pub admin: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome(Welcome),
    Snapshot(Snapshot),
    Pong {
        nonce: u32,
    },
    /// Sent once before the server closes the connection.
    /// Must stay variant 3; browser runtime recognizes `[3, code]`.
    Error(ErrorCode),
    /// Per-seat locked character looks in server actor order (`2..=MAX_FIGHTERS`, even).
    Appearances(Vec<Option<WireAppearance>>),
    /// Per-seat `Name#1234` handles from the seats' tickets, in server actor
    /// order (`2..=MAX_FIGHTERS`, even); `None` for a seat not joined yet or
    /// joined by a link that names nobody.
    Handles(Vec<Option<Handle>>),
    /// Per-seat tags in server actor order (`2..=MAX_FIGHTERS`, even), sent
    /// with `Handles` whenever any seat has one.
    Tags(Vec<Tags>),
    /// Hub worlds: who holds fighter id `member.id` (ADR 0057). Sent for
    /// everyone present when a connection is welcomed and for each arrival,
    /// before the snapshot that first shows them. Matches use `Handles`,
    /// `Tags` and `Appearances` instead. Boxed so every other message stays
    /// small; the wire bytes are the same.
    Member(Box<Member>),
    /// Hub worlds: fighter id `id` has left; its slot may hold someone else
    /// (with a new id) from the next snapshot on.
    MemberLeft {
        id: u32,
    },
    /// Hub worlds: the next snapshot as a delta (`delta::SnapshotDelta`,
    /// encoded) against the snapshot of tick `base` this connection was
    /// sent last. A client without that snapshot ignores it until the next
    /// full one (sent at least once a second).
    WorldDelta(Box<WorldDelta>),
    /// Matches: every seat has joined, and the round starts in `ticks`
    /// server ticks (`1..=MAX_COUNTDOWN_TICKS`); until then the match is
    /// still waiting (snapshots at tick 0, inputs never act). Sent to
    /// everyone when the countdown starts, and to each connection that
    /// attaches during it, with the ticks left (ADR 0061).
    Countdown {
        ticks: u16,
    },
    /// To a seated player alone, right after `Welcome` and only when there
    /// are any: the free casts (ADR 0114: `free_at_aura`, Shade Pact's
    /// Shadeslip) its fighter has spent on auras that may still run, as of
    /// `Welcome.tick`. Nothing else tells a page that was away: the ledger
    /// is not in snapshots, and without this a spent one would look ready.
    FreeCastsSpent(Vec<SpentFreeCast>),
    /// Matches: per-seat cosmetics (display name, title, weapon glows; ADR
    /// 0151) from the seats' tickets, in server actor order
    /// (`2..=MAX_FIGHTERS`, even), sent with `Handles` whenever any seat
    /// has any (protocol 51). Each seat wears only its class's glows. Hub
    /// worlds carry the same in each `Member`.
    Cosmetics(Vec<Cosmetics>),
    /// Matches: which seats have loaded the map, in server actor order
    /// (`2..=MAX_FIGHTERS`, even), while the match waits for them (protocol
    /// 59, ADR 0201). It starts when every seat has joined and loaded, or
    /// `ticks` server ticks from now if every seat has joined by then (`0`:
    /// as soon as they have; at most `MAX_COUNTDOWN_TICKS`). Sent to
    /// everyone when the list changes and to each connection that attaches.
    Loading {
        loaded: Vec<bool>,
        ticks: u16,
    },
}

/// One free cast a player spent ([`ServerMessage::FreeCastsSpent`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpentFreeCast {
    pub spell: WireSpell,
    /// The unit it was cast at, a server index into the snapshot's fighters.
    pub target: u8,
    /// Ticks until the rules forget it: no free cast of `spell` at
    /// `target` while its aura there has no more than these left.
    pub ticks: u32,
}
impl SpentFreeCast {
    fn is_valid(self) -> bool {
        usize::from(self.target) < MAX_WORLD_FIGHTERS
            && (1..=arena_sim::data::ticks(arena_sim::data::MAX_TIME_MS)).contains(&self.ticks)
            && SpellId::from(self.spell).spell().free_at_aura.is_some()
    }
}

/// A hub world snapshot as a delta (`ServerMessage::WorldDelta`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldDelta {
    /// The tick of the snapshot this applies to.
    pub base: u64,
    /// `delta::SnapshotDelta::encode` of the next snapshot against it.
    pub body: Vec<u8>,
}
impl WorldDelta {
    /// The snapshot this delta makes of `base` (which must be the snapshot
    /// of tick `self.base`): checked as strictly as a full one.
    pub fn apply(&self, base: &Snapshot) -> Result<Snapshot, DecodeError> {
        if base.tick != self.base || base.roster.is_none() {
            return Err(DecodeError::Malformed);
        }
        let next = delta::SnapshotDelta::apply(base, &self.body)?;
        if next.roster.is_none() {
            return Err(DecodeError::Malformed);
        }
        Ok(next)
    }
}

/// Who holds a hub world's fighter id: their handle, tags and look, all set
/// by the world server from their ticket and `Hello`. Training enemies have
/// no member entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// `Slot::id` of the fighter (never `0`).
    pub id: u32,
    pub handle: Option<Handle>,
    pub tags: Tags,
    pub appearance: Option<WireAppearance>,
    /// Display name, title and weapon glows (protocol 51, ADR 0151): every
    /// class's glows, as a hub player may change class.
    pub cosmetics: Cosmetics,
}
impl Member {
    pub fn is_valid(&self) -> bool {
        self.id != 0
            && self.handle.as_ref().is_none_or(Handle::is_valid)
            && self.cosmetics.is_valid()
            && self
                .appearance
                .as_ref()
                .is_none_or(WireAppearance::is_valid)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Welcome {
    pub protocol: u16,
    /// The seat this connection controls, derived from its ticket (`0` for spectators).
    pub actor: u8,
    pub team_size: u8,
    pub tick: u64,
    pub tick_rate: u8,
    /// Total ticks in the round before a time-limit draw (`1..=MAX_ROUND_TICKS`).
    pub round_ticks: u64,
    /// The round's preparation phase (ADR 0119, protocol 40): the match's
    /// first `preparation_ticks` ticks (`0..=MAX_PREPARATION_TICKS`), behind
    /// closed gates and with friendly spells only, before the round clock
    /// runs. `0` for none, and always for a hub world. Every snapshot's
    /// `tick` tells where the phase stands.
    pub preparation_ticks: u64,
    pub rules: u32,
    /// The combat data version the server plays by
    /// (`CombatData::version`, ADR 0092). Spell indices and every number
    /// come from that data (ADR 0093), so a client whose embedded data
    /// differs refuses the match as a version mismatch.
    pub data: u64,
    /// Digest of the match layout.
    pub map: u64,
    /// `true` for a watch-only spectator connection with no seat.
    pub spectator: bool,
    /// `true` for a hub world (ADR 0057): `actor` is this player's slot,
    /// `team_size` is `0`, there is no round clock (`round_ticks` is
    /// `MAX_ROUND_TICKS` and never runs out), and every snapshot carries a
    /// `roster`. Never with `spectator`.
    pub hub: bool,
}
/// The version of the combat data this build embeds, as [`Welcome::data`]
/// carries it.
pub fn data_version() -> u64 {
    arena_sim::data::CombatData::embedded().version()
}

impl Welcome {
    /// The seat this connection controls, or `None` when spectating.
    pub fn seat(&self) -> Option<usize> {
        (!self.spectator).then_some(usize::from(self.actor))
    }
}

/// Authoritative per-seat combat totals delivered in a finished match's final
/// [`Snapshot`] (in server actor order). Not part of `Arena::state_hash()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FighterScore {
    pub damage_done: u32,
    pub damage_taken: u32,
    pub healing_done: u32,
    pub healing_received: u32,
    pub killing_blows: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// The tick this state follows (`Arena::tick()` after advancing).
    pub tick: u64,
    /// The last input `seq` applied for the recipient.
    pub ack: u32,
    /// The recipient's inputs still queued after this tick. Clients pace
    /// their sending to keep it near one (`prediction::Pacer`).
    pub queued: u8,
    /// [`shared_hash`] of this state (ADR 0109; `Arena::state_hash()`
    /// before protocol 31): the same for every recipient of a tick.
    pub hash: u64,
    pub result: Option<WireResult>,
    /// Every fighter in actor order, with enough state to rebuild the
    /// arena for prediction and to check `hash`. Only the recipient's own
    /// fighter carries its kit's cooldowns and buffered cast; every other
    /// is [`FighterState::conceal`]ed (ADR 0109, protocol 31).
    pub fighters: Vec<FighterState>,
    /// Authoritative end-of-match per-seat totals in server actor order.
    /// Always `None` while the match is running; populated on the final
    /// snapshot (`result.is_some()`). Not part of `hash`.
    pub scoreboard: Option<Vec<FighterScore>>,
    /// A hub world's slots, one per fighter (ADR 0057); `None` for a match.
    /// Part of `hash`.
    pub roster: Option<WireRoster>,
    pub events: Vec<TickEvent>,
}

/// Who holds a hub world slot. `Summon` and `HealingDummy` since protocol
/// 45 (ADR 0110 and ADR 0075 amended, 2026-12-15); `TankDummy` since 52.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireOccupant {
    Vacant,
    Player,
    TrainingEnemy,
    Summon,
    HealingDummy,
    TankDummy,
}
impl From<Occupant> for WireOccupant {
    fn from(occupant: Occupant) -> Self {
        match occupant {
            Occupant::Vacant => Self::Vacant,
            Occupant::Player => Self::Player,
            Occupant::TrainingEnemy => Self::TrainingEnemy,
            Occupant::Summon => Self::Summon,
            Occupant::HealingDummy => Self::HealingDummy,
            Occupant::TankDummy => Self::TankDummy,
        }
    }
}
impl From<WireOccupant> for Occupant {
    fn from(occupant: WireOccupant) -> Self {
        match occupant {
            WireOccupant::Vacant => Self::Vacant,
            WireOccupant::Player => Self::Player,
            WireOccupant::TrainingEnemy => Self::TrainingEnemy,
            WireOccupant::Summon => Self::Summon,
            WireOccupant::HealingDummy => Self::HealingDummy,
            WireOccupant::TankDummy => Self::TankDummy,
        }
    }
}

/// A hub world slot on the wire ([`Slot`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireSlot {
    pub occupant: WireOccupant,
    pub id: u32,
    pub home: [i32; 2],
    pub home_facing: u16,
    pub respawn_at: Option<u64>,
}
impl From<Slot> for WireSlot {
    fn from(slot: Slot) -> Self {
        Self {
            occupant: slot.occupant.into(),
            id: slot.id,
            home: [slot.home.x, slot.home.z],
            home_facing: slot.home_facing,
            respawn_at: slot.respawn_at,
        }
    }
}
impl From<WireSlot> for Slot {
    fn from(slot: WireSlot) -> Self {
        Self {
            occupant: slot.occupant.into(),
            id: slot.id,
            home: Position {
                x: slot.home[0],
                z: slot.home[1],
            },
            home_facing: slot.home_facing,
            respawn_at: slot.respawn_at,
        }
    }
}

/// A hub world's roster: its slots in actor order and the next fighter id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireRoster {
    pub slots: Vec<WireSlot>,
    pub next_id: u32,
}
impl WireRoster {
    /// The roster of `arena`, or `None` for a match.
    pub fn of(arena: &Arena) -> Option<Self> {
        (arena.rules() == Rules::Hub).then(|| Self {
            slots: arena.slots().iter().map(|&slot| slot.into()).collect(),
            next_id: arena.next_id(),
        })
    }

    pub fn slots(&self) -> Vec<Slot> {
        self.slots.iter().map(|&slot| slot.into()).collect()
    }
}

impl Snapshot {
    /// The arena's current state, every fighter in full, carrying `events`
    /// already filtered with [`WireEvent::for_recipient`]. `connected[i]`
    /// says whether actor `i`'s player is attached; missing entries are
    /// disconnected. A server sends a recipient its [`Self::view`]
    /// (ADR 0109): decoding refuses a snapshot with more than one fighter
    /// in full.
    pub fn capture(arena: &Arena, ack: u32, events: Vec<TickEvent>, connected: &[bool]) -> Self {
        Self {
            tick: arena.tick(),
            ack,
            queued: 0,
            hash: shared_state_hash(arena),
            result: arena.result().map(WireResult::from),
            fighters: arena
                .fighters()
                .iter()
                .enumerate()
                .map(|(index, fighter)| {
                    FighterState::new(fighter, connected.get(index).copied().unwrap_or(false))
                })
                .collect(),
            scoreboard: None,
            roster: WireRoster::of(arena),
            events,
        }
    }

    /// This snapshot as `viewer`'s player is sent it (ADR 0109): every
    /// other fighter [`FighterState::conceal`]ed. `None` (a spectator)
    /// conceals every fighter. The hash is already the same for everyone.
    ///
    /// A player is sent every stealthed enemy beyond its detection radius
    /// in hidden form ([`FighterState::hide`], ADR 0112), its bits cleared
    /// from every area, and none of the events that tell where it is or
    /// what it does ([`WireEvent::reveals`]); teammates and spectators see
    /// every unit.
    pub fn view(mut self, viewer: Option<usize>) -> Self {
        let hidden = viewer.map_or(0, |viewer| self.hidden_from(viewer));
        if hidden != 0 {
            self.events.retain(|item| !item.event.reveals(hidden));
        }
        for (index, fighter) in self.fighters.iter_mut().enumerate() {
            if Some(index) != viewer {
                fighter.conceal();
            }
            if index < 64 && hidden & (1 << index) != 0 {
                fighter.hide();
            }
        }
        if hidden != 0 {
            for fighter in &mut self.fighters {
                for area in &mut fighter.areas.0 {
                    area.holders &= !hidden;
                    area.entered &= !hidden;
                }
                // A link a hidden unit cast tells where its tether runs
                // (ADR 0113).
                drop_links_of(&mut fighter.auras.0, hidden);
            }
        }
        self
    }

    /// The fighters hidden from `viewer` (ADR 0112), as a bitset by actor:
    /// its enemies, stealthed, beyond their detection radius from where
    /// `viewer` stands (teams as the rules read them).
    pub fn hidden_from(&self, viewer: usize) -> u64 {
        let Some(observer) = self.fighters.get(viewer) else {
            return 0;
        };
        let from = Position {
            x: observer.x,
            z: observer.z,
        };
        let slots = self
            .roster
            .as_ref()
            .map(WireRoster::slots)
            .unwrap_or_default();
        let mut hidden = 0u64;
        for (index, fighter) in self.fighters.iter().enumerate().take(64) {
            if arena_sim::arena::enemies(&slots, viewer, index)
                && (fighter.hidden
                    || arena_sim::stealth::hidden_at(
                        from,
                        Position {
                            x: fighter.x,
                            z: fighter.z,
                        },
                        &fighter.auras.0,
                    ))
            {
                hidden |= 1 << index;
            }
        }
        hidden
    }

    /// The fighters this snapshot carries hidden (ADR 0112), as a bitset
    /// by actor.
    pub fn sent_hidden(&self) -> u64 {
        self.fighters
            .iter()
            .enumerate()
            .take(64)
            .filter(|(_, fighter)| fighter.hidden)
            .fold(0u64, |bits, (index, _)| bits | 1 << index)
    }

    /// [`shared_hash`] of what this snapshot shows: what its `hash` must
    /// be, whoever received it (a fighter sent hidden counts as
    /// stealthed).
    pub fn shared_hash(&self) -> u64 {
        let fighters: Vec<Combatant> = self.fighters.iter().map(FighterState::combatant).collect();
        let hidden = self.sent_hidden();
        shared_hash_hiding(
            self.tick,
            &fighters,
            hidden,
            self.result.map(RoundResult::from),
            self.roster.as_ref(),
        )
    }

    /// Rebuilds the hub world this snapshot shows (`None` for a match or an
    /// inconsistent roster), as a client predicting in a hub does.
    pub fn hub_arena(&self) -> Option<Arena> {
        let roster = self.roster.as_ref()?;
        Arena::restore_hub(
            self.tick,
            roster.slots(),
            self.fighters.iter().map(FighterState::combatant).collect(),
            roster.next_id,
        )
    }

    /// Attaches authoritative per-seat end-of-match totals to this snapshot.
    pub fn with_scoreboard(mut self, scoreboard: Vec<FighterScore>) -> Self {
        self.scoreboard = Some(scoreboard);
        self
    }
}

/// Wire representation of a cast waiting for the GCD or a cast to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireBufferedCast {
    pub spell: WireSpell,
    pub target: Option<u8>,
    /// A ground spell's point (protocol 23, ADR 0101).
    pub point: Option<WirePoint>,
}
impl From<BufferedCast> for WireBufferedCast {
    fn from(cast: BufferedCast) -> Self {
        Self {
            spell: cast.spell.into(),
            target: cast.target.map(|t| t as u8),
            point: cast.point.map(WirePoint::from),
        }
    }
}
impl From<WireBufferedCast> for BufferedCast {
    fn from(cast: WireBufferedCast) -> Self {
        Self {
            spell: cast.spell.into(),
            target: cast.target.map(usize::from),
            point: cast.point.map(Position::from),
        }
    }
}

/// Wire representation of an in-progress timed cast.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireCast {
    pub spell: WireSpell,
    pub target: Option<u8>,
    /// A ground spell's point (protocol 23, ADR 0101).
    pub point: Option<WirePoint>,
    pub remaining_ticks: u32,
    pub total_ticks: u32,
}
impl From<ActiveCastState> for WireCast {
    fn from(cast: ActiveCastState) -> Self {
        Self {
            spell: cast.spell.into(),
            target: cast.target.map(|t| t as u8),
            point: cast.point.map(WirePoint::from),
            remaining_ticks: cast.remaining_ticks,
            total_ticks: cast.total_ticks,
        }
    }
}
impl From<WireCast> for ActiveCastState {
    fn from(cast: WireCast) -> Self {
        Self {
            spell: cast.spell.into(),
            target: cast.target.map(usize::from),
            point: cast.point.map(Position::from),
            remaining_ticks: cast.remaining_ticks,
            total_ticks: cast.total_ticks,
        }
    }
}

/// A fighter's class on the wire (ADR 0095): its [`Class::index`], one byte.
/// Decoding refuses an index past the last class; whether the class may be
/// seated is checked with the rest of the fighter by [`Combatant::is_valid`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireClass(pub Class);

impl Default for WireClass {
    fn default() -> Self {
        Self(Class::DEFAULT)
    }
}

impl Serialize for WireClass {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.0.index())
    }
}

impl<'de> Deserialize<'de> for WireClass {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let index = u8::deserialize(deserializer)?;
        Class::from_index(index).map(WireClass).ok_or_else(|| {
            serde::de::Error::invalid_value(
                serde::de::Unexpected::Unsigned(u64::from(index)),
                &"a class index",
            )
        })
    }
}

/// A build on the wire (ADR 0168): cast speed, critical strike, defense
/// and Ruin (protocol 56) points, one byte each. Decoding refuses one over the budget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireStats(pub StatPoints);

impl Serialize for WireStats {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (self.0.cast_speed, self.0.crit, self.0.defense, self.0.ruin).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for WireStats {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (cast_speed, crit, defense, ruin) = <(u8, u8, u8, u8)>::deserialize(deserializer)?;
        let stats = StatPoints {
            cast_speed,
            crit,
            defense,
            ruin,
        };
        if !stats.is_valid() {
            return Err(serde::de::Error::custom("stat points over the budget"));
        }
        Ok(Self(stats))
    }
}

/// A fighter's resources on the wire (ADR 0094): a sequence of at most
/// [`MAX_RESOURCES`] varint values, one per resource of the fighter's class in
/// the class file's order. Decoding refuses longer lists; whether the count
/// and each value fit the class is checked with the rest of the fighter by
/// [`Combatant::is_valid`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireResources(pub Resources);

impl Serialize for WireResources {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.as_slice())
    }
}

impl<'de> Deserialize<'de> for WireResources {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireResources;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "at most {MAX_RESOURCES} resource values")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut values = [0u32; MAX_RESOURCES];
                let mut len = 0;
                while let Some(value) = seq.next_element::<u32>()? {
                    if len == MAX_RESOURCES {
                        return Err(serde::de::Error::invalid_length(len + 1, &self));
                    }
                    values[len] = value;
                    len += 1;
                }
                Resources::from_slice(&values[..len])
                    .map(WireResources)
                    .ok_or_else(|| serde::de::Error::invalid_length(len, &self))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

/// A fighter's auras on the wire (ADR 0064): a sequence of at most
/// [`MAX_AURAS`] `(spell, effect, caster, remaining_ticks, amount)`, in the
/// order the rules hold them (`amount`: what a shield still holds, ADR
/// 0103; 0 for other auras). Decoding refuses longer lists; what each aura may be is
/// checked with the rest of the fighter by [`Combatant::is_valid`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireAuras(pub Auras);

#[derive(Serialize, Deserialize)]
struct WireAura {
    spell: WireSpell,
    effect: u8,
    caster: u8,
    remaining_ticks: u32,
    amount: u32,
}

impl Serialize for WireAuras {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for aura in self.0.iter() {
            seq.serialize_element(&WireAura {
                spell: aura.spell.into(),
                effect: aura.effect,
                caster: aura.caster as u8,
                remaining_ticks: aura.remaining_ticks,
                amount: aura.amount,
            })?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for WireAuras {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireAuras;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "at most {MAX_AURAS} auras")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut list = [Aura {
                    spell: SpellId::named("pulse"),
                    effect: 0,
                    caster: 0,
                    remaining_ticks: 0,
                    amount: 0,
                }; MAX_AURAS];
                let mut len = 0;
                while let Some(aura) = seq.next_element::<WireAura>()? {
                    if len == MAX_AURAS {
                        return Err(serde::de::Error::invalid_length(len + 1, &self));
                    }
                    list[len] = Aura {
                        spell: aura.spell.into(),
                        effect: aura.effect,
                        caster: usize::from(aura.caster),
                        remaining_ticks: aura.remaining_ticks,
                        amount: aura.amount,
                    };
                    len += 1;
                }
                Auras::from_list(&list[..len])
                    .map(WireAuras)
                    .ok_or_else(|| serde::de::Error::invalid_length(len, &self))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

/// A fighter's telegraphs and zones on the wire (ADR 0102): a sequence of
/// at most [`MAX_FIGHTER_AREAS`] `(spell, x, z, aim, stage, remaining_ticks,
/// holders, entered, anchor)`, in the order the rules hold them; `anchor`
/// is the unit the area follows (ADR 0111, protocol 33). Decoding refuses
/// longer lists and unknown stages; what each area may be is checked with
/// the rest of the fighter by [`Combatant::is_valid`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WireAreas(pub Vec<GroundArea>);

#[derive(Serialize, Deserialize)]
struct WireArea {
    spell: WireSpell,
    x: i32,
    z: i32,
    aim: u16,
    /// 0 a telegraph, 1 a zone.
    stage: u8,
    remaining_ticks: u32,
    holders: u64,
    entered: u64,
    anchor: Option<u8>,
}

impl Serialize for WireAreas {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for area in &self.0 {
            seq.serialize_element(&WireArea {
                spell: area.spell.into(),
                x: area.centre.x,
                z: area.centre.z,
                aim: area.aim,
                stage: match area.stage {
                    Stage::Telegraph => 0,
                    Stage::Zone => 1,
                },
                remaining_ticks: area.remaining_ticks,
                holders: area.holders,
                entered: area.entered,
                anchor: area
                    .anchor
                    .map(|anchor| u8::try_from(anchor).unwrap_or(u8::MAX)),
            })?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for WireAreas {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireAreas;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "at most {MAX_FIGHTER_AREAS} areas")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut list = Vec::new();
                while let Some(area) = seq.next_element::<WireArea>()? {
                    if list.len() == MAX_FIGHTER_AREAS {
                        return Err(serde::de::Error::invalid_length(list.len() + 1, &self));
                    }
                    let stage = match area.stage {
                        0 => Stage::Telegraph,
                        1 => Stage::Zone,
                        other => {
                            return Err(serde::de::Error::invalid_value(
                                serde::de::Unexpected::Unsigned(u64::from(other)),
                                &"a stage (0 or 1)",
                            ));
                        }
                    };
                    list.push(GroundArea {
                        spell: area.spell.into(),
                        centre: Position {
                            x: area.x,
                            z: area.z,
                        },
                        aim: area.aim,
                        stage,
                        remaining_ticks: area.remaining_ticks,
                        holders: area.holders,
                        entered: area.entered,
                        anchor: area.anchor.map(usize::from),
                    });
                }
                Ok(WireAreas(list))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

/// A fighter's ground anchors on the wire (ADR 0117, protocol 38): a
/// sequence of at most [`MAX_FIGHTER_ANCHORS`] `(kind, x, z,
/// remaining_ticks, flare)`, oldest first, `flare` the `(spell,
/// remaining_ticks)` of a flaring anchor. Decoding refuses longer lists;
/// what each anchor may be is checked with the rest of the fighter by
/// [`Combatant::is_valid`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WireAnchors(pub Vec<Anchor>);

#[derive(Serialize, Deserialize)]
struct WireAnchor {
    kind: u8,
    x: i32,
    z: i32,
    remaining_ticks: u32,
    flare: Option<(WireSpell, u32)>,
}

impl Serialize for WireAnchors {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for anchor in &self.0 {
            seq.serialize_element(&WireAnchor {
                kind: anchor.kind.0,
                x: anchor.centre.x,
                z: anchor.centre.z,
                remaining_ticks: anchor.remaining_ticks,
                flare: anchor
                    .flare
                    .map(|flare| (flare.spell.into(), flare.remaining_ticks)),
            })?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for WireAnchors {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireAnchors;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "at most {MAX_FIGHTER_ANCHORS} anchors")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut list = Vec::new();
                while let Some(anchor) = seq.next_element::<WireAnchor>()? {
                    if list.len() == MAX_FIGHTER_ANCHORS {
                        return Err(serde::de::Error::invalid_length(list.len() + 1, &self));
                    }
                    list.push(Anchor {
                        kind: AnchorKind(anchor.kind),
                        centre: Position {
                            x: anchor.x,
                            z: anchor.z,
                        },
                        remaining_ticks: anchor.remaining_ticks,
                        flare: anchor.flare.map(|(spell, remaining_ticks)| Flare {
                            spell: spell.into(),
                            remaining_ticks,
                        }),
                    });
                }
                Ok(WireAnchors(list))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

/// The enemy a fighter's weapon is engaged with (ADR 0099): its actor and
/// whether the fighter chose it by casting at it. The roster checks it
/// (an enemy, a fighter with a weapon, none in a hub world).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireEngaged {
    pub actor: u8,
    pub chosen: bool,
}

impl WireEngaged {
    fn of(engaged: Engaged) -> Self {
        Self {
            actor: u8::try_from(engaged.actor).unwrap_or(u8::MAX),
            chosen: engaged.chosen,
        }
    }
    fn engaged(self) -> Engaged {
        Engaged {
            actor: usize::from(self.actor),
            chosen: self.chosen,
        }
    }
}

/// A summon's own state (ADR 0110, protocol 32): its kind, owner, the
/// ticks it rose and dissolves, its order and how long it lasts, the
/// order's swing haste and its owner's focus. [`Combatant::is_valid`] and
/// the roster check it against the rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireUnit {
    pub kind: u16,
    pub owner: u8,
    pub born: u64,
    pub expires: u64,
    pub order: WireOrder,
    pub order_until: u64,
    pub swing_percent: u16,
    pub focus: Option<u8>,
}

/// A summon's order (ADR 0110); `Hold` stands on its target without
/// swinging (ADR 0111, protocol 33).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireOrder {
    Free,
    Attack(u8),
    Guard(u8),
    Hold(u8),
}

impl WireUnit {
    fn of(unit: arena_sim::summons::Unit) -> Self {
        use arena_sim::summons::Order;
        let actor = |index: usize| u8::try_from(index).unwrap_or(u8::MAX);
        Self {
            kind: unit.kind.0,
            owner: actor(unit.owner),
            born: unit.born,
            expires: unit.expires,
            order: match unit.order {
                Order::Free => WireOrder::Free,
                Order::Attack { target } => WireOrder::Attack(actor(target)),
                Order::Guard { ally } => WireOrder::Guard(actor(ally)),
                Order::Hold { target } => WireOrder::Hold(actor(target)),
            },
            order_until: unit.order_until,
            swing_percent: u16::try_from(unit.swing_percent).unwrap_or(u16::MAX),
            focus: unit.focus.map(actor),
        }
    }
    fn unit(self) -> arena_sim::summons::Unit {
        use arena_sim::summons::Order;
        arena_sim::summons::Unit {
            kind: arena_sim::spells::SummonId(self.kind),
            owner: usize::from(self.owner),
            born: self.born,
            expires: self.expires,
            order: match self.order {
                WireOrder::Free => Order::Free,
                WireOrder::Attack(target) => Order::Attack {
                    target: usize::from(target),
                },
                WireOrder::Guard(ally) => Order::Guard {
                    ally: usize::from(ally),
                },
                WireOrder::Hold(target) => Order::Hold {
                    target: usize::from(target),
                },
            },
            order_until: self.order_until,
            swing_percent: u32::from(self.swing_percent),
            focus: self.focus.map(usize::from),
        }
    }
}

/// A timed move in progress (ADR 0106, protocol 28): its kind and spell,
/// where it goes (a point, or a charge's unit and how far short of it to
/// stop), how far it goes each tick, the ticks it has left at most, and
/// whether it makes its unit untargetable. [`Combatant::is_valid`] checks
/// it against the rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireMotion {
    pub kind: WireDisplacement,
    pub spell: WireSpell,
    pub goal: WireMotionGoal,
    pub step_mm: u32,
    pub remaining_ticks: u32,
    pub untargetable: bool,
}

/// Where a [`WireMotion`] goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireMotionGoal {
    /// A point on the floor, `[x, z]` in mm.
    Point([i32; 2]),
    /// A unit followed as it moves (a charge), stopping `stop_mm` short.
    Unit { actor: u8, stop_mm: u32 },
}

impl WireMotion {
    fn of(motion: arena_sim::forced::ForcedMotion) -> Self {
        use arena_sim::forced::MotionGoal;
        Self {
            kind: motion.kind.into(),
            spell: motion.spell.into(),
            goal: match motion.goal {
                MotionGoal::Point(point) => WireMotionGoal::Point([point.x, point.z]),
                MotionGoal::Unit { actor, stop_mm } => WireMotionGoal::Unit {
                    actor: u8::try_from(actor).unwrap_or(u8::MAX),
                    stop_mm,
                },
            },
            step_mm: motion.step_mm,
            remaining_ticks: motion.remaining_ticks,
            untargetable: motion.untargetable,
        }
    }
    fn motion(self) -> arena_sim::forced::ForcedMotion {
        use arena_sim::forced::MotionGoal;
        arena_sim::forced::ForcedMotion {
            kind: self.kind.into(),
            spell: self.spell.into(),
            goal: match self.goal {
                WireMotionGoal::Point([x, z]) => MotionGoal::Point(Position { x, z }),
                WireMotionGoal::Unit { actor, stop_mm } => MotionGoal::Unit {
                    actor: usize::from(actor),
                    stop_mm,
                },
            },
            step_mm: self.step_mm,
            remaining_ticks: self.remaining_ticks,
            untargetable: self.untargetable,
        }
    }
}

/// A fighter's interrupt lockouts on the wire (ADR 0107, protocol 29):
/// every locked school, in school order, as `(school, ticks_left)`; no
/// locked school is one byte (an empty list). Decoding refuses a school the
/// data lacks, schools out of order or repeated, and a lock of 0 ticks;
/// [`Combatant::is_valid`] checks that each school is one of the fighter's
/// kit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireLockouts(pub Lockouts);

impl Serialize for WireLockouts {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.active().count()))?;
        for (school, ticks) in self.0.active() {
            seq.serialize_element(&(school.index() as u8, ticks))?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for WireLockouts {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireLockouts;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(
                    f,
                    "the data's schools in order, each locked for a tick or more"
                )
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut locks = Lockouts::EMPTY;
                let mut next = 0usize;
                while let Some((school, ticks)) = seq.next_element::<(u8, u32)>()? {
                    let Some(school) =
                        School::from_index(usize::from(school)).filter(|s| s.index() >= next)
                    else {
                        return Err(serde::de::Error::invalid_value(
                            serde::de::Unexpected::Unsigned(u64::from(school)),
                            &self,
                        ));
                    };
                    if ticks == 0 {
                        return Err(serde::de::Error::invalid_value(
                            serde::de::Unexpected::Unsigned(0),
                            &self,
                        ));
                    }
                    locks.set(school, ticks);
                    next = school.index() + 1;
                }
                Ok(WireLockouts(locks))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

/// A fighter's resource timing on the wire (ADR 0108, protocol 30): its
/// holds (ticks before each waiting decay may run) in resource order with
/// trailing zeros dropped, then its beat as `(school, ticks_left)` if any,
/// then its ticks left in combat (ADR 0112, protocol 35). A fighter with
/// none of them is three bytes. Decoding refuses more holds than
/// `MAX_RESOURCES`, a school the data lacks and a beat of 0 ticks;
/// [`Combatant::is_valid`] checks the rest against the fighter's class.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireTempo(pub Tempo);

impl Serialize for WireTempo {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let holds = &self.0.holds;
        let used = holds
            .iter()
            .rposition(|&hold| hold > 0)
            .map_or(0, |last| last + 1);
        let beat = self
            .0
            .beat
            .map(|beat| (beat.school.index() as u8, beat.ticks_left));
        (&holds[..used], beat, self.0.combat).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for WireTempo {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        /// At most `MAX_RESOURCES` holds, read without allocating.
        struct Holds([u32; MAX_RESOURCES]);
        impl<'de> Deserialize<'de> for Holds {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct Visit;
                impl<'de> serde::de::Visitor<'de> for Visit {
                    type Value = Holds;
                    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                        write!(f, "at most {MAX_RESOURCES} resource holds")
                    }
                    fn visit_seq<A: serde::de::SeqAccess<'de>>(
                        self,
                        mut seq: A,
                    ) -> Result<Self::Value, A::Error> {
                        let mut holds = [0; MAX_RESOURCES];
                        let mut count = 0;
                        while let Some(hold) = seq.next_element::<u32>()? {
                            let slot = holds
                                .get_mut(count)
                                .ok_or_else(|| A::Error::invalid_length(count + 1, &self))?;
                            *slot = hold;
                            count += 1;
                        }
                        Ok(Holds(holds))
                    }
                }
                deserializer.deserialize_seq(Visit)
            }
        }
        let (Holds(holds), beat, combat) =
            <(Holds, Option<(u8, u32)>, u32)>::deserialize(deserializer)?;
        let beat = match beat {
            None => None,
            Some((school, ticks_left)) => {
                let school = School::from_index(usize::from(school)).ok_or_else(|| {
                    D::Error::invalid_value(
                        serde::de::Unexpected::Unsigned(u64::from(school)),
                        &"a school of the data",
                    )
                })?;
                if ticks_left == 0 {
                    return Err(D::Error::invalid_value(
                        serde::de::Unexpected::Unsigned(0),
                        &"a beat of a tick or more",
                    ));
                }
                Some(Beat { school, ticks_left })
            }
        };
        Ok(WireTempo(Tempo {
            holds,
            beat,
            combat,
        }))
    }
}

/// A fighter's diminishing returns on the wire (ADR 0098): every DR kind
/// with a running window, in kind order, as `(kind, applications,
/// ticks_left)`. Decoding refuses unknown kinds, kinds out of order or
/// repeated, and entries without an application; [`Combatant::is_valid`]
/// checks the counts and windows against the rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireDiminishing(pub Diminishing);

impl Serialize for WireDiminishing {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.active().count()))?;
        for (kind, entry) in self.0.active() {
            seq.serialize_element(&(kind.index(), entry.applications, entry.ticks_left))?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for WireDiminishing {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireDiminishing;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(
                    f,
                    "at most {DR_KINDS} DR kinds in order, each with an application"
                )
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut dr = Diminishing::EMPTY;
                let mut next = 0u8;
                while let Some((kind, applications, ticks_left)) =
                    seq.next_element::<(u8, u8, u32)>()?
                {
                    let Some(kind) = DrKind::from_index(kind).filter(|kind| kind.index() >= next)
                    else {
                        return Err(serde::de::Error::invalid_value(
                            serde::de::Unexpected::Unsigned(u64::from(kind)),
                            &self,
                        ));
                    };
                    if applications == 0 {
                        return Err(serde::de::Error::invalid_value(
                            serde::de::Unexpected::Unsigned(0),
                            &self,
                        ));
                    }
                    dr.set(
                        kind,
                        DrEntry {
                            applications,
                            ticks_left,
                        },
                    );
                    next = kind.index() + 1;
                }
                Ok(WireDiminishing(dr))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FighterState {
    /// The fighter's class (ADR 0095): with the combat data it names the
    /// fighter's kit, health pool and resources, so every client knows what
    /// every fighter may cast.
    pub class: WireClass,
    pub x: i32,
    pub z: i32,
    pub height: i32,
    pub vertical_velocity: i32,
    pub momentum: [i32; 2],
    /// Health (ADR 0094: 32-bit, a varint on the wire).
    pub health: u32,
    /// Every resource of the fighter's class (ADR 0094).
    pub resources: WireResources,
    pub gcd_remaining: u32,
    /// Interrupt lockouts per school (ADR 0107, protocol 29; was one
    /// `lockout_remaining`).
    pub lockouts: WireLockouts,
    /// Personal cooldowns, one per spell; only the nonzero ones are sent
    /// (ADR 0093).
    pub cooldowns: WireCooldowns,
    pub active_cast: Option<WireCast>,
    pub facing: u16,
    /// Cast waiting for this fighter's GCD or active cast to end (ADR 0058).
    pub buffered_cast: Option<WireBufferedCast>,
    /// Timed buffs and debuffs (ADR 0064), at most `MAX_AURAS`.
    pub auras: WireAuras,
    /// Diminishing returns per DR kind (ADR 0098).
    pub diminishing: WireDiminishing,
    /// Ticks until the fighter's weapon may swing again (ADR 0099); 0 for a
    /// class without a weapon.
    pub swing_remaining: u32,
    /// The enemy the fighter's weapon is engaged with (ADR 0099).
    pub engaged: Option<WireEngaged>,
    /// The fighter's telegraphs and ground zones (ADR 0102).
    pub areas: WireAreas,
    /// The fighter's knockback, pull, charge, leap or dash in progress
    /// (ADR 0106, protocol 28).
    pub motion: Option<WireMotion>,
    /// The fighter's resource timing (ADR 0108, protocol 30).
    pub tempo: WireTempo,
    /// A summon's own state (ADR 0110, protocol 32); `None` for a player.
    pub unit: Option<WireUnit>,
    /// The fighter's ground anchors (ADR 0117, protocol 38), sent to
    /// everyone, its hidden form included.
    pub anchors: WireAnchors,
    /// The player's stat points (ADR 0168, protocol 54), sent to everyone.
    pub stats: WireStats,
    /// Whether this fighter's player is attached. A disconnected fighter
    /// stands idle (no forfeit) and its player may rejoin with the same
    /// ticket; clients show it as disconnected. Not part of the rules or
    /// `hash`.
    pub connected: bool,
    /// A stealthed enemy of the recipient beyond its detection radius
    /// (ADR 0112, protocol 35), sent in its hidden form
    /// ([`FighterState::hide`]): nothing of where it is or what it does.
    /// Clients show it nowhere.
    pub hidden: bool,
}
impl FighterState {
    /// The rule state this describes (without `connected`).
    pub fn combatant(&self) -> Combatant {
        Combatant {
            class: self.class.0,
            position: Position {
                x: self.x,
                z: self.z,
            },
            height: self.height,
            vertical_velocity: self.vertical_velocity,
            momentum: Position {
                x: self.momentum[0],
                z: self.momentum[1],
            },
            health: self.health,
            resources: self.resources.0,
            gcd_remaining: self.gcd_remaining,
            lockouts: self.lockouts.0,
            cooldowns: self.cooldowns.0.clone(),
            active_cast: self.active_cast.map(ActiveCastState::from),
            buffered_cast: self.buffered_cast.map(BufferedCast::from),
            facing: self.facing,
            auras: self.auras.0,
            diminishing: self.diminishing.0,
            swing_remaining: self.swing_remaining,
            engaged: self.engaged.map(WireEngaged::engaged),
            areas: self.areas.0.clone(),
            anchors: self.anchors.0.clone(),
            motion: self.motion.map(WireMotion::motion),
            tempo: self.tempo.0,
            unit: self.unit.map(WireUnit::unit),
            // Never sent (ADR 0114): a client remembers nothing.
            ledger: arena_sim::procs::Ledger::default(),
            stats: self.stats.0,
        }
    }
    pub fn new(fighter: &Combatant, connected: bool) -> Self {
        Self {
            class: WireClass(fighter.class),
            x: fighter.position.x,
            z: fighter.position.z,
            height: fighter.height,
            vertical_velocity: fighter.vertical_velocity,
            momentum: [fighter.momentum.x, fighter.momentum.z],
            health: fighter.health,
            resources: WireResources(fighter.resources),
            gcd_remaining: fighter.gcd_remaining,
            lockouts: WireLockouts(fighter.lockouts),
            cooldowns: WireCooldowns(fighter.cooldowns.clone()),
            active_cast: fighter.active_cast.map(WireCast::from),
            facing: fighter.facing,
            buffered_cast: fighter.buffered_cast.map(WireBufferedCast::from),
            auras: WireAuras(fighter.auras),
            diminishing: WireDiminishing(fighter.diminishing),
            swing_remaining: fighter.swing_remaining,
            engaged: fighter.engaged.map(WireEngaged::of),
            areas: WireAreas(fighter.areas.clone()),
            motion: fighter.motion.map(WireMotion::of),
            tempo: WireTempo(fighter.tempo),
            unit: fighter.unit.map(WireUnit::of),
            stats: WireStats(fighter.stats),
            anchors: WireAnchors(fighter.anchors.clone()),
            connected,
            hidden: false,
        }
    }
}

/// Leaves out of `fighter` what only its own player is sent (ADR 0109,
/// protocol 31): every cooldown but the attack spell's, and the buffered
/// cast. The attack's cooldown stays because every client plays a fighter's
/// cast clip when it starts (`arena-client`'s `character_animation`); no
/// other part of any client shows another unit's cooldowns or held cast.
pub fn conceal(fighter: &mut Combatant) {
    conceal_cooldowns(&mut fighter.cooldowns);
    fighter.buffered_cast = None;
    // What the rules remember is never sent (ADR 0114).
    fighter.ledger = arena_sim::procs::Ledger::default();
}

fn conceal_cooldowns(cooldowns: &mut [u32]) {
    let attack = SpellId::attack().index();
    for (index, ticks) in cooldowns.iter_mut().enumerate() {
        if index != attack {
            *ticks = 0;
        }
    }
}

/// Whether `cooldowns` and `buffered` hold nothing [`conceal`] leaves out.
fn is_concealed(cooldowns: &[u32], buffered: bool) -> bool {
    let attack = SpellId::attack().index();
    !buffered
        && cooldowns
            .iter()
            .enumerate()
            .all(|(index, &ticks)| ticks == 0 || index == attack)
}

/// Reduces `fighter` to its hidden form (ADR 0112): what an enemy beyond
/// its stealth's detection radius is sent. It keeps its class, health,
/// resources, diminishing returns, resource timing, summon state, its
/// own areas (placed where everyone saw them), its ground anchors
/// (everyone sees them, ADR 0117) and its stat points (ADR 0168); where it is, where it
/// faces, how it moves, what it casts, its timers, its auras and its
/// weapon's aim are gone. Idempotent.
pub fn hide(fighter: &mut Combatant) {
    fighter.position = Position { x: 0, z: 0 };
    fighter.height = 0;
    fighter.vertical_velocity = 0;
    fighter.momentum = Position { x: 0, z: 0 };
    fighter.gcd_remaining = 0;
    fighter.lockouts = Lockouts::EMPTY;
    fighter.cooldowns.iter_mut().for_each(|ticks| *ticks = 0);
    fighter.active_cast = None;
    fighter.buffered_cast = None;
    fighter.facing = 0;
    fighter.auras = Auras::EMPTY;
    fighter.swing_remaining = 0;
    fighter.engaged = None;
    fighter.motion = None;
}

/// Clears `units`' bits in every area's holders and entrants (ADR 0112).
/// The bits say which units a zone holds and which have entered it this
/// cast, so a hidden unit's would place it inside that zone's bounds; and
/// the shared hash takes every stealthed unit so, whoever it is hidden
/// from, for one hash across seats.
fn clear_area_bits(fighters: &mut [Combatant], units: u64) {
    if units == 0 {
        return;
    }
    for fighter in fighters {
        for area in &mut fighter.areas {
            area.holders &= !units;
            area.entered &= !units;
        }
    }
}

/// Takes off `auras` every link (ADR 0113) cast by a unit of `casters` (a
/// bitset by actor): the tether to a hidden unit, and its leash count,
/// would tell where it is.
fn drop_links_of(auras: &mut Auras, casters: u64) {
    if casters == 0 {
        return;
    }
    auras.remove_where(|aura| {
        aura.caster < 64
            && casters & (1 << aura.caster) != 0
            && arena_sim::links::link_of(aura).is_some()
    });
}

/// The units of `fighters` the shared hash takes in hidden form: every
/// stealthed one (ADR 0112), as a bitset by actor.
fn stealthed_units(fighters: &[Combatant]) -> u64 {
    fighters
        .iter()
        .enumerate()
        .filter(|(index, fighter)| *index < 64 && arena_sim::stealth::is_stealthed(&fighter.auras))
        .fold(0, |bits, (index, _)| bits | 1 << index)
}

impl FighterState {
    /// This fighter as every recipient but its own player is sent it
    /// ([`conceal`], ADR 0109).
    pub fn conceal(&mut self) {
        conceal_cooldowns(&mut self.cooldowns.0);
        self.buffered_cast = None;
    }

    /// This fighter in its hidden form ([`hide`], ADR 0112), marked
    /// `hidden`.
    pub fn hide(&mut self) {
        let mut fighter = self.combatant();
        hide(&mut fighter);
        let connected = self.connected;
        *self = Self::new(&fighter, connected);
        self.hidden = true;
    }

    /// Whether this is exactly a hidden form ([`hide`]).
    pub fn is_hidden_form(&self) -> bool {
        let mut fighter = self.combatant();
        hide(&mut fighter);
        fighter == self.combatant()
    }

    /// Whether this holds nothing only its own player is sent: what every
    /// fighter of a snapshot but the recipient's own is (ADR 0109).
    pub fn is_concealed(&self) -> bool {
        is_concealed(&self.cooldowns.0, self.buffered_cast.is_some())
    }
}

/// The hash a snapshot carries (ADR 0109): [`Arena::hash_world`] of the
/// state with every fighter [`conceal`]ed and every stealthed one in its
/// hidden form, its bits cleared from every area ([`hide`], ADR 0112), so
/// it is the same for every recipient of a tick and each one can check it
/// from what it was sent.
/// `roster` is a hub world's (`None` for a match).
pub fn shared_hash(
    tick: u64,
    fighters: &[Combatant],
    result: Option<RoundResult>,
    roster: Option<&WireRoster>,
) -> u64 {
    shared_hash_hiding(tick, fighters, stealthed_units(fighters), result, roster)
}

/// [`shared_hash`] with `hidden` (a bitset by actor) taken in hidden form
/// besides every stealthed fighter: what a recipient sent some fighters
/// hidden computes.
fn shared_hash_hiding(
    tick: u64,
    fighters: &[Combatant],
    hidden: u64,
    result: Option<RoundResult>,
    roster: Option<&WireRoster>,
) -> u64 {
    // Every stealthed fighter in hidden form (ADR 0112): each recipient
    // sees some of them in full and the rest hidden, so the hash covers
    // only what all of them are sent.
    let hidden = hidden | stealthed_units(fighters);
    let mut shown: Vec<Combatant> = fighters
        .iter()
        .enumerate()
        .map(|(index, fighter)| {
            let mut fighter = fighter.clone();
            conceal(&mut fighter);
            if index < 64 && hidden & (1 << index) != 0 {
                hide(&mut fighter);
            }
            fighter
        })
        .collect();
    clear_area_bits(&mut shown, hidden);
    // So are the links they cast, wherever they lie (ADR 0113).
    for fighter in &mut shown {
        drop_links_of(&mut fighter.auras, hidden);
    }
    let slots = roster.map(WireRoster::slots);
    Arena::hash_world(
        tick,
        &shown,
        result,
        slots.as_deref().zip(roster.map(|roster| roster.next_id)),
    )
}

/// [`shared_hash`] of `arena`'s state now.
pub fn shared_state_hash(arena: &Arena) -> u64 {
    shared_hash(
        arena.tick(),
        arena.fighters(),
        arena.result(),
        WireRoster::of(arena).as_ref(),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireResult {
    Won { team: u8 },
    Draw,
    TimeLimitDraw,
}
impl From<WireResult> for RoundResult {
    fn from(result: WireResult) -> Self {
        match result {
            WireResult::Won { team } => Self::Won {
                team: usize::from(team),
            },
            WireResult::Draw => Self::Draw,
            WireResult::TimeLimitDraw => Self::TimeLimitDraw,
        }
    }
}
impl From<RoundResult> for WireResult {
    fn from(result: RoundResult) -> Self {
        match result {
            RoundResult::Won { team } => Self::Won { team: team as u8 },
            RoundResult::Draw => Self::Draw,
            RoundResult::TimeLimitDraw => Self::TimeLimitDraw,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireInterruptReason {
    Cancelled,
    Moved,
    Interrupted,
    Silenced,
    OutOfRange,
    LineOfSight,
    TargetDead,
    CasterDead,
    Stunned,
    Disarmed,
    /// The target became an untargetable enemy (ADR 0104).
    Untargetable,
    /// The caster turned its back on a melee cast's target (ADR 0167,
    /// protocol 57).
    NotFacing,
}
impl From<WireInterruptReason> for InterruptReason {
    fn from(reason: WireInterruptReason) -> Self {
        match reason {
            WireInterruptReason::Cancelled => Self::Cancelled,
            WireInterruptReason::Moved => Self::Moved,
            WireInterruptReason::Interrupted => Self::Interrupted,
            WireInterruptReason::Silenced => Self::Silenced,
            WireInterruptReason::OutOfRange => Self::OutOfRange,
            WireInterruptReason::LineOfSight => Self::LineOfSight,
            WireInterruptReason::TargetDead => Self::TargetDead,
            WireInterruptReason::CasterDead => Self::CasterDead,
            WireInterruptReason::Stunned => Self::Stunned,
            WireInterruptReason::Disarmed => Self::Disarmed,
            WireInterruptReason::Untargetable => Self::Untargetable,
            WireInterruptReason::NotFacing => Self::NotFacing,
        }
    }
}
impl From<InterruptReason> for WireInterruptReason {
    fn from(reason: InterruptReason) -> Self {
        match reason {
            InterruptReason::Cancelled => Self::Cancelled,
            InterruptReason::Moved => Self::Moved,
            InterruptReason::Interrupted => Self::Interrupted,
            InterruptReason::Silenced => Self::Silenced,
            InterruptReason::OutOfRange => Self::OutOfRange,
            InterruptReason::LineOfSight => Self::LineOfSight,
            InterruptReason::TargetDead => Self::TargetDead,
            InterruptReason::CasterDead => Self::CasterDead,
            InterruptReason::Stunned => Self::Stunned,
            InterruptReason::Disarmed => Self::Disarmed,
            InterruptReason::Untargetable => Self::Untargetable,
            InterruptReason::NotFacing => Self::NotFacing,
        }
    }
}

/// What dealt a hit, a heal or an absorbed blow ([`Source`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireSource {
    Spell(WireSpell),
    /// A pulse of the damage or healing over time the spell left.
    Periodic(WireSpell),
    AutoAttack,
    Environment,
}
impl From<Source> for WireSource {
    fn from(source: Source) -> Self {
        match source {
            Source::Spell(spell) => Self::Spell(spell.into()),
            Source::Periodic(spell) => Self::Periodic(spell.into()),
            Source::AutoAttack => Self::AutoAttack,
            Source::Environment => Self::Environment,
        }
    }
}
impl From<WireSource> for Source {
    fn from(source: WireSource) -> Self {
        match source {
            WireSource::Spell(spell) => Self::Spell(spell.into()),
            WireSource::Periodic(spell) => Self::Periodic(spell.into()),
            WireSource::AutoAttack => Self::AutoAttack,
            WireSource::Environment => Self::Environment,
        }
    }
}
impl WireSource {
    /// A spell source names a spell whose data does what the event says:
    /// a direct hit damages (`heal` false) or heals (`heal` true, which a
    /// direct-hit spell with a leech also does, rules 48), a
    /// periodic pulse deals damage or healing over time, or comes from a
    /// zone's `Tick` rule that damages or heals (ADR 0102). An auto attack
    /// only damages, and only from an actor whose class has a weapon
    /// (`armed`, ADR 0099).
    fn is_valid(self, heal: bool, armed: bool) -> bool {
        let does = |spell: WireSpell, pick: fn(&SpellEffect, bool) -> bool| {
            // Any effect it may resolve, a `Conditional`'s branches too.
            SpellId::from(spell)
                .spell()
                .leaves()
                .into_iter()
                .any(|effect| pick(effect, heal))
        };
        match self {
            // A blow's leech heals its caster under the blow's spell (ADR
            // 0113: Vein Hook; rules 48 accepts it on the wire).
            Self::Spell(spell) => {
                does(spell, |effect, heal| match effect {
                    SpellEffect::Damage { .. } => !heal,
                    SpellEffect::Heal { .. } => heal,
                    _ => false,
                }) || (heal
                    && SpellId::from(spell)
                        .spell()
                        .leaf_rules
                        .iter()
                        .any(|leaf| leaf.leech_percent > 0))
            }
            // Damage or healing over time, or a zone's `Tick` rule hitting or
            // healing (ADR 0102).
            Self::Periodic(spell) => {
                does(spell, |effect, heal| match effect {
                    SpellEffect::DamageOverTime { .. } => !heal,
                    SpellEffect::HealOverTime { .. } => heal,
                    _ => false,
                }) || SpellId::from(spell)
                    .spell()
                    .zone_rules()
                    .filter(|rule| rule.when == arena_sim::zones::Trigger::Tick)
                    .flat_map(|rule| &rule.effects)
                    .any(|effect| match effect {
                        SpellEffect::Damage { .. } => !heal,
                        SpellEffect::Heal { .. } => heal,
                        _ => false,
                    })
            }
            Self::AutoAttack => !heal && armed,
            Self::Environment => true,
        }
    }
}

/// Who interrupted a cast ([`Interrupter`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireInterrupter {
    pub actor: u8,
    pub spell: WireSpell,
    pub lockout_ticks: u32,
}
impl WireInterrupter {
    /// The rules' interrupter, its actor renamed through `actor` (a client
    /// renumbering seats); `None` when `actor` knows no such actor.
    pub fn interrupter(self, actor: impl FnOnce(u8) -> Option<usize>) -> Option<Interrupter> {
        Some(Interrupter {
            actor: actor(self.actor)?,
            spell: self.spell.into(),
            lockout_ticks: self.lockout_ticks,
        })
    }
}

/// Why an aura left ([`AuraRemoval`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireAuraRemoval {
    Expired,
    Dispelled,
    Broken,
    Replaced,
    /// Ended early by a recast or a hostile action (ADR 0104).
    Cancelled,
    /// Taken off by a consume, which dealt what it had left (ADR 0116,
    /// protocol 37).
    Consumed,
}
impl From<AuraRemoval> for WireAuraRemoval {
    fn from(reason: AuraRemoval) -> Self {
        match reason {
            AuraRemoval::Expired => Self::Expired,
            AuraRemoval::Dispelled => Self::Dispelled,
            AuraRemoval::Broken => Self::Broken,
            AuraRemoval::Replaced => Self::Replaced,
            AuraRemoval::Cancelled => Self::Cancelled,
            AuraRemoval::Consumed => Self::Consumed,
        }
    }
}
impl From<WireAuraRemoval> for AuraRemoval {
    fn from(reason: WireAuraRemoval) -> Self {
        match reason {
            WireAuraRemoval::Expired => Self::Expired,
            WireAuraRemoval::Dispelled => Self::Dispelled,
            WireAuraRemoval::Broken => Self::Broken,
            WireAuraRemoval::Replaced => Self::Replaced,
            WireAuraRemoval::Cancelled => Self::Cancelled,
            WireAuraRemoval::Consumed => Self::Consumed,
        }
    }
}

/// Why crowd control did not land ([`Resisted`], ADR 0098).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireResisted {
    Diminished,
    /// The target is immune to it (ADR 0104).
    Immune,
    /// A root held the target against a knockback or a pull (ADR 0106,
    /// protocol 34): displacements only.
    Rooted,
}
impl From<Resisted> for WireResisted {
    fn from(reason: Resisted) -> Self {
        match reason {
            Resisted::Diminished => Self::Diminished,
            Resisted::Immune => Self::Immune,
            Resisted::Rooted => Self::Rooted,
        }
    }
}
impl From<WireResisted> for Resisted {
    fn from(reason: WireResisted) -> Self {
        match reason {
            WireResisted::Diminished => Self::Diminished,
            WireResisted::Immune => Self::Immune,
            WireResisted::Rooted => Self::Rooted,
        }
    }
}

/// A kind of crowd control ([`Control`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireControl {
    Stun,
    Incapacitate,
    Fear,
    Silence,
    Root,
    Disarm,
}
impl From<Control> for WireControl {
    fn from(control: Control) -> Self {
        match control {
            Control::Stun => Self::Stun,
            Control::Incapacitate => Self::Incapacitate,
            Control::Fear => Self::Fear,
            Control::Silence => Self::Silence,
            Control::Root => Self::Root,
            Control::Disarm => Self::Disarm,
        }
    }
}
impl From<WireControl> for Control {
    fn from(control: WireControl) -> Self {
        match control {
            WireControl::Stun => Self::Stun,
            WireControl::Incapacitate => Self::Incapacitate,
            WireControl::Fear => Self::Fear,
            WireControl::Silence => Self::Silence,
            WireControl::Root => Self::Root,
            WireControl::Disarm => Self::Disarm,
        }
    }
}

/// How a displacement moved its target ([`Displacement`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireDisplacement {
    Knockback,
    Pull,
    Teleport,
    Charge,
    /// A leap (ADR 0106, protocol 28).
    Leap,
    /// A dash (ADR 0106, protocol 28).
    Dash,
}
impl From<Displacement> for WireDisplacement {
    fn from(kind: Displacement) -> Self {
        match kind {
            Displacement::Knockback => Self::Knockback,
            Displacement::Pull => Self::Pull,
            Displacement::Teleport => Self::Teleport,
            Displacement::Charge => Self::Charge,
            Displacement::Leap => Self::Leap,
            Displacement::Dash => Self::Dash,
        }
    }
}
impl From<WireDisplacement> for Displacement {
    fn from(kind: WireDisplacement) -> Self {
        match kind {
            WireDisplacement::Knockback => Self::Knockback,
            WireDisplacement::Pull => Self::Pull,
            WireDisplacement::Teleport => Self::Teleport,
            WireDisplacement::Charge => Self::Charge,
            WireDisplacement::Leap => Self::Leap,
            WireDisplacement::Dash => Self::Dash,
        }
    }
}

/// An event and the tick it happened on (the tick before advancing).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TickEvent {
    pub tick: u64,
    pub event: WireEvent,
}

/// Whether some recipients are sent other events of `events` than the rest
/// ([`WireEvent::for_recipient`]): a rejection goes to its player only, and
/// a death's cleared auras not to the enemies the fallen was hidden from
/// (ADR 0123). Otherwise every seat may share one encoding.
pub fn differs_by_recipient(events: &[ArenaEvent]) -> bool {
    events.iter().any(|event| match event {
        ArenaEvent::Rejected { .. } => true,
        ArenaEvent::AuraCleared { concealed_from, .. } => *concealed_from != 0,
        _ => false,
    })
}

/// Fits one snapshot's events within [`MAX_EVENTS`], so a tick busier than a
/// snapshot may carry never makes every recipient refuse it (ADR 0096).
/// Aura bookkeeping goes first, latest first (every fighter's auras are in
/// its state anyway); then periodic hits and heals (damage and healing over
/// time and zone ticks, ADR 0102, and the pulses an immunity refused,
/// ADR 0104: health is in the state too), latest
/// first; then the latest of the rest, always keeping a `Finished`. Order
/// is kept.
pub fn fit_events(events: &mut Vec<TickEvent>) {
    let aura = |item: &TickEvent| {
        matches!(
            item.event,
            WireEvent::AuraApplied { .. }
                | WireEvent::AuraRefreshed { .. }
                | WireEvent::AuraRemoved { .. }
        )
    };
    let periodic = |item: &TickEvent| {
        matches!(
            item.event,
            WireEvent::Hit {
                source: WireSource::Periodic(_),
                ..
            } | WireEvent::Healed {
                source: WireSource::Periodic(_),
                ..
            } | WireEvent::Absorbed {
                source: WireSource::Periodic(_),
                ..
            } | WireEvent::Immune {
                source: WireSource::Periodic(_),
                ..
            }
        )
    };
    for droppable in [&aura as &dyn Fn(&TickEvent) -> bool, &periodic] {
        let excess = events.len().saturating_sub(MAX_EVENTS);
        if excess == 0 {
            return;
        }
        // Keep the earliest of them, dropping the latest `excess`.
        let count = events.iter().filter(|item| droppable(item)).count();
        let mut kept = count.saturating_sub(excess);
        events.retain(|item| {
            if !droppable(item) {
                return true;
            }
            let keep = kept > 0;
            kept = kept.saturating_sub(1);
            keep
        });
    }
    if events.len() > MAX_EVENTS {
        let finished = events
            .iter()
            .position(|item| matches!(item.event, WireEvent::Finished(_)))
            .map(|at| events.remove(at));
        events.truncate(MAX_EVENTS - usize::from(finished.is_some()));
        events.extend(finished);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireEvent {
    Jumped {
        actor: u8,
    },
    CastStarted {
        actor: u8,
        spell: WireSpell,
        target: Option<u8>,
        duration_ticks: u32,
    },
    CastCompleted {
        actor: u8,
        spell: WireSpell,
        target: Option<u8>,
    },
    CastInterrupted {
        actor: u8,
        spell: WireSpell,
        reason: WireInterruptReason,
        by: Option<WireInterrupter>,
    },
    Hit {
        actor: u8,
        target: u8,
        damage: u32,
        source: WireSource,
        critical: bool,
    },
    Healed {
        actor: u8,
        target: u8,
        amount: u32,
        source: WireSource,
        critical: bool,
    },
    Finished(WireResult),
    /// Only ever sent to the actor whose intent was refused.
    Rejected(WireRejection),
    AuraApplied {
        actor: u8,
        target: u8,
        spell: WireSpell,
        effect: u8,
        duration_ticks: u32,
    },
    AuraRefreshed {
        actor: u8,
        target: u8,
        spell: WireSpell,
        effect: u8,
        duration_ticks: u32,
    },
    AuraRemoved {
        actor: u8,
        target: u8,
        spell: WireSpell,
        effect: u8,
        reason: WireAuraRemoval,
    },
    ControlApplied {
        actor: u8,
        target: u8,
        spell: WireSpell,
        control: WireControl,
        duration_ticks: u32,
    },
    ControlBroken {
        actor: u8,
        target: u8,
        spell: WireSpell,
        control: WireControl,
        by: Option<u8>,
    },
    /// A shield took `amount` of a blow (ADR 0103, sent since protocol 25).
    Absorbed {
        actor: u8,
        target: u8,
        amount: u32,
        source: WireSource,
        shield_caster: u8,
        shield: WireSpell,
    },
    /// `actor`'s `spell` stripped `aura_caster`'s `aura` (ADR 0103: shields
    /// only, sent since protocol 25; dispels come with slice 1.6).
    Dispelled {
        actor: u8,
        target: u8,
        spell: WireSpell,
        aura_caster: u8,
        aura: WireSpell,
    },
    /// `actor`'s `spell` moved `target` (ADR 0106, sent since protocol
    /// 28): a timed move starting at `from` toward `to`, or a teleport or
    /// swap from `from` to `to`. Positions in mm, `[x, z]`.
    Displaced {
        actor: u8,
        target: u8,
        spell: WireSpell,
        kind: WireDisplacement,
        from: [i32; 2],
        to: [i32; 2],
    },
    /// `actor`'s `spell` raised `unit`, a summon of kind `kind` (ADR 0110,
    /// protocol 32).
    Summoned {
        actor: u8,
        unit: u8,
        spell: WireSpell,
        kind: u16,
    },
    Died {
        actor: u8,
        killer: Option<u8>,
        source: Option<WireSource>,
    },
    /// Crowd control that did not land (ADR 0098, protocol 20).
    ControlResisted {
        actor: u8,
        target: u8,
        spell: WireSpell,
        control: WireControl,
        reason: WireResisted,
    },
    /// `actor`'s telegraph of `spell` acted (ADR 0102, protocol 24).
    AreaResolved {
        actor: u8,
        spell: WireSpell,
    },
    /// `actor`'s blow or harmful effect did nothing to `target`, who is
    /// immune to it (ADR 0104, protocol 26).
    Immune {
        actor: u8,
        target: u8,
        source: WireSource,
    },
    /// `target`'s parry stance took `actor`'s weapon blow from its front
    /// (ADR 0104, protocol 26).
    Parried {
        actor: u8,
        target: u8,
        source: WireSource,
    },
    /// `actor`'s `spell` would have moved `target`, who did not move:
    /// immune, at the immune step of its Displacement diminishing returns
    /// (ADR 0106, protocol 28), or held by a root against a knockback or a
    /// pull (protocol 34).
    DisplacementResisted {
        actor: u8,
        target: u8,
        spell: WireSpell,
        reason: WireResisted,
    },
    /// The summon `actor` is gone without being killed (ADR 0110,
    /// protocol 32).
    Despawned {
        actor: u8,
        why: WireDespawn,
    },
    /// The player `actor`'s killed companion `unit` stands again (ADR
    /// 0111, protocol 33).
    Regrown {
        actor: u8,
        unit: u8,
    },
    /// A link moved part of `actor`'s blow or heal from `from` to `to`
    /// (ADR 0113, protocol 36): `amount` before the receiver's modifiers,
    /// by `link`'s link (none: a unit's guard share); the receiver's own
    /// `Hit`, `Immune` or `Healed` follows. A swap's: `to` gained `amount`.
    Transferred {
        actor: u8,
        from: u8,
        to: u8,
        amount: u32,
        kind: WireTransfer,
        link: Option<WireSpell>,
    },
    /// `actor`'s spreading `spell` jumped from `from`, a unit bearing it, to
    /// `to` (ADR 0116, protocol 37); the copies' `AuraApplied` follow.
    Spread {
        actor: u8,
        from: u8,
        to: u8,
        spell: WireSpell,
    },
    /// One of `actor`'s ground anchors of `kind` at `at` opened or closed,
    /// as `change` says (ADR 0117, protocol 38). Everyone sees anchors;
    /// only an opening at a hidden owner, or a closing under its own
    /// teleport, is kept from those it is hidden from
    /// ([`WireEvent::reveals`]).
    Anchor {
        actor: u8,
        kind: u8,
        at: [i32; 2],
        change: WireAnchorChange,
    },
    /// `actor`'s aura from `spell`'s effect `effect` was on `target` when
    /// it fell, `remaining_ticks` left (ADR 0123, protocol 41): one after
    /// `target`'s `Died` for each aura the death cleared. A link a unit
    /// hidden from the recipient cast is withheld, as its `AuraRemoved`
    /// would be ([`WireEvent::reveals`]).
    AuraCleared {
        actor: u8,
        target: u8,
        spell: WireSpell,
        effect: u8,
        remaining_ticks: u32,
    },
}

/// How a ground anchor opened or closed (ADR 0117).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireAnchorChange {
    Opened(WireSpell),
    Expired,
    Replaced,
    Consumed(WireSpell),
    Dropped,
}

impl From<arena_sim::arena::AnchorChange> for WireAnchorChange {
    fn from(change: arena_sim::arena::AnchorChange) -> Self {
        use arena_sim::arena::AnchorChange;
        match change {
            AnchorChange::Opened(spell) => Self::Opened(spell.into()),
            AnchorChange::Expired => Self::Expired,
            AnchorChange::Replaced => Self::Replaced,
            AnchorChange::Consumed(spell) => Self::Consumed(spell.into()),
            AnchorChange::Dropped => Self::Dropped,
        }
    }
}

/// What moved a blow or a heal (ADR 0113).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireTransfer {
    Redirected,
    Shared,
    Echoed,
    Overhealed,
    Swapped,
}

impl From<arena_sim::links::Transfer> for WireTransfer {
    fn from(kind: arena_sim::links::Transfer) -> Self {
        use arena_sim::links::Transfer;
        match kind {
            Transfer::Redirected => Self::Redirected,
            Transfer::Shared => Self::Shared,
            Transfer::Echoed => Self::Echoed,
            Transfer::Overhealed => Self::Overhealed,
            Transfer::Swapped => Self::Swapped,
        }
    }
}

impl From<WireTransfer> for arena_sim::links::Transfer {
    fn from(kind: WireTransfer) -> Self {
        match kind {
            WireTransfer::Redirected => Self::Redirected,
            WireTransfer::Shared => Self::Shared,
            WireTransfer::Echoed => Self::Echoed,
            WireTransfer::Overhealed => Self::Overhealed,
            WireTransfer::Swapped => Self::Swapped,
        }
    }
}

/// Why a summon is gone without being killed (ADR 0110).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireDespawn {
    Expired,
    Replaced,
    Consumed,
    OwnerDied,
}

impl From<arena_sim::arena::Despawn> for WireDespawn {
    fn from(why: arena_sim::arena::Despawn) -> Self {
        use arena_sim::arena::Despawn;
        match why {
            Despawn::Expired => Self::Expired,
            Despawn::Replaced => Self::Replaced,
            Despawn::Consumed => Self::Consumed,
            Despawn::OwnerDied => Self::OwnerDied,
        }
    }
}

impl WireEvent {
    /// What `recipient` may see of a rules event. Movement is visible in the
    /// fighter state, so `Moved` is not sent; other players' rejections and
    /// events naming a nonexistent actor are withheld.
    pub fn for_recipient(event: &ArenaEvent, recipient: usize) -> Option<Self> {
        let actor = |index: usize| {
            u8::try_from(index)
                .ok()
                .filter(|_| index < MAX_WORLD_FIGHTERS)
        };
        let opt_actor = |index: Option<usize>| match index {
            None => Some(None),
            Some(i) => Some(Some(actor(i)?)),
        };
        match *event {
            ArenaEvent::Moved { .. } => None,
            ArenaEvent::Jumped { actor: index } => Some(Self::Jumped {
                actor: actor(index)?,
            }),
            ArenaEvent::CastStarted {
                actor: index,
                spell,
                target,
                duration_ticks,
            } => Some(Self::CastStarted {
                actor: actor(index)?,
                spell: spell.into(),
                target: opt_actor(target)?,
                duration_ticks,
            }),
            ArenaEvent::CastCompleted {
                actor: index,
                spell,
                target,
            } => Some(Self::CastCompleted {
                actor: actor(index)?,
                spell: spell.into(),
                target: opt_actor(target)?,
            }),
            ArenaEvent::CastInterrupted {
                actor: index,
                spell,
                reason,
                by,
            } => Some(Self::CastInterrupted {
                actor: actor(index)?,
                spell: spell.into(),
                reason: reason.into(),
                by: match by {
                    None => None,
                    Some(by) => Some(WireInterrupter {
                        actor: actor(by.actor)?,
                        spell: by.spell.into(),
                        lockout_ticks: by.lockout_ticks,
                    }),
                },
            }),
            ArenaEvent::Hit {
                actor: index,
                target,
                damage,
                source,
                critical,
            } => Some(Self::Hit {
                actor: actor(index)?,
                target: actor(target)?,
                damage,
                source: source.into(),
                critical,
            }),
            ArenaEvent::Healed {
                actor: index,
                target,
                amount,
                source,
                critical,
            } => Some(Self::Healed {
                actor: actor(index)?,
                target: actor(target)?,
                amount,
                source: source.into(),
                critical,
            }),
            ArenaEvent::AuraApplied {
                actor: index,
                target,
                spell,
                effect,
                duration_ticks,
            } => Some(Self::AuraApplied {
                actor: actor(index)?,
                target: actor(target)?,
                spell: spell.into(),
                effect,
                duration_ticks,
            }),
            ArenaEvent::AuraRefreshed {
                actor: index,
                target,
                spell,
                effect,
                duration_ticks,
            } => Some(Self::AuraRefreshed {
                actor: actor(index)?,
                target: actor(target)?,
                spell: spell.into(),
                effect,
                duration_ticks,
            }),
            ArenaEvent::AuraRemoved {
                actor: index,
                target,
                spell,
                effect,
                reason,
            } => Some(Self::AuraRemoved {
                actor: actor(index)?,
                target: actor(target)?,
                spell: spell.into(),
                effect,
                reason: reason.into(),
            }),
            ArenaEvent::ControlApplied {
                actor: index,
                target,
                spell,
                control,
                duration_ticks,
            } => Some(Self::ControlApplied {
                actor: actor(index)?,
                target: actor(target)?,
                spell: spell.into(),
                control: control.into(),
                duration_ticks,
            }),
            ArenaEvent::ControlBroken {
                actor: index,
                target,
                spell,
                control,
                by,
            } => Some(Self::ControlBroken {
                actor: actor(index)?,
                target: actor(target)?,
                spell: spell.into(),
                control: control.into(),
                by: opt_actor(by)?,
            }),
            ArenaEvent::ControlResisted {
                actor: index,
                target,
                spell,
                control,
                reason,
            } => Some(Self::ControlResisted {
                actor: actor(index)?,
                target: actor(target)?,
                spell: spell.into(),
                control: control.into(),
                reason: reason.into(),
            }),
            ArenaEvent::Absorbed {
                actor: index,
                target,
                amount,
                source,
                shield_caster,
                shield,
            } => Some(Self::Absorbed {
                actor: actor(index)?,
                target: actor(target)?,
                amount,
                source: source.into(),
                shield_caster: actor(shield_caster)?,
                shield: shield.into(),
            }),
            ArenaEvent::Dispelled {
                actor: index,
                target,
                spell,
                aura_caster,
                aura,
            } => Some(Self::Dispelled {
                actor: actor(index)?,
                target: actor(target)?,
                spell: spell.into(),
                aura_caster: actor(aura_caster)?,
                aura: aura.into(),
            }),
            ArenaEvent::Displaced {
                actor: index,
                target,
                spell,
                kind,
                from,
                to,
            } => Some(Self::Displaced {
                actor: actor(index)?,
                target: actor(target)?,
                spell: spell.into(),
                kind: kind.into(),
                from: [from.x, from.z],
                to: [to.x, to.z],
            }),
            ArenaEvent::Summoned {
                actor: index,
                unit,
                spell,
                kind,
            } => Some(Self::Summoned {
                actor: actor(index)?,
                unit: actor(unit)?,
                spell: spell.into(),
                kind: kind.0,
            }),
            ArenaEvent::Despawned { actor: index, why } => Some(Self::Despawned {
                actor: actor(index)?,
                why: why.into(),
            }),
            ArenaEvent::Regrown { actor: index, unit } => Some(Self::Regrown {
                actor: actor(index)?,
                unit: actor(unit)?,
            }),
            ArenaEvent::Transferred {
                actor: index,
                from,
                to,
                amount,
                kind,
                link,
            } => Some(Self::Transferred {
                actor: actor(index)?,
                from: actor(from)?,
                to: actor(to)?,
                amount,
                kind: kind.into(),
                link: link.map(WireSpell::from),
            }),
            ArenaEvent::Spread {
                actor: index,
                from,
                to,
                spell,
            } => Some(Self::Spread {
                actor: actor(index)?,
                from: actor(from)?,
                to: actor(to)?,
                spell: spell.into(),
            }),
            ArenaEvent::Anchor {
                actor: index,
                kind,
                at,
                change,
            } => Some(Self::Anchor {
                actor: actor(index)?,
                kind: kind.0,
                at: [at.x, at.z],
                change: change.into(),
            }),
            ArenaEvent::Died {
                actor: index,
                killer,
                source,
            } => Some(Self::Died {
                actor: actor(index)?,
                killer: opt_actor(killer)?,
                source: source.map(WireSource::from),
            }),
            // Not to an enemy the fallen was hidden from (ADR 0123).
            ArenaEvent::AuraCleared { concealed_from, .. }
                if recipient < 64 && concealed_from & (1 << recipient) != 0 =>
            {
                None
            }
            ArenaEvent::AuraCleared {
                actor: index,
                target,
                spell,
                effect,
                remaining_ticks,
                ..
            } => Some(Self::AuraCleared {
                actor: actor(index)?,
                target: actor(target)?,
                spell: spell.into(),
                effect,
                remaining_ticks,
            }),
            ArenaEvent::AreaResolved {
                actor: index,
                spell,
            } => Some(Self::AreaResolved {
                actor: actor(index)?,
                spell: spell.into(),
            }),
            ArenaEvent::Immune {
                actor: index,
                target,
                source,
            } => Some(Self::Immune {
                actor: actor(index)?,
                target: actor(target)?,
                source: source.into(),
            }),
            ArenaEvent::Parried {
                actor: index,
                target,
                source,
            } => Some(Self::Parried {
                actor: actor(index)?,
                target: actor(target)?,
                source: source.into(),
            }),
            ArenaEvent::DisplacementResisted {
                actor: index,
                target,
                spell,
                reason,
            } => Some(Self::DisplacementResisted {
                actor: actor(index)?,
                target: actor(target)?,
                spell: spell.into(),
                reason: reason.into(),
            }),
            ArenaEvent::Finished(result) => Some(Self::Finished(result.into())),
            ArenaEvent::Rejected { actor, reason } => {
                (actor == recipient).then(|| Self::Rejected(reason.into()))
            }
        }
    }

    /// Whether the event could come from the rules in a snapshot whose
    /// fighters have `classes`, in actor order: every actor in the roster,
    /// spells in the data (checked by [`WireSpell`]), an aura effect its
    /// spell leaves, crowd control its spell applies, a periodic source
    /// that pulses, an auto attack only from a fighter whose class has a
    /// weapon (ADR 0099), and a killing blow with both its killer and its
    /// source or neither. A `Finished` event's team is checked with the
    /// result.
    pub fn is_valid(&self, classes: &[Class]) -> bool {
        self.is_valid_with(classes, &[], &[])
    }

    /// [`Self::is_valid`] on a roster whose summons (ADR 0110) are the
    /// actors `units` marks: a summon swings, and only a summon despawns.
    /// `tanks` marks a hub world's tank dummies, which swing without a
    /// weapon (ADR 0075).
    pub fn is_valid_with(&self, classes: &[Class], units: &[bool], tanks: &[bool]) -> bool {
        let count = classes.len();
        let valid_actor = |a: u8| usize::from(a) < count;
        let marked = |marks: &[bool], a: u8| marks.get(usize::from(a)).copied().unwrap_or(false);
        let is_unit = |a: u8| marked(units, a);
        let armed = |a: u8| {
            is_unit(a)
                || marked(tanks, a)
                || classes
                    .get(usize::from(a))
                    .is_some_and(|&class| arena_sim::spells::class_kit(class).auto_attack.is_some())
        };
        let leaves_aura = |spell: WireSpell, effect: u8| {
            usize::from(effect) < MAX_SPELL_EFFECTS && aura_spec(spell.into(), effect).is_some()
        };
        let applies = |spell: WireSpell, control: WireControl| {
            SpellId::from(spell)
                .spell()
                .applies_control(Control::from(control))
        };
        let timed = |spell: WireSpell| SpellId::from(spell).spell().cast_ticks > 0;
        // Shields and their removal (ADR 0103).
        let shields = |spell: WireSpell| {
            SpellId::from(spell)
                .spell()
                .leaves()
                .iter()
                .any(|effect| matches!(effect, SpellEffect::Shield { .. }))
        };
        let shield_aura = |spell: WireSpell, effect: u8| {
            aura_spec(spell.into(), effect)
                .is_some_and(|spec| spec.effect == arena_sim::auras::AuraEffect::Shield)
        };
        // Dispels (ADR 0105): a purge takes buffs, a cleanse debuffs.
        let purges = |spell: WireSpell| {
            SpellId::from(spell)
                .spell()
                .leaves()
                .iter()
                .any(|effect| matches!(effect, SpellEffect::Purge { .. }))
        };
        let dispels = |spell: WireSpell| {
            SpellId::from(spell)
                .spell()
                .leaves()
                .iter()
                .any(|effect| matches!(effect, SpellEffect::Cleanse { .. }))
        };
        let leaves_polarity = |spell: WireSpell, polarity: arena_sim::spells::Polarity| {
            let spell = SpellId::from(spell);
            (0..MAX_SPELL_EFFECTS as u8).any(|effect| {
                aura_spec(spell, effect).is_some_and(|spec| spec.polarity == polarity)
            })
        };
        // Removal effects and what they take (ADR 0104).
        let cleanses = |spell: WireSpell| {
            SpellId::from(spell).spell().leaves().iter().any(|effect| {
                matches!(
                    effect,
                    SpellEffect::RemoveControls { .. } | SpellEffect::RemovePeriodicDamage { .. }
                )
            })
        };
        let cleansable = |effect: Option<arena_sim::auras::AuraEffect>| {
            use arena_sim::auras::AuraEffect;
            match effect {
                Some(AuraEffect::Control(_) | AuraEffect::DamageOverTime { .. }) => true,
                Some(AuraEffect::MovementSpeed(change)) => change < 0,
                _ => false,
            }
        };
        let cleansable_spell = |spell: WireSpell| {
            let spell = SpellId::from(spell);
            (0..MAX_SPELL_EFFECTS as u8)
                .any(|effect| cleansable(aura_spec(spell, effect).map(|spec| spec.effect)))
        };
        // A spell whose immunity ends early (ADR 0104).
        let ends_early = |spell: WireSpell| {
            SpellId::from(spell).spell().leaves().iter().any(|effect| {
                matches!(effect, SpellEffect::Immunity { immunity, .. }
                    if immunity.cancel_on_recast || immunity.ends_on_hostile)
            })
        };
        // A spell with an effect an immunity refuses: a debuff, an
        // interrupt, a strip or a shield break.
        let harms = |spell: WireSpell| {
            SpellId::from(spell).spell().leaves().iter().any(|effect| {
                effect.polarity() == Some(arena_sim::spells::Polarity::Debuff)
                    || matches!(
                        effect,
                        SpellEffect::Interrupt { .. }
                            | SpellEffect::Purge { .. }
                            | SpellEffect::BreakShields
                    )
            })
        };
        match *self {
            Self::Jumped { actor } => valid_actor(actor),
            Self::CastStarted {
                actor,
                spell,
                target,
                duration_ticks,
            } => {
                valid_actor(actor)
                    && target.is_none_or(valid_actor)
                    && timed(spell)
                    && duration_ticks > 0
            }
            Self::CastCompleted { actor, target, .. } => {
                valid_actor(actor) && target.is_none_or(valid_actor)
            }
            // Only an interrupt names an interrupter: one whose spell
            // interrupts, with a lockout.
            Self::CastInterrupted {
                actor,
                spell,
                reason,
                by,
            } => {
                valid_actor(actor)
                    && timed(spell)
                    && by.is_none_or(|by| {
                        reason == WireInterruptReason::Interrupted
                            && valid_actor(by.actor)
                            && by.lockout_ticks > 0
                            && SpellId::from(by.spell)
                                .spell()
                                .effects
                                .iter()
                                .any(|effect| matches!(effect, SpellEffect::Interrupt { .. }))
                    })
            }
            Self::Hit {
                actor,
                target,
                source,
                ..
            } => valid_actor(actor) && valid_actor(target) && source.is_valid(false, armed(actor)),
            Self::Healed {
                actor,
                target,
                source,
                ..
            } => valid_actor(actor) && valid_actor(target) && source.is_valid(true, armed(actor)),
            Self::AuraApplied {
                actor,
                target,
                spell,
                effect,
                duration_ticks,
            }
            | Self::AuraRefreshed {
                actor,
                target,
                spell,
                effect,
                duration_ticks,
            } => {
                valid_actor(actor)
                    && valid_actor(target)
                    && leaves_aura(spell, effect)
                    && duration_ticks > 0
            }
            // Damage breaks a control it may break (ADR 0118) or drains a shield; an
            // effect may take any aura (a purge a buff, a cleanse a debuff,
            // ADR 0105).
            Self::AuraRemoved {
                actor,
                target,
                spell,
                effect,
                reason,
            } => {
                valid_actor(actor)
                    && valid_actor(target)
                    && leaves_aura(spell, effect)
                    && match reason {
                        // ... or ends a stealth (ADR 0112).
                        // ... or a leashed link snaps (ADR 0113).
                        WireAuraRemoval::Broken => {
                            shield_aura(spell, effect)
                                || aura_spec(spell.into(), effect).is_some_and(|spec| {
                                    match spec.effect {
                                        // ... a control damage may break (ADR 0118).
                                        arena_sim::auras::AuraEffect::Control(_) => {
                                            spec.damage_breaks()
                                        }
                                        arena_sim::auras::AuraEffect::Stealth(_) => true,
                                        arena_sim::auras::AuraEffect::Link(link) => {
                                            link.leash.is_some()
                                        }
                                        _ => false,
                                    }
                                })
                        }
                        WireAuraRemoval::Dispelled => true,
                        // ... or a bond moves (ADR 0113).
                        // ... or an aura on one unit at a time moves (ADR
                        // 0118).
                        // ... or its bearer cancels a buff (ADR 0146),
                        // a toggle's stealth among them.
                        WireAuraRemoval::Cancelled => {
                            arena_sim::auras::cancellable(spell.into(), effect)
                                || SpellId::from(spell).spell().toggle.is_some()
                                || ends_early(spell)
                                || SpellId::from(spell).spell().one_target
                                || aura_spec(spell.into(), effect).is_some_and(|spec| {
                                    matches!(
                                        spec.effect,
                                        arena_sim::auras::AuraEffect::Link(link)
                                            if link.one_per_caster
                                    )
                                })
                        }
                        // ... or a consume takes it (ADR 0116), in a
                        // branch or a channel's completion too.
                        WireAuraRemoval::Consumed => {
                            SpellId::all().iter().any(|other| {
                                other.spell().leaves().into_iter().any(|effect| {
                                    matches!(effect, SpellEffect::ConsumeAura { spell: of, .. }
                                        if WireSpell::from(*of) == spell)
                                })
                            })
                            // ... or a cast spends a `consume` modifier
                            // (protocol 53).
                            || matches!(
                                SpellId::from(spell).spell().leaves().get(usize::from(effect)),
                                Some(SpellEffect::ModifyAbilities { modify, .. }) if modify.consume
                            )
                        }
                        WireAuraRemoval::Expired | WireAuraRemoval::Replaced => true,
                    }
            }
            Self::ControlApplied {
                actor,
                target,
                spell,
                control,
                duration_ticks,
            } => {
                valid_actor(actor)
                    && valid_actor(target)
                    && applies(spell, control)
                    && duration_ticks > 0
            }
            Self::ControlBroken {
                actor,
                target,
                spell,
                control,
                by,
            } => {
                valid_actor(actor)
                    && valid_actor(target)
                    && by.is_none_or(valid_actor)
                    && applies(spell, control)
            }
            // A root refuses displacements only.
            Self::ControlResisted {
                actor,
                target,
                spell,
                control,
                reason,
            } => {
                valid_actor(actor)
                    && valid_actor(target)
                    && applies(spell, control)
                    && reason != WireResisted::Rooted
            }
            Self::Absorbed {
                actor,
                target,
                amount,
                source,
                shield_caster,
                shield,
            } => {
                valid_actor(actor)
                    && valid_actor(target)
                    && valid_actor(shield_caster)
                    && amount > 0
                    && shields(shield)
                    && source.is_valid(false, armed(actor))
            }
            // A purge takes buffs and a cleanse debuffs (ADR 0105); a
            // removal takes crowd control, slows or damage over time
            // (ADR 0104).
            Self::Dispelled {
                actor,
                target,
                spell,
                aura_caster,
                aura,
            } => {
                valid_actor(actor)
                    && valid_actor(target)
                    && valid_actor(aura_caster)
                    && ((purges(spell) && leaves_polarity(aura, arena_sim::spells::Polarity::Buff))
                        || (dispels(spell)
                            && leaves_polarity(aura, arena_sim::spells::Polarity::Debuff))
                        || (cleanses(spell) && cleansable_spell(aura)))
            }
            // A blow that dealt nothing, or a harmful spell refused (the
            // environment's blows meet no immunity).
            Self::Immune {
                actor,
                target,
                source,
            } => {
                valid_actor(actor)
                    && valid_actor(target)
                    && source != WireSource::Environment
                    && (source.is_valid(false, armed(actor))
                        || matches!(source, WireSource::Spell(spell) if harms(spell)))
            }
            // Only a weapon blow is parried: a swing, or a weapon ability
            // that damages.
            Self::Parried {
                actor,
                target,
                source,
            } => {
                valid_actor(actor)
                    && valid_actor(target)
                    && match source {
                        WireSource::AutoAttack => armed(actor),
                        WireSource::Spell(spell) => {
                            SpellId::from(spell).is_weapon_blow() && source.is_valid(false, false)
                        }
                        WireSource::Periodic(_) | WireSource::Environment => false,
                    }
            }
            // Only a spell that moves that way, between points in bounds
            // (ADR 0106).
            Self::Displaced {
                actor,
                target,
                spell,
                kind,
                from,
                to,
            } => {
                let in_bounds = |[x, z]: [i32; 2]| ground_point_in_bounds(Position { x, z });
                valid_actor(actor)
                    && valid_actor(target)
                    && SpellId::from(spell).spell().displaces(kind.into())
                    && in_bounds(from)
                    && in_bounds(to)
            }
            // Only a spell that knocks back, pulls or teleports an enemy;
            // a root refuses only a knockback or a pull (anyone's).
            Self::DisplacementResisted {
                actor,
                target,
                spell,
                reason,
            } => {
                use arena_sim::arena::Displacement as Kind;
                let kinds: &[Kind] = if reason == WireResisted::Rooted {
                    &[Kind::Knockback, Kind::Pull]
                } else {
                    &[Kind::Knockback, Kind::Pull, Kind::Teleport]
                };
                valid_actor(actor)
                    && valid_actor(target)
                    && actor != target
                    && kinds
                        .iter()
                        .any(|&kind| SpellId::from(spell).spell().displaces(kind))
            }
            // Only a spell that raises that kind, a player raising a
            // summon (ADR 0110).
            Self::Summoned {
                actor,
                unit,
                spell,
                kind,
            } => {
                valid_actor(actor)
                    && valid_actor(unit)
                    && actor != unit
                    && !is_unit(actor)
                    && usize::from(kind) < arena_sim::spells::SummonId::count()
                    && SpellId::from(spell)
                        .spell()
                        .raises(arena_sim::spells::SummonId(kind))
            }
            Self::Despawned { actor, .. } => valid_actor(actor) && is_unit(actor),
            Self::Regrown { actor, unit } => {
                valid_actor(actor) && valid_actor(unit) && !is_unit(actor) && is_unit(unit)
            }
            // A link's move names a spell with a link, a swap's one that
            // swaps; only a guard's share names none (ADR 0113).
            Self::Transferred {
                actor,
                from,
                to,
                amount,
                kind,
                link,
            } => {
                let spell = link.map(|link| SpellId::from(link).spell());
                let links = spell.as_ref().is_some_and(|spell| {
                    spell
                        .leaves()
                        .iter()
                        .any(|effect| matches!(effect, SpellEffect::Link { .. }))
                });
                valid_actor(actor)
                    && valid_actor(from)
                    && valid_actor(to)
                    && from != to
                    && amount > 0
                    && match kind {
                        WireTransfer::Swapped => spell.is_some_and(|spell| {
                            spell
                                .leaves()
                                .iter()
                                .any(|effect| matches!(effect, SpellEffect::SwapHealth { .. }))
                        }),
                        WireTransfer::Redirected => link.is_none() || links,
                        WireTransfer::Shared | WireTransfer::Echoed | WireTransfer::Overhealed => {
                            links
                        }
                    }
            }
            // Only a spell that spreads jumps (ADR 0116).
            Self::Spread {
                actor,
                from,
                to,
                spell,
            } => {
                valid_actor(actor)
                    && valid_actor(from)
                    && valid_actor(to)
                    && from != to
                    && SpellId::from(spell).spell().spread.is_some()
            }
            // Only a spell that opens a kind opens it; only one that uses
            // a kind consumes it (ADR 0117).
            Self::Anchor {
                actor,
                kind,
                at,
                change,
            } => {
                let Some(kind) = AnchorKind::from_index(kind) else {
                    return false;
                };
                valid_actor(actor)
                    && ground_point_in_bounds(Position { x: at[0], z: at[1] })
                    && match change {
                        WireAnchorChange::Opened(spell) => {
                            SpellId::from(spell).spell().effects.iter().any(|effect| {
                                matches!(effect, SpellEffect::OpenAnchor { kind: opened, .. } if *opened == kind)
                            })
                        }
                        WireAnchorChange::Consumed(spell) => SpellId::from(spell)
                            .spell()
                            .anchor
                            .is_some_and(|rule| rule.kind == kind && rule.consume),
                        WireAnchorChange::Expired
                        | WireAnchorChange::Replaced
                        | WireAnchorChange::Dropped => true,
                    }
            }
            // Only a telegraphed area acts after a delay.
            Self::AreaResolved { actor, spell } => {
                valid_actor(actor)
                    && SpellId::from(spell)
                        .spell()
                        .area
                        .as_ref()
                        .is_some_and(|area| area.delay_ticks > 0)
            }
            Self::Died {
                actor,
                killer,
                source,
            } => {
                valid_actor(actor)
                    && killer.is_some() == source.is_some()
                    && killer.is_none_or(valid_actor)
                    && source.is_none_or(|source| source.is_valid(false, killer.is_some_and(armed)))
            }
            // An aura a death cleared (ADR 0123): one its spell leaves.
            Self::AuraCleared {
                actor,
                target,
                spell,
                effect,
                ..
            } => valid_actor(actor) && valid_actor(target) && leaves_aura(spell, effect),
            Self::Finished(result) => valid_result(result),
            Self::Rejected(_) => true,
        }
    }

    /// Translates public arena events for a spectator connection.
    /// Private per-seat rejections (`ArenaEvent::Rejected`) are never sent.
    pub fn for_spectator(event: &ArenaEvent) -> Option<Self> {
        match *event {
            ArenaEvent::Rejected { .. } => None,
            // A spectator sees every unit (ADR 0112), the fallen's auras too.
            ArenaEvent::AuraCleared {
                actor,
                target,
                spell,
                effect,
                remaining_ticks,
                concealed_from: _,
            } => Self::for_recipient(
                &ArenaEvent::AuraCleared {
                    actor,
                    target,
                    spell,
                    effect,
                    remaining_ticks,
                    concealed_from: 0,
                },
                0,
            ),
            _ => Self::for_recipient(event, 0),
        }
    }
}

impl WireEvent {
    /// Whether this tells of where a unit of `hidden` (a bitset by actor)
    /// is or what it does (ADR 0112): a jump, a cast's start, end or
    /// interruption by it, a displacement of it (which carries positions),
    /// or anything an area or ground zone did to it (a hit, heal, shield,
    /// aura, crowd control, dispel or immunity there tells that it stood
    /// inside that area), or a link it cast landing, refreshing or ending
    /// (ADR 0113), or an anchor of its opening at it or closing as it
    /// teleports there (ADR 0117). A recipient it is hidden from is not
    /// sent these;
    /// the area still acts on it, and the outcomes of its own blows and
    /// the rest of what reaches it still go to everyone, as its health
    /// does.
    pub fn reveals(&self, hidden: u64) -> bool {
        let of = |actor: u8| actor < 64 && hidden & (1 << actor) != 0;
        // A spell an area lands, its own or another's aura (ADR 0118).
        let area = |spell: WireSpell| {
            SpellId::from_index(usize::from(spell.0)).is_some_and(SpellId::lands_from_areas)
        };
        let area_source = |source: WireSource| match source {
            WireSource::Spell(spell) | WireSource::Periodic(spell) => area(spell),
            WireSource::AutoAttack | WireSource::Environment => false,
        };
        match *self {
            Self::Jumped { actor }
            | Self::CastStarted { actor, .. }
            | Self::CastCompleted { actor, .. }
            | Self::CastInterrupted { actor, .. } => of(actor),
            Self::Displaced { actor, target, .. } => of(actor) || of(target),
            Self::Hit { target, source, .. }
            | Self::Healed { target, source, .. }
            | Self::Absorbed { target, source, .. }
            | Self::Immune { target, source, .. }
            | Self::Parried { target, source, .. } => of(target) && area_source(source),
            // A link a hidden unit cast tells where its tether runs (ADR
            // 0113): its landing, refresh and end are withheld too.
            Self::AuraApplied {
                actor,
                target,
                spell,
                effect,
                ..
            }
            | Self::AuraRefreshed {
                actor,
                target,
                spell,
                effect,
                ..
            }
            | Self::AuraRemoved {
                actor,
                target,
                spell,
                effect,
                ..
            }
            // An aura a death cleared (ADR 0123) as its removal would be.
            | Self::AuraCleared {
                actor,
                target,
                spell,
                effect,
                ..
            } => {
                (of(target) && area(spell))
                    || (of(actor)
                        && SpellId::from_index(usize::from(spell.0))
                            .is_some_and(|spell| arena_sim::links::is_link_aura(spell, effect)))
            }
            Self::ControlApplied { target, spell, .. }
            | Self::ControlBroken { target, spell, .. }
            | Self::ControlResisted { target, spell, .. }
            | Self::Dispelled { target, spell, .. }
            | Self::DisplacementResisted { target, spell, .. } => of(target) && area(spell),
            // A link to a hidden unit tells nothing of it (ADR 0113).
            Self::Transferred { from, to, .. } => of(from) || of(to),
            // A jump tells where both units stand (ADR 0116).
            Self::Spread { from, to, .. } => of(from) || of(to),
            // An anchor a hidden owner opens at itself, or steps onto, is
            // where it stands (ADR 0117); its other anchor events are not.
            Self::Anchor { actor, change, .. } => {
                of(actor)
                    && match change {
                        WireAnchorChange::Opened(spell) => {
                            SpellId::from(spell).spell().effects.iter().any(|effect| {
                                matches!(
                                    effect,
                                    SpellEffect::OpenAnchor {
                                        at: arena_sim::anchors::AnchorAt::Caster,
                                        ..
                                    }
                                )
                            })
                        }
                        WireAnchorChange::Consumed(spell) => {
                            SpellId::from(spell).spell().effects.iter().any(|effect| {
                                matches!(
                                    effect,
                                    SpellEffect::Teleport {
                                        to: arena_sim::forced::TeleportTo::Anchor,
                                        ..
                                    }
                                )
                            })
                        }
                        WireAnchorChange::Expired
                        | WireAnchorChange::Replaced
                        | WireAnchorChange::Dropped => false,
                    }
            }
            Self::Finished(_)
            | Self::Rejected(_)
            | Self::Summoned { .. }
            | Self::Died { .. }
            | Self::AreaResolved { .. }
            | Self::Despawned { .. }
            | Self::Regrown { .. } => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireRejection {
    InvalidActor,
    InvalidTarget,
    InvalidMovement,
    Duplicate,
    Airborne,
    MatchOver,
    Cooldown,
    GlobalCooldown,
    AlreadyCasting,
    NotEnoughResource,
    Moving,
    Silenced,
    NotCasting,
    OutOfRange,
    LineOfSight,
    Stunned,
    Disarmed,
    /// The spell is not in the caster's class kit (ADR 0095).
    NotInKit,
    /// A ground cast's point is off the map or not open floor (ADR 0101).
    InvalidPoint,
    /// The target is an enemy that may not be targeted (ADR 0104).
    Untargetable,
    /// An immunity keeps the caster from acting (ADR 0104).
    CannotAct,
    /// A root keeps the caster from a charge, leap or dash (ADR 0106).
    Rooted,
    /// The target or point is nearer than the spell's minimum range
    /// (ADR 0106).
    TooClose,
    /// The spell needs more of the caster's summons (ADR 0110, protocol 32).
    NoSummons,
    /// The spell needs the caster's companion standing in control (ADR
    /// 0111, protocol 33).
    NoCompanion,
    /// The spell targets the caster's bond partner, and it has none (ADR
    /// 0113, protocol 36).
    NoBond,
    /// The spell needs one of the caster's ground anchors in reach, and
    /// none is (ADR 0117, protocol 38).
    NoAnchor,
    /// The round has not started: only friendly spells may be cast in its
    /// preparation phase, and no attack (ADR 0119, protocol 40).
    Preparation,
    /// A weapon's attack input where weapons do not swing (ADR 0125,
    /// protocol 42).
    NoSwings,
    /// A melee blow at an enemy the fighter does not face (ADR 0167,
    /// protocol 57).
    NotFacing,
}
impl From<WireRejection> for Rejection {
    fn from(reason: WireRejection) -> Self {
        match reason {
            WireRejection::InvalidActor => Self::InvalidActor,
            WireRejection::InvalidTarget => Self::InvalidTarget,
            WireRejection::InvalidMovement => Self::InvalidMovement,
            WireRejection::Duplicate => Self::Duplicate,
            WireRejection::Airborne => Self::Airborne,
            WireRejection::MatchOver => Self::MatchOver,
            WireRejection::Cooldown => Self::Cooldown,
            WireRejection::GlobalCooldown => Self::GlobalCooldown,
            WireRejection::AlreadyCasting => Self::AlreadyCasting,
            WireRejection::NotEnoughResource => Self::NotEnoughResource,
            WireRejection::Moving => Self::Moving,
            WireRejection::Silenced => Self::Silenced,
            WireRejection::NotCasting => Self::NotCasting,
            WireRejection::OutOfRange => Self::OutOfRange,
            WireRejection::LineOfSight => Self::LineOfSight,
            WireRejection::Stunned => Self::Stunned,
            WireRejection::Disarmed => Self::Disarmed,
            WireRejection::NotInKit => Self::NotInKit,
            WireRejection::InvalidPoint => Self::InvalidPoint,
            WireRejection::Untargetable => Self::Untargetable,
            WireRejection::CannotAct => Self::CannotAct,
            WireRejection::Rooted => Self::Rooted,
            WireRejection::TooClose => Self::TooClose,
            WireRejection::NoSummons => Self::NoSummons,
            WireRejection::NoCompanion => Self::NoCompanion,
            WireRejection::NoBond => Self::NoBond,
            WireRejection::NoAnchor => Self::NoAnchor,
            WireRejection::Preparation => Self::Preparation,
            WireRejection::NoSwings => Self::NoSwings,
            WireRejection::NotFacing => Self::NotFacing,
        }
    }
}
impl From<Rejection> for WireRejection {
    fn from(reason: Rejection) -> Self {
        match reason {
            Rejection::InvalidActor => Self::InvalidActor,
            Rejection::InvalidTarget => Self::InvalidTarget,
            Rejection::InvalidMovement => Self::InvalidMovement,
            Rejection::Duplicate => Self::Duplicate,
            Rejection::Airborne => Self::Airborne,
            Rejection::MatchOver => Self::MatchOver,
            Rejection::Cooldown => Self::Cooldown,
            Rejection::GlobalCooldown => Self::GlobalCooldown,
            Rejection::AlreadyCasting => Self::AlreadyCasting,
            Rejection::NotEnoughResource => Self::NotEnoughResource,
            Rejection::Moving => Self::Moving,
            Rejection::Silenced => Self::Silenced,
            Rejection::NotCasting => Self::NotCasting,
            Rejection::OutOfRange => Self::OutOfRange,
            Rejection::LineOfSight => Self::LineOfSight,
            Rejection::Stunned => Self::Stunned,
            Rejection::Disarmed => Self::Disarmed,
            Rejection::NotInKit => Self::NotInKit,
            Rejection::InvalidPoint => Self::InvalidPoint,
            Rejection::Untargetable => Self::Untargetable,
            Rejection::CannotAct => Self::CannotAct,
            Rejection::Rooted => Self::Rooted,
            Rejection::TooClose => Self::TooClose,
            Rejection::NoSummons => Self::NoSummons,
            Rejection::NoCompanion => Self::NoCompanion,
            Rejection::NoBond => Self::NoBond,
            Rejection::NoAnchor => Self::NoAnchor,
            Rejection::Preparation => Self::Preparation,
            Rejection::NoSwings => Self::NoSwings,
            Rejection::NotFacing => Self::NotFacing,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCode {
    VersionMismatch,
    BadTicket,
    MatchFull,
    MatchOver,
    RateLimited,
    Malformed,
    HelloTimeout,
    ServerShutdown,
    /// A newer connection with the same ticket took this seat.
    Replaced,
    /// A hub world was asked to seat the player as a class it does not
    /// offer (`Hello.class` or `SetClass`; protocol 44): one kept for custom
    /// matches (the test class), a test fixture, or one not playable yet.
    ClassNotOffered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Empty,
    Oversized,
    /// Undecodable, truncated, an unknown variant, or trailing bytes.
    Malformed,
    /// Well formed but over a field limit (ticket, welcome fields, fighters, events, result team, or combat invariants).
    OverLimit,
}

impl ClientMessage {
    pub fn encode(&self) -> Vec<u8> {
        encode(self)
    }
    pub fn decode(frame: &[u8]) -> Result<Self, DecodeError> {
        let message: Self = decode(frame, MAX_CLIENT_FRAME)?;
        match &message {
            Self::Hello {
                ticket, appearance, ..
            } if ticket.len() > MAX_TICKET
                || !appearance.as_deref().is_none_or(WireAppearance::is_valid) =>
            {
                Err(DecodeError::OverLimit)
            }
            Self::SetLook { appearance } if !appearance.is_valid() => Err(DecodeError::OverLimit),
            Self::Restyle { ticket } if ticket.len() > MAX_TICKET => Err(DecodeError::OverLimit),
            // A point exactly for a ground spell (ADR 0101).
            Self::Input(frame) if !frame.action.is_valid() => Err(DecodeError::OverLimit),
            _ => Ok(message),
        }
    }
    pub fn to_debug_json(&self) -> String {
        debug_json(self)
    }
}

fn valid_welcome(welcome: &Welcome) -> bool {
    if welcome.hub {
        return !welcome.spectator
            && welcome.team_size == 0
            && usize::from(welcome.actor) < MAX_WORLD_FIGHTERS
            && welcome.tick_rate > 0
            && welcome.round_ticks == MAX_ROUND_TICKS
            && welcome.preparation_ticks == 0;
    }
    let team_size = usize::from(welcome.team_size);
    let actor_valid = if welcome.spectator {
        welcome.actor == 0
    } else {
        usize::from(welcome.actor) < team_size * 2
    };
    (1..=MAX_FIGHTERS / 2).contains(&team_size)
        && actor_valid
        && welcome.tick_rate > 0
        && welcome.round_ticks > 0
        && welcome.round_ticks <= MAX_ROUND_TICKS
        && welcome.preparation_ticks <= MAX_PREPARATION_TICKS
}

fn valid_result(result: WireResult) -> bool {
    match result {
        WireResult::Won { team } => team <= 1,
        WireResult::Draw | WireResult::TimeLimitDraw => true,
    }
}

fn valid_snapshot(snapshot: &Snapshot) -> bool {
    let count = snapshot.fighters.len();
    if snapshot.events.len() > MAX_EVENTS {
        return false;
    }
    // Only the recipient's own fighter is sent in full (ADR 0109). A
    // summon (ADR 0110) holds nothing `conceal` hides (no cooldowns, no
    // held cast), so it is concealed as every recipient sees it, its
    // owner's included, and this stays a count of one player.
    if snapshot
        .fighters
        .iter()
        .filter(|fighter| !fighter.is_concealed())
        .count()
        > 1
    {
        return false;
    }
    // A fighter sent hidden is exactly its hidden form (ADR 0112).
    if snapshot
        .fighters
        .iter()
        .any(|fighter| fighter.hidden && !fighter.is_hidden_form())
    {
        return false;
    }
    if let Some(roster) = &snapshot.roster {
        // A hub world: no round, no scoreboard, a roster the rules could
        // have produced (the sim's own check).
        let fighters: Vec<Combatant> = snapshot
            .fighters
            .iter()
            .map(FighterState::combatant)
            .collect();
        if !(1..=MAX_WORLD_FIGHTERS).contains(&count)
            || snapshot.result.is_some()
            || snapshot.scoreboard.is_some()
            || !arena_sim::arena::valid_hub_roster(&roster.slots(), &fighters, roster.next_id)
            || snapshot
                .events
                .iter()
                .any(|item| matches!(item.event, WireEvent::Finished(_)))
        {
            return false;
        }
    } else {
        // A match: its players, then its summons (ADR 0110), the shape
        // the rules give a roster; one score a player.
        let fighters: Vec<Combatant> = snapshot
            .fighters
            .iter()
            .map(FighterState::combatant)
            .collect();
        if !(2..=MAX_MATCH_FIGHTERS).contains(&count)
            || !arena_sim::arena::valid_match_roster(&fighters)
            || !snapshot.result.is_none_or(valid_result)
        {
            return false;
        }
        if let Some(scores) = &snapshot.scoreboard
            && (snapshot.result.is_none() || scores.len() != arena_sim::arena::seats_of(&fighters))
        {
            return false;
        }
        if !fighters.iter().all(|fighter| fighter.is_valid(count))
            || !arena_sim::arena::valid_engagements(&fighters)
        {
            return false;
        }
    }
    let classes: Vec<Class> = snapshot
        .fighters
        .iter()
        .map(|fighter| fighter.class.0)
        .collect();
    let units: Vec<bool> = snapshot
        .fighters
        .iter()
        .map(|fighter| fighter.unit.is_some())
        .collect();
    let tanks: Vec<bool> = snapshot.roster.as_ref().map_or_else(Vec::new, |roster| {
        roster
            .slots
            .iter()
            .map(|slot| slot.occupant == WireOccupant::TankDummy)
            .collect()
    });
    snapshot
        .events
        .iter()
        .all(|item| item.event.is_valid_with(&classes, &units, &tanks))
}

fn valid_appearances(appearances: &[Option<WireAppearance>]) -> bool {
    let count = appearances.len();
    (2..=MAX_FIGHTERS).contains(&count)
        && count.is_multiple_of(2)
        && appearances
            .iter()
            .all(|look| look.as_ref().is_none_or(WireAppearance::is_valid))
}

fn valid_handles(handles: &[Option<Handle>]) -> bool {
    let count = handles.len();
    (2..=MAX_FIGHTERS).contains(&count)
        && count.is_multiple_of(2)
        && handles
            .iter()
            .all(|handle| handle.is_none_or(|h| h.is_valid()))
}

impl ServerMessage {
    /// [`Self::FreeCastsSpent`] for the player of `fighter`, `None` when
    /// it has spent none at a unit it may know of (none of `hidden`).
    pub fn free_casts_spent(fighter: &Combatant, hidden: &[usize]) -> Option<Self> {
        let spent: Vec<SpentFreeCast> = fighter
            .ledger
            .entries
            .iter()
            .filter(|entry| entry.mark == arena_sim::procs::Mark::FreeCast)
            .filter(|entry| !hidden.contains(&entry.other))
            .map(|entry| SpentFreeCast {
                spell: entry.spell.into(),
                target: entry.other as u8,
                ticks: entry.ticks,
            })
            .collect();
        (!spent.is_empty()).then_some(Self::FreeCastsSpent(spent))
    }

    pub fn encode(&self) -> Vec<u8> {
        encode(self)
    }
    pub fn decode(frame: &[u8]) -> Result<Self, DecodeError> {
        let message: Self = decode(frame, MAX_SERVER_FRAME)?;
        match &message {
            Self::Welcome(welcome) if !valid_welcome(welcome) => Err(DecodeError::OverLimit),
            Self::Snapshot(snapshot) if !valid_snapshot(snapshot) => Err(DecodeError::OverLimit),
            Self::Appearances(appearances) if !valid_appearances(appearances) => {
                Err(DecodeError::OverLimit)
            }
            Self::Handles(handles) if !valid_handles(handles) => Err(DecodeError::OverLimit),
            Self::Tags(tags)
                if !((2..=MAX_FIGHTERS).contains(&tags.len()) && tags.len().is_multiple_of(2)) =>
            {
                Err(DecodeError::OverLimit)
            }
            Self::Member(member) if !member.is_valid() => Err(DecodeError::OverLimit),
            Self::Cosmetics(cosmetics)
                if !((2..=MAX_FIGHTERS).contains(&cosmetics.len())
                    && cosmetics.len().is_multiple_of(2)
                    && cosmetics.iter().all(Cosmetics::is_valid)) =>
            {
                Err(DecodeError::OverLimit)
            }
            Self::MemberLeft { id: 0 } => Err(DecodeError::OverLimit),
            Self::WorldDelta(delta) if delta.body.is_empty() => Err(DecodeError::OverLimit),
            Self::Loading { loaded, ticks }
                if !(2..=MAX_FIGHTERS).contains(&loaded.len())
                    || !loaded.len().is_multiple_of(2)
                    || *ticks > MAX_COUNTDOWN_TICKS =>
            {
                Err(DecodeError::Malformed)
            }
            Self::Countdown { ticks } if !(1..=MAX_COUNTDOWN_TICKS).contains(ticks) => {
                Err(DecodeError::OverLimit)
            }
            Self::FreeCastsSpent(spent)
                if !(1..=arena_sim::procs::MAX_ENTRIES).contains(&spent.len())
                    || !spent.iter().all(|spent| spent.is_valid()) =>
            {
                Err(DecodeError::OverLimit)
            }
            _ => Ok(message),
        }
    }
    pub fn to_debug_json(&self) -> String {
        debug_json(self)
    }
}

/// Reads the protocol version from a `Hello` frame of any version, so a
/// server can answer `VersionMismatch` instead of `Malformed`. `None` when
/// the frame is not a `Hello`.
pub fn peek_hello_protocol(frame: &[u8]) -> Option<u16> {
    if frame.len() > MAX_CLIENT_FRAME {
        return None;
    }
    let (variant, rest) = postcard::take_from_bytes::<u32>(frame).ok()?;
    if variant != 0 {
        return None;
    }
    postcard::take_from_bytes::<u16>(rest)
        .ok()
        .map(|(protocol, _)| protocol)
}

/// Pre-encoded fields of one tick's [`Snapshot`] (`hash`, `result`,
/// `fighters`, `scoreboard`, `roster`, and optionally shared `events`) so a
/// server encodes them once per tick instead of once per connected seat.
/// Fighters are encoded as every recipient but their own player is sent
/// them, and a fighter with more for its own player again in full
/// (ADR 0109): a seat's frame splices its own in.
#[derive(Clone, Debug)]
pub struct EncodedSnapshotBody {
    tick: u64,
    /// Postcard bytes for `(hash, result)`, the fighter count, every
    /// fighter concealed, then `(scoreboard, roster)`, followed by `events`
    /// when `includes_events` is true.
    tail: Vec<u8>,
    /// Each fighter's byte range in `tail`, and its encoding in full when
    /// that differs.
    fighters: Vec<(std::ops::Range<usize>, Option<Vec<u8>>)>,
    includes_events: bool,
    /// The whole snapshot (empty `ack`, `queued` and, unless shared,
    /// `events`) when a fighter is stealthed (ADR 0112): a seat some enemy
    /// is hidden from gets its own [`Snapshot::view`], encoded alone.
    stealth: Option<Box<Snapshot>>,
}

impl EncodedSnapshotBody {
    /// Encodes the seat-independent fields of a tick's snapshot once.
    /// `fighters` are in full; each is concealed for everyone else.
    /// Pass `shared_events = Some(events)` when every seat receives the exact
    /// same event slice (e.g. when no per-seat rejection occurred).
    pub fn new(
        tick: u64,
        hash: u64,
        result: Option<WireResult>,
        fighters: &[FighterState],
        scoreboard: Option<&[FighterScore]>,
        roster: Option<&WireRoster>,
        shared_events: Option<&[TickEvent]>,
    ) -> Self {
        let mut tail = Vec::with_capacity(
            18 + fighters.len() * 32
                + scoreboard.map_or(0, |s| s.len() * 12 + 2)
                + roster.map_or(1, |r| r.slots.len() * 16 + 6)
                + shared_events.map_or(0, |e| e.len() * 10 + 1),
        );
        tail = postcard::to_extend(&(hash, result, fighters.len()), tail)
            .expect("snapshot head always encodes");
        let mut ranges = Vec::with_capacity(fighters.len());
        for fighter in fighters {
            let start = tail.len();
            let full = if fighter.is_concealed() {
                tail = postcard::to_extend(fighter, tail).expect("fighters always encode");
                None
            } else {
                let mut shown = fighter.clone();
                shown.conceal();
                tail = postcard::to_extend(&shown, tail).expect("fighters always encode");
                Some(postcard::to_extend(fighter, Vec::new()).expect("fighters always encode"))
            };
            ranges.push((start..tail.len(), full));
        }
        tail =
            postcard::to_extend(&(scoreboard, roster), tail).expect("snapshot body always encodes");
        let includes_events = if let Some(events) = shared_events {
            tail = postcard::to_extend(events, tail).expect("snapshot events always encode");
            true
        } else {
            false
        };
        let stealth = fighters
            .iter()
            .any(|fighter| arena_sim::stealth::is_stealthed(&fighter.auras.0))
            .then(|| {
                Box::new(Snapshot {
                    tick,
                    ack: 0,
                    queued: 0,
                    hash,
                    result,
                    fighters: fighters.to_vec(),
                    scoreboard: scoreboard.map(<[FighterScore]>::to_vec),
                    roster: roster.cloned(),
                    events: shared_events.map(<[TickEvent]>::to_vec).unwrap_or_default(),
                })
            });
        Self {
            tick,
            tail,
            fighters: ranges,
            includes_events,
            stealth,
        }
    }

    /// Produces the exact wire frame of `ServerMessage::Snapshot` for one
    /// recipient: the snapshot's [`Snapshot::view`] for `viewer` (the seat,
    /// or `None` for a spectator). When [`Self::new`] already encoded
    /// shared events, `events` is ignored.
    pub fn encode_for_seat(
        &self,
        viewer: Option<usize>,
        ack: u32,
        queued: u8,
        events: &[TickEvent],
    ) -> Vec<u8> {
        // A seat some stealthed enemy hides from (ADR 0112): its own view.
        if let (Some(snapshot), Some(seat)) = (&self.stealth, viewer)
            && snapshot.hidden_from(seat) != 0
        {
            let mut snapshot = (**snapshot).clone();
            snapshot.ack = ack;
            snapshot.queued = queued;
            if !self.includes_events {
                snapshot.events = events.to_vec();
            }
            return encode(&ServerMessage::Snapshot(snapshot.view(Some(seat))));
        }
        let extra = if self.includes_events {
            0
        } else {
            events.len() * 10 + 2
        };
        let own = viewer
            .and_then(|seat| self.fighters.get(seat))
            .and_then(|(range, full)| Some((range.clone(), full.as_deref()?)));
        let mut frame = Vec::with_capacity(
            18 + self.tail.len() + extra + own.as_ref().map_or(0, |(_, full)| full.len()),
        );
        // ServerMessage::Snapshot is variant 1, followed by tick, ack, queued.
        frame = postcard::to_extend(&(1u32, self.tick, ack, queued), frame)
            .expect("snapshot header always encodes");
        match own {
            Some((range, full)) => {
                frame.extend_from_slice(&self.tail[..range.start]);
                frame.extend_from_slice(full);
                frame.extend_from_slice(&self.tail[range.end..]);
            }
            None => frame.extend_from_slice(&self.tail),
        }
        if !self.includes_events {
            frame = postcard::to_extend(events, frame).expect("snapshot events always encode");
        }
        frame
    }
}

fn encode<T: Serialize>(message: &T) -> Vec<u8> {
    // Only allocation failure can fail here: every type is plain data.
    // Pre-sizing avoids repeated small reallocations on common frames.
    postcard::to_extend(message, Vec::with_capacity(32)).expect("protocol messages always encode")
}

fn decode<'a, T: Deserialize<'a>>(frame: &'a [u8], limit: usize) -> Result<T, DecodeError> {
    if frame.is_empty() {
        return Err(DecodeError::Empty);
    }
    if frame.len() > limit {
        return Err(DecodeError::Oversized);
    }
    match postcard::take_from_bytes(frame) {
        Ok((message, [])) => Ok(message),
        _ => Err(DecodeError::Malformed),
    }
}

fn debug_json<T: Serialize>(message: &T) -> String {
    serde_json::to_string(message).expect("protocol messages always render as JSON")
}

#[cfg(test)]
mod tests;
