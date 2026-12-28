use super::*;
use bevy::mesh::Indices;

/// The slab keeper shares the effect mesh's vertex layout and index
/// format, so the two always land in one GPU slab, and the keeper is
/// never the mesh the frame rewrites.
#[test]
fn the_slab_keeper_matches_the_effect_mesh_and_is_left_alone() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .init_asset::<bevy::gltf::Gltf>()
        .init_resource::<Layers>()
        .init_resource::<Shapes>()
        .add_systems(Startup, spawn);
    app.update();
    let world = app.world_mut();
    let batch = world
        .query::<&FxBatch>()
        .single(world)
        .expect("the effect mesh is spawned")
        .0
        .clone();
    let keeper = world.resource::<SlabKeeper>().0.clone();
    assert_ne!(batch.id(), keeper.id());
    let meshes = world.resource::<Assets<Mesh>>();
    let (batch_mesh, keeper_mesh) = (meshes.get(&batch).unwrap(), meshes.get(&keeper).unwrap());
    assert_eq!(batch_mesh.get_vertex_size(), keeper_mesh.get_vertex_size());
    assert_eq!(
        batch_mesh
            .attributes()
            .map(|(attribute, _)| attribute.id)
            .collect::<Vec<_>>(),
        keeper_mesh
            .attributes()
            .map(|(attribute, _)| attribute.id)
            .collect::<Vec<_>>()
    );
    assert!(matches!(keeper_mesh.indices(), Some(Indices::U32(_))));
    assert!(matches!(batch_mesh.indices(), Some(Indices::U32(_))));
}
