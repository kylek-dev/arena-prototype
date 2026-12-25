//! A scripted rules scenario for slice 1.10c (ADR 0111): in a 2v2 of the
//! melee test fixture (`test_melee`, which carries the companion test
//! spells) unit 0 calls its Test Hound and sends it to harry enemy 3, which
//! it bites; enemy 1 kills it and it regrows beside its owner after its
//! time. Unit 0 then sets it guarding ally 2, standing beyond its own
//! range, and heals ally 2 through it (Test Relay Mend); then the hound
//! bowls enemy 3 over (Test Bowl, relayed). Enemy 1 stuns the hound and
//! unit 0's next Test Bowl is refused for want of a companion in control.
//! Swings are on: the hound's bites are part of the subject.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check reads every amount from the data, so retuning keeps it true.

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Position, Rejection, Source, valid_match_roster,
};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::spells::{SpellId, SummonId};

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Unit 0 and its allies to one side, the enemies a few metres off (even
/// actors one team, odd the other), each beyond melee reach of every
/// foe, so no swing engages unit 0 and its heeling hound bites no one but
/// the enemy it is sent at.
const PLACES: [(i32, i32); 4] = [(0, 0), (0, 6_500), (-2_000, 0), (3_000, 7_000)];

/// Ticks between scripted steps, and the hound's time to bite (4 s).
const GAP: u64 = 20;
const BITE_TICKS: u64 = 4 * arena_sim::TICKS_PER_SECOND;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompanionReport {
    /// The hound's actor.
    pub hound: Option<usize>,
    /// (tick, target) of each bite that struck.
    pub bites: Vec<(u64, usize)>,
    /// The tick the hound died, and the tick it regrew.
    pub died_at: Option<u64>,
    pub regrown_at: Option<u64>,
    /// How far ally 2 stood from unit 0 (mm) as it was healed, and the heal.
    pub heal: Option<(u64, u32)>,
    /// Whether Test Bowl stunned enemy 3.
    pub bowled: bool,
    /// (actor, reason) of each refused cast.
    pub rejected: Vec<(usize, Rejection)>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn record(report: &mut CompanionReport, tick: u64, events: Vec<ArenaEvent>) {
    for event in events {
        let hound = report.hound;
        match event {
            ArenaEvent::Hit {
                actor,
                target,
                source: Source::AutoAttack,
                ..
            } if Some(actor) == hound => report.bites.push((tick, target)),
            ArenaEvent::Died { actor, .. } if Some(actor) == hound => {
                report.died_at = Some(tick);
            }
            ArenaEvent::Regrown { unit, .. } if Some(unit) == hound => {
                report.regrown_at = Some(tick);
            }
            ArenaEvent::ControlApplied {
                actor: 0,
                target: 3,
                spell,
                ..
            } if spell == SpellId::named("test_bowl") => report.bowled = true,
            ArenaEvent::Rejected { actor, reason } => report.rejected.push((actor, reason)),
            _ => {}
        }
        report.log.push((tick, event));
    }
}

fn step(arena: &mut Arena, report: &mut CompanionReport, commands: &[ArenaCommand]) {
    let tick = arena.tick();
    let events = arena.step(commands);
    record(report, tick, events);
}

fn cast(arena: &mut Arena, report: &mut CompanionReport, actor: usize, spell: &str, target: usize) {
    step(
        arena,
        report,
        &[ArenaCommand::Cast {
            actor,
            spell: SpellId::named(spell),
            target: Some(target),
        }],
    );
}

fn idle(arena: &mut Arena, report: &mut CompanionReport, ticks: u64) -> Result<(), String> {
    for _ in 0..ticks {
        step(arena, report, &[]);
        if !valid_match_roster(arena.fighters()) {
            return Err(format!("tick {}: the roster lost its shape", arena.tick()));
        }
    }
    Ok(())
}

/// Moves `actor` to `at` between ticks, as a restore of the same state.
fn put(arena: &mut Arena, layout: &Layout, moves: &[(usize, Position)]) -> Result<(), String> {
    let mut fighters = arena.fighters().to_vec();
    for &(actor, at) in moves {
        fighters[actor].position = at;
    }
    *arena = Arena::restore(layout.clone(), arena.tick(), fighters, None)
        .ok_or("the moved roster is valid")?;
    Ok(())
}

fn hound_kind() -> SummonId {
    SummonId::named("test_hound").expect("the fixture's hound")
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<CompanionReport, String> {
    let arena = Arena::seated(layout.clone(), &[CLASS; 4]).ok_or("no 2v2 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        let (x, z) = PLACES[actor];
        fighter.position = Position { x, z };
    }
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    let mut report = CompanionReport::default();
    cast(&mut arena, &mut report, 0, "test_call_hound", 0);
    let hound = arena_sim::arena::companion_of(arena.fighters(), 0, hound_kind())
        .ok_or("unit 0 has no hound")?;
    report.hound = Some(hound);
    idle(&mut arena, &mut report, GAP)?;
    // Harry enemy 3.
    cast(&mut arena, &mut report, 0, "test_send", 3);
    idle(&mut arena, &mut report, BITE_TICKS)?;
    // Enemy 1 kills it.
    let mut fighters = arena.fighters().to_vec();
    fighters[hound].health = 1;
    arena = Arena::restore(layout.clone(), arena.tick(), fighters, None)
        .ok_or("the wounded hound's roster is valid")?;
    cast(&mut arena, &mut report, 1, "test_burst", hound);
    let regrow = u64::from(
        hound_kind()
            .unit()
            .companion
            .ok_or("the hound is a companion")?
            .regrow_ticks,
    );
    idle(&mut arena, &mut report, regrow + GAP)?;
    // Guarding ally 2, beyond unit 0's 30 m, it carries a heal there.
    cast(&mut arena, &mut report, 0, "test_send", 2);
    put(
        &mut arena,
        layout,
        &[
            (2, Position { x: 0, z: -34_000 }),
            (hound, Position { x: 0, z: -32_000 }),
        ],
    )?;
    let mut fighters = arena.fighters().to_vec();
    fighters[2].health -= 5_000;
    arena = Arena::restore(layout.clone(), arena.tick(), fighters, None)
        .ok_or("the wounded ally's roster is valid")?;
    let before = report.log.len();
    cast(&mut arena, &mut report, 0, "test_relay_mend", 2);
    idle(&mut arena, &mut report, 2 * GAP)?;
    // The heal alone: at rest the ally regains health by itself too (ADR
    // 0191).
    let healed = report.log[before..]
        .iter()
        .map(|&(_, event)| match event {
            ArenaEvent::Healed {
                target: 2, amount, ..
            } => amount,
            _ => 0,
        })
        .sum();
    let gap = arena.fighters()[0]
        .position
        .distance_squared(arena.fighters()[2].position)
        .unsigned_abs()
        .isqrt();
    report.heal = Some((gap, healed));
    // Back by enemy 3, the hound bowls it over.
    put(
        &mut arena,
        layout,
        &[(hound, Position { x: 3_000, z: 2_000 })],
    )?;
    cast(&mut arena, &mut report, 0, "test_bowl", 3);
    idle(&mut arena, &mut report, 4 * GAP + 30)?;
    // Stunned, it carries nothing.
    cast(&mut arena, &mut report, 1, "test_bash", hound);
    idle(&mut arena, &mut report, 2)?;
    cast(&mut arena, &mut report, 0, "test_bowl", 3);
    Ok(report)
}

/// Checks the report against the rules: the harrying hound bit enemy 3,
/// died once and regrew its regrowth time later, the heal through it
/// reached ally 2 beyond unit 0's range, Test Bowl stunned enemy 3, and the
/// last Test Bowl was refused for want of a companion in control.
pub fn check(report: &CompanionReport) -> Result<(), String> {
    if report.bites.is_empty() || report.bites.iter().any(|&(_, target)| target != 3) {
        return Err(format!("bites {:?}", report.bites));
    }
    let died = report.died_at.ok_or("the hound died")?;
    let regrown = report.regrown_at.ok_or("the hound regrew")?;
    let regrow = u64::from(hound_kind().unit().companion.map_or(0, |c| c.regrow_ticks));
    if regrown != died + regrow {
        return Err(format!(
            "died at {died}, regrew at {regrown}, regrowth {regrow} ticks"
        ));
    }
    let range = u64::from(SpellId::named("test_relay_mend").definition().range);
    let heal = SpellId::named("test_relay_mend")
        .definition()
        .effects
        .iter()
        .find_map(|effect| match *effect {
            arena_sim::spells::SpellEffect::Heal { amount, .. } => Some(amount),
            _ => None,
        })
        .ok_or("Test Relay Mend heals")?;
    match report.heal {
        Some((gap, healed)) if gap > range && healed == heal => {}
        other => {
            return Err(format!(
                "heal (gap, healed) {other:?}, range {range}, heal {heal}"
            ));
        }
    }
    if !report.bowled {
        return Err("Test Bowl did not stun enemy 3".into());
    }
    if report.rejected.last() != Some(&(0, Rejection::NoCompanion)) {
        return Err(format!("rejected {:?}", report.rejected));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_companion_scenario_holds() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
    }
}
