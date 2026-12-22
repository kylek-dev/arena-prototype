//! A scripted rules scenario for slice 1.5 (ADR 0104): in a 2v2 of the
//! melee test fixture (`test_melee`, which carries the immunity test
//! spells) unit 0 is stunned and breaks free, turns immune and is struck
//! and seared for nothing, ends its immunity by attacking; unit 1 turns
//! untargetable, is refused as a target, and recasts to end it; unit 3's
//! parry stance takes unit 0's weapon blow from the front; unit 0 is
//! poisoned, removes the poison, and its Poison immunity takes the next
//! poison's pulses.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check names spells, never amounts, so retuning keeps it true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, AuraRemoval, Position, Rejection, Source};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::spells::SpellId;

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Everyone a few metres apart, inside every fixture spell's range; unit 3
/// stands within weapon reach of unit 0.
const PLACES: [(i32, i32); 4] = [(0, 0), (0, 3_000), (2_000, -1_000), (0, 1_500)];

/// The script: (actor, spell, target), each cast when its caster is free.
const SCRIPT: [(usize, &str, usize); 15] = [
    (1, "test_bash", 0),
    (0, "break_free", 0),
    (0, "test_vanish", 0),
    (1, "pulse", 0),
    (3, "test_sear", 0),
    (0, "pulse", 1),
    (1, "test_interstice", 1),
    (2, "pulse", 1),
    (1, "test_interstice", 1),
    (3, "test_guard", 3),
    (0, "test_cleave", 3),
    (1, "test_venom", 0),
    (0, "test_antidote", 0),
    (1, "test_venom", 0),
    // Waits out the poison's first pulses, refused.
    (2, "test_hide", 2),
];

/// Ticks run after the last cast, so the last poison pulses.
const TAIL_TICKS: u64 = 3 * arena_sim::TICKS_PER_SECOND;

/// How long the scenario may run before it is called stuck (40 s).
const MAX_TICKS: u64 = 40 * arena_sim::TICKS_PER_SECOND;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImmunityReport {
    /// The tick each scripted cast was issued.
    pub casts: Vec<u64>,
    /// (actor, target, source) of each blow or effect an immunity took.
    pub immune: Vec<(usize, usize, Source)>,
    /// (actor, target, spell) of each crowd control refused as immune.
    pub resisted: Vec<(usize, usize, SpellId)>,
    /// (actor, target, source) of each parried blow.
    pub parried: Vec<(usize, usize, Source)>,
    /// (bearer, spell) of each aura ended early.
    pub cancelled: Vec<(usize, SpellId)>,
    /// (actor, spell, removed aura) of each removal.
    pub dispelled: Vec<(usize, SpellId, SpellId)>,
    /// (actor, reason) of each refused cast.
    pub rejected: Vec<(usize, Rejection)>,
    /// (actor, target, spell) of each spell hit.
    pub hits: Vec<(usize, usize, SpellId)>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<ImmunityReport, String> {
    let arena = Arena::seated(layout.clone(), &[CLASS; 4]).ok_or("no 2v2 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        let (x, z) = PLACES[actor];
        fighter.position = Position { x, z };
    }
    // Unit 3 faces unit 0 (toward −z is facing 0).
    fighters[3].facing = 0;
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    // Swings would muddy the hits.
    arena.set_auto_attacks(false);
    let mut report = ImmunityReport {
        casts: Vec::new(),
        immune: Vec::new(),
        resisted: Vec::new(),
        parried: Vec::new(),
        cancelled: Vec::new(),
        dispelled: Vec::new(),
        rejected: Vec::new(),
        hits: Vec::new(),
        log: Vec::new(),
    };
    let mut done_at = None;
    while arena.tick() < MAX_TICKS {
        let tick = arena.tick();
        let commands = match SCRIPT.get(report.casts.len()) {
            Some(&(actor, spell, target)) => {
                let caster = &arena.fighters()[actor];
                if caster.gcd_remaining == 0 && caster.active_cast.is_none() {
                    report.casts.push(tick);
                    let spell = SpellId::named(spell);
                    let mut commands = Vec::new();
                    // A melee blow needs its enemy in front (ADR 0167).
                    if spell.spell().must_face {
                        commands.push(ArenaCommand::Face {
                            actor,
                            facing: crate::policy::heading(
                                caster.position,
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
                } else {
                    Vec::new()
                }
            }
            None => {
                let end = *done_at.get_or_insert(tick + TAIL_TICKS);
                if tick >= end {
                    return Ok(report);
                }
                Vec::new()
            }
        };
        for event in arena.step(&commands) {
            match event {
                ArenaEvent::Immune {
                    actor,
                    target,
                    source,
                } => report.immune.push((actor, target, source)),
                ArenaEvent::ControlResisted {
                    actor,
                    target,
                    spell,
                    ..
                } => report.resisted.push((actor, target, spell)),
                ArenaEvent::Parried {
                    actor,
                    target,
                    source,
                } => report.parried.push((actor, target, source)),
                ArenaEvent::AuraRemoved {
                    target,
                    spell,
                    reason: AuraRemoval::Cancelled,
                    ..
                } => report.cancelled.push((target, spell)),
                ArenaEvent::Dispelled {
                    actor, spell, aura, ..
                } => report.dispelled.push((actor, spell, aura)),
                ArenaEvent::Rejected { actor, reason } => report.rejected.push((actor, reason)),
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
    }
    Err(format!("the scenario ran past {MAX_TICKS} ticks"))
}

/// Checks a report, as the module says.
pub fn check(report: &ImmunityReport) -> Result<(), String> {
    let spell = SpellId::named;
    let from = |name: &str| Source::Spell(spell(name));
    if report.casts.len() != SCRIPT.len() {
        return Err(format!("{} of {} casts", report.casts.len(), SCRIPT.len()));
    }
    // Break Free took the stun; the antidote took the first poison.
    let expected = [
        (0, spell("break_free"), spell("test_bash")),
        (0, spell("test_antidote"), spell("test_venom")),
    ];
    if report.dispelled != expected {
        return Err(format!(
            "dispelled {:?}, expected {expected:?}",
            report.dispelled
        ));
    }
    // The vanished unit took nothing from the blow and the sear; then the
    // second poison's every pulse met the Poison immunity.
    let (direct, pulses): (Vec<_>, Vec<_>) = report
        .immune
        .iter()
        .partition(|(_, _, source)| matches!(source, Source::Spell(_)));
    let expected = [(1, 0, from("pulse")), (3, 0, from("test_sear"))];
    if direct.into_iter().copied().collect::<Vec<_>>() != expected {
        return Err(format!(
            "immune {:?}, expected {expected:?} first",
            report.immune
        ));
    }
    let venom = Source::Periodic(spell("test_venom"));
    if pulses.is_empty() || pulses.iter().any(|&&pulse| pulse != (1, 0, venom)) {
        return Err(format!("refused pulses {pulses:?}, expected the poison's"));
    }
    if !report.resisted.is_empty() {
        return Err(format!("resisted {:?}", report.resisted));
    }
    // Attacking ended the vanish (its quickening too); the recast ended
    // the interstice (its slow too).
    let expected = [
        (0, spell("test_vanish")),
        (0, spell("test_vanish")),
        (1, spell("test_interstice")),
        (1, spell("test_interstice")),
    ];
    if report.cancelled != expected {
        return Err(format!(
            "cancelled {:?}, expected {expected:?}",
            report.cancelled
        ));
    }
    // The untargetable unit was refused as a target.
    if report.rejected != [(2, Rejection::Untargetable)] {
        return Err(format!("rejected {:?}", report.rejected));
    }
    // The stance took the weapon from the front.
    if report.parried != [(0, 3, from("test_cleave"))] {
        return Err(format!("parried {:?}", report.parried));
    }
    // What landed: only unit 0's attack on unit 1, which ended its vanish.
    if report.hits != [(0, 1, spell("pulse"))] {
        return Err(format!("hits {:?}", report.hits));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_immunity_scenario_refuses_ends_and_parries_as_the_rules_say() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        check(&report).unwrap();
        // Deterministic: a second run is the same.
        assert_eq!(run(&layout).unwrap(), report);
        // The check refuses a landed blow and a missing parry.
        let mut broken = report.clone();
        broken.hits.push((1, 0, SpellId::named("pulse")));
        assert!(check(&broken).is_err());
        let mut broken = report;
        broken.parried.clear();
        assert!(check(&broken).is_err());
    }
}
