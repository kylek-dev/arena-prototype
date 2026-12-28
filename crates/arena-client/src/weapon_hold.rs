//! Hands closed on the weapon they hold (ADR 0140).
//!
//! The clips carry one loose fist for every weapon, beside whatever the hand
//! socket holds. A weapon with a hold of its own (`assets/data/
//! weapon_holds.toml`, solved on each kit's own skin by
//! scripts/finished_kit/weapon_hold.py) sits at the base of the fingers
//! instead, and while it is drawn the fingers' rotations are written over
//! whatever the clips say, so every gait, cast and swing grips it. The hand
//! itself turns a little from where the clip has it, which keeps the blades
//! off the legs: the kits' clips were posed with empty hands. The clips of
//! the stances (ADR 0143) were posed with the weapons, and keep their own
//! hands: as one of them fades in, the hold lets go.
//! Presentation only: no combat rules.
use std::collections::{BTreeMap, HashMap};

use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    character_animation::Controller,
    held_weapon::{Hand, HeldWeapon},
    live::Data,
};

/// How one hand of one kit holds one weapon.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    /// Where the grip sits in the hand socket.
    translation: Vec3,
    rotation: Quat,
    /// The hand's turn from where a clip has it, in its own frame.
    hand: Quat,
    /// Each finger joint's rotation under its parent.
    fingers: BTreeMap<String, Quat>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hands {
    r: Hold,
    l: Hold,
}

/// By weapon, then by kit.
pub(crate) static HOLDS: Data<Holds> = Data::new(
    "assets/data/weapon_holds.toml",
    include_str!("../../../assets/data/weapon_holds.toml"),
    |text| toml::from_str(text).map_err(|error| error.to_string()),
);
type Holds = HashMap<String, HashMap<String, Hands>>;

/// A path's name without its folders and extension.
fn stem(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.split('.').next().unwrap_or(file)
}

/// The kit whose holds a kit takes: the undead kits are the human ones
/// repainted and drawn in at the limbs (scripts/undead), with the human's hands.
fn made_from(kit: &str) -> &str {
    match kit {
        "meshy-undead-male" => "meshy-human-male",
        "meshy-undead-female" => "meshy-human-female",
        other => other,
    }
}

/// How `side` of the kit at `kit` holds the weapon at `model`; `None`: as the
/// clips and the socket have it.
pub fn hold(model: &str, kit: &str, side: Hand) -> Option<&'static Hold> {
    let hands = HOLDS.get().get(stem(model))?.get(made_from(stem(kit)))?;
    Some(match side {
        Hand::Right => &hands.r,
        Hand::Left => &hands.l,
    })
}

impl Hold {
    /// The weapon's transform in the hand socket.
    pub fn seat(&self) -> Transform {
        Transform::from_translation(self.translation).with_rotation(self.rotation.normalize())
    }

    /// The joints it moves among a kit's named nodes.
    pub fn joints<'a>(
        &self,
        side: Hand,
        nodes: impl IntoIterator<Item = (Entity, &'a str)>,
    ) -> Vec<(Entity, Joint)> {
        let hand = match side {
            Hand::Right => "hand_r",
            Hand::Left => "hand_l",
        };
        nodes
            .into_iter()
            .filter_map(|(entity, name)| {
                let joint = if name == hand {
                    Joint::Hand(self.hand.normalize())
                } else {
                    Joint::Finger(self.fingers.get(name)?.normalize())
                };
                Some((entity, joint))
            })
            .collect()
    }
}

/// What a hold does to one joint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Joint {
    /// Turned by this from the clip's pose.
    Hand(Quat),
    /// Set to this.
    Finger(Quat),
}

/// Closes the hand of every drawn weapon, over this frame's clips. `turned`
/// has the hands as this left them: one that no clip has posed since is not
/// turned again.
pub(crate) fn close(
    weapons: Query<(&HeldWeapon, &ChildOf)>,
    bodies: Query<(&Controller, &AnimationPlayer)>,
    mut joints: Query<&mut Transform>,
    mut turned: Local<HashMap<Entity, Quat>>,
) {
    let before = std::mem::take(&mut *turned);
    for (weapon, parent) in &weapons {
        let body = bodies
            .iter()
            .find(|(body, _)| body.actor() == weapon.actor());
        let share = 1.0 - body.map_or(0.0, |(body, player)| body.grips(player));
        for &(entity, joint) in weapon.closed(parent.parent()) {
            let Ok(mut transform) = joints.get_mut(entity) else {
                continue;
            };
            let rotation = match joint {
                Joint::Finger(rotation) if share >= 1.0 => rotation,
                Joint::Finger(rotation) => transform.rotation.slerp(rotation, share),
                Joint::Hand(_) if before.get(&entity) == Some(&transform.rotation) => {
                    transform.rotation
                }
                Joint::Hand(turn) if share >= 1.0 => (transform.rotation * turn).normalize(),
                Joint::Hand(turn) => {
                    (transform.rotation * Quat::IDENTITY.slerp(turn, share)).normalize()
                }
            };
            if let Joint::Hand(_) = joint {
                turned.insert(entity, rotation);
            }
            if transform.rotation != rotation {
                transform.rotation = rotation;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character_animation::Clip;

    const DAGGER: &str = "weapons/moonlit-voidblade.glb";
    const KITS: [&str; 2] = ["meshy-human-male", "meshy-human-female"];

    #[test]
    fn every_kit_holds_the_daggers_with_every_finger_of_both_hands() {
        for kit in KITS {
            for (side, s) in [(Hand::Right, 'r'), (Hand::Left, 'l')] {
                let hold = hold(DAGGER, &format!("characters/kits/{kit}.glb"), side).unwrap();
                let wanted: Vec<String> = ["index", "middle", "pinky", "ring", "thumb"]
                    .iter()
                    .flat_map(|f| {
                        ["01", "02", "03", "04_leaf"].map(|joint| format!("{f}_{joint}_{s}"))
                    })
                    .collect();
                assert_eq!(hold.fingers.keys().cloned().collect::<Vec<_>>(), wanted);
                // The hand turns about its own length, a little.
                let degrees = hold.hand.to_axis_angle().1.to_degrees();
                assert!((5.0..=25.0).contains(&degrees), "{kit} {s}: {degrees}");
                for (joint, rotation) in &hold.fingers {
                    assert!((rotation.length() - 1.0).abs() < 1e-3, "{kit} {joint}");
                }
                // Towards the knuckles from the palm's middle, the blade
                // still up the thumb's side.
                let seat = hold.seat();
                assert!(seat.translation.z > 0.02, "{kit} {s}");
                assert!((seat.rotation * Vec3::Y).y > 0.95, "{kit} {s}");
            }
        }
    }

    #[test]
    fn a_mirrored_hand_mirrors_the_seat() {
        for kit in KITS {
            let [right, left] =
                [Hand::Right, Hand::Left].map(|side| hold(DAGGER, kit, side).unwrap().seat());
            let mirrored = right.translation * Vec3::new(-1.0, 1.0, 1.0);
            assert!((mirrored - left.translation).length() < 1e-4, "{kit}");
        }
    }

    #[test]
    fn an_undead_kit_holds_as_the_human_it_was_made_from() {
        for (undead, human) in [
            ("characters/kits/meshy-undead-male.glb", KITS[0]),
            ("characters/kits/meshy-undead-female.glb", KITS[1]),
        ] {
            let seat = |kit| hold(DAGGER, kit, Hand::Right).unwrap().seat();
            assert_eq!(seat(undead), seat(human));
        }
    }

    #[test]
    fn a_weapon_or_a_kit_without_a_hold_keeps_the_clips_hand() {
        assert!(hold("weapons/gladiator-greatsword.glb", KITS[0], Hand::Right).is_none());
        assert!(hold(DAGGER, "characters/kits/human-male.glb", Hand::Right).is_none());
    }

    #[test]
    fn the_fingers_close_while_the_weapon_is_in_the_hand_and_only_then() {
        let mut app = App::new();
        app.add_systems(Update, close);
        let open = Transform::from_rotation(Quat::from_rotation_x(0.2));
        let world = app.world_mut();
        let [finger, other, hand, socket, back] = [(); 5].map(|_| world.spawn(open).id());
        let hold = hold(DAGGER, KITS[1], Hand::Right).unwrap();
        let nodes = [
            (finger, "index_02_r"),
            (other, "lowerarm_r"),
            (hand, "hand_r"),
        ];
        // The other hand's weapon has nothing to do with these.
        let left = super::hold(DAGGER, KITS[1], Hand::Left).unwrap();
        assert!(left.joints(Hand::Left, nodes).is_empty());
        let joints = hold.joints(Hand::Right, nodes);
        assert_eq!(joints.len(), 2);
        let weapon = world
            .spawn((
                HeldWeapon::test(socket, Some(back), hold.seat(), joints),
                ChildOf(socket),
            ))
            .id();
        app.update();
        let rotation = |app: &App, e| app.world().get::<Transform>(e).unwrap().rotation;
        let turned = (open.rotation * hold.hand.normalize()).normalize();
        assert_eq!(
            rotation(&app, finger),
            hold.fingers["index_02_r"].normalize()
        );
        assert_eq!(rotation(&app, other), open.rotation);
        assert_eq!(rotation(&app, hand), turned);
        // A frame without a clip on the hand does not turn it further; a
        // clip that poses it again is turned from its own pose.
        app.update();
        assert_eq!(rotation(&app, hand), turned);
        app.world_mut().entity_mut(hand).insert(open);
        app.update();
        assert_eq!(rotation(&app, hand), turned);
        // On the back, the clip has its fingers again.
        app.world_mut().entity_mut(weapon).insert(ChildOf(back));
        app.world_mut().entity_mut(finger).insert(open);
        app.world_mut().entity_mut(hand).insert(open);
        app.update();
        assert_eq!(rotation(&app, finger), open.rotation);
        assert_eq!(rotation(&app, hand), open.rotation);
        // In the hand again in a stance, whose own hands grip it; half way
        // there it half lets go.
        let nodes: Vec<_> = (0..Clip::ALL.len()).map(AnimationNodeIndex::new).collect();
        let mut player = AnimationPlayer::default();
        player.play(nodes[Clip::DaggerOut as usize]);
        let timing = crate::character::QUATERNIUS_FEMALE.timing;
        let idle = nodes[Clip::Idle as usize];
        let body = Controller::new_for(0, timing, nodes);
        let body = app.world_mut().spawn((body, player)).id();
        app.world_mut().entity_mut(weapon).insert(ChildOf(socket));
        app.update();
        assert_eq!(rotation(&app, finger), open.rotation);
        assert!(rotation(&app, hand).angle_between(open.rotation) < 1e-3);
        let next = Transform::from_rotation(Quat::from_rotation_x(0.21));
        app.world_mut().entity_mut(hand).insert(next);
        let mut player = app.world_mut().get_mut::<AnimationPlayer>(body).unwrap();
        player.play(idle);
        app.update();
        let half = rotation(&app, hand).angle_between(next.rotation);
        let whole = turned.angle_between(open.rotation);
        assert!((half * 2.0 - whole).abs() < 1e-3, "{half} {whole}");
    }
}
