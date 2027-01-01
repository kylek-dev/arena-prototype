use arena_sim::arena::{Arena, Combatant};
use bevy::prelude::*;

use crate::controls::Input;
use crate::fighters::{
    FighterVisual, STARTING_VISUALS, SUMMON_SCALE, fighter_world, grow_fighter_visuals, present,
};
use crate::network::receive::Net;
use crate::orbit::{Orbit, SpectatorCamera};
use crate::practice::Practice;
use crate::targeting::{unit_tag_string, update_selection};
use crate::{animation, appearance, camera, graphics, startup, stature, textures};

#[test]
fn fighter_visuals_grow_only_when_a_world_has_more_fighters() {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<Image>>()
        .insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .add_systems(Update, grow_fighter_visuals);
    let meshes = {
        let mut assets = app.world_mut().resource_mut::<Assets<Mesh>>();
        graphics::CharacterMeshes::new(&mut assets)
    };
    let painted = {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        textures::PaintedTextures::new(&mut images)
    };
    app.insert_resource(meshes).insert_resource(painted);
    for index in 0..STARTING_VISUALS {
        app.world_mut()
            .spawn((FighterVisual(index), Transform::default()));
    }
    let count = |app: &mut App| {
        app.world_mut()
            .query::<&FighterVisual>()
            .iter(app.world())
            .count()
    };
    // Practice (a 1v1) builds nothing more.
    app.update();
    assert_eq!(count(&mut app), STARTING_VISUALS);
    // A world of four training enemies, four healing dummies, the tank
    // dummy and six players needs fifteen.
    let mut world = Arena::hub();
    for _ in 0..6 {
        world.join().unwrap();
    }
    app.world_mut().resource_mut::<Practice>().arena = world;
    app.update();
    assert_eq!(count(&mut app), 15);
    app.update();
    assert_eq!(count(&mut app), 15, "built once");
}

#[test]
fn practice_rosters_present_all_active_actors_and_hide_unused_models() {
    let mut app = App::new();
    app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .init_resource::<Orbit>()
        .init_resource::<SpectatorCamera>()
        .init_resource::<appearance::Preview>()
        .init_resource::<stature::Statures>()
        .init_resource::<Time>()
        .init_resource::<Time<Fixed>>()
        .init_resource::<startup::State>()
        .add_systems(Update, (present, animation::animate).chain())
        .init_resource::<animation::Settings>();
    let visuals: Vec<_> = (0..6)
        .map(|actor| {
            app.world_mut()
                .spawn((
                    FighterVisual(actor),
                    Transform::default(),
                    Visibility::default(),
                ))
                .id()
        })
        .collect();
    for size in [1, 2, 3, 1] {
        *app.world_mut().resource_mut::<Practice>() = Practice::new(&arena_map::colosseum(), size);
        for actor in 0..size * 2 {
            update_selection(
                &mut app.world_mut().resource_mut::<Practice>(),
                &Input {
                    select_actor: Some(actor),
                    ..default()
                },
            );
            assert_eq!(app.world().resource::<Practice>().selected, Some(actor));
        }
        update_selection(
            &mut app.world_mut().resource_mut::<Practice>(),
            &Input {
                select_actor: Some(6),
                ..default()
            },
        );
        assert_eq!(
            app.world().resource::<Practice>().selected,
            Some(size * 2 - 1)
        );
        app.world_mut().run_schedule(Update);
        for (actor, entity) in visuals.iter().enumerate() {
            assert_eq!(
                *app.world().get::<Visibility>(*entity).unwrap(),
                if actor < size * 2 {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                }
            );
            if actor < size * 2 {
                assert_eq!(
                    app.world().get::<Transform>(*entity).unwrap().translation,
                    fighter_world(&app.world().resource::<Practice>().arena.fighters()[actor])
                );
            }
        }
        assert_eq!(unit_tag_string(0), "Player");
        for actor in 1..size * 2 {
            assert_eq!(
                unit_tag_string(actor),
                if actor.is_multiple_of(2) {
                    format!("Team{}", actor / 2)
                } else {
                    format!("Opponent{}", actor / 2 + 1)
                }
            );
        }
    }
}

#[test]
fn presentation_retracts_and_recovers_without_changing_requested_zoom() {
    let mut app = App::new();
    app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .init_resource::<Net>()
        .init_resource::<SpectatorCamera>()
        .insert_resource(Orbit {
            pitch: 0.0,
            ..default()
        })
        .init_resource::<Time>()
        .init_resource::<Time<Fixed>>()
        .init_resource::<startup::State>()
        .init_resource::<appearance::Preview>()
        .init_resource::<stature::Statures>()
        .add_systems(Update, present);
    let focus = app.world().resource::<Practice>().previous[0] + Vec3::Y;
    let camera = app
        .world_mut()
        .spawn((Camera::default(), Transform::default()))
        .id();
    let blocker = app
        .world_mut()
        .spawn(camera::solid_box(
            Transform::from_translation(focus + Vec3::Z * 13.0)
                .with_scale(Vec3::new(3.0, 4.0, 3.0)),
        ))
        .id();
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
    app.world_mut().run_schedule(Update);
    let eye = app.world().get::<Transform>(camera).unwrap();
    assert!((eye.translation.distance(focus) - 11.19).abs() < 1e-5);
    assert_eq!(app.world().resource::<Orbit>().distance, 13.0);

    app.world_mut().despawn(blocker);
    app.world_mut().run_schedule(Update);
    let recovering = app
        .world()
        .get::<Transform>(camera)
        .unwrap()
        .translation
        .distance(focus);
    assert!(recovering > 11.19 && recovering < 13.0);
    for _ in 0..180 {
        app.world_mut().run_schedule(Update);
    }
    assert!(
        (app.world()
            .get::<Transform>(camera)
            .unwrap()
            .translation
            .distance(focus)
            - 13.0)
            .abs()
            < 0.001
    );
    assert_eq!(app.world().resource::<Orbit>().distance, 13.0);
}

#[test]
fn a_shade_stands_as_tall_as_its_owner_and_other_summons_are_drawn_smaller() {
    use arena_sim::spells::SummonId;
    for (unit, size) in [
        ("umbral_shade", 1.0),
        // Its own model is as large as it was made (ADR 0230).
        ("test_ghoul", 1.0),
        ("rootbound_hound", SUMMON_SCALE),
    ] {
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        let mut fighters = practice.arena.fighters().to_vec();
        fighters.push(Combatant::summoned(
            SummonId::named(unit).unwrap(),
            0,
            fighters[0].class,
            (fighters[1].position, 0),
            0,
        ));
        let layout = practice.arena.layout().clone();
        practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
        let mut app = App::new();
        app.insert_resource(practice)
            .init_resource::<Net>()
            .init_resource::<SpectatorCamera>()
            .init_resource::<Orbit>()
            .init_resource::<Time>()
            .init_resource::<Time<Fixed>>()
            .init_resource::<startup::State>()
            .init_resource::<appearance::Preview>()
            .init_resource::<stature::Statures>()
            .add_systems(Update, present);
        let drawn = app
            .world_mut()
            .spawn((FighterVisual(2), Transform::default(), Visibility::Hidden))
            .id();
        app.world_mut().run_schedule(Update);
        let at = app.world().get::<Transform>(drawn).unwrap();
        assert_eq!(at.scale, Vec3::splat(size), "{unit}");
        assert_eq!(
            app.world().get::<Visibility>(drawn),
            Some(&Visibility::Inherited)
        );
    }
}

#[test]
fn first_person_sits_at_eye_level_hides_the_player_and_looks_along_the_boom() {
    let mut app = App::new();
    app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .init_resource::<Net>()
        .init_resource::<SpectatorCamera>()
        .insert_resource(Orbit {
            pitch: -0.4,
            distance: camera::zoom(6.0, -10.0),
            ..default()
        })
        .init_resource::<Time>()
        .init_resource::<Time<Fixed>>()
        .init_resource::<startup::State>()
        .init_resource::<appearance::Preview>()
        .init_resource::<stature::Statures>()
        .add_systems(Update, present);
    app.world_mut()
        .resource_mut::<stature::Statures>()
        .set(0, Some(1.73));
    let feet = app.world().resource::<Practice>().previous[0];
    let camera = app
        .world_mut()
        .spawn((Camera::default(), Transform::default()))
        .id();
    let player = app
        .world_mut()
        .spawn((
            FighterVisual(0),
            Transform::default(),
            Visibility::Inherited,
        ))
        .id();
    app.world_mut().run_schedule(Update);
    let eye = *app.world().get::<Transform>(camera).unwrap();
    assert!((eye.translation - (feet + Vec3::Y * camera::focus_height(0.0, 1.73))).length() < 1e-5);
    // The eyes of the body followed: a woman's, 1.73 m tall.
    assert!((eye.translation.y - feet.y - 1.73 * 0.92).abs() < 1e-4);
    let direction = Vec3::new(0.0, (-0.4f32).sin(), (-0.4f32).cos());
    assert!(eye.forward().dot(-direction) > 0.9999);
    assert_eq!(
        app.world().get::<Visibility>(player),
        Some(&Visibility::Hidden)
    );
}
