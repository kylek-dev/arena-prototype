//! Armor worn on a body: a development switch until armor is in the game
//! (`?gear=pitwarden`, natively `ARENA_GEAR=pitwarden`; ADR 0208).
//!
//! A piece is a GLB for one kit, `gear/<piece>/<kit>.glb`
//! (scripts/gear/export.py): one skinned mesh whose joints are named
//! `gear:<joint>`. The joints the body has are taken from the wearer. The
//! others are the piece's own followers: a plate hangs from the parent of the
//! bone it follows and turns by that bone's swing from rest, by its own share
//! round each of the model's axes, without the bone's roll about its length.
//! Presentation only: no combat rules.
use std::collections::HashMap;

use bevy::{gltf::GltfExtras, mesh::skinning::SkinnedMesh, prelude::*};
use serde::Deserialize;

use crate::appearance::KitInstance;

/// Marks a piece's joints apart from the body's of the same name.
const PREFIX: &str = "gear:";
/// The pieces there are, and the kits each is made for.
const PIECES: [(&str, &[&str]); 1] = [("pitwarden", &["meshy-human-female", "meshy-human-male"])];

/// The pieces every fighter with a fitting body wears.
#[derive(Resource, Default, Debug, PartialEq)]
pub(crate) struct Wearing(Vec<&'static str>);

impl Wearing {
    fn parse(text: &str) -> Self {
        let named = |id: &str| PIECES.iter().map(|(piece, _)| *piece).find(|p| *p == id);
        Self(
            text.split(',')
                .filter_map(|id| named(id.trim()))
                .collect(),
        )
    }
}

/// What a piece's joint follows, as its node's extras tell it.
#[derive(Deserialize)]
struct Extras {
    follow: Option<Follow>,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
struct Follow {
    bone: String,
    /// Its share of the bone's swing round the model's axes: three for turns
    /// the positive way, three for the other.
    gains: [f32; 6],
    /// From and to how many degrees of swing it comes to take all of it.
    whole: Option<[f32; 2]>,
    /// The bone's rotation at rest and its length's direction, in its space.
    rest: Quat,
    axis: Vec3,
    /// The model rotation at rest of the bone's parent, and where in that
    /// parent the joint sits.
    basis: Quat,
    at: Vec3,
}

/// A piece on a fighter's body; `fitted` once its joints are the wearer's.
#[derive(Component)]
pub(crate) struct Worn {
    kit: Entity,
    piece: &'static str,
    fitted: bool,
}

/// A joint of a piece that turns with a bone of its wearer.
#[derive(Component)]
pub(crate) struct Follower {
    bone: Entity,
    follow: Follow,
}

impl Follow {
    /// Its share of a `swing` in the model's axes round each: a raised arm
    /// takes its plates along whole (`shared` in scripts/gear/kitpose.py).
    fn share(&self, swing: Vec3) -> Vec3 {
        let [x, y, z, nx, ny, nz] = self.gains;
        let gains = Vec3::select(swing.cmpge(Vec3::ZERO), Vec3::new(x, y, z), Vec3::new(nx, ny, nz));
        let Some([from, to]) = self.whole else {
            return gains;
        };
        let x = ((swing.length().to_degrees() - from) / (to - from)).clamp(0.0, 1.0);
        gains.lerp(gains.max(Vec3::ONE), x * x * (3.0 - 2.0 * x))
    }

    /// The joint's rotation in the bone's parent when the bone stands at
    /// `now` there.
    fn rotation(&self, now: Quat) -> Quat {
        let swing = swing(self.rest, now, self.axis);
        let turn = Quat::from_scaled_axis(self.basis * swing * self.share(self.basis * swing));
        (self.basis.inverse() * turn).normalize()
    }
}

/// How far a bone has swung from `rest`, without its turn about its own
/// length: a rotation vector in its parent's space.
fn swing(rest: Quat, now: Quat, axis: Vec3) -> Vec3 {
    let turn = now * rest.inverse();
    let along = rest * axis;
    let part = along * turn.xyz().dot(along);
    let twist = Quat::from_xyzw(part.x, part.y, part.z, turn.w);
    let twist = if twist.length_squared() > 1e-12 {
        twist.normalize()
    } else {
        Quat::IDENTITY
    };
    let swing = turn * twist.inverse();
    let swing = if swing.w < 0.0 { -swing } else { swing };
    swing.to_scaled_axis()
}

pub(crate) fn ask(mut wearing: ResMut<Wearing>) {
    if let Some(text) = crate::platform::gear_request() {
        *wearing = Wearing::parse(&text);
    }
}

/// Puts the pieces on every ready body that has one made for it.
pub(crate) fn attach(
    mut commands: Commands,
    wearing: Res<Wearing>,
    server: Res<AssetServer>,
    kits: Query<(Entity, &KitInstance)>,
    worn: Query<&Worn>,
    mut scenes: Local<HashMap<String, Handle<WorldAsset>>>,
) {
    for &piece in &wearing.0 {
        for (kit, instance) in &kits {
            let stem = instance.path.rsplit('/').next().unwrap_or_default();
            let stem = stem.strip_suffix(".glb").unwrap_or(stem);
            let made = PIECES
                .iter()
                .any(|(id, kits)| *id == piece && kits.contains(&stem));
            let has = worn.iter().any(|w| w.kit == kit && w.piece == piece);
            if !instance.ready || !made || has {
                continue;
            }
            let path = format!("gear/{piece}/{stem}.glb");
            let scene = scenes
                .entry(path)
                .or_insert_with_key(|path| {
                    server.load(GltfAssetLabel::Scene(0).from_asset(path.clone()))
                })
                .clone();
            commands.spawn((
                WorldAssetRoot(scene),
                // Unseen until it is on the body.
                Visibility::Hidden,
                Transform::default(),
                Worn {
                    kit,
                    piece,
                    fitted: false,
                },
                ChildOf(kit),
            ));
        }
    }
}

/// Joins a piece that has loaded to its wearer's joints.
pub(crate) fn fit(
    mut commands: Commands,
    mut worn: Query<(Entity, &mut Worn, &mut Visibility)>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    extras: Query<&GltfExtras>,
    mut skins: Query<&mut SkinnedMesh>,
) {
    for (root, mut worn, mut visibility) in &mut worn {
        if worn.fitted {
            continue;
        }
        let meshes: Vec<Entity> = children
            .iter_descendants(root)
            .filter(|entity| skins.contains(*entity))
            .collect();
        if meshes.is_empty() {
            continue;
        }
        // The body's joints; a piece's all bear the prefix.
        let body: HashMap<&str, Entity> = children
            .iter_descendants(worn.kit)
            .filter_map(|entity| Some((names.get(entity).ok()?.as_str(), entity)))
            .collect();
        let mut complete = true;
        for mesh in meshes {
            let Ok(mut skin) = skins.get_mut(mesh) else {
                continue;
            };
            for joint in &mut skin.joints {
                let name = names.get(*joint).map_or("", |name| name.as_str());
                let follow = extras
                    .get(*joint)
                    .ok()
                    .and_then(|extras| serde_json::from_str::<Extras>(&extras.value).ok())
                    .and_then(|extras| extras.follow);
                let on = match &follow {
                    Some(follow) => body.get(follow.bone.as_str()),
                    None => name.strip_prefix(PREFIX).and_then(|name| body.get(name)),
                };
                let Some(&on) = on else {
                    warn!("worn gear {}: the body has no joint for {name}", worn.piece);
                    complete = false;
                    continue;
                };
                let Some(follow) = follow else {
                    *joint = on;
                    continue;
                };
                let Ok(parent) = parents.get(on) else {
                    complete = false;
                    continue;
                };
                commands.entity(*joint).insert((
                    Transform::from_translation(follow.at)
                        .with_rotation(follow.rotation(follow.rest)),
                    Follower { bone: on, follow },
                    ChildOf(parent.parent()),
                ));
            }
        }
        worn.fitted = true;
        if complete {
            *visibility = Visibility::Inherited;
        }
    }
}

/// Turns the plates with this frame's arm.
pub(crate) fn follow(
    mut followers: Query<(&Follower, &mut Transform)>,
    bones: Query<&Transform, Without<Follower>>,
) {
    for (follower, mut transform) in &mut followers {
        if let Ok(bone) = bones.get(follower.bone) {
            let rotation = follower.follow.rotation(bone.rotation);
            if transform.rotation != rotation {
                transform.rotation = rotation;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Quat, b: Quat) -> bool {
        a.angle_between(b) < 1e-3
    }

    fn arm(there: Vec3, back: Vec3) -> Follow {
        Follow {
            bone: "upperarm_r".into(),
            gains: [there.x, there.y, there.z, back.x, back.y, back.z],
            whole: Some([95.0, 135.0]),
            rest: Quat::from_rotation_y(0.3) * Quat::from_rotation_x(0.8),
            axis: Vec3::Y,
            basis: Quat::from_rotation_z(-1.1),
            at: Vec3::ZERO,
        }
    }

    #[test]
    fn only_pieces_there_are_can_be_asked_for() {
        assert_eq!(Wearing::parse("pitwarden, crown"), Wearing(vec!["pitwarden"]));
        assert_eq!(Wearing::parse(""), Wearing::default());
    }

    #[test]
    fn a_plate_does_not_roll_with_the_arm() {
        let plate = arm(Vec3::ONE, Vec3::ONE);
        let rolled = plate.rest * Quat::from_axis_angle(plate.axis, 1.4);
        assert!(near(plate.rotation(rolled), plate.basis.inverse()));
        assert!(near(plate.rotation(-plate.rest), plate.basis.inverse()));
    }

    #[test]
    fn a_plate_takes_its_share_of_the_swing_round_each_axis_of_the_model() {
        let there = Vec3::new(0.5, 1.0, 0.0);
        let plate = arm(there, there);
        // The arm swings forward by 0.6 round the model's x axis, then sideways.
        for (axis, share) in [(Vec3::X, 0.5), (Vec3::Z, 0.0)] {
            // An axis square to the arm, so that all of it is swing.
            let along = plate.basis * (plate.rest * plate.axis);
            let square = axis.reject_from(along).normalize();
            let turn = plate.basis.inverse() * Quat::from_axis_angle(square, 0.6) * plate.basis;
            let model = plate.basis * plate.rotation(turn * plate.rest);
            let wanted = Quat::from_scaled_axis(square * 0.6 * there);
            assert!(near(model, wanted), "{axis} {share}: {model} {wanted}");
        }
    }

    #[test]
    fn a_raised_arm_takes_its_plate_along() {
        let plate = arm(Vec3::splat(0.5), Vec3::splat(0.2));
        assert_eq!(plate.share(Vec3::X), Vec3::splat(0.5));
        assert_eq!(plate.share(Vec3::NEG_X), Vec3::new(0.2, 0.5, 0.5));
        assert_eq!(plate.share(Vec3::X * 2.5), Vec3::ONE);
    }

    /// The shipped files hold what `fit` needs, for each kit named here.
    #[test]
    fn every_piece_is_there_for_its_kits_and_names_their_joints() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let read = |path: std::path::PathBuf| -> serde_json::Value {
            let data = std::fs::read(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
            serde_json::from_slice(&data[20..20 + size]).unwrap()
        };
        for (piece, kits) in PIECES {
            for kit in kits {
                let body = read(assets.join(format!("characters/kits/{kit}/{kit}.glb")));
                let gear = read(assets.join(format!("gear/{piece}/{kit}.glb")));
                let has = |name: &str| {
                    let nodes = body["nodes"].as_array().unwrap();
                    nodes.iter().any(|node| node["name"] == *name)
                };
                let mut followers = 0;
                for joint in gear["skins"][0]["joints"].as_array().unwrap() {
                    let node = &gear["nodes"][joint.as_u64().unwrap() as usize];
                    let name = node["name"].as_str().unwrap().strip_prefix(PREFIX).unwrap();
                    if node["extras"].is_null() {
                        assert!(has(name), "{kit} has no {name}");
                    } else {
                        let extras: Extras = serde_json::from_value(node["extras"].clone()).unwrap();
                        assert!(has(&extras.follow.unwrap().bone));
                        followers += 1;
                    }
                }
                assert_eq!(followers, 4, "{piece} on {kit}");
            }
        }
    }
}
