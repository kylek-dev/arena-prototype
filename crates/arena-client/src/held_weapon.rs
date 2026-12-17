//! The weapon in hand: held in the right-hand socket of every finished kit
//! (ADR 0053), or carried on the back when the local player sheathes it.
//! Which model a fighter holds is the visuals registry's (ADR 0127): its
//! class's `weapon` (the Gladiator's two-handed greatsword); a class without
//! one goes empty-handed (the user's decision 2026-12-13; until then every
//! kit held the greatsword, ADR 0053).
//! Weapon GLBs are built in the hand socket's own frame, so each is
//! parented there with an identity transform and follows every clip.
//! Presentation only: no combat rules.
use std::collections::HashMap;

use arena_sim::classes::Class;
use bevy::prelude::*;

use crate::{appearance::KitInstance, spell_vfx::registry::Registry};

/// The Gladiator's greatsword: built by scripts/finished_kit/weapon_build.py,
/// shipped by prepare_weapon.py (the registry names it; its texture is
/// preloaded by `textures`).
pub const PATH: &str = "weapons/gladiator-greatsword.glb";
/// The kit node that holds it drawn: +Y along the grip towards the blade.
pub const SOCKET: &str = "socket_weapon_r";
/// The kit node it rests on when sheathed: the model's axes at the upper back.
pub const BACK_SOCKET: &str = "socket_back";
/// Sheathed tilt from vertical: hilt over the right shoulder, tip towards the left hip.
const BACK_TILT_DEGREES: f32 = 25.0;
/// Where the grip sits from the back socket (glTF axes: +X the character's left,
/// +Y up, +Z front): right of the spine, above the shoulder blades, clear of the back.
const BACK_GRIP: Vec3 = Vec3::new(-0.12, 0.20, -0.055);

/// The local player's sheath state, from the browser's sheath keybind.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sheathed(pub bool);

/// A held weapon scene, the model it shows and the two sockets of its kit
/// it moves between.
#[derive(Component)]
pub struct HeldWeapon {
    actor: usize,
    model: String,
    hand: Entity,
    back: Option<Entity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carry {
    Hand,
    Back,
}

/// Only the local player (actor 0) can sheathe: other fighters' sheath state
/// is not sent over the network, so they hold the sword drawn.
pub fn carry(actor: usize, sheathed: bool, has_back: bool) -> Carry {
    if actor == 0 && sheathed && has_back {
        Carry::Back
    } else {
        Carry::Hand
    }
}

/// The sword's transform in the back socket: its flat against the back.
pub fn back_transform() -> Transform {
    let (s, c) = BACK_TILT_DEGREES.to_radians().sin_cos();
    let tip = Vec3::new(s, -c, 0.0); // sword +Y: down and towards the character's left
    let flat = Vec3::NEG_Z; // sword +X: out of the back
    let edge = flat.cross(tip); // sword +Z
    Transform::from_translation(BACK_GRIP)
        .with_rotation(Quat::from_mat3(&Mat3::from_cols(flat, tip, edge)))
}

pub fn read(mut sheathed: ResMut<Sheathed>) {
    sheathed.set_if_neq(Sheathed(crate::platform::read_sheathed()));
}

/// Sockets that still need a weapon: named `SOCKET` and holding none yet.
pub fn sockets_to_fill<'a>(
    sockets: impl IntoIterator<Item = (Entity, &'a str)>,
    holding: &[Entity],
) -> Vec<Entity> {
    sockets
        .into_iter()
        .filter(|(entity, name)| *name == SOCKET && !holding.contains(entity))
        .map(|(entity, _)| entity)
        .collect()
}

/// The model a fighter of `class` holds, if any (`class` `None`: the actor
/// is not in the roster yet), by the visuals registry.
pub fn model(registry: &Registry, class: Option<Class>) -> Option<&str> {
    match class {
        Some(class) => registry.weapon(class),
        None => registry.weapon(Class::DEFAULT),
    }
}

/// The held weapons (entity, actor, model) whose model is no longer the
/// one their fighter's class holds (`wanted`, by actor; `None` holds
/// nothing): they go, and [`attach`] fills their sockets again with the
/// right one, if any.
pub fn to_replace<'a>(
    weapons: impl IntoIterator<Item = (Entity, usize, &'a str)>,
    wanted: impl Fn(usize) -> Option<&'a str>,
) -> Vec<Entity> {
    weapons
        .into_iter()
        .filter(|(_, actor, model)| Some(*model) != wanted(*actor))
        .map(|(entity, _, _)| entity)
        .collect()
}

/// The model the fighter of `actor` holds now, by its class in the
/// snapshot the client draws.
fn wanted(practice: &crate::Practice, actor: usize) -> Option<&'static str> {
    let class = practice
        .arena
        .fighters()
        .get(actor)
        .map(|fighter| fighter.class);
    model(Registry::embedded(), class)
}

/// Give every ready kit instance its fighter's weapon, starting in the
/// hand; a weapon whose fighter's class now holds another model is
/// replaced.
#[allow(clippy::too_many_arguments)]
pub fn attach(
    mut commands: Commands,
    server: Res<AssetServer>,
    practice: Res<crate::Practice>,
    instances: Query<(Entity, &KitInstance)>,
    children: Query<&Children>,
    names: Query<&Name>,
    held: Query<(Entity, &HeldWeapon)>,
    mut scenes: Local<HashMap<String, Handle<WorldAsset>>>,
) {
    let stale = to_replace(
        held.iter()
            .map(|(entity, weapon)| (entity, weapon.actor, weapon.model.as_str())),
        |actor| wanted(&practice, actor),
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
        let Some(path) = wanted(&practice, instance.actor) else {
            continue;
        };
        for hand in sockets_to_fill(sockets.iter().copied(), &holding) {
            let handle = scenes
                .entry(path.to_owned())
                .or_insert_with(|| {
                    server.load(GltfAssetLabel::Scene(0).from_asset(path.to_owned()))
                })
                .clone();
            commands.entity(hand).with_children(|parent| {
                parent.spawn((
                    WorldAssetRoot(handle),
                    Transform::IDENTITY,
                    Visibility::Inherited,
                    HeldWeapon {
                        actor: instance.actor,
                        model: path.to_owned(),
                        hand,
                        back,
                    },
                ));
            });
        }
    }
}

/// Move each sword to the hand or the back as its fighter's sheath state says.
pub fn place(
    mut commands: Commands,
    sheathed: Res<Sheathed>,
    mut weapons: Query<(Entity, &HeldWeapon, &ChildOf, &mut Transform)>,
) {
    for (entity, weapon, parent, mut transform) in &mut weapons {
        let (socket, wanted) = match carry(weapon.actor, sheathed.0, weapon.back.is_some()) {
            Carry::Back => (weapon.back.unwrap_or(weapon.hand), back_transform()),
            Carry::Hand => (weapon.hand, Transform::IDENTITY),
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

    #[test]
    fn the_gladiator_holds_its_greatsword_and_the_model_ships() {
        let registry = Registry::embedded();
        let gladiator = Class::from_id("gladiator").unwrap();
        assert_eq!(model(registry, Some(gladiator)), Some(PATH));
        // Its class names it.
        let file: crate::spell_vfx::registry::File =
            toml::from_str(crate::spell_vfx::registry::EMBEDDED).unwrap();
        assert_eq!(file.classes["gladiator"].weapon.as_deref(), Some(PATH));
        // A class without a weapon of its own holds nothing (the user's
        // decision 2026-12-13): the casters, the default class, and an
        // actor not yet in the roster.
        assert_eq!(file.held.default, None);
        for caster in [
            Class::Bloodbinder,
            Class::PlagueDoctor,
            Class::Riftcaller,
            Class::Tidesinger,
            Class::Wildkeeper,
            Class::Test,
        ] {
            assert_eq!(model(registry, Some(caster)), None, "{caster:?}");
        }
        assert_eq!(model(registry, None), None);
        // The Nightblade's paired blades are not made yet
        // (docs/ART-PRODUCTION.md): it goes empty-handed, never with the
        // greatsword, though its swings have a look of their own.
        assert_eq!(file.classes["nightblade"].weapon, None);
        assert_eq!(model(registry, Some(Class::Nightblade)), None);
        assert!(registry.swing(Class::Nightblade).is_some());
        // So is the Sunwarden's forge hammer (and its chain): empty-handed
        // until they are made, its swings drawing their hot-iron arcs.
        assert_eq!(file.classes["sunwarden"].weapon, None);
        assert_eq!(model(registry, Some(Class::Sunwarden)), None);
        assert!(registry.swing(Class::Sunwarden).is_some());
        // The Necromancer is a caster with no weapon of its own: it holds
        // nothing and never swings (its Ghouls claw in their own look).
        assert!(!file.classes.contains_key("necromancer"));
        assert_eq!(model(registry, Some(Class::Necromancer)), None);
        assert!(registry.swing(Class::Necromancer).is_none());
        // The Riftcaller too: a caster with no weapon of its own.
        assert!(!file.classes.contains_key("riftcaller"));
        assert_eq!(model(registry, Some(Class::Riftcaller)), None);
        assert!(registry.swing(Class::Riftcaller).is_none());
        // So is the PlagueDoctor: no flask, censer or bell model exists yet.
        assert!(!file.classes.contains_key("plaguedoctor"));
        assert_eq!(model(registry, Some(Class::PlagueDoctor)), None);
        assert!(registry.swing(Class::PlagueDoctor).is_none());
        // And the Bloodbinder: its kit names no held item.
        assert!(!file.classes.contains_key("bloodbinder"));
        assert_eq!(model(registry, Some(Class::Bloodbinder)), None);
        assert!(registry.swing(Class::Bloodbinder).is_none());
        // And the Tidesinger: its kit names no held item.
        assert!(!file.classes.contains_key("tidesinger"));
        assert_eq!(model(registry, Some(Class::Tidesinger)), None);
        assert!(registry.swing(Class::Tidesinger).is_none());
        // And the Wildkeeper: its kit names no held item.
        assert!(!file.classes.contains_key("wildkeeper"));
        assert_eq!(model(registry, Some(Class::Wildkeeper)), None);
        assert!(registry.swing(Class::Wildkeeper).is_none());
        // Every model the registry names is a source asset that
        // prepare_weapon.py ships (assets/weapons/<name>/<name>.glb).
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for class in Class::ALL {
            let Some(served) = model(registry, Some(class)) else {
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
        let wanted = |actor: usize| match actor {
            1 => Some("weapons/nightblade-dagger.glb"),
            2 => None,
            _ => Some(sword),
        };
        let emptied = world.spawn_empty().id();
        let weapons = [
            (kept, 0, sword),
            (swapped, 1, sword),
            (emptied, 2, sword),
            (unknown, 7, sword),
        ];
        assert_eq!(to_replace(weapons, wanted), vec![swapped, emptied]);
        // Once it holds the right model, it stays.
        assert!(to_replace([(swapped, 1, "weapons/nightblade-dagger.glb")], wanted).is_empty());
        // The shipped registry: a Gladiator keeps its greatsword; a seat
        // now played by a PlagueDoctor drops it.
        let registry = Registry::embedded();
        let by_class = |actor: usize| {
            model(
                registry,
                Some([Class::Gladiator, Class::PlagueDoctor][actor % 2]),
            )
        };
        assert_eq!(
            to_replace([(kept, 0, PATH), (swapped, 1, PATH)], by_class),
            vec![swapped]
        );
    }

    #[test]
    fn only_empty_right_hand_sockets_get_a_sword() {
        let mut world = World::new();
        let [right, left, full] = [(); 3].map(|_| world.spawn_empty().id());
        let sockets = [(right, SOCKET), (left, "socket_weapon_l"), (full, SOCKET)];
        assert_eq!(sockets_to_fill(sockets, &[full]), vec![right]);
        assert!(sockets_to_fill([(left, "socket_weapon_l")], &[]).is_empty());
    }

    #[test]
    fn only_the_local_player_sheathes_and_only_with_a_back_socket() {
        assert_eq!(carry(0, true, true), Carry::Back);
        assert_eq!(carry(0, false, true), Carry::Hand);
        assert_eq!(carry(0, true, false), Carry::Hand);
        assert_eq!(carry(3, true, true), Carry::Hand);
    }

    #[test]
    fn sheathed_sword_hangs_from_the_right_shoulder_to_the_left_hip() {
        let t = back_transform();
        let tip = t.transform_point(Vec3::Y); // a point towards the tip
        assert!(tip.y < t.translation.y && tip.x > t.translation.x, "{tip}");
        assert!(t.translation.x < 0.0 && t.translation.z < 0.0); // right of the spine, behind the back
        let m = Mat3::from_quat(t.rotation);
        assert!((m.determinant() - 1.0).abs() < 1e-5);
        assert!((m.x_axis - Vec3::NEG_Z).length() < 1e-5); // the flat faces away from the back
    }
}
