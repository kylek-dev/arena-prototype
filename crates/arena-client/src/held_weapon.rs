//! The weapon in hand: held in the right-hand socket of every finished kit
//! (ADR 0053), the second of a pair in the left, or carried on the back when
//! the local player sheathes them.
//! Which model a fighter holds is the visuals registry's (ADR 0127): its
//! class's `weapon` (the Gladiator's two-handed greatsword) and, for a pair,
//! `weapon_left` (the Nightblade's second dagger); a class without
//! one goes empty-handed. The casters hold theirs and never swing them:
//! `staff_carry` stands them up in the hand.
//! Weapon GLBs are built in the hand socket's own frame, so each is
//! parented there and follows every clip: as built, or seated in a hand that
//! closes on it (`weapon_hold`, ADR 0140).
//! Presentation only: no combat rules.
use std::collections::HashMap;

use arena_sim::{arena::Combatant, classes::Class};
use bevy::prelude::*;
use serde::Deserialize;

use crate::{
    appearance::KitInstance, character_animation::Controller, network::Session,
    spell_vfx::registry::Registry, stances::Posture, weapon_hold, worn_gear::Dressed,
};

/// The Gladiator's greatsword: built by scripts/finished_kit/weapon_build.py,
/// shipped by prepare_weapon.py (the registry names it).
#[cfg(test)]
pub const PATH: &str = "weapons/gladiator-greatsword.glb";
/// The hand that holds a weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Right,
    Left,
}

impl Hand {
    const BOTH: [Self; 2] = [Self::Right, Self::Left];

    /// The kit node that holds it drawn: +Y along the grip towards the
    /// blade, +Z the cutting edge, the same in both hands.
    const fn socket(self) -> &'static str {
        match self {
            Self::Right => "socket_weapon_r",
            Self::Left => "socket_weapon_l",
        }
    }
}

/// The kit node it rests on when sheathed: the model's axes at the upper back.
pub const BACK_SOCKET: &str = "socket_back";

/// How a sheathed weapon lies, from the back socket (glTF axes: +X the
/// character's left, +Y up, +Z front).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BackPose {
    /// Degrees from vertical: hilt over its own hand's shoulder, tip towards
    /// the other hip. Past 180 it hangs the other way up: a staff's head over
    /// that shoulder, its foot by the other hip.
    pub tilt: f32,
    /// Degrees the tip leans in towards the back.
    pub lean: f32,
    /// Degrees turned about its own length, to lie along the shoulder blade.
    #[serde(default)]
    pub roll: f32,
    /// Where the grip sits; X counts out from the spine to its own side.
    pub grip: [f32; 3],
}

/// A weapon alone (the greatsword): right of the spine, above the shoulder
/// blades, clear of the back.
const BACK_SINGLE: BackPose = BackPose {
    tilt: 25.0,
    lean: 0.0,
    roll: 0.0,
    grip: [0.12, 0.20, -0.055],
};
/// A pair, right then left: crossed, each resting on the back. Fitted to the
/// daggers on both bodies' skinned backs, standing and moving: 4 mm from the
/// skin at the closest standing, 3 mm between the blades where they cross.
const BACK_PAIR: [BackPose; 2] = [
    BackPose {
        tilt: 24.8,
        lean: 6.5,
        roll: -15.0,
        grip: [0.098, 0.182, -0.0297],
    },
    BackPose {
        tilt: 23.9,
        lean: -3.1,
        roll: 1.3,
        grip: [0.139, 0.183, -0.008],
    },
];

/// The local player's sheath state, from the browser's sheath keybind. A
/// spectator has none: actor 0 is somebody else there.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sheathed(pub bool);

/// A held weapon scene, the model it shows and the two sockets of its kit
/// it moves between.
#[derive(Component)]
pub struct HeldWeapon {
    actor: usize,
    side: Hand,
    /// One of a pair: the fighter holds a weapon in each hand.
    paired: bool,
    model: String,
    hand: Entity,
    back: Option<Entity>,
    /// Where it sits in the hand socket, and the joints that hold it there.
    seat: Transform,
    joints: Vec<(Entity, weapon_hold::Joint)>,
}

impl HeldWeapon {
    pub fn actor(&self) -> usize {
        self.actor
    }

    /// The hand it is held in.
    pub fn side(&self) -> Hand {
        self.side
    }

    /// The served path of the model it shows.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// Whether it is the weapon of that `side`, held, when it hangs from
    /// `socket`.
    pub fn is_in(&self, side: Hand, socket: Entity) -> bool {
        self.side == side && socket == self.hand
    }

    /// Whether it lies on its bearer's back when it hangs from `socket`.
    pub fn is_worn(&self, socket: Entity) -> bool {
        self.back == Some(socket)
    }

    /// The joints that hold it while it hangs from `socket`.
    pub fn closed(&self, socket: Entity) -> &[(Entity, weapon_hold::Joint)] {
        if socket == self.hand {
            &self.joints
        } else {
            &[]
        }
    }

    /// One that stands free, hung from `hand`, in nobody's: the infusion
    /// lab's (ADR 0206).
    pub(crate) fn free(hand: Entity, model: String) -> Self {
        Self {
            actor: 0,
            side: Hand::Right,
            paired: false,
            model,
            hand,
            back: None,
            seat: Transform::IDENTITY,
            joints: Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn test(
        hand: Entity,
        back: Option<Entity>,
        seat: Transform,
        joints: Vec<(Entity, weapon_hold::Joint)>,
    ) -> Self {
        Self {
            actor: 0,
            side: Hand::Right,
            paired: true,
            model: String::new(),
            hand,
            back,
            seat,
            joints,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carry {
    Hand,
    Back,
}

/// Only the local player (actor 0) can sheathe: other fighters' sheath state
/// is not sent over the network, so they hold the sword drawn. An `engaged`
/// one has it in hand whatever it chose.
pub fn carry(actor: usize, sheathed: bool, engaged: bool, has_back: bool) -> Carry {
    if actor == 0 && sheathed && !engaged && has_back {
        Carry::Back
    } else {
        Carry::Hand
    }
}

/// The transform in the back socket of the weapon `model`: its flat against
/// the back, in the pose its `[weapons.<name>]` names or in everybody's.
fn back_transform(model: &str, side: Hand, paired: bool) -> Transform {
    let (pose, out) = match side {
        Hand::Right if !paired => (
            Registry::embedded().back_pose(model).unwrap_or(BACK_SINGLE),
            -1.0,
        ),
        Hand::Right => (BACK_PAIR[0], -1.0),
        Hand::Left => (BACK_PAIR[1], 1.0),
    };
    let (s, c) = pose.tilt.to_radians().sin_cos();
    let (lean_s, lean_c) = pose.lean.to_radians().sin_cos();
    // Weapon +Y: down, towards the other hip, and in towards the back.
    let tip = Vec3::new(-out * s, -c, 0.0) * lean_c + Vec3::Z * lean_s;
    // Weapon +X: its flat, out of the back; then +Z, its edge.
    let flat = Vec3::NEG_Z.reject_from_normalized(tip).normalize();
    let hung = Mat3::from_cols(flat, tip, flat.cross(tip));
    let roll = Mat3::from_rotation_y(out * pose.roll.to_radians());
    Transform::from_translation(Vec3::from(pose.grip) * Vec3::new(out, 1.0, 1.0))
        .with_rotation(Quat::from_mat3(&(hung * roll)))
}

/// Whether `actor` is engaged with an enemy (ADR 0099), by the roster the
/// client draws. A mirror fights when its owner does.
fn engaged(roster: &[Combatant], actor: usize) -> bool {
    roster.get(actor).is_some_and(|fighter| {
        let of = crate::shade::caster_of(fighter).and_then(|owner| roster.get(owner));
        of.unwrap_or(fighter).engaged.is_some()
    })
}

/// What the weapons of `actor` are wanted for (ADR 0143).
pub(crate) fn wanted_posture(roster: &[Combatant], actor: usize, sheathed: bool) -> Posture {
    let engaged = engaged(roster, actor);
    Posture::wanted(
        engaged,
        carry(actor, sheathed, engaged, true) == Carry::Back,
    )
}

pub fn read(net: Res<crate::Net>, mut sheathed: ResMut<Sheathed>) {
    let chosen = crate::platform::read_sheathed();
    sheathed.set_if_neq(own_choice(net.session.as_ref(), chosen));
}

pub(crate) fn own_choice(session: Option<&Session>, chosen: bool) -> Sheathed {
    Sheathed(chosen && !session.is_some_and(Session::is_spectator))
}

/// Sockets of `side` that still need a weapon: holding none yet.
pub fn sockets_to_fill<'a>(
    side: Hand,
    sockets: impl IntoIterator<Item = (Entity, &'a str)>,
    holding: &[Entity],
) -> Vec<Entity> {
    sockets
        .into_iter()
        .filter(|(entity, name)| *name == side.socket() && !holding.contains(entity))
        .map(|(entity, _)| entity)
        .collect()
}

/// The model a fighter of `class` holds in that hand, if any (`class`
/// `None`: the actor is not in the roster yet), by the visuals registry.
pub fn model(registry: &Registry, class: Option<Class>, side: Hand) -> Option<&str> {
    let class = class.unwrap_or(Class::DEFAULT);
    match side {
        Hand::Right => registry.weapon(class),
        Hand::Left => registry.weapon_left(class),
    }
}

/// The held weapons (entity, actor, hand, model) whose model is no longer the
/// one their fighter's class holds there (`wanted`, by actor; `None` holds
/// nothing): they go, and [`attach`] fills their sockets again with the
/// right one, if any.
pub fn to_replace<'a>(
    weapons: impl IntoIterator<Item = (Entity, usize, Hand, &'a str)>,
    wanted: impl Fn(usize, Hand) -> Option<&'a str>,
) -> Vec<Entity> {
    weapons
        .into_iter()
        .filter(|(_, actor, side, model)| Some(*model) != wanted(*actor, *side))
        .map(|(entity, ..)| entity)
        .collect()
}

/// The model the fighter of `actor` holds in that hand now, by its class in the
/// snapshot the client draws.
fn wanted(practice: &crate::Practice, actor: usize, side: Hand) -> Option<&'static str> {
    let class = practice
        .arena
        .fighters()
        .get(actor)
        .map(|fighter| fighter.class);
    model(Registry::embedded(), class, side)
}

/// What [`attach`] last saw: each body, whether it is ready and what it wants
/// to hold, and the weapons there are.
#[derive(PartialEq)]
pub(crate) struct Settled {
    bodies: Vec<(Entity, bool, [Option<&'static str>; 2])>,
    held: Vec<Entity>,
}

/// Give every ready kit instance its fighter's weapons, starting in the
/// hands; a weapon whose fighter's class now holds another model is
/// replaced.
#[allow(clippy::too_many_arguments)]
pub(crate) fn attach(
    mut commands: Commands,
    server: Res<AssetServer>,
    practice: Res<crate::Practice>,
    instances: Query<(Entity, &KitInstance)>,
    children: Query<&Children>,
    names: Query<&Name>,
    held: Query<(Entity, &HeldWeapon)>,
    mut scenes: Local<HashMap<String, Handle<WorldAsset>>>,
    mut settled: Local<Option<Settled>>,
) {
    // Looking through every body's bones for its hands is dear in a crowd, and
    // comes to nothing while the same bodies want and hold the same weapons.
    let now = Settled {
        bodies: instances
            .iter()
            .map(|(root, instance)| {
                let wants = Hand::BOTH.map(|side| wanted(&practice, instance.actor, side));
                (root, instance.ready, wants)
            })
            .collect(),
        held: held.iter().map(|(entity, _)| entity).collect(),
    };
    if settled.as_ref() == Some(&now) {
        return;
    }
    *settled = Some(now);
    let stale = to_replace(
        held.iter()
            .map(|(entity, weapon)| (entity, weapon.actor, weapon.side, weapon.model.as_str())),
        |actor, side| wanted(&practice, actor, side),
    );
    for &entity in &stale {
        commands.entity(entity).despawn();
    }
    let holding: Vec<Entity> = held
        .iter()
        .filter(|(entity, _)| !stale.contains(entity))
        .map(|(_, weapon)| weapon.hand)
        .collect();
    for (root, instance) in &instances {
        if !instance.ready {
            continue;
        }
        let sockets: Vec<(Entity, &str)> = children
            .iter_descendants(root)
            .filter_map(|entity| names.get(entity).ok().map(|name| (entity, name.as_str())))
            .collect();
        let back = sockets
            .iter()
            .find(|(_, name)| *name == BACK_SOCKET)
            .map(|(e, _)| *e);
        for side in Hand::BOTH {
            let Some(path) = wanted(&practice, instance.actor, side) else {
                continue;
            };
            let hold = weapon_hold::hold(path, &instance.path, side);
            let seat = hold.map_or(Transform::IDENTITY, weapon_hold::Hold::seat);
            for hand in sockets_to_fill(side, sockets.iter().copied(), &holding) {
                let joints =
                    hold.map_or_else(Vec::new, |hold| hold.joints(side, sockets.iter().copied()));
                let handle = scenes
                    .entry(path.to_owned())
                    .or_insert_with(|| {
                        server.load(GltfAssetLabel::Scene(0).from_asset(path.to_owned()))
                    })
                    .clone();
                commands.entity(hand).with_children(|parent| {
                    parent.spawn((
                        WorldAssetRoot(handle),
                        seat,
                        Visibility::Inherited,
                        HeldWeapon {
                            actor: instance.actor,
                            side,
                            paired: wanted(&practice, instance.actor, Hand::Left).is_some(),
                            model: path.to_owned(),
                            hand,
                            back,
                            seat,
                            joints,
                        },
                    ));
                });
            }
        }
    }
}

/// Move each weapon to its hand or the back: where the arms of a body with
/// a stance have taken it (`stances`), or at once as its fighter's
/// engagement and sheath state say.
pub(crate) fn place(
    mut commands: Commands,
    sheathed: Res<Sheathed>,
    practice: Res<crate::Practice>,
    bodies: Query<&Controller>,
    dressed: Query<(&KitInstance, &Dressed)>,
    mut weapons: Query<(Entity, &HeldWeapon, &ChildOf, &mut Transform)>,
) {
    for (entity, weapon, parent, mut transform) in &mut weapons {
        let has_back = weapon.back.is_some();
        let arms = bodies.iter().find(|body| body.actor() == weapon.actor);
        let carried = match arms.and_then(Controller::hands) {
            Some([right, left]) => {
                let hand = match weapon.side {
                    Hand::Right => right,
                    Hand::Left => left,
                };
                if hand || !has_back {
                    Carry::Hand
                } else {
                    Carry::Back
                }
            }
            None => {
                let engaged = engaged(practice.arena.fighters(), weapon.actor);
                carry(weapon.actor, sheathed.0, engaged, has_back)
            }
        };
        let (socket, wanted) = match carried {
            Carry::Back => {
                let mut rest = back_transform(&weapon.model, weapon.side, weapon.paired);
                let worn = dressed
                    .iter()
                    .find(|(kit, _)| kit.actor == weapon.actor)
                    .map_or(0.0, |(_, dressed)| dressed.behind());
                let [right, left] = arms.map_or([1.0; 2], Controller::settled);
                let settled = match weapon.side {
                    Hand::Right => right,
                    Hand::Left => left,
                };
                rest.translation.z -= worn * settled;
                (weapon.back.unwrap_or(weapon.hand), rest)
            }
            Carry::Hand => (weapon.hand, weapon.seat),
        };
        if parent.parent() != socket {
            commands.entity(entity).insert(ChildOf(socket));
        }
        if *transform != wanted {
            *transform = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SWORD: &str = "weapons/gladiator-greatsword.glb";

    #[test]
    fn the_gladiator_holds_its_greatsword_and_the_model_ships() {
        let registry = Registry::embedded();
        let gladiator = Class::from_id("gladiator").unwrap();
        assert_eq!(model(registry, Some(gladiator), Hand::Right), Some(PATH));
        // Its class names it.
        let file: crate::spell_vfx::registry::File =
            toml::from_str(crate::spell_vfx::registry::EMBEDDED).unwrap();
        assert_eq!(file.classes["gladiator"].weapon.as_deref(), Some(PATH));
        // The casters hold theirs and never swing them. Without one of its
        // own, the default class holds nothing, as does an actor not yet in
        // the roster.
        assert_eq!(file.held.default, None);
        for (caster, name) in [
            (Class::Bloodbinder, "bloodbinder-needle"),
            (Class::Necromancer, "necromancer-scythe"),
            (Class::PlagueDoctor, "plaguedoctor-vial-cane"),
            (Class::Riftcaller, "riftcaller-split-staff"),
            (Class::Tidesinger, "tidesinger-bell-staff"),
            (Class::Wildkeeper, "wildkeeper-crook"),
        ] {
            let path = format!("weapons/{name}.glb");
            let held = model(registry, Some(caster), Hand::Right);
            assert_eq!(held, Some(path.as_str()), "{caster:?}");
            assert!(registry.swing(caster).is_none(), "{caster:?}");
        }
        assert_eq!(model(registry, Some(Class::Test), Hand::Right), None);
        assert_eq!(model(registry, None, Hand::Right), None);
        // The Nightblade holds a pair: the same dagger in each hand. It is
        // the only class with a weapon in the left.
        for class in Class::ALL {
            let left = (class == Class::Nightblade).then_some("weapons/moonlit-voidblade.glb");
            assert_eq!(model(registry, Some(class), Hand::Left), left, "{class:?}");
        }
        assert_eq!(
            model(registry, Some(Class::Nightblade), Hand::Right),
            model(registry, Some(Class::Nightblade), Hand::Left)
        );
        assert!(registry.swing(Class::Nightblade).is_some());
        // The Sunwarden holds its forge hammer; its chain is not made yet.
        assert_eq!(
            model(registry, Some(Class::Sunwarden), Hand::Right),
            Some("weapons/sunwarden-hammer.glb")
        );
        assert!(registry.swing(Class::Sunwarden).is_some());
        // Every model the registry names is a source asset that
        // prepare_weapon.py ships (assets/weapons/<name>/<name>.glb).
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for class in Class::ALL {
            let Some(served) = model(registry, Some(class), Hand::Right) else {
                continue;
            };
            let name = served
                .strip_prefix("weapons/")
                .and_then(|rest| rest.strip_suffix(".glb"))
                .unwrap();
            let source = root.join(format!("weapons/{name}/{name}.glb"));
            assert!(source.is_file(), "{}", source.display());
        }
    }

    #[test]
    fn a_weapon_whose_fighters_class_holds_another_model_is_replaced() {
        let mut world = World::new();
        let [kept, swapped, unknown] = [(); 3].map(|_| world.spawn_empty().id());
        let sword = "weapons/gladiator-greatsword.glb";
        let wanted = |actor: usize, _: Hand| match actor {
            1 => Some("weapons/nightblade-dagger.glb"),
            2 => None,
            _ => Some(sword),
        };
        let emptied = world.spawn_empty().id();
        let weapons = [
            (kept, 0, Hand::Right, sword),
            (swapped, 1, Hand::Right, sword),
            (emptied, 2, Hand::Right, sword),
            (unknown, 7, Hand::Right, sword),
        ];
        assert_eq!(to_replace(weapons, wanted), vec![swapped, emptied]);
        // Once it holds the right model, it stays.
        let dagger = "weapons/nightblade-dagger.glb";
        assert!(to_replace([(swapped, 1, Hand::Right, dagger)], wanted).is_empty());
        // Each hand is judged by its own model.
        let right_only = |_: usize, side: Hand| (side == Hand::Right).then_some(dagger);
        let pair = [
            (kept, 0, Hand::Right, dagger),
            (swapped, 0, Hand::Left, dagger),
        ];
        assert_eq!(to_replace(pair, right_only), vec![swapped]);
        // The shipped registry: a Gladiator keeps its greatsword; a seat
        // now played by a class without a weapon drops it.
        let registry = Registry::embedded();
        let by_class = |actor: usize, side: Hand| {
            model(
                registry,
                Some([Class::Gladiator, Class::Test][actor % 2]),
                side,
            )
        };
        assert_eq!(
            to_replace(
                [
                    (kept, 0, Hand::Right, PATH),
                    (swapped, 1, Hand::Right, PATH)
                ],
                by_class
            ),
            vec![swapped]
        );
    }

    #[test]
    fn only_empty_sockets_of_that_hand_get_a_weapon() {
        let mut world = World::new();
        let [right, left, full] = [(); 3].map(|_| world.spawn_empty().id());
        let sockets = [
            (right, "socket_weapon_r"),
            (left, "socket_weapon_l"),
            (full, "socket_weapon_r"),
        ];
        assert_eq!(sockets_to_fill(Hand::Right, sockets, &[full]), vec![right]);
        assert_eq!(sockets_to_fill(Hand::Left, sockets, &[full]), vec![left]);
        assert!(sockets_to_fill(Hand::Left, sockets, &[left]).is_empty());
    }

    #[test]
    fn only_the_local_player_sheathes_and_only_with_a_back_socket() {
        assert_eq!(carry(0, true, false, true), Carry::Back);
        assert_eq!(carry(0, false, false, true), Carry::Hand);
        assert_eq!(carry(0, true, false, false), Carry::Hand);
        assert_eq!(carry(3, true, false, true), Carry::Hand);
    }

    #[test]
    fn an_engaged_enemy_draws_the_weapons_for_as_long_as_it_lasts() {
        let gladiator = Class::from_id("gladiator").unwrap();
        let at = arena_sim::arena::Position { x: 0, z: 0 };
        let mut roster = vec![Combatant::of_class(gladiator, at, 0); 2];
        let carried = |roster: &[Combatant]| carry(0, true, engaged(roster, 0), true);
        assert_eq!(carried(&roster), Carry::Back);
        roster[0].engaged = Some(arena_sim::arena::Engaged {
            actor: 1,
            chosen: true,
        });
        assert_eq!(carried(&roster), Carry::Hand);
        roster[0].engaged = None;
        assert_eq!(carried(&roster), Carry::Back);
        // A weapon whose fighter left the roster is nobody's fight.
        assert!(!engaged(&roster, 9));
        // Its shade fights when its owner does, and stands as it does.
        let shade = arena_sim::spells::SummonId::named("umbral_shade").unwrap();
        roster.push(Combatant::summoned(shade, 0, gladiator, (at, 0), 0));
        assert_eq!(wanted_posture(&roster, 0, true), Posture::Away);
        assert_eq!(wanted_posture(&roster, 0, false), Posture::Out);
        // Another player's choice is not known here: drawn.
        assert_eq!(wanted_posture(&roster, 1, true), Posture::Out);
        assert_eq!(wanted_posture(&roster, 2, true), Posture::Out);
        roster[0].engaged = Some(arena_sim::arena::Engaged {
            actor: 1,
            chosen: true,
        });
        for (actor, wanted) in [(0, Posture::Ready), (1, Posture::Out), (2, Posture::Ready)] {
            for sheathed in [true, false] {
                assert_eq!(wanted_posture(&roster, actor, sheathed), wanted, "{actor}");
            }
        }
    }

    #[test]
    fn sheathed_sword_hangs_from_the_right_shoulder_to_the_left_hip() {
        let t = back_transform(SWORD, Hand::Right, false);
        let tip = t.transform_point(Vec3::Y); // a point towards the tip
        assert!(tip.y < t.translation.y && tip.x > t.translation.x, "{tip}");
        assert!(t.translation.x < 0.0 && t.translation.z < 0.0); // right of the spine, behind the back
        let m = Mat3::from_quat(t.rotation);
        assert!((m.determinant() - 1.0).abs() < 1e-5);
        assert!((m.x_axis - Vec3::NEG_Z).length() < 1e-5); // the flat faces away from the back
    }

    #[test]
    fn a_sheathed_hammer_lies_with_its_head_at_the_lower_back() {
        let t = back_transform("weapons/sunwarden-hammer.glb", Hand::Right, false);
        let sword = back_transform(SWORD, Hand::Right, false);
        let [pommel, head] = [-0.48, 0.4].map(|along| t.transform_point(Vec3::Y * along));
        // Its haft over the right shoulder, its head near the middle of the
        // back and above the legs, where it can lie close (ADR 0218).
        assert!(pommel.y > 0.4 && pommel.x < -0.25, "{pommel}");
        assert!((-0.3..-0.15).contains(&head.y), "{head}");
        assert!((0.0..0.1).contains(&head.x) && head.z > -0.25, "{head}");
        // Its thick head keeps further off the back than a sword's flat.
        assert!(head.z < pommel.z && t.translation.z < sword.translation.z);
        assert!((Mat3::from_quat(t.rotation).determinant() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn a_staff_is_worn_head_up_over_the_right_shoulder() {
        for name in [
            "necromancer-scythe",
            "plaguedoctor-vial-cane",
            "riftcaller-split-staff",
            "tidesinger-bell-staff",
            "wildkeeper-crook",
        ] {
            let t = back_transform(&format!("weapons/{name}.glb"), Hand::Right, false);
            let up = t.rotation * Vec3::Y;
            assert!(up.y > 0.7 && up.x < 0.0, "{name}: {up}");
            assert!(t.translation.z < 0.0, "{name}: behind the back");
        }
        // The needle hangs as a sword does, its point down.
        let needle = back_transform("weapons/bloodbinder-needle.glb", Hand::Right, false);
        let up = needle.rotation * Vec3::Y;
        assert!(up.y < -0.7 && up.x > 0.0, "{up}");
    }

    #[test]
    fn a_sheathed_pair_crosses_against_the_back() {
        let [right, left] =
            Hand::BOTH.map(|side| back_transform("weapons/moonlit-voidblade.glb", side, true));
        for (pose, out) in [(right, -1.0), (left, 1.0)] {
            let along = pose.rotation * Vec3::Y;
            assert!(pose.translation.x * out > 0.0, "over its own shoulder");
            assert!(
                along.x * out < 0.0 && along.y < 0.0,
                "towards the other hip"
            );
            assert!((Mat3::from_quat(pose.rotation).determinant() - 1.0).abs() < 1e-5);
            // Closer than a weapon alone, whose thicker guard needs the room.
            assert!(pose.translation.z > back_transform(SWORD, Hand::Right, false).translation.z);
        }
        // The fitted poses, as measured on the bodies: where each tip ends
        // and which way its flat faces.
        for (pose, tip, flat) in [
            (right, [0.0825, -0.2085, 0.0193], [0.2808, 0.0093, -0.9597]),
            (left, [-0.0362, -0.2123, -0.0314], [0.0426, 0.0402, -0.9983]),
        ] {
            let end = pose.transform_point(Vec3::Y * 0.433);
            assert!((end - Vec3::from(tip)).length() < 2e-3, "{end}");
            let faces = pose.rotation * Vec3::X;
            assert!((faces - Vec3::from(flat)).length() < 2e-3, "{faces}");
        }
    }
}
