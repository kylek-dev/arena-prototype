//! A scripted rules scenario for slice 1.13c (ADR 0116): in a 3v3 of the
//! melee test fixture (`test_melee`, which carries the spreading test
//! spells) unit 0 casts Test Fever on enemy 1, standing near its allies 3
//! and 5. On each of the next two pulses the strain jumps to the nearest
//! enemy without it (3, then 5), each jump granting unit 0 its Strain
//! gain of Energy, and the cap of three hosts is then full. Unit 0 then
//! casts Test Rupture on enemy 1 before the next pulse: the strain comes off it and the damage
//! its pulses had left lands at once at the consume's multiplier, while
//! 3 and 5 keep their copies. Swings are off: the subject is the strain.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check reads every amount from the data, so retuning keeps it true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, AuraRemoval, Position, Source};
use arena_sim::classes::{Class, Resource};
use arena_sim::data::GainTrigger;
use arena_sim::map::Layout;
use arena_sim::spells::{SpellEffect, SpellId, class_kit};

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Unit 0 8 m from enemy 1, its allies behind it; enemy 3 2 m from 1 and
/// enemy 5 4 m from 1 (6 m from 3), all within the strain's reach of 1.
const PLACES: [(i32, i32); 6] = [
    (0, 8_000),
    (0, 0),
    (-1_500, 9_000),
    (2_000, 0),
    (1_500, 9_000),
    (-4_000, 0),
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpreadReport {
    /// Every jump: `(tick, from, to)`.
    pub jumps: Vec<(u64, usize, usize)>,
    /// Unit 0's Energy gained over the jumps.
    pub energy: u32,
    /// Test Rupture's burst on enemy 1, and what the pulses left on it
    /// came to at the consume's multiplier just before.
    pub burst: Option<u32>,
    pub expected_burst: u32,
    /// Enemy 1's strain auras the consume took, and whether 3 and 5 still
    /// bear their copies after it.
    pub consumed: usize,
    pub others_keep: bool,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn step(
    arena: &mut Arena,
    report: &mut SpreadReport,
    commands: &[ArenaCommand],
) -> Vec<ArenaEvent> {
    let tick = arena.tick();
    let events = arena.step(commands);
    for event in &events {
        report.log.push((tick, *event));
        if let ArenaEvent::Spread {
            actor: 0, from, to, ..
        } = *event
        {
            report.jumps.push((tick, from, to));
        }
    }
    events
}

fn cast(
    arena: &mut Arena,
    report: &mut SpreadReport,
    (actor, key, target): (usize, &str, usize),
) -> Result<Vec<ArenaEvent>, String> {
    let events = step(
        arena,
        report,
        &[ArenaCommand::Cast {
            actor,
            spell: spell(key),
            target: Some(target),
        }],
    );
    match events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { actor: who, reason } if who == actor => Some(reason),
        _ => None,
    }) {
        Some(reason) => Err(format!("{key} by {actor} refused: {reason:?}")),
        None => Ok(events),
    }
}

fn infected(arena: &Arena, actor: usize) -> bool {
    arena.fighters()[actor]
        .auras
        .iter()
        .any(|aura| aura.spell == spell("test_fever") && aura.caster == 0)
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<SpreadReport, String> {
    let fever = spell("test_fever");
    let rule = fever.spell().spread.ok_or("Test Fever spreads")?;
    let mut arena = Arena::seated(layout.clone(), &[CLASS; 6]).ok_or("no 3v3 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, (x, z)) in PLACES.iter().enumerate() {
        fighters[actor].position = Position { x: *x, z: *z };
    }
    arena = Arena::restore(layout.clone(), arena.tick(), fighters, None)
        .ok_or("the placed roster is valid")?;
    arena.set_auto_attacks(false);
    let mut report = SpreadReport::default();
    // Off the pulse, so the strain first jumps a whole pulse later.
    step(&mut arena, &mut report, &[]);
    cast(&mut arena, &mut report, (0, "test_fever", 1))?;
    let energy = arena.fighters()[0].resource(Resource::Energy);
    // Two pulses.
    let every = u64::from(rule.every_ticks);
    let until = (arena.tick() / every + 2) * every + 1;
    while arena.tick() < until {
        step(&mut arena, &mut report, &[]);
    }
    report.energy = arena.fighters()[0]
        .resource(Resource::Energy)
        .saturating_sub(energy);
    // The consume: what enemy 1's strain had left, at its multiplier.
    let percent = spell("test_rupture")
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::ConsumeAura { percent, .. } => Some(percent),
            _ => None,
        })
        .ok_or("Test Rupture consumes")?;
    // The pulses left after the consume's tick (this tick's pulse lands
    // as well).
    let left = |arena: &Arena| {
        arena.fighters()[1]
            .auras
            .iter()
            .filter(|aura| aura.spell == fever && aura.caster == 0)
            .map(|aura| aura.remaining_damage())
            .find(|&damage| damage > 0)
    };
    let damage = left(&arena).ok_or("enemy 1 still bears the strain")?;
    report.expected_burst = damage * percent / 100;
    let events = cast(&mut arena, &mut report, (0, "test_rupture", 1))?;
    let rupture = Source::Spell(spell("test_rupture"));
    report.burst = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage,
                source,
                ..
            } if source == rupture => Some(damage),
            _ => None,
        })
        .nth(1);
    report.consumed = events
        .iter()
        .filter(|event| {
            matches!(event, ArenaEvent::AuraRemoved { target: 1, spell: s, reason: AuraRemoval::Consumed, .. } if *s == fever)
        })
        .count();
    report.others_keep = infected(&arena, 3) && infected(&arena, 5) && !infected(&arena, 1);
    Ok(report)
}

/// The scenario's expectations, every amount read from the data.
pub fn check(report: &SpreadReport) -> Result<(), String> {
    let fever = spell("test_fever");
    let rule = fever.spell().spread.ok_or("Test Fever spreads")?;
    let jumps: Vec<(usize, usize)> = report.jumps.iter().map(|&(_, f, t)| (f, t)).collect();
    if jumps != [(1, 3), (1, 5)] || rule.max_hosts != 3 {
        return Err(format!(
            "jumps {:?} (cap {}); expected 1 to 3, then 1 to 5",
            report.jumps, rule.max_hosts
        ));
    }
    if let Some(&(tick, ..)) = report
        .jumps
        .iter()
        .find(|&&(tick, ..)| !tick.is_multiple_of(u64::from(rule.every_ticks)))
    {
        return Err(format!("a jump off the pulse, on tick {tick}"));
    }
    let gain = class_kit(CLASS)
        .gains
        .iter()
        .filter(|gain| gain.trigger == GainTrigger::OnStrainJump)
        .map(|gain| gain.amount)
        .sum::<u32>();
    if report.energy != 2 * gain {
        return Err(format!(
            "Energy +{} over two jumps; expected +{}",
            report.energy,
            2 * gain
        ));
    }
    if report.burst != Some(report.expected_burst) || report.expected_burst == 0 {
        return Err(format!(
            "Test Rupture's burst {:?}; expected {}",
            report.burst, report.expected_burst
        ));
    }
    if report.consumed != fever.spell().leaves().len() || !report.others_keep {
        return Err(format!(
            "the consume took {} auras; 3 and 5 keep theirs and 1 none: {}",
            report.consumed, report.others_keep
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_spread_scenario_holds() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
    }
}
