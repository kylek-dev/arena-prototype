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
mod bone_wall;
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
mod joined_shadows;
mod lean_frame;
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
mod peaks;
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
mod quick_shading;
mod raised_walls;
mod relay_thread;
mod render_counts;
mod scene_setup;
pub mod scenery;
mod shade;
mod shadow_casters;
mod sharpen;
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
mod systems;
mod target_marker;
mod targeting;
#[cfg(test)]
mod test_rounds;
#[cfg(test)]
mod tests;
mod textures;
mod unit_body;
mod vapour;
mod venue;
pub mod vfx_lab;
mod waist;
mod water;
mod weapon_glow;
mod weapon_hold;
mod worn_gear;

use active_map::{ActiveMap, MapEdits};
use arena_sim::TICKS_PER_SECOND;
#[cfg(not(target_arch = "wasm32"))]
use arena_sim::stats::StatPoints;
use bevy::{asset::AssetMetaCheck, prelude::*};
use controls::read_controls;
pub(crate) use fighters::MAX_ACTORS;
use fighters::{FighterVisual, binary_angle, drawn_facing, fighter_world, present, world};
use network::receive::Net;
use orbit::{Orbit, SpectatorCamera};
use practice::events::{apply_practice_events, show_hit};
use practice::{Practice, fighter_positions, practice_class, restart, spawn_facings};
use publish::{page_tick_rate, publish};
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
        ASSETS,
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

/// The folder of the page the browser build reads its files from.
pub(crate) const ASSETS: &str = "assets";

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
        .init_resource::<unit_body::UnitModels>()
        .init_resource::<spell_vfx::palms::Palms>()
        .init_resource::<spell_vfx::candles::Candles>()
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
        .add_plugins(sharpen::SharpenPlugin)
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
            fire::FirePlugin,
            peaks::PeaksPlugin,
            arena_scene::ArenaScenePlugin,
        ))
        .add_plugins(vfx_lab::LabPlugin)
        .add_plugins(character_light::CharacterLightPlugin)
        .add_plugins(quick_shading::QuickShadingPlugin)
        .add_plugins(lean_frame::LeanFramePlugin)
        .add_plugins(camera_shake::CameraShakePlugin)
        .add_plugins(field_of_view::FieldOfViewPlugin)
        .add_plugins(audio::AudioPlugin)
        .add_plugins(render_counts::RenderCountsPlugin)
        .add_plugins(shadow_casters::ShadowCastersPlugin)
        .add_plugins(joined_shadows::JoinedShadowsPlugin)
        .add_plugins(animation_lod::AnimationLodPlugin)
        .add_plugins(animation_masks::AnimationMasksPlugin);
    systems::add(app);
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
