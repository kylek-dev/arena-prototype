//! A scripted rules scenario for slice 1.11 (ADR 0112): in a 1v1 of the
//! melee test fixture (`test_melee`, which carries the stealth test spells)
//! unit 0 draws Test Veil out of combat, 8 m from enemy 1, whose cast at it
//! is refused (unseen beyond the detection radius). Unit 0 slips to enemy
//! 1's back, incapacitates it with Test Shroud (instant from stealth, and
//! it keeps stealth), then opens with Test Dusk: an ambush from behind,
//! its bonus damage raised by the ambush and its Momentum gained, the
//! stealth broken. Swings are off: the subject is stealth alone.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check reads every amount from the data (the plain blow from behind
//! is measured on a copy without stealth), so retuning keeps it true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, AuraRemoval, Position, Rejection, Source};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{SpellId, class_kit};

/// Both play the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Unit 0 at the centre, enemy 1 8 m off facing it (0 faces −z); unit 0's
/// place at enemy 1's back, 1.5 m behind it.
const PLACES: [(i32, i32); 2] = [(0, 0), (0, 8_000)];
const BEHIND: Position = Position { x: 0, z: 9_500 };

/// Ticks between scripted steps.
const GAP: u64 = 10;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StealthReport {
    /// Whether unit 0 was stealthed after Test Veil, and after Test Shroud.
    pub veiled: bool,
    pub kept: bool,
    /// (actor, reason) of each refused cast.
    pub rejected: Vec<(usize, Rejection)>,
    /// Test Dusk's blow from stealth, and the same blow from behind
    /// without stealth (a copy of the match).
    pub ambush: Option<u32>,
    pub plain: Option<u32>,
    /// Unit 0's Momentum gained by the ambush.
    pub gained: u32,
    /// How unit 0's stealth ended, if it did.
    pub ended: Option<AuraRemoval>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn veil() -> SpellId {
    SpellId::named("test_veil")
}

fn dusk_hit(events: &[ArenaEvent]) -> Option<u32> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Hit {
            actor: 0,
            target: 1,
            damage,
            source: Source::Spell(spell),
            ..
        } if spell == SpellId::named("test_dusk") => Some(damage),
        _ => None,
    })
}

fn step(
    arena: &mut Arena,
    report: &mut StealthReport,
    commands: &[ArenaCommand],
) -> Vec<ArenaEvent> {
    let tick = arena.tick();
    let events = arena.step(commands);
    for event in &events {
        match *event {
            ArenaEvent::Rejected { actor, reason } => report.rejected.push((actor, reason)),
            ArenaEvent::AuraRemoved {
                target: 0,
                spell,
                reason,
                ..
            } if spell == veil() => report.ended = Some(reason),
            _ => {}
        }
        report.log.push((tick, *event));
    }
    events
}

fn cast(
    arena: &mut Arena,
    report: &mut StealthReport,
    actor: usize,
    spell: &str,
    target: usize,
) -> Vec<ArenaEvent> {
    step(
        arena,
        report,
        &[ArenaCommand::Cast {
            actor,
            spell: SpellId::named(spell),
            target: Some(target),
        }],
    )
}

fn idle(arena: &mut Arena, report: &mut StealthReport, ticks: u64) {
    for _ in 0..ticks {
        step(arena, report, &[]);
    }
}

fn stealthed(arena: &Arena) -> bool {
    arena_sim::stealth::is_stealthed(&arena.fighters()[0].auras)
}

fn momentum(arena: &Arena) -> u32 {
    class_kit(CLASS)
        .slot(Resource::Momentum)
        .map_or(0, |slot| arena.fighters()[0].resources.as_slice()[slot])
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<StealthReport, String> {
    let arena = Arena::seated(layout.clone(), &[CLASS; 2]).ok_or("no 1v1 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        let (x, z) = PLACES[actor];
        fighter.position = Position { x, z };
    }
    fighters[1].facing = 0;
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    arena.set_auto_attacks(false);
    let mut report = StealthReport::default();
    cast(&mut arena, &mut report, 0, "test_veil", 0);
    report.veiled = stealthed(&arena);
    idle(&mut arena, &mut report, GAP);
    // Unseen: enemy 1's cast at it is refused.
    cast(&mut arena, &mut report, 1, "test_venom", 0);
    idle(&mut arena, &mut report, GAP);
    // At enemy 1's back: Test Shroud, instant, keeps stealth.
    let mut fighters = arena.fighters().to_vec();
    fighters[0].position = BEHIND;
    arena = Arena::restore(layout.clone(), arena.tick(), fighters, None)
        .ok_or("the moved roster is valid")?;
    arena.set_auto_attacks(false);
    cast(&mut arena, &mut report, 0, "test_shroud", 1);
    report.kept = stealthed(&arena);
    // Its global cooldown runs out.
    let gcd = u64::from(arena.fighters()[0].gcd_remaining);
    idle(&mut arena, &mut report, gcd);
    // The plain blow from behind, on a copy without stealth.
    let mut copy = arena.fighters().to_vec();
    copy[0].auras.remove_where(|aura| aura.spell == veil());
    let mut plain = Arena::restore(layout.clone(), arena.tick(), copy, None)
        .ok_or("the copy without stealth is valid")?;
    plain.set_auto_attacks(false);
    report.plain = dusk_hit(&plain.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("test_dusk"),
        target: Some(1),
    }]));
    // The ambush.
    let before = momentum(&arena);
    let events = cast(&mut arena, &mut report, 0, "test_dusk", 1);
    report.ambush = dusk_hit(&events);
    report.gained = momentum(&arena).saturating_sub(before);
    idle(&mut arena, &mut report, GAP);
    Ok(report)
}

/// Checks the report against the rules: unit 0 stealthed, enemy 1's cast
/// refused as untargetable, Test Shroud kept the stealth, the ambush dealt
/// the plain blow from behind raised by the class's ambush bonus, its
/// stealth broke, and it gained Momentum.
pub fn check(report: &StealthReport) -> Result<(), String> {
    if !report.veiled || !report.kept {
        return Err(format!(
            "veiled {}, kept through Test Shroud {}",
            report.veiled, report.kept
        ));
    }
    if report.rejected != [(1, Rejection::Untargetable)] {
        return Err(format!("rejected {:?}", report.rejected));
    }
    let bonus = class_kit(CLASS).ambush_percent;
    match (report.plain, report.ambush) {
        (Some(plain), Some(ambush)) if ambush == plain * (100 + bonus) / 100 => {}
        other => return Err(format!("(plain, ambush) {other:?}, bonus {bonus}%")),
    }
    if report.ended != Some(AuraRemoval::Broken) {
        return Err(format!("stealth ended {:?}", report.ended));
    }
    if report.gained == 0 {
        return Err("the ambush gained no Momentum".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_stealth_scenario_holds() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
    }
}
