//! The fighters' visuals: the bodies built for them, and where each is drawn
//! (with the camera that follows them) every frame.

#[cfg(test)]
mod tests;

use arena_sim::arena::{Combatant, Position};
use bevy::prelude::*;

use crate::network::receive::Net;
use crate::orbit::{Orbit, SpectatorCamera, preview_camera};
use crate::practice::Practice;
use crate::{
    animation, appearance, camera, graphics, hub, humanoid, network, palette, proving, shade,
    startup, stature, textures, unit_body,
};

/// Fighters the client can draw at once: a hub world's roster (ADR 0057),
/// which is larger than a 3v3.
pub(crate) const MAX_ACTORS: usize = arena_protocol::MAX_WORLD_FIGHTERS;
/// Fighter visuals built at startup: a 3v3's. More are built only when a
/// hub world has more fighters (each is a whole procedural body the
/// animator poses every frame).
pub(crate) const STARTING_VISUALS: usize = 6;
/// How large a summon's placeholder body is drawn beside a player's (ADR
/// 0110) when its kind has no model of its own (`unit_body`). Umbral Double's
/// shade is its owner's body at its full size (`shade`).
const SUMMON_SCALE: f32 = 0.75;

/// Builds fighter visuals for a hub world's extra fighters as they first
/// appear (up to [`MAX_ACTORS`]); they stay for later worlds. Hidden when
/// not in use, like the starting six.
pub(crate) fn grow_fighter_visuals(
    mut commands: Commands,
    practice: Res<Practice>,
    visuals: Query<&FighterVisual>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    character_meshes: Option<Res<graphics::CharacterMeshes>>,
    painted: Option<Res<textures::PaintedTextures>>,
) {
    let (Some(character_meshes), Some(painted)) = (character_meshes, painted) else {
        return;
    };
    let wanted = practice.arena.fighters().len().min(MAX_ACTORS);
    let built = visuals.iter().map(|visual| visual.0 + 1).max().unwrap_or(0);
    for index in built..wanted {
        let accent = material(
            &mut materials,
            palette::color(if index % 2 == 0 {
                palette::TEAL_4
            } else {
                palette::EMBER_4
            }),
        );
        let humanoid = humanoid::Humanoid::new(
            humanoid::Appearance::practice(index, accent),
            &mut materials,
            &painted,
        );
        commands
            .spawn((
                FighterVisual(index),
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|parent| {
                parent
                    .spawn((
                        animation::Animator::new(index),
                        appearance::FighterBody(index),
                        Transform::default(),
                        Visibility::default(),
                    ))
                    .with_children(|body| humanoid.spawn(body, &character_meshes, index));
            });
    }
}
#[derive(Component)]
pub(crate) struct FighterVisual(pub(crate) usize);
/// The heading `actor` is drawn with. A unit summoned in a round of our own
/// has none yet (a server sends everyone's), so it takes the rules' facing.
pub(crate) fn drawn_facing(practice: &Practice, actor: usize) -> f32 {
    practice.facings.get(actor).copied().unwrap_or_else(|| {
        let turns = f32::from(practice.arena.fighters()[actor].facing) / 65536.0;
        turns * std::f32::consts::TAU
    })
}
/// Presentation yaw (radians about +Y, 0 facing −Z) to the rules' binary
/// angle: 65536 units per turn, wrapping.
pub(crate) fn binary_angle(yaw: f32) -> u16 {
    ((yaw / std::f32::consts::TAU).rem_euclid(1.0) * 65536.0).round() as u32 as u16
}
pub(crate) fn world(position: Position) -> Vec3 {
    Vec3::new(position.x as f32 / 1000.0, 0.0, position.z as f32 / 1000.0)
}
pub(crate) fn fighter_world(fighter: &Combatant) -> Vec3 {
    world(fighter.position) + Vec3::Y * (fighter.height as f32 / 1000.0)
}
pub(crate) fn material(
    materials: &mut Assets<StandardMaterial>,
    color: Color,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: color,
        perceptual_roughness: 0.9,
        ..default()
    })
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn present(
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    spec_cam: Res<SpectatorCamera>,
    startup: Res<startup::State>,
    (preview, statures): (Res<appearance::Preview>, Res<stature::Statures>),
    obstacles: Query<(
        &camera::Obstacle,
        Has<hub::PlazaObstacle>,
        Has<proving::ZoneEntity>,
    )>,
    added_obstacles: Query<(), Added<camera::Obstacle>>,
    mut removed_obstacles: RemovedComponents<camera::Obstacle>,
    mut cached_obstacles: Local<Vec<camera::Obstacle>>,
    mut cached_for: Local<(bool, bool)>,
    fixed: Res<Time<Fixed>>,
    (time, real): (Res<Time>, Option<Res<Time<Real>>>),
    mut fighters: Query<(&FighterVisual, &mut Transform, &mut Visibility), Without<Camera>>,
    mut cameras: Query<&mut Transform, (With<Camera>, Without<FighterVisual>)>,
    net: Option<Res<Net>>,
    hub: Option<Res<hub::Hub>>,
) {
    let spectating = net
        .as_ref()
        .and_then(|net| net.session.as_ref())
        .is_some_and(network::Session::is_spectator);
    let mut positions = [Vec3::ZERO; MAX_ACTORS];
    let count = match &practice.remote {
        // In a network match the player's own fighter is predicted, drawn
        // part-way through the current fixed tick like local practice.
        Some(remote) => {
            let count = remote.len().min(positions.len());
            positions[..count].copy_from_slice(&remote[..count]);
            let own = net
                .as_ref()
                .and_then(|net| net.session.as_ref())
                .and_then(network::Session::own);
            if let Some(own) = own
                && count > 0
            {
                positions[0] = own.at(fixed.overstep_fraction());
            }
            count
        }
        None => {
            let fighters = practice.arena.fighters();
            let count = fighters.len().min(positions.len());
            let overstep = fixed.overstep_fraction();
            for i in 0..count {
                // One summoned since the last tick has no place before this.
                let now = fighter_world(&fighters[i]);
                let before = practice.previous.get(i).copied().unwrap_or(now);
                positions[i] = before.lerp(now, overstep);
            }
            count
        }
    };
    let positions = &positions[..count];
    let obstacles_changed =
        !added_obstacles.is_empty() || removed_obstacles.read().next().is_some();
    // In a hub world the boom meets only the plaza, never the hidden arena.
    // Nor the arena in the Proving Ground.
    let scene = (
        hub.as_ref().is_some_and(|hub| hub.active()),
        practice.zone.is_some(),
    );
    if obstacles_changed
        || *cached_for != scene
        || (cached_obstacles.is_empty() && !obstacles.is_empty())
    {
        *cached_for = scene;
        cached_obstacles.clear();
        cached_obstacles.extend(
            obstacles
                .iter()
                .filter(|(_, plaza, zone)| (*plaza, *zone) == scene)
                .map(|(obstacle, ..)| *obstacle),
        );
    }
    // Time may be slowed or stopped in the Proving Ground; the camera is not.
    let camera_secs = match real {
        Some(real) if practice.zone.is_some() => real.delta_secs().min(0.25),
        _ => time.delta_secs(),
    };
    practice.combat_text.advance(time.delta_secs());
    practice.cast_ends.advance(time.delta_secs());
    practice.combat_log.advance(time.delta_secs());
    let mut hidden_actor: Option<usize> = None;
    if let Ok(mut camera) = cameras.single_mut()
        && preview.open
        && !spectating
        && startup.sweep().is_none()
    {
        *camera = preview_camera(
            positions[0],
            practice.facing,
            (&preview, statures.factor(0)),
            &cached_obstacles,
        );
        // The ordinary boom snaps back from where it was when closed.
        orbit.eye = None;
        orbit.focus = positions[0];
    } else if let Ok(mut camera) = cameras.single_mut() {
        if spectating && spec_cam.follow.is_none() && startup.sweep().is_none() {
            let look = spec_cam.look_direction();
            *camera = Transform::from_translation(spec_cam.position).looking_to(look, Vec3::Y);
            orbit.eye = Some(spec_cam.position);
            orbit.focus = spec_cam.position;
        } else {
            let follow_actor = if spectating {
                spec_cam
                    .follow
                    .filter(|&a| a < positions.len())
                    .unwrap_or(0)
            } else {
                0
            };
            // Behind the loading overlay the camera sweeps around the player so
            // every direction is drawn (and its GPU work done) before play. The
            // eye snaps there and back rather than easing into the first view.
            let sweep = startup.sweep();
            orbit.shown = if sweep.is_some() {
                orbit.distance
            } else {
                camera::ease_zoom(orbit.shown, orbit.distance, camera_secs)
            };
            // The eyes and chest of the body followed, however tall it is.
            let focus = positions[follow_actor]
                + Vec3::Y * camera::focus_height(orbit.shown, statures.height(follow_actor));
            orbit.focus = focus;
            let direction = Quat::from_rotation_y(orbit.yaw + sweep.unwrap_or(0.0))
                * Vec3::new(0.0, orbit.pitch.sin(), orbit.pitch.cos());
            // First person sits at the eyes and looks along the boom; there is no
            // boom to collide, and a near-zero offset would give a noisy view.
            let first_person = sweep.is_none() && camera::first_person(orbit.shown);
            let eye = if first_person {
                focus
            } else {
                camera::resolve_eye(
                    focus,
                    direction,
                    orbit.shown,
                    orbit.eye.filter(|_| sweep.is_none()),
                    camera_secs,
                    &cached_obstacles,
                )
            };
            orbit.eye = sweep.is_none().then_some(eye);
            // Never render the focused model from inside it.
            if camera::hides_player(focus, eye) {
                hidden_actor = Some(follow_actor);
            }
            // Keep a valid view direction even if the focus is inside an obstacle.
            let view = (focus - eye)
                .try_normalize()
                .filter(|_| !first_person)
                .unwrap_or(-direction);
            *camera = Transform::from_translation(eye).looking_to(view, Vec3::Y);
        }
    }
    for (fighter, mut transform, mut visibility) in &mut fighters {
        *visibility = if fighter.0 < positions.len()
            && hidden_actor != Some(fighter.0)
            && practice.shows(fighter.0)
        {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if fighter.0 >= positions.len() {
            continue;
        }
        transform.translation = positions[fighter.0];
        // A summon (ADR 0110) without a model of its own is drawn as a
        // smaller body of its team's colour; a mirror is its owner's shadow,
        // as large as its owner.
        transform.scale = Vec3::splat(
            if practice
                .arena
                .fighters()
                .get(fighter.0)
                .is_some_and(|unit| {
                    unit.unit.is_some()
                        && shade::caster_of(unit).is_none()
                        && unit_body::model_of(unit).is_none()
                })
            {
                SUMMON_SCALE
            } else {
                1.0
            },
        );
        transform.rotation = Quat::from_rotation_y(if fighter.0 == 0 && !spectating {
            practice.facing
        } else {
            drawn_facing(&practice, fighter.0)
        });
    }
    practice.frames = practice.frames.saturating_add(1);
}
