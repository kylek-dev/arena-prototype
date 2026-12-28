use crate::orbit::{SpectatorCamera, preview_camera};
use crate::{appearance, camera};
use bevy::prelude::*;

#[test]
fn preview_camera_faces_the_character_and_zooms_to_the_face() {
    let feet = Vec3::new(2.0, 0.0, -3.0);
    let mut preview = appearance::Preview::from_values(Some(1.0), Some(0.0), Some(0.0), None);
    let body = preview_camera(feet, 0.0, (&preview, 1.0), &[]);
    // Facing 0 looks down -Z, so the front view sits on -Z of the player.
    assert!(body.translation.z < feet.z - 3.0);
    assert!(body.forward().z > 0.9);
    preview.shown_zoom = 1.0;
    let face = preview_camera(feet, 0.0, (&preview, 1.0), &[]);
    assert!(face.translation.distance(feet) < body.translation.distance(feet));
    assert!(face.translation.y > body.translation.y);
    // Turning the preview walks the eye around the player.
    preview.yaw = std::f32::consts::PI;
    let back = preview_camera(feet, 0.0, (&preview, 1.0), &[]);
    assert!(back.translation.z > feet.z);
    // Pitch raises the eye above the focus to look down, or lowers it.
    preview.yaw = 0.0;
    let focus = feet + Vec3::Y * preview.framing(1.0).0;
    preview.pitch = 1.0;
    let above = preview_camera(feet, 0.0, (&preview, 1.0), &[]);
    // (Zoomed to the face: a 0.95 m boom, lifted by sin 1.0 of it.)
    assert!(above.translation.y > focus.y + 0.7 && above.forward().y < -0.5);
    preview.pitch = -0.5;
    let below = preview_camera(feet, 0.0, (&preview, 1.0), &[]);
    assert!(below.translation.y < focus.y && below.forward().y > 0.2);
    preview.pitch = appearance::Preview::LEVEL_PITCH;
    // A wall right in front still leaves an arm's length to the face.
    let (_, wall) = camera::solid_wall(
        Transform::from_translation(feet + Vec3::new(0.0, 1.0, -0.8))
            .with_scale(Vec3::new(4.0, 4.0, 0.2)),
    );
    preview.yaw = 0.0;
    let close = preview_camera(feet, 0.0, (&preview, 1.0), &[wall]);
    assert!(
        (close
            .translation
            .distance(feet + Vec3::Y * preview.framing(1.0).0)
            - 0.6)
            .abs()
            < 1e-3
    );
}

#[test]
fn spectator_free_camera_clamps_inside_venue_bounds() {
    let map = arena_map::colosseum();
    let mut cam = SpectatorCamera::default();
    let reach = map.venue.stands_depth();
    let limit_x = (map.layout.half_x as f32 / 1000.0) + reach;
    let limit_z = (map.layout.half_z as f32 / 1000.0) + reach;
    let max_y = (map.venue.outer_wall_height - 1.5).max(12.0);
    // Extreme horizontal + vertical flight stays safely inside the colosseum stands.
    cam.fly(1.0, -1.0, true, 0.0, 100.0, &map);
    assert!(cam.position.x.abs() <= limit_x + 1e-4);
    assert!(cam.position.z.abs() <= limit_z + 1e-4);
    assert!(cam.position.y >= 1.0 && cam.position.y <= max_y + 1e-4);

    cam.fly(-1.0, 1.0, false, 5000.0, 100.0, &map);
    assert!(cam.position.x.abs() <= limit_x + 1e-4);
    assert!(cam.position.z.abs() <= limit_z + 1e-4);
    assert!(cam.position.y >= 1.0 && cam.position.y <= max_y + 1e-4);
}
