//! Temporary live art controls, isolated from simulation and combat input.
use bevy::{camera::Exposure, post_process::bloom::Bloom, prelude::*};
use bevy::{core_pipeline::tonemapping::Tonemapping, render::view::ColorGrading};

use crate::character_light::CharacterLight;

pub const VALUE_COUNT: usize = 35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    background: [f32; 3],
    ambient: f32,
    key: f32,
    fill: f32,
    exposure: f32,
    bloom_intensity: f32,
    bloom_threshold: f32,
    bloom_spread: f32,
    saturation: f32,
    contrast: f32,
    gamma: f32,
    shadows: f32,
    midtones: f32,
    highlights: f32,
    temperature: f32,
    tint: f32,
    key_color: [f32; 3],
    fill_color: [f32; 3],
    key_angles: [f32; 2],
    fill_angles: [f32; 2],
    tonemapping: u8,
    /// Strength of the light from the painted sky, in the skybox's units.
    sky: f32,
    /// Exposure while the hub's plaza shows: its pale painted stone needs
    /// about 1.5 stops less light than the arena's darker venue.
    pub(crate) hub_exposure: f32,
    /// Characters' light in shade; its `blacks` the share of what the
    /// contrast cuts from the darkest tones that they keep.
    character: CharacterLight,
    /// How much of the fill comes from all round where there is no fill
    /// light: the hub's look and a map's scene say, the preset has none.
    fill_around: f32,
}

impl Default for Settings {
    fn default() -> Self {
        static PRESET: std::sync::OnceLock<Settings> = std::sync::OnceLock::new();
        *PRESET.get_or_init(|| {
            let preset: serde_json::Value =
                serde_json::from_str(include_str!("../../../assets/lighting.json"))
                    .expect("assets/lighting.json must be valid JSON");
            let read = |key: &str| {
                preset[key]
                    .as_f64()
                    .filter(|v| v.is_finite())
                    .expect("lighting preset must contain every numeric control")
                    as f32
            };
            Self {
                background: [
                    read("backgroundR"),
                    read("backgroundG"),
                    read("backgroundB"),
                ],
                ambient: read("ambient"),
                key: read("keyLight"),
                fill: read("fillLight"),
                exposure: read("exposure"),
                bloom_intensity: read("bloomIntensity"),
                bloom_threshold: read("bloomThreshold"),
                bloom_spread: read("bloomSpread"),
                saturation: read("saturation"),
                contrast: read("contrast"),
                gamma: read("gamma"),
                shadows: read("shadows"),
                midtones: read("midtones"),
                highlights: read("highlights"),
                temperature: read("temperature"),
                tint: read("tint"),
                key_color: [read("keyR"), read("keyG"), read("keyB")],
                fill_color: [read("fillR"), read("fillG"), read("fillB")],
                key_angles: [read("keyPitch"), read("keyYaw")],
                fill_angles: [read("fillPitch"), read("fillYaw")],
                tonemapping: read("tonemapping") as u8,
                sky: read("skyLight"),
                hub_exposure: read("hubExposure"),
                character: CharacterLight {
                    lift: read("characterLift"),
                    until: read("characterLiftUntil"),
                    rim: read("characterRim"),
                    blacks: read("characterBlacks"),
                },
                fill_around: 0.0,
            }
        })
    }
}

impl Settings {
    /// The most a character's shade is lifted: past it, a point facing up
    /// with more light could be drawn darker than one with less.
    pub(crate) const MAX_LIFT: f32 = 1.2;
    /// What the ACES curve takes from the darkest tones besides: it shows
    /// 0.02 as 0.003. With `characterBlacks` of it given back, the darkest
    /// skin in a dark map's shade is as clear as in the hub's (ADR 0186),
    /// and black cloth no lighter than there.
    const ACES_TOE: f32 = 0.018;
    /// The light characters get in shade (`character_light`).
    pub(crate) fn character(self) -> CharacterLight {
        // Contrast turns about 0.5 in linear light, so over 1 it takes this
        // much from every tone before it is shown (0.0146 at 1.03).
        let mut cut = (0.5 * (self.contrast - 1.0) / self.contrast).max(0.0);
        if tonemapping(self.tonemapping) == Tonemapping::AcesFitted {
            cut += Self::ACES_TOE;
        }
        CharacterLight {
            blacks: self.character.blacks * cut,
            ..self.character
        }
    }
    #[cfg(test)]
    pub(crate) fn contrast(self) -> f32 {
        self.contrast
    }
    /// The ambient light's colour. Without a fill light (`lone_key`) its
    /// cool light comes from all round: linear light over 1, since the
    /// brightness stays the setting's.
    fn around(self, lone_key: bool) -> Color {
        let plain = GlobalAmbientLight::default().color;
        if !lone_key || self.ambient <= 0.0 || self.fill_around <= 0.0 {
            return plain;
        }
        let share = self.fill * self.fill_around / self.ambient;
        let [red, green, blue] = self.fill_color;
        let fill = Color::srgb(red, green, blue).to_linear() * share;
        (plain.to_linear() + fill).into()
    }
    pub(crate) fn exposure(self) -> f32 {
        self.exposure
    }
    pub(crate) fn sky(self) -> f32 {
        self.sky
    }
    /// The settings while the hub's close shows: its own dusk lights it
    /// (`assets/hub/look.json`, ADR 0195), the rest as set.
    pub(crate) fn in_hub(self) -> Self {
        let look = crate::hub::Look::get();
        Self {
            ambient: look.ambient,
            key: look.key_light,
            key_color: look.key_color,
            key_angles: look.key_angles,
            fill: look.fill_light,
            fill_color: look.fill_color,
            fill_angles: look.fill_angles,
            sky: look.sky_light,
            exposure: self.hub_exposure,
            contrast: look.contrast,
            fill_around: look.fill_around,
            ..self
        }
    }
    /// The settings over a map with a scene of its own, which lights it.
    pub(crate) fn in_scene(self, scene: &crate::arena_scene::Scene) -> Self {
        let light = scene.light;
        Self {
            ambient: light.ambient,
            key: light.key_light,
            key_color: light.key_color,
            key_angles: light.key_angles,
            fill: light.fill_light,
            fill_color: light.fill_color,
            fill_angles: light.fill_angles,
            sky: light.sky_light,
            exposure: light.exposure,
            contrast: light.contrast,
            fill_around: light.fill_around,
            tonemapping: light.tonemapping.unwrap_or(self.tonemapping),
            gamma: light.gamma.unwrap_or(self.gamma),
            saturation: light.saturation.unwrap_or(self.saturation),
            bloom_intensity: light.bloom_intensity.unwrap_or(self.bloom_intensity),
            bloom_threshold: light.bloom_threshold.unwrap_or(self.bloom_threshold),
            bloom_spread: light.bloom_spread.unwrap_or(self.bloom_spread),
            character: CharacterLight {
                rim: light.character_rim.unwrap_or(self.character.rim),
                lift: light
                    .character_lift
                    .unwrap_or(self.character.lift)
                    .min(Self::MAX_LIFT),
                until: light.character_lift_until.unwrap_or(self.character.until),
                ..self.character
            },
            ..self
        }
    }
    pub fn from_values<const N: usize>(values: [Option<f64>; N]) -> Self {
        let defaults = Self::default();
        let read = |index: usize, default: f32, min: f64, max: f64| {
            values
                .get(index)
                .copied()
                .flatten()
                .filter(|v| v.is_finite())
                .map_or(default, |v| v.clamp(min, max) as f32)
        };
        Self {
            background: std::array::from_fn(|i| read(i, defaults.background[i], 0.0, 1.0)),
            ambient: read(3, defaults.ambient, 0.0, 3000.0),
            key: read(4, defaults.key, 0.0, 20000.0),
            fill: read(5, defaults.fill, 0.0, 20000.0),
            exposure: read(6, defaults.exposure, 4.0, 14.0),
            bloom_intensity: read(7, defaults.bloom_intensity, 0.0, 1.0),
            bloom_threshold: read(8, defaults.bloom_threshold, 0.0, 5.0),
            bloom_spread: read(9, defaults.bloom_spread, 0.0, 1.0),
            saturation: read(10, defaults.saturation, 0.0, 2.0),
            contrast: read(11, defaults.contrast, 0.5, 1.5),
            gamma: read(12, defaults.gamma, 0.5, 1.5),
            shadows: read(13, defaults.shadows, -0.1, 0.2),
            midtones: read(14, defaults.midtones, 0.25, 2.0),
            highlights: read(15, defaults.highlights, 0.25, 2.0),
            temperature: read(16, defaults.temperature, -0.05, 0.05),
            tint: read(17, defaults.tint, -0.05, 0.05),
            key_color: std::array::from_fn(|i| read(18 + i, defaults.key_color[i], 0.0, 1.0)),
            fill_color: std::array::from_fn(|i| read(21 + i, defaults.fill_color[i], 0.0, 1.0)),
            key_angles: [
                read(24, defaults.key_angles[0], 5.0, 90.0),
                read(25, defaults.key_angles[1], -180.0, 180.0),
            ],
            fill_angles: [
                read(26, defaults.fill_angles[0], 5.0, 90.0),
                read(27, defaults.fill_angles[1], -180.0, 180.0),
            ],
            tonemapping: read(28, defaults.tonemapping as f32, 0.0, 5.0).round() as u8,
            sky: read(29, defaults.sky, 0.0, 5000.0),
            hub_exposure: read(30, defaults.hub_exposure, 4.0, 14.0),
            character: CharacterLight {
                lift: read(31, defaults.character.lift, 0.0, f64::from(Self::MAX_LIFT)),
                until: read(32, defaults.character.until, 0.1, 4.0),
                rim: read(33, defaults.character.rim, 0.0, 2.0),
                blacks: read(34, defaults.character.blacks, 0.0, 1.0),
            },
            fill_around: defaults.fill_around,
        }
    }
}

/// The tone-mapping curves the preset can choose, by number. 0–2 are the
/// original choices; the filmic curves after them need Bevy's lookup tables
/// (the `tonemapping_luts` feature, ADR 0069).
pub(crate) fn tonemapping(code: u8) -> Tonemapping {
    match code {
        1 => Tonemapping::ReinhardLuminance,
        2 => Tonemapping::AcesFitted,
        3 => Tonemapping::AgX,
        4 => Tonemapping::TonyMcMapface,
        5 => Tonemapping::BlenderFilmic,
        _ => Tonemapping::Reinhard,
    }
}

#[derive(Component)]
pub enum ArenaLight {
    Key,
    Fill,
}

pub fn read_settings() -> Settings {
    super::platform::read_lighting()
}

/// How a light with these angles (degrees) is turned.
fn turned([pitch, yaw]: [f32; 2]) -> Quat {
    Quat::from_euler(EulerRot::XYZ, -pitch.to_radians(), yaw.to_radians(), 0.0)
}

/// The way its light goes.
pub(crate) fn shines(angles: [f32; 2]) -> Vec3 {
    turned(angles) * Vec3::NEG_Z
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn apply(
    In(settings): In<Settings>,
    hub: Option<Res<crate::hub::Hub>>,
    front: Option<Res<crate::arena_scene::Front>>,
    mut background: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
    character: Option<ResMut<CharacterLight>>,
    mut lights: Query<(&ArenaLight, &mut DirectionalLight, &mut Transform)>,
    mut cameras: Query<
        (
            &mut Exposure,
            &mut ColorGrading,
            &mut Tonemapping,
            Option<&mut Bloom>,
            Option<&mut bevy::light::EnvironmentMapLight>,
        ),
        With<Camera3d>,
    >,
) {
    let in_hub = hub.as_deref().is_some_and(crate::hub::Hub::active);
    let settings = match front.and_then(|front| front.0) {
        _ if in_hub => settings.in_hub(),
        Some(scene) => settings.in_scene(scene),
        None => settings,
    };
    let color = Color::srgb(
        settings.background[0],
        settings.background[1],
        settings.background[2],
    );
    if background.0 != color {
        background.0 = color;
    }
    let around = settings.around(crate::graphics::one_directional_light());
    if ambient.brightness != settings.ambient || ambient.color != around {
        ambient.brightness = settings.ambient;
        ambient.color = around;
    }
    if let Some(mut character) = character {
        character.set_if_neq(settings.character());
    }
    for (role, mut light, mut transform) in &mut lights {
        let (value, color, angles) = match role {
            ArenaLight::Key => (settings.key, settings.key_color, settings.key_angles),
            ArenaLight::Fill => (settings.fill, settings.fill_color, settings.fill_angles),
        };
        if light.illuminance != value {
            light.illuminance = value;
        }
        let color = Color::srgb(color[0], color[1], color[2]);
        if light.color != color {
            light.color = color;
        }
        let rotation = turned(angles);
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
    for (mut exposure, mut grading, mut tonemapping, bloom, sky) in &mut cameras {
        if let Some(mut sky) = sky
            && sky.intensity != settings.sky
        {
            sky.intensity = settings.sky;
        }
        let ev100 = settings.exposure;
        if exposure.ev100 != ev100 {
            exposure.ev100 = ev100;
        }
        let mut desired = ColorGrading::default();
        desired.global.post_saturation = settings.saturation;
        desired.global.temperature = settings.temperature;
        desired.global.tint = settings.tint;
        for section in [
            &mut desired.shadows,
            &mut desired.midtones,
            &mut desired.highlights,
        ] {
            section.contrast = settings.contrast;
            section.gamma = settings.gamma;
        }
        desired.shadows.lift = settings.shadows;
        desired.midtones.gain = settings.midtones;
        desired.highlights.gain = settings.highlights;
        if *grading != desired {
            *grading = desired;
        }
        let desired = self::tonemapping(settings.tonemapping);
        if *tonemapping != desired {
            *tonemapping = desired;
        }
        // Run after graphics preferences. Reapply when bloom is re-enabled,
        // even when the lighting sliders themselves haven't changed.
        if let Some(mut bloom) = bloom {
            if bloom.intensity != settings.bloom_intensity {
                bloom.intensity = settings.bloom_intensity;
            }
            if bloom.prefilter.threshold != settings.bloom_threshold {
                bloom.prefilter.threshold = settings.bloom_threshold;
            }
            if bloom.low_frequency_boost != settings.bloom_spread {
                bloom.low_frequency_boost = settings.bloom_spread;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn a_hub_without_a_fill_light_takes_its_cool_light_from_all_round() {
        let hub = Settings::default().in_hub();
        assert_eq!(hub.around(false), Color::WHITE);
        let around = hub.around(true).to_linear();
        assert!(around.red > 1.0 && around.blue > around.red);
    }

    /// A scene lights its map, and the preset is back to the last number
    /// when the map leaves for the Colosseum or the hub.
    #[test]
    fn a_scenes_light_comes_and_goes_with_it() {
        use crate::arena_scene::{Front, Scene};
        let mut world = World::new();
        world.insert_resource(ClearColor::default());
        world.insert_resource(GlobalAmbientLight::default());
        for role in [ArenaLight::Key, ArenaLight::Fill] {
            world.spawn((role, DirectionalLight::default(), Transform::default()));
        }
        world.insert_resource(CharacterLight::default());
        world.spawn((
            Camera3d::default(),
            Exposure::default(),
            ColorGrading::default(),
            Tonemapping::Reinhard,
            super::super::graphics::weapon_bloom(),
        ));
        let mut lit = |scene: Option<&'static Scene>, hub: bool| {
            world.insert_resource(Front(scene));
            world.insert_resource(if hub {
                crate::hub::Hub::standing()
            } else {
                crate::hub::Hub::default()
            });
            world
                .run_system_once_with(apply, Settings::default())
                .unwrap();
            let ambient = world.resource::<GlobalAmbientLight>().clone();
            let mut lights = world.query::<(&DirectionalLight, &Transform)>();
            let lights: Vec<_> = lights
                .iter(&world)
                .map(|(light, at)| (light.illuminance, light.color, at.rotation))
                .collect();
            let character = *world.resource::<CharacterLight>();
            let mut cameras = world.query::<(&Exposure, &ColorGrading, &Tonemapping, &Bloom)>();
            let (exposure, grading, curve, bloom) = cameras.single(&world).unwrap();
            let glow = (
                bloom.intensity,
                bloom.prefilter.threshold,
                bloom.low_frequency_boost,
            );
            format!(
                "{} {:?} {lights:?} {} {grading:?} {curve:?} {glow:?} {character:?}",
                ambient.brightness, ambient.color, exposure.ev100
            )
        };
        let scene = Scene::of("drowned-cathedral");
        let (plain, hub) = (lit(None, false), lit(None, true));
        let own = lit(scene, false);
        assert!(own != plain && own != hub);
        assert_eq!(lit(scene, true), hub, "the hub is in front of it");
        assert_eq!(lit(None, false), plain);
        assert!(own.contains("AcesFitted") && own.contains("(0.3, 1.0, 0.55)"));
        for other in [&plain, &hub] {
            assert!(other.contains("Reinhard") && other.contains("(0.22, 0.8, 0.4)"));
        }
        // A scene that says nothing of the picture keeps the preset's.
        let mut quiet = scene.unwrap().clone();
        quiet.light.tonemapping = None;
        quiet.light.gamma = None;
        quiet.light.character_rim = None;
        quiet.light.character_lift_until = None;
        quiet.light.bloom_spread = None;
        let (preset, quiet) = (Settings::default(), Settings::default().in_scene(&quiet));
        assert_eq!(quiet.tonemapping, preset.tonemapping);
        assert_eq!(quiet.gamma, preset.gamma);
        assert_eq!(quiet.bloom_spread, preset.bloom_spread);
        assert_eq!(quiet.character.rim, preset.character.rim);
        assert_eq!(quiet.character.until, preset.character.until);
        // WebGL2 has no fill light: part of it comes from all round.
        let settings = Settings::default().in_scene(scene.unwrap());
        assert_eq!(settings.exposure, scene.unwrap().light.exposure);
        assert_eq!(settings.around(false), Color::WHITE);
        let around = settings.around(true).to_linear();
        assert!(around.blue > around.red && around.red > 1.0);
        assert_eq!(Settings::default().around(true), Color::WHITE);
    }

    #[test]
    fn the_hub_takes_its_own_exposure_and_the_arena_keeps_the_preset() {
        let preset = Settings::default();
        assert_eq!(preset.in_hub().exposure, preset.hub_exposure);
        // Its dusk is its own: a lower sun than the arena's.
        assert!(preset.in_hub().key_angles[0] < preset.key_angles[0]);
        // Hardly any contrast over the picture's own: more sinks dark stone.
        assert!(preset.in_hub().contrast <= 1.02);
        // Sun and sky both light the floor: turned past a quarter circle,
        // the same angles shine up from under it.
        for [pitch, yaw] in [preset.in_hub().key_angles, preset.in_hub().fill_angles] {
            assert!(shines([pitch, yaw]).y < -0.2, "{pitch}, {yaw}");
        }
        let mut values = [None; VALUE_COUNT];
        values[30] = Some(11.0);
        assert_eq!(Settings::from_values(values).in_hub().exposure, 11.0);
        assert_eq!(
            Settings::from_values([None; 30]).in_hub().exposure,
            preset.hub_exposure,
            "a shell without the value keeps the preset's"
        );
    }

    #[test]
    fn boundary_defaults_and_clamps_each_presentation_field() {
        for value in [None, Some(f64::NAN), Some(f64::INFINITY)] {
            assert_eq!(
                Settings::from_values([value; VALUE_COUNT]),
                Settings::default()
            );
        }
        let low = Settings::from_values([Some(-1000.0); VALUE_COUNT]);
        assert_eq!(low.background, [0.0; 3]);
        assert_eq!(low.exposure, 4.0);
        assert_eq!(low.ambient, 0.0);
        let high = Settings::from_values([Some(1e30); VALUE_COUNT]);
        assert_eq!(high.background, [1.0; 3]);
        assert_eq!(high.ambient, 3000.0);
        assert_eq!(high.key, 20000.0);
        assert_eq!(high.fill, 20000.0);
        assert_eq!(high.exposure, 14.0);
        assert_eq!(low.hub_exposure, 4.0);
        assert_eq!(high.hub_exposure, 14.0);
        assert_eq!(high.bloom_intensity, 1.0);
        assert_eq!(high.bloom_threshold, 5.0);
        assert_eq!(high.bloom_spread, 1.0);
        assert_eq!((low.saturation, high.saturation), (0.0, 2.0));
        assert_eq!((low.contrast, high.contrast), (0.5, 1.5));
        assert_eq!((low.gamma, high.gamma), (0.5, 1.5));
        assert_eq!((low.shadows, high.shadows), (-0.1, 0.2));
        assert_eq!((low.midtones, high.midtones), (0.25, 2.0));
        assert_eq!((low.highlights, high.highlights), (0.25, 2.0));
        assert_eq!((low.temperature, high.temperature), (-0.05, 0.05));
        assert_eq!((low.tint, high.tint), (-0.05, 0.05));
        assert_eq!(low.key_color, [0.0; 3]);
        assert_eq!(high.fill_color, [1.0; 3]);
        assert_eq!(low.key_angles, [5.0, -180.0]);
        assert_eq!(high.fill_angles, [90.0, 180.0]);
        assert_eq!((low.tonemapping, high.tonemapping), (0, 5));
        // Callback ordering matches the JavaScript control catalog.
        let explicit = Settings::from_values([
            Some(0.1),
            Some(0.2),
            Some(0.3),
            Some(700.0),
            Some(8000.0),
            Some(4000.0),
            Some(9.0),
            Some(0.5),
            Some(1.5),
            Some(0.6),
        ]);
        assert_eq!(explicit.background, [0.1, 0.2, 0.3]);
        assert_eq!(
            (
                explicit.ambient,
                explicit.key,
                explicit.fill,
                explicit.exposure
            ),
            (700.0, 8000.0, 4000.0, 9.0)
        );
        assert_eq!(
            (
                explicit.bloom_intensity,
                explicit.bloom_threshold,
                explicit.bloom_spread
            ),
            (0.5, 1.5, 0.6)
        );
    }

    #[test]
    fn updates_live_entities_and_preserves_unrelated_lights_and_bloom_toggle() {
        let mut world = World::new();
        world.insert_resource(ClearColor::default());
        world.insert_resource(GlobalAmbientLight::default());
        let key = world
            .spawn((
                ArenaLight::Key,
                DirectionalLight::default(),
                Transform::default(),
            ))
            .id();
        let fill = world
            .spawn((
                ArenaLight::Fill,
                DirectionalLight::default(),
                Transform::default(),
            ))
            .id();
        let other = world
            .spawn(DirectionalLight {
                illuminance: 123.0,
                ..default()
            })
            .id();
        let camera = world
            .spawn((
                Camera3d::default(),
                Exposure::default(),
                ColorGrading::default(),
                Tonemapping::Reinhard,
                super::super::graphics::weapon_bloom(),
            ))
            .id();
        let settings = Settings {
            ambient: 900.0,
            key: 10000.0,
            fill: 4500.0,
            exposure: 11.0,
            bloom_intensity: 0.6,
            saturation: 1.2,
            contrast: 1.1,
            gamma: 0.9,
            shadows: 0.05,
            midtones: 1.3,
            highlights: 0.7,
            temperature: 0.01,
            tint: -0.02,
            key_color: [0.7, 0.8, 0.9],
            fill_color: [0.9, 0.8, 0.7],
            key_angles: [45.0, 90.0],
            tonemapping: 2,
            ..default()
        };
        world.run_system_once_with(apply, settings).unwrap();
        assert_eq!(world.resource::<GlobalAmbientLight>().brightness, 900.0);
        assert_eq!(
            world.get::<DirectionalLight>(key).unwrap().illuminance,
            10000.0
        );
        assert_eq!(
            world.get::<DirectionalLight>(fill).unwrap().illuminance,
            4500.0
        );
        assert_eq!(
            world.get::<DirectionalLight>(other).unwrap().illuminance,
            123.0
        );
        assert_eq!(world.get::<Exposure>(camera).unwrap().ev100, 11.0);
        assert_eq!(world.get::<Bloom>(camera).unwrap().intensity, 0.6);
        let grading = world.get::<ColorGrading>(camera).unwrap();
        assert_eq!(grading.global.post_saturation, 1.2);
        assert_eq!(grading.global.temperature, 0.01);
        assert_eq!(grading.global.tint, -0.02);
        assert_eq!(grading.shadows.lift, 0.05);
        assert_eq!(grading.midtones.gain, 1.3);
        assert_eq!(grading.highlights.gain, 0.7);
        assert_eq!(grading.highlights.contrast, 1.1);
        assert_eq!(grading.midtones.gamma, 0.9);
        assert_eq!(
            *world.get::<Tonemapping>(camera).unwrap(),
            Tonemapping::AcesFitted
        );
        assert_eq!(
            world.get::<DirectionalLight>(key).unwrap().color,
            Color::srgb(0.7, 0.8, 0.9)
        );
        assert_eq!(
            world.get::<DirectionalLight>(fill).unwrap().color,
            Color::srgb(0.9, 0.8, 0.7)
        );
        assert_eq!(
            world.get::<Transform>(key).unwrap().rotation,
            Quat::from_euler(
                EulerRot::XYZ,
                -45_f32.to_radians(),
                90_f32.to_radians(),
                0.0
            )
        );
        world.entity_mut(camera).remove::<Bloom>();
        world.run_system_once_with(apply, settings).unwrap();
        assert!(world.get::<Bloom>(camera).is_none());
        world
            .entity_mut(camera)
            .insert(super::super::graphics::weapon_bloom());
        world.run_system_once_with(apply, settings).unwrap();
        assert_eq!(world.get::<Bloom>(camera).unwrap().intensity, 0.6);
        world
            .run_system_once_with(apply, Settings::default())
            .unwrap();
        assert_eq!(
            world.get::<Exposure>(camera).unwrap().ev100,
            Settings::default().exposure
        );
        // The shipped preset applies its own grade, so defaults are not identity.
        let defaults = Settings::default();
        let grading = world.get::<ColorGrading>(camera).unwrap();
        assert_eq!(grading.global.post_saturation, defaults.saturation);
        assert_eq!(grading.midtones.contrast, defaults.contrast);
        assert_eq!(grading.midtones.gamma, defaults.gamma);
        assert_eq!(grading.midtones.gain, defaults.midtones);
        assert_eq!(grading.shadows.lift, defaults.shadows);
        assert_eq!(grading.highlights.gain, defaults.highlights);
        assert_eq!(
            *world.get::<Tonemapping>(camera).unwrap(),
            Tonemapping::Reinhard
        );
    }

    #[test]
    fn appended_controls_keep_older_callbacks_compatible_and_follow_catalog_order() {
        assert_eq!(Settings::from_values([None; 10]), Settings::default());
        let mut values = [None; VALUE_COUNT];
        for (i, value) in [
            1.2, 1.1, 0.9, 0.05, 1.3, 0.7, 0.01, -0.02, 0.7, 0.8, 0.9, 0.9, 0.8, 0.7, 45.0, 90.0,
            30.0, -60.0, 1.0,
        ]
        .into_iter()
        .enumerate()
        {
            values[10 + i] = Some(value);
        }
        let settings = Settings::from_values(values);
        assert_eq!(
            (settings.saturation, settings.contrast, settings.gamma),
            (1.2, 1.1, 0.9)
        );
        assert_eq!(
            (settings.shadows, settings.midtones, settings.highlights),
            (0.05, 1.3, 0.7)
        );
        assert_eq!((settings.temperature, settings.tint), (0.01, -0.02));
        assert_eq!(settings.key_color, [0.7, 0.8, 0.9]);
        assert_eq!(settings.fill_color, [0.9, 0.8, 0.7]);
        assert_eq!(settings.key_angles, [45.0, 90.0]);
        assert_eq!(settings.fill_angles, [30.0, -60.0]);
        assert_eq!(settings.tonemapping, 1);
    }
}
