//! A scene's models and lamps: loaded a few at a time while the page's match
//! loading screen waits for them (`startup`), dropped with the map's package
//! (`map_package`), and drawn as its scene file says.
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::{Role, Scene, gates::Gate};
use crate::hub::{ModelQueue, model_finished};
use crate::venue::VenueEntity;

/// The layer of what is not drawn but casts a shadow. The key light sees it
/// besides the layer everything else is on (`key_layers`); the camera, which
/// has only that one, does not. Bevy tests a mesh's layers against the
/// light's for its shadow maps and against the camera's for the picture,
/// both on the CPU, so WebGL2 and WebGPU do the same.
pub(crate) const SHADOW_LAYER: usize = 30;

/// The layers the key light sees.
pub(crate) fn key_layers() -> RenderLayers {
    RenderLayers::from_layers(&[0, SHADOW_LAYER])
}

/// The model files of the map that stands, each loaded once however often
/// it is placed.
#[derive(Resource)]
pub(crate) struct Models {
    files: Vec<(String, Option<Handle<WorldAsset>>)>,
    queue: ModelQueue,
}

impl Default for Models {
    fn default() -> Self {
        let at_once = crate::loading::Settings::get().hub_models_at_once();
        Self {
            files: Vec::new(),
            queue: ModelQueue::new([], at_once),
        }
    }
}

impl Models {
    /// Lets go of every model, with the map they belong to.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// How many of the files have loaded with all they use, or failed to,
    /// of how many.
    pub(crate) fn progress(&self, server: &AssetServer) -> (usize, usize) {
        let done = |handle: &Option<Handle<WorldAsset>>| {
            handle
                .as_ref()
                .is_some_and(|handle| model_finished(server, handle))
        };
        let done = self.files.iter().filter(|(_, handle)| done(handle));
        (done.count(), self.files.len())
    }

    /// The place of a file in the list, which it joins if it is new.
    fn want(&mut self, path: String) -> usize {
        if let Some(at) = self.files.iter().position(|(known, _)| *known == path) {
            return at;
        }
        let at = self.files.len();
        self.files.push((path, None));
        self.queue.push(at);
        at
    }
}

/// A placed model: which file, and how it takes part in the shadows.
#[derive(Component)]
pub(crate) struct SceneModel {
    file: usize,
    casts: bool,
    shadow_only: bool,
}

/// Places a scene's models, whose files then load (`load`), and its lamps.
pub(crate) fn spawn(
    commands: &mut Commands,
    models: &mut Models,
    id: &str,
    map: &arena_map::MapFile,
    scene: &Scene,
) {
    for placed in &scene.models {
        let file = models.want(format!("arenas/{id}/models/{}.glb", placed.file));
        let stand = |commands: &mut Commands, at: Transform| {
            let model = SceneModel {
                file,
                casts: placed.casts,
                shadow_only: placed.shadow_only,
            };
            let name = Name::new(format!("Arena {}", placed.file));
            commands
                .spawn((VenueEntity, name, model, at, Visibility::default()))
                .observe(dress)
                .id()
        };
        match placed.role {
            None => {
                let turn = Quat::from_rotation_y(placed.turn.to_radians());
                let at = Transform::from_translation(Vec3::from(placed.at)).with_rotation(turn);
                stand(commands, at);
            }
            Some(Role::Leaf) => {
                for (shut, open, _) in crate::venue::leaves(map) {
                    let (gate, at) = Gate::swinging(shut, open);
                    let entity = stand(commands, at);
                    commands.entity(entity).insert(gate);
                }
            }
        }
    }
    for lamp in &scene.lamps {
        let [red, green, blue] = lamp.color;
        commands.spawn((
            VenueEntity,
            Name::new("Arena lamp"),
            PointLight {
                color: Color::srgb(red, green, blue),
                intensity: lamp.lumens,
                range: lamp.range,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(Vec3::from(lamp.at)),
        ));
    }
}

/// Starts the files whose turn it is and gives each placed model its own as
/// soon as that has started.
pub(crate) fn load(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut models: ResMut<Models>,
    waiting: Query<(Entity, &SceneModel), Without<WorldAssetRoot>>,
) {
    if !models.queue.is_empty() {
        let Models { files, queue } = &mut *models;
        let start = queue.next(|at| {
            let handle = files[at].1.as_ref();
            handle.is_none_or(|handle| model_finished(&server, handle))
        });
        for at in start {
            let path = files[at].0.clone();
            files[at].1 = Some(server.load(GltfAssetLabel::Scene(0).from_asset(path)));
        }
    }
    for (entity, model) in &waiting {
        if let Some((_, Some(handle))) = models.files.get(model.file) {
            commands
                .entity(entity)
                .insert(WorldAssetRoot(handle.clone()));
        }
    }
}

/// Marks a model's meshes for the shadow maps, before anything is drawn of
/// them and before `pipeline_pacing` and `shadow_casters` look at them.
fn dress(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    models: Query<&SceneModel>,
    children: Query<&Children>,
    meshes: Query<(), With<Mesh3d>>,
) {
    let Ok(model) = models.get(ready.entity) else {
        return;
    };
    for entity in children.iter_descendants(ready.entity) {
        if !meshes.contains(entity) {
            continue;
        }
        if model.shadow_only {
            commands
                .entity(entity)
                .insert(RenderLayers::layer(SHADOW_LAYER));
        } else if !model.casts {
            commands.entity(entity).insert(NotShadowCaster);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A GLB of one triangle.
    fn triangle() -> Vec<u8> {
        let mut bin = Vec::new();
        for value in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
            bin.extend(value.to_le_bytes());
        }
        let json = serde_json::json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "materials": [{}],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 }, "material": 0 }] }],
            "buffers": [{ "byteLength": bin.len() }],
            "bufferViews": [{ "buffer": 0, "byteLength": bin.len() }],
            "accessors": [{
                "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                "min": [0, 0, 0], "max": [1, 1, 0]
            }]
        });
        let mut json = json.to_string().into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut glb = b"glTF".to_vec();
        let length = 12 + 8 + json.len() + 8 + bin.len();
        for word in [2, length as u32, json.len() as u32, 0x4E4F_534A] {
            glb.extend(word.to_le_bytes());
        }
        glb.extend(&json);
        for word in [bin.len() as u32, 0x004E_4942] {
            glb.extend(word.to_le_bytes());
        }
        glb.extend(bin);
        glb
    }

    #[test]
    fn models_load_past_a_missing_one_cast_as_told_and_are_let_go() {
        let root = std::env::temp_dir().join(format!("pitborn-scene-{}", std::process::id()));
        let folder = root.join("arenas/test/models");
        std::fs::create_dir_all(&folder).unwrap();
        for file in ["plain", "caster", "shape"] {
            std::fs::write(folder.join(file).with_extension("glb"), triangle()).unwrap();
        }
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: root.to_string_lossy().into_owned(),
                ..default()
            },
            bevy::world_serialization::WorldSerializationPlugin,
            bevy::mesh::MeshPlugin,
            AnimationPlugin,
            bevy::gltf::GltfPlugin::default(),
        ))
        .init_asset::<Image>()
        .init_asset::<StandardMaterial>()
        .register_type::<Mesh3d>()
        .register_type::<MeshMaterial3d<StandardMaterial>>()
        .init_resource::<Models>()
        .add_systems(Update, load);
        app.finish();
        app.cleanup();
        let mut scene = Scene::of("drowned-cathedral").unwrap().clone();
        scene.models = serde_json::from_value(serde_json::json!([
            { "file": "plain", "at": [1, 2, 3], "turn": 90 },
            { "file": "plain" },
            { "file": "missing" },
            { "file": "caster", "casts": true },
            { "file": "shape", "shadowOnly": true }
        ]))
        .unwrap();
        let world = app.world_mut();
        world.resource_scope(|world, mut models: Mut<Models>| {
            let map = &arena_map::built_in("drowned-cathedral").unwrap().map;
            spawn(&mut world.commands(), &mut models, "test", map, &scene);
        });
        world.flush();
        let server = world.resource::<AssetServer>().clone();
        assert_eq!(world.resource::<Models>().progress(&server), (0, 4));
        let mut frames = 0;
        while app.world().resource::<Models>().progress(&server).0 < 4 {
            app.update();
            std::thread::yield_now();
            frames += 1;
            assert!(frames < 1_000_000, "a missing file holds nothing up");
        }
        for _ in 0..4 {
            app.update();
        }
        let world = app.world_mut();
        let mut drawn = world.query::<(&Mesh3d, Has<NotShadowCaster>, Option<&RenderLayers>)>();
        let mut found: Vec<_> = drawn
            .iter(world)
            .map(|(_, silent, layers)| (silent, layers.cloned()))
            .collect();
        found.sort_by_key(|(silent, layers)| (!silent, layers.is_some()));
        let shape = RenderLayers::layer(SHADOW_LAYER);
        assert_eq!(
            found,
            [
                (true, None),
                (true, None),
                (false, None),
                (false, Some(shape.clone()))
            ]
        );
        // The light sees it, a camera does not.
        assert!(key_layers().intersects(&shape));
        assert!(key_layers().intersects(&RenderLayers::default()));
        assert!(!RenderLayers::default().intersects(&shape));
        let mut placed = world.query::<(&SceneModel, &Transform)>();
        let turned = placed
            .iter(world)
            .map(|(_, at)| *at)
            .find(|at| at.translation == Vec3::new(1.0, 2.0, 3.0))
            .unwrap();
        assert!((turned.rotation * Vec3::X - Vec3::NEG_Z).length() < 1e-5);

        // Gone with the map: no mesh and no material is left.
        let entities: Vec<_> = world
            .query_filtered::<Entity, With<VenueEntity>>()
            .iter(world)
            .collect();
        for entity in entities {
            world.entity_mut(entity).despawn();
        }
        world.resource_mut::<Models>().clear();
        for _ in 0..8 {
            app.update();
        }
        let world = app.world();
        assert_eq!(world.resource::<Assets<Mesh>>().len(), 0);
        assert_eq!(world.resource::<Assets<StandardMaterial>>().len(), 0);
        assert_eq!(world.resource::<Assets<WorldAsset>>().len(), 0);
        let _ = std::fs::remove_dir_all(&root);
    }
}
