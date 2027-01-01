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
        hides: false,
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
    assert_eq!(me(&arena).position.z, NEAR - BODY_RADIUS - 1);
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
    assert_eq!(apex, 900 + 1_560, "the same jump, from its top");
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
    let mut arena = arena_with_block(1_600);
    arena.step(&[FORWARD, JUMP]);
    run_until_landed(&mut arena);
    assert_eq!(me(&arena).height, 0);
    assert!(
        me(&arena).position.z < NEAR - BODY_RADIUS,
        "{:?}",
        me(&arena)
    );
    // At exactly the apex it can be stood on.
    let mut arena = arena_with_block(1_560);
    arena.step(&[FORWARD, JUMP]);
    run_until_landed(&mut arena);
    assert_eq!(me(&arena).height, 1_560);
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

/// The overlook's west bench stands with its seat along the edge toward
/// the fire (`hub_plan.rs`): one hops onto it and off the other side.
#[test]
fn a_hop_from_beside_a_bench_lands_on_its_seat() {
    let (mut hub, actor) = hub_with_me_at(21_300, 6_000);
    assert!(hub.layout.walkable(hub.fighters[actor].position));
    let east = toward(actor, 100, 0);
    for _ in 0..10 {
        hub.step(&[east]);
    }
    assert!(
        hub.fighters[actor].position.x < 22_200,
        "the bench stops it"
    );
    let top = hop(&mut hub, actor, east, 500);
    assert!((400..=600).contains(&top), "{top}");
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
    use crate::hub::{BASIN_FLOOR, FOUNTAIN, HEART_TOP, RIM_TOP};
    let centre = FOUNTAIN.center;
    let (mut hub, actor) = hub_with_me_at(centre.x + 3_000, centre.z + 3_000);
    let inward = toward(actor, -71, -71);
    let outward = toward(actor, 71, 71);
    for _ in 0..20 {
        hub.step(&[inward]);
    }
    let me = hub.fighters[actor].position;
    let gap = me.distance_squared(centre).isqrt() - i64::from(FOUNTAIN.radius);
    assert!(
        (450..470).contains(&gap),
        "stopped by the rim itself: {gap}"
    );
    assert_eq!(hop(&mut hub, actor, inward, 700), RIM_TOP, "on the rim");
    for _ in 0..12 {
        hub.step(&[inward]);
    }
    assert_eq!(hub.fighters[actor].height, BASIN_FLOOR, "in the water");
    assert!(!hub.airborne(actor));
    // The bowl in the middle stops a wader and holds up one who jumps.
    for _ in 0..20 {
        hub.step(&[inward]);
    }
    assert_eq!(hub.fighters[actor].height, BASIN_FLOOR);
    assert_eq!(hop(&mut hub, actor, inward, 700), HEART_TOP, "on the bowl");
    // Out over the rim again, to the floor.
    let (mut hub, actor) = hub_with_me_at(centre.x + 1_250, centre.z + 1_250);
    hub.fighters[actor].height = BASIN_FLOOR;
    assert_eq!(
        hop(&mut hub, actor, outward, 900),
        RIM_TOP,
        "back on the rim"
    );
    for _ in 0..20 {
        hub.step(&[outward]);
    }
    assert_eq!(hub.fighters[actor].height, 0);
    assert!(hub.fighters[actor].position.x > 2_400);
}

#[test]
fn a_hop_lands_on_a_trees_bed_but_never_in_its_trunk() {
    let bed = crate::hub::PLANTERS[1];
    let (mut hub, actor) = hub_with_me_at(bed.center.x - 2_100, bed.center.z);
    let east = toward(actor, 100, 0);
    assert_eq!(hop(&mut hub, actor, east, 500), crate::hub::PLANTER_TOP);
    for _ in 0..30 {
        hub.step(&[east]);
    }
    let me = hub.fighters[actor].position;
    assert!(me.x < bed.center.x - 900, "stopped by the trunk: {me:?}");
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
        let map = &arena.layout;
        assert!(!map.walkable(beside));
        let away = |step: Position| {
            let mut at = beside;
            for _ in 0..10 {
                at = map.slide(at, step);
            }
            at
        };
        for step in [(0, -60), (60, 0), (-60, 0), (60, -60)] {
            let at = away(Position {
                x: step.0,
                z: step.1,
            });
            assert!(map.walkable(at), "{step:?} {round_one}: {at:?}");
        }
        let pressed = away(Position { x: 0, z: 60 });
        assert!(pressed.z <= beside.z, "{round_one}: {pressed:?}");
    }
}
