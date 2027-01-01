use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{
    ActorInput, Arena, ArenaCommand, ArenaEvent, BufferedCast, Source, attack_cooldown,
    attack_damage, attack_range,
};
use arena_sim::classes::Class;
use arena_sim::spells::SpellId;
use arena_sim::stats::StatPoints;
use bevy::prelude::*;

use crate::controls::fields::cast_buffer_ticks;
use crate::fighters::{binary_angle, fighter_world, world};
use crate::network::receive::Net;
use crate::orbit::Orbit;
use crate::practice::events::apply_practice_events;
use crate::practice::feedback::rejection_feedback;
use crate::practice::{Practice, restart, simulate};
use crate::publish::round_result_json;
use crate::publish::spells::attack_status;
use crate::publish::units::write_buffered_cast_json;
use crate::spell_vfx;
use crate::test_rounds::PULSE;

#[test]
fn the_cast_buffer_setting_becomes_capped_ticks_and_holds_a_practice_cast() {
    assert_eq!(cast_buffer_ticks(Some(400.0)), Some(12));
    assert_eq!(
        cast_buffer_ticks(Some(150.0)),
        Some(5),
        "4.5 ticks round up"
    );
    assert_eq!(cast_buffer_ticks(Some(0.0)), Some(0));
    assert_eq!(
        cast_buffer_ticks(Some(5_000.0)),
        Some(arena_sim::arena::max_cast_buffer_ticks())
    );
    for bad in [None, Some(-1.0), Some(f64::NAN), Some(f64::INFINITY)] {
        assert_eq!(cast_buffer_ticks(bad), None);
    }
    let mut json = String::new();
    write_buffered_cast_json(&mut json, None);
    write_buffered_cast_json(
        &mut json,
        Some(BufferedCast {
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            point: None,
            turn: 0,
        }),
    );
    assert_eq!(json, r#"null"rift_bolt""#);

    // Practice: a second Mend on self pressed 12 ticks before the first
    // lands is held, not rejected.
    let mut app = App::new();
    app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .init_resource::<Net>()
        .add_systems(FixedUpdate, simulate);
    {
        let mut practice = app.world_mut().resource_mut::<Practice>();
        practice.cast_buffer_ticks = 12;
        practice.cast = Some(SpellId::named("mend"));
    }
    app.world_mut().run_schedule(FixedUpdate);
    while app.world().resource::<Practice>().arena.fighters()[0]
        .active_cast
        .unwrap()
        .remaining_ticks
        > 13
    {
        app.world_mut().run_schedule(FixedUpdate);
    }
    app.world_mut().resource_mut::<Practice>().cast = Some(SpellId::named("mend"));
    app.world_mut().run_schedule(FixedUpdate);
    let practice = app.world().resource::<Practice>();
    assert_eq!(
        practice.arena.fighters()[0].buffered_cast,
        Some(BufferedCast {
            spell: SpellId::named("mend"),
            target: Some(0),
            point: None,
            turn: 0,
        })
    );
}

#[test]
fn stop_casting_cancels_the_active_cast_and_is_harmless_when_idle() {
    let mut app = App::new();
    app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .init_resource::<Net>()
        .add_systems(FixedUpdate, simulate);
    // Mend on self (no target needed); the pool is not spent at start.
    app.world_mut().resource_mut::<Practice>().cast = Some(SpellId::named("mend"));
    app.world_mut().run_schedule(FixedUpdate);
    app.world_mut().run_schedule(FixedUpdate);
    let practice = app.world().resource::<Practice>();
    assert!(practice.arena.fighters()[0].active_cast.is_some());
    let pool = practice.arena.fighters()[0].resources;

    app.world_mut().resource_mut::<Practice>().stop_cast = true;
    app.world_mut().run_schedule(FixedUpdate);
    let practice = app.world().resource::<Practice>();
    assert!(practice.arena.fighters()[0].active_cast.is_none());
    assert_eq!(practice.arena.fighters()[0].resources, pool);
    assert_eq!(practice.feedback, "Cast cancelled");
    assert!(!practice.stop_cast, "the press is consumed");

    // Stopping while idle is a quiet no-op.
    app.world_mut().resource_mut::<Practice>().stop_cast = true;
    app.world_mut().run_schedule(FixedUpdate);
    let practice = app.world().resource::<Practice>();
    assert_eq!(practice.feedback, "Cast cancelled");
    assert!(!practice.stop_cast);

    // A spell pressed on the same tick wins over the stop.
    {
        let mut practice = app.world_mut().resource_mut::<Practice>();
        practice.stop_cast = true;
        practice.cast = Some(SpellId::named("mend"));
    }
    for _ in 0..30 {
        app.world_mut().run_schedule(FixedUpdate);
        if app.world().resource::<Practice>().arena.fighters()[0]
            .active_cast
            .is_some()
        {
            break;
        }
        let mut practice = app.world_mut().resource_mut::<Practice>();
        practice.stop_cast = true;
        practice.cast = Some(SpellId::named("mend"));
    }
    assert!(
        app.world().resource::<Practice>().arena.fighters()[0]
            .active_cast
            .is_some()
    );
}

#[test]
fn a_defeated_player_is_told_so_while_the_round_goes_on() {
    // 2v2: the local player (actor 0) is down; everyone else stands.
    let layout = arena_map::colosseum().layout;
    let start = Arena::practice(layout.clone(), 2).unwrap();
    let mut fighters = start.fighters().to_vec();
    fighters[0].health = 0;
    let arena = Arena::restore(layout.clone(), 1, fighters.clone(), None).unwrap();
    assert_eq!(arena.result(), None);
    assert_eq!(attack_status(&arena, 1), "You are defeated");
    assert_eq!(
        rejection_feedback(arena_sim::arena::Rejection::InvalidActor),
        "You are defeated"
    );
    // Once the server decides the round, it is the round that is over.
    let over = Arena::restore(
        layout,
        1,
        fighters,
        Some(arena_sim::arena::RoundResult::Won { team: 1 }),
    )
    .unwrap();
    assert_eq!(attack_status(&over, 1), "Round complete");
    assert_eq!(round_result_json(None), "null");
    assert_eq!(
        round_result_json(Some(arena_sim::arena::RoundResult::Won { team: 0 })),
        "\"won\""
    );
    assert_eq!(
        round_result_json(Some(arena_sim::arena::RoundResult::Won { team: 1 })),
        "\"lost\""
    );
    assert_eq!(
        round_result_json(Some(arena_sim::arena::RoundResult::Draw)),
        "\"draw\""
    );
    assert_eq!(
        round_result_json(Some(arena_sim::arena::RoundResult::TimeLimitDraw)),
        "\"time_limit_draw\""
    );
    // Local practice keeps TimeLimitDraw feedback on subsequent idle ticks.
    let mut app = App::new();
    app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .init_resource::<Net>()
        .add_systems(FixedUpdate, simulate);
    {
        let mut practice = app.world_mut().resource_mut::<Practice>();
        practice.arena = practice.arena.clone().with_round_limit(1).unwrap();
    }
    app.world_mut().run_schedule(FixedUpdate);
    assert_eq!(
        app.world().resource::<Practice>().feedback,
        "Time's up · draw · reset to play again"
    );
    app.world_mut().run_schedule(FixedUpdate);
    assert_eq!(
        app.world().resource::<Practice>().feedback,
        "Time's up · draw · reset to play again"
    );
}

#[test]
fn simulate_sends_the_player_heading_as_authoritative_facing() {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    assert_eq!(binary_angle(0.0), 0);
    assert_eq!(binary_angle(FRAC_PI_2), 0x4000);
    assert_eq!(binary_angle(PI), 0x8000);
    assert_eq!(binary_angle(-FRAC_PI_2), 0xC000);
    assert_eq!(binary_angle(TAU), 0);
    assert_eq!(
        binary_angle(-0.000_001),
        0,
        "rounding wraps, never saturates"
    );
    let mut app = App::new();
    app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .init_resource::<Net>()
        .add_systems(FixedUpdate, simulate);
    app.world_mut().resource_mut::<Practice>().facing = -FRAC_PI_2;
    app.world_mut().run_schedule(FixedUpdate);
    let practice = app.world().resource::<Practice>();
    assert_eq!(practice.arena.fighters()[0].facing, 0xC000);
    // Opponents keep their rule-owned spawn heading.
    assert_eq!(practice.arena.fighters()[1].facing, 0x8000);
}

#[test]
fn lightning_fires_only_for_direct_hits_of_spells_whose_look_asks_for_it() {
    let lightning = |spell: SpellId| {
        spell_vfx::registry::Registry::embedded()
            .look(spell)
            .parts
            .beam
            .is_some()
    };
    let all = SpellId::all();
    assert!(
        all.iter().any(|&spell| lightning(spell)),
        "some spell draws the lightning"
    );
    for &spell in all {
        for source in [Source::Spell(spell), Source::Periodic(spell)] {
            let mut practice = Practice::new(&arena_map::colosseum(), 1);
            apply_practice_events(
                &mut practice,
                vec![ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage: 7,
                    source,
                    critical: false,
                }],
            );
            let drawn = source == Source::Spell(spell) && lightning(spell);
            assert_eq!(practice.zaps.len(), usize::from(drawn), "{source:?}");
            // The line and the number name the spell, whatever the amount.
            assert_eq!(practice.feedback, format!("{} hit", spell.spell().name));
            let entry = &practice.combat_text.entries[0];
            assert_eq!((entry.delta, entry.source), (-7, source));
        }
    }
    // No spell, no bolt, and a plain line.
    for source in [Source::AutoAttack, Source::Environment] {
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        apply_practice_events(
            &mut practice,
            vec![
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    damage: 7,
                    source,
                    critical: false,
                },
                ArenaEvent::Healed {
                    actor: 0,
                    target: 1,
                    amount: 3,
                    source,
                    critical: false,
                },
            ],
        );
        assert!(practice.zaps.is_empty());
        assert_eq!(practice.feedback, "Healed");
    }
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply_practice_events(
        &mut practice,
        vec![ArenaEvent::Healed {
            actor: 0,
            target: 1,
            amount: 3,
            source: Source::Periodic(SpellId::named("wellspring")),
            critical: false,
        }],
    );
    assert_eq!(
        practice.feedback,
        format!("{} healed", SpellId::named("wellspring").spell().name)
    );
}

#[test]
fn combat_numbers_come_from_successful_hits_not_attempts_and_reset_clears_them() {
    let mut app = App::new();
    app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .init_resource::<Net>()
        .add_systems(FixedUpdate, simulate);
    {
        let mut practice = app.world_mut().resource_mut::<Practice>();
        practice.selected = Some(1);
        practice.cast = Some(SpellId::named(PULSE));
    }
    app.world_mut().run_schedule(FixedUpdate);
    assert!(
        app.world()
            .resource::<Practice>()
            .combat_text
            .entries
            .is_empty()
    );
    {
        let mut practice = app.world_mut().resource_mut::<Practice>();
        let fighters = practice.arena.fighters();
        let gap = fighters[0].position.z - fighters[1].position.z;
        for _ in 0..(gap - attack_range()) / arena_sim::arena::MOVE_PER_TICK + 1 {
            practice.arena.step(&[ArenaCommand::Move {
                actor: 0,
                x: 0,
                z: -1000,
            }]);
        }
        practice.cast = Some(SpellId::named(PULSE));
    }
    app.world_mut().run_schedule(FixedUpdate);
    assert_eq!(
        app.world().resource::<Practice>().combat_text.entries[0].delta,
        -i64::from(arena_sim::arena::attack_damage())
    );
    app.world_mut().resource_mut::<Practice>().cast = Some(SpellId::named(PULSE));
    app.world_mut().run_schedule(FixedUpdate);
    assert_eq!(
        app.world().resource::<Practice>().combat_text.entries.len(),
        1
    );
    *app.world_mut().resource_mut::<Practice>() = Practice::new(&arena_map::colosseum(), 1);
    assert!(
        app.world()
            .resource::<Practice>()
            .combat_text
            .entries
            .is_empty()
    );
}

#[test]
fn a_target_that_dies_is_dropped_once_and_a_fallen_one_picked_later_stays() {
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    let fell = |practice: &mut Practice, actor: usize| {
        let mut fighters = practice.arena.fighters().to_vec();
        fighters[actor].health = 0;
        practice.arena =
            Arena::restore(practice.arena.layout().clone(), 1, fighters, None).unwrap();
    };
    practice.selected = Some(1);
    practice.drop_fallen_target();
    assert_eq!(practice.selected, Some(1));
    // Actor 1 falls: the target goes, once.
    fell(&mut practice, 1);
    practice.drop_fallen_target();
    assert_eq!(practice.selected, None);
    // Picked again on purpose, the fallen unit stays the target.
    practice.selected = Some(1);
    for _ in 0..3 {
        practice.drop_fallen_target();
        assert_eq!(practice.selected, Some(1));
    }
    // Switching from a standing target to a fallen one keeps it too.
    practice.selected = Some(0);
    practice.drop_fallen_target();
    practice.selected = Some(1);
    practice.drop_fallen_target();
    assert_eq!(practice.selected, Some(1));
    // A standing target that falls later is dropped.
    practice.selected = Some(3);
    practice.drop_fallen_target();
    fell(&mut practice, 3);
    practice.drop_fallen_target();
    assert_eq!(practice.selected, None);
}

#[test]
fn every_team_size_spawns_both_teams_facing_each_other() {
    for size in 1..=3 {
        let practice = Practice::new(&arena_map::colosseum(), size);
        let fighters = practice.arena.fighters();
        assert_eq!(practice.facing, practice.facings[0]);
        for (actor, fighter) in fighters.iter().enumerate() {
            // Models look down their local −Z.
            let forward = Quat::from_rotation_y(practice.facings[actor]) * Vec3::NEG_Z;
            for (other, opponent) in fighters.iter().enumerate() {
                if other % 2 != actor % 2 {
                    let toward = world(opponent.position) - world(fighter.position);
                    assert!(forward.dot(toward.normalize()) > 0.8, "{actor}->{other}");
                }
            }
        }
    }
}

#[test]
fn practice_plays_the_chosen_class_and_the_default_class_otherwise() {
    // The player (actor 0) plays the chosen class; everyone else, the
    // practice opponents included, the player default (ADR 0128, slice
    // 4.1).
    for size in 1..=3 {
        let practice = Practice::playing(
            &arena_map::colosseum(),
            size,
            Class::Nightblade,
            StatPoints::NONE,
        );
        let classes: Vec<Class> = practice.arena.fighters().iter().map(|f| f.class).collect();
        assert_eq!(classes[0], Class::Nightblade);
        assert!(
            classes[1..]
                .iter()
                .all(|&class| class == Class::PLAYER_DEFAULT)
        );
        assert_eq!(practice.player_class, Class::Nightblade);
    }
    // A class practice does not offer (a test fixture, the test class
    // kept for custom matches, or one in development) falls back to
    // the player default.
    let fixture = Practice::playing(
        &arena_map::colosseum(),
        1,
        Class::TestMelee,
        StatPoints::NONE,
    );
    assert_eq!(fixture.arena.fighters()[0].class, Class::PLAYER_DEFAULT);
    assert!(
        Practice::default()
            .arena
            .fighters()
            .iter()
            .all(|f| f.class == Class::PLAYER_DEFAULT)
    );
    let test = Practice::playing(&arena_map::colosseum(), 1, Class::Test, StatPoints::NONE);
    assert_eq!(test.arena.fighters()[0].class, Class::PLAYER_DEFAULT);
    assert!(test.arena.fighters().iter().all(|f| f.class != Class::Test));
    if let Some(unplayable) = Class::ALL
        .into_iter()
        .find(|&class| !arena_sim::spells::class_kit(class).playable)
    {
        let practice = Practice::playing(&arena_map::colosseum(), 1, unplayable, StatPoints::NONE);
        assert_eq!(practice.arena.fighters()[0].class, Class::PLAYER_DEFAULT);
    }
    // A restart keeps the round's class.
    let mut practice = Practice::playing(
        &arena_map::colosseum(),
        1,
        Class::Gladiator,
        StatPoints::NONE,
    );
    let mut orbit = Orbit::default();
    restart(&mut practice, &mut orbit, &arena_map::colosseum(), 2);
    assert_eq!(practice.arena.fighters()[0].class, Class::Gladiator);
    assert_eq!(practice.arena.fighters().len(), 4);
}

#[test]
fn practice_plays_the_chosen_stat_points_at_once_and_keeps_them() {
    let stats = StatPoints {
        cast_speed: 20,
        crit: 4,
        defense: 6,
        ruin: 0,
    };
    let map = arena_map::colosseum();
    let seats = |practice: &Practice| -> Vec<StatPoints> {
        practice.arena.fighters().iter().map(|f| f.stats).collect()
    };
    // Until the page names a build, the default one; the opponents have
    // no points.
    let mut practice = Practice::default();
    assert_eq!(
        seats(&practice),
        [StatPoints::default_build(), StatPoints::NONE]
    );
    // Mid-round, without restarting it.
    practice.arena.advance(&[ActorInput::default(); 2]);
    let tick = practice.arena.tick();
    practice.set_player_stats(stats);
    assert_eq!(practice.arena.tick(), tick);
    assert_eq!(seats(&practice), [stats, StatPoints::NONE]);
    // One over the budget changes nothing.
    practice.set_player_stats(StatPoints {
        cast_speed: u8::MAX,
        ..StatPoints::NONE
    });
    assert_eq!(practice.player_stats, stats);
    assert_eq!(seats(&practice)[0], stats);
    // A restart, another class or size included, keeps them.
    practice.player_class = Class::Nightblade;
    restart(&mut practice, &mut Orbit::default(), &map, 2);
    assert_eq!(practice.arena.fighters()[0].class, Class::Nightblade);
    assert_eq!(seats(&practice)[0], stats);
    assert!(seats(&practice)[1..].iter().all(|&s| s == StatPoints::NONE));
}

#[test]
fn queued_jump_drains_once_and_presentation_uses_rule_height() {
    let mut app = App::new();
    app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .init_resource::<Net>()
        .add_systems(FixedUpdate, simulate);
    {
        let mut practice = app.world_mut().resource_mut::<Practice>();
        practice.movement = Vec2::new(0.0, -1.0);
        practice.jump = true;
    }
    app.world_mut().run_schedule(FixedUpdate);
    let practice = app.world().resource::<Practice>();
    assert!(!practice.jump);
    let fighter = practice.arena.fighters()[0].clone();
    assert_eq!(fighter.height, arena_sim::arena::JUMP_SPEED);
    assert_eq!(fighter_world(&fighter).y, fighter.height as f32 / 1000.0);
    assert_eq!(practice.previous[0].y, 0.0);
    app.world_mut().resource_mut::<Practice>().movement = Vec2::ZERO;
    app.world_mut().run_schedule(FixedUpdate);
    let practice = app.world().resource::<Practice>();
    assert_eq!(
        practice.arena.fighters()[0].position.z,
        fighter.position.z - arena_sim::arena::MOVE_PER_TICK
    );
    assert!(practice.previous[0].y > 0.0);
}

#[test]
fn pulse_presentation_metadata_matches_the_practice_rules() {
    let health = arena_sim::arena::max_health(arena_sim::classes::Class::DEFAULT);
    // 20 Pulses fell a fighter since the user cut Pulse to 1,500
    // (2026-12-13; 4 at 7,500).
    assert_eq!(health.div_ceil(attack_damage()), 20);
    assert_eq!(attack_range() / 1000, 6);
    assert_eq!(attack_cooldown() as f64 / TICKS_PER_SECOND as f64, 1.0);
}
