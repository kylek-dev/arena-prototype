//! A scripted rules scenario for slice 1.3b (ADR 0101): in a 3v3 the melee
//! test fixture (`test_melee`, which carries the ground test spells) casts
//! a ground blast at a point between three test-class enemies, a timed
//! ground heal at a point among its hurt team, and two ground casts the
//! server must refuse: a point beyond its range and a point beside its
//! spawn room, off the open floor.
//!
//! It runs on the embedded data and the colosseum with no other input. The
//! check reads the spells' radii, caps, ranges and amounts from the data and
//! the positions from the report, so retuning keeps it true: each landed
//! cast reached only units of its side within its radius of the point,
//! nearest the point first, within the cap, for the data's amount; each
//! refused cast was refused for the right reason and reached nobody.

use arena_sim::area::Side;
use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, Position, Rejection, Source};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::spells::{SpellEffect, SpellId};

/// The caster's class and its team's and enemies'.
pub const CASTER: Class = Class::TestMelee;
pub const OTHERS: Class = Class::Test;

/// Where everyone stands, in millimetres: the caster and its two allies a
/// little behind, the enemies about 8 m ahead.
const PLACES: [(i32, i32); 6] = [
    (0, 8_000),      // 0: the caster
    (0, 0),          // 1: an enemy
    (-1_500, 9_000), // 2: an ally
    (1_500, 500),    // 3: an enemy
    (1_500, 9_000),  // 4: an ally
    (-2_000, 1_000), // 5: an enemy
];
/// The caster's team starts hurt, so the heal shows.
const HURT_HEALTH: u32 = 10_000;
/// How long the scenario may run before it is called stuck (40 s).
const MAX_TICKS: u64 = 40 * arena_sim::TICKS_PER_SECOND;

/// What a cast should come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    /// It lands and reaches units around the point.
    Lands,
    /// The server refuses it for this reason.
    Refused(Rejection),
}

/// The point of each cast, in order: (spell, point, expected).
pub fn casts(layout: &Layout) -> [(&'static str, Position, Expect); 4] {
    let range = i32::from(SpellId::named("test_ground_blast").spell().range);
    [
        (
            "test_ground_blast",
            Position { x: 0, z: 1_000 },
            Expect::Lands,
        ),
        (
            "test_ground_mend",
            Position { x: 0, z: 9_000 },
            Expect::Lands,
        ),
        (
            "test_ground_blast",
            Position {
                x: 0,
                z: 8_000 - range - 1,
            },
            Expect::Refused(Rejection::OutOfRange),
        ),
        // Past the floor's east edge, within range of the caster moved
        // there first (see `run`).
        (
            "test_ground_blast",
            Position {
                x: layout.half_x + 1_000,
                z: 8_000,
            },
            Expect::Refused(Rejection::InvalidPoint),
        ),
    ]
}

/// One cast and what came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroundCast {
    pub spell: SpellId,
    pub point: Position,
    pub tick: u64,
    /// (unit, amount) of each hit or heal, in the order applied.
    pub reached: Vec<(usize, u32)>,
    pub refused: Option<Rejection>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroundReport {
    pub positions: Vec<Position>,
    pub casts: Vec<GroundCast>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<GroundReport, String> {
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
    let plan = casts(layout);
    let mut report = GroundReport {
        positions,
        casts: Vec::new(),
        log: Vec::new(),
    };
    // The cast being resolved: its index and whether it is under way.
    let mut pending: Option<usize> = None;
    while arena.tick() < MAX_TICKS && report.casts.len() < plan.len() {
        let tick = arena.tick();
        let index = report.casts.len();
        let (key, point, _) = plan[index];
        let spell = SpellId::named(key);
        let caster = &arena.fighters()[0];
        // Each cast waits for its spell's cooldown and the GCD: those are
        // judged before the point, so a refusal for the point needs them
        // clear too.
        let ready = pending.is_none()
            && caster.cooldowns[spell.index()] == 0
            && caster.gcd_remaining == 0
            && caster.active_cast.is_none();
        let commands: Vec<ArenaCommand> = ready
            .then_some(ArenaCommand::CastAt {
                actor: 0,
                spell,
                point,
            })
            .into_iter()
            .collect();
        if ready {
            pending = Some(index);
            report.casts.push(GroundCast {
                spell,
                point,
                tick,
                reached: Vec::new(),
                refused: None,
            });
        }
        let mut done = false;
        for event in arena.step(&commands) {
            let cast = report.casts.last_mut();
            match (event, cast) {
                (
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
                    },
                    Some(cast),
                ) if of == cast.spell => {
                    cast.reached.push((target, amount));
                    done = true;
                }
                (ArenaEvent::Rejected { actor: 0, reason }, Some(cast)) => {
                    cast.refused = Some(reason);
                    done = true;
                }
                (ArenaEvent::CastInterrupted { actor: 0, .. }, _) => {
                    return Err(format!("{key} was interrupted at tick {tick}"));
                }
                _ => {}
            }
            report.log.push((tick, event));
        }
        if done {
            pending = None;
            // Before the off-floor cast the caster walks (here: is moved)
            // to the floor's east side, so the point is within range.
            if report.casts.len() == plan.len() - 1 {
                let mut fighters = arena.fighters().to_vec();
                fighters[0].position = Position {
                    x: layout.half_x - 3_000,
                    z: 8_000,
                };
                arena = Arena::restore(layout.clone(), arena.tick(), fighters, None)
                    .ok_or("the moved caster is valid")?;
            }
        }
    }
    Ok(report)
}

/// Checks a report against the data, as the module says.
pub fn check(report: &GroundReport, layout: &Layout) -> Result<(), String> {
    let plan = casts(layout);
    if report.casts.len() != plan.len() {
        return Err(format!(
            "{} of {} ground casts were resolved",
            report.casts.len(),
            plan.len()
        ));
    }
    let distance = |a: Position, b: Position| {
        let (x, z) = (i64::from(a.x - b.x), i64::from(a.z - b.z));
        x * x + z * z
    };
    for (cast, &(key, point, expect)) in report.casts.iter().zip(&plan) {
        match expect {
            Expect::Refused(reason) => {
                if cast.refused != Some(reason) || !cast.reached.is_empty() {
                    return Err(format!(
                        "{key} at {point:?}: refused {:?} reaching {:?}, expected {reason:?}",
                        cast.refused, cast.reached
                    ));
                }
                continue;
            }
            Expect::Lands if cast.refused.is_some() => {
                return Err(format!("{key} was refused: {:?}", cast.refused));
            }
            Expect::Lands => {}
        }
        let rules = cast.spell.spell();
        let area = rules
            .area
            .as_ref()
            .ok_or_else(|| format!("{key} has no area"))?;
        let radius = i64::from(
            cast.spell
                .ground_radius()
                .ok_or_else(|| format!("{key} is not a ground spell"))?,
        );
        let units: Vec<usize> = cast.reached.iter().map(|&(unit, _)| unit).collect();
        if units.len() < 2 || units.len() > usize::from(area.max_targets) {
            return Err(format!(
                "{key} reached {units:?}, not 2 to {}",
                area.max_targets
            ));
        }
        for &unit in &units {
            let at = report.positions[unit];
            let ally = unit % 2 == 0;
            let right_side = match area.affects {
                Side::Enemies => !ally,
                Side::Allies => ally,
                Side::Both => true,
            };
            if !right_side || distance(point, at) > radius * radius {
                return Err(format!("{key} reached {unit} at {at:?} from {point:?}"));
            }
        }
        if units.windows(2).any(|pair| {
            distance(point, report.positions[pair[0]]) > distance(point, report.positions[pair[1]])
        }) {
            return Err(format!(
                "{key} reached {units:?}, not nearest the point first"
            ));
        }
        for &(unit, amount) in &cast.reached {
            let expected = match rules.effects.first() {
                Some(SpellEffect::Damage { amount, .. }) => *amount,
                Some(SpellEffect::Heal { amount, .. }) => {
                    let max = arena_sim::arena::max_health(if unit == 0 { CASTER } else { OTHERS });
                    (*amount).min(max - HURT_HEALTH)
                }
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
    fn the_ground_scenario_lands_at_its_points_and_is_refused_off_them() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        check(&report, &layout).unwrap();
        // With the fixture's sizes: the blast reaches all three enemies,
        // the one on the point first; the heal the caster and both allies.
        let reached: Vec<Vec<usize>> = report
            .casts
            .iter()
            .map(|cast| cast.reached.iter().map(|&(unit, _)| unit).collect())
            .collect();
        assert_eq!(reached, [vec![1, 3, 5], vec![0, 2, 4], vec![], vec![]]);
        // Deterministic: a second run is the same.
        assert_eq!(run(&layout).unwrap(), report);
        // The check refuses a unit outside the blast and a refusal that
        // reached someone.
        let mut broken = report.clone();
        let damage = broken.casts[0].reached[0].1;
        broken.casts[0].reached.push((2, damage));
        assert!(check(&broken, &layout).is_err());
        let mut broken = report;
        broken.casts[2].reached.push((1, 1));
        assert!(check(&broken, &layout).is_err());
    }
}
