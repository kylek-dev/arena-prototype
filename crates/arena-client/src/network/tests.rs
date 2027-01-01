use arena_protocol::InputFrame;

use super::*;
use crate::network::events::own_cast_event;
use arena_protocol::{
    PROTOCOL_VERSION, Snapshot, TickEvent, Welcome, WireEvent, WireRejection, WireResult,
};
use arena_sim::arena::{ActorInput, Arena, ArenaCommand, ArenaEvent, Axes};

mod hub_world;
mod prediction;
mod relays;
mod summons;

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
                turn: 2_730,
            }),
            None,
            0.025,
        )
        .unwrap();
    assert!(matches!(
        ClientMessage::decode(&ground),
        Ok(ClientMessage::Input(InputFrame {
            action: arena_protocol::WireAction::CastAt { spell, point: sent, turn: 2_730 },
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
fn a_stance_cast_off_shows_for_its_emblem() {
    // ADR 0231: it was drawn in practice only, so nobody online saw it.
    use arena_protocol::{WireAuraRemoval, WireSpell};
    let mut server = Arena::practice(layout(), 1).unwrap();
    let mut session = joined(1, 1);
    let mut frames = Vec::new();
    for tick in 0..10u64 {
        server.step(&[]);
        let removed = |reason| TickEvent {
            tick,
            event: WireEvent::AuraRemoved {
                actor: 0,
                target: 0,
                spell: WireSpell::named("coldstare"),
                effect: 0,
                reason,
            },
        };
        let events = if tick == 8 {
            vec![
                removed(WireAuraRemoval::Consumed),
                removed(WireAuraRemoval::Expired),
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
    assert_eq!(
        shown,
        vec![Shown::Consumed {
            actor: 1,
            target: 1,
            spell: SpellId::named("coldstare"),
        }]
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
        turn: 0,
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

fn world_snapshot(arena: &Arena, ack: u32) -> Vec<u8> {
    snapshot(arena, ack, Vec::new(), &[true; 16])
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
