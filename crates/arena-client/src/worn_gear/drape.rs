//! A long coat's skirt: a small net of points that hangs from the belt,
//! falls, trails behind a runner and is pushed outward by the legs.
//!
//! The skirt is two halves, split before and behind. Each has columns of
//! points from hip to hem, and a joint of the piece between two points. The
//! legs are rows of balls as wide as their flesh. Every step ends with each
//! point outside them, always to its column's own outward side, so that even
//! a fast leg never ends up on the wrong side of the cloth. The same
//! arithmetic is in scripts/gear/necromancer/drape.py, which the gate and the
//! picture tools use, and must stay so. Presentation only.
use std::collections::HashMap;
use std::ops::Range;

use bevy::{math::Affine3A, prelude::*};
use serde::Deserialize;

/// How hard it falls (m/s2), how fast its motion dies away and how much of
/// the wind of a run it takes (1/s).
const FALL: f32 = 9.81;
const DRAG: f32 = 2.2;
const AIR: f32 = 1.1;
/// The part of a change of the wearer's own speed it does not follow.
const LAG: f32 = 0.35;
/// Rounds a step, its length (s), and the
/// most steps for one frame.
const ROUNDS: usize = 6;
const STEP: f32 = 1.0 / 60.0;
const MOST: f32 = 4.0;
/// A round's pull back to the coat's cut, and how many times their distance
/// at rest two neighbors may part.
const KEEP: f32 = 0.02;
const WIDE: f32 = 1.1;
/// A column answers for the cloth so far (m) to either side of it.
const BETWEEN: f32 = 0.12;
const FASTEST: f32 = 6.0;
/// Heavy cloth is lifted, not thrown: a leg gives it no more speed upward.
const RISE: f32 = 1.0;
/// How much more to its own half's side than out behind a raised calf sends
/// the cloth.
const ASIDE: f32 = 3.0;
/// It is kicked up from so far (m) behind her hips on, and wholly so much
/// farther; before that it is folded under her in a squat.
const BEHIND: [f32; 2] = [0.06, 0.10];
/// How much more to its own side than out the other half's leg sends the
/// cloth before her: a thigh raised there would lift it over the knee.
const OTHER: f32 = 5.0;
/// How far (m) a point may be moved in a step and still find its balls.
const SLACK: f32 = 0.15;
/// Faster than this (m/s) nobody runs: the wearer was put somewhere else.
const PLACED: f32 = 30.0;

/// The skirt as the piece's file tells it, on the model at rest.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub(super) struct Drape {
    /// The left half's columns from front to back, then the right half's:
    /// each from the hip down.
    pub(super) points: Vec<Vec<Vec3>>,
    pub(super) balls: Vec<Ball>,
    /// How far (m) the halves may part behind at the first rows below the hip,
    /// but for a leg between them.
    #[serde(default)]
    seam: Vec<f32>,
    /// The pelvis at rest.
    turn: Quat,
    at: Vec3,
}

/// A piece of a leg that pushes.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub(super) struct Ball {
    /// The bone it goes with and where on it.
    pub(super) bone: String,
    at: Vec3,
    radius: f32,
    /// From which bone to which the leg goes there.
    along: [String; 2],
    /// A thigh pushes square to itself, a calf level.
    square: bool,
}

/// The skirt on a wearer: its net and whose bones it goes by.
#[derive(Component)]
pub(crate) struct Skirt {
    kit: Entity,
    pelvis: Entity,
    /// The legs' bones, each after the one it hangs from.
    bones: Vec<(Entity, Option<usize>)>,
    balls: Vec<Leg>,
    joints: Vec<Entity>,
    net: Net,
    /// Where the wearer stood, and how fast they went there.
    stood: Option<Vec3>,
    going: Vec3,
}

struct Leg {
    bone: usize,
    at: Vec3,
    along: [usize; 2],
}

/// A leg's ball now.
#[derive(Clone, Copy, Default)]
pub(crate) struct Pusher {
    at: Vec3,
    along: Vec3,
}

/// Which way a ball pushes a column, and its two other ways.
#[derive(Clone, Copy, Default)]
struct Ways {
    out: Vec3,
    side: Vec3,
    along: Vec3,
}

struct Net {
    rows: usize,
    rest: Vec<Vec3>,
    lengths: Vec<f32>,
    cut: Vec<Vec3>,
    out: Vec<Vec3>,
    /// Neighbors and how far they may part.
    pairs: Vec<(usize, usize, f32)>,
    /// The same, of the two halves' last columns.
    seam: Vec<(usize, usize, f32)>,
    radii: Vec<f32>,
    square: Vec<bool>,
    home: Affine3A,
    points: Vec<Vec3>,
    speeds: Vec<Vec3>,
    before: Vec<Pusher>,
    turn: Quat,
    // Kept for their memory only.
    old: Vec<Vec3>,
    ways: Vec<Ways>,
    now: Vec<Pusher>,
    near: Vec<usize>,
    spans: Vec<Range<usize>>,
}

impl Net {
    fn new(drape: &Drape) -> Option<Self> {
        let rows = drape.points.first()?.len();
        let columns = drape.points.len();
        if rows < 2 || !columns.is_multiple_of(2) || drape.points.iter().any(|c| c.len() != rows) {
            return None;
        }
        let rest: Vec<Vec3> = drape.points.iter().flatten().copied().collect();
        let below = |i: usize| {
            if i % rows + 1 < rows {
                rest[i + 1] - rest[i]
            } else {
                Vec3::ZERO
            }
        };
        let middle = Vec3::new(0.0, 0.0, -0.045);
        let mut pairs = Vec::new();
        for a in (0..columns - 1).filter(|a| *a != columns / 2 - 1) {
            for row in 1..rows {
                let (a, b) = (a * rows + row, (a + 1) * rows + row);
                pairs.push((a, b, rest[a].distance(rest[b]) * WIDE));
            }
        }
        Some(Self {
            rows,
            lengths: (0..rest.len()).map(|i| below(i).length()).collect(),
            cut: (0..rest.len())
                .map(|i| below(i).normalize_or_zero())
                .collect(),
            out: drape
                .points
                .iter()
                .map(|c| ((c[0] - middle) * Vec3::new(1.0, 0.0, 1.0)).normalize_or_zero())
                .collect(),
            pairs,
            seam: (drape.seam.iter().zip(1..rows))
                .map(|(most, row)| {
                    let last = |half: usize| (half * columns / 2 - 1) * rows + row;
                    (last(1), last(2), *most)
                })
                .collect(),
            radii: drape.balls.iter().map(|ball| ball.radius).collect(),
            square: drape.balls.iter().map(|ball| ball.square).collect(),
            home: Affine3A::from_rotation_translation(drape.turn, drape.at).inverse(),
            points: Vec::new(),
            speeds: vec![Vec3::ZERO; rest.len()],
            before: Vec::new(),
            turn: Quat::IDENTITY,
            old: Vec::new(),
            ways: Vec::new(),
            now: Vec::new(),
            near: Vec::new(),
            spans: Vec::new(),
            rest,
        })
    }

    /// `seconds` on, the pelvis at `pelvis` and the legs at `legs` in the
    /// model's space, over the ground at `going` there, which changed by
    /// `jolt`.
    fn step(&mut self, pelvis: Affine3A, legs: &[Pusher], seconds: f32, going: Vec3, jolt: Vec3) {
        let hips = pelvis * self.home;
        self.turn = Quat::from_mat3a(&hips.matrix3).normalize();
        // As cut, but straight down however the hips lean.
        let upright = Quat::from_rotation_arc(self.turn * Vec3::Y, Vec3::Y) * self.turn;
        let rows = self.rows;
        self.ways.clear();
        let level = |way: Vec3| (way * Vec3::new(1.0, 0.0, 1.0)).normalize_or_zero();
        let at = Vec3::from(pelvis.translation);
        let (left, back) = (level(self.turn * Vec3::X), level(self.turn * Vec3::NEG_Z));
        for (column, out) in self.out.iter().enumerate() {
            let hers = column < self.out.len() / 2;
            let own = if hers { left } else { -left };
            let out = ((self.turn * *out) * Vec3::new(1.0, 0.0, 1.0)).normalize_or_zero();
            let behind = out.dot(back);
            for (i, (leg, square)) in legs.iter().zip(&self.square).enumerate() {
                let way = if (i < legs.len() / 2) != hers && behind < 0.0 {
                    Ways::past(out + own * OTHER, leg.along)
                } else {
                    let far = (leg.at - at).dot(back);
                    let kicked = ((leg.along.dot(back) - 0.3) / 0.5).clamp(0.0, 1.0)
                        * ((far - BEHIND[0]) / BEHIND[1]).clamp(0.0, 1.0);
                    Ways::new(
                        out,
                        leg.along,
                        *square,
                        own * (ASIDE * kicked * behind.max(0.0)),
                    )
                };
                self.ways.push(way);
            }
        }
        let steps = (seconds / STEP - 1e-3).ceil().clamp(0.0, MOST);
        if self.points.is_empty() {
            for (i, rest) in self.rest.iter().enumerate() {
                let point = match i % rows {
                    0 => hips.transform_point3(*rest),
                    _ => self.points[i - 1] + upright * self.cut[i - 1] * self.lengths[i - 1],
                };
                self.points.push(point);
            }
            self.before = legs.to_vec();
            self.meet(legs, f32::INFINITY);
            for _ in 0..40 {
                self.settle(hips, None, upright, legs);
            }
        }
        if steps < 1.0 {
            return;
        }
        let part = seconds.min(MOST * STEP) / steps;
        let fade = (-DRAG * part).exp();
        let first: Vec<Vec3> = self.points.iter().step_by(rows).copied().collect();
        for speed in &mut self.speeds {
            *speed -= jolt * LAG;
        }
        let swung = (self.before.iter().zip(legs))
            .map(|(from, to)| from.at.distance(to.at))
            .fold(0.0, f32::max);
        let mut now = std::mem::take(&mut self.now);
        for step in 1..=steps as usize {
            let share = step as f32 / steps;
            now.clear();
            now.extend(self.before.iter().zip(legs).map(|(from, to)| Pusher {
                at: from.at.lerp(to.at, share),
                along: to.along,
            }));
            self.old.clone_from(&self.points);
            for (point, speed) in self.points.iter_mut().zip(&mut self.speeds) {
                *speed = (*speed - (Vec3::Y * FALL + going * AIR) * part) * fade;
                *point += *speed * part;
            }
            self.meet(&now, SLACK + swung / steps);
            for _ in 0..ROUNDS {
                self.settle(hips, Some((&first, share)), upright, &now);
            }
            for ((point, old), speed) in self.points.iter().zip(&self.old).zip(&mut self.speeds) {
                let most = Vec3::new(FASTEST, RISE, FASTEST);
                *speed = ((point - old) / part).clamp(Vec3::splat(-FASTEST), most);
            }
        }
        self.now = now;
        self.before.clear();
        self.before.extend_from_slice(legs);
    }

    fn settle(
        &mut self,
        hips: Affine3A,
        first: Option<(&[Vec3], f32)>,
        upright: Quat,
        legs: &[Pusher],
    ) {
        let rows = self.rows;
        for i in 0..self.points.len() {
            if i % rows == 0 {
                let to = hips.transform_point3(self.rest[i]);
                self.points[i] = first.map_or(to, |(from, share)| from[i / rows].lerp(to, share));
            } else {
                let want = self.points[i - 1] + upright * self.cut[i - 1] * self.lengths[i - 1];
                let point = self.points[i];
                self.points[i] = point + (want - point) * KEEP;
            }
        }
        for &(a, b, most) in self.pairs.iter().chain(&self.seam) {
            let apart = self.points[b] - self.points[a];
            let far = apart.length();
            if far > most {
                let back = apart * ((far - most) / far * 0.5);
                self.points[a] += back;
                self.points[b] -= back;
            }
        }
        for i in (0..self.points.len()).filter(|i| i % rows != 0) {
            let above = self.points[i - 1];
            self.points[i] =
                above + (self.points[i] - above).normalize_or(Vec3::NEG_Y) * self.lengths[i - 1];
        }
        self.clear(legs);
        // Not under what she stands on, which some clips sink with her, nor
        // higher than it hangs from.
        let lowest = legs.iter().map(|leg| leg.at.y).fold(0.05, f32::min) - 0.03;
        let highest = (self.points.iter().step_by(rows))
            .map(|point| point.y)
            .fold(f32::MIN, f32::max);
        for point in self
            .points
            .iter_mut()
            .enumerate()
            .filter(|(i, _)| i % rows != 0)
            .map(|(_, p)| p)
        {
            point.y = point.y.min(highest).max(lowest);
        }
    }

    /// Which balls each joint's middle and lower end may meet in the coming
    /// step, thighs first: a few of all. `slack` (m) is how far either may move.
    fn meet(&mut self, legs: &[Pusher], slack: f32) {
        self.near.clear();
        self.spans.clear();
        for (column, points) in self.points.chunks_exact(self.rows).enumerate() {
            let ways = &self.ways[column * legs.len()..][..legs.len()];
            for pair in points.windows(2) {
                for at in [pair[0].midpoint(pair[1]), pair[1]] {
                    for square in [true, false] {
                        let from = self.near.len();
                        for (i, (leg, way)) in legs.iter().zip(ways).enumerate() {
                            let off = (at - leg.at).dot(way.along).abs();
                            if self.square[i] == square && off < self.radii[i] + slack {
                                self.near.push(i);
                            }
                        }
                        self.spans.push(from..self.near.len());
                    }
                }
            }
        }
    }

    /// Puts the cloth outside the legs.
    fn clear(&mut self, legs: &[Pusher]) {
        let mut spans = self.spans.iter();
        for (column, points) in self.points.chunks_exact_mut(self.rows).enumerate() {
            let ways = &self.ways[column * legs.len()..][..legs.len()];
            for k in 0..self.rows - 1 {
                for half in [true, false] {
                    // The thighs first: what they lift, a calf may miss.
                    for near in spans.by_ref().take(2) {
                        let at = if half {
                            points[k].midpoint(points[k + 1])
                        } else {
                            points[k + 1]
                        };
                        let mut most = (0.0, Vec3::ZERO);
                        for &i in &self.near[near.clone()] {
                            let (way, radius) = (&ways[i], self.radii[i]);
                            let off = at - legs[i].at;
                            let across = (off.dot(way.side).abs() - BETWEEN).max(0.0);
                            let room =
                                radius * radius - off.dot(way.along).powi(2) - across * across;
                            if room > 0.0 {
                                let push = room.sqrt() - off.dot(way.out);
                                if push > most.0 {
                                    most = (push, way.out);
                                }
                            }
                        }
                        let push = most.1 * most.0;
                        if !half {
                            points[k + 1] += push;
                        } else if k == 0 {
                            points[1] += push * 2.0;
                        } else {
                            points[k] += push;
                            points[k + 1] += push;
                        }
                    }
                }
            }
        }
    }

    /// Where the joint below each point but the hem's stands.
    fn joints(&self) -> impl Iterator<Item = Transform> + '_ {
        (0..self.points.len())
            .filter(|i| (i + 1) % self.rows != 0)
            .map(|i| {
                let now = (self.points[i + 1] - self.points[i]).normalize_or(Vec3::NEG_Y);
                let turn = Quat::from_rotation_arc(self.turn * self.cut[i], now) * self.turn;
                Transform::from_translation(self.points[i]).with_rotation(turn.normalize())
            })
    }
}

impl Ways {
    /// Away from a leg on the column's side: level from a calf, square to a
    /// thigh, so over a raised one. A calf kicked up behind leaves through the
    /// slit there: it sends the cloth `aside`, not up with it.
    fn new(level: Vec3, along: Vec3, square: bool, aside: Vec3) -> Self {
        let mut out = level;
        if square {
            // Behind a thigh that points away from it: level.
            let square = 1.0 - ((-level.dot(along) - 0.5) / 0.4).clamp(0.0, 1.0);
            out += Vec3::Y * level.dot(along).max(0.0);
            out = (out - along * out.dot(along) * square).normalize_or(level);
        } else {
            out = (level + aside).normalize_or(level);
        }
        Self::out(out, along)
    }

    /// `way`, square to the leg.
    fn past(way: Vec3, along: Vec3) -> Self {
        Self::out((way - along * way.dot(along)).normalize_or(way), along)
    }

    fn out(out: Vec3, along: Vec3) -> Self {
        let side = out.cross(along).normalize_or_zero();
        Self {
            out,
            side,
            along: side.cross(out),
        }
    }
}

impl Drape {
    /// The skirt on the body whose joints are `body`; `joints` are its own by
    /// column and row.
    pub(super) fn on(
        &self,
        kit: Entity,
        body: &HashMap<&str, Entity>,
        joints: &HashMap<[usize; 2], Entity>,
        parents: &Query<&ChildOf>,
    ) -> Option<Skirt> {
        let net = Net::new(self)?;
        let mut own = Vec::new();
        for column in 0..self.points.len() {
            for row in 0..net.rows - 1 {
                own.push(*joints.get(&[column, row])?);
            }
        }
        let pelvis = *body.get("pelvis")?;
        let mut bones: Vec<(Entity, Option<usize>)> = Vec::new();
        let mut known: HashMap<Entity, usize> = HashMap::new();
        let mut find = |name: &str| {
            let bone = *body.get(name)?;
            let mut way = Vec::new();
            let mut at = bone;
            while at != pelvis && !known.contains_key(&at) {
                way.push(at);
                at = parents.get(at).ok()?.parent();
            }
            for bone in way.into_iter().rev() {
                let above = parents.get(bone).ok()?.parent();
                known.insert(bone, bones.len());
                bones.push((bone, known.get(&above).copied()));
            }
            known.get(&bone).copied()
        };
        let mut balls = Vec::new();
        for ball in &self.balls {
            let [from, to] = &ball.along;
            let bone = find(&ball.bone)?;
            balls.push(Leg {
                bone,
                at: ball.at,
                along: [find(from)?, find(to)?],
            });
        }
        Some(Skirt {
            kit,
            pelvis,
            bones,
            balls,
            joints: own,
            net,
            stood: None,
            going: Vec3::ZERO,
        })
    }
}

/// Lets the skirts fall on this frame's legs.
#[allow(clippy::type_complexity)]
pub(crate) fn sway(
    time: Res<Time>,
    mut skirts: Query<(&mut Skirt, &InheritedVisibility)>,
    parents: Query<&ChildOf>,
    places: Query<&GlobalTransform>,
    mut transforms: Query<&mut Transform>,
    mut bones: Local<Vec<Affine3A>>,
    mut legs: Local<Vec<Pusher>>,
) {
    let seconds = time.delta_secs();
    for (mut skirt, seen) in &mut skirts {
        if !seen.get() {
            // It hangs anew when it is seen again.
            skirt.net.points.clear();
            skirt.stood = None;
            continue;
        }
        let skirt = &mut *skirt;
        let own = |entity: Entity| transforms.get(entity).map(Transform::compute_affine);
        let mut pelvis = Affine3A::IDENTITY;
        let mut at = skirt.pelvis;
        while at != skirt.kit {
            let (Ok(here), Ok(above)) = (own(at), parents.get(at)) else {
                break;
            };
            pelvis = here * pelvis;
            at = above.parent();
        }
        bones.clear();
        for (bone, above) in &skirt.bones {
            let above = above.map_or(pelvis, |above| bones[above]);
            bones.push(above * own(*bone).unwrap_or_default());
        }
        legs.clear();
        legs.extend(skirt.balls.iter().map(|ball| {
            let [from, to] = ball.along.map(|bone| bones[bone].translation);
            Pusher {
                at: bones[ball.bone].transform_point3(ball.at),
                along: Vec3::from(to - from).normalize_or(Vec3::NEG_Y),
            }
        }));
        // How fast they go, in their own space, from where they were drawn.
        let mut jolt = Vec3::ZERO;
        if let Ok(place) = places.get(skirt.kit)
            && seconds > 1e-4
        {
            let stands = place.translation();
            let going = skirt
                .stood
                .map_or(Vec3::ZERO, |stood| (stands - stood) / seconds);
            let going = if going.length() > PLACED {
                Vec3::ZERO
            } else {
                place.rotation().inverse() * going
            };
            let going = skirt.going.lerp(going, 1.0 - (-12.0 * seconds).exp());
            jolt = going - skirt.going;
            (skirt.stood, skirt.going) = (Some(stands), going);
        }
        skirt.net.step(pelvis, &legs, seconds, skirt.going, jolt);
        for (joint, place) in skirt.joints.iter().zip(skirt.net.joints()) {
            if let Ok(mut transform) = transforms.get_mut(*joint) {
                *transform = place;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RADIUS: f32 = 0.08;

    /// Two halves of three columns and one leg on the left.
    fn net() -> Net {
        net_of(&[0.2, 1.5, 2.9, -0.2, -1.5, -2.9], 4, 9)
    }

    fn net_of(halves: &[f32], points: usize, balls: usize) -> Net {
        let column = |turn: f32| {
            let out = Vec3::new(turn.sin(), 0.0, turn.cos());
            let middle = Vec3::new(0.0, 1.0, -0.045);
            (0..points)
                .map(|row| middle + out * 0.2 + (Vec3::NEG_Y * 0.21 + out * 0.02) * row as f32)
                .collect()
        };
        let ball = |i: usize| Ball {
            bone: "thigh_l".into(),
            at: Vec3::ZERO,
            radius: RADIUS,
            along: ["thigh_l".into(), "calf_l".into()],
            square: i < 4,
        };
        let drape = Drape {
            points: halves.iter().map(|&turn| column(turn)).collect(),
            balls: (0..balls).map(ball).collect(),
            seam: vec![0.02],
            turn: Quat::IDENTITY,
            at: Vec3::Y,
        };
        Net::new(&drape).unwrap()
    }

    /// A stiff leg swung `angle` forward about the hip.
    fn leg(angle: f32) -> Vec<Pusher> {
        let along = Vec3::new(0.0, -angle.cos(), angle.sin());
        let hip = Vec3::new(0.1, 0.95, -0.03);
        (0..9)
            .map(|i| Pusher {
                at: hip + along * 0.1 * i as f32,
                along,
            })
            .collect()
    }

    fn step(net: &mut Net, angle: f32, seconds: f32) {
        let pelvis = Affine3A::from_translation(Vec3::Y);
        net.step(pelvis, &leg(angle), seconds, Vec3::ZERO, Vec3::ZERO);
    }

    #[test]
    fn no_leg_comes_through_the_cloth_however_fast_it_swings() {
        for seconds in [1.0 / 144.0, 1.0 / 60.0, 1.0 / 20.0, 0.2] {
            let mut net = net();
            let mut clock = 0.0_f32;
            while clock < 3.0 {
                let angle = (clock * 9.0).sin();
                step(&mut net, angle, seconds);
                for (column, points) in net.points.chunks(net.rows).enumerate() {
                    let ways = &net.ways[column * 9..][..9];
                    for (leg, way) in leg(angle).iter().zip(ways) {
                        let off = points[3] - leg.at;
                        let beside =
                            off.dot(way.side).abs() < BETWEEN && off.dot(way.along).abs() < 0.02;
                        assert!(
                            !beside || off.dot(way.out) > RADIUS - 0.02,
                            "column {column} at {clock}"
                        );
                    }
                }
                clock += seconds;
            }
        }
    }

    #[test]
    fn it_hangs_still_over_a_still_leg_and_keeps_its_length() {
        let mut net = net();
        for _ in 0..240 {
            step(&mut net, 0.0, 1.0 / 60.0);
        }
        let before = net.points.clone();
        step(&mut net, 0.0, 1.0 / 60.0);
        for (i, (now, was)) in net.points.iter().zip(&before).enumerate() {
            assert!(now.distance(*was) < 1e-3, "point {i}");
            if i % net.rows != 0 {
                let length = now.distance(net.points[i - 1]) / net.lengths[i - 1];
                assert!((0.9..1.15).contains(&length), "point {i}: {length}");
            }
        }
    }

    #[test]
    fn a_calf_kicked_up_behind_leaves_through_the_slit_and_the_hem_hangs() {
        // The left calf level behind her from the knee; the last of the left
        // half's columns stands right behind that leg.
        let pusher = |at, along| Pusher { at, along };
        let kicked: Vec<Pusher> = (0..9)
            .map(|i| match i {
                0..4 => pusher(Vec3::new(0.1, 0.95 - 0.1 * i as f32, -0.03), Vec3::NEG_Y),
                _ => pusher(
                    Vec3::new(0.1, 0.55, -0.03 - 0.1 * (i - 4) as f32),
                    Vec3::NEG_Z,
                ),
            })
            .collect();
        let mut net = net();
        for _ in 0..120 {
            let pelvis = Affine3A::from_translation(Vec3::Y);
            net.step(pelvis, &kicked, STEP, Vec3::ZERO, Vec3::ZERO);
        }
        let [knee, hem] = [2, 3].map(|row| net.points[2 * net.rows + row]);
        assert!(hem.x > 0.1 + RADIUS * 0.5, "beside the calf: {hem}");
        assert!(knee.y - hem.y > 0.12, "hanging: {knee} {hem}");
    }

    #[test]
    fn a_raised_thigh_does_not_lift_the_other_halfs_hem() {
        let mut net = net();
        let mut legs = leg(1.2);
        // The other leg stands; the balls come left leg first.
        legs.extend(leg(0.0).iter().map(|ball| Pusher {
            at: ball.at * Vec3::new(-1.0, 1.0, 1.0),
            along: ball.along,
        }));
        net.square = (0..18).map(|i| i % 9 < 4).collect();
        net.radii = vec![RADIUS; 18];
        for _ in 0..120 {
            let pelvis = Affine3A::from_translation(Vec3::Y);
            net.step(pelvis, &legs, STEP, Vec3::ZERO, Vec3::ZERO);
        }
        let front = &net.points[3 * net.rows..][..net.rows];
        // Thrown over the thigh, its first length would lean forward.
        assert!(front[0].y - front[1].y > 0.2, "hanging: {front:?}");
        assert!(front[3].x < 0.0, "on its own side: {front:?}");
    }

    #[test]
    fn a_pause_of_the_clock_moves_nothing() {
        let mut net = net();
        step(&mut net, 0.3, 1.0 / 60.0);
        let before = net.points.clone();
        step(&mut net, 0.3, 0.0);
        assert_eq!(net.points, before);
    }

    /// `cargo test --release -p arena-client drape_cost -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement"]
    fn drape_cost() {
        // as large as the Gravekeeper's coat
        let half = [0.14, 0.5, 0.95, 1.5, 2.05, 2.55, 3.02];
        let halves: Vec<f32> = half.iter().copied().chain(half.map(|turn| -turn)).collect();
        let mut net = net_of(&halves, 5, 38);
        let start = std::time::Instant::now();
        for i in 0..10_000 {
            let one = leg((i as f32 * 0.1).sin());
            let legs: Vec<Pusher> = one.iter().copied().cycle().take(38).collect();
            net.step(
                Affine3A::from_translation(Vec3::Y),
                &legs,
                1.0 / 60.0,
                Vec3::ZERO,
                Vec3::ZERO,
            );
        }
        println!(
            "{:?} a step of {} columns and 38 balls",
            start.elapsed() / 10_000,
            halves.len(),
        );
    }
}
