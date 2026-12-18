//! Camera shake for heavy spells (presentation only).
//!
//! A blow adds trauma (`CameraShake::add`), less the farther it lands from
//! what the camera looks at; the view then shakes by the square of it, in
//! smooth noise, and settles in about a third of a second. However many
//! blows land together it never passes [`MAX_TURN`] and [`MAX_SHIFT`], and
//! a player can turn it down or off (Settings → Graphics).
//!
//! The shake exists in the render world alone: each frame the camera is
//! copied there from the game's own transform and only that copy is moved.
//! Aiming, ground targeting, click picking, nameplates, camera collision
//! and sound all read the game's camera, which never shakes, and as every
//! frame starts from it again nothing can add up or drift.
use bevy::core_pipeline::prepass::PreviousViewData;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::view::ExtractedView;
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};

/// Seconds a shake lasts after the last blow.
const DURATION: f32 = 0.35;
/// Seconds it takes to come in from rest, so it starts without a jump.
const ATTACK: f32 = 0.025;
/// Metres from the camera's focus within which a blow counts in full, and
/// beyond which it does not count.
const NEAR: f32 = 6.0;
const FAR: f32 = 25.0;
/// The most the view turns (radians: half a degree) and moves (metres) at
/// full trauma, over all its axes together.
const MAX_TURN: f32 = 0.5 * std::f32::consts::PI / 180.0;
const MAX_SHIFT: f32 = 0.06;
/// Shares of the turn for pitch, yaw and roll, and of the shift for right,
/// up and back; each a vector no longer than 1, so the caps hold.
const TURN: Vec3 = Vec3::new(0.62, 0.55, 0.55);
const SHIFT: Vec3 = Vec3::new(0.65, 0.65, 0.35);
/// Noise lattice points a second: how fast the view trembles.
const RATE: f32 = 13.0;
/// The noise clock wraps here (a whole number of lattice points).
const WRAP: f32 = 4096.0;

/// The shake under way. Blows add to it from anywhere in the client.
#[derive(Resource, Clone, Debug)]
pub(crate) struct CameraShake {
    /// Trauma left by the last blow, and the seconds since it.
    peak: f32,
    age: f32,
    /// Seconds since the view was last at rest.
    moving: f32,
    /// Where the noise is read; runs only while shaking.
    clock: f32,
    /// What the camera looks at, in world space.
    focus: Vec3,
    /// The player's setting, 0 to 1.
    strength: f32,
}

impl Default for CameraShake {
    fn default() -> Self {
        Self {
            peak: 0.0,
            age: DURATION,
            moving: 0.0,
            clock: 0.0,
            focus: Vec3::ZERO,
            strength: 1.0,
        }
    }
}

impl CameraShake {
    /// Shakes the view for a blow of `amount` (0 to 1) landing `at`.
    #[allow(dead_code, reason = "the spell looks call it once they name a shake")]
    pub(crate) fn add(&mut self, amount: f32, at: Vec3) {
        let felt = amount.clamp(0.0, 1.0) * falloff(at.distance(self.focus));
        // Also drops a blow that is not a number.
        if felt.is_nan() || felt <= 0.0 {
            return;
        }
        let left = self.trauma();
        if left <= 0.0 {
            self.moving = 0.0;
        }
        self.peak = (left + felt).min(1.0);
        self.age = 0.0;
    }

    /// Trauma now, 0 to 1: it runs out evenly over [`DURATION`].
    fn trauma(&self) -> f32 {
        self.peak * (1.0 - self.age / DURATION).max(0.0)
    }

    fn advance(&mut self, dt: f32) {
        if self.trauma() <= 0.0 || !dt.is_finite() {
            return;
        }
        self.age += dt;
        self.moving += dt;
        self.clock = (self.clock + dt * RATE) % WRAP;
    }

    /// How the view sits in its own space now; `None` at rest.
    fn offset(&self) -> Option<Transform> {
        let trauma = self.trauma();
        let size = trauma * trauma * (self.moving / ATTACK).min(1.0) * self.strength;
        if size <= 0.0 {
            return None;
        }
        // Each axis reads its own noise, out of step with the others.
        let axis = |seed: u32| noise(seed, self.clock + seed as f32 * 0.37);
        let turn = TURN * Vec3::new(axis(1), axis(2), axis(3)) * MAX_TURN * size;
        let shift = SHIFT * Vec3::new(axis(4), axis(5), axis(6)) * MAX_SHIFT * size;
        Some(Transform {
            translation: shift,
            rotation: Quat::from_scaled_axis(turn),
            scale: Vec3::ONE,
        })
    }
}

/// How much of a blow is felt `distance` metres from the camera's focus.
fn falloff(distance: f32) -> f32 {
    let t = ((FAR - distance) / (FAR - NEAR)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Gradient noise from -1 to 1, smooth in `t` (0 to [`WRAP`] and a little
/// past it).
fn noise(seed: u32, t: f32) -> f32 {
    let cell = t.floor();
    let f = t - cell;
    let slope = |cell: f32| {
        // A small integer hash (Wang's) of the lattice point and the axis.
        let mut h = (cell as u32 % WRAP as u32) ^ (seed << 16);
        h = (h ^ 61) ^ (h >> 16);
        h = h.wrapping_mul(9);
        h ^= h >> 4;
        h = h.wrapping_mul(0x27d4_eb2d);
        h ^= h >> 15;
        // Never near 0, so no stretch of it stands still.
        let size = 0.5 + 0.5 * ((h >> 1) & 0xffff) as f32 / 65535.0;
        if h & 1 == 0 { size } else { -size }
    };
    let ease = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let (a, b) = (slope(cell) * f, slope(cell + 1.0) * (f - 1.0));
    ((a + (b - a) * ease) * 2.0).clamp(-1.0, 1.0)
}

/// The player's setting from the value the page sends (a percentage):
/// full when it sends none, as an older page does.
pub(crate) fn strength(percent: Option<f64>) -> f32 {
    percent
        .filter(|percent| percent.is_finite())
        .map_or(1.0, |percent| (percent / 100.0).clamp(0.0, 1.0) as f32)
}

pub(crate) struct CameraShakePlugin;

impl Plugin for CameraShakePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraShake>()
            .add_systems(Update, advance.after(crate::present));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<Shaken>()
                .add_systems(ExtractSchedule, extract)
                .add_systems(
                    Render,
                    shake
                        .after(RenderSystems::ExtractCommands)
                        .before(RenderSystems::PrepareMeshes),
                );
        }
    }
}

fn advance(mut shake: ResMut<CameraShake>, orbit: Res<crate::Orbit>, time: Res<Time>) {
    shake.focus = orbit.focus;
    shake.strength = crate::platform::read_camera_shake();
    shake.advance(time.delta_secs());
}

/// The render world's copy: this frame's offset and the last one's.
#[derive(Resource, Default)]
struct Shaken {
    now: Option<Transform>,
    before: Option<Transform>,
}

fn extract(mut shaken: ResMut<Shaken>, shake: Extract<Option<Res<CameraShake>>>) {
    shaken.before = shaken.now.take();
    shaken.now = shake.as_ref().and_then(|shake| shake.offset());
}

/// Moves the cameras just extracted, never the game's own.
fn shake(
    shaken: Res<Shaken>,
    mut views: Query<(&mut ExtractedView, Option<&mut PreviousViewData>), With<ExtractedCamera>>,
) {
    if shaken.now.is_none() && shaken.before.is_none() {
        return;
    }
    for (mut view, previous) in &mut views {
        if let Some(now) = shaken.now {
            view.world_from_view = view.world_from_view.mul_transform(now);
        }
        // Temporal anti-aliasing finds last frame's picture by last
        // frame's view, which was drawn shaken.
        if let (Some(before), Some(mut previous)) = (shaken.before, previous) {
            let before = before.to_matrix();
            previous.view_from_world = before.inverse() * previous.view_from_world;
            previous.clip_from_world = previous.clip_from_view * previous.view_from_world;
            previous.unjittered_clip_from_world = previous.clip_from_world;
            previous.world_from_clip = previous.view_from_world.inverse() * previous.view_from_clip;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 60.0;

    fn turn(offset: Option<Transform>) -> f32 {
        offset.map_or(0.0, |offset| offset.rotation.angle_between(Quat::IDENTITY))
    }

    /// The largest turn and shift of `shake` until it rests, and how long
    /// that took.
    fn play(mut shake: CameraShake) -> (f32, f32, f32) {
        let (mut most, mut far, mut seconds) = (0.0f32, 0.0f32, 0.0);
        while shake.trauma() > 0.0 {
            shake.advance(STEP / 4.0);
            seconds += STEP / 4.0;
            most = most.max(turn(shake.offset()));
            far = far.max(shake.offset().map_or(0.0, |o| o.translation.length()));
            assert!(seconds < 2.0, "it never settles");
        }
        (most, far, seconds)
    }

    #[test]
    fn a_blow_shakes_the_view_and_settles_in_a_third_of_a_second() {
        let mut shake = CameraShake::default();
        assert_eq!(shake.offset(), None);
        shake.add(1.0, Vec3::ZERO);
        // It comes in smoothly from rest.
        assert!(turn(shake.offset()) < 1e-6);
        let (most, far, seconds) = play(shake.clone());
        assert!(most > MAX_TURN * 0.25, "{most}");
        assert!(far > MAX_SHIFT * 0.25, "{far}");
        assert!((0.3..=0.4).contains(&seconds), "{seconds}");
        // Half the trauma is a quarter of the shake.
        let mut light = CameraShake::default();
        light.add(0.5, Vec3::ZERO);
        let (less, _, _) = play(light);
        assert!((less / most - 0.25).abs() < 0.02, "{less} {most}");
        // And it is the same every time.
        assert_eq!(play(shake.clone()), play(shake));
    }

    #[test]
    fn many_blows_at_once_stay_within_the_cap() {
        let mut shake = CameraShake::default();
        for i in 0..4_000 {
            for _ in 0..8 {
                shake.add(1.0, Vec3::ZERO);
            }
            shake.advance(STEP / 2.0);
            let offset = shake.offset().unwrap_or_default();
            assert!(turn(Some(offset)) <= MAX_TURN * 1.001, "frame {i}");
            assert!(
                offset.translation.length() <= MAX_SHIFT * 1.001,
                "frame {i}"
            );
        }
    }

    #[test]
    fn the_shake_moves_smoothly() {
        let mut shake = CameraShake::default();
        let mut last = Transform::IDENTITY;
        for i in 0..2_000 {
            shake.add(1.0, Vec3::ZERO);
            shake.advance(0.001);
            let offset = shake.offset().unwrap_or_default();
            let moved = offset.rotation.angle_between(last.rotation);
            assert!(moved < MAX_TURN * 0.1, "a jump at {i}: {moved}");
            last = offset;
        }
    }

    #[test]
    fn far_blows_are_felt_less_and_then_not_at_all() {
        assert_eq!(falloff(0.0), 1.0);
        assert_eq!(falloff(NEAR), 1.0);
        assert!((0.3..0.7).contains(&falloff(15.5)));
        assert_eq!(falloff(FAR), 0.0);
        assert_eq!(falloff(300.0), 0.0);
        let mut shake = CameraShake {
            focus: Vec3::new(40.0, 1.0, 0.0),
            ..default()
        };
        shake.add(1.0, Vec3::ZERO);
        assert_eq!(shake.trauma(), 0.0);
        for bad in [f32::NAN, -1.0, 0.0] {
            shake.add(bad, shake.focus);
        }
        shake.add(1.0, Vec3::NAN);
        assert_eq!(shake.trauma(), 0.0);
        shake.add(1.0, Vec3::new(38.0, 0.0, 0.0));
        assert_eq!(shake.trauma(), 1.0);
    }

    #[test]
    fn the_setting_scales_it_and_zero_is_still() {
        let shaken = |percent: Option<f64>| {
            let mut shake = CameraShake {
                strength: strength(percent),
                ..default()
            };
            shake.add(1.0, Vec3::ZERO);
            play(shake).0
        };
        let full = shaken(None);
        assert_eq!(shaken(Some(100.0)), full);
        assert!((shaken(Some(50.0)) / full - 0.5).abs() < 0.02);
        assert_eq!(shaken(Some(0.0)), 0.0);
        assert_eq!(strength(Some(0.0)), 0.0);
        assert_eq!(strength(Some(-5.0)), 0.0);
        assert_eq!(strength(Some(900.0)), 1.0);
        assert_eq!(strength(Some(f64::NAN)), 1.0);
        let still = CameraShake {
            strength: 0.0,
            peak: 1.0,
            age: 0.1,
            moving: 0.1,
            ..default()
        };
        assert_eq!(still.offset(), None);
    }

    fn clip_from_view() -> Mat4 {
        Projection::default().get_clip_from_view()
    }

    fn extracted_camera() -> ExtractedCamera {
        use bevy::ecs::schedule::ScheduleLabel;
        ExtractedCamera {
            target: None,
            physical_viewport_size: None,
            physical_target_size: None,
            viewport: None,
            schedule: bevy::core_pipeline::Core3d.intern(),
            order: 0,
            output_mode: default(),
            msaa_writeback: default(),
            clear_color: default(),
            sorted_camera_index_for_target: 0,
            exposure: 1.0,
            hdr: true,
        }
    }

    fn extracted_view(world_from_view: GlobalTransform, clip_from_view: Mat4) -> ExtractedView {
        ExtractedView {
            retained_view_entity: bevy::render::view::RetainedViewEntity::new(
                Entity::PLACEHOLDER.into(),
                None,
                0,
            ),
            clip_from_view,
            world_from_view,
            clip_from_world: None,
            target_format: bevy::render::render_resource::TextureFormat::Rgba16Float,
            viewport: UVec4::new(0, 0, 1280, 720),
            color_grading: default(),
            invert_culling: false,
        }
    }

    /// The shaken view is only the render world's: the game's camera, which
    /// aiming, picking, nameplates and collision read, stays where it is,
    /// and the drawn one returns to it exactly.
    #[test]
    fn only_the_drawn_camera_moves_and_it_never_drifts() {
        use bevy::camera::{ComputedCameraValues, RenderTargetInfo};

        let place = Transform::from_xyz(4.0, 9.0, 12.0).looking_at(Vec3::Y, Vec3::Y);
        let resting = GlobalTransform::from(place);
        let mut camera = Camera {
            computed: ComputedCameraValues {
                clip_from_view: clip_from_view(),
                target_info: Some(RenderTargetInfo {
                    physical_size: UVec2::new(1280, 720),
                    scale_factor: 1.0,
                }),
                ..default()
            },
            ..default()
        };
        camera.is_active = true;

        let mut game = App::new();
        game.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(16),
            ))
            .init_resource::<crate::Orbit>()
            .init_resource::<CameraShake>()
            .add_systems(Update, advance);
        let eye = game.world_mut().spawn((camera, place, resting)).id();
        let read = |game: &App| {
            let camera = game.world().get::<Camera>(eye).unwrap();
            let view = game.world().get::<GlobalTransform>(eye).unwrap();
            let cursor = Vec2::new(900.0, 420.0);
            (
                camera
                    .viewport_to_world(view, cursor)
                    .ok()
                    .and_then(crate::aiming::floor_point),
                crate::nameplates::anchor(camera, view, Vec3::new(1.0, 0.0, -2.0)),
                *view,
            )
        };
        let before = read(&game);
        assert!(before.0.is_some() && before.1.is_some());

        // The render world: the camera copied afresh every frame, then
        // moved by the real system.
        let mut drawn = World::new();
        drawn.init_resource::<Shaken>();
        let copy = drawn.spawn(extracted_camera()).id();
        let mut system = IntoSystem::into_system(shake);
        system.initialize(&mut drawn);
        let clip_from_view = clip_from_view();
        let mut last = resting;
        let mut moved = 0;
        for frame in 0..240 {
            if frame < 180 && frame % 7 == 0 {
                game.world_mut()
                    .resource_mut::<CameraShake>()
                    .add(0.8, Vec3::ZERO);
            }
            game.update();
            assert_eq!(read(&game), before, "frame {frame}");
            let offset = game.world().resource::<CameraShake>().offset();
            let mut shaken = drawn.resource_mut::<Shaken>();
            shaken.before = shaken.now.take();
            shaken.now = offset;
            drawn.entity_mut(copy).insert((
                extracted_view(read(&game).2, clip_from_view),
                PreviousViewData {
                    view_from_world: resting.to_matrix().inverse(),
                    clip_from_world: Mat4::IDENTITY,
                    unjittered_clip_from_world: Mat4::IDENTITY,
                    clip_from_view,
                    world_from_clip: Mat4::IDENTITY,
                    view_from_clip: clip_from_view.inverse(),
                },
            ));
            system.run((), &mut drawn).unwrap();
            let view = drawn.get::<ExtractedView>(copy).unwrap().world_from_view;
            let (_, turned, at) = view.to_scale_rotation_translation();
            assert!(turned.angle_between(place.rotation) <= MAX_TURN * 1.05);
            assert!(at.distance(place.translation) <= MAX_SHIFT * 1.05);
            // Last frame's view is the one last frame was drawn with.
            let previous = drawn.get::<PreviousViewData>(copy).unwrap();
            assert!(
                previous
                    .view_from_world
                    .abs_diff_eq(last.to_matrix().inverse(), 1e-3),
                "frame {frame}"
            );
            moved += usize::from(view != resting);
            last = view;
        }
        assert_eq!(last, resting, "at rest again, exactly");
        assert!(moved > 150, "{moved}");
    }
}
