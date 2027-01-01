//! What a player may ask for in a tick: [`ActorInput`], the scripted
//! [`ArenaCommand`]s and how a list of them fills the slots.

use super::*;

/// Whether a timed cast of `def` may last `total` ticks: from the time a
/// build with the whole budget in cast speed gives (ADR 0168) to the time
/// in the data, and a channel exactly its length. Not the caster's own
/// build alone: a hub player may change it while the cast runs on.
pub(super) fn valid_cast_total(kit: &crate::spells::ClassKit, def: &Spell, total: u32) -> bool {
    let stats = &crate::data::CombatData::embedded().rules().stats;
    let fastest = if def.channel.is_some() {
        def.cast_ticks
    } else {
        crate::formulas::hastened_ticks(
            def.cast_ticks,
            stats.points * stats.cast_speed_permille
                + crate::levels::most_cast_speed_percent(kit) * 10,
        )
    };
    (fastest..=def.cast_ticks).contains(&total)
}

/// Whether a cast of `spell` may carry `target` and `point` (ADR 0101): a
/// ground spell a point within [`MAX_GROUND_COORD`] and no unit, every
/// other spell no point.
pub fn valid_point(spell: SpellId, target: Option<usize>, point: Option<Position>) -> bool {
    match point {
        Some(point) => spell.targets_ground() && target.is_none() && ground_point_in_bounds(point),
        None => !spell.targets_ground(),
    }
}

/// [`valid_point`] for a cast in progress: a channel whose pulses stay
/// where it began (ADR 0115) holds that place as its point, its target
/// as any cast does.
pub fn valid_cast_point(spell: SpellId, target: Option<usize>, point: Option<Position>) -> bool {
    let fixed = spell
        .spell()
        .channel
        .as_ref()
        .is_some_and(|channel| !channel.follow);
    if fixed && !spell.targets_ground() {
        point.is_some_and(ground_point_in_bounds)
    } else {
        valid_point(spell, target, point)
    }
}

/// Planar movement intent. Each axis must lie in
/// `[-AXIS_LIMIT, AXIS_LIMIT]`; the rules normalize the length.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Axes {
    pub x: i16,
    pub z: i16,
}

/// One actor's combat intent for one tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastAction {
    Cast {
        spell: SpellId,
        target: Option<usize>,
    },
    /// A ground spell cast at a point on the floor (ADR 0101).
    CastAt {
        spell: SpellId,
        point: Position,
        /// How far the wall it raises is turned from standing across the
        /// aim, a binary angle (ADR 0232); other spells ignore it.
        turn: u16,
    },
    Cancel,
    /// The attack input at `target` (ADR 0125): its class's `attack`. A
    /// class with a weapon engages `target` (its swings go to it, ADR
    /// 0099), with no cast; a caster casts its basic spell at it, exactly as
    /// a [`Self::Cast`] of that spell.
    Attack {
        target: usize,
    },
}

/// One actor's intent for one tick. `None`/`false` fields are idle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActorInput {
    pub movement: Option<Axes>,
    pub facing: Option<u16>,
    pub jump: bool,
    /// Spell cast or cast cancellation for this tick.
    pub action: Option<CastAction>,
    /// Server-derived bounded target-position rewind in ticks for cast-start
    /// geometry checks (`0` = present tick only; capped at [`MAX_LAG_COMP_TICKS`]
    /// inside [`Arena::advance`]). Never carries client coordinates.
    pub rewind_ticks: u8,
    /// The sender's cast buffer for this tick's `Cast`, in ticks (capped at
    /// [`max_cast_buffer_ticks()`]; `0` = off). A cast pressed while an active
    /// cast, the GCD or its own cooldown still blocks it, ending within this
    /// many ticks, is held and validated on the tick it fires (ADR 0058).
    pub cast_buffer_ticks: u8,
    /// The unit the player has selected, or nobody (`Some(None)`): an auto
    /// attack that is on follows it, and ends with nobody selected (ADR 0099
    /// amended 2026-12-18). `None` says nothing (no input came this tick),
    /// and the auto attack stays as it was.
    pub selected: Option<Option<usize>>,
    /// Cancel the actor's own buffs of this spell (ADR 0146): a
    /// right-click on its buff. Beside the action, so a cast on the same
    /// tick still goes.
    pub cancel_aura: Option<SpellId>,
}

impl ActorInput {
    pub fn is_idle(&self) -> bool {
        self.movement.is_none()
            && self.facing.is_none()
            && !self.jump
            && self.action.is_none()
            && self.cancel_aura.is_none()
    }

    /// Commands this input carries (movement, facing, jump, action, aura
    /// cancel).
    pub fn command_count(&self) -> usize {
        usize::from(self.movement.is_some())
            + usize::from(self.facing.is_some())
            + usize::from(self.jump)
            + usize::from(self.action.is_some())
            + usize::from(self.cancel_aura.is_some())
    }

    /// The attack input at `target` (ADR 0125): its class's `attack`.
    pub fn attack(target: usize) -> Option<CastAction> {
        Some(CastAction::Attack { target })
    }

    /// A cast of the default class's basic spell ([`SpellId::attack`]) at
    /// `target`, whatever the fighter's class.
    pub fn pulse(target: usize) -> Option<CastAction> {
        Some(CastAction::Cast {
            spell: SpellId::attack(),
            target: Some(target),
        })
    }
}

/// Convenience command list for scripts and tests; [`Arena::step`] bins it
/// into per-actor [`ActorInput`] slots. A network server builds the slots
/// itself from authenticated connections and calls [`Arena::advance`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaCommand {
    /// Axes are quantized to [-1000, 1000] and normalized by the rules.
    Move {
        actor: usize,
        x: i16,
        z: i16,
    },
    Face {
        actor: usize,
        facing: u16,
    },
    /// The attack input (ADR 0125, [`CastAction::Attack`]): engages
    /// `target` for a class with a weapon, else casts the class's basic
    /// spell at it.
    Attack {
        actor: usize,
        target: usize,
    },
    Cast {
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
    },
    /// A ground spell cast at `point` (ADR 0101), its wall not turned.
    CastAt {
        actor: usize,
        spell: SpellId,
        point: Position,
    },
    CancelCast {
        actor: usize,
    },
    Jump {
        actor: usize,
    },
    /// Ends the actor's own buffs of `spell` (ADR 0146): those it may
    /// cancel ([`crate::auras::cancellable`]), whoever cast them.
    CancelAura {
        actor: usize,
        spell: SpellId,
    },
}

impl ArenaCommand {
    pub fn actor(self) -> usize {
        match self {
            Self::Move { actor, .. }
            | Self::Face { actor, .. }
            | Self::Attack { actor, .. }
            | Self::Cast { actor, .. }
            | Self::CastAt { actor, .. }
            | Self::CancelCast { actor }
            | Self::Jump { actor }
            | Self::CancelAura { actor, .. } => actor,
        }
    }
}

impl Arena {
    /// Bins a scripted command list into per-actor slots, then advances one
    /// tick. Commands naming a missing actor and second commands of a kind
    /// for the same actor are rejected first, in list order; everything else
    /// resolves exactly as [`Arena::advance`].
    pub fn step(&mut self, commands: &[ArenaCommand]) -> Vec<ArenaEvent> {
        let mut events = Vec::new();
        let count = self.fighters.len();
        let mut inputs = [ActorInput::default(); MAX_ROSTER];
        let inputs = &mut inputs[..count];
        for &command in commands {
            let actor = command.actor();
            let Some(slot) = inputs.get_mut(actor) else {
                events.push(ArenaEvent::Rejected {
                    actor,
                    reason: Rejection::InvalidActor,
                });
                continue;
            };
            let fresh = match command {
                ArenaCommand::Move { x, z, .. } => {
                    slot.movement.is_none() && {
                        slot.movement = Some(Axes { x, z });
                        true
                    }
                }
                ArenaCommand::Face { facing, .. } => {
                    slot.facing.is_none() && {
                        slot.facing = Some(facing);
                        true
                    }
                }
                ArenaCommand::Jump { .. } => {
                    !slot.jump && {
                        slot.jump = true;
                        true
                    }
                }
                ArenaCommand::Attack { target, .. } => {
                    slot.action.is_none() && {
                        slot.action = ActorInput::attack(target);
                        true
                    }
                }
                ArenaCommand::Cast { spell, target, .. } => {
                    slot.action.is_none() && {
                        slot.action = Some(CastAction::Cast { spell, target });
                        true
                    }
                }
                ArenaCommand::CastAt { spell, point, .. } => {
                    slot.action.is_none() && {
                        slot.action = Some(CastAction::CastAt {
                            spell,
                            point,
                            turn: 0,
                        });
                        true
                    }
                }
                ArenaCommand::CancelCast { .. } => {
                    slot.action.is_none() && {
                        slot.action = Some(CastAction::Cancel);
                        true
                    }
                }
                ArenaCommand::CancelAura { spell, .. } => {
                    slot.cancel_aura.is_none() && {
                        slot.cancel_aura = Some(spell);
                        true
                    }
                }
            };
            if !fresh {
                events.push(ArenaEvent::Rejected {
                    actor,
                    reason: Rejection::Duplicate,
                });
            }
        }
        events.extend(self.advance(inputs));
        events
    }
}
