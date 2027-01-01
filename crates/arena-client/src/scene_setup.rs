//! What stands in the world from the start: the first bodies, the effects'
//! meshes, the lights and the camera.

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;

use crate::fighters::{FighterVisual, STARTING_VISUALS, material, world};
use crate::practice::Practice;
use crate::{
    animation, appearance, arena_scene, bond_tether, character, graphics, ground_areas,
    ground_reticle, haze, hub, humanoid, lighting, lightning, palette, platform, raised_walls,
    relay_thread, spell_vfx, target_marker, textures,
};

#[allow(clippy::too_many_arguments)]
pub(crate) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut images: ResMut<Assets<Image>>,
    practice: Res<Practice>,
) {
    let model_id = platform::character_model();
    // Kit-built clients start from the browser's saved appearance roster so the
    // player's first model loaded is already the right kit.
    let initial_roster = (model_id.as_deref() == Some(appearance::KITS_MODEL))
        .then(platform::read_appearance)
        .flatten()
        .and_then(|(_, json)| appearance::parse_roster(&json));
    let kit = initial_roster.as_ref().and_then(|roster| roster[0].clone());
    let mut character = character::CharacterModel::load(
        match &kit {
            Some(spec) => Some(appearance::kit_profile(&spec.kit)),
            None => model_id.and_then(|id| character::Profile::from_id(&id)),
        },
        &asset_server,
        &mut graphs,
    );
    character.kit = kit.is_some();
    let mut kit_cache = character::KitCache::default();
    if character.kit {
        kit_cache.insert_from_model(&character);
    }
    // The player's model is spawned once its file has loaded: a kit by
    // `appearance::switch_kit`, a single model by `character::resolve_assets`.
    commands.insert_resource(character);
    commands.insert_resource(kit_cache);
    // An arena map, its textures and its sky load only when one is needed
    // (`map_package`), and the hub's models after the loading screen, a few
    // at a time (`hub::load_models`).
    commands.insert_resource(hub::HubAssets::new());
    let teal = material(&mut materials, palette::color(palette::TEAL_4));
    let orange = material(&mut materials, palette::color(palette::EMBER_4));
    let character_meshes = graphics::CharacterMeshes::new(&mut meshes);
    let painted = textures::PaintedTextures::new(&mut images);
    // A 3v3's fighters now; a hub world's others as they arrive
    // (`grow_fighter_visuals`), so practice never builds and poses 64.
    for index in 0..STARTING_VISUALS {
        let accent = if index % 2 == 0 {
            teal.clone()
        } else {
            orange.clone()
        };
        let humanoid = humanoid::Humanoid::new(
            humanoid::Appearance::practice(index, accent),
            &mut materials,
            &painted,
        );
        commands
            .spawn((
                FighterVisual(index),
                Transform::default(),
                Visibility::default(),
            ))
            .with_children(|parent| {
                let mut body = parent.spawn((
                    animation::Animator::new(index),
                    appearance::FighterBody(index),
                    Transform::default(),
                    Visibility::default(),
                ));
                if index == 0 {
                    body.insert(appearance::PlayerBody);
                }
                body.with_children(|body| {
                    humanoid.spawn(body, &character_meshes, index);
                });
            });
    }
    commands.insert_resource(character_meshes);
    commands.insert_resource(painted);
    lightning::spawn(&mut commands, &mut meshes, &mut materials);
    spell_vfx::spawn(&mut commands, &mut meshes, &mut materials);
    target_marker::spawn(&mut commands, &mut meshes, &mut materials);
    ground_reticle::spawn(&mut commands, &mut meshes, &mut materials);
    raised_walls::spawn(&mut commands, &mut meshes, &mut materials);
    commands.insert_resource(ground_areas::spawn(&mut meshes, &mut materials));
    commands.insert_resource(relay_thread::spawn(&mut meshes, &mut materials));
    commands.insert_resource(bond_tether::spawn(&mut meshes, &mut materials));
    commands.spawn((
        lighting::ArenaLight::Key,
        DirectionalLight {
            color: palette::color(palette::SAND_8),
            illuminance: 6500.0,
            // Switched by the Shadows graphics preference (`graphics::apply`).
            shadow_maps_enabled: false,
            ..default()
        },
        graphics::Shadows::High.cascades(),
        arena_scene::models::key_layers(),
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, -0.55, 0.0)),
    ));
    if !graphics::one_directional_light() {
        commands.spawn((
            Name::new("Cool arena fill"),
            lighting::ArenaLight::Fill,
            DirectionalLight {
                color: palette::color(palette::SKY_7),
                illuminance: 3200.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.45, 2.3, 0.0)),
        ));
    }
    let focus = world(practice.arena.fighters()[0].position) + Vec3::Y;
    let mut camera = commands.spawn((
        Camera3d::default(),
        bevy::camera::Hdr,
        Tonemapping::Reinhard,
        bevy::render::view::ColorGrading::default(),
        graphics::arena_exposure(),
        platform::read_graphics().msaa(),
        haze::mist(false),
        graphics::light_grid(),
        Transform::from_translation(focus + Vec3::new(0.0, 7.8, 10.3)).looking_at(focus, Vec3::Y),
    ));
    if !graphics::webgl2() {
        // Spell effects that bend what is behind them read a copy of the
        // scene, made only while one shows. From the start, because every
        // mesh's pipeline depends on it.
        camera.insert(bevy::pbr::ScreenSpaceTransmission {
            steps: 1,
            quality: bevy::pbr::ScreenSpaceTransmissionQuality::Low,
        });
    }
}
