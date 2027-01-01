//! Map layout: the walkable plan the rules use, in integer millimetres.
//!
//! A layout is a rectangular floor, hexagonal pillars and starting rooms.
//! Each room is one straight rectangle running back from a floor edge, exactly
//! as wide as its opening, so it has no corners to hide in. A town (the hub,
//! [ADR 0081](../../../docs/decisions/0081-hub-town-master-plan.md)) adds
//! walkable areas beyond the floor (streets, squares, doorways and the
//! insides of buildings) and rectangular blocks standing in them. Layouts are plain
//! data; parsing and presentation settings live in the `arena-map` crate.
//! No floating point, I/O or rendering.

use crate::arena::{BODY_RADIUS, Position};

/// Largest team the practice rules support; every team needs this many spawns.
pub const MAX_TEAM: usize = 3;
/// How far a room's walkable region reaches into the floor. More than one
/// tick of movement, so bodies cross between floor and room without ever
/// leaving both.
const ROOM_OVERLAP: i32 = 1_000;
/// How near a body's centre must be to a block to stand on it: half its
/// radius, so a body never hangs in the air beside what it stands on
/// (ADR 0141). Nearer than its radius, a block is still in its way.
pub const FOOTING: i32 = BODY_RADIUS / 2;
/// Grid step for validation sampling (reachability and visibility).
const SAMPLE: i32 = 500;

/// Floor edges. North is −Z (the opposing side in practice), south is +Z.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    North,
    South,
    West,
    East,
}
impl Edge {
    pub const ALL: [Edge; 4] = [Edge::North, Edge::South, Edge::West, Edge::East];
}

/// A hexagonal pillar: the hexagon inscribed in its `half_x` × `half_z` box,
/// with corners at ±`half_x` on its X axis and flat faces at ±`half_z`.
/// Bodies keep `BODY_RADIUS` from it, so its walkable outline is the hexagon
/// grown by a rounded margin: faces to slide along and corners to round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pillar {
    pub center: Position,
    pub half_x: i32,
    pub half_z: i32,
}

/// Closest point to `p` on segment `a`–`b`, rounded to the millimetre.
fn closest_on_segment(p: Position, a: Position, b: Position) -> Position {
    let (abx, abz) = (i64::from(b.x - a.x), i64::from(b.z - a.z));
    let along = i64::from(p.x - a.x) * abx + i64::from(p.z - a.z) * abz;
    let length = abx * abx + abz * abz;
    if along <= 0 || length == 0 {
        a
    } else if along >= length {
        b
    } else {
        Position {
            x: a.x + (abx * along / length) as i32,
            z: a.z + (abz * along / length) as i32,
        }
    }
}

impl Pillar {
    /// Corners in counter-clockwise order seen from above (+X toward +Z).
    pub fn corners(self) -> [Position; 6] {
        let Position { x, z } = self.center;
        let (hx, hz, mid) = (self.half_x, self.half_z, self.half_x / 2);
        [
            Position { x: x + hx, z },
            Position {
                x: x + mid,
                z: z + hz,
            },
            Position {
                x: x - mid,
                z: z + hz,
            },
            Position { x: x - hx, z },
            Position {
                x: x - mid,
                z: z - hz,
            },
            Position {
                x: x + mid,
                z: z - hz,
            },
        ]
    }

    /// Whether `point` is within `padding` of the hexagon (or inside it).
    pub fn contains(self, point: Position, padding: i32) -> bool {
        if self.half_x >= 0 && self.half_z >= 0 {
            let pad = i64::from(padding).abs();
            let dx = (i64::from(point.x) - i64::from(self.center.x)).abs();
            let dz = (i64::from(point.z) - i64::from(self.center.z)).abs();
            if dx > i64::from(self.half_x) + pad || dz > i64::from(self.half_z) + pad {
                return false;
            }
        }
        outline_near(&self.corners(), point, padding)
    }

    /// Moves `point` straight out to just beyond `padding` from it
    /// ([`outline_push_out`]).
    pub(crate) fn push_out(self, point: Position, padding: i32) -> Position {
        outline_push_out(&self.corners(), point, padding)
    }
}

/// A wall raised in a fight (ADR 0232) as the map's rules read it while it
/// stands: a thin box at any angle. Bodies and sight meet it by the same
/// code as a [`Pillar`]; what it stops is its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Barrier {
    /// In the order of [`Pillar::corners`].
    pub corners: [Position; 4],
    /// The actor that raised it.
    pub owner: usize,
    pub blocks_walking: bool,
    pub blocks_sight: bool,
}
impl Barrier {
    /// The smallest and largest corner coordinates.
    fn bounds(&self) -> Rect {
        let [a, b, c, d] = self.corners;
        Rect {
            min: Position {
                x: a.x.min(b.x).min(c.x).min(d.x),
                z: a.z.min(b.z).min(c.z).min(d.z),
            },
            max: Position {
                x: a.x.max(b.x).max(c.x).max(d.x),
                z: a.z.max(b.z).max(c.z).max(d.z),
            },
        }
    }

    /// Whether `point` is within `padding` of it, or inside it.
    pub fn contains(&self, point: Position, padding: i32) -> bool {
        self.bounds().shrunk(-padding).contains(point)
            && outline_near(&self.corners, point, padding)
    }

    /// Whether it stops a body centred at `point`, at any height.
    fn stops(&self, point: Position) -> bool {
        self.blocks_walking && self.contains(point, BODY_RADIUS)
    }

    /// Whether it hides `end` from `start`. A point inside it (a pool's
    /// middle, an anchor it rose over: never a body) sees out both ways.
    pub fn hides(&self, start: Position, end: Position) -> bool {
        self.blocks_sight
            && self.crosses(start, end)
            && !outline_inside(&self.corners, start)
            && !outline_inside(&self.corners, end)
    }

    fn crosses(&self, start: Position, end: Position) -> bool {
        let box_ = self.bounds();
        start.x.min(end.x) <= box_.max.x
            && start.x.max(end.x) >= box_.min.x
            && start.z.min(end.z) <= box_.max.z
            && start.z.max(end.z) >= box_.min.z
            && outline_edges(&self.corners).any(|(a, b)| segments_intersect(start, end, a, b))
    }

    /// How far it is from `point`, squared; 0 inside it.
    pub fn distance_squared(&self, point: Position) -> i64 {
        if outline_inside(&self.corners, point) {
            return 0;
        }
        outline_edges(&self.corners)
            .map(|(a, b)| closest_on_segment(point, a, b).distance_squared(point))
            .min()
            .unwrap_or(0)
    }
}

/// The edges of a convex outline given by its corners in the order of
/// [`Pillar::corners`].
fn outline_edges(corners: &[Position]) -> impl Iterator<Item = (Position, Position)> + '_ {
    (0..corners.len()).map(move |i| (corners[i], corners[(i + 1) % corners.len()]))
}

/// Inside the outline or on it.
fn outline_inside(corners: &[Position], p: Position) -> bool {
    outline_edges(corners).all(|(a, b)| {
        let cross = i64::from(b.x - a.x) * i64::from(p.z - a.z)
            - i64::from(b.z - a.z) * i64::from(p.x - a.x);
        cross >= 0
    })
}

/// Whether `point` is within `padding` of the outline (or inside it).
fn outline_near(corners: &[Position], point: Position, padding: i32) -> bool {
    if outline_inside(corners, point) {
        return true;
    }
    let limit = i128::from(padding).pow(2);
    outline_edges(corners).any(|(a, b)| {
        // Exact squared distance to the segment, compared without division.
        let (abx, abz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
        let (apx, apz) = (i128::from(point.x - a.x), i128::from(point.z - a.z));
        let along = apx * abx + apz * abz;
        let length = abx * abx + abz * abz;
        if along <= 0 || length == 0 {
            apx * apx + apz * apz <= limit
        } else if along >= length {
            let (bpx, bpz) = (i128::from(point.x - b.x), i128::from(point.z - b.z));
            bpx * bpx + bpz * bpz <= limit
        } else {
            let cross = abx * apz - abz * apx;
            cross * cross <= limit * length
        }
    })
}

/// Moves `point` straight out to just beyond `padding` from the nearest
/// part of the outline: off a face along its normal, around a corner
/// radially. A body pressed into a face therefore keeps the part of its
/// step that runs along the face, and rounds corners smoothly.
fn outline_push_out(corners: &[Position], point: Position, padding: i32) -> Position {
    let Some((nearest, (a, b))) = outline_edges(corners)
        .map(|(a, b)| (closest_on_segment(point, a, b), (a, b)))
        .min_by_key(|(c, _)| c.distance_squared(point))
    else {
        return point;
    };
    let away = if outline_inside(corners, point) || nearest == point {
        // From inside, leave through the nearest face.
        Position {
            x: b.z - a.z,
            z: a.x - b.x,
        }
    } else {
        Position {
            x: point.x - nearest.x,
            z: point.z - nearest.z,
        }
    };
    let length = (i64::from(away.x).pow(2) + i64::from(away.z).pow(2))
        .isqrt()
        .max(1);
    // A few extra millimetres absorb rounding here and when `slide`
    // trims the step back to its requested length, so the result is clear.
    let reach = i64::from(padding) + 4;
    Position {
        x: nearest.x + (i64::from(away.x) * reach / length) as i32,
        z: nearest.z + (i64::from(away.z) * reach / length) as i32,
    }
}

/// A spawn point inside a room: `across` from the room's centre line (toward
/// +X for north/south rooms, +Z for west/east rooms) and `back` from the floor
/// edge into the room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spawn {
    pub across: i32,
    pub back: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    /// 0 = friendly (even actors), 1 = opposing (odd actors).
    pub team: u8,
    pub edge: Edge,
    /// Centre of the opening along its edge (X for north/south, Z for west/east).
    pub offset: i32,
    pub width: i32,
    /// From the floor edge to the back wall.
    pub depth: i32,
    /// How far back from the opening its closed gate also keeps bodies, clear
    /// of leaves that swing into the room; 0 for a gate that needs no room.
    pub held_back: i32,
    pub spawns: Vec<Spawn>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub half_x: i32,
    pub half_z: i32,
    pub pillars: Vec<Pillar>,
    pub rooms: Vec<Room>,
    /// Walkable rectangles beyond the floor, as the floor is: a body's centre
    /// keeps `BODY_RADIUS` from their edges. Two areas (or an area and the
    /// floor) join where they overlap by more than a step, as a doorway
    /// reaching into the street and into the room. Arena maps have none.
    pub areas: Vec<Rect>,
    /// Rectangular obstacles standing in the walkable space (counters,
    /// stalls, a well): bodies slide along their faces and round their
    /// corners, as round pillars. Only walls ([`Block::wall`]) block sight. A body whose feet
    /// are at or above a block's top passes over it and can stand on it
    /// ([ADR 0141](../../../docs/decisions/0141-standing-on-low-obstacles.md)).
    pub blocks: Vec<Block>,
    /// Low round obstacles (a fountain's basin, a planter): as blocks, but
    /// round, so bodies slide smoothly along their curve.
    pub rounds: Vec<Round>,
    /// The walls standing now that a fight raised (ADR 0232): no part of a
    /// map. The arena keeps them in step with its own ([`crate::walls`]).
    pub risen: Vec<Barrier>,
}

/// A round obstacle and how high it stands: a disc, or a ring around a hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Round {
    pub center: Position,
    pub radius: i32,
    /// The hole's radius; 0 for a whole disc. A hole must be wider than a
    /// body, or nothing can stand in it.
    pub inner: i32,
    /// As [`Block::top`].
    pub top: i32,
}
impl Round {
    /// How far `p` is outside its stone, negative within it (millimetres,
    /// rounded down).
    fn clearance(self, p: Position) -> i64 {
        let from_center = self.center.distance_squared(p).isqrt();
        let outside = from_center - i64::from(self.radius);
        if self.inner > 0 {
            outside.max(i64::from(self.inner) - from_center)
        } else {
            outside
        }
    }

    /// Whether `p` is within `padding` of it, or on it.
    pub fn near(self, p: Position, padding: i32) -> bool {
        let d = self.center.distance_squared(p);
        let hole = i64::from(self.inner) - i64::from(padding);
        d <= (i64::from(self.radius) + i64::from(padding)).pow(2)
            && (self.inner == 0 || hole <= 0 || d >= hole.pow(2))
    }

    /// Whether it stops a body whose feet are at `feet` near `p`.
    fn stops(self, p: Position, feet: i32) -> bool {
        self.top > feet && self.near(p, BODY_RADIUS)
    }

    /// Moves `p` straight out to just beyond `padding` from it, along the
    /// line from its centre: outwards, or into the hole if that is nearer.
    fn push_out(self, p: Position, padding: i32) -> Position {
        let (dx, dz) = (
            i64::from(p.x - self.center.x),
            i64::from(p.z - self.center.z),
        );
        let length = (dx * dx + dz * dz).isqrt();
        // A few extra millimetres absorb rounding, as for pillars.
        let margin = i64::from(padding) + 4;
        let inward = i64::from(self.inner) - margin;
        let reach = if inward > 0 && 2 * length < i64::from(self.inner) + i64::from(self.radius) {
            inward
        } else {
            i64::from(self.radius) + margin
        };
        // Dead centre has no direction: step out to the south.
        let (dx, dz, length) = if length == 0 {
            (0, 1, 1)
        } else {
            (dx, dz, length)
        };
        Position {
            x: self.center.x + (dx * reach / length) as i32,
            z: self.center.z + (dz * reach / length) as i32,
        }
    }
}

/// A rectangular obstacle and how high it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub rect: Rect,
    /// Millimetres above the floor: feet at or above it pass over the block
    /// and stand on it; lower feet are stopped by it.
    pub top: i32,
    /// Whether it blocks sight, as a pillar does.
    pub hides: bool,
}
impl Block {
    /// A free-standing wall: nothing jumps onto it or sees through it.
    pub const fn wall(rect: Rect) -> Self {
        Self {
            rect,
            top: i32::MAX,
            hides: true,
        }
    }

    /// A block nothing can jump onto (taller than any jump).
    pub const fn tall(rect: Rect) -> Self {
        Self {
            rect,
            top: i32::MAX,
            hides: false,
        }
    }

    /// Whether it stops a body whose feet are at `feet` near `p`.
    fn stops(self, p: Position, feet: i32) -> bool {
        self.top > feet && self.rect.near(p, BODY_RADIUS)
    }
}

/// Axis-aligned rectangle by corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub min: Position,
    pub max: Position,
}
impl Rect {
    pub fn contains(self, p: Position) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.z..=self.max.z).contains(&p.z)
    }

    /// The rectangle with each edge moved in by `by` (out, if negative).
    pub fn shrunk(self, by: i32) -> Rect {
        Rect {
            min: Position {
                x: self.min.x + by,
                z: self.min.z + by,
            },
            max: Position {
                x: self.max.x - by,
                z: self.max.z - by,
            },
        }
    }

    /// Whether the segment `a`–`b` touches the rectangle or its inside.
    fn crossed(self, a: Position, b: Position) -> bool {
        let Rect { min, max } = self;
        let corners = [
            min,
            Position { x: max.x, z: min.z },
            max,
            Position { x: min.x, z: max.z },
        ];
        self.contains(a)
            || self.contains(b)
            || (0..4).any(|i| segments_intersect(a, b, corners[i], corners[(i + 1) % 4]))
    }

    /// The point of the rectangle (or its inside) nearest `p`.
    pub fn nearest(self, p: Position) -> Position {
        Position {
            x: p.x.clamp(self.min.x, self.max.x),
            z: p.z.clamp(self.min.z, self.max.z),
        }
    }

    /// Whether `p` is within `padding` of the rectangle, or inside it: an
    /// obstacle's footprint grown by a body's radius, rounded at the corners.
    pub fn near(self, p: Position, padding: i32) -> bool {
        p.distance_squared(self.nearest(p)) <= i64::from(padding).pow(2)
    }

    /// Moves `p` straight out to just beyond `padding` from the rectangle:
    /// off a face along its normal, round a corner radially, so a body pressed
    /// against a block keeps the part of its step that runs along it.
    fn push_out(self, p: Position, padding: i32) -> Position {
        // A few extra millimetres absorb rounding, as for pillars.
        let reach = padding + 4;
        if self.contains(p) {
            // From inside, leave through the nearest face.
            let exits = [
                (
                    p.x - self.min.x,
                    Position {
                        x: self.min.x - reach,
                        z: p.z,
                    },
                ),
                (
                    self.max.x - p.x,
                    Position {
                        x: self.max.x + reach,
                        z: p.z,
                    },
                ),
                (
                    p.z - self.min.z,
                    Position {
                        x: p.x,
                        z: self.min.z - reach,
                    },
                ),
                (
                    self.max.z - p.z,
                    Position {
                        x: p.x,
                        z: self.max.z + reach,
                    },
                ),
            ];
            return exits
                .into_iter()
                .min_by_key(|(d, _)| *d)
                .map_or(p, |(_, at)| at);
        }
        let nearest = self.nearest(p);
        let (dx, dz) = (i64::from(p.x - nearest.x), i64::from(p.z - nearest.z));
        let length = (dx * dx + dz * dz).isqrt().max(1);
        Position {
            x: nearest.x + (dx * i64::from(reach) / length) as i32,
            z: nearest.z + (dz * i64::from(reach) / length) as i32,
        }
    }
}

/// Whether what moved a step `delta` from `p` to `to` pushed against it more
/// than aside: more than 45 degrees into a face.
pub(crate) fn head_on(p: Position, delta: Position, to: Position) -> bool {
    let push = (
        i64::from(to.x - p.x - delta.x),
        i64::from(to.z - p.z - delta.z),
    );
    let step = (i64::from(delta.x), i64::from(delta.z));
    let against = -(push.0 * step.0 + push.1 * step.1);
    let square = |v: (i64, i64)| v.0 * v.0 + v.1 * v.1;
    against > 0 && 2 * against * against > square(push) * square(step)
}

/// As far along the step `delta` from `p` as `free` allows, to a millimetre.
pub(crate) fn along(p: Position, delta: Position, free: impl Fn(Position) -> bool) -> Position {
    let whole = delta.x.abs().max(delta.z.abs()).max(1);
    let part = |n: i32| Position {
        x: p.x + (i64::from(delta.x) * i64::from(n) / i64::from(whole)) as i32,
        z: p.z + (i64::from(delta.z) * i64::from(n) / i64::from(whole)) as i32,
    };
    let (mut open, mut shut) = (0, whole);
    while shut - open > 1 {
        let middle = (open + shut) / 2;
        if free(part(middle)) {
            open = middle;
        } else {
            shut = middle;
        }
    }
    part(open)
}

impl Layout {
    /// The middle of the floor: the floor spans `-half_x..=half_x` and
    /// `-half_z..=half_z`, so its centre is the origin (the start rooms and
    /// walkable areas beyond it aside).
    pub const fn centre(&self) -> Position {
        Position { x: 0, z: 0 }
    }

    /// Half length of an edge.
    fn edge_half(&self, edge: Edge) -> i32 {
        match edge {
            Edge::North | Edge::South => self.half_x,
            Edge::West | Edge::East => self.half_z,
        }
    }

    /// Distance from the centre to an edge.
    fn edge_distance(&self, edge: Edge) -> i32 {
        match edge {
            Edge::North | Edge::South => self.half_z,
            Edge::West | Edge::East => self.half_x,
        }
    }

    /// World position of a point `along` an edge's axis and `out` beyond it
    /// (negative `out` is inside the floor).
    pub fn edge_point(&self, edge: Edge, along: i32, out: i32) -> Position {
        let beyond = self.edge_distance(edge) + out;
        match edge {
            Edge::North => Position {
                x: along,
                z: -beyond,
            },
            Edge::South => Position {
                x: along,
                z: beyond,
            },
            Edge::West => Position {
                x: -beyond,
                z: along,
            },
            Edge::East => Position {
                x: beyond,
                z: along,
            },
        }
    }

    /// Rectangle spanned by `along` in `[a0, a1]` and `out` in `[o0, o1]`.
    fn edge_rect(&self, edge: Edge, (a0, a1): (i32, i32), (o0, o1): (i32, i32)) -> Rect {
        let p = self.edge_point(edge, a0, o0);
        let q = self.edge_point(edge, a1, o1);
        Rect {
            min: Position {
                x: p.x.min(q.x),
                z: p.z.min(q.z),
            },
            max: Position {
                x: p.x.max(q.x),
                z: p.z.max(q.z),
            },
        }
    }

    /// The room's interior, from the floor edge to its back wall.
    pub fn room_rect(&self, room: &Room) -> Rect {
        let half = room.width / 2;
        self.edge_rect(
            room.edge,
            (room.offset - half, room.offset + half),
            (0, room.depth),
        )
    }

    pub fn spawn_position(&self, room: &Room, spawn: Spawn) -> Position {
        self.edge_point(room.edge, room.offset + spawn.across, spawn.back)
    }

    /// Spawn positions for a team, in room order.
    pub fn spawns(&self, team: u8) -> Vec<Position> {
        self.rooms
            .iter()
            .filter(|room| room.team == team)
            .flat_map(|room| room.spawns.iter().map(|s| self.spawn_position(room, *s)))
            .collect()
    }

    /// A walkable floor point just in front of a room's opening.
    pub fn lookout(&self, room: &Room) -> Position {
        self.edge_point(room.edge, room.offset, -ROOM_OVERLAP)
    }

    fn floor_region(&self) -> Rect {
        let r = BODY_RADIUS;
        Rect {
            min: Position {
                x: -self.half_x + r,
                z: -self.half_z + r,
            },
            max: Position {
                x: self.half_x - r,
                z: self.half_z - r,
            },
        }
    }

    fn room_region(&self, room: &Room) -> Rect {
        let r = BODY_RADIUS;
        let half = room.width / 2;
        self.edge_rect(
            room.edge,
            (room.offset - half + r, room.offset + half - r),
            (-ROOM_OVERLAP, room.depth - r),
        )
    }

    /// Where a body's centre may stand in `room` while its gate is closed
    /// (ADR 0119, a round's preparation phase): the room's walkable region
    /// cut at the floor edge, so the body keeps `BODY_RADIUS` from the gate
    /// as from the room's walls, and from the sweep of one that swings in
    /// ([`Room::held_back`]).
    pub fn gated_region(&self, room: &Room) -> Rect {
        let r = BODY_RADIUS;
        let half = room.width / 2;
        self.edge_rect(
            room.edge,
            (room.offset - half + r, room.offset + half - r),
            (room.held_back + r, room.depth - r),
        )
    }

    /// The room whose walkable region (reaching a step into the floor)
    /// holds a body centred at `p`, if any; rooms never overlap.
    pub fn room_holding(&self, p: Position) -> Option<&Room> {
        self.rooms
            .iter()
            .find(|room| self.room_region(room).contains(p))
    }

    fn regions_iter(&self) -> impl Iterator<Item = Rect> + '_ {
        std::iter::once(self.floor_region())
            .chain(self.rooms.iter().map(|room| self.room_region(room)))
            .chain(self.areas.iter().map(|area| area.shrunk(BODY_RADIUS)))
    }

    /// Walkable rectangles for a body centre, already shrunk by the body
    /// radius: the floor and each room, which reaches into the floor.
    pub fn regions(&self) -> Vec<Rect> {
        self.regions_iter().collect()
    }

    /// Whether a body centred at `p` fits in the walkable space, clear of
    /// pillars and of every block: standing on the floor there.
    pub fn walkable(&self, p: Position) -> bool {
        self.walkable_at(p, 0)
    }

    /// [`Self::walkable`] for a body whose feet are `feet` above the floor:
    /// blocks it is above do not stop it.
    pub fn walkable_at(&self, p: Position, feet: i32) -> bool {
        self.regions_iter().any(|region| region.contains(p)) && !self.blocked(p, feet)
    }

    /// Whether `self` and `other` are the same map, whatever walls a fight
    /// has raised on either.
    pub fn same_map(&self, other: &Self) -> bool {
        let Self {
            half_x,
            half_z,
            pillars,
            rooms,
            areas,
            blocks,
            rounds,
            risen: _,
        } = self;
        *half_x == other.half_x
            && *half_z == other.half_z
            && *pillars == other.pillars
            && *rooms == other.rooms
            && *areas == other.areas
            && *blocks == other.blocks
            && *rounds == other.rounds
    }

    /// [`Self::walkable_at`] by the map alone, whatever walls stand on it
    /// (ADR 0232).
    pub fn open_floor(&self, p: Position, feet: i32) -> bool {
        self.regions_iter().any(|region| region.contains(p)) && !self.in_obstacle(p, feet)
    }

    /// The map as anything within `area` meets it, with `walls` standing on
    /// it: whatever is too far off to matter to a body there is left out, so
    /// many looks at one place do not each read a whole town.
    pub(crate) fn near(&self, area: Rect, walls: &[Barrier]) -> Self {
        let meets = |other: Rect, margin: i32| {
            let other = other.shrunk(-margin);
            area.min.x <= other.max.x
                && area.max.x >= other.min.x
                && area.min.z <= other.max.z
                && area.max.z >= other.min.z
        };
        let around = |center: Position, half_x: i32, half_z: i32| Rect {
            min: Position {
                x: center.x - half_x,
                z: center.z - half_z,
            },
            max: Position {
                x: center.x + half_x,
                z: center.z + half_z,
            },
        };
        fn kept<T: Clone>(all: &[T], keep: impl Fn(&T) -> bool) -> Vec<T> {
            all.iter().filter(|one| keep(one)).cloned().collect()
        }
        Self {
            half_x: self.half_x,
            half_z: self.half_z,
            pillars: kept(&self.pillars, |pillar| {
                meets(
                    around(pillar.center, pillar.half_x, pillar.half_z),
                    BODY_RADIUS,
                )
            }),
            rooms: kept(&self.rooms, |room| {
                meets(self.room_rect(room), ROOM_OVERLAP + BODY_RADIUS)
            }),
            areas: kept(&self.areas, |area| meets(*area, 0)),
            blocks: kept(&self.blocks, |block| meets(block.rect, BODY_RADIUS)),
            rounds: kept(&self.rounds, |round| {
                meets(
                    around(round.center, round.radius, round.radius),
                    BODY_RADIUS,
                )
            }),
            risen: kept(walls, |wall| meets(wall.bounds(), BODY_RADIUS)),
        }
    }

    /// The smallest rectangle around every part of the floor.
    pub fn floor_bounds(&self) -> Rect {
        self.regions_iter().fold(
            Rect {
                min: Position { x: 0, z: 0 },
                max: Position { x: 0, z: 0 },
            },
            |all, part| Rect {
                min: Position {
                    x: all.min.x.min(part.min.x),
                    z: all.min.z.min(part.min.z),
                },
                max: Position {
                    x: all.max.x.max(part.max.x),
                    z: all.max.z.max(part.max.z),
                },
            },
        )
    }

    /// Whether the point `p` lies on the map's floor and in none of its
    /// obstacles: where a raised wall may run (ADR 0232). No body's width
    /// is kept.
    pub fn bare_floor(&self, p: Position) -> bool {
        self.regions_iter()
            .any(|region| region.shrunk(-BODY_RADIUS).contains(p))
            && !self.pillars.iter().any(|pillar| pillar.contains(p, 0))
            && !self.blocks.iter().any(|block| block.rect.contains(p))
            && !self.rounds.iter().any(|round| round.near(p, 0))
    }

    fn blocked(&self, p: Position, feet: i32) -> bool {
        self.in_obstacle(p, feet) || self.risen.iter().any(|wall| wall.stops(p))
    }

    /// Whether one of the map's own obstacles is in a body's way at `p`.
    fn in_obstacle(&self, p: Position, feet: i32) -> bool {
        self.pillars
            .iter()
            .any(|pillar| pillar.contains(p, BODY_RADIUS))
            || self.blocks.iter().any(|block| block.stops(p, feet))
            || self.rounds.iter().any(|round| round.stops(p, feet))
    }

    /// Whether a step from `p` to `to` leads a body out of the low obstacles
    /// it already overlaps: one that dropped past an edge hangs over it by up
    /// to [`BODY_RADIUS`] − [`FOOTING`], more than a slow step covers. It may
    /// go no nearer to any of them, and into nothing else.
    fn leads_out(&self, p: Position, to: Position, feet: i32) -> bool {
        self.regions_iter().any(|region| region.contains(to))
            && !self
                .pillars
                .iter()
                .any(|pillar| pillar.contains(to, BODY_RADIUS))
            && !self.risen.iter().any(|wall| wall.stops(to))
            && self.blocks.iter().all(|block| {
                let gap = |at: Position| at.distance_squared(block.rect.nearest(at));
                !block.stops(to, feet) || (block.stops(p, feet) && gap(to) >= gap(p))
            })
            && self.rounds.iter().all(|round| {
                !round.stops(to, feet)
                    || (round.stops(p, feet) && round.clearance(to) >= round.clearance(p))
            })
    }

    /// The surface a body centred at `p` with its feet `feet` above the
    /// floor stands on, or would land on: the highest top at or below its
    /// feet among the blocks and rounds within [`FOOTING`] of its centre, or
    /// the floor (0).
    pub fn ground(&self, p: Position, feet: i32) -> i32 {
        self.blocks
            .iter()
            .filter(|block| block.top <= feet && block.rect.near(p, FOOTING))
            .map(|block| block.top)
            .chain(
                self.rounds
                    .iter()
                    .filter(|round| round.top <= feet && round.near(p, FOOTING))
                    .map(|round| round.top),
            )
            .fold(0, i32::max)
    }

    /// The highest surface at `p`: where a body put down there (a teleport,
    /// a swap) stands.
    pub fn top_at(&self, p: Position) -> i32 {
        self.ground(p, i32::MAX - 1)
    }

    /// Moves one axis at a time; each axis goes as far toward its target as
    /// any region containing the body allows. A pillar the step runs into
    /// pushes the body back out to its surface, so it slides along faces and
    /// around corners. If that leaves the body wedged (against a wall or a
    /// second pillar), pillars veto each axis instead. Walls and pillars stop
    /// it at every height: jumping cannot bypass cover. A body on the floor.
    pub fn slide(&self, p: Position, delta: Position) -> Position {
        self.slide_at(p, delta, 0)
    }

    /// How far along one axis a body at `p` may go toward `target`: as far
    /// as any region containing it allows.
    fn reach(&self, p: Position, target: i32, along_x: bool) -> i32 {
        let coord = |q: Position| if along_x { q.x } else { q.z };
        let start = coord(p);
        self.regions_iter()
            .filter(|region| region.contains(p))
            .map(|region| target.clamp(coord(region.min), coord(region.max)))
            .fold(start, |best, limit| {
                if (limit - start).abs() > (best - start).abs() {
                    limit
                } else {
                    best
                }
            })
    }

    /// Where a step `delta` from `p` ends once walls and obstacles have pushed
    /// the body back out of them, before anything else is asked of it.
    fn pushed(&self, p: Position, delta: Position, feet: i32) -> Position {
        let mut target = Position {
            x: self.reach(p, p.x + delta.x, true),
            z: p.z,
        };
        target.z = self.reach(target, target.z + delta.z, false);
        for pillar in &self.pillars {
            if pillar.contains(target, BODY_RADIUS) {
                target = pillar.push_out(target, BODY_RADIUS);
            }
        }
        for block in &self.blocks {
            if block.stops(target, feet) {
                target = block.rect.push_out(target, BODY_RADIUS);
            }
        }
        for round in &self.rounds {
            if round.stops(target, feet) {
                target = round.push_out(target, BODY_RADIUS);
            }
        }
        for wall in &self.risen {
            if wall.stops(target) {
                target = outline_push_out(&wall.corners, target, BODY_RADIUS);
            }
        }
        target
    }

    /// Whether a step `delta` from `p` runs into something more than along
    /// it (over 45 degrees into its face). Never for a body that is inside
    /// something already: it must get out.
    pub fn stops(&self, p: Position, delta: Position, feet: i32) -> bool {
        self.walkable_at(p, feet) && head_on(p, delta, self.pushed(p, delta, feet))
    }

    /// A player's own step (ADR 0190): what it runs straight into stops it
    /// at its face, never pushed aside; what it grazes it glides past
    /// ([`Self::slide_at`]).
    pub fn step_at(&self, p: Position, delta: Position, feet: i32) -> Position {
        if !self.stops(p, delta, feet) {
            return self.slide_at(p, delta, feet);
        }
        along(p, delta, |at| self.walkable_at(at, feet))
    }

    /// [`Self::slide`] for a body whose feet are `feet` above the floor: it
    /// passes over the blocks whose tops are at or below its feet (ADR 0141).
    pub fn slide_at(&self, mut p: Position, delta: Position, feet: i32) -> Position {
        let mut target = self.pushed(p, delta, feet);
        // Sliding never outruns the requested step: trim millimetre rounding.
        let step = |q: Position| i64::from(q.x - p.x).pow(2) + i64::from(q.z - p.z).pow(2);
        let allowed = i64::from(delta.x).pow(2) + i64::from(delta.z).pow(2);
        if step(target) > allowed {
            let (have, want) = (step(target).isqrt() + 1, allowed.isqrt());
            target = Position {
                x: p.x + (i64::from(target.x - p.x) * want / have) as i32,
                z: p.z + (i64::from(target.z - p.z) * want / have) as i32,
            };
        }
        if self.walkable_at(target, feet) || self.leads_out(p, target, feet) {
            return target;
        }
        let next = Position {
            x: self.reach(p, p.x + delta.x, true),
            z: p.z,
        };
        if !self.blocked(next, feet) {
            p = next;
        }
        let next = Position {
            x: p.x,
            z: self.reach(p, p.z + delta.z, false),
        };
        if !self.blocked(next, feet) {
            p = next;
        }
        p
    }

    /// Wall faces in plan: the floor boundary except room openings, and each
    /// room's two sides and back.
    pub fn walls(&self) -> Vec<(Position, Position)> {
        let mut walls = Vec::new();
        // A town's floor opens onto its areas: its edge is no wall.
        let edges: &[Edge] = if self.areas.is_empty() {
            &Edge::ALL
        } else {
            &[]
        };
        for &edge in edges {
            let half = self.edge_half(edge);
            let mut openings: Vec<(i32, i32)> = self
                .rooms
                .iter()
                .filter(|room| room.edge == edge)
                .map(|room| (room.offset - room.width / 2, room.offset + room.width / 2))
                .collect();
            openings.sort();
            let mut start = -half;
            for (a, b) in openings.into_iter().chain([(half, half)]) {
                if a > start {
                    walls.push((self.edge_point(edge, start, 0), self.edge_point(edge, a, 0)));
                }
                start = start.max(b);
            }
        }
        for room in &self.rooms {
            let (a, b) = (room.offset - room.width / 2, room.offset + room.width / 2);
            let corner = |along, out| self.edge_point(room.edge, along, out);
            walls.push((corner(a, 0), corner(a, room.depth)));
            walls.push((corner(b, 0), corner(b, room.depth)));
            walls.push((corner(a, room.depth), corner(b, room.depth)));
        }
        walls
    }

    /// Tests whether the segment `start`–`end` intersects any wall in `self.walls()`
    /// without allocating in the common cases (0 or 1 room per touched edge).
    fn hits_wall(
        &self,
        start: Position,
        end: Position,
        seg_min_x: i32,
        seg_max_x: i32,
        seg_min_z: i32,
        seg_max_z: i32,
    ) -> bool {
        // A town's floor opens onto its areas (and a town has no rooms): no
        // wall stands at its edge.
        if !self.areas.is_empty() {
            return false;
        }
        for edge in Edge::ALL {
            let crosses_edge = match edge {
                Edge::North => seg_min_z <= -self.half_z && -self.half_z <= seg_max_z,
                Edge::South => seg_min_z <= self.half_z && self.half_z <= seg_max_z,
                Edge::West => seg_min_x <= -self.half_x && -self.half_x <= seg_max_x,
                Edge::East => seg_min_x <= self.half_x && self.half_x <= seg_max_x,
            };
            if !crosses_edge {
                continue;
            }
            let half = self.edge_half(edge);
            let mut count = 0usize;
            let mut single = (0i32, 0i32);
            for room in &self.rooms {
                if room.edge == edge {
                    count += 1;
                    single = (room.offset - room.width / 2, room.offset + room.width / 2);
                }
            }
            match count {
                0 => {
                    if half > -half
                        && segments_intersect(
                            start,
                            end,
                            self.edge_point(edge, -half, 0),
                            self.edge_point(edge, half, 0),
                        )
                    {
                        return true;
                    }
                }
                1 => {
                    let (a, b) = single;
                    let mut seg_start = -half;
                    if a > seg_start
                        && segments_intersect(
                            start,
                            end,
                            self.edge_point(edge, seg_start, 0),
                            self.edge_point(edge, a, 0),
                        )
                    {
                        return true;
                    }
                    seg_start = seg_start.max(b);
                    if half > seg_start
                        && segments_intersect(
                            start,
                            end,
                            self.edge_point(edge, seg_start, 0),
                            self.edge_point(edge, half, 0),
                        )
                    {
                        return true;
                    }
                }
                _ => {
                    let mut openings: Vec<(i32, i32)> = self
                        .rooms
                        .iter()
                        .filter(|room| room.edge == edge)
                        .map(|room| (room.offset - room.width / 2, room.offset + room.width / 2))
                        .collect();
                    openings.sort();
                    let mut seg_start = -half;
                    for (a, b) in openings.into_iter().chain([(half, half)]) {
                        if a > seg_start
                            && segments_intersect(
                                start,
                                end,
                                self.edge_point(edge, seg_start, 0),
                                self.edge_point(edge, a, 0),
                            )
                        {
                            return true;
                        }
                        seg_start = seg_start.max(b);
                    }
                }
            }
        }
        let strictly_inside_floor = seg_min_x > -self.half_x
            && seg_max_x < self.half_x
            && seg_min_z > -self.half_z
            && seg_max_z < self.half_z;
        for room in &self.rooms {
            if strictly_inside_floor && room.depth >= 0 {
                continue;
            }
            let (a, b) = (room.offset - room.width / 2, room.offset + room.width / 2);
            let corner = |along, out| self.edge_point(room.edge, along, out);
            if segments_intersect(start, end, corner(a, 0), corner(a, room.depth))
                || segments_intersect(start, end, corner(b, 0), corner(b, room.depth))
                || segments_intersect(start, end, corner(a, room.depth), corner(b, room.depth))
            {
                return true;
            }
        }
        false
    }

    /// Pillars, blocks that hide and walls block sight, the map's and those a fight raised
    /// (ADR 0232); segments touching an edge are blocked too.
    pub fn line_of_sight(&self, start: Position, end: Position) -> bool {
        self.line_of_sight_past(start, end, |_| false)
    }

    /// [`Self::line_of_sight`] as if the raised walls `gone` names were not
    /// there.
    pub fn line_of_sight_past(
        &self,
        start: Position,
        end: Position,
        gone: impl Fn(&Barrier) -> bool,
    ) -> bool {
        !self
            .risen
            .iter()
            .any(|wall| wall.hides(start, end) && !gone(wall))
            && self.map_sight(start, end)
    }

    /// Line of sight by the map alone.
    fn map_sight(&self, start: Position, end: Position) -> bool {
        let (seg_min_x, seg_max_x) = (start.x.min(end.x), start.x.max(end.x));
        let (seg_min_z, seg_max_z) = (start.z.min(end.z), start.z.max(end.z));
        if self.hits_wall(start, end, seg_min_x, seg_max_x, seg_min_z, seg_max_z) {
            return false;
        }
        if self
            .blocks
            .iter()
            .any(|block| block.hides && block.rect.crossed(start, end))
        {
            return false;
        }
        !self.pillars.iter().any(|pillar| {
            if pillar.half_x >= 0
                && pillar.half_z >= 0
                && (i64::from(seg_max_x) < i64::from(pillar.center.x) - i64::from(pillar.half_x)
                    || i64::from(seg_min_x) > i64::from(pillar.center.x) + i64::from(pillar.half_x)
                    || i64::from(seg_max_z) < i64::from(pillar.center.z) - i64::from(pillar.half_z)
                    || i64::from(seg_min_z) > i64::from(pillar.center.z) + i64::from(pillar.half_z))
            {
                return false;
            }
            if pillar.contains(start, 0) || pillar.contains(end, 0) {
                return true;
            }
            outline_edges(&pillar.corners()).any(|(a, b)| segments_intersect(start, end, a, b))
        })
    }

    /// Checks the layout is playable. Messages are meant for map authors.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        let r = BODY_RADIUS;
        let m = |mm: i32| format!("{:.1} m", f64::from(mm) / 1000.0);
        for (name, half) in [("Floor width", self.half_x), ("Floor depth", self.half_z)] {
            if !(10_000..=200_000).contains(&half) {
                errors.push(format!("{name} must be 20–400 m (is {}).", m(half * 2)));
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        for (i, pillar) in self.pillars.iter().enumerate() {
            let n = i + 1;
            if pillar.half_x < 500 || pillar.half_z < 500 {
                errors.push(format!("Pillar {n} must be at least 1 m on each side."));
            }
            if pillar.center.x.abs() + pillar.half_x > self.half_x
                || pillar.center.z.abs() + pillar.half_z > self.half_z
            {
                errors.push(format!("Pillar {n} must lie entirely on the floor."));
            }
        }
        for (i, room) in self.rooms.iter().enumerate() {
            let n = i + 1;
            if room.team > 1 {
                errors.push(format!("Room {n} must belong to team 1 or 2."));
            }
            if room.width < 2 * r + 600 {
                errors.push(format!(
                    "Room {n} must be at least {} wide.",
                    m(2 * r + 600)
                ));
            }
            if !(3_000..=60_000).contains(&room.depth) {
                errors.push(format!(
                    "Room {n} must be 3–60 m deep (is {}).",
                    m(room.depth)
                ));
            }
            if room.offset.abs() + room.width / 2 > self.edge_half(room.edge) - 1_000 {
                errors.push(format!(
                    "Room {n}'s opening must stay at least 1 m from the floor's corners."
                ));
            }
            for (j, other) in self.rooms.iter().enumerate().skip(i + 1) {
                if other.edge == room.edge
                    && (room.offset - other.offset).abs() < (room.width + other.width) / 2 + 1_000
                {
                    errors.push(format!(
                        "Rooms {n} and {} overlap or are less than 1 m apart.",
                        j + 1
                    ));
                }
            }
            for (k, spawn) in room.spawns.iter().enumerate() {
                if spawn.across.abs() > room.width / 2 - r
                    || !(room.held_back + r..=room.depth - r).contains(&spawn.back)
                {
                    errors.push(format!(
                        "Room {n} spawn {} must be inside the room, clear of its gate.",
                        k + 1
                    ));
                }
            }
            let lookout = self.lookout(room);
            if self.blocked(lookout, 0) {
                errors.push(format!("A pillar blocks room {n}'s opening."));
            }
        }
        for team in 0..2u8 {
            let count = self.spawns(team).len();
            if count < MAX_TEAM {
                errors.push(format!(
                    "Team {} needs at least {MAX_TEAM} spawns in its rooms (has {count}).",
                    team + 1
                ));
            }
        }
        let all: Vec<_> = (0..2u8).flat_map(|team| self.spawns(team)).collect();
        for (i, a) in all.iter().enumerate() {
            if all[i + 1..]
                .iter()
                .any(|b| a.distance_squared(*b) < i64::from(2 * r).pow(2))
            {
                errors.push("Spawns must be at least 0.9 m apart.".into());
                break;
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        // Every spawn must reach every other through walkable space.
        let reachable = self.reachable_from(all[0]);
        if all.iter().any(|p| !reachable(*p)) {
            errors
                .push("Every spawn must be able to reach the others; pillars seal one off.".into());
        }
        // No hiding corners: all of a room is visible from just outside it.
        for (i, room) in self.rooms.iter().enumerate() {
            let lookout = self.lookout(room);
            let hidden = self
                .samples(self.room_rect(room))
                .into_iter()
                .any(|p| self.walkable(p) && !self.line_of_sight(lookout, p));
            if hidden {
                errors.push(format!("Room {} has spots hidden from its opening.", i + 1));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Whether every point of `points` can walk to `from` (to the half
    /// metre the check samples at): every room of a town reachable from its
    /// arrivals, say.
    pub fn all_reachable(&self, from: Position, points: &[Position]) -> bool {
        let reachable = self.reachable_from(from);
        points.iter().all(|p| reachable(*p))
    }

    fn samples(&self, rect: Rect) -> Vec<Position> {
        let mut points = Vec::new();
        let mut x = rect.min.x;
        while x <= rect.max.x {
            let mut z = rect.min.z;
            while z <= rect.max.z {
                points.push(Position { x, z });
                z += SAMPLE;
            }
            x += SAMPLE;
        }
        points
    }

    /// Flood fill over a grid of walkable sample points; returns a membership
    /// test that snaps a position to its nearest grid point.
    fn reachable_from(&self, start: Position) -> impl Fn(Position) -> bool {
        let reach = (self
            .edge_distance(Edge::North)
            .max(self.edge_distance(Edge::West))
            + self.rooms.iter().map(|room| room.depth).max().unwrap_or(0))
        .max(
            self.areas
                .iter()
                .flat_map(|area| [area.min.x, area.min.z, area.max.x, area.max.z])
                .map(i32::abs)
                .max()
                .unwrap_or(0),
        );
        let cells = reach / SAMPLE + 1;
        let size = (2 * cells + 1) as usize;
        let index = move |p: Position| {
            let i = (p.x + SAMPLE / 2).div_euclid(SAMPLE) + cells;
            let j = (p.z + SAMPLE / 2).div_euclid(SAMPLE) + cells;
            ((0..size as i32).contains(&i) && (0..size as i32).contains(&j))
                .then_some((i as usize, j as usize))
        };
        let point = move |i: usize, j: usize| Position {
            x: (i as i32 - cells) * SAMPLE,
            z: (j as i32 - cells) * SAMPLE,
        };
        let mut seen = vec![false; size * size];
        // Spawns sit off-grid; start from the walkable grid point nearest it.
        let mut stack: Vec<(usize, usize)> = index(start)
            .into_iter()
            .chain(self.near_cells(start, &index))
            .filter(|&(i, j)| self.walkable(point(i, j)))
            .take(1)
            .collect();
        while let Some((i, j)) = stack.pop() {
            if std::mem::replace(&mut seen[i * size + j], true) {
                continue;
            }
            for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (ni, nj) = (i as i32 + di, j as i32 + dj);
                if (0..size as i32).contains(&ni)
                    && (0..size as i32).contains(&nj)
                    && !seen[ni as usize * size + nj as usize]
                    && self.walkable(point(ni as usize, nj as usize))
                {
                    stack.push((ni as usize, nj as usize));
                }
            }
        }
        move |p: Position| {
            index(p).into_iter().any(|(i, j)| {
                [(0i32, 0i32), (1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(di, dj)| {
                        let (ni, nj) = (i as i32 + di, j as i32 + dj);
                        (0..size as i32).contains(&ni)
                            && (0..size as i32).contains(&nj)
                            && seen[ni as usize * size + nj as usize]
                    })
            })
        }
    }

    fn near_cells(
        &self,
        p: Position,
        index: &impl Fn(Position) -> Option<(usize, usize)>,
    ) -> Vec<(usize, usize)> {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .filter_map(|(dx, dz)| {
                index(Position {
                    x: p.x + dx * SAMPLE,
                    z: p.z + dz * SAMPLE,
                })
            })
            .collect()
    }
}

pub(crate) fn segments_intersect(a: Position, b: Position, c: Position, d: Position) -> bool {
    fn cross(a: Position, b: Position, c: Position) -> i64 {
        (i64::from(b.x) - i64::from(a.x)) * (i64::from(c.z) - i64::from(a.z))
            - (i64::from(b.z) - i64::from(a.z)) * (i64::from(c.x) - i64::from(a.x))
    }
    let overlaps = a.x.min(b.x) <= c.x.max(d.x)
        && c.x.min(d.x) <= a.x.max(b.x)
        && a.z.min(b.z) <= c.z.max(d.z)
        && c.z.min(d.z) <= a.z.max(b.z);
    overlaps
        && cross(a, b, c).signum() * cross(a, b, d).signum() <= 0
        && cross(c, d, a).signum() * cross(c, d, b).signum() <= 0
}

/// Synthetic layout for rules tests: the shape of the default colosseum.
#[cfg(test)]
pub(crate) fn fixture() -> Layout {
    let pillar = |x, z| Pillar {
        center: Position { x, z },
        half_x: 4_500,
        half_z: 4_500,
    };
    let room = |team, edge| Room {
        team,
        edge,
        offset: 0,
        width: 6_000,
        depth: 11_000,
        held_back: 0,
        spawns: vec![
            Spawn {
                across: 0,
                back: 5_000,
            },
            Spawn {
                across: -2_000,
                back: 5_000,
            },
            Spawn {
                across: 2_000,
                back: 5_000,
            },
        ],
    };
    Layout {
        half_x: 54_000,
        half_z: 42_000,
        pillars: vec![
            pillar(-21_000, -15_000),
            pillar(21_000, -15_000),
            pillar(-21_000, 15_000),
            pillar(21_000, 15_000),
        ],
        rooms: vec![room(0, Edge::South), room(1, Edge::North)],
        areas: Vec::new(),
        blocks: Vec::new(),
        rounds: Vec::new(),
        risen: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed gate (ADR 0119) keeps a body a radius inside its room's
    /// opening: every spawn stands in its room's gated region, the region
    /// lies within the room, and a point just out on the floor is held by
    /// the room's walkable region but not its gated one.
    #[test]
    fn gated_regions_hold_the_spawns_behind_the_opening() {
        let layout = fixture();
        for room in &layout.rooms {
            let gated = layout.gated_region(room);
            let inside = layout.room_rect(room);
            assert!(inside.contains(gated.min) && inside.contains(gated.max));
            for spawn in &room.spawns {
                let at = layout.spawn_position(room, *spawn);
                assert!(gated.contains(at), "{at:?}");
                assert_eq!(layout.room_holding(at), Some(room));
            }
            let doorway = layout.edge_point(room.edge, room.offset, BODY_RADIUS - 1);
            assert!(!gated.contains(doorway));
            assert_eq!(
                gated.nearest(doorway),
                layout.edge_point(room.edge, room.offset, BODY_RADIUS)
            );
            let floor = layout.edge_point(room.edge, room.offset, -ROOM_OVERLAP / 2);
            assert_eq!(layout.room_holding(floor), Some(room));
        }
        assert_eq!(layout.room_holding(Position { x: 0, z: 0 }), None);
    }

    /// A long wall stops bodies and sight at any height; a low block stops
    /// neither sight nor whoever stands on it.
    #[test]
    fn walls_hide_and_low_blocks_do_not() {
        let rect = Rect {
            min: Position {
                x: -1_750,
                z: -10_000,
            },
            max: Position {
                x: 1_750,
                z: 10_000,
            },
        };
        let mut layout = fixture();
        let (west, east) = (
            Position {
                x: -5_000,
                z: 2_000,
            },
            Position {
                x: 5_000,
                z: -3_000,
            },
        );
        assert!(layout.line_of_sight(west, east));
        layout.blocks.push(Block::wall(rect));
        assert!(!layout.line_of_sight(west, east) && !layout.line_of_sight(east, west));
        // Along its face, past its end, and from within.
        let along = Position {
            x: -5_000,
            z: -9_000,
        };
        assert!(layout.line_of_sight(west, along));
        let past = |x| Position { x, z: 10_001 };
        assert!(layout.line_of_sight(past(-5_000), past(5_000)));
        assert!(!layout.line_of_sight(Position { x: 0, z: 0 }, Position { x: 0, z: 20_000 }));
        let middle = Position { x: 0, z: 0 };
        assert!(!layout.walkable_at(middle, 1_000_000));
        assert_eq!(layout.top_at(middle), 0);
        layout.blocks[0] = Block {
            rect,
            top: 1_250,
            hides: false,
        };
        assert!(layout.line_of_sight(west, east));
        assert!(!layout.walkable(middle) && layout.walkable_at(middle, 1_250));
        assert_eq!(layout.ground(middle, 1_250), 1_250);
    }

    /// A gate that swings in holds bodies back behind its leaves' sweep.
    #[test]
    fn a_gate_that_swings_in_keeps_its_sweep_clear() {
        let mut layout = fixture();
        layout.rooms[0].held_back = 3_000;
        let gated = layout.gated_region(&layout.rooms[0]);
        assert_eq!(gated.min.z, layout.half_z + 3_000 + BODY_RADIUS);
        assert_eq!(layout.validate(), Ok(()));
        layout.rooms[0].held_back = 5_000;
        let errors = layout.validate().unwrap_err().join(" ");
        assert!(errors.contains("clear of its gate"), "{errors}");
    }

    #[test]
    fn fixture_is_valid_and_rooms_have_no_corners() {
        let layout = fixture();
        assert_eq!(layout.validate(), Ok(()));
        for room in &layout.rooms {
            // Straight back: the interior is exactly the opening's width.
            let rect = layout.room_rect(room);
            let span = match room.edge {
                Edge::North | Edge::South => rect.max.x - rect.min.x,
                Edge::West | Edge::East => rect.max.z - rect.min.z,
            };
            assert_eq!(span, room.width);
        }
    }

    #[test]
    fn invalid_layouts_explain_what_to_fix() {
        let message = |edit: fn(&mut Layout)| {
            let mut layout = fixture();
            edit(&mut layout);
            layout.validate().unwrap_err().join(" ")
        };
        assert!(message(|l| l.half_x = 5_000).contains("Floor width"));
        assert!(message(|l| l.pillars[0].center.x = -52_000).contains("entirely on the floor"));
        assert!(message(|l| l.rooms[0].width = 1_000).contains("at least"));
        assert!(message(|l| l.rooms[0].offset = 50_500).contains("corners"));
        assert!(message(|l| l.rooms[1].spawns.truncate(2)).contains("Team 2 needs"));
        assert!(message(|l| l.rooms[0].spawns[1].across = 0).contains("0.9 m apart"));
        assert!(message(|l| l.rooms[0].spawns[0].back = 20_000).contains("inside the room"));
        assert!(
            message(|l| l.pillars.push(Pillar {
                center: Position { x: 0, z: 40_000 },
                half_x: 4_000,
                half_z: 1_500,
            }))
            .contains("blocks room 1")
        );
        // A wall-to-wall pillar seals the opposing room's half off.
        assert!(
            message(|l| l.pillars.push(Pillar {
                center: Position { x: 0, z: 0 },
                half_x: 54_000,
                half_z: 1_000,
            }))
            .contains("reach the others")
        );
        assert!(
            message(|l| {
                let mut room = l.rooms[0].clone();
                room.offset = 4_000;
                l.rooms.push(room);
            })
            .contains("overlap")
        );
    }

    #[test]
    fn rooms_open_only_through_their_own_width_and_hide_nothing() {
        let layout = fixture();
        let south = &layout.rooms[0];
        let lookout = layout.lookout(south);
        for p in layout.samples(layout.room_rect(south)) {
            if layout.walkable(p) {
                assert!(layout.line_of_sight(lookout, p), "{p:?}");
            }
        }
        // Beside the opening the pit wall blocks sight into the room.
        assert!(!layout.line_of_sight(
            Position {
                x: 2_000,
                z: 46_000
            },
            Position {
                x: 8_000,
                z: 39_000
            }
        ));
        // Rooms on any edge work the same way.
        let mut east = fixture();
        east.rooms[0].edge = Edge::East;
        assert_eq!(east.validate(), Ok(()));
        let spawn = east.spawns(0)[0];
        assert!(spawn.x > east.half_x && east.walkable(spawn));
    }

    #[test]
    fn fast_line_of_sight_matches_explicit_walls_and_pillars_across_room_counts() {
        let reference_los = |layout: &Layout, start: Position, end: Position| {
            if layout
                .walls()
                .iter()
                .any(|&(a, b)| segments_intersect(start, end, a, b))
            {
                return false;
            }
            !layout.pillars.iter().any(|pillar| {
                let corners = pillar.corners();
                if outline_inside(&corners, start) || outline_inside(&corners, end) {
                    return true;
                }
                outline_edges(&corners).any(|(a, b)| segments_intersect(start, end, a, b))
            })
        };
        let mut two_on_south = fixture();
        two_on_south.rooms[0].offset = -12_000;
        let mut second_south = two_on_south.rooms[0].clone();
        second_south.offset = 12_000;
        two_on_south.rooms.push(second_south);
        assert_eq!(two_on_south.validate(), Ok(()));

        for layout in [fixture(), two_on_south] {
            let points = [
                Position { x: 0, z: 0 },
                Position {
                    x: -21_000,
                    z: -15_000,
                },
                Position {
                    x: -25_500,
                    z: -15_000,
                },
                Position {
                    x: -25_501,
                    z: -15_000,
                },
                Position {
                    x: -16_000,
                    z: -15_000,
                },
                Position {
                    x: 21_000,
                    z: 20_000,
                },
                Position { x: 0, z: 42_000 },
                Position { x: 0, z: 47_000 },
                Position {
                    x: -12_000,
                    z: 47_000,
                },
                Position {
                    x: 12_000,
                    z: 47_000,
                },
                Position {
                    x: 8_000,
                    z: 39_000,
                },
                Position {
                    x: 2_000,
                    z: 46_000,
                },
                Position { x: 0, z: -47_000 },
                Position {
                    x: 53_500,
                    z: 10_000,
                },
                Position { x: -54_000, z: 0 },
            ];
            for &a in &points {
                for &b in &points {
                    assert_eq!(
                        layout.line_of_sight(a, b),
                        reference_los(&layout, a, b),
                        "mismatch between {a:?} and {b:?}"
                    );
                }
            }
        }
    }

    /// A small town: a 20 m floor, a street east of it, and a room north
    /// of the street entered through a 3 m doorway in its 0.5 m wall, with a
    /// counter in the room.
    fn town() -> Layout {
        let rect = |min_x, min_z, max_x, max_z| Rect {
            min: Position { x: min_x, z: min_z },
            max: Position { x: max_x, z: max_z },
        };
        Layout {
            half_x: 10_000,
            half_z: 10_000,
            areas: vec![
                // The street, reaching 1 m onto the floor.
                rect(9_000, -3_000, 40_000, 3_000),
                // The doorway, through the wall (z −3.5 to −3) and 1.2 m
                // into the street and the room.
                rect(20_000, -4_700, 23_000, -1_800),
                // The room.
                rect(15_000, -12_000, 28_000, -3_500),
            ],
            blocks: vec![Block::tall(rect(17_000, -10_000, 26_000, -9_200))],
            ..Layout::default()
        }
    }

    fn walk(layout: &Layout, at: Position, step: Position, ticks: u32) -> Position {
        walk_at(layout, at, step, ticks, 0)
    }

    fn walk_at(
        layout: &Layout,
        mut at: Position,
        step: Position,
        ticks: u32,
        feet: i32,
    ) -> Position {
        for _ in 0..ticks {
            at = layout.slide_at(at, step, feet);
        }
        at
    }

    #[test]
    fn areas_extend_the_floor_and_join_where_they_overlap() {
        let town = town();
        assert!(town.walkable(Position { x: 30_000, z: 0 }), "the street");
        assert!(
            !town.walkable(Position {
                x: 30_000,
                z: 2_800
            }),
            "a radius from its edge"
        );
        // From the floor along the street: joined by the 1 m overlap.
        let east = walk(
            &town,
            Position { x: 0, z: 0 },
            Position { x: 240, z: 0 },
            150,
        );
        assert!(east.x > 35_000, "{east:?}");
        // Up the street's side wall: stopped a radius short of it.
        let side = walk(
            &town,
            Position { x: 30_000, z: 0 },
            Position { x: 0, z: -240 },
            40,
        );
        assert_eq!(side.z, -3_000 + BODY_RADIUS, "{side:?}");
        // Through the doorway into the room, and up to the counter.
        let inside = walk(
            &town,
            Position { x: 21_500, z: 0 },
            Position { x: 0, z: -240 },
            60,
        );
        assert!(
            inside.z < -6_000 && inside.z > -9_200 + BODY_RADIUS - 1,
            "{inside:?}"
        );
        assert!(town.walkable(inside));
        // Beside the doorway the wall holds.
        let wall = walk(
            &town,
            Position { x: 17_000, z: 0 },
            Position { x: 0, z: -240 },
            60,
        );
        assert_eq!(wall.z, -3_000 + BODY_RADIUS, "{wall:?}");
        // Every corner of the room can be reached from the floor.
        let corners = [
            Position {
                x: 15_600,
                z: -11_400,
            },
            Position {
                x: 27_400,
                z: -11_400,
            },
            Position {
                x: 27_400,
                z: -4_000,
            },
        ];
        assert!(town.all_reachable(Position { x: 0, z: 0 }, &corners));
        assert!(!town.all_reachable(
            Position { x: 0, z: 0 },
            &[Position {
                x: 21_000,
                z: -9_600
            }]
        ));
    }

    #[test]
    fn bodies_slide_along_blocks_and_round_their_corners() {
        let town = town();
        let block = town.blocks[0].rect;
        // Walking into the counter's face at a slant keeps the sideways part.
        let start = Position {
            x: 20_000,
            z: -7_000,
        };
        let end = walk(&town, start, Position { x: 170, z: -170 }, 60);
        assert!(!block.near(end, BODY_RADIUS - 1), "{end:?}");
        assert!(end.x > start.x + 5_000, "slid along the counter: {end:?}");
        // Never inside it, however it is approached.
        for x in (15_500..27_500).step_by(500) {
            let at = walk(
                &town,
                Position { x, z: -5_000 },
                Position { x: 0, z: -240 },
                40,
            );
            assert!(!block.near(at, BODY_RADIUS - 5), "{at:?}");
        }
        // A step into it is pushed out to its face.
        let pressed = town.slide(
            Position {
                x: 21_000,
                z: -8_700,
            },
            Position { x: 0, z: -240 },
        );
        assert!(!block.near(pressed, BODY_RADIUS - 1), "{pressed:?}");
        assert!(pressed.z > -9_200, "back on the street side: {pressed:?}");
    }

    #[test]
    fn a_player_running_straight_into_something_stops_and_is_not_pushed_aside() {
        let run = |layout: &Layout, from: Position, step: Position| {
            (0..80).fold(from, |at, _| {
                let next = layout.step_at(at, step, 0);
                assert!(layout.walkable(next), "{next:?}");
                next
            })
        };
        // A round thing, met off its middle: the old slide went round it.
        let mut town = town();
        let center = Position { x: 0, z: 0 };
        town.blocks.clear();
        town.rounds = vec![Round {
            center,
            radius: 2_000,
            inner: 0,
            top: i32::MAX,
        }];
        let north = Position { x: 0, z: -240 };
        for x in [-1_200, 0, 700, 1_500] {
            let at = run(&town, Position { x, z: 6_000 }, north);
            assert_eq!(at.x, x, "pushed aside");
            let gap = at.distance_squared(center).isqrt() - i64::from(2_000 + BODY_RADIUS);
            assert!((0..=10).contains(&gap), "short of its face: {gap}");
            assert!(town.stops(at, north, 0));
        }
        // Grazed, it is passed.
        let x = 2_000 + BODY_RADIUS - 300;
        assert!(run(&town, Position { x, z: 6_000 }, north).z < -4_000);
        // A straight wall: 60 degrees into it stops, 30 glides along it.
        let layout = fixture();
        let from = Position {
            x: layout.half_x - 3_000,
            z: 0,
        };
        let steep = run(&layout, from, Position { x: 208, z: 120 });
        assert!((steep.x - from.x) * 120 / 208 - steep.z < 10, "{steep:?}");
        assert!(steep.z < 2_000);
        let shallow = run(&layout, from, Position { x: 120, z: 208 });
        assert!(shallow.z > 10_000, "{shallow:?}");
    }

    #[test]
    fn feet_above_a_blocks_top_pass_over_it_and_stand_on_it() {
        let mut town = town();
        // A crate 900 mm tall inside the doorway's room, in front of the
        // counter; the counter stays tall.
        let low = Rect {
            min: Position {
                x: 21_000,
                z: -6_000,
            },
            max: Position {
                x: 22_000,
                z: -5_000,
            },
        };
        town.blocks.push(Block {
            rect: low,
            top: 900,
            hides: false,
        });
        let before = Position {
            x: 21_500,
            z: -3_000,
        };
        let step = Position { x: 0, z: -240 };
        // On the floor, and still below its top, it stops a body.
        for feet in [0, 899] {
            let at = walk_at(&town, before, step, 20, feet);
            assert!(!low.near(at, BODY_RADIUS - 1), "feet {feet}: {at:?}");
        }
        // At or above its top the body walks over it.
        let over = walk_at(&town, before, step, 20, 900);
        assert!(over.z < -6_000 + BODY_RADIUS, "{over:?}");
        // Standing on it: its top is the ground there, for feet at or above
        // it; lower feet (beside it) have the floor.
        let on = Position {
            x: 21_500,
            z: -5_500,
        };
        assert_eq!(town.ground(on, 900), 900);
        assert_eq!(town.ground(on, 1_300), 900);
        assert_eq!(town.ground(on, 899), 0);
        assert_eq!(town.top_at(on), 900);
        // A centre a little past its edge still stands on it; farther out
        // (though the body still overlaps it) is over the floor.
        let edge = Position {
            x: 21_500,
            z: -5_000 + FOOTING,
        };
        assert_eq!(town.ground(edge, 900), 900);
        let clear = Position {
            x: 21_500,
            z: -5_000 + FOOTING + 1,
        };
        assert_eq!(town.ground(clear, 900), 0);
        // On the floor nothing stands it there, and a tall block is never
        // a surface.
        assert!(!town.walkable(on));
        assert!(town.walkable_at(on, 900));
        let counter = Position {
            x: 21_000,
            z: -9_600,
        };
        assert_eq!(town.top_at(counter), 0);
        assert!(!town.walkable_at(counter, i32::MAX - 1));
    }

    #[test]
    fn a_towns_floor_edge_is_open_to_sight() {
        let town = town();
        // From the floor down the street: across the floor's edge.
        assert!(town.line_of_sight(Position { x: 0, z: 0 }, Position { x: 35_000, z: 0 }));
        assert!(town.walls().is_empty());
        // An arena floor's edge still blocks it.
        assert!(!fixture().walls().is_empty());
    }
}
