//! The order the client's own systems run in, schedule by schedule: one
//! function a topic, so a new system goes in its topic's list. A plugin's
//! systems are with the plugin (`build` in lib.rs adds them).
//!
//! The lists are nested exactly as they are run: a topic's place in its
//! schedule's list below, and a system's in its topic's, are both order.
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::ScheduleSystem;
use bevy::prelude::*;

use crate::active_map::{ActiveMap, apply_map_edits, rebuild_venue};
use crate::controls::read_controls;
use crate::fighters::{grow_fighter_visuals, present};
use crate::network::receive::network_receive;
use crate::practice::catch_up::practice_catch_up;
use crate::practice::simulate;
use crate::publish::publish;
use crate::scene_setup::setup;
use crate::{
    anchor_markers, animation, appearance, arena_scene, bond_tether, bone_wall, character,
    character_animation, face, fire, graphics, ground_areas, ground_reticle, held_weapon, hub,
    humanoid, leap, lighting, lightning, map_package, occlusion, proving, raised_walls,
    relay_thread, shoulders, sky, spell_vfx, staff_carry, startup, stature, target_marker,
    textures, unit_body, venue, vfx_lab, waist, weapon_glow, weapon_hold, worn_gear,
};

type Systems = ScheduleConfigs<ScheduleSystem>;

pub(crate) fn add(app: &mut App) {
    app.add_systems(Startup, (setup, worn_gear::ask))
        .add_systems(PreUpdate, (settings(), what_came_in()))
        .add_systems(FixedUpdate, simulate)
        .add_systems(
            Update,
            (
                map_in_play(),
                characters(),
                weapons(),
                armor(),
                scene_textures(),
                loading(),
                (present, unit_body::climb).chain(),
                markers(),
                animation::animate,
                // Then the weapons, where this frame's arms have them.
                (
                    character_animation::animate,
                    held_weapon::place,
                    unit_body::animate,
                    (unit_body::brought::follow, unit_body::brought::warm).chain(),
                )
                    .chain(),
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
                poses(),
                publish
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems),
                // This frame's animated hand, before visibility is resolved.
                lightning::draw
                    .after(bevy::transform::TransformSystems::Propagate)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
                effects(),
                // The hub's fires face this frame's camera.
                fire::draw
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy::camera::CameraUpdateSystems)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            ),
        );
}

fn settings() -> Systems {
    (
        graphics::apply,
        lighting::read_settings.pipe(lighting::apply),
    )
        .chain()
}

/// The page's and the server's news, then the player's input.
fn what_came_in() -> Systems {
    (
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
        // After `network_receive`: the looks have to be of whoever stands
        // there now. Read before it, a hub's or a match's first fighters
        // wore the practice partners' for a frame, and each of their bodies
        // was downloaded (ADR 0222).
        appearance::read,
        grow_fighter_visuals,
        apply_map_edits,
        (hub::venue, proving::make_ink, proving::stage).chain(),
        hub::dress_training_dummies,
        read_controls,
    )
        .chain()
}

fn map_in_play() -> Systems {
    (
        map_package::drive,
        rebuild_venue
            .run_if(resource_changed::<ActiveMap>)
            .run_if(resource_exists::<venue::VenueAssets>),
        arena_scene::models::load,
        arena_scene::show,
        arena_scene::gates::follow,
    )
        .chain()
}

fn characters() -> Systems {
    (
        (character::resolve_assets, character::check_loading).chain(),
        // Before a place's next holder is dressed.
        unit_body::clear,
        appearance::lend,
        appearance::switch_kit,
        humanoid::quiet_stand_ins,
        (unit_body::load, unit_body::dress).chain(),
        (appearance::apply, stature::update).chain(),
    )
        .chain()
}

fn weapons() -> Systems {
    (
        held_weapon::read,
        // A held weapon's glow once its model is in (ADR 0150).
        (held_weapon::attach, weapon_glow::dress).chain(),
    )
        .chain()
}

/// Armor on the body, a development switch (ADR 0208).
fn armor() -> Systems {
    (
        worn_gear::attach,
        worn_gear::fit,
        worn_gear::dress,
        worn_gear::tuck,
    )
        .chain()
}

fn scene_textures() -> Systems {
    (
        // One mip budget a frame: arena textures first, models
        // take what is left.
        (
            textures::attach_arena_textures,
            textures::mip_model_textures,
        )
            .chain(),
        occlusion::apply,
        sky::attach,
    )
        .chain()
}

fn loading() -> Systems {
    (
        startup::update,
        // The VFX lab never visits the hub.
        hub::load_models.run_if(not(resource_exists::<vfx_lab::Lab>)),
        map_package::report_loaded,
    )
        .chain()
}

/// What lies on the floor or hangs between units.
fn markers() -> Systems {
    (
        target_marker::place,
        ground_reticle::place,
        ground_areas::place,
        anchor_markers::place,
        raised_walls::place,
        bone_wall::place,
        relay_thread::place,
        bond_tether::place,
    )
        .into_configs()
}

/// Fingers close on a weapon over this frame's clips, the
/// shoulders follow the arms and the face takes its expression.
fn poses() -> Systems {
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
            (worn_gear::follow, worn_gear::hang, worn_gear::sway),
        )
            .chain(),
        (face::find, face::express).chain(),
    )
        .after(bevy::app::AnimationSystems)
        .before(bevy::transform::TransformSystems::Propagate)
}

/// Effects follow this frame's drawn units (ADR 0122), their
/// blades and palms, and the trails of glowing ones (ADR 0150).
fn effects() -> Systems {
    (
        spell_vfx::blades::follow,
        weapon_glow::follow,
        spell_vfx::palms::track,
        spell_vfx::candles::stand,
        spell_vfx::flames::track,
        spell_vfx::flames::follow,
        spell_vfx::draw,
    )
        .chain()
        .after(bevy::transform::TransformSystems::Propagate)
        .after(bevy::camera::CameraUpdateSystems)
        .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate)
}
