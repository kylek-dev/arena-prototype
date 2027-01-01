//! What a match's events show: the server's, renumbered for this seat, and
//! those the player's own prediction already showed.

use arena_protocol::{
    TickEvent, WireAnchorChange, WireAuraRemoval, WireDespawn, WireDisplacement, WireEvent,
};
use arena_sim::arena::{Combatant, InterruptReason, Interrupter, Position, RoundResult, Source};
use arena_sim::spells::SpellId;

use crate::network::seats::SummonPlaces;
use crate::network::{Outcome, Session};

/// Something to show when the view reaches its tick, in local indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// `actor`'s `spell` opened an anchor (ADR 0117): all that tells of an
    /// instant cast that does nothing else (Score the Air). Never told of
    /// a hidden owner.
    Opened {
        actor: usize,
        spell: SpellId,
    },
    CastStarted {
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
        duration_ticks: u32,
    },
    CastCompleted {
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
    },
    CastInterrupted {
        actor: usize,
        spell: SpellId,
        reason: InterruptReason,
        by: Option<Interrupter>,
    },
    Hit {
        actor: usize,
        target: usize,
        damage: u32,
        source: Source,
        /// It struck critically (ADR 0168).
        critical: bool,
    },
    Healed {
        actor: usize,
        target: usize,
        amount: u32,
        source: Source,
        /// It struck critically (ADR 0168).
        critical: bool,
    },
    /// A shield took `amount` of a blow (ADR 0103); its hit follows.
    Absorbed {
        actor: usize,
        target: usize,
        amount: u32,
        source: Source,
    },
    Jumped {
        actor: usize,
    },
    /// An aura on `target` broke (`AuraRemoved`): a shield's shows in the
    /// blow that broke it ([`crate::spell_vfx::on_broken`]).
    Broken {
        target: usize,
        spell: SpellId,
        effect: u8,
    },
    /// `spell` used up an aura of its own on `target` (`AuraRemoved`, as
    /// `Consumed`): a stance cast off is the other one taken, and shows its
    /// emblem ([`crate::spell_vfx::on_swapped`]).
    Consumed {
        actor: usize,
        target: usize,
        spell: SpellId,
    },
    /// `actor`'s `spell` laid an aura or a control on `target` (or
    /// refreshed one), for its visual (ADR 0122); a stealth aura shows as
    /// [`Shown::Veiled`] instead. A purge that took one shows so too.
    Applied {
        actor: usize,
        target: usize,
        spell: SpellId,
        /// The aura's effect number among `spell`'s leaves; `None` for a
        /// control (its aura's own event carries it) and for a purge.
        effect: Option<u8>,
        /// Started over (`AuraRefreshed`) rather than laid.
        refreshed: bool,
    },
    /// `actor`'s `spell` took `aura_caster`'s `aura` off `target`: a purge
    /// or a cleanse that moves harm onto its caster draws it
    /// ([`crate::spell_vfx::on_dispelled`]); `aura_caster` is `None` when
    /// the view does not hold that unit.
    Dispelled {
        actor: usize,
        target: usize,
        spell: SpellId,
        aura_caster: Option<usize>,
        aura: SpellId,
    },
    /// `actor`'s strain of `spell` jumped from `from` to `to` (ADR 0116),
    /// for its thread (ADR 0127: Catching Fever).
    Spread {
        actor: usize,
        from: usize,
        to: usize,
        spell: SpellId,
    },
    /// A link moved health from `from` to `to` (ADR 0113): its pulse along
    /// the link ability's trail (ADR 0127: Kinbond, Exchanged Hearts).
    Transferred {
        from: usize,
        to: usize,
        link: Option<SpellId>,
    },
    /// `actor`'s `spell` moved `target` from `from` to `to` (ADR 0106): a
    /// `teleport` (or swap) draws its streak (ADR 0122); a timed move's
    /// trail comes from the state; the mover's instant cast flashes
    /// (ADR 0127). `actor` is `None` when it is not on this player's roster.
    Displaced {
        actor: Option<usize>,
        target: usize,
        spell: SpellId,
        teleport: bool,
        from: Position,
        to: Position,
    },
    /// A stealth aura landed on `target` (ADR 0112): its enemies drop
    /// their selection of it, near or far.
    Veiled {
        target: usize,
    },
    Finished {
        outcome: Outcome,
    },
    /// A blow or harmful effect did nothing to an immune target, or a
    /// parry stance took a weapon blow (ADR 0104).
    Avoided {
        actor: usize,
        target: usize,
        source: Source,
        parried: bool,
    },
    /// The summon `unit` rose (ADR 0110), for its rising look (ADR 0127).
    Summoned {
        unit: usize,
    },
    /// The summon `actor` is gone without being killed (ADR 0110): one
    /// its owner's cast ate flies to it (ADR 0127).
    Despawned {
        actor: usize,
        why: arena_sim::arena::Despawn,
    },
}

impl Session {
    /// Queues the combat log's copy of a snapshot's events (ADR 0123):
    /// only what the server sent this player, in local order, each control's
    /// diminishing step read from `fighters` (this snapshot's, local order).
    pub(super) fn log_events(&mut self, tick: u64, events: &[TickEvent], fighters: &[Combatant]) {
        let places = SummonPlaces::new(&self.order, usize::MAX);
        let local = |actor: u8| places.local(&self.order, usize::from(actor));
        // Each fighter's health as this tick began: the last snapshot's,
        // if it was the tick before.
        let before = match &self.log_health {
            Some((last, health)) if last.checked_add(1) == Some(tick) => health.as_slice(),
            _ => &[],
        };
        let logged: Vec<(u64, crate::combat_log::Logged)> = events
            .iter()
            .filter_map(|item| {
                crate::combat_log::from_wire(item.event, local, fighters, before)
                    .map(|logged| (item.tick, logged))
            })
            .collect();
        self.log_health = Some((tick, crate::combat_log::healths(fighters)));
        for item in logged {
            if self.logged.len() == 4 * crate::combat_log::CAPACITY {
                self.logged.pop_front();
            }
            self.logged.push_back(item);
        }
    }

    pub(super) fn local_event(&self, event: WireEvent, my_team: usize) -> Option<Shown> {
        // A summon's place keeps its number, or swaps with its pair's when
        // the local teams swap parity (ADR 0110).
        let places = SummonPlaces::new(&self.order, usize::MAX);
        let local = |actor: u8| places.local(&self.order, usize::from(actor));
        let opt_local = |actor: Option<u8>| match actor {
            None => Some(None),
            Some(a) => Some(Some(local(a)?)),
        };
        Some(match event {
            WireEvent::CastStarted {
                actor,
                spell,
                target,
                duration_ticks,
            } => Shown::CastStarted {
                actor: local(actor)?,
                spell: spell.into(),
                target: opt_local(target)?,
                duration_ticks,
            },
            WireEvent::CastCompleted {
                actor,
                spell,
                target,
            } => Shown::CastCompleted {
                actor: local(actor)?,
                spell: spell.into(),
                target: opt_local(target)?,
            },
            WireEvent::CastInterrupted {
                actor,
                spell,
                reason,
                by,
            } => Shown::CastInterrupted {
                actor: local(actor)?,
                spell: spell.into(),
                reason: reason.into(),
                by: match by {
                    None => None,
                    Some(by) => Some(by.interrupter(local)?),
                },
            },
            WireEvent::Hit {
                actor,
                target,
                damage,
                source,
                critical,
            } => Shown::Hit {
                actor: local(actor)?,
                target: local(target)?,
                damage,
                source: source.into(),
                critical,
            },
            WireEvent::Healed {
                actor,
                target,
                amount,
                source,
                critical,
            } => Shown::Healed {
                actor: local(actor)?,
                target: local(target)?,
                amount,
                source: source.into(),
                critical,
            },
            WireEvent::Absorbed {
                actor,
                target,
                amount,
                source,
                ..
            } => Shown::Absorbed {
                actor: local(actor)?,
                target: local(target)?,
                amount,
                source: source.into(),
            },
            WireEvent::Immune {
                actor,
                target,
                source,
            } => Shown::Avoided {
                actor: local(actor)?,
                target: local(target)?,
                source: source.into(),
                parried: false,
            },
            WireEvent::Parried {
                actor,
                target,
                source,
            } => Shown::Avoided {
                actor: local(actor)?,
                target: local(target)?,
                source: source.into(),
                parried: true,
            },
            WireEvent::Jumped { actor } => Shown::Jumped {
                actor: local(actor)?,
            },
            WireEvent::AuraApplied {
                target,
                spell,
                effect,
                ..
            } if arena_sim::stealth::is_stealth_aura(spell.into(), effect) => Shown::Veiled {
                target: local(target)?,
            },
            WireEvent::AuraRefreshed {
                actor,
                target,
                spell,
                effect,
                ..
            } => Shown::Applied {
                actor: local(actor)?,
                target: local(target)?,
                spell: spell.into(),
                effect: Some(effect),
                refreshed: true,
            },
            WireEvent::AuraApplied {
                actor,
                target,
                spell,
                effect,
                ..
            } => Shown::Applied {
                actor: local(actor)?,
                target: local(target)?,
                spell: spell.into(),
                effect: Some(effect),
                refreshed: false,
            },
            WireEvent::ControlApplied {
                actor,
                target,
                spell,
                ..
            } => Shown::Applied {
                actor: local(actor)?,
                target: local(target)?,
                spell: spell.into(),
                effect: None,
                refreshed: false,
            },
            WireEvent::Dispelled {
                actor,
                target,
                spell,
                aura_caster,
                aura,
            } if crate::spell_vfx::purges(spell.into())
                || crate::spell_vfx::transfers(spell.into()) =>
            {
                Shown::Dispelled {
                    actor: local(actor)?,
                    target: local(target)?,
                    spell: spell.into(),
                    aura_caster: local(aura_caster),
                    aura: aura.into(),
                }
            }
            WireEvent::Spread {
                actor,
                from,
                to,
                spell,
            } => Shown::Spread {
                actor: local(actor)?,
                from: local(from)?,
                to: local(to)?,
                spell: spell.into(),
            },
            WireEvent::Transferred { from, to, link, .. } => Shown::Transferred {
                from: local(from)?,
                to: local(to)?,
                link: link.map(SpellId::from),
            },
            WireEvent::Displaced {
                actor,
                target,
                spell,
                kind,
                from,
                to,
            } => Shown::Displaced {
                actor: local(actor),
                target: local(target)?,
                spell: spell.into(),
                teleport: kind == WireDisplacement::Teleport,
                from: Position {
                    x: from[0],
                    z: from[1],
                },
                to: Position { x: to[0], z: to[1] },
            },
            WireEvent::AuraRemoved {
                target,
                spell,
                effect,
                reason: WireAuraRemoval::Broken,
                ..
            } => Shown::Broken {
                target: local(target)?,
                spell: spell.into(),
                effect,
            },
            WireEvent::AuraRemoved {
                actor,
                target,
                spell,
                reason: WireAuraRemoval::Consumed,
                ..
            } => Shown::Consumed {
                actor: local(actor)?,
                target: local(target)?,
                spell: spell.into(),
            },
            WireEvent::Summoned { unit, .. } => Shown::Summoned { unit: local(unit)? },
            WireEvent::Anchor {
                actor,
                change: WireAnchorChange::Opened(spell),
                ..
            } => Shown::Opened {
                actor: local(actor)?,
                spell: spell.into(),
            },
            WireEvent::Despawned { actor, why } => Shown::Despawned {
                actor: local(actor)?,
                why: match why {
                    WireDespawn::Expired => arena_sim::arena::Despawn::Expired,
                    WireDespawn::Replaced => arena_sim::arena::Despawn::Replaced,
                    WireDespawn::Consumed => arena_sim::arena::Despawn::Consumed,
                    WireDespawn::OwnerDied => arena_sim::arena::Despawn::OwnerDied,
                },
            },
            WireEvent::Finished(result) => Shown::Finished {
                outcome: match RoundResult::from(result) {
                    RoundResult::Won { team } if team == my_team => Outcome::Won,
                    RoundResult::Won { .. } => Outcome::Lost,
                    RoundResult::Draw => Outcome::Draw,
                    RoundResult::TimeLimitDraw => Outcome::TimeLimitDraw,
                },
            },
            // Auras show in the fighters' state; the HUD has no use for
            // these events yet (ADR 0096).
            WireEvent::Rejected(_)
            | WireEvent::AuraRemoved { .. }
            | WireEvent::ControlBroken { .. }
            | WireEvent::ControlResisted { .. }
            | WireEvent::Dispelled { .. }
            // Moves show in the fighters' positions (ADR 0106).
            | WireEvent::DisplacementResisted { .. }
            // Summons show in the roster (ADR 0110); their rising and
            // their eating are drawn above.
            | WireEvent::Regrown { .. }
            // Anchors, and walls (ADR 0232), show in their owners' state
            // (ADR 0117), and why one
            // went is left unsaid (ADR 0136).
            | WireEvent::Anchor { .. }
            | WireEvent::Wall { .. }
            | WireEvent::AreaResolved { .. }
            // Deaths and the auras they clear go to the combat log
            // (ADR 0123).
            | WireEvent::Died { .. }
            | WireEvent::AuraCleared { .. } => return None,
        })
    }

    /// The free casts this player spent (ADR 0114) as its ledger would
    /// hold them at `tick`: the client puts them on its rebuilt fighter,
    /// so the rules' own query ([`Arena::is_free_cast`]) and checks see a
    /// spent one as the server does.
    pub fn spent_free_casts(&self, tick: u64) -> Vec<arena_sim::procs::Entry> {
        self.free_spent
            .iter()
            .filter(|&&(_, _, ends)| ends > tick)
            .map(|&(spell, target, ends)| arena_sim::procs::Entry {
                mark: arena_sim::procs::Mark::FreeCast,
                spell,
                leaf: 0,
                caster: target,
                other: target,
                ticks: u32::try_from(ends - tick)
                    .unwrap_or(u32::MAX)
                    .min(arena_sim::data::ticks(arena_sim::data::MAX_TIME_MS)),
                amount: 0,
            })
            .collect()
    }
}

/// Whether an event starts or ends the local player's own cast bar. An
/// instant cast has none: its completion shows with what it did, on the
/// same tick, or its flash and sound would play twice.
pub(super) fn own_cast_event(event: Shown) -> bool {
    match event {
        Shown::CastStarted { actor: 0, .. } | Shown::CastInterrupted { actor: 0, .. } => true,
        Shown::CastCompleted {
            actor: 0, spell, ..
        } => spell.spell().cast_ticks > 0,
        _ => false,
    }
}

/// The local indices (as bits) of the fighters `events` teleported or
/// swapped (`Displaced` of kind `Teleport`, ADR 0106), by `local` from the
/// server's actor; a timed move eases instead.
pub(super) fn teleported(events: &[TickEvent], local: impl Fn(usize) -> Option<usize>) -> u64 {
    events
        .iter()
        .filter_map(|event| match event.event {
            WireEvent::Displaced {
                target,
                kind: WireDisplacement::Teleport,
                ..
            } => local(usize::from(target)),
            _ => None,
        })
        .filter(|&index| index < 64)
        .fold(0, |bits, index| bits | (1 << index))
}

/// Takes the free casts the server told of, their units in local numbering
/// (one whose unit is gone is dropped).
pub(super) fn told_free_casts(
    told: &mut Vec<(SpellId, usize, u64)>,
    local: impl Fn(usize) -> Option<usize>,
) -> Vec<(SpellId, usize, u64)> {
    std::mem::take(told)
        .into_iter()
        .filter_map(|(spell, target, ends)| Some((spell, local(target)?, ends)))
        .collect()
}

/// Keeps the free casts spent at `tick` in `kept` and forgets those whose
/// aura has ended.
pub(super) fn note_free_casts(
    kept: &mut Vec<(SpellId, usize, u64)>,
    tick: u64,
    spent: Vec<(SpellId, usize, u64)>,
) {
    kept.retain(|&(_, _, ends)| ends > tick);
    kept.extend(spent);
    // A ledger holds no more (ADR 0114); the oldest go first.
    let excess = kept.len().saturating_sub(arena_sim::procs::MAX_ENTRIES);
    kept.drain(..excess);
}

/// The free casts (ADR 0114) the local player (local 0) spent in a tick,
/// as (spell, local target, the tick after the target's aura ends): the
/// server's ledger is in no snapshot. A `free_at_aura` spell the player cast
/// (seen by its teleport: Shadeslip, the only one) that left its cooldown
/// where it was was free, since a free cast neither waits for the
/// cooldown nor starts it (ADR 0114 amended 2026-12-16); it spent the free
/// cast at the unit bearing the player's aura (Shade Pact holds one at a
/// time). `before` is the player's fighter on the tick before: with none
/// (a gap, or the first snapshot) nothing is recorded, as the evidence is
/// not certain then. With it, a cast that kept the cooldown where it was
/// (ready, or cooling down: an ordinary cast could not have been made) was
/// free; an ordinary one restarts it from its full length.
pub(super) fn free_casts_spent(
    tick: u64,
    events: &[TickEvent],
    fighters: &[Combatant],
    before: Option<&Combatant>,
    local: impl Fn(usize) -> Option<usize>,
) -> Vec<(SpellId, usize, u64)> {
    let mut spent = Vec::new();
    let Some(own) = fighters.first() else {
        return spent;
    };
    for event in events {
        let WireEvent::Displaced { actor, spell, .. } = event.event else {
            continue;
        };
        let spell = SpellId::from(spell);
        let Some(aura) = spell.spell().free_at_aura else {
            continue;
        };
        if local(usize::from(actor)) != Some(0) {
            continue;
        }
        let Some(before) = before else {
            continue;
        };
        if own.cooldown_remaining(spell) > before.cooldown_remaining(spell) {
            continue;
        }
        for (target, fighter) in fighters.iter().enumerate() {
            for held in fighter
                .auras
                .iter()
                .filter(|held| held.spell == aura && held.caster == 0)
            {
                // A tick to spare: the server marks it as the cast
                // resolves, before this tick's count down.
                spent.push((spell, target, tick + u64::from(held.remaining_ticks) + 1));
            }
        }
    }
    spent
}

/// Whether `events` teleported the local player (local 0, by `local` from
/// the server's actor) with a spell that turns it toward its target
/// (Shadeslip, ADR 0106).
pub(super) fn turned_own(events: &[TickEvent], local: impl Fn(usize) -> Option<usize>) -> bool {
    events.iter().any(|event| match event.event {
        WireEvent::Displaced {
            target,
            spell,
            kind: WireDisplacement::Teleport,
            ..
        } => local(usize::from(target)) == Some(0) && SpellId::from(spell).teleport_faces_target(),
        _ => false,
    })
}
