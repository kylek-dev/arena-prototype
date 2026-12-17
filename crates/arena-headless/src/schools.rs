//! A scripted rules scenario for slice 1.8 (ADR 0107): in a 1v1 of the
//! melee test fixture (`test_melee`, which carries the school test spells)
//! unit 1 interrupts unit 0's Rift Bolt with Quell, locking its school;
//! unit 0's next spell of that school is refused while a spell of another
//! school (Mend) starts, and unit 1 interrupts that too with a longer
//! kick, so two schools are locked at once on their own timers; unit 0
//! still gives a command of a third school and presses the schoolless
//! Break Free; when the first lock runs out, its school's attack lands.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check names spells and schools, never amounts, so retuning keeps it
//! true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, Position, Rejection, Source};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::schools::School;
use arena_sim::spells::SpellId;

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// A few metres apart, inside every script spell's range.
const PLACES: [(i32, i32); 2] = [(0, 0), (0, 3_000)];

/// The script: (actor, spell, target, wait), each cast when its caster is
/// free (no GCD, no cast) and, with `wait`, when no lock stops the spell.
const SCRIPT: [(usize, &str, usize, bool); 8] = [
    (0, "rift_bolt", 1, false),
    (1, "quell", 0, false),
    // Refused: its school is locked.
    (0, "pulse", 1, false),
    // Another school: it starts.
    (0, "mend", 0, false),
    (1, "test_kick", 0, false),
    // A third school, and no school: both go through.
    (0, "test_command", 0, false),
    (0, "break_free", 0, false),
    // Once Quell's lock ends, the attack lands.
    (0, "pulse", 1, true),
];

/// How long the scenario may run before it is called stuck (20 s).
const MAX_TICKS: u64 = 20 * arena_sim::TICKS_PER_SECOND;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchoolsReport {
    /// The tick each scripted cast was issued.
    pub casts: Vec<u64>,
    /// (actor, stopped spell, interrupting spell, lockout ticks) of each
    /// interrupt.
    pub interrupts: Vec<(usize, SpellId, SpellId, u32)>,
    /// Unit 0's locked schools and their ticks left, after each tick on
    /// which they changed other than by counting down.
    pub locks: Vec<Vec<(School, u32)>>,
    /// (actor, reason) of each refused cast.
    pub rejected: Vec<(usize, Rejection)>,
    /// Each scripted cast's spell and its refusal, if it was refused.
    pub outcomes: Vec<(SpellId, Option<Rejection>)>,
    /// (actor, target, spell) of each spell hit.
    pub hits: Vec<(usize, usize, SpellId)>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<SchoolsReport, String> {
    let arena = Arena::seated(layout.clone(), &[CLASS; 2]).ok_or("no 1v1 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        let (x, z) = PLACES[actor];
        fighter.position = Position { x, z };
    }
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    // Swings would muddy the hits.
    arena.set_auto_attacks(false);
    let mut report = SchoolsReport {
        casts: Vec::new(),
        interrupts: Vec::new(),
        locks: Vec::new(),
        rejected: Vec::new(),
        outcomes: Vec::new(),
        hits: Vec::new(),
        log: Vec::new(),
    };
    while arena.tick() < MAX_TICKS {
        let tick = arena.tick();
        let Some(&(actor, spell, target, wait)) = SCRIPT.get(report.casts.len()) else {
            return Ok(report);
        };
        let spell = SpellId::named(spell);
        let caster = &arena.fighters()[actor];
        let free = caster.gcd_remaining == 0 && caster.active_cast.is_none();
        let issued = free && !(wait && caster.lockouts.blocks(spell.spell()));
        let commands = if issued {
            report.casts.push(tick);
            vec![ArenaCommand::Cast {
                actor,
                spell,
                target: Some(target),
            }]
        } else {
            Vec::new()
        };
        let before: Vec<_> = arena.fighters()[0].lockouts.active().collect();
        let mut refusal = None;
        for event in arena.step(&commands) {
            match event {
                ArenaEvent::CastInterrupted {
                    actor,
                    spell,
                    by: Some(by),
                    ..
                } => report
                    .interrupts
                    .push((actor, spell, by.spell, by.lockout_ticks)),
                ArenaEvent::Rejected { actor, reason } => {
                    report.rejected.push((actor, reason));
                    refusal = Some(reason);
                }
                ArenaEvent::Hit {
                    actor,
                    target,
                    source: Source::Spell(spell),
                    ..
                } => report.hits.push((actor, target, spell)),
                _ => {}
            }
            report.log.push((tick, event));
        }
        if issued {
            report.outcomes.push((spell, refusal));
        }
        let after: Vec<_> = arena.fighters()[0].lockouts.active().collect();
        let counted_down = before
            .iter()
            .filter(|&&(_, ticks)| ticks > 1)
            .map(|&(school, ticks)| (school, ticks - 1))
            .collect::<Vec<_>>();
        if after != counted_down {
            report.locks.push(after);
        }
    }
    Err(format!("the scenario ran past {MAX_TICKS} ticks"))
}

/// Checks a report, as the module says.
pub fn check(report: &SchoolsReport) -> Result<(), String> {
    let spell = SpellId::named;
    let school = |name: &str| spell(name).spell().school;
    let lockout = |name: &str| spell(name).spell().interrupt_lockout_ticks();
    if report.casts.len() != SCRIPT.len() {
        return Err(format!("{} of {} casts", report.casts.len(), SCRIPT.len()));
    }
    // Two interrupts, each with its own interrupter's lockout.
    let expected = [
        (0, spell("rift_bolt"), spell("quell"), lockout("quell")),
        (0, spell("mend"), spell("test_kick"), lockout("test_kick")),
    ];
    if report.interrupts != expected {
        return Err(format!(
            "interrupts {:?}, expected {expected:?}",
            report.interrupts
        ));
    }
    // The stopped spells' schools were locked, one then both, each on its
    // own timer; nothing else was.
    let (Some(bolt), Some(mend)) = (school("rift_bolt"), school("mend")) else {
        return Err("Rift Bolt and Mend need schools".to_owned());
    };
    if bolt == mend || school("pulse") != Some(bolt) {
        return Err("Pulse shares Rift Bolt's school, Mend has another".to_owned());
    }
    let first = report.locks.first().ok_or("no lock")?;
    if first.iter().map(|&(s, _)| s).collect::<Vec<_>>() != [bolt] {
        return Err(format!(
            "first locks {first:?}, expected Rift Bolt's school"
        ));
    }
    let both = report.locks.get(1).ok_or("no second lock")?;
    let schools: Vec<_> = both.iter().map(|&(s, _)| s).collect();
    if schools.len() != 2 || !schools.contains(&bolt) || !schools.contains(&mend) {
        return Err(format!("second locks {both:?}, expected both schools"));
    }
    // The locked school's attack was refused, once.
    if report.rejected != [(0, Rejection::Silenced)] {
        return Err(format!("rejected {:?}", report.rejected));
    }
    // Only that attack was refused: a third school and the schoolless
    // Break Free went through, and the attack landed once its school was
    // free again.
    let refused: Vec<_> = report
        .outcomes
        .iter()
        .filter(|(_, refusal)| refusal.is_some())
        .collect();
    if refused != [&(spell("pulse"), Some(Rejection::Silenced))] {
        return Err(format!("outcomes {:?}", report.outcomes));
    }
    if school("test_command").is_none_or(|s| s == bolt || s == mend) {
        return Err("the command needs a third school".to_owned());
    }
    if school("break_free").is_some() {
        return Err("Break Free has no school".to_owned());
    }
    if !report.hits.contains(&(0, 1, spell("pulse"))) {
        return Err(format!("hits {:?}", report.hits));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_schools_scenario_locks_one_school_at_a_time_as_the_rules_say() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        check(&report).unwrap();
        // Deterministic: a second run is the same.
        assert_eq!(run(&layout).unwrap(), report);
        // The check refuses a lock on every school and a missing refusal.
        let mut broken = report.clone();
        broken.rejected.clear();
        assert!(check(&broken).is_err());
        let mut broken = report;
        broken.locks[0].push((School::named("Song"), 1));
        assert!(check(&broken).is_err());
    }
}
