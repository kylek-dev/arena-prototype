//! Which scenery meshes cast the key light's shadow, and when small hub props
//! fade out, from `assets/data/shadows.toml` (ADR 0160). The shadow pass
//! draws every caster once per cascade it falls in, and on the web each draw
//! costs CPU time: in the hub it held far more draws than the main pass.
//!
//! Only scenery is sorted: meshes under the hub's [`Plaza`] or the arena's
//! [`VenueEntity`] (their models and props included). Characters, effects
//! and anything already marked [`NotShadowCaster`] are left as they are.
//! Each scenery mesh is sorted once, when its bounds first appear:
//!
//! - smaller than `never_below`, or flatter than `flat_below`: no shadow;
//! - smaller than `small_below`: a shadow only while the game camera is
//!   within `small_reach` (give or take `reach_margin`);
//! - a hub model's mesh smaller than `fade.small_below`: drawn only to
//!   `fade.small_reach`, fading out over its last `fade_share`.
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;

use crate::hub::Plaza;
use crate::live::Data;
use crate::venue::VenueEntity;

const SHADOWS_TOML: &str = include_str!("../../../assets/data/shadows.toml");
pub(crate) static SHADOWS: Data<Settings> =
    Data::new("assets/data/shadows.toml", SHADOWS_TOML, Settings::parse);

#[derive(serde::Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    pub casters: Casters,
    pub fade: Fade,
    pub cascades: Cascades,
    pub join: Join,
}

#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Casters {
    pub never_below: f32,
    pub flat_below: f32,
    pub small_below: f32,
    pub small_reach: f32,
    pub reach_margin: f32,
    pub recheck_seconds: f32,
}

#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fade {
    pub landmark_height: f32,
    pub prop_size: f32,
    pub prop_reach: f32,
    pub building_reach: f32,
    pub fade_share: f32,
    pub small_below: f32,
    pub small_reach: f32,
}

impl Fade {
    /// The range a hub model's mesh is drawn to, fading over the last
    /// `fade_share` of it. In a WebGL2 build it ends at once: Bevy 0.20.1
    /// binds the ranges' uniform as 16 bytes there and its shader reads
    /// 1,024, so the first mesh that fades stops the game.
    pub(crate) fn range(&self, reach: f32) -> VisibilityRange {
        self.ranged(reach, !crate::graphics::webgl2())
    }

    fn ranged(&self, reach: f32, fades: bool) -> VisibilityRange {
        let share = if fades { self.fade_share } else { 0.0 };
        VisibilityRange {
            start_margin: 0.0..0.0,
            end_margin: reach * (1.0 - share)..reach,
            // From the middle of each mesh's box, not the model's origin at
            // the front of its base.
            use_aabb: true,
        }
    }
}

/// What joins the shadows of scenery that stands still (`joined_shadows`).
#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Join {
    pub corner: f32,
    pub most_vertices: usize,
    pub fades_past: f32,
    pub after_seconds: f32,
    pub overlap_seconds: f32,
}

#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cascade {
    pub count: usize,
    pub reach: f32,
    pub webgl2_reach: f32,
    pub nearest: f32,
    pub first_far_bound: f32,
    pub overlap: f32,
}

#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cascades {
    pub low: Cascade,
    pub medium: Cascade,
    pub high: Cascade,
    pub ultra: Cascade,
}

impl Settings {
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let settings: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        let c = settings.casters;
        for (name, value) in [
            ("casters.never_below", c.never_below),
            ("casters.flat_below", c.flat_below),
            ("casters.small_below", c.small_below),
            ("casters.small_reach", c.small_reach),
            ("casters.reach_margin", c.reach_margin),
            ("fade.small_below", settings.fade.small_below),
        ] {
            if !(value.is_finite() && value >= 0.0) {
                return Err(format!("{name} must be 0 or more, not {value}"));
            }
        }
        if !(c.recheck_seconds > 0.0 && c.recheck_seconds <= 5.0) {
            return Err(format!(
                "casters.recheck_seconds must be over 0 and at most 5, not {}",
                c.recheck_seconds
            ));
        }
        let f = settings.fade;
        if !(f.fade_share > 0.0 && f.fade_share < 1.0) {
            return Err(format!(
                "fade.fade_share must be between 0 and 1, not {}",
                f.fade_share
            ));
        }
        for (name, value) in [
            ("fade.landmark_height", f.landmark_height),
            ("fade.prop_size", f.prop_size),
            ("fade.prop_reach", f.prop_reach),
            ("fade.building_reach", f.building_reach),
            ("fade.small_reach", f.small_reach),
        ] {
            if !(value.is_finite() && value > 0.0) {
                return Err(format!("{name} must be over 0, not {value}"));
            }
        }
        let j = settings.join;
        for (name, value) in [
            ("join.corner", j.corner),
            ("join.fades_past", j.fades_past),
            ("join.after_seconds", j.after_seconds),
            ("join.overlap_seconds", j.overlap_seconds),
        ] {
            if !(value.is_finite() && value > 0.0) {
                return Err(format!("{name} must be over 0, not {value}"));
            }
        }
        let s = settings.cascades;
        for (name, cascade) in [
            ("low", s.low),
            ("medium", s.medium),
            ("high", s.high),
            ("ultra", s.ultra),
        ] {
            if !(1..=4).contains(&cascade.count) {
                return Err(format!(
                    "cascades.{name}.count must be 1 to 4, not {}",
                    cascade.count
                ));
            }
            if !(cascade.nearest > 0.0
                && cascade.first_far_bound > cascade.nearest
                && cascade.reach > cascade.first_far_bound
                && cascade.webgl2_reach > cascade.nearest)
            {
                return Err(format!(
                    "cascades.{name} needs 0 < nearest < first_far_bound < reach, and webgl2_reach over nearest"
                ));
            }
            if !(0.0..1.0).contains(&cascade.overlap) {
                return Err(format!(
                    "cascades.{name}.overlap must be from 0 to under 1, not {}",
                    cascade.overlap
                ));
            }
        }
        Ok(settings)
    }

    pub(crate) fn get() -> &'static Self {
        // Native stills can measure another file without a rebuild
        // (`ARENA_SHADOWS=path`); never in the web build.
        #[cfg(not(target_arch = "wasm32"))]
        {
            static TRIED: std::sync::OnceLock<Option<Settings>> = std::sync::OnceLock::new();
            let tried = TRIED.get_or_init(|| {
                let path = std::env::var_os("ARENA_SHADOWS")?;
                let text =
                    std::fs::read_to_string(&path).expect("ARENA_SHADOWS names a readable file");
                Some(Self::parse(&text).expect("ARENA_SHADOWS is a valid shadows file"))
            });
            if let Some(tried) = tried {
                return tried;
            }
        }
        SHADOWS.get()
    }
}

/// How a scenery mesh of this world size is treated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Casts as it always has.
    Caster,
    /// Never casts.
    Never,
    /// Casts only near the camera.
    Small,
}

impl Casters {
    pub(crate) fn kind(&self, size: Vec3) -> Kind {
        let largest = size.max_element();
        if largest < self.never_below || size.y < self.flat_below {
            Kind::Never
        } else if largest < self.small_below {
            Kind::Small
        } else {
            Kind::Caster
        }
    }

    /// Whether a small caster at `distance` from the camera casts, given
    /// whether it does now (the margin keeps it from flickering).
    pub(crate) fn casts_at(&self, distance: f32, casting: bool) -> bool {
        if casting {
            distance <= self.small_reach + self.reach_margin
        } else {
            distance < self.small_reach - self.reach_margin
        }
    }
}

/// A scenery mesh that casts only near the camera.
#[derive(Component)]
pub(crate) struct SmallCaster;

/// A scenery mesh that casts wherever it is drawn: what may be joined with
/// others (`joined_shadows`).
#[derive(Component)]
pub(crate) struct LargeCaster;

/// Sorted already, so a mesh is looked at once.
#[derive(Component)]
pub(crate) struct Sorted;

pub(crate) struct ShadowCastersPlugin;

impl Plugin for ShadowCastersPlugin {
    fn build(&self, app: &mut App) {
        // Parse at startup, so a broken file stops the game at once.
        Settings::get();
        app.add_systems(
            PostUpdate,
            (
                sort.after(bevy::camera::visibility::VisibilitySystems::CalculateBounds)
                    .after(bevy::transform::TransformSystems::Propagate),
                small_by_distance,
            )
                .chain()
                .before(bevy::camera::visibility::VisibilitySystems::CheckVisibility),
        );
    }
}

/// A mesh's size in the world: its box scaled by its transform.
fn world_size(aabb: &Aabb, transform: &GlobalTransform) -> Vec3 {
    let (scale, rotation, _) = transform.to_scale_rotation_translation();
    let half = Vec3::from(aabb.half_extents) * scale.abs();
    // The box turned into the world, so a rotated slab measures its height
    // in the world's up.
    let axes = Mat3::from_quat(rotation);
    let abs = Mat3::from_cols(axes.x_axis.abs(), axes.y_axis.abs(), axes.z_axis.abs());
    abs * half * 2.0
}

#[allow(clippy::type_complexity)]
pub(crate) fn sort(
    mut commands: Commands,
    meshes: Query<
        (Entity, &Aabb, &GlobalTransform, Option<&VisibilityRange>),
        (
            With<Mesh3d>,
            Without<Sorted>,
            Without<NotShadowCaster>,
            Without<SkinnedMesh>,
        ),
    >,
    parents: Query<&ChildOf>,
    scenery: Query<(), Or<(With<Plaza>, With<VenueEntity>)>>,
) {
    let settings = Settings::get();
    for (entity, aabb, transform, range) in &meshes {
        let mut mark = commands.entity(entity);
        mark.insert(Sorted);
        let in_scenery = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .any(|ancestor| scenery.contains(ancestor));
        if !in_scenery {
            continue;
        }
        let size = world_size(aabb, transform);
        match settings.casters.kind(size) {
            Kind::Never => {
                mark.insert(NotShadowCaster);
            }
            Kind::Small => {
                mark.insert(SmallCaster);
            }
            Kind::Caster => {
                mark.insert(LargeCaster);
            }
        }
        // Only meshes that fade already (the hub's models) fade sooner:
        // a range on a mesh that had none would need new pipelines.
        let fade = settings.fade;
        if range.is_some() && size.max_element() < fade.small_below {
            let reach = range.map_or(f32::MAX, |range| range.end_margin.end);
            if fade.small_reach < reach {
                mark.insert(fade.range(fade.small_reach));
            }
        }
    }
}

/// The game camera: the active 3D camera drawn first.
fn camera_position(cameras: &Query<(&Camera, &GlobalTransform), With<Camera3d>>) -> Option<Vec3> {
    cameras
        .iter()
        .filter(|(camera, _)| camera.is_active)
        .min_by_key(|(camera, _)| camera.order)
        .map(|(_, transform)| transform.translation())
}

#[allow(clippy::type_complexity)]
fn small_by_distance(
    mut commands: Commands,
    time: Res<Time>,
    mut since: Local<f32>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    small: Query<(Entity, &Aabb, &GlobalTransform, Has<NotShadowCaster>), With<SmallCaster>>,
    added: Query<(), Added<SmallCaster>>,
) {
    let casters = Settings::get().casters;
    *since += time.delta_secs();
    if *since < casters.recheck_seconds && added.is_empty() {
        return;
    }
    *since = 0.0;
    let Some(eye) = camera_position(&cameras) else {
        return;
    };
    for (entity, aabb, transform, hidden) in &small {
        let centre = transform.transform_point(Vec3::from(aabb.center));
        let casts = casters.casts_at(eye.distance(centre), !hidden);
        if casts == hidden {
            if casts {
                commands.entity(entity).remove::<NotShadowCaster>();
            } else {
                commands.entity(entity).insert(NotShadowCaster);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_file_is_valid() {
        Settings::parse(SHADOWS_TOML).unwrap();
    }

    fn casters() -> Casters {
        Casters {
            never_below: 0.5,
            flat_below: 0.05,
            small_below: 2.0,
            small_reach: 30.0,
            reach_margin: 2.0,
            recheck_seconds: 0.25,
        }
    }

    #[test]
    fn scenery_is_sorted_by_its_size_and_height() {
        let c = casters();
        assert_eq!(c.kind(Vec3::new(0.3, 0.4, 0.2)), Kind::Never);
        assert_eq!(c.kind(Vec3::new(30.0, 0.01, 30.0)), Kind::Never, "a floor");
        assert_eq!(c.kind(Vec3::new(1.0, 1.5, 0.5)), Kind::Small);
        assert_eq!(c.kind(Vec3::new(3.0, 1.0, 3.0)), Kind::Caster);
    }

    #[test]
    fn a_small_caster_switches_only_past_the_margin() {
        let c = casters();
        assert!(c.casts_at(31.0, true), "still within the margin");
        assert!(!c.casts_at(32.5, true));
        assert!(!c.casts_at(29.0, false), "not yet back within the margin");
        assert!(c.casts_at(27.5, false));
    }

    #[test]
    fn a_rotated_slab_measures_its_height_in_the_world() {
        let aabb = Aabb::from_min_max(Vec3::new(-1.0, -0.01, -1.0), Vec3::new(1.0, 0.01, 1.0));
        let flat = world_size(&aabb, &GlobalTransform::IDENTITY);
        assert!(flat.y < 0.05);
        let upright = GlobalTransform::from(Transform::from_rotation(Quat::from_rotation_x(
            std::f32::consts::FRAC_PI_2,
        )));
        assert!(world_size(&aabb, &upright).y > 1.9);
    }

    /// A range that fades stops a WebGL2 build (`Fade::range`).
    #[test]
    fn a_range_without_a_fade_is_abrupt() {
        let fade = Settings::parse(SHADOWS_TOML).unwrap().fade;
        assert!(fade.ranged(120.0, false).is_abrupt());
        assert!(!fade.ranged(120.0, true).is_abrupt());
    }

    #[test]
    fn bad_values_are_refused() {
        let broken = SHADOWS_TOML.replace("count = 4", "count = 9");
        assert!(Settings::parse(&broken).unwrap_err().contains("count"));
        let broken = SHADOWS_TOML.replace("fade_share = 0.1", "fade_share = 1.5");
        assert!(Settings::parse(&broken).unwrap_err().contains("fade_share"));
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(ShadowCastersPlugin);
        app
    }

    #[test]
    fn only_scenery_meshes_are_sorted() {
        let mut app = app();
        let world = app.world_mut();
        let plaza = world.spawn((Plaza, Transform::default())).id();
        let aabb = Aabb::from_min_max(Vec3::splat(-0.1), Vec3::splat(0.1));
        let mesh = Mesh3d(Handle::default());
        let prop = world
            .spawn((
                mesh.clone(),
                aabb,
                GlobalTransform::IDENTITY,
                ChildOf(plaza),
            ))
            .id();
        let loose = world.spawn((mesh, aabb, GlobalTransform::IDENTITY)).id();
        app.update();
        let world = app.world();
        assert!(world.get::<Sorted>(prop).is_some());
        assert!(world.get::<Sorted>(loose).is_some());
        // With the shipped file's thresholds, a 20 cm prop is either left
        // alone or kept from casting; a mesh outside scenery always casts.
        assert!(world.get::<NotShadowCaster>(loose).is_none());
        assert!(world.get::<SmallCaster>(loose).is_none());
        let kind = Settings::get().casters.kind(Vec3::splat(0.2));
        assert_eq!(
            world.get::<NotShadowCaster>(prop).is_some(),
            kind == Kind::Never
        );
    }
}
