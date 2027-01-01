//! Area effects (ADR 0100): which units an area ability reaches.
//!
//! An area is a property of an ability (`area` in its data, `docs/ABILITIES.md`
//! §3.2): a shape, the side it affects, a target cap and an order. When the
//! spell resolves, the arena lists the units that may be picked (alive, on
//! the affected side, passing the area's filters) and [`select`] keeps those
//! inside the shape and in sight of its centre, orders them, and stops at the
//! cap. Each effect of the spell then applies to each picked unit.
//!
//! Everything is integer millimetres and binary angles (65536 per turn), so
//! every machine picks the same units: directions are unit vectors scaled by
//! [`UNIT`] from a fixed-point sine ([`sin_cos`]), and every test compares
//! squares in `i128`, never rounding a distance. A unit is a point (its
//! position), as for spell ranges; a unit exactly on an edge is inside.

use serde::Deserialize;

use crate::arena::Position;
use crate::spells::SpellCondition;

/// The length of a direction vector: directions are unit vectors times this.
pub const UNIT: i64 = 1 << 14;

/// Whose units an area reaches, seen from its caster.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum Side {
    /// The caster's enemies.
    Enemies,
    /// The caster's allies, the caster included.
    Allies,
    /// Everyone but nobody twice (only effects that neither harm nor heal).
    Both,
}

/// Which way a cone or a line points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum Aim {
    /// The caster's facing as the spell resolves.
    Facing,
    /// From the caster toward its target (the facing if they stand on one
    /// spot).
    Target,
}

/// Which units of those inside an area come first when it holds more than
/// its cap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum Order {
    /// Nearest to the area's centre first (the template's rule; the
    /// default).
    #[default]
    Nearest,
    /// Lowest health fraction first, then nearest (a heal that finds the
    /// most hurt ally, M12).
    LowestHealth,
}

/// Where a circle sits.
///
/// Around another unit (a summon or a companion, ADR 0111): that unit's
/// position becomes [`Placement::centre`] and the shape is a circle, so the
/// selection here needs no change; only the arena resolves the centre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Centre {
    /// Around the caster (a nova, a pulse).
    Caster,
    /// Around the spell's target, which comes first when it qualifies.
    Target,
    /// Around the ground point the cast names (ADR 0101): no unit comes
    /// first.
    Point,
    /// Around one of the caster's living summons of `kind`, the one
    /// nearest the target (ADR 0111: Carrion Bloom), which the arena picks
    /// as the cast lands; with `consume` it is spent as the area acts. A
    /// telegraph or zone follows it and ends if it falls.
    Summon {
        kind: crate::spells::SummonId,
        consume: bool,
    },
    /// Around each anchor the ability's `anchor` rule finds (ADR 0117:
    /// Seam Collapse), placed by the arena one anchor at a time; a unit
    /// near two counts once, by the nearest. With a delay the anchors
    /// flare instead of a marker.
    Anchors,
}

/// An area's shape, in millimetres and binary angles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// Units within `radius` of the centre.
    Circle { centre: Centre, radius: u32 },
    /// Units within `radius` of the caster and at most `half_angle` either
    /// side of the aim (at most a quarter turn, a half-plane).
    Cone {
        radius: u32,
        half_angle: u16,
        aim: Aim,
    },
    /// Units in the `length` × `width` rectangle that starts at the caster
    /// and runs along the aim, `width / 2` either side of its middle.
    Line { length: u32, width: u32, aim: Aim },
    /// The target, then each next link the unit nearest the last within
    /// `jump_radius`, never one already hit, until the cap.
    Chain { jump_radius: u32 },
}

/// An ability's area: what it reaches and how many.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Area {
    pub shape: Shape,
    pub affects: Side,
    /// Most units it affects (validation keeps it within `area_caps`).
    pub max_targets: u8,
    pub order: Order,
    /// Conditions each unit must meet, read with the unit as the target
    /// (ADR 0098 conditions; "carries the caster's debuff").
    pub filters: Vec<SpellCondition>,
    /// A telegraph's delay (ADR 0102): the area acts this many ticks after
    /// the cast lands; 0 acts at once.
    pub delay_ticks: u32,
    /// The last ticks of the delay a marker shows as about to act.
    pub warn_ticks: u32,
    /// The lasting zone the area leaves once it has acted (ADR 0102).
    pub zone: Option<crate::zones::Zone>,
}
impl Area {
    /// Whether it leaves a marker or a zone on the ground (ADR 0102).
    pub const fn lingers(&self) -> bool {
        (self.delay_ticks > 0 && !self.around_anchors()) || self.zone.is_some()
    }

    /// Whether it acts around the caster's anchors (ADR 0117).
    pub const fn around_anchors(&self) -> bool {
        matches!(
            self.shape,
            Shape::Circle {
                centre: Centre::Anchors,
                ..
            }
        )
    }
}

/// A unit an area may pick: alive, on the affected side and passing the
/// filters (the arena checks those).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub actor: usize,
    pub position: Position,
    pub health: u32,
    pub max_health: u32,
}

/// Where an area lies as its spell resolves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    /// The caster's position: the apex of a cone, the start of a line.
    pub origin: Position,
    /// A circle's centre (the caster, the target or the ground point).
    pub centre: Position,
    /// A cone's or line's direction, a unit vector times [`UNIT`] (x, z).
    pub direction: (i64, i64),
    /// A unit that comes first when it qualifies: the target of a circle
    /// around it and the first link of a chain.
    pub first: Option<usize>,
    /// A unit it never picks: the one a circle around a unit is centred on
    /// (ADR 0111).
    pub excluded: Option<usize>,
}

/// The units `area` picks at `at` from `candidates` (in any order), in the
/// order its effects apply: inside the shape, in sight of where it starts
/// (`sight(from, to)`), ordered by [`Order`] (the [`Placement::first`] unit
/// before all), ties to the nearer then the lower actor index, at most
/// `max_targets`.
pub fn select(
    area: &Area,
    at: &Placement,
    candidates: &[Candidate],
    sight: impl Fn(Position, Position) -> bool,
) -> Vec<usize> {
    select_up_to(area, at, candidates, sight, usize::from(area.max_targets))
}

/// [`select`] with a cap of `max` instead of the area's: every unit inside
/// in order with `usize::MAX` (a zone choosing its slot holders, ADR 0102).
pub fn select_up_to(
    area: &Area,
    at: &Placement,
    candidates: &[Candidate],
    sight: impl Fn(Position, Position) -> bool,
    max: usize,
) -> Vec<usize> {
    if let Shape::Chain { jump_radius } = area.shape {
        return chain(jump_radius, max, at, candidates, sight);
    }
    let from = match area.shape {
        Shape::Circle { .. } => at.centre,
        _ => at.origin,
    };
    let mut inside: Vec<&Candidate> = candidates
        .iter()
        .filter(|unit| {
            Some(unit.actor) != at.excluded
                && contains(&area.shape, at, unit.position)
                && sight(from, unit.position)
        })
        .collect();
    inside.sort_by(|a, b| {
        let first = |unit: &Candidate| Some(unit.actor) != at.first;
        let distance = |unit: &Candidate| distance_squared(from, unit.position);
        first(a)
            .cmp(&first(b))
            .then_with(|| match area.order {
                Order::Nearest => std::cmp::Ordering::Equal,
                Order::LowestHealth => health_order(a, b),
            })
            .then_with(|| distance(a).cmp(&distance(b)))
            .then_with(|| a.actor.cmp(&b.actor))
    });
    inside
        .into_iter()
        .take(max)
        .map(|unit| unit.actor)
        .collect()
}

/// Lower health fraction first, compared exactly (cross-multiplied).
fn health_order(a: &Candidate, b: &Candidate) -> std::cmp::Ordering {
    let left = u64::from(a.health) * u64::from(b.max_health);
    let right = u64::from(b.health) * u64::from(a.max_health);
    left.cmp(&right)
}

/// A chain: the first unit, then each time the nearest unit not yet hit
/// within `jump_radius` of the last one and in sight of it (ties to the
/// lower actor), until `max` or no unit is left in reach. Nothing when the
/// first unit does not qualify.
fn chain(
    jump_radius: u32,
    max: usize,
    at: &Placement,
    candidates: &[Candidate],
    sight: impl Fn(Position, Position) -> bool,
) -> Vec<usize> {
    let Some(mut last) = at
        .first
        .and_then(|first| candidates.iter().find(|unit| unit.actor == first))
    else {
        return Vec::new();
    };
    let reach = i128::from(jump_radius).pow(2);
    let mut picked = vec![last.actor];
    while picked.len() < max {
        let next = candidates
            .iter()
            .filter(|unit| !picked.contains(&unit.actor))
            .filter(|unit| distance_squared(last.position, unit.position) <= reach)
            .filter(|unit| sight(last.position, unit.position))
            .min_by_key(|unit| (distance_squared(last.position, unit.position), unit.actor));
        let Some(next) = next else {
            break;
        };
        picked.push(next.actor);
        last = next;
    }
    picked
}

/// Whether `point` lies inside `shape` placed at `at`: a point on the edge
/// is inside, within the rounding of the fixed-point direction (about
/// 1/16384 of a distance across a diagonal) and of the cone's half angle
/// (about 0.005°). Never true for a chain, which has no fixed shape.
pub(crate) fn contains(shape: &Shape, at: &Placement, point: Position) -> bool {
    match *shape {
        Shape::Circle { radius, .. } => {
            distance_squared(at.centre, point) <= i128::from(radius).pow(2)
        }
        Shape::Cone {
            radius, half_angle, ..
        } => {
            distance_squared(at.origin, point) <= i128::from(radius).pow(2)
                && within_angle(at.origin, at.direction, point, half_angle)
        }
        Shape::Line { length, width, .. } => {
            let (vx, vz) = offset(at.origin, point);
            let (dx, dz) = (i128::from(at.direction.0), i128::from(at.direction.1));
            // Along the line and across it, both times UNIT.
            let along = vx * dx + vz * dz;
            let across = (dx * vz - dz * vx).abs();
            along >= 0
                && along <= i128::from(length) * i128::from(UNIT)
                && 2 * across <= i128::from(width) * i128::from(UNIT)
        }
        // A chain has no fixed shape: [`chain`] follows its links.
        Shape::Chain { .. } => false,
    }
}

fn offset(from: Position, to: Position) -> (i128, i128) {
    (
        i128::from(to.x) - i128::from(from.x),
        i128::from(to.z) - i128::from(from.z),
    )
}

fn distance_squared(a: Position, b: Position) -> i128 {
    let (x, z) = offset(a, b);
    x * x + z * z
}

/// A quarter turn in binary units: the half angle of a front (or rear)
/// half (ADR 0104).
pub const QUARTER_TURN: u16 = 1 << 14;

/// Whether `point` lies within `half_angle` (at most a quarter turn) either
/// side of where a unit at `origin` facing `facing` looks (ADR 0104): the
/// cone test without a radius. A point on the edge, or on `origin` itself,
/// is inside.
pub fn in_arc(origin: Position, facing: u16, point: Position, half_angle: u16) -> bool {
    within_angle(
        origin,
        facing_direction(facing),
        point,
        half_angle.min(QUARTER_TURN),
    )
}

/// Whether `point` lies within `half_angle` (at most a quarter turn) either
/// side of `direction` (a unit vector times [`UNIT`]) from `origin`: the
/// angle test of a cone and of a facing arc. A point on the edge, or on
/// `origin` itself, is inside. The angle is at most `half_angle` exactly
/// when v·d ≥ |v| cos(half_angle) |d|; both sides are squared (the cosine
/// of at most a quarter turn is never negative).
fn within_angle(origin: Position, direction: (i64, i64), point: Position, half_angle: u16) -> bool {
    let (vx, vz) = offset(origin, point);
    let dot = vx * i128::from(direction.0) + vz * i128::from(direction.1);
    let cos = i128::from(sin_cos(half_angle).1);
    dot >= 0 && dot * dot >= distance_squared(origin, point) * cos * cos
}

/// Whether `point` is in the front half of a unit at `origin` facing
/// `facing` (a frontal parry, ADR 0104): its front 180°, the side line
/// included.
pub fn in_front(origin: Position, facing: u16, point: Position) -> bool {
    in_arc(origin, facing, point, QUARTER_TURN)
}

/// Whether `point` is behind a unit at `origin` facing `facing`: its rear
/// 180°, the side line excluded (so every point is in front or behind,
/// never both). For "behind the target" (slice 1.11).
pub fn behind(origin: Position, facing: u16, point: Position) -> bool {
    !in_front(origin, facing, point)
}

/// The direction a fighter facing `facing` looks (0 faces −Z, angles grow
/// counter-clockwise from above: it looks along (−sin θ, −cos θ)), as a unit
/// vector times [`UNIT`].
pub fn facing_direction(facing: u16) -> (i64, i64) {
    let (sin, cos) = sin_cos(facing);
    (-sin, -cos)
}

/// The direction from `from` to `to` as a unit vector times [`UNIT`], or
/// `None` when they are the same point.
pub fn direction_to(from: Position, to: Position) -> Option<(i64, i64)> {
    let (x, z) = offset(from, to);
    // |v| × UNIT, so short vectors keep their precision: d = v × UNIT² /
    // (|v| × UNIT). Offsets of i32 positions keep every product in range.
    let unit = i128::from(UNIT);
    let length = ((x * x + z * z) as u128 * (unit * unit) as u128).isqrt() as i128;
    (length > 0).then(|| {
        (
            (x * unit * unit / length) as i64,
            (z * unit * unit / length) as i64,
        )
    })
}

/// A cone's half angle in binary units for its full `degrees` (1–180),
/// rounded to the nearest unit (about 0.0055°): `degrees × 65536 / 720`.
pub const fn half_angle_from_degrees(degrees: u32) -> u16 {
    ((degrees as u64 * 65_536 + 360) / 720) as u16
}

/// π in Q32 fixed point (round(π × 2³²)).
const PI_Q32: i128 = 13_493_037_705;
const ONE_Q32: i128 = 1 << 32;

/// The sine and cosine of a binary angle (65536 per turn), times [`UNIT`],
/// rounded: within one unit of the true value. Integers only: the angle is
/// folded into the first octant and both series are summed in Q32 to the
/// x⁷ and x⁸ terms (error below 4 × 10⁻⁷ there), so every machine gets the
/// same numbers.
pub fn sin_cos(angle: u16) -> (i64, i64) {
    const OCTANT: u16 = 1 << 13;
    let octant = angle / OCTANT;
    let within = angle % OCTANT;
    // Odd octants count back from their far edge.
    let folded = if octant % 2 == 1 {
        OCTANT - within
    } else {
        within
    };
    let (s, c) = first_octant(folded);
    match octant {
        0 => (s, c),
        1 => (c, s),
        2 => (c, -s),
        3 => (s, -c),
        4 => (-s, -c),
        5 => (-c, -s),
        6 => (-c, s),
        _ => (-s, c),
    }
}

/// Sine and cosine of `angle` from 0 to 8192 (an eighth of a turn), times
/// [`UNIT`].
fn first_octant(angle: u16) -> (i64, i64) {
    // x in radians, Q32.
    let x = i128::from(angle) * PI_Q32 / 32_768;
    let x2 = x * x / ONE_Q32;
    let step = |t: i128, divisor: i128| ONE_Q32 - x2 * t / ONE_Q32 / divisor;
    // sin x = x(1 − x²/6(1 − x²/20(1 − x²/42)))
    let sin = x * step(step(step(ONE_Q32, 42), 20), 6) / ONE_Q32;
    // cos x = 1 − x²/2(1 − x²/12(1 − x²/30(1 − x²/56)))
    let cos = step(step(step(step(ONE_Q32, 56), 30), 12), 2);
    let scale = |value: i128| ((value * i128::from(UNIT) + ONE_Q32 / 2) / ONE_Q32) as i64;
    (scale(sin), scale(cos))
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(x: i32, z: i32) -> Position {
        Position { x, z }
    }

    fn unit(actor: usize, position: Position) -> Candidate {
        Candidate {
            actor,
            position,
            health: 100,
            max_health: 100,
        }
    }

    fn area(shape: Shape, max_targets: u8) -> Area {
        Area {
            shape,
            affects: Side::Enemies,
            max_targets,
            order: Order::Nearest,
            filters: Vec::new(),
            delay_ticks: 0,
            warn_ticks: 0,
            zone: None,
        }
    }

    fn placed(origin: Position, direction: (i64, i64)) -> Placement {
        Placement {
            origin,
            centre: origin,
            direction,
            first: None,
            excluded: None,
        }
    }

    const EAST: (i64, i64) = (UNIT, 0);

    fn clear(_: Position, _: Position) -> bool {
        true
    }

    #[test]
    fn sine_and_cosine_are_exact_at_the_octants_and_close_everywhere() {
        let u = UNIT;
        let h = 11_585; // round(UNIT / √2)
        let expected = [
            (0, (0, u)),
            (8_192, (h, h)),
            (16_384, (u, 0)),
            (24_576, (h, -h)),
            (32_768, (0, -u)),
            (40_960, (-h, -h)),
            (49_152, (-u, 0)),
            (57_344, (-h, h)),
        ];
        for (angle, values) in expected {
            assert_eq!(sin_cos(angle), values, "angle {angle}");
        }
        // Everywhere the vector has length UNIT within rounding, and the
        // sine rises through the first quarter.
        let mut last = -1;
        for angle in (0..=u16::MAX).step_by(7) {
            let (s, c) = sin_cos(angle);
            let length = s * s + c * c;
            assert!((length - u * u).abs() <= 2 * u, "angle {angle}: {s}, {c}");
            if angle <= 16_384 {
                assert!(s >= last, "sine falls at {angle}");
                last = s;
            }
        }
        // 60° is 10923 units (rounded): cos is a half.
        assert_eq!(half_angle_from_degrees(120), 10_923);
        assert_eq!(sin_cos(10_923).1, 8_192);
        assert_eq!(half_angle_from_degrees(180), 16_384);
        assert_eq!(half_angle_from_degrees(90), 8_192);
    }

    #[test]
    fn facing_and_target_directions_follow_the_arena_convention() {
        // Facing 0 looks along −Z, a quarter turn along −X, three along +X.
        assert_eq!(facing_direction(0), (0, -UNIT));
        assert_eq!(facing_direction(16_384), (-UNIT, 0));
        assert_eq!(facing_direction(49_152), (UNIT, 0));
        assert_eq!(direction_to(at(0, 0), at(5_000, 0)), Some(EAST));
        assert_eq!(direction_to(at(0, 0), at(0, -3)), Some((0, -UNIT)));
        assert_eq!(direction_to(at(7, 7), at(7, 7)), None);
        // Far apart points do not overflow.
        let far = direction_to(at(i32::MIN, i32::MIN), at(i32::MAX, i32::MAX)).unwrap();
        assert_eq!(far, (11_585, 11_585));
    }

    #[test]
    fn a_circle_includes_its_edge_and_nothing_beyond() {
        let circle = area(
            Shape::Circle {
                centre: Centre::Caster,
                radius: 5_000,
            },
            3,
        );
        let units = [
            unit(1, at(5_000, 0)),
            unit(3, at(3_000, 4_000)),
            unit(5, at(5_001, 0)),
            unit(7, at(3_000, 4_001)),
        ];
        let picked = select(&circle, &placed(at(0, 0), EAST), &units, clear);
        // Both on the edge, same distance: the lower actor first.
        assert_eq!(picked, [1, 3]);
    }

    #[test]
    fn caps_keep_the_nearest_and_break_ties_by_actor() {
        let circle = area(
            Shape::Circle {
                centre: Centre::Caster,
                radius: 10_000,
            },
            3,
        );
        // Listed out of order: the order picked never depends on it.
        let units = [
            unit(9, at(4_000, 0)),
            unit(7, at(0, 2_000)),
            unit(5, at(-2_000, 0)),
            unit(3, at(1_000, 0)),
            unit(1, at(0, -4_000)),
        ];
        let picked = select(&circle, &placed(at(0, 0), EAST), &units, clear);
        assert_eq!(picked, [3, 5, 7]);
        let mut reversed = units;
        reversed.reverse();
        assert_eq!(
            select(&circle, &placed(at(0, 0), EAST), &reversed, clear),
            picked
        );
        // A cap of one keeps only the nearest; ties at 4 m go to actor 1.
        let one = area(circle.shape, 1);
        let far = [units[0], units[4]];
        assert_eq!(select(&one, &placed(at(0, 0), EAST), &far, clear), [1]);
    }

    #[test]
    fn the_target_of_a_circle_around_it_comes_first() {
        let circle = area(
            Shape::Circle {
                centre: Centre::Target,
                radius: 3_000,
            },
            2,
        );
        let at_target = Placement {
            origin: at(-10_000, 0),
            centre: at(0, 0),
            direction: EAST,
            first: Some(5),
            excluded: None,
        };
        // Actor 3 stands on the target's spot, but the target comes first.
        let units = [unit(3, at(0, 0)), unit(5, at(0, 0)), unit(7, at(1_000, 0))];
        assert_eq!(select(&circle, &at_target, &units, clear), [5, 3]);
    }

    #[test]
    fn units_out_of_sight_of_the_centre_are_left_out() {
        let circle = area(
            Shape::Circle {
                centre: Centre::Caster,
                radius: 10_000,
            },
            3,
        );
        // A wall along x = 2 m hides everything beyond it from the centre.
        let wall = |from: Position, to: Position| (from.x < 2_000) == (to.x < 2_000);
        let units = [unit(1, at(3_000, 0)), unit(3, at(-3_000, 0))];
        assert_eq!(select(&circle, &placed(at(0, 0), EAST), &units, wall), [3]);
    }

    #[test]
    fn a_cone_reaches_its_radius_and_angle_and_not_behind() {
        // 90°: 45° either side of east.
        let cone = area(
            Shape::Cone {
                radius: 10_000,
                half_angle: half_angle_from_degrees(90),
                aim: Aim::Facing,
            },
            8,
        );
        let units = [
            unit(1, at(10_000, 0)),      // on the radius, dead ahead
            unit(3, at(5_000, 4_800)),   // 43.8°: inside
            unit(5, at(5_000, 5_200)),   // 46.1°: outside the angle
            unit(7, at(10_001, 0)),      // past the radius
            unit(9, at(-3_000, 0)),      // behind
            unit(11, at(4_000, -3_900)), // 44.3° the other side
            unit(13, at(0, 0)),          // at the apex
        ];
        let picked = select(&cone, &placed(at(0, 0), EAST), &units, clear);
        assert_eq!(picked, [13, 11, 3, 1]);
        // A cone of 180° is the half-plane ahead, edge included.
        let wide = area(
            Shape::Cone {
                radius: 10_000,
                half_angle: half_angle_from_degrees(180),
                aim: Aim::Facing,
            },
            8,
        );
        let side = [unit(1, at(0, 5_000)), unit(3, at(-1, 5_000))];
        assert_eq!(select(&wide, &placed(at(0, 0), EAST), &side, clear), [1]);
    }

    #[test]
    fn the_front_half_and_behind_split_every_point() {
        let origin = at(0, 0);
        // Facing 0 looks toward -z.
        for (point, front) in [
            (at(0, -5_000), true),
            (at(3_000, -100), true),
            // The side line counts as in front; so does the unit's own spot.
            (at(5_000, 0), true),
            (at(-5_000, 0), true),
            (origin, true),
            (at(0, 5_000), false),
            (at(-3_000, 100), false),
        ] {
            assert_eq!(in_front(origin, 0, point), front, "{point:?}");
            assert_eq!(behind(origin, 0, point), !front, "{point:?}");
        }
        // Half a turn flips them.
        assert!(in_front(origin, 1 << 15, at(0, 5_000)));
        assert!(behind(origin, 1 << 15, at(0, -5_000)));
        // A 90° arc: 45° either side of the facing.
        let narrow = half_angle_from_degrees(90);
        assert!(in_arc(origin, 0, at(1_000, -1_100), narrow));
        assert!(!in_arc(origin, 0, at(1_100, -1_000), narrow));
        // Never wider than the front half.
        assert!(!in_arc(origin, 0, at(0, 5_000), u16::MAX));
    }

    #[test]
    fn a_line_has_a_length_and_a_width_edge() {
        let line = area(
            Shape::Line {
                length: 18_000,
                width: 4_000,
                aim: Aim::Facing,
            },
            8,
        );
        let units = [
            unit(1, at(18_000, 2_000)), // far corner, on both edges
            unit(3, at(9_000, -2_000)), // on the width edge
            unit(5, at(9_000, 2_001)),  // just outside the width
            unit(7, at(18_001, 0)),     // past the end
            unit(9, at(-1, 0)),         // behind the caster
            unit(11, at(1_000, 0)),
        ];
        let picked = select(&line, &placed(at(0, 0), EAST), &units, clear);
        assert_eq!(picked, [11, 3, 1]);
        // Pointing north-east, a unit on the diagonal is in it.
        let diagonal = direction_to(at(0, 0), at(1, 1)).unwrap();
        let on = [unit(1, at(10_000, 10_000)), unit(3, at(10_000, 0))];
        assert_eq!(select(&line, &placed(at(0, 0), diagonal), &on, clear), [1]);
        // A line that hits only the first unit is a cap of one.
        let first = area(line.shape, 1);
        assert_eq!(select(&first, &placed(at(0, 0), EAST), &units, clear), [11]);
    }

    #[test]
    fn a_chain_jumps_to_the_nearest_new_unit_and_stops_at_the_cap() {
        let chain = area(Shape::Chain { jump_radius: 5_000 }, 3);
        let start = Placement {
            origin: at(-20_000, 0),
            centre: at(0, 0),
            direction: EAST,
            first: Some(1),
            excluded: None,
        };
        let units = [
            unit(1, at(0, 0)),
            unit(3, at(4_000, 0)), // first jump: nearest to 1
            unit(5, at(-4_500, 0)),
            unit(7, at(8_000, 0)), // 4 m from 3: the second jump
            unit(9, at(12_000, 0)),
        ];
        assert_eq!(select(&chain, &start, &units, clear), [1, 3, 7]);
        // Never back to a unit already hit: from 7 only 9 is new in reach.
        let long = area(Shape::Chain { jump_radius: 5_000 }, 8);
        assert_eq!(select(&long, &start, &units, clear), [1, 3, 7, 9]);
        // Out of reach or out of sight ends it; a first unit that does not
        // qualify starts nothing.
        let walled = |from: Position, to: Position| (from.x < 6_000) == (to.x < 6_000);
        assert_eq!(select(&long, &start, &units, walled), [1, 3]);
        let missing = Placement {
            first: Some(99),
            ..start
        };
        assert!(select(&long, &missing, &units, clear).is_empty());
    }

    #[test]
    fn lowest_health_picks_the_most_hurt_then_the_nearest() {
        let pick = Area {
            order: Order::LowestHealth,
            ..area(
                Shape::Circle {
                    centre: Centre::Caster,
                    radius: 12_000,
                },
                2,
            )
        };
        let hurt = |actor, position, health, max_health| Candidate {
            actor,
            position,
            health,
            max_health,
        };
        let units = [
            hurt(0, at(0, 0), 30_000, 30_000),
            hurt(2, at(3_000, 0), 15_000, 30_000), // 50%
            hurt(4, at(2_000, 0), 10_000, 20_000), // 50%, nearer
            hurt(6, at(1_000, 0), 9_000, 10_000),  // 90%
            hurt(8, at(13_000, 0), 1, 30_000),     // out of reach
        ];
        assert_eq!(
            select(&pick, &placed(at(0, 0), EAST), &units, clear),
            [4, 2]
        );
    }
}
