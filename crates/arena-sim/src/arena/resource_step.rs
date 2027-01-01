//! Resources (ADR 0108) once everything else of a tick's combat has landed.

use super::*;

impl Arena {
    /// The tick's resource step (ADR 0108), after its damage, healing,
    /// auras, removals and moves: each spell completed moves its caster's
    /// beat (on the beat when it answers another school in time), an
    /// interrupt breaks the beat, the gain rules read the tick's events,
    /// those gains and the spells' own `GainResource` effects land on the
    /// living scaled by their `ResourceRates` auras, and each waiting decay
    /// whose event came starts its wait over.
    pub(super) fn resource_step(
        &mut self,
        pre_combat: &[Combatant],
        events: &[ArenaEvent],
        spell_gains: &[(usize, Resource, u32)],
        (paid, completed, blows, pet_deaths): (
            &[crate::resources::Paid],
            &[crate::resources::Completion],
            &[crate::resources::Blow],
            &[crate::resources::PetDeath],
        ),
        (ambushes, from_behind, swapped): (
            &[crate::resources::Completion],
            &[crate::resources::Completion],
            &[crate::resources::Paid],
        ),
    ) {
        use crate::data::DecayWhen;
        let mut beats = Vec::new();
        for &(actor, spell) in completed {
            let fighter = &mut self.fighters[actor];
            let window = fighter.class_kit().beat_window;
            let (on_beat, beat) = crate::resources::step_beat(fighter.tempo.beat, spell, window);
            fighter.tempo.beat = beat;
            if on_beat {
                beats.push((actor, spell));
            }
        }
        for event in events {
            if let ArenaEvent::CastInterrupted {
                actor,
                reason: InterruptReason::Interrupted,
                ..
            } = *event
            {
                self.fighters[actor].tempo.beat = None;
            }
        }
        let slots = &self.slots;
        let friendly_to = |a: usize, b: usize| friendly(slots, a, b);
        let facts = crate::resources::TickFacts {
            before: pre_combat,
            friendly: &friendly_to,
            paid,
            completed,
            beats: &beats,
            blows,
            pet_deaths,
            ambushes,
            from_behind,
            swapped,
        };
        let earned = crate::resources::earned(events, &facts);
        let mut gained = [[false; MAX_RESOURCES]; MAX_ROSTER];
        let spell_gains = spell_gains.iter().filter_map(|&(unit, resource, amount)| {
            let slot = self.fighters.get(unit)?.class_kit().slot(resource)?;
            Some(crate::resources::Earned {
                unit,
                slot,
                amount,
                per_second: None,
            })
        });
        let spell_gains: Vec<_> = spell_gains.collect();
        let bearing = bearing_gains(&mut self.fighters, &self.slots);
        for gain in earned.into_iter().chain(bearing).chain(spell_gains) {
            let fighter = &mut self.fighters[gain.unit];
            if fighter.health == 0 {
                continue;
            }
            let Some(kit) = fighter.class_kit().resources.get(gain.slot) else {
                continue;
            };
            // A capped rule grants what is left of its second (ADR 0114).
            let base = match gain.per_second {
                Some(cap) => {
                    let window = &mut fighter.ledger.window[gain.slot];
                    let room = cap.saturating_sub(*window).min(gain.amount);
                    *window = window.saturating_add(room);
                    room
                }
                None => gain.amount,
            };
            let amount = crate::auras::rated(base, fighter.auras.gain_percent(kit.resource));
            if amount > 0 {
                effects::gain_resource(
                    &mut fighter.resources.as_mut_slice()[gain.slot],
                    kit.max,
                    amount,
                );
                gained[gain.unit][gain.slot] = true;
            }
        }
        // Who dealt damage to an enemy, and who took damage from one.
        let mut dealt = [false; MAX_ROSTER];
        // Who struck one: a swing or a spell, not a pulse (ADR 0231).
        let mut struck = [false; MAX_ROSTER];
        let mut taken = [false; MAX_ROSTER];
        // Crowd control given or taken (ADR 0112); not resource decay's.
        let mut controlled = [false; MAX_ROSTER];
        for event in events {
            match *event {
                ArenaEvent::Hit {
                    actor,
                    target,
                    source,
                    ..
                } if friendly(&self.slots, actor, target) == Some(false) => {
                    dealt[actor] = true;
                    struck[actor] |= !matches!(source, Source::Periodic(_));
                    taken[target] = true;
                }
                ArenaEvent::ControlApplied { actor, target, .. }
                    if friendly(&self.slots, actor, target) == Some(false) =>
                {
                    controlled[actor] = true;
                    controlled[target] = true;
                }
                _ => {}
            }
        }
        // What a summon or companion does and suffers holds its owner in
        // combat too (ADR 0191); its owner's resource decay reads only its
        // own blows.
        let player = |unit: usize| self.fighters[unit].unit.map_or(unit, |unit| unit.owner);
        let mut fighting = [false; MAX_ROSTER];
        for unit in 0..self.fighters.len() {
            if dealt[unit] || taken[unit] || controlled[unit] {
                fighting[player(unit)] = true;
            }
        }
        // Healing or strengthening a friend in combat (ADR 0191): the
        // helper stays in combat as long as the friend does, so two healers
        // never hold each other there.
        let helped: Vec<(usize, usize)> = events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::Healed { actor, target, .. }
                | ArenaEvent::AuraApplied { actor, target, .. }
                | ArenaEvent::AuraRefreshed { actor, target, .. }
                    if friendly(&self.slots, actor, target) == Some(true) =>
                {
                    Some((player(actor), player(target)))
                }
                _ => None,
            })
            .filter(|(helper, friend)| helper != friend)
            .collect();
        let combat_ticks = crate::resources::combat_ticks();
        for (unit, fighter) in self.fighters.iter_mut().enumerate() {
            // A player's fighter is in combat a while after a blow or
            // crowd control given or taken (ADR 0112).
            if fighting[unit] && fighter.unit.is_none() && fighter.health > 0 {
                fighter.tempo.combat = combat_ticks;
            }
            let class = fighter.class;
            for (slot, kit) in fighter.class_kit().resources.iter().enumerate() {
                let restart = match kit.decay_when {
                    DecayWhen::Always => false,
                    DecayWhen::NoGain => gained[unit][slot],
                    DecayWhen::NoDamageDealt => dealt[unit],
                    DecayWhen::NoBlowDealt => struck[unit],
                    DecayWhen::OutOfCombat => dealt[unit] || taken[unit],
                    DecayWhen::NoSpellCompleted => {
                        completed.iter().any(|&(actor, _)| actor == unit)
                    }
                };
                if restart {
                    fighter.tempo.restart(class, slot);
                }
            }
        }
        for (helper, friend) in helped {
            let left = self.fighters[friend].tempo.combat;
            let helper = &mut self.fighters[helper];
            if helper.unit.is_none() && helper.health > 0 {
                helper.tempo.combat = helper.tempo.combat.max(left);
            }
        }
    }
}

/// Most of a fighter's ledger its `OnBearing` clocks take: one more drops
/// the clock of an enemy that bears nothing now, else waits.
const MAX_BEARING: usize = crate::procs::MAX_ENTRIES / 2;

/// What the `OnBearing` rules grant this tick (ADR 0231): each living
/// enemy bearing the fighter's aura of a rule's `abilities`, after this
/// tick's auras landed, moves that rule's clock for it on by a tick, and
/// each full `every_ms` grants. A clock whose enemy bears none stands
/// still; one whose enemy falls is gone.
fn bearing_gains(fighters: &mut [Combatant], slots: &[Slot]) -> Vec<crate::resources::Earned> {
    use crate::procs::{Entry, Mark};
    let mut out = Vec::new();
    for unit in 0..fighters.len() {
        let gains = &fighters[unit].class_kit().gains;
        if fighters[unit].health == 0
            || !gains
                .iter()
                .any(|rule| rule.trigger == crate::data::GainTrigger::OnBearing)
        {
            continue;
        }
        let mut ledger = std::mem::take(&mut fighters[unit].ledger);
        ledger.entries.retain(|entry| {
            entry.mark != Mark::Bearing
                || fighters
                    .get(entry.other)
                    .is_some_and(|other| other.health > 0)
        });
        for (index, rule) in gains.iter().enumerate() {
            if rule.trigger != crate::data::GainTrigger::OnBearing
                || !crate::resources::applies(rule, &fighters[unit])
            {
                continue;
            }
            let bears = |other: usize| {
                rule.abilities.iter().any(|&spell| {
                    crate::conditions::has_aura(&fighters[other].auras, spell, Some(unit))
                })
            };
            for (other, fighter) in fighters.iter().enumerate() {
                if fighter.health == 0
                    || friendly(slots, unit, other) != Some(false)
                    || !bears(other)
                {
                    continue;
                }
                let clock = ledger.entries.iter().position(|entry| {
                    entry.mark == Mark::Bearing
                        && usize::from(entry.leaf) == index
                        && entry.other == other
                });
                if let Some(at) = clock {
                    let left = &mut ledger.entries[at].ticks;
                    *left -= 1;
                    if *left == 0 {
                        *left = rule.every_ticks;
                        out.push(crate::resources::Earned {
                            unit,
                            slot: rule.slot,
                            amount: rule.amount,
                            per_second: rule.per_second,
                        });
                    }
                    continue;
                }
                let held = ledger
                    .entries
                    .iter()
                    .filter(|entry| entry.mark == Mark::Bearing)
                    .count();
                if held >= MAX_BEARING {
                    let idle = ledger
                        .entries
                        .iter()
                        .position(|entry| entry.mark == Mark::Bearing && !bears(entry.other));
                    let Some(idle) = idle else { continue };
                    ledger.entries.remove(idle);
                }
                ledger.push(Entry {
                    mark: Mark::Bearing,
                    spell: rule.abilities[0],
                    leaf: index as u8,
                    caster: unit,
                    other,
                    ticks: rule.every_ticks,
                    amount: 0,
                });
            }
        }
        fighters[unit].ledger = ledger;
    }
    out
}
