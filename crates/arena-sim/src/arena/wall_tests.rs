//! Walls that rise in a fight (ADR 0232), by the melee fixture's Test Wall:
//! when they turn solid and go, what they stop and hide and for whom, who
//! is moved out of their way, where they do not rise, and what breaks them.
//! Times and sizes come from the data, so retuning keeps the tests true.

use super::*;
use crate::area::QUARTER_TURN;
use crate::map::{Barrier, Pillar, fixture};
use crate::walls::{self, LEAST_LOOKS, Looks, MAX_LOOKS, TICK_LOOKS, Wall, WallRule};

mod moves;

const NORTH: u16 = 0;
const SOUTH: u16 = 0x8000;

fn spell() -> SpellId {
    SpellId::named("test_wall")
}

fn rule() -> &'static WallRule {
    walls::rule_of(spell()).expect("the fixture's wall")
}

fn p(x: i32, z: i32) -> Position {
    Position { x, z }
}

/// A match of the melee fixture, auto attacks off, everyone standing at
/// `spots` in actor order and facing north (toward −Z).
fn fixture_match(team_size: usize, spots: &[(i32, i32)]) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    for (fighter, &(x, z)) in arena.fighters.iter_mut().zip(spots) {
        fighter.position = p(x, z);
        fighter.facing = NORTH;
    }
    arena
}

fn clear(arena: &mut Arena, actor: usize, spell: SpellId) {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
}

fn rejection(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match event {
        ArenaEvent::Rejected { reason, .. } => Some(*reason),
        _ => None,
    })
}

fn raise(arena: &mut Arena, actor: usize, point: (i32, i32)) -> Vec<ArenaEvent> {
    clear(arena, actor, spell());
    arena.step(&[ArenaCommand::CastAt {
        actor,
        spell: spell(),
        point: p(point.0, point.1),
    }])
}

fn cast(arena: &mut Arena, actor: usize, named: &str, target: usize) -> Vec<ArenaEvent> {
    let spell = SpellId::named(named);
    clear(arena, actor, spell);
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target: Some(target),
    }])
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

/// `actor`'s wall at `point`, stepped until it is solid.
fn stand(arena: &mut Arena, actor: usize, point: (i32, i32)) {
    let events = raise(arena, actor, point);
    assert_eq!(rejection(&events), None, "{events:?}");
    idle(arena, rule().rise_ticks);
    assert_eq!(arena.layout.risen.len(), 1);
}

fn changes(events: &[ArenaEvent]) -> Vec<WallChange> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Wall { change, .. } => Some(change),
            _ => None,
        })
        .collect()
}

fn hit(events: &[ArenaEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, ArenaEvent::Hit { .. }))
}

fn health(arena: &Arena, owner: usize) -> u32 {
    arena.fighters[owner].wall.expect("its wall").health
}

#[test]
fn it_rises_stands_and_falls_on_the_ticks_it_said() {
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -10_000)]);
    let cast_on = arena.tick;
    let events = raise(&mut arena, 0, (0, 2_000));
    assert_eq!(changes(&events), [WallChange::Raised]);
    let wall = arena.fighters[0].wall.unwrap();
    assert_eq!(wall.solid_at, cast_on + 1 + u64::from(rule().rise_ticks));
    assert_eq!(wall.ends_at, wall.solid_at + u64::from(rule().stand_ticks));
    assert_eq!(
        (wall.centre, wall.half_length),
        (p(0, 2_000), rule().width / 2)
    );
    while arena.tick < wall.ends_at {
        let solid = arena.tick >= wall.solid_at;
        assert_eq!(!arena.layout.risen.is_empty(), solid, "tick {}", arena.tick);
        assert_eq!(
            arena.layout.line_of_sight(p(0, 10_000), p(0, -10_000)),
            !solid
        );
        let events = arena.step(&[]);
        let gone = arena.tick == wall.ends_at;
        assert_eq!(
            changes(&events),
            if gone { vec![WallChange::Gone] } else { vec![] }
        );
    }
    assert_eq!(arena.fighters[0].wall, None);
    assert!(arena.layout.risen.is_empty());
}

#[test]
fn it_stops_walking_dashes_and_charges_of_both_teams() {
    for walker in [0, 1] {
        let mut arena = fixture_match(1, &[(0, 10_000), (0, 10_000)]);
        stand(&mut arena, 0, (0, 2_000));
        let face = i32::try_from(rule().thickness / 2).unwrap() + BODY_RADIUS;
        // Walking straight at it.
        arena.fighters[walker].position = p(0, 6_000);
        for _ in 0..40 {
            arena.step(&[ArenaCommand::Move {
                actor: walker,
                x: 0,
                z: -1_000,
            }]);
        }
        let z = arena.fighters[walker].position.z;
        assert!((face..face + 200).contains(&(z - 2_000)), "walked to {z}");
        // A dash at it.
        arena.fighters[walker].position = p(1_000, 5_000);
        let events = cast(&mut arena, walker, "test_ashen", walker);
        assert_eq!(rejection(&events), None, "{events:?}");
        idle(&mut arena, 30);
        let z = arena.fighters[walker].position.z;
        assert!(z - 2_000 >= face, "dashed to {z}");
        assert!(!arena.layout.risen.is_empty());
    }
    // A charge needs its target in sight, as round a pillar.
    let mut arena = fixture_match(1, &[(0, 8_000), (0, -8_000)]);
    stand(&mut arena, 0, (0, 2_000));
    let events = cast(&mut arena, 0, "test_rush", 1);
    assert_eq!(rejection(&events), Some(Rejection::LineOfSight));
}

#[test]
fn a_charge_under_way_stops_at_a_wall_that_turns_solid() {
    let mut arena = fixture_match(1, &[(0, 20_000), (0, -4_000)]);
    raise(&mut arena, 0, (0, 0));
    let solid_at = arena.fighters[0].wall.unwrap().solid_at;
    idle(&mut arena, rule().rise_ticks - 3);
    let events = cast(&mut arena, 0, "test_rush", 1);
    assert_eq!(rejection(&events), None, "{events:?}");
    idle(&mut arena, 40);
    assert!(arena.tick > solid_at);
    assert!(
        arena.fighters[0].position.z > 0,
        "{:?}",
        arena.fighters[0].position
    );
}

#[test]
fn a_body_slides_along_it_and_walks_round_its_end() {
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -20_000)]);
    stand(&mut arena, 0, (0, 2_000));
    arena.fighters[0].position = p(0, 4_000);
    for _ in 0..70 {
        arena.step(&[ArenaCommand::Move {
            actor: 0,
            x: 700,
            z: -700,
        }]);
    }
    let end = arena.fighters[0].position;
    assert!(
        end.x > rule().width as i32 / 2 && end.z < 1_000,
        "stuck at {end:?}"
    );
}

#[test]
fn it_hides_from_both_teams_at_the_start_and_the_end_of_a_cast() {
    // 0 and 2 against 1 and 3, each pair parted by 0's wall.
    let spots = [(0, 10_000), (1_000, 10_000), (0, -6_000), (1_000, -6_000)];
    let mut arena = fixture_match(2, &spots);
    for fighter in [2, 3] {
        arena.fighters[fighter].facing = SOUTH;
        arena.fighters[fighter].health -= 10_000;
    }
    // A heal under way as it turns solid fails as it completes.
    raise(&mut arena, 0, (0, 2_000));
    let solid_at = arena.fighters[0].wall.unwrap().solid_at;
    let heal = SpellId::named("test_offering");
    assert!(heal.spell().cast_ticks > rule().rise_ticks);
    for (healer, hurt) in [(0, 2), (1, 3)] {
        let events = cast(&mut arena, healer, "test_offering", hurt);
        assert_eq!(rejection(&events), None, "{events:?}");
    }
    let events = idle(&mut arena, heal.spell().cast_ticks + 2);
    assert!(arena.tick > solid_at);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Healed { .. })),
        "{events:?}"
    );
    // One begun now is refused, for friend and enemy of the wall alike.
    for (healer, hurt) in [(0, 2), (1, 3)] {
        let events = cast(&mut arena, healer, "test_succor", hurt);
        assert_eq!(rejection(&events), Some(Rejection::LineOfSight));
    }
    // Its own side's wall hides enemies from its blows too.
    let events = cast(&mut arena, 0, "test_strike", 3);
    assert_eq!(rejection(&events), Some(Rejection::LineOfSight));
    assert_eq!(health(&arena, 0), rule().health);
}

#[test]
fn whoever_stands_on_its_line_is_eased_out_before_it_is_solid() {
    for (x, z) in [
        (0, 2_000),
        (0, 2_250),
        (-500, 1_900),
        (3_900, 2_000),
        (4_300, 2_050),
    ] {
        let mut arena = fixture_match(1, &[(0, 10_000), (x, z)]);
        // Rooted and mid-cast: it is no move of their own.
        let events = raise(&mut arena, 0, (0, 2_000));
        assert_eq!(rejection(&events), None, "{events:?}");
        let wall = arena.fighters[0].wall.unwrap();
        let barrier = wall.barrier(0);
        let mut last = arena.fighters[1].position;
        while arena.tick < wall.solid_at {
            arena.step(&[]);
            let now = arena.fighters[1].position;
            // Gently: no faster than a walk.
            let moved = crate::forced::distance(last, now);
            assert!(moved <= 250, "{moved} mm in a tick from {last:?}");
            last = now;
        }
        assert!(!barrier.contains(last, BODY_RADIUS), "{last:?}");
        assert!(crate::forced::distance(p(x, z), last) < 1_500);
        // And it can walk away.
        arena.step(&[ArenaCommand::Move {
            actor: 1,
            x: 0,
            z: if last.z > 2_000 { 1_000 } else { -1_000 },
        }]);
        assert_ne!(arena.fighters[1].position, last);
    }
}

#[test]
fn easing_interrupts_no_cast_and_moves_the_held() {
    let mut arena = fixture_match(1, &[(0, 10_000), (0, 2_100)]);
    raise(&mut arena, 0, (0, 2_000));
    let cast_spell = SpellId::named("test_quickdraw");
    arena.fighters[1].facing = SOUTH;
    let events = cast(&mut arena, 1, "test_quickdraw", 0);
    assert_eq!(rejection(&events), None, "{events:?}");
    let events = idle(&mut arena, rule().rise_ticks);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::CastInterrupted { .. })),
        "{events:?}"
    );
    assert!(arena.fighters[1].active_cast.is_some() || cast_spell.spell().cast_ticks < 15);
    assert_ne!(arena.fighters[1].position, p(0, 2_100));
}

#[test]
fn one_at_a_time_and_its_time_is_bounded_by_the_cooldown() {
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -20_000)]);
    raise(&mut arena, 0, (0, 2_000));
    let first = arena.fighters[0].wall;
    // Even with its cooldown cleared, no second while one is there.
    idle(&mut arena, 2);
    let events = raise(&mut arena, 0, (0, 16_000));
    assert_eq!(rejection(&events), Some(Rejection::InvalidPoint));
    assert_eq!(arena.fighters[0].wall, first);
    let life = rule().rise_ticks + rule().stand_ticks;
    assert!(spell().spell().cooldown_ticks > life);
    // It outlives a fallen caster.
    let mut arena = fixture_match(2, &[(0, 10_000), (4_000, 30_000), (0, -20_000)]);
    raise(&mut arena, 0, (0, 2_000));
    arena.fighters[0].health = 0;
    idle(&mut arena, rule().rise_ticks + 5);
    assert_eq!(arena.layout.risen.len(), 1);
}

#[test]
fn it_is_trimmed_at_what_it_meets_and_refused_when_little_is_left() {
    // The pillar at (21,000, 15,000), 4,500 each way: its west corner is
    // at x 16,500. A wall across the way at x 14,500 is cut short by it.
    let mut arena = fixture_match(1, &[(14_000, 25_000), (0, -20_000)]);
    let events = raise(&mut arena, 0, (14_000, 15_000));
    assert_eq!(rejection(&events), None, "{events:?}");
    let wall = arena.fighters[0].wall.unwrap();
    assert!(wall.half_length * 2 < rule().width);
    assert!(wall.half_length * 2 >= rule().min_width);
    // It reaches the pillar: nothing slips between them.
    let east = wall.centre.x + wall.half_length as i32;
    assert!((16_400..=16_700).contains(&east), "{east}");

    // Inside a pillar, off the floor, or squeezed by the edge: refused.
    for (from, point) in [
        ((14_000, 25_000), (21_000, 15_000)),
        ((45_000, 20_000), (54_500, 20_000)),
        ((53_300, 20_000), (53_300, 10_000)),
    ] {
        let mut arena = fixture_match(1, &[from, (0, -20_000)]);
        let events = raise(&mut arena, 0, point);
        if let Some(wall) = arena.fighters[0].wall {
            // Trimmed by the edge, never past it.
            for corner in wall.barrier(0).corners {
                assert!(corner.x <= 54_000 + 400, "{corner:?}");
            }
        } else {
            assert_eq!(rejection(&events), Some(Rejection::InvalidPoint));
        }
    }
}

/// The widest lane of `layout` shut by a wall: a doorway between two
/// pillars, narrower than the wall.
fn doorway() -> Layout {
    let mut layout = fixture();
    layout.pillars.clear();
    // Two blocks leave a 5 m gap on the line x = 0 and reach the edges.
    for x in [-28_250, 28_250] {
        layout.blocks.push(crate::map::Block {
            rect: crate::map::Rect {
                min: p(x - 25_750, -1_000),
                max: p(x + 25_750, 1_000),
            },
            top: 5_000,
            hides: false,
        });
    }
    layout
}

#[test]
fn it_never_shuts_part_of_the_floor_off() {
    let layout = doorway();
    let place = |layout: &Layout, others: &[Barrier], from: Position, point: Position| {
        walls::place(
            layout,
            others,
            spell(),
            (from, NORTH),
            (point, 0),
            (&[from], &[]),
            (0, &mut Looks::default()),
        )
    };
    // In the only doorway, across it: the two halves would part.
    assert_eq!(place(&layout, &[], p(0, 12_000), p(0, 0)), None);
    // Beside it with room to walk round, it rises.
    assert!(place(&layout, &[], p(0, 20_000), p(0, 8_000)).is_some());

    // A room's mouth (6 m wide): never shut.
    let layout = fixture();
    assert_eq!(place(&layout, &[], p(0, 30_000), p(0, 42_500)), None);
    assert_eq!(place(&layout, &[], p(0, 48_000), p(0, 42_500)), None);

    // A second wall that would close a pocket with the first against a
    // pillar's corner: three sides of a box, then its lid.
    let layout = fixture();
    let mut others: Vec<Barrier> = Vec::new();
    for (from, point) in [
        (p(0, 10_000), p(0, 3_500)),
        (p(0, 10_000), p(0, -3_500)),
        (p(10_000, 0), p(3_600, 0)),
    ] {
        let wall = place(&layout, &others, from, point).expect("open ground");
        others.push(wall.barrier(others.len()));
    }
    assert_eq!(
        place(&layout, &others, p(-10_000, 0), p(-3_600, 0)),
        None,
        "the lid of the box"
    );
}

#[test]
fn two_casts_on_one_tick_count_each_other() {
    // Both enemies raise a wall at the same place: the first has it.
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -6_000)]);
    clear(&mut arena, 0, spell());
    clear(&mut arena, 1, spell());
    let at = |actor| ArenaCommand::CastAt {
        actor,
        spell: spell(),
        point: p(0, 2_000),
    };
    let events = arena.step(&[at(0), at(1)]);
    assert_eq!(rejection(&events), Some(Rejection::InvalidPoint));
    assert!(arena.fighters[0].wall.is_some());
    assert!(arena.fighters[1].wall.is_none());
}

#[test]
fn a_blow_at_an_enemy_behind_it_strikes_it_until_it_breaks() {
    // 0's wall shields 0 from 1.
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -8_000)]);
    arena.fighters[1].facing = SOUTH;
    stand(&mut arena, 0, (0, 2_000));
    let damage = spell_damage("test_strike");
    let mut left = rule().health;
    let solid_end = arena.fighters[0].wall.unwrap().ends_at;
    loop {
        assert_eq!(arena.can_cast(1, SpellId::named("test_strike"), Some(0)), {
            clear(&mut arena, 1, SpellId::named("test_strike"));
            Ok(())
        });
        let events = cast(&mut arena, 1, "test_strike", 0);
        assert!(!hit(&events), "the wall takes it: {events:?}");
        let amount = damage.min(left);
        left -= amount;
        assert_eq!(health(&arena, 0), left);
        let mut expected = vec![WallChange::Struck { by: 1, amount }];
        if left == 0 {
            expected.push(WallChange::Broken { by: 1 });
        }
        assert_eq!(changes(&events), expected);
        if left == 0 {
            break;
        }
    }
    // Broken, it stands its crumble out, then goes ahead of its time.
    let ends_at = arena.fighters[0].wall.unwrap().ends_at;
    assert_eq!(ends_at, arena.tick + u64::from(rule().crumble_ticks));
    assert!(ends_at < solid_end);
    let events = idle(&mut arena, rule().crumble_ticks - 1);
    assert_eq!(arena.layout.risen.len(), 1);
    assert_eq!(changes(&events), []);
    assert_eq!(changes(&idle(&mut arena, 1)), [WallChange::Gone]);
    assert!(arena.layout.risen.is_empty());
    assert!(hit(&cast(&mut arena, 1, "test_strike", 0)));
}

/// A counter's level and what a stance makes of a held resource raise a
/// blow on a wall as they raise one on a unit (ADR 0231), together.
#[test]
fn counters_and_held_resources_raise_a_blow_on_it() {
    use crate::{auras::Aura, classes::Resource};
    let slot = crate::spells::class_kit(Class::TestMelee)
        .slot(Resource::Momentum)
        .unwrap();
    let blow = |level: u32, stance: bool, held: u32| {
        let mut arena = fixture_match(1, &[(0, 10_000), (0, -8_000)]);
        arena.fighters[1].facing = SOUTH;
        stand(&mut arena, 0, (0, 2_000));
        let mut put = |key: &str, amount: u32| {
            arena.fighters[1].auras.apply(Aura {
                spell: SpellId::named(key),
                effect: 0,
                caster: 1,
                remaining_ticks: 600,
                amount,
            });
        };
        if level > 0 {
            put("test_temper", level);
        }
        if stance {
            put("test_coldeye", 0);
        }
        arena.fighters[1].resources.as_mut_slice()[slot] = held;
        let events = cast(&mut arena, 1, "test_shard", 0);
        match changes(&events)[..] {
            [WallChange::Struck { by: 1, amount }, ..] => amount,
            ref other => panic!("the wall takes it: {other:?}"),
        }
    };
    let damage = spell_damage("test_shard");
    assert_eq!(blow(0, false, 50), damage, "held without the stance");
    assert_eq!(blow(3, false, 0), damage * 115 / 100, "the third level");
    assert_eq!(blow(0, true, 50), damage * 115 / 100, "five whole tens");
    assert_eq!(blow(0, true, 9), damage, "no whole ten");
    assert_eq!(blow(3, true, 50), damage * 130 / 100, "they add up");
}

fn spell_damage(name: &str) -> u32 {
    SpellId::named(name)
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_rising_wall_takes_nothing_and_a_cast_under_way_lands_on_it() {
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -8_000)]);
    arena.fighters[1].facing = SOUTH;
    raise(&mut arena, 0, (0, 2_000));
    // Not solid yet: the blow passes.
    let events = cast(&mut arena, 1, "test_strike", 0);
    assert!(hit(&events), "{events:?}");
    assert_eq!(health(&arena, 0), rule().health);
    // Begun in sight, completed behind the wall: the wall takes it.
    let quick = SpellId::named("test_quickdraw");
    let events = cast(&mut arena, 1, "test_quickdraw", 0);
    assert_eq!(rejection(&events), None, "{events:?}");
    let events = idle(&mut arena, quick.spell().cast_ticks + 1);
    assert!(!hit(&events), "{events:?}");
    assert!(health(&arena, 0) < rule().health);
}

#[test]
fn areas_of_enemies_strike_it_and_its_own_side_never_does() {
    let blast = |caster: usize| {
        let mut arena = fixture_match(1, &[(0, 10_000), (0, -8_000)]);
        stand(&mut arena, 0, (0, 2_000));
        let spell = SpellId::named("test_ground_blast");
        clear(&mut arena, caster, spell);
        let events = arena.step(&[ArenaCommand::CastAt {
            actor: caster,
            spell,
            point: p(0, if caster == 0 { 4_000 } else { -1_000 }),
        }]);
        assert_eq!(rejection(&events), None, "{events:?}");
        (rule().health - health(&arena, 0), events)
    };
    let (taken, events) = blast(1);
    assert_eq!(taken, spell_damage("test_ground_blast"));
    assert!(!hit(&events), "nobody stood in it: {events:?}");
    assert_eq!(blast(0).0, 0, "its own side's blast");

    // Out of the area's reach.
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -8_000)]);
    stand(&mut arena, 0, (0, 2_000));
    let reap = SpellId::named("test_reap");
    arena.fighters[1].position = p(0, -20_000);
    clear(&mut arena, 1, reap);
    arena.step(&[ArenaCommand::Cast {
        actor: 1,
        spell: reap,
        target: Some(1),
    }]);
    assert_eq!(health(&arena, 0), rule().health);
    arena.fighters[1].position = p(0, -5_000);
    clear(&mut arena, 1, reap);
    arena.step(&[ArenaCommand::Cast {
        actor: 1,
        spell: reap,
        target: Some(1),
    }]);
    assert_eq!(health(&arena, 0), rule().health - spell_damage("test_reap"));
}

#[test]
fn a_swing_at_an_enemy_behind_it_strikes_it() {
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -20_000)]);
    stand(&mut arena, 0, (0, 2_000));
    arena.set_auto_attacks(true);
    arena.fighters[0].position = p(0, 3_200);
    arena.fighters[1].position = p(0, 1_200);
    arena.fighters[1].facing = SOUTH;
    arena.fighters[1].engaged = Some(Engaged {
        actor: 0,
        chosen: true,
    });
    let events = idle(&mut arena, 3);
    assert!(!hit(&events), "{events:?}");
    assert!(
        matches!(changes(&events)[..], [WallChange::Struck { by: 1, .. }]),
        "{events:?}"
    );
    // The timer runs as after any swing.
    assert!(arena.fighters[1].swing_remaining > 0);
}

#[test]
fn a_pillar_in_the_way_too_still_refuses() {
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -8_000)]);
    stand(&mut arena, 0, (0, 2_000));
    arena.layout.pillars.push(Pillar {
        center: p(0, -3_000),
        half_x: 1_500,
        half_z: 1_500,
    });
    arena.fighters[1].facing = SOUTH;
    let events = cast(&mut arena, 1, "test_strike", 0);
    assert_eq!(rejection(&events), Some(Rejection::LineOfSight));
}

#[test]
fn it_waits_for_the_gates_to_open() {
    let mut arena = fixture_match(1, &[]);
    assert!(arena.set_preparation(90));
    let inside = arena.fighters[0].position;
    let events = raise(&mut arena, 0, (inside.x, inside.z - 2_000));
    assert_eq!(rejection(&events), Some(Rejection::Preparation));
}

#[test]
fn a_replay_and_a_restore_agree_to_the_hash() {
    let script = |arena: &mut Arena, tick: u32| {
        let walk = |actor, x, z| ArenaCommand::Move { actor, x, z };
        let mut commands = vec![walk(0, 300, -900), walk(1, -200, 900)];
        match tick {
            0 => commands.push(ArenaCommand::CastAt {
                actor: 0,
                spell: spell(),
                point: p(0, 2_000),
            }),
            40 | 60 => commands.push(ArenaCommand::Cast {
                actor: 1,
                spell: SpellId::named("test_strike"),
                target: Some(0),
            }),
            _ => {}
        }
        arena.step(&commands);
    };
    let fresh = || fixture_match(1, &[(0, 10_000), (0, -8_000)]);
    let (mut first, mut second) = (fresh(), fresh());
    for tick in 0..260 {
        script(&mut first, tick);
        script(&mut second, tick);
        assert_eq!(first.state_hash(), second.state_hash(), "tick {tick}");
        assert_eq!(first.layout.risen, second.layout.risen);
        // Rebuilt from its parts halfway through, as a client does.
        if tick % 7 == 0 {
            let restored = Arena::restore(
                fixture(),
                second.tick,
                second.fighters.clone(),
                second.result,
            )
            .expect("a state the rules made");
            assert_eq!(restored.layout.risen, second.layout.risen);
            assert_eq!(restored.state_hash(), second.state_hash());
        }
    }
    // The hash sees the wall.
    let mut with = fresh();
    raise(&mut with, 0, (0, 2_000));
    let mut without = with.fighters.clone();
    without[0].wall = None;
    assert_ne!(
        with.state_hash(),
        Arena::hash_world(with.tick, &without, None, None)
    );
}

#[test]
fn a_restore_refuses_a_wall_the_rules_never_make() {
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -8_000)]);
    raise(&mut arena, 0, (0, 2_000));
    let wall = arena.fighters[0].wall.unwrap();
    let bad: [fn(Wall) -> Wall; 5] = [
        |wall| Wall {
            half_length: wall.half_length + 1_000,
            ..wall
        },
        |wall| Wall {
            health: wall.health + 1,
            ..wall
        },
        |wall| Wall {
            ends_at: wall.ends_at + 1,
            ..wall
        },
        |wall| Wall {
            ends_at: wall.solid_at,
            ..wall
        },
        |wall| Wall {
            spell: SpellId::named("test_strike"),
            ..wall
        },
    ];
    for (index, change) in bad.iter().enumerate() {
        let mut fighters = arena.fighters.clone();
        fighters[0].wall = Some(change(wall));
        assert!(
            Arena::restore(fixture(), arena.tick, fighters, None).is_none(),
            "{index}"
        );
    }
}

/// However many ask for a place that takes the longest look, and however
/// often, a tick's looks at the floor stay bounded, by count; and the wall
/// of someone on ordinary ground still rises beside them.
#[test]
fn a_tick_of_refused_places_takes_a_bounded_look() {
    let layout = doorway();
    let caster = p(0, 12_000);
    let ask = |point: Position, looks: &mut Looks| {
        walls::place(
            &layout,
            &[],
            spell(),
            (caster, NORTH),
            (point, 0),
            (&[caster], &[]),
            (0, looks),
        )
    };
    // One in the only doorway floods both halves for a way round.
    let mut looks = Looks::default();
    assert_eq!(ask(p(0, 0), &mut looks), None);
    assert_eq!(looks.taken(), MAX_LOOKS);
    let casts = crate::arena::MAX_ROSTER;
    for _ in 1..casts {
        assert_eq!(ask(p(0, 0), &mut looks), None);
    }
    assert!(looks.taken() <= TICK_LOOKS + casts * LEAST_LOOKS);
    let before = looks.taken();
    assert!(ask(p(0, 8_000), &mut looks).is_some());
    assert!(looks.taken() - before <= LEAST_LOOKS);
    // The same on the next tick, so a replay refuses the same.
    let mut again = Looks::default();
    for _ in 0..casts {
        ask(p(0, 0), &mut again);
    }
    assert_eq!(again.taken(), before);

    // In the arena: five press the doorway, the sixth has open ground.
    let mut arena = Arena::seated(layout, &[Class::TestMelee; 6]).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = p(actor as i32 * 300, 12_000);
    }
    for _ in 0..3 {
        let casts: Vec<_> = (0..6)
            .map(|actor| ArenaCommand::CastAt {
                actor,
                spell: spell(),
                point: if actor < 5 { p(0, 0) } else { p(0, 8_000) },
            })
            .collect();
        let events = arena.step(&casts);
        assert!((0..5).all(|actor| arena.fighters[actor].wall.is_none()));
        assert!(arena.fighters[5].wall.is_some(), "{events:?}");
    }
}

/// A crowd on the line costs a look or two a body, never a search each.
#[test]
fn a_crowd_on_its_line_is_cheap_to_look_at() {
    let layout = fixture();
    let count = |crowd: usize| {
        let units = vec![p(100, 50); crowd];
        let mut looks = Looks::default();
        let wall = walls::place(
            &layout,
            &[],
            spell(),
            (p(0, 10_000), NORTH),
            (p(0, 0), 0),
            (&units, &[]),
            (0, &mut looks),
        );
        assert!(wall.is_some());
        looks.taken()
    };
    let bodies = crate::arena::MAX_ROSTER;
    assert!(count(bodies) - count(0) <= bodies * 30);
}

/// What six walls cost: a tick of a full 3v3 with one wall each, and one
/// placing. Run with `--ignored --nocapture` in release.
#[test]
#[ignore = "a measurement"]
fn measure_six_walls() {
    use std::time::Instant;
    let run = |walls: bool| {
        let spots: Vec<(i32, i32)> = (0..6)
            .map(|i| {
                (
                    -30_000 + i * 12_000,
                    if i % 2 == 0 { 4_000 } else { -4_000 },
                )
            })
            .collect();
        let mut arena = fixture_match(3, &spots);
        if walls {
            for (actor, &(x, z)) in spots.iter().enumerate() {
                let events = raise(&mut arena, actor, (x, z - 3_000));
                assert_eq!(rejection(&events), None, "{actor}: {events:?}");
            }
            idle(&mut arena, rule().rise_ticks);
        }
        let begin = Instant::now();
        let ticks = 100;
        for tick in 0..ticks {
            let moves: Vec<_> = (0..6)
                .map(|actor| ArenaCommand::Move {
                    actor,
                    x: if (tick / 10 + actor) % 2 == 0 {
                        900
                    } else {
                        -900
                    },
                    z: if tick % 20 < 10 { 500 } else { -500 },
                })
                .collect();
            arena.step(&moves);
        }
        assert_eq!(arena.layout.risen.len(), if walls { 6 } else { 0 });
        begin.elapsed() / ticks as u32
    };
    run(false);
    println!("a tick without walls: {:?}", run(false));
    println!("a tick with six walls: {:?}", run(true));
    let layout = fixture();
    let begin = Instant::now();
    for i in 0..1_000 {
        std::hint::black_box(walls::place(
            &layout,
            &[],
            spell(),
            (p(0, 10_000), NORTH),
            (p(i % 100, 0), 0),
            (&[], &[]),
            (0, &mut Looks::default()),
        ));
    }
    println!("a placing: {:?}", begin.elapsed() / 1_000);
    // The hub's floor is the largest and the fullest.
    let plaza = crate::hub::plaza();
    let (mut slowest, mut tried, mut rose) = (std::time::Duration::ZERO, 0, 0);
    let (mut rising, mut refused) = (Vec::new(), Vec::new());
    let mut worst = (p(0, 0), p(0, 0));
    for x in (-90_000..90_000).step_by(1_500) {
        for z in (-90_000..90_000).step_by(1_500) {
            for from in [p(x, z + 6_000), p(x + 6_000, z)] {
                if plaza.walkable(p(x, z)) {
                    let mut looks = Looks::default();
                    let begin = Instant::now();
                    let wall = walls::place(
                        &plaza,
                        &[],
                        spell(),
                        (from, NORTH),
                        (p(x, z), 0),
                        (&[], &[]),
                        (0, &mut looks),
                    );
                    let took = begin.elapsed();
                    if took > slowest {
                        slowest = took;
                        worst = (from, p(x, z));
                    }
                    tried += 1;
                    rose += u32::from(wall.is_some());
                    if wall.is_some() {
                        rising.push(looks.taken());
                    } else {
                        refused.push(looks.taken());
                    }
                }
            }
        }
    }
    println!("the hub: {rose} of {tried} rose, slowest {slowest:?}");
    // Every player of a full hub at a place refused after the longest look,
    // and everyone there on one spot of a rising line.
    let mut looks = Looks::default();
    let begin = Instant::now();
    for _ in 0..HUB_PLAYER_CAP {
        let (from, to) = ((worst.0, NORTH), worst.1);
        walls::place(
            &plaza,
            &[],
            spell(),
            from,
            (to, 0),
            (&[], &[]),
            (0, &mut looks),
        );
    }
    println!(
        "{HUB_PLAYER_CAP} refused in one tick: {:?}, {} looks",
        begin.elapsed(),
        looks.taken()
    );
    let wall = walls::place(
        &plaza,
        &[],
        spell(),
        (p(0, 20_000), NORTH),
        (p(0, 14_000), 0),
        (&[], &[]),
        (0, &mut Looks::default()),
    );
    if let Some(wall) = wall {
        let begin = Instant::now();
        for _ in 0..crate::arena::MAX_ROSTER {
            std::hint::black_box(walls::way_out(&plaza, &[wall.barrier(0)], wall.centre, 0));
        }
        println!("a crowd eased for one tick: {:?}", begin.elapsed());
    }
    for (name, mut looks) in [("rose", rising), ("refused", refused)] {
        looks.sort();
        let at = |percent: usize| looks[(looks.len() - 1) * percent / 100];
        println!(
            "looks where it {name}: {} half, {} 90%, {} 95%, {} 99%, {} most; {} over the least",
            at(50),
            at(90),
            at(95),
            at(99),
            at(100),
            looks.iter().filter(|&&n| n > LEAST_LOOKS).count(),
        );
    }
}

/// `actor`'s press of the wall at `point`, turned by `turn`, held for at most
/// `buffer` ticks.
fn press_turned(arena: &mut Arena, point: Position, turn: u16, buffer: u8) -> Vec<ArenaEvent> {
    let mut inputs = vec![ActorInput::default(); arena.fighters.len()];
    inputs[0] = ActorInput {
        action: Some(CastAction::CastAt {
            spell: spell(),
            point,
            turn,
        }),
        cast_buffer_ticks: buffer,
        ..ActorInput::default()
    };
    arena.advance(&inputs)
}

#[test]
fn a_turned_wall_stands_at_its_turn() {
    let spots = [(0, 10_000), (0, -20_000)];
    let mut arena = fixture_match(1, &spots);
    raise(&mut arena, 0, (0, 2_000));
    let across = arena.fighters[0].wall.unwrap();
    // Not turned: the wall of a plain cast.
    let mut arena = fixture_match(1, &spots);
    press_turned(&mut arena, p(0, 2_000), 0, 0);
    assert_eq!(arena.fighters[0].wall, Some(across));
    // A quarter turn: along the line from the caster, as long.
    let mut arena = fixture_match(1, &spots);
    press_turned(&mut arena, p(0, 2_000), QUARTER_TURN, 0);
    let along = arena.fighters[0].wall.unwrap();
    assert_eq!(along.aim, across.aim.wrapping_add(QUARTER_TURN));
    assert_eq!(
        (along.centre, along.half_length),
        (across.centre, across.half_length)
    );
    let size = |wall: Wall| {
        let corners = wall.barrier(0).corners;
        let (x, z) = (corners.map(|c| c.x), corners.map(|c| c.z));
        let span = |of: [i32; 4]| of.iter().max().unwrap() - of.iter().min().unwrap();
        (span(x), span(z))
    };
    let (long, thick) = (rule().width as i32, rule().thickness as i32);
    assert_eq!(size(across), (long, thick));
    assert_eq!(size(along), (thick, long));
}

#[test]
fn a_held_wall_keeps_its_turn() {
    let mut arena = fixture_match(1, &[(0, 10_000), (0, -20_000)]);
    arena.fighters[0].gcd_remaining = 3;
    let events = press_turned(&mut arena, p(0, 2_000), 0x1234, 10);
    assert_eq!(rejection(&events), None);
    assert_eq!(arena.fighters[0].buffered_cast.unwrap().turn, 0x1234);
    assert_eq!(arena.fighters[0].wall, None);
    idle(&mut arena, 5);
    let held = arena.fighters[0].wall.expect("it fired");
    let mut fresh = fixture_match(1, &[(0, 10_000), (0, -20_000)]);
    press_turned(&mut fresh, p(0, 2_000), 0x1234, 0);
    assert_eq!(held.aim, fresh.fighters[0].wall.unwrap().aim);
}

/// Turned any way, the wall is judged as turned, and what is asked before
/// the cast (the outline and the reticle) says what the cast then does.
#[test]
fn a_turned_wall_must_fit_and_the_preview_agrees() {
    let classes = [Class::TestMelee; 2];
    let fresh = || {
        let mut arena = Arena::seated(doorway(), &classes).unwrap();
        arena.fighters[0].position = p(0, 12_000);
        arena.fighters[1].position = p(0, -20_000);
        arena
    };
    let (mut rose, mut refused) = (0, 0);
    let turns = (0..24u32).map(|notch| (notch * 65_536 / 24) as u16);
    for turn in turns.chain([1, 0x7FFF, 0x8001, u16::MAX]) {
        for point in [p(0, 0), p(0, 1_500), p(0, 4_000)] {
            let mut arena = fresh();
            let shown = arena.wall_at(0, spell(), point, turn);
            let allowed = arena.can_cast_turned(0, spell(), point, turn);
            let events = press_turned(&mut arena, point, turn, 0);
            let wall = arena.fighters[0].wall.map(|wall| wall.barrier(0));
            assert_eq!(shown, wall, "{turn} at {point:?}");
            assert_eq!(allowed.err(), rejection(&events), "{turn} at {point:?}");
            if wall.is_some() {
                rose += 1;
            } else {
                assert_eq!(rejection(&events), Some(Rejection::InvalidPoint));
                refused += 1;
            }
        }
    }
    assert!(rose > 0 && refused > 0, "{rose} rose, {refused} refused");
    // In the doorway: across it shuts it, along it leaves a way each side.
    let arena = fresh();
    assert!(arena.wall_at(0, spell(), p(0, 0), 0).is_none());
    assert!(arena.wall_at(0, spell(), p(0, 0), QUARTER_TURN).is_some());
}
