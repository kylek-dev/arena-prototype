//! A scripted rules scenario for slice 1.12 (ADR 0113): in a 2v2 of the
//! melee test fixture (`test_melee`, which carries the link test spells)
//! unit 0 bonds its ally 2 with Test Kinbond. Enemy 1's Pulse on the ally
//! moves the bond's share to unit 0 before the ally's reductions; unit 0's
//! Test Succor on the nearly full ally flows its overheal back across the
//! bond; Test Hearts swaps their health, its Blood capped per swap; Test
//! Vein Hook heals unit 0 for its share of the damage; Test Threadwalk
//! takes unit 0 to its partner; and the ally left beyond the leash for the
//! break time snaps the bond. Swings are off: the subject is links alone.
//!
//! It runs on the embedded data and the colosseum with no other input, and
//! the check reads every amount from the data, so retuning keeps it true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, AuraRemoval, Position};
use arena_sim::classes::{Class, Resource};
use arena_sim::links::{Transfer, percent_of};
use arena_sim::map::Layout;
use arena_sim::spells::{SpellEffect, SpellId, class_kit};

/// Everyone plays the fixture.
pub const CLASS: Class = Class::TestMelee;

/// Unit 0 at the centre, its ally 2 beside it, the enemies 4 m off.
const PLACES: [(i32, i32); 4] = [(0, 0), (0, 4_000), (1_200, 0), (1_200, 4_000)];

/// Room the ally has below full when unit 0 heals it.
const ROOM: u32 = 500;

/// Health before the swap: unit 0's and its ally's.
const BEFORE_SWAP: (u32, u32) = (25_000, 10_000);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinksReport {
    /// Pulse on the ally: what it took, and the bond's share on unit 0.
    pub struck: u32,
    pub redirected: u32,
    /// Healing past full on the ally that flowed to unit 0.
    pub overhealed: u32,
    /// Health after the swap (unit 0, ally), and unit 0's Blood for it.
    pub swapped: (u32, u32),
    pub blood: u32,
    /// Test Vein Hook's blow, and the leech heal on unit 0.
    pub hooked: u32,
    pub leeched: u32,
    /// Unit 0's distance (mm) to its partner after Test Threadwalk.
    pub walked_gap: u64,
    /// How the bond ended, if it did.
    pub ended: Option<AuraRemoval>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn step(arena: &mut Arena, report: &mut LinksReport, commands: &[ArenaCommand]) -> Vec<ArenaEvent> {
    let tick = arena.tick();
    let events = arena.step(commands);
    for event in &events {
        if let ArenaEvent::AuraRemoved {
            target: 2,
            spell: from,
            reason,
            ..
        } = *event
            && from == spell("test_kinbond")
        {
            report.ended = Some(reason);
        }
        report.log.push((tick, *event));
    }
    events
}

/// `actor` casts `key` at `target`, its cooldowns cleared first.
fn cast(
    arena: &mut Arena,
    report: &mut LinksReport,
    (actor, key, target): (usize, &str, usize),
    layout: &Layout,
) -> Result<Vec<ArenaEvent>, String> {
    edit(arena, layout, |fighters| {
        fighters[actor].gcd_remaining = 0;
        fighters[actor].cooldowns[spell(key).index()] = 0;
    })?;
    let events = step(
        arena,
        report,
        &[ArenaCommand::Cast {
            actor,
            spell: spell(key),
            target: Some(target),
        }],
    );
    match events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    }) {
        Some(reason) => Err(format!("{key} by {actor} refused: {reason:?}")),
        None => Ok(events),
    }
}

/// Restores `arena` with `change` made to its fighters.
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

fn moved(events: &[ArenaEvent], kind: Transfer) -> u32 {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Transferred {
                amount, kind: k, ..
            } if k == kind => Some(amount),
            _ => None,
        })
        .sum()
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

/// `key`'s first `Damage` or `Heal` amount.
fn amount(key: &str) -> u32 {
    spell(key)
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::Damage { amount, .. } | SpellEffect::Heal { amount, .. } => Some(amount),
            _ => None,
        })
        .unwrap_or(0)
}

/// Test Kinbond's link rules.
fn bond() -> Option<arena_sim::links::Link> {
    spell("test_kinbond")
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::Link { rules, .. } => Some(rules),
            _ => None,
        })
}

fn blood(arena: &Arena) -> u32 {
    class_kit(CLASS)
        .slot(Resource::Blood)
        .map_or(0, |slot| arena.fighters()[0].resources.as_slice()[slot])
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<LinksReport, String> {
    let arena = Arena::seated(layout.clone(), &[CLASS; 4]).ok_or("no 2v2 of the fixture")?;
    let mut arena = arena;
    edit(&mut arena, layout, |fighters| {
        for (actor, fighter) in fighters.iter_mut().enumerate() {
            let (x, z) = PLACES[actor];
            fighter.position = Position { x, z };
        }
    })?;
    let mut report = LinksReport::default();
    cast(&mut arena, &mut report, (0, "test_kinbond", 2), layout)?;
    // The bond takes its share of a blow on the ally.
    let events = cast(&mut arena, &mut report, (1, "pulse", 2), layout)?;
    report.struck = hit(&events, 2);
    report.redirected = moved(&events, Transfer::Redirected);
    // Healing past full on the ally flows to unit 0.
    edit(&mut arena, layout, |fighters| {
        fighters[0].health = 10_000;
        fighters[2].health = fighters[2].max_health() - ROOM;
    })?;
    let events = cast(&mut arena, &mut report, (0, "test_succor", 2), layout)?;
    report.overhealed = moved(&events, Transfer::Overhealed);
    // The swap.
    edit(&mut arena, layout, |fighters| {
        fighters[0].health = BEFORE_SWAP.0;
        fighters[2].health = BEFORE_SWAP.1;
    })?;
    let before = blood(&arena);
    cast(&mut arena, &mut report, (0, "test_hearts", 2), layout)?;
    report.swapped = (arena.fighters()[0].health, arena.fighters()[2].health);
    report.blood = blood(&arena).saturating_sub(before);
    // Leech.
    edit(&mut arena, layout, |fighters| fighters[0].health = 10_000)?;
    let events = cast(&mut arena, &mut report, (0, "test_vein_hook", 1), layout)?;
    report.hooked = hit(&events, 1);
    report.leeched = healed(&events, 0);
    // To the partner, 20 m off.
    edit(&mut arena, layout, |fighters| {
        fighters[2].position = Position { x: 0, z: -20_000 };
    })?;
    cast(&mut arena, &mut report, (0, "test_threadwalk", 2), layout)?;
    let fighters = arena.fighters();
    report.walked_gap = fighters[0]
        .position
        .distance_squared(fighters[2].position)
        .unsigned_abs()
        .isqrt();
    // Beyond the leash for its break time: the bond snaps.
    let (range, ticks) = bond()
        .and_then(|bond| bond.leash)
        .ok_or("Test Kinbond has a leash")?;
    edit(&mut arena, layout, |fighters| {
        fighters[2].position = Position {
            x: 0,
            z: fighters[0].position.z - range as i32 - 2_000,
        };
    })?;
    for _ in 0..ticks {
        step(&mut arena, &mut report, &[]);
    }
    Ok(report)
}

/// Checks the report against the data: the bond's share of the Pulse, the
/// overheal, the swap and its capped Blood, the leech, the walk to the
/// partner and the snapped bond.
pub fn check(report: &LinksReport) -> Result<(), String> {
    let pulse = amount("pulse");
    let share = bond()
        .and_then(|bond| bond.redirect)
        .map_or(0, |redirect| u32::from(redirect.percent));
    let part = percent_of(pulse, share);
    if (report.struck, report.redirected) != (pulse - part, part) || part == 0 {
        return Err(format!(
            "(struck, redirected) ({}, {}), expected ({}, {part})",
            report.struck,
            report.redirected,
            pulse - part
        ));
    }
    let succor = amount("test_succor");
    if report.overhealed != succor - ROOM {
        return Err(format!(
            "overhealed {}, expected {}",
            report.overhealed,
            succor - ROOM
        ));
    }
    if report.swapped != (BEFORE_SWAP.1, BEFORE_SWAP.0) {
        return Err(format!("swapped to {:?}", report.swapped));
    }
    let max = arena_sim::arena::max_health(CLASS);
    let lost = (BEFORE_SWAP.0 - BEFORE_SWAP.1) * 100 / max;
    if report.blood == 0 || report.blood >= lost {
        return Err(format!(
            "Blood {} for a {lost}% loss: the swap's cap holds it below",
            report.blood
        ));
    }
    let leech = spell("test_vein_hook").spell().leaf(0).leech_percent;
    if report.hooked == 0 || report.leeched != percent_of(report.hooked, leech) {
        return Err(format!(
            "hooked {}, leeched {} at {leech}%",
            report.hooked, report.leeched
        ));
    }
    if report.walked_gap >= 5_000 {
        return Err(format!(
            "{} mm from the partner after Threadwalk",
            report.walked_gap
        ));
    }
    if report.ended != Some(AuraRemoval::Broken) {
        return Err(format!("the bond ended {:?}", report.ended));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_links_scenario_holds() {
        let layout = arena_map::colosseum().layout;
        let report = super::run(&layout).unwrap();
        super::check(&report).unwrap();
    }
}
