//! Candles stuck on a bearer's shoulders (a look's `candles`): where each
//! stands this frame and how far it has burned down, for the emitters at
//! one (`at = "candle"`, its foot, and `at = "wick"`, its flame).
//!
//! No point of a body says how high a shoulder is under its armor, and the
//! armor sets differ by a hand's width. So as such an aura begins, or its
//! bearer changes clothes, the tops of what it wears on its shoulders are
//! laid out from above, in the pose the kit was made in ([`Tops`]), and each
//! candle takes the levelest place near the one its look names. From then on
//! it is skinned to that place as the armor itself is, whichever bones move
//! it. Its height is the share of the aura's time that is left, read from the
//! aura. Presentation only.
use arena_sim::spells::SpellId;
use bevy::mesh::{
    VertexAttributeValues,
    skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
};
use bevy::prelude::*;

use super::fx_data::CandlesFile;
use super::registry::Registry;
use crate::appearance::KitInstance;
use crate::worn_gear::{Slot, Worn};
use crate::{FighterVisual, Practice};

/// A cell of [`Tops`] (m), and how many it has each way about a shoulder.
const CELL: f32 = 0.008;
const ACROSS: usize = 56;
/// How far over the shoulder's joint a place for a candle may be (m): a
/// collar or a horn beyond that is not stood on.
const REACH: f32 = 0.26;
/// How far (cells) a candle may move from where its look wants it.
const STRAY: i32 = 4;
/// Seconds its candles are still known after an aura ended, for its ending.
const KEPT: f32 = 2.5;
/// How far a flame leans for each metre a second its wick moves, and the
/// farthest (radians, near enough).
const LEAN: f32 = 0.22;
const MOST: f32 = 0.9;

/// A candle as it stands this frame (world, metres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Candle {
    pub foot: Vec3,
    /// Its own way up, and its turn about that.
    pub turn: Quat,
    /// The flame's: upright, drawn back by the way it is carried.
    pub flame: Quat,
    pub tall: f32,
    pub thick: f32,
}

impl Candle {
    pub(crate) fn wick(&self) -> Vec3 {
        self.foot + self.turn * Vec3::Y * self.tall
    }
}

/// A place on what a body wears, with the bones that carry it.
#[derive(Clone, Copy, Debug)]
struct Seat {
    part: Entity,
    joints: [u16; 4],
    weights: [f32; 4],
    at: Vec3,
    tall: f32,
    thick: f32,
}

/// One bearer's candles.
#[derive(Default, Debug)]
struct Stand {
    spell: Option<SpellId>,
    /// The meshes its seats were chosen on: others worn mean other seats.
    on: Vec<Entity>,
    seats: Vec<Seat>,
    /// The share of their height left, and seconds since the aura was seen.
    left: f32,
    gone: f32,
    lit: Vec<Candle>,
}

/// The candles of every actor that bears such an aura, or did a moment ago.
#[derive(Resource, Default, Debug)]
pub(crate) struct Candles(Vec<Stand>);

impl Candles {
    pub(crate) fn of(&self, actor: usize) -> &[Candle] {
        self.0.get(actor).map_or(&[], |stand| &stand.lit)
    }

    pub(crate) fn actors(&self) -> usize {
        self.0.len()
    }
}

/// How much of its height a candle has with `remaining` of `whole` ticks to
/// go: `stub` of it as the time is up.
pub(super) fn height(stub: f32, remaining: u32, whole: u32) -> f32 {
    let share = (remaining as f32 / whole.max(1) as f32).min(1.0);
    stub + (1.0 - stub) * share
}

/// The top of what is worn about one shoulder, seen from above in the rest
/// pose: for each cell how high it is, and the mesh and its vertex there.
struct Tops {
    joint: Vec3,
    cells: Vec<Option<(f32, usize, usize)>>,
}

impl Tops {
    fn new(joint: Vec3) -> Self {
        Self {
            joint,
            cells: vec![None; ACROSS * ACROSS],
        }
    }

    fn cell(&self, x: f32, z: f32) -> (i32, i32) {
        let at = |v: f32| (v / CELL + ACROSS as f32 / 2.0).floor() as i32;
        (at(x - self.joint.x), at(z - self.joint.z))
    }

    fn get(&self, (i, j): (i32, i32)) -> Option<(f32, usize, usize)> {
        let inside = |k: i32| (0..ACROSS as i32).contains(&k);
        (inside(i) && inside(j)).then(|| self.cells[j as usize * ACROSS + i as usize])?
    }

    fn middle(&self, (i, j): (i32, i32)) -> Vec2 {
        let at = |k: i32| (k as f32 + 0.5 - ACROSS as f32 / 2.0) * CELL;
        Vec2::new(self.joint.x + at(i), self.joint.z + at(j))
    }

    /// Lays one triangle of mesh `part` over it.
    fn lay(&mut self, part: usize, corners: [(usize, Vec3); 3]) {
        let [a, b, c] = corners.map(|(_, p)| p);
        let (low, high) = (a.min(b).min(c), a.max(b).max(c));
        let (from, to) = (self.cell(low.x, low.z), self.cell(high.x, high.z));
        let (e, f) = (b.xz() - a.xz(), c.xz() - a.xz());
        let area = e.perp_dot(f);
        if area.abs() < 1e-9 {
            return;
        }
        let most = ACROSS as i32 - 1;
        for j in from.1.max(0)..=to.1.min(most) {
            for i in from.0.max(0)..=to.0.min(most) {
                let p = self.middle((i, j)) - a.xz();
                let (v, w) = (p.perp_dot(f) / area, e.perp_dot(p) / area);
                let u = 1.0 - v - w;
                if u.min(v).min(w) < 0.0 {
                    continue;
                }
                let y = a.y * u + b.y * v + c.y * w;
                let slot = &mut self.cells[j as usize * ACROSS + i as usize];
                if y < self.joint.y + REACH && slot.is_none_or(|(top, ..)| y > top) {
                    let near = if u >= v && u >= w {
                        0
                    } else if v >= w {
                        1
                    } else {
                        2
                    };
                    *slot = Some((y, part, corners[near].0));
                }
            }
        }
    }

    /// The levelest place for a candle `thick` across near `want` (x and z),
    /// clear of those `taken` already: where its foot is, and the mesh and
    /// vertex it stands on.
    fn place(&self, want: Vec2, thick: f32, taken: &[(Vec2, f32)]) -> Option<(Vec3, usize, usize)> {
        let (i, j) = self.cell(want.x, want.y);
        let round = ((thick * 0.5 / CELL).round() as i32).max(1);
        let mut best: Option<(f32, Vec3, usize, usize)> = None;
        for dj in -STRAY..=STRAY {
            for di in -STRAY..=STRAY {
                let cell = (i + di, j + dj);
                let Some((y, part, vertex)) = self.get(cell) else {
                    continue;
                };
                let at = self.middle(cell);
                let mut fall = 0.0_f32;
                let mut lowest = y;
                for way in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)] {
                    let beside = (cell.0 + way.0 * round, cell.1 + way.1 * round);
                    let top = self.get(beside).map_or(y - 0.1, |(top, ..)| top);
                    fall = fall.max((top - y).abs());
                    lowest = lowest.min(top);
                }
                let crowd: f32 = taken
                    .iter()
                    .map(|&(other, wide)| ((wide + thick) * 0.5 - other.distance(at)).max(0.0))
                    .sum();
                let cost = fall + 0.3 * at.distance(want) + 3.0 * crowd;
                if best.is_none_or(|(least, ..)| cost < least) {
                    // Sunk into the slope, so its lower side does not float.
                    let foot = y - (y - lowest).min(0.03) * 0.5;
                    best = Some((cost, Vec3::new(at.x, foot, at.y), part, vertex));
                }
            }
        }
        best.map(|(_, at, part, vertex)| (at, part, vertex))
    }
}

/// One mesh worn at the shoulders.
struct Part<'a> {
    entity: Entity,
    mesh: &'a Mesh,
    joints: &'a [Entity],
    rest: &'a [Mat4],
}

/// Where the candles of `file` stand on a body wearing `parts`, whose left
/// and right upper arms begin at `joints` in the rest pose (the kit's own
/// space: left, up, forward).
fn seats(file: &CandlesFile, parts: &[Part], joints: [Vec3; 2]) -> Vec<Seat> {
    let mut seats = Vec::new();
    for (joint, side, list) in [(joints[0], 1.0, &file.left), (joints[1], -1.0, &file.right)] {
        let mut tops = Tops::new(joint);
        for (n, part) in parts.iter().enumerate() {
            let (Some(points), Some(indices)) = (
                part.mesh
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .and_then(VertexAttributeValues::as_float3),
                part.mesh.indices(),
            ) else {
                continue;
            };
            let indices: Vec<usize> = indices.iter().collect();
            for face in indices.as_chunks::<3>().0 {
                let corners = face.map(|v| (v, points.get(v).map_or(Vec3::ZERO, |p| (*p).into())));
                tops.lay(n, corners);
            }
        }
        let mut taken = Vec::new();
        for &[out, forward, tall, thick] in list {
            let want = Vec2::new(joint.x + side * out, joint.z + forward);
            let Some((at, part, vertex)) = tops.place(want, thick, &taken) else {
                continue;
            };
            let part = &parts[part];
            let (joints, weights) = (
                part.mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX),
                part.mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT),
            );
            let (
                Some(VertexAttributeValues::Uint16x4(joints)),
                Some(VertexAttributeValues::Float32x4(weights)),
            ) = (joints, weights)
            else {
                continue;
            };
            taken.push((at.xz(), thick));
            seats.push(Seat {
                part: part.entity,
                joints: joints[vertex],
                weights: weights[vertex],
                at,
                tall,
                thick,
            });
        }
    }
    seats
}

/// Whether candles may stand on a worn part of this name, of this piece of
/// armor if it is one: not on a head, a hood or hair.
fn stands_on(name: &str, slot: Option<Slot>) -> bool {
    match slot {
        Some(slot) => matches!(slot, Slot::Shoulders | Slot::Chest | Slot::Shirt),
        None => ["Body_Chest", "Body_Shoulders", "Body_UpperArms", "Trunks"]
            .iter()
            .any(|part| name.starts_with(part)),
    }
}

/// Stands, burns down and carries along the candles of every bearer: after
/// the transforms are propagated, before the effects are built.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn stand(
    mut candles: ResMut<Candles>,
    practice: Res<Practice>,
    time: Res<Time>,
    visuals: Query<(Entity, &FighterVisual)>,
    kits: Query<&KitInstance>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    worn: Query<&Worn>,
    parts: Query<(&Name, &Mesh3d, &SkinnedMesh, &InheritedVisibility)>,
    places: Query<(&GlobalTransform, Option<&Name>)>,
    (meshes, poses): (Res<Assets<Mesh>>, Res<Assets<SkinnedMeshInverseBindposes>>),
) {
    let registry = Registry::embedded();
    let look = |spell: SpellId| registry.look(spell).fx.as_ref()?.candles.as_ref();
    for (actor, fighter) in practice.arena.fighters().iter().enumerate() {
        let burning = fighter.auras.iter().find_map(|aura| {
            let file = look(aura.spell).filter(|_| fighter.health > 0)?;
            Some((aura.spell, file, aura.remaining_ticks, aura.spec()?))
        });
        if let Some((spell, file, remaining, spec)) = burning {
            if candles.0.len() <= actor {
                candles.0.resize_with(actor + 1, Stand::default);
            }
            let stand = &mut candles.0[actor];
            if stand.spell != Some(spell) || stand.gone > 0.0 {
                // Lit anew: on the same clothes, in the same places.
                stand.lit.clear();
            }
            if stand.spell != Some(spell) {
                stand.on.clear();
            }
            stand.spell = Some(spell);
            stand.gone = 0.0;
            stand.left = height(file.stub, remaining, spec.longest_ticks);
        }
    }
    for (actor, stand) in candles.0.iter_mut().enumerate() {
        let Some(file) = stand.spell.and_then(look) else {
            continue;
        };
        stand.gone += time.delta_secs();
        let holds = practice.arena.fighters().get(actor).is_some_and(|fighter| {
            fighter.health > 0 && fighter.auras.iter().any(|a| Some(a.spell) == stand.spell)
        });
        if holds {
            stand.gone = 0.0;
        } else if stand.gone > KEPT {
            *stand = Stand::default();
            continue;
        }
        // What it wears at its shoulders now.
        let mut on = Vec::new();
        for (unit, _) in visuals.iter().filter(|(_, visual)| visual.0 == actor) {
            for node in children.iter_descendants(unit) {
                let Ok((name, _, _, shown)) = parts.get(node) else {
                    continue;
                };
                let of_kit = |up: Entity| kits.get(up).is_ok_and(|kit| kit.ready);
                let slot = parents
                    .iter_ancestors(node)
                    .find_map(|up| worn.get(up).ok())
                    .map(Worn::slot);
                if shown.get()
                    && stands_on(name.as_str(), slot)
                    && parents.iter_ancestors(node).any(of_kit)
                {
                    on.push(node);
                }
            }
        }
        if on != stand.on {
            let found: Vec<Part> = on
                .iter()
                .filter_map(|&entity| {
                    let (_, mesh, skin, _) = parts.get(entity).ok()?;
                    Some(Part {
                        entity,
                        mesh: meshes.get(&mesh.0)?,
                        joints: &skin.joints,
                        rest: poses.get(&skin.inverse_bindposes)?,
                    })
                })
                .collect();
            let joint = |bone: &str| {
                found.iter().find_map(|part| {
                    let at = part.joints.iter().position(|&joint| {
                        let name = places.get(joint).ok().and_then(|(_, name)| name);
                        name.is_some_and(|name| name.as_str() == bone)
                    })?;
                    Some(part.rest.get(at)?.inverse().w_axis.truncate())
                })
            };
            // All of it in, or not yet.
            if found.len() == on.len()
                && let (Some(left), Some(right)) = (joint("upperarm_l"), joint("upperarm_r"))
            {
                stand.seats = seats(file, &found, [left, right]);
                stand.on = on;
                stand.lit.clear();
            }
        }
        let was = std::mem::take(&mut stand.lit);
        let dt = time.delta_secs().max(1e-3);
        for (n, seat) in stand.seats.iter().enumerate() {
            let Ok((_, _, skin, _)) = parts.get(seat.part) else {
                continue;
            };
            let Some(rest) = poses.get(&skin.inverse_bindposes) else {
                continue;
            };
            let mut moved = Mat4::ZERO;
            for (&joint, &weight) in seat.joints.iter().zip(&seat.weights) {
                let joint = usize::from(joint);
                if weight > 0.0
                    && let (Some(&bone), Some(rest)) = (skin.joints.get(joint), rest.get(joint))
                    && let Ok((place, _)) = places.get(bone)
                {
                    moved += place.to_matrix() * *rest * weight;
                }
            }
            let up = moved.y_axis.truncate();
            let size = up.length();
            if size < 1e-3 {
                continue;
            }
            let up = up / size;
            let ahead = moved.z_axis.truncate();
            let ahead = (ahead - up * ahead.dot(up)).normalize_or(up.any_orthonormal_vector());
            let upright = Quat::from_mat3(&Mat3::from_cols(up.cross(ahead), up, ahead));
            let mut candle = Candle {
                foot: moved.transform_point3(seat.at),
                // No two turned the same way.
                turn: upright * Quat::from_rotation_y(n as f32 * 2.4),
                flame: Quat::from_rotation_y(n as f32 * 2.4),
                tall: seat.tall * size * stand.left,
                thick: seat.thick * size,
            };
            if let Some(before) = was.get(n) {
                let drift = ((candle.wick() - before.wick()) / dt).clamp_length_max(20.0);
                let lean = (-drift * LEAN).clamp_length_max(MOST);
                let back = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + lean).normalize());
                // It takes a moment to come round.
                let follows = 1.0 - (-dt * 10.0).exp();
                let want = back * candle.flame;
                candle.flame = before.flame.slerp(want, follows);
            }
            stand.lit.push(candle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};

    /// A level square `wide` about `middle`, all of it on bone `joint`.
    fn plate(middle: Vec3, wide: f32, joint: u16) -> Mesh {
        let h = wide / 2.0;
        let corner = |x: f32, z: f32| (middle + Vec3::new(x * h, 0.0, z * h)).to_array();
        let points = vec![
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ];
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            VertexAttributeValues::Uint16x4(vec![[joint, 0, 0, 0]; 4]),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1.0, 0.0, 0.0, 0.0]; 4])
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]))
    }

    #[test]
    fn candles_stand_on_the_armor_over_the_shoulder_and_apart() {
        let file = CandlesFile {
            left: vec![[0.02, 0.0, 0.2, 0.05], [0.02, 0.0, 0.1, 0.05]],
            right: vec![[0.02, 0.0, 0.2, 0.05]],
            stub: 0.2,
        };
        let joints = [Vec3::new(0.18, 1.5, 0.0), Vec3::new(-0.18, 1.5, 0.0)];
        // Skin on both sides, and a pauldron over the left one.
        let skin = [0.2, -0.2].map(|x| plate(Vec3::new(x, 1.52, 0.0), 0.3, 1));
        let armor = plate(Vec3::new(0.2, 1.6, 0.0), 0.2, 2);
        let ids = [1, 2, 3].map(|n| Entity::from_raw_u32(n).unwrap());
        let part = |entity, mesh| Part {
            entity,
            mesh,
            joints: &[],
            rest: &[],
        };
        let worn = [
            part(ids[0], &skin[0]),
            part(ids[1], &skin[1]),
            part(ids[2], &armor),
        ];
        let seats = seats(&file, &worn, joints);
        assert_eq!(seats.len(), 3);
        for seat in &seats[..2] {
            assert_eq!((seat.part, seat.joints[0]), (ids[2], 2));
            assert!((seat.at.y - 1.6).abs() < 1e-4, "{seat:?}");
        }
        assert!(seats[0].at.xz().distance(seats[1].at.xz()) > 0.02);
        assert_eq!((seats[2].part, seats[2].joints[0]), (ids[1], 1));
        assert!((seats[2].at - Vec3::new(-0.2, 1.52, 0.0)).length() < 0.01);
    }

    #[test]
    fn a_candle_is_as_tall_as_the_time_left() {
        assert_eq!(height(0.2, 300, 300), 1.0);
        assert!((height(0.2, 150, 300) - 0.6).abs() < 1e-6);
        assert!((height(0.2, 0, 300) - 0.2).abs() < 1e-6);
        // However long the rules let it last.
        assert_eq!(height(0.2, 150, 300), height(0.2, 50, 100));
    }

    #[test]
    fn they_stand_on_no_head_hood_or_hair() {
        assert!(stands_on("Body_Shoulders", None) && stands_on("Gear", Some(Slot::Shoulders)));
        assert!(!stands_on("Body_Head", None) && !stands_on("Hair_TiedBack", None));
        assert!(!stands_on("Gear", Some(Slot::Head)));
    }
}
