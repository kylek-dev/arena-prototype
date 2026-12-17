//! A scripted rules scenario for slice 1.15 (ADR 0118): in a 2v2 of the
//! melee test fixture (`test_melee`, which carries the control test
//! spells) unit 0 holds enemy 1 with Test Hold (Fear's diminishing
//! returns, but it holds still, is untargetable to enemies and immune, and
//! damage never breaks it): enemy 1 stands where it was, and unit 2's
//! Pulse at it is refused. Once the hold ends, unit 0 puts Test Fever on
//! enemy 1 and swoons it with Test Swoon, which cures unit 0's own strain
//! on landing; a second Test Swoon on enemy 3 ends the first on enemy 1
//! (one unit at a time). Unit 2 frightens enemy 1 with Test Startle (a
//! fear any damage breaks) and unit 0's Pulse breaks it at once. Last,
//! unit 0 throws Test Flask beside enemy 3: its zone lands Test Fever's
//! own strain on enemy 3. Swings are off: the subject is the controls.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check reads every rule from the data, so retuning keeps it true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, AuraRemoval, Position, Rejection};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::spells::{Breaks, Motion, SpellId};

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Units 0 and 2 north of the middle, enemies 1 and 3 south of it, all
/// within Pulse's reach of each other.
const PLACES: [(i32, i32); 4] = [(0, 2_000), (0, -2_000), (2_000, 2_000), (2_000, -2_000)];
/// Where Test Flask lands: beside enemy 3.
const FLASK: (i32, i32) = (3_000, -2_000);
/// Most ticks to wait for a spell to come off cooldown or an aura to end.
const MAX_WAIT: u64 = 600;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ControlsReport {
    /// Where enemy 1 stood as Test Hold landed and as it ended.
    pub held_at: ((i32, i32), (i32, i32)),
    /// Why unit 2's Pulse at the held enemy 1 was refused.
    pub pulse_refused: Option<Rejection>,
    /// Unit 0's auras of Test Fever that Test Swoon cured on landing.
    pub cured: usize,
    /// Whether the second Test Swoon ended the first (`Cancelled`) and
    /// enemy 3 now bears it.
    pub swoon_moved: bool,
    /// Who broke Test Startle: `(its caster, the striker)`.
    pub startle_broken: Option<(usize, Option<usize>)>,
    /// Test Fever's auras Test Flask's zone landed on enemy 3 for unit 0.
    pub flask_landings: usize,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn at(position: Position) -> (i32, i32) {
    (position.x, position.z)
}

fn step(
    arena: &mut Arena,
    report: &mut ControlsReport,
    commands: &[ArenaCommand],
) -> Vec<ArenaEvent> {
    let tick = arena.tick();
    let events = arena.step(commands);
    report.log.extend(events.iter().map(|event| (tick, *event)));
    events
}

/// Steps until `ready`, at most [`MAX_WAIT`].
fn wait(
    arena: &mut Arena,
    report: &mut ControlsReport,
    what: &str,
    ready: impl Fn(&Arena) -> bool,
) -> Result<(), String> {
    for _ in 0..MAX_WAIT {
        if ready(arena) {
            return Ok(());
        }
        step(arena, report, &[]);
    }
    Err(format!("{what} never happened"))
}

/// `actor` casts `key` at `target`, once it can.
fn cast(
    arena: &mut Arena,
    report: &mut ControlsReport,
    actor: usize,
    key: &str,
    target: usize,
) -> Result<Vec<ArenaEvent>, String> {
    let id = spell(key);
    wait(arena, report, key, |arena| {
        arena.can_cast(actor, id, Some(target)).is_ok()
    })
    .map_err(|why| format!("{why}: {:?}", arena.can_cast(actor, id, Some(target))))?;
    let events = step(
        arena,
        report,
        &[ArenaCommand::Cast {
            actor,
            spell: id,
            target: Some(target),
        }],
    );
    match events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { actor: a, reason } if a == actor => Some(reason),
        _ => None,
    }) {
        Some(reason) => Err(format!("{key} refused: {reason:?}")),
        None => Ok(events),
    }
}

fn holds(arena: &Arena, target: usize, key: &str, caster: usize) -> bool {
    arena.fighters()[target]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key) && aura.caster == caster)
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<ControlsReport, String> {
    let arena = Arena::seated(layout.clone(), &[CLASS; 4]).ok_or("no 2v2 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, (x, z)) in PLACES.iter().enumerate() {
        fighters[actor].position = Position { x: *x, z: *z };
    }
    let mut arena = Arena::restore(layout.clone(), arena.tick(), fighters, None)
        .ok_or("the placed roster is valid")?;
    arena.set_auto_attacks(false);
    let mut report = ControlsReport::default();

    // The hold: still, untargetable, never broken.
    cast(&mut arena, &mut report, 0, "test_hold", 1)?;
    let start = at(arena.fighters()[1].position);
    report.pulse_refused = arena.can_cast(2, spell("pulse"), Some(1)).err();
    wait(&mut arena, &mut report, "Test Hold's end", |arena| {
        !holds(arena, 1, "test_hold", 0)
    })?;
    report.held_at = (start, at(arena.fighters()[1].position));

    // The swoon cures the caster's own strain, then moves.
    cast(&mut arena, &mut report, 0, "test_fever", 1)?;
    let events = cast(&mut arena, &mut report, 0, "test_swoon", 1)?;
    report.cured = events
        .iter()
        .filter(|event| {
            matches!(event, ArenaEvent::AuraRemoved { actor: 0, target: 1, spell: s, reason: AuraRemoval::Dispelled, .. }
                if *s == spell("test_fever"))
        })
        .count();
    let events = cast(&mut arena, &mut report, 0, "test_swoon", 3)?;
    report.swoon_moved = events.iter().any(|event| {
        matches!(event, ArenaEvent::AuraRemoved { actor: 0, target: 1, spell: s, reason: AuraRemoval::Cancelled, .. }
            if *s == spell("test_swoon"))
    }) && holds(&arena, 3, "test_swoon", 0)
        && !holds(&arena, 1, "test_swoon", 0);

    // A fear any blow breaks: unit 0 strikes the tick after it lands.
    wait(&mut arena, &mut report, "unit 0's Pulse", |arena| {
        arena.can_cast(0, spell("pulse"), Some(1)).is_ok()
    })?;
    cast(&mut arena, &mut report, 2, "test_startle", 1)?;
    let events = cast(&mut arena, &mut report, 0, "pulse", 1)?;
    report.startle_broken = events.iter().find_map(|event| match *event {
        ArenaEvent::ControlBroken {
            actor,
            target: 1,
            spell: s,
            by,
            ..
        } if s == spell("test_startle") => Some((actor, by)),
        _ => None,
    });

    // The flask's zone lands Test Fever's own strain.
    let flask = spell("test_flask");
    let point = Position {
        x: FLASK.0,
        z: FLASK.1,
    };
    wait(&mut arena, &mut report, "test_flask", |arena| {
        arena.can_cast_at(0, flask, point).is_ok()
    })?;
    step(
        &mut arena,
        &mut report,
        &[ArenaCommand::CastAt {
            actor: 0,
            spell: flask,
            point,
        }],
    );
    let from = report.log.len();
    for _ in 0..40 {
        step(&mut arena, &mut report, &[]);
    }
    report.flask_landings = report.log[from..]
        .iter()
        .filter(|(_, event)| {
            matches!(event,
                ArenaEvent::AuraApplied { actor: 0, target: 3, spell: s, .. }
                | ArenaEvent::AuraRefreshed { actor: 0, target: 3, spell: s, .. }
                    if *s == spell("test_fever"))
        })
        .count();
    Ok(report)
}

/// The scenario's expectations, every rule read from the data.
pub fn check(report: &ControlsReport) -> Result<(), String> {
    let hold = arena_sim::auras::aura_spec(spell("test_hold"), 0)
        .and_then(|spec| spec.hold)
        .ok_or("Test Hold is a control")?;
    if hold.motion != Motion::Still || hold.breaks != Breaks::Never || !hold.immunity.untargetable {
        return Err(format!(
            "Test Hold's rules {hold:?}; the script needs a still, unbreakable, untargetable hold"
        ));
    }
    if report.held_at.0 != report.held_at.1 {
        return Err(format!(
            "enemy 1 moved under the hold: {:?}",
            report.held_at
        ));
    }
    if report.pulse_refused != Some(Rejection::Untargetable) {
        return Err(format!(
            "Pulse at the held enemy: {:?}, expected Untargetable",
            report.pulse_refused
        ));
    }
    if report.cured == 0 {
        return Err("Test Swoon cured none of unit 0's strain".into());
    }
    if !report.swoon_moved {
        return Err("the second Test Swoon did not end the first".into());
    }
    let startle = arena_sim::auras::aura_spec(spell("test_startle"), 0)
        .and_then(|spec| spec.hold)
        .ok_or("Test Startle is a control")?;
    if startle.breaks != Breaks::AnyDamage || report.startle_broken != Some((2, Some(0))) {
        return Err(format!(
            "Test Startle ({:?}) broken by {:?}, expected unit 0's Pulse",
            startle.breaks, report.startle_broken
        ));
    }
    if report.flask_landings < 2 {
        return Err(format!(
            "Test Flask landed Test Fever {} time(s), expected on entering and each second",
            report.flask_landings
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_controls_scenario_holds_on_the_colosseum() {
        let report = run(&arena_map::colosseum().layout).expect("the scenario runs");
        check(&report).expect("the scenario checks");
    }
}
