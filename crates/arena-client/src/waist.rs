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
//! (`Controller::stands`).
//!
//! A cast or strike masked off the legs (`animation_masks`, ADR 0163) has a
//! spine made for hips of its own, not for these. Whatever the kit, its
//! chest is put where the clip has it: turned back by the difference between
//! the two hips. Where that would wring the waist (legs running to the left
//! under a chest that aims to the right), the hips come round a little under
//! the same legs, the chest falls short of the rest, and the arms and the
//! head take that up, so the hand still points where it aims.
//! Presentation only.
use bevy::animation::{AnimatedBy, AnimationTargetId};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::{
    animation_masks::{self, Settings},
    character_animation::Controller,
};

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
/// What takes up the rest of a turn: the thighs under hips that come round,
/// and each arm with the collarbone it hangs on.
const THIGHS: [&str; 2] = ["thigh_l", "thigh_r"];
const ARMS: [[&str; 2]; 2] = [["clavicle_l", "upperarm_l"], ["clavicle_r", "upperarm_r"]];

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
    /// The chest's rest in the pelvis.
    chest: Quat,
    limbs: Option<Limbs>,
}

/// The [`THIGHS`] and [`ARMS`] of a whole body.
#[derive(Debug, PartialEq)]
struct Limbs {
    thighs: [Entity; 2],
    arms: [[Entity; 2]; 2],
}

/// Finds the waist of every character spawned since the last frame.
pub(crate) fn find(
    mut commands: Commands,
    added: Query<(Entity, &Name, Option<&ChildOf>), Added<Name>>,
    transforms: Query<&Transform>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    let child = |of: Entity, joint: &str| {
        let named = |child: &Entity| names.get(*child).is_ok_and(|n| n.as_str() == joint);
        children.get(of).ok()?.iter().find(named)
    };
    for (pelvis, name, parent) in &added {
        if name.as_str() != "pelvis" {
            continue;
        }
        let mut above = [pelvis; ABOVE.len()];
        let mut below = pelvis;
        let whole = ABOVE.iter().zip(&mut above).all(|(joint, found)| {
            let next = child(below, joint);
            below = next.unwrap_or(below);
            *found = below;
            next.is_some()
        });
        let Ok(rest) = transforms.get(pelvis) else {
            continue;
        };
        let root = parent.and_then(|parent| transforms.get(parent.parent()).ok());
        let root = root.map_or(Quat::IDENTITY, |root| root.rotation);
        let chest = above[..SPINE].iter().fold(Quat::IDENTITY, |at, joint| {
            at * transforms
                .get(*joint)
                .map_or(Quat::IDENTITY, |j| j.rotation)
        });
        let limbs = || {
            let arm = |[collar, arm]: [&str; 2]| {
                let collar = child(above[SPINE - 1], collar)?;
                Some([collar, child(collar, arm)?])
            };
            Some(Limbs {
                thighs: [child(pelvis, THIGHS[0])?, child(pelvis, THIGHS[1])?],
                arms: [arm(ARMS[0])?, arm(ARMS[1])?],
            })
        };
        if whole {
            commands.entity(pelvis).insert(Waist {
                rest: rest.rotation,
                up: root.inverse() * Vec3::Y,
                above,
                chest,
                limbs: limbs(),
            });
        }
    }
}

/// How far `turn` goes about `up` (radians, to her left).
fn yaw_of(up: Vec3, turn: Quat) -> f32 {
    let turn = if turn.w < 0.0 { -turn } else { turn };
    2.0 * turn.xyz().dot(up).atan2(turn.w)
}

/// How far a clip has turned the hips about `up` (radians, to her left), as
/// far as it counts.
fn turned(up: Vec3, rest: Quat, now: Quat) -> f32 {
    let yaw = yaw_of(up, now * rest.inverse());
    let t = ((yaw.abs().to_degrees() - FROM) / (FULL - FROM)).clamp(0.0, 1.0);
    yaw * t * t * (3.0 - 2.0 * t)
}

/// What a masked clip asks of hips and chest beside the gait's own turn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Aim {
    /// The hips come round by this, the legs under them do not (radians).
    hips: f32,
    /// The chest's turn over those hips, from where the clip's spine has it.
    chest: Quat,
    /// How far the chest falls short, for the arms and the head (radians).
    short: f32,
}

impl Aim {
    const NONE: Self = Self {
        hips: 0.0,
        chest: Quat::IDENTITY,
        short: 0.0,
    };

    /// For the hips at `now` and a clip made for them at `made`, the spine
    /// turning the chest by `own` over either, as far as the clip has the
    /// body (`share`).
    fn new(up: Vec3, now: Quat, made: Quat, own: f32, share: f32) -> Self {
        let settings = Settings::get();
        let off = made * now.inverse();
        let twist = yaw_of(up, off) + own;
        let more = (twist.abs() - settings.twist_degrees.to_radians()).max(0.0);
        let hips = more.min(settings.hips_degrees.to_radians());
        let (hips, short) = (hips * twist.signum(), (more - hips) * twist.signum());
        let about = |angle| Quat::from_axis_angle(up, angle);
        let chest = about(-short) * made * (about(hips) * now).inverse();
        Self {
            hips: hips * share,
            chest: Quat::IDENTITY.slerp(chest, share),
            short: short * share,
        }
    }
}

/// Turns the hips the way the body goes, and the chest and head back.
/// `left` has the hips and the spine as this left them: a body no clip has
/// posed since (`animation_lod`) is not turned again.
#[allow(clippy::type_complexity)]
pub(crate) fn turn(
    waists: Query<(&Waist, &AnimatedBy, Entity, Option<&AnimationTargetId>)>,
    bodies: Query<(&Controller, &AnimationPlayer, Option<&AnimationGraphHandle>)>,
    graphs: Option<Res<Assets<AnimationGraph>>>,
    clips: Option<Res<Assets<AnimationClip>>>,
    mut joints: Query<&mut Transform>,
    mut left: Local<HashMap<Entity, [Quat; 2]>>,
) {
    let before = std::mem::take(&mut *left);
    for (waist, by, pelvis, target) in &waists {
        let Ok((body, player, graph)) = bodies.get(by.0) else {
            continue;
        };
        let aims = body.masked().next().is_some();
        if !body.stands() && !aims {
            continue;
        }
        let turns = |joint| joints.get(joint).map(|at: &Transform| at.rotation);
        let Ok(posed) = turns(pelvis) else { continue };
        let mut spines = [Quat::IDENTITY; SPINE];
        for (joint, turn) in waist.above.iter().zip(&mut spines) {
            *turn = turns(*joint).unwrap_or(*turn);
        }
        if before.get(&pelvis) == Some(&[posed, spines[0]]) {
            left.insert(pelvis, [posed, spines[0]]);
            continue;
        }
        // The hips as the masked clips themselves have them.
        let made = graph
            .filter(|_| aims)
            .and_then(|graph| graphs.as_ref()?.get(graph))
            .zip(clips.as_deref())
            .zip(target)
            .and_then(|((graph, clips), target)| {
                animation_masks::sampled(body.masked(), (player, graph, clips), *target)
            });
        let masked = made.map_or(0.0, |(_, share)| share);
        let over = body.over_gait();
        let (more, clips) = if body.stands() {
            (
                body.bearing() - body.clips_bearing(player),
                turned(waist.up, waist.rest, posed),
            )
        } else {
            (0.0, 0.0)
        };
        let spine =
            -((1.0 - over) * (1.0 - CHEST) * more + (over - masked).max(0.0) * (clips + more));
        let head = -(1.0 - over) * CHEST * more;
        if more.abs() < 1e-4 && spine.abs() < 1e-4 && masked == 0.0 {
            continue;
        }
        let about = |angle| Quat::from_axis_angle(waist.up, angle);
        let gone = about(more) * posed;
        let aim = made.map_or(Aim::NONE, |(made, share)| {
            let chest: Quat = spines.iter().product();
            let own = waist.rest * chest * waist.chest.inverse() * waist.rest.inverse();
            Aim::new(waist.up, gone, made, yaw_of(waist.up, own), share)
        });
        let hips = (about(aim.hips) * gone).normalize();
        let mut place = |joint: Entity, turn: &dyn Fn(Quat) -> Quat| {
            let mut joint = joints.get_mut(joint).ok()?;
            joint.rotation = turn(joint.rotation).normalize();
            Some(joint.rotation)
        };
        place(pelvis, &|_| hips);
        if let Some(limbs) = waist.limbs.as_ref().filter(|_| aim.hips != 0.0) {
            for thigh in limbs.thighs {
                place(thigh, &|thigh| hips.inverse() * gone * thigh);
            }
        }
        // A third of the chest's way for each joint of the spine.
        let part = Quat::IDENTITY.slerp(aim.chest, 1.0 / SPINE as f32);
        let mut below = hips;
        for (k, joint) in waist.above.into_iter().enumerate() {
            let by = if k < SPINE {
                part * about(spine / SPINE as f32)
            } else {
                about((head + aim.short) / (ABOVE.len() - SPINE) as f32)
            };
            // About the body's vertical, whatever the joints below made of it.
            let Some(set) = place(joint, &|at| below.inverse() * by * below * at) else {
                break;
            };
            below *= set;
            if k == 0 {
                left.insert(pelvis, [hips, set]);
            }
            let arms = waist.limbs.as_ref().map(|limbs| limbs.arms);
            if k == SPINE - 1
                && aim.short != 0.0
                && let Some(arms) = arms
            {
                for [collar, arm] in arms {
                    let Some(collar) = place(collar, &|at| at) else {
                        continue;
                    };
                    let shoulder = below * collar;
                    let by = about(aim.short);
                    place(arm, &|at| shoulder.inverse() * by * shoulder * at);
                }
            }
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
