//! Every move that is not a walk (ADR 0106) against a wall (ADR 0232):
//! across one that stands, into one, and to where one is about to. Each is
//! watched tick by tick: nobody is ever off the map's open floor, or in a
//! wall that stands.

use super::*;

const WALL: (i32, i32) = (0, 2_000);

/// How far from the wall's middle line a body clear of it stands.
fn face() -> i32 {
    rule().thickness as i32 / 2 + BODY_RADIUS
}

fn at(arena: &Arena, actor: usize) -> Position {
    arena.fighters[actor].position
}

/// Steps with `commands`, then sees that every living unit stands on open
/// floor clear of the walls that stand on the coming tick.
fn step(arena: &mut Arena, commands: &[ArenaCommand]) -> Vec<ArenaEvent> {
    let events = arena.step(commands);
    for (actor, fighter) in arena.fighters.iter().enumerate() {
        assert!(
            fighter.health == 0 || arena.layout.walkable(fighter.position),
            "tick {}: {actor} at {:?}",
            arena.tick,
            fighter.position
        );
    }
    events
}

fn watch(arena: &mut Arena, ticks: u32) {
    for _ in 0..ticks {
        step(arena, &[]);
    }
}

/// `actor` casts, its timers cleared, turned to its target or `point`.
fn act(arena: &mut Arena, actor: usize, named: &str, on: On) -> Vec<ArenaEvent> {
    let spell = SpellId::named(named);
    clear(arena, actor, spell);
    let command = match on {
        On::Unit(target) => {
            if target != actor {
                turn_to(arena, actor, target);
            }
            ArenaCommand::Cast {
                actor,
                spell,
                target: Some(target),
            }
        }
        On::Point(x, z) => ArenaCommand::CastAt {
            actor,
            spell,
            point: p(x, z),
        },
    };
    step(arena, &[command])
}

#[derive(Clone, Copy)]
enum On {
    Unit(usize),
    Point(i32, i32),
}

fn went(arena: &mut Arena, actor: usize, named: &str, on: On) {
    let events = act(arena, actor, named, on);
    assert_eq!(rejection(&events), None, "{named}: {events:?}");
}

/// The matches in which the first fighter's wall turns solid 0, 1, 2 …
/// ticks from now: `spots` taken up only now, so the wall has moved nobody
/// yet. Counts to past the whole rise.
fn rising(team_size: usize, spots: &[(i32, i32)]) -> impl Iterator<Item = Arena> + '_ {
    (0..=rule().rise_ticks).map(move |waited| {
        let far: Vec<(i32, i32)> = (0..team_size as i32 * 2)
            .map(|i| (if i == 0 { 0 } else { 30_000 + i * 2_000 }, 10_000))
            .collect();
        let mut arena = fixture_match(team_size, &far);
        let events = raise(&mut arena, 0, WALL);
        assert_eq!(rejection(&events), None, "{events:?}");
        idle(&mut arena, waited);
        stand_at(&mut arena, spots);
        arena
    })
}

fn stand_at(arena: &mut Arena, spots: &[(i32, i32)]) {
    for (fighter, &(x, z)) in arena.fighters.iter_mut().zip(spots) {
        fighter.position = p(x, z);
        fighter.facing = NORTH;
    }
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
}

/// A match with the first fighter's wall standing and everyone at `spots`.
fn standing(team_size: usize, spots: &[(i32, i32)]) -> Arena {
    let arena = rising(team_size, spots).last().unwrap();
    assert_eq!(arena.layout.risen.len(), 1);
    arena
}

/// Steps until the wall has stood for a while.
fn let_it_rise(arena: &mut Arena) {
    watch(arena, rule().rise_ticks + 25);
    assert_eq!(arena.layout.risen.len(), 1);
}

#[test]
fn a_teleport_to_a_point_goes_neither_into_a_wall_nor_past_it() {
    let mut arena = standing(1, &[(0, 10_000), (0, -20_000)]);
    for (point, why) in [
        ((0, 2_000), Rejection::InvalidPoint),
        ((1_000, 2_000 + face() - 50), Rejection::InvalidPoint),
        ((0, -3_000), Rejection::LineOfSight),
    ] {
        let events = act(&mut arena, 0, "test_blink", On::Point(point.0, point.1));
        assert_eq!(rejection(&events), Some(why), "{point:?}");
    }
    // Right at its face, and past its end, as anywhere.
    for point in [(0, 2_000 + face() + 50), (8_000, 2_000)] {
        went(&mut arena, 0, "test_blink", On::Point(point.0, point.1));
        assert_eq!(at(&arena, 0), p(point.0, point.1));
    }
}

#[test]
fn whoever_teleports_to_where_one_rises_is_out_before_it_stands() {
    for (x, z) in [(0, 2_000), (0, 2_700), (-3_900, 1_800), (4_300, 2_000)] {
        for mut arena in rising(1, &[(0, 10_000), (0, -20_000)]) {
            if !arena.layout.risen.is_empty() {
                continue;
            }
            went(&mut arena, 0, "test_blink", On::Point(x, z));
            let_it_rise(&mut arena);
            assert!(crate::forced::distance(at(&arena, 0), p(x, z)) < 1_500);
        }
    }
}

#[test]
fn a_teleport_forward_stops_at_its_face() {
    // With no Tear, Test Step goes 10 m the way its caster faces.
    let mut arena = standing(1, &[(0, 8_000), (0, -20_000)]);
    went(&mut arena, 0, "test_step", On::Unit(0));
    let z = at(&arena, 0).z - WALL.1;
    assert!((face()..face() + 250).contains(&z), "{z}");

    // While it only rises it stops nobody, landing on its line included.
    for from in [8_000, 12_000] {
        for mut arena in rising(1, &[(0, from), (0, -20_000)]) {
            let solid = !arena.layout.risen.is_empty();
            went(&mut arena, 0, "test_step", On::Unit(0));
            // From 8 m it is past the line, from 12 m on it.
            if solid || from == 8_000 {
                assert_eq!(at(&arena, 0).z < WALL.1, !solid);
            }
            let_it_rise(&mut arena);
        }
    }
}

#[test]
fn a_teleport_behind_a_unit_lands_on_that_units_side_of_it() {
    // The enemy stands with its back against the wall.
    for gap in [5, 300, 900] {
        let spots = [(0, 10_000), (0, WALL.1 + face() + gap)];
        let mut arena = standing(1, &spots);
        arena.fighters[1].facing = SOUTH;
        went(&mut arena, 0, "test_shadestep", On::Unit(1));
        let landed = at(&arena, 0);
        assert!(landed.z >= WALL.1 + face(), "{landed:?}");
        let apart = crate::forced::distance(landed, at(&arena, 1));
        assert!(
            (2 * BODY_RADIUS as u32 - 10..=1_510).contains(&apart),
            "{apart}"
        );
    }
    // Hidden by the wall, it is no target at all.
    let mut arena = standing(1, &[(0, 10_000), (0, -3_000)]);
    let events = act(&mut arena, 0, "test_shadestep", On::Unit(1));
    assert_eq!(rejection(&events), Some(Rejection::LineOfSight));
    // Behind a unit beside the rising line is on the line.
    for mut arena in rising(1, &[(0, 10_000), (0, WALL.1 + 1_500)]) {
        arena.fighters[1].facing = SOUTH;
        went(&mut arena, 0, "test_shadestep", On::Unit(1));
        let_it_rise(&mut arena);
    }
}

#[test]
fn a_unit_teleported_before_its_enemy_stays_on_that_enemys_side() {
    // 3 m ahead of the caster is past the wall, or in it.
    for from in [3_500, 4_500, 5_000] {
        let mut arena = standing(1, &[(0, from), (2_000, 12_000)]);
        let spell = SpellId::named("test_misplace");
        clear(&mut arena, 0, spell);
        // Facing the wall, the target behind it to one side: turned only as
        // far as the cast asks.
        arena.fighters[0].facing = NORTH;
        let events = step(
            &mut arena,
            &[ArenaCommand::Cast {
                actor: 0,
                spell,
                target: Some(1),
            }],
        );
        if spell.spell().must_face {
            assert!(rejection(&events).is_some());
            continue;
        }
        assert_eq!(rejection(&events), None, "{events:?}");
        let landed = at(&arena, 1);
        assert!(landed.z >= WALL.1 + face(), "{landed:?}");
    }
    for mut arena in rising(1, &[(5_200, 3_500), (5_200, 2_000)]) {
        // The landing lies on the line from its own east end.
        arena.fighters[0].facing = 0x2000;
        went(&mut arena, 0, "test_misplace", On::Unit(1));
        let_it_rise(&mut arena);
    }
}

/// A Tear is opened at `tear`, then the wall is raised over it or beside
/// it.
fn with_tear(tear: (i32, i32), waited: u32, spots: &[(i32, i32)]) -> Arena {
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -20_000)]);
    let events = act(&mut arena, 0, "test_score", On::Point(tear.0, tear.1));
    assert_eq!(rejection(&events), None, "{events:?}");
    let events = raise(&mut arena, 0, WALL);
    assert_eq!(rejection(&events), None, "{events:?}");
    idle(&mut arena, waited);
    stand_at(&mut arena, spots);
    arena
}

#[test]
fn a_teleport_to_an_anchor_under_it_ends_beside_it() {
    for tear in [
        (0, 2_000),
        (0, 2_500),
        (-2_000, 1_500),
        (3_950, 2_000),
        (4_400, 2_200),
    ] {
        for waited in 0..=rule().rise_ticks + 5 {
            // Its caster steps to it …
            let mut arena = with_tear(tear, waited, &[(0, 10_000), (0, -20_000)]);
            went(&mut arena, 0, "test_step", On::Unit(0));
            let_it_rise(&mut arena);
            let apart = crate::forced::distance(at(&arena, 0), p(tear.0, tear.1));
            assert!(apart < 1_500, "{apart}");
            // … or an enemy is put there.
            let mut arena = with_tear(tear, waited, &[(0, 10_000), (9_000, 6_000)]);
            went(&mut arena, 0, "test_rift", On::Unit(1));
            let_it_rise(&mut arena);
            let apart = crate::forced::distance(at(&arena, 1), p(tear.0, tear.1));
            assert!(apart < 1_500, "{apart}");
        }
    }
    // An anchor on its far side is reached, as one behind a pillar is.
    let mut arena = with_tear((0, -3_000), rule().rise_ticks, &[(0, 10_000), (0, -20_000)]);
    went(&mut arena, 0, "test_step", On::Unit(0));
    assert_eq!(at(&arena, 0), p(0, -3_000));
}

#[test]
fn a_diminished_teleport_stays_on_the_side_it_reached() {
    // The second within the window goes half the way: onto the wall, or
    // just past it, between a start and a Tear on its two sides.
    for start in [-8_000, -5_500, -4_000, -3_000, -2_000, -1_000] {
        for waited in [0, 5, 10, rule().rise_ticks - 1, rule().rise_ticks, 20] {
            let spots = [(9_000, 2_000), (0, start)];
            let mut arena = with_tear((0, 7_000), waited, &spots);
            arena.fighters[1]
                .diminishing
                .apply(
                    crate::diminishing::DrKind::Displacement,
                    1_000,
                    crate::data::CombatData::embedded().rules(),
                )
                .unwrap();
            let solid = !arena.layout.risen.is_empty();
            went(&mut arena, 0, "test_rift", On::Unit(1));
            let landed = at(&arena, 1);
            let full = crate::forced::distance(p(0, start), p(0, 7_000));
            assert!(
                crate::forced::distance(p(0, start), landed) <= full / 2 + 1_500,
                "{landed:?}"
            );
            if solid {
                assert!((landed.z - WALL.1).abs() >= face(), "{landed:?}");
            }
            let_it_rise(&mut arena);
        }
    }
}

#[test]
fn a_swap_onto_its_line_is_moved_out_and_one_across_it_needs_sight() {
    let mut arena = standing(2, &[(0, 8_000), (30_000, 0), (0, -3_000), (32_000, 0)]);
    let events = act(&mut arena, 0, "test_crossing", On::Unit(2));
    assert_eq!(rejection(&events), Some(Rejection::LineOfSight));
    // A friend pressed to its face gives up just that place.
    let friend = (0, WALL.1 + face() + 5);
    let mut arena = standing(2, &[(0, 8_000), (30_000, 0), friend, (32_000, 0)]);
    went(&mut arena, 0, "test_crossing", On::Unit(2));
    assert_eq!(at(&arena, 0), p(friend.0, friend.1));
    let_it_rise_with_friend();

    fn let_it_rise_with_friend() {
        for friend in [(0, 2_000), (1_000, 2_300), (4_200, 1_900)] {
            let spots = [(0, 8_000), (30_000, 0), friend, (32_000, 0)];
            for mut arena in rising(2, &spots) {
                if !arena.layout.risen.is_empty() {
                    continue;
                }
                went(&mut arena, 0, "test_crossing", On::Unit(2));
                let_it_rise(&mut arena);
            }
        }
    }
}

#[test]
fn dashes_leaps_and_charges_end_clear_of_one_that_rises_under_them() {
    for from in [4_000, 7_000, 10_000, 14_000] {
        let spots = [(0, from), (0, -6_000)];
        for (named, on) in [
            ("test_ashen", On::Unit(0)),
            ("test_vault", On::Point(0, WALL.1)),
            ("test_vault", On::Point(0, -1_500)),
            ("test_rush", On::Unit(1)),
        ] {
            for mut arena in rising(1, &spots) {
                let solid = !arena.layout.risen.is_empty();
                let events = act(&mut arena, 0, named, on);
                if rejection(&events) == Some(Rejection::TooClose) {
                    continue;
                }
                // A charge needs its target in sight, a leap its point.
                assert_eq!(
                    rejection(&events).is_some(),
                    solid && named != "test_ashen",
                    "{named}: {events:?}"
                );
                let_it_rise(&mut arena);
                if solid {
                    assert!(at(&arena, 0).z >= WALL.1 + face(), "{named}");
                }
            }
        }
    }
}

#[test]
fn knockbacks_and_pulls_stop_at_its_face() {
    // Shoved at it from 2 m off.
    let spots = [(0, 7_000), (0, 5_000)];
    let mut arena = standing(1, &spots);
    went(&mut arena, 0, "test_shove", On::Unit(0));
    watch(&mut arena, 20);
    let z = at(&arena, 1).z - WALL.1;
    assert!((face()..face() + 250).contains(&z), "{z}");
    for mut arena in rising(1, &spots) {
        went(&mut arena, 0, "test_shove", On::Unit(0));
        let_it_rise(&mut arena);
    }
    // Drawn over its line as it rises: clear of it whichever side.
    for start in [-2_000, -6_000, -9_000] {
        for mut arena in rising(1, &[(0, 7_000), (0, start)]) {
            let solid = !arena.layout.risen.is_empty();
            let events = act(&mut arena, 0, "test_haul", On::Unit(1));
            assert_eq!(rejection(&events).is_some(), solid, "{events:?}");
            let_it_rise(&mut arena);
        }
    }
}

#[test]
fn the_companions_teleport_as_an_aura_ends_lands_clear() {
    // After the tick's other moves, so one that lands on the line of a wall
    // solid next tick is moved out on that tick.
    let hound_beside = |waited: u32, hound_z: i32| {
        let mut arena = fixture_match(1, &[(0, 10_000), (0, -30_000)]);
        let events = act(&mut arena, 0, "test_call_hound", On::Unit(0));
        let hound = events
            .iter()
            .find_map(|event| match *event {
                ArenaEvent::Summoned { unit, .. } => Some(unit),
                _ => None,
            })
            .unwrap();
        went(&mut arena, 0, "test_rally", On::Unit(0));
        let events = raise(&mut arena, 0, WALL);
        assert_eq!(rejection(&events), None, "{events:?}");
        idle(&mut arena, waited);
        arena.fighters[hound].position = p(0, hound_z);
        let rally = SpellId::named("test_rally");
        for slot in 0..arena.fighters[0].auras.len() {
            if let Some(aura) = arena.fighters[0].auras.get_mut(slot)
                && aura.spell == rally
            {
                // It runs out on the tick after its last.
                aura.remaining_ticks = 0;
            }
        }
        arena
    };
    for hound_z in [3_100, 3_500, 900, 500] {
        for waited in 0..rule().rise_ticks + 5 {
            let mut arena = hound_beside(waited, hound_z);
            arena.step(&[]);
            assert!(at(&arena, 0).z < 7_000, "{:?}", at(&arena, 0));
            let_it_rise(&mut arena);
        }
    }
}

#[test]
fn it_lands_nobody_in_what_it_was_trimmed_at() {
    // A wall cut short by the pillar at (21,000, 15,000), and one by the
    // floor's east edge: wherever a Tear lay along it, whoever steps there
    // stands on open floor.
    for (caster, wall) in [
        ((14_000, 25_000), (14_000, 15_000)),
        ((50_500, 30_000), (50_500, 22_000)),
    ] {
        let mut tried = 0;
        for along in (-4_500..=4_500).step_by(300) {
            for across in [-500, 0, 500] {
                let tear = (wall.0 + along, wall.1 + across);
                let mut arena = fixture_match(1, &[caster, (0, -20_000)]);
                if !arena.layout.walkable(p(tear.0, tear.1))
                    || !arena
                        .layout
                        .line_of_sight(p(caster.0, caster.1), p(tear.0, tear.1))
                {
                    continue;
                }
                went(&mut arena, 0, "test_score", On::Point(tear.0, tear.1));
                let events = raise(&mut arena, 0, wall);
                assert_eq!(rejection(&events), None, "{events:?}");
                idle(&mut arena, rule().rise_ticks + tried % 3);
                went(&mut arena, 0, "test_step", On::Unit(0));
                watch(&mut arena, 20);
                assert!(
                    crate::forced::distance(at(&arena, 0), p(tear.0, tear.1)) < 2_000,
                    "{tear:?}"
                );
                tried += 1;
            }
        }
        assert!(tried > 40, "{tried}");
    }
}
