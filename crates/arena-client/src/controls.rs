//! The page's input each frame ([`Input`]) as movement, camera and casts.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) mod fields;
pub(crate) mod ground_aim;
#[cfg(test)]
mod tests;

use arena_sim::classes::Class;
use arena_sim::spells::SpellId;
use arena_sim::stats::StatPoints;
use bevy::prelude::*;

use crate::active_map::ActiveMap;
use crate::controls::ground_aim::{turn_wall, update_aim};
use crate::fighters::{FighterVisual, fighter_world};
use crate::network::receive::Net;
use crate::orbit::{Orbit, SpectatorCamera};
use crate::practice::events::apply_practice_events;
use crate::practice::{Practice, practice_class, restart};
use crate::targeting::{unit_tags, update_selection, update_world_clicks};
use crate::{
    aiming, appearance, camera, hover, hub, network, platform, prism, proving, stations, stature,
    vfx_lab,
};

#[allow(clippy::too_many_arguments)]
pub(crate) fn read_controls(
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    mut spec_cam: ResMut<SpectatorCamera>,
    map: Res<ActiveMap>,
    time: Res<Time>,
    cameras: Query<(&Camera, &GlobalTransform)>,
    visuals: Query<(&FighterVisual, &GlobalTransform)>,
    (preview, statures): (Res<appearance::Preview>, Res<stature::Statures>),
    net: Res<Net>,
    mut cached_blockers: Local<Option<Vec<prism::Prism>>>,
    (lab, mut panel, hub): (
        Option<Res<vfx_lab::Lab>>,
        ResMut<proving::Panel>,
        Res<hub::Hub>,
    ),
) {
    let mut input = platform::read_input();
    // The rules (or the server's snapshot) just felled the target.
    practice.drop_fallen_target();
    // The VFX lab seats its own rounds (ADR 0130).
    if lab.is_some() {
        input.reset = false;
        input.team_size = None;
        input.practice_class = None;
        input.practice_stats = None;
    }
    let spectating = net
        .session
        .as_ref()
        .is_some_and(network::Session::is_spectator);
    // The server owns the round in a network match: no local reset or
    // practice size change.
    if net.session.is_some() {
        input.reset = false;
        input.team_size = None;
        input.practice_class = None;
        input.practice_stats = None;
    }
    // Choosing another class restarts the practice round with it (ADR
    // 0128); a choice it cannot offer plays the default class.
    if let Some(class) = input.practice_class.map(practice_class)
        && class != practice.player_class
    {
        practice.player_class = class;
        // In the Proving Ground the player changes where it stands.
        if practice.zone.is_none() {
            input.reset = true;
        } else if let Some(events) = practice.arena.change_class(0, class) {
            let stats = practice.player_stats;
            practice.set_player_stats(stats);
            apply_practice_events(&mut practice, events);
        }
    }
    // Other stat points apply at once, the round going on (ADR 0168).
    if let Some(stats) = input.practice_stats
        && stats != practice.player_stats
    {
        practice.set_player_stats(stats);
    }
    if spectating {
        let actor_count = practice.arena.fighters().len();
        if let Some(cmd) = input.spectator_cmd {
            if cmd < 0 {
                if spec_cam.follow.is_some()
                    && let Some(eye) = orbit.eye
                {
                    spec_cam.position = eye;
                    spec_cam.yaw = orbit.yaw;
                    spec_cam.pitch = orbit.pitch;
                }
                spec_cam.follow = None;
            } else if (cmd as usize) < actor_count {
                spec_cam.follow = Some(cmd as usize);
                orbit.eye = None;
            }
        }
        if spec_cam.follow.is_some_and(|actor| actor >= actor_count) {
            spec_cam.follow = None;
        }
        if spec_cam.follow.is_some() {
            orbit.yaw -= input.orbit_x * 0.005;
            orbit.pitch = camera::pitch(orbit.pitch, input.orbit_y * 0.004);
            orbit.distance = camera::zoom(orbit.distance, input.zoom * 0.01);
        } else {
            spec_cam.yaw -= input.orbit_x * 0.005;
            spec_cam.pitch = camera::pitch(spec_cam.pitch, input.orbit_y * 0.004);
            spec_cam.fly(
                input.x,
                input.z,
                input.jump,
                input.zoom,
                time.delta_secs(),
                &map.0,
            );
        }
        practice.selected = None;
        practice.cast = None;
        practice.cast_target = None;
        practice.attack = false;
        practice.cast_at = None;
        practice.aim.end();
        practice.aim_point = None;
        practice.stop_cast = false;
        practice.cancel_aura = None;
        practice.jump = false;
        practice.movement = Vec2::ZERO;
        return;
    }
    if preview.open {
        // The character stands still for the close-up; only a reset or mode
        // change from the menu, or stopping a cast begun before it, applies.
        // Aiming ends.
        practice.aim.end();
        practice.aim_point = None;
        input = Input {
            team_size: input.team_size,
            reset: input.reset,
            stop_cast: input.stop_cast,
            ..default()
        };
    }
    if input.reset && practice.zone.is_some() && input.team_size.is_none() {
        proving::enter(&mut practice, &mut orbit);
    } else if input.reset || input.team_size.is_some() {
        let size = input
            .team_size
            .unwrap_or(practice.arena.fighters().len() / 2);
        restart(&mut practice, &mut orbit, &map.0, size);
    }
    if map.is_changed() {
        *cached_blockers = None;
    }
    orbit.yaw -= input.orbit_x * 0.005;
    orbit.pitch = camera::pitch(orbit.pitch, input.orbit_y * 0.004);
    turn_wall(&mut practice, &mut input);
    orbit.distance = camera::zoom(orbit.distance, input.zoom * 0.01);
    // The rules turned the player: the camera swings behind it, so
    // steering keeps the new heading.
    if let Some(heading) = practice.turned.take() {
        practice.facing = heading;
        orbit.yaw = heading;
    }
    update_movement(&mut practice, &orbit, &input);
    update_selection(&mut practice, &input);
    // Ground aiming (ADR 0101) takes the clicks, Escape and spell presses
    // it needs before they select, focus or cast as usual.
    let floor_at = |cursor: Vec2| {
        cameras
            .single()
            .ok()
            .and_then(|(camera, view)| camera.viewport_to_world(view, cursor).ok())
            .and_then(aiming::floor_point)
    };
    // A click puts down what the admin panel is placing (ADR 0194).
    if panel.places(&practice)
        && let Some(point) = input.click.and_then(floor_at)
    {
        input.click = None;
        proving::placed(&mut panel, &mut practice, &mut orbit, point);
    }
    update_aim(&mut practice, &mut input, floor_at, platform::read_hover());
    if input.click.is_some() || input.focus_click.is_some() {
        let in_world = !practice.arena.slots().is_empty();
        // The arena's pillars hide units in a match; the plaza is open.
        let open: Vec<prism::Prism> = Vec::new();
        let blockers = if practice.arena.slots().is_empty() {
            cached_blockers.get_or_insert_with(|| hover::pillar_blockers(&map.0))
        } else {
            &open
        };
        let actor_count = practice.arena.fighters().len();
        let present: Vec<bool> = (0..actor_count)
            .map(|actor| practice.can_pick(actor))
            .collect();
        let pick = |cursor| {
            cameras.single().ok().and_then(|(camera, view)| {
                camera.viewport_to_world(view, cursor).ok().and_then(|ray| {
                    hover::pick(
                        ray,
                        visuals
                            .iter()
                            .filter(|(unit, _)| present.get(unit.0).copied().unwrap_or(false))
                            .map(|(unit, transform)| {
                                (unit.0, transform.translation(), statures.factor(unit.0))
                            }),
                        blockers,
                    )
                })
            })
        };
        // A right click on a station uses it (ADR 0193), or hears from the
        // page that it is too far. A unit before it takes the click, but
        // for the player's own body, which stands between them and what
        // they walk up to.
        let at = fighter_world(&practice.arena.fighters()[0]);
        let station = input
            .focus_click
            .filter(|cursor| in_world && pick(*cursor).is_none_or(|unit| unit == 0))
            .and_then(|cursor| {
                let (camera, view) = cameras.single().ok()?;
                stations::clicked(&hub, camera.viewport_to_world(view, cursor).ok()?, at)
            });
        if let Some(id) = station {
            input.focus_click = None;
            platform::interact_station(id);
        }
        if let Some(unit) = update_world_clicks(&mut practice, &input, pick) {
            let tags = unit_tags(&practice.arena);
            if let Some(tag) = tags.get(unit).filter(|tag| !tag.is_empty()) {
                platform::interact_unit(tag);
            }
        }
    }
    practice.stop_cast |= input.stop_cast;
    if let Some(spell) = input.cancel_aura {
        practice.cancel_aura = Some(spell);
    }
    practice.jump |= input.jump;
    if let Some(ticks) = input.cast_buffer_ticks {
        practice.cast_buffer_ticks = ticks;
    }
}
fn update_movement(practice: &mut Practice, orbit: &Orbit, input: &Input) {
    if input.steer {
        practice.facing = orbit.yaw;
    }
    // WASD always uses character heading: A/D strafe and S backs up without
    // turning. Camera-only orbit never changes movement, even after stopping.
    let rotation = Quat::from_rotation_y(practice.facing);
    let movement = rotation * Vec3::new(input.x, 0.0, input.z).clamp_length_max(1.0);
    practice.movement = Vec2::new(movement.x, movement.z);
}

#[derive(Default)]
pub(crate) struct Input {
    pub(crate) team_size: Option<usize>,
    pub(crate) select_actor: Option<usize>,
    pub(crate) x: f32,
    pub(crate) z: f32,
    pub(crate) attack: bool,
    pub(crate) cast: Option<SpellId>,
    pub(crate) jump: bool,
    pub(crate) select: bool,
    pub(crate) select_player: bool,
    pub(crate) clear: bool,
    pub(crate) reset: bool,
    pub(crate) orbit_x: f32,
    pub(crate) orbit_y: f32,
    pub(crate) zoom: f32,
    /// Notches of the mouse wheel, up positive (field 31, ADR 0232): they
    /// turn an aimed wall. The same turns are in `zoom`.
    pub(crate) wheel_notches: i32,
    pub(crate) click: Option<Vec2>,
    pub(crate) focus_click: Option<Vec2>,
    pub(crate) steer: bool,
    /// Spectator camera command: `-1` = free camera, `0..=5` = follow actor.
    pub(crate) spectator_cmd: Option<i8>,
    /// "Stop casting" pressed (Esc while casting, or its own binding).
    pub(crate) stop_cast: bool,
    /// The cast buffer setting in ticks; `None` from shells without field 22.
    pub(crate) cast_buffer_ticks: Option<u8>,
    /// "Cast ground spells at the cursor" (field 23, ADR 0101): a ground
    /// spell's key casts at once instead of aiming.
    pub(crate) ground_at_cursor: bool,
    /// The class the player chose (field 24, ADR 0128), for practice;
    /// `None` from shells without the field.
    pub(crate) practice_class: Option<Class>,
    /// The chosen class's stat points (fields 27 to 30, ADR 0168), for
    /// practice; `None` from shells without the fields.
    pub(crate) practice_stats: Option<StatPoints>,
    /// A buff the player right-clicked off (field 25, ADR 0146): its
    /// spell; `None` from shells without the field.
    pub(crate) cancel_aura: Option<SpellId>,
    /// The unit `cast` goes at instead of the selection (field 26, rites):
    /// an actor index; `None` from shells without the field.
    pub(crate) cast_target: Option<usize>,
}
