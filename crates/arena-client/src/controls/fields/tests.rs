use arena_sim::classes::Class;
use arena_sim::stats::StatPoints;
use bevy::prelude::*;

use crate::controls::fields::{
    cast_target_field, focus_cursor, practice_class_field, practice_stats_fields,
};
use crate::fighters::MAX_ACTORS;

#[test]
fn focus_click_coordinates_must_be_finite_and_nonnegative() {
    assert_eq!(focus_cursor(25.0, 40.0), Some(Vec2::new(25.0, 40.0)));
    for (x, y) in [
        (-1.0, 0.0),
        (0.0, -1.0),
        (f32::NAN, 1.0),
        (1.0, f32::INFINITY),
    ] {
        assert_eq!(focus_cursor(x, y), None);
    }
}

#[test]
fn the_practice_stats_fields_are_four_whole_numbers_within_the_budget() {
    let fields =
        |a: f64, b: f64, c: f64| practice_stats_fields([Some(a), Some(b), Some(c), Some(4.0)]);
    assert_eq!(
        fields(1.0, 2.0, 3.0),
        Some(StatPoints {
            cast_speed: 1,
            crit: 2,
            defense: 3,
            ruin: 4
        })
    );
    assert_eq!(
        practice_stats_fields([Some(0.0); 4]),
        Some(StatPoints::NONE)
    );
    // An older shell sends none; a page without a choice sends -1.
    assert_eq!(practice_stats_fields([None; 4]), None);
    assert_eq!(
        practice_stats_fields([Some(1.0), Some(1.0), Some(1.0), None]),
        None
    );
    for (a, b, c) in [
        (-1.0, -1.0, -1.0),
        (1.5, 0.0, 0.0),
        (f64::NAN, 0.0, 0.0),
        (256.0, 0.0, 0.0),
        (255.0, 255.0, 255.0),
    ] {
        assert_eq!(fields(a, b, c), None);
    }
}

#[test]
fn the_practice_class_field_is_a_class_index_plus_one() {
    let gladiator = f64::from(Class::Gladiator.index()) + 1.0;
    assert_eq!(
        practice_class_field(Some(gladiator)),
        Some(Class::Gladiator)
    );
    let last = Class::ALL.len() as f64;
    assert_eq!(
        practice_class_field(Some(last)),
        Some(Class::ALL[Class::ALL.len() - 1])
    );
    for value in [
        None,
        Some(0.0),
        Some(-1.0),
        Some(1.5),
        Some(last + 1.0),
        Some(f64::NAN),
    ] {
        assert_eq!(practice_class_field(value), None, "{value:?}");
    }
}

#[test]
fn input_field_26_names_an_actor_or_nothing() {
    assert_eq!(cast_target_field(Some(3.0)), Some(3));
    assert_eq!(cast_target_field(Some(0.0)), Some(0));
    // Older shells, none, and nonsense: the selection.
    assert_eq!(cast_target_field(None), None);
    assert_eq!(cast_target_field(Some(-1.0)), None);
    assert_eq!(cast_target_field(Some(1.5)), None);
    assert_eq!(cast_target_field(Some(f64::NAN)), None);
    assert_eq!(cast_target_field(Some(MAX_ACTORS as f64)), None);
}
