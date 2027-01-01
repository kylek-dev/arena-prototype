//! Replay, restore, the state hash and order independence.

use super::*;

/// Where the arena resource sits in a fighter's resources.
fn mana_slot() -> usize {
    crate::spells::class_kit(Class::DEFAULT)
        .slot(Resource::Mana)
        .unwrap()
}

#[test]
fn replay_and_world_bounds_are_repeatable() {
    // Use the open middle lane so this tests the wall, not a pillar.
    let mut a = default_arena();
    a.fighters[0].position = Position { x: 0, z: 0 };
    let mut b = default_arena();
    b.fighters[0].position = Position { x: 0, z: 0 };
    for _ in 0..ARENA_X / MOVE_PER_TICK + 10 {
        let commands = [
            ArenaCommand::Move {
                actor: 0,
                x: 1000,
                z: 0,
            },
            ATTACK,
        ];
        assert_eq!(a.step(&commands), b.step(&commands));
        assert_eq!(a, b);
    }
    assert_eq!(a.fighters()[0].position.x, ARENA_X - BODY_RADIUS);
}

#[test]
fn restored_mid_cast_fighter_pays_exactly_once_on_completion() {
    use crate::spells::SpellId;

    // A reconnect or replay restores a fighter mid-cast with a part-spent
    // pool on a tick that never regenerates before completion.
    let mut original = close_quarters(1, 10_000);
    original.fighters[0].set_resource(crate::classes::Resource::Mana, 50);
    original.fighters[0].active_cast = Some(ActiveCastState {
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
        point: None,
        remaining_ticks: 2,
        total_ticks: SpellId::named("rift_bolt").spell().cast_ticks,
    });
    original.fighters[0].gcd_remaining = 0;
    let mut restored = Arena::restore(
        original.layout().clone(),
        1,
        original.fighters().to_vec(),
        None,
    )
    .unwrap();
    assert_eq!(restored.step(&[]), vec![]);
    assert_eq!(
        restored.fighters()[0].resource(crate::classes::Resource::Mana),
        50
    );
    let events = restored.step(&[]);
    assert!(events.contains(&ArenaEvent::CastCompleted {
        actor: 0,
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
    }));
    // Tick 2 completes (tick 3 regenerates +1 at its end).
    assert_eq!(
        restored.fighters()[0].resource(crate::classes::Resource::Mana),
        50 - SpellId::named("rift_bolt")
            .spell()
            .cost(crate::classes::Resource::Mana)
            + 1
    );
    for _ in 0..10 {
        restored.step(&[]);
    }
    assert!(
        restored.fighters()[0].resource(crate::classes::Resource::Mana)
            > 50 - SpellId::named("rift_bolt")
                .spell()
                .cost(crate::classes::Resource::Mana),
        "never charged twice"
    );
}

#[test]
fn command_list_order_never_changes_the_outcome() {
    // Every actor in a 3v3 moves, turns, jumps and attacks on one tick;
    // any permutation of the list gives the same events and state.
    let base = close_quarters(3, 1_000);
    let mut commands = Vec::new();
    for actor in 0..6 {
        commands.push(ArenaCommand::Move {
            actor,
            x: 1000 - actor as i16 * 300,
            z: 500,
        });
        commands.push(ArenaCommand::Face {
            actor,
            facing: actor as u16 * 9_000,
        });
        if actor % 3 == 0 {
            commands.push(ArenaCommand::Jump { actor });
        }
        commands.push(ArenaCommand::Attack {
            actor,
            target: (actor + 1) % 6,
        });
    }
    let mut expected = base.clone();
    let events = expected.step(&commands);
    for rotation in 1..commands.len() {
        for reverse in [false, true] {
            let mut order = commands.clone();
            order.rotate_left(rotation);
            if reverse {
                order.reverse();
            }
            let mut arena = base.clone();
            assert_eq!(arena.step(&order), events);
            assert_eq!(arena, expected);
        }
    }
}

#[test]
fn input_slots_bound_the_roster_and_budget() {
    let mut arena = default_arena();
    let before = arena.clone();
    let jump = ActorInput {
        jump: true,
        ..ActorInput::default()
    };
    // Missing slots are idle; extra idle slots are ignored; extra
    // non-idle slots are refused without touching anyone.
    assert_eq!(arena.advance(&[]), vec![]);
    assert_eq!(
        arena.advance(&[
            ActorInput::default(),
            ActorInput::default(),
            ActorInput::default(),
            jump
        ]),
        vec![rejected(3, Rejection::InvalidActor)]
    );
    assert_eq!(arena.fighters, before.fighters);
    assert_eq!(arena.tick(), 2);
    // A slot cannot name its actor, so an opponent's slot only moves the
    // opponent: actor identity is the slot index.
    assert_eq!(
        arena.advance(&[ActorInput::default(), jump]),
        vec![ArenaEvent::Jumped { actor: 1 }]
    );
    assert_eq!(arena.fighters[0], before.fighters[0]);
    assert!(arena.fighters[1].height > 0);
    // `step` and `advance` agree on the same intent.
    let mut a = default_arena();
    let mut b = default_arena();
    let input = ActorInput {
        movement: Some(Axes { x: 300, z: -1000 }),
        facing: Some(42),
        jump: true,
        action: ActorInput::pulse(1),
        rewind_ticks: 0,
        cast_buffer_ticks: 0,
        selected: None,
        cancel_aura: None,
    };
    assert_eq!(
        a.advance(&[input]),
        b.step(&[
            ArenaCommand::Attack {
                actor: 0,
                target: 1
            },
            JUMP,
            ArenaCommand::Face {
                actor: 0,
                facing: 42
            },
            ArenaCommand::Move {
                actor: 0,
                x: 300,
                z: -1000
            },
        ])
    );
    assert_eq!(a, b);
}

#[test]
fn state_hash_is_stable_and_covers_authoritative_state() {
    let mut arena = Arena {
        tick: 7,
        max_round_ticks: MAX_ROUND_TICKS,
        preparation_ticks: 0,
        layout: fixture(),
        position_history: PositionHistory::default(),
        rules: Rules::Match,
        slots: Vec::new(),
        next_id: 1,
        seed: 0,
        auto_attacks: true,
        replaying: false,
        health_permille: health_permille(Rules::Match),
        sandbox: None,
        fighters: vec![
            Combatant {
                class: Class::Test,
                position: Position {
                    x: -1_000,
                    z: 2_000,
                },
                height: 0,
                vertical_velocity: 0,
                momentum: Position { x: 0, z: 0 },
                // Literal values, not the data's: the golden hash must
                // not move when the data is retuned.
                health: 30_000,
                resources: Resources::from_slice(&[100, 0]).unwrap(),
                gcd_remaining: 0,
                lockouts: Lockouts::EMPTY,
                cooldowns: vec![0; SpellId::count()],
                active_cast: None,
                buffered_cast: None,
                facing: 0,
                auras: Auras::EMPTY,
                diminishing: Diminishing::EMPTY,
                swing_remaining: 0,
                engaged: None,
                areas: Vec::new(),
                anchors: Vec::new(),
                wall: None,
                motion: None,
                tempo: Tempo::IDLE,
                unit: None,
                ledger: crate::procs::Ledger::default(),
                stats: crate::stats::StatPoints::NONE,
            },
            Combatant {
                class: Class::Test,
                position: Position {
                    x: 1_000,
                    z: -2_000,
                },
                height: 220,
                vertical_velocity: 200,
                momentum: Position { x: 240, z: 0 },
                health: 22_500,
                resources: Resources::from_slice(&[65, 7]).unwrap(),
                gcd_remaining: 12,
                lockouts: Lockouts::EMPTY,
                cooldowns: {
                    let mut cooldowns = vec![0; SpellId::count()];
                    cooldowns[0] = 30;
                    cooldowns[2] = 120;
                    cooldowns
                },
                active_cast: Some(ActiveCastState {
                    spell: SpellId::named("rift_bolt"),
                    target: Some(0),
                    point: None,
                    remaining_ticks: 20,
                    total_ticks: 45,
                }),
                buffered_cast: Some(BufferedCast {
                    spell: SpellId::named("pulse"),
                    target: Some(0),
                    point: None,
                    turn: 0,
                }),
                facing: HALF_TURN,
                auras: Auras::from_list(&[Aura {
                    spell: SpellId::named("blight"),
                    effect: 0,
                    caster: 0,
                    remaining_ticks: 90,
                    amount: 0,
                }])
                .unwrap(),
                diminishing: {
                    let mut dr = Diminishing::EMPTY;
                    dr.set(
                        crate::diminishing::DrKind::Stun,
                        crate::diminishing::DrEntry {
                            applications: 1,
                            ticks_left: 400,
                        },
                    );
                    dr
                },
                swing_remaining: 0,
                engaged: None,
                areas: Vec::new(),
                anchors: Vec::new(),
                wall: None,
                // A knockback in flight (ADR 0106).
                motion: Some(ForcedMotion {
                    kind: Displacement::Knockback,
                    spell: SpellId::named("pulse"),
                    goal: MotionGoal::Point(Position {
                        x: 4_000,
                        z: -2_000,
                    }),
                    step_mm: 600,
                    remaining_ticks: 5,
                    untargetable: false,
                }),
                tempo: Tempo::IDLE,
                unit: None,
                ledger: crate::procs::Ledger::default(),
                stats: crate::stats::StatPoints::NONE,
            },
        ],
        result: None,
    };
    // Golden value: the digest is a cross-build contract (server, replay,
    // browser), so its byte layout must only change deliberately.
    assert_eq!(arena.state_hash(), GOLDEN_STATE_HASH);
    assert_eq!(arena.clone().state_hash(), arena.state_hash());
    let mut seen = vec![arena.state_hash()];
    let mutations: [fn(&mut Arena); 57] = [
        |a| a.fighters[0].class = Class::PlagueDoctor,
        // What the rules remember (ADR 0114): an entry, and a capped
        // gain's second.
        |a| {
            a.fighters[1].ledger.push(crate::procs::Entry {
                mark: crate::procs::Mark::Cooldown,
                spell: SpellId::named("pulse"),
                leaf: 0,
                caster: 1,
                other: 1,
                ticks: 9,
                amount: 0,
            });
        },
        |a| a.fighters[0].ledger.window[0] = 3,
        // Resource timing (ADR 0108): a hold, and a beat.
        |a| a.fighters[1].tempo.holds[1] = 30,
        // Time left in combat (ADR 0112).
        |a| a.fighters[1].tempo.combat = 30,
        |a| {
            a.fighters[1].tempo.beat = Some(crate::resources::Beat {
                school: crate::schools::School::new(0),
                ticks_left: 9,
            });
        },
        // What a shield holds (ADR 0103).
        |a| {
            a.fighters[1].auras = Auras::from_list(&[Aura {
                spell: SpellId::named("test_ward"),
                effect: 0,
                caster: 0,
                remaining_ticks: 89,
                amount: 100,
            }])
            .unwrap();
        },
        |a| {
            a.fighters[1].auras = Auras::from_list(&[Aura {
                spell: SpellId::named("test_ward"),
                effect: 0,
                caster: 0,
                remaining_ticks: 89,
                amount: 101,
            }])
            .unwrap();
        },
        |a| {
            a.fighters[1].auras = Auras::from_list(&[Aura {
                spell: SpellId::named("blight"),
                effect: 0,
                caster: 0,
                remaining_ticks: 89,
                amount: 0,
            }])
            .unwrap();
        },
        |a| {
            a.fighters[1].auras = Auras::from_list(&[Aura {
                spell: SpellId::named("blight"),
                effect: 0,
                caster: 1,
                remaining_ticks: 89,
                amount: 0,
            }])
            .unwrap();
        },
        |a| a.fighters[1].auras.clear(),
        |a| {
            let dr = &mut a.fighters[1].diminishing;
            dr.set(
                crate::diminishing::DrKind::Stun,
                crate::diminishing::DrEntry {
                    applications: 1,
                    ticks_left: 399,
                },
            );
        },
        |a| {
            let dr = &mut a.fighters[1].diminishing;
            dr.set(
                crate::diminishing::DrKind::Stun,
                crate::diminishing::DrEntry {
                    applications: 2,
                    ticks_left: 399,
                },
            );
        },
        |a| a.fighters[1].diminishing.clear(),
        |a| a.fighters[0].facing = 1,
        |a| a.fighters[1].health -= 1,
        |a| a.fighters[0].position.x += 1,
        |a| a.fighters[1].resources.as_mut_slice()[0] -= 1,
        |a| a.fighters[1].resources.as_mut_slice()[1] -= 1,
        |a| a.fighters[1].resources = Resources::from_slice(&[65]).unwrap(),
        |a| a.fighters[1].gcd_remaining += 1,
        |a| {
            a.fighters[1]
                .lockouts
                .lock(crate::schools::School::new(0), 1);
        },
        |a| {
            a.fighters[1]
                .lockouts
                .lock(crate::schools::School::new(1), 1);
        },
        |a| a.fighters[1].cooldowns[SpellId::named("pulse").index()] += 1,
        |a| a.fighters[1].active_cast.as_mut().unwrap().remaining_ticks -= 1,
        // A ground cast's point (ADR 0101), present and moved.
        |a| a.fighters[1].active_cast.as_mut().unwrap().point = Some(Position { x: 5, z: 6 }),
        |a| a.fighters[1].active_cast.as_mut().unwrap().point = Some(Position { x: 5, z: 7 }),
        |a| a.fighters[1].active_cast = None,
        |a| a.fighters[1].buffered_cast.as_mut().unwrap().point = Some(Position { x: 5, z: 6 }),
        |a| a.fighters[1].buffered_cast.as_mut().unwrap().turn = 1,
        |a| a.fighters[1].buffered_cast.as_mut().unwrap().turn = 2,
        |a| a.fighters[1].buffered_cast.as_mut().unwrap().target = None,
        |a| a.fighters[1].buffered_cast = None,
        |a| a.fighters[1].swing_remaining += 1,
        |a| {
            a.fighters[0].engaged = Some(Engaged {
                actor: 1,
                chosen: false,
            })
        },
        // A telegraph or zone (ADR 0102), and each of its fields.
        |a| {
            a.fighters[0].areas.push(GroundArea {
                spell: SpellId::named("test_ground_flare"),
                centre: Position { x: 1, z: 2 },
                aim: 0,
                stage: crate::zones::Stage::Telegraph,
                remaining_ticks: 9,
                holders: 0,
                entered: 0,
                anchor: None,
            })
        },
        |a| a.fighters[0].areas[0].spell = SpellId::named("test_ground_mire"),
        |a| a.fighters[0].areas[0].centre.z += 1,
        |a| a.fighters[0].areas[0].aim += 1,
        |a| a.fighters[0].areas[0].stage = crate::zones::Stage::Zone,
        |a| a.fighters[0].areas[0].remaining_ticks += 1,
        |a| a.fighters[0].areas[0].holders = 2,
        |a| a.fighters[0].areas[0].entered = 2,
        // The unit it follows (ADR 0111).
        |a| a.fighters[0].areas[0].anchor = Some(1),
        // A ground anchor (ADR 0117), idle and flaring.
        |a| {
            a.fighters[0].anchors.push(crate::anchors::Anchor {
                kind: crate::anchors::AnchorKind(0),
                centre: Position { x: 1_000, z: 0 },
                remaining_ticks: 30,
                flare: None,
            })
        },
        |a| {
            a.fighters[0].anchors.push(crate::anchors::Anchor {
                kind: crate::anchors::AnchorKind(0),
                centre: Position { x: 1_000, z: 0 },
                remaining_ticks: 30,
                flare: Some(crate::anchors::Flare {
                    spell: SpellId::named("test_collapse"),
                    remaining_ticks: 3,
                }),
            })
        },
        // A timed move (ADR 0106), each of its fields.
        |a| a.fighters[1].motion.as_mut().unwrap().kind = Displacement::Pull,
        |a| a.fighters[1].motion.as_mut().unwrap().spell = SpellId::named("rift_bolt"),
        |a| {
            a.fighters[1].motion.as_mut().unwrap().goal = MotionGoal::Point(Position {
                x: 4_000,
                z: -1_999,
            })
        },
        |a| {
            a.fighters[1].motion.as_mut().unwrap().goal = MotionGoal::Unit {
                actor: 0,
                stop_mm: 1_500,
            }
        },
        |a| a.fighters[1].motion.as_mut().unwrap().step_mm += 1,
        |a| a.fighters[1].motion.as_mut().unwrap().remaining_ticks -= 1,
        |a| a.fighters[1].motion.as_mut().unwrap().untargetable = true,
        |a| a.fighters[1].motion = None,
        |a| a.tick += 1,
        |a| a.result = Some(RoundResult::Draw),
        |a| a.result = Some(RoundResult::TimeLimitDraw),
    ];
    for mutate in mutations {
        mutate(&mut arena);
        let hash = arena.state_hash();
        assert!(!seen.contains(&hash));
        seen.push(hash);
    }
}

#[test]
fn restored_arenas_continue_exactly_like_the_original() {
    let mut original = close_quarters(2, 1_000);
    original.step(&[forward(), JUMP, ATTACK]);
    let mut restored = Arena::restore(
        original.layout().clone(),
        original.tick(),
        original.fighters().to_vec(),
        original.result(),
    )
    .unwrap();
    assert_eq!(restored, original);
    assert_eq!(restored.state_hash(), original.state_hash());
    let commands = [forward(), ArenaCommand::Jump { actor: 3 }];
    assert_eq!(restored.step(&commands), original.step(&commands));
    assert_eq!(restored, original);
    let one = original.fighters()[0].clone();
    for count in [0, 1, 3, 8] {
        assert!(Arena::restore(fixture(), 0, vec![one.clone(); count], None).is_none());
    }
    // In-place restore updates state without cloning the layout and keeps
    // the previous state intact when given an invalid fighter count.
    let mut reusable = default_arena();
    assert!(reusable.restore_in_place(original.tick(), original.fighters(), original.result(),));
    assert_eq!(reusable, original);
    assert_eq!(
        Arena::hash_state(original.tick(), original.fighters(), original.result()),
        original.state_hash()
    );
    for count in [0, 1, 3, 8] {
        assert!(!reusable.restore_in_place(99, &vec![one.clone(); count], None));
        assert_eq!(reusable, original);
    }
}

#[test]
fn restore_rejects_corrupted_combat_and_cast_invariants() {
    let base = close_quarters(1, 3_000);
    let valid = base.fighters().to_vec();
    let bad_cases: Vec<Vec<Combatant>> = vec![
        {
            let mut f = valid.clone();
            f[0].health = max_health(crate::classes::Class::DEFAULT) + 1;
            f
        },
        {
            let mut f = valid.clone();
            f[0].resources.as_mut_slice()[mana_slot()] = max_resource(
                crate::classes::Class::DEFAULT,
                crate::classes::Resource::Mana,
            ) + 1;
            f
        },
        {
            let mut f = valid.clone();
            f[0].active_cast = Some(ActiveCastState {
                spell: SpellId::named("pulse"), // instant spell cannot be active cast
                target: Some(1),
                point: None,
                remaining_ticks: 1,
                total_ticks: 1,
            });
            f
        },
        {
            let mut f = valid.clone();
            f[0].active_cast = Some(ActiveCastState {
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
                point: None,
                remaining_ticks: 0,
                total_ticks: 45,
            });
            f
        },
        {
            let mut f = valid.clone();
            f[0].active_cast = Some(ActiveCastState {
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
                point: None,
                remaining_ticks: 46,
                total_ticks: 45,
            });
            f
        },
        {
            let mut f = valid.clone();
            f[0].active_cast = Some(ActiveCastState {
                spell: SpellId::named("rift_bolt"),
                target: Some(2), // out of bounds target
                remaining_ticks: 10,
                point: None,
                total_ticks: 45,
            });
            f
        },
        {
            let mut f = valid.clone();
            f[0].health = 0;
            f[0].active_cast = Some(ActiveCastState {
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
                point: None,
                remaining_ticks: 10,
                total_ticks: 45,
            });
            f
        },
    ];
    for fighters in bad_cases {
        assert!(Arena::restore(fixture(), 1, fighters, None).is_none());
    }

    // A cast or held spell outside the fighter's kit (ADR 0095): the
    // test class has `slumber` and `blight`, the PlagueDoctor has not.
    let slumber = SpellId::named("slumber");
    let outside_kit: [fn(&mut Combatant); 2] = [
        |fighter| {
            fighter.active_cast = Some(ActiveCastState {
                spell: SpellId::named("slumber"),
                target: Some(1),
                point: None,
                remaining_ticks: 10,
                total_ticks: SpellId::named("slumber").spell().cast_ticks,
            });
        },
        |fighter| {
            fighter.buffered_cast = Some(BufferedCast {
                spell: SpellId::named("blight"),
                target: Some(1),
                point: None,
                turn: 0,
            });
        },
    ];
    assert!(slumber.spell().cast_ticks > 0);
    for set in outside_kit {
        let mut f = valid.clone();
        set(&mut f[0]);
        assert_eq!(f[0].class, crate::classes::Class::Test);
        assert!(Arena::restore(fixture(), 1, f.clone(), None).is_some());
        let plague = Combatant::of_class(
            crate::classes::Class::PlagueDoctor,
            f[0].position,
            f[0].facing,
        );
        f[0] = Combatant {
            class: plague.class,
            resources: plague.resources,
            ..f[0].clone()
        };
        assert!(Arena::restore(fixture(), 1, f, None).is_none());
    }
}

#[test]
fn simultaneous_combat_boundaries_stay_order_independent_and_respect_movement() {
    use crate::spells::SpellId;

    // 1. Simultaneous lethal damage + Mend completion on the same tick never revives a dead target.
    let mut lethal_heal = close_quarters(2, 2_000);
    lethal_heal.fighters[0].health = attack_damage();
    lethal_heal.step(&[ArenaCommand::Cast {
        actor: 2,
        spell: SpellId::named("mend"),
        target: Some(0),
    }]);
    for _ in 1..SpellId::named("mend").spell().cast_ticks {
        lethal_heal.step(&[]);
    }
    let mut swapped = lethal_heal.clone();
    let cmds = [
        ArenaCommand::Attack {
            actor: 1,
            target: 0,
        },
        ArenaCommand::Face {
            actor: 2,
            facing: 123,
        },
    ];
    let events = lethal_heal.step(&cmds);
    let mut rev = cmds;
    rev.reverse();
    assert_eq!(swapped.step(&rev), events);
    assert_eq!(lethal_heal, swapped);
    assert_eq!(lethal_heal.fighters()[0].health, 0);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, ArenaEvent::Healed { .. }))
    );

    // 2. Target dying before completion tick interrupts the cast as TargetDead without personal CD.
    let mut target_dead = close_quarters(2, 2_000);
    target_dead.fighters[1].health = attack_damage();
    target_dead.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
    }]);
    // Teammate kills actor 1 mid-cast; round continues because actor 3 still stands.
    target_dead.step(&[ArenaCommand::Attack {
        actor: 2,
        target: 1,
    }]);
    assert_eq!(target_dead.fighters()[1].health, 0);
    for _ in 2..SpellId::named("rift_bolt").spell().cast_ticks {
        assert_eq!(target_dead.step(&[]), vec![]);
    }
    assert_eq!(
        target_dead.step(&[]),
        vec![ArenaEvent::CastInterrupted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            reason: InterruptReason::TargetDead,
            by: None,
        }]
    );
    assert_eq!(
        target_dead.fighters()[0].cooldown_remaining(SpellId::named("rift_bolt")),
        0
    );

    // 3. Same-tick CastStarted (RiftBolt) + enemy Quell whiffs regardless of command order.
    let mut same_tick = close_quarters(1, 5_000);
    let mut same_tick_rev = same_tick.clone();
    let pair = [
        ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        },
        ArenaCommand::Cast {
            actor: 1,
            spell: SpellId::named("quell"),
            target: Some(0),
        },
    ];
    let events = same_tick.step(&pair);
    let mut pair_rev = pair;
    pair_rev.reverse();
    assert_eq!(same_tick_rev.step(&pair_rev), events);
    assert_eq!(same_tick, same_tick_rev);
    assert!(same_tick.fighters()[0].lockouts.is_empty());
    assert!(same_tick.fighters()[0].active_cast.is_some());
    assert_eq!(
        same_tick.fighters()[1].cooldown_remaining(SpellId::named("quell")),
        SpellId::named("quell").spell().cooldown_ticks - 1
    );

    // 4. Zero-vector Move { x: 0, z: 0 } keeps stationary casts running; jumping interrupts/blocks them.
    let mut idle_move = close_quarters(1, 5_000);
    idle_move.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
    }]);
    let events = idle_move.step(&[ArenaCommand::Move {
        actor: 0,
        x: 0,
        z: 0,
    }]);
    assert_eq!(events, vec![ArenaEvent::Moved { actor: 0 }]);
    assert!(idle_move.fighters()[0].active_cast.is_some());

    // Jumping mid-cast interrupts the stationary cast as Moved.
    let events = idle_move.step(&[JUMP]);
    assert_eq!(
        events,
        vec![
            ArenaEvent::Jumped { actor: 0 },
            ArenaEvent::CastInterrupted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                reason: InterruptReason::Moved,
                by: None,
            },
        ]
    );
    // While airborne (`height > 0`), starting a stationary cast is rejected as Moving.
    assert!(idle_move.fighters()[0].height > 0);
    idle_move.fighters[0].gcd_remaining = 0;
    assert_eq!(
        idle_move.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        }]),
        vec![rejected(0, Rejection::Moving)]
    );
}

// Slice 1.2 (rules 14): the hash also covers each fighter's swing timer
// and engaged enemy, and the cooldown of the fixture's `test_melee_sap`.
// Slice 1.3a (rules 15): the same layout, with the cooldowns of the area
// fixtures (ADR 0100) at the end of each fighter's list. Slice 1.3b
// (rules 16): a cast's ground point after its target, active and
// buffered (ADR 0101), and the ground fixtures' cooldowns. Slice 1.3c
// (rules 17): each fighter's telegraphs and zones after its engaged
// enemy (ADR 0102), and the zone fixtures' cooldowns. Slice 1.4
// (rules 18): each aura's amount after its timer, and the shield
// fixtures' cooldowns (ADR 0103). Slice 1.5 (rules 19): the same
// layout, with the cooldowns of the immunity fixtures and the shared
// Break Free (ADR 0104) at the end of each fighter's list. Slice 1.6
// (rules 20): the same layout, with the cooldowns of the dispel
// fixtures (ADR 0105) before Break Free's. Slice 1.7 (rules 21): each
// fighter's timed move after its areas, and the cooldowns of the
// movement fixtures before Break Free's (ADR 0106). Slice 1.8 (rules
// 22): a timer per spell school in place of the one lockout timer, and
// the school fixtures' cooldowns before Break Free's (ADR 0107). Slice
// 1.9 (rules 23): each fighter's resource holds and beat after its timed
// move, and the resource fixtures' cooldowns before Break Free's
// (ADR 0108). Slice 1.10b (rules 24): each fighter's summon state after
// its beat, and the summon fixtures' cooldowns, Test Clutch's among
// them (ADR 0110). Slice 1.11 (rules 27): each fighter's time left in
// combat after its beat, and the stealth fixtures' cooldowns before
// Break Free's (ADR 0112). Slice 1.12 (rules 28): the link fixtures'
// cooldowns before Break Free's (ADR 0113). Slice 1.13a (rules 29):
// the proc and modifier fixtures' cooldowns before Break Free's (ADR
// 0114); an empty ledger hashes nothing. Slice 1.13b (rules 30): the
// channel fixtures' cooldowns before Break Free's (ADR 0115). Slice
// 1.13c (rules 31): the spreading fixtures' cooldowns before Break
// Free's (ADR 0116). Slice 1.14 (rules 32): the anchor fixtures'
// cooldowns before Break Free's; each fighter's ground anchors before
// its areas, only when it has some (ADR 0117). Slice 1.15 (rules 33):
// the control behaviour fixtures' cooldowns before Break Free's (ADR
// 0118). Phase 3a (data only, rules 34 unchanged): the Gladiator's kit
// comes first in the spell list, so every spell index it hashes moved.
// Rules 36: the shield-break fixtures' cooldowns before Break Free's.
// Rules 38: the Nightblade's fixtures' cooldowns before Break Free's.
// The balance slice after the Nightblade measurement (data only): the
// shield fixtures' blow (`test_strike`) cooldown before Break Free's.
// Rules 39: the Sunwarden's kit (Phase 3 slice 1) moved the spell
// indices after it. The Necromancer's kit (Phase 3 slice 1, data only,
// rules unchanged) moved them again. Rules 44: the PlagueDoctor's kit
// (Phase 3 slice 1) replaced the shared 4-spell kit in its file, which
// moved to the test class (so the four's spell indices, and every
// index after the PlagueDoctor's, moved); the melee fixture takes the
// same four from the test class (`include_tags`).
// Rules 45: the Riftcaller's kit (Phase 3 slice 1; the byte layout
// unchanged) filled its file, moving the spell indices after it once
// more. Rules 46: the Bloodbinder's kit (Phase 3 slice 1; the byte
// layout unchanged) filled its file, moving the spell indices after it
// (the test classes' fixtures) again. Rules 47: the Tidesinger's kit
// (Phase 3 slice 1; the byte layout unchanged) filled its file, moving
// the test classes' spell indices once more.
// Rules 48: the Wildkeeper's kit (Phase 3 slice 1, rules 46 on its own
// branch; the byte layout unchanged) filled its file, moving the spell
// indices after it (the Bloodbinder's, the Tidesinger's and the test
// classes') once more.
// Rules 61: the Bloodbinder's Arterial Surge proc (2026-12-21; the
// byte layout unchanged) added a hidden ability to its file, moving
// the spell indices after it once more.
// ADR 0232: the wall fixture lengthened the test class's kit and moved
// the shared abilities' indices. Without that ability the digest is the
// one before: a fighter with no wall is hashed as it was.
// The class redesign's rule fixtures (ADR 0231; the byte layout
// unchanged) lengthened the test class's kit and moved the shared
// abilities' indices.
// The Necromancer's redesigned kit (data only; the byte layout unchanged)
// has fewer abilities, which moved the spell indices after it.
const GOLDEN_STATE_HASH: u64 = 4_252_332_171_601_221_038;
