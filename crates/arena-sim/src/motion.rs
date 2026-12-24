//! Walking and jumping, one rules tick at a time: the arena's movement and
//! the hub's ([ADR 0056](../../../docs/decisions/0056-social-hub.md)) are
//! this code, so a jump is the same jump everywhere. Only what stops and
//! holds up a body differs, passed in as a [`Terrain`]: the arena's pillars
//! and rooms, or the hub's streets and blocks, some low enough to jump onto
//! and stand on ([ADR 0141](../../../docs/decisions/0141-standing-on-low-obstacles.md)).
//! Integer millimetres, no clocks.

use crate::arena::{AXIS_LIMIT, Axes, GRAVITY, JUMP_SPEED, MOVE_PER_TICK, Position};

/// What a body moves through.
pub trait Terrain {
    /// Where a step `by` from `at` ends for a body whose feet are `feet`
    /// above the floor: stopped by what it runs straight into, past what it
    /// grazes (ADR 0190).
    fn slide(&self, at: Position, by: Position, feet: i32) -> Position;
    /// The surface under a body at `at` with its feet at `feet`: the floor
    /// (0) or the top of something it stands on, never above its feet.
    fn ground(&self, at: Position, feet: i32) -> i32;
}

impl Terrain for crate::map::Layout {
    fn slide(&self, at: Position, by: Position, feet: i32) -> Position {
        self.step_at(at, by, feet)
    }

    fn ground(&self, at: Position, feet: i32) -> i32 {
        crate::map::Layout::ground(self, at, feet)
    }
}

const STILL: Position = Position { x: 0, z: 0 };

/// How fast a body that left the ground standing still may move in the
/// air while a direction is held, in percent of its walking pace (ADR
/// 0141): enough to hop up onto a bench beside it; a running jump cannot
/// steer.
pub const AIR_NUDGE_PERCENT: i32 = 50;

/// Where a body is and how it moves through the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motion {
    pub position: Position,
    /// Millimetres above the floor (not above what it stands on).
    pub height: i32,
    /// Millimetres per tick, upwards.
    pub vertical: i32,
    /// The ground step kept from the take-off: an airborne body keeps it
    /// and cannot steer.
    pub momentum: Position,
}

impl Motion {
    pub const fn standing(position: Position) -> Self {
        Self {
            position,
            height: 0,
            vertical: 0,
            momentum: STILL,
        }
    }

    /// Above the floor or rising (a jump begun this tick counts): in the
    /// air where nothing stands on the floor, as on an arena's.
    pub const fn airborne(&self) -> bool {
        self.airborne_over(0)
    }

    /// Above `ground`, the surface under it, or rising from it.
    pub const fn airborne_over(&self, ground: i32) -> bool {
        self.height > ground || self.vertical > 0
    }

    /// [`Self::airborne_over`] the surface `terrain` has under it.
    pub fn airborne_in(&self, terrain: &impl Terrain) -> bool {
        self.airborne_over(terrain.ground(self.position, self.height))
    }

    /// Step 1 of a tick: a body above the surface under it (jumping, or
    /// gone over an edge) slides along its momentum, passing over what its
    /// feet clear; on the ground the momentum expires (no stale running
    /// jumps). `true` when it was carried.
    pub fn carry(&mut self, terrain: &impl Terrain) -> bool {
        if self.height > terrain.ground(self.position, self.height) {
            self.position = terrain.slide(self.position, self.momentum, self.height);
            true
        } else {
            self.momentum = STILL;
            false
        }
    }

    /// Step 2, on the ground only: one tick of walking along `axes` (each
    /// in `[-AXIS_LIMIT, AXIS_LIMIT]`, normalized so a full stick walks
    /// `MOVE_PER_TICK`), which becomes the momentum. `true` when it walked
    /// or was asked to.
    pub fn walk(&mut self, axes: Axes, terrain: &impl Terrain) -> bool {
        self.walk_at(axes, 100, terrain)
    }

    /// [`Self::walk`] at `speed_percent` of the normal pace (buffs and
    /// debuffs that change movement speed, ADR 0064). On top of something it
    /// walks at that height; walking off its edge leaves the body above the
    /// floor, to fall from the next tick on with this step as momentum.
    pub fn walk_at(
        &mut self,
        Axes { x, z }: Axes,
        speed_percent: i32,
        terrain: &impl Terrain,
    ) -> bool {
        let length = ((i64::from(x).pow(2) + i64::from(z).pow(2)) as u64)
            .isqrt()
            .max(AXIS_LIMIT as u64) as i32;
        let pace = MOVE_PER_TICK * speed_percent / 100;
        let step = Position {
            x: i32::from(x) * pace / length,
            z: i32::from(z) * pace / length,
        };
        let before = self.position;
        self.position = terrain.slide(before, step, self.height);
        self.momentum = Position {
            x: self.position.x - before.x,
            z: self.position.z - before.z,
        };
        x != 0 || z != 0 || self.position != before
    }

    /// Step 2 in the air: a body with no momentum (it left the ground
    /// standing still, or was set down in the air) moves along `axes` at
    /// [`AIR_NUDGE_PERCENT`] of `speed_percent`'s pace for this tick only:
    /// held, it drifts; let go, it drops straight down. Its momentum stays
    /// none, so a running jump (with momentum) still cannot steer. `true`
    /// when it moved.
    pub fn nudge(&mut self, axes: Axes, speed_percent: i32, terrain: &impl Terrain) -> bool {
        if self.momentum != STILL || (axes.x == 0 && axes.z == 0) {
            return false;
        }
        let before = self.position;
        self.walk_at(axes, speed_percent * AIR_NUDGE_PERCENT / 100, terrain);
        self.momentum = STILL;
        self.position != before
    }

    /// Step 3: leaves the ground (the floor or whatever it stands on);
    /// `false` (nothing changes) when already in the air.
    pub fn jump(&mut self, terrain: &impl Terrain) -> bool {
        if self.airborne_in(terrain) {
            return false;
        }
        self.vertical = JUMP_SPEED;
        true
    }

    /// The last step of a tick: rising and falling under gravity; landing
    /// (on the floor, or on top of a block its feet were above) stops the
    /// body and its momentum.
    pub fn fall(&mut self, terrain: &impl Terrain) {
        let ground = terrain.ground(self.position, self.height);
        if self.airborne_over(ground) {
            self.height = (self.height + self.vertical).max(ground);
            self.vertical -= GRAVITY;
            if self.height == ground {
                self.vertical = 0;
                self.momentum = STILL;
            }
        }
    }
}
