//! Device-local presentation preferences; never change simulation geometry.
use bevy::post_process::bloom::{Bloom, BloomPrefilter};
use bevy::prelude::*;

/// How edges are smoothed. FXAA and SMAA are post-process filters, cheap and
/// available everywhere; MSAA samples geometry edges four times; TAA blends
/// jittered frames over time and needs the depth and motion-vector prepasses
/// that Bevy's WebGL2 backend cannot read back, so a WebGL2 build draws MSAA
/// in its place (ADR 0069).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Antialiasing {
    Off,
    Fxaa,
    Smaa,
    Msaa4,
    Taa,
}

impl Antialiasing {
    const ALL: [Self; 5] = [Self::Off, Self::Fxaa, Self::Smaa, Self::Msaa4, Self::Taa];

    /// What this build can draw of the requested mode.
    fn supported(self) -> Self {
        if self == Self::Taa && webgl2() {
            Self::Msaa4
        } else {
            self
        }
    }

    pub(crate) fn msaa(self) -> Msaa {
        if self == Self::Msaa4 {
            Msaa::Sample4
        } else {
            Msaa::Off
        }
    }
}

/// How much the key light's shadow maps cost: map size, cascades, reach and
/// edge filtering. `High` is the look the game shipped with before the
/// choice existed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Shadows {
    Off,
    Low,
    Medium,
    High,
    Ultra,
}

impl Shadows {
    const ON: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];

    /// The shadow map's size per cascade. WebGL2 draws one cascade, so it
    /// spends a larger map on it.
    pub(crate) fn map_size(self) -> usize {
        match (self, webgl2()) {
            (Self::Off | Self::Low, true) => 2048,
            (_, true) => 4096,
            (Self::Off | Self::Low, false) => 1024,
            (Self::Medium | Self::High, false) => 2048,
            (Self::Ultra, false) => 4096,
        }
    }

    /// How far from the camera shadows reach and how many cascades share
    /// that distance, from `[cascades]` in `assets/data/shadows.toml`
    /// (ADR 0160). WebGL2 gets one cascade (Bevy's limit there), so it
    /// covers a shorter range.
    pub(crate) fn cascades(self) -> bevy::light::CascadeShadowConfig {
        let all = crate::shadow_casters::Settings::get().cascades;
        let cascade = match self {
            Self::Off | Self::Low => all.low,
            Self::Medium => all.medium,
            Self::High => all.high,
            Self::Ultra => all.ultra,
        };
        let mut builder = bevy::light::CascadeShadowConfigBuilder {
            minimum_distance: cascade.nearest,
            maximum_distance: if webgl2() {
                cascade.webgl2_reach
            } else {
                cascade.reach
            },
            first_cascade_far_bound: cascade.first_far_bound,
            overlap_proportion: cascade.overlap,
            ..default()
        };
        if !webgl2() {
            builder.num_cascades = cascade.count;
        }
        builder.build()
    }

    /// Edge filtering: the cheapest 2×2 lookup on Low, a soft Gaussian
    /// kernel above it, and with TAA a noisy kernel that TAA averages away.
    pub(crate) fn filtering(
        self,
        antialiasing: Antialiasing,
    ) -> bevy::light::ShadowFilteringMethod {
        use bevy::light::ShadowFilteringMethod as Filter;
        match self {
            Self::Off | Self::Low => Filter::Hardware2x2,
            _ if antialiasing == Antialiasing::Taa => Filter::Temporal,
            _ => Filter::Gaussian,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub antialiasing: Antialiasing,
    pub bloom: bool,
    /// Shadow maps on the key light, and how good they are.
    pub shadows: Shadows,
    /// Occlusion baked into imported hub models: darker creases, eaves and
    /// window recesses where the sky's light cannot reach.
    pub ambient_occlusion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            antialiasing: Antialiasing::Msaa4,
            bloom: true,
            shadows: Shadows::High,
            ambient_occlusion: true,
        }
    }
}

/// How much weather an arena map shows. Rain alone follows it: water, light,
/// fog and sight are the same for everybody. The page sends what the player
/// chose, or `Reduced` when the system asks for less motion.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Weather {
    #[default]
    Full,
    Reduced,
}

impl Weather {
    /// Where the shell's values hold it: after the camera shake and the
    /// field of view.
    pub const AT: usize = VALUE_COUNT + 2;

    /// 0 is reduced; anything else, and an older shell's nothing, full.
    pub fn from_value(value: Option<f64>) -> Self {
        if value == Some(0.0) {
            Self::Reduced
        } else {
            Self::Full
        }
    }
}

/// Graphics values the browser shell sends, in order; the camera shake's
/// strength (`camera_shake::strength`), the field of view and the weather
/// ([`Weather`]) follow them. The first four are the shell's
/// original callback; later ones are appended so an older shell, which sends
/// only those, still gets defaults for the rest.
pub const VALUE_COUNT: usize = 7;

impl Settings {
    /// `[samples, unused, bloom, shadows on, antialiasing, shadow quality,
    /// ambient occlusion]`; the second was the model detail of the stand-in
    /// characters until ADR 0198. Missing or invalid values take the defaults; an
    /// antialiasing mode, when sent, wins over the older sample count.
    pub fn from_values(values: [Option<f64>; VALUE_COUNT]) -> Self {
        let index = |at: usize, count: usize| {
            values[at]
                .filter(|v| v.fract() == 0.0 && *v >= 0.0 && *v < count as f64)
                .map(|v| v as usize)
        };
        let antialiasing = match index(4, Antialiasing::ALL.len()) {
            Some(mode) => Antialiasing::ALL[mode],
            None if values[0] == Some(1.0) => Antialiasing::Off,
            None => Antialiasing::Msaa4,
        };
        let shadows = if values[3] == Some(0.0) {
            Shadows::Off
        } else {
            index(5, Shadows::ON.len() + 1)
                .filter(|&quality| quality > 0)
                .map_or(Shadows::High, |quality| Shadows::ON[quality - 1])
        };
        Self {
            antialiasing: antialiasing.supported(),
            bloom: values[2] != Some(0.0),
            shadows,
            ambient_occlusion: values[6] != Some(0.0),
        }
    }

    pub fn msaa(self) -> Msaa {
        self.antialiasing.msaa()
    }
}

/// Whether this build renders through WebGL2: a browser build without the
/// `webgpu` feature. WebGPU browser builds share the native renderer's limits
/// (several directional lights, four shadow cascades), so only WebGL2 needs
/// the compromises below.
pub(crate) const fn webgl2() -> bool {
    cfg!(all(target_arch = "wasm32", not(feature = "webgpu")))
}

/// Whether the renderer draws only one directional light. Bevy's WebGL2
/// backend does (`MAX_DIRECTIONAL_LIGHTS` is 1 there), and of several it
/// keeps the one *without* shadows: it orders lights by
/// `(volumetric, shadow_maps_enabled, entity)` ascending and takes the first.
/// With a fill light present, turning shadows on for the key light would
/// therefore drop the key light itself. So a WebGL2 build spawns the key
/// light alone; the sky's light is its fill.
pub(crate) fn one_directional_light() -> bool {
    webgl2()
}

/// How finely the view is cut up to find which lamps light each piece.
/// WebGL2 holds 16,384 lamp entries for a view. The hub's wide pools of light
/// overflow it at Bevy's usual 4,096 pieces, and the last pieces, near the
/// camera's feet, go dark; Bevy's own remedy works only every other frame.
pub(crate) fn light_grid() -> bevy::light::cluster::ClusterConfig {
    use bevy::light::cluster::ClusterConfig;
    if webgl2() {
        ClusterConfig::FixedZ {
            total: 1024,
            z_slices: 12,
            z_config: default(),
            dynamic_resizing: true,
        }
    } else {
        ClusterConfig::default()
    }
}

/// The shadow map resource for the default quality, before the first
/// preference is read.
pub(crate) fn shadow_map() -> bevy::light::DirectionalLightShadowMap {
    bevy::light::DirectionalLightShadowMap {
        size: Shadows::High.map_size(),
    }
}

/// Thresholded glow keeps the arena crisp instead of blurring every surface.
pub(crate) fn weapon_bloom() -> Bloom {
    Bloom {
        intensity: 0.22,
        low_frequency_boost: 0.4,
        prefilter: BloomPrefilter {
            threshold: 0.8,
            threshold_softness: 0.35,
        },
        ..Bloom::OLD_SCHOOL
    }
}

/// Explicit exposure and a gentle shoulder: retain a readable arena rather
/// than relying on the camera default and ACES's darker toe.
pub(crate) fn arena_exposure() -> bevy::camera::Exposure {
    bevy::camera::Exposure {
        ev100: super::lighting::Settings::default().exposure(),
    }
}

#[derive(Component, Clone, Copy)]
pub(crate) enum CharacterPart {
    Body,
    Head,
}

#[derive(Resource)]
pub(crate) struct CharacterMeshes {
    /// A stand-in character's body and head.
    handles: [Handle<Mesh>; 2],
    applied: Option<Settings>,
}

impl CharacterMeshes {
    pub fn new(meshes: &mut Assets<Mesh>) -> Self {
        Self {
            handles: [
                meshes.add(Capsule3d::new(0.5, 1.0).mesh().longitudes(64).latitudes(32)),
                meshes.add(Sphere::new(0.5).mesh().uv(48, 32)),
            ],
            applied: None,
        }
    }

    pub fn handles(&self) -> &[Handle<Mesh>; 2] {
        &self.handles
    }
}

/// The camera components each anti-aliasing mode brings. Switching modes
/// removes the others' components, including the prepasses TAA requires, so
/// a lower setting really stops paying for them.
fn set_antialiasing(camera: &mut EntityCommands, antialiasing: Antialiasing) {
    use bevy::anti_alias::{fxaa::Fxaa, smaa::Smaa, taa::TemporalAntiAliasing};
    use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass};
    camera.insert(antialiasing.msaa());
    if antialiasing == Antialiasing::Fxaa {
        camera.insert(Fxaa::default());
    } else {
        camera.remove::<Fxaa>();
    }
    if antialiasing == Antialiasing::Smaa {
        camera.insert(Smaa::default());
    } else {
        camera.remove::<Smaa>();
    }
    if antialiasing == Antialiasing::Taa {
        camera.insert(TemporalAntiAliasing::default());
    } else {
        camera.remove::<(
            TemporalAntiAliasing,
            bevy::render::camera::TemporalJitter,
            bevy::render::camera::MipBias,
            DepthPrepass,
            MotionVectorPrepass,
        )>();
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply(
    mut commands: Commands,
    mut meshes: ResMut<CharacterMeshes>,
    mut shadow_map: ResMut<bevy::light::DirectionalLightShadowMap>,
    mut occlusion: ResMut<super::occlusion::Baked>,
    cameras: Query<Entity, With<Camera3d>>,
    mut lights: Query<(Entity, &super::lighting::ArenaLight, &mut DirectionalLight)>,
) {
    let settings = super::platform::read_graphics();
    if meshes.applied == Some(settings) {
        return;
    }
    for entity in &cameras {
        let mut camera = commands.entity(entity);
        set_antialiasing(&mut camera, settings.antialiasing);
        super::gpu_culling::apply(&mut camera, settings.msaa());
        camera.insert(settings.shadows.filtering(settings.antialiasing));
        if settings.bloom {
            camera.insert(weapon_bloom());
        } else {
            camera.remove::<Bloom>();
        }
    }
    let size = settings.shadows.map_size();
    if shadow_map.size != size {
        shadow_map.size = size;
    }
    for (entity, role, mut light) in &mut lights {
        // Only the key light casts; the fill stays a soft wash.
        let cast =
            settings.shadows != Shadows::Off && matches!(role, super::lighting::ArenaLight::Key);
        if light.shadow_maps_enabled != cast {
            light.shadow_maps_enabled = cast;
        }
        if cast {
            commands.entity(entity).insert(settings.shadows.cascades());
        }
    }
    occlusion.enabled = settings.ambient_occlusion;
    meshes.applied = Some(settings);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapon_glow_requires_hdr_and_uses_a_bounded_highlight_only_filter() {
        let mut world = World::new();
        let bloom = weapon_bloom();
        assert!(bloom.intensity > 0.0 && bloom.intensity < 0.3);
        assert_eq!(bloom.prefilter.threshold, 0.8);
        assert!(bloom.prefilter.threshold_softness > 0.0);
        assert_eq!(bloom.max_mip_dimension, 512);
        let camera = world.spawn(bloom).id();
        assert!(world.get::<bevy::camera::Hdr>(camera).is_some());
        world.entity_mut(camera).remove::<Bloom>();
        assert!(world.get::<bevy::camera::Hdr>(camera).is_some());
    }

    #[test]
    fn explicit_arena_exposure_preserves_the_users_tuned_starting_value() {
        assert_eq!(
            arena_exposure().ev100,
            super::super::lighting::Settings::default().exposure()
        );
        assert!(arena_exposure().exposure().is_finite());
    }

    fn values(pairs: &[(usize, f64)]) -> [Option<f64>; VALUE_COUNT] {
        let mut values = [None; VALUE_COUNT];
        for &(index, value) in pairs {
            values[index] = Some(value);
        }
        values
    }

    #[test]
    fn missing_and_invalid_values_use_quality_defaults() {
        for value in [
            None,
            Some(f64::NAN),
            Some(f64::INFINITY),
            Some(-1.0),
            Some(8.0),
            Some(2.5),
        ] {
            assert_eq!(
                Settings::from_values([value; VALUE_COUNT]),
                Settings::default()
            );
        }
        let off = Settings::from_values(values(&[(0, 1.0), (1, 0.0), (2, 0.0)]));
        assert_eq!(off.msaa(), Msaa::Off);
        assert_eq!(off.antialiasing, Antialiasing::Off);
        assert!(!Settings::from_values(values(&[(2, 0.0)])).bloom);
        // Shadows are on at the shipped quality unless the shell says
        // otherwise, as for an older shell.
        assert_eq!(Settings::from_values(values(&[])).shadows, Shadows::High);
        assert_eq!(
            Settings::from_values(values(&[(3, 1.0)])).shadows,
            Shadows::High
        );
        assert_eq!(
            Settings::from_values(values(&[(3, 0.0)])).shadows,
            Shadows::Off
        );
        assert!(Settings::from_values(values(&[])).ambient_occlusion);
        assert!(!Settings::from_values(values(&[(6, 0.0)])).ambient_occlusion);
    }

    #[test]
    fn weather_is_full_unless_the_shell_says_reduced() {
        assert_eq!(Weather::from_value(Some(0.0)), Weather::Reduced);
        for value in [None, Some(1.0), Some(f64::NAN), Some(-1.0)] {
            assert_eq!(Weather::from_value(value), Weather::Full);
        }
        // After the shake and the field of view (web/src/domain/graphics.ts).
        assert_eq!(Weather::AT, 9);
    }

    #[test]
    fn a_newer_shell_picks_each_mode_and_quality() {
        for (code, mode) in Antialiasing::ALL.iter().enumerate() {
            // The mode wins over the older sample count either way.
            for samples in [1.0, 4.0] {
                let settings = Settings::from_values(values(&[(0, samples), (4, code as f64)]));
                assert_eq!(settings.antialiasing, mode.supported());
            }
        }
        assert_eq!(
            Settings::from_values(values(&[(4, 3.0)])).msaa(),
            Msaa::Sample4
        );
        for mode in [Antialiasing::Off, Antialiasing::Fxaa, Antialiasing::Smaa] {
            assert_eq!(mode.msaa(), Msaa::Off);
        }
        // TAA must never meet MSAA (Bevy requires it off).
        assert_eq!(Antialiasing::Taa.msaa(), Msaa::Off);
        for (quality, shadows) in Shadows::ON.iter().enumerate() {
            let on = Settings::from_values(values(&[(3, 1.0), (5, quality as f64 + 1.0)]));
            assert_eq!(on.shadows, *shadows);
            // Shadows off wins over a remembered quality.
            let off = Settings::from_values(values(&[(3, 0.0), (5, quality as f64 + 1.0)]));
            assert_eq!(off.shadows, Shadows::Off);
        }
        assert_eq!(
            Settings::from_values(values(&[(5, 0.0)])).shadows,
            Shadows::High,
            "quality 0 is not a quality; shadows stay on by default"
        );
    }

    #[test]
    fn higher_shadow_quality_never_costs_less() {
        for pair in Shadows::ON.windows(2) {
            let (lower, higher) = (pair[0], pair[1]);
            assert!(lower.map_size() <= higher.map_size());
            let reach = |quality: Shadows| match quality.cascades().bounds.last() {
                Some(far) => *far,
                None => 0.0,
            };
            assert!(
                reach(lower) <= reach(higher),
                "{lower:?} reaches past {higher:?}"
            );
        }
        // The shipped look before the choice existed.
        assert_eq!(Shadows::High.map_size(), if webgl2() { 4096 } else { 2048 });
        assert_eq!(shadow_map().size, Shadows::High.map_size());
        use bevy::light::ShadowFilteringMethod as Filter;
        assert_eq!(
            Shadows::Low.filtering(Antialiasing::Msaa4),
            Filter::Hardware2x2
        );
        assert_eq!(
            Shadows::High.filtering(Antialiasing::Msaa4),
            Filter::Gaussian
        );
        assert_eq!(Shadows::High.filtering(Antialiasing::Taa), Filter::Temporal);
    }
}
