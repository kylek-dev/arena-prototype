//! A scripted rules scenario for slice 1.3c (ADR 0102): in a 3v3 the melee
//! test fixture (`test_melee`, which carries the zone test spells) casts a
//! telegraphed flare at a point among three test-class enemies, one of
//! whom steps out of it while the marker is down, then a heal zone at a
//! point among its hurt team.
//!
//! It runs on the embedded data and the colosseum with no other input. The
//! check reads the delay, radius, cap, interval, duration and amounts from
//! the data and the positions from the report, so retuning keeps it true:
//! the flare acts exactly its delay after the cast, once, on the enemies
//! inside its circle when it acts (not when it was cast), for the data's
//! damage; the zone heals the allies inside it on each interval of its
//! duration, as a periodic source, and is gone when it ends.

use arena_sim::area::Side;
use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, Position, Source};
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
    (-2_000, 1_000), // 5: an enemy, who steps out of the flare
];
/// Where enemy 5 steps to while the flare's marker is down.
const STEPPED_OUT: Position = Position {
    x: -9_000,
    z: 1_000,
};
/// The flare's and the zone's points.
pub const FLARE_AT: Position = Position { x: 0, z: 1_000 };
pub const FONT_AT: Position = Position { x: 0, z: 9_000 };
/// The caster's team starts hurt, so the heals show.
const HURT_HEALTH: u32 = 10_000;
/// How long the scenario may run before it is called stuck (30 s).
const MAX_TICKS: u64 = 30 * arena_sim::TICKS_PER_SECOND;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneReport {
    /// Where everyone stood when the flare acted.
    pub positions: Vec<Position>,
    pub flare_cast: u64,
    /// Ticks of each `AreaResolved` for the flare.
    pub resolved: Vec<u64>,
    /// (tick, unit, damage) of each flare hit.
    pub flare_hits: Vec<(u64, usize, u32)>,
    pub font_cast: u64,
    /// (tick, unit, amount) of each zone heal.
    pub font_heals: Vec<(u64, usize, u32)>,
    /// The caster's areas once the zone should have ended.
    pub areas_after: usize,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

fn ticks(spell: SpellId) -> (u32, u32, u32) {
    let area = spell
        .spell()
        .area
        .clone()
        .unwrap_or_else(|| panic!("{} has an area", spell.key()));
    let zone = area.zone.as_ref();
    (
        area.delay_ticks,
        zone.map_or(0, |zone| zone.duration_ticks),
        zone.map_or(0, |zone| zone.interval_ticks),
    )
}

/// Runs the scenario on `layout` (the middle of the floor must be open).
pub fn run(layout: &Layout) -> Result<ZoneReport, String> {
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
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    let flare = SpellId::named("test_ground_flare");
    let font = SpellId::named("test_ground_font");
    let (delay, ..) = ticks(flare);
    let (_, duration, _) = ticks(font);
    let mut report = ZoneReport {
        positions: Vec::new(),
        flare_cast: 0,
        resolved: Vec::new(),
        flare_hits: Vec::new(),
        font_cast: 0,
        font_heals: Vec::new(),
        areas_after: 0,
        log: Vec::new(),
    };
    let mut font_cast: Option<u64> = None;
    while arena.tick() < MAX_TICKS {
        let tick = arena.tick();
        let caster = &arena.fighters()[0];
        let free = caster.gcd_remaining == 0 && caster.active_cast.is_none();
        let command = if tick == 0 {
            Some((flare, FLARE_AT))
        } else if font_cast.is_none() && !report.resolved.is_empty() && free {
            font_cast = Some(tick);
            report.font_cast = tick;
            Some((font, FONT_AT))
        } else {
            None
        };
        let commands: Vec<ArenaCommand> = command
            .map(|(spell, point)| ArenaCommand::CastAt {
                actor: 0,
                spell,
                point,
            })
            .into_iter()
            .collect();
        for event in arena.step(&commands) {
            match event {
                ArenaEvent::AreaResolved { actor: 0, spell } if spell == flare => {
                    report.resolved.push(tick);
                    report.positions = arena.fighters().iter().map(|f| f.position).collect();
                }
                ArenaEvent::Hit {
                    actor: 0,
                    target,
                    damage,
                    source: Source::Spell(of),
                    ..
                } if of == flare => report.flare_hits.push((tick, target, damage)),
                ArenaEvent::Healed {
                    actor: 0,
                    target,
                    amount,
                    source: Source::Periodic(of),
                    ..
                } if of == font => report.font_heals.push((tick, target, amount)),
                ArenaEvent::Rejected { actor: 0, reason } => {
                    return Err(format!("a cast at tick {tick} was refused: {reason:?}"));
                }
                _ => {}
            }
            report.log.push((tick, event));
        }
        // While the marker is down, enemy 5 steps out of it.
        if tick == u64::from(delay / 2) {
            let mut fighters = arena.fighters().to_vec();
            fighters[5].position = STEPPED_OUT;
            arena = Arena::restore(layout.clone(), arena.tick(), fighters, None)
                .ok_or("the moved enemy is valid")?;
        }
        if font_cast.is_some_and(|cast| tick == cast + u64::from(duration)) {
            report.areas_after = arena.fighters()[0].areas.len();
            return Ok(report);
        }
    }
    Err(format!("the scenario ran past {MAX_TICKS} ticks"))
}

/// Checks a report against the data, as the module says.
pub fn check(report: &ZoneReport) -> Result<(), String> {
    let flare = SpellId::named("test_ground_flare");
    let font = SpellId::named("test_ground_font");
    let distance = |a: Position, b: Position| {
        let (x, z) = (i64::from(a.x - b.x), i64::from(a.z - b.z));
        x * x + z * z
    };
    let inside = |spell: SpellId, point: Position, side: Side| -> Result<Vec<usize>, String> {
        let area = spell.spell().area.clone().ok_or("no area")?;
        let radius = i64::from(spell.ground_radius().ok_or("not a ground spell")?);
        let mut units: Vec<usize> = (0..report.positions.len())
            .filter(|&unit| {
                let ally = unit % 2 == 0;
                let right_side = match side {
                    Side::Enemies => !ally,
                    Side::Allies => ally,
                    Side::Both => true,
                };
                right_side && distance(point, report.positions[unit]) <= radius * radius
            })
            .collect();
        units.sort_by_key(|&unit| distance(point, report.positions[unit]));
        units.truncate(usize::from(area.max_targets));
        Ok(units)
    };
    // The flare: once, its delay after the cast, on who is inside then.
    let (delay, ..) = ticks(flare);
    let acts = report.flare_cast + u64::from(delay);
    if report.resolved != [acts] {
        return Err(format!(
            "the flare resolved at {:?}, cast at {} with a {delay}-tick delay",
            report.resolved, report.flare_cast
        ));
    }
    let damage = match flare.spell().effects.first() {
        Some(SpellEffect::Damage { amount, .. }) => *amount,
        other => return Err(format!("the flare leads with {other:?}")),
    };
    let expected: Vec<(u64, usize, u32)> = inside(flare, FLARE_AT, Side::Enemies)?
        .into_iter()
        .map(|unit| (acts, unit, damage))
        .collect();
    if report.flare_hits != expected {
        return Err(format!(
            "the flare hit {:?}, expected {expected:?}",
            report.flare_hits
        ));
    }
    if report.positions.get(5) != Some(&STEPPED_OUT)
        || report.flare_hits.iter().any(|&(_, unit, _)| unit == 5)
    {
        return Err("the enemy who stepped out was hit or did not step out".into());
    }
    // The zone: each interval, the allies inside, until it ends.
    let (_, duration, interval) = ticks(font);
    let heal = font
        .spell()
        .zone_rules()
        .flat_map(|rule| &rule.effects)
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .ok_or("the font does not heal")?;
    let allies = inside(font, FONT_AT, Side::Allies)?;
    let mut expected = Vec::new();
    let mut healed = [0u32; 6];
    for pulse in 1..=duration / interval {
        for &unit in &allies {
            let max = arena_sim::arena::max_health(if unit == 0 { CASTER } else { OTHERS });
            let health = HURT_HEALTH + healed[unit];
            let amount = heal.min(max - health);
            healed[unit] += amount;
            expected.push((report.font_cast + u64::from(pulse * interval), unit, amount));
        }
    }
    if allies.len() < 2 || report.font_heals != expected {
        return Err(format!(
            "the font healed {:?}, expected {expected:?}",
            report.font_heals
        ));
    }
    if report.areas_after != 0 {
        return Err(format!(
            "the caster still holds {} areas after the zone ended",
            report.areas_after
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zone_scenario_acts_on_time_on_who_is_there() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        check(&report).unwrap();
        // With the fixture's sizes: the flare hits the two enemies left in
        // it, nearest first; the font heals all three allies three times.
        let hit: Vec<usize> = report.flare_hits.iter().map(|&(_, unit, _)| unit).collect();
        assert_eq!(hit, [1, 3]);
        assert_eq!(report.font_heals.len(), 9);
        // Deterministic: a second run is the same.
        assert_eq!(run(&layout).unwrap(), report);
        // The check refuses a hit on the enemy who stepped out, and a late
        // resolve.
        let mut broken = report.clone();
        broken.flare_hits.push((report.resolved[0], 5, 1));
        assert!(check(&broken).is_err());
        let mut broken = report;
        broken.resolved[0] += 1;
        assert!(check(&broken).is_err());
    }
}
