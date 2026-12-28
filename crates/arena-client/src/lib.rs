//! Bevy presentation adapter for the shared arena rules. DOM integration is
//! isolated in `platform`; rules remain usable in native headless tests.
mod active_map;
mod aiming;
mod anchor_markers;
mod animation;
mod animation_lod;
mod animation_masks;
mod appearance;
mod arena_scene;
mod audio;
mod bond_tether;
pub mod builder;
mod camera;
mod camera_shake;
mod cast_ends;
mod character;
mod character_animation;
mod character_light;
mod combat_log;
mod combat_text;
mod controls;
mod face;
mod field_of_view;
mod fighters;
mod fire;
mod gpu_culling;
mod gpu_textures;
mod graphics;
mod ground_areas;
mod ground_reticle;
mod haze;
mod held_weapon;
mod heraldry;
mod hover;
mod hub;
mod humanoid;
mod infusion_lab;
mod leap;
mod lighting;
mod lightning;
mod live;
mod loading;
mod map_package;
#[cfg(test)]
mod masked_moves;
mod nameplates;
mod network;
mod occlusion;
mod orbit;
mod outline;
mod palette;
mod pipeline_pacing;
#[cfg(not(target_arch = "wasm32"))]
#[path = "platform/native.rs"]
mod platform;
#[cfg(target_arch = "wasm32")]
#[path = "platform/browser.rs"]
mod platform;
mod practice;
mod prism;
mod props;
mod proving;
mod publish;
mod relay_thread;
mod render_counts;
mod scene_setup;
pub mod scenery;
mod shade;
mod shadow_casters;
mod shoulders;
mod sky;
mod skylight;
mod spell_clips;
mod spell_vfx;
mod staff_carry;
mod stances;
mod startup;
mod stations;
mod stature;
#[cfg(not(target_arch = "wasm32"))]
pub mod still;
mod swing_clip;
mod target_marker;
mod targeting;
#[cfg(test)]
mod test_rounds;
#[cfg(test)]
mod tests;
mod textures;
mod vapour;
mod venue;
pub mod vfx_lab;
mod waist;
mod water;
mod weapon_glow;
mod weapon_hold;
mod worn_gear;

use active_map::{ActiveMap, MapEdits, apply_map_edits, rebuild_venue};
use arena_sim::TICKS_PER_SECOND;
#[cfg(not(target_arch = "wasm32"))]
use arena_sim::stats::StatPoints;
use bevy::{asset::AssetMetaCheck, prelude::*};
use controls::read_controls;
pub(crate) use fighters::MAX_ACTORS;
use fighters::{
    FighterVisual, binary_angle, drawn_facing, fighter_world, grow_fighter_visuals, present, world,
};
use network::receive::{Net, network_receive};
use orbit::{Orbit, SpectatorCamera};
use practice::catch_up::practice_catch_up;
use practice::events::{apply_practice_events, show_hit};
use practice::{Practice, fighter_positions, practice_class, restart, simulate, spawn_facings};
use publish::{page_tick_rate, publish};
use scene_setup::setup;
use targeting::resolve_cast_target;

/// The game in the page's canvas; `arena-web` is the module that calls it.
pub fn run() {
    let mut app = App::new();
    // `?vfxlab=<class or look>` opens the VFX lab (ADR 0130).
    if let Some(what) = platform::lab_request() {
        // `?vfxlab=<class>:fight`: its weapon swings instead of its spells.
        let (what, fight) = match what.strip_suffix(":fight") {
            Some(class) => (class.to_owned(), true),
            None => (what, false),
        };
        if fight {
            app.insert_resource(vfx_lab::Staging {
                fight,
                ..Default::default()
            });
        }
        app.insert_resource(vfx_lab::LabRequest(what));
    }
    // The infusion lab is an app of its own (ADR 0206).
    let lab = infusion_lab::asked();
    let build = if lab { infusion_lab::build } else { build };
    build(
        &mut app,
        "assets",
        DefaultPlugins
            .set(AssetPlugin {
                // These static GLBs use default loader settings, with no .meta sidecars.
                meta_check: AssetMetaCheck::Never,
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Arena Prototype".into(),
                    canvas: Some("#arena".into()),
                    fit_canvas_to_parent: true,
                    prevent_default_event_handling: false,
                    ..default()
                }),
                ..default()
            }),
    );
    // Saved data without a build (ADR 0210): never in the shipped game.
    #[cfg(feature = "live-data")]
    if !lab && live::asked() {
        app.add_plugins(infusion_lab::reload::ReloadPlugin::Game);
    }
    app.run();
}

/// The whole client but its window: resources, plugins and systems.
/// `assets` is the folder they are read from; `plugins` is Bevy's default group, set up for a browser canvas by `run`
/// or for an offscreen still by `still::run`.
fn build(app: &mut App, assets: &str, plugins: bevy::app::PluginGroupBuilder) {
    gpu_textures::read_from(app, assets);
    app.insert_resource(practice_window_settings(cfg!(target_arch = "wasm32")))
        .insert_resource(ClearColor(palette::color(palette::NIGHT_6)))
        .init_resource::<textures::MipQueue>()
        .insert_resource(graphics::shadow_map())
        .insert_resource(GlobalAmbientLight {
            brightness: 500.0,
            ..default()
        })
        .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64))
        .init_resource::<ActiveMap>()
        .init_resource::<MapEdits>()
        .init_resource::<props::PropModels>()
        .init_resource::<Practice>()
        .init_resource::<Net>()
        .init_resource::<hub::Hub>()
        .init_resource::<Orbit>()
        .init_resource::<SpectatorCamera>()
        .init_resource::<animation::Settings>()
        .init_resource::<appearance::Desired>()
        .init_resource::<appearance::Preview>()
        .init_resource::<stature::Statures>()
        .init_resource::<spell_vfx::palms::Palms>()
        .init_resource::<spell_vfx::flames::Limbs>()
        .init_resource::<held_weapon::Sheathed>()
        .init_resource::<staff_carry::Turned>()
        .init_resource::<worn_gear::Wearing>()
        .init_resource::<character::KitCache>()
        .init_resource::<occlusion::Baked>()
        .init_resource::<sky::Sky>()
        .init_resource::<hub::HealingShades>()
        .add_plugins(plugins)
        .add_plugins(gpu_textures::GpuTexturesPlugin)
        .add_plugins(startup::StartupPlugin)
        .add_plugins(loading::GpuPacingPlugin)
        .add_plugins(map_package::MapPackagePlugin)
        .add_plugins(pipeline_pacing::PipelinePacingPlugin)
        .add_plugins((
            spell_vfx::fx::FxPlugin,
            spell_vfx::skin::SkinPlugin,
            anchor_markers::RiftPlugin,
            shade::ShadePlugin,
            weapon_glow::WeaponGlowPlugin,
            water::WaterPlugin,
            stations::StationsPlugin,
            proving::ProvingPlugin,
            haze::HazePlugin,
            vapour::VapourPlugin,
            arena_scene::ArenaScenePlugin,
        ))
        .add_plugins(vfx_lab::LabPlugin)
        .add_plugins(character_light::CharacterLightPlugin)
        .add_plugins(camera_shake::CameraShakePlugin)
        .add_plugins(field_of_view::FieldOfViewPlugin)
        .add_plugins(audio::AudioPlugin)
        .add_plugins(render_counts::RenderCountsPlugin)
        .add_plugins(shadow_casters::ShadowCastersPlugin)
        .add_plugins(animation_lod::AnimationLodPlugin)
        .add_plugins(animation_masks::AnimationMasksPlugin)
        .add_systems(Startup, (setup, worn_gear::ask))
        .add_systems(
            PreUpdate,
            (
                (
                    graphics::apply,
                    lighting::read_settings.pipe(lighting::apply),
                )
                    .chain(),
                (
                    appearance::read,
                    // The admin panel's asks and the zone's clock (ADR 0194).
                    (proving::command, proving::clock).chain(),
                    // Before `network_receive`, so a frame that ends a match
                    // never replays a hidden gap into the fresh practice round.
                    practice_catch_up,
                    // The VFX lab plays its own practice rounds, never a
                    // match or the hub (ADR 0130): the feed stays unread.
                    (network_receive, proving::arrive)
                        .chain()
                        .run_if(not(resource_exists::<vfx_lab::Lab>)),
                    grow_fighter_visuals,
                    apply_map_edits,
                    (hub::venue, proving::make_ink, proving::stage).chain(),
                    hub::dress_training_dummies,
                    read_controls,
                )
                    .chain(),
            ),
        )
        .add_systems(FixedUpdate, simulate)
        .add_systems(
            Update,
            (
                (
                    map_package::drive,
                    rebuild_venue
                        .run_if(resource_changed::<ActiveMap>)
                        .run_if(resource_exists::<venue::VenueAssets>),
                    arena_scene::models::load,
                    arena_scene::show,
                )
                    .chain(),
                (character::resolve_assets, character::check_loading).chain(),
                appearance::lend,
                appearance::switch_kit,
                (appearance::apply, stature::update).chain(),
                held_weapon::read,
                // A held weapon's glow once its model is in (ADR 0150).
                (held_weapon::attach, weapon_glow::dress).chain(),
                // Armor on the body, a development switch (ADR 0208).
                (
                    worn_gear::attach,
                    worn_gear::fit,
                    worn_gear::dress,
                    worn_gear::tuck,
                )
                    .chain(),
                // One mip budget a frame: arena textures first, models
                // take what is left.
                (
                    textures::attach_arena_textures,
                    textures::mip_model_textures,
                )
                    .chain(),
                occlusion::apply,
                sky::attach,
                (
                    startup::update,
                    // The VFX lab never visits the hub.
                    hub::load_models.run_if(not(resource_exists::<vfx_lab::Lab>)),
                    map_package::report_loaded,
                )
                    .chain(),
                present,
                (
                    target_marker::place,
                    ground_reticle::place,
                    ground_areas::place,
                    anchor_markers::place,
                    relay_thread::place,
                    bond_tether::place,
                ),
                animation::animate,
                // Then the weapons, where this frame's arms have them.
                (character_animation::animate, held_weapon::place).chain(),
                lightning::tag_hands,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                fire::tag,
                spell_vfx::palms::find,
                spell_vfx::flames::find,
                map_package::list_model_textures,
            ),
        )
        .add_systems(
            PostUpdate,
            (
                // Before the render world sees this frame's new images.
                textures::hold_until_prepared.after(bevy::asset::AssetEventSystems),
                // Fingers close on a weapon over this frame's clips, the
                // shoulders follow the arms and the face takes its expression.
                (
                    (
                        (
                            (staff_carry::release, weapon_hold::close).chain(),
                            (waist::find, waist::turn).chain(),
                        ),
                        // Over the pose they made of the clips, before the
                        // shoulders follow the arms.
                        (leap::find, leap::follow).chain(),
                        (shoulders::find, shoulders::follow).chain(),
                        // Long weapons stand up in the hand of the whole pose.
                        staff_carry::steady,
                        (worn_gear::follow, worn_gear::hang),
                    )
                        .chain(),
                    (face::find, face::express).chain(),
                )
                    .after(bevy::app::AnimationSystems)
                    .before(bevy::transform::TransformSystems::Propagate),
                publish
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems),
                // This frame's animated hand, before visibility is resolved.
                lightning::draw
                    .after(bevy::transform::TransformSystems::Propagate)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
                // Effects follow this frame's drawn units (ADR 0122), their
                // blades and palms, and the trails of glowing ones (ADR 0150).
                (
                    spell_vfx::blades::follow,
                    weapon_glow::follow,
                    spell_vfx::palms::track,
                    spell_vfx::flames::track,
                    spell_vfx::flames::follow,
                    spell_vfx::draw,
                )
                    .chain()
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
                // The hub's fires face this frame's camera.
                fire::draw
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            ),
        );
}

fn practice_window_settings(browser: bool) -> bevy::winit::WinitSettings {
    // The browser HUD can own DOM focus while the arena remains visible.
    // Canvas focus must not select Winit's event-driven 60 Hz low-power mode.
    // Hidden tabs still follow browser rAF throttling; input cancellation is separate.
    if browser {
        bevy::winit::WinitSettings::continuous()
    } else {
        bevy::winit::WinitSettings::game()
    }
}
