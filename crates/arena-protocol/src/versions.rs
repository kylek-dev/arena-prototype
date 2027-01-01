//! The two version numbers and what each step of them changed.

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
/// 60: walls that rise in a fight (ADR 0232): `FighterState.wall` (delta
///     mask bit 26) and the `Wall` event (variant 29); the class redesign's
///     auras (ADR 0231), marks and counters among them, whose stage or
///     stored damage travels in the aura's `amount`.
/// 61: a wall is turned as it is cast (ADR 0232): `turn`, last in
///     `WireAction::CastAt` and in `WireBufferedCast`.
pub const PROTOCOL_VERSION: u16 = 61;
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
/// 77: the class redesign's rules (ADR 0231): renewal, procs with a choice,
///     marks, delayed curses and counters with levels; walls that rise in a
///     fight (ADR 0232).
/// 78: a cast at a point may turn the wall it raises (ADR 0232,
///     `CastAction::CastAt::turn`); not turned, it stands as before.
pub const RULES_VERSION: u32 = 78;
