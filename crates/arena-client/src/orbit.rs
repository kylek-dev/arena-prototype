//! Where the camera is: behind the player ([`Orbit`]), free while
//! spectating, and close up on the Character screen. Its boom and what it
//! meets are `camera`'s.

#[cfg(test)]
mod tests;

use arena_map::MapFile;
use bevy::prelude::*;

use crate::{appearance, camera};

#[derive(Resource)]
pub(crate) struct Orbit {
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    /// Requested boom length (zoom input changes it in steps).
    pub(crate) distance: f32,
    /// Boom length actually shown, easing towards `distance`.
    pub(crate) shown: f32,
    pub(crate) eye: Option<Vec3>,
    /// What the camera looked at last frame (the eye itself for the free
    /// spectator camera), for how near a blow feels (`camera_shake`).
    pub(crate) focus: Vec3,
}
impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.65,
            distance: 13.0,
            shown: 13.0,
            eye: None,
            focus: Vec3::ZERO,
        }
    }
}

/// Free-camera and follow-a-player view state while spectating a match.
#[derive(Resource, Clone, Debug)]
pub(crate) struct SpectatorCamera {
    /// `None` = free camera; `Some(actor)` = orbit-follow fighter `actor`.
    pub(crate) follow: Option<usize>,
    /// Free-camera eye position in world metres.
    pub(crate) position: Vec3,
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
}
impl Default for SpectatorCamera {
    fn default() -> Self {
        Self {
            follow: None,
            position: Vec3::new(0.0, 12.0, 18.0),
            yaw: 0.0,
            pitch: 0.52,
        }
    }
}
impl SpectatorCamera {
    pub(crate) fn look_direction(&self) -> Vec3 {
        let forward = Vec3::new(0.0, -self.pitch.sin(), -self.pitch.cos());
        (Quat::from_rotation_y(self.yaw) * forward).normalize_or_zero()
    }
    pub(crate) fn fly(&mut self, x: f32, z: f32, rise: bool, zoom: f32, dt: f32, map: &MapFile) {
        let look = self.look_direction();
        let right = look.cross(Vec3::Y).normalize_or_zero();
        let speed = 16.0;
        let forward_input = (-z) - zoom * 0.06;
        let mut delta = look * forward_input + right * x;
        if rise {
            delta.y += 1.0;
        }
        if delta.length_squared() > 1e-6 {
            self.position += delta.clamp_length_max(1.5) * speed * dt;
        }
        let reach = map.venue.stands_depth();
        let max_x = (map.layout.half_x as f32 / 1000.0) + reach;
        let max_z = (map.layout.half_z as f32 / 1000.0) + reach;
        let max_y = (map.venue.outer_wall_height - 1.5).max(12.0);
        self.position.x = self.position.x.clamp(-max_x, max_x);
        self.position.z = self.position.z.clamp(-max_z, max_z);
        self.position.y = self.position.y.clamp(1.0, max_y);
    }
}
/// Close-up framing for the customization screen: in front of the player,
/// turned by the preview yaw and raised or lowered by its pitch as the
/// ordinary orbit is (the floor shortens the boom from below), with the
/// character left of centre so the
/// options panel on the right does not cover it.
pub(crate) fn preview_camera(
    feet: Vec3,
    facing: f32,
    (preview, stature): (&appearance::Preview, f32),
    obstacles: &[camera::Obstacle],
) -> Transform {
    let (height, distance) = preview.framing(stature);
    let focus = feet + Vec3::Y * height;
    let forward = Quat::from_rotation_y(facing) * Vec3::NEG_Z;
    let (lift, level) = preview.pitch.sin_cos();
    let direction =
        (Quat::from_rotation_y(preview.yaw) * forward * level + Vec3::Y * lift).normalize();
    // Walls still shorten the boom (a starting room is small), but never
    // below arm's length of the face.
    let eye = camera::resolve_eye(focus, direction, distance, None, 0.0, obstacles);
    let eye = if eye.distance(focus) < 0.6 {
        focus + direction * 0.6
    } else {
        eye
    };
    let view = (focus - eye).normalize();
    let right = view.cross(Vec3::Y).normalize_or_zero();
    let aim = focus + right * eye.distance(focus) * 0.22;
    Transform::from_translation(eye).looking_at(aim, Vec3::Y)
}
