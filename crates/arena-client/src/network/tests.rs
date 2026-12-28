use super::*;
use arena_protocol::{
    PROTOCOL_VERSION, Snapshot, TickEvent, Welcome, WireEvent, WireRejection, WireResult,
};
use arena_sim::arena::{ActorInput, Arena, ArenaCommand, ArenaEvent, Axes};

fn colosseum_hash() -> u64 {
    arena_map::built_ins()[0].hash
}

fn layout() -> Layout {
    arena_map::colosseum().layout
}

fn welcome(actor: u8, team_size: u8) -> Vec<u8> {
    welcome_with_limit(actor, team_size, arena_sim::arena::MAX_ROUND_TICKS)
}

fn welcome_with_limit(actor: u8, team_size: u8, round_ticks: u64) -> Vec<u8> {
    ServerMessage::Welcome(Welcome {
        protocol: PROTOCOL_VERSION,
        actor,
        team_size,
        tick: 0,
        tick_rate: 30,
        round_ticks,
        preparation_ticks: 0,
        rules: arena_protocol::RULES_VERSION,
        data: arena_protocol::data_version(),
        map: colosseum_hash(),
        spectator: false,
        hub: false,
    })
    .encode()
}

fn snapshot(arena: &Arena, ack: u32, events: Vec<TickEvent>, connected: &[bool]) -> Vec<u8> {
    ServerMessage::Snapshot(Snapshot::capture(arena, ack, events, connected)).encode()
}

fn feed(generation: u32, frames: Vec<Vec<u8>>) -> Feed {
    Feed { generation, frames }
}

/// A session welcomed as `seat` in a `team_size` match.
fn joined(seat: u8, team_size: u8) -> Session {
    let mut session = Session::default();
    session.receive(&feed(1, vec![welcome(seat, team_size)]), 0.0, &layout());
    assert_eq!(session.phase, Phase::Waiting);
    session
}

#[test]
fn seats_are_renumbered_so_the_local_player_is_actor_zero() {
    assert_eq!(seat_order(0, 2), vec![0, 1]);
    assert_eq!(seat_order(1, 2), vec![1, 0]);
    assert_eq!(seat_order(3, 6), vec![3, 0, 1, 2, 5, 4]);
    for count in [2, 4, 6] {
        for seat in 0..count {
            let order = seat_order(seat, count);
            let mut sorted = order.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, (0..count).collect::<Vec<_>>(), "a permutation");
            assert_eq!(order[0], seat);
            for (local, actor) in order.iter().enumerate() {
                // Even locals are this seat's team; odd locals the enemy.
                assert_eq!(local % 2 == 0, actor % 2 == seat % 2);
            }
        }
    }
}

#[test]
fn every_new_socket_restarts_the_sequence_and_frames_wait_for_one() {
    let mut session = Session::default();
    // Generation 0: no socket has opened yet, so nothing is trusted.
    session.receive(&feed(0, vec![welcome(0, 1)]), 0.0, &layout());
    assert_eq!(session.phase, Phase::Connecting);
    // Not joined yet: no intent or pings are sent.
    assert_eq!(session.input([0, 0], 0, false, None, 0.0), None);
    assert_eq!(session.ping(0.0), None);
    session.receive(&feed(1, vec![welcome(0, 1)]), 0.0, &layout());
    assert!(session.joined());
    session.input([0, 0], 0, false, None, 0.0).unwrap();
    session.input([0, 0], 0, false, None, 0.0).unwrap();
    // A new socket (the runtime has greeted it) numbers inputs from 1.
    session.receive(&feed(2, vec![welcome(0, 1)]), 0.0, &layout());
    let frame = session.input([0, 0], 0, false, None, 0.0).unwrap();
    let Ok(ClientMessage::Input(input)) = ClientMessage::decode(&frame) else {
        panic!()
    };
    assert_eq!(input.seq, 1);
    // A closed socket's last frames still arrive under its generation, so
    // the server's final word is not lost.
    session.receive(
        &feed(2, vec![ServerMessage::Error(ErrorCode::Replaced).encode()]),
        0.0,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Closed(ErrorCode::Replaced));
}

#[test]
fn snapshots_are_shown_from_this_seats_side_and_checked_against_their_hash() {
    let mut server = Arena::practice(layout(), 1).unwrap();
    server.step(&[ArenaCommand::Face {
        actor: 1,
        facing: 0x4000,
    }]);
    let mut session = joined(1, 1);
    let mut frame = snapshot(&server, 0, vec![], &[false, true]);
    session.receive(&feed(1, vec![frame.clone()]), 0.0, &layout());
    assert_eq!(session.phase, Phase::Playing);
    let view = session.view(0.0, 0.0).unwrap();
    // Local 0 is server actor 1, and the other seat is shown disconnected.
    assert_eq!(view.fighters[0], server.fighters()[1]);
    assert_eq!(view.fighters[1], server.fighters()[0]);
    assert_eq!(view.connected, vec![true, false]);
    assert!((view.facings[0] - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    assert_eq!(session.stats.hash_mismatches, 0);
    assert_eq!(
        Arena::hash_state(server.tick(), server.fighters(), server.result()),
        server.state_hash()
    );
    // A snapshot whose state does not match its hash is counted.
    let mut wrong = match ServerMessage::decode(&frame).unwrap() {
        ServerMessage::Snapshot(snapshot) => snapshot,
        _ => unreachable!(),
    };
    wrong.hash ^= 1;
    wrong.tick += 1;
    frame = ServerMessage::Snapshot(wrong).encode();
    session.receive(&feed(1, vec![frame]), 0.0, &layout());
    assert_eq!(session.stats.hash_mismatches, 1);
}

#[test]
fn inputs_carry_this_seats_intent_with_targets_in_server_numbering() {
    let mut session = joined(1, 1);
    let frame = session
        .input([500, -1000], 0x8000, true, Some(1), 0.0)
        .unwrap();
    assert_eq!(
        ClientMessage::decode(&frame),
        Ok(ClientMessage::Input(InputFrame {
            seq: 1,
            movement: [500, -1000],
            facing: 0x8000,
            jump: true,
            // Local 1 (the enemy) is server actor 0.
            action: InputFrame::pulse(0),
            view_tick: 0,
            cast_buffer: 0,
            target: None,
            cancel_aura: None,
        }))
    );
    // Non-Pulse spells translate local target indices through seat ordering
    // too, and casts carry the cast buffer setting.
    session.set_cast_buffer(12);
    let bolt = session
        .input_action(
            [0, 0],
            0x4000,
            false,
            Some(arena_sim::arena::CastAction::Cast {
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
            }),
            None,
            0.01,
        )
        .unwrap();
    assert_eq!(
        ClientMessage::decode(&bolt),
        Ok(ClientMessage::Input(InputFrame {
            seq: 2,
            movement: [0, 0],
            facing: 0x4000,
            jump: false,
            action: arena_protocol::WireAction::Cast {
                spell: arena_protocol::WireSpell::named("rift_bolt"),
                target: Some(0),
            },
            view_tick: 0,
            cast_buffer: 12,
            target: None,
            cancel_aura: None,
        }))
    );
    let mend = session
        .input_action(
            [0, 0],
            0x4000,
            false,
            Some(arena_sim::arena::CastAction::Cast {
                spell: SpellId::named("mend"),
                target: Some(0),
            }),
            None,
            0.02,
        )
        .unwrap();
    assert_eq!(
        ClientMessage::decode(&mend),
        Ok(ClientMessage::Input(InputFrame {
            seq: 3,
            movement: [0, 0],
            facing: 0x4000,
            jump: false,
            action: arena_protocol::WireAction::Cast {
                spell: arena_protocol::WireSpell::named("mend"),
                target: Some(1),
            },
            view_tick: 0,
            cast_buffer: 12,
            target: None,
            cancel_aura: None,
        }))
    );
    // A ground cast's point is a world position, sent as it is with the
    // buffer (ADR 0101).
    let point = arena_sim::arena::Position {
        x: -4_250,
        z: 9_000,
    };
    let ground = session
        .input_action(
            [0, 0],
            0x4000,
            false,
            Some(arena_sim::arena::CastAction::CastAt {
                spell: SpellId::named("test_ground_blast"),
                point,
            }),
            None,
            0.025,
        )
        .unwrap();
    assert!(matches!(
        ClientMessage::decode(&ground),
        Ok(ClientMessage::Input(InputFrame {
            action: arena_protocol::WireAction::CastAt { spell, point: sent },
            cast_buffer: 12,
            ..
        })) if spell == arena_protocol::WireSpell::named("test_ground_blast")
            && arena_sim::arena::Position::from(sent) == point
    ));
    // A frame without a cast never carries the buffer.
    // Every frame names the selected unit, the enemy here, by its server
    // actor: an auto attack follows it (ADR 0099 amended).
    let idle = session
        .input_action([0, 0], 0x4000, false, None, Some(1), 0.03)
        .unwrap();
    assert!(matches!(
        ClientMessage::decode(&idle),
        Ok(ClientMessage::Input(InputFrame {
            cast_buffer: 0,
            target: Some(0),
            ..
        }))
    ));
    // An acknowledgement 0.1 s later measures input latency.
    let mut server = Arena::practice(layout(), 1).unwrap();
    server.step(&[]);
    session.receive(
        &feed(1, vec![snapshot(&server, 1, vec![], &[true, true])]),
        0.1,
        &layout(),
    );
    assert!((session.stats.input_ms.unwrap() - 100.0).abs() < 1e-6);
    // Pings: at most once a second, and a pong measures the round trip.
    session.receive(&feed(1, vec![]), 1.0, &layout());
    let ping = session.ping(1.0).unwrap();
    assert_eq!(session.ping(1.5), None);
    let Ok(ClientMessage::Ping { nonce }) = ClientMessage::decode(&ping) else {
        panic!()
    };
    session.receive(&feed(1, vec![]), 1.04, &layout());
    session.receive(
        &feed(1, vec![ServerMessage::Pong { nonce }.encode()]),
        1.08,
        &layout(),
    );
    assert!((session.stats.rtt_ms.unwrap() - 80.0).abs() < 1e-6);
    // A stalled frame while a ping is out (the page busy loading): that
    // round trip is the stall's, not the network's, and is not counted.
    let ping = session.ping(2.1).unwrap();
    let Ok(ClientMessage::Ping { nonce }) = ClientMessage::decode(&ping) else {
        panic!()
    };
    session.receive(&feed(1, vec![]), 2.12, &layout());
    session.receive(
        &feed(1, vec![ServerMessage::Pong { nonce }.encode()]),
        2.52,
        &layout(),
    );
    assert!((session.stats.rtt_ms.unwrap() - 80.0).abs() < 1e-6);
}

#[test]
fn the_view_trails_the_newest_snapshot_and_interpolates_between_ticks() {
    let mut server = Arena::practice(layout(), 1).unwrap();
    let mut session = joined(0, 1);
    let mut frames = Vec::new();
    for _ in 0..10 {
        server.step(&[ArenaCommand::Move {
            actor: 0,
            x: 0,
            z: -1000,
        }]);
        frames.push(snapshot(&server, 0, vec![], &[true, true]));
    }
    session.receive(&feed(1, frames), 0.0, &layout());
    // Newest tick 10: the view starts three ticks behind, at tick 7.
    let view = session.view(0.0, 0.0).unwrap();
    assert_eq!(view.tick, 7);
    let z = |tick: f32| arena_sim::arena::MOVE_PER_TICK as f32 * -tick / 1000.0;
    let spawn = Arena::practice(layout(), 1).unwrap().fighters()[0]
        .position
        .z as f32
        / 1000.0;
    assert!((view.positions[0].z - (spawn + z(7.0))).abs() < 1e-3);
    // Half a tick later the view is halfway between ticks 7 and 8.
    let view = session.view(1.0 / 60.0, 1.0 / 60.0).unwrap();
    assert!((view.positions[0].z - (spawn + z(7.5))).abs() < 1e-3);
    assert_eq!(session.stats.underruns, 0);
    assert!((session.stats.delay_ms - 100.0).abs() < 1.0);
    // A second without snapshots: the view snaps forward, then holds at
    // the newest state instead of extrapolating.
    let view = session.view(1.0 / 60.0, 1.0).unwrap();
    assert_eq!(view.tick, 10);
    assert!((view.positions[0].z - (spawn + z(10.0))).abs() < 1e-3);
    assert_eq!(session.stats.underruns, 1);
}

#[test]
fn events_show_when_the_view_reaches_them_and_rejections_at_once() {
    let mut server = Arena::practice(layout(), 1).unwrap();
    let mut session = joined(1, 1);
    let mut frames = Vec::new();
    for tick in 0..10u64 {
        server.step(&[]);
        let events = if tick == 8 {
            vec![
                TickEvent {
                    tick,
                    event: WireEvent::Hit {
                        actor: 0,
                        target: 1,
                        damage: 25,
                        source: arena_protocol::WireSource::Periodic(
                            arena_protocol::WireSpell::named("blight"),
                        ),
                        critical: false,
                    },
                },
                TickEvent {
                    tick,
                    event: WireEvent::Rejected(WireRejection::Cooldown),
                },
            ]
        } else {
            vec![]
        };
        frames.push(snapshot(&server, 0, events, &[true, true]));
    }
    let rejections = session.receive(&feed(1, frames), 0.0, &layout());
    assert_eq!(rejections, vec![Rejection::Cooldown]);
    // The view starts at tick 7: the hit (during tick 8) is not shown yet.
    assert!(session.view(0.0, 0.0).unwrap().shown.is_empty());
    let mut shown = Vec::new();
    for frame in 1..=6 {
        let now = f64::from(frame) / 30.0;
        shown.extend(session.view(1.0 / 30.0, now).unwrap().shown);
    }
    // Server actor 0 hit server actor 1, who is this seat (local 0).
    assert_eq!(
        shown,
        vec![Shown::Hit {
            actor: 1,
            target: 0,
            damage: 25,
            // The source carries through as sent: a pulse of Blight.
            source: arena_sim::arena::Source::Periodic(SpellId::named("blight")),
            critical: false,
        }]
    );
}

#[test]
fn a_stealth_landing_shows_as_a_veil_and_other_auras_as_applied() {
    use arena_protocol::WireSpell;
    let mut server = Arena::practice(layout(), 1).unwrap();
    let mut session = joined(1, 1);
    let mut frames = Vec::new();
    for tick in 0..10u64 {
        server.step(&[]);
        let applied = |spell| TickEvent {
            tick,
            event: WireEvent::AuraApplied {
                actor: 0,
                target: 0,
                spell: WireSpell::named(spell),
                effect: 0,
                duration_ticks: 90,
            },
        };
        let events = if tick == 8 {
            vec![applied("test_veil"), applied("test_nova")]
        } else {
            vec![]
        };
        frames.push(snapshot(&server, 0, events, &[true, true]));
    }
    session.receive(&feed(1, frames), 0.0, &layout());
    let mut shown = Vec::new();
    for frame in 0..=6 {
        let now = f64::from(frame) / 30.0;
        shown.extend(session.view(1.0 / 30.0, now).unwrap().shown);
    }
    // Server actor 0 is the opponent here (local 1): the veil, and the
    // other aura for its visual (ADR 0122).
    assert_eq!(
        shown,
        vec![
            Shown::Veiled { target: 1 },
            Shown::Applied {
                actor: 1,
                target: 1,
                spell: SpellId::named("test_nova"),
                effect: Some(0),
                refreshed: false,
            },
        ]
    );
}

#[test]
fn a_displacement_shows_with_its_spell_and_ends_for_the_spell_visuals() {
    // ADR 0122: a teleport's streak needs where it left and landed.
    use arena_protocol::{WireDisplacement, WireSpell};
    let mut server = Arena::practice(layout(), 1).unwrap();
    let mut session = joined(1, 1);
    let mut frames = Vec::new();
    for tick in 0..10u64 {
        server.step(&[]);
        let moved = |spell, kind| TickEvent {
            tick,
            event: WireEvent::Displaced {
                actor: 0,
                target: 0,
                spell: WireSpell::named(spell),
                kind,
                from: [1_000, -2_000],
                to: [3_000, 4_000],
            },
        };
        let events = if tick == 8 {
            vec![
                moved("test_blink", WireDisplacement::Teleport),
                moved("test_shove", WireDisplacement::Knockback),
            ]
        } else {
            vec![]
        };
        frames.push(snapshot(&server, 0, events, &[true, true]));
    }
    session.receive(&feed(1, frames), 0.0, &layout());
    let mut shown = Vec::new();
    for frame in 0..=6 {
        let now = f64::from(frame) / 30.0;
        shown.extend(session.view(1.0 / 30.0, now).unwrap().shown);
    }
    let landed = |spell, teleport| Shown::Displaced {
        // Server actor 0 is the opponent here (local 1).
        actor: Some(1),
        target: 1,
        spell: SpellId::named(spell),
        teleport,
        from: arena_sim::arena::Position {
            x: 1_000,
            z: -2_000,
        },
        to: arena_sim::arena::Position { x: 3_000, z: 4_000 },
    };
    assert_eq!(
        shown,
        vec![landed("test_blink", true), landed("test_shove", false)]
    );
}

/// The player's own instant cast has no bar to end: its completion waits
/// for the view like the blow it made, so both show on one frame and its
/// flash and sound play once. A timed one's ends its bar at once.
#[test]
fn an_own_instant_cast_completes_with_its_blow() {
    let completed = |id: &str| Shown::CastCompleted {
        actor: 0,
        spell: SpellId::named(id),
        target: Some(1),
    };
    assert!(!own_cast_event(completed("repulse_seam")));
    assert!(!own_cast_event(completed("pare_away")));
    assert!(own_cast_event(completed("sundering_lance")));
}

#[test]
fn the_players_own_cast_and_timers_skip_the_interpolation_delay() {
    use arena_protocol::WireSpell;
    use arena_sim::arena::ActiveCastState;
    use arena_sim::spells::SpellId;

    let mut server = Arena::practice(layout(), 1).unwrap();
    let mut session = joined(0, 1);
    let mut frames = Vec::new();
    for _ in 0..9 {
        server.step(&[]);
        frames.push(snapshot(&server, 0, vec![], &[true, true]));
    }
    // On the newest tick both fighters start casting and this player spent
    // resource on a global cooldown.
    let mut fighters = server.fighters().to_vec();
    let cast = |target| ActiveCastState {
        spell: SpellId::named("rift_bolt"),
        target: Some(target),
        point: None,
        remaining_ticks: 45,
        total_ticks: 45,
    };
    fighters[0].active_cast = Some(cast(1));
    fighters[0].gcd_remaining = 45;
    let mana = fighters[0].resource(arena_sim::classes::Resource::Mana);
    fighters[0].set_resource(arena_sim::classes::Resource::Mana, mana - 10);
    fighters[1].active_cast = Some(cast(0));
    let newest = Arena::restore(layout(), 10, fighters.clone(), None).unwrap();
    let started = |actor| TickEvent {
        tick: 9,
        event: WireEvent::CastStarted {
            actor,
            spell: WireSpell::named("rift_bolt"),
            target: Some(1 - actor),
            duration_ticks: 45,
        },
    };
    frames.push(snapshot(
        &newest,
        0,
        vec![started(0), started(1)],
        &[true, true],
    ));
    session.receive(&feed(1, frames), 0.0, &layout());
    // The view trails at tick 7, yet the player's own cast, cooldown and
    // resource are the newest snapshot's, and its cast start shows at once.
    let view = session.view(0.0, 0.0).unwrap();
    assert_eq!(view.tick, 7);
    assert_eq!(view.fighters[0].active_cast, fighters[0].active_cast);
    assert_eq!(view.fighters[0].gcd_remaining, 45);
    assert_eq!(view.fighters[0].resources, fighters[0].resources);
    assert_eq!(
        view.shown,
        vec![Shown::CastStarted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            duration_ticks: 45,
        }]
    );
    // The opponent stays in step with where it is drawn.
    assert_eq!(view.fighters[1].active_cast, None);
    let mut shown = Vec::new();
    for frame in 1..=4 {
        let now = f64::from(frame) / 30.0;
        shown.extend(session.view(1.0 / 30.0, now).unwrap().shown);
    }
    assert_eq!(
        shown,
        vec![Shown::CastStarted {
            actor: 1,
            spell: SpellId::named("rift_bolt"),
            target: Some(0),
            duration_ticks: 45,
        }]
    );
}

#[test]
fn results_and_errors_are_reported_from_this_players_side() {
    let mut server = Arena::practice(layout(), 1).unwrap();
    server.step(&[]);
    let finished = |result: RoundResult| {
        let mut session = joined(1, 1);
        let arena = Arena::restore(
            layout(),
            server.tick(),
            server.fighters().to_vec(),
            Some(result),
        )
        .unwrap();
        let events = vec![TickEvent {
            tick: 0,
            event: WireEvent::Finished(WireResult::from(result)),
        }];
        session.receive(
            &feed(1, vec![snapshot(&arena, 0, events, &[true, true])]),
            0.0,
            &layout(),
        );
        assert_eq!(session.phase, Phase::Finished);
        let view = session.view(1.0, 1.0).unwrap();
        (view.result, view.shown)
    };
    assert_eq!(
        finished(RoundResult::Won { team: 1 }),
        (
            Some(RoundResult::Won { team: 0 }),
            vec![Shown::Finished {
                outcome: Outcome::Won
            }]
        )
    );
    assert_eq!(
        finished(RoundResult::Won { team: 0 }),
        (
            Some(RoundResult::Won { team: 1 }),
            vec![Shown::Finished {
                outcome: Outcome::Lost
            }]
        )
    );
    assert_eq!(
        finished(RoundResult::Draw),
        (
            Some(RoundResult::Draw),
            vec![Shown::Finished {
                outcome: Outcome::Draw
            }]
        )
    );
    assert_eq!(
        finished(RoundResult::TimeLimitDraw),
        (
            Some(RoundResult::TimeLimitDraw),
            vec![Shown::Finished {
                outcome: Outcome::TimeLimitDraw
            }]
        )
    );
    // Custom round limits announced in Welcome are retained by the session.
    let mut custom = Session::default();
    assert_eq!(custom.round_ticks(), arena_sim::arena::MAX_ROUND_TICKS);
    custom.receive(
        &feed(1, vec![welcome_with_limit(0, 1, 900)]),
        0.0,
        &layout(),
    );
    assert_eq!(custom.round_ticks(), 900);
    // Out-of-range round limits in Welcome close the session as Malformed.
    for invalid in [0, arena_sim::arena::MAX_ROUND_TICKS + 1] {
        let mut rejected = Session::default();
        rejected.receive(
            &feed(1, vec![welcome_with_limit(0, 1, invalid)]),
            0.0,
            &layout(),
        );
        assert_eq!(rejected.phase, Phase::Closed(ErrorCode::Malformed));
    }

    let mut session = joined(0, 1);
    session.receive(
        &feed(1, vec![ServerMessage::Error(ErrorCode::MatchOver).encode()]),
        0.0,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Closed(ErrorCode::MatchOver));
    assert!(!session.joined());
    let status = session.status_json();
    let value: serde_json::Value = serde_json::from_str(&status).unwrap();
    assert_eq!(value["phase"], "closed");
    assert_eq!(value["error"], "MatchOver");
    assert_eq!(value["seat"], 0);
    // The test welcome announced this build's colosseum.
    assert_eq!(value["mapDiffers"], false);
    // Garbage from the socket closes the session rather than panicking.
    let mut session = joined(0, 1);
    session.receive(&feed(1, vec![vec![0xff, 0xff]]), 0.0, &layout());
    assert_eq!(session.phase, Phase::Closed(ErrorCode::Malformed));
}

/// A running 1v1 seen from seat 0: one server tick so far.
#[test]
fn a_server_playing_by_other_combat_data_is_refused() {
    let other = ServerMessage::Welcome(Welcome {
        protocol: PROTOCOL_VERSION,
        actor: 0,
        team_size: 1,
        tick: 0,
        tick_rate: 30,
        round_ticks: arena_sim::arena::MAX_ROUND_TICKS,
        preparation_ticks: 0,
        rules: arena_protocol::RULES_VERSION,
        data: arena_protocol::data_version() ^ 1,
        map: colosseum_hash(),
        spectator: false,
        hub: false,
    })
    .encode();
    let arena = Arena::practice(layout(), 1).unwrap();
    let mut session = Session::default();
    // Nothing after the welcome is read: spell indices would mean other spells.
    session.receive(
        &feed(
            1,
            vec![other, snapshot(&arena, 0, Vec::new(), &[true, true])],
        ),
        0.0,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Closed(ErrorCode::VersionMismatch));
    assert!(!session.joined());
    // A new connection to a server with the same data joins.
    session.receive(&feed(2, vec![welcome(0, 1)]), 0.0, &layout());
    assert_eq!(session.phase, Phase::Waiting);
}

fn running_session() -> (Session, Arena) {
    let mut server = Arena::practice(layout(), 1).unwrap();
    server.step(&[]);
    let mut session = joined(0, 1);
    session.receive(
        &feed(1, vec![snapshot(&server, 0, vec![], &[true, true])]),
        0.0,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Playing);
    (session, server)
}

fn forward() -> ActorInput {
    ActorInput {
        movement: Some(Axes { x: 0, z: -1000 }),
        facing: Some(0),
        jump: false,
        action: None,
        rewind_ticks: 0,
        cast_buffer_ticks: 0,
        selected: None,
        cancel_aura: None,
    }
}

#[test]
fn the_players_own_fighter_moves_at_once_and_agrees_with_the_server() {
    let (mut session, mut server) = running_session();
    let start = session.own().unwrap().current;
    assert_eq!(start, place(&server.fighters()[0]));
    // The input moves the fighter before any server reply.
    session.input([0, -1000], 0, false, None, 0.0).unwrap();
    let own = session.own().unwrap();
    let step = arena_sim::arena::MOVE_PER_TICK as f32 / 1000.0;
    assert_eq!(own.previous, start);
    assert!((own.current.z - (start.z - step)).abs() < 1e-4);
    assert_eq!(session.stats.predicted_ticks, 1);
    // Half-way through the tick it is drawn half-way along the step.
    assert!((own.at(0.5).z - (start.z - step / 2.0)).abs() < 1e-4);
    // The server applies the same input: no correction, nothing pending.
    server.advance(&[forward()]);
    session.receive(
        &feed(1, vec![snapshot(&server, 1, vec![], &[true, true])]),
        0.05,
        &layout(),
    );
    assert_eq!(session.stats.corrections, 0);
    assert_eq!(session.stats.predicted_ticks, 0);
    assert_eq!(session.own().unwrap().current, own.current);
    assert_eq!(session.own().unwrap().offset, Vec3::ZERO);
    assert_eq!(session.predicted(), Some(server.fighters()[0].clone()));
    // The HUD and rendering show the predicted fighter, not the delayed view.
    let view = session.view(0.0, 0.05).unwrap();
    assert_ne!(view.positions[0], own.current, "the view itself is delayed");
}

#[test]
fn a_disagreeing_server_is_eased_in_rather_than_snapped() {
    let (mut session, mut server) = running_session();
    session.input([0, -1000], 0, false, None, 0.0).unwrap();
    let drawn = session.own().unwrap().at(1.0);
    // The server acknowledges the input but the fighter stood still.
    server.advance(&[]);
    session.receive(
        &feed(1, vec![snapshot(&server, 1, vec![], &[true, true])]),
        0.05,
        &layout(),
    );
    assert_eq!(session.stats.corrections, 1);
    assert_eq!(
        session.stats.last_correction_mm,
        Some(arena_sim::arena::MOVE_PER_TICK as u64)
    );
    let own = session.own().unwrap();
    assert_eq!(own.current, place(&server.fighters()[0]));
    // At first it is still drawn where it was ...
    assert!((own.at(1.0) - drawn).length() < 1e-4);
    // ... and the difference fades within a few frames.
    for _ in 0..30 {
        session.view(1.0 / 60.0, 0.05);
    }
    assert!((session.own().unwrap().at(1.0) - own.current).length() < 1e-3);
    let status: serde_json::Value = serde_json::from_str(&session.status_json()).unwrap();
    assert_eq!(status["corrections"], 1);
    assert_eq!(status["lastCorrectionMm"], arena_sim::arena::MOVE_PER_TICK);
    assert_eq!(status["predictedTicks"], 0);
}

#[test]
fn nothing_is_predicted_while_waiting_and_a_new_socket_starts_over() {
    let mut session = joined(0, 1);
    let server = Arena::practice(layout(), 1).unwrap();
    session.receive(
        &feed(1, vec![snapshot(&server, 0, vec![], &[true, false])]),
        0.0,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Waiting);
    session.input([0, -1000], 0, false, None, 0.0).unwrap();
    assert_eq!(session.own(), None, "nothing is drawn ahead while waiting");
    assert_eq!(session.stats.predicted_ticks, 1, "but the input is kept");
    // The match starts with that input still in flight; the server applies
    // it on its first tick and the prediction agrees.
    let mut server = server;
    let mut slot = ActorInput::default();
    InputFrame {
        seq: 1,
        movement: [0, -1000],
        facing: 0,
        jump: false,
        action: WireAction::None,
        view_tick: 0,
        cast_buffer: 0,
        target: None,
        cancel_aura: None,
    }
    .merge_into(&mut slot);
    server.advance(&[slot]);
    session.receive(
        &feed(1, vec![snapshot(&server, 1, vec![], &[true, true])]),
        0.1,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Playing);
    assert_eq!(session.stats.corrections, 0);
    assert_eq!(session.predicted(), Some(server.fighters()[0].clone()));
    let (mut session, _) = running_session();
    session.input([0, -1000], 0, false, None, 0.0).unwrap();
    assert!(session.own().is_some());
    session.receive(&feed(2, vec![]), 0.1, &layout());
    assert_eq!(
        session.own(),
        None,
        "a reconnect waits for the server again"
    );
}

#[test]
fn a_catch_up_burst_sends_two_inputs_a_frame_and_predicts_only_those() {
    let (mut session, _) = running_session();
    let start = session.own().unwrap().current;
    // A tab back from the background runs seven fixed ticks in one frame.
    let sent = (0..7)
        .filter_map(|_| session.input([0, -1000], 0, false, None, 5.0))
        .count();
    assert_eq!(sent, 2);
    assert_eq!(session.stats.skipped_inputs, 5);
    assert_eq!(
        (
            session.stats.steps_per_second,
            session.stats.sent_per_second
        ),
        (7, 2)
    );
    assert_eq!(session.stats.predicted_ticks, 2);
    let step = arena_sim::arena::MOVE_PER_TICK as f32 / 1000.0;
    assert!((session.own().unwrap().current.z - (start.z - 2.0 * step)).abs() < 1e-4);
    // The next frame sends again.
    assert!(session.input([0, -1000], 0, false, None, 5.01).is_some());
}

#[test]
fn sending_is_paced_to_keep_one_input_queued_on_the_server() {
    let (mut session, mut server) = running_session();
    // The first snapshot shows an empty queue: send a little faster to
    // build one input of cushion.
    assert!(session.pace() < 1.0);
    let snapshot_with = |server: &Arena, queued: u8| {
        let mut snapshot = Snapshot::capture(server, 0, vec![], &[true, true]);
        snapshot.queued = queued;
        ServerMessage::Snapshot(snapshot).encode()
    };
    // A long queue slows sending (a longer interval) ...
    for _ in 0..60 {
        server.step(&[]);
        session.receive(&feed(1, vec![snapshot_with(&server, 4)]), 0.0, &layout());
    }
    assert!(session.pace() > 1.03, "{}", session.pace());
    assert!(session.pace() <= 1.0 + arena_protocol::prediction::MAX_PACE);
    // ... an empty one speeds it up, and one queued input holds it steady.
    for _ in 0..60 {
        server.step(&[]);
        session.receive(&feed(1, vec![snapshot_with(&server, 0)]), 0.0, &layout());
    }
    assert!(session.pace() < 0.97, "{}", session.pace());
    for _ in 0..120 {
        server.step(&[]);
        session.receive(&feed(1, vec![snapshot_with(&server, 1)]), 0.0, &layout());
    }
    assert!((session.pace() - 1.0).abs() < 0.002, "{}", session.pace());
    let status: serde_json::Value = serde_json::from_str(&session.status_json()).unwrap();
    assert!((status["queued"].as_f64().unwrap() - 1.0).abs() < 0.1);
    assert_eq!(status["queuedMin"], 1);
    // Not running: plain rules tick.
    assert_eq!(joined(0, 1).pace(), 1.0);
}

#[test]
fn returning_from_a_background_tab_keeps_the_server_rate_and_full_speed() {
    // A server 9% slow against this clock. The tab hides for ten seconds,
    // then the queued snapshots trickle in over the next six.
    let mut server = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    server.step(&[]);
    let mut session = joined(0, 1);
    // Parsed once: this loop runs about ten thousand frames.
    let layout = layout();
    let local_per_tick = 1.09 / 30.0;
    let truth = 30.0 / 1.09;
    let mut pending: std::collections::VecDeque<(f64, Vec<u8>)> = Default::default();
    for tick in 1..1200u64 {
        server.step(&[]);
        let sent = tick as f64 * local_per_tick;
        let arrives = if (300..600).contains(&tick) {
            sent + 10.0 - (tick - 300) as f64 / 30.0 + (tick - 300) as f64 * 0.02
        } else if (600..800).contains(&tick) {
            sent + 6.0 * (800 - tick) as f64 / 200.0
        } else {
            sent
        };
        pending.push_back((arrives, snapshot(&server, 0, vec![], &[true, true])));
    }
    let mut now = 0.0;
    let mut worst: f64 = 0.0;
    // Frames the runtime holds while the engine is paused, in order.
    let mut held: Vec<Vec<u8>> = Vec::new();
    let hidden = 300.0 * local_per_tick..300.0 * local_per_tick + 10.0;
    while now < 1200.0 * local_per_tick {
        now += 1.0 / 240.0;
        while pending.front().is_some_and(|(at, _)| *at <= now) {
            held.push(pending.pop_front().unwrap().1);
        }
        if hidden.contains(&now) {
            continue;
        }
        session.receive(&feed(1, std::mem::take(&mut held)), now, &layout);
        // After the first estimate (about a second of snapshots).
        if now > 2.0 {
            worst = worst.max((session.tick_rate() - truth).abs());
        }
    }
    assert!(
        worst < 0.5,
        "the server rate was misjudged by {worst} ticks/s"
    );
}

#[test]
fn one_enemy_down_in_a_team_match_does_not_end_the_round_for_the_hud() {
    // 2v2, this player is seat 1 (team 1): server actors 0 and 2 are the
    // enemies. Enemy actor 0 is defeated; actor 2 still stands.
    let start = Arena::practice(layout(), 2).unwrap();
    let mut fighters = start.fighters().to_vec();
    fighters[0].health = 0;
    let mut server = Arena::restore(layout(), 1, fighters, None).unwrap();
    let mut session = joined(1, 2);
    let mut frames = Vec::new();
    for _ in 0..10 {
        server.step(&[]);
        frames.push(snapshot(&server, 0, vec![], &[true; 4]));
    }
    session.receive(&feed(1, frames), 0.0, &layout());
    assert_eq!(server.result(), None);
    assert_eq!(session.phase, Phase::Playing);
    let view = session.view(0.0, 0.0).unwrap();
    assert_eq!(view.result, None);
    // The HUD's own copy of the arena, in local order, as publish.rs builds it.
    let hud = Arena::restore(layout(), view.tick, view.fighters, view.result).unwrap();
    assert_eq!(hud.result(), None);
    // Local 1 is enemy actor 0 (down), local 3 is enemy actor 2 (standing).
    assert_eq!(seat_order(1, 4), vec![1, 0, 3, 2]);
    assert_eq!(hud.fighters()[1].health, 0);
    assert!(hud.fighters()[3].health > 0);
    assert_eq!(
        hud.can_attack(0, 1),
        Err(arena_sim::arena::Rejection::InvalidTarget)
    );
    assert_ne!(
        hud.can_attack(0, 3),
        Err(arena_sim::arena::Rejection::MatchOver)
    );
}

#[test]
fn server_spawn_headings_face_the_other_team() {
    for size in 1..=3 {
        let arena = Arena::practice(layout(), size).unwrap();
        let fighters = arena.fighters();
        for (actor, fighter) in fighters.iter().enumerate() {
            let heading = yaw(fighter.facing);
            let forward = (-heading.sin(), -heading.cos());
            let enemies: Vec<_> = fighters
                .iter()
                .enumerate()
                .filter(|(other, _)| other % 2 != actor % 2)
                .collect();
            let (ex, ez) = enemies.iter().fold((0.0f32, 0.0f32), |(x, z), (_, f)| {
                (x + f.position.x as f32, z + f.position.z as f32)
            });
            let n = enemies.len() as f32;
            let toward = (
                ex / n - fighter.position.x as f32,
                ez / n - fighter.position.z as f32,
            );
            let length = (toward.0 * toward.0 + toward.1 * toward.1).sqrt();
            let alignment = (forward.0 * toward.0 + forward.1 * toward.1) / length;
            assert!(alignment > 0.9, "{size}v{size} actor {actor}: {alignment}");
        }
    }
}

#[test]
fn a_new_match_hands_over_the_servers_heading_once_per_seat() {
    // Seat 1 (team 1) spawns facing the other way from team 0.
    let server = Arena::practice(layout(), 1).unwrap();
    let mut session = Session::default();
    assert_eq!(session.take_initial_heading(), None, "nothing joined yet");
    session.receive(&feed(1, vec![welcome(1, 1)]), 0.0, &layout());
    assert_eq!(session.take_initial_heading(), None, "no snapshot yet");
    session.receive(
        &feed(1, vec![snapshot(&server, 0, vec![], &[true, true])]),
        0.0,
        &layout(),
    );
    let heading = session.take_initial_heading().unwrap();
    assert!((heading - yaw(server.fighters()[1].facing)).abs() < 1e-6);
    assert!((heading - std::f32::consts::PI).abs() < 1e-3, "{heading}");
    assert_eq!(session.take_initial_heading(), None, "only once");
    // A reconnect to the same seat keeps the player's own heading.
    session.receive(
        &feed(
            2,
            vec![welcome(1, 1), snapshot(&server, 0, vec![], &[true, true])],
        ),
        0.0,
        &layout(),
    );
    assert_eq!(session.take_initial_heading(), None);
    // A different seat (a new match) takes the server's heading again.
    session.receive(
        &feed(
            3,
            vec![welcome(0, 1), snapshot(&server, 0, vec![], &[true, true])],
        ),
        0.0,
        &layout(),
    );
    let heading = session.take_initial_heading().unwrap();
    assert!(heading.abs() < 1e-6, "{heading}");
}

#[test]
fn a_teleport_behind_the_target_hands_over_the_servers_turn_once() {
    // The rules turn a caster stepping behind its target to face it (ADR
    // 0106); the client sends its own heading every input, so it must take
    // the turn or its next input turns the player straight back.
    use arena_protocol::{WireDisplacement, WireSpell};
    let server = Arena::practice(layout(), 1).unwrap();
    let mut session = joined(1, 1);
    let moved = |tick, target, spell| TickEvent {
        tick,
        event: WireEvent::Displaced {
            actor: target,
            target,
            spell: WireSpell::named(spell),
            kind: WireDisplacement::Teleport,
            from: [0, 0],
            to: [0, 1_500],
        },
    };
    let frames = vec![
        // Another fighter's step behind, and the player's plain blink.
        snapshot(
            &server,
            0,
            vec![moved(1, 0, "test_shadestep")],
            &[true, true],
        ),
        snapshot(&server, 0, vec![moved(2, 1, "test_blink")], &[true, true]),
    ];
    session.receive(&feed(1, frames), 0.0, &layout());
    assert_eq!(session.take_turn(), None, "nothing turned this player");
    session.receive(
        &feed(
            1,
            vec![snapshot(
                &server,
                0,
                vec![moved(3, 1, "test_shadestep")],
                &[true, true],
            )],
        ),
        0.0,
        &layout(),
    );
    let heading = session.take_turn().expect("the step behind turned it");
    assert!((heading - yaw(server.fighters()[1].facing)).abs() < 1e-6);
    assert_eq!(session.take_turn(), None, "only once");
}

#[test]
fn cast_and_interrupt_events_and_active_cast_targets_translate_to_local_numbering() {
    use arena_protocol::{WireInterruptReason, WireSpell};
    use arena_sim::arena::{ActiveCastState, InterruptReason};
    use arena_sim::spells::SpellId;

    let mut server = Arena::practice(layout(), 1).unwrap();
    let mut fighters = server.fighters().to_vec();
    fighters[0].active_cast = Some(ActiveCastState {
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
        point: None,
        remaining_ticks: 20,
        total_ticks: 45,
    });
    fighters[0].buffered_cast = Some(arena_sim::arena::BufferedCast {
        spell: SpellId::named("pulse"),
        target: Some(1),
        point: None,
    });
    server = Arena::restore(layout(), 1, fighters, None).unwrap();
    // Join as seat 1: server actor 1 -> local 0, server actor 0 -> local 1.
    let mut session = joined(1, 1);
    let events = vec![
        TickEvent {
            tick: 0,
            event: WireEvent::CastStarted {
                actor: 0,
                spell: WireSpell::named("rift_bolt"),
                target: Some(1),
                duration_ticks: 45,
            },
        },
        TickEvent {
            tick: 0,
            event: WireEvent::CastInterrupted {
                actor: 0,
                spell: WireSpell::named("rift_bolt"),
                reason: WireInterruptReason::Interrupted,
                by: Some(arena_protocol::WireInterrupter {
                    actor: 1,
                    spell: WireSpell::named("quell"),
                    lockout_ticks: 60,
                }),
            },
        },
    ];
    session.receive(
        &feed(1, vec![snapshot(&server, 0, events, &[true, true])]),
        0.0,
        &layout(),
    );
    let view = session.view(0.1, 0.1).unwrap();
    // Server actor 0 is local 1; its active cast targeted server actor 1 (local 0).
    assert_eq!(view.fighters[1].active_cast.unwrap().target, Some(0));
    // So did the spell its cast buffer holds.
    assert_eq!(view.fighters[1].buffered_cast.unwrap().target, Some(0));
    assert_eq!(
        view.shown,
        vec![
            Shown::CastStarted {
                actor: 1,
                spell: SpellId::named("rift_bolt"),
                target: Some(0),
                duration_ticks: 45,
            },
            Shown::CastInterrupted {
                actor: 1,
                spell: SpellId::named("rift_bolt"),
                reason: InterruptReason::Interrupted,
                // The interrupter is renumbered like every other actor.
                by: Some(arena_sim::arena::Interrupter {
                    actor: 0,
                    spell: SpellId::named("quell"),
                    lockout_ticks: 60,
                }),
            },
        ]
    );
}

#[test]
fn adaptive_interp_delay_shrinks_on_clean_links_and_reports_monotonic_view_tick() {
    use arena_protocol::prediction::MIN_INTERP_DELAY_TICKS;

    let mut server = Arena::practice(layout(), 1).unwrap();
    let mut session = joined(0, 1);
    let mut prev_view_tick = 0u64;

    // Deliver 120 steady 30 Hz snapshots: adaptive delay should relax down to
    // MIN_INTERP_DELAY_TICKS (~41.7 ms) and emitted InputFrame.view_tick must
    // stay monotonic and match the rendered view.
    for tick in 1..=120u64 {
        server.step(&[]);
        let now = tick as f64 / 30.0;
        session.receive(
            &feed(1, vec![snapshot(&server, 0, vec![], &[true, true])]),
            now,
            &layout(),
        );
        let view = session.view(1.0 / 30.0, now).unwrap();
        let frame = session.input([0, 0], 0, false, None, now).unwrap();
        let Ok(ClientMessage::Input(input)) = ClientMessage::decode(&frame) else {
            panic!("expected Input frame");
        };
        assert!(input.view_tick >= prev_view_tick);
        assert!(input.view_tick >= view.tick);
        assert!(input.view_tick <= tick);
        prev_view_tick = input.view_tick;
    }
    assert!(
        (session.interp_delay_ticks() - MIN_INTERP_DELAY_TICKS).abs() < 1e-6,
        "expected clean link to relax to min delay, got {}",
        session.interp_delay_ticks()
    );
    assert!(
        session.stats.delay_ms < 55.0,
        "delay_ms={}",
        session.stats.delay_ms
    );

    // An abrupt stall that triggers a view underrun must expand the adaptive delay.
    let before = session.interp_delay_ticks();
    let _ = session.view(0.5, 120.0 / 30.0 + 0.5).unwrap();
    assert!(session.stats.underruns >= 1);
    assert!(session.interp_delay_ticks() > before);
}

#[test]
fn waiting_frames_do_not_bump_interp_delay_and_rematch_resets_stale_view_tick() {
    use arena_protocol::prediction::DEFAULT_INTERP_DELAY_TICKS;

    // 1. Multiple rendered frames during Phase::Waiting (tick 0) must not bump
    // adaptive interpolation delay above its initial default.
    let waiting_server = Arena::practice(layout(), 1).unwrap();
    let mut session = joined(0, 1);
    session.receive(
        &feed(
            1,
            vec![snapshot(&waiting_server, 0, vec![], &[true, false])],
        ),
        0.0,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Waiting);
    for frame_idx in 1..=10 {
        let now = f64::from(frame_idx) / 60.0;
        let _ = session.view(1.0 / 60.0, now);
    }
    assert_eq!(session.interp_delay_ticks(), DEFAULT_INTERP_DELAY_TICKS);

    // 2. Match 1 advances to tick 50; then a new match (generation 2, same seat 0
    // and same team_size 1) greets with Welcome { tick: 0 }. Even if view() runs
    // between Welcome and the first Snapshot, match 2 inputs must never leak
    // match 1's stale view_tick.
    let mut match1 = Arena::practice(layout(), 1).unwrap();
    for tick in 1..=50u64 {
        match1.step(&[]);
        let now = tick as f64 / 30.0;
        session.receive(
            &feed(1, vec![snapshot(&match1, 0, vec![], &[true, true])]),
            now,
            &layout(),
        );
        let _ = session.view(1.0 / 30.0, now);
    }
    assert!(session.last_view_tick >= 40);

    // Rematch on the exact same seat & team_size.
    session.receive(&feed(2, vec![welcome(0, 1)]), 5.0, &layout());
    assert!(session.view(1.0 / 60.0, 5.016).is_none());
    let mut match2 = Arena::practice(layout(), 1).unwrap();
    session.receive(
        &feed(2, vec![snapshot(&match2, 0, vec![], &[true, false])]),
        5.05,
        &layout(),
    );
    let _ = session.view(1.0 / 60.0, 5.066);
    match2.step(&[]);
    session.receive(
        &feed(2, vec![snapshot(&match2, 0, vec![], &[true, true])]),
        5.10,
        &layout(),
    );
    let _ = session.view(1.0 / 60.0, 5.116);
    let frame = session.input([0, 0], 0, false, None, 5.116).unwrap();
    let Ok(ClientMessage::Input(input)) = ClientMessage::decode(&frame) else {
        panic!("expected Input frame");
    };
    assert!(
        input.view_tick <= match2.tick(),
        "stale view_tick {} leaked past match2 tick {}",
        input.view_tick,
        match2.tick()
    );
}

#[test]
fn finished_scoreboard_is_renumbered_into_local_order_and_cleared_on_rematch() {
    use arena_protocol::FighterScore;

    // 3v3 match observed from seat 3 (team 1):
    // seat_order(3, 6) == [3, 0, 1, 2, 5, 4]
    // local 0 = seat 3 (Player), local 2 = seat 1 (Team1), local 4 = seat 5 (Team2),
    // local 1 = seat 0 (Opponent1), local 3 = seat 2 (Opponent2), local 5 = seat 4 (Opponent3).
    let mut server = Arena::practice(layout(), 3).unwrap();
    let mut session = joined(3, 3);

    // Running tick has no scoreboard.
    server.step(&[]);
    session.receive(
        &feed(1, vec![snapshot(&server, 0, vec![], &[true; 6])]),
        0.0,
        &layout(),
    );
    let running_view = session.view(0.0, 0.0).unwrap();
    assert_eq!(running_view.scoreboard, None);

    // Build a finished snapshot with distinct per-seat server scores.
    let server_scores: Vec<FighterScore> = (0..6u32)
        .map(|seat| FighterScore {
            damage_done: (seat + 1) * 100,
            damage_taken: (seat + 1) * 50,
            healing_done: (seat + 1) * 10,
            healing_received: (seat + 1) * 5,
            killing_blows: (seat % 2) as u16,
        })
        .collect();
    let mut finished = Snapshot::capture(&server, 0, vec![], &[true; 6]);
    finished.tick = 2;
    finished.result = Some(WireResult::Won { team: 1 });
    finished.scoreboard = Some(server_scores.clone());
    session.receive(
        &feed(1, vec![ServerMessage::Snapshot(finished).encode()]),
        0.2,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Finished);

    // Advance view clock past the interpolation delay so the finished snapshot is shown.
    let final_view = session.view(1.0, 1.2).unwrap();
    assert_eq!(final_view.result, Some(RoundResult::Won { team: 0 }));
    let local_scores = final_view
        .scoreboard
        .expect("finished view carries local-ordered scoreboard");
    let order = seat_order(3, 6);
    assert_eq!(local_scores.len(), 6);
    for (local_idx, &server_actor) in order.iter().enumerate() {
        assert_eq!(
            local_scores[local_idx], server_scores[server_actor],
            "local {local_idx} maps to server actor {server_actor}"
        );
    }

    // Starting a new match on the same seat clears the previous scoreboard cleanly,
    // even if the new match's Welcome tick is >= the previous finished tick.
    let rematch_welcome = ServerMessage::Welcome(Welcome {
        protocol: PROTOCOL_VERSION,
        actor: 3,
        team_size: 3,
        tick: 10,
        tick_rate: 30,
        round_ticks: arena_sim::arena::MAX_ROUND_TICKS,
        preparation_ticks: 0,
        rules: arena_protocol::RULES_VERSION,
        data: arena_protocol::data_version(),
        map: colosseum_hash(),
        spectator: false,
        hub: false,
    })
    .encode();
    session.receive(&feed(2, vec![rematch_welcome]), 2.0, &layout());
    assert!(session.view(0.016, 2.016).is_none());
    let mut fresh = Arena::practice(layout(), 3).unwrap();
    for _ in 0..10 {
        fresh.step(&[]);
    }
    session.receive(
        &feed(2, vec![snapshot(&fresh, 0, vec![], &[true; 6])]),
        2.05,
        &layout(),
    );
    let fresh_view = session.view(0.016, 2.066).unwrap();
    assert_eq!(fresh_view.result, None);
    assert_eq!(fresh_view.scoreboard, None);
}

#[test]
fn relayed_appearances_renumber_into_local_order_and_serialize_to_json() {
    use arena_protocol::WireAppearance;

    let look = |ancestry: &str, body: &str| WireAppearance {
        ancestry: ancestry.into(),
        body: body.into(),
        skin_tone: "natural".into(),
        hair_color: "auburn".into(),
        facial_hair_color: "auburn".into(),
        brow_color: "black".into(),
        eyes: "brown".into(),
        build: 25,
        muscle: 40,
        groups: vec![("hair".into(), "Hair_Buns".into())],
        variants: vec![("Ranger".into(), "green".into())],
    };
    // Join as seat 1 in 2v2: seat_order(1, 4) == [1, 0, 3, 2].
    let mut session = joined(1, 2);
    assert_eq!(session.appearances_version(), 0);
    assert_eq!(session.appearances_json(), "null");

    let server_looks = vec![
        Some(look("human", "female")), // server 0 -> local 1 (Opponent1)
        Some(look("elf", "male")),     // server 1 -> local 0 (Player)
        None,                          // server 2 -> local 3 (Opponent2)
        Some(look("orc", "female")),   // server 3 -> local 2 (Team1)
    ];
    session.receive(
        &feed(1, vec![ServerMessage::Appearances(server_looks).encode()]),
        0.1,
        &layout(),
    );
    assert_eq!(session.appearances_version(), 1);
    assert_eq!(
        session.appearances(),
        &[
            Some(look("elf", "male")),
            Some(look("human", "female")),
            Some(look("orc", "female")),
            None,
        ]
    );
    let parsed: serde_json::Value = serde_json::from_str(&session.appearances_json()).unwrap();
    assert_eq!(parsed.as_array().unwrap().len(), 4);
    assert_eq!(parsed[0]["ancestry"], "elf");
    assert_eq!(parsed[0]["body"], "male");
    assert_eq!(parsed[0]["build"], 0.25);
    assert_eq!(parsed[0]["browColor"], "black");
    assert_eq!(parsed[0]["muscle"], 40);
    assert_eq!(parsed[1]["ancestry"], "human");
    assert_eq!(parsed[2]["ancestry"], "orc");
    assert!(parsed[3].is_null());

    // Starting a new socket generation clears previous relayed appearances cleanly.
    session.receive(&feed(2, vec![welcome(1, 2)]), 1.0, &layout());
    assert_eq!(session.appearances_version(), 2);
    assert!(session.appearances().is_empty());
    assert_eq!(session.appearances_json(), "null");
}

#[test]
fn spectator_session_keeps_server_order_never_sends_inputs_and_reports_spectator_status() {
    let mut session = Session::default();
    let welcome = ServerMessage::Welcome(Welcome {
        protocol: PROTOCOL_VERSION,
        actor: 0,
        team_size: 2,
        tick: 0,
        tick_rate: 30,
        round_ticks: arena_sim::arena::MAX_ROUND_TICKS,
        preparation_ticks: 0,
        rules: arena_protocol::RULES_VERSION,
        data: arena_protocol::data_version(),
        map: colosseum_hash(),
        spectator: true,
        hub: false,
    })
    .encode();
    let arena = Arena::practice(layout(), 2).unwrap();
    session.receive(
        &feed(1, vec![welcome, snapshot(&arena, 0, vec![], &[true; 4])]),
        0.5,
        &layout(),
    );
    assert!(session.is_spectator());
    // Fighter 0 is drawn as actor 0: the viewer's own weapons are not its.
    let own = |session: Option<&Session>, chosen| crate::held_weapon::own_choice(session, chosen).0;
    assert!(!own(Some(&session), true));
    assert!(own(None, true) && own(Some(&Session::default()), true));
    assert!(!own(None, false));
    assert!(!session.joined());
    assert!(session.input([1000, 0], 0, true, Some(1), 0.5).is_none());
    assert!(session.ping(0.5).is_some(), "spectators still measure RTT");
    assert!(session.take_initial_heading().is_none());
    let view = session.view(0.016, 0.55).unwrap();
    assert_eq!(view.fighters.len(), 4);
    assert_eq!(view.fighters, arena.fighters());
    let status: serde_json::Value = serde_json::from_str(&session.status_json()).unwrap();
    assert_eq!(status["spectator"], true);
    assert_eq!(status["seat"], serde_json::Value::Null);
}

#[test]
fn relayed_handles_renumber_into_local_order() {
    use arena_protocol::Handle;
    let name = |name: &str, number: u16| Handle::new(name, number);
    // Join as seat 1 in 2v2: seat_order(1, 4) == [1, 0, 3, 2].
    let mut session = joined(1, 2);
    assert!(session.handles().is_empty());
    let server = vec![name("Ash", 1), name("Rook", 2), None, name("Bishop", 3)];
    session.receive(
        &feed(1, vec![ServerMessage::Handles(server).encode()]),
        0.1,
        &layout(),
    );
    assert_eq!(
        session.handles(),
        &[name("Rook", 2), name("Ash", 1), name("Bishop", 3), None]
    );
    assert_eq!(
        super::handles_json(session.handles()),
        r#"["Rook#0002","Ash#0001","Bishop#0003",null]"#
    );
    // A relay of the wrong size is ignored.
    session.receive(
        &feed(1, vec![ServerMessage::Handles(vec![None, None]).encode()]),
        0.2,
        &layout(),
    );
    assert_eq!(session.handles().len(), 4);
}

#[test]
fn a_new_connection_forgets_the_last_matchs_handles() {
    use arena_protocol::Handle;
    let mut session = joined(0, 1);
    session.receive(
        &feed(
            1,
            vec![ServerMessage::Handles(vec![Handle::new("Rook", 1), None]).encode()],
        ),
        0.1,
        &layout(),
    );
    assert_eq!(session.handles().len(), 2);
    // A new socket generation (a new match or rejoin) starts without them,
    // even when no Appearances relay was ever received.
    session.receive(&feed(2, vec![welcome(0, 1)]), 0.2, &layout());
    assert!(session.handles().is_empty());
}

#[test]
fn relayed_tags_renumber_into_local_order() {
    use arena_protocol::Tags;
    let admin = Tags { admin: true };
    // Join as seat 1 in 2v2: seat_order(1, 4) == [1, 0, 3, 2].
    let mut session = joined(1, 2);
    session.receive(
        &feed(
            1,
            vec![
                ServerMessage::Tags(vec![admin, Tags::default(), Tags::default(), admin]).encode(),
            ],
        ),
        0.1,
        &layout(),
    );
    assert_eq!(
        session.tags(),
        &[Tags::default(), admin, admin, Tags::default()]
    );
    assert_eq!(
        super::tags_json(session.tags()),
        r#"[{"admin":false},{"admin":true},{"admin":true},{"admin":false}]"#
    );
    assert_eq!(super::tags_json(&[]), "null");
}

// Hub worlds (ADR 0057).

fn hub_welcome(slot: u8) -> Vec<u8> {
    ServerMessage::Welcome(Welcome {
        protocol: PROTOCOL_VERSION,
        actor: slot,
        team_size: 0,
        tick: 0,
        tick_rate: 30,
        round_ticks: arena_sim::arena::MAX_ROUND_TICKS,
        preparation_ticks: 0,
        rules: arena_protocol::RULES_VERSION,
        data: arena_protocol::data_version(),
        map: colosseum_hash(),
        spectator: false,
        hub: true,
    })
    .encode()
}

fn member(arena: &Arena, slot: usize, name: &str) -> Vec<u8> {
    ServerMessage::Member(Box::new(arena_protocol::Member {
        id: arena.slots()[slot].id,
        handle: Handle::new(name, 1),
        tags: Tags::default(),
        appearance: None,
        cosmetics: styled(name),
    }))
    .encode()
}

/// The cosmetics the tests give a named player (ADR 0151): its name as the
/// display name with a title and a glow, or none for a nameless one.
fn styled(name: &str) -> arena_protocol::Cosmetics {
    arena_protocol::Cosmetics {
        name: arena_protocol::DisplayName::new(&format!("{name}Shown")),
        title: Some("title-the-steady".into()),
        glows: vec![arena_protocol::WornGlow {
            class: arena_protocol::WireClass(arena_sim::classes::Class::Nightblade),
            off: true,
            glow: "glow-any".into(),
        }],
    }
}

#[test]
fn relayed_cosmetics_renumber_into_local_order_and_reach_the_page_as_ids() {
    use arena_protocol::Cosmetics;
    // Join as seat 1 in 2v2: seat_order(1, 4) == [1, 0, 3, 2].
    let mut session = joined(1, 2);
    assert!(session.cosmetics().is_empty());
    let server = vec![
        styled("Ash"),
        Cosmetics::default(),
        styled("Bo"),
        Cosmetics::default(),
    ];
    session.receive(
        &feed(1, vec![ServerMessage::Cosmetics(server).encode()]),
        0.1,
        &layout(),
    );
    assert_eq!(
        session.cosmetics(),
        &[
            Cosmetics::default(),
            styled("Ash"),
            Cosmetics::default(),
            styled("Bo"),
        ]
    );
    assert_eq!(
        super::cosmetics_json(session.cosmetics()),
        r#"[null,{"glows":{"nightblade.off":"glow-any"},"name":"AshShown","title":"title-the-steady"},null,{"glows":{"nightblade.off":"glow-any"},"name":"BoShown","title":"title-the-steady"}]"#
    );
    assert_eq!(
        super::cosmetics_json(&vec![Cosmetics::default(); 2]),
        "null"
    );
    // A relay of the wrong size is ignored; a new connection forgets them.
    session.receive(
        &feed(
            1,
            vec![ServerMessage::Cosmetics(vec![Cosmetics::default(); 2]).encode()],
        ),
        0.2,
        &layout(),
    );
    assert_eq!(session.cosmetics().len(), 4);
    session.receive(&feed(2, vec![welcome(1, 2)]), 0.3, &layout());
    assert!(session.cosmetics().is_empty());
}

fn world_snapshot(arena: &Arena, ack: u32) -> Vec<u8> {
    snapshot(arena, ack, Vec::new(), &[true; 16])
}

#[test]
fn a_hub_world_puts_this_player_first_and_relays_who_holds_each_slot() {
    let mut world = Arena::hub();
    let first = world.join().unwrap();
    let me = world.join().unwrap();
    world.advance(&[]);
    let mut session = Session::default();
    session.receive(
        &feed(
            1,
            vec![
                hub_welcome(me as u8),
                member(&world, first, "Ann"),
                member(&world, me, "Bo"),
                world_snapshot(&world, 0),
            ],
        ),
        0.0,
        &layout(),
    );
    assert!(session.is_hub());
    assert_eq!(session.phase, Phase::Playing);
    assert_eq!(session.stats.hash_mismatches, 0);
    let view = session.view(0.0, 0.0).unwrap();
    let (slots, _) = view.world.as_ref().unwrap();
    // Local 0 is this player; the rest follow in slot order.
    assert_eq!(slots[0].id, world.slots()[me].id);
    assert_eq!(world_order(me, world.fighters().len())[0], me);
    assert_eq!(view.fighters[0], world.fighters()[me]);
    // Handles follow the local order; training enemies have none.
    let handles = session.handles();
    assert_eq!(handles[0], Handle::new("Bo", 1));
    let ann = world_order(me, world.fighters().len())
        .iter()
        .position(|&slot| slot == first)
        .unwrap();
    assert_eq!(handles[ann], Handle::new("Ann", 1));
    assert_eq!(handles[1], None, "a training enemy");
    // So do display names, titles and glows (ADR 0151); a training enemy
    // has none.
    let cosmetics = session.cosmetics();
    assert_eq!(cosmetics[0], styled("Bo"));
    assert_eq!(cosmetics[ann], styled("Ann"));
    assert_eq!(cosmetics[1], arena_protocol::Cosmetics::default());
    // Someone leaving: their entry goes.
    session.receive(
        &feed(
            1,
            vec![
                ServerMessage::MemberLeft {
                    id: world.slots()[first].id,
                }
                .encode(),
            ],
        ),
        0.0,
        &layout(),
    );
    assert_eq!(session.handles()[ann], None);
    assert_eq!(
        session.cosmetics()[ann],
        arena_protocol::Cosmetics::default()
    );
}

#[test]
fn a_hub_world_predicts_movement_and_casts_at_local_targets() {
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    world.advance(&[]);
    let mut session = Session::default();
    session.receive(
        &feed(1, vec![hub_welcome(me as u8), world_snapshot(&world, 0)]),
        0.0,
        &layout(),
    );
    // Walking is predicted at once.
    let before = session.predicted().unwrap().position;
    session.input([1_000, 0], 0, false, None, 0.1).unwrap();
    assert_ne!(session.predicted().unwrap().position, before);
    // A cast at local 1 (the first training enemy, slot 0) names slot 0.
    let frame = session.input([0, 0], 0, false, Some(1), 0.2).unwrap();
    let Ok(ClientMessage::Input(input)) = ClientMessage::decode(&frame) else {
        panic!("an input");
    };
    assert_eq!(input.action, InputFrame::pulse(0));
}

#[test]
fn a_reused_slot_is_drawn_where_its_new_holder_stands() {
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    let other = world.join().unwrap();
    world.advance(&[]);
    let mut session = Session::default();
    session.receive(
        &feed(1, vec![hub_welcome(me as u8), world_snapshot(&world, 0)]),
        0.0,
        &layout(),
    );
    // The other player walks away, leaves, and a newcomer takes the slot.
    let mut fighters = world.fighters().to_vec();
    fighters[other].position.x += 20_000;
    let moved = Arena::restore_hub(
        world.tick(),
        world.slots().to_vec(),
        fighters,
        world.next_id(),
    )
    .unwrap();
    session.receive(&feed(1, vec![world_snapshot(&moved, 0)]), 0.0, &layout());
    let mut world = moved;
    world.leave(other).unwrap();
    assert_eq!(world.join(), Some(other));
    world.advance(&[]);
    world.advance(&[]);
    session.receive(&feed(1, vec![world_snapshot(&world, 0)]), 1.0, &layout());
    let local = world_order(me, world.fighters().len())
        .iter()
        .position(|&slot| slot == other)
        .unwrap();
    // Halfway between the two snapshots, the newcomer is not drawn gliding
    // from where the leaver stood.
    for _ in 0..5 {
        if let Some(view) = session.view(0.02, 1.0) {
            let at = view.positions[local];
            let home = place(&world.fighters()[other]);
            if view.world.as_ref().unwrap().0[local].id == world.slots()[other].id {
                assert!(at.distance(home) < 0.01, "{at:?} vs {home:?}");
            }
        }
    }
}

/// The user's report of 2026-12-16: healing dummies showed "Disconnected"
/// and the latency "…". A hub player sits past the eight practice posts;
/// its round trip is measured and reported with its seat, and only a
/// player is ever unattached.
#[test]
fn a_hub_player_measures_its_round_trip_and_posts_are_never_disconnected() {
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    world.advance(&[]);
    assert!(me >= arena_sim::hub::POSTS, "a player sits past the posts");
    // The server marks only attached players connected.
    let mut connected = vec![false; world.fighters().len()];
    connected[me] = true;
    let mut session = Session::default();
    session.receive(
        &feed(
            1,
            vec![
                hub_welcome(me as u8),
                snapshot(&world, 0, Vec::new(), &connected),
            ],
        ),
        0.0,
        &layout(),
    );
    let frame = session.ping(0.0).expect("a hub player pings");
    let Ok(ClientMessage::Ping { nonce }) = ClientMessage::decode(&frame) else {
        panic!("a ping");
    };
    session.receive(
        &feed(1, vec![ServerMessage::Pong { nonce }.encode()]),
        0.02,
        &layout(),
    );
    let status: serde_json::Value = serde_json::from_str(&session.status_json()).unwrap();
    assert_eq!(status["seat"].as_u64(), Some(me as u64));
    assert!(
        (status["rttMs"].as_f64().unwrap() - 20.0).abs() < 0.5,
        "{status}"
    );
    let newest = session.snapshots.back().unwrap();
    let (slots, _) = newest.world.as_ref().unwrap();
    let mut posts = 0;
    for (local, slot) in slots.iter().enumerate() {
        if slot.occupant == Occupant::Player {
            continue;
        }
        posts += usize::from(slot.occupant != Occupant::Vacant);
        assert!(newest.connected[local], "{local}: {:?}", slot.occupant);
    }
    assert_eq!(posts, arena_sim::hub::POSTS);
    // A player whose socket is gone still shows as such.
    let other = world.join().unwrap();
    world.advance(&[]);
    let mut connected = vec![false; world.fighters().len()];
    connected[me] = true;
    session.receive(
        &feed(1, vec![snapshot(&world, 0, Vec::new(), &connected)]),
        0.05,
        &layout(),
    );
    let newest = session.snapshots.back().unwrap();
    let (slots, _) = newest.world.as_ref().unwrap();
    let local = slots
        .iter()
        .position(|slot| slot.id == world.slots()[other].id)
        .unwrap();
    assert!(!newest.connected[local]);
}

/// A Nightblade's hub world for the free cast tests (ADR 0114): the
/// player near the first healing dummy, welcomed and sent the world.
fn nightblade_hub() -> (Arena, usize, usize, Session) {
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    world
        .change_class(me, arena_sim::classes::Class::Nightblade)
        .unwrap();
    let (post, _) = arena_sim::hub::HEALING_POSTS[0];
    let mut fighters = world.fighters().to_vec();
    fighters[me].position = arena_sim::arena::Position {
        x: post.x,
        z: post.z + 3_000,
    };
    let world = Arena::restore_hub(
        world.tick(),
        world.slots().to_vec(),
        fighters,
        world.next_id(),
    )
    .unwrap();
    let mut session = Session::default();
    session.receive(
        &feed(1, vec![hub_welcome(me as u8), world_snapshot(&world, 0)]),
        0.0,
        &layout(),
    );
    (world, me, arena_sim::hub::TRAINING_POSTS.len(), session)
}

/// One server tick, `spell` cast at `target` (if any), sent to `session`.
fn hub_tick(world: &mut Arena, session: &mut Session, me: usize, cast: Option<(SpellId, usize)>) {
    let mut inputs = vec![ActorInput::default(); world.fighters().len()];
    inputs[me].action = cast.map(|(spell, target)| arena_sim::arena::CastAction::Cast {
        spell,
        target: Some(target),
    });
    let events = world.advance(&inputs);
    let wire = events
        .iter()
        .filter_map(|event| WireEvent::for_recipient(event, me))
        .map(|event| TickEvent {
            tick: world.tick(),
            event,
        })
        .collect();
    let at = world.tick() as f64 / 30.0;
    session.receive(
        &feed(
            1,
            vec![snapshot(
                world,
                0,
                wire,
                &vec![true; world.fighters().len()],
            )],
        ),
        at,
        &layout(),
    );
}

/// The tank dummy's blows carry no weapon, and a snapshot with one was
/// refused whole: every later delta built on it, so a hub world stood
/// still for up to a keyframe on each beat (the user's report of
/// 2026-12-21: the cast bar froze beside it). Every tick arrives, and the
/// cast runs down through the blows.
#[test]
fn casting_beside_the_tank_dummy_loses_no_snapshot() {
    use arena_sim::classes::Class;
    let bolt = SpellId::named("rift_bolt");
    let tank = arena_sim::hub::POSTS - 1;
    let (post, _) = arena_sim::hub::TANK_POSTS[0];
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    if world.fighters()[me].class != Class::Test {
        world.change_class(me, Class::Test).unwrap();
    }
    let mut fighters = world.fighters().to_vec();
    fighters[me].position = arena_sim::arena::Position {
        x: post.x,
        z: post.z + 2_000,
    };
    let mut world = Arena::restore_hub(
        world.tick(),
        world.slots().to_vec(),
        fighters,
        world.next_id(),
    )
    .unwrap();
    let mut session = Session::default();
    session.receive(
        &feed(1, vec![hub_welcome(me as u8), world_snapshot(&world, 0)]),
        0.0,
        &layout(),
    );
    let hub = &arena_sim::data::CombatData::embedded().rules().hub;
    let full = world.fighters()[me].health;
    let before = session.stats.snapshots;
    let ticks = u64::from(hub.tank_dummy_swing_ticks()) * 3;
    let mut casting = 0;
    for _ in 0..ticks {
        let idle = world.fighters()[me].active_cast.is_none();
        hub_tick(&mut world, &mut session, me, idle.then_some((bolt, tank)));
        let shown = session.snapshots.back().unwrap();
        assert_eq!(shown.tick, world.tick(), "the newest tick arrived");
        assert_eq!(
            shown.fighters[0]
                .active_cast
                .map(|cast| cast.remaining_ticks),
            world.fighters()[me]
                .active_cast
                .map(|cast| cast.remaining_ticks)
        );
        casting += u64::from(shown.fighters[0].active_cast.is_some());
    }
    // Two casts, until its mana is gone: past the second blow.
    assert!(
        casting > u64::from(hub.tank_dummy_swing_ticks()),
        "it cast through a blow: {casting}"
    );
    assert!(world.fighters()[me].health < full, "and was struck");
    assert_eq!(session.stats.snapshots, before + ticks);
    assert_eq!(session.stats.hash_mismatches, 0);
}

/// Whether the client, with its record of spent free casts on its rebuilt
/// fighter, takes `spell` at the dummy as free now.
fn free_for_client(
    world: &Arena,
    session: &Session,
    me: usize,
    spell: SpellId,
    dummy: usize,
) -> bool {
    let order = world_order(me, world.fighters().len());
    let local = |server: usize| order.iter().position(|&a| a == server).unwrap();
    let slots: Vec<_> = order.iter().map(|&slot| world.slots()[slot]).collect();
    let mut fighters: Vec<Combatant> = order
        .iter()
        .map(|&slot| {
            let mut fighter = world.fighters()[slot].clone();
            fighter.ledger = Default::default();
            fighter.auras.remap_casters(&local);
            fighter
        })
        .collect();
    fighters[0].ledger.entries = session.spent_free_casts(world.tick());
    Arena::restore_hub(world.tick(), slots, fighters, world.next_id())
        .unwrap()
        .is_free_cast(0, spell, Some(local(dummy)))
}

/// ADR 0114 amended 2026-12-16: a free Shadeslip while Shadeslip is ready
/// leaves its cooldown at 0, and the client still records it spent; a
/// fresh pact makes it free again; a new Welcome or connection forgets the
/// record.
#[test]
fn a_ready_free_cast_is_recorded_spent_until_a_fresh_pact_or_a_new_connection() {
    let slip = SpellId::named("shadeslip");
    let pact = SpellId::named("shade_pact");
    let (mut world, me, dummy, mut session) = nightblade_hub();
    hub_tick(&mut world, &mut session, me, Some((pact, dummy)));
    assert!(free_for_client(&world, &session, me, slip, dummy));
    hub_tick(&mut world, &mut session, me, Some((slip, dummy)));
    assert_eq!(
        world.fighters()[me].cooldown_remaining(slip),
        0,
        "free: not started"
    );
    assert_eq!(session.spent_free_casts(world.tick()).len(), 1);
    assert!(!world.is_free_cast(me, slip, Some(dummy)));
    assert!(!free_for_client(&world, &session, me, slip, dummy), "spent");
    // A fresh pact (its cooldown cleared for the test) is free again.
    for _ in 0..45 {
        hub_tick(&mut world, &mut session, me, None);
    }
    let mut fighters = world.fighters().to_vec();
    fighters[me].cooldowns[pact.index()] = 0;
    world = Arena::restore_hub(
        world.tick(),
        world.slots().to_vec(),
        fighters,
        world.next_id(),
    )
    .unwrap();
    hub_tick(&mut world, &mut session, me, Some((pact, dummy)));
    assert!(world.is_free_cast(me, slip, Some(dummy)));
    assert!(
        free_for_client(&world, &session, me, slip, dummy),
        "a fresh pact"
    );
    // Spent again, then a Welcome forgets the record, as does a new socket.
    hub_tick(&mut world, &mut session, me, Some((slip, dummy)));
    assert!(!session.spent_free_casts(world.tick()).is_empty());
    session.receive(&feed(1, vec![hub_welcome(me as u8)]), 10.0, &layout());
    assert!(session.spent_free_casts(world.tick()).is_empty());
    let (mut world, me, dummy, mut session) = nightblade_hub();
    hub_tick(&mut world, &mut session, me, Some((pact, dummy)));
    hub_tick(&mut world, &mut session, me, Some((slip, dummy)));
    assert!(!session.spent_free_casts(world.tick()).is_empty());
    session.receive(&feed(2, vec![]), 10.0, &layout());
    assert!(session.spent_free_casts(world.tick()).is_empty());
}

/// Without the snapshot of the tick before, the evidence is not certain:
/// nothing is recorded (the fresh-eyes review of 2026-12-16).
#[test]
fn a_free_cast_seen_across_a_gap_is_not_recorded() {
    let slip = SpellId::named("shadeslip");
    let pact = SpellId::named("shade_pact");
    let (mut world, me, dummy, mut session) = nightblade_hub();
    hub_tick(&mut world, &mut session, me, Some((pact, dummy)));
    // A tick the client never hears of.
    world.advance(&[]);
    hub_tick(&mut world, &mut session, me, Some((slip, dummy)));
    assert_eq!(world.fighters()[me].cooldown_remaining(slip), 0);
    assert!(session.spent_free_casts(world.tick()).is_empty());
}

#[test]
fn world_deltas_apply_to_the_last_snapshot_and_wait_for_a_full_one_otherwise() {
    use arena_protocol::delta::SnapshotDelta;
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    world.advance(&[]);
    let first = Snapshot::capture(&world, 0, Vec::new(), &[true; 16]);
    let mut session = Session::default();
    session.receive(
        &feed(
            1,
            vec![
                hub_welcome(me as u8),
                ServerMessage::Snapshot(first.clone()).encode(),
            ],
        ),
        0.0,
        &layout(),
    );
    let mut inputs = vec![ActorInput::default(); world.fighters().len()];
    inputs[me].movement = Some(Axes { x: 1_000, z: 0 });
    world.advance(&inputs);
    let second = Snapshot::capture(&world, 1, Vec::new(), &[true; 16]);
    let (delta, _) = SnapshotDelta::from_pair(&first, &second).unwrap();
    let frame = |base: u64, body: Vec<u8>| {
        ServerMessage::WorldDelta(Box::new(arena_protocol::WorldDelta { base, body })).encode()
    };
    session.receive(
        &feed(1, vec![frame(first.tick, delta.encode())]),
        0.1,
        &layout(),
    );
    assert_eq!(session.stats.skipped_deltas, 0);
    assert_eq!(session.stats.hash_mismatches, 0);
    assert_eq!(session.snapshots.back().unwrap().tick, second.tick);
    // A delta whose base this client never had waits for a full one.
    session.receive(
        &feed(1, vec![frame(first.tick, delta.encode())]),
        0.2,
        &layout(),
    );
    assert_eq!(session.stats.skipped_deltas, 1);
}

#[test]
fn a_countdown_is_reported_while_waiting_and_cleared_at_the_start() {
    let countdown_ms = |session: &Session| {
        serde_json::from_str::<serde_json::Value>(&session.status_json()).unwrap()["countdownMs"]
            .as_u64()
    };
    let mut session = joined(0, 1);
    let mut server = Arena::practice(layout(), 1).unwrap();
    let waiting = snapshot(&server, 0, vec![], &[true, true]);
    assert_eq!(countdown_ms(&session), None);
    // Five seconds announced at t = 1 s; a snapshot at t = 2 s leaves four.
    session.receive(
        &feed(1, vec![ServerMessage::Countdown { ticks: 150 }.encode()]),
        1.0,
        &layout(),
    );
    session.receive(&feed(1, vec![waiting]), 2.0, &layout());
    assert_eq!(countdown_ms(&session), Some(4000));
    // The first tick: playing, and no countdown.
    server.advance(&[ActorInput::default(), ActorInput::default()]);
    session.receive(
        &feed(1, vec![snapshot(&server, 0, vec![], &[true, true])]),
        6.0,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Playing);
    assert_eq!(countdown_ms(&session), None);
    // A new match's Welcome forgets an old countdown.
    let mut again = joined(0, 1);
    again.receive(
        &feed(1, vec![ServerMessage::Countdown { ticks: 30 }.encode()]),
        0.0,
        &layout(),
    );
    again.receive(&feed(1, vec![welcome(0, 1)]), 0.5, &layout());
    assert_eq!(countdown_ms(&again), None);
}

/// ADR 0106: a correction while the predicted fighter is under a timed
/// move eases however large; otherwise a large one snaps. A remote
/// fighter snaps where a teleport or swap put it (its `Displaced` event of
/// kind `Teleport`), and a charge's goal names the unit in local order.
#[test]
fn timed_moves_ease_and_teleports_snap() {
    use arena_protocol::{WireDisplacement, WireSpell};
    use arena_sim::forced::{ForcedMotion, MotionGoal};
    let mut fighter = Arena::practice(layout(), 1).unwrap().fighters()[0].clone();
    let big = Vec3::new(CORRECTION_SNAP + 1.0, 0.0, 0.0);
    let small = Vec3::new(CORRECTION_SNAP / 2.0, 0.0, 0.0);
    assert_eq!(settle(big, Some(&fighter), false), Vec3::ZERO);
    assert_eq!(settle(small, Some(&fighter), false), small);
    assert_eq!(settle(big, None, false), Vec3::ZERO);
    // Standing (ADR 0141), the height is drawn exactly: only the ground
    // correction fades.
    let lifted = Vec3::new(0.2, 0.3, -0.1);
    assert_eq!(
        settle(lifted, Some(&fighter), true),
        Vec3::new(0.2, 0.0, -0.1)
    );
    assert_eq!(settle(lifted, Some(&fighter), false), lifted);
    fighter.motion = Some(ForcedMotion {
        kind: arena_sim::arena::Displacement::Dash,
        spell: SpellId::named("test_ashen"),
        goal: MotionGoal::Point(arena_sim::arena::Position { x: 0, z: 0 }),
        step_mm: 900,
        remaining_ticks: 10,
        untargetable: true,
    });
    assert_eq!(settle(big, Some(&fighter), false), big);

    let displaced = |target: u8, kind: WireDisplacement| TickEvent {
        tick: 1,
        event: WireEvent::Displaced {
            actor: 0,
            target,
            spell: WireSpell::named("test_misplace"),
            kind,
            from: [0, 0],
            to: [0, 0],
        },
    };
    let events = [
        displaced(1, WireDisplacement::Teleport),
        displaced(2, WireDisplacement::Pull),
        displaced(3, WireDisplacement::Teleport),
    ];
    // Server actors 1 and 3 teleported; locally the order is reversed.
    assert_eq!(teleported(&events, Some), 0b1010);
    assert_eq!(teleported(&events, |server| Some(3 - server)), 0b0101);
    assert_eq!(teleported(&events, |_| None), 0);
    // A charge at server actor 3 follows local unit 0.
    let mut charger = fighter.clone();
    charger.motion = Some(ForcedMotion {
        kind: arena_sim::arena::Displacement::Charge,
        spell: SpellId::named("test_rush"),
        goal: MotionGoal::Unit {
            actor: 3,
            stop_mm: 1_500,
        },
        step_mm: 1_000,
        remaining_ticks: 90,
        untargetable: false,
    });
    remap_motion(&mut charger, |server| Some(3 - server));
    assert_eq!(
        charger.motion.unwrap().goal,
        MotionGoal::Unit {
            actor: 0,
            stop_mm: 1_500
        }
    );
}

#[test]
fn a_seat_sees_its_own_kit_cooldowns_and_checks_the_shared_hash() {
    // ADR 0109: only the recipient's fighter carries its kit's cooldowns;
    // the hash covers what everyone is sent, so the check still holds.
    let quell = arena_sim::spells::SpellId::named("quell").index();
    let practice = Arena::practice(layout(), 1).unwrap();
    let mut fighters = practice.fighters().to_vec();
    fighters[0].cooldowns[quell] = 120;
    fighters[1].cooldowns[quell] = 240;
    let server = Arena::restore(layout(), 3, fighters, None).unwrap();
    assert_ne!(
        arena_protocol::shared_state_hash(&server),
        server.state_hash()
    );
    let mut session = joined(1, 1);
    let sent = Snapshot::capture(&server, 0, vec![], &[true, true]).view(Some(1));
    session.receive(
        &feed(1, vec![ServerMessage::Snapshot(sent).encode()]),
        0.0,
        &layout(),
    );
    assert_eq!(session.phase, Phase::Playing);
    assert_eq!(session.stats.hash_mismatches, 0);
    let view = session.view(0.0, 0.0).unwrap();
    // Local 0 is server actor 1: its own Quell; the enemy's is not sent.
    assert_eq!(view.fighters[0].cooldowns[quell], 240);
    assert_eq!(view.fighters[1].cooldowns[quell], 0);
}

/// A match snapshot with summons (ADR 0110) is taken in: the players in the
/// local order, then each summon in a place of its team's local parity (a
/// pair swapped, and a gone summon padding, for an odd seat), its owner,
/// engagement and the casts at it renumbered, so the local roster restores.
#[test]
fn summons_are_placed_by_their_team_in_local_numbering() {
    use arena_sim::classes::Class;
    let mut server = Arena::seated(layout(), &[Class::TestMelee; 2]).unwrap();
    // Seat 0 raises one Test Ghoul: server places 2 (its) and 3 (a pad
    // would come only with the next).
    server.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: arena_sim::spells::SpellId::named("test_raise"),
        target: Some(0),
    }]);
    assert_eq!(server.fighters().len(), 3);
    for seat in [0u8, 1] {
        let mut session = joined(seat, 1);
        let frame = ServerMessage::Snapshot(
            Snapshot::capture(&server, 0, vec![], &[true, true]).view(Some(usize::from(seat))),
        )
        .encode();
        session.receive(&feed(1, vec![frame]), 0.0, &layout());
        let view = session.view(0.0, 1.0).expect("the snapshot was taken");
        let fighters = &view.fighters;
        let owner = usize::from(seat != 0);
        let unit = if seat == 0 { 2 } else { 3 };
        assert_eq!(fighters.len(), if seat == 0 { 3 } else { 4 });
        assert_eq!(fighters[unit].unit.unwrap().owner, owner);
        assert!(fighters[unit].health > 0);
        assert_eq!(unit % 2, owner % 2, "on its owner's local team");
        if seat == 1 {
            assert_eq!(fighters[2].health, 0, "a gone summon pads");
        }
        Arena::restore(layout(), view.tick, fighters.clone(), None)
            .expect("the local roster restores");
    }
}

#[test]
fn engagements_with_summons_are_renumbered_for_an_odd_seat() {
    use arena_sim::arena::Engaged;
    use arena_sim::classes::Class;
    let mut server = Arena::seated(layout(), &[Class::TestMelee; 2]).unwrap();
    server.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: arena_sim::spells::SpellId::named("test_raise"),
        target: Some(0),
    }]);
    // Seat 0's ghoul (server 2) claws seat 1, who swings back at it.
    let mut fighters = server.fighters().to_vec();
    assert_eq!(fighters.len(), 3);
    fighters[2].engaged = Some(Engaged {
        actor: 1,
        chosen: false,
    });
    fighters[1].engaged = Some(Engaged {
        actor: 2,
        chosen: true,
    });
    let server = Arena::restore(layout(), server.tick(), fighters, None).unwrap();
    let mut session = joined(1, 1);
    let frame =
        ServerMessage::Snapshot(Snapshot::capture(&server, 0, vec![], &[true, true]).view(Some(1)))
            .encode();
    session.receive(&feed(1, vec![frame]), 0.0, &layout());
    let view = session.view(0.0, 1.0).expect("the snapshot was taken");
    let fighters = &view.fighters;
    // Locally seat 1 is 0, seat 0 is 1, and the ghoul is 3 (2 pads).
    assert_eq!(fighters.len(), 4);
    assert_eq!(fighters[3].unit.unwrap().owner, 1);
    assert_eq!(
        fighters[3].engaged,
        Some(Engaged {
            actor: 0,
            chosen: false
        })
    );
    assert_eq!(
        fighters[0].engaged,
        Some(Engaged {
            actor: 3,
            chosen: true
        })
    );
    Arena::restore(layout(), view.tick, fighters.clone(), None).expect("the local roster restores");
}

/// A cast at a summon (ADR 0111) names its server actor, from either
/// team's seat: an enemy's and a friend's.
#[test]
fn casts_at_summons_name_their_server_actors_from_either_seat() {
    use arena_sim::classes::Class;
    let mut server = Arena::seated(layout(), &[Class::TestMelee; 2]).unwrap();
    for actor in [0, 1] {
        server.step(&[ArenaCommand::Cast {
            actor,
            spell: SpellId::named("test_raise"),
            target: Some(actor),
        }]);
    }
    // Seat 0's ghoul is server 2, seat 1's server 3.
    assert_eq!(server.fighters().len(), 4);
    assert_eq!(server.fighters()[2].unit.unwrap().owner, 0);
    assert_eq!(server.fighters()[3].unit.unwrap().owner, 1);
    for seat in [0u8, 1] {
        let mut session = joined(seat, 1);
        let frame = ServerMessage::Snapshot(
            Snapshot::capture(&server, 0, vec![], &[true, true]).view(Some(usize::from(seat))),
        )
        .encode();
        session.receive(&feed(1, vec![frame]), 0.0, &layout());
        let view = session.view(0.0, 1.0).expect("the snapshot was taken");
        // Locally the own ghoul is 2 and the enemy's 3, whichever the seat.
        assert_eq!(view.fighters[2].unit.unwrap().owner, 0);
        assert_eq!(view.fighters[3].unit.unwrap().owner, 1);
        let (own, enemy) = if seat == 0 { (2u8, 3u8) } else { (3, 2) };
        for (local, expected) in [(3, enemy), (2, own)] {
            let sent = session
                .input_action(
                    [0, 0],
                    0,
                    false,
                    Some(arena_sim::arena::CastAction::Cast {
                        spell: SpellId::named("test_cleave"),
                        target: Some(local),
                    }),
                    Some(local),
                    0.01,
                )
                .unwrap();
            let Ok(ClientMessage::Input(input)) = ClientMessage::decode(&sent) else {
                panic!("an input frame");
            };
            assert_eq!(
                input.action,
                arena_protocol::WireAction::Cast {
                    spell: arena_protocol::WireSpell::named("test_cleave"),
                    target: Some(expected),
                },
                "seat {seat}, local {local}"
            );
            assert_eq!(input.target, Some(expected), "seat {seat}, local {local}");
        }
        // Past the roster: nothing is sent.
        let sent = session
            .input_action(
                [0, 0],
                0,
                false,
                Some(arena_sim::arena::CastAction::Cast {
                    spell: SpellId::named("test_cleave"),
                    target: Some(9),
                }),
                Some(9),
                0.02,
            )
            .unwrap();
        let Ok(ClientMessage::Input(input)) = ClientMessage::decode(&sent) else {
            panic!("an input frame");
        };
        assert_eq!(input.action, arena_protocol::WireAction::None);
        assert_eq!(input.target, None);
    }
}

/// A one-sided companion roster (ADR 0111: only one player's class has a
/// companion) maps local and server places both ways from either seat:
/// seat 1's hound in place 3 behind a pad in 2, and seat 0's hound in 2
/// with no pad.
#[test]
fn one_sided_companion_rosters_map_both_ways_from_either_seat() {
    use arena_sim::classes::Class;
    let hound = arena_sim::spells::SummonId::named("test_hound").unwrap();
    for (classes, owner, server_place) in [
        ([Class::Test, Class::TestMelee], 1usize, 3usize),
        ([Class::TestMelee, Class::Test], 0, 2),
    ] {
        let mut server = Arena::seated(layout(), &classes).unwrap();
        server.raise_companions_by(|class| (class == Class::TestMelee).then_some(hound));
        let len = server.fighters().len();
        assert_eq!(len, server_place + 1);
        assert_eq!(server.fighters()[server_place].unit.unwrap().owner, owner);
        for seat in [0u8, 1] {
            let mut session = joined(seat, 1);
            let frame = ServerMessage::Snapshot(
                Snapshot::capture(&server, 0, vec![], &[true, true]).view(Some(usize::from(seat))),
            )
            .encode();
            session.receive(&feed(1, vec![frame]), 0.0, &layout());
            let order = session.order.clone();
            let places = SummonPlaces::new(&order, len);
            // The hound lies on its owner's local parity.
            let local_owner = places.local(&order, owner).unwrap();
            let local = places.local(&order, server_place).unwrap();
            assert_eq!(local % 2, local_owner % 2, "seat {seat}");
            assert_eq!(places.server(&order, local), Some(server_place));
            assert_eq!(session.server_actor(local), Some(server_place));
            // Every place maps back to itself, a pad to nothing.
            for (at, server_actor) in places.server_order(&order).into_iter().enumerate() {
                assert_eq!(places.server(&order, at), server_actor, "seat {seat}, {at}");
                if let Some(server_actor) = server_actor {
                    assert_eq!(places.local(&order, server_actor), Some(at));
                }
            }
            let view = session.view(0.0, 1.0).expect("the snapshot was taken");
            let unit = view.fighters[local].unit.expect("the hound");
            assert_eq!(unit.kind, hound);
            assert_eq!(unit.owner, local_owner);
            assert!(view.fighters[local].health > 0);
            Arena::restore(layout(), view.tick, view.fighters.clone(), None)
                .expect("the local roster restores");
        }
    }
}

#[test]
fn the_combat_log_queue_keeps_order_caps_and_clears_on_a_new_match() {
    // ADR 0123: the log's copy of the events, in the order sent, released
    // as the view passes their tick, at most 512 held, and nothing of the
    // last match after a new one greets.
    let mut server = Arena::practice(layout(), 1).unwrap();
    let mut session = joined(0, 1);
    let hit = |tick, damage| TickEvent {
        tick,
        event: WireEvent::Hit {
            actor: 0,
            target: 1,
            damage,
            source: arena_protocol::WireSource::Periodic(arena_protocol::WireSpell::named(
                "blight",
            )),
            critical: false,
        },
    };
    let mut frames = Vec::new();
    for _ in 0..300u32 {
        server.step(&[]);
        let tick = server.tick();
        let damage = u32::try_from(tick).unwrap() * 2;
        frames.push(snapshot(
            &server,
            0,
            vec![hit(tick, damage), hit(tick, damage + 1)],
            &[true, true],
        ));
    }
    let health = server.fighters()[1].health;
    server.step(&[]);
    let died = TickEvent {
        tick: server.tick(),
        event: WireEvent::Died {
            actor: 1,
            killer: Some(0),
            source: Some(arena_protocol::WireSource::Spell(
                arena_protocol::WireSpell::named("pulse"),
            )),
        },
    };
    frames.push(snapshot(&server, 0, vec![died], &[true, true]));
    session.receive(&feed(1, frames), 0.0, &layout());
    let cap = 4 * crate::combat_log::CAPACITY;
    assert_eq!(session.logged.len(), cap);
    let amounts: Vec<u32> = session
        .logged
        .iter()
        .filter_map(|(_, logged)| match logged.event {
            ArenaEvent::Hit { damage, .. } => Some(damage),
            _ => None,
        })
        .collect();
    // The oldest dropped; the rest in the order sent, two a tick.
    assert_eq!(amounts.len(), cap - 1);
    assert!(
        amounts.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "{amounts:?}"
    );
    assert_eq!(*amounts.last().unwrap(), 601);
    // The death carries the fallen's health from the tick before.
    let (_, last) = session.logged.back().unwrap();
    assert!(matches!(last.event, ArenaEvent::Died { actor: 1, .. }));
    assert_eq!(last.health, Some(health));

    // The view releases the entries whose tick it passed, oldest first.
    let view = session.view(0.0, 0.0).unwrap();
    assert!(!view.logged.is_empty());
    assert!(view.logged.windows(2).all(|pair| pair[0].0 <= pair[1].0));
    let held = session.logged.len();
    assert_eq!(held + view.logged.len(), cap);

    // A new match greeting from tick 0: nothing of the old one is kept.
    session.receive(&feed(2, vec![welcome(0, 1)]), 1.0, &layout());
    assert!(session.logged.is_empty());
    assert!(session.log_health.is_none());
}

/// A reconnect keeps the old connection's last snapshot drawn until the
/// first new one is reached, however close the two are: what differs
/// between them opened and ended nothing (ADR 0132).
#[test]
fn a_new_connection_settles_once_its_first_snapshot_is_shown() {
    let (mut session, mut server) = running_session();
    assert!(session.view(0.0, 0.0).is_some());
    assert!(!session.settling(), "the first snapshot is shown");
    session.receive(&feed(2, vec![welcome(0, 1)]), 0.1, &layout());
    assert!(session.settling(), "the old one still stands");
    server.step(&[]);
    server.step(&[]);
    session.receive(
        &feed(2, vec![snapshot(&server, 0, vec![], &[true, true])]),
        0.1,
        &layout(),
    );
    let mut now = 0.1;
    let mut waited = 0;
    while session.settling() {
        let shown = session.view(1.0 / 60.0, now).unwrap();
        assert!(shown.tick < server.tick() || !session.settling());
        now += 1.0 / 60.0;
        waited += 1;
        assert!(waited < 120, "it settles");
    }
    assert_eq!(session.view(0.0, now).unwrap().tick, server.tick());
}

/// The user, 2026-12-18: "Teleports drop you mid air, you should stay on
/// the ground." The rules put a teleported player on the floor; the client
/// draws it standing there at once, even where the way is too short for a
/// correction to snap, instead of easing it down out of its jump.
#[test]
fn the_players_own_teleport_is_drawn_on_the_ground_at_once_however_short() {
    use arena_protocol::{WireDisplacement, WireSpell};
    let landing = |teleport: bool| {
        let (mut session, mut server) = running_session();
        // Into a jump: the server agrees with every input.
        for seq in 1..=4u32 {
            session
                .input([0, 0], 0, seq == 1, None, f64::from(seq) / 30.0)
                .unwrap();
            server.advance(&[ActorInput {
                jump: seq == 1,
                facing: Some(0),
                ..ActorInput::default()
            }]);
            session.receive(
                &feed(1, vec![snapshot(&server, seq, vec![], &[true, true])]),
                f64::from(seq) / 30.0,
                &layout(),
            );
        }
        assert!(session.own().unwrap().current.y > 0.5, "in the air");
        // Then 1 m aside, on the floor.
        let mut fighters = server.fighters().to_vec();
        fighters[0].position.z += 1_000;
        fighters[0].height = 0;
        fighters[0].vertical_velocity = 0;
        let mut server = Arena::restore(layout(), server.tick(), fighters, None).unwrap();
        server.advance(&[]);
        let moved = TickEvent {
            tick: server.tick(),
            event: WireEvent::Displaced {
                actor: 0,
                target: 0,
                spell: WireSpell::named("test_blink"),
                kind: WireDisplacement::Teleport,
                from: [0, 0],
                to: [0, 1_000],
            },
        };
        let events = if teleport { vec![moved] } else { vec![] };
        session.receive(
            &feed(1, vec![snapshot(&server, 4, events, &[true, true])]),
            0.2,
            &layout(),
        );
        (session.own().unwrap(), place(&server.fighters()[0]))
    };
    let (own, at) = landing(true);
    assert_eq!(at.y, 0.0);
    for fraction in [0.0, 0.5, 1.0] {
        assert_eq!(own.at(fraction), at);
    }
    // Without a teleport so short a correction eases along the ground, as
    // before, but a body the rules stand on the floor is drawn on it at
    // once (ADR 0141): it never floats down out of its jump.
    let (own, at) = landing(false);
    assert_eq!(own.at(1.0).y, 0.0);
    assert_ne!(own.at(1.0), at);
    assert_eq!(own.current, at);
}

/// The same in a hub world, by a real Shadeslip cast mid-jump from beside
/// its landing.
#[test]
fn a_short_shadeslip_mid_jump_in_the_hub_is_drawn_on_the_ground_at_once() {
    let slip = SpellId::named("shadeslip");
    let (world, me, dummy, mut session) = nightblade_hub();
    let post = world.fighters()[dummy].clone();
    let mut probe = world.clone();
    let mut there = Session::default();
    hub_tick(&mut probe, &mut there, me, Some((slip, dummy)));
    let landing = probe.fighters()[me].position;
    assert_ne!(landing, world.fighters()[me].position);
    let mut fighters = world.fighters().to_vec();
    // Half a metre further out than where it lands.
    let out = |landing: i32, post: i32| landing + (landing - post) / 3;
    fighters[me].position = arena_sim::arena::Position {
        x: out(landing.x, post.position.x),
        z: out(landing.z, post.position.z),
    };
    fighters[me].height = 1_000;
    fighters[me].vertical_velocity = 60;
    let mut world = Arena::restore_hub(
        world.tick(),
        world.slots().to_vec(),
        fighters,
        world.next_id(),
    )
    .unwrap();
    hub_tick(&mut world, &mut session, me, None);
    assert!(session.own().unwrap().current.y > 0.5, "in the air");
    hub_tick(&mut world, &mut session, me, Some((slip, dummy)));
    let at = place(&world.fighters()[me]);
    assert_eq!(world.fighters()[me].position, landing, "it landed");
    assert_eq!(at.y, 0.0);
    let own = session.own().unwrap();
    for fraction in [0.0, 1.0] {
        assert!((own.at(fraction) - at).length() < 1e-4, "{own:?} {at:?}");
    }
}

/// The map a match is on comes from its `Welcome`, before its frames are
/// read (ADR 0201).
#[test]
fn a_welcome_names_the_map_and_an_unknown_one_ends_the_session() {
    assert_eq!(
        welcomed_map(&feed(1, vec![welcome(0, 1)])),
        Some(colosseum_hash())
    );
    assert_eq!(welcomed_map(&feed(1, vec![vec![0], vec![9]])), None);
    let named = |map: u64| {
        let ServerMessage::Welcome(welcome) = ServerMessage::decode(&welcome(0, 1)).unwrap() else {
            unreachable!()
        };
        ServerMessage::Welcome(Welcome { map, ..welcome }).encode()
    };
    for map in arena_map::built_ins() {
        let feed = feed(1, vec![named(map.hash)]);
        let found = welcomed_map(&feed).and_then(arena_map::built_in_by_hash);
        assert_eq!(found.unwrap().id, map.id);
        let mut session = Session::default();
        session.receive(&feed, 0.0, &map.map.layout);
        assert_eq!(session.map_hash(), Some(map.hash));
        assert_eq!(session.map_differs(), Some(false));
    }
    let mut session = Session::default();
    session.receive(&feed(1, vec![named(7)]), 0.0, &layout());
    assert_eq!(session.phase, Phase::Closed(ErrorCode::VersionMismatch));
}

#[test]
fn loading_is_reported_once_a_connection_and_shown_until_the_countdown() {
    let mut session = Session::default();
    assert_eq!(session.report_loaded(true), None, "not welcomed yet");
    let loading = ServerMessage::Loading {
        loaded: vec![false, true],
        ticks: 60,
    }
    .encode();
    session.receive(&feed(1, vec![welcome(1, 1), loading]), 0.0, &layout());
    // Seat 1 is this player: first in the page's order.
    let status = |session: &Session| -> serde_json::Value {
        serde_json::from_str(&session.status_json()).unwrap()
    };
    assert_eq!(status(&session)["loading"]["loaded"][0], true);
    assert_eq!(status(&session)["loading"]["loaded"][1], false);
    assert!(status(&session)["loading"]["ms"].is_u64());
    assert_eq!(session.report_loaded(false), None);
    assert_eq!(
        session.report_loaded(true),
        Some(ClientMessage::Loaded.encode())
    );
    assert_eq!(session.report_loaded(true), None);
    session.receive(
        &feed(1, vec![ServerMessage::Countdown { ticks: 30 }.encode()]),
        0.1,
        &layout(),
    );
    assert!(status(&session)["loading"].is_null());
    // A new connection says it again.
    session.receive(&feed(2, vec![welcome(1, 1)]), 0.2, &layout());
    assert!(session.report_loaded(true).is_some());
}
