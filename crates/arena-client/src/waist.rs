//! Which way a running body's hips go (ADR 0173).
//!
//! There is a run ahead, one back and one to each side; bodies go every way
//! between. So the hips, and the legs with them, turn from the clip's way to
//! the way the body really goes ([`Bearing`]). The spine takes most of that
//! back: the chest follows by [`CHEST`], the head looks ahead.
//!
//! The moves that go over a gait (`swing_clip::Layer`) are made for hips
//! that face ahead, and would strike as far off as the hips are turned.
//! While one plays, the spine takes all of the turn back, by as much as the
//! move has of the upper body. The gaits' own sway is below [`FROM`] and
//! stays. Only for a kit whose strafes are runs to the side
//! (`Controller::stands`). Presentation only.
use bevy::animation::AnimatedBy;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::character_animation::Controller;

/// The chest's part of the hips' turn, as the strafes have it: 36 of 90
/// degrees (`scripts/finished_kit/side_run.py`).
const CHEST: f32 = 0.4;
/// Where the turn a clip gives the hips begins to count, and from where all
/// of it does (degrees).
const FROM: f32 = 15.0;
const FULL: f32 = 35.0;
/// How fast the hips come round (per second): a quarter turn in about a
/// quarter of a second, with a soft start and end.
const PACE: f32 = 18.0;
/// The spine, the neck and the head, lowest first.
const ABOVE: [&str; 5] = ["spine_01", "spine_02", "spine_03", "neck_01", "Head"];
const SPINE: usize = 3;

/// The way the legs run (radians to her left of ahead), as it is shown: it
/// follows the way she goes and never jumps.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Bearing {
    at: f32,
    speed: f32,
}

impl Bearing {
    /// Turns toward `wanted` for `dt` seconds (a critically damped spring,
    /// solved exactly, so any frame rate gives the same way round).
    pub fn follow(&mut self, wanted: f32, dt: f32) {
        let off = self.at - wanted;
        let pull = self.speed + PACE * off;
        let fade = (-PACE * dt).exp();
        self.at = wanted + (off + pull * dt) * fade;
        self.speed = (self.speed - PACE * pull * dt) * fade;
    }

    pub fn set(&mut self, at: f32) {
        *self = Self { at, speed: 0.0 };
    }

    pub fn get(self) -> f32 {
        self.at
    }
}

/// On a body's pelvis: its rest, the body's vertical as the pelvis's parent
/// has it (a kit's root may lie on its back), and the joints of [`ABOVE`].
#[derive(Component, Debug, PartialEq)]
pub(crate) struct Waist {
    rest: Quat,
    up: Vec3,
    above: [Entity; ABOVE.len()],
}

/// Finds the waist of every character spawned since the last frame.
pub(crate) fn find(
    mut commands: Commands,
    added: Query<(Entity, &Name, Option<&ChildOf>), Added<Name>>,
    transforms: Query<&Transform>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    for (pelvis, name, parent) in &added {
        if name.as_str() != "pelvis" {
            continue;
        }
        let mut above = [pelvis; ABOVE.len()];
        let mut below = pelvis;
        let whole = ABOVE.iter().zip(&mut above).all(|(joint, found)| {
            let next = children.get(below).ok().and_then(|children| {
                let named = |child: &Entity| names.get(*child).is_ok_and(|n| n.as_str() == *joint);
                children.iter().find(named)
            });
            below = next.unwrap_or(below);
            *found = below;
            next.is_some()
        });
        let Ok(rest) = transforms.get(pelvis) else {
            continue;
        };
        let root = parent.and_then(|parent| transforms.get(parent.parent()).ok());
        let root = root.map_or(Quat::IDENTITY, |root| root.rotation);
        if whole {
            commands.entity(pelvis).insert(Waist {
                rest: rest.rotation,
                up: root.inverse() * Vec3::Y,
                above,
            });
        }
    }
}

/// How far a clip has turned the hips about `up` (radians, to her left), as
/// far as it counts.
fn turned(up: Vec3, rest: Quat, now: Quat) -> f32 {
    let turn = now * rest.inverse();
    let turn = if turn.w < 0.0 { -turn } else { turn };
    let yaw = 2.0 * turn.xyz().dot(up).atan2(turn.w);
    let t = ((yaw.abs().to_degrees() - FROM) / (FULL - FROM)).clamp(0.0, 1.0);
    yaw * t * t * (3.0 - 2.0 * t)
}

/// Turns the hips the way the body goes, and the chest and head back.
/// `left` has the hips as this left them: a body no clip has posed since
/// (`animation_lod`) is not turned again.
pub(crate) fn turn(
    waists: Query<(&Waist, &AnimatedBy, Entity)>,
    bodies: Query<(&Controller, &AnimationPlayer)>,
    mut joints: Query<&mut Transform>,
    mut left: Local<HashMap<Entity, Quat>>,
) {
    let before = std::mem::take(&mut *left);
    for (waist, by, pelvis) in &waists {
        let Ok((body, player)) = bodies.get(by.0) else {
            continue;
        };
        if !body.stands() {
            continue;
        }
        let Ok(mut hips) = joints.get_mut(pelvis) else {
            continue;
        };
        if before.get(&pelvis) == Some(&hips.rotation) {
            left.insert(pelvis, hips.rotation);
            continue;
        }
        let over = body.over_gait();
        let more = body.bearing() - body.clips_bearing(player);
        let clips = turned(waist.up, waist.rest, hips.rotation);
        let spine = -((1.0 - over) * (1.0 - CHEST) * more + over * (clips + more));
        let head = -(1.0 - over) * CHEST * more;
        if more.abs() < 1e-4 && spine.abs() < 1e-4 {
            continue;
        }
        hips.rotation = (Quat::from_axis_angle(waist.up, more) * hips.rotation).normalize();
        left.insert(pelvis, hips.rotation);
        let mut below = hips.rotation;
        for (k, joint) in waist.above.into_iter().enumerate() {
            let share = if k < SPINE {
                spine / SPINE as f32
            } else {
                head / (ABOVE.len() - SPINE) as f32
            };
            let Ok(mut joint) = joints.get_mut(joint) else {
                break;
            };
            // About the body's vertical, whatever the joints below made of it.
            let about = Quat::from_axis_angle(waist.up, share);
            joint.rotation = (below.inverse() * about * below * joint.rotation).normalize();
            below *= joint.rotation;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character_animation::Clip;

    fn yaw(degrees: f32) -> Quat {
        Quat::from_rotation_y(degrees.to_radians())
    }

    #[test]
    fn a_runs_sway_does_not_count_and_a_strafes_turn_counts_whole() {
        let rest = Quat::from_rotation_x(0.3);
        for sway in [-12.0, 0.0, 12.0] {
            assert_eq!(turned(Vec3::Y, rest, yaw(sway) * rest), 0.0);
        }
        for turn in [-80.0_f32, -60.0, 60.0, 80.0] {
            for now in [yaw(turn) * rest, -(yaw(turn) * rest)] {
                let found = turned(Vec3::Y, rest, now).to_degrees();
                assert!((found - turn).abs() < 0.01);
            }
        }
    }

    #[test]
    fn the_hips_come_round_softly_and_alike_at_any_frame_rate() {
        let round = |fps: u32| {
            let (mut bearing, mut fastest, mut most) = (Bearing::default(), 0.0_f32, 0.0_f32);
            for _ in 0..fps * 3 / 10 {
                let was = bearing.get();
                bearing.follow(90.0, 1.0 / fps as f32);
                fastest = fastest.max((bearing.get() - was) * fps as f32);
                most = most.max(bearing.get());
            }
            (bearing.get(), fastest, most)
        };
        for fps in [30, 60, 120] {
            let (at, fastest, most) = round(fps);
            assert!((82.0..=90.0).contains(&at), "{fps} {at}");
            assert!(fastest < 650.0 && most <= 90.0, "{fps} {fastest}");
            assert!((at - round(60).0).abs() < 0.1);
        }
    }

    /// One body: its player, its hips and the joints above.
    fn body(
        app: &mut App,
        root: Quat,
        controller: Controller,
        player: AnimationPlayer,
    ) -> Vec<Entity> {
        app.add_systems(Update, (find, turn).chain());
        let world = app.world_mut();
        let by = world.spawn((controller, player)).id();
        let mut below = world.spawn(Transform::from_rotation(root)).id();
        let mut joints = Vec::new();
        for name in ["pelvis"].iter().chain(&ABOVE) {
            let at = match *name {
                "pelvis" => root.inverse() * Quat::from_rotation_x(0.1),
                _ => Quat::from_rotation_x(0.02),
            };
            let at = Transform::from_rotation(at);
            let joint = (Name::new(*name), at, ChildOf(below), AnimatedBy(by));
            below = world.spawn(joint).id();
            joints.push(below);
        }
        joints
    }

    /// Where hips, chest and head face (degrees to her left).
    fn facing(app: &App, root: Quat, joints: &[Entity]) -> [f32; 3] {
        let mut at = root;
        let headings: Vec<f32> = joints
            .iter()
            .map(|joint| {
                at *= app.world().get::<Transform>(*joint).unwrap().rotation;
                let ahead = at * Vec3::Z;
                ahead.x.atan2(ahead.z).to_degrees()
            })
            .collect();
        [headings[0], headings[SPINE], headings[ABOVE.len()]]
    }

    fn assert_faces(found: [f32; 3], wanted: [f32; 3], what: &str) {
        for (found, wanted) in found.iter().zip(wanted) {
            assert!((found - wanted).abs() < 1.5, "{what}: {found} for {wanted}");
        }
    }

    /// Between ahead and the side, on the run ahead: the hips go the way
    /// she goes, the chest a part of it, the head none. With a move over it
    /// the chest faces ahead. The kits' root lies on its back.
    #[test]
    fn hips_go_her_way_and_the_chest_strikes_ahead() {
        let lying = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        for root in [Quat::IDENTITY, lying] {
            for way in [-45.0_f32, 0.0, 20.0, 45.0] {
                for over in [0.0, 1.0] {
                    let controller = Controller::running(way.to_radians(), over);
                    let mut player = AnimationPlayer::default();
                    player.play(controller.node(Clip::Forward));
                    let mut app = App::new();
                    let joints = body(&mut app, root, controller, player);
                    app.update();
                    let chest = way * CHEST * (1.0 - over);
                    let what = format!("{way} {over}");
                    let faces = facing(&app, root, &joints);
                    assert_faces(faces, [way, chest, 0.0], &what);
                    // Nothing posed it since: it is not turned further.
                    app.update();
                    assert_faces(facing(&app, root, &joints), [way, chest, 0.0], &what);
                }
            }
        }
    }

    /// On a strafe the clip has turned the hips already.
    #[test]
    fn a_strafe_to_the_side_stays_as_it_is_made_until_a_move_goes_over_it() {
        for (over, chest) in [(0.0, 70.0), (1.0, 0.0)] {
            let controller = Controller::running(90_f32.to_radians(), over);
            let mut player = AnimationPlayer::default();
            player.play(controller.node(Clip::DaggerRunLeft));
            let mut app = App::new();
            let joints = body(&mut app, Quat::IDENTITY, controller, player);
            app.update();
            let posed = |app: &mut App| {
                for (k, joint) in joints.iter().enumerate() {
                    let at = if k == 0 {
                        yaw(70.0) * Quat::from_rotation_x(0.1)
                    } else {
                        Quat::from_rotation_x(0.02)
                    };
                    app.world_mut()
                        .get_mut::<Transform>(*joint)
                        .unwrap()
                        .rotation = at;
                }
            };
            posed(&mut app);
            app.update();
            let faces = facing(&app, Quat::IDENTITY, &joints);
            assert_faces(faces, [70.0, chest, chest], "strafe");
        }
    }

    #[test]
    fn a_body_without_the_whole_spine_has_no_waist() {
        let mut app = App::new();
        app.add_systems(Update, find);
        let world = app.world_mut();
        let pelvis = world.spawn((Name::new("pelvis"), Transform::default()));
        let pelvis = pelvis.id();
        world.spawn((Name::new("spine_01"), Transform::default(), ChildOf(pelvis)));
        app.update();
        assert!(app.world().get::<Waist>(pelvis).is_none());
    }
}
