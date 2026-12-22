//! A scripted rules scenario for slice 1.3a (ADR 0100): in a 3v3 the melee
//! test fixture (`test_melee`, which carries the area test spells) faces
//! three test-class enemies grouped in the middle of the floor and casts,
//! as each is ready, a burst around one enemy (`test_burst`), a nova around
//! itself (`test_nova`), a chain from the same enemy (`test_chain`) and a
//! heal around itself (`test_mend_ring`) for its hurt team.
//!
//! It runs on the embedded data and the colosseum with no other input. The
//! check reads the areas' sizes, caps and amounts from the data and the
//! positions from the report, so retuning keeps it true: every unit an area
//! reached is on the right side, inside the shape and within the cap, each
//! hit and heal is the data's amount, and each enemy's stun is its first
//! (each unit its own diminishing returns).

use arena_sim::area::{Shape, Side};
use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, Position, Source};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::spells::{SpellEffect, SpellId};

/// The caster's class and its team's and enemies'.
pub const CASTER: Class = Class::TestMelee;
pub const OTHERS: Class = Class::Test;
/// The area spells, in the order cast, and whom each is cast at: the
/// first enemy (actor 1) or the caster itself (actor 0).
pub const CASTS: [(&str, usize); 4] = [
    ("test_burst", 1),
    ("test_nova", 0),
    ("test_chain", 1),
    ("test_mend_ring", 0),
];

/// Where everyone stands, in millimetres: the caster and its two allies a
/// little behind, the enemies 8 m ahead, the first between the others.
const PLACES: [(i32, i32); 6] = [
    (0, 8_000),      // 0: the caster
    (0, 0),          // 1: the enemy the burst and chain are cast at
    (-1_500, 9_000), // 2: an ally
    (1_500, 500),    // 3: an enemy beside the first
    (1_500, 9_000),  // 4: an ally
    (-5_000, 2_000), // 5: an enemy further off
];
/// The caster's team starts hurt, so the heal shows.
const HURT_HEALTH: u32 = 10_000;
/// How long the scenario may run before it is called stuck (40 s).
const MAX_TICKS: u64 = 40 * arena_sim::TICKS_PER_SECOND;

/// One cast and the units it reached, in the order its effects applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaCast {
    pub spell: SpellId,
    pub tick: u64,
    /// (unit, amount): damage, healing or a control's duration in ticks.
    pub reached: Vec<(usize, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaReport {
    pub positions: Vec<Position>,
    pub casts: Vec<AreaCast>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<AreaReport, String> {
    let classes = [CASTER, OTHERS, OTHERS, OTHERS, OTHERS, OTHERS];
    let arena = Arena::seated(layout.clone(), &classes).ok_or("no 3v3 with the fixture")?;
    let mut fighters = arena.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        let (x, z) = PLACES[actor];
        fighter.position = Position { x, z };
        if actor % 2 == 0 {
            fighter.health = HURT_HEALTH;
        }
    }
    let positions = fighters.iter().map(|fighter| fighter.position).collect();
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    let mut report = AreaReport {
        positions,
        casts: Vec::new(),
        log: Vec::new(),
    };
    while arena.tick() < MAX_TICKS && report.casts.len() < CASTS.len() {
        let tick = arena.tick();
        let (key, target) = CASTS[report.casts.len()];
        let spell = SpellId::named(key);
        let caster = &arena.fighters()[0];
        let ready = caster.cooldowns[spell.index()] == 0
            && caster.gcd_remaining == 0
            && caster.active_cast.is_none();
        let commands: Vec<ArenaCommand> = ready
            .then_some(ArenaCommand::Cast {
                actor: 0,
                spell,
                target: Some(target),
            })
            .into_iter()
            .collect();
        let mut reached = Vec::new();
        for event in arena.step(&commands) {
            match event {
                ArenaEvent::Hit {
                    actor: 0,
                    target,
                    damage: amount,
                    source: Source::Spell(of),
                    ..
                }
                | ArenaEvent::Healed {
                    actor: 0,
                    target,
                    amount,
                    source: Source::Spell(of),
                    ..
                } if of == spell => reached.push((target, amount)),
                ArenaEvent::ControlApplied {
                    actor: 0,
                    target,
                    spell: of,
                    duration_ticks,
                    ..
                } if of == spell => reached.push((target, duration_ticks)),
                ArenaEvent::Rejected { actor: 0, reason } => {
                    return Err(format!("{key} was refused at tick {tick}: {reason:?}"));
                }
                _ => {}
            }
            report.log.push((tick, event));
        }
        if ready {
            report.casts.push(AreaCast {
                spell,
                tick,
                reached,
            });
        }
    }
    Ok(report)
}

/// Checks a report against the data: each cast reached more than one unit
/// and at most its cap, only units of its side, inside its shape (the
/// target first for a burst and a chain, each link within a jump of the
/// last and none twice), nearest first where the order is by distance, and
/// each for the data's amount (a heal at most the health missing).
pub fn check(report: &AreaReport) -> Result<(), String> {
    if report.casts.len() != CASTS.len() {
        return Err(format!(
            "{} of {} area casts went off",
            report.casts.len(),
            CASTS.len()
        ));
    }
    let at = |actor: usize| report.positions[actor];
    let distance = |a: Position, b: Position| {
        let (x, z) = (i64::from(a.x - b.x), i64::from(a.z - b.z));
        x * x + z * z
    };
    for (cast, &(key, target)) in report.casts.iter().zip(&CASTS) {
        let rules = cast.spell.spell();
        let area = rules
            .area
            .as_ref()
            .ok_or_else(|| format!("{key} has no area"))?;
        let units: Vec<usize> = cast.reached.iter().map(|&(unit, _)| unit).collect();
        if units.len() < 2 || units.len() > usize::from(area.max_targets) {
            return Err(format!(
                "{key} reached {units:?}, not 2 to {}",
                area.max_targets
            ));
        }
        let mut seen = units.clone();
        seen.sort_unstable();
        seen.dedup();
        if seen.len() != units.len() {
            return Err(format!("{key} reached a unit twice: {units:?}"));
        }
        for &unit in &units {
            let ally = unit % 2 == 0;
            let right_side = match area.affects {
                Side::Enemies => !ally,
                Side::Allies => ally,
                Side::Both => true,
            };
            if !right_side {
                return Err(format!("{key} reached {unit} on the wrong side"));
            }
        }
        let centre = at(target);
        match area.shape {
            Shape::Circle { radius, .. } => {
                let radius = i64::from(radius).pow(2);
                if let Some(&unit) = units.iter().find(|&&u| distance(centre, at(u)) > radius) {
                    return Err(format!("{key} reached {unit} outside its radius"));
                }
                let rest = if units[0] == target {
                    &units[1..]
                } else {
                    &units[..]
                };
                if rest
                    .windows(2)
                    .any(|pair| distance(centre, at(pair[0])) > distance(centre, at(pair[1])))
                {
                    return Err(format!("{key} reached {units:?}, not nearest first"));
                }
            }
            Shape::Chain { jump_radius } => {
                if units[0] != target {
                    return Err(format!("{key} began at {}, not its target", units[0]));
                }
                let jump = i64::from(jump_radius).pow(2);
                if units
                    .windows(2)
                    .any(|pair| distance(at(pair[0]), at(pair[1])) > jump)
                {
                    return Err(format!("{key} jumped too far: {units:?}"));
                }
            }
            Shape::Cone { .. } | Shape::Line { .. } => {
                return Err(format!("{key} is not a circle or a chain"));
            }
        }
        for &(unit, amount) in &cast.reached {
            let expected = match rules.effects.first() {
                Some(SpellEffect::Damage { amount, .. }) => *amount,
                Some(SpellEffect::Heal { amount, .. }) => {
                    let max = arena_sim::arena::max_health(if unit == 0 { CASTER } else { OTHERS });
                    (*amount).min(max - HURT_HEALTH)
                }
                // Each enemy's first stun: the full duration.
                Some(SpellEffect::CrowdControl { duration_ticks, .. }) => *duration_ticks,
                other => return Err(format!("{key} leads with {other:?}")),
            };
            if amount != expected {
                return Err(format!(
                    "{key} gave {unit} {amount}, the data gives {expected}"
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_area_scenario_reaches_the_right_units_for_the_datas_amounts() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        check(&report).unwrap();
        // With the fixture's sizes: the burst reaches the target and its
        // neighbour, the nova all three enemies nearest first, the chain
        // all three from the target, the heal the caster and both allies.
        let reached: Vec<Vec<usize>> = report
            .casts
            .iter()
            .map(|cast| cast.reached.iter().map(|&(unit, _)| unit).collect())
            .collect();
        assert_eq!(
            reached,
            [vec![1, 3], vec![3, 5, 1], vec![1, 3, 5], vec![0, 2, 4]]
        );
        // Deterministic: a second run is the same.
        assert_eq!(run(&layout).unwrap(), report);
        // The check refuses a unit outside the burst and a repeated link.
        let mut broken = report.clone();
        let damage = broken.casts[0].reached[0].1;
        broken.casts[0].reached.push((5, damage));
        assert!(check(&broken).is_err());
        let mut broken = report;
        let link = broken.casts[2].reached[0];
        broken.casts[2].reached.push(link);
        assert!(check(&broken).is_err());
    }
}
