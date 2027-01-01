//! Counters that grow with play (ADR 0231), counted once a tick.

use super::*;
use crate::levels::{Gain, LossEvent};
use crate::procs::{Entry, Mark};

/// A tick's finished casts, and each that took some of a resource.
type Casts<'a> = (&'a [(usize, SpellId)], &'a [(usize, SpellId, Resource)]);

impl Arena {
    /// Raises and lowers each fighter's counters (its class's `Levels`
    /// passives) by what the tick did, once its auras ran out and its
    /// resources moved: losses first, then gains, each in data order. A
    /// gain starts the counter's time over; a counter without points is
    /// gone. `completed` are the tick's finished casts, `vented` those that
    /// took some of a resource: a free cast vents nothing.
    pub(super) fn count_levels(
        &mut self,
        pre_combat: &[Combatant],
        (completed, vented): Casts,
        events: &mut Vec<ArenaEvent>,
    ) {
        for unit in 0..self.fighters.len() {
            let kit = self.fighters[unit].class_kit();
            if kit.levels.is_empty()
                || self.fighters[unit].health == 0
                || self.fighters[unit].unit.is_some()
            {
                continue;
            }
            for &spell in &kit.levels {
                self.count_level(unit, spell, pre_combat, (completed, vented), events);
            }
        }
    }

    fn count_level(
        &mut self,
        unit: usize,
        spell: SpellId,
        pre_combat: &[Combatant],
        (completed, vented): Casts,
        events: &mut Vec<ArenaEvent>,
    ) {
        let (Some(rules), Some(spec)) = (
            crate::levels::rules_of(spell),
            crate::auras::aura_spec(spell, 0),
        ) else {
            return;
        };
        let bears = |abilities: &[SpellId]| {
            (0..self.fighters.len()).any(|other| {
                self.fighters[other].health > 0
                    && friendly(&self.slots, unit, other) == Some(false)
                    && abilities.iter().any(|&of| {
                        crate::conditions::has_aura(&self.fighters[other].auras, of, Some(unit))
                    })
            })
        };
        // Whether `resource` rose to `at_least` this tick.
        let rose = |resource, at_least| {
            let held = |fighters: &[Combatant]| {
                fighters
                    .get(unit)
                    .map_or(0, |fighter| fighter.resource(resource))
            };
            held(pre_combat) < at_least && held(&self.fighters) >= at_least
        };
        let used = |abilities: &[SpellId]| {
            completed
                .iter()
                .filter(|&&(actor, of)| actor == unit && abilities.contains(&of))
                .count() as u32
        };
        let before = self.fighters[unit]
            .auras
            .iter()
            .find(|aura| aura.spell == spell && aura.caster == unit)
            .map_or(0, |aura| aura.amount);
        let mut points = before;
        for loss in &rules.lose {
            let lost = match &loss.on {
                LossEvent::RanOut { abilities, last } => {
                    events.iter().any(|event| {
                        matches!(*event, ArenaEvent::AuraRemoved {
                            actor,
                            target,
                            spell,
                            reason: AuraRemoval::Expired,
                            ..
                        } if actor == unit
                            && abilities.contains(&spell)
                            && friendly(&self.slots, unit, target) == Some(false))
                    }) && !(*last && bears(abilities))
                }
                LossEvent::Interrupted => events.iter().any(|event| {
                    matches!(*event, ArenaEvent::CastInterrupted {
                        actor,
                        reason: InterruptReason::Interrupted,
                        ..
                    } if actor == unit)
                }),
                LossEvent::Reached { resource, at_least } => rose(*resource, *at_least),
            };
            if lost {
                points = rules.after_loss(points, loss.levels);
            }
        }
        // The clocks of its gains, taken out to count and put back.
        let mut ledger = self.fighters[unit].ledger.clone();
        let mut gained = false;
        for (index, gain) in rules.gain.iter().enumerate() {
            let clock = ledger.entries.iter().position(|entry| {
                matches!(entry.mark, Mark::Kept | Mark::Vent)
                    && entry.spell == spell
                    && usize::from(entry.leaf) == index
            });
            let start = |mark, ticks| Entry {
                mark,
                spell,
                leaf: index as u8,
                caster: unit,
                other: unit,
                ticks,
                amount: 0,
            };
            match gain {
                Gain::Kept {
                    abilities,
                    every_ticks,
                } => match clock {
                    // A gap, or nothing more to gain: from the start.
                    Some(at) if points >= rules.most() || !bears(abilities) => {
                        ledger.entries.remove(at);
                    }
                    Some(at) => {
                        let left = &mut ledger.entries[at].ticks;
                        *left -= 1;
                        if *left == 0 {
                            *left = *every_ticks;
                            points = points.saturating_add(rules.per_level);
                            gained = true;
                        }
                    }
                    None if points < rules.most() && bears(abilities) => {
                        ledger.push(start(Mark::Kept, *every_ticks));
                    }
                    None => {}
                },
                Gain::Vented {
                    resource,
                    at_least,
                    within_ticks,
                    abilities,
                } => {
                    if let Some(at) = clock
                        && vented.iter().any(|&(actor, of, took)| {
                            actor == unit && took == *resource && abilities.contains(&of)
                        })
                    {
                        ledger.entries.remove(at);
                        points = points.saturating_add(rules.per_level);
                        gained = true;
                    } else if rose(*resource, *at_least) {
                        if let Some(at) = clock {
                            ledger.entries.remove(at);
                        }
                        ledger.push(start(Mark::Vent, *within_ticks));
                    }
                }
                Gain::Used { abilities } => {
                    let uses = used(abilities);
                    points = points.saturating_add(uses);
                    gained |= uses > 0;
                }
            }
        }
        let points = points.min(rules.most());
        let fighter = &mut self.fighters[unit];
        fighter.ledger = ledger;
        if gained {
            let aura = Aura {
                spell,
                effect: 0,
                caster: unit,
                // This tick's countdown is over.
                remaining_ticks: spec.duration_ticks.saturating_sub(1),
                amount: points,
            };
            let landed = fighter.auras.apply(aura);
            let aura = Aura {
                remaining_ticks: spec.duration_ticks,
                ..aura
            };
            push_landed(events, unit, aura, landed);
        } else if points == 0 && before > 0 {
            fighter
                .auras
                .remove_where(|aura| aura.spell == spell && aura.caster == unit);
            events.push(ArenaEvent::AuraRemoved {
                actor: unit,
                target: unit,
                spell,
                effect: 0,
                reason: AuraRemoval::Consumed,
            });
        } else if points != before {
            let slot = fighter
                .auras
                .iter()
                .position(|aura| aura.spell == spell && aura.caster == unit);
            if let Some(aura) = slot.and_then(|slot| fighter.auras.get_mut(slot)) {
                aura.amount = points;
            }
        }
    }
}
