//! Area effects in matches (ADR 0100): each shape of the melee fixture's
//! area spells reaches the right units (edges, sight, angles, widths), caps
//! keep the nearest, filters and sides hold, area crowd control diminishes
//! per unit, chains never repeat, the lowest-health pick and "Friendly (not
//! self)" work, and the outcome never depends on command order. Amounts,
//! durations and sizes are read from the data, so retuning keeps them true.

use super::*;
use crate::area::{Shape, facing_direction};
use crate::data::CombatData;
use crate::map::fixture;

/// Facing that looks along +X, and along −X (ADR 0064 convention).
const EAST: u16 = 49_152;
const WEST: u16 = 16_384;

/// A `team_size` match whose first `casters` fighters play the melee
/// fixture (the area spells) and the rest the test class, auto attacks off
/// and everyone parked far from the middle of the floor.
fn arena(team_size: usize, casters: usize) -> Arena {
    let classes: Vec<Class> = (0..team_size * 2)
        .map(|actor| {
            if actor < casters {
                Class::TestMelee
            } else {
                Class::Test
            }
        })
        .collect();
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 3_000,
        };
    }
    arena
}

fn put(arena: &mut Arena, actor: usize, x: i32, z: i32) {
    arena.fighters[actor].position = Position { x, z };
}

/// `actor` casts `spell` at `target` now (ready, every aura cleared so
/// refreshes never hide a duration); this tick's events.
fn cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let spell = SpellId::named(spell);
    for fighter in &mut arena.fighters {
        fighter.auras.clear();
    }
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target: Some(target),
    }])
}

/// The targets of `spell`'s hits, in event order.
fn hit(events: &[ArenaEvent], spell: &str) -> Vec<usize> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                target,
                source: Source::Spell(of),
                ..
            } if of == spell => Some(target),
            _ => None,
        })
        .collect()
}

/// The targets of `spell`'s heals, in event order.
fn healed(events: &[ArenaEvent], spell: &str) -> Vec<usize> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                target,
                source: Source::Spell(of),
                ..
            } if of == spell => Some(target),
            _ => None,
        })
        .collect()
}

/// The units `spell`'s auras landed on, in event order.
fn aura_on(events: &[ArenaEvent], spell: &str) -> Vec<usize> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraApplied {
                target, spell: of, ..
            } if of == spell => Some(target),
            _ => None,
        })
        .collect()
}

/// Each control of this tick: (target, `Some(duration)` if it landed,
/// `None` if diminishing returns resisted it), in event order.
fn controls(events: &[ArenaEvent]) -> Vec<(usize, Option<u32>)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::ControlApplied {
                target,
                duration_ticks,
                ..
            } => Some((target, Some(duration_ticks))),
            ArenaEvent::ControlResisted { target, .. } => Some((target, None)),
            _ => None,
        })
        .collect()
}

fn rejected(events: &[ArenaEvent]) -> Vec<Rejection> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Rejected { reason, .. } => Some(reason),
            _ => None,
        })
        .collect()
}

/// The radius (or length) of `spell`'s area, from the data.
fn reach(spell: &str) -> i32 {
    let area = SpellId::named(spell).spell().area.clone().unwrap();
    let mm = match area.shape {
        Shape::Circle { radius, .. } | Shape::Cone { radius, .. } => radius,
        Shape::Line { length, .. } => length,
        Shape::Chain { jump_radius } => jump_radius,
    };
    i32::try_from(mm).unwrap()
}

/// The full duration of `spell`'s first crowd control, in ticks.
fn control_ticks(spell: &str) -> u32 {
    SpellId::named(spell)
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::CrowdControl { duration_ticks, .. } => Some(duration_ticks),
            _ => None,
        })
        .unwrap()
}

#[test]
fn around_the_caster_reaches_its_edge_and_not_past_it_or_behind_a_pillar() {
    let mut arena = arena(3, 1);
    let r = reach("test_nova");
    // The caster stands beside the fixture's pillar at (21, 15) m, 9 m wide.
    put(&mut arena, 0, 15_000, 15_000);
    put(&mut arena, 1, 15_000, 15_000 - r); // exactly on the radius
    put(&mut arena, 3, 15_000 - r - 1, 15_000); // a millimetre past it
    put(&mut arena, 5, 15_000 + r - 500, 15_000); // within reach, behind the pillar
    put(&mut arena, 2, 15_000, 14_000); // allies are not enemies
    let events = cast(&mut arena, 0, "test_nova", 0);
    assert_eq!(rejected(&events), []);
    let full = control_ticks("test_nova");
    assert_eq!(controls(&events), [(1, Some(full))]);
    // The pillar is what hid actor 5: in the open it is stunned.
    put(&mut arena, 5, 15_000 - 500, 15_000 - r + 1_000);
    let events = cast(&mut arena, 0, "test_nova", 0);
    let rules = CombatData::embedded().rules();
    let second = crate::formulas::cc_duration_ticks(rules, full, 1);
    assert_eq!(controls(&events), [(5, Some(full)), (1, Some(second))]);
}

#[test]
fn area_crowd_control_diminishes_per_unit() {
    let mut arena = arena(3, 1);
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 1, 2_000, 0);
    put(&mut arena, 3, 0, 3_000);
    let rules = CombatData::embedded().rules();
    let full = control_ticks("test_nova");
    let step = |prior| {
        let ticks = crate::formulas::cc_duration_ticks(rules, full, prior);
        (ticks > 0).then_some(ticks)
    };
    // Two novas hit both: each unit counts its own applications.
    let first = cast(&mut arena, 0, "test_nova", 0);
    assert_eq!(controls(&first), [(1, step(0)), (3, step(0))]);
    // Actor 5 joins for the next: its first, the others' second.
    put(&mut arena, 5, -1_000, 0);
    let second = cast(&mut arena, 0, "test_nova", 0);
    assert_eq!(
        controls(&second),
        [(5, step(0)), (1, step(1)), (3, step(1))]
    );
    let stun = crate::diminishing::DrKind::Stun;
    assert_eq!(arena.fighters[5].diminishing.entry(stun).applications, 1);
    assert_eq!(arena.fighters[1].diminishing.entry(stun).applications, 2);
    let third = cast(&mut arena, 0, "test_nova", 0);
    assert_eq!(controls(&third), [(5, step(1)), (1, step(2)), (3, step(2))]);
}

#[test]
fn around_the_target_hits_the_target_first_then_the_nearest_living_enemies() {
    let mut arena = arena(3, 1);
    let r = reach("test_burst");
    put(&mut arena, 0, -15_000, 0);
    put(&mut arena, 1, 0, 0); // the target
    put(&mut arena, 3, r, 0); // on the edge around the target
    put(&mut arena, 5, 1_000, 0); // nearer, but fallen
    put(&mut arena, 2, 500, 0); // an ally beside the target
    arena.fighters[5].health = 0;
    let events = cast(&mut arena, 0, "test_burst", 1);
    assert_eq!(hit(&events, "test_burst"), [1, 3]);
    let damage = SpellId::named("test_burst").spell().damage();
    assert!(events.iter().all(|event| match *event {
        ArenaEvent::Hit { damage: dealt, .. } => dealt == damage,
        _ => true,
    }));
    assert_eq!(arena.fighters[1].health, max_health(Class::Test) - damage);
    assert_eq!(arena.fighters[2].health, max_health(Class::Test));
    // One millimetre past the edge is out.
    put(&mut arena, 3, r + 1, 0);
    let events = cast(&mut arena, 0, "test_burst", 1);
    assert_eq!(hit(&events, "test_burst"), [1]);
}

/// A `Conditional` on `IsCastTarget` (ADR 0115, amended for the
/// Nightblade's Twilight Reel): the unit the cast names takes its `then`
/// branch, every other unit the area picks its `else`.
#[test]
fn the_cast_target_takes_its_own_branch_of_an_area() {
    let (main, other) = match &SpellId::named("test_reel").spell().effects[0] {
        crate::spells::SpellEffect::Conditional {
            effects, otherwise, ..
        } => {
            let amount = |branch: &[crate::spells::SpellEffect]| match branch[0] {
                crate::spells::SpellEffect::Damage { amount, .. } => amount,
                _ => panic!("a blow"),
            };
            (amount(effects), amount(otherwise))
        }
        _ => panic!("Test Reel's branch"),
    };
    assert_ne!(main, other);
    let mut arena = arena(3, 1);
    let r = reach("test_reel");
    put(&mut arena, 0, -1_000, 0);
    put(&mut arena, 1, 0, 0); // the target
    put(&mut arena, 3, r / 2, 0);
    put(&mut arena, 5, 0, r / 2);
    let blows = |events: &[ArenaEvent]| -> Vec<(usize, u32)> {
        events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::Hit {
                    target,
                    damage,
                    source: Source::Spell(of),
                    ..
                } if of == SpellId::named("test_reel") => Some((target, damage)),
                _ => None,
            })
            .collect()
    };
    let events = cast(&mut arena, 0, "test_reel", 1);
    assert_eq!(blows(&events), [(1, main), (3, other), (5, other)]);
    // Cast at another enemy, that one takes the main branch.
    let events = cast(&mut arena, 0, "test_reel", 3);
    let landed = blows(&events);
    assert_eq!(landed[0], (3, main));
    assert!(
        landed[1..]
            .iter()
            .all(|&(unit, dealt)| unit != 3 && dealt == other)
    );
}

#[test]
fn a_cone_follows_the_facing_or_the_target_and_its_angle() {
    let mut arena = arena(3, 1);
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 1, 9_000, 0); // ahead when facing east
    put(&mut arena, 3, 5_000, 5_200); // 46°: outside the 90° cone's 45°
    put(&mut arena, 5, -3_000, 0); // behind
    arena.fighters[0].facing = EAST;
    assert_eq!(facing_direction(EAST), (crate::area::UNIT, 0));
    let events = cast(&mut arena, 0, "test_cone", 0);
    assert_eq!(hit(&events, "test_cone"), [1]);
    // Turned west, only the one behind before.
    arena.fighters[0].facing = WEST;
    let events = cast(&mut arena, 0, "test_cone", 0);
    assert_eq!(hit(&events, "test_cone"), [5]);
    // Aimed at actor 3, the 120° sweep reaches it and actor 1 (46° off its
    // line), nearest first, whatever the facing; never actor 5.
    let events = cast(&mut arena, 0, "test_sweep", 3);
    assert_eq!(aura_on(&events, "test_sweep"), [3, 1]);
}

#[test]
fn a_line_reaches_its_length_and_width_and_a_cap_of_one_hits_the_first() {
    let mut arena = arena(3, 1);
    let length = reach("test_line");
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 1, 10_000, 0); // the target
    put(&mut arena, 3, length, 2_000); // the far corner: half of 4 m wide
    put(&mut arena, 5, 5_000, 2_001); // just outside the width
    let events = cast(&mut arena, 0, "test_line", 1);
    assert_eq!(hit(&events, "test_line"), [1, 3]);
    put(&mut arena, 3, length + 1, 0);
    let events = cast(&mut arena, 0, "test_line", 1);
    assert_eq!(hit(&events, "test_line"), [1]);
    // The lance (along the facing, a cap of one) hits only the nearest.
    arena.fighters[0].facing = EAST;
    put(&mut arena, 3, 6_000, 900);
    let events = cast(&mut arena, 0, "test_lance", 0);
    assert_eq!(hit(&events, "test_lance"), [3]);
}

#[test]
fn a_chain_jumps_enemy_to_enemy_without_repeats_and_stops_at_its_cap() {
    let mut arena = arena(3, 1);
    let jump = reach("test_chain");
    put(&mut arena, 0, -10_000, 0);
    put(&mut arena, 1, 0, 0); // the target
    put(&mut arena, 2, 1_000, 0); // an ally nearer: never a link
    put(&mut arena, 3, jump - 1_000, 0);
    put(&mut arena, 5, 2 * jump - 2_000, 0);
    let events = cast(&mut arena, 0, "test_chain", 1);
    assert_eq!(hit(&events, "test_chain"), [1, 3, 5]);
    // With the last link out of reach the chain stops at 3, and never
    // jumps back to 1.
    put(&mut arena, 5, 3 * jump, 0);
    let events = cast(&mut arena, 0, "test_chain", 1);
    assert_eq!(hit(&events, "test_chain"), [1, 3]);
    let cap = SpellId::named("test_chain")
        .spell()
        .area
        .as_ref()
        .unwrap()
        .max_targets;
    assert_eq!(cap, 3);
}

#[test]
fn a_filter_keeps_only_enemies_with_the_casters_own_aura() {
    let mut arena = arena(3, 3);
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 2, 0, 1_000);
    put(&mut arena, 1, 2_000, 0);
    put(&mut arena, 3, 3_000, 0);
    put(&mut arena, 5, 4_000, 0);
    // Actor 0 brands 1, its ally 2 brands 3; 5 carries no brand.
    let brand = SpellId::named("test_brand");
    for (caster, target) in [(0, 1), (2, 3)] {
        arena.fighters[caster].gcd_remaining = 0;
        arena.step(&[ArenaCommand::Cast {
            actor: caster,
            spell: brand,
            target: Some(target),
        }]);
    }
    let reap = SpellId::named("test_reap");
    arena.fighters[0].gcd_remaining = 0;
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: reap,
        target: Some(0),
    }]);
    assert_eq!(hit(&events, "test_reap"), [1]);
}

#[test]
fn an_area_heal_reaches_allies_and_the_caster_nearest_first() {
    let mut arena = arena(3, 1);
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 2, 3_000, 0);
    put(&mut arena, 4, 0, -2_000);
    put(&mut arena, 1, 1_000, 0); // an enemy beside the caster
    for fighter in &mut arena.fighters {
        fighter.health = 10_000;
    }
    let events = cast(&mut arena, 0, "test_mend_ring", 0);
    assert_eq!(healed(&events, "test_mend_ring"), [0, 4, 2]);
    let heal = SpellId::named("test_mend_ring").spell().heal();
    assert_eq!(arena.fighters[2].health, 10_000 + heal);
    assert_eq!(arena.fighters[1].health, 10_000);
}

#[test]
fn the_lowest_health_ally_in_reach_is_healed() {
    let mut arena = arena(3, 1);
    let r = reach("test_tithe");
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 2, 5_000, 0);
    put(&mut arena, 4, r + 1, 0); // the most hurt, but out of reach
    put(&mut arena, 1, 1_000, 0); // a hurt enemy is never picked
    let pool = max_health(Class::Test);
    arena.fighters[0].health = arena.fighters[0].max_health() * 6 / 10;
    arena.fighters[2].health = pool / 2;
    arena.fighters[4].health = pool / 10;
    arena.fighters[1].health = pool / 20;
    let events = cast(&mut arena, 0, "test_tithe", 0);
    assert_eq!(healed(&events, "test_tithe"), [2]);
    // Equal fractions go to the nearer ally; the caster counts too.
    put(&mut arena, 4, 2_000, 0);
    arena.fighters[4].health = pool / 2;
    let events = cast(&mut arena, 0, "test_tithe", 0);
    assert_eq!(healed(&events, "test_tithe"), [4]);
    arena.fighters[0].health = arena.fighters[0].max_health() / 10;
    let events = cast(&mut arena, 0, "test_tithe", 0);
    assert_eq!(healed(&events, "test_tithe"), [0]);
}

#[test]
fn friendly_not_self_heals_an_ally_and_refuses_the_caster_and_enemies() {
    let mut duel = arena(1, 1);
    // A 1v1 caster has no ally: itself and the enemy are both refused.
    put(&mut duel, 0, 0, 0);
    put(&mut duel, 1, 3_000, 0);
    duel.fighters[0].health = 10_000;
    for target in [0, 1] {
        let events = cast(&mut duel, 0, "test_succor", target);
        assert_eq!(rejected(&events), [Rejection::InvalidTarget]);
    }
    assert_eq!(duel.fighters[0].health, 10_000);
    let mut team = arena(3, 1);
    put(&mut team, 0, 0, 0);
    put(&mut team, 2, 3_000, 0);
    team.fighters[2].health = 10_000;
    team.fighters[0].health = 10_000;
    let events = cast(&mut team, 0, "test_succor", 2);
    assert_eq!(rejected(&events), []);
    assert_eq!(healed(&events, "test_succor"), [2]);
    assert_eq!(team.fighters[0].health, 10_000);
}

#[test]
fn simultaneous_area_casts_are_order_independent_and_replay_the_same() {
    let setup = || {
        let mut arena = arena(3, 2);
        put(&mut arena, 0, 0, 0);
        put(&mut arena, 1, 4_000, 0);
        put(&mut arena, 2, 1_000, 1_000);
        put(&mut arena, 3, 5_000, 1_000);
        put(&mut arena, 4, -1_000, 0);
        put(&mut arena, 5, 3_000, -2_000);
        arena.fighters[0].facing = EAST;
        arena.fighters[1].facing = WEST;
        arena
    };
    let spells = [
        (0, "test_burst", 1),
        (1, "test_chain", 0),
        (0, "test_nova", 0),
        (1, "test_mend_ring", 1),
        (0, "test_cone", 0),
        (1, "test_cone", 1),
    ];
    let run = |reverse: bool| {
        let mut arena = setup();
        let mut log = Vec::new();
        for pair in spells.chunks(2) {
            let mut commands: Vec<ArenaCommand> = pair
                .iter()
                .map(|&(actor, spell, target)| ArenaCommand::Cast {
                    actor,
                    spell: SpellId::named(spell),
                    target: Some(target),
                })
                .collect();
            if reverse {
                commands.reverse();
            }
            log.extend(arena.step(&commands));
            // Wait out stuns and the global cooldown.
            for _ in 0..120 {
                log.extend(arena.step(&[]));
            }
        }
        (log, arena.state_hash(), arena)
    };
    let (log, hash, first) = run(false);
    let (reversed_log, reversed_hash, second) = run(true);
    assert_eq!(log, reversed_log);
    assert_eq!(hash, reversed_hash);
    assert_eq!(first, second);
    // And the casts did reach several units each.
    assert!(hit(&log, "test_burst").len() > 1, "{log:?}");
    assert!(hit(&log, "test_chain").len() > 1, "{log:?}");
}
