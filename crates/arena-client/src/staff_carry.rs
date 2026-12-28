//! Casters' long weapons carried upright.
//!
//! The kits' gaits, casts and jumps were posed with empty hands: a staff in
//! that fist lies level standing, swings through a quarter turn on the run and
//! goes into the ground where a landing crouches. So once a frame's pose is
//! made, the hand that holds a weapon with a `carry` (`[weapons.<name>]` of
//! `assets/data/visuals/`) turns about its wrist until the weapon stands the way that
//! says, no further than a wrist goes, and then lies down as far as its foot
//! needs to stay off the ground.
//!
//! `scripts/weapons/weapon_clear.py` measures the same turn through every clip
//! against both bodies' skins. Presentation only: no combat rules.
use std::collections::HashMap;

use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    appearance::KitInstance, held_weapon::HeldWeapon, spell_vfx::registry::Registry,
    weapon_hold::Joint,
};

/// The way a weapon is carried in the right hand.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Carried {
    /// Degrees its head points up from ahead of its bearer, and out to the
    /// right of it (negative: in, which keeps the foot off the legs).
    rise: f32,
    out: f32,
    /// The furthest the hand turns for it (degrees).
    wrist: f32,
    /// How far the weapon reaches below the grip (m).
    foot: f32,
}

/// The foot of a carried weapon over the ground (m).
const CLEAR: f32 = 0.04;

/// The hands as the clips had them and as this left them.
#[derive(Resource, Default)]
pub(crate) struct Turned(HashMap<Entity, (Quat, Quat)>);

impl Carried {
    /// Each number, and the least and the most it may be.
    pub(crate) fn bounds(self) -> [(f32, f32, f32); 4] {
        [
            (self.rise, 0.0, 90.0),
            (self.out, -90.0, 90.0),
            (self.wrist, 0.0, 60.0),
            (self.foot, 0.1, 2.0),
        ]
    }

    /// The turn that takes a weapon pointing `up` towards its way, before a
    /// bearer facing `facing`.
    fn towards(self, up: Vec3, facing: Quat) -> Quat {
        let (rise, out) = (self.rise.to_radians(), self.out.to_radians());
        // A kit faces +Z, its right hand at -X.
        let way = Vec3::new(-rise.cos() * out.sin(), rise.sin(), rise.cos() * out.cos());
        let way = facing * way;
        let Some(axis) = up.cross(way).try_normalize() else {
            return Quat::IDENTITY;
        };
        Quat::from_axis_angle(axis, up.angle_between(way).min(self.wrist.to_radians()))
    }
}

/// The turn that lays down a weapon pointing `up` until its foot, `foot`
/// below a grip this `high` over the ground, clears it.
fn level(up: Vec3, high: f32, foot: f32) -> Quat {
    let most = ((high - CLEAR) / foot).clamp(-1.0, 1.0);
    if up.y <= most {
        return Quat::IDENTITY;
    }
    let flat = Vec3::new(up.x, 0.0, up.z).try_normalize();
    let axis = up.cross(flat.unwrap_or(Vec3::Z)).normalize_or_zero();
    if axis == Vec3::ZERO {
        return Quat::IDENTITY;
    }
    Quat::from_axis_angle(axis, up.y.clamp(-1.0, 1.0).asin() - most.asin())
}

/// The whole turn about `wrist` of a weapon pointing `up` from `grip`.
fn turn(carried: Carried, facing: Quat, up: Vec3, grip: Vec3, wrist: Vec3, ground: f32) -> Quat {
    let mut turn = carried.towards(up, facing);
    // The grip moves with the hand, so its height is asked again.
    for _ in 0..3 {
        let grip = wrist + turn * (grip - wrist);
        turn = level(turn * up, grip.y - ground, carried.foot) * turn;
    }
    turn
}

/// Gives a hand that no clip has posed since back as it was, before the hold
/// and the rest of the pose are made over it again.
pub(crate) fn release(mut turned: ResMut<Turned>, mut joints: Query<&mut Transform>) {
    for (hand, (came, left)) in turned.0.drain() {
        if let Ok(mut hand) = joints.get_mut(hand)
            && hand.rotation == left
        {
            hand.rotation = came;
        }
    }
}

/// Stands every drawn weapon that has a `carry` the way it says.
pub(crate) fn steady(
    practice: Res<crate::Practice>,
    weapons: Query<(Entity, &HeldWeapon, &ChildOf)>,
    kits: Query<(Entity, &KitInstance)>,
    parents: Query<&ChildOf>,
    mut turned: ResMut<Turned>,
    mut poses: ParamSet<(TransformHelper, Query<&mut Transform>)>,
) {
    for (entity, weapon, socket) in &weapons {
        let Some(carried) = Registry::embedded().carried(weapon.model()) else {
            continue;
        };
        let mut joints = weapon.closed(socket.parent()).iter();
        let Some(&(hand, _)) = joints.find(|(_, joint)| matches!(joint, Joint::Hand(_))) else {
            continue;
        };
        let kit = kits.iter().find(|(_, kit)| kit.actor == weapon.actor());
        let fighter = practice.arena.fighters().get(weapon.actor());
        let (Some((kit, _)), Some(fighter), Ok(arm)) = (kit, fighter, parents.get(hand)) else {
            continue;
        };
        let ground = practice.arena.layout();
        let ground = ground.ground(fighter.position, fighter.height) as f32 / 1000.0;
        let helper = poses.p0();
        let world = |entity| helper.compute_global_transform(entity).ok();
        let (Some(held), Some(wrist), Some(arm), Some(kit)) =
            (world(entity), world(hand), world(arm.parent()), world(kit))
        else {
            continue;
        };
        let (scale, rotation, grip) = held.to_scale_rotation_translation();
        let carried = Carried {
            foot: carried.foot * scale.y,
            ..carried
        };
        let turn = turn(
            carried,
            kit.rotation(),
            rotation * Vec3::Y,
            grip,
            wrist.translation(),
            ground,
        );
        let left = (arm.rotation().inverse() * turn * wrist.rotation()).normalize();
        if let Ok(mut joint) = poses.p1().get_mut(hand) {
            turned.0.insert(hand, (joint.rotation, left));
            joint.rotation = left;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAFF: Carried = Carried {
        rise: 62.0,
        out: -10.0,
        wrist: 45.0,
        foot: 1.13,
    };

    fn foot(turn: Quat, up: Vec3, grip: Vec3, wrist: Vec3) -> f32 {
        (wrist + turn * (grip - wrist) - turn * up * STAFF.foot).y
    }

    #[test]
    fn a_staff_stands_up_ahead_of_its_bearer_whichever_way_they_face() {
        for yaw in [0.0, 1.0, 3.0] {
            let facing = Quat::from_rotation_y(yaw);
            let up = facing * Vec3::new(0.0, 0.4, 0.9).normalize();
            let now = facing.inverse() * (STAFF.towards(up, facing) * up);
            assert!((now.y.asin().to_degrees() - 62.0).abs() < 0.1, "{now}");
            // Ahead, its head a little in to the left.
            assert!(now.z > 0.4 && now.x > 0.05, "{now}");
        }
    }

    #[test]
    fn a_wrist_turns_no_further_than_it_goes() {
        let turn = STAFF.towards(Vec3::NEG_Z, Quat::IDENTITY);
        assert!((turn.to_axis_angle().1.to_degrees() - 45.0).abs() < 0.1);
    }

    #[test]
    fn its_foot_stays_off_the_ground_in_a_crouch() {
        let wrist = Vec3::new(-0.3, 1.0, 0.3);
        for high in [1.3, 0.9, 0.6, 0.4] {
            let (wrist, grip) = (Vec3 { y: high, ..wrist }, Vec3::new(-0.3, high, 0.38));
            for up in [Vec3::Y, Vec3::Z, Vec3::new(0.3, 0.8, -0.5).normalize()] {
                let turn = turn(STAFF, Quat::IDENTITY, up, grip, wrist, 0.0);
                let foot = foot(turn, up, grip, wrist);
                assert!(foot > CLEAR - 0.03, "{high} {up}: {foot}");
            }
        }
        // On a block as high, the ground is the block's.
        let (up, grip) = (Vec3::Z, wrist + Vec3::Z * 0.08);
        let turn = turn(STAFF, Quat::IDENTITY, up, grip, wrist, 0.5);
        assert!(foot(turn, up, grip, wrist) > 0.5);
    }

    #[test]
    fn a_hand_no_clip_has_posed_since_is_given_back_and_a_posed_one_is_not() {
        let mut app = App::new();
        app.init_resource::<Turned>().add_systems(Update, release);
        let [came, left, posed] = [0.1, 0.5, 0.9].map(Quat::from_rotation_x);
        for (now, wanted) in [(left, came), (posed, posed)] {
            let hand = app.world_mut().spawn(Transform::from_rotation(now)).id();
            let mut turned = app.world_mut().resource_mut::<Turned>();
            turned.0.insert(hand, (came, left));
            app.update();
            let hand = app.world().get::<Transform>(hand).unwrap();
            assert_eq!(hand.rotation, wanted);
            assert!(app.world().resource::<Turned>().0.is_empty());
        }
    }

    /// The lowest point of a weapon's source model.
    fn lowest(name: &str) -> f32 {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let file = root.join(format!("../../assets/weapons/{name}/{name}.glb"));
        let bytes = std::fs::read(file).unwrap();
        let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let json: serde_json::Value = serde_json::from_slice(&bytes[20..20 + length]).unwrap();
        let meshes = json["meshes"].as_array().unwrap().iter();
        meshes
            .flat_map(|mesh| mesh["primitives"].as_array().unwrap())
            .map(|part| part["attributes"]["POSITION"].as_u64().unwrap() as usize)
            .map(|at| json["accessors"][at]["min"][1].as_f64().unwrap() as f32)
            .fold(0.0, f32::min)
    }

    #[test]
    fn every_carried_weapon_has_a_hold_and_its_own_foot() {
        let registry = Registry::embedded();
        for name in [
            "bloodbinder-needle",
            "necromancer-scythe",
            "plaguedoctor-vial-cane",
            "riftcaller-split-staff",
            "tidesinger-bell-staff",
            "wildkeeper-crook",
        ] {
            let model = format!("weapons/{name}.glb");
            let carried = registry.carried(&model).expect(name);
            let foot = lowest(name);
            assert!((foot + carried.foot).abs() < 0.01, "{name}: {foot}");
            for kit in ["meshy-human-male", "meshy-human-female"] {
                let side = crate::held_weapon::Hand::Right;
                assert!(crate::weapon_hold::hold(&model, kit, side).is_some());
            }
        }
        // Swung weapons go where their own moves take them.
        assert!(registry.carried("weapons/sunwarden-hammer.glb").is_none());
    }
}
