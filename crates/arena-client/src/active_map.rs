//! The map in play, the editor's changes to it, and the venue built from it.

#[cfg(test)]
mod tests;

use arena_map::MapFile;
use bevy::prelude::*;

use crate::network::receive::Net;
use crate::orbit::Orbit;
use crate::practice::{Practice, restart};
use crate::{arena_scene, platform, props, venue};

/// The map in play. Replacing it rebuilds the venue and starts a fresh round.
/// Beside it the hash of the built-in map it is or was edited from: its
/// identity, by which the scene loads and frees it (`map_package`).
#[derive(Resource)]
pub(crate) struct ActiveMap(pub(crate) MapFile, pub(crate) u64);
impl Default for ActiveMap {
    fn default() -> Self {
        Self::built_in(&arena_map::built_ins()[0])
    }
}
impl ActiveMap {
    pub(crate) fn built_in(map: &arena_map::BuiltIn) -> Self {
        Self(map.map.clone(), map.hash)
    }
    pub(crate) fn id(&self) -> u64 {
        self.1
    }
    /// The art of its own it has, if any; an edited map keeps its map's.
    pub(crate) fn scene(&self) -> Option<&'static arena_scene::Scene> {
        arena_scene::Scene::of(arena_map::built_in_by_hash(self.1)?.id)
    }
}
/// The last map revision received from the editor, if any.
#[derive(Resource, Default)]
pub(crate) struct MapEdits {
    pub(crate) revision: Option<f64>,
}
/// Applies a map revision from the browser editor. A valid, different map
/// becomes active (rebuilding the venue); the round continues when every
/// fighter is still walkable and restarts otherwise. Problems are reported
/// back and the current map stays in play.
pub(crate) fn apply_map_edits(
    mut edits: ResMut<MapEdits>,
    mut map: ResMut<ActiveMap>,
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    net: Res<Net>,
) {
    // A network match plays on the server's map; edits wait until it ends.
    // So do they while the Proving Ground is open, on ground of its own.
    if net.session.is_some() || practice.zone.is_some() {
        return;
    }
    let Some((revision, json)) = platform::read_map() else {
        return;
    };
    if edits.revision == Some(revision) {
        return;
    }
    edits.revision = Some(revision);
    let errors = match arena_map::parse(&json) {
        Ok(next) => {
            if next != map.0 {
                // Keep the round (and the camera) while everyone still has
                // somewhere to stand, so editing previews in place.
                if !practice.arena.relayout(next.layout.clone()) {
                    let size = practice.arena.fighters().len() / 2;
                    restart(&mut practice, &mut orbit, &next, size);
                }
                map.0 = next;
            }
            Vec::new()
        }
        Err(errors) => errors,
    };
    platform::map_status(&map_status_json(revision, &errors));
}
fn map_status_json(revision: f64, errors: &[String]) -> String {
    format!(
        r#"{{"revision":{revision},"errors":{}}}"#,
        serde_json::to_string(errors).expect("strings serialize")
    )
}
/// Replaces the venue with one built from the active map.
#[allow(clippy::too_many_arguments)]
pub(crate) fn rebuild_venue(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Res<venue::VenueAssets>,
    server: Res<AssetServer>,
    (mut prop_models, mut scene_models): (
        ResMut<props::PropModels>,
        ResMut<arena_scene::models::Models>,
    ),
    map: Res<ActiveMap>,
    old: Query<Entity, With<venue::VenueEntity>>,
    mut orbit: ResMut<Orbit>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let scene = map.scene();
    venue::spawn(&mut commands, &mut meshes, &assets, &map.0, scene);
    if let (Some(scene), Some(built_in)) = (scene, arena_map::built_in_by_hash(map.id())) {
        arena_scene::models::spawn(&mut commands, &mut scene_models, built_in.id, &map.0, scene);
    }
    props::spawn(&mut commands, &server, &mut prop_models, &map.0);
    // The previous eye may now be inside new geometry.
    orbit.eye = None;
}
