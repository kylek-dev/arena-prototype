//! A scripted rules scenario for slice 1.13b (ADR 0115): in a 2v2 of the
//! melee test fixture (`test_melee`, which carries the channel test
//! spells) unit 0 channels Test Millwheel at enemy 1 and its ally 2
//! channels Test Floodtide, then the shared bot policy drives both for the
//! channels' whole length (the enemies stand by; unit 0 starts hurt). The policy presses
//! nothing while its fighter casts, so neither channel is broken: every
//! Millwheel pulse strikes enemy 1, every Floodtide pulse heals unit 0,
//! and Floodtide's completion cleanses unit 0's poison and grants its
//! Energy. Then a press of Test Draught ends a second Millwheel early and
//! a walking unit 0 completes the Draught. Swings are off: the subject is
//! channels alone.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check reads every count from the data, so retuning keeps it true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, InterruptReason, Position};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::SpellId;

use crate::policy::{Memory, Rng};

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Unit 0 beside enemy 1, its ally 2 just behind it, enemy 3 well away.
const PLACES: [(i32, i32); 4] = [(0, 0), (0, 2_000), (0, -2_000), (12_000, 9_000)];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChannelsReport {
    /// Millwheel pulses that struck enemy 1, and whether it completed.
    pub millwheel_pulses: u32,
    pub millwheel_completed: bool,
    /// Floodtide pulses that healed unit 0, whether it completed, whether
    /// unit 0's poison came off and the Energy its completion granted.
    pub floodtide_heals: u32,
    pub floodtide_completed: bool,
    pub cleansed: bool,
    pub energy: u32,
    /// How each channel or cast of units 0 and 2 ended early, if any,
    /// while the bots drove them.
    pub broken: Vec<(usize, InterruptReason)>,
    /// The second Millwheel's end when Test Draught was pressed, and
    /// whether the walking Draught completed.
    pub pressed: Option<InterruptReason>,
    pub draught_completed: bool,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn step(
    arena: &mut Arena,
    report: &mut ChannelsReport,
    commands: &[ArenaCommand],
) -> Vec<ArenaEvent> {
    let tick = arena.tick();
    let events = arena.step(commands);
    for event in &events {
        report.log.push((tick, *event));
    }
    events
}

/// Restores `arena` with `change` made to its fighters.
fn edit(
    arena: &mut Arena,
    layout: &Layout,
    change: impl FnOnce(&mut Vec<arena_sim::arena::Combatant>),
) -> Result<(), String> {
    let mut fighters = arena.fighters().to_vec();
    change(&mut fighters);
    *arena = Arena::restore(layout.clone(), arena.tick(), fighters, None)
        .ok_or("the edited roster is valid")?;
    arena.set_auto_attacks(false);
    Ok(())
}

fn cast(
    arena: &mut Arena,
    report: &mut ChannelsReport,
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

fn completed(events: &[ArenaEvent], actor: usize, key: &str) -> bool {
    events.iter().any(|event| {
        matches!(*event, ArenaEvent::CastCompleted { actor: who, spell: s, .. }
            if who == actor && s == spell(key))
    })
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<ChannelsReport, String> {
    let mut arena = Arena::seated(layout.clone(), &[CLASS; 4]).ok_or("no 2v2 of the fixture")?;
    edit(&mut arena, layout, |fighters| {
        for (actor, (x, z)) in PLACES.iter().enumerate() {
            fighters[actor].position = Position { x: *x, z: *z };
        }
        fighters[0].set_resource(Resource::Momentum, 100);
        // Hurt enough that every Floodtide pulse heals.
        fighters[0].health /= 2;
    })?;
    let mut report = ChannelsReport::default();
    // Enemy 1 poisons unit 0, then the two channels start.
    cast(&mut arena, &mut report, (1, "test_venom", 0))?;
    cast(&mut arena, &mut report, (0, "test_millwheel", 1))?;
    cast(&mut arena, &mut report, (2, "test_floodtide", 2))?;
    let energy = arena.fighters()[2].resource(Resource::Energy);
    // The bots drive units 0 and 2 until both channels are done.
    let longest = [spell("test_millwheel"), spell("test_floodtide")]
        .iter()
        .map(|spell| spell.spell().cast_ticks)
        .max()
        .unwrap_or(0);
    let mut rngs = [Rng::new(1), Rng::new(2)];
    let mut memories = [Memory::default(), Memory::default()];
    let mut seen = Vec::new();
    for _ in 0..longest + 1 {
        let mut inputs = vec![arena_sim::arena::ActorInput::default(); arena.fighters().len()];
        for (slot, actor) in [0, 2].into_iter().enumerate() {
            inputs[actor] = crate::policy::decide(
                actor,
                arena.tick(),
                arena.fighters(),
                &mut rngs[slot],
                &mut memories[slot],
            );
        }
        let tick = arena.tick();
        let events = arena.advance(&inputs);
        for event in &events {
            report.log.push((tick, *event));
        }
        // Only while the channels run: once done, the bots fight on.
        if arena.fighters()[0].active_cast.is_some() || arena.fighters()[2].active_cast.is_some() {
            seen.extend(events);
        } else {
            seen.extend(events);
            break;
        }
    }
    for event in &seen {
        match *event {
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                source: arena_sim::arena::Source::Spell(s),
                ..
            } if s == spell("test_millwheel") => report.millwheel_pulses += 1,
            ArenaEvent::Healed {
                actor: 2,
                target: 0,
                source: arena_sim::arena::Source::Spell(s),
                ..
            } if s == spell("test_floodtide") => report.floodtide_heals += 1,
            ArenaEvent::CastInterrupted { actor, reason, .. } if actor == 0 || actor == 2 => {
                report.broken.push((actor, reason));
            }
            _ => {}
        }
    }
    report.millwheel_completed = completed(&seen, 0, "test_millwheel");
    report.floodtide_completed = completed(&seen, 2, "test_floodtide");
    report.cleansed = !arena.fighters()[0]
        .auras
        .iter()
        .any(|aura| aura.spell == spell("test_venom"));
    report.energy = arena.fighters()[2]
        .resource(Resource::Energy)
        .saturating_sub(energy);
    // A second Millwheel, its cooldown and the GCD waited out, ended by a
    // press of Test Draught, which completes on the move.
    edit(&mut arena, layout, |fighters| {
        for (actor, (x, z)) in PLACES.iter().enumerate() {
            fighters[actor].position = Position { x: *x, z: *z };
        }
        fighters[0].set_resource(Resource::Momentum, 100);
        fighters[0].cooldowns[spell("test_millwheel").index()] = 0;
        fighters[0].gcd_remaining = 0;
        // Whatever its bot began meanwhile is dropped: with a weapon its
        // attack input engages and costs no GCD (ADR 0125), so it may have
        // started a timed cast.
        fighters[0].active_cast = None;
        fighters[0].buffered_cast = None;
    })?;
    cast(&mut arena, &mut report, (0, "test_millwheel", 1))?;
    while arena.fighters()[0].gcd_remaining > 0 {
        step(&mut arena, &mut report, &[]);
    }
    let pressed = cast(&mut arena, &mut report, (0, "test_draught", 0))?;
    report.pressed = pressed.iter().find_map(|event| match *event {
        ArenaEvent::CastInterrupted {
            actor: 0, reason, ..
        } => Some(reason),
        _ => None,
    });
    for _ in 0..spell("test_draught").spell().cast_ticks {
        let events = step(
            &mut arena,
            &mut report,
            &[ArenaCommand::Move {
                actor: 0,
                x: 1_000,
                z: 0,
            }],
        );
        report.draught_completed |= completed(&events, 0, "test_draught");
    }
    Ok(report)
}

/// The scenario's expectations, every count read from the data.
pub fn check(report: &ChannelsReport) -> Result<(), String> {
    let pulses = |key: &str| {
        spell(key)
            .spell()
            .channel
            .as_ref()
            .map_or(0, |channel| channel.pulses)
    };
    if !report.broken.is_empty() {
        return Err(format!("the bots broke a channel: {:?}", report.broken));
    }
    if !report.millwheel_completed || report.millwheel_pulses != pulses("test_millwheel") {
        return Err(format!(
            "Millwheel completed {} with {} pulses on enemy 1",
            report.millwheel_completed, report.millwheel_pulses
        ));
    }
    if !report.floodtide_completed || report.floodtide_heals != pulses("test_floodtide") {
        return Err(format!(
            "Floodtide completed {} with {} heals on unit 0",
            report.floodtide_completed, report.floodtide_heals
        ));
    }
    if !report.cleansed || report.energy == 0 {
        return Err(format!(
            "Floodtide's completion: cleansed {}, Energy +{}",
            report.cleansed, report.energy
        ));
    }
    if report.pressed != Some(InterruptReason::Cancelled) || !report.draught_completed {
        return Err(format!(
            "the Draught press ended Millwheel {:?}; Draught on the move completed {}",
            report.pressed, report.draught_completed
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_channels_scenario_holds() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
    }
}
