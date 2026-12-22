//! A scripted rules scenario for slice 1.2 (ADR 0099): the melee test
//! fixture (`test_melee`) stands within melee reach of a test-class enemy
//! and its weapon swings on its own; the enemy then disarms it (`wrench`),
//! which stops the swings until the disarm ends, and silences it (`hush`),
//! which does not.
//!
//! It runs on the embedded data and the colosseum with no other input;
//! every expected number (swing time, damage, resource per swing, the
//! controls' durations) is read from the data, so retuning keeps the
//! scenario's checks true.

use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent, AuraRemoval, Position, Source};
use arena_sim::classes::{Class, Resource};
use arena_sim::map::Layout;
use arena_sim::spells::{Control, SpellId, class_kit};

/// The melee class, its enemy and the two controls the enemy casts.
pub const MELEE: Class = Class::TestMelee;
pub const ENEMY: Class = Class::Test;
pub const DISARM_SPELL: &str = "wrench";
pub const SILENCE_SPELL: &str = "hush";
/// The resource the fixture builds only by swinging.
pub const SWING_RESOURCE: Resource = Resource::Energy;

/// Swings before the disarm, and between the disarm's end and the silence.
const SWINGS_BEFORE: usize = 3;
/// How long the scenario may run before it is called stuck (40 s).
const MAX_TICKS: u64 = 40 * arena_sim::TICKS_PER_SECOND;

/// One swing: its tick, its damage and the swing resource after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swing {
    pub tick: u64,
    pub damage: u32,
    pub resource: u32,
}

/// A control on the melee fighter: when it landed and when it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Window {
    pub applied: u64,
    pub duration_ticks: u32,
    pub ended: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeleeReport {
    pub swings: Vec<Swing>,
    pub disarm: Option<Window>,
    pub silence: Option<Window>,
    /// Every event, tick-tagged, for printing.
    pub log: Vec<(u64, ArenaEvent)>,
}

/// Runs the scenario on `layout`: the melee fighter at a spawn of team 0's
/// room, its enemy half of melee reach toward the room's second spawn.
pub fn run(layout: &Layout) -> Result<MeleeReport, String> {
    let arena = Arena::seated(layout.clone(), &[MELEE, ENEMY]).ok_or("no melee 1v1")?;
    let spawns = layout.spawns(0);
    let [near, far, ..] = spawns[..] else {
        return Err("team 0's room needs two spawns".into());
    };
    let reach = i64::from(
        arena_sim::data::CombatData::embedded()
            .rules()
            .melee_reach_mm,
    );
    let (dx, dz) = (
        i64::from(far.x) - i64::from(near.x),
        i64::from(far.z) - i64::from(near.z),
    );
    let length = ((dx * dx + dz * dz) as u64).isqrt().max(1) as i64;
    let step = |d: i64| i32::try_from(d * reach / 2 / length).unwrap_or(0);
    let mut fighters = arena.fighters().to_vec();
    fighters[0].position = near;
    // Its auto attack is on at the enemy.
    fighters[0].engaged = Some(arena_sim::arena::Engaged {
        actor: 1,
        chosen: true,
    });
    fighters[1].position = Position {
        x: near.x + step(dx),
        z: near.z + step(dz),
    };
    let mut arena =
        Arena::restore(layout.clone(), 0, fighters, None).ok_or("the placed fighters are valid")?;
    let disarm = SpellId::named(DISARM_SPELL);
    let silence = SpellId::named(SILENCE_SPELL);

    let mut report = MeleeReport {
        swings: Vec::new(),
        disarm: None,
        silence: None,
        log: Vec::new(),
    };
    let done = |report: &MeleeReport| report.silence.is_some_and(|w| w.ended.is_some());
    while arena.tick() < MAX_TICKS && !done(&report) {
        let tick = arena.tick();
        // A few swings, the disarm; after it ends a few more, the silence.
        let swings_since = |since: u64| report.swings.iter().filter(|s| s.tick > since).count();
        let next = match (report.disarm, report.silence) {
            (None, _) if report.swings.len() >= SWINGS_BEFORE => Some(disarm),
            (
                Some(Window {
                    ended: Some(end), ..
                }),
                None,
            ) if swings_since(end) >= SWINGS_BEFORE => Some(silence),
            _ => None,
        };
        let enemy = &arena.fighters()[1];
        let commands: Vec<ArenaCommand> = next
            .filter(|spell| {
                enemy.cooldowns[spell.index()] == 0
                    && enemy.gcd_remaining == 0
                    && enemy.active_cast.is_none()
            })
            .map(|spell| ArenaCommand::Cast {
                actor: 1,
                spell,
                target: Some(0),
            })
            .into_iter()
            .collect();
        for event in arena.step(&commands) {
            match event {
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage,
                    source: Source::AutoAttack,
                    ..
                } => report.swings.push(Swing {
                    tick,
                    damage,
                    resource: 0,
                }),
                ArenaEvent::ControlApplied {
                    target: 0,
                    control,
                    duration_ticks,
                    ..
                } => {
                    let window = Some(Window {
                        applied: tick,
                        duration_ticks,
                        ended: None,
                    });
                    match control {
                        Control::Disarm => report.disarm = window,
                        Control::Silence => report.silence = window,
                        _ => {}
                    }
                }
                ArenaEvent::AuraRemoved {
                    target: 0,
                    spell,
                    reason: AuraRemoval::Expired,
                    ..
                } => {
                    let window = if spell == disarm {
                        report.disarm.as_mut()
                    } else if spell == silence {
                        report.silence.as_mut()
                    } else {
                        None
                    };
                    if let Some(window) = window {
                        window.ended = Some(tick);
                    }
                }
                _ => {}
            }
            report.log.push((tick, event));
        }
        if let Some(swing) = report.swings.last_mut().filter(|swing| swing.tick == tick) {
            swing.resource = arena.fighters()[0].resource(SWING_RESOURCE);
        }
    }
    Ok(report)
}

/// Checks a report against the data: swings one swing time apart for the
/// weapon's damage, the swing resource rising by its per-swing gain, none
/// while disarmed and the first the tick the disarm ends (the timer ran on
/// under it), and the cadence unbroken through the silence.
pub fn check(report: &MeleeReport) -> Result<(), String> {
    let kit = class_kit(MELEE);
    let attack = kit.auto_attack.ok_or("the melee class has a weapon")?;
    let resources = kit.resources.as_slice();
    let index = resources
        .iter()
        .position(|kit| kit.resource == SWING_RESOURCE)
        .ok_or("the melee class has the swing resource")?;
    let (gain, max) = (resources[index].on_swing, resources[index].max);
    if gain == 0 {
        return Err("the swing resource gains nothing per swing".into());
    }
    let swings = &report.swings;
    if swings.is_empty() || swings[0].tick != 0 {
        return Err(format!(
            "the first swing came at {:?}, not the first tick in reach",
            swings.first()
        ));
    }
    for (n, swing) in swings.iter().enumerate() {
        let resource = (gain * (n as u32 + 1)).min(max);
        if swing.damage != attack.damage || swing.resource != resource {
            return Err(format!(
                "swing {n} {swing:?}: the data gives {} damage and {resource} {SWING_RESOURCE:?}",
                attack.damage
            ));
        }
    }
    let disarm = report.disarm.ok_or("the disarm never landed")?;
    let disarm_end = disarm.ended.ok_or("the disarm never ended")?;
    let silence = report.silence.ok_or("the silence never landed")?;
    let silence_end = silence.ended.ok_or("the silence never ended")?;
    if disarm_end < disarm.applied + u64::from(disarm.duration_ticks) - 1 {
        return Err(format!("the disarm {disarm:?} ended early"));
    }
    // Swings in reach, unbroken except by the disarm: one swing time apart,
    // and the first after the disarm the tick after it ended.
    let mut swung_while_silenced = 0;
    for pair in swings.windows(2) {
        let (before, after) = (pair[0].tick, pair[1].tick);
        if before > disarm.applied && before < disarm_end {
            return Err(format!("a swing at {before} while disarmed: {disarm:?}"));
        }
        if before <= disarm.applied && after > disarm.applied {
            if after != disarm_end + 1 {
                return Err(format!(
                    "the first swing after the disarm {disarm:?} came at {after}"
                ));
            }
        } else if after - before != u64::from(attack.swing_ticks) {
            return Err(format!(
                "swings at {before} and {after}, not {} ticks apart",
                attack.swing_ticks
            ));
        }
        if after > silence.applied && after <= silence_end {
            swung_while_silenced += 1;
        }
    }
    let expected = u64::from(silence.duration_ticks) / u64::from(attack.swing_ticks);
    if swung_while_silenced < expected {
        return Err(format!(
            "{swung_while_silenced} swings while silenced {silence:?}, at least {expected} expected"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_melee_scenario_swings_stops_for_a_disarm_and_not_for_a_silence() {
        let layout = arena_map::colosseum().layout;
        let report = run(&layout).unwrap();
        check(&report).unwrap();
        // Deterministic: a second run is the same.
        assert_eq!(run(&layout).unwrap(), report);
        // The check refuses a swing while disarmed.
        let mut broken = report.clone();
        let disarm = broken.disarm.unwrap();
        let at = broken
            .swings
            .iter()
            .position(|swing| swing.tick > disarm.applied)
            .unwrap();
        let resource = broken.swings[at].resource;
        broken.swings.insert(
            at,
            Swing {
                tick: disarm.applied + 1,
                damage: broken.swings[0].damage,
                resource,
            },
        );
        assert!(check(&broken).is_err());
    }
}
