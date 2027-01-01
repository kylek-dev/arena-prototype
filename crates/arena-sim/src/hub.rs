//! The hub's place ([ADR 0195](../../../docs/decisions/0195-black-minster-hub.md)):
//! the close of the Black Minster, which a hub world (`Arena::hub`) runs on,
//! where its training posts stand and where arrivals appear. The rules are
//! the arena's own; this is only the map. Integer millimetres, no clocks,
//! I/O or rendering.

use crate::arena::{HALF_TURN, Position};
use crate::hub_plan::{AREAS, BLOCKS};
use crate::map::{Block, Layout, Pillar, Rect, Round};

/// The court before the minster: 40 m from the forge to the mirror, 42 m
/// from the minster's door south. The yard, the overlook, the causeway and
/// the minster's nave are areas joined to it (`hub_plan`).
pub const COURT_HALF_X: i32 = 20_000;
pub const COURT_HALF_Z: i32 = 21_000;
/// Arrival places are laid out for this many players: at least a full hub
/// world (`arena::HUB_PLAYER_CAP`, checked at compile time). Arrivals take
/// them in turn by fighter id.
pub const MAX_HUB_PLAYERS: usize = 24;

/// A round place kept clear for what stands there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column {
    pub center: Position,
    pub radius: i32,
}

/// The fountain in the middle of the rose. Its measures are
/// `scripts/hub/close_designs.py`'s; `tests/unit/test_hub_fountain.py`
/// checks these numbers against the model.
pub const FOUNTAIN: Column = Column {
    center: Position { x: 0, z: -2_000 },
    radius: 3_000,
};
/// The basin's rim: a ring of stone to jump onto and stand on.
pub const RIM_INNER: i32 = 2_500;
pub const RIM_TOP: i32 = 550;
/// The basin's floor, under the water.
pub const BASIN_FLOOR: i32 = 80;
/// The small bowl in the middle, with its gilt bud.
pub const HEART_RADIUS: i32 = 770;
pub const HEART_TOP: i32 = 1_340;

/// The three maples' beds: two before the court's middle, one at the
/// overlook.
pub const PLANTERS: [Column; 3] = [
    Column {
        center: Position {
            x: -16_500,
            z: 14_500,
        },
        radius: 1_500,
    },
    Column {
        center: Position {
            x: 16_500,
            z: 14_500,
        },
        radius: 1_500,
    },
    Column {
        center: Position {
            x: 30_600,
            z: 11_400,
        },
        radius: 1_500,
    },
];
/// A bed's kerb and earth, and the trunk of the tree in it.
pub const PLANTER_TOP: i32 = 500;
pub const TRUNK_RADIUS: i32 = 500;

/// The low round stone: the fountain's rim, floor and bowl, and the trees'
/// beds.
fn rounds() -> Vec<Round> {
    let ring = |radius, inner, top| Round {
        center: FOUNTAIN.center,
        radius,
        inner,
        top,
    };
    let mut rounds = vec![
        ring(FOUNTAIN.radius, RIM_INNER, RIM_TOP),
        ring(RIM_INNER, 0, BASIN_FLOOR),
        ring(HEART_RADIUS, 0, HEART_TOP),
    ];
    rounds.extend(PLANTERS.map(|bed| Round {
        center: bed.center,
        radius: bed.radius,
        inner: 0,
        top: PLANTER_TOP,
    }));
    rounds
}

fn rect([min_x, min_z, max_x, max_z]: [i32; 4]) -> Rect {
    Rect {
        min: Position { x: min_x, z: min_z },
        max: Position { x: max_x, z: max_z },
    }
}

/// The close as an arena map, for hub worlds on the world server: the
/// court's floor; the fountain and the trees' beds as low stone to jump
/// onto, with only the trunks as pillars; no rooms; and the plan's yard,
/// overlook, causeway, nave and blocks
/// ([ADR 0195](../../../docs/decisions/0195-black-minster-hub.md)).
pub fn plaza() -> Layout {
    Layout {
        half_x: COURT_HALF_X,
        half_z: COURT_HALF_Z,
        pillars: PLANTERS
            .map(|bed| Pillar {
                center: bed.center,
                half_x: TRUNK_RADIUS,
                // A regular hexagon's flat faces: radius × √3 / 2.
                half_z: TRUNK_RADIUS * 866 / 1000,
            })
            .to_vec(),
        rooms: Vec::new(),
        areas: AREAS.into_iter().map(rect).collect(),
        blocks: BLOCKS
            .iter()
            .map(|&[min_x, min_z, max_x, max_z, top]| Block {
                rect: rect([min_x, min_z, max_x, max_z]),
                top,
                hides: false,
            })
            .collect(),
        rounds: rounds(),
        risen: Vec::new(),
    }
}

/// A digest of the close's layout (its floor, pillars, areas, blocks and
/// rounds with their tops), FNV-1a over their little-endian numbers: `Welcome.map` for hub worlds,
/// so a client with another hub notices.
pub fn plaza_digest() -> u64 {
    // The layout is fixed, and the client compares with it every frame.
    static DIGEST: std::sync::LazyLock<u64> = std::sync::LazyLock::new(digest_plaza);
    *DIGEST
}

fn digest_plaza() -> u64 {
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
    for Block { rect, top, .. } in &layout.blocks {
        for value in [rect.min.x, rect.min.z, rect.max.x, rect.max.z, *top] {
            write(value);
        }
    }
    for round in &layout.rounds {
        for value in [
            round.center.x,
            round.center.z,
            round.radius,
            round.inner,
            round.top,
        ] {
            write(value);
        }
    }
    hash
}

/// Where a hub world's training enemies stand, and their facing: a row
/// along the south edge of the training yard, west to east, each under its
/// healing dummy across the ash and facing it (north, facing 0), so the two
/// rows face each other (the user's request of 2026-12-16).
pub const TRAINING_POSTS: [(Position, u16); 4] = [
    (
        Position {
            x: -34_500,
            z: 11_200,
        },
        0,
    ),
    (
        Position {
            x: -30_500,
            z: 11_200,
        },
        0,
    ),
    (
        Position {
            x: -26_500,
            z: 11_200,
        },
        0,
    ),
    (
        Position {
            x: -22_500,
            z: 11_200,
        },
        0,
    ),
];

/// Where a hub world's healing dummies stand, and their facing (ADR 0075
/// amended 2026-12-15, the user's request): friendly posts to heal, a row
/// along the north edge of the training yard, facing south toward the
/// training enemies across the ash (amended 2026-12-16).
pub const HEALING_POSTS: [(Position, u16); 4] = [
    (
        Position {
            x: -34_500,
            z: -1_200,
        },
        HALF_TURN,
    ),
    (
        Position {
            x: -30_500,
            z: -1_200,
        },
        HALF_TURN,
    ),
    (
        Position {
            x: -26_500,
            z: -1_200,
        },
        HALF_TURN,
    ),
    (
        Position {
            x: -22_500,
            z: -1_200,
        },
        HALF_TURN,
    ),
];

/// Where a hub world's tank dummy stands, and its facing (the user's
/// request of 2026-12-21): in the middle of the training yard, between the
/// two rows of posts, far enough from every other post that someone
/// practising on one stands out of its reach.
pub const TANK_POSTS: [(Position, u16); 1] = [(
    Position {
        x: -28_500,
        z: 5_000,
    },
    HALF_TURN,
)];

/// Every practice post of a hub world (training enemies, then healing
/// dummies, then tank dummies): the slots a fresh world fills first, in
/// this order.
pub const POSTS: usize = TRAINING_POSTS.len() + HEALING_POSTS.len() + TANK_POSTS.len();

/// Where arrivals appear: rows of eight at the court's south end, facing
/// the minster's door across the fountain, one place per player of a full
/// instance, so a crowd arriving together does not stand in one spot. The
/// camera behind them looks out over the causeway, clear of its gatehouse.
pub const SPAWN: Position = Position { x: 0, z: 15_000 };
const SPAWN_SPACING: i32 = 1_600;
const SPAWN_PER_ROW: u32 = 8;
const SPAWN_ROWS: u32 = MAX_HUB_PLAYERS.div_ceil(SPAWN_PER_ROW as usize) as u32;

/// The `index`th arrival's place: rows of eight south of [`SPAWN`], one
/// place for each player of a full instance, then the same places again.
pub fn spawn_point(index: u32) -> Position {
    let row = (index / SPAWN_PER_ROW) % SPAWN_ROWS;
    let column = (index % SPAWN_PER_ROW) as i32 - (SPAWN_PER_ROW as i32 / 2);
    Position {
        x: SPAWN.x + column * SPAWN_SPACING + SPAWN_SPACING / 2,
        z: SPAWN.z + row as i32 * SPAWN_SPACING,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::BODY_RADIUS;

    fn inside_a_column(at: Position) -> bool {
        PLANTERS.iter().chain([&FOUNTAIN]).any(|column| {
            at.distance_squared(column.center) < i64::from(column.radius + BODY_RADIUS).pow(2)
        })
    }

    /// Walks a body from `from` toward each point in turn, a tick at a time,
    /// as the arena moves one: `true` if it arrives at them all.
    fn walks(from: Position, by: &[Position]) -> bool {
        let close = plaza();
        let mut at = from;
        by.iter().all(|to| {
            for _ in 0..600 {
                let (dx, dz) = (i64::from(to.x - at.x), i64::from(to.z - at.z));
                let far = (dx * dx + dz * dz).isqrt();
                if far <= 240 {
                    return true;
                }
                let next = Position {
                    x: at.x + (dx * 240 / far) as i32,
                    z: at.z + (dz * 240 / far) as i32,
                };
                if !close.walkable(next) {
                    return false;
                }
                at = next;
            }
            false
        })
    }

    #[test]
    fn healing_posts_stand_on_open_floor_apart_from_everyone() {
        let close = plaza();
        let arrivals: Vec<_> = (0..MAX_HUB_PLAYERS as u32).map(spawn_point).collect();
        for (post, facing) in HEALING_POSTS {
            assert!(close.walkable(post), "{post:?}");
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
        let close = plaza();
        let arrivals: Vec<_> = (0..MAX_HUB_PLAYERS as u32).map(spawn_point).collect();
        for (&(post, facing), &(healer, healer_facing)) in TRAINING_POSTS.iter().zip(&HEALING_POSTS)
        {
            assert!(close.walkable(post), "{post:?}");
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
        let close = plaza();
        let reach = crate::data::CombatData::embedded()
            .rules()
            .hub
            .tank_dummy_reach_mm;
        let arrivals: Vec<_> = (0..MAX_HUB_PLAYERS as u32).map(spawn_point).collect();
        for (post, _) in TANK_POSTS {
            assert!(close.walkable(post), "{post:?}");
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
        let close = plaza();
        let points: Vec<_> = (0..MAX_HUB_PLAYERS as u32).map(spawn_point).collect();
        for (i, a) in points.iter().enumerate() {
            assert!(!inside_a_column(*a));
            assert!(close.walkable(*a), "{a:?}");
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

    /// The user's report of 2026-12-21: nothing stands higher in the rules
    /// than it looks.
    #[test]
    fn the_fountain_and_beds_stand_as_high_as_they_look() {
        let close = plaza();
        let at = |x, z| Position { x, z };
        let by_fountain = |x, z| at(FOUNTAIN.center.x + x, FOUNTAIN.center.z + z);
        let ground = |p| close.ground(p, 1_320);
        assert_eq!(ground(by_fountain(1_945, 1_945)), RIM_TOP);
        assert_eq!(ground(by_fountain(1_300, 1_300)), BASIN_FLOOR);
        assert_eq!(ground(at(-15_300, 14_500)), PLANTER_TOP);
        // The rim is one ring: a body on it is held up all the way round.
        for (x, z) in [(1_945, 1_945), (-1_945, 1_945), (0, -2_750), (2_750, 0)] {
            assert!(close.walkable_at(by_fountain(x, z), RIM_TOP), "{x} {z}");
            assert!(!close.walkable(by_fountain(x, z)));
        }
        // Beside its stone the floor is open: nothing invisible stops a body.
        assert!(close.walkable(by_fountain(2_450, 2_450)));
        // Its bowl is low enough to jump onto; the trunks stop a body at any
        // height.
        assert!(close.walkable_at(FOUNTAIN.center, HEART_TOP));
        assert!(!close.walkable_at(PLANTERS[0].center, 100_000));
        // One can see across the fountain.
        assert!(close.line_of_sight(by_fountain(-5_000, 0), by_fountain(5_000, 0)));
    }

    /// Every arrival can run to the minster's door with one bend round the
    /// fountain, and straight to the other places' mouths.
    #[test]
    fn arrivals_run_cleanly_to_every_place() {
        let at = |x, z| Position { x, z };
        for i in 0..MAX_HUB_PLAYERS as u32 {
            let from = spawn_point(i);
            let side = if from.x < 0 { -4_300 } else { 4_300 };
            assert!(
                walks(from, &[at(side, -2_000), at(0, -19_500), at(0, -30_000)]),
                "to the altar from {from:?}"
            );
        }
        for (name, by) in [
            ("forge", vec![at(-13_000, -7_650)]),
            ("mirror", vec![at(13_000, -7_650)]),
            ("yard", vec![at(-18_000, 5_000), at(-24_500, 5_000)]),
            ("overlook", vec![at(18_000, 5_000), at(20_500, 3_500)]),
            ("causeway", vec![at(0, 31_000)]),
        ] {
            assert!(walks(spawn_point(4), &by), "to the {name}");
        }
    }

    #[test]
    fn every_place_of_the_close_is_reachable_from_the_arrivals() {
        let close = plaza();
        // A walkable point in each area: its middle, or failing that (a
        // block standing there) the first walkable point on a half-metre grid.
        let points: Vec<Position> = close
            .areas
            .iter()
            .map(|area| {
                let inner = area.shrunk(BODY_RADIUS);
                let middle = Position {
                    x: (inner.min.x + inner.max.x) / 2,
                    z: (inner.min.z + inner.max.z) / 2,
                };
                if close.walkable(middle) {
                    return middle;
                }
                (inner.min.x..=inner.max.x)
                    .step_by(500)
                    .flat_map(|x| {
                        (inner.min.z..=inner.max.z)
                            .step_by(500)
                            .map(move |z| Position { x, z })
                    })
                    .find(|p| close.walkable(*p))
                    .unwrap_or_else(|| panic!("{area:?} has no walkable point"))
            })
            .collect();
        assert!(close.all_reachable(spawn_point(0), &points));
        // Blocks stand where bodies walk, each wholly inside the close.
        // Every block has a top (ADR 0141); furniture below a jump's apex
        // (1.56 m) can be stood on, and its top is the ground over it.
        let apex =
            crate::arena::JUMP_SPEED * (crate::arena::JUMP_SPEED / crate::arena::GRAVITY + 1) / 2;
        assert_eq!(apex, 1_560);
        let low: Vec<_> = close
            .blocks
            .iter()
            .filter(|block| block.top <= apex)
            .collect();
        assert!(
            low.len() >= 20,
            "only {} blocks can be jumped onto",
            low.len()
        );
        for block in &close.blocks {
            assert!(block.top > 0, "{block:?} has no height");
        }
        for block in low {
            let middle = Position {
                x: (block.rect.min.x + block.rect.max.x) / 2,
                z: (block.rect.min.z + block.rect.max.z) / 2,
            };
            assert!(close.ground(middle, apex) >= block.top, "{block:?}");
        }
        for block in &close.blocks {
            let corners = [block.rect.min, block.rect.max];
            assert!(
                corners.iter().all(|corner| close
                    .regions()
                    .iter()
                    .any(|region| region.shrunk(-BODY_RADIUS - 1).contains(*corner))),
                "{block:?} stands outside the close"
            );
        }
    }
}
