//! Screen-space anchors derived from interpolated presentation, never rule positions.
use bevy::prelude::*;

/// Where a unit standing at `position` has its plate on screen (0 to 1):
/// above its head, as high as the unit is tall (`stature`, its height over
/// the visuals file's, `Statures::factor`).
pub(super) fn anchor(
    camera: &Camera,
    view: &GlobalTransform,
    position: Vec3,
    stature: f32,
) -> Option<Vec2> {
    let size = camera.logical_viewport_size()?;
    // Nameplates are an overlay: world geometry must not occlude them.
    if size.min_element() <= 0.0 {
        return None;
    }
    let point = camera
        .world_to_viewport(view, position + Vec3::Y * 2.25 * stature)
        .ok()?
        / size;
    (point.is_finite() && point.cmpge(Vec2::ZERO).all() && point.cmple(Vec2::ONE).all())
        .then_some(point)
}

/// How tall one metre stands on screen at a unit's plate anchor, as a share
/// of the viewport's height: the page sizes the name over the unit's head by
/// it, so the name keeps its size beside the body at any zoom (the user's
/// wish, 2026-12-22). `None` where [`anchor`] gives none.
pub(super) fn metre(
    camera: &Camera,
    view: &GlobalTransform,
    position: Vec3,
    stature: f32,
) -> Option<f32> {
    let size = camera.logical_viewport_size()?;
    if size.y <= 0.0 {
        return None;
    }
    let head = position + Vec3::Y * 2.25 * stature;
    let top = camera.world_to_viewport(view, head).ok()?;
    let foot = camera.world_to_viewport(view, head - Vec3::Y).ok()?;
    let share = (foot.y - top.y) / size.y;
    (share.is_finite() && share > 0.0).then_some(share)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::CameraProjection;

    fn test_camera() -> Camera {
        let mut camera = Camera::default();
        camera.computed.clip_from_view = PerspectiveProjection {
            fov: 1.0,
            aspect_ratio: 4.0 / 3.0,
            near: 0.1,
            ..default()
        }
        .get_clip_from_view();
        camera.computed.target_info = Some(bevy::camera::RenderTargetInfo {
            physical_size: UVec2::new(1600, 1200),
            scale_factor: 2.0,
        });
        camera
    }

    #[test]
    fn anchors_follow_rendered_translation_and_reject_offscreen_and_behind_camera() {
        let camera = test_camera();
        let view = GlobalTransform::from(Transform::from_xyz(0.0, 2.25, 8.0));
        let first = anchor(&camera, &view, Vec3::ZERO, 1.0).unwrap();
        assert!(first.abs_diff_eq(Vec2::splat(0.5), 0.001));
        let moved = anchor(&camera, &view, Vec3::new(1.0, 0.5, 0.0), 1.0).unwrap();
        assert!(moved.x > first.x && moved.y < first.y);
        assert_eq!(
            anchor(&camera, &view, Vec3::new(100.0, 0.0, 0.0), 1.0),
            None
        );
        assert_eq!(anchor(&camera, &view, Vec3::new(0.0, 0.0, 10.0), 1.0), None);
        let turned = GlobalTransform::from(
            Transform::from_xyz(0.0, 2.25, 8.0)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
        );
        assert_eq!(anchor(&camera, &turned, Vec3::ZERO, 1.0), None);
    }

    #[test]
    fn a_metre_at_the_anchor_shrinks_with_distance() {
        let camera = test_camera();
        let near = GlobalTransform::from(Transform::from_xyz(0.0, 2.25, 8.0));
        let far = GlobalTransform::from(Transform::from_xyz(0.0, 2.25, 16.0));
        let close = metre(&camera, &near, Vec3::ZERO, 1.0).unwrap();
        let away = metre(&camera, &far, Vec3::ZERO, 1.0).unwrap();
        // Twice as far, half as tall (to within the perspective's tilt).
        assert!((close / away - 2.0).abs() < 0.05, "{close} {away}");
    }

    #[test]
    fn nameplates_remain_visible_and_projected_when_pillars_block_world_hover() {
        let camera = test_camera();
        let map = arena_map::colosseum();
        let pillar = map.layout.pillars[0];
        let p = super::super::world(pillar.center);
        let face = pillar.half_z as f32 / 1000.0;
        let position = p - Vec3::Z * (face + 1.0);
        let eye = p + Vec3::new(0.0, 2.25, face + 3.0);
        let view = GlobalTransform::from(Transform::from_translation(eye));
        let ray = Ray3d::new(eye, Dir3::new(position + Vec3::Y - eye).unwrap());
        assert_eq!(
            super::super::hover::pick(
                ray,
                [(1, position, 1.0)].into_iter(),
                &super::super::hover::pillar_blockers(&map)
            ),
            None
        );
        assert!(
            anchor(&camera, &view, position, 1.0)
                .unwrap()
                .abs_diff_eq(Vec2::splat(0.5), 0.001)
        );
    }

    #[test]
    fn a_shorter_unit_has_its_plate_lower() {
        let camera = test_camera();
        let view = GlobalTransform::from(Transform::from_xyz(0.0, 1.5, 8.0));
        let at = |stature| anchor(&camera, &view, Vec3::ZERO, stature).unwrap().y;
        // Screen y runs down: a lower plate has a larger y.
        assert!(at(1.73 / 1.9) > at(1.83 / 1.9));
    }

    #[test]
    fn missing_viewport_cannot_publish_an_anchor() {
        assert_eq!(
            anchor(
                &Camera::default(),
                &GlobalTransform::default(),
                Vec3::ZERO,
                1.0
            ),
            None
        );
    }
}
