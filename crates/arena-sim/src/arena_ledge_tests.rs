//! Low obstacles (ADR 0141): a body stopped by a block while its feet are
//! below the block's top passes over it once they are above, lands and
//! stands on it, walks and jumps there, and falls with its momentum when it
//! walks off the edge. A block above the jump's apex stays a wall. Driven
//! through the whole tick with commands, as a player's inputs are.

use super::*;
use crate::map::{Block, Rect, fixture};

/// A table-sized block: 2 m across and 4 m deep, in front of fighter 0
/// (who stands at the origin facing +Z), 1.55 m away from its face.
const NEAR: i32 = 2_000;
const FAR: i32 = 6_000;

fn arena_with_block(top: i32) -> Arena {
    let classes = vec![Class::TestMelee; 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    arena.fighters[0].position = Position { x: 0, z: 0 };
    arena.fighters[0].facing = 1 << 15;
    arena.fighters[1].position = Position { x: 0, z: -20_000 };
    arena.layout.blocks.push(Block {
        rect: Rect {
            min: Position { x: -1_000, z: NEAR },
            max: Position { x: 1_000, z: FAR },
        },
        top,
    });
    arena
}

const FORWARD: ArenaCommand = ArenaCommand::Move {
    actor: 0,
    x: 0,
    z: AXIS_LIMIT,
};
const JUMP: ArenaCommand = ArenaCommand::Jump { actor: 0 };

fn me(arena: &Arena) -> &Combatant {
    &arena.fighters[0]
}

/// Steps forward until fighter 0 is on the ground again (at most 2 s).
fn run_until_landed(arena: &mut Arena) {
    for _ in 0..60 {
        arena.step(&[FORWARD]);
        if !arena.airborne(0) {
            return;
        }
    }
    panic!("never landed: {:?}", me(arena));
}

#[test]
fn a_body_on_the_floor_is_stopped_by_a_low_block() {
    let mut arena = arena_with_block(900);
    for _ in 0..30 {
        arena.step(&[FORWARD]);
    }
    assert_eq!(me(&arena).height, 0);
    assert_eq!(me(&arena).position.z, NEAR - BODY_RADIUS - 4);
    assert!(!arena.airborne(0));
}

#[test]
fn a_running_jump_lands_on_a_low_block_and_stands_there() {
    let mut arena = arena_with_block(900);
    arena.step(&[FORWARD, JUMP]);
    assert!(arena.airborne(0));
    run_until_landed(&mut arena);
    // Over the block when it came down to its top: it stands on it.
    let landed = me(&arena).clone();
    assert_eq!(landed.height, 900, "{landed:?}");
    assert_eq!(landed.vertical_velocity, 0);
    assert!((NEAR..=FAR).contains(&landed.position.z), "{landed:?}");
    assert_eq!(arena.ground_under(0), 900);
    // Standing still there, it stays (no slow sinking, no stale momentum).
    for _ in 0..10 {
        arena.step(&[]);
    }
    assert_eq!(
        me(&arena).motion(),
        crate::motion::Motion {
            momentum: Position { x: 0, z: 0 },
            ..landed.motion()
        }
    );
    // It walks on top at that height, sideways and back.
    let before = me(&arena).position;
    arena.step(&[ArenaCommand::Move {
        actor: 0,
        x: AXIS_LIMIT,
        z: 0,
    }]);
    assert_eq!(me(&arena).position.x, before.x + MOVE_PER_TICK);
    assert_eq!(me(&arena).height, 900);
    assert!(!arena.airborne(0));
    // And jumps from it, landing on it again.
    assert_eq!(arena.step(&[JUMP]), vec![ArenaEvent::Jumped { actor: 0 }]);
    let mut apex = 0;
    for _ in 0..40 {
        arena.step(&[]);
        apex = apex.max(me(&arena).height);
        if !arena.airborne(0) {
            break;
        }
    }
    assert_eq!(apex, 900 + 1_320, "the same jump, from its top");
    assert_eq!(me(&arena).height, 900);
}

#[test]
fn walking_off_a_blocks_edge_falls_to_the_floor_carried_forward() {
    let mut arena = arena_with_block(900);
    arena.step(&[FORWARD, JUMP]);
    run_until_landed(&mut arena);
    assert_eq!(me(&arena).height, 900);
    // Walk to the far edge and one step beyond it.
    let mut steps = 0;
    while me(&arena).height == 900 && !arena.airborne(0) {
        arena.step(&[FORWARD]);
        steps += 1;
        assert!(steps < 40, "never reached the edge: {:?}", me(&arena));
    }
    let left = me(&arena).clone();
    assert!(left.position.z > FAR + crate::map::FOOTING, "{left:?}");
    assert!(arena.airborne(0), "over the floor at the block's height");
    // It falls, still moving forward at walking pace, and cannot steer.
    let mut ticks = 0;
    while arena.airborne(0) {
        let z = me(&arena).position.z;
        let events = arena.step(&[ArenaCommand::Move {
            actor: 0,
            x: AXIS_LIMIT,
            z: 0,
        }]);
        assert!(!events.contains(&ArenaEvent::Moved { actor: 0 }));
        if arena.airborne(0) {
            assert_eq!(me(&arena).position.z, z + MOVE_PER_TICK);
        }
        ticks += 1;
        assert!(ticks < 30);
    }
    assert_eq!(me(&arena).height, 0);
    assert_eq!(me(&arena).position.x, left.position.x, "no air steering");
    assert_eq!(me(&arena).vertical_velocity, 0);
}

#[test]
fn a_block_above_the_jumps_apex_stays_a_wall() {
    let mut arena = arena_with_block(1_400);
    arena.step(&[FORWARD, JUMP]);
    run_until_landed(&mut arena);
    assert_eq!(me(&arena).height, 0);
    assert!(
        me(&arena).position.z < NEAR - BODY_RADIUS,
        "{:?}",
        me(&arena)
    );
    // At exactly the apex it can be stood on.
    let mut arena = arena_with_block(1_320);
    arena.step(&[FORWARD, JUMP]);
    run_until_landed(&mut arena);
    assert_eq!(me(&arena).height, 1_320);
}

#[test]
fn a_swap_with_a_unit_on_a_block_puts_each_on_the_others_surface() {
    let mut arena = arena_with_block(900);
    arena.fighters[1].position = Position { x: 0, z: 4_000 };
    arena.fighters[1].height = 900;
    let layout = arena.layout.clone();
    let (mine, theirs) = (arena.fighters[0].position, arena.fighters[1].position);
    put_down(&mut arena.fighters[0], theirs, &layout);
    put_down(&mut arena.fighters[1], mine, &layout);
    assert_eq!((me(&arena).position, me(&arena).height), (theirs, 900));
    assert_eq!(
        (arena.fighters[1].position, arena.fighters[1].height),
        (mine, 0)
    );
    arena.step(&[]);
    assert!(!arena.airborne(0) && !arena.airborne(1));
    assert_eq!((me(&arena).height, arena.fighters[1].height), (900, 0));
}

#[test]
fn standing_on_a_block_is_standing_still_for_casting_and_replays_the_same() {
    let mut arena = arena_with_block(900);
    arena.step(&[FORWARD, JUMP]);
    run_until_landed(&mut arena);
    arena.step(&[]);
    let fighter = me(&arena);
    assert!(fighter.height > 0 && fighter.motion.is_none());
    assert!(!arena.airborne(0));
    // The same commands give the same state.
    let mut again = arena_with_block(900);
    again.step(&[FORWARD, JUMP]);
    run_until_landed(&mut again);
    again.step(&[]);
    assert_eq!(again.fighters[0], arena.fighters[0]);
    assert_eq!(again.state_hash(), arena.state_hash());
}

#[test]
fn a_standing_jump_moves_while_a_direction_is_held_and_drops_when_let_go() {
    let mut arena = arena_with_block(900);
    arena.fighters[0].position = Position { x: 0, z: -10_000 };
    assert_eq!(arena.step(&[JUMP]), vec![ArenaEvent::Jumped { actor: 0 }]);
    let half = MOVE_PER_TICK * crate::motion::AIR_NUDGE_PERCENT / 100;
    // Held: it moves at once, at half pace, and keeps no momentum.
    for _ in 0..3 {
        let z = me(&arena).position.z;
        let events = arena.step(&[FORWARD]);
        assert!(events.contains(&ArenaEvent::Moved { actor: 0 }));
        assert_eq!(me(&arena).position.z, z + half);
        assert_eq!(me(&arena).momentum, Position { x: 0, z: 0 });
    }
    // Sideways too, while held.
    let x = me(&arena).position.x;
    arena.step(&[ArenaCommand::Move {
        actor: 0,
        x: AXIS_LIMIT,
        z: 0,
    }]);
    assert_eq!(me(&arena).position.x, x + half);
    // Let go: straight down.
    let held = me(&arena).position;
    while arena.airborne(0) {
        arena.step(&[]);
        assert_eq!(me(&arena).position, held);
    }
    assert_eq!(me(&arena).height, 0);
}

#[test]
fn a_running_jump_still_cannot_steer() {
    let mut arena = arena_with_block(900);
    arena.fighters[0].position = Position { x: 0, z: -10_000 };
    arena.step(&[FORWARD, JUMP]);
    let mut z = me(&arena).position.z;
    for _ in 0..10 {
        arena.step(&[ArenaCommand::Move {
            actor: 0,
            x: AXIS_LIMIT,
            z: -AXIS_LIMIT,
        }]);
        assert_eq!(me(&arena).position.x, 0);
        assert_eq!(me(&arena).position.z, z + MOVE_PER_TICK);
        z = me(&arena).position.z;
    }
}

#[test]
fn a_hop_from_beside_the_towns_bench_lands_on_its_seat_below_its_back() {
    // The bench at the market (`hub_plan.rs`, town-bench block 1): its seat
    // stands 0.5 m from z 9.88 m to 10.36 m, its back 1.02 m behind that.
    let mut hub = Arena::hub();
    let (actor, _) = hub.arrive().unwrap();
    let seat = hub
        .layout
        .blocks
        .iter()
        .find(|block| {
            block.rect.min
                == Position {
                    x: 81_500,
                    z: 9_880,
                }
        })
        .copied()
        .expect("the bench's seat");
    assert_eq!(seat.top, 500);
    hub.fighters[actor].position = Position {
        x: 82_500,
        z: seat.rect.min.z - BODY_RADIUS - 4,
    };
    hub.step(&[ArenaCommand::Jump { actor }]);
    let forward = ArenaCommand::Move {
        actor,
        x: 0,
        z: AXIS_LIMIT,
    };
    // Held until over the seat, then let go.
    for _ in 0..20 {
        if hub.fighters[actor].position.z >= seat.rect.min.z - crate::map::FOOTING + 50 {
            break;
        }
        hub.step(&[forward]);
    }
    for _ in 0..40 {
        if !hub.airborne(actor) {
            break;
        }
        hub.step(&[]);
    }
    let landed = &hub.fighters[actor];
    assert_eq!(landed.height, 500, "{:?}", landed.position);
    assert!(!hub.airborne(actor));
    // Walking back into the bench's back from the seat is stopped.
    for _ in 0..10 {
        hub.step(&[forward]);
    }
    assert_eq!(hub.fighters[actor].height, 500);
    assert!(hub.fighters[actor].position.z < 10_360 - BODY_RADIUS);
}

fn hub_with_me_at(x: i32, z: i32) -> (Arena, usize) {
    let mut hub = Arena::hub();
    let (actor, _) = hub.arrive().unwrap();
    hub.fighters[actor].position = Position { x, z };
    (hub, actor)
}

fn toward(actor: usize, x: i32, z: i32) -> ArenaCommand {
    ArenaCommand::Move {
        actor,
        x: (x * i32::from(AXIS_LIMIT) / 100) as _,
        z: (z * i32::from(AXIS_LIMIT) / 100) as _,
    }
}

/// Jumps from where `actor` stands, holding `way` until it has gone
/// `far` millimetres, then lets go; returns the height it lands at.
fn hop(hub: &mut Arena, actor: usize, way: ArenaCommand, far: i32) -> i32 {
    let from = hub.fighters[actor].position;
    hub.step(&[ArenaCommand::Jump { actor }]);
    for _ in 0..60 {
        if !hub.airborne(actor) {
            return hub.fighters[actor].height;
        }
        let gone = hub.fighters[actor].position.distance_squared(from);
        if gone < i64::from(far).pow(2) {
            hub.step(&[way]);
        } else {
            hub.step(&[]);
        }
    }
    panic!("never landed: {:?}", hub.fighters[actor]);
}

#[test]
fn a_hop_lands_on_the_fountains_rim_then_in_its_water_and_back_out() {
    // South-east of the fountain, between two pedestals, against the rim.
    let (mut hub, actor) = hub_with_me_at(3_000, 3_000);
    let inward = toward(actor, -71, -71);
    let outward = toward(actor, 71, 71);
    for _ in 0..20 {
        hub.step(&[inward]);
    }
    let me = hub.fighters[actor].position;
    let gap = me.distance_squared(Position { x: 0, z: 0 }).isqrt() - 3_200;
    assert!(
        (450..470).contains(&gap),
        "stopped by the rim itself: {gap}"
    );
    assert_eq!(hop(&mut hub, actor, inward, 700), 1_160, "on the rim");
    for _ in 0..12 {
        hub.step(&[inward]);
    }
    assert_eq!(hub.fighters[actor].height, 460, "in the water");
    assert!(!hub.airborne(actor));
    // Round the column, never through it.
    for _ in 0..60 {
        hub.step(&[toward(actor, -100, 0)]);
        let from = hub.fighters[actor]
            .position
            .distance_squared(Position { x: 0, z: 0 });
        assert!(from.isqrt() >= 1_250 * 866 / 1_000 + 450);
        assert_eq!(hub.fighters[actor].height, 460);
    }
    // Out over the rim again, to the floor.
    let (mut hub, actor) = hub_with_me_at(1_450, 1_450);
    hub.fighters[actor].height = 460;
    assert_eq!(hop(&mut hub, actor, outward, 900), 1_160, "back on the rim");
    for _ in 0..20 {
        hub.step(&[outward]);
    }
    assert_eq!(hub.fighters[actor].height, 0);
    assert!(hub.fighters[actor].position.x > 2_600);
}

#[test]
fn hops_land_on_a_planter_a_flower_box_and_a_hedge() {
    for (x, z, way, top) in [
        // The south-east planter from its east side.
        (17_954, 16_000, (-100, 0), 550),
        // A flower box of the Arrival Road from the road.
        (2_663, 52_500, (100, 0), 500),
        // A hedge of the chapel square from its south.
        (-84_500, 54_070, (0, -100), 950),
    ] {
        let (mut hub, actor) = hub_with_me_at(x, z);
        assert!(hub.layout.walkable(Position { x, z }), "{x} {z}");
        let way = toward(actor, way.0, way.1);
        assert_eq!(hop(&mut hub, actor, way, 500), top, "{x} {z}");
    }
}

/// A body that dropped just past an edge hangs over it by up to 225 mm.
/// Every way out is open to it at any pace, and none leads back in.
#[test]
fn a_slow_body_beside_the_edge_it_dropped_from_can_walk_away() {
    let mut arena = arena_with_block(900);
    let beside = Position {
        x: 0,
        z: NEAR - crate::map::FOOTING - 1,
    };
    let block = arena.layout.blocks.pop().unwrap();
    let round = crate::map::Round {
        center: Position {
            x: 0,
            z: NEAR + 3_000,
        },
        radius: 3_000,
        inner: 0,
        top: 900,
    };
    for round_one in [false, true] {
        arena.layout.blocks = if round_one { vec![] } else { vec![block] };
        arena.layout.rounds = if round_one { vec![round] } else { vec![] };
        let town = &arena.layout;
        assert!(!town.walkable(beside));
        let away = |step: Position| {
            let mut at = beside;
            for _ in 0..10 {
                at = town.slide(at, step);
            }
            at
        };
        for step in [(0, -60), (60, 0), (-60, 0), (60, -60)] {
            let at = away(Position {
                x: step.0,
                z: step.1,
            });
            assert!(town.walkable(at), "{step:?} {round_one}: {at:?}");
        }
        let pressed = away(Position { x: 0, z: 60 });
        assert!(pressed.z <= beside.z, "{round_one}: {pressed:?}");
    }
}
