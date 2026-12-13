//! A scripted rules scenario for slice 1.6 (ADR 0105): in a 2v2 of the
//! melee test fixture (`test_melee`, which carries the dispel test spells)
//! units 1 and 3 lay a Magic root and slow, Magic and Poison debuffs on
//! unit 0; unit 2 rinses two of the Magic ones (healing unit 0 for each),
//! salts away the poison and one of root and slow, then shoulders a bleed
//! and its healing reduction onto itself at half their time (a transfer
//! that names healing reduction, which no cleanse takes), leaving the root
//! (crowd control, which the transfer leaves). A removal that cannot take
//! every match draws at random from the match's seeded rolls (the user's
//! decision, 2026-12-12), so the names below are the draws of this
//! scenario's seed (`SEED`), the same on every run. On the other side, unit 0
//! purges unit 1's Magic buffs: the shield first, then a buff, then every
//! shield and one other buff at once; a purge on unit 1 under harmful
//! immunity is refused.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check names spells, never amounts, so retuning keeps it true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, Position, Source};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::spells::SpellId;

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Everyone a few metres apart, inside every fixture spell's range.
const PLACES: [(i32, i32); 4] = [(0, 0), (0, 3_000), (2_000, -1_000), (2_000, 3_000)];

/// The script: (actor, spell, target), each cast when its caster is free.
const SCRIPT: [(usize, &str, usize); 18] = [
    // A blow first, so the rinse's heals have health to restore.
    (1, "pulse", 0),
    (3, "test_pin", 0),
    (1, "test_brand", 0),
    (3, "test_venom", 0),
    (1, "test_hex", 0),
    (2, "test_rinse", 0),
    (2, "test_salts", 0),
    (1, "test_gash", 0),
    (2, "test_shoulder", 0),
    (3, "test_ward", 1),
    (1, "test_bled_thin", 1),
    (0, "test_lye", 1),
    (0, "test_pare", 1),
    (3, "test_renew", 1),
    (1, "test_tithe_ward", 1),
    (0, "test_guardbreak", 1),
    (1, "test_vanish", 1),
    (0, "test_lye", 1),
];

/// The match seed whose draws the check names (see the module comment).
/// Rolls are keyed on spells' data ids (rules 35), so adding abilities to
/// the data leaves them; 13 is a seed whose draws are the ones named.
const SEED: u64 = 13;

/// Ticks run after the last cast, so the moved bleed pulses on its new
/// bearer.
const TAIL_TICKS: u64 = 2 * arena_sim::TICKS_PER_SECOND;

/// How long the scenario may run before it is called stuck (60 s).
const MAX_TICKS: u64 = 60 * arena_sim::TICKS_PER_SECOND;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispelReport {
    /// The tick each scripted cast was issued.
    pub casts: Vec<u64>,
    /// (actor, spell, removed aura) of each `Dispelled`.
    pub dispelled: Vec<(usize, SpellId, SpellId)>,
    /// (aura caster, bearer, spell) of each gash aura landing on unit 2 (a
    /// transfer's, its original caster kept).
    pub moved: Vec<(usize, usize, SpellId)>,
    /// (actor, target, source) of each refusal by immunity.
    pub immune: Vec<(usize, usize, Source)>,
    /// (actor, target, spell) of each heal a dispel's per-removal effect
    /// gave.
    pub heals: Vec<(usize, usize, SpellId)>,
    /// (actor, target) of each pulse of the moved bleed.
    pub bleeds: Vec<(usize, usize)>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<DispelReport, String> {
    run_seeded(layout, SEED)
}

/// Runs the scenario with the match seed `seed`.
fn run_seeded(layout: &Layout, seed: u64) -> Result<DispelReport, String> {
    let arena = Arena::seated(layout.clone(), &[CLASS; 4]).ok_or("no 2v2 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        let (x, z) = PLACES[actor];
        fighter.position = Position { x, z };
    }
    let mut arena = Arena::restore(layout.clone(), 0, fighters, None)
        .ok_or("the placed fighters are valid")?
        .with_seed(seed);
    // Swings would muddy the hits.
    arena.set_auto_attacks(false);
    let dispels = [
        SpellId::named("test_rinse"),
        SpellId::named("test_salts"),
        SpellId::named("test_shoulder"),
    ];
    let gash = SpellId::named("test_gash");
    let mut report = DispelReport {
        casts: Vec::new(),
        dispelled: Vec::new(),
        moved: Vec::new(),
        immune: Vec::new(),
        heals: Vec::new(),
        bleeds: Vec::new(),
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
                    vec![ArenaCommand::Cast {
                        actor,
                        spell: SpellId::named(spell),
                        target: Some(target),
                    }]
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
                ArenaEvent::Dispelled {
                    actor, spell, aura, ..
                } => report.dispelled.push((actor, spell, aura)),
                ArenaEvent::AuraApplied {
                    actor,
                    target: 2,
                    spell,
                    ..
                } if spell == gash => report.moved.push((actor, 2, spell)),
                ArenaEvent::Immune {
                    actor,
                    target,
                    source,
                } => report.immune.push((actor, target, source)),
                ArenaEvent::Healed {
                    actor,
                    target,
                    source: Source::Spell(spell),
                    ..
                } if dispels.contains(&spell) => report.heals.push((actor, target, spell)),
                ArenaEvent::Hit {
                    actor,
                    target: 2,
                    source: Source::Periodic(spell),
                    ..
                } if spell == gash => report.bleeds.push((actor, 2)),
                _ => {}
            }
            report.log.push((tick, event));
        }
    }
    Err(format!("the scenario ran past {MAX_TICKS} ticks"))
}

/// Checks a report, as the module says.
pub fn check(report: &DispelReport) -> Result<(), String> {
    let spell = SpellId::named;
    if report.casts.len() != SCRIPT.len() {
        return Err(format!("{} of {} casts", report.casts.len(), SCRIPT.len()));
    }
    let expected = [
        // Two of the three Magic debuffs (the pin counts once a spell), as
        // drawn.
        (2, spell("test_rinse"), spell("test_brand")),
        (2, spell("test_rinse"), spell("test_hex")),
        // Every Poison damage over time, then one of root and slow.
        (2, spell("test_salts"), spell("test_venom")),
        (2, spell("test_salts"), spell("test_pin")),
        // The bleed's healing reduction and the bleed, as drawn, not the
        // root.
        (2, spell("test_shoulder"), spell("test_gash")),
        (2, spell("test_shoulder"), spell("test_gash")),
        // A shield before an older buff, then a buff, as drawn.
        (0, spell("test_lye"), spell("test_ward")),
        (0, spell("test_pare"), spell("test_bled_thin")),
        // Every shield, then one other buff, as drawn.
        (0, spell("test_guardbreak"), spell("test_tithe_ward")),
        (0, spell("test_guardbreak"), spell("test_renew")),
    ];
    if report.dispelled != expected {
        return Err(format!(
            "dispelled {:?}, expected {expected:?}",
            report.dispelled
        ));
    }
    // Each Magic debuff rinsed healed unit 0 once.
    let rinse = (2, 0, spell("test_rinse"));
    if report.heals != [rinse, rinse] {
        return Err(format!(
            "heals {:?}, expected two rinse heals",
            report.heals
        ));
    }
    // The bleed and its healing reduction moved to unit 2 as unit 1's,
    // and the bleed pulsed there as unit 1's.
    let gash = (1, 2, spell("test_gash"));
    if report.moved != [gash, gash] {
        return Err(format!(
            "moved {:?}, expected the bleed and its healing reduction",
            report.moved
        ));
    }
    if report.bleeds.is_empty() || report.bleeds.iter().any(|&pulse| pulse != (1, 2)) {
        return Err(format!("bleed pulses {:?}", report.bleeds));
    }
    // Harmful immunity refused the last purge.
    if report.immune != [(0, 1, Source::Spell(spell("test_lye")))] {
        return Err(format!("immune {:?}", report.immune));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dispel_scenario_cleanses_moves_and_purges_as_the_rules_say() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        check(&report).unwrap();
        // Deterministic: a second run is the same.
        assert_eq!(run(&layout).unwrap(), report);
        // The check refuses a missing removal and a transfer to another.
        let mut broken = report.clone();
        broken.dispelled.pop();
        assert!(check(&broken).is_err());
        let mut broken = report;
        broken.moved[0].0 = 2;
        assert!(check(&broken).is_err());
    }
}
