//! What an arena map with art of its own looks like: its models, light, sky,
//! fog, water and weather, from `assets/arenas/<map>/scene.json`. The rules
//! know none of it. A map without such a file (the Colosseum) is drawn by
//! `venue` alone.
use bevy::prelude::*;
use serde::Deserialize;

use crate::live::Data;

pub(crate) mod flood;
pub(crate) mod gates;
pub(crate) mod ground;
pub(crate) mod models;
pub(crate) mod rain;

/// One map's scene file.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Scene {
    /// The painted sky, under `assets/`: `sky.png` or `sky-<name>.png`, in
    /// `textures/` or the map's own folder (`gpu_textures::has_copy`).
    pub sky: String,
    pub light: Light,
    pub fog: Fog,
    pub models: Vec<Placed>,
    pub lamps: Vec<Lamp>,
    /// None of these is drawn where the file does not give it.
    pub window: Option<Window>,
    pub water: Option<Water>,
    pub rain: Option<Rain>,
}

/// The fields of the hub's `look.json`, and the exposure.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Light {
    pub key_light: f32,
    pub key_color: [f32; 3],
    /// The preset's two turns (degrees), first about east, then about up
    /// (`lighting::turned`). They are not height and bearing: light from due
    /// west or east, `h` degrees high, is `[90, ∓(90 - h)]`.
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
    /// How the picture is made of the light: the numbers of the same names
    /// in `assets/lighting.json`, which hold where a scene gives none.
    pub tonemapping: Option<u8>,
    pub gamma: Option<f32>,
    pub saturation: Option<f32>,
    pub character_rim: Option<f32>,
    pub character_lift: Option<f32>,
    pub character_lift_until: Option<f32>,
    pub bloom_intensity: Option<f32>,
    pub bloom_threshold: Option<f32>,
    pub bloom_spread: Option<f32>,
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
    /// The parts of the plain grey layout (`venue::shell`) it takes the
    /// place of; those no model names are still drawn.
    #[serde(default)]
    pub replaces: Vec<Part>,
    /// What it does besides standing there.
    pub role: Option<Role>,
}

/// A model that takes part in the round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Role {
    /// A leaf of the gates the map file says swing, in place of the plain
    /// one: it stands at each leaf's hinge, its +x along the closed leaf, and
    /// neither `at` nor `turn` counts.
    Leaf,
}

/// A part of the plain grey layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Part {
    /// The tall pillars.
    Pillars,
    /// The pillars with a height of their own.
    LowCovers,
    /// The long walls, the low blocks and the round stones.
    Blocks,
    /// The floor and the slab under it.
    Floor,
    Water,
    NorthWall,
    SouthWall,
    WestWall,
    EastWall,
    /// The starting rooms' walls and roofs.
    Rooms,
    RoomFloors,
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

/// How high the water stands over the rules' flat floor (metres). Where it
/// lies and how deep is in the cathedral's own table (`ground`), so no other
/// map can have it yet.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Water {
    pub surface: f32,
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
pub(crate) static SCENES: [(&str, Data<Scene>); 2] = [
    (
        "candle-crypt",
        Data::new(
            "assets/arenas/candle-crypt/scene.json",
            include_str!("../../../assets/arenas/candle-crypt/scene.json"),
            |text| serde_json::from_str(text).map_err(|error| error.to_string()),
        ),
    ),
    (
        "drowned-cathedral",
        Data::new(
            "assets/arenas/drowned-cathedral/scene.json",
            include_str!("../../../assets/arenas/drowned-cathedral/scene.json"),
            |text| serde_json::from_str(text).map_err(|error| error.to_string()),
        ),
    ),
];

impl Scene {
    /// The scene of the built-in map with this id, if it has one.
    pub(crate) fn of(id: &str) -> Option<&'static Scene> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((tried, scene)) = *TRIED.lock().unwrap()
            && tried == id
        {
            return Some(scene);
        }
        SCENES
            .iter()
            .find(|(known, _)| *known == id)
            .map(|(_, scene)| scene.get())
    }

    /// Whether a model takes the place of this part of the grey layout.
    pub(crate) fn replaces(&self, part: Part) -> bool {
        self.models.iter().any(|m| m.replaces.contains(&part))
    }

    /// Whether a model has this part in the round.
    pub(crate) fn has(&self, role: Role) -> bool {
        self.models.iter().any(|m| m.role == Some(role))
    }

    /// Shows a map with the scene of a file, or in another exposure; with
    /// neither, its own again. For native stills (`still`).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn try_out(id: &'static str, file: Option<&std::path::Path>, exposure: Option<f32>) {
        *TRIED.lock().unwrap() = None;
        if file.is_none() && exposure.is_none() {
            return;
        }
        let scene = match file {
            Some(file) => {
                let text = std::fs::read_to_string(file).expect("the scene file can be read");
                Some(serde_json::from_str(&text).expect("the scene file holds a scene"))
            }
            None => Self::of(id).cloned(),
        };
        let Some(mut scene): Option<Scene> = scene else {
            return;
        };
        if let Some(exposure) = exposure {
            scene.light.exposure = exposure;
        }
        // A few kilobytes a view, for as long as the stills take.
        *TRIED.lock().unwrap() = Some((id, Box::leak(Box::new(scene))));
    }
}

/// The scene a native still tries in place of a map's own.
#[cfg(not(target_arch = "wasm32"))]
static TRIED: std::sync::Mutex<Option<(&str, &Scene)>> = std::sync::Mutex::new(None);

/// The scene of the arena map in front of the player: none in the hub and
/// the launcher, and none over a map without art of its own. Whatever draws
/// a part of a scene starts and stops by this. It also changes when the map
/// is built anew under the same scene: every `VenueEntity` of before is then
/// gone, so whoever sees it change spawns its own again.
#[derive(Resource, Clone, Copy, Default)]
pub(crate) struct Front(pub(crate) Option<&'static Scene>);

/// Keeps [`Front`] in step with the map that stands. Runs after the venue is
/// built or taken down (`map_package::drive`, `rebuild_venue`).
pub(crate) fn show(
    mut front: ResMut<Front>,
    package: Res<crate::map_package::Package>,
    map: Res<crate::ActiveMap>,
    hub: Option<Res<crate::hub::Hub>>,
    practice: Option<Res<crate::Practice>>,
) {
    let stands = package.wanted() && package.standing() == Some(map.id());
    let hidden = hub.is_some_and(|hub| hub.active())
        || practice.is_some_and(|practice| practice.zone.is_some());
    let scene = map.scene().filter(|_| stands && !hidden);
    let same = match (front.0, scene) {
        (Some(shown), Some(scene)) => std::ptr::eq(shown, scene) && !map.is_changed(),
        (None, None) => true,
        _ => false,
    };
    if !same {
        front.0 = scene;
    }
}

pub(crate) struct ArenaScenePlugin;

impl Plugin for ArenaScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Front>()
            .init_resource::<models::Models>()
            .add_plugins((ground::GroundPlugin, flood::FloodPlugin, rain::RainPlugin));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_file_reads_and_belongs_to_a_map() {
        for (id, _) in &SCENES {
            assert!(Scene::of(id).is_some());
            assert!(arena_map::built_in(id).is_some(), "{id}");
            let water = Scene::of(id).unwrap().water;
            assert!(water.is_none() || *id == "drowned-cathedral", "{id}");
        }
        assert!(Scene::of("colosseum").is_none());
    }

    /// The least a scene file has to say, and the most a model can.
    #[test]
    fn what_a_scene_does_not_give_it_does_not_have() {
        let own = include_str!("../../../assets/arenas/drowned-cathedral/scene.json");
        let mut file: serde_json::Value = serde_json::from_str(own).unwrap();
        let fields = file.as_object_mut().unwrap();
        for optional in ["window", "water", "rain"] {
            assert!(fields.remove(optional).is_some());
        }
        file["models"] =
            serde_json::json!([{ "file": "leaf", "role": "leaf" }, { "file": "rock" }]);
        let scene: Scene = serde_json::from_value(file).unwrap();
        assert!(scene.window.is_none() && scene.water.is_none() && scene.rain.is_none());
        assert!(scene.has(Role::Leaf));
        assert_eq!(scene.models[1].role, None);
    }

    /// Both lights shine down; the cathedral's key from the west, 60 degrees
    /// high, its fill from the east.
    #[test]
    fn a_scenes_lights_shine_down_from_where_they_are_meant_to() {
        for (id, _) in &SCENES {
            let light = Scene::of(id).unwrap().light;
            for angles in [light.key_angles, light.fill_angles] {
                assert!(crate::lighting::shines(angles).y < -0.2, "{id} {angles:?}");
            }
        }
        let light = Scene::of("drowned-cathedral").unwrap().light;
        let key = crate::lighting::shines(light.key_angles);
        assert!((key - Vec3::new(0.5, -0.866, 0.0)).length() < 0.01, "{key}");
        let fill = crate::lighting::shines(light.fill_angles);
        assert!(fill.x < -0.7 && fill.z.abs() < 0.01, "{fill}");
    }
}
