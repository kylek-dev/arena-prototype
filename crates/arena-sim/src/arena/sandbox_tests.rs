//! The testing zone's arena (ADR 0194): its switches work there and nowhere
//! else, its practice units act, and a preview names exactly who the cast
//! reaches.

use super::*;
use crate::data::CombatData;
use crate::spells::SpellTarget;

const HOME: Position = Position { x: 0, z: 10_000 };

fn floor() -> Layout {
    Layout {
        half_x: 60_000,
        half_z: 60_000,
        pillars: Vec::new(),
        rooms: Vec::new(),
        areas: Vec::new(),
        blocks: Vec::new(),
        rounds: Vec::new(),
        risen: Vec::new(),
    }
}

fn offered() -> Vec<Class> {
    let data = CombatData::embedded();
    Class::ALL
        .into_iter()
        .filter(|&class| data.is_offered(class))
        .collect()
}

fn zone(class: Class) -> Arena {
    Arena::testing_zone(floor(), class, HOME, 0).expect("a zone")
}

fn dummy(arena: &mut Arena, x: i32, z: i32) -> usize {
    arena
        .place_unit(false, Class::DEFAULT, Position { x, z }, HALF_TURN)
        .expect("a dummy")
}

fn idle(arena: &mut Arena, ticks: usize) {
    for _ in 0..ticks {
        arena.advance(&[]);
    }
}

#[test]
fn every_cheat_is_refused_outside_the_testing_zone() {
    let spell = class_kit(Class::DEFAULT).spells[0];
    for mut arena in [
        Arena::hub(),
        Arena::practice(crate::map::fixture(), 1).unwrap(),
    ] {
        if arena.rules() == Rules::Hub {
            arena.join().expect("a player");
        }
        let before = arena.clone();
        for actor in 0..arena.fighters().len() {
            assert_eq!(arena.cheats(actor), None);
            assert!(!arena.set_cheats(actor, sandbox::Cheats::default()));
            assert!(!arena.teleport(actor, Position { x: 1_000, z: 1_000 }));
            assert!(!arena.set_health(actor, 50));
            assert!(!arena.turn(actor, 1));
            assert!(!arena.set_resource(actor, 0, 100));
            assert!(!arena.reset_cooldowns(actor));
            assert!(!arena.refresh_unit(actor));
            assert!(!arena.apply_aura(actor, actor, spell, 0));
            assert!(!arena.clear_auras(actor));
            assert_eq!(arena.remove_unit(actor), None);
        }
        assert_eq!(arena.place_unit(false, Class::DEFAULT, HOME, 0), None);
        assert_eq!(arena, before);
    }
}

#[test]
fn practice_units_act_in_the_zone_and_only_there() {
    let mut arena = zone(Class::DEFAULT);
    let unit = dummy(&mut arena, 0, 0);
    let mut inputs = [ActorInput::default(); 2];
    inputs[unit].movement = Some(Axes { x: 127, z: 0 });
    let from = arena.fighters()[unit].position;
    arena.advance(&inputs);
    assert!(arena.fighters()[unit].position.x > from.x);
    // Held, it is a post again: no step, and the command is refused.
    assert!(arena.set_cheats(
        unit,
        sandbox::Cheats {
            held: true,
            ..Default::default()
        }
    ));
    let events = arena.advance(&inputs);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::Rejected { actor, reason: Rejection::InvalidActor } if *actor == unit
    )));
    assert_eq!(arena.fighters()[unit].position, from);
    // A hub world's own training enemy never takes a command.
    let mut hub = Arena::hub();
    let post = hub.fighters()[0].position;
    inputs[0].movement = Some(Axes { x: 127, z: 0 });
    hub.advance(&inputs[..1]);
    assert_eq!(hub.fighters()[0].position, post);
}

#[test]
fn switches_keep_what_they_say() {
    let mut arena = zone(Class::DEFAULT);
    let unit = dummy(&mut arena, 0, 0);
    assert!(arena.set_cheats(
        0,
        sandbox::Cheats {
            unhurt: true,
            endless: true,
            ready: true,
            combat: Some(true),
            ..Default::default()
        }
    ));
    arena.fighters[0].health = 0;
    arena.fighters[0].cooldowns.fill(90);
    idle(&mut arena, 1);
    let player = &arena.fighters()[0];
    // Unhurt keeps the last health, then fills it.
    assert_eq!(player.health, player.max_health());
    assert!(player.cooldowns.iter().all(|&left| left == 0));
    assert!(player.tempo.in_combat());
    for (value, kit) in player
        .resources
        .as_slice()
        .iter()
        .zip(&class_kit(player.class).resources)
    {
        assert_eq!(*value, kit.max);
    }
    // A post rests at its own share of health.
    assert!(arena.set_cheats(
        unit,
        sandbox::Cheats {
            rest_health: Some(1_234),
            ..Default::default()
        }
    ));
    idle(&mut arena, 1);
    assert_eq!(arena.fighters()[unit].health, 1_234);
    // Exact values, within the class's own limits.
    arena.set_cheats(0, sandbox::Cheats::default());
    assert!(arena.set_health(0, 777) && arena.set_resource(0, 0, 7));
    assert_eq!(arena.fighters()[0].health, 777);
    assert_eq!(arena.fighters()[0].resources.as_slice()[0], 7);
    assert!(arena.set_health(0, u32::MAX) && arena.set_resource(0, 0, u32::MAX));
    let player = &arena.fighters()[0];
    assert_eq!(player.health, player.max_health());
    assert_eq!(
        player.resources.as_slice()[0],
        class_kit(player.class).resources[0].max
    );
    assert!(!arena.set_resource(0, 99, 1));
}

#[test]
fn pace_scales_a_walk() {
    let walk = |percent| {
        let mut arena = zone(Class::DEFAULT);
        arena.set_cheats(
            0,
            sandbox::Cheats {
                pace_percent: percent,
                ..Default::default()
            },
        );
        for _ in 0..30 {
            arena.advance(&[ActorInput {
                movement: Some(Axes { x: 0, z: -127 }),
                facing: Some(0),
                ..Default::default()
            }]);
        }
        HOME.z - arena.fighters()[0].position.z
    };
    let base = walk(100);
    assert!(base > 0);
    assert!((walk(200) - 2 * base).abs() <= 30, "{base}");
    assert!((walk(50) - base / 2).abs() <= 30, "{base}");
}

#[test]
fn teleport_stands_a_unit_on_open_floor_only() {
    let mut layout = floor();
    layout.blocks.push(crate::map::Block {
        rect: crate::map::Rect {
            min: Position { x: 5_000, z: 0 },
            max: Position { x: 9_000, z: 4_000 },
        },
        top: 800,
        hides: false,
    });
    let mut arena = Arena::testing_zone(layout, Class::DEFAULT, HOME, 0).unwrap();
    assert!(!arena.teleport(0, Position { x: 61_000, z: 0 }));
    assert!(arena.teleport(
        0,
        Position {
            x: -20_000,
            z: 3_000
        }
    ));
    assert_eq!(
        arena.fighters()[0].position,
        Position {
            x: -20_000,
            z: 3_000
        }
    );
    // Onto a ledge: on its top, and it stays there.
    assert!(arena.teleport(0, Position { x: 7_000, z: 2_000 }));
    idle(&mut arena, 5);
    assert_eq!(arena.fighters()[0].height, 800);
}

#[test]
fn every_offered_aura_lands_and_runs_out() {
    for class in offered() {
        let mut arena = zone(class);
        let unit = dummy(&mut arena, 0, 0);
        for choice in sandbox::aura_choices(class) {
            let name = choice.spell.spell().name;
            assert!(
                arena.apply_aura(unit, 0, choice.spell, choice.effect),
                "{name}"
            );
            assert!(arena.fighters()[unit].auras.is_valid(2), "{name}");
            idle(&mut arena, 2);
            assert!(arena.clear_auras(unit));
        }
    }
}

#[test]
fn a_removed_unit_leaves_its_place_and_aims_end() {
    let mut arena = zone(Class::DEFAULT);
    let unit = dummy(&mut arena, 0, 0);
    arena.fighters[0].engaged = Some(Engaged {
        actor: unit,
        chosen: true,
    });
    assert_eq!(arena.remove_unit(0), None, "never the player");
    assert!(arena.remove_unit(unit).is_some());
    assert_eq!(arena.slots()[unit].occupant, Occupant::Vacant);
    assert_eq!(arena.fighters()[0].engaged, None);
    // The next unit takes the place, with switches of its own.
    assert_eq!(dummy(&mut arena, 3_000, 0), unit);
    assert_eq!(arena.cheats(unit), Some(sandbox::Cheats::default()));
}

#[test]
fn a_summon_in_a_removed_units_place_has_none_of_its_switches() {
    let mut arena = zone(Class::TestMelee);
    let unit = dummy(&mut arena, 0, 0);
    let unhurt = sandbox::Cheats {
        unhurt: true,
        ..Default::default()
    };
    assert!(arena.set_cheats(unit, unhurt));
    assert!(arena.remove_unit(unit).is_some());
    let raise = SpellId::named("test_raise");
    let raised = |arena: &mut Arena| {
        arena.fighters[0].gcd_remaining = 0;
        arena.fighters[0].cooldowns[raise.index()] = 0;
        let cast = CastAction::Cast {
            spell: raise,
            target: None,
        };
        let mut events = arena.advance(&[ActorInput {
            action: Some(cast),
            ..Default::default()
        }]);
        for _ in 0..raise.spell().cast_ticks {
            events.extend(arena.advance(&[]));
        }
        let summoned = events.iter().find_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        });
        summoned.unwrap_or_else(|| panic!("nothing raised: {events:?}"))
    };
    assert_eq!(raised(&mut arena), unit);
    assert_eq!(arena.cheats(unit), Some(sandbox::Cheats::default()));
    assert!(!arena.never_falls(unit));
    arena.fighters[unit].health = 5;
    idle(&mut arena, 1);
    assert!(arena.fighters()[unit].health < arena.fighters()[unit].max_health());
}

/// Every area spell that strikes at once of the offered classes, cast for real among a
/// ring of units: its damage lands on exactly the units the preview named.
#[test]
fn a_preview_names_exactly_who_the_cast_reaches() {
    let mut checked = 0;
    // The test kit too: it has a cone, a line and a circle that only harm.
    for class in offered().into_iter().chain([Class::TestMelee]) {
        for &spell in &class_kit(class).spells {
            let def = spell.spell();
            let Some(area) = def.area.as_ref() else {
                continue;
            };
            let harms = def
                .effects
                .iter()
                .any(|effect| matches!(effect, SpellEffect::Damage { .. }));
            if !harms
                || area.affects != crate::area::Side::Enemies
                || area.lingers()
                || def.channel.is_some()
            {
                continue;
            }
            let mut arena = zone(class);
            for step in 0..12 {
                let turn = f64::from(step) * std::f64::consts::TAU / 12.0;
                let reach = 2_000.0 + f64::from(step % 4) * 2_500.0;
                dummy(
                    &mut arena,
                    HOME.x + (turn.sin() * reach) as i32,
                    HOME.z + (turn.cos() * reach) as i32,
                );
            }
            arena.set_cheats(
                0,
                sandbox::Cheats {
                    endless: true,
                    ready: true,
                    ..Default::default()
                },
            );
            let target =
                (!spell.targets_ground() && matches!(def.target, SpellTarget::Enemy)).then_some(6);
            let point = spell.targets_ground().then_some(Position {
                x: 0,
                z: HOME.z - 4_000,
            });
            let preview = arena.preview(0, spell, target, point).unwrap();
            let action = match point {
                Some(point) => CastAction::CastAt {
                    spell,
                    point,
                    turn: 0,
                },
                None => CastAction::Cast { spell, target },
            };
            let mut events = arena.advance(&[ActorInput {
                action: Some(action),
                ..Default::default()
            }]);
            for _ in 0..def.cast_ticks {
                events.extend(arena.advance(&[]));
            }
            if !events
                .iter()
                .any(|event| matches!(event, ArenaEvent::CastCompleted { actor: 0, .. }))
            {
                continue;
            }
            let mut hit: Vec<usize> = events
                .iter()
                .filter_map(|event| match event {
                    ArenaEvent::Hit { target, source, .. } if source.spell() == Some(spell) => {
                        Some(*target)
                    }
                    _ => None,
                })
                .collect();
            hit.sort_unstable();
            hit.dedup();
            let mut seen = preview.units.clone();
            seen.sort_unstable();
            assert_eq!(hit, seen, "{}", def.name);
            checked += 1;
        }
    }
    assert!(checked >= 3, "only {checked} spells were cast");
}
