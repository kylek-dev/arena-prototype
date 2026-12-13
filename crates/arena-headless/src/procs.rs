//! A scripted rules scenario for slice 1.13a (ADR 0114): in a 2v2 of the
//! melee test fixture (`test_melee`, which carries the proc test spells)
//! unit 0 casts Test Bell and Test Retort. Enemy 1's Test Vein Hook fires
//! Retort's hit-taken proc (Momentum); unit 0's Test Lunge shields it
//! through Retort and tithes its hurt ally 2 through the Test Reflexes
//! passive, at the Bell's halved Mana cost; Test Rally makes Test
//! Quickdraw instant, stronger and splashing onto enemy 3; Quickdraw's two
//! charges run out; a second Lunge goes free at an enemy under Test
//! Challenge; and Rally's end heals unit 0. Swings are off: the subject is
//! procs and modifiers alone.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check reads every amount from the data, so retuning keeps it true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, Position, Rejection};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{ShieldScale, SpellEffect, SpellId};

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Unit 0 at the centre, its ally 2 beside it, enemy 1 ahead and enemy 3
/// beside enemy 1 (within the splash).
const PLACES: [(i32, i32); 4] = [(0, 0), (0, 4_000), (1_200, 0), (1_500, 4_000)];

/// The hurt ally's health when the tithe lands.
const ALLY_HEALTH: u32 = 20_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProcsReport {
    /// Momentum unit 0 gained from Retort's hit-taken proc.
    pub momentum: u32,
    /// Test Lunge's blow, the Retort shield on unit 0 and the tithe on 2.
    pub lunged: u32,
    pub retort_shield: u32,
    pub tithe: u32,
    /// Mana Test Lunge cost under the Bell.
    pub lunge_cost: u32,
    /// Quickdraw under the Rally: whether it was instant, its blow on 1
    /// and its splash on 3.
    pub instant: bool,
    pub quickdraw: u32,
    pub splash: u32,
    /// Charges after each Quickdraw, and the third's refusal.
    pub charges: Vec<u32>,
    pub refused: Option<Rejection>,
    /// Whether the second Lunge (on cooldown) went free at the challenged
    /// enemy, and the third was refused.
    pub free: bool,
    pub after_free: Option<Rejection>,
    /// Healing on unit 0 as the Rally ran out.
    pub rally_end: u32,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn step(arena: &mut Arena, report: &mut ProcsReport, commands: &[ArenaCommand]) -> Vec<ArenaEvent> {
    let tick = arena.tick();
    let events = arena.step(commands);
    for event in &events {
        report.log.push((tick, *event));
    }
    events
}

fn refusal(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

/// `actor` casts `key` at `target`, its GCD cleared first and, when
/// `fresh`, its cooldown too.
fn press(
    arena: &mut Arena,
    report: &mut ProcsReport,
    (actor, key, target): (usize, &str, usize),
    (layout, fresh): (&Layout, bool),
) -> Result<Vec<ArenaEvent>, String> {
    edit(arena, layout, |fighters| {
        fighters[actor].gcd_remaining = 0;
        if fresh {
            fighters[actor].cooldowns[spell(key).index()] = 0;
        }
    })?;
    Ok(step(
        arena,
        report,
        &[ArenaCommand::Cast {
            actor,
            spell: spell(key),
            target: Some(target),
        }],
    ))
}

fn cast(
    arena: &mut Arena,
    report: &mut ProcsReport,
    order: (usize, &str, usize),
    layout: &Layout,
) -> Result<Vec<ArenaEvent>, String> {
    let events = press(arena, report, order, (layout, true))?;
    match refusal(&events) {
        Some(reason) => Err(format!("{} by {} refused: {reason:?}", order.1, order.0)),
        None => Ok(events),
    }
}

/// Restores `arena` with `change` made to its fighters (the ledger, never
/// sent, rides along: a restore keeps it).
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

fn hit(events: &[ArenaEvent], target: usize) -> u32 {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                target: t, damage, ..
            } if t == target => Some(damage),
            _ => None,
        })
        .sum()
}

fn healed(events: &[ArenaEvent], target: usize) -> u32 {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                target: t, amount, ..
            } if t == target => Some(amount),
            _ => None,
        })
        .sum()
}

fn shield(arena: &Arena, actor: usize, key: &str) -> u32 {
    arena.fighters()[actor]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell(key) && aura.is_shield())
        .map(|aura| aura.amount)
        .sum()
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<ProcsReport, String> {
    let mut arena = Arena::seated(layout.clone(), &[CLASS; 4]).ok_or("no 2v2 of the fixture")?;
    edit(&mut arena, layout, |fighters| {
        for (actor, fighter) in fighters.iter_mut().enumerate() {
            let (x, z) = PLACES[actor];
            fighter.position = Position { x, z };
        }
        fighters[0].health = 20_000;
        fighters[2].health = ALLY_HEALTH;
    })?;
    let mut report = ProcsReport::default();
    cast(&mut arena, &mut report, (0, "test_bell", 0), layout)?;
    cast(&mut arena, &mut report, (0, "test_retort", 0), layout)?;
    // A blow taken fires Retort's Momentum.
    let before = arena.fighters()[0].resource(Resource::Momentum);
    cast(&mut arena, &mut report, (1, "test_vein_hook", 0), layout)?;
    report.momentum = arena.fighters()[0]
        .resource(Resource::Momentum)
        .saturating_sub(before);
    // A blow dealt shields unit 0 and tithes its hurt ally.
    let mana = arena.fighters()[0].resource(Resource::Mana);
    let events = cast(&mut arena, &mut report, (0, "test_lunge", 1), layout)?;
    report.lunge_cost = mana.saturating_sub(arena.fighters()[0].resource(Resource::Mana));
    report.lunged = hit(&events, 1);
    report.retort_shield = shield(&arena, 0, "test_retort");
    report.tithe = shield(&arena, 2, "test_reflexes");
    // The Rally's Quickdraw: instant, stronger, splashing; two charges
    // (the Lunge's shared cooldown is waited out first, every charge
    // back).
    cast(&mut arena, &mut report, (0, "test_rally", 0), layout)?;
    let quickdraw = spell("test_quickdraw");
    let wait = arena.fighters()[0].cooldowns[quickdraw.index()];
    for _ in 0..wait {
        step(&mut arena, &mut report, &[]);
    }
    for index in 0..3 {
        let events = press(
            &mut arena,
            &mut report,
            (0, "test_quickdraw", 1),
            (layout, false),
        )?;
        if index == 0 {
            report.instant = events.iter().any(|event| {
                matches!(
                    event,
                    ArenaEvent::Hit {
                        actor: 0,
                        target: 1,
                        ..
                    }
                )
            });
            report.quickdraw = hit(&events, 1);
            report.splash = hit(&events, 3);
        }
        if index < 2 {
            report.charges.push(arena.fighters()[0].charges(quickdraw));
        } else {
            report.refused = refusal(&events);
        }
    }
    // A free Lunge at the challenged enemy, once, while Lunge cools down.
    cast(&mut arena, &mut report, (0, "test_lunge", 1), layout)?;
    cast(&mut arena, &mut report, (0, "test_challenge", 1), layout)?;
    let free = press(
        &mut arena,
        &mut report,
        (0, "test_lunge", 1),
        (layout, false),
    )?;
    report.free = refusal(&free).is_none() && hit(&free, 1) > 0;
    let again = press(
        &mut arena,
        &mut report,
        (0, "test_lunge", 1),
        (layout, false),
    )?;
    report.after_free = refusal(&again);
    // The Rally runs out: its end heals unit 0.
    let left = arena.fighters()[0]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell("test_rally"))
        .map(|aura| aura.remaining_ticks)
        .max()
        .ok_or("the rally holds")?;
    for _ in 0..=left {
        let events = step(&mut arena, &mut report, &[]);
        report.rally_end += healed(&events, 0);
    }
    Ok(report)
}

/// The share of the first `Trigger` shield among `key`'s leaves.
fn trigger_percent(key: &str) -> u32 {
    spell(key)
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::Shield {
                scale: Some(ShieldScale::Trigger(percent)),
                ..
            } => Some(percent),
            _ => None,
        })
        .unwrap_or(0)
}

/// Checks the report against the data: Retort's Momentum and shield, the
/// tithe, the halved cost, the Rally's instant, stronger and splashing
/// Quickdraw, its charges, the free Lunge and the Rally's end.
pub fn check(report: &ProcsReport) -> Result<(), String> {
    let gain = spell("test_retort")
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::GainResource { amount, .. } => Some(amount),
            _ => None,
        })
        .unwrap_or(0);
    if report.momentum != gain || gain == 0 {
        return Err(format!("Momentum +{}, expected +{gain}", report.momentum));
    }
    let part = |percent: u32| report.lunged * percent / 100;
    if report.lunged == 0
        || report.retort_shield != part(trigger_percent("test_retort"))
        || report.tithe != part(trigger_percent("test_reflexes"))
    {
        return Err(format!(
            "lunged {}, Retort shield {}, tithe {}",
            report.lunged, report.retort_shield, report.tithe
        ));
    }
    let full = spell("test_lunge").spell().resource_costs[0].amount;
    // Mana regenerates as the tick ends.
    if report.lunge_cost > full / 2 {
        return Err(format!(
            "Lunge cost {} Mana under the Bell, full {full}",
            report.lunge_cost
        ));
    }
    if !report.instant || report.quickdraw == 0 || report.splash == 0 {
        return Err(format!(
            "Quickdraw instant {}, {} on its target, {} splashed",
            report.instant, report.quickdraw, report.splash
        ));
    }
    if report.charges != [1, 0] || report.refused != Some(Rejection::Cooldown) {
        return Err(format!(
            "charges {:?}, third {:?}",
            report.charges, report.refused
        ));
    }
    if !report.free || report.after_free != Some(Rejection::Cooldown) {
        return Err(format!(
            "free Lunge {}, then {:?}",
            report.free, report.after_free
        ));
    }
    if report.rally_end == 0 {
        return Err("the Rally's end healed nothing".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_procs_scenario_holds() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
    }
}
