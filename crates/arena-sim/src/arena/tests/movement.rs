//! Walking, jumping, walls, pillars and facing.

use super::*;

const ARENA_Z: i32 = 42_000;

#[test]
fn jump_preserves_takeoff_momentum_until_exact_landing() {
    let mut arena = default_arena();
    arena.step(&[forward(), JUMP]);
    let takeoff = arena.fighters[0].position;
    assert_eq!(arena.fighters[0].height, JUMP_SPEED);
    let mut apex = JUMP_SPEED;
    let mut ticks = 1;
    while arena.fighters[0].height > 0 {
        // Opposite movement and repeated jump cannot steer, brake or boost.
        assert!(
            arena
                .step(&[
                    ArenaCommand::Move {
                        actor: 0,
                        x: 0,
                        z: 1000
                    },
                    JUMP
                ])
                .contains(&rejected(0, Rejection::Airborne))
        );
        ticks += 1;
        apex = apex.max(arena.fighters[0].height);
        assert!(ticks < 30);
    }
    assert_eq!(ticks, 25);
    assert_eq!(apex, 1560);
    assert_eq!(arena.fighters[0].position.z, takeoff.z - 24 * MOVE_PER_TICK);
    assert_eq!(arena.fighters[0].vertical_velocity, 0);
    let landed = arena.fighters[0].position;
    arena.step(&[]);
    assert_eq!(arena.fighters[0].position, landed);
    assert_eq!(arena.step(&[JUMP]), vec![ArenaEvent::Jumped { actor: 0 }]);
}

#[test]
fn stationary_jump_has_no_stale_momentum_and_cannot_double_jump() {
    let mut arena = default_arena();
    arena.step(&[forward()]);
    let before = arena.fighters[0].position;
    assert_eq!(
        arena.step(&[JUMP, JUMP]),
        vec![
            rejected(0, Rejection::Duplicate),
            ArenaEvent::Jumped { actor: 0 }
        ]
    );
    for _ in 0..30 {
        arena.step(&[]);
    }
    assert_eq!(arena.fighters[0].position, before);
    assert_eq!(arena.fighters[0].height, 0);
    assert_eq!(
        arena.step(&[ArenaCommand::Jump { actor: usize::MAX }]),
        vec![rejected(usize::MAX, Rejection::InvalidActor)]
    );
    arena.result = Some(RoundResult::Won { team: 1 });
    assert_eq!(arena.step(&[JUMP]), vec![rejected(0, Rejection::MatchOver)]);
}

#[test]
fn jumping_keeps_planar_combat_and_airborne_command_budgets() {
    let mut arena = default_arena();
    arena.fighters[0].position = Position { x: 0, z: 0 };
    arena.fighters[1].position = Position { x: 0, z: -3_000 };
    arena.step(&[forward(), JUMP]);
    assert_eq!(arena.can_attack(0, 1), Ok(()));
    let before = arena.fighters[0].position;
    let events = arena.step(&[
        ArenaCommand::Move {
            actor: 0,
            x: i16::MAX,
            z: 0,
        },
        forward(),
        forward(),
        ArenaCommand::Attack {
            actor: 1,
            target: 0,
        },
    ]);
    // One movement per slot: the first (malformed) one is kept and
    // rejected, so the extra ones cannot replace it.
    assert_eq!(
        events,
        vec![
            rejected(0, Rejection::Duplicate),
            rejected(0, Rejection::Duplicate),
            rejected(0, Rejection::InvalidMovement),
            attacked(1, 0),
            ArenaEvent::Hit {
                actor: 1,
                target: 0,
                damage: attack_damage(),
                source: Source::Spell(SpellId::attack()),
                critical: false,
            },
        ]
    );
    assert_eq!(
        arena.fighters[0].health,
        max_health(crate::classes::Class::DEFAULT) - attack_damage()
    );
    assert_eq!(arena.fighters[0].position.z, before.z - MOVE_PER_TICK);
    assert!(arena.fighters[0].height > 0);
    arena.result = Some(RoundResult::Won { team: 1 });
    let frozen = arena.fighters.clone();
    arena.step(&[forward(), JUMP]);
    assert_eq!(arena.fighters, frozen);
    arena = default_arena();
    assert!(arena.fighters.iter().all(|f| f.height == 0
        && f.vertical_velocity == 0
        && f.momentum == Position { x: 0, z: 0 }));
}

#[test]
fn airborne_collision_speed_and_replay_are_bounded() {
    for start in [
        Position {
            x: ARENA_X - BODY_RADIUS - 200,
            z: 0,
        },
        // Running diagonally into the far corner pillar.
        Position {
            x: pillars()[3].center.x - pillars()[3].half_x - BODY_RADIUS - 500,
            z: pillars()[3].center.z,
        },
    ] {
        let mut a = default_arena();
        a.fighters[0].position = start;
        let mut b = a.clone();
        let mut previous = start;
        for tick in 0..35 {
            let mut commands = vec![ArenaCommand::Move {
                actor: 0,
                x: 1000,
                z: 1000,
            }];
            if tick == 0 {
                commands.push(JUMP);
            }
            assert_eq!(a.step(&commands), b.step(&commands));
            assert_eq!(a, b);
            let fighter = a.fighters[0].clone();
            assert!(fighter.position.distance_squared(previous) <= i64::from(MOVE_PER_TICK).pow(2));
            assert!(fighter.position.x <= ARENA_X - BODY_RADIUS);
            assert!(fighter.position.z <= ARENA_Z - BODY_RADIUS);
            assert!(
                !pillars()
                    .iter()
                    .any(|p| p.contains(fighter.position, BODY_RADIUS))
            );
            previous = fighter.position;
        }
    }
}

#[test]
fn invalid_inputs_and_diagonal_speed_are_bounded() {
    let mut arena = default_arena();
    assert_eq!(
        arena.step(&[
            ArenaCommand::Move {
                actor: usize::MAX,
                x: 0,
                z: 0
            },
            ArenaCommand::Move {
                actor: 0,
                x: i16::MAX,
                z: 0
            },
            ArenaCommand::Attack {
                actor: 0,
                target: 0
            }
        ]),
        vec![
            rejected(usize::MAX, Rejection::InvalidActor),
            rejected(0, Rejection::InvalidMovement),
            rejected(0, Rejection::InvalidTarget)
        ]
    );
    let before = arena.fighters()[0].position;
    arena.step(
        &[ArenaCommand::Move {
            actor: 0,
            x: 1000,
            z: 1000,
        }; 5],
    );
    assert!(
        arena.fighters()[0].position.distance_squared(before) <= i64::from(MOVE_PER_TICK).pow(2)
    );
}

#[test]
fn pillars_block_movement_and_attacks() {
    for pillar in pillars() {
        for (x, z) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
            let mut arena = default_arena();
            let offset = pillar.half_x + 1_000;
            arena.fighters[0].position = Position {
                x: pillar.center.x + x * offset,
                z: pillar.center.z + z * offset,
            };
            arena.fighters[1].position = Position {
                x: pillar.center.x - x * offset,
                z: pillar.center.z - z * offset,
            };
            assert!(!line_of_sight(
                arena.fighters()[0].position,
                arena.fighters()[1].position
            ));
            for _ in 0..100 {
                arena.step(&[ArenaCommand::Move {
                    actor: 0,
                    x: -1000 * x as i16,
                    z: -1000 * z as i16,
                }]);
                assert!(!pillar.contains(arena.fighters()[0].position, BODY_RADIUS));
            }
            let stopped = arena.fighters()[0].position;
            let clearance =
                (stopped.x - pillar.center.x).abs() + (stopped.z - pillar.center.z).abs();
            assert!(clearance > pillar.half_x + BODY_RADIUS);
            assert!(clearance <= pillar.half_x + BODY_RADIUS + MOVE_PER_TICK);
        }
        // Within range, a sight line clipping a hexagon corner is still
        // rejected, while one passing beside it, where a square pillar's
        // corner used to be, is clear.
        let mut arena = default_arena();
        let (cx, cz, h) = (pillar.center.x, pillar.center.z, pillar.half_x);
        arena.fighters[0].position = Position {
            x: cx + h - 300,
            z: cz - 2_000,
        };
        arena.fighters[1].position = Position {
            x: cx + h - 300,
            z: cz + 2_000,
        };
        assert_eq!(arena.can_attack(0, 1), Err(Rejection::LineOfSight));
        arena.fighters[0].position = Position {
            x: cx + h - 300,
            z: cz + pillar.half_z - 500,
        };
        arena.fighters[1].position = Position {
            x: cx + h - 2_300,
            z: cz + pillar.half_z + 1_500,
        };
        assert_eq!(arena.can_attack(0, 1), Ok(()));
        // A segment touching the edge is blocked too.
        assert!(!line_of_sight(
            Position {
                x: pillar.center.x + pillar.half_x,
                z: pillar.center.z + pillar.half_x + 1_000
            },
            Position {
                x: pillar.center.x + pillar.half_x,
                z: pillar.center.z - pillar.half_x - 1_000
            }
        ));
    }
    assert!(line_of_sight(
        Position { x: 0, z: ARENA_Z },
        Position { x: 0, z: -ARENA_Z }
    ));
    // Sight lines that touch the pit wall are blocked, like pillar edges.
    assert!(line_of_sight(
        Position {
            x: -ARENA_X + 1,
            z: 0
        },
        Position {
            x: ARENA_X - 1,
            z: 0
        }
    ));
    assert!(!line_of_sight(
        Position { x: -ARENA_X, z: 0 },
        Position { x: ARENA_X, z: 0 }
    ));
}

/// The heading that looks along (`x`, `z`).
fn looking(x: i16, z: i16) -> u16 {
    binary_atan2(-i64::from(x), -i64::from(z))
}

#[test]
fn hexagonal_pillars_stop_a_straight_run_and_let_a_glancing_one_by() {
    let pillar = pillars()[0];
    let Position { x: cx, z: cz } = pillar.center;
    let run = |start: Position, x: i16, z: i16, ticks: usize| {
        let mut arena = default_arena();
        arena.fighters[0].position = start;
        arena.fighters[0].facing = looking(x, z);
        let mut previous = start;
        for _ in 0..ticks {
            arena.step(&[ArenaCommand::Move { actor: 0, x, z }]);
            let now = arena.fighters()[0].position;
            assert!(!pillar.contains(now, BODY_RADIUS), "{now:?}");
            assert!(now.distance_squared(previous) <= i64::from(MOVE_PER_TICK).pow(2));
            previous = now;
        }
        previous
    };
    // Clipping the corner on the pillar's +X side while running north
    // to south: the body rounds it and carries on past the pillar.
    let past = run(
        Position {
            x: cx + pillar.half_x + BODY_RADIUS - 300,
            z: cz - 4_000,
        },
        0,
        1000,
        40,
    );
    assert!(past.z > cz + 4_000, "{past:?}");
    // Running into a slanted face stops at it (ADR 0190); grazing it
    // keeps most of the speed along the face.
    let start = Position {
        x: cx + 3_400 + BODY_RADIUS + 400,
        z: cz + 2_200 + BODY_RADIUS + 400,
    };
    let end = run(start, -1000, 300, 20);
    let on_line = i64::from(end.z - start.z) * 1000 + i64::from(end.x - start.x) * 300;
    assert!(on_line.abs() < 5_000, "pushed aside to {end:?}");
    assert_eq!(run(end, -1000, 300, 20), end);
    let travelled = run(start, -1000, 1000, 20).distance_squared(start).isqrt();
    assert!(travelled > 20 * i64::from(MOVE_PER_TICK) / 3, "{travelled}");
}

#[test]
fn all_walls_bound_movement_and_spawns_are_clear() {
    for size in 1..=3 {
        for (index, fighter) in Arena::practice(fixture(), size)
            .unwrap()
            .fighters()
            .iter()
            .enumerate()
        {
            assert!(fixture().walkable(fighter.position));
            // Every team starts in its own room, behind the pit wall.
            let sign = if index % 2 == 0 { 1 } else { -1 };
            assert!(fighter.position.z * sign > ARENA_Z);
        }
    }
    // Beside the gateways the pit wall is solid.
    let beside_gate = 10_000;
    for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let mut arena = default_arena();
        arena.fighters[0].position = Position {
            x: if x == 0 { beside_gate } else { 0 },
            z: 0,
        };
        arena.fighters[0].facing = looking(x, z);
        for _ in 0..ARENA_X / MOVE_PER_TICK + 10 {
            arena.step(&[ArenaCommand::Move {
                actor: 0,
                x: x * 1000,
                z: z * 1000,
            }]);
        }
        assert_eq!(
            arena.fighters()[0].position,
            Position {
                x: if x == 0 {
                    beside_gate
                } else {
                    i32::from(x) * (ARENA_X - BODY_RADIUS)
                },
                z: i32::from(z) * (ARENA_Z - BODY_RADIUS),
            }
        );
    }
}

#[test]
fn starting_rooms_open_onto_the_floor_only_through_their_width() {
    let run = |start: Position, x: i16, z: i16, ticks: i32| {
        let mut arena = default_arena();
        arena.fighters[0].position = start;
        arena.fighters[0].facing = looking(x, z);
        for _ in 0..ticks {
            arena.step(&[ArenaCommand::Move { actor: 0, x, z }]);
        }
        arena.fighters()[0].position
    };
    let room = &fixture().rooms[0];
    let (half, depth) = (room.width / 2, room.depth);
    let room_back = ARENA_Z + depth - BODY_RADIUS;
    // Out of the friendly room and across the floor into the other room.
    let spawn = default_arena().fighters()[0].position;
    let crossed = run(spawn, 0, -1000, 2 * (ARENA_Z + depth) / MOVE_PER_TICK);
    assert_eq!(
        crossed,
        Position {
            x: 0,
            z: -room_back
        }
    );
    // From the floor straight into the friendly room's back wall.
    assert_eq!(
        run(Position { x: 0, z: 0 }, 0, 1000, 400),
        Position { x: 0, z: room_back }
    );
    // The room is a straight corridor: its sides continue the opening's
    // edges all the way back, with no wider pockets.
    for z in [ARENA_Z + 700, room_back] {
        assert_eq!(
            run(Position { x: 0, z }, 1000, 0, 100),
            Position {
                x: half - BODY_RADIUS,
                z
            }
        );
    }
    // Sight passes straight through the opening but not the pit wall.
    let inside = Position {
        x: 0,
        z: ARENA_Z + 5_000,
    };
    assert!(line_of_sight(
        inside,
        Position {
            x: 0,
            z: ARENA_Z - 3_000
        }
    ));
    assert!(!line_of_sight(
        Position {
            x: 2_000,
            z: ARENA_Z + 5_000
        },
        Position {
            x: 8_000,
            z: ARENA_Z - 3_000
        }
    ));
    // Both rooms see each other straight down their openings.
    assert!(line_of_sight(inside, Position { x: 0, z: -inside.z }));
}

#[test]
fn facing_is_authoritative_free_while_alive_and_frozen_when_defeated() {
    for size in 1..=3 {
        let arena = Arena::practice(fixture(), size).unwrap();
        for (index, fighter) in arena.fighters().iter().enumerate() {
            assert_eq!(fighter.facing, if index % 2 == 0 { 0 } else { HALF_TURN });
        }
    }
    let mut arena = default_arena();
    arena.step(&[ArenaCommand::Face {
        actor: 0,
        facing: u16::MAX,
    }]);
    assert_eq!(arena.fighters[0].facing, u16::MAX);
    // Turning in the air is allowed; it does not steer.
    arena.step(&[forward(), JUMP]);
    let momentum = arena.fighters[0].momentum;
    arena.step(&[ArenaCommand::Face {
        actor: 0,
        facing: 12_345,
    }]);
    assert_eq!(arena.fighters[0].facing, 12_345);
    assert_eq!(arena.fighters[0].momentum, momentum);
    assert_eq!(
        arena.step(&[
            ArenaCommand::Face {
                actor: 0,
                facing: 1
            },
            ArenaCommand::Face {
                actor: 0,
                facing: 2
            }
        ]),
        vec![rejected(0, Rejection::Duplicate)]
    );
    assert_eq!(arena.fighters[0].facing, 1, "the first facing wins");
    arena.fighters[0].health = 0;
    arena.fighters[1].health = 1;
    arena.step(&[ArenaCommand::Face {
        actor: 0,
        facing: 7,
    }]);
    assert_eq!(arena.fighters[0].facing, 1);
}
