//! Casts and strikes over moving legs, measured on the kits' own files (ADR
//! 0163): the game's systems pose the skeletons without a renderer, frame by
//! frame, and the tests compare what they make of a move on the run with the
//! run alone and with the same move standing.
use std::{collections::HashMap, path::Path, sync::LazyLock, time::Duration};

use bevy::{
    animation::{
        AnimatedBy, AnimationTargetId, animated_field,
        animation_curves::{AnimatableCurve, AnimatableKeyframeCurve},
    },
    prelude::*,
    time::TimeUpdateStrategy,
};
use serde_json::Value;

use crate::{
    FighterVisual, Practice, animation_masks,
    character::{CharacterModel, QUATERNIUS_FEMALE},
    character_animation::{Clip, Controller, animate},
    held_weapon::Hand,
    leap, shoulders,
    spell_vfx::registry::ClipName,
    waist, weapon_hold,
};
use arena_sim::{
    arena::{ActiveCastState, Arena, GRAVITY, JUMP_SPEED, Position},
    classes::Class,
    spells::SpellId,
};

const FEMALE: &str = "meshy-human-female";
const MALE: &str = "meshy-human-male";
const UNDEAD: [&str; 2] = ["meshy-undead-female", "meshy-undead-male"];
const FPS: u32 = 60;
/// The move begins on this frame.
const BEGINS: usize = 45;

struct Glb {
    doc: Value,
    data: Vec<u8>,
}

impl Glb {
    fn read(path: &Path) -> Option<Self> {
        let file = std::fs::read(path).ok()?;
        let size = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
        Some(Self {
            doc: serde_json::from_slice(&file[20..20 + size]).unwrap(),
            data: file[28 + size..].to_vec(),
        })
    }

    fn floats(&self, accessor: &Value) -> Vec<f32> {
        let accessor = &self.doc["accessors"][accessor.as_u64().unwrap() as usize];
        let view = &self.doc["bufferViews"][accessor["bufferView"].as_u64().unwrap() as usize];
        let short = accessor["componentType"] == 5122;
        assert!(short || accessor["componentType"] == 5126, "floats");
        let size = if short { 2 } else { 4 };
        let at = |value: &Value| value["byteOffset"].as_u64().unwrap_or(0) as usize;
        let wide = match accessor["type"].as_str().unwrap() {
            "SCALAR" => 1,
            "VEC3" => 3,
            _ => 4,
        };
        let count = accessor["count"].as_u64().unwrap() as usize * wide;
        self.data[at(accessor) + at(view)..][..count * size]
            .chunks_exact(size)
            .map(|bytes| match bytes {
                // Rotations, packed.
                [a, b] => f32::from(i16::from_le_bytes([*a, *b])) / 32767.0,
                _ => f32::from_le_bytes(bytes.try_into().unwrap()),
            })
            .collect()
    }

    /// The clips, each bone's curves under an id of its name.
    fn clips(&self) -> Vec<AnimationClip> {
        let all = self.doc["animations"].as_array().unwrap();
        all.iter()
            .map(|animation| {
                let mut clip = AnimationClip::default();
                for channel in animation["channels"].as_array().unwrap() {
                    let node = channel["target"]["node"].as_u64().unwrap() as usize;
                    let bone = id(self.doc["nodes"][node]["name"].as_str().unwrap());
                    let sampler = channel["sampler"].as_u64().unwrap() as usize;
                    let sampler = &animation["samplers"][sampler];
                    let mut times = self.floats(&sampler["input"]);
                    let mut values = self.floats(&sampler["output"]);
                    let wide = values.len() / times.len();
                    if times.len() == 1 {
                        times.push(times[0] + 0.01);
                        values.extend_from_within(..);
                    }
                    let keys = times.into_iter().zip(values.chunks_exact(wide));
                    if wide == 4 {
                        let keys = keys.map(|(t, v)| (t, Quat::from_slice(v)));
                        clip.add_curve_to_target(
                            bone,
                            AnimatableCurve::new(
                                animated_field!(Transform::rotation),
                                AnimatableKeyframeCurve::new(keys).unwrap(),
                            ),
                        );
                    } else {
                        let keys = keys.map(|(t, v)| (t, Vec3::from_slice(v)));
                        clip.add_curve_to_target(
                            bone,
                            AnimatableCurve::new(
                                animated_field!(Transform::translation),
                                AnimatableKeyframeCurve::new(keys).unwrap(),
                            ),
                        );
                    }
                }
                clip
            })
            .collect()
    }
}

fn id(bone: &str) -> AnimationTargetId {
    AnimationTargetId::from_name(&Name::new(bone.to_owned()))
}

/// A kit's skeleton (name, parent, rest; a parent before its children) and
/// its clips in [`Clip`] order, as scripts/character_kits.py puts them.
struct Kit {
    bones: Vec<(String, Option<usize>, Transform)>,
    clips: Vec<AnimationClip>,
}

impl Kit {
    fn read(name: &str) -> Self {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let kit = Glb::read(&assets.join(format!("characters/kits/{name}/{name}.glb"))).unwrap();
        let mut clips = kit.clips();
        for library in ["casting", "weapons", "pairs", "runs", "stances"] {
            let path = assets.join(format!("animations/{library}/{name}.glb"));
            clips.extend(Glb::read(&path).iter().flat_map(Glb::clips));
        }
        let nodes = kit.doc["nodes"].as_array().unwrap();
        let place = |node: &Value| {
            let read = |key: &str| -> Option<Vec<f32>> {
                let list = node[key].as_array()?;
                Some(list.iter().map(|v| v.as_f64().unwrap() as f32).collect())
            };
            Transform {
                translation: read("translation").map_or(Vec3::ZERO, |v| Vec3::from_slice(&v)),
                rotation: read("rotation").map_or(Quat::IDENTITY, |v| Quat::from_slice(&v)),
                scale: read("scale").map_or(Vec3::ONE, |v| Vec3::from_slice(&v)),
            }
        };
        let root = nodes.iter().position(|node| node["name"] == "root");
        let mut bones = Vec::new();
        let mut open = vec![(root.unwrap(), None)];
        while let Some((at, parent)) = open.pop() {
            let node = &nodes[at];
            bones.push((node["name"].as_str().unwrap().into(), parent, place(node)));
            for child in node["children"].as_array().into_iter().flatten() {
                open.push((child.as_u64().unwrap() as usize, Some(bones.len() - 1)));
            }
        }
        Self { bones, clips }
    }

    fn of(name: &'static str) -> &'static Self {
        static KITS: LazyLock<HashMap<&str, Kit>> = LazyLock::new(|| {
            [FEMALE, MALE, UNDEAD[0], UNDEAD[1]]
                .map(|name| (name, Kit::read(name)))
                .into()
        });
        &KITS[name]
    }

    fn at(&self, bone: &str) -> usize {
        let mut names = self.bones.iter();
        names.position(|(name, ..)| name == bone).unwrap()
    }
}

/// One frame: every bone under its parent, and in the body's own space.
struct Frame {
    local: Vec<Transform>,
    body: Vec<Transform>,
    /// What the frame cost, the whole app (ms).
    ms: f64,
}

/// What a body does: where it goes each frame (m a second, to its right and
/// behind it), the clip asked of it, and for how long it charges that first.
#[derive(Clone, Copy)]
struct Moves {
    kit: &'static str,
    class: &'static str,
    way: Way,
    clip: Option<ClipName>,
    charge: usize,
    /// The frame a cast is broken off on, with no release.
    breaks: Option<usize>,
    /// The frame it jumps on.
    jumps: Option<usize>,
    frames: usize,
}

impl Moves {
    fn new(kit: &'static str, way: Way, clip: Option<ClipName>) -> Self {
        Self {
            kit,
            class: "riftcaller",
            way,
            clip,
            charge: 0,
            breaks: None,
            jumps: None,
            frames: BEGINS + 80,
        }
    }

    fn play(self) -> Vec<Frame> {
        let kit = Kit::of(self.kit);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), AnimationPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / f64::from(FPS),
            )));
        let world = app.world_mut();
        let handles: Vec<_> = {
            let mut clips = world.resource_mut::<Assets<AnimationClip>>();
            kit.clips
                .iter()
                .map(|clip| clips.add(clip.clone()))
                .collect()
        };
        let count = handles.len();
        // As `character::parts_of` and `resolve_assets` have it.
        let (graph, mut nodes) = animation_masks::graph(
            (0..Clip::ALL.len()).map(|n| handles.get(n).cloned().unwrap_or_default()),
        );
        nodes.truncate(count);
        let graph = world.resource_mut::<Assets<AnimationGraph>>().add(graph);
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        let layout = arena_map::colosseum().layout;
        let class = Class::from_id(self.class).unwrap();
        practice.arena = Arena::seated(layout.clone(), &[class; 2]).unwrap();
        let fighters = practice.arena.fighters().to_vec();
        world.insert_resource(practice);
        world.insert_resource(CharacterModel::ready(&QUATERNIUS_FEMALE));
        let visual = world.spawn((FighterVisual(0), Transform::default())).id();
        let mut player = AnimationPlayer::default();
        let mut transitions = AnimationTransitions::new();
        transitions
            .play(&mut player, nodes[0], Duration::ZERO)
            .repeat();
        let body = world
            .spawn((
                player,
                transitions,
                AnimationGraphHandle(graph),
                Controller::new_for(0, QUATERNIUS_FEMALE.timing, nodes),
            ))
            .id();
        let mut bones = Vec::new();
        for (name, parent, rest) in &kit.bones {
            let bone = (Name::new(name.clone()), *rest, id(name), AnimatedBy(body));
            let above = parent.map_or(body, |parent| bones[parent]);
            bones.push(world.spawn((bone, ChildOf(above))).id());
        }
        app.add_systems(
            Update,
            (animation_masks::group_lower_bones, animate).chain(),
        )
        .add_systems(
            PostUpdate,
            (
                (waist::find, waist::turn).chain(),
                (leap::find, leap::follow).chain(),
                (shoulders::find, shoulders::follow).chain(),
            )
                .chain()
                .after(bevy::app::AnimationSystems),
        );
        let mut frames = Vec::new();
        let (mut height, mut rise) = (0, 0);
        for n in 0..self.frames {
            let tick = n as u64 / 2 + 1;
            if self.jumps == Some(n) {
                rise = JUMP_SPEED;
            }
            if n % 2 == 0 && (rise != 0 || height > 0) {
                height = (height + rise).max(0);
                rise = if height > 0 { rise - GRAVITY } else { 0 };
            }
            let releases = BEGINS + self.charge;
            let world = app.world_mut();
            let mut all = fighters.clone();
            (all[0].height, all[0].vertical_velocity) = (height, rise);
            if let Some(clip) = self.clip
                && (BEGINS..self.breaks.unwrap_or(releases)).contains(&n)
            {
                let spell = SpellId::named(charged(clip));
                let ground = spell.targets_ground();
                all[0].active_cast = Some(ActiveCastState {
                    spell,
                    target: (!ground).then_some(1),
                    point: ground.then_some(Position { x: 0, z: 0 }),
                    remaining_ticks: ((releases - n) as u32).div_ceil(2),
                    total_ticks: (self.charge / 2) as u32,
                });
            }
            let mut practice = world.resource_mut::<Practice>();
            practice.arena = Arena::restore(layout.clone(), tick, all, None).unwrap();
            if n == releases
                && self.breaks.is_none()
                && let Some(clip) = self.clip
            {
                practice.vfx.ask(0, tick, clip);
            }
            let mut at = world.get_mut::<Transform>(visual).unwrap();
            let step = (self.way)(n) / FPS as f32;
            at.translation += Vec3::new(step.x, 0.0, step.y);
            at.translation.y = height as f32 / 1000.0;
            let start = std::time::Instant::now();
            app.update();
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            let local: Vec<Transform> = bones
                .iter()
                .map(|bone| *app.world().get::<Transform>(*bone).unwrap())
                .collect();
            let mut body: Vec<Transform> = Vec::new();
            for (local, (_, parent, _)) in local.iter().zip(&kit.bones) {
                body.push(parent.map_or(*local, |parent| body[parent] * *local));
            }
            frames.push(Frame { local, body, ms });
        }
        frames
    }
}

/// A spell whose look asks for `clip` while it is cast.
fn charged(clip: ClipName) -> &'static str {
    match clip {
        ClipName::CastThrow => "riftcaller_rift_bolt",
        ClipName::CastHeavy => "sundering_lance",
        _ => "fold_shut",
    }
}

/// The frames its cast lasts.
fn cast_frames(clip: ClipName) -> usize {
    SpellId::named(charged(clip)).definition().cast_ticks as usize * 2
}

/// Which way `bone` faces, from its rest (degrees to the left, body space).
fn yaw(kit: &Kit, frame: &Frame, bone: &str) -> f32 {
    let at = kit.at(bone);
    let mut rest = Quat::IDENTITY;
    let mut up = Some(at);
    while let Some(bone) = up {
        rest = kit.bones[bone].2.rotation * rest;
        up = kit.bones[bone].1;
    }
    let ahead = frame.body[at].rotation * rest.inverse() * Vec3::Z;
    ahead.x.atan2(ahead.z).to_degrees()
}

fn between(a: f32, b: f32) -> f32 {
    (a - b + 540.0).rem_euclid(360.0) - 180.0
}

/// Where the hand of an outstretched arm is from its shoulder.
fn reach(kit: &Kit, frame: &Frame, side: &str) -> Vec3 {
    let at = |bone: &str| frame.body[kit.at(&format!("{bone}_{side}"))].translation;
    at("hand") - at("upperarm")
}

/// How near a dagger's blade comes to a leg or the trunk (cm between them; a
/// limb as a rod of its own thickness).
fn clearance(name: &str, kit: &Kit, frame: &Frame) -> f32 {
    let at = |bone: &str| frame.body[kit.at(bone)].translation;
    let mut rods = vec![(at("pelvis"), at("spine_03"), 0.12)];
    for side in ["l", "r"] {
        let [thigh, calf, foot] = ["thigh", "calf", "foot"].map(|b| at(&format!("{b}_{side}")));
        rods.extend([(thigh, calf, 0.07), (calf, foot, 0.05)]);
    }
    let mut least = f32::MAX;
    for (side, s) in [(Hand::Right, "r"), (Hand::Left, "l")] {
        let hold = weapon_hold::hold("weapons/moonlit-voidblade.glb", name, side).unwrap();
        let joints = hold.joints(side, [(Entity::PLACEHOLDER, &*format!("hand_{s}"))]);
        let [(_, weapon_hold::Joint::Hand(turn))] = joints[..] else {
            panic!("a hand");
        };
        let hand = frame.body[kit.at(&format!("hand_{s}"))] * Transform::from_rotation(turn);
        let socket = frame.local[kit.at(&format!("socket_weapon_{s}"))];
        for along in [0.12, 0.2, 0.28, 0.35, 0.43] {
            let point = (hand * socket * hold.seat()).transform_point(Vec3::Y * along);
            for (from, to, thick) in &rods {
                let way = *to - *from;
                let share = ((point - from).dot(way) / way.length_squared()).clamp(0.0, 1.0);
                least = least.min(point.distance(from + way * share) - thick);
            }
        }
    }
    least * 100.0
}

/// The largest turn of a bone of the trunk or the arms from one frame to the
/// next (degrees), with its name and frame.
fn sharpest(kit: &Kit, frames: &[Frame], from: usize) -> (f32, String, usize) {
    let bones = [
        "spine_01",
        "spine_02",
        "spine_03",
        "neck_01",
        "Head",
        "clavicle_l",
        "upperarm_l",
        "lowerarm_l",
        "hand_l",
        "clavicle_r",
        "upperarm_r",
        "lowerarm_r",
        "hand_r",
    ];
    let mut most = (0.0, String::new(), 0);
    for (n, two) in frames.windows(2).enumerate().skip(from) {
        for bone in bones {
            let at = kit.at(bone);
            let turn = two[0].local[at]
                .rotation
                .angle_between(two[1].local[at].rotation);
            if turn.to_degrees() > most.0 {
                most = (turn.to_degrees(), bone.to_owned(), n + 1);
            }
        }
    }
    most
}

/// The speed the rules run at, and half of it going back.
const RUN: f32 = 6.0;
fn stand(_: usize) -> Vec2 {
    Vec2::ZERO
}
fn ahead(_: usize) -> Vec2 {
    Vec2::NEG_Y * RUN
}
fn back(_: usize) -> Vec2 {
    Vec2::Y * RUN / 2.0
}
fn left(_: usize) -> Vec2 {
    Vec2::NEG_X * RUN
}
fn right(_: usize) -> Vec2 {
    Vec2::X * RUN
}
fn slant(_: usize) -> Vec2 {
    Vec2::new(-1.0, -1.0).normalize() * RUN
}
fn back_right(_: usize) -> Vec2 {
    Vec2::new(1.0, 1.0).normalize() * RUN / 2.0
}
/// Off just after the move begins, and to a stop just after it does.
fn sets_off(n: usize) -> Vec2 {
    if n < BEGINS + 6 { stand(n) } else { ahead(n) }
}
fn stops(n: usize) -> Vec2 {
    if n < BEGINS + 6 { ahead(n) } else { stand(n) }
}
type Way = fn(usize) -> Vec2;
const WAYS: [(&str, Way); 6] = [
    ("ahead", ahead),
    ("back", back),
    ("left", left),
    ("right", right),
    ("slant", slant),
    ("back right", back_right),
];
const LEGS: [&str; 6] = ["thigh_l", "calf_l", "foot_l", "thigh_r", "calf_r", "foot_r"];

/// The furthest a foot, a shin or a thigh is from where it is without the
/// move (cm), and the most the chest turns from the hips (degrees).
fn strays(kit: &Kit, over: &[Frame], alone: &[Frame]) -> (f32, f32) {
    let (mut feet, mut twist) = (0.0_f32, 0.0_f32);
    for (over, alone) in over.iter().zip(alone) {
        for leg in LEGS.map(|leg| kit.at(leg)) {
            let off = over.body[leg].translation - alone.body[leg].translation;
            feet = feet.max(off.length() * 100.0);
        }
        let turn = between(yaw(kit, over, "spine_03"), yaw(kit, over, "pelvis"));
        twist = twist.max(turn.abs());
    }
    (feet, twist)
}

/// The most a level arm of `frames` points away from where `whole`, the same
/// move standing, has it (degrees).
fn misses(kit: &Kit, over: &[Frame], whole: &[Frame], frames: std::ops::Range<usize>) -> f32 {
    let mut most = 0.0_f32;
    for n in frames {
        for side in ["l", "r"] {
            let (is, was) = (reach(kit, &over[n], side), reach(kit, &whole[n], side));
            if was.normalize().y.abs() < 0.6 {
                most = most.max(is.angle_between(was).to_degrees());
            }
        }
    }
    most
}

/// The frames a move is seen whole in: come in, and not yet going out.
fn seen(charge: usize) -> std::ops::Range<usize> {
    BEGINS + charge + 9..BEGINS + charge + 14
}

/// ADR 0163: whichever way she runs, a cast or a strike leaves the feet to
/// the run and points the hand where it points standing, without wringing the
/// waist or a jerk the move does not have by itself.
#[test]
fn legs_keep_the_gait_and_hands_aim_ahead() {
    if !animation_masks::on() {
        return;
    }
    for (name, clip) in [
        (FEMALE, ClipName::Cast),
        (FEMALE, ClipName::Attack),
        (FEMALE, ClipName::CastThrow),
        (MALE, ClipName::Cast),
        (UNDEAD[0], ClipName::Attack),
        (UNDEAD[1], ClipName::Cast),
    ] {
        let kit = Kit::of(name);
        let charge = match clip {
            ClipName::CastThrow => cast_frames(clip),
            _ => 0,
        };
        let moves = |way, clip| Moves {
            charge,
            frames: BEGINS + charge + 60,
            ..Moves::new(name, way, clip)
        };
        let whole = moves(stand, Some(clip)).play();
        let still = sharpest(kit, &whole, BEGINS - 1).0;
        for (what, way) in WAYS {
            let alone = moves(way, None).play();
            let over = moves(way, Some(clip)).play();
            let what = format!("{name} {clip:?} {what}");
            let (feet, twist) = strays(kit, &over, &alone);
            assert!(feet < 6.0, "{what}: feet {feet} cm off");
            assert!(twist < 70.0, "{what}: waist turned {twist}");
            let off = misses(kit, &over, &whole, seen(charge));
            assert!(off < 3.0, "{what}: hand {off} off");
            let (sharp, bone, at) = sharpest(kit, &over, BEGINS - 1);
            let run = sharpest(kit, &alone, BEGINS - 1).0;
            assert!(
                sharp < still.max(run) + 6.0,
                "{what}: {bone} {sharp} at {at}"
            );
        }
    }
}

/// Setting off, stopping, jumping and being interrupted in the middle of one.
#[test]
fn a_move_goes_on_through_a_start_a_stop_and_a_jump() {
    if !animation_masks::on() {
        return;
    }
    for name in [FEMALE, UNDEAD[1]] {
        let kit = Kit::of(name);
        for clip in [ClipName::Cast, ClipName::Attack] {
            let whole = Moves::new(name, stand, Some(clip)).play();
            let still = sharpest(kit, &whole, BEGINS - 1).0;
            for (what, way, jumps) in [
                ("sets off", sets_off as Way, None),
                ("stops", stops, None),
                ("jumps", ahead, Some(BEGINS - 6)),
                ("jumps up", stand, Some(BEGINS - 12)),
                ("lands", left, Some(BEGINS - 42)),
            ] {
                let moves = |clip| Moves {
                    jumps,
                    ..Moves::new(name, way, clip)
                };
                let (alone, over) = (moves(None).play(), moves(Some(clip)).play());
                let what = format!("{name} {clip:?} {what}");
                let off = misses(kit, &over, &whole, BEGINS + 13..BEGINS + 18);
                // Coming down, the hips still turn out of the jump (`leap`).
                assert!(off < 10.0, "{what}: hand {off} off");
                let (sharp, bone, at) = sharpest(kit, &over, BEGINS - 1);
                let without = sharpest(kit, &alone, BEGINS - 1).0;
                assert!(
                    sharp < still.max(without) + 8.0,
                    "{what}: {bone} {sharp} at {at}"
                );
                if jumps.is_some() {
                    // Landing on a strafe the hips come round over bent legs.
                    let (feet, _) = strays(kit, &over, &alone);
                    assert!(feet < 8.0, "{what}: feet {feet} cm off");
                }
            }
        }
    }
    // A charge broken off as the caster sets off goes out softly.
    let charge = cast_frames(ClipName::CastThrow);
    let broken = Moves {
        charge,
        breaks: Some(BEGINS + 40),
        ..Moves::new(
            FEMALE,
            |n| if n < BEGINS + 34 { stand(n) } else { ahead(n) },
            Some(ClipName::CastThrow),
        )
    };
    let (sharp, bone, at) = sharpest(Kit::of(FEMALE), &broken.play(), BEGINS - 1);
    assert!(sharp < 22.0, "{bone} {sharp} at {at}");
}

/// A Nightblade's daggers stay clear of her legs and body through both.
#[test]
fn daggers_stay_clear_of_running_legs() {
    let kit = Kit::of(FEMALE);
    for (what, way) in WAYS {
        for clip in [ClipName::Cast, ClipName::Attack] {
            let moves = Moves {
                class: "nightblade",
                ..Moves::new(FEMALE, way, Some(clip))
            };
            let near = moves.play();
            let near = near[BEGINS..].iter().map(|at| clearance(FEMALE, kit, at));
            let least = near.fold(f32::MAX, f32::min);
            assert!(least > 3.0, "{what} {clip:?}: {least} cm");
        }
    }
}

/// A Nightblade's daggers through a cast and a strike over each gait.
#[test]
#[ignore = "prints the measurements; the tests below hold the bounds"]
fn daggers() {
    let kit = Kit::of(FEMALE);
    let least = |frames: &[Frame]| {
        let near = frames.iter().map(|frame| clearance(FEMALE, kit, frame));
        near.enumerate()
            .skip(BEGINS)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    };
    for (what, way) in WAYS.into_iter().chain([("stands", stand as Way)]) {
        for clip in [None, Some(ClipName::Cast), Some(ClipName::Attack)] {
            let moves = Moves {
                class: "nightblade",
                ..Moves::new(FEMALE, way, clip)
            };
            println!("{what} {clip:?}: {:?}", least(&moves.play()));
        }
    }
}

/// What a frame of one body costs, running and casting; compare with
/// `ARENA_CAST_OVER_GAIT=0`.
#[test]
#[ignore = "prints a timing"]
fn cost() {
    for clip in [None, Some(ClipName::Cast)] {
        let mut all = Vec::new();
        for _ in 0..40 {
            let frames = Moves::new(FEMALE, left, clip).play();
            all.extend(frames[BEGINS + 2..BEGINS + 20].iter().map(|frame| frame.ms));
        }
        all.sort_by(f64::total_cmp);
        println!("{clip:?}: median {:.3} ms", all[all.len() / 2]);
    }
}

/// Every kit, way and clip: a table for ADR 0163.
#[test]
#[ignore = "prints the measurements; the tests below hold the bounds"]
fn table() {
    use ClipName::{Attack, Cast, CastCrush, CastHeavy, CastThrow};
    for name in [FEMALE, MALE, UNDEAD[0]] {
        let kit = Kit::of(name);
        let mut clips = vec![(Cast, 0), (Attack, 0)];
        if name != UNDEAD[0] {
            clips.extend([CastThrow, CastHeavy, CastCrush].map(|clip| (clip, cast_frames(clip))));
        }
        for (clip, charge) in clips {
            let moves = |way, clip| Moves {
                charge,
                frames: BEGINS + charge + 80,
                ..Moves::new(name, way, clip)
            };
            let whole = moves(stand, Some(clip)).play();
            println!(
                "{name} {clip:?}: standing sharpest {:?}",
                sharpest(kit, &whole, BEGINS - 1)
            );
            for (what, way) in WAYS {
                let alone = moves(way, None).play();
                let over = moves(way, Some(clip)).play();
                let (feet, twist) = strays(kit, &over, &alone);
                let hands = misses(kit, &over, &whole, seen(charge));
                let mut chest = 0.0_f32;
                for n in seen(charge) {
                    let want = yaw(kit, &whole[n], "spine_03");
                    chest = chest.max(between(yaw(kit, &over[n], "spine_03"), want).abs());
                }
                let (sharp, bone, at) = sharpest(kit, &over, BEGINS - 1);
                let (run, ..) = sharpest(kit, &alone, BEGINS - 1);
                println!(
                    "  {what:10} legs {feet:4.1} cm  chest {chest:5.1}  hands {hands:5.1}  \
                     twist {twist:5.1}  sharpest {sharp:4.1} {bone} {at} (run {run:4.1})"
                );
            }
        }
    }
}
