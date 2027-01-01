//! The arena's anchor step (phase 4z, after the zones; ADR 0117): anchors
//! count down and expire, a fallen owner's idle anchors close, flaring
//! anchors act and close, and what this tick's casts did to anchors lands:
//! flares start, used anchors close and new anchors open, in cast order.
//! A teleport's anchor closes later, in 4c, when its unit actually moves
//! ([`consume_moved`]).
//!
//! See [`crate::anchors`] for the rules.

use super::{
    AnchorChange, ArenaEvent, Before, Combatant, Outcome, Source, area_units, queue_effects_on,
    wall_step,
};
use crate::anchors::{Anchor, AnchorKind, Flare, MAX_FIGHTER_ANCHORS};
use crate::arena::Position;
use crate::spells::{SpellEffect, SpellId};

/// Something one tick's casts did to anchors, applied in 4z in the order
/// queued. `Anchor`s are as the tick began.
#[derive(Clone, Copy, Debug)]
pub(super) enum Queued {
    /// `owner`'s `spell` opens an anchor of `kind` at `at`.
    Open {
        owner: usize,
        spell: SpellId,
        kind: AnchorKind,
        at: Position,
    },
    /// `owner`'s `spell` makes `anchor` flare: its area acts there after
    /// the delay.
    Flare {
        owner: usize,
        spell: SpellId,
        anchor: Anchor,
    },
    /// `owner`'s `spell` used `anchor` up (its area acted there).
    Consume {
        owner: usize,
        spell: SpellId,
        anchor: Anchor,
    },
}

/// Advances every fighter's anchors one tick, owner by owner: a fallen
/// owner's idle anchors close (`Dropped`); flares count down, and those
/// at 0 act, grouped by spell, then close (`Consumed`); idle anchors count
/// down and close at 0 (`Expired`).
pub(super) fn step(fighters: &mut [Combatant], before: Before, out: &mut Outcome) {
    for (owner, fighter) in fighters.iter_mut().enumerate() {
        if fighter.anchors.is_empty() {
            continue;
        }
        let fallen = fighter.health == 0;
        let mut acting: Vec<(SpellId, Position)> = Vec::new();
        let mut kept = Vec::with_capacity(fighter.anchors.len());
        for mut anchor in std::mem::take(&mut fighter.anchors) {
            let change = match anchor.flare.as_mut() {
                Some(flare) => {
                    flare.remaining_ticks = flare.remaining_ticks.saturating_sub(1);
                    if flare.remaining_ticks == 0 {
                        acting.push((flare.spell, anchor.centre));
                        Some(AnchorChange::Consumed(flare.spell))
                    } else {
                        None
                    }
                }
                None if fallen => Some(AnchorChange::Dropped),
                None => {
                    anchor.remaining_ticks = anchor.remaining_ticks.saturating_sub(1);
                    (anchor.remaining_ticks == 0).then_some(AnchorChange::Expired)
                }
            };
            match change {
                Some(change) => out.events.push(ArenaEvent::Anchor {
                    actor: owner,
                    kind: anchor.kind,
                    at: anchor.centre,
                    change,
                }),
                None => kept.push(anchor),
            }
        }
        fighter.anchors = kept;
        // Each spell's flares that end together act together: one area
        // over all of them.
        let mut spells: Vec<SpellId> = Vec::new();
        for (spell, _) in &acting {
            if !spells.contains(spell) {
                spells.push(*spell);
            }
        }
        for spell in spells {
            let centres: Vec<Position> = acting
                .iter()
                .filter(|(of, _)| *of == spell)
                .map(|(_, centre)| *centre)
                .collect();
            out.events.push(ArenaEvent::AreaResolved {
                actor: owner,
                spell,
            });
            act_around(owner, spell, &spell.spell().effects, &centres, before, out);
        }
    }
}

/// Lands what this tick's casts did to anchors (`queued`, in cast order):
/// flares start, used anchors close (`Consumed`), and new anchors open
/// (`Opened`). Past its kind's cap the owner's oldest idle anchor of the
/// kind closes (`Replaced`): the cap is raised by the owner's auras now
/// and by those `pending` (this tick's aura applications, `(target,
/// aura)`, landing in 4c), so a raise cast with the opening counts, and
/// flaring anchors (about to close) neither count nor make way. Past
/// [`MAX_FIGHTER_ANCHORS`] its oldest idle anchor of any kind closes, its
/// oldest flaring one only when none is idle.
pub(super) fn apply(
    fighters: &mut [Combatant],
    queued: Vec<Queued>,
    pending: &[(usize, crate::auras::Aura)],
    events: &mut Vec<ArenaEvent>,
) {
    for change in queued {
        match change {
            Queued::Flare {
                owner,
                spell,
                anchor,
            } => {
                let ticks = crate::anchors::flare_ticks(spell);
                if let Some(index) = position_of(&fighters[owner].anchors, anchor) {
                    fighters[owner].anchors[index].flare = Some(Flare {
                        spell,
                        remaining_ticks: ticks.max(1),
                    });
                }
            }
            Queued::Consume {
                owner,
                spell,
                anchor,
            } => close(
                fighters,
                owner,
                anchor,
                AnchorChange::Consumed(spell),
                events,
            ),
            Queued::Open {
                owner,
                spell,
                kind,
                at,
            } => {
                let def = kind.kit();
                let auras = &fighters[owner].auras;
                let cap = def.cap_where(|spell| {
                    auras.iter().any(|aura| aura.spell == spell)
                        || pending
                            .iter()
                            .any(|(target, aura)| *target == owner && aura.spell == spell)
                });
                let held = &mut fighters[owner].anchors;
                let idle_of_kind = |anchor: &Anchor| anchor.kind == kind && anchor.is_idle();
                while held.iter().filter(|anchor| idle_of_kind(anchor)).count() >= cap.max(1) {
                    let Some(oldest) = held.iter().position(idle_of_kind) else {
                        break;
                    };
                    let gone = held.remove(oldest);
                    push(events, owner, gone, AnchorChange::Replaced);
                }
                if held.len() >= MAX_FIGHTER_ANCHORS {
                    let oldest = held.iter().position(Anchor::is_idle).unwrap_or(0);
                    let gone = held.remove(oldest);
                    push(events, owner, gone, AnchorChange::Replaced);
                }
                held.push(Anchor {
                    kind,
                    centre: at,
                    remaining_ticks: def.lifetime_ticks,
                    flare: None,
                });
                events.push(ArenaEvent::Anchor {
                    actor: owner,
                    kind,
                    at,
                    change: AnchorChange::Opened(spell),
                });
            }
        }
    }
}

/// Closes `owner`'s `anchor` (as the tick began) that a unit `spell`
/// teleported onto (4c): `Consumed`, when the spell consumes and the
/// anchor is still there.
pub(super) fn consume_moved(
    fighters: &mut [Combatant],
    owner: usize,
    spell: SpellId,
    anchor: Anchor,
    events: &mut Vec<ArenaEvent>,
) {
    if spell.spell().anchor.is_some_and(|rule| rule.consume) {
        close(
            fighters,
            owner,
            anchor,
            AnchorChange::Consumed(spell),
            events,
        );
    }
}

/// Queues `effects` of `owner`'s `spell` around each of `centres` (an area
/// `AroundAnchors`, ADR 0117): the units within its radius of a centre and
/// in sight of it, each counted once by its nearest centre (the older on a
/// tie), nearest first across them all up to the area's cap; a knockback
/// or pull `Centre` is the unit's own centre.
pub(super) fn act_around(
    owner: usize,
    spell: SpellId,
    effects: &[SpellEffect],
    centres: &[Position],
    before: Before,
    out: &mut Outcome,
) {
    let Some(shape) = spell.spell().area.as_ref() else {
        return;
    };
    let placed = |centre: Position| crate::area::Placement {
        origin: centre,
        centre,
        direction: crate::area::facing_direction(0),
        first: None,
        excluded: None,
    };
    let places: Vec<_> = centres.iter().copied().map(placed).collect();
    wall_step::strike_area(owner, (spell, shape), (effects, 0), &places, before, out);
    let mut picks: Vec<(i64, usize, usize)> = Vec::new();
    for (which, &centre) in centres.iter().enumerate() {
        let placement = placed(centre);
        for unit in area_units(
            owner,
            shape,
            &placement,
            usize::MAX,
            before.pre_combat,
            (before.slots, before.layout),
        ) {
            let distance = before.pre_combat[unit].position.distance_squared(centre);
            match picks.iter_mut().find(|pick| pick.1 == unit) {
                Some(pick) if distance < pick.0 => *pick = (distance, unit, which),
                Some(_) => {}
                None => picks.push((distance, unit, which)),
            }
        }
    }
    picks.sort_by_key(|&(distance, unit, _)| (distance, unit));
    picks.truncate(usize::from(shape.max_targets));
    for (_, unit, which) in picks {
        let before = Before {
            anchor: Some(centres[which]),
            ..before
        };
        queue_effects_on(
            owner,
            spell,
            (effects, 0),
            unit,
            Source::Spell(spell),
            before,
            out,
        );
    }
}

/// Where `anchor` (as the tick began) is among `held` after this tick's
/// step: the same kind and place, idle, one tick older.
fn position_of(held: &[Anchor], anchor: Anchor) -> Option<usize> {
    held.iter().position(|now| {
        now.kind == anchor.kind
            && now.centre == anchor.centre
            && now.is_idle()
            && now.remaining_ticks.saturating_add(1) == anchor.remaining_ticks
    })
}

/// Closes `owner`'s `anchor` (as the tick began), if still held, as
/// `change` says.
fn close(
    fighters: &mut [Combatant],
    owner: usize,
    anchor: Anchor,
    change: AnchorChange,
    events: &mut Vec<ArenaEvent>,
) {
    if let Some(index) = position_of(&fighters[owner].anchors, anchor) {
        let gone = fighters[owner].anchors.remove(index);
        push(events, owner, gone, change);
    }
}

fn push(events: &mut Vec<ArenaEvent>, owner: usize, anchor: Anchor, change: AnchorChange) {
    events.push(ArenaEvent::Anchor {
        actor: owner,
        kind: anchor.kind,
        at: anchor.centre,
        change,
    });
}
