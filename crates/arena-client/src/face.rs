//! The face of a kit that has one that moves (ADR 0143): its eyes look
//! about and shut, its brows and mouth go along. A clip moves three nodes
//! under the head, and this turns them into the weights of the face's
//! shapes, after the clips. A clip that does not move them holds them at
//! rest, so a face comes to rest as its body leaves a stance. Kits without
//! the nodes keep a still face.
//! Presentation only.
use bevy::{mesh::morph::MorphWeights, prelude::*};

use crate::appearance::KitInstance;

/// The nodes, as `CONTROLS` in `scripts/finished_kit/face.py`: the look to
/// its left and down (-1 to 1) and the lids (1 shut); the mouth open,
/// pressed and smiling; the brows up.
const EYES: &str = "face_eyes";
const MOUTH: &str = "face_mouth";
const BROW: &str = "face_brow";
/// Of the head's and the brows' shapes, those before these are the first
/// three face presets' and the ear fold's (`appearance`); further presets
/// come after the expression's, on every piece (ADR 0184).
const HEAD_OWN: usize = 4;
const BROW_OWN: usize = 3;

/// Which shapes a piece has, in the order `face.py` gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    /// Blink, MouthOpen, MouthPress, SmirkL, SmirkR.
    Head,
    /// LookLeft, LookRight, LookDown, LookUp, Forward, Tuck, Dim.
    Eyes,
    /// Shut, LidMid.
    Lids,
    /// BrowUp.
    Brows,
}

impl Piece {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "Body_Head" => Self::Head,
            "Eyes" => Self::Eyes,
            "Eyelids" => Self::Lids,
            "Brows_Natural" | "Brows_Bold" | "Brows_Fine" => Self::Brows,
            _ => return None,
        })
    }
}

/// The face of a kit instance, on its root.
#[derive(Component, Debug)]
pub(crate) struct Face {
    eyes: Entity,
    mouth: Entity,
    brow: Entity,
    pieces: Vec<(Entity, Piece)>,
}

/// An expression, as the nodes hold it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Expression {
    eyes: Vec3,
    mouth: Vec3,
    brow: f32,
}

fn smoothstep(from: f32, over: f32, x: f32) -> f32 {
    let t = ((x - from) / over).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Expression {
    /// The weights of `piece`'s shapes.
    fn weights(&self, piece: Piece) -> ([f32; 7], usize) {
        let mut out = [0.0; 7];
        let (left, down, shut) = (self.eyes.x, self.eyes.y, self.eyes.z.clamp(0.0, 1.0));
        let count = match piece {
            Piece::Head => {
                let [open, press, smile] = self.mouth.to_array();
                out[..4].copy_from_slice(&[shut, open, press, smile]);
                5
            }
            Piece::Eyes => {
                // Half way to a look the straight way there lies inside
                // the eyeball: Forward brings it back out.
                let away = left.hypot(down).min(1.0);
                out = [
                    left.clamp(0.0, 1.0),
                    (-left).clamp(0.0, 1.0),
                    down.clamp(0.0, 1.0),
                    (-down).clamp(0.0, 1.0),
                    4.0 * away * (1.0 - away),
                    smoothstep(0.7, 0.25, shut),
                    smoothstep(0.28, 0.16, shut),
                ];
                7
            }
            Piece::Lids => {
                out[..2].copy_from_slice(&[shut, 4.0 * shut * (1.0 - shut)]);
                2
            }
            Piece::Brows => {
                out[0] = self.brow;
                1
            }
        };
        (out, count)
    }
}

/// Finds the face of a kit as it is ready.
pub(crate) fn find(
    mut commands: Commands,
    instances: Query<(Entity, &KitInstance), Without<Face>>,
    mut looked: Local<Vec<Entity>>,
    children: Query<&Children>,
    names: Query<&Name>,
    shapes: Query<(), With<MorphWeights>>,
) {
    looked.retain(|root| instances.contains(*root));
    for (root, instance) in &instances {
        if !instance.ready || looked.contains(&root) {
            continue;
        }
        looked.push(root);
        let (mut controls, mut pieces) = ([None; 3], Vec::new());
        for entity in children.iter_descendants(root) {
            let Ok(name) = names.get(entity) else {
                continue;
            };
            let name = name.as_str();
            if let Some(nth) = [EYES, MOUTH, BROW].iter().position(|node| *node == name) {
                controls[nth] = Some(entity);
            } else if let Some(piece) = Piece::named(name).filter(|_| shapes.contains(entity)) {
                pieces.push((entity, piece));
            }
        }
        if let [Some(eyes), Some(mouth), Some(brow)] = controls {
            commands.entity(root).insert(Face {
                eyes,
                mouth,
                brow,
                pieces,
            });
        }
    }
}

/// Gives every face the expression this frame's clips have on its nodes.
pub(crate) fn express(
    faces: Query<&Face>,
    nodes: Query<&Transform>,
    mut shapes: Query<&mut MorphWeights>,
) {
    for face in &faces {
        let at = |node| nodes.get(node).map(|node| node.translation);
        let (Ok(eyes), Ok(mouth), Ok(brow)) = (at(face.eyes), at(face.mouth), at(face.brow)) else {
            continue;
        };
        let now = Expression {
            eyes,
            mouth,
            brow: brow.x,
        };
        for &(entity, piece) in &face.pieces {
            let Ok(mut weights) = shapes.get_mut(entity) else {
                continue;
            };
            let first = match piece {
                Piece::Head => HEAD_OWN,
                Piece::Brows => BROW_OWN,
                Piece::Eyes | Piece::Lids => 0,
            };
            let (wanted, count) = now.weights(piece);
            let wanted = &wanted[..count];
            // Untouched when still, as most faces are most of the time.
            let same = weights.weights().get(first..first + count) == Some(wanted);
            if !same && let Some(own) = weights.weights_mut().get_mut(first..first + count) {
                own.copy_from_slice(wanted);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit() -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/characters/kits/meshy-human-female/meshy-human-female.glb");
        let data = std::fs::read(path).unwrap();
        let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&data[20..20 + size]).unwrap()
    }

    #[test]
    fn the_female_kits_shapes_are_in_the_order_the_weights_go() {
        let kit = kit();
        let nodes = kit["nodes"].as_array().unwrap();
        let shapes = |name: &str| -> Vec<String> {
            let node = nodes.iter().find(|node| node["name"] == name).unwrap();
            let mesh = &kit["meshes"][node["mesh"].as_u64().unwrap() as usize];
            let names = mesh["extras"]["targetNames"].as_array().unwrap().iter();
            let mut names: Vec<_> = names.map(|n| n.as_str().unwrap().to_owned()).collect();
            for primitive in mesh["primitives"].as_array().unwrap() {
                assert_eq!(primitive["targets"].as_array().unwrap().len(), names.len());
            }
            // The body's muscle (ADR 0181), where it has it, comes last.
            names.pop_if(|name| name == "Muscle");
            names
        };
        // Three face presets come first on head and brows, further ones
        // (ADR 0184) last on every piece that has them.
        let head = shapes("Body_Head");
        let (presets, own) = head.split_at(BROW_OWN);
        let own_names = [
            "EarFold",
            "Blink",
            "MouthOpen",
            "MouthPress",
            "SmirkL",
            "SmirkR",
        ];
        assert_eq!(own[..6], own_names);
        assert_eq!(own[HEAD_OWN - BROW_OWN], "Blink");
        let further = &own[6..];
        for brows in ["Brows_Natural", "Brows_Bold", "Brows_Fine"] {
            let brows = shapes(brows);
            assert_eq!(&brows[..BROW_OWN], presets);
            assert_eq!(brows[BROW_OWN], "BrowUp");
            assert_eq!(&brows[BROW_OWN + 1..], further);
        }
        let eyes = [
            "LookLeft",
            "LookRight",
            "LookDown",
            "LookUp",
            "Forward",
            "Tuck",
            "Dim",
        ];
        assert_eq!(shapes("Eyes")[..7], eyes);
        assert_eq!(shapes("Eyelids")[..2], ["Shut", "LidMid"]);

        // Each weight of a face in kit.json lands on the target of its name.
        let manifest: serde_json::Value = serde_json::from_str(include_str!(
            "../../../assets/characters/kits/meshy-human-female/kit.json"
        ))
        .unwrap();
        let faces = manifest["groups"]["face"].as_array().unwrap();
        for node in manifest["morphNodes"].as_array().unwrap() {
            let node = node.as_str().unwrap();
            let shapes = shapes(node);
            for face in faces {
                let weights = face["weights"].as_array().unwrap();
                for (nth, _) in weights.iter().enumerate().filter(|(_, w)| **w == 1.0) {
                    let at = manifest["faceTargets"][node][nth].as_u64();
                    let at = at.map_or(nth, |at| at as usize);
                    assert_eq!(face["label"], shapes[at], "{node}");
                }
            }
        }
        for control in [EYES, MOUTH, BROW] {
            let node = nodes.iter().find(|node| node["name"] == control).unwrap();
            assert_eq!(node["translation"], serde_json::json!([0.0, 0.0, 0.0]));
        }
    }

    #[test]
    fn a_face_follows_its_nodes_and_keeps_its_preset() {
        let mut app = App::new();
        app.add_systems(Update, (find, express).chain());
        let mut kit = KitInstance::new_for(0, "characters/kits/meshy-human-female.glb");
        kit.ready = true;
        let world = app.world_mut();
        let shaped = |preset: &[f32], own: usize| {
            let weights = [preset, &vec![0.0; own][..]].concat();
            MorphWeights::new(weights, None).unwrap()
        };
        let root = world.spawn(kit).id();
        let mut part = |name: &'static str, weights: Option<MorphWeights>| {
            let mut part = world.spawn((Name::new(name), Transform::default(), ChildOf(root)));
            if let Some(weights) = weights {
                part.insert(weights);
            }
            part.id()
        };
        let [eyes, mouth, brow] = [EYES, MOUTH, BROW].map(|name| part(name, None));
        let head = part("Body_Head", Some(shaped(&[0.0, 1.0, 0.0, 0.5], 5)));
        let balls = part("Eyes", Some(shaped(&[], 7)));
        let lids = part("Eyelids", Some(shaped(&[], 2)));
        let brows = part("Brows_Bold", Some(shaped(&[0.0, 1.0, 0.0], 1)));
        app.update();
        let weights = |app: &App, e| {
            app.world()
                .get::<MorphWeights>(e)
                .unwrap()
                .weights()
                .to_vec()
        };
        assert_eq!(weights(&app, lids), [0.0, 0.0], "open at rest");
        let moved = [
            (eyes, Vec3::new(-0.5, 0.25, 1.0)),
            (mouth, Vec3::new(0.1, 0.2, 0.3)),
            (brow, Vec3::X * -0.4),
        ];
        for (node, at) in moved {
            let node = app.world_mut().get_mut::<Transform>(node);
            node.unwrap().translation = at;
        }
        app.update();
        let face = [0.0, 1.0, 0.0, 0.5, 1.0, 0.1, 0.2, 0.3, 0.0];
        assert_eq!(weights(&app, head), face);
        assert_eq!(weights(&app, lids), [1.0, 0.0], "shut");
        assert_eq!(weights(&app, brows), [0.0, 1.0, 0.0, -0.4]);
        let looks = weights(&app, balls);
        assert_eq!(looks[..4], [0.0, 0.5, 0.25, 0.0]);
        assert!(looks[4] > 0.9 && looks[5..] == [1.0, 1.0]);
    }

    #[test]
    fn lids_meet_the_eyeball_half_way_and_the_white_goes_back_before_they_shut() {
        let shut = |by: f32, piece| {
            let eyes = Vec3::Z * by;
            Expression { eyes, ..default() }.weights(piece).0
        };
        assert_eq!(shut(0.5, Piece::Lids)[..2], [0.5, 1.0]);
        assert_eq!(shut(0.2, Piece::Eyes)[5..], [0.0, 0.0]);
        assert_eq!(shut(0.5, Piece::Eyes)[5..], [0.0, 1.0]);
        assert_eq!(shut(0.96, Piece::Eyes)[5..], [1.0, 1.0]);
    }
}
