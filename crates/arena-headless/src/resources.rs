//! A scripted rules scenario for slice 1.9 (ADR 0108): in a 2v2 of the
//! melee test fixture (`test_melee`, which carries the resource test
//! spells) unit 0 alternates a Martial blow (Test Cleave) and an Alchemy
//! spell (Pulse), so the second
//! is on the beat and grants Momentum; it pays health for Test Offering on
//! its friend (unit 2), which becomes Blood and grants it Momentum; another
//! Martial spell is on the beat again; then it spends all its Momentum on
//! Test Sever, whose hit grows with what it spent. Afterwards its Blood
//! waits its full wait without a gain, then decays to nothing.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check reads every amount from the data, so retuning keeps it true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, Position, Rejection, Source};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{SpellEffect, SpellId, class_kit};

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// A metre or two apart, inside every script spell's range (even actors one
/// team, odd the other).
const PLACES: [(i32, i32); 4] = [(0, 0), (0, 1_500), (2_000, 0), (2_000, 1_500)];

/// The script: (actor, spell, target), each cast when its caster is free.
const SCRIPT: [(usize, &str, usize); 5] = [
    (0, "test_cleave", 1),
    // Another school within the window: on the beat.
    (0, "pulse", 1),
    // Paid in health; Blood, Momentum and the beat again.
    (0, "test_offering", 2),
    (0, "test_cleave", 1),
    // Everything spent.
    (0, "test_sever", 1),
];

/// How long the scenario may run before it is called stuck (30 s).
const MAX_TICKS: u64 = 30 * arena_sim::TICKS_PER_SECOND;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourcesReport {
    /// The tick each scripted cast was issued.
    pub casts: Vec<u64>,
    /// Unit 0's (tick, Momentum, Blood, health) after each tick on which
    /// one of them changed.
    pub track: Vec<(u64, u32, u32, u32)>,
    /// Unit 0's Momentum as Test Sever was cast.
    pub spent: u32,
    /// (target, damage) of Test Sever's hit.
    pub sever: Option<(usize, u32)>,
    /// (actor, reason) of each refused cast.
    pub rejected: Vec<(usize, Rejection)>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn held(arena: &Arena, resource: Resource) -> u32 {
    let slot = class_kit(CLASS)
        .slot(resource)
        .expect("the fixture's resource");
    arena.fighters()[0].resources.as_slice()[slot]
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<ResourcesReport, String> {
    let arena = Arena::seated(layout.clone(), &[CLASS; 4]).ok_or("no 2v2 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        let (x, z) = PLACES[actor];
        fighter.position = Position { x, z };
    }
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    // Swings would muddy the resources.
    arena.set_auto_attacks(false);
    let mut report = ResourcesReport {
        casts: Vec::new(),
        track: Vec::new(),
        spent: 0,
        sever: None,
        rejected: Vec::new(),
        log: Vec::new(),
    };
    let sever = SpellId::named("test_sever");
    let mut last = (
        held(&arena, Resource::Momentum),
        held(&arena, Resource::Blood),
        arena.fighters()[0].health,
    );
    while arena.tick() < MAX_TICKS {
        let tick = arena.tick();
        let next = SCRIPT.get(report.casts.len());
        if next.is_none() && last.1 == 0 && report.sever.is_some() {
            return Ok(report);
        }
        let caster = &arena.fighters()[0];
        let free = caster.gcd_remaining == 0 && caster.active_cast.is_none();
        let commands = match next {
            Some(&(actor, spell, target)) if free => {
                report.casts.push(tick);
                let spell = SpellId::named(spell);
                if spell == sever {
                    report.spent = held(&arena, Resource::Momentum);
                }
                let mut commands = Vec::new();
                // A melee blow needs its enemy in front (ADR 0167).
                if spell.spell().must_face {
                    commands.push(ArenaCommand::Face {
                        actor,
                        facing: crate::policy::heading(
                            arena.fighters()[actor].position,
                            arena.fighters()[target].position,
                        ),
                    });
                }
                commands.push(ArenaCommand::Cast {
                    actor,
                    spell,
                    target: Some(target),
                });
                commands
            }
            _ => Vec::new(),
        };
        for event in arena.step(&commands) {
            match event {
                ArenaEvent::Rejected { actor, reason } => report.rejected.push((actor, reason)),
                ArenaEvent::Hit {
                    actor: 0,
                    target,
                    damage,
                    source: Source::Spell(spell),
                    ..
                } if spell == sever => report.sever = Some((target, damage)),
                _ => {}
            }
            report.log.push((tick, event));
        }
        let now = (
            held(&arena, Resource::Momentum),
            held(&arena, Resource::Blood),
            arena.fighters()[0].health,
        );
        if now != last {
            report.track.push((tick, now.0, now.1, now.2));
            last = now;
        }
    }
    Err(format!(
        "the scenario ran past {MAX_TICKS} ticks: casts {:?}, unit 0 {:?}, sever {:?}, refused {:?}",
        report.casts, report.track, report.sever, report.rejected
    ))
}

/// Checks a report, as the module says.
pub fn check(report: &ResourcesReport) -> Result<(), String> {
    use arena_sim::data::GainTrigger;
    let kit = class_kit(CLASS);
    let spell = SpellId::named;
    if report.casts.len() != SCRIPT.len() || !report.rejected.is_empty() {
        return Err(format!(
            "{} of {} casts, refused {:?}",
            report.casts.len(),
            SCRIPT.len(),
            report.rejected
        ));
    }
    let beat = kit
        .gains
        .iter()
        .find(|rule| rule.trigger == GainTrigger::OnBeat)
        .ok_or("the fixture has a beat")?
        .amount;
    let offered = spell("test_offering")
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::GainResource { amount, .. } => Some(amount),
            _ => None,
        })
        .ok_or("the offering grants Momentum")?;
    // Three beats and the offering's gain, all spent.
    if report.spent != 3 * beat + offered {
        return Err(format!(
            "spent {}, expected three beats of {beat} and {offered}",
            report.spent
        ));
    }
    let per = spell("test_sever").spell().leaf(0).per_spent;
    if report.sever != Some((1, per * report.spent)) {
        return Err(format!(
            "sever {:?}, expected {} on unit 1",
            report.sever,
            per * report.spent
        ));
    }
    // Health paid once, never below 1, as Blood at 1 a percent.
    let max = kit.max_health;
    let cost = spell("test_offering").spell().health_cost;
    let paid = report
        .track
        .iter()
        .find(|&&(_, _, _, health)| health < max)
        .ok_or("no health paid")?;
    if paid.3 != max - cost || paid.2 != cost * 100 / max {
        return Err(format!(
            "paid {paid:?}, expected health {} and Blood {}",
            max - cost,
            cost * 100 / max
        ));
    }
    // Blood waited its full wait, then decayed to 0.
    let blood = &kit.resources[kit.slot(Resource::Blood).ok_or("Blood")?];
    let first_drop = report
        .track
        .iter()
        .find(|&&(tick, _, value, _)| tick > paid.0 && value < paid.2)
        .ok_or("Blood never decayed")?;
    if first_drop.0 - paid.0 < u64::from(blood.decay_after) {
        return Err(format!(
            "Blood decayed at tick {}, {} ticks after its gain (waits {})",
            first_drop.0,
            first_drop.0 - paid.0,
            blood.decay_after
        ));
    }
    if report.track.last().map(|&(_, _, blood, _)| blood) != Some(0) {
        return Err("Blood did not reach 0".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resources_scenario_builds_spends_pays_and_decays_as_the_rules_say() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        check(&report).unwrap();
        // Deterministic: a second run is the same.
        assert_eq!(run(&layout).unwrap(), report);
        // The check refuses a smaller hit and an early decay.
        let mut broken = report.clone();
        broken.sever = broken.sever.map(|(target, damage)| (target, damage - 1));
        assert!(check(&broken).is_err());
        let mut broken = report;
        broken.spent += 1;
        assert!(check(&broken).is_err());
    }
}
