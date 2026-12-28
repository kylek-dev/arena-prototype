use crate::controls::{Input, update_movement};
use crate::orbit::Orbit;
use crate::practice::Practice;
use bevy::prelude::*;

#[test]
fn releasing_free_look_preserves_walking_heading_and_view() {
    let mut practice = Practice {
        facing: 0.7,
        ..default()
    };
    let mut orbit = Orbit {
        yaw: -1.2,
        ..default()
    };
    let input = Input {
        z: -1.0,
        ..default()
    };
    update_movement(&mut practice, &orbit, &input);
    let movement = practice.movement;
    orbit.yaw = -2.0;
    update_movement(&mut practice, &orbit, &input);
    for _ in 0..3 {
        update_movement(&mut practice, &orbit, &input);
        assert_eq!(practice.facing, 0.7);
        assert_eq!(practice.movement, movement);
        assert_eq!(orbit.yaw, -2.0);
    }
}

#[test]
fn movement_after_camera_orbit_and_stopping_uses_character_heading() {
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    let orbit = Orbit {
        yaw: 1.0,
        ..default()
    };
    let mut input = Input {
        z: -1.0,
        ..default()
    };
    update_movement(&mut practice, &orbit, &input);
    input.z = 0.0;
    update_movement(&mut practice, &orbit, &input);
    assert_eq!(practice.movement, Vec2::ZERO);
    assert_eq!(practice.facing, 0.0);
    input.z = -1.0;
    update_movement(&mut practice, &orbit, &input);
    assert_eq!(practice.facing, 0.0);
    assert_eq!(practice.movement, Vec2::new(0.0, -1.0));
}

#[test]
fn steering_turns_character_and_subsequent_movement() {
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    let orbit = Orbit {
        yaw: 1.0,
        ..default()
    };
    let mut input = Input {
        z: -1.0,
        ..default()
    };
    update_movement(&mut practice, &orbit, &input);
    input.steer = true;
    update_movement(&mut practice, &orbit, &input);
    assert_eq!(practice.facing, orbit.yaw);
    input.steer = false;
    update_movement(&mut practice, &orbit, &input);
    assert!((practice.facing - orbit.yaw).abs() < 0.0001);
}

#[test]
fn wasd_strafes_and_backs_up_without_turning_at_any_heading() {
    for facing in [0.0, 0.7, -2.0] {
        for (x, z) in [
            (-1.0, 0.0),
            (1.0, 0.0),
            (0.0, -1.0),
            (0.0, 1.0),
            (1.0, -1.0),
        ] {
            let mut practice = Practice {
                facing,
                ..default()
            };
            let orbit = Orbit {
                yaw: 2.5,
                ..default()
            };
            let input = Input { x, z, ..default() };
            let expected =
                Quat::from_rotation_y(facing) * Vec3::new(x, 0.0, z).clamp_length_max(1.0);
            for _ in 0..3 {
                update_movement(&mut practice, &orbit, &input);
                assert_eq!(practice.facing, facing);
                assert_eq!(practice.movement, Vec2::new(expected.x, expected.z));
                assert!(practice.movement.length() <= 1.0001);
            }
        }
    }
}
