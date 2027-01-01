//! A scripted rules scenario for slice 1.14 (ADR 0117): in a 1v1 of the
//! melee test fixture (`test_melee`, which carries the anchor test
//! spells) unit 0 casts Test Rend (Test Score's cooldown halved, the Tear
//! cap raised from two to three) and opens three Test Tears with Test
//! Score, all kept. Test Rend runs out, so the fourth Tear closes the two
//! oldest down to the cap of two. Test Step carries unit 0 onto the newest
//! Tear, which closes. Test Rift on enemy 1 is refused: the one Tear left
//! is beyond its reach of enemy 1. Unit 0 opens a Tear between the two;
//! Test Rift moves enemy 1 onto it, closes it and roots enemy 1. The far
//! Tear runs out its lifetime. Unit 0 opens one more Tear beside enemy 1,
//! waits out the root and casts Test Collapse: the Tear flares for the
//! area's delay, then the area strikes enemy 1 once and pulls it toward
//! the Tear's centre (its second displacement within the diminishing
//! returns window, so the second step's share of the way), and the Tear
//! closes. Swings are off: the subject is the anchors.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check reads every rule from the data, so retuning keeps it true.

use arena_sim::anchors::AnchorKind;
use arena_sim::arena::{
    AnchorChange, Arena, ArenaCommand, ArenaEvent, Position, Rejection, Source,
};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::spells::{Control, SpellId};

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Unit 0 north of the middle, enemy 1 south of it.
const PLACES: [(i32, i32); 2] = [(0, 8_000), (0, -8_000)];
/// The first four Tears: west of unit 0, north of it, far north-west
/// (beyond Test Rift's reach of enemy 1), east of unit 0.
const TEARS: [(i32, i32); 4] = [
    (-6_000, 8_000),
    (0, 14_000),
    (-12_000, 16_000),
    (6_000, 8_000),
];
/// The Tear between the two, 6 m from enemy 1.
const BETWEEN: (i32, i32) = (0, -2_000);
/// The last Tear, 3 m beside where enemy 1 is moved to.
const LAST: (i32, i32) = (3_000, -2_000);
/// Most ticks to wait for a spell to come off cooldown.
const MAX_WAIT: u64 = 600;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnchorsReport {
    /// Every anchor change of unit 0: `(tick, at, change)`.
    pub changes: Vec<(u64, (i32, i32), AnchorChange)>,
    /// Where Test Step left unit 0.
    pub stepped_to: (i32, i32),
    /// Why Test Rift was refused with only the far Tear left.
    pub rift_refused: Option<Rejection>,
    /// Where Test Rift left enemy 1, and whether it was rooted.
    pub rifted_to: (i32, i32),
    pub rooted: bool,
    /// The ticks from Test Collapse's cast to its strike, its strikes on
    /// enemy 1, and where the pull left it.
    pub flare_ticks: u64,
    pub collapse_hits: usize,
    pub pulled_to: (i32, i32),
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
    report: &mut AnchorsReport,
    commands: &[ArenaCommand],
) -> Vec<ArenaEvent> {
    let tick = arena.tick();
    let events = arena.step(commands);
    for event in &events {
        report.log.push((tick, *event));
        if let ArenaEvent::Anchor {
            actor: 0,
            at: point,
            change,
            ..
        } = *event
        {
            report.changes.push((tick, at(point), change));
        }
    }
    events
}

/// Steps until `ready` (the cast would be accepted), at most [`MAX_WAIT`].
fn wait(
    arena: &mut Arena,
    report: &mut AnchorsReport,
    key: &str,
    ready: impl Fn(&Arena) -> bool,
) -> Result<(), String> {
    for _ in 0..MAX_WAIT {
        if ready(arena) {
            return Ok(());
        }
        step(arena, report, &[]);
    }
    Err(format!("{key} never became ready"))
}

fn refused(events: &[ArenaEvent], key: &str) -> Result<(), String> {
    match events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { actor: 0, reason } => Some(reason),
        _ => None,
    }) {
        Some(reason) => Err(format!("{key} refused: {reason:?}")),
        None => Ok(()),
    }
}

/// Unit 0 casts `key` at `target`, once it can.
fn cast(
    arena: &mut Arena,
    report: &mut AnchorsReport,
    key: &str,
    target: Option<usize>,
) -> Result<Vec<ArenaEvent>, String> {
    let id = spell(key);
    wait(arena, report, key, |arena| {
        arena.can_cast(0, id, target).is_ok()
    })
    .map_err(|why| format!("{why}: {:?}", arena.can_cast(0, id, target)))?;
    let events = step(
        arena,
        report,
        &[ArenaCommand::Cast {
            actor: 0,
            spell: id,
            target,
        }],
    );
    refused(&events, key)?;
    Ok(events)
}

/// Unit 0 opens a Test Tear at `(x, z)`, once it can.
fn score(arena: &mut Arena, report: &mut AnchorsReport, (x, z): (i32, i32)) -> Result<(), String> {
    let id = spell("test_score");
    let point = Position { x, z };
    wait(arena, report, "test_score", |arena| {
        arena.can_cast_at(0, id, point).is_ok()
    })?;
    let events = step(
        arena,
        report,
        &[ArenaCommand::CastAt {
            actor: 0,
            spell: id,
            point,
        }],
    );
    refused(&events, "test_score")
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<AnchorsReport, String> {
    let mut arena = Arena::seated(layout.clone(), &[CLASS; 2]).ok_or("no 1v1 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, (x, z)) in PLACES.iter().enumerate() {
        fighters[actor].position = Position { x: *x, z: *z };
    }
    arena = Arena::restore(layout.clone(), arena.tick(), fighters, None)
        .ok_or("the placed roster is valid")?;
    arena.set_auto_attacks(false);
    let mut report = AnchorsReport::default();
    cast(&mut arena, &mut report, "test_rend", Some(0))?;
    for tear in &TEARS[..3] {
        score(&mut arena, &mut report, *tear)?;
    }
    let rend = spell("test_rend");
    wait(&mut arena, &mut report, "Test Rend's end", |arena| {
        arena.fighters()[0]
            .auras
            .iter()
            .all(|aura| aura.spell != rend)
    })?;
    score(&mut arena, &mut report, TEARS[3])?;
    cast(&mut arena, &mut report, "test_step", Some(0))?;
    report.stepped_to = at(arena.fighters()[0].position);
    report.rift_refused = arena.can_cast(0, spell("test_rift"), Some(1)).err();
    score(&mut arena, &mut report, BETWEEN)?;
    cast(&mut arena, &mut report, "test_rift", Some(1))?;
    report.rifted_to = at(arena.fighters()[1].position);
    report.rooted = arena.fighters()[1].auras.controls().has(Control::Root);
    score(&mut arena, &mut report, LAST)?;
    // A root holds against a pull (ADR 0106): let it run out.
    wait(&mut arena, &mut report, "the root's end", |arena| {
        !arena.fighters()[1].auras.controls().has(Control::Root)
    })?;
    let collapse = spell("test_collapse");
    cast(&mut arena, &mut report, "test_collapse", Some(0))?;
    let cast_tick = arena.tick();
    for _ in 0..MAX_WAIT {
        let events = step(&mut arena, &mut report, &[]);
        let hits = events
            .iter()
            .filter(|event| {
                matches!(event, ArenaEvent::Hit { actor: 0, target: 1, source, .. } if *source == Source::Spell(collapse))
            })
            .count();
        if hits > 0 {
            report.flare_ticks = arena.tick() - cast_tick;
            report.collapse_hits = hits;
            break;
        }
    }
    // The pull is a timed move (ADR 0106): let it land.
    wait(&mut arena, &mut report, "the pull's end", |arena| {
        arena.fighters()[1].motion.is_none()
    })?;
    report.pulled_to = at(arena.fighters()[1].position);
    Ok(report)
}

/// The scenario's expectations, every rule read from the data.
pub fn check(report: &AnchorsReport) -> Result<(), String> {
    let score = spell("test_score");
    let step = spell("test_step");
    let rift = spell("test_rift");
    let collapse = spell("test_collapse");
    let kind = AnchorKind::named("test_tear").ok_or("Test Tear is an anchor kind")?;
    let kit = kind.kit();
    if kit.cap != 2 || kit.cap_raised_by != [(spell("test_rend"), 1)] {
        return Err(format!(
            "Test Tear's cap {} raised by {:?}; the script needs 2, raised to 3 by Test Rend",
            kit.cap, kit.cap_raised_by
        ));
    }
    // Every change but the far Tear's expiry, in order.
    let expected = [
        (TEARS[0], AnchorChange::Opened(score)),
        (TEARS[1], AnchorChange::Opened(score)),
        (TEARS[2], AnchorChange::Opened(score)),
        (TEARS[0], AnchorChange::Replaced),
        (TEARS[1], AnchorChange::Replaced),
        (TEARS[3], AnchorChange::Opened(score)),
        (TEARS[3], AnchorChange::Consumed(step)),
        (BETWEEN, AnchorChange::Opened(score)),
        (BETWEEN, AnchorChange::Consumed(rift)),
        (LAST, AnchorChange::Opened(score)),
        (LAST, AnchorChange::Consumed(collapse)),
    ];
    let changes: Vec<_> = report
        .changes
        .iter()
        .filter(|(_, _, change)| *change != AnchorChange::Expired)
        .map(|&(_, at, change)| (at, change))
        .collect();
    if changes != expected {
        return Err(format!("anchor changes {changes:?}; expected {expected:?}"));
    }
    // The far Tear ran out exactly its lifetime after it opened.
    let tick_of = |want: (i32, i32), what: AnchorChange| {
        report
            .changes
            .iter()
            .find(|&&(_, at, change)| at == want && change == what)
            .map(|&(tick, ..)| tick)
    };
    let opened = tick_of(TEARS[2], AnchorChange::Opened(score));
    let expired = tick_of(TEARS[2], AnchorChange::Expired);
    let lifetime = u64::from(kit.lifetime_ticks);
    if opened.zip(expired).map(|(open, end)| end - open) != Some(lifetime)
        || report
            .changes
            .iter()
            .filter(|(_, _, change)| *change == AnchorChange::Expired)
            .count()
            != 1
    {
        return Err(format!(
            "the far Tear opened on {opened:?} and expired on {expired:?}; expected {lifetime} ticks apart, and no other expiry"
        ));
    }
    if report.stepped_to != TEARS[3] {
        return Err(format!(
            "Test Step left unit 0 at {:?}; expected the newest Tear {:?}",
            report.stepped_to, TEARS[3]
        ));
    }
    if report.rift_refused != Some(Rejection::NoAnchor) {
        return Err(format!(
            "Test Rift with only the far Tear: {:?}; expected NoAnchor",
            report.rift_refused
        ));
    }
    if report.rifted_to != BETWEEN || !report.rooted {
        return Err(format!(
            "Test Rift left enemy 1 at {:?} (rooted {}); expected the Tear {BETWEEN:?}, rooted",
            report.rifted_to, report.rooted
        ));
    }
    let delay = collapse
        .spell()
        .area
        .as_ref()
        .map_or(0, |area| u64::from(area.delay_ticks));
    if report.flare_ticks != delay || delay == 0 {
        return Err(format!(
            "Test Collapse struck {} ticks after its cast; expected its delay {delay}",
            report.flare_ticks
        ));
    }
    // The rift moved enemy 1 first: the pull is its second displacement.
    let steps = arena_sim::data::CombatData::embedded()
        .rules()
        .diminishing_returns
        .of(arena_sim::diminishing::DrKind::Displacement)
        .0;
    let share = i32::try_from(steps[1.min(steps.len() - 1)]).unwrap_or(0);
    let pulled = (BETWEEN.0 + (LAST.0 - BETWEEN.0) * share / 100, LAST.1);
    if report.collapse_hits != 1 || report.pulled_to != pulled || share == 0 {
        return Err(format!(
            "Test Collapse hit enemy 1 {} times and left it at {:?}; expected once, pulled {share}% of the way to {pulled:?}",
            report.collapse_hits, report.pulled_to
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_anchors_scenario_holds() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
    }
}
