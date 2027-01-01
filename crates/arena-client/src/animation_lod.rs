//! Animation level of detail: far and off-screen characters are posed less
//! often (`assets/data/animation.toml`). Their clips still advance every
//! frame, so they keep time; only how often their bones take a new pose
//! drops. The player's own character and their target always pose every
//! frame.
//!
//! Bevy 0.20 has no per-character animation rate, so on a frame a
//! character skips, its player wears an empty graph while
//! `animate_targets` runs (its bones find no curves and keep their pose),
//! and gets its own graph back straight after. Clips advance before the
//! swap (`advance_animations`), so time is never lost. Bones left alone are
//! not changed, so their transforms and skins are not propagated or
//! uploaded again either.

use bevy::{
    animation::{advance_animations, animate_targets},
    camera::primitives::{Frustum, Sphere},
    prelude::*,
};

use crate::Practice;

/// How often characters are posed (`assets/data/animation.toml`).
/// The whole file: the weapon swings' times (`swing_clip`) and the masks'
/// table (`animation_masks`) share it, and it is good or bad as one.
pub(crate) struct File {
    rates: Settings,
    pub swing: crate::swing_clip::Timing,
    pub mask: crate::animation_masks::Settings,
}

pub(crate) static ANIMATION: crate::live::Data<File> = crate::live::Data::new(
    "assets/data/animation.toml",
    include_str!("../../../assets/data/animation.toml"),
    |text| {
        Ok(File {
            rates: Settings::parse(text)?,
            swing: crate::swing_clip::Timing::parse(text)?,
            mask: crate::animation_masks::Settings::parse(text)?,
        })
    },
);

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    pub near_metres: f32,
    pub far_metres: f32,
    pub mid_hz: f32,
    pub far_hz: f32,
    pub offscreen_hz: f32,
}

impl Settings {
    pub(crate) fn embedded() -> Self {
        ANIMATION.get().rates
    }

    fn parse(text: &str) -> Result<Self, String> {
        let mut table: toml::Table = toml::from_str(text).map_err(|error| error.to_string())?;
        table.remove("swing");
        table.remove("mask");
        let settings: Self = table
            .try_into()
            .map_err(|error: toml::de::Error| error.to_string())?;
        let good = settings.near_metres >= 0.0
            && settings.far_metres >= settings.near_metres
            && [settings.mid_hz, settings.far_hz, settings.offscreen_hz]
                .iter()
                .all(|hz| hz.is_finite() && *hz > 0.0);
        if !good {
            return Err("distances must ascend and rates be above 0".into());
        }
        Ok(settings)
    }

    /// Seconds between poses of a character `distance` metres from the
    /// camera: 0 for every frame. `always` (the player, their target) and
    /// near, on-screen characters pose every frame.
    pub(crate) fn interval(self, distance: f32, on_screen: bool, always: bool) -> f32 {
        if always {
            0.0
        } else if !on_screen {
            1.0 / self.offscreen_hz
        } else if distance <= self.near_metres {
            0.0
        } else if distance <= self.far_metres {
            1.0 / self.mid_hz
        } else {
            1.0 / self.far_hz
        }
    }
}

/// A character's posing state: the graph it plays while skipping a pose,
/// and the time since its last pose.
#[derive(Component, Default)]
pub(crate) struct AnimationLod {
    /// Whose body it is.
    actor: usize,
    graph: Option<Handle<AnimationGraph>>,
    since: f32,
    /// Which turn of its interval it last posed in.
    turn: i64,
    sparse: bool,
}

impl AnimationLod {
    pub(crate) fn of(actor: usize) -> Self {
        Self { actor, ..default() }
    }

    /// Whether it poses every frame, near and in view.
    pub(crate) fn every_frame(&self) -> bool {
        !self.sparse
    }

    /// Whether to pose this frame, `dt` after the last frame, at `interval`
    /// seconds between poses. Each body has a moment of its own in the
    /// interval: a crowd that arrived together would otherwise pose together,
    /// every few frames a slow one (ADR 0233). One that has waited well past
    /// its interval, as when it comes into view, poses at once.
    pub(crate) fn due(&mut self, now: f32, dt: f32, interval: f32) -> bool {
        self.since += dt;
        let turn = if interval > 0.0 {
            // The golden ratio spreads any number of them evenly.
            let moment = (self.actor as f32 * 0.618_034).fract();
            (now / interval + moment).floor() as i64
        } else {
            self.turn
        };
        let due = interval <= 0.0
            || (turn != self.turn && self.since >= interval * 0.5)
            || self.since >= interval * 1.5;
        if due {
            self.since = 0.0;
            self.turn = turn;
        }
        due
    }
}

/// The graph a skipping character wears for `animate_targets`: no curves.
#[derive(Resource)]
struct EmptyGraph(Handle<AnimationGraph>);

#[derive(Resource)]
struct Rates(Settings);

/// How far round a character the view test looks, in metres: its whole
/// body, standing.
const BODY_RADIUS: f32 = 1.5;

pub(crate) struct AnimationLodPlugin;

impl Plugin for AnimationLodPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Rates(Settings::embedded()))
            .add_systems(Startup, empty_graph)
            .add_systems(
                PostUpdate,
                (
                    skip.after(advance_animations).before(animate_targets),
                    // Before anything else reads the players' graphs.
                    restore
                        .after(animate_targets)
                        .before(bevy::transform::TransformSystems::Propagate),
                ),
            );
    }
}

fn empty_graph(mut commands: Commands, graphs: Option<ResMut<Assets<AnimationGraph>>>) {
    // Without animation (some tests) there is nothing to skip.
    if let Some(mut graphs) = graphs {
        commands.insert_resource(EmptyGraph(graphs.add(AnimationGraph::new())));
    }
}

/// Gives each character not due a pose this frame the empty graph.
#[allow(clippy::type_complexity)]
fn skip(
    time: Res<Time>,
    rates: Res<Rates>,
    practice: Option<Res<Practice>>,
    empty: Option<Res<EmptyGraph>>,
    cameras: Query<(&GlobalTransform, &Frustum), With<Camera3d>>,
    mut players: Query<(
        &GlobalTransform,
        &mut AnimationGraphHandle,
        &mut AnimationLod,
    )>,
) {
    let Some(empty) = empty else {
        return;
    };
    let Ok((camera, frustum)) = cameras.single() else {
        return;
    };
    let eye = camera.translation();
    let selected = practice.and_then(|practice| practice.selected);
    let (now, dt) = (time.elapsed_secs_wrapped(), time.delta_secs());
    for (transform, mut graph, mut lod) in &mut players {
        let at = transform.translation();
        let actor = lod.actor;
        let on_screen = frustum.intersects_sphere(
            &Sphere {
                center: (at + Vec3::Y).into(),
                radius: BODY_RADIUS,
            },
            true,
        );
        let interval = rates.0.interval(
            at.distance(eye),
            on_screen,
            actor == 0 || selected == Some(actor),
        );
        lod.sparse = interval > 0.0;
        if lod.due(now, dt, interval) || graph.0 == empty.0 {
            continue;
        }
        lod.graph = Some(std::mem::replace(&mut graph.0, empty.0.clone()));
    }
}

/// Gives each skipping character its own graph back.
fn restore(mut players: Query<(&mut AnimationGraphHandle, &mut AnimationLod)>) {
    for (mut graph, mut lod) in &mut players {
        if let Some(own) = lod.graph.take() {
            graph.0 = own;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            near_metres: 15.0,
            far_metres: 35.0,
            mid_hz: 15.0,
            far_hz: 7.5,
            offscreen_hz: 2.0,
        }
    }

    #[test]
    fn the_rate_falls_with_distance_and_out_of_view() {
        let rates = settings();
        assert_eq!(rates.interval(5.0, true, false), 0.0);
        assert_eq!(rates.interval(15.0, true, false), 0.0);
        assert_eq!(rates.interval(20.0, true, false), 1.0 / 15.0);
        assert_eq!(rates.interval(35.0, true, false), 1.0 / 15.0);
        assert_eq!(rates.interval(60.0, true, false), 1.0 / 7.5);
        assert_eq!(rates.interval(5.0, false, false), 0.5);
        assert_eq!(rates.interval(60.0, false, false), 0.5);
    }

    #[test]
    fn the_player_and_their_target_always_pose_every_frame() {
        let rates = settings();
        for (distance, on_screen) in [(5.0, true), (60.0, true), (60.0, false)] {
            assert_eq!(rates.interval(distance, on_screen, true), 0.0);
        }
    }

    #[test]
    fn a_pose_falls_due_once_an_interval() {
        let mut lod = AnimationLod::default();
        let frame = 1.0 / 60.0;
        // Every frame at interval 0.
        assert!(lod.due(0.0, frame, 0.0));
        assert!(lod.due(frame, frame, 0.0));
        // 15 Hz at 60 frames a second: every fourth frame.
        let posed: Vec<usize> = (1..=40)
            .filter(|&i| lod.due((i as f32 + 0.5) * frame, frame, 1.0 / 15.0))
            .collect();
        assert!(posed.len().abs_diff(10) <= 1, "{posed:?}");
        assert!(posed.windows(2).all(|pair| pair[1] - pair[0] == 4));
        // Coming near (interval 0) poses at once, as does coming into view.
        assert!(lod.due(0.7, frame, 0.0));
        let mut away = AnimationLod::of(3);
        away.since = 0.3;
        assert!(away.due(0.7, frame, 1.0 / 15.0));
    }

    /// A crowd that arrived together once posed together.
    #[test]
    fn a_crowd_shares_its_poses_out_over_the_frames() {
        let mut crowd: Vec<_> = (0..60).map(AnimationLod::of).collect();
        let frame = 1.0 / 120.0;
        let most = (0..240)
            .map(|i| {
                let now = i as f32 * frame;
                let due = |lod: &mut AnimationLod| lod.due(now, frame, 1.0 / 7.5);
                let posed = crowd.iter_mut().map(due).filter(|due| *due).count();
                // The first interval sorts them.
                if i < 32 { 0 } else { posed }
            })
            .max();
        // 60 bodies over 16 frames: 3 or 4 a frame.
        assert!(most.unwrap() <= 6, "{most:?}");
    }

    #[test]
    fn the_shipped_rates_are_valid() {
        let rates = Settings::embedded();
        assert!(rates.mid_hz > rates.far_hz);
        assert!(rates.far_metres > rates.near_metres);
    }
}
