//! A scripted rules scenario for slice 1.7 (ADR 0106): in a 2v2 of the
//! melee test fixture (`test_melee`, which carries the movement test
//! spells; units 0 and 2 against 1 and 3) unit 1 teleports unit 0 to the
//! point in front of it three times, unit 2 pulling it back between them
//! (a friend's pull, which counts no diminishing returns): the full way,
//! half the way, then refused by the Displacement diminishing returns; unit 2 shelters
//! itself from displacement and unit 1's teleport of it is refused as
//! immune; unit 0 charges unit 1, then steps behind unit 3 facing it; unit
//! 2 swaps places with unit 0; unit 3 dashes; unit 1 leaps between units 0
//! and 2; unit 3 blinks to a point; once unit 2's shelter has ended, unit 1
//! knocks back the enemies near it: unit 2 flies, unit 0 (its
//! displacement diminishing returns spent by the teleports) resists.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check names spells, kinds and units, never distances, so retuning
//! keeps it true.

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Displacement, Position, Rejection, Resisted,
};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::spells::SpellId;

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Everyone a few metres apart in the open middle of the floor, unit 1
/// beyond unit 0's charge's minimum range.
const PLACES: [(i32, i32); 4] = [(0, 0), (0, 10_000), (3_000, -1_000), (3_000, 6_000)];

/// Where a scripted cast is aimed.
#[derive(Clone, Copy, Debug)]
enum Aim {
    Unit(usize),
    Point(i32, i32),
}

/// The script: (actor, spell, aim), each cast when its caster is free, no
/// move carries anyone and, for a knockback, nobody is immune to
/// displacement any more.
const SCRIPT: [(usize, &str, Aim); 14] = [
    (1, "test_misplace", Aim::Unit(0)),
    (2, "test_rescue", Aim::Unit(0)),
    (1, "test_misplace", Aim::Unit(0)),
    (2, "test_rescue", Aim::Unit(0)),
    (1, "test_misplace", Aim::Unit(0)),
    (2, "test_hollow", Aim::Unit(2)),
    (1, "test_misplace", Aim::Unit(2)),
    (0, "test_rush", Aim::Unit(1)),
    (0, "test_shadestep", Aim::Unit(3)),
    (2, "test_crossing", Aim::Unit(0)),
    (3, "test_ashen", Aim::Unit(3)),
    (1, "test_vault", Aim::Point(3_000, 2_500)),
    (3, "test_blink", Aim::Point(-4_000, 2_000)),
    (1, "test_shove", Aim::Unit(1)),
];

/// Ticks run after the last cast, so every move ends.
const TAIL_TICKS: u64 = 2 * arena_sim::TICKS_PER_SECOND;

/// How long the scenario may run before it is called stuck (60 s).
const MAX_TICKS: u64 = 60 * arena_sim::TICKS_PER_SECOND;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovementReport {
    /// The tick each scripted cast was issued.
    pub casts: Vec<u64>,
    /// (actor, target, kind) of each `Displaced`.
    pub displaced: Vec<(usize, usize, Displacement)>,
    /// (actor, target, reason) of each `DisplacementResisted`.
    pub resisted: Vec<(usize, usize, Resisted)>,
    /// (actor, reason) of each refused cast.
    pub rejected: Vec<(usize, Rejection)>,
    /// Whether unit 0 stood behind unit 3, facing it, after its step.
    pub behind: bool,
    /// Whether everyone ended on open floor.
    pub on_floor: bool,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<MovementReport, String> {
    let arena = Arena::seated(layout.clone(), &[CLASS; 4]).ok_or("no 2v2 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        let (x, z) = PLACES[actor];
        fighter.position = Position { x, z };
    }
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    // Swings would muddy the script.
    arena.set_auto_attacks(false);
    let shadestep = SpellId::named("test_shadestep");
    let mut report = MovementReport {
        casts: Vec::new(),
        displaced: Vec::new(),
        resisted: Vec::new(),
        rejected: Vec::new(),
        behind: false,
        on_floor: false,
        log: Vec::new(),
    };
    let mut done_at = None;
    while arena.tick() < MAX_TICKS {
        let tick = arena.tick();
        let free = |actor: usize, spell: &str| {
            let fighter = &arena.fighters()[actor];
            fighter.gcd_remaining == 0
                && fighter.active_cast.is_none()
                && arena.fighters().iter().all(|f| f.motion.is_none())
                && (spell != "test_shove"
                    || arena
                        .fighters()
                        .iter()
                        .all(|f| !f.auras.immunity().refuses_displacement()))
        };
        let commands = match SCRIPT.get(report.casts.len()) {
            Some(&(actor, spell, aim)) if free(actor, spell) => {
                report.casts.push(tick);
                let spell = SpellId::named(spell);
                vec![match aim {
                    Aim::Unit(target) => ArenaCommand::Cast {
                        actor,
                        spell,
                        target: Some(target),
                    },
                    Aim::Point(x, z) => ArenaCommand::CastAt {
                        actor,
                        spell,
                        point: Position { x, z },
                    },
                }]
            }
            Some(_) => Vec::new(),
            None => {
                let end = *done_at.get_or_insert(tick + TAIL_TICKS);
                if tick >= end {
                    report.on_floor = arena
                        .fighters()
                        .iter()
                        .all(|fighter| arena.layout().walkable(fighter.position));
                    return Ok(report);
                }
                Vec::new()
            }
        };
        for event in arena.step(&commands) {
            match event {
                ArenaEvent::Displaced {
                    actor,
                    target,
                    kind,
                    spell,
                    ..
                } => {
                    report.displaced.push((actor, target, kind));
                    if spell == shadestep {
                        let (me, it) = (&arena.fighters()[0], &arena.fighters()[3]);
                        report.behind =
                            arena_sim::area::behind(it.position, it.facing, me.position)
                                && arena_sim::area::in_front(me.position, me.facing, it.position);
                    }
                }
                ArenaEvent::DisplacementResisted {
                    actor,
                    target,
                    reason,
                    ..
                } => report.resisted.push((actor, target, reason)),
                ArenaEvent::Rejected { actor, reason } => report.rejected.push((actor, reason)),
                _ => {}
            }
            report.log.push((tick, event));
        }
    }
    Err(format!("the scenario ran past {MAX_TICKS} ticks"))
}

/// Checks a report, as the module says.
pub fn check(report: &MovementReport) -> Result<(), String> {
    use Displacement::{Charge, Dash, Knockback, Leap, Pull, Teleport};
    if report.casts.len() != SCRIPT.len() {
        return Err(format!("{} of {} casts", report.casts.len(), SCRIPT.len()));
    }
    if !report.rejected.is_empty() {
        return Err(format!("refused casts {:?}", report.rejected));
    }
    let expected_start = [
        // The full way, pulled back, then half the way, pulled back; the
        // third is refused.
        (1, 0, Teleport),
        (2, 0, Pull),
        (1, 0, Teleport),
        (2, 0, Pull),
        // The charge, the step behind, the swap (both sides), the dash and
        // the leap: each moves its caster.
        (0, 0, Charge),
        (0, 0, Teleport),
        (2, 2, Teleport),
        (2, 0, Teleport),
        (3, 3, Dash),
        (1, 1, Leap),
    ];
    let start = report.displaced.get(..expected_start.len());
    if start != Some(&expected_start[..]) {
        return Err(format!(
            "displaced {:?}, expected {expected_start:?} first",
            report.displaced
        ));
    }
    // The blink, then the knockback: unit 2 flies, unit 0 resists.
    let rest = &report.displaced[expected_start.len()..];
    if rest != [(3, 3, Teleport), (1, 2, Knockback)] {
        return Err(format!(
            "displaced after the leap {rest:?}, expected the blink then unit 2 knocked back"
        ));
    }
    let expected = [
        (1, 0, Resisted::Diminished),
        (1, 2, Resisted::Immune),
        (1, 0, Resisted::Diminished),
    ];
    if report.resisted != expected {
        return Err(format!(
            "resisted {:?}, expected {expected:?}",
            report.resisted
        ));
    }
    if !report.behind {
        return Err("the step behind did not land behind its target facing it".to_owned());
    }
    if !report.on_floor {
        return Err("someone ended off the open floor".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_movement_scenario_moves_diminishes_and_refuses_as_the_rules_say() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        check(&report).unwrap();
        // Deterministic: a second run is the same.
        assert_eq!(run(&layout).unwrap(), report);
        // The check refuses a missing refusal and a wrong kind.
        let mut broken = report.clone();
        broken.resisted.clear();
        assert!(check(&broken).is_err());
        let mut broken = report;
        broken.displaced[4].2 = Displacement::Leap;
        assert!(check(&broken).is_err());
    }
}
