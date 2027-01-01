//! The Candle Crypt's layout ([ADR 0235](../../../docs/decisions/0235-walls-ledges-and-swinging-gates.md)):
//! fair to both teams, three lanes, and coffins and a tomb one can jump onto.
use arena_map::{Gate, MapFile, built_in};
use arena_sim::arena::{AXIS_LIMIT, Axes, BODY_RADIUS, Position};
use arena_sim::map::Edge;
use arena_sim::motion::Motion;

fn crypt() -> &'static MapFile {
    &built_in("candle-crypt").unwrap().map
}

fn at(x: i32, z: i32) -> Position {
    Position { x, z }
}

/// Half a turn round the middle swaps the teams and changes nothing.
#[test]
fn both_teams_play_the_same_map() {
    let layout = &crypt().layout;
    let turned = |p: Position| at(-p.x, -p.z);
    for x in (-40_000..=40_000).step_by(500) {
        for z in (-41_000..=41_000).step_by(500) {
            let p = at(x, z);
            assert_eq!(layout.walkable(p), layout.walkable(turned(p)), "{p:?}");
            assert_eq!(layout.top_at(p), layout.top_at(turned(p)), "{p:?}");
        }
    }
    let others: Vec<_> = layout.spawns(1).into_iter().map(turned).collect();
    assert_eq!(layout.spawns(0), others);
}

#[test]
fn the_teams_start_behind_gates_that_swing_in() {
    let map = crypt();
    let layout = &map.layout;
    let edges: Vec<_> = layout.rooms.iter().map(|room| room.edge).collect();
    assert_eq!(edges, [Edge::South, Edge::North]);
    for (room, look) in layout.rooms.iter().zip(&map.rooms) {
        assert_eq!(look.gate, Gate::Swinging);
        assert_eq!(room.held_back, 5_000);
    }
}

/// Two long walls make three lanes: nobody sees from one into the next
/// across them, and everybody gets round their ends.
#[test]
fn the_long_walls_part_the_lanes() {
    let layout = &crypt().layout;
    for (side, z) in [(-1, 3_000), (1, -3_000)] {
        let (inner, outer) = (at(side * 9_000, z), at(side * 20_000, z));
        assert!(!layout.line_of_sight(inner, outer));
        assert!(layout.all_reachable(inner, &[outer]));
        for end in [-1, 1] {
            let past = z + end * (10_000 + BODY_RADIUS + 100);
            assert!(layout.walkable(at(side * 14_000, past)));
        }
    }
}

/// Every coffin can be walked round, seen over, and jumped onto by a body
/// standing beside it or running at it.
#[test]
fn coffins_are_jumped_onto_and_hide_nobody() {
    let layout = &crypt().layout;
    let coffins: Vec<_> = layout.blocks.iter().filter(|block| !block.hides).collect();
    assert_eq!(coffins.len(), 4);
    for coffin in coffins {
        let middle = at(
            (coffin.rect.min.x + coffin.rect.max.x) / 2,
            (coffin.rect.min.z + coffin.rect.max.z) / 2,
        );
        let (west, east) = (coffin.rect.min.x - 1_000, coffin.rect.max.x + 1_000);
        assert!(layout.line_of_sight(at(west, middle.z), at(east, middle.z)));
        let toward = Axes {
            x: AXIS_LIMIT,
            z: 0,
        };
        // Pressed against it, and on the way to it, so that the jump is a
        // running one.
        for (away, jump) in [(0, 3), (900, 1)] {
            let start = coffin.rect.min.x - BODY_RADIUS - 10 - away;
            let mut body = Motion::standing(at(start, middle.z));
            let mut landed = false;
            // One tick after the other as the arena does it, holding the way.
            for tick in 0..60 {
                if !body.carry(layout) {
                    body.walk(toward, layout);
                } else {
                    body.nudge(toward, 100, layout);
                }
                if tick == jump {
                    assert!(body.jump(layout));
                }
                body.fall(layout);
                landed |= body.height == coffin.top && body.vertical == 0;
            }
            assert!(landed, "{coffin:?} from {away} mm");
        }
    }
}

/// The tomb in the middle is a way across, not a wall: seen over, jumped
/// onto from every side, and walked over and off the other side.
#[test]
fn the_tomb_is_climbed_and_crossed() {
    let layout = &crypt().layout;
    let [tomb] = layout.rounds[..] else {
        panic!("one tomb");
    };
    assert_eq!(tomb.center, at(0, 0));
    assert!(layout.line_of_sight(at(0, 8_000), at(0, -8_000)));
    assert!(layout.line_of_sight(at(8_000, 0), at(-8_000, 0)));
    let out = tomb.radius + BODY_RADIUS + 10;
    for (x, z) in [(0i16, 1i16), (1, 0), (0, -1), (-1, 0)] {
        let mut body = Motion::standing(at(i32::from(x) * out, i32::from(z) * out));
        let toward = Axes {
            x: -x * AXIS_LIMIT,
            z: -z * AXIS_LIMIT,
        };
        let mut on_top = 0;
        for tick in 0..120 {
            if !body.carry(layout) {
                body.walk(toward, layout);
            } else {
                body.nudge(toward, 100, layout);
            }
            if tick == 3 {
                assert!(body.jump(layout));
            }
            body.fall(layout);
            on_top += i32::from(body.height == tomb.top && body.vertical == 0);
        }
        assert!(on_top > 10, "from {x} {z}: {on_top} ticks on top");
        // Down again on the far side.
        let end = body.position;
        assert!(
            end.x * i32::from(x) + end.z * i32::from(z) < -tomb.radius,
            "{end:?}"
        );
        assert_eq!(body.height, 0);
    }
}
