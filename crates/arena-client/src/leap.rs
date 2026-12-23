//! A jump on the run (ADR 0177).
//!
//! The jump's clips begin and end standing (ADR 0175), and a run is far from
//! that. Blending two clips over a few frames pulled raised arms down at
//! once. So at each join ([`Join`]) the body starts from the very pose it had
//! and goes over to the new clip joint by joint ([`Join::seconds`]), slowly at
//! first: the legs soonest, the arms last.
//!
//! Coming down on the run, the hips also give and rise again while the feet
//! keep to the run's steps ([`give`]). Whatever gait it is, whichever way.
//!
//! Only for a kit with every clip (`Controller::stands`), and only for a
//! body posed every frame (`animation_lod`). Presentation only.
use bevy::animation::AnimatedBy;
use bevy::prelude::*;

use crate::{animation_lod::AnimationLod, character_animation::Controller};

/// How far the hips give (m, in the kit's own size), and the chest and head
/// lean (degrees), landing on the run from a whole jump.
const DIP: f32 = 0.27;
const LEAN: f32 = 32.0;
const NOD: f32 = -8.0;
/// When it is deepest, and when it is over (s after the feet touch).
const DEEPEST: f32 = 0.11;
pub(crate) const OVER: f32 = 0.46;
/// How much of it shows going backwards.
const EASY: f32 = 0.5;
/// A fall of this much gives all of it (m).
const WHOLE: f32 = 1.2;

/// How the legs leap, along the way they ran.
struct Kind {
    /// Thigh and shin of the leg that swings up, and of the one that drives
    /// (degrees ahead of straight down).
    lead: [f32; 2],
    trail: [f32; 2],
    /// Where the driving foot leaves the ground, from the hips (m), its heel
    /// raised (degrees, and the ankle by it, m).
    left: f32,
    heel: f32,
    raised: f32,
}
/// Off the run she leaps: the foot on the ground drives her up and trails, the
/// other knee comes up, and they are together again before she is down.
const LEAP: Kind = Kind {
    lead: [64.0, -24.0],
    trail: [-24.0, -46.0],
    left: -0.44,
    heel: 32.0,
    raised: 0.055,
};
/// Backwards she hops: pushed off by a foot before her, the knees a little up.
const HOP: Kind = Kind {
    lead: [54.0, -46.0],
    trail: [20.0, -4.0],
    left: 0.24,
    heel: 16.0,
    raised: 0.03,
};
/// The legs are held so till, and together again (s after she jumps).
const STRIDE: [f32; 2] = [0.30, 0.70];
/// Till then the foot stays on the ground (s, when the jump's clip leaves it
/// as well); so long after, the leg trails.
const DRIVE: f32 = 0.12;
const TRAILS: f32 = 0.12;

/// A leap off a gait: which leg swings (of [`LEGS`]), the axis its lean ahead
/// turns about, and whether it goes backwards.
#[derive(Clone, Copy)]
struct Stride {
    lead: usize,
    across: Vec3,
    back: bool,
}

impl Stride {
    fn kind(&self) -> &'static Kind {
        if self.back { &HOP } else { &LEAP }
    }
}

/// Where one clip takes over from another in a jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Join {
    /// Off the ground from a stand, whatever its long idle was at.
    Stand,
    /// Off the ground out of a gait.
    Off,
    /// The same with the arms still up from the jump before: they fall as she
    /// pushes off, and rise again.
    Again,
    /// Out of the air into a gait, or to a stand on top of something.
    Down,
    /// Out of the landing into a gait.
    Up,
}

/// The parts of a body that keep a pose for a time of their own.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Hips,
    Trunk,
    UpperArm,
    Forearm,
    Hand,
    Leg,
}

impl Join {
    /// Whether a foot drives her off a gait.
    fn drives(self) -> bool {
        matches!(self, Self::Off | Self::Again)
    }

    /// How long the clip takes to have all of a part (s).
    fn seconds(self, part: Part) -> f32 {
        match (self, part) {
            // Her feet are to stay where they are as she pushes off.
            (Self::Stand, Part::Hips | Part::Leg) => 0.07,
            (Self::Stand, Part::Hand) => 0.22,
            (Self::Stand, _) => 0.18,
            (Self::Again, Part::UpperArm) => 0.15,
            (Self::Again, Part::Forearm) => 0.18,
            (Self::Again, Part::Hand) => 0.21,
            (Self::Off, Part::UpperArm) => 0.30,
            (Self::Off, Part::Forearm) => 0.40,
            (Self::Off, Part::Hand) => 0.48,
            (Self::Off | Self::Again, Part::Hips | Part::Trunk) => 0.26,
            (Self::Off | Self::Again, Part::Leg) => 0.15,
            // Loose: each part comes down after the one above it.
            (Self::Down, Part::UpperArm) => 0.30,
            (Self::Down, Part::Forearm) => 0.38,
            (Self::Down, Part::Hand) => 0.46,
            (Self::Down, Part::Hips | Part::Trunk) => 0.30,
            (Self::Down, Part::Leg) => 0.16,
            (Self::Up, _) => 0.28,
        }
    }
}

impl Join {
    /// What a joint fades from. A pose at rest holds still while the clip
    /// takes over; from a stand only what the idle had moved is faded, so
    /// that the push-off shows whole.
    fn start(self, before: &Transform, first: &Transform, clip: &Transform) -> Transform {
        if self != Self::Stand {
            return *before;
        }
        Transform {
            translation: before.translation - first.translation + clip.translation,
            rotation: (before.rotation * first.rotation.inverse() * clip.rotation).normalize(),
            ..*clip
        }
    }
}

const JOINTS: [(&str, Part); 22] = [
    ("pelvis", Part::Hips),
    ("spine_01", Part::Trunk),
    ("spine_02", Part::Trunk),
    ("spine_03", Part::Trunk),
    ("neck_01", Part::Trunk),
    ("Head", Part::Trunk),
    ("clavicle_l", Part::UpperArm),
    ("upperarm_l", Part::UpperArm),
    ("lowerarm_l", Part::Forearm),
    ("hand_l", Part::Hand),
    ("clavicle_r", Part::UpperArm),
    ("upperarm_r", Part::UpperArm),
    ("lowerarm_r", Part::Forearm),
    ("hand_r", Part::Hand),
    ("thigh_l", Part::Leg),
    ("calf_l", Part::Leg),
    ("foot_l", Part::Leg),
    ("ball_l", Part::Leg),
    ("thigh_r", Part::Leg),
    ("calf_r", Part::Leg),
    ("foot_r", Part::Leg),
    ("ball_r", Part::Leg),
];
const SPINE: usize = 1;
const HEAD: usize = 5;
const LEGS: [usize; 2] = [14, 18];

type Pose = [Transform; JOINTS.len()];

/// On a body's pelvis: its joints, and how they stood.
#[derive(Component)]
pub(crate) struct Leap {
    joints: [Entity; JOINTS.len()],
    /// Up, and the axis a lean ahead turns about, as the pelvis's parent
    /// has them (a kit's root may lie on its back).
    up: Vec3,
    across: Vec3,
    /// As last shown.
    last: Option<Pose>,
    /// The join being faded: which, how long ago, the pose before it and
    /// the clip's first.
    join: Option<(Join, f32, Pose, Pose)>,
    /// The most a cast or strike over the jump has had of the arms and the
    /// chest since: they are its own, and go with it (`animation_masks`).
    given: f32,
    /// The leap off a gait, and since when.
    stride: Option<(Stride, f32)>,
    /// The number of the last one seen.
    joined: u32,
}

/// Finds the joints of every character spawned since the last frame.
pub(crate) fn find(
    mut commands: Commands,
    added: Query<(Entity, &Name, Option<&ChildOf>), Added<Name>>,
    transforms: Query<&Transform>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    for (pelvis, name, parent) in &added {
        if name.as_str() != JOINTS[0].0 {
            continue;
        }
        let mut found = [None; JOINTS.len()];
        found[0] = Some(pelvis);
        for joint in children.iter_descendants(pelvis) {
            let Ok(name) = names.get(joint) else { continue };
            if let Some(at) = JOINTS.iter().position(|(joint, _)| *joint == name.as_str()) {
                found[at].get_or_insert(joint);
            }
        }
        let root = parent.and_then(|parent| transforms.get(parent.parent()).ok());
        let root = root.map_or(Quat::IDENTITY, |root| root.rotation).inverse();
        if found.iter().all(Option::is_some) {
            commands.entity(pelvis).insert(Leap {
                joints: found.map(|joint| joint.expect("all are there")),
                up: root * Vec3::Y,
                across: root * Vec3::X,
                last: None,
                join: None,
                given: 0.0,
                stride: None,
                joined: 0,
            });
        }
    }
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// How much of a landing on the run shows `t` seconds after the feet touch.
fn depth(t: f32) -> f32 {
    if t < DEEPEST {
        // The fall goes on into it: fast at first.
        1.0 - (1.0 - (t / DEEPEST).max(0.0)).powi(2)
    } else {
        1.0 - ease((t - DEEPEST) / (OVER - DEEPEST))
    }
}

/// How much of the whole landing a fall of `metres` makes.
pub(crate) fn weight(metres: f32) -> f32 {
    ease(metres / WHOLE)
}

/// Hip, knee and ankle of a leg.
fn leg(pose: &Pose, thigh: usize) -> [Transform; 3] {
    let hip = pose[0] * pose[thigh];
    let knee = hip * pose[thigh + 1];
    [hip, knee, knee * pose[thigh + 2]]
}

/// Bends a leg so that from `hips` its ankle is at `ankle`, the foot turned
/// as `sole`. The knee bends the way it was bent, and ahead.
fn reach(pose: &mut Pose, hips: Transform, thigh: usize, ankle: Vec3, sole: Quat, ahead: Vec3) {
    let old = leg(pose, thigh);
    let [hip, knee, foot] = old.map(|joint| joint.translation);
    let from = (hips * pose[thigh]).translation;
    let (upper, lower) = (hip.distance(knee), knee.distance(foot));
    if upper.min(lower) < 1e-2 {
        return;
    }
    let way = ankle - from;
    let far = way
        .length()
        .clamp((upper - lower).abs() + 1e-3, (upper + lower) * 0.998);
    let way = way.normalize_or(-ahead);
    let along = (upper * upper - lower * lower + far * far) / (2.0 * far);
    let line = (foot - hip).normalize_or(way);
    let bent = (knee - hip) - line * (knee - hip).dot(line) + ahead * 0.1;
    let bent = (bent - way * bent.dot(way)).normalize_or(ahead);
    let to_knee = way * along + bent * (upper * upper - along * along).max(0.0).sqrt();
    let to_ankle = way * far - to_knee;
    let turned = |from: Vec3, to: Vec3, joint: Quat| {
        (Quat::from_rotation_arc(from.normalize(), to.normalize()) * joint).normalize()
    };
    let femur = turned(knee - hip, to_knee, old[0].rotation);
    let shin = turned(foot - knee, to_ankle, old[1].rotation);
    pose[thigh].rotation = (hips.rotation.inverse() * femur).normalize();
    pose[thigh + 1].rotation = (femur.inverse() * shin).normalize();
    pose[thigh + 2].rotation = (shin.inverse() * sole).normalize();
}

/// The leg that drives her off the run, `since` she jumped: its foot from
/// where it was (`before`) to where it leaves, on the ground for as long as the
/// `clip` has its feet there, which began at `first`.
fn drive(pose: &mut Pose, [before, first, clip]: [&Pose; 3], up: Vec3, stride: Stride, since: f32) {
    let (thigh, across, kind) = (LEGS[1 - stride.lead], stride.across, stride.kind());
    let ahead = across.cross(up);
    let planted = 1.0 - ease((since - DRIVE) / TRAILS);
    if planted <= 0.0 {
        return;
    }
    let [was, began, is] = [before, first, clip].map(|pose| leg(pose, thigh)[2]);
    let gone = (since / DRIVE).min(1.0);
    let settling = 1.0 - ease(since / 0.06);
    let height = is.translation.dot(up)
        + (was.translation - began.translation).dot(up) * settling
        + kind.raised * gone * gone;
    let start = was.translation.dot(ahead);
    let behind = pose[0].translation.dot(ahead) + kind.left;
    let ankle = up * height
        + ahead * (start + (behind - start) * gone)
        + across * was.translation.dot(across);
    let heel = Quat::from_axis_angle(across, (kind.heel * gone * gone).to_radians());
    let sole = was.rotation.slerp(heel * is.rotation, ease(since / 0.06));
    let mut driven = *pose;
    reach(&mut driven, pose[0], thigh, ankle, sole, ahead);
    for joint in thigh..thigh + 3 {
        pose[joint].rotation = pose[joint].rotation.slerp(driven[joint].rotation, planted);
    }
}

/// Legs still straight from the fall, under hips that bend already: no foot
/// lower than the clip has it.
fn clear(pose: &mut Pose, clip: &Pose, up: Vec3, across: Vec3) {
    for thigh in LEGS {
        let [.., ankle] = leg(pose, thigh);
        let [.., least] = leg(clip, thigh);
        let sunk = (least.translation - ankle.translation).dot(up);
        if sunk > 0.0 {
            let (hips, over) = (pose[0], ankle.translation + up * sunk);
            // As flat as it is deep: the toes would go in first.
            let sole = ankle.rotation.slerp(least.rotation, ease(sunk / 0.05));
            reach(pose, hips, thigh, over, sole, across.cross(up));
        }
    }
}

/// The hips lowered by `share` of the whole, the feet where they were, the
/// chest leaning by `lean` of it.
fn give(pose: &mut Pose, up: Vec3, [across, knees]: [Vec3; 2], share: f32, lean: f32) {
    let hips = pose[0];
    let sunk = Transform {
        translation: hips.translation - up * DIP * share,
        ..hips
    };
    for thigh in LEGS {
        let [.., ankle] = leg(pose, thigh);
        reach(pose, sunk, thigh, ankle.translation, ankle.rotation, knees);
    }
    pose[0] = sunk;
    let mut below = hips.rotation;
    for (k, joint) in pose[SPINE..=HEAD].iter_mut().enumerate() {
        // Three of the spine lean, the neck and the head nod.
        let degrees = if k < 3 { LEAN / 3.0 } else { NOD / 2.0 };
        let about = Quat::from_axis_angle(across, (degrees * share * lean).to_radians());
        joint.rotation = (below.inverse() * about * below * joint.rotation).normalize();
        below *= joint.rotation;
    }
}

/// The leg that swings while the other stands: its foot is the higher.
fn swinging(pose: &Pose, up: Vec3) -> usize {
    let height = |thigh: usize| {
        let foot = pose[0] * pose[thigh] * pose[thigh + 1] * pose[thigh + 2];
        foot.translation.dot(up)
    };
    usize::from(height(LEGS[1]) > height(LEGS[0]))
}

/// The legs of a leap, by `share`.
fn split(pose: &mut Pose, up: Vec3, stride: Stride, share: f32) {
    let (across, kind) = (stride.across, stride.kind());
    let hips = pose[0].rotation;
    let ahead = across.cross(up);
    for (leg, thigh) in LEGS.into_iter().enumerate() {
        let mut above = hips;
        let mut stood = hips;
        let angles = if leg == stride.lead {
            kind.lead
        } else {
            kind.trail
        };
        for (k, degrees) in angles.into_iter().enumerate() {
            let joint = thigh + k;
            stood *= pose[joint].rotation;
            let along = (stood * pose[joint + 1].translation).normalize_or(-up);
            let (sin, cos) = degrees.to_radians().sin_cos();
            let way = (ahead * sin - up * cos + across * along.dot(across)).normalize();
            let turned = Quat::from_rotation_arc(along, way) * stood;
            let shown = stood.slerp(turned, share).normalize();
            pose[joint].rotation = (above.inverse() * shown).normalize();
            above = shown;
        }
    }
}

/// Fades the last join, and gives on landing.
pub(crate) fn follow(
    time: Res<Time>,
    mut leaps: Query<(&mut Leap, &AnimatedBy)>,
    bodies: Query<(&Controller, Option<&AnimationLod>)>,
    mut joints: Query<&mut Transform>,
) {
    for (mut leap, by) in &mut leaps {
        let Ok((body, lod)) = bodies.get(by.0) else {
            continue;
        };
        let leap = &mut *leap;
        let (join, number) = body.joined();
        let fresh = std::mem::replace(&mut leap.joined, number) != number;
        if !body.stands() || lod.is_some_and(|lod| !lod.every_frame()) {
            (leap.last, leap.join, leap.stride) = (None, None, None);
            continue;
        }
        let mut clip: Pose = default();
        if !leap.joints.iter().zip(&mut clip).all(|(joint, pose)| {
            let found = joints.get(*joint);
            found.map(|found| *pose = *found).is_ok()
        }) {
            continue;
        }
        let mut pose = clip;
        if let Some(last) = leap.last.filter(|_| fresh) {
            let falling = matches!(leap.join, Some((Join::Down, ..)));
            let join = if join == Join::Off && falling {
                Join::Again
            } else {
                join
            };
            leap.join = Some((join, 0.0, last, clip));
            leap.given = 0.0;
            leap.stride = join.drives().then(|| {
                let (way, back) = body.way();
                let stride = Stride {
                    lead: swinging(&last, leap.up),
                    across: Quat::from_axis_angle(leap.up, way) * leap.across,
                    back,
                };
                (stride, 0.0)
            });
        }
        if let Some((stride, since)) = &mut leap.stride {
            // Down early, on something high: the legs come together at once.
            *since = if body.flies() {
                *since + time.delta_secs()
            } else {
                since.max(STRIDE[0]) + 4.0 * time.delta_secs()
            };
            let share = 1.0 - ease((*since - STRIDE[0]) / (STRIDE[1] - STRIDE[0]));
            split(&mut pose, leap.up, *stride, share);
            if share <= 0.0 {
                leap.stride = None;
            }
        }
        let gesture: f32 = body.masked().map(|(_, share)| share).sum();
        let gesture = gesture.min(1.0);
        if let Some((join, since, before, first)) = &mut leap.join {
            *since += time.delta_secs();
            leap.given = leap.given.max(gesture);
            let mut done = true;
            let from = before.iter().zip(first.iter());
            for ((shown, (before, first)), (_, part)) in pose.iter_mut().zip(from).zip(JOINTS) {
                let before = join.start(before, first, shown);
                let own = !matches!(part, Part::Hips | Part::Leg);
                let taken = ease(*since / join.seconds(part));
                let taken = taken.max(if own { leap.given } else { 0.0 });
                done &= taken >= 1.0;
                shown.translation = before.translation.lerp(shown.translation, taken);
                shown.rotation = before.rotation.slerp(shown.rotation, taken);
            }
            if join.drives() {
                // She bends, pushes and leaves the ground with the clip.
                let low = (before[0].translation - first[0].translation).dot(leap.up);
                let height = clip[0].translation.dot(leap.up) + low * (1.0 - ease(*since / 0.12));
                let above = height - pose[0].translation.dot(leap.up);
                pose[0].translation += leap.up * above;
                if let Some((stride, _)) = leap.stride {
                    drive(&mut pose, [before, first, &clip], leap.up, stride, *since);
                    if *join == Join::Again {
                        clear(&mut pose, &clip, leap.up, stride.across);
                    }
                }
            }
            if done {
                leap.join = None;
            }
        }
        if let Some((since, share)) = body.giving() {
            // A step back is slow, and takes less of it.
            let share = if body.way().1 { share * EASY } else { share };
            // The knees bend the way the legs run, not the way she looks.
            let knees = Quat::from_axis_angle(leap.up, body.bearing()) * leap.across;
            let knees = knees.cross(leap.up);
            // A chest that aims a cast or a strike does not nod with it.
            let lean = 1.0 - gesture;
            let axes = [leap.across, knees];
            give(&mut pose, leap.up, axes, depth(since) * share, lean);
        }
        for ((joint, shown), clip) in leap.joints.iter().zip(&pose).zip(&clip) {
            if shown != clip
                && let Ok(mut joint) = joints.get_mut(*joint)
            {
                *joint = *shown;
            }
        }
        leap.last = Some(pose);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A body standing with its knees a little bent, lengths as a kit's.
    fn standing() -> Pose {
        let mut pose: Pose = default();
        pose[0].translation = Vec3::Y * 0.95;
        for joint in &mut pose[SPINE..=HEAD] {
            joint.translation = Vec3::Y * 0.12;
        }
        for (thigh, side) in LEGS.into_iter().zip([1.0, -1.0]) {
            pose[thigh].translation = Vec3::X * 0.1 * side;
            pose[thigh].rotation = Quat::from_rotation_x(-0.15);
            pose[thigh + 1].translation = Vec3::NEG_Y * 0.44;
            pose[thigh + 1].rotation = Quat::from_rotation_x(0.3);
            pose[thigh + 2].translation = Vec3::NEG_Y * 0.42;
            pose[thigh + 2].rotation = Quat::from_rotation_x(-0.15);
        }
        pose
    }

    fn joint(pose: &Pose, thigh: usize, down: usize) -> Transform {
        (thigh..=thigh + down).fold(pose[0], |at, joint| at * pose[joint])
    }

    #[test]
    fn the_hips_give_and_the_feet_stay() {
        let stood = standing();
        for share in [0.0, 0.3, 1.0] {
            let mut pose = stood;
            give(&mut pose, Vec3::Y, [Vec3::X, Vec3::Z], share, 1.0);
            let sunk = stood[0].translation.y - pose[0].translation.y;
            assert!((sunk - DIP * share).abs() < 1e-4);
            for thigh in LEGS {
                let (was, is) = (joint(&stood, thigh, 2), joint(&pose, thigh, 2));
                assert!(was.translation.distance(is.translation) < 2e-3, "{share}");
                assert!(was.rotation.angle_between(is.rotation) < 2e-2);
                // The knee goes ahead of the foot, never behind.
                let knee = joint(&pose, thigh, 1).translation.z;
                assert!(knee >= joint(&stood, thigh, 1).translation.z - 1e-3);
            }
            let chest = pose[SPINE..SPINE + 3]
                .iter()
                .fold(pose[0].rotation, |at, joint| at * joint.rotation);
            assert!(((chest * Vec3::Y).z >= 0.0), "leans ahead");
        }
    }

    #[test]
    fn a_leap_off_the_run_has_one_knee_ahead_and_one_leg_behind() {
        let stood = standing();
        for lead in [0, 1] {
            let mut pose = stood;
            split(&mut pose, Vec3::Y, ahead(lead), 1.0);
            let knee = |leg: usize| joint(&pose, LEGS[leg], 1).translation;
            let foot = |leg: usize| joint(&pose, LEGS[leg], 2).translation;
            assert!(knee(lead).z > 0.3 && knee(1 - lead).z < -0.1);
            assert!(foot(1 - lead).z < knee(1 - lead).z && foot(lead).y > foot(1 - lead).y);
            assert_eq!(swinging(&pose, Vec3::Y), lead);
            let mut none = stood;
            split(&mut none, Vec3::Y, ahead(lead), 0.0);
            assert!(
                none[LEGS[0]]
                    .rotation
                    .angle_between(stood[LEGS[0]].rotation)
                    < 1e-3
            );
        }
    }

    fn ahead(lead: usize) -> Stride {
        Stride {
            lead,
            across: Vec3::X,
            back: false,
        }
    }

    /// To her left, and backwards: the foot pushes her the way she goes.
    #[test]
    fn a_leap_goes_the_way_she_ran() {
        let stood = standing();
        for (way, back, pushed) in [(1.57, false, Vec3::NEG_X), (0.0, true, Vec3::Z)] {
            let mut pose = stood;
            let turned = Quat::from_rotation_y(way);
            pose[0].rotation = turned;
            let run = Stride {
                lead: 1,
                across: turned * Vec3::X,
                back,
            };
            let clip = pose;
            drive(&mut pose, [&clip, &clip, &clip], Vec3::Y, run, DRIVE);
            let foot = joint(&pose, LEGS[0], 2).translation;
            assert!(foot.dot(pushed) > 0.15, "{way} {foot}");
        }
    }

    /// Landing on a strafe the legs face the side: a knee that is all but
    /// straight bends that way, never to where the chest looks.
    #[test]
    fn knees_bend_the_way_the_legs_run() {
        for way in [1.57_f32, -1.57, 0.0] {
            let mut pose = standing();
            let turned = Quat::from_rotation_y(way);
            pose[0].rotation = turned;
            for thigh in LEGS {
                // Straight, and a hair the wrong way.
                pose[thigh].rotation = Quat::from_rotation_x(0.02);
                pose[thigh + 1].rotation = Quat::from_rotation_x(-0.04);
            }
            give(&mut pose, Vec3::Y, [Vec3::X, turned * Vec3::Z], 1.0, 1.0);
            for thigh in LEGS {
                let [hip, knee, ankle] = leg(&pose, thigh).map(|joint| joint.translation);
                let bent = (knee - (hip + ankle) / 2.0).dot(turned * Vec3::Z);
                assert!(bent > 0.1, "{way}: {bent}");
            }
        }
    }

    #[test]
    fn from_a_stand_only_what_the_idle_moved_is_faded() {
        let turned = |angle| Transform::from_rotation(Quat::from_rotation_x(angle));
        let (first, clip) = (turned(0.1), turned(0.5));
        // Standing as the clip begins: the clip alone.
        let same = Join::Stand.start(&first, &first, &clip);
        assert!(same.rotation.angle_between(clip.rotation) < 1e-3);
        // Elsewhere in the idle: no jump on the first frame.
        let idle = turned(1.0);
        let held = Join::Stand.start(&idle, &first, &first);
        assert!(held.rotation.angle_between(idle.rotation) < 1e-3);
        assert_eq!(Join::Off.start(&idle, &first, &clip), idle);
    }

    #[test]
    fn it_gives_at_once_and_is_up_again_in_half_a_second() {
        assert_eq!(depth(0.0), 0.0);
        assert!((depth(DEEPEST) - 1.0).abs() < 1e-5);
        assert!(depth(OVER).abs() < 1e-5);
        assert_eq!((weight(0.0), weight(1.56)), (0.0, 1.0));
        assert!(weight(0.2) < 0.1, "a kerb is no jump");
    }

    fn body(app: &mut App) -> (Entity, Vec<Entity>) {
        let by = app
            .world_mut()
            .spawn((Controller::running(0.0, 0.0), AnimationPlayer::default()))
            .id();
        let mut all = Vec::new();
        for (k, (name, _)) in JOINTS.iter().enumerate() {
            let joint = (Name::new(*name), Transform::default());
            let joint = app.world_mut().spawn(joint).id();
            if k == 0 {
                app.world_mut().entity_mut(joint).insert(AnimatedBy(by));
            } else {
                app.world_mut().entity_mut(joint).insert(ChildOf(all[0]));
            }
            all.push(joint);
        }
        (by, all)
    }

    /// Off the run the foot on the ground stays on it while the hips dip and
    /// rise, and goes behind her: she never floats up on a straight leg.
    #[test]
    fn off_the_run_the_foot_on_the_ground_drives() {
        let stood = standing();
        let ground = joint(&stood, LEGS[0], 2).translation;
        for n in 0..=7 {
            let since = n as f32 / 60.0;
            let mut clip = stood;
            clip[0].translation.y -= 0.12 * (since * 26.0).sin().max(0.0);
            let mut pose = clip;
            // The clip's own feet stay where they were.
            reach(&mut clip, pose[0], LEGS[0], ground, Quat::IDENTITY, Vec3::Z);
            drive(&mut pose, [&stood, &stood, &clip], Vec3::Y, ahead(1), since);
            let foot = joint(&pose, LEGS[0], 2).translation;
            assert!(
                (foot.y - ground.y).abs() < LEAP.raised + 0.05,
                "{n}: {foot}"
            );
            assert!(n < 7 || foot.z < -0.25, "{foot}");
        }
        let mut pose = stood;
        drive(
            &mut pose,
            [&stood, &stood, &stood],
            Vec3::Y,
            ahead(1),
            DRIVE + TRAILS,
        );
        assert_eq!(pose, stood);
    }

    /// Jumping again before the arms are down: they come down first.
    #[test]
    fn a_jump_right_after_a_landing_brings_the_arms_down() {
        const ARM: usize = 7;
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_systems(Update, (find, follow).chain());
        let (by, joints) = body(&mut app);
        let frame = |app: &mut App, raised: f32| {
            for joint in &joints {
                *app.world_mut().get_mut::<Transform>(*joint).unwrap() = default();
            }
            let arm = &mut app.world_mut().get_mut::<Transform>(joints[ARM]).unwrap();
            arm.rotation = Quat::from_rotation_z(raised);
            let step = std::time::Duration::from_secs_f32(1.0 / 60.0);
            app.world_mut().resource_mut::<Time>().advance_by(step);
            app.update();
            let arm = app.world().get::<Transform>(joints[ARM]).unwrap();
            arm.rotation.to_scaled_axis().z
        };
        let join = |app: &mut App, join: Join| {
            let mut controller = app.world_mut().get_mut::<Controller>(by).unwrap();
            controller.join(join);
        };
        frame(&mut app, 1.4);
        join(&mut app, Join::Down);
        for _ in 0..4 {
            frame(&mut app, 0.1);
        }
        join(&mut app, Join::Off);
        let shown: Vec<f32> = (0..10).map(|_| frame(&mut app, 0.1)).collect();
        assert!(shown[0] > 1.0, "no jump at the join: {shown:?}");
        assert!(shown[8] < 0.11, "down within 0.15 s: {shown:?}");
    }

    /// Raised arms do not drop when the run takes over: they start where
    /// they were, never go back up, and end as the clip has them.
    #[test]
    fn a_join_starts_from_the_pose_before_and_ends_in_the_clips() {
        const ARM: usize = 7;
        let mut app = App::new();
        app.init_resource::<Time>()
            .add_systems(Update, (find, follow).chain());
        let (by, joints) = body(&mut app);
        let frame = |app: &mut App, raised: f32| {
            for joint in &joints {
                *app.world_mut().get_mut::<Transform>(*joint).unwrap() = default();
            }
            let arm = &mut app.world_mut().get_mut::<Transform>(joints[ARM]).unwrap();
            arm.rotation = Quat::from_rotation_z(raised);
            let step = std::time::Duration::from_secs_f32(1.0 / 60.0);
            app.world_mut().resource_mut::<Time>().advance_by(step);
            app.update();
            let arm = app.world().get::<Transform>(joints[ARM]).unwrap();
            arm.rotation.to_scaled_axis().z
        };
        frame(&mut app, 1.4);
        assert!((frame(&mut app, 1.4) - 1.4).abs() < 1e-3);
        let mut controller = app.world_mut().get_mut::<Controller>(by).unwrap();
        controller.join(Join::Down);
        let mut last = 1.4;
        for n in 1..=30 {
            let now = frame(&mut app, 0.1);
            assert!(now <= last + 1e-3 && last - now < 0.12, "{n}: {last} {now}");
            last = now;
        }
        assert!((last - 0.1).abs() < 1e-3);
    }
}
