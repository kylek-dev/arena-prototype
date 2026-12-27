//! What an arena map with art of its own looks like: its models, light, sky,
//! fog, water and weather, from `assets/arenas/<map>/scene.json`. The rules
//! know none of it. A map without such a file (the Colosseum) is drawn by
//! `venue` alone.
use bevy::prelude::*;
use serde::Deserialize;

pub(crate) mod flood;
pub(crate) mod ground;
pub(crate) mod rain;

/// One map's scene file.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Scene {
    /// The painted sky, under `assets/`.
    pub sky: String,
    pub light: Light,
    pub fog: Fog,
    pub models: Vec<Placed>,
    pub lamps: Vec<Lamp>,
    pub window: Window,
    pub water: Water,
    pub rain: Rain,
}

/// The fields of the hub's `look.json`, and the exposure.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Light {
    pub key_light: f32,
    pub key_color: [f32; 3],
    /// Down from level and round from north (degrees), as the preset's.
    pub key_angles: [f32; 2],
    pub fill_light: f32,
    pub fill_color: [f32; 3],
    pub fill_angles: [f32; 2],
    /// How much of the fill comes from all round instead, where the renderer
    /// draws only one directional light (WebGL2).
    pub fill_around: f32,
    pub ambient: f32,
    pub sky_light: f32,
    pub sky_brightness: f32,
    pub contrast: f32,
    pub exposure: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fog {
    pub color: [f32; 3],
    pub density: f32,
}

/// A model file of the map's own folder, standing at `at` (metres, x east,
/// y up, z south), turned `turn` degrees counter-clockwise from above.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Placed {
    /// `<file>.glb` in the map's `models` folder.
    pub file: String,
    #[serde(default)]
    pub at: [f32; 3],
    #[serde(default)]
    pub turn: f32,
    /// Whether it casts a shadow.
    #[serde(default)]
    pub casts: bool,
    /// Not drawn, only casting: the plain shape that stands in for one with
    /// too many triangles for the shadow map.
    #[serde(default)]
    pub shadow_only: bool,
}

/// A light without a shadow or a flame.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lamp {
    pub at: [f32; 3],
    pub color: [f32; 3],
    pub lumens: f32,
    pub range: f32,
}

/// The lit glass's upright rectangle in the east wall, for its reflection.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Window {
    pub x: f32,
    pub z: f32,
    pub sill: f32,
    pub width: f32,
    pub height: f32,
}

/// Heights over the rules' flat floor (metres).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Water {
    pub surface: f32,
    pub floor: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rain {
    pub streaks: u32,
    /// No streak comes nearer the eye than this (metres).
    pub near: f32,
    pub opacity: f32,
    /// Streaks left, beyond the walls, with the weather reduced.
    pub outside: u32,
}

/// Every scene file, by map id.
const FILES: [(&str, &str); 1] = [(
    "drowned-cathedral",
    include_str!("../../../assets/arenas/drowned-cathedral/scene.json"),
)];

impl Scene {
    /// The scene of the built-in map with this id, if it has one.
    pub(crate) fn of(id: &str) -> Option<&'static Scene> {
        use std::sync::OnceLock;
        static SCENES: OnceLock<Vec<(&str, Scene)>> = OnceLock::new();
        SCENES
            .get_or_init(|| {
                FILES
                    .iter()
                    .map(|&(id, json)| {
                        let scene = serde_json::from_str(json);
                        (id, scene.unwrap_or_else(|error| panic!("{id}: {error}")))
                    })
                    .collect()
            })
            .iter()
            .find(|(known, _)| *known == id)
            .map(|(_, scene)| scene)
    }
}

/// The scene of the arena map in front of the player: none in the hub and
/// the launcher, and none over a map without art of its own. Whatever draws
/// a part of a scene starts and stops by this.
#[derive(Resource, Clone, Copy, Default)]
pub(crate) struct Front(pub(crate) Option<&'static Scene>);

pub(crate) struct ArenaScenePlugin;

impl Plugin for ArenaScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Front>().add_plugins((
            ground::GroundPlugin,
            flood::FloodPlugin,
            rain::RainPlugin,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_file_reads_and_belongs_to_a_map() {
        for (id, _) in FILES {
            assert!(Scene::of(id).is_some());
            assert!(arena_map::built_in(id).is_some(), "{id}");
        }
        assert!(Scene::of("colosseum").is_none());
    }
}
