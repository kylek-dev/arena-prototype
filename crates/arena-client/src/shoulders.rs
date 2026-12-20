//! The helper joints in a kit's shoulders (ADR 0143).
//!
//! `shoulder_l` and `shoulder_r` sit where the upper arms do, under the same
//! collarbones, and carry the skin that chest and arm share
//! (scripts/finished_kit/shoulders.py). They take half of their arm's turn
//! from rest, so that skin bends round the joint instead of folding into it.
//! No clip moves them: they follow whatever this frame's clips, blended,
//! made of the arm. A kit without them has nothing here to do.
//! Presentation only.
use bevy::prelude::*;

/// A helper joint and what it follows.
#[derive(Component, Debug, PartialEq)]
pub(crate) struct Shoulder {
    arm: Entity,
    rest: Quat,
}

/// Finds the helpers of every character spawned since the last frame.
pub(crate) fn find(
    mut commands: Commands,
    added: Query<(Entity, &Name, &ChildOf, &Transform), Added<Name>>,
    siblings: Query<&Children>,
    names: Query<&Name>,
) {
    for (entity, name, parent, transform) in &added {
        let Some(side) = name.strip_prefix("shoulder_") else {
            continue;
        };
        let arm = siblings.get(parent.parent()).ok().and_then(|children| {
            children.iter().find(|child| {
                names
                    .get(*child)
                    .is_ok_and(|name| name.strip_prefix("upperarm_") == Some(side))
            })
        });
        if let Some(arm) = arm {
            commands.entity(entity).insert(Shoulder {
                arm,
                rest: transform.rotation,
            });
        }
    }
}

/// Turns each helper half as far as its arm.
pub(crate) fn follow(
    mut helpers: Query<(&Shoulder, &mut Transform)>,
    arms: Query<&Transform, Without<Shoulder>>,
) {
    for (shoulder, mut transform) in &mut helpers {
        let Ok(arm) = arms.get(shoulder.arm) else {
            continue;
        };
        let rotation = shoulder.rest.slerp(arm.rotation, 0.5);
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helper_takes_half_of_its_own_arms_turn() {
        let rest = Quat::from_rotation_z(0.4);
        let mut app = App::new();
        app.add_systems(Update, (find, follow).chain());
        let world = app.world_mut();
        let collar = world.spawn(Name::new("clavicle_l")).id();
        let joint = |world: &mut World, name: &str| {
            let at = Transform::from_rotation(rest);
            world
                .spawn((Name::new(name.to_owned()), at, ChildOf(collar)))
                .id()
        };
        let other = joint(world, "upperarm_r");
        let helper = joint(world, "shoulder_l");
        let arm = joint(world, "upperarm_l");
        let alone = world
            .spawn((Name::new("shoulder_l"), Transform::default()))
            .id();
        let rotation = |app: &App, e| app.world().get::<Transform>(e).unwrap().rotation;
        app.update();
        assert!(rotation(&app, helper).angle_between(rest) < 1e-3);
        assert!(app.world().get::<Shoulder>(alone).is_none());
        // A hundred degrees across the chest, either way of writing it.
        let turn = Quat::from_rotation_x(100f32.to_radians());
        for turned in [rest * turn, -(rest * turn)] {
            let mut pose = app.world_mut().get_mut::<Transform>(arm).unwrap();
            pose.rotation = turned;
            app.update();
            let half = rest * Quat::from_rotation_x(50f32.to_radians());
            assert!(rotation(&app, helper).angle_between(half) < 1e-3);
        }
        assert_eq!(rotation(&app, other), rest);
    }

    /// Reads the JSON of the female kit as it is in the repository.
    #[test]
    fn the_female_kit_has_both_beside_her_arms_at_the_same_place() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/characters/kits/meshy-human-female/meshy-human-female.glb");
        let data = std::fs::read(path).unwrap();
        let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
        let doc: serde_json::Value = serde_json::from_slice(&data[20..20 + size]).unwrap();
        let nodes = doc["nodes"].as_array().unwrap();
        let of = |name: String| nodes.iter().position(|node| node["name"] == *name).unwrap();
        let joints = doc["skins"][0]["joints"].as_array().unwrap();
        for side in ["l", "r"] {
            let [collar, arm, helper] =
                ["clavicle", "upperarm", "shoulder"].map(|joint| of(format!("{joint}_{side}")));
            let under = nodes[collar]["children"].as_array().unwrap();
            for joint in [arm, helper] {
                assert!(under.contains(&joint.into()) && joints.contains(&joint.into()));
            }
            for key in ["translation", "rotation"] {
                assert_eq!(nodes[arm][key], nodes[helper][key]);
            }
        }
    }
}
