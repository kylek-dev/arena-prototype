use arena_sim::arena::ArenaCommand;
use bevy::prelude::*;

use crate::active_map::{ActiveMap, MapEdits, apply_map_edits, rebuild_venue};
use crate::network::receive::Net;
use crate::orbit::{Orbit, SpectatorCamera};
use crate::practice::Practice;
use crate::{appearance, arena_scene, platform, props, venue};

#[test]
fn editor_maps_rebuild_the_venue_keep_or_restart_rounds_and_report_problems() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<Image>()
        .init_resource::<ActiveMap>()
        .init_resource::<MapEdits>()
        .init_resource::<props::PropModels>()
        .init_resource::<arena_scene::models::Models>()
        .init_asset::<WorldAsset>()
        .insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .init_resource::<Net>()
        .init_resource::<Orbit>()
        .init_resource::<SpectatorCamera>()
        .init_resource::<appearance::Preview>()
        .add_systems(
            Update,
            (
                apply_map_edits,
                rebuild_venue.run_if(resource_changed::<ActiveMap>),
            )
                .chain(),
        );
    let assets = {
        let world = app.world_mut();
        let (mut meshes, mut materials, mut images) = (
            world.remove_resource::<Assets<Mesh>>().unwrap(),
            world.remove_resource::<Assets<StandardMaterial>>().unwrap(),
            world.remove_resource::<Assets<Image>>().unwrap(),
        );
        let assets = venue::VenueAssets::new(
            &mut meshes,
            &mut materials,
            &mut images,
            &arena_map::colosseum(),
        );
        world.insert_resource(meshes);
        world.insert_resource(materials);
        world.insert_resource(images);
        assets
    };
    app.insert_resource(assets);
    app.update();
    let count = |app: &mut App| {
        app.world_mut()
            .query_filtered::<(), With<venue::VenueEntity>>()
            .iter(app.world())
            .count()
    };
    let initial = count(&mut app);
    assert!(initial > 100);
    // A valid edit: one pillar fewer and a wider floor.
    let mut value: serde_json::Value = serde_json::from_str(arena_map::COLOSSEUM_JSON).unwrap();
    value["pillars"].as_array_mut().unwrap().pop();
    value["floor"]["width"] = 120.into();
    value["ground"] = "sand".into();
    value["props"] = serde_json::json!([
        { "model": "Barrel", "x": 3, "z": 4 },
        { "model": "Barrel", "x": -3, "z": 4, "rotation": 45 },
        { "model": "Bench", "x": 0, "z": -6 }
    ]);
    app.world_mut()
        .resource_mut::<Practice>()
        .arena
        .step(&[ArenaCommand::Move {
            actor: 0,
            x: 1000,
            z: 0,
        }]);
    *platform::MAP.lock().unwrap() = Some((1.0, value.to_string()));
    app.update();
    let status = platform::STATUS.lock().unwrap().clone().unwrap();
    assert_eq!(status, r#"{"revision":1,"errors":[]}"#);
    assert_eq!(app.world().resource::<ActiveMap>().0.layout.half_x, 60_000);
    assert_eq!(
        app.world().resource::<ActiveMap>().0.layout.pillars.len(),
        3
    );
    // Everyone can still stand where they are, so the round continues.
    let practice = app.world().resource::<Practice>();
    assert_eq!(practice.arena.tick(), 1);
    assert_eq!(practice.arena.layout().half_x, 60_000);
    let player = practice.arena.fighters()[0].position;
    assert_ne!(player, practice.arena.layout().spawns(0)[0]);
    assert_ne!(count(&mut app), initial);
    let mut props = app
        .world_mut()
        .query_filtered::<&Name, (With<venue::VenueEntity>, With<WorldAssetRoot>)>();
    assert_eq!(props.iter(app.world()).count(), 3);
    // Two barrels share one loaded model.
    assert_eq!(app.world().resource::<props::PropModels>().len(), 2);
    // Sliding the player's starting room away leaves them inside the
    // stands, so the round restarts at the map's spawns.
    assert!(
        player.z > 42_000,
        "the player is still in the starting room"
    );
    value["rooms"][0]["offset"] = 20.into();
    *platform::MAP.lock().unwrap() = Some((1.5, value.to_string()));
    app.update();
    let practice = app.world().resource::<Practice>();
    assert_eq!(practice.arena.tick(), 0);
    assert_eq!(
        practice.arena.fighters()[0].position,
        practice.arena.layout().spawns(0)[0]
    );
    // An invalid edit is reported and leaves the current map in play.
    value["rooms"][0]["ceiling"] = 4.into();
    *platform::MAP.lock().unwrap() = Some((2.0, value.to_string()));
    app.update();
    let status = platform::STATUS.lock().unwrap().clone().unwrap();
    assert!(status.contains(r#""revision":2"#) && status.contains("three character heights"));
    assert_eq!(
        app.world().resource::<ActiveMap>().0.layout.pillars.len(),
        3
    );
    // The same revision is not re-applied every frame.
    *platform::STATUS.lock().unwrap() = None;
    app.update();
    assert!(platform::STATUS.lock().unwrap().is_none());
    *platform::MAP.lock().unwrap() = None;
}
