//! The camera's field of view (the Graphics "Field of view" setting): the
//! player's angle across a 16:9 screen, held as the vertical angle it makes
//! there, so a wider screen sees more at the sides and a narrower one less
//! ("Hor+"). The widest it goes, and the default until the player chooses,
//! is 90° across (about 59° up and down; Bevy's own default, 45° up and
//! down, is about 73° across).

use bevy::prelude::*;

/// Degrees across a 16:9 screen with nothing chosen. Must match the page's
/// `FIELD_OF_VIEW` (`web/src/domain/graphics.ts`).
pub const DEFAULT_DEGREES: f32 = 90.0;
/// The narrowest the setting goes.
pub const MIN_DEGREES: f32 = 50.0;
/// The widest the setting goes.
pub const MAX_DEGREES: f32 = 90.0;

/// The vertical field of view, in radians, for `degrees` across a 16:9
/// screen: the default when nothing (or nothing finite) is sent, clamped to
/// the setting's range.
pub fn vertical(degrees: Option<f64>) -> f32 {
    let across = degrees
        .filter(|value| value.is_finite())
        .map_or(DEFAULT_DEGREES, |value| value as f32)
        .clamp(MIN_DEGREES, MAX_DEGREES);
    2.0 * ((across.to_radians() / 2.0).tan() * 9.0 / 16.0).atan()
}

pub(crate) struct FieldOfViewPlugin;

impl Plugin for FieldOfViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, follow_setting);
    }
}

/// Gives the game's camera the setting's angle, touching it only when the
/// setting changes.
fn follow_setting(mut cameras: Query<&mut Projection, With<Camera3d>>) {
    let fov = vertical(crate::platform::read_field_of_view());
    for mut projection in &mut cameras {
        if let Projection::Perspective(current) = projection.as_ref()
            && (current.fov - fov).abs() > 1e-5
            && let Projection::Perspective(perspective) = projection.as_mut()
        {
            perspective.fov = fov;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn across_16_9(vertical: f32) -> f32 {
        (2.0 * ((vertical / 2.0).tan() * 16.0 / 9.0).atan()).to_degrees()
    }

    #[test]
    fn the_setting_is_the_angle_across_a_16_9_screen() {
        for degrees in [50.0, 75.0, 90.0] {
            assert!((across_16_9(vertical(Some(degrees))) - degrees as f32).abs() < 1e-3);
        }
        // 90° across is about 59° up and down.
        assert!((vertical(None).to_degrees() - 58.72).abs() < 0.01);
    }

    #[test]
    fn nothing_or_nonsense_is_the_default_and_the_range_holds() {
        assert_eq!(vertical(None), vertical(Some(90.0)));
        assert_eq!(vertical(Some(f64::NAN)), vertical(Some(90.0)));
        assert_eq!(vertical(Some(10.0)), vertical(Some(50.0)));
        assert_eq!(vertical(Some(170.0)), vertical(Some(90.0)));
    }
}
