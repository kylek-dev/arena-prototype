//! Where each shown character's palms are this frame, for the effects a
//! look puts at its caster's real hand (`at = "palm"`, ADR 0134's
//! amendment).
//!
//! A kit's `hand_l` and `hand_r` are its wrists; `middle_01_l` and
//! `middle_01_r` its middle knuckles. The palm is half way between the two,
//! or the wrist alone on a body without knuckles. The procedural stand-in
//! names both hands "Hand" and has no palm here: its effects stay at the
//! body's hand point, as do a summon's. Presentation only.
use bevy::prelude::*;

use crate::FighterVisual;

/// A joint of a palm: which hand, and whether it is the knuckles (else
/// the wrist); the character it belongs to once that is known.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PalmJoint {
    right: bool,
    knuckles: bool,
    actor: Option<usize>,
}

impl PalmJoint {
    fn named(name: &str) -> Option<Self> {
        let (right, knuckles) = match name {
            "hand_l" => (false, false),
            "hand_r" => (true, false),
            "middle_01_l" => (false, true),
            "middle_01_r" => (true, true),
            _ => return None,
        };
        Some(Self {
            right,
            knuckles,
            actor: None,
        })
    }
}

/// Each actor's left and right palm this frame (world), when its shown
/// model has hand bones.
#[derive(Resource, Default, Debug)]
pub(crate) struct Palms(pub(crate) Vec<Option<[Vec3; 2]>>);

/// Marks the hand joints of every model as they appear, a kit swapped in
/// later too.
pub(crate) fn find(mut commands: Commands, added: Query<(Entity, &Name), Added<Name>>) {
    for (entity, name) in &added {
        if let Some(joint) = PalmJoint::named(name.as_str()) {
            commands.entity(entity).insert(joint);
        }
    }
}

/// Where the palms of every shown character are this frame: after the
/// transforms are propagated, before the effects are built.
pub(crate) fn track(
    mut palms: ResMut<Palms>,
    mut joints: Query<(
        Entity,
        &mut PalmJoint,
        &GlobalTransform,
        Option<&InheritedVisibility>,
    )>,
    parents: Query<&ChildOf>,
    visuals: Query<&FighterVisual>,
) {
    // Wrists and knuckles, by actor and hand.
    let mut found: Vec<[[Option<Vec3>; 2]; 2]> = Vec::new();
    for (entity, mut joint, transform, shown) in &mut joints {
        if joint.actor.is_none() {
            joint.actor = parents
                .iter_ancestors(entity)
                .find_map(|ancestor| visuals.get(ancestor).ok())
                .map(|visual| visual.0);
        }
        // A kit still loading, or the one it replaced, is hidden.
        let (Some(actor), true) = (joint.actor, shown.is_none_or(|shown| shown.get())) else {
            continue;
        };
        if found.len() <= actor {
            found.resize(actor + 1, [[None; 2]; 2]);
        }
        found[actor][usize::from(joint.right)][usize::from(joint.knuckles)] =
            Some(transform.translation());
    }
    palms.0.clear();
    palms.0.extend(found.into_iter().map(|hands| {
        let [left, right] = hands.map(|[wrist, knuckles]| {
            wrist.map(|wrist| knuckles.map_or(wrist, |knuckles| wrist.midpoint(knuckles)))
        });
        Some([left?, right?])
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_palm_is_between_wrist_and_knuckles_of_each_shown_character() {
        let mut app = App::new();
        app.init_resource::<Palms>();
        app.add_systems(Update, (find, track).chain());
        let world = app.world_mut();
        let joint = |world: &mut World, name: &str, at: Vec3, parent: Entity| {
            world
                .spawn((
                    Name::new(name.to_owned()),
                    GlobalTransform::from_translation(at),
                    ChildOf(parent),
                ))
                .id()
        };
        // Actor 1: a kit with wrists and knuckles.
        let unit = world.spawn(FighterVisual(1)).id();
        let armature = world.spawn(ChildOf(unit)).id();
        joint(world, "hand_l", Vec3::new(-0.4, 1.2, 0.0), armature);
        joint(world, "middle_01_l", Vec3::new(-0.4, 1.2, -0.2), armature);
        joint(world, "hand_r", Vec3::new(0.4, 1.0, 0.0), armature);
        // Actor 2: a body whose hands are "Hand" (the stand-in): none.
        let stand_in = world.spawn(FighterVisual(2)).id();
        joint(world, "Hand", Vec3::ONE, stand_in);
        // A model under no unit (a preview) counts for nobody.
        let loose = world.spawn_empty().id();
        joint(world, "hand_l", Vec3::splat(9.0), loose);
        app.update();
        let palms = &app.world().resource::<Palms>().0;
        assert_eq!(palms.len(), 2);
        assert_eq!(palms[0], None);
        let [left, right] = palms[1].unwrap();
        assert!(left.distance(Vec3::new(-0.4, 1.2, -0.1)) < 1e-5, "{left}");
        // No knuckles on this hand: its wrist.
        assert!(right.distance(Vec3::new(0.4, 1.0, 0.0)) < 1e-5, "{right}");
    }

    #[test]
    fn a_hidden_model_has_no_palms() {
        let mut app = App::new();
        app.init_resource::<Palms>();
        app.add_systems(Update, (find, track).chain());
        let world = app.world_mut();
        let unit = world.spawn(FighterVisual(0)).id();
        for name in ["hand_l", "hand_r"] {
            world.spawn((
                Name::new(name),
                GlobalTransform::IDENTITY,
                InheritedVisibility::HIDDEN,
                ChildOf(unit),
            ));
        }
        app.update();
        let palms = &app.world().resource::<Palms>().0;
        assert!(palms.iter().all(Option::is_none), "{palms:?}");
    }
}
