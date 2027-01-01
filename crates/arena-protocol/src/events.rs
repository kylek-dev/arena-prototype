//! The rules' events as sent, [`WireEvent`], who may see each, and the checks
//! a decoded one must pass.

use super::*;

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
    /// zone's `Tick` rule that damages or heals (ADR 0102), or is a delayed
    /// curse's end; an aura's `on_spent` hits directly (ADR 0231). An auto attack
    /// only damages, and only from an actor whose class has a weapon
    /// (`armed`, ADR 0099).
    pub(super) fn is_valid(self, heal: bool, armed: bool) -> bool {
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
                }) || (!heal && SpellId::from(spell).spell().on_spent.is_some())
                    || (heal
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
                    SpellEffect::Mark {
                        amount, percent, ..
                    } => !heal && (*amount > 0 || *percent > 0),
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
    /// What happened to the wall `actor`'s `spell` raised (ADR 0232).
    Wall {
        actor: u8,
        spell: WireSpell,
        change: WireWallChange,
    },
}

/// What happened to a wall (ADR 0232).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireWallChange {
    Raised,
    Struck { by: u8, amount: u32 },
    Broken { by: u8 },
    Gone,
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
            ArenaEvent::Wall {
                actor: index,
                spell,
                change,
            } => Some(Self::Wall {
                actor: actor(index)?,
                spell: spell.into(),
                change: match change {
                    WallChange::Raised => WireWallChange::Raised,
                    WallChange::Struck { by, amount } => WireWallChange::Struck {
                        by: actor(by)?,
                        amount,
                    },
                    WallChange::Broken { by } => WireWallChange::Broken { by: actor(by)? },
                    WallChange::Gone => WireWallChange::Gone,
                },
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
                            // ... or a stance cast again comes off, or a
                            // counter has lost its last level (ADR 0231).
                            || aura_spec(spell.into(), effect).is_some_and(|spec| {
                                matches!(
                                    spec.effect,
                                    arena_sim::auras::AuraEffect::Stance
                                        | arena_sim::auras::AuraEffect::Levels
                                )
                            })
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
            // Only a spell that raises a wall has one, and only one with
            // health is struck (ADR 0232).
            Self::Wall {
                actor,
                spell,
                change,
            } => {
                valid_actor(actor)
                    && arena_sim::walls::rule_of(spell.into()).is_some_and(|rule| match change {
                        WireWallChange::Raised | WireWallChange::Gone => true,
                        WireWallChange::Struck { by, amount } => {
                            valid_actor(by) && by != actor && (1..=rule.health).contains(&amount)
                        }
                        WireWallChange::Broken { by } => {
                            valid_actor(by) && by != actor && rule.health > 0
                        }
                    })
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
            // Everyone sees a wall and who strikes it, as they see a unit
            // struck.
            Self::Finished(_)
            | Self::Wall { .. }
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
