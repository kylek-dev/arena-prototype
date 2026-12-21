//! Movement abilities (ADR 0106): knockbacks, pulls, charges, leaps,
//! dashes, teleports and swaps.
//!
//! A **timed move** is a [`ForcedMotion`] on the unit that moves: each tick
//! (phase 1 of [`crate::arena::Arena::advance`], before walking) it goes a
//! step toward its goal along the ground, through `Layout::slide`, so walls
//! and pillars stop it and it never passes through them. A step that makes
//! less than half its progress (a body pressed into a wall or a pillar's
//! face) ends the move there; a glancing step slides along the face and the
//! move goes on. While it lasts the unit's own walking, jumping and fleeing
//! are ignored (as crowd control ignores them), and it counts as moving, so
//! a cast that cannot be cast while moving is interrupted. Knockbacks and
//! pulls move a target, charges, leaps and dashes the caster.
//!
//! A **teleport** is instant: the unit is placed at once. To a ground point
//! it lands on the cast's point (checked as open floor when cast); any
//! other place is the farthest point toward the wanted one that the walls
//! let it reach from an anchor (the caster, the target, or a diminished
//! teleport's full landing or start), found by [`travel`]: a teleport never
//! ends inside a wall or a pillar.
//!
//! This module holds the pure geometry and the state; the arena decides
//! who moves, diminishing returns and immunity, and emits the events.
//! Integer millimetres, no clocks.

use serde::Deserialize;

use crate::TICKS_PER_SECOND;
use crate::area::{UNIT, direction_to, facing_direction};
use crate::arena::{Displacement, MAX_GROUND_COORD, Position};
use crate::map::Layout;
use crate::spells::SpellId;

/// Longest timed move (engine limit, ADR 0106): a move is a moment, not a
/// state; the loader refuses longer ones.
pub const MAX_MOTION_MS: u32 = 3_000;
/// [`MAX_MOTION_MS`] in ticks.
pub const MAX_MOTION_TICKS: u32 = (MAX_MOTION_MS as u64 * TICKS_PER_SECOND / 1_000) as u32;
/// Fastest timed move (engine limit, ADR 0106), in millimetres per second:
/// a 20 m pull over 0.3 s is about 67 m/s. The loader refuses faster ones.
pub const MAX_MOTION_SPEED_MM_PER_S: u32 = 120_000;
/// [`MAX_MOTION_SPEED_MM_PER_S`] per tick: the longest step a timed move
/// takes. A client may treat a jump longer than this between two ticks as
/// a teleport.
pub const MAX_MOTION_STEP_MM: u32 = MAX_MOTION_SPEED_MM_PER_S / TICKS_PER_SECOND as u32;
/// Step length [`travel`] probes a teleport's path with: below a body's
/// radius, so no wall or pillar is skipped.
const TRAVEL_STEP_MM: i64 = 200;

/// Where a knockback pushes from (data `from`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum KnockFrom {
    /// Straight away from the caster.
    Caster,
    /// Straight away from the area's centre (the ground point, the zone's
    /// centre, the target of an `AroundTarget` area; the caster without
    /// an area).
    Centre,
    /// Along the caster's facing (a line's push).
    Facing,
}

/// Where a pull draws a unit (data `to`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum PullTo {
    /// Toward the caster, stopping `stop_mm` short of it.
    Caster,
    /// To the point `stop_mm` in front of the caster (along its facing).
    CasterFront,
    /// Toward the area's centre (as [`KnockFrom::Centre`]), stopping
    /// `stop_mm` short of it.
    Centre,
}

/// Which way a dash or a leap in the movement direction goes when the
/// caster is standing still (data `standing`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum Standing {
    /// Along its facing.
    #[default]
    Facing,
    /// Straight back from its facing.
    Backward,
}

/// Where a leap lands (data `to`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum LeapTo {
    /// The ground point it is cast at (a `Ground` ability).
    Point,
    /// `distance_mm` in the caster's movement direction this tick.
    Movement,
    /// The ability's target, following it and landing `stop_mm` short
    /// (ADR 0111: a companion's leap, Bowl Over and Stand Over).
    Target,
}

/// Where a self teleport puts the caster (data `to`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum TeleportTo {
    /// The ground point it is cast at (a `Ground` ability).
    Point,
    /// `distance_mm` along its facing, stopped by walls.
    Forward,
    /// `offset_mm` behind the target (opposite the target's facing),
    /// facing the target.
    BehindTarget,
    /// `offset_mm` from the target toward the caster (beside an ally).
    BesideTarget,
    /// `offset_mm` from the caster's companion toward the caster (ADR
    /// 0111): the ability's `relay` unit, which must stand.
    Companion,
    /// The newest anchor the ability's `anchor` rule finds (ADR 0117:
    /// Stepthrough); with none, `distance_mm` along its facing, stopped by
    /// walls (0: it stays).
    Anchor,
}
impl TeleportTo {
    /// Whether a teleport here turns the caster to face its target
    /// (`BehindTarget`, ADR 0106).
    pub fn faces_target(self) -> bool {
        self == Self::BehindTarget
    }
}

/// Where a `TeleportTarget` puts its target (data `to`, ADR 0117).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum TargetTo {
    /// `offset_mm` in front of the caster, as far as walls let it.
    #[default]
    Front,
    /// The newest anchor the ability's `anchor` rule finds (Misplace).
    Anchor,
}

/// How fast a timed move goes: a speed, or a fixed time for the whole
/// path whatever its length (the kits' "over 0.3 s").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pace {
    /// Millimetres per tick.
    Step(u32),
    /// Ticks for the whole path.
    Ticks(u32),
}
impl Pace {
    /// From data: exactly one of `speed_mm_per_s` and `duration_ms` (the
    /// loader checks).
    pub fn from_data(speed_mm_per_s: Option<u32>, duration_ms: Option<u32>) -> Self {
        match (speed_mm_per_s, duration_ms) {
            (_, Some(ms)) => Self::Ticks(crate::data::ticks(ms).max(1)),
            (Some(speed), None) => {
                Self::Step((speed / TICKS_PER_SECOND as u32).clamp(1, MAX_MOTION_STEP_MM))
            }
            (None, None) => Self::Step(MAX_MOTION_STEP_MM),
        }
    }

    /// The step and the ticks of a path `length` long: a speed takes as
    /// many ticks as it needs (at most [`MAX_MOTION_TICKS`]), a time its
    /// ticks with an even step.
    pub fn plan(self, length: u32) -> (u32, u32) {
        match self {
            Self::Step(step) => (
                step,
                length.div_ceil(step.max(1)).clamp(1, MAX_MOTION_TICKS),
            ),
            Self::Ticks(ticks) => {
                let ticks = ticks.clamp(1, MAX_MOTION_TICKS);
                (length.div_ceil(ticks).clamp(1, MAX_MOTION_STEP_MM), ticks)
            }
        }
    }
}

/// Where a charge, leap or dash takes its caster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfGoal {
    /// Its target, followed as it moves, stopping `stop_mm` short.
    Target { stop_mm: u32 },
    /// The ground point it was cast at.
    Point,
    /// `distance_mm` in its movement direction this tick (`standing` when
    /// it stands still).
    Movement {
        distance_mm: u32,
        standing: Standing,
    },
}

/// What a timed move goes toward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionGoal {
    /// A fixed point.
    Point(Position),
    /// A unit, followed as it moves (a charge), stopping `stop_mm` short.
    Unit { actor: usize, stop_mm: u32 },
}

/// A timed move in progress on a unit (ADR 0106): hashed, on the wire, and
/// carried by a restore, so a replay continues it exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForcedMotion {
    /// What moves it: a knockback or pull (from someone), or its own
    /// charge, leap or dash.
    pub kind: Displacement,
    /// The spell that moves it (for presentation).
    pub spell: SpellId,
    pub goal: MotionGoal,
    /// Millimetres per tick, `1..=MAX_MOTION_STEP_MM`.
    pub step_mm: u32,
    /// Ticks left, `1..=MAX_MOTION_TICKS`; it ends after the last.
    pub remaining_ticks: u32,
    /// Enemies cannot target the unit meanwhile (a dash's flight).
    pub untargetable: bool,
}
impl ForcedMotion {
    /// Whether the rules could hold it for a unit in a roster of
    /// `roster_len`: only a charge or a leap follows a unit, which is in the
    /// roster;
    /// its spell makes moves of its kind; only a leap or a dash makes its
    /// unit untargetable.
    pub fn is_valid(&self, roster_len: usize) -> bool {
        (1..=MAX_MOTION_STEP_MM).contains(&self.step_mm)
            && (1..=MAX_MOTION_TICKS).contains(&self.remaining_ticks)
            && match self.goal {
                MotionGoal::Point(point) => crate::arena::ground_point_in_bounds(point),
                // A charge, or a companion's leap at a unit (Bowl Over and
                // Stand Over, ADR 0111 amended), chases its target.
                MotionGoal::Unit { actor, stop_mm } => {
                    matches!(self.kind, Displacement::Charge | Displacement::Leap)
                        && actor < roster_len
                        && stop_mm <= crate::arena::MAX_GROUND_COORD as u32
                }
            }
            && !matches!(self.kind, Displacement::Teleport)
            && self.spell.spell().displaces(self.kind)
            && (!self.untargetable || matches!(self.kind, Displacement::Leap | Displacement::Dash))
    }
}

/// Distance between two points, in whole millimetres.
pub fn distance(a: Position, b: Position) -> u32 {
    (a.distance_squared(b).unsigned_abs())
        .isqrt()
        .min(u64::from(u32::MAX)) as u32
}

/// `from` moved `length` millimetres along `direction` (a unit vector
/// times [`UNIT`]), kept within the wire's bounds.
pub fn along(from: Position, direction: (i64, i64), length: i64) -> Position {
    let limit = i64::from(MAX_GROUND_COORD);
    let coord =
        |base: i32, d: i64| (i64::from(base) + d * length / UNIT).clamp(-limit, limit) as i32;
    Position {
        x: coord(from.x, direction.0),
        z: coord(from.z, direction.1),
    }
}

/// The direction straight back from `facing`.
pub fn backward(facing: u16) -> (i64, i64) {
    let (x, z) = facing_direction(facing);
    (-x, -z)
}

/// The direction of a ground step (a unit's walk this tick), if it moved.
pub fn heading(step: Position) -> Option<(i64, i64)> {
    direction_to(Position { x: 0, z: 0 }, step)
}

/// The point `length` from `origin` in `direction`, short of it if the
/// path is shorter.
pub fn toward(from: Position, to: Position, length: u32) -> Position {
    let full = distance(from, to);
    if full <= length {
        return to;
    }
    direction_to(from, to).map_or(from, |direction| along(from, direction, i64::from(length)))
}

/// The farthest point from `from` toward `to` that a body reaches along
/// the straight path, sliding along faces it grazes and stopping where a
/// wall or a pillar blocks it ([`Layout::slide`] in short steps): a
/// teleport's landing, never inside a wall. `from` itself when the first
/// step is blocked.
pub fn travel(layout: &Layout, from: Position, to: Position) -> Position {
    walk(layout, from, to).0
}

/// [`travel`], and whether a wall or a pillar cut the path short: the
/// straight path cut into pieces of at most [`TRAVEL_STEP_MM`], each
/// piece's step slid on its own from wherever the last one ended, stopping
/// at the first piece that makes less than half its way. Each piece asks
/// for the same step along the line (not for a fixed point on it), so a
/// body sliding along a face it meets at a glancing angle keeps going;
/// pressed in head-on, or nearly, it stops. Short pieces keep a long step
/// from tunnelling through a thin block or a narrow pillar, which one long
/// slide would only push out of if it landed inside.
fn walk(layout: &Layout, from: Position, to: Position) -> (Position, bool) {
    let total = i64::from(distance(from, to));
    if total == 0 {
        return (from, false);
    }
    let steps = (total + TRAVEL_STEP_MM - 1) / TRAVEL_STEP_MM;
    let on_line = |index: i64| Position {
        x: from.x + (i64::from(to.x - from.x) * index / steps) as i32,
        z: from.z + (i64::from(to.z - from.z) * index / steps) as i32,
    };
    let mut at = from;
    for index in 1..=steps {
        let (last, want) = (on_line(index - 1), on_line(index));
        let delta = Position {
            x: want.x - last.x,
            z: want.z - last.z,
        };
        let next = layout.slide(at, delta);
        if distance(at, next) * 2 < distance(Position { x: 0, z: 0 }, delta) {
            return (next, true);
        }
        at = next;
    }
    (at, false)
}

/// One tick of a timed move from `at` toward `goal` (already short of any
/// stop), at most `step_mm`, walked in short pieces as [`travel`] is:
/// where the body ends, and whether the move is over (it arrived, or a
/// wall or pillar blocked a piece).
pub fn advance(layout: &Layout, at: Position, goal: Position, step_mm: u32) -> (Position, bool) {
    let left = distance(at, goal);
    if left == 0 {
        return (at, true);
    }
    let length = left.min(step_mm);
    let (next, blocked) = walk(layout, at, toward(at, goal, length));
    (next, blocked || length == left)
}

/// The point short of a unit at `unit` by `stop_mm`, on the line from
/// `from` (a charge's goal this tick); `from` itself once within it.
pub fn short_of(from: Position, unit: Position, stop_mm: u32) -> Position {
    let full = distance(from, unit);
    if full <= stop_mm {
        return from;
    }
    toward(from, unit, full - stop_mm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::fixture;

    fn at(x: i32, z: i32) -> Position {
        Position { x, z }
    }

    #[test]
    fn travel_stops_at_pillars_and_walls_never_inside_them() {
        let layout = fixture();
        // Straight into the pillar at (21 m, 15 m): stops at its face.
        let landed = travel(&layout, at(10_000, 15_000), at(30_000, 15_000));
        assert!(layout.walkable(landed), "{landed:?}");
        assert!(landed.x < 21_000 - 4_000, "{landed:?}");
        // Out through the east wall: stops inside the floor.
        let landed = travel(&layout, at(50_000, 0), at(80_000, 0));
        assert!(layout.walkable(landed));
        assert!(landed.x <= 54_000 - crate::arena::BODY_RADIUS);
        // Open floor: all the way.
        assert_eq!(travel(&layout, at(0, 0), at(5_000, 0)), at(5_000, 0));
    }

    #[test]
    fn a_timed_step_ends_at_arrival_or_when_blocked() {
        let layout = fixture();
        let (next, done) = advance(&layout, at(0, 0), at(10_000, 0), 1_000);
        assert_eq!((next, done), (at(1_000, 0), false));
        let (next, done) = advance(&layout, at(9_500, 0), at(10_000, 0), 1_000);
        assert_eq!((next, done), (at(10_000, 0), true));
        // Against the east wall: no progress, over.
        let edge = 54_000 - crate::arena::BODY_RADIUS;
        let (next, done) = advance(&layout, at(edge, 0), at(edge + 5_000, 0), 1_000);
        assert!(done);
        assert_eq!(next.x, edge);
    }

    /// The fixture floor with one thin obstacle across the x axis at 5 m:
    /// a 650 mm block (a hub wall's thickness) or a 1 m pillar.
    fn obstacle(thin_block: bool) -> Layout {
        let mut layout = fixture();
        if thin_block {
            layout
                .blocks
                .push(crate::map::Block::tall(crate::map::Rect {
                    min: at(5_000, -3_000),
                    max: at(5_650, 3_000),
                }));
        } else {
            layout.pillars.push(crate::map::Pillar {
                center: at(5_500, 0),
                half_x: 500,
                half_z: 500,
            });
        }
        layout
    }

    #[test]
    fn fast_steps_never_tunnel_through_thin_obstacles() {
        for (thin_block, step) in [(true, 2_000), (false, 4_000), (true, 4_000), (false, 2_000)] {
            let layout = obstacle(thin_block);
            let goal = at(12_000, 0);
            let mut here = at(0, 0);
            let mut done = false;
            for _ in 0..10 {
                if done {
                    break;
                }
                (here, done) = advance(&layout, here, goal, step);
            }
            assert!(done, "{thin_block} {step}");
            assert!(
                here.x <= 5_000 - crate::arena::BODY_RADIUS + 1 && here.x >= 4_000,
                "stopped on the near side: {thin_block} {step} {here:?}"
            );
            assert!(layout.walkable(here));
            // A teleport's path (and a dash's, which advances) stops there too.
            let landed = travel(&layout, at(0, 0), goal);
            assert!(landed.x < 5_000, "{thin_block} {landed:?}");
        }
    }

    #[test]
    fn a_glancing_move_slides_along_a_wall_and_a_head_on_one_stops() {
        let layout = fixture();
        let edge = 54_000 - crate::arena::BODY_RADIUS;
        // 6 m at 20° to the east wall, starting 500 mm from it: the wall
        // takes the sideways part, the move keeps most of its length.
        let start = at(edge - 500, 0);
        let goal = at(edge - 500 + 2_052, 5_638);
        let mut here = start;
        let mut done = false;
        for _ in 0..20 {
            if done {
                break;
            }
            (here, done) = advance(&layout, here, goal, 1_000);
        }
        assert!(done);
        assert_eq!(here.x, edge);
        assert!(here.z >= 5_000, "slid only {here:?}");
        // A teleport's path slides the same way.
        assert!(travel(&layout, start, goal).z >= 5_000);
        // Head-on it stops at the face.
        let (next, done) = advance(&layout, at(edge - 500, 0), at(edge + 3_000, 300), 2_000);
        assert!(done);
        assert_eq!(next.x, edge);
        assert!(next.z.abs() < 200, "{next:?}");
    }

    #[test]
    fn paces_plan_steps_and_ticks_within_the_limits() {
        assert_eq!(Pace::from_data(Some(30_000), None), Pace::Step(1_000));
        assert_eq!(Pace::Step(1_000).plan(5_000), (1_000, 5));
        assert_eq!(Pace::Step(1_000).plan(5_001), (1_000, 6));
        // A time takes its ticks whatever the length.
        assert_eq!(Pace::from_data(None, Some(300)), Pace::Ticks(9));
        assert_eq!(Pace::Ticks(9).plan(18_000), (2_000, 9));
        assert_eq!(Pace::Ticks(9).plan(0), (1, 9));
        // Never past the engine limits.
        assert_eq!(Pace::Step(1).plan(u32::MAX).1, MAX_MOTION_TICKS);
        assert_eq!(Pace::Ticks(1).plan(u32::MAX).0, MAX_MOTION_STEP_MM);
    }

    #[test]
    fn short_of_stops_before_the_unit() {
        assert_eq!(short_of(at(0, 0), at(10_000, 0), 1_500), at(8_500, 0));
        assert_eq!(short_of(at(9_000, 0), at(10_000, 0), 1_500), at(9_000, 0));
    }
}
