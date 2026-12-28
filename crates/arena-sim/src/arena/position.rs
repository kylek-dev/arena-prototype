//! Places on the arena floor: [`Position`], the bounds of a ground point,
//! facing, and the recent positions lag compensation rewinds to.

use super::*;

const POSITION_HISTORY_LEN: usize = MAX_LAG_COMP_TICKS as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub x: i32,
    pub z: i32,
}

impl Position {
    pub fn distance_squared(self, other: Self) -> i64 {
        let x = i64::from(self.x) - i64::from(other.x);
        let z = i64::from(self.z) - i64::from(other.z);
        x * x + z * z
    }
}

/// Farthest a ground point may lie from the origin on either axis (mm,
/// ADR 0101): 1 km, far beyond any map the layout validator accepts (a
/// floor at most 200 m from its middle, rooms at most 60 m deep). The wire
/// refuses points beyond it; the rules then judge the point against the
/// map and the caster's range.
pub const MAX_GROUND_COORD: i32 = 1_000_000;

/// Whether `point` lies within [`MAX_GROUND_COORD`] on both axes.
pub const fn ground_point_in_bounds(point: Position) -> bool {
    // `unsigned_abs`: `i32::MIN.abs()` overflows.
    point.x.unsigned_abs() <= MAX_GROUND_COORD as u32
        && point.z.unsigned_abs() <= MAX_GROUND_COORD as u32
}

/// Fixed-size ring buffer of past authoritative planar fighter positions for
/// bounded server-side targeting lag compensation (ADR 0049). Zero heap
/// allocations and strictly deterministic across replays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PositionHistory {
    pub(super) entries: [[Position; MAX_ROSTER]; POSITION_HISTORY_LEN],
    next: usize,
    pub(super) len: usize,
}

impl Default for PositionHistory {
    fn default() -> Self {
        Self {
            entries: [[Position { x: 0, z: 0 }; MAX_ROSTER]; POSITION_HISTORY_LEN],
            next: 0,
            len: 0,
        }
    }
}

impl PositionHistory {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn push(&mut self, fighters: &[Combatant]) {
        let slot = &mut self.entries[self.next];
        *slot = [Position { x: 0, z: 0 }; MAX_ROSTER];
        for (dst, fighter) in slot.iter_mut().zip(fighters) {
            *dst = fighter.position;
        }
        self.next = (self.next + 1) % POSITION_HISTORY_LEN;
        if self.len < POSITION_HISTORY_LEN {
            self.len += 1;
        }
    }

    /// Forgets where `actor` was: every recorded position becomes `at`, so a
    /// fighter who just arrived in a reused slot or stood up at home can never
    /// be hit where someone else stood (or where they fell).
    pub(super) fn reset_actor(&mut self, actor: usize, at: Position) {
        if actor < MAX_ROSTER {
            for entry in &mut self.entries {
                entry[actor] = at;
            }
        }
    }

    /// Returns `actor`'s authoritative position from `ticks_ago` completed ticks
    /// prior (`1..=MAX_LAG_COMP_TICKS`), or `None` if unavailable.
    pub(super) fn position(&self, ticks_ago: u8, actor: usize) -> Option<Position> {
        let back = usize::from(ticks_ago);
        if back == 0 || back > self.len || actor >= MAX_ROSTER {
            return None;
        }
        let index = (self.next + POSITION_HISTORY_LEN - back) % POSITION_HISTORY_LEN;
        Some(self.entries[index][actor])
    }
}

/// A cast's ground point in the state hash (ADR 0101).
pub(super) fn hash_point(hash: &mut Fnv, point: Option<Position>) {
    match point {
        None => hash.write(&[0]),
        Some(point) => {
            hash.write(&[1]);
            hash.write(&point.x.to_le_bytes());
            hash.write(&point.z.to_le_bytes());
        }
    }
}

/// Whether `fighter` faces `point`, within the rules' melee arc (ADR
/// 0167): what a melee blow needs. For bots too.
pub fn faces(fighter: &Combatant, point: Position) -> bool {
    let arc = crate::data::CombatData::embedded()
        .rules()
        .melee_arc_degrees;
    crate::area::in_arc(
        fighter.position,
        fighter.facing,
        point,
        crate::area::half_angle_from_degrees(arc),
    )
}

/// `atan2(y, x)` as a binary angle (65536 units per turn), in integers only:
/// an octant fold and `atan t ≈ πt/4 + 0.273 t(1 − t)` (within about 0.25°).
pub(crate) fn binary_atan2(y: i64, x: i64) -> u16 {
    const ONE: i64 = 1 << 15;
    let (ax, ay) = (x.abs(), y.abs());
    if ax == 0 && ay == 0 {
        return 0;
    }
    let t = ax.min(ay) * ONE / ax.max(ay);
    let mut angle = (8_192 * t) / ONE + (2_847 * t * (ONE - t)) / (ONE * ONE);
    if ay > ax {
        angle = 16_384 - angle;
    }
    if x < 0 {
        angle = 32_768 - angle;
    }
    if y < 0 {
        angle = 65_536 - angle;
    }
    (angle & 0xFFFF) as u16
}
