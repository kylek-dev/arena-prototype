//! A scripted rules scenario for slice 1.10b (ADR 0110): in a 2v2 of the
//! melee test fixture (`test_melee`, which carries the summon test spells)
//! unit 0 raises Test Ghouls past their cap (the oldest is replaced), then
//! sends them at enemy 3 with Test Unleash and lets them claw (each claw a
//! Momentum gain for their owner); enemy 1 kills one, then unit 0 spends
//! the rest on Test Ossuary for a shield that grows with the count. Unit 0
//! asking for Test Unleash with no ghouls left is refused. Swings are on:
//! the ghouls' AI and claws are the subject.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check reads every amount from the data, so retuning keeps it true.

use arena_sim::arena::{
    Arena, ArenaCommand, ArenaEvent, Despawn, Position, Rejection, Source, valid_match_roster,
};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::spells::{SpellId, SummonId};

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// A few metres apart, enemy 3 out of the others' weapon reach (even
/// actors one team, odd the other).
const PLACES: [(i32, i32); 4] = [(0, 0), (0, 3_000), (-1_500, 0), (6_000, 6_000)];

/// The script: (actor, spell, target), each cast once its caster is free,
/// after the previous one by `GAP` ticks.
const SCRIPT: [(usize, &str, usize); 6] = [
    (0, "test_raise", 0),
    (0, "test_raise", 0),
    (0, "test_raise", 0),
    // One past the cap: the oldest goes.
    (0, "test_raise", 0),
    (0, "test_unleash", 3),
    // The rest of the ghouls go into a shield.
    (0, "test_ossuary", 0),
];

/// Ticks between scripted casts, and the ghouls' time to claw after the
/// order (3 s).
const GAP: u64 = 20;
const CLAW_TICKS: u64 = 3 * arena_sim::TICKS_PER_SECOND;

/// How long the scenario may run before it is called stuck (30 s).
const MAX_TICKS: u64 = 30 * arena_sim::TICKS_PER_SECOND;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SummonsReport {
    /// (owner, unit) of each summon raised.
    pub raised: Vec<(usize, usize)>,
    /// (unit, why) of each summon gone without dying.
    pub despawned: Vec<(usize, Despawn)>,
    /// (tick, unit, target) of each claw that struck.
    pub claws: Vec<(u64, usize, usize)>,
    /// The tick Test Unleash was cast.
    pub ordered_at: Option<u64>,
    /// Summons killed, by whom.
    pub killed: Vec<(usize, Option<usize>)>,
    /// Unit 0's Test Ossuary shield as it landed.
    pub shield: Option<u32>,
    /// How many summons Test Ossuary consumed.
    pub consumed: usize,
    /// (actor, reason) of each refused cast.
    pub rejected: Vec<(usize, Rejection)>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn record(report: &mut SummonsReport, tick: u64, events: Vec<ArenaEvent>) {
    for event in events {
        match event {
            ArenaEvent::Summoned { actor, unit, .. } => report.raised.push((actor, unit)),
            ArenaEvent::Despawned { actor, why } => {
                report.despawned.push((actor, why));
                if why == Despawn::Consumed {
                    report.consumed += 1;
                }
            }
            ArenaEvent::Hit {
                actor,
                target,
                source: Source::AutoAttack,
                ..
            } if actor >= 4 => report.claws.push((tick, actor, target)),
            ArenaEvent::Died { actor, killer, .. } if actor >= 4 => {
                report.killed.push((actor, killer));
            }
            ArenaEvent::Rejected { actor, reason } => report.rejected.push((actor, reason)),
            _ => {}
        }
        report.log.push((tick, event));
    }
}

fn cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell: SpellId::named(spell),
        target: Some(target),
    }])
}

fn idle(arena: &mut Arena, report: &mut SummonsReport, ticks: u64) -> Result<(), String> {
    for _ in 0..ticks {
        let tick = arena.tick();
        let events = arena.step(&[]);
        record(report, tick, events);
        if !valid_match_roster(arena.fighters()) {
            return Err(format!("tick {tick}: the roster lost its shape"));
        }
    }
    Ok(())
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<SummonsReport, String> {
    let arena = Arena::seated(layout.clone(), &[CLASS; 4]).ok_or("no 2v2 of the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        let (x, z) = PLACES[actor];
        fighter.position = Position { x, z };
    }
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    let mut report = SummonsReport {
        raised: Vec::new(),
        despawned: Vec::new(),
        claws: Vec::new(),
        ordered_at: None,
        killed: Vec::new(),
        shield: None,
        consumed: 0,
        rejected: Vec::new(),
        log: Vec::new(),
    };
    for (step, &(actor, spell, target)) in SCRIPT.iter().enumerate() {
        if spell == "test_ossuary" {
            // Enemy 1 kills one ghoul first: a death, not a despawn.
            let ghoul = arena.owned(0, ghoul()).next().ok_or("a ghoul to kill")?;
            let mut fighters = arena.fighters().to_vec();
            fighters[ghoul].health = 1;
            arena = Arena::restore(layout.clone(), arena.tick(), fighters, None)
                .ok_or("the wounded ghoul's roster is valid")?;
            let tick = arena.tick();
            let events = cast(&mut arena, 1, "test_burst", ghoul);
            record(&mut report, tick, events);
            idle(&mut arena, &mut report, GAP)?;
        }
        let tick = arena.tick();
        let events = cast(&mut arena, actor, spell, target);
        record(&mut report, tick, events);
        if spell == "test_unleash" {
            report.ordered_at = Some(tick);
        }
        if spell == "test_ossuary" {
            report.shield = arena.fighters()[0]
                .auras
                .iter()
                .find(|aura| aura.spell == SpellId::named("test_ossuary"))
                .map(|aura| aura.amount);
        }
        let wait = if step == 4 { CLAW_TICKS } else { GAP };
        idle(&mut arena, &mut report, wait)?;
        if arena.tick() > MAX_TICKS {
            return Err("the script ran too long".into());
        }
    }
    // With none left, an order is refused.
    let tick = arena.tick();
    let events = cast(&mut arena, 0, "test_unleash", 3);
    record(&mut report, tick, events);
    Ok(report)
}

fn ghoul() -> SummonId {
    SummonId::named("test_ghoul").expect("the fixture's ghoul")
}

/// Checks the report against the rules: the cap replaced the oldest, the
/// ghouls clawed only enemy 3 once ordered, a killed ghoul died (not
/// despawned), the shield grew by the data's percent per ghoul consumed,
/// and the last order was refused for want of summons.
pub fn check(report: &SummonsReport) -> Result<(), String> {
    let cap = ghoul().unit().cap as usize;
    if report.raised.len() != cap + 1 {
        return Err(format!("raised {:?}, cap {cap}", report.raised));
    }
    let first = report.raised[0].1;
    if !report.despawned.contains(&(first, Despawn::Replaced)) {
        return Err(format!(
            "the oldest was not replaced: {:?}",
            report.despawned
        ));
    }
    // Once ordered, the ghouls claw enemy 3 only (it out of everyone
    // else's reach); before, the nearest enemy.
    let ordered = report.ordered_at.ok_or("Test Unleash was cast")?;
    let after: Vec<_> = report
        .claws
        .iter()
        .filter(|&&(tick, ..)| tick > ordered)
        .collect();
    if after.is_empty() || after.iter().any(|&&(_, _, target)| target != 3) {
        return Err(format!("claws after the order {after:?}"));
    }
    if report.killed.len() != 1 || report.killed[0].1 != Some(1) {
        return Err(format!("killed {:?}", report.killed));
    }
    if report.consumed != cap - 1 {
        return Err(format!(
            "consumed {}, expected {}",
            report.consumed,
            cap - 1
        ));
    }
    let def = SpellId::named("test_ossuary").definition();
    let scale = def.effects.iter().find_map(|effect| match *effect {
        arena_sim::spells::SpellEffect::Shield {
            amount,
            scale:
                Some(arena_sim::spells::ShieldScale::PerSummon {
                    percent_per,
                    max_percent,
                }),
            ..
        } => Some((amount, percent_per, max_percent)),
        _ => None,
    });
    let (amount, per, most) = scale.ok_or("Test Ossuary is a per-summon shield")?;
    let pool = arena_sim::spells::class_kit(CLASS).max_health;
    let percent = (per * report.consumed as u32).min(most);
    let expected = amount + pool * percent / 100;
    if report.shield != Some(expected) {
        return Err(format!("shield {:?}, expected {expected}", report.shield));
    }
    if report.rejected.last() != Some(&(0, Rejection::NoSummons)) {
        return Err(format!("rejected {:?}", report.rejected));
    }
    Ok(())
}
