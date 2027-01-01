//! What the rules report: [`ArenaEvent`], its parts, and why a command was
//! rejected or a cast interrupted.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    InvalidActor,
    InvalidTarget,
    InvalidMovement,
    /// A second command of the same kind for one actor in one tick.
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
    /// Stunned, incapacitated or feared (ADR 0064).
    Stunned,
    /// A weapon blow under a disarm (ADR 0064).
    Disarmed,
    OutOfRange,
    LineOfSight,
    /// A melee blow at an enemy the fighter does not face (ADR 0167).
    NotFacing,
    /// The spell is not in the caster's class kit (ADR 0095).
    NotInKit,
    /// A ground cast's point is off the map or not open floor (ADR 0101).
    InvalidPoint,
    /// The target is an enemy that may not be targeted (ADR 0104).
    Untargetable,
    /// An immunity keeps the fighter from acting (ADR 0104): no casts but
    /// a recast that ends it, and no jumps when it cannot move.
    CannotAct,
    /// A root stops this movement ability (ADR 0106).
    Rooted,
    /// The target or point is nearer than the spell's minimum range
    /// (ADR 0106).
    TooClose,
    /// The spell needs more of the caster's summons than it has (ADR
    /// 0110).
    NoSummons,
    /// The spell resolves through the caster's companion, which is down,
    /// has lost control or stands too far (ADR 0111).
    NoCompanion,
    /// The spell targets the caster's bond partner, and it has none (ADR
    /// 0113: Threadwalk without a Kinbond).
    NoBond,
    /// The spell needs one of the caster's anchors, and none is in reach
    /// (ADR 0117: Misplace with no Tear within 20 m of its target).
    NoAnchor,
    /// The round has not started: only friendly spells may be cast in its
    /// preparation phase, and no attack (ADR 0119).
    Preparation,
    /// The attack input of a class with a weapon where auto attacks are
    /// turned off (ADR 0125; a client's replay).
    NoSwings,
}

/// What happened to a ground anchor (ADR 0117).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorChange {
    /// `spell` opened it.
    Opened(SpellId),
    /// Its lifetime ran out.
    Expired,
    /// A newer one took its place under the cap.
    Replaced,
    /// `spell` used it up: a unit teleported onto it, or its area acted.
    Consumed(SpellId),
    /// Its owner fell (an idle anchor, the next tick), or left a hub
    /// world (every one, at once).
    Dropped,
}

/// What happened to a wall (ADR 0232).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallChange {
    /// Its cast landed: it rises.
    Raised,
    /// `by`'s blow took `amount` off it.
    Struck { by: usize, amount: u32 },
    /// That blow broke it: it falls shortly.
    Broken { by: usize },
    /// It fell, broken or its time up.
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterruptReason {
    Cancelled,
    Moved,
    Interrupted,
    Silenced,
    OutOfRange,
    LineOfSight,
    TargetDead,
    CasterDead,
    /// Stunned, incapacitated or feared mid-cast (ADR 0064).
    Stunned,
    /// Disarmed mid-cast (ADR 0064).
    Disarmed,
    /// The target became an enemy that may not be targeted (ADR 0104).
    Untargetable,
    /// The caster turned its back on a melee cast's target (ADR 0167).
    NotFacing,
}

/// Why a summon is gone without being killed (ADR 0110).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Despawn {
    /// Its lifetime ran out.
    Expired,
    /// Its owner raised one past a cap, and it was the oldest.
    Replaced,
    /// Its owner's cast spent it.
    Consumed,
    /// Its owner fell (or left).
    OwnerDied,
}

/// What dealt a hit, a heal or an absorbed blow (ADR 0096).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A spell's direct effect.
    Spell(SpellId),
    /// One pulse of the damage or healing over time a spell left as an aura.
    Periodic(SpellId),
    /// A weapon swing between casts (auto attacks, ADR 0099): only from a
    /// fighter whose class has a weapon.
    AutoAttack,
    /// The world itself (a fall, a hazard). Reserved: nothing emits it yet.
    Environment,
}

impl Source {
    /// The spell behind it, direct or over time.
    pub const fn spell(self) -> Option<SpellId> {
        match self {
            Self::Spell(spell) | Self::Periodic(spell) => Some(spell),
            Self::AutoAttack | Self::Environment => None,
        }
    }

    /// Whether it is a pulse of an over-time aura.
    pub const fn is_periodic(self) -> bool {
        matches!(self, Self::Periodic(_))
    }
}

/// Who stopped a cast with an interrupt, with which spell, and the lockout
/// it imposed: the interrupting spell's (the longest, when several stop one
/// cast), on the stopped spell's school (ADR 0107; none for a schoolless
/// spell).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interrupter {
    pub actor: usize,
    pub spell: SpellId,
    pub lockout_ticks: u32,
}

/// Why an aura left its bearer (ADR 0096). A death clears every aura of the
/// fallen without an `AuraRemoved` each: [`ArenaEvent::Died`] says it, and
/// an [`ArenaEvent::AuraCleared`] after it lists each (ADR 0123).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuraRemoval {
    /// Its time ran out.
    Expired,
    /// An effect took it: a shield strip (ADR 0103), or removing controls,
    /// slows or damage over time (ADR 0104). Dispels come with slice 1.6.
    Dispelled,
    /// Damage broke it (a control damage may break, ADR 0118), a shield
    /// drained, a stealth or a leashed link broke.
    Broken,
    /// A new aura took its slot on a bearer with every slot full.
    Replaced,
    /// It ended early (ADR 0104): its caster cast its spell again
    /// (`cancel_on_recast`), or its bearer acted with hostility
    /// (`ends_on_hostile`).
    Cancelled,
    /// Its caster's `ConsumeAura` took it, dealing what it had left at
    /// once (ADR 0116), or its bearer's cast spent it (a `consume`
    /// modifier, 2026-12-21).
    Consumed,
}

/// Why crowd control did not land (ADR 0098).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resisted {
    /// The target's diminishing returns for its kind are at the immune step.
    Diminished,
    /// The target is immune to crowd control (ADR 0104).
    Immune,
    /// A root holds the target: knockbacks and pulls do not move it (ADR
    /// 0106, changed by the user 2026-12-12). Displacements only.
    Rooted,
}

/// How a displacement moved its target (ADR 0106).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Displacement {
    Knockback,
    Pull,
    /// Instant: a teleport or a swap.
    Teleport,
    /// The caster rushing to its target along the ground.
    Charge,
    /// The caster leaping to a point or in its movement direction.
    Leap,
    /// The caster dashing in its movement direction.
    Dash,
}

impl Displacement {
    /// Its number in the state hash and on the wire.
    pub const fn index(self) -> u8 {
        match self {
            Self::Knockback => 0,
            Self::Pull => 1,
            Self::Teleport => 2,
            Self::Charge => 3,
            Self::Leap => 4,
            Self::Dash => 5,
        }
    }

    /// Whether the caster moves itself (no diminishing returns, no
    /// immunity).
    pub const fn is_own(self) -> bool {
        matches!(self, Self::Charge | Self::Leap | Self::Dash)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaEvent {
    Jumped {
        actor: usize,
    },
    Moved {
        actor: usize,
    },
    CastStarted {
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
        duration_ticks: u32,
    },
    /// Every cast that goes off, an instant one too, whatever it then hits
    /// or moves: the only sign of one that reaches nobody.
    CastCompleted {
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
    },
    /// `by` is set for an interrupt (`reason` `Interrupted`).
    CastInterrupted {
        actor: usize,
        spell: SpellId,
        reason: InterruptReason,
        by: Option<Interrupter>,
    },
    /// `damage` is this hit's own amount against the target's health before
    /// the combat phase; simultaneous hits never see each other.
    Hit {
        actor: usize,
        target: usize,
        damage: u32,
        source: Source,
        /// The blow struck critically (ADR 0168), for the combat log.
        critical: bool,
    },
    Healed {
        actor: usize,
        target: usize,
        amount: u32,
        source: Source,
        /// The heal struck critically (ADR 0168), its echoes with it.
        critical: bool,
    },
    /// `actor`'s aura from `spell`'s effect number `effect` landed on
    /// `target`, new, for `duration_ticks`.
    AuraApplied {
        actor: usize,
        target: usize,
        spell: SpellId,
        effect: u8,
        duration_ticks: u32,
    },
    /// The same caster's aura from the same spell effect landed again and
    /// starts over at `duration_ticks`.
    AuraRefreshed {
        actor: usize,
        target: usize,
        spell: SpellId,
        effect: u8,
        duration_ticks: u32,
    },
    /// `actor`'s aura left `target`.
    AuraRemoved {
        actor: usize,
        target: usize,
        spell: SpellId,
        effect: u8,
        reason: AuraRemoval,
    },
    /// Crowd control landed (or landed again): sent with the aura's own
    /// `AuraApplied` or `AuraRefreshed`.
    ControlApplied {
        actor: usize,
        target: usize,
        spell: SpellId,
        control: Control,
        duration_ticks: u32,
    },
    /// Damage from `by` broke `actor`'s crowd control on `target` early.
    ControlBroken {
        actor: usize,
        target: usize,
        spell: SpellId,
        control: Control,
        by: Option<usize>,
    },
    /// `actor`'s crowd control from `spell` did not land on `target`
    /// (ADR 0098): no aura, no `ControlApplied`.
    ControlResisted {
        actor: usize,
        target: usize,
        spell: SpellId,
        control: Control,
        reason: Resisted,
    },
    /// A shield (`shield_caster`'s `shield`) took `amount` of a blow from
    /// `actor` to `target`. Reserved: no absorbs yet (slice 1.4).
    Absorbed {
        actor: usize,
        target: usize,
        amount: u32,
        source: Source,
        shield_caster: usize,
        shield: SpellId,
    },
    /// `actor`'s `spell` removed `aura_caster`'s `aura` from `target`.
    /// Reserved: no dispels yet (slice 1.6).
    Dispelled {
        actor: usize,
        target: usize,
        spell: SpellId,
        aura_caster: usize,
        aura: SpellId,
    },
    /// `actor`'s `spell` moved `target` (ADR 0106) as `kind`: a timed move
    /// starting at `from` toward `to` (where its target stood, for a
    /// charge; walls may end it sooner), or a teleport or swap from `from`
    /// to `to`.
    Displaced {
        actor: usize,
        target: usize,
        spell: SpellId,
        kind: Displacement,
        from: Position,
        to: Position,
    },
    /// `actor`'s `spell` would have moved `target` (ADR 0106), which did
    /// not move: immune to displacement, or at the immune step of its
    /// Displacement diminishing returns.
    DisplacementResisted {
        actor: usize,
        target: usize,
        spell: SpellId,
        reason: Resisted,
    },
    /// `actor`'s `spell` raised `unit`, a summon of kind `kind` (ADR
    /// 0110).
    Summoned {
        actor: usize,
        unit: usize,
        spell: SpellId,
        kind: crate::spells::SummonId,
    },
    /// The summon `actor` is gone without being killed (ADR 0110): `why`.
    Despawned {
        actor: usize,
        why: Despawn,
    },
    /// `actor`'s companion `unit` stood up again beside it (ADR 0111): at
    /// round start it is there already, and after it was killed it regrows
    /// once its time is up.
    Regrown {
        actor: usize,
        unit: usize,
    },
    /// `actor`'s blow or harmful effect (`source`) did nothing to `target`,
    /// who is immune to it (ADR 0104): a hit, a pulse or a swing that dealt
    /// no damage, or a debuff, interrupt or strip refused. Refused crowd
    /// control is a `ControlResisted` instead.
    Immune {
        actor: usize,
        target: usize,
        source: Source,
    },
    /// `target`'s parry stance took `actor`'s weapon blow (`source`: a
    /// weapon ability or a swing) from its front, for no damage
    /// (ADR 0104).
    Parried {
        actor: usize,
        target: usize,
        source: Source,
    },
    /// `actor`'s telegraph of `spell` acted (ADR 0102): its delay ended and
    /// its effects reached the units inside it now (each as its own `Hit`,
    /// `Healed` or aura event), for a visual to flash its marker.
    AreaResolved {
        actor: usize,
        spell: SpellId,
    },
    /// A link moved part of `actor`'s blow or heal (ADR 0113): `amount`
    /// went from `from` to `to` as `kind` says, by the link of `link`
    /// (`None` for a unit's guard share). The damage or healing itself
    /// follows as the receiver's own `Hit` (credited to `actor`), `Immune`
    /// or `Healed`. A swap's `actor` is its caster: `from` lost health and
    /// `to` gained `amount`.
    Transferred {
        actor: usize,
        from: usize,
        to: usize,
        amount: u32,
        kind: crate::links::Transfer,
        link: Option<SpellId>,
    },
    /// `actor`'s strain of `spell` jumped from `from` to `to` (ADR 0116):
    /// copies of its auras there follow as `AuraApplied`.
    Spread {
        actor: usize,
        from: usize,
        to: usize,
        spell: SpellId,
    },
    /// One of `actor`'s ground anchors (ADR 0117) of `kind` at `at` opened
    /// or closed, as `change` says. Everyone sees it.
    Anchor {
        actor: usize,
        kind: crate::anchors::AnchorKind,
        at: Position,
        change: AnchorChange,
    },
    /// `actor`'s wall, `spell`'s, changed (ADR 0232).
    Wall {
        actor: usize,
        spell: SpellId,
        change: WallChange,
    },
    /// `actor` fell this tick. `killer` and `source` name the killing blow:
    /// the hit that took the last of its health, in event order.
    Died {
        actor: usize,
        killer: Option<usize>,
        source: Option<Source>,
    },
    /// `actor`'s aura from `spell`'s effect number `effect` was on `target`
    /// when it fell this tick, with `remaining_ticks` left (ADR 0123): one
    /// after `target`'s `Died` for each aura the death cleared, in the
    /// order they landed. `concealed_from` holds a bit for each enemy the
    /// fallen was hidden from (stealthed beyond its detection radius, ADR
    /// 0112) as the tick began or as it fell: those never saw its auras and
    /// are not told of them; teammates, spectators and the fallen are.
    AuraCleared {
        actor: usize,
        target: usize,
        spell: SpellId,
        effect: u8,
        remaining_ticks: u32,
        concealed_from: u64,
    },
    Finished(RoundResult),
    /// `actor` is the slot (or the actor a scripted command named) whose
    /// intent was refused, so a server can route it to that player only.
    Rejected {
        actor: usize,
        reason: Rejection,
    },
}

impl ArenaEvent {
    /// Every actor the event names (actor, target, interrupter, breaker,
    /// shield or aura caster, killer), for routing and filtering.
    pub fn actors(&self) -> [Option<usize>; 3] {
        match *self {
            Self::Jumped { actor }
            | Self::Moved { actor }
            | Self::Rejected { actor, .. }
            | Self::Despawned { actor, .. }
            | Self::Anchor { actor, .. }
            | Self::Wall {
                actor,
                change: WallChange::Raised | WallChange::Gone,
                ..
            }
            | Self::AreaResolved { actor, .. } => [Some(actor), None, None],
            Self::Wall {
                actor,
                change: WallChange::Struck { by, .. } | WallChange::Broken { by },
                ..
            } => [Some(actor), Some(by), None],
            Self::Summoned { actor, unit, .. } | Self::Regrown { actor, unit } => {
                [Some(actor), Some(unit), None]
            }
            Self::CastStarted { actor, target, .. } | Self::CastCompleted { actor, target, .. } => {
                [Some(actor), target, None]
            }
            Self::CastInterrupted { actor, by, .. } => [Some(actor), by.map(|by| by.actor), None],
            Self::Hit { actor, target, .. }
            | Self::Healed { actor, target, .. }
            | Self::AuraApplied { actor, target, .. }
            | Self::AuraRefreshed { actor, target, .. }
            | Self::AuraRemoved { actor, target, .. }
            | Self::ControlApplied { actor, target, .. }
            | Self::ControlResisted { actor, target, .. }
            | Self::Displaced { actor, target, .. }
            | Self::DisplacementResisted { actor, target, .. }
            | Self::Immune { actor, target, .. }
            | Self::Parried { actor, target, .. }
            | Self::AuraCleared { actor, target, .. } => [Some(actor), Some(target), None],
            Self::ControlBroken {
                actor, target, by, ..
            } => [Some(actor), Some(target), by],
            Self::Absorbed {
                actor,
                target,
                shield_caster,
                ..
            } => [Some(actor), Some(target), Some(shield_caster)],
            Self::Dispelled {
                actor,
                target,
                aura_caster,
                ..
            } => [Some(actor), Some(target), Some(aura_caster)],
            Self::Died { actor, killer, .. } => [Some(actor), killer, None],
            Self::Spread {
                actor, from, to, ..
            } => [Some(actor), Some(from), Some(to)],
            Self::Transferred {
                actor, from, to, ..
            } => [Some(actor), Some(from), Some(to)],
            Self::Finished(_) => [None, None, None],
        }
    }
}

/// The killing blow on `target`, who had `health` before this tick's
/// combat: the hit, in event order, that took the last of it.
///
/// Only hits take health today (health costs are never lethal). The slice
/// that adds spending health (Bloodbinder, 1.9) must keep a cost from
/// taking the last of it, or report it as a hit, so `Died` keeps its killer
/// (ADR 0096).
pub(super) fn killing_blow(
    events: &[ArenaEvent],
    target: usize,
    health: u32,
) -> Option<(usize, Source)> {
    let mut remaining = health;
    events.iter().find_map(|event| match *event {
        ArenaEvent::Hit {
            actor,
            target: hit,
            damage,
            source,
            ..
        } if hit == target && damage > 0 && remaining > 0 => {
            remaining = remaining.saturating_sub(damage);
            (remaining == 0).then_some((actor, source))
        }
        _ => None,
    })
}

/// The events for `aura` landing on `target` as `landed` says: a replaced
/// aura's removal, the aura's own, and crowd control's.
pub(super) fn push_landed(events: &mut Vec<ArenaEvent>, target: usize, aura: Aura, landed: Landed) {
    let duration_ticks = aura.remaining_ticks;
    if let Landed::Replaced(old) = landed {
        events.push(ArenaEvent::AuraRemoved {
            actor: old.caster,
            target,
            spell: old.spell,
            effect: old.effect,
            reason: AuraRemoval::Replaced,
        });
    }
    let (actor, spell, effect) = (aura.caster, aura.spell, aura.effect);
    events.push(if landed == Landed::Refreshed {
        ArenaEvent::AuraRefreshed {
            actor,
            target,
            spell,
            effect,
            duration_ticks,
        }
    } else {
        ArenaEvent::AuraApplied {
            actor,
            target,
            spell,
            effect,
            duration_ticks,
        }
    });
    if let Some(AuraEffect::Control(control)) = aura.spec().map(|spec| spec.effect) {
        events.push(ArenaEvent::ControlApplied {
            actor,
            target,
            spell,
            control,
            duration_ticks,
        });
    }
}

pub(super) fn rejection_from(error: CastError) -> Rejection {
    match error {
        CastError::CasterDead | CastError::InvalidHealth => Rejection::InvalidActor,
        CastError::NotInKit => Rejection::NotInKit,
        CastError::InvalidTarget | CastError::TargetDead => Rejection::InvalidTarget,
        CastError::Untargetable => Rejection::Untargetable,
        CastError::CannotAct => Rejection::CannotAct,
        CastError::Timing(CastStateError::AlreadyCasting) => Rejection::AlreadyCasting,
        CastError::Timing(CastStateError::SpellCooldown { .. }) => Rejection::Cooldown,
        CastError::Timing(CastStateError::GlobalCooldown { .. }) => Rejection::GlobalCooldown,
        CastError::Timing(CastStateError::PassiveSpell) => Rejection::InvalidTarget,
        CastError::Silenced => Rejection::Silenced,
        CastError::Stunned => Rejection::Stunned,
        CastError::Disarmed => Rejection::Disarmed,
        CastError::Moving => Rejection::Moving,
        CastError::OutOfRange => Rejection::OutOfRange,
        CastError::TooClose => Rejection::TooClose,
        CastError::NoLineOfSight => Rejection::LineOfSight,
        CastError::NotFacing => Rejection::NotFacing,
        CastError::InvalidPoint => Rejection::InvalidPoint,
        CastError::NotEnoughResource(_)
        | CastError::InvalidResourceCost
        | CastError::NotEnoughHealth => Rejection::NotEnoughResource,
        CastError::ConditionNotMet | CastError::StateMismatch => Rejection::InvalidTarget,
    }
}

pub(super) fn interrupt_reason_from(error: CastError) -> InterruptReason {
    match error {
        CastError::Moving => InterruptReason::Moved,
        CastError::Silenced => InterruptReason::Silenced,
        CastError::Stunned => InterruptReason::Stunned,
        CastError::Disarmed => InterruptReason::Disarmed,
        CastError::OutOfRange => InterruptReason::OutOfRange,
        CastError::NoLineOfSight => InterruptReason::LineOfSight,
        CastError::NotFacing => InterruptReason::NotFacing,
        CastError::TargetDead | CastError::InvalidTarget => InterruptReason::TargetDead,
        CastError::Untargetable => InterruptReason::Untargetable,
        CastError::CasterDead | CastError::InvalidHealth => InterruptReason::CasterDead,
        _ => InterruptReason::Cancelled,
    }
}
