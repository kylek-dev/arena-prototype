//! The hub's place ([ADR 0057](../../../docs/decisions/0057-hub-on-the-world-server.md)):
//! the graybox plaza a hub world (`Arena::hub`) runs on, where its training
//! enemies stand and where arrivals appear. The rules are the arena's own;
//! this is only the map. Integer millimetres, no clocks, I/O or rendering.

use crate::arena::{BODY_RADIUS, HALF_TURN, Position};
use crate::hub_plan::{AREAS, BLOCKS};
use crate::map::{Block, Layout, Pillar, Rect};

/// The plaza is a square floor `2 × PLAZA_HALF` on a side (80 m).
pub const PLAZA_HALF: i32 = 40_000;
/// Arrival places are laid out for this many players: at least a full hub
/// world (`arena::HUB_PLAYER_CAP`, 20 since 2026-12-15; checked at compile
/// time); laid out for the 40 a world held before. Arrivals take them in
/// turn by fighter id.
pub const MAX_HUB_PLAYERS: usize = 40;

/// A solid round column standing on the plaza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column {
    pub center: Position,
    pub radius: i32,
}

/// The graybox plaza: a fountain in the middle and four columns around it.
pub const COLUMNS: [Column; 5] = [
    Column {
        center: Position { x: 0, z: 0 },
        radius: 4_000,
    },
    Column {
        center: Position {
            x: -16_000,
            z: -16_000,
        },
        radius: 1_500,
    },
    Column {
        center: Position {
            x: 16_000,
            z: -16_000,
        },
        radius: 1_500,
    },
    Column {
        center: Position {
            x: -16_000,
            z: 16_000,
        },
        radius: 1_500,
    },
    Column {
        center: Position {
            x: 16_000,
            z: 16_000,
        },
        radius: 1_500,
    },
];

fn rect([min_x, min_z, max_x, max_z]: [i32; 4]) -> Rect {
    Rect {
        min: Position { x: min_x, z: min_z },
        max: Position { x: max_x, z: max_z },
    }
}

/// The town as an arena map, for hub worlds on the world server (ADR 0057):
/// the plaza's square floor, each column a regular hexagonal pillar
/// inscribed in the round column (corners on its circle, so it stands
/// inside the column and nobody is pushed out of a place the door's hub
/// allowed), no rooms, and the town plan's streets, squares, doorways,
/// interiors and blocks beyond it ([ADR 0081](../../../docs/decisions/0081-hub-town-master-plan.md)).
pub fn plaza() -> Layout {
    Layout {
        half_x: PLAZA_HALF,
        half_z: PLAZA_HALF,
        pillars: COLUMNS
            .iter()
            .map(|column| Pillar {
                center: column.center,
                half_x: column.radius,
                // A regular hexagon's flat faces: radius × √3 / 2.
                half_z: column.radius * 866 / 1000,
            })
            .collect(),
        rooms: Vec::new(),
        areas: AREAS.into_iter().map(rect).collect(),
        blocks: BLOCKS
            .iter()
            .map(|&[min_x, min_z, max_x, max_z, top]| Block {
                rect: rect([min_x, min_z, max_x, max_z]),
                top,
            })
            .collect(),
    }
}

/// A digest of the town's layout (its floor, pillars, areas and blocks with
/// their tops),
/// FNV-1a over their little-endian numbers: `Welcome.map` for hub worlds,
/// so a client with another town notices.
pub fn plaza_digest() -> u64 {
    let layout = plaza();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut write = |value: i32| {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    write(layout.half_x);
    write(layout.half_z);
    for pillar in &layout.pillars {
        for value in [
            pillar.center.x,
            pillar.center.z,
            pillar.half_x,
            pillar.half_z,
        ] {
            write(value);
        }
    }
    for area in &layout.areas {
        for value in [area.min.x, area.min.z, area.max.x, area.max.z] {
            write(value);
        }
    }
    for Block { rect, top } in &layout.blocks {
        for value in [rect.min.x, rect.min.z, rect.max.x, rect.max.z, *top] {
            write(value);
        }
    }
    hash
}

/// Where a hub world's training enemies stand, and their facing: a row
/// along the south edge of the training yard, west to east, each under
/// its healing dummy across the sand and facing it (north, facing 0), so
/// the two rows face each other (the user's request of 2026-12-16; they
/// stood in a row north of the fountain facing the arrivals before).
pub const TRAINING_POSTS: [(Position, u16); 4] = [
    (
        Position {
            x: -12_000,
            z: -20_000,
        },
        0,
    ),
    (
        Position {
            x: -6_000,
            z: -20_000,
        },
        0,
    ),
    (
        Position {
            x: 6_000,
            z: -20_000,
        },
        0,
    ),
    (
        Position {
            x: 12_000,
            z: -20_000,
        },
        0,
    ),
];

/// Where a hub world's healing dummies stand, and their facing (ADR 0075
/// amended 2026-12-15, the user's request): friendly posts to heal, a row
/// along the north edge of the training yard, facing south toward the
/// training enemies across the sand (amended 2026-12-16).
pub const HEALING_POSTS: [(Position, u16); 4] = [
    (
        Position {
            x: -12_000,
            z: -29_000,
        },
        HALF_TURN,
    ),
    (
        Position {
            x: -6_000,
            z: -29_000,
        },
        HALF_TURN,
    ),
    (
        Position {
            x: 6_000,
            z: -29_000,
        },
        HALF_TURN,
    ),
    (
        Position {
            x: 12_000,
            z: -29_000,
        },
        HALF_TURN,
    ),
];

/// Where a hub world's tank dummy stands, and its facing (the user's
/// request of 2026-12-21): in the middle of the training yard, between the
/// two rows of posts and facing south toward the arrivals' avenue, far
/// enough from every other post that someone practising on one stands
/// out of its reach.
pub const TANK_POSTS: [(Position, u16); 1] = [(Position { x: 0, z: -24_500 }, HALF_TURN)];

/// Every practice post of a hub world (training enemies, then healing
/// dummies, then tank dummies): the slots a fresh world fills first, in
/// this order.
pub const POSTS: usize = TRAINING_POSTS.len() + HEALING_POSTS.len() + TANK_POSTS.len();

/// Where arrivals appear: rows south of the fountain, one place per player
/// of a full instance, so a crowd arriving together does not stand in one
/// spot.
pub const SPAWN: Position = Position { x: 0, z: 24_000 };
const SPAWN_SPACING: i32 = 1_500;
const SPAWN_PER_ROW: u32 = 8;
const SPAWN_ROWS: u32 = MAX_HUB_PLAYERS.div_ceil(SPAWN_PER_ROW as usize) as u32;

// Columns stand apart and well inside the edge, so pushing out of one never
// lands in another or outside the plaza.
const _: () = {
    let mut i = 0;
    while i < COLUMNS.len() {
        let a = COLUMNS[i];
        let reach = a.radius + BODY_RADIUS;
        assert!(a.center.x.abs() + reach < PLAZA_HALF - BODY_RADIUS);
        assert!(a.center.z.abs() + reach < PLAZA_HALF - BODY_RADIUS);
        let mut j = i + 1;
        while j < COLUMNS.len() {
            let b = COLUMNS[j];
            let (dx, dz) = (
                (a.center.x - b.center.x) as i64,
                (a.center.z - b.center.z) as i64,
            );
            let gap = (reach + b.radius + BODY_RADIUS) as i64;
            assert!(dx * dx + dz * dz > gap * gap);
            j += 1;
        }
        i += 1;
    }
    // Spawn rows stay clear of the fountain and inside the plaza.
    assert!(SPAWN.z - COLUMNS[0].radius - BODY_RADIUS > 0);
    assert!(SPAWN.z + SPAWN_ROWS as i32 * SPAWN_SPACING < PLAZA_HALF - BODY_RADIUS);
};

/// The nearest walkable place to `position`: inside the plaza's edge and
/// pushed out of any column it overlaps, along the line from its centre.
pub fn settle(position: Position) -> Position {
    let limit = PLAZA_HALF - BODY_RADIUS;
    let mut at = Position {
        x: position.x.clamp(-limit, limit),
        z: position.z.clamp(-limit, limit),
    };
    for column in COLUMNS {
        let reach = column.radius + BODY_RADIUS;
        let (dx, dz) = (at.x - column.center.x, at.z - column.center.z);
        let distance_squared = i64::from(dx).pow(2) + i64::from(dz).pow(2);
        if distance_squared >= i64::from(reach).pow(2) {
            continue;
        }
        // Dead centre has no direction: step out to the south.
        let (dx, dz, distance) = if distance_squared == 0 {
            (0, 1, 1)
        } else {
            (dx, dz, (distance_squared as u64).isqrt().max(1) as i32)
        };
        // Round outward so the result is never still inside.
        let out = |d: i32| {
            let scaled = i64::from(d) * i64::from(reach);
            (scaled + scaled.signum() * (i64::from(distance) - 1)) / i64::from(distance)
        };
        at = Position {
            x: column.center.x + out(dx) as i32,
            z: column.center.z + out(dz) as i32,
        };
    }
    // Columns sit well inside the edge, so pushing out never leaves it.
    at
}

/// The `index`th arrival's place: rows of eight south of [`SPAWN`], one
/// place for each player of a full instance, then the same places again.
pub fn spawn_point(index: u32) -> Position {
    let row = (index / SPAWN_PER_ROW) % SPAWN_ROWS;
    let column = (index % SPAWN_PER_ROW) as i32 - (SPAWN_PER_ROW as i32 / 2);
    settle(Position {
        x: SPAWN.x + column * SPAWN_SPACING + SPAWN_SPACING / 2,
        z: SPAWN.z + row as i32 * SPAWN_SPACING,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside_a_column(at: Position) -> bool {
        COLUMNS.iter().any(|column| {
            at.distance_squared(column.center) < i64::from(column.radius + BODY_RADIUS).pow(2)
        })
    }

    #[test]
    fn keeps_players_inside_the_plaza_and_out_of_columns() {
        // Any place settles to a walkable one, including dead centres and far away.
        for raw in [
            Position { x: 0, z: 0 },
            Position {
                x: 16_000,
                z: 16_000,
            },
            Position {
                x: i32::MAX,
                z: i32::MIN,
            },
            Position {
                x: -16_100,
                z: -15_900,
            },
        ] {
            let at = settle(raw);
            assert!(!inside_a_column(at), "{raw:?} -> {at:?}");
            assert_eq!(settle(at), at, "settling is stable");
        }
    }

    #[test]
    fn healing_posts_stand_on_open_floor_apart_from_everyone() {
        let town = plaza();
        let arrivals: Vec<_> = (0..MAX_HUB_PLAYERS as u32).map(spawn_point).collect();
        for (post, facing) in HEALING_POSTS {
            assert!(town.walkable(post), "{post:?}");
            assert!(!inside_a_column(post));
            assert_eq!(facing, HALF_TURN);
            for (other, _) in TRAINING_POSTS.iter().chain(&HEALING_POSTS) {
                if *other != post {
                    assert!(post.distance_squared(*other) >= i64::from(4 * BODY_RADIUS).pow(2));
                }
            }
            for arrival in &arrivals {
                assert!(post.distance_squared(*arrival) >= 10_000_i64.pow(2));
            }
        }
    }

    /// The user's request of 2026-12-16: each training enemy stands under
    /// its healing dummy across the yard, west to east, the rows facing
    /// each other.
    #[test]
    fn training_posts_line_up_under_the_healing_posts_facing_them() {
        let town = plaza();
        let arrivals: Vec<_> = (0..MAX_HUB_PLAYERS as u32).map(spawn_point).collect();
        for (&(post, facing), &(healer, healer_facing)) in TRAINING_POSTS.iter().zip(&HEALING_POSTS)
        {
            assert!(town.walkable(post), "{post:?}");
            assert!(!inside_a_column(post));
            assert_eq!(post.x, healer.x, "under its healing dummy");
            assert!(post.z > healer.z, "south of it");
            // Each looks at the other.
            let (x, z) = crate::area::facing_direction(facing);
            assert!(x == 0 && z < 0, "faces north: {facing}");
            let (x, z) = crate::area::facing_direction(healer_facing);
            assert!(x == 0 && z > 0, "faces south: {healer_facing}");
            for (other, _) in TRAINING_POSTS.iter().chain(&HEALING_POSTS) {
                if *other != post {
                    assert!(post.distance_squared(*other) >= i64::from(4 * BODY_RADIUS).pow(2));
                }
            }
            for arrival in &arrivals {
                assert!(post.distance_squared(*arrival) >= 10_000_i64.pow(2));
            }
        }
        assert!(
            TRAINING_POSTS
                .windows(2)
                .all(|pair| pair[0].0.x < pair[1].0.x)
        );
    }

    /// The user's request of 2026-12-21: the tank dummy stands on open
    /// sand between the rows, and nobody standing at another post's side
    /// (a body's width from it) is within its reach.
    #[test]
    fn the_tank_post_stands_clear_of_the_other_posts() {
        let town = plaza();
        let reach = crate::data::CombatData::embedded()
            .rules()
            .hub
            .tank_dummy_reach_mm;
        let arrivals: Vec<_> = (0..MAX_HUB_PLAYERS as u32).map(spawn_point).collect();
        for (post, _) in TANK_POSTS {
            assert!(town.walkable(post), "{post:?}");
            assert!(!inside_a_column(post));
            for (other, _) in TRAINING_POSTS.iter().chain(&HEALING_POSTS) {
                let clear = i64::from(reach) + i64::from(2 * BODY_RADIUS);
                assert!(post.distance_squared(*other) > clear.pow(2), "{other:?}");
            }
            for arrival in &arrivals {
                assert!(post.distance_squared(*arrival) >= 10_000_i64.pow(2));
            }
        }
    }

    #[test]
    fn spawns_apart_on_walkable_ground() {
        let points: Vec<_> = (0..MAX_HUB_PLAYERS as u32).map(spawn_point).collect();
        for (i, a) in points.iter().enumerate() {
            assert!(!inside_a_column(*a));
            for b in &points[i + 1..] {
                if a != b {
                    assert!(a.distance_squared(*b) >= i64::from(SPAWN_SPACING).pow(2));
                }
            }
        }
        // Every player of a full instance has a place of their own; then
        // the rows repeat rather than walking off the plaza.
        let distinct: std::collections::HashSet<_> = points.iter().map(|p| (p.x, p.z)).collect();
        assert_eq!(distinct.len(), MAX_HUB_PLAYERS);
        assert_eq!(spawn_point(0), spawn_point(MAX_HUB_PLAYERS as u32));
    }

    #[test]
    fn every_street_square_and_room_of_the_town_is_reachable_from_the_arrivals() {
        let town = plaza();
        // A walkable point in each area: its middle, or failing that (a
        // block standing there) the first walkable point on a half-metre grid.
        let points: Vec<Position> = town
            .areas
            .iter()
            .map(|area| {
                let inner = area.shrunk(BODY_RADIUS);
                let middle = Position {
                    x: (inner.min.x + inner.max.x) / 2,
                    z: (inner.min.z + inner.max.z) / 2,
                };
                if town.walkable(middle) {
                    return middle;
                }
                (inner.min.x..=inner.max.x)
                    .step_by(500)
                    .flat_map(|x| {
                        (inner.min.z..=inner.max.z)
                            .step_by(500)
                            .map(move |z| Position { x, z })
                    })
                    .find(|p| town.walkable(*p))
                    .unwrap_or_else(|| panic!("{area:?} has no walkable point"))
            })
            .collect();
        assert!(town.all_reachable(spawn_point(0), &points));
        // Blocks stand where bodies walk, each wholly inside the town.
        // Every block has a top (ADR 0141); furniture below a jump's apex
        // (1.32 m) can be stood on, and its top is the ground over it.
        let apex =
            crate::arena::JUMP_SPEED * (crate::arena::JUMP_SPEED / crate::arena::GRAVITY + 1) / 2;
        assert_eq!(apex, 1_320);
        let low: Vec<_> = town
            .blocks
            .iter()
            .filter(|block| block.top <= apex)
            .collect();
        assert!(
            low.len() >= 20,
            "only {} blocks can be jumped onto",
            low.len()
        );
        for block in &town.blocks {
            assert!(block.top > 0, "{block:?} has no height");
        }
        for block in low {
            let middle = Position {
                x: (block.rect.min.x + block.rect.max.x) / 2,
                z: (block.rect.min.z + block.rect.max.z) / 2,
            };
            assert!(town.ground(middle, apex) >= block.top, "{block:?}");
        }
        for block in &town.blocks {
            let corners = [block.rect.min, block.rect.max];
            assert!(
                corners.iter().all(|corner| town
                    .regions()
                    .iter()
                    .any(|region| region.shrunk(-BODY_RADIUS - 1).contains(*corner))),
                "{block:?} stands outside the town"
            );
        }
    }
}
