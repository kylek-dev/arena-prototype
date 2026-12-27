use super::*;
use arena_protocol::{FighterState, WireInterrupter, WireRejection};
use arena_sim::arena::{ArenaCommand, MAX_ROUND_TICKS, attack_cooldown, attack_damage, max_health};
use arena_sim::spells::SpellId;

const LIMITS: Limits = Limits {
    queue: 3,
    start_timeout: 10,
    grace: 5,
    linger: 3,
    spectator_delay: DEFAULT_SPECTATOR_DELAY,
    max_spectators: DEFAULT_MAX_SPECTATORS,
    countdown: 0,
    load_timeout: 0,
};

fn arena(team_size: usize) -> Arena {
    Arena::practice(arena_map::colosseum().layout, team_size).unwrap()
}

fn session_with(arena: Arena) -> Session {
    Session::new(arena, 42, LIMITS, Arc::default())
}

/// Every seat attached as connection `100 + seat`, and the start tick done.
fn running(arena: Arena) -> Session {
    let mut session = session_with(arena);
    for seat in 0..session.seats.len() {
        session.attach(seat, conn(seat));
    }
    session.tick();
    assert_eq!(session.phase(), Phase::Running);
    session
}

fn conn(seat: usize) -> ConnId {
    100 + seat as ConnId
}

fn frame(seq: u32) -> InputFrame {
    InputFrame {
        seq,
        movement: [0, -1000],
        ..InputFrame::default()
    }
}

fn snapshot(out: &[Out], to: ConnId) -> Option<&Snapshot> {
    out.iter().find_map(|out| match out {
        Out::Send {
            conn,
            message: ServerMessage::Snapshot(snapshot),
        } if *conn == to => Some(snapshot),
        _ => None,
    })
}

/// A 1v1 arena where actor 0 stands in range of actor 1, who has one Pulse
/// of health left, and actor 0's cooldown is ready.
fn one_hit_from_victory() -> Arena {
    let mut arena = arena(1);
    while arena.can_attack(0, 1).is_err() {
        arena.step(&[ArenaCommand::Move {
            actor: 0,
            x: 0,
            z: -1000,
        }]);
        assert!(arena.tick() < 1_000, "actor 0 should reach range");
    }
    while arena.fighters()[1].health > attack_damage() {
        arena.step(&[ArenaCommand::Attack {
            actor: 0,
            target: 1,
        }]);
        for _ in 0..attack_cooldown() {
            arena.step(&[]);
        }
    }
    assert_eq!(arena.fighters()[1].health, attack_damage());
    arena
}

#[test]
fn matches_wait_for_every_seat_before_the_rules_advance() {
    let mut session = session_with(arena(1));
    let out = session.attach(0, conn(0));
    let Out::Send {
        message: ServerMessage::Welcome(welcome),
        ..
    } = &out[0]
    else {
        panic!("{out:?}");
    };
    assert_eq!(
        (
            welcome.actor,
            welcome.team_size,
            welcome.tick,
            welcome.tick_rate,
            welcome.round_ticks,
            welcome.map
        ),
        (0, 1, 0, 30, MAX_ROUND_TICKS, 42)
    );
    assert!(snapshot(&out, conn(0)).is_some());
    let before = session.arena().clone();
    session.receive(0, conn(0), frame(1));
    let out = session.tick();
    assert_eq!(session.phase(), Phase::Waiting);
    // Early inputs are acknowledged but never act.
    assert_eq!(snapshot(&out, conn(0)).unwrap().ack, 1);
    assert_eq!(session.arena(), &before);
    session.attach(1, conn(1));
    session.tick();
    assert_eq!(session.phase(), Phase::Running);
    assert_eq!(session.arena().tick(), 0, "starting does not advance");
    session.tick();
    assert_eq!(session.arena().tick(), 1);

    // A match nobody fills ends at the start timeout.
    let mut lonely = session_with(arena(1));
    lonely.attach(0, conn(0));
    for _ in 1..LIMITS.start_timeout {
        lonely.tick();
    }
    assert_eq!(lonely.phase(), Phase::Waiting);
    assert_eq!(
        lonely.tick(),
        vec![Out::Close {
            conn: conn(0),
            error: Some(ErrorCode::MatchOver)
        }]
    );
    assert!(lonely.is_ended());
}

#[test]
fn inputs_apply_one_per_tick_in_order_and_only_to_their_seat() {
    let mut session = running(arena(1));
    let mut replay = session.arena().clone();
    let second = InputFrame {
        seq: 2,
        movement: [1000, 0],
        facing: 77,
        jump: true,
        action: arena_protocol::WireAction::None,
        view_tick: 0,
        cast_buffer: 0,
        target: None,
        cancel_aura: None,
    };
    session.receive(0, conn(0), frame(1));
    session.receive(0, conn(0), second);
    // Each input is exactly one tick of rules, so a client replaying its
    // own unacknowledged inputs predicts the same state.
    for (expected_ack, input) in [(1, frame(1)), (2, second)] {
        let out = session.tick();
        let mut slot = ActorInput::default();
        input.merge_into(&mut slot);
        replay.advance(&[slot]);
        assert_eq!(session.arena(), &replay);
        let own = snapshot(&out, conn(0)).unwrap();
        assert_eq!(
            (own.ack, own.hash),
            (expected_ack, arena_protocol::shared_state_hash(&replay))
        );
        assert_eq!(
            own.fighters[0],
            FighterState::new(&replay.fighters()[0], true)
        );
        let other = snapshot(&out, conn(1)).unwrap();
        assert_eq!(other.ack, 0);
        assert_eq!(other.fighters, own.fighters, "everyone sees the same state");
    }
    assert!(session.arena().fighters()[0].height > 0);
    assert_eq!(session.arena().fighters()[0].facing, 77);
    assert_eq!(
        session.arena().fighters()[1],
        arena(1).fighters()[1],
        "the other seat did not move"
    );
}

/// A player's input cancels its own buff on the server (protocol 50, ADR
/// 0146): the aura goes, everyone hears the `AuraRemoved` (`Cancelled`),
/// and a cancel of a spell it bears nothing of changes nothing.
#[test]
fn an_input_cancels_the_senders_own_buff() {
    let quicken = arena_protocol::WireSpell::named("quicken");
    let bears = |session: &Session| {
        session.arena().fighters()[0]
            .auras
            .iter()
            .any(|aura| aura.spell == SpellId::from(quicken))
    };
    let mut session = running(arena(1));
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: 1,
            action: arena_protocol::WireAction::Cast {
                spell: quicken,
                target: Some(0),
            },
            ..InputFrame::default()
        },
    );
    session.tick();
    assert!(bears(&session));
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: 2,
            cancel_aura: Some(quicken),
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    assert!(!bears(&session));
    let heard = snapshot(&out, conn(1)).unwrap().events.iter().any(|event| {
        matches!(
            event.event,
            arena_protocol::WireEvent::AuraRemoved {
                target: 0,
                reason: arena_protocol::WireAuraRemoval::Cancelled,
                ..
            }
        )
    });
    assert!(heard, "the other seat hears the buff end");
}

#[test]
fn clumps_drain_one_per_tick_and_only_a_lasting_backlog_is_folded() {
    let mut session = Session::new(arena(1), 42, Limits::default(), Arc::default());
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    session.tick();
    // Nothing arrived: the fighter stands still, and the tick counts as starved.
    let start = session.arena().fighters()[0].clone();
    session.tick();
    assert_eq!(session.arena().fighters()[0].position, start.position);
    assert_eq!(Metrics::get(&session.metrics.inputs_starved), 2);
    // A clump of ten (jitter, or a tab catching up) is applied one per
    // tick, in order, with nothing folded; each snapshot says what waits.
    for seq in 1..=10 {
        session.receive(0, conn(0), frame(seq));
    }
    for ack in 1..=10u32 {
        let out = session.tick();
        let own = snapshot(&out, conn(0)).unwrap();
        assert_eq!((own.ack, own.queued), (ack, 10 - ack as u8));
        assert_eq!(snapshot(&out, conn(1)).unwrap().queued, 0, "per seat");
    }
    assert_eq!(Metrics::get(&session.metrics.inputs_folded), 0);
    // A client sending two per tick keeps the queue long; after a second
    // above the backlog the excess folds (a jump among them is kept).
    let mut seq = 10;
    for _ in 0..FOLD_AFTER + 2 * MAX_BACKLOG as u64 {
        for _ in 0..2 {
            seq += 1;
            session.receive(
                0,
                conn(0),
                InputFrame {
                    jump: seq == 30,
                    ..frame(seq)
                },
            );
        }
        session.tick();
    }
    assert!(Metrics::get(&session.metrics.inputs_folded) > 0);
    let queued = snapshot(&session.tick(), conn(0)).unwrap().queued;
    assert!(usize::from(queued) <= MAX_BACKLOG + 2, "{queued}");
    // The jitter metric saw the empty ticks, the clump and the doubles.
    let [zeros, _, twos, _, four_or_more] = session.metrics.arrivals();
    assert!(zeros > 0 && twos > 0 && four_or_more == 1);
}

#[test]
fn stale_foreign_and_overflowing_inputs_are_dropped() {
    let mut session = running(arena(1));
    let start = session.arena().fighters()[0].position;
    session.receive(
        0,
        conn(0),
        InputFrame {
            jump: true,
            ..frame(5)
        },
    );
    session.receive(0, conn(0), frame(5));
    session.receive(0, conn(0), frame(3));
    assert_eq!(Metrics::get(&session.metrics.inputs_stale), 2);
    // A connection that does not hold the seat is ignored.
    session.receive(0, 999, frame(100));
    for seq in 6..=9 {
        session.receive(0, conn(0), frame(seq));
    }
    // The queue holds three: 5 and 6 were dropped, oldest first.
    assert_eq!(Metrics::get(&session.metrics.inputs_overflow), 2);
    for expected in [7, 8, 9] {
        let out = session.tick();
        assert_eq!(snapshot(&out, conn(0)).unwrap().ack, expected);
    }
    let fighter = session.arena().fighters()[0].clone();
    assert_eq!(
        fighter.height, 0,
        "the dropped oldest input carried the jump"
    );
    assert_ne!(fighter.position, start);
    // Nothing queued: the next tick is idle.
    let before = session.arena().fighters()[0].position;
    session.tick();
    assert_eq!(session.arena().fighters()[0].position, before);
}

#[test]
fn a_reconnect_replaces_the_old_connection_and_restarts_its_sequence() {
    let mut session = running(arena(1));
    session.receive(0, conn(0), frame(50));
    assert_eq!(snapshot(&session.tick(), conn(0)).unwrap().ack, 50);
    let out = session.attach(0, 200);
    assert_eq!(
        out[0],
        Out::Close {
            conn: conn(0),
            error: Some(ErrorCode::Replaced)
        }
    );
    assert!(matches!(
        out[1],
        Out::Send {
            conn: 200,
            message: ServerMessage::Welcome(_)
        }
    ));
    // The old connection's input 50 was applied, but nothing of the new
    // one has been: its welcome snapshot acknowledges nothing.
    assert_eq!(snapshot(&out, 200).unwrap().ack, 0);
    session.receive(0, 200, frame(1));
    session.receive(0, conn(0), frame(51));
    // The old connection's late detach does not unseat the new one.
    session.detach(0, conn(0));
    let before = session.arena().fighters()[0].position;
    let out = session.tick();
    assert_ne!(session.arena().fighters()[0].position, before);
    assert_eq!(snapshot(&out, 200).unwrap().ack, 1);
    assert!(snapshot(&out, conn(0)).is_none());
    assert_eq!(
        session.connections().collect::<Vec<_>>(),
        vec![200, conn(1)]
    );
}

#[test]
fn rejections_reach_only_the_actor_that_was_refused() {
    let mut session = running(arena(1));
    session.receive(
        1,
        conn(1),
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(0),
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    let rejected = |to| {
        snapshot(&out, to)
            .unwrap()
            .events
            .iter()
            .any(|event| event.event == WireEvent::Rejected(WireRejection::OutOfRange))
    };
    assert!(rejected(conn(1)));
    assert!(!rejected(conn(0)));
    assert_eq!(
        session.arena().fighters()[0].health,
        max_health(arena_sim::classes::Class::DEFAULT)
    );
}

#[test]
fn a_finished_match_reports_its_result_holders_and_scores() {
    let mut session = running(one_hit_from_victory());
    session.note_holder(0, 41, Some(7));
    session.note_holder(1, 42, None);
    // Only the first ticket to join a seat holds it.
    session.note_holder(0, 99, Some(99));
    assert_eq!(session.report(5), None, "no result yet");
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(1),
            ..InputFrame::default()
        },
    );
    session.tick();
    let report = session.report(5).expect("a result");
    assert_eq!(report.match_id, 5);
    assert_eq!(report.outcome, crate::results::Outcome::Won { team: 0 });
    assert_eq!(report.ticks, session.arena().tick());
    let [winner, loser] = &report.seats[..] else {
        panic!("two seats");
    };
    assert_eq!((winner.player, winner.account), (41, Some(7)));
    assert_eq!((loser.player, loser.account), (42, None));
    assert!(winner.joined && winner.connected);
    assert_eq!(
        (winner.score.damage_done, winner.score.killing_blows),
        (attack_damage(), 1)
    );
    assert_eq!(loser.score.damage_taken, attack_damage());
}

/// Ranked lockouts, losses and rewards read `connected` (ADR 0089, 0090):
/// leaving from the final scoreboard, or being closed once the result has
/// lingered, is not leaving the match; going before the result is.
#[test]
fn the_report_counts_who_was_there_when_the_result_was_decided() {
    let pulse = || InputFrame {
        seq: 1,
        action: InputFrame::pulse(1),
        ..InputFrame::default()
    };
    let mut session = running(one_hit_from_victory());
    session.receive(0, conn(0), pulse());
    session.tick();
    // The loser leaves from the scoreboard, then the session closes the rest.
    session.detach(1, conn(1));
    while !session.is_ended() {
        session.tick();
    }
    let report = session.report(5).expect("a result");
    assert!(
        report
            .seats
            .iter()
            .all(|seat| seat.joined && seat.connected)
    );

    let mut session = running(one_hit_from_victory());
    session.detach(1, conn(1));
    session.receive(0, conn(0), pulse());
    session.tick();
    while !session.is_ended() {
        session.tick();
    }
    let report = session.report(5).expect("a result");
    assert!(report.seats[0].connected);
    assert!(!report.seats[1].connected, "gone before the result");
}

#[test]
fn finished_matches_report_the_result_linger_then_close() {
    let mut session = running(one_hit_from_victory());
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(1),
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    let expected_board = vec![
        FighterScore {
            damage_done: attack_damage(),
            damage_taken: 0,
            healing_done: 0,
            healing_received: 0,
            killing_blows: 1,
        },
        FighterScore {
            damage_done: 0,
            damage_taken: attack_damage(),
            healing_done: 0,
            healing_received: 0,
            killing_blows: 0,
        },
    ];
    for seat in 0..2 {
        let final_state = snapshot(&out, conn(seat)).unwrap();
        assert_eq!(
            final_state.result,
            Some(arena_protocol::WireResult::Won { team: 0 })
        );
        assert_eq!(final_state.scoreboard.as_ref(), Some(&expected_board));
        assert!(final_state.events.iter().any(|event| matches!(
            event.event,
            WireEvent::Finished(arena_protocol::WireResult::Won { team: 0 })
        )));
    }
    assert!(matches!(session.phase(), Phase::Finished { .. }));
    let tick = session.arena().tick();
    for _ in 1..LIMITS.linger {
        session.receive(0, conn(0), frame(2));
        assert_eq!(session.tick(), vec![]);
    }
    assert_eq!(session.arena().tick(), tick, "a finished round stays put");
    assert_eq!(
        session.tick(),
        vec![
            Out::Close {
                conn: conn(0),
                error: Some(ErrorCode::MatchOver)
            },
            Out::Close {
                conn: conn(1),
                error: Some(ErrorCode::MatchOver)
            },
        ]
    );
    assert!(session.is_ended());
    assert_eq!(
        session.attach(0, 300),
        vec![Out::Close {
            conn: 300,
            error: Some(ErrorCode::MatchOver)
        }]
    );
}

#[test]
fn abandoned_matches_end_after_the_grace_period_but_not_while_anyone_stays() {
    let mut session = running(arena(1));
    session.detach(0, conn(0));
    for _ in 0..LIMITS.grace * 3 {
        session.tick();
    }
    assert_eq!(session.phase(), Phase::Running);
    session.detach(1, conn(1));
    for _ in 1..LIMITS.grace {
        assert_eq!(session.tick(), vec![]);
        assert_eq!(session.phase(), Phase::Running);
    }
    assert_eq!(session.tick(), vec![]);
    assert!(session.is_ended());
}

#[test]
fn unknown_seats_are_refused_and_shutdown_closes_everyone() {
    let mut session = running(arena(1));
    assert_eq!(
        session.attach(2, 7),
        vec![Out::Close {
            conn: 7,
            error: Some(ErrorCode::BadTicket)
        }]
    );
    assert_eq!(
        session.shut_down(),
        vec![
            Out::Close {
                conn: conn(0),
                error: Some(ErrorCode::ServerShutdown)
            },
            Out::Close {
                conn: conn(1),
                error: Some(ErrorCode::ServerShutdown)
            },
        ]
    );
    assert!(session.is_ended());
}

#[test]
fn disconnected_seats_are_reported_idle_and_never_forfeit() {
    let mut session = running(arena(1));
    session.receive(0, conn(0), frame(1));
    session.tick();
    let walked = session.arena().fighters()[0].clone();
    session.detach(0, conn(0));
    let out = session.tick();
    let seen = snapshot(&out, conn(1)).unwrap();
    assert!(!seen.fighters[0].connected);
    assert!(seen.fighters[1].connected);
    assert_eq!(session.connected(), vec![false, true]);
    // Long past the grace period: still running, fighter idle in place.
    for _ in 0..LIMITS.grace * 10 {
        session.tick();
    }
    assert_eq!(session.phase(), Phase::Running);
    assert_eq!(session.arena().result(), None);
    let idle = session.arena().fighters()[0].clone();
    assert_eq!(
        (idle.position, idle.height, idle.health),
        (walked.position, walked.height, walked.health)
    );
    // Rejoining restores the seat for everyone.
    let out = session.attach(0, 500);
    assert!(snapshot(&out, 500).unwrap().fighters[0].connected);
    let out = session.tick();
    assert!(snapshot(&out, conn(1)).unwrap().fighters[0].connected);
}

/// A client that predicts its own movement, with its inputs reaching the
/// server two ticks late, against the real session.
fn predicting(late: impl Fn(u32) -> bool, jump_at: Option<u32>) -> (u64, u64) {
    use arena_protocol::prediction::Predictor;
    let layout = arena_map::colosseum().layout;
    let mut session = running(arena(1));
    let mut predictor = Predictor::default();
    // (arrival tick, frame), in sending order; TCP keeps them ordered.
    let mut in_flight: std::collections::VecDeque<(u32, InputFrame)> = Default::default();
    let mut worst = 0;
    for seq in 1..=60u32 {
        let input = InputFrame {
            jump: jump_at == Some(seq),
            ..frame(seq)
        };
        let mut slot = ActorInput::default();
        input.merge_into(&mut slot);
        let out = session.tick();
        if let Some(snapshot) = snapshot(&out, conn(0)) {
            let fighters = snapshot
                .fighters
                .iter()
                .map(FighterState::combatant)
                .collect();
            if let Some(moved) =
                predictor.reconcile(&layout, snapshot.tick, fighters, None, 0, snapshot.ack)
            {
                worst = worst.max(moved);
            }
        }
        predictor.apply(seq, slot);
        // Inputs land two ticks after sending; a late one lands a tick
        // later, holding up the ones behind it.
        let arrives =
            (seq + 2 + u32::from(late(seq))).max(in_flight.back().map_or(0, |(at, _)| *at));
        in_flight.push_back((arrives, input));
        while in_flight.front().is_some_and(|(at, _)| *at <= seq) {
            let (_, frame) = in_flight.pop_front().unwrap();
            session.receive(0, conn(0), frame);
        }
    }
    (predictor.corrections(), worst)
}

#[test]
fn a_predicting_client_agrees_with_the_server_while_running_on_the_ground() {
    // Steady delivery: never corrected.
    assert_eq!(predicting(|_| false, None), (0, 0));
    // A late input leaves an idle tick, but on the ground that only delays
    // the same steps: still never corrected.
    assert_eq!(predicting(|seq| seq % 10 == 0, None), (0, 0));
    // In the air, an idle tick still advances the arc, so a late input
    // mid-jump is corrected, by at most one tick of motion (a step across
    // plus a tick of rise or fall).
    let (corrections, worst) = predicting(|seq| seq == 30, Some(20));
    assert!(corrections > 0);
    let tick_of_motion = (arena_sim::arena::MOVE_PER_TICK + arena_sim::arena::JUMP_SPEED) as u64;
    assert!(worst > 0 && worst <= tick_of_motion, "{worst}");
}

/// Outcome of a simulated browser client against the real session.
#[derive(Debug)]
struct Simulated {
    folded: u64,
    overflowed: u64,
    starved: u64,
    corrections: u64,
    /// Average inputs queued for the client over the last 10 s.
    late_queue: f64,
}

/// A browser-like client for 60 s: fixed 30 Hz inputs sent on 240 Hz
/// frames with jitter, starting right on the server's tick boundaries, a
/// clock `drift` fast, and a burst of seven catch-up inputs at 20 s (a tab
/// back from the background). It predicts its own movement, and paces its
/// input interval from the snapshots when `paced`.
fn browser_like(paced: bool, drift: f64, clump: Option<f64>) -> Simulated {
    browser_starting_after(0.0, paced, drift, clump)
}

/// As `browser_like`, but the client's engine only starts `late` seconds
/// after the match does (the page is still loading), so the server first
/// sees an empty queue and the client has no tick-rate measurement yet.
fn browser_starting_after(late: f64, paced: bool, drift: f64, clump: Option<f64>) -> Simulated {
    use arena_protocol::prediction::{Pacer, Predictor, TickRate};
    let layout = arena_map::colosseum().layout;
    // The production limits (an eight-input queue).
    let mut session = Session::new(arena(1), 42, Limits::default(), Arc::default());
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    session.tick();
    // Only this client's seat is measured; the opponent steps away (the
    // match runs on while anyone is connected).
    session.detach(1, conn(1));
    let mut predictor = Predictor::default();
    let mut pacer = Pacer::default();
    // The client's own clock, which runs `drift` fast against the server's.
    let mut tick_rate = TickRate::default();
    let mut local_time = 0.0;
    let mut backlog = Vec::new();
    let mut rng = 0x2545_F491_4F6C_DD1D_u64;
    let mut noise = move |scale: f64| {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng % 10_000) as f64 / 10_000.0 * scale
    };
    let tick = 1.0 / 30.0;
    let frame = 1.0 / 240.0;
    // The engine's clock starts when it does: no catch-up for the time
    // before it loaded.
    let (mut accumulator, mut seq, mut frame_time) = (0.0, 0u32, late);
    let mut stalled = false;
    let mut in_flight: std::collections::VecDeque<(f64, InputFrame)> = Default::default();
    let mut queued = Vec::new();
    for server_tick in 1..=1800u32 {
        let tick_at = f64::from(server_tick) * tick;
        // Client frames up to this server tick.
        while frame_time < tick_at && tick_at >= late {
            frame_time += (frame + noise(0.0005) - 0.00025) / (1.0 + drift);
            accumulator += frame;
            local_time += frame;
            if server_tick == 600 && !stalled {
                stalled = true;
                accumulator += 7.0 * tick; // stalled, then catching up at once
            }
            // Paced clients send at the server's rate as measured on their
            // own clock, stretched to steer the queue; unpaced ones assume
            // the nominal rate.
            let interval = if paced {
                pacer.factor() / tick_rate.rate()
            } else {
                tick
            };
            let mut sent = 0;
            while accumulator >= interval {
                accumulator -= interval;
                if sent == 2 {
                    continue; // at most two a frame, like the client
                }
                sent += 1;
                seq += 1;
                let input = frame_input(seq);
                let mut slot = ActorInput::default();
                input.merge_into(&mut slot);
                predictor.apply(seq, slot);
                // A relay that forwards in clumps holds each input until
                // its next flush; order is kept.
                let mut arrives = frame_time + noise(0.002);
                if let Some(period) = clump {
                    arrives = ((arrives / period).floor() + 1.0) * period;
                }
                let arrives = arrives.max(in_flight.back().map_or(0.0, |(at, _)| *at));
                in_flight.push_back((arrives, input));
            }
        }
        while in_flight.front().is_some_and(|(at, _)| *at <= tick_at) {
            let (_, input) = in_flight.pop_front().unwrap();
            session.receive(0, conn(0), input);
        }
        let out = session.tick();
        let snapshot = snapshot(&out, conn(0)).unwrap();
        // Snapshots wait in the runtime's queue until the engine starts,
        // then arrive together in its first frame.
        backlog.push(snapshot.tick);
        if tick_at >= late {
            pacer.observe(snapshot.queued);
            tick_rate.observe_frame(local_time, backlog.drain(..));
        }
        if server_tick > 1500 {
            queued.push(f64::from(snapshot.queued));
        }
        let fighters = snapshot
            .fighters
            .iter()
            .map(FighterState::combatant)
            .collect();
        predictor.reconcile(&layout, snapshot.tick, fighters, None, 0, snapshot.ack);
    }
    Simulated {
        folded: Metrics::get(&session.metrics.inputs_folded),
        overflowed: Metrics::get(&session.metrics.inputs_overflow),
        // The first tick, before any input could arrive, does not count.
        starved: Metrics::get(&session.metrics.inputs_starved).saturating_sub(1),
        corrections: predictor.corrections(),
        late_queue: queued.iter().sum::<f64>() / queued.len() as f64,
    }
}

/// Running in a circle, so every step moves (and every lost step shows).
fn frame_input(seq: u32) -> InputFrame {
    let angle = f64::from(seq) * 0.05;
    InputFrame {
        seq,
        movement: [(angle.cos() * 1000.0) as i16, (angle.sin() * 1000.0) as i16],
        ..InputFrame::default()
    }
}

#[test]
fn paced_clients_hold_a_small_cushion_through_jitter_clumps_drift_and_bursts() {
    // Smooth delivery with a slightly fast clock and a background-tab burst.
    let smooth = browser_like(true, 0.005, None);
    assert_eq!(
        (smooth.folded, smooth.overflowed, smooth.corrections),
        (0, 0, 0),
        "{smooth:?}"
    );
    assert!(smooth.late_queue <= 2.5, "{smooth:?}");
    // A relay that forwards in 50 ms clumps: the queue grows into a jitter
    // buffer just deep enough that the server rarely waits.
    let clumped = browser_like(true, 0.005, Some(0.05));
    assert_eq!(
        (clumped.folded, clumped.overflowed, clumped.corrections),
        (0, 0, 0),
        "{clumped:?}"
    );
    assert!(clumped.starved < 30, "{clumped:?}");
    assert!(clumped.late_queue <= 4.0, "{clumped:?}");
    // A client clock 9% fast against the server's (a virtual machine's
    // miscalibrated clock was measured this far off): far beyond what pacing
    // alone can steer, but the client follows the measured tick rate.
    let skewed = browser_like(true, 0.09, Some(0.05));
    assert_eq!(
        (skewed.folded, skewed.overflowed, skewed.corrections),
        (0, 0, 0),
        "{skewed:?}"
    );
    assert!(skewed.late_queue <= 4.0, "{skewed:?}");
    // The browser test's case: the engine starts three seconds after the
    // match (still loading) and receives the queued snapshots in its first
    // frame, with the server's clock 9% slow. The client has no
    // rate measurement yet and the queue starts empty.
    let late_start = browser_starting_after(3.0, true, 0.09, Some(0.05));
    eprintln!("RESULT late start {late_start:?}");
    assert_eq!(
        (
            late_start.folded,
            late_start.overflowed,
            late_start.corrections
        ),
        (0, 0, 0),
        "{late_start:?}"
    );
    // Unpaced, a clock 2% fast keeps the queue long until it folds, each
    // fold costing a predicted step.
    let unpaced = browser_like(false, 0.02, Some(0.05));
    assert!(unpaced.folded > 0 && unpaced.corrections > 0, "{unpaced:?}");
    eprintln!(
        "RESULT smooth {smooth:?}\nRESULT clumped {clumped:?}\nRESULT skewed {skewed:?}\nRESULT unpaced {unpaced:?}"
    );
}

#[test]
fn tick_encoded_matches_tick_wire_bytes_including_per_seat_rejections() {
    let mut a = running(arena(2));
    let mut b = running(arena(2));
    for step in 0..4u32 {
        let feed = |session: &mut Session| {
            session.receive(0, conn(0), frame(step + 1));
            if step == 1 {
                // Seat 1 gets a per-seat rejection; seat 2 jumps (shared event).
                session.receive(
                    1,
                    conn(1),
                    InputFrame {
                        seq: 1,
                        action: InputFrame::pulse(0),
                        ..InputFrame::default()
                    },
                );
                session.receive(
                    2,
                    conn(2),
                    InputFrame {
                        seq: 1,
                        jump: true,
                        ..InputFrame::default()
                    },
                );
            }
            if step == 2 {
                session.detach(3, conn(3));
            }
        };
        feed(&mut a);
        feed(&mut b);
        let expected: Vec<(ConnId, Vec<u8>)> = a
            .tick()
            .into_iter()
            .map(|out| match out {
                Out::Send { conn, message } => (conn, message.encode()),
                Out::Close { .. } => panic!("unexpected close"),
            })
            .collect();
        let mut actual = Vec::new();
        b.tick_encoded(|out| match out {
            EncodedOut::Frame { conn, frame } => actual.push((conn, frame)),
            EncodedOut::SharedFrame { conn, frame } => actual.push((conn, frame.to_vec())),
            EncodedOut::Close { .. } => panic!("unexpected close"),
        });
        assert_eq!(actual, expected, "step {step}");
    }
}

#[test]
fn round_clock_expiry_finishes_session_as_time_limit_draw_lingers_and_closes() {
    let limited = arena(1).with_round_limit(4).unwrap();
    let mut session = session_with(limited);
    let out = session.attach(0, conn(0));
    let Out::Send {
        message: ServerMessage::Welcome(welcome),
        ..
    } = &out[0]
    else {
        panic!("{out:?}");
    };
    assert_eq!(welcome.round_ticks, 4);
    session.attach(1, conn(1));
    // Transition Waiting -> Running on tick 0; the round clock has not ticked yet.
    session.tick();
    assert_eq!(session.phase(), Phase::Running);
    assert_eq!(session.arena().remaining_ticks(), 4);
    for expected_tick in 1..=3u64 {
        let out = session.tick();
        assert_eq!(session.phase(), Phase::Running);
        let seen = snapshot(&out, conn(0)).unwrap();
        assert_eq!(seen.tick, expected_tick);
        assert_eq!(seen.result, None);
    }
    // Tick 4 reaches the round limit: both seats receive TimeLimitDraw and Finished event.
    let out = session.tick();
    assert!(matches!(session.phase(), Phase::Finished { .. }));
    assert_eq!(
        session
            .metrics
            .finished(arena_sim::arena::RoundResult::TimeLimitDraw),
        1
    );
    for seat in 0..2 {
        let seen = snapshot(&out, conn(seat)).unwrap();
        assert_eq!(seen.tick, 4);
        assert_eq!(seen.result, Some(WireResult::TimeLimitDraw));
        assert!(seen.events.iter().any(|event| {
            event.tick == 3 && event.event == WireEvent::Finished(WireResult::TimeLimitDraw)
        }));
    }
    // Lingers before closing with MatchOver.
    for _ in 1..LIMITS.linger {
        assert_eq!(session.tick(), vec![]);
    }
    assert_eq!(
        session.tick(),
        vec![
            Out::Close {
                conn: conn(0),
                error: Some(ErrorCode::MatchOver),
            },
            Out::Close {
                conn: conn(1),
                error: Some(ErrorCode::MatchOver),
            },
        ]
    );
    assert!(session.is_ended());
}

#[test]
fn session_enforces_authoritative_casts_interrupts_lockout_and_reconnect_preservation() {
    use arena_protocol::{WireAction, WireInterruptReason, WireSpell};
    use arena_sim::arena::{Combatant, Position};
    use arena_sim::spells::SpellId;

    // A part-spent pool, so the reconnect check below proves it is preserved
    // verbatim rather than merely refilled.
    const POOL: u32 = 70;
    let layout = arena_map::colosseum().layout;
    let mut caster = Combatant::new(Position { x: 0, z: 2_500 }, 0);
    caster.set_resource(arena_sim::classes::Resource::Mana, POOL);
    let fighters = vec![
        caster,
        Combatant::new(Position { x: 0, z: -2_500 }, arena_sim::arena::HALF_TURN),
    ];
    let close = Arena::restore(layout, 0, fighters, None).unwrap();
    let mut session = running(close);

    // Seat 0 starts Rift Bolt; both seats see CastStarted and active_cast in snapshots.
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: 1,
            action: WireAction::Cast {
                spell: WireSpell::named("rift_bolt"),
                target: Some(1),
            },
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    let snap0 = snapshot(&out, conn(0)).unwrap();
    let snap1 = snapshot(&out, conn(1)).unwrap();
    assert_eq!(snap0.hash, snap1.hash);
    // Timed casts charge on completion, so starting spends nothing (rules v6).
    assert_eq!(
        snap0.fighters[0]
            .combatant()
            .resource(arena_sim::classes::Resource::Mana),
        POOL
    );
    assert_eq!(
        snap0.fighters[0].active_cast.unwrap().remaining_ticks,
        SpellId::named("rift_bolt").spell().cast_ticks
    );
    assert!(snap1.events.iter().any(|e| matches!(
        e.event,
        WireEvent::CastStarted {
            actor: 0,
            spell,
            target: Some(1),
            duration_ticks,
        } if spell == WireSpell::named("rift_bolt")
            && duration_ticks == SpellId::named("rift_bolt").spell().cast_ticks
    )));

    // Seat 1 interrupts with Quell; Seat 0 gets locked out.
    session.receive(
        1,
        conn(1),
        InputFrame {
            seq: 1,
            action: WireAction::Cast {
                spell: WireSpell::named("quell"),
                target: Some(0),
            },
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    let snap0 = snapshot(&out, conn(0)).unwrap();
    assert_eq!(snap0.fighters[0].active_cast, None);
    assert_eq!(
        snap0.fighters[0]
            .lockouts
            .0
            .remaining(SpellId::named("rift_bolt").spell().school.unwrap()),
        SpellId::named("quell").spell().interrupt_lockout_ticks() - 1
    );
    assert!(snap0.events.iter().any(|e| {
        e.event
            == WireEvent::CastInterrupted {
                actor: 0,
                spell: WireSpell::named("rift_bolt"),
                reason: WireInterruptReason::Interrupted,
                by: Some(WireInterrupter {
                    actor: 1,
                    spell: WireSpell::named("quell"),
                    lockout_ticks: SpellId::named("quell").spell().interrupt_lockout_ticks(),
                }),
            }
    }));

    // Reconnecting Seat 0 preserves lockout, resource and cooldowns verbatim.
    let reconnect = session.attach(0, 900);
    let restored = snapshot(&reconnect, 900).unwrap();
    assert_eq!(
        restored.fighters[0]
            .lockouts
            .0
            .remaining(SpellId::named("rift_bolt").spell().school.unwrap()),
        SpellId::named("quell").spell().interrupt_lockout_ticks() - 1
    );
    // The interrupted cast spent nothing.
    assert_eq!(
        restored.fighters[0]
            .combatant()
            .resource(arena_sim::classes::Resource::Mana),
        POOL
    );

    // Attempting to cast while locked out returns Silenced to Seat 0 ONLY.
    session.receive(
        0,
        900,
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(1),
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    assert!(
        snapshot(&out, 900)
            .unwrap()
            .events
            .iter()
            .any(|e| e.event == WireEvent::Rejected(WireRejection::Silenced))
    );
    assert!(
        !snapshot(&out, conn(1))
            .unwrap()
            .events
            .iter()
            .any(|e| matches!(e.event, WireEvent::Rejected(_)))
    );
}

#[test]
fn session_enforces_monotonic_bounded_view_tick_for_targeting_lag_comp() {
    use arena_sim::arena::{Combatant, Position, attack_damage, attack_range};
    let layout = arena_map::colosseum().layout;
    // Start fighters at 5,800 mm apart (within Pulse 6,000 mm range).
    let fighters = vec![
        Combatant::new(Position { x: 0, z: 0 }, 0),
        Combatant::new(Position { x: 5_800, z: 0 }, 0),
    ];
    let arena = Arena::restore(layout, 0, fighters, None).unwrap();
    let mut session = Session::new(arena, 1, Limits::default(), Arc::default());
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    // Transition Waiting -> Running.
    session.tick();
    // Tick 1: record in-range position (5,800 mm) in Arena history.
    session.tick();
    assert_eq!(session.arena().tick(), 1);

    // Seat 1 flees +X for 3 ticks (5,800 -> 6,040 -> 6,280 -> 6,520 mm).
    for seq in 1..=3u32 {
        session.receive(
            1,
            conn(1),
            InputFrame {
                seq,
                movement: [1000, 0],
                ..InputFrame::default()
            },
        );
        session.tick();
    }
    assert_eq!(session.arena().tick(), 4);
    assert_eq!(session.arena().fighters()[1].position.x, 6_520);

    // 1. Future view_tick (u64::MAX) clamps to post_tick (zero rewind) -> OutOfRange!
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(1),
            view_tick: u64::MAX,
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    assert!(
        snapshot(&out, conn(0))
            .unwrap()
            .events
            .iter()
            .any(|e| e.event == WireEvent::Rejected(WireRejection::OutOfRange))
    );

    // 2. Monotonic clamp: because seat 0 already claimed view_tick >= 5, attempting to
    // shop backwards to tick 1 must NOT grant rewind -> still OutOfRange!
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: 2,
            action: InputFrame::pulse(1),
            view_tick: 1,
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    assert!(
        snapshot(&out, conn(0))
            .unwrap()
            .events
            .iter()
            .any(|e| e.event == WireEvent::Rejected(WireRejection::OutOfRange))
    );

    // 3. Reconnecting must NOT reset monotonic max_view_tick.
    session.attach(0, 777);
    session.receive(
        0,
        777,
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(1),
            view_tick: 1,
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    assert!(
        snapshot(&out, 777)
            .unwrap()
            .events
            .iter()
            .any(|e| e.event == WireEvent::Rejected(WireRejection::OutOfRange))
    );

    // 4. Honest lagged client (fresh session) reporting view_tick = 1 (when target
    // was at 5,800 mm) hits cleanly within the 6-tick cap!
    let fighters = vec![
        Combatant::new(Position { x: 0, z: 0 }, 0),
        Combatant::new(Position { x: 5_800, z: 0 }, 0),
    ];
    let arena = Arena::restore(arena_map::colosseum().layout, 0, fighters, None).unwrap();
    let mut honest = Session::new(arena, 1, Limits::default(), Arc::default());
    honest.attach(0, conn(0));
    honest.attach(1, conn(1));
    honest.tick(); // Waiting -> Running
    honest.tick(); // Tick 1 records 5,800 mm
    for seq in 1..=3u32 {
        honest.receive(
            1,
            conn(1),
            InputFrame {
                seq,
                movement: [1000, 0],
                ..InputFrame::default()
            },
        );
        honest.tick();
    }
    assert!(honest.arena().fighters()[1].position.x > attack_range());
    honest.receive(
        0,
        conn(0),
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(1),
            view_tick: 1,
            ..InputFrame::default()
        },
    );
    let out = honest.tick();
    let snap0 = snapshot(&out, conn(0)).unwrap();
    assert!(snap0.events.iter().any(|e| matches!(
        e.event,
        WireEvent::Hit {
            actor: 0,
            target: 1,
            damage,
            ..
        } if damage == attack_damage()
    )));
}

#[test]
fn session_view_tick_zero_cap_and_backlog_folding_preserve_lag_comp_boundaries() {
    use arena_sim::arena::{Combatant, MAX_LAG_COMP_TICKS, Position, attack_damage};
    let layout = arena_map::colosseum().layout;

    // 1. view_tick == 0 yields 0 rewind without modifying max_view_tick, so a
    // subsequent honest view_tick still works; fleeing past MAX_LAG_COMP_TICKS
    // is strictly rejected even with view_tick = 1.
    let fighters = vec![
        Combatant::new(Position { x: 0, z: 0 }, 0),
        Combatant::new(Position { x: 5_800, z: 0 }, 0),
    ];
    let arena = Arena::restore(layout.clone(), 0, fighters, None).unwrap();
    let mut session = Session::new(arena, 1, Limits::default(), Arc::default());
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    session.tick(); // Waiting -> Running
    session.tick(); // tick 1 records 5,800 mm
    for seq in 1..=2u32 {
        session.receive(
            1,
            conn(1),
            InputFrame {
                seq,
                movement: [1000, 0],
                ..InputFrame::default()
            },
        );
        session.tick();
    }
    // At tick 3, target is at 6,280 mm (out of 6,000 mm range).
    // view_tick = 0 must reject OutOfRange without poisoning max_view_tick.
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(1),
            view_tick: 0,
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    assert!(
        snapshot(&out, conn(0))
            .unwrap()
            .events
            .iter()
            .any(|e| e.event == WireEvent::Rejected(WireRejection::OutOfRange))
    );
    // Honest view_tick = 1 on the next tick (rewind = 5 - 1 = 4 <= 6) still hits!
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: 2,
            action: InputFrame::pulse(1),
            view_tick: 1,
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    assert!(snapshot(&out, conn(0)).unwrap().events.iter().any(|e| {
        matches!(
            e.event,
            WireEvent::Hit {
                actor: 0,
                target: 1,
                damage,
                ..
            } if damage == attack_damage()
        )
    }));

    // Advance past MAX_LAG_COMP_TICKS + 2 ticks and reset Pulse cooldown so we test the cap.
    for _ in 0..(arena_sim::spells::SpellId::named("pulse")
        .spell()
        .cooldown_ticks
        + u32::from(MAX_LAG_COMP_TICKS))
    {
        session.tick();
    }
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: 3,
            action: InputFrame::pulse(1),
            view_tick: 1,
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    assert!(
        snapshot(&out, conn(0))
            .unwrap()
            .events
            .iter()
            .any(|e| e.event == WireEvent::Rejected(WireRejection::OutOfRange))
    );

    // 2. Backlog folding: when [Cast(Pulse, view_tick=1), None(view_tick=post_tick)]
    // fold into one tick after FOLD_AFTER ticks over MAX_BACKLOG, the cast keeps
    // its originating frame's rewind_ticks and still lands!
    let fighters = vec![
        Combatant::new(Position { x: 0, z: 0 }, 0),
        Combatant::new(Position { x: 5_800, z: 0 }, 0),
    ];
    let arena = Arena::restore(layout, 0, fighters, None).unwrap();
    let mut folding = Session::new(arena, 1, Limits::default(), Arc::default());
    folding.attach(0, conn(0));
    folding.attach(1, conn(1));
    folding.tick(); // Waiting -> Running
    // Keep seat 0's queue above MAX_BACKLOG for FOLD_AFTER - 1 ticks so the next tick folds.
    let mut seq0 = 0u32;
    for _ in 0..=(MAX_BACKLOG + 1) {
        seq0 += 1;
        folding.receive(
            0,
            conn(0),
            InputFrame {
                seq: seq0,
                ..InputFrame::default()
            },
        );
    }
    for _ in 0..FOLD_AFTER {
        folding.tick();
        seq0 += 1;
        folding.receive(
            0,
            conn(0),
            InputFrame {
                seq: seq0,
                ..InputFrame::default()
            },
        );
    }
    let in_range_tick = folding.arena().tick();
    // Now move enemy out of range over 2 ticks while keeping seat 0's backlog full,
    // and enqueue a Cast with view_tick = in_range_tick followed by a None frame
    // with view_tick = in_range_tick + 2 that will fold together with it.
    for seq1 in 1..=2u32 {
        folding.receive(
            1,
            conn(1),
            InputFrame {
                seq: seq1,
                movement: [1000, 0],
                ..InputFrame::default()
            },
        );
        // Drain one tick and push an extra frame to trigger folding on tick 2.
        folding.tick();
        seq0 += 1;
        folding.receive(
            0,
            conn(0),
            InputFrame {
                seq: seq0,
                ..InputFrame::default()
            },
        );
    }
    assert!(folding.arena().fighters()[1].position.x > arena_sim::arena::attack_range());
    // Clear existing idle frames and set up exact fold: 2 frames to fold + MAX_BACKLOG trailing.
    let drain = folding.seats[0].pending.len();
    for _ in 0..drain {
        folding.seats[0].pending.pop_front();
    }
    folding.seats[0].over_backlog_since = Some(folding.clock.saturating_sub(FOLD_AFTER));
    seq0 += 1;
    folding.receive(
        0,
        conn(0),
        InputFrame {
            seq: seq0,
            action: InputFrame::pulse(1),
            view_tick: in_range_tick,
            ..InputFrame::default()
        },
    );
    seq0 += 1;
    folding.receive(
        0,
        conn(0),
        InputFrame {
            seq: seq0,
            action: WireAction::None,
            view_tick: folding.arena().tick() + 1,
            ..InputFrame::default()
        },
    );
    for _ in 0..MAX_BACKLOG {
        seq0 += 1;
        folding.receive(
            0,
            conn(0),
            InputFrame {
                seq: seq0,
                ..InputFrame::default()
            },
        );
    }
    let out = folding.tick();
    assert!(snapshot(&out, conn(0)).unwrap().events.iter().any(|e| {
        matches!(
            e.event,
            WireEvent::Hit {
                actor: 0,
                target: 1,
                damage,
                ..
            } if damage == attack_damage()
        )
    }));
}

#[test]
fn scoreboard_tracks_damage_effective_healing_killing_blows_and_reconnects() {
    use arena_protocol::WireSpell;
    use arena_sim::arena::{Combatant, Position};
    use arena_sim::spells::SpellId;

    let layout = arena_map::colosseum().layout;
    let fighters = vec![
        Combatant::new(Position { x: 0, z: 0 }, 0),
        Combatant::new(Position { x: 3_000, z: 0 }, 0),
    ];
    let restored = Arena::restore(layout, 0, fighters, None).unwrap();
    let mut session = running(restored);
    let mut seq = [0u32; 2];

    let mut observed_damage_done = [0u32; 2];
    let mut observed_damage_taken = [0u32; 2];
    let mut observed_healing_done = [0u32; 2];
    let mut observed_healing_received = [0u32; 2];

    let observe = |out: &[Out],
                   dmg_done: &mut [u32; 2],
                   dmg_taken: &mut [u32; 2],
                   heal_done: &mut [u32; 2],
                   heal_recv: &mut [u32; 2]| {
        let snap = snapshot(out, conn(0))
            .or_else(|| snapshot(out, conn(1)))
            .or_else(|| {
                out.iter().find_map(|o| match o {
                    Out::Send {
                        message: ServerMessage::Snapshot(s),
                        ..
                    } => Some(s),
                    _ => None,
                })
            })
            .unwrap();
        if snap.result.is_none() {
            assert_eq!(snap.scoreboard, None, "running snapshots omit scoreboard");
        }
        for tick_event in &snap.events {
            match tick_event.event {
                WireEvent::Hit {
                    actor,
                    target,
                    damage,
                    ..
                } => {
                    dmg_done[usize::from(actor)] += damage;
                    dmg_taken[usize::from(target)] += damage;
                }
                WireEvent::Healed {
                    actor,
                    target,
                    amount,
                    ..
                } => {
                    heal_done[usize::from(actor)] += amount;
                    heal_recv[usize::from(target)] += amount;
                }
                _ => {}
            }
        }
    };

    // Seat 0 hits seat 1 with Pulse (a share of the pool read from the data).
    seq[0] += 1;
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: seq[0],
            action: InputFrame::pulse(1),
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    observe(
        &out,
        &mut observed_damage_done,
        &mut observed_damage_taken,
        &mut observed_healing_done,
        &mut observed_healing_received,
    );

    // Seat 1 casts Mend on self (30 heal, capped to 25 missing HP -> effective 25!).
    // Also seat 0 casts Mend on self at full HP (100 HP -> 0 effective healing!).
    seq[1] += 1;
    session.receive(
        1,
        conn(1),
        InputFrame {
            seq: seq[1],
            action: WireAction::Cast {
                spell: WireSpell::named("mend"),
                target: Some(1),
            },
            ..InputFrame::default()
        },
    );
    // 1 tick to start the timed cast in Phase 4b, plus SpellId::named("mend").spell().cast_ticks in Phase 4a to complete.
    for _ in 0..=SpellId::named("mend").spell().cast_ticks {
        let out = session.tick();
        observe(
            &out,
            &mut observed_damage_done,
            &mut observed_damage_taken,
            &mut observed_healing_done,
            &mut observed_healing_received,
        );
    }
    // Mend heals more than a Pulse took, so only the Pulse's worth counts.
    assert!(SpellId::named("mend").spell().heal() > attack_damage());
    assert_eq!(
        session.arena().fighters()[1].health,
        max_health(arena_sim::classes::Class::DEFAULT)
    );
    assert_eq!(
        observed_healing_done[1],
        attack_damage(),
        "overheal is excluded"
    );

    // Seat 0 casts Mend at full health (0 effective healing).
    seq[0] += 1;
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: seq[0],
            action: WireAction::Cast {
                spell: WireSpell::named("mend"),
                target: Some(0),
            },
            ..InputFrame::default()
        },
    );
    for _ in 0..=SpellId::named("mend").spell().cast_ticks {
        let out = session.tick();
        observe(
            &out,
            &mut observed_damage_done,
            &mut observed_damage_taken,
            &mut observed_healing_done,
            &mut observed_healing_received,
        );
    }
    assert_eq!(observed_healing_done[0], 0);

    // Seat 0 disconnects and reconnects on a new connection id: accumulated stats survive!
    session.detach(0, conn(0));
    let reconnect_conn = 777;
    let attach_out = session.attach(0, reconnect_conn);
    assert_eq!(
        snapshot(&attach_out, reconnect_conn).unwrap().scoreboard,
        None
    );
    seq[0] = 0;

    // Seat 1 hits seat 0 once and seat 0 finishes seat 1 with as many
    // Pulses as its whole pool takes.
    let pulses = max_health(arena_sim::classes::Class::DEFAULT) / attack_damage();
    assert_eq!(
        pulses * attack_damage(),
        max_health(arena_sim::classes::Class::DEFAULT)
    );
    seq[1] += 1;
    session.receive(
        1,
        conn(1),
        InputFrame {
            seq: seq[1],
            action: InputFrame::pulse(0),
            ..InputFrame::default()
        },
    );
    let mut final_out = Vec::new();
    for round in 0..pulses {
        seq[0] += 1;
        session.receive(
            0,
            reconnect_conn,
            InputFrame {
                seq: seq[0],
                action: InputFrame::pulse(1),
                ..InputFrame::default()
            },
        );
        let out = session.tick();
        observe(
            &out,
            &mut observed_damage_done,
            &mut observed_damage_taken,
            &mut observed_healing_done,
            &mut observed_healing_received,
        );
        if round == pulses - 1 {
            final_out = out;
            break;
        }
        for _ in 0..attack_cooldown() {
            let out = session.tick();
            observe(
                &out,
                &mut observed_damage_done,
                &mut observed_damage_taken,
                &mut observed_healing_done,
                &mut observed_healing_received,
            );
        }
    }

    let s0 = snapshot(&final_out, reconnect_conn).unwrap();
    let s1 = snapshot(&final_out, conn(1)).unwrap();
    assert_eq!(
        s0.scoreboard, s1.scoreboard,
        "every seat sees identical totals"
    );
    let board = s0
        .scoreboard
        .as_ref()
        .expect("final snapshot carries scoreboard");
    assert_eq!(
        board,
        &vec![
            FighterScore {
                damage_done: (pulses + 1) * attack_damage(),
                damage_taken: attack_damage(),
                healing_done: 0,
                healing_received: 0,
                killing_blows: 1,
            },
            FighterScore {
                damage_done: attack_damage(),
                damage_taken: (pulses + 1) * attack_damage(),
                healing_done: attack_damage(),
                healing_received: attack_damage(),
                killing_blows: 0,
            },
        ]
    );
    for seat in 0..2 {
        assert_eq!(board[seat].damage_done, observed_damage_done[seat]);
        assert_eq!(board[seat].damage_taken, observed_damage_taken[seat]);
        assert_eq!(board[seat].healing_done, observed_healing_done[seat]);
        assert_eq!(
            board[seat].healing_received,
            observed_healing_received[seat]
        );
    }
}

#[test]
fn killing_blows_handle_simultaneous_team_kills_overkill_mutual_draws_and_time_limit() {
    use arena_sim::arena::{Combatant, Position};

    let layout = arena_map::colosseum().layout;

    // 1. 2v2 combined lethal hits: enemy 1 has 1.6 Pulses of health; seat 0 and seat 2
    // both hit on the same tick. Seat 2 brings the rest to 0 and gets the single KB.
    let hit = attack_damage();
    let mut fighters = vec![
        Combatant::new(Position { x: 0, z: 0 }, 0),
        Combatant::new(Position { x: 2_000, z: 0 }, 0),
        Combatant::new(Position { x: 4_000, z: 0 }, 0),
        Combatant::new(Position { x: 20_000, z: 0 }, 0),
    ];
    fighters[1].health = hit * 8 / 5;
    fighters[3].health = 0;
    let mut combined = running(Arena::restore(layout.clone(), 0, fighters, None).unwrap());
    for seat in [0, 2] {
        combined.receive(
            seat,
            conn(seat),
            InputFrame {
                seq: 1,
                action: InputFrame::pulse(1),
                ..InputFrame::default()
            },
        );
    }
    let out = combined.tick();
    let board = snapshot(&out, conn(0))
        .unwrap()
        .scoreboard
        .as_ref()
        .unwrap();
    assert_eq!(board[0].killing_blows, 0);
    assert_eq!(board[2].killing_blows, 1);
    assert_eq!(board[0].damage_done, hit);
    assert_eq!(board[2].damage_done, hit);
    assert_eq!(board[1].damage_taken, 2 * hit);
    assert_eq!(board.iter().map(|s| s.killing_blows).sum::<u16>(), 1);

    // 2. Simultaneous overkill hits: enemy 1 has less than a Pulse; both seats hit.
    // Exactly one KB is credited (no double-counting a single death).
    let mut fighters = vec![
        Combatant::new(Position { x: 0, z: 0 }, 0),
        Combatant::new(Position { x: 2_000, z: 0 }, 0),
        Combatant::new(Position { x: 4_000, z: 0 }, 0),
        Combatant::new(Position { x: 20_000, z: 0 }, 0),
    ];
    fighters[1].health = hit * 4 / 5;
    fighters[3].health = 0;
    let mut overkill = running(Arena::restore(layout.clone(), 0, fighters, None).unwrap());
    for seat in [0, 2] {
        overkill.receive(
            seat,
            conn(seat),
            InputFrame {
                seq: 1,
                action: InputFrame::pulse(1),
                ..InputFrame::default()
            },
        );
    }
    let out = overkill.tick();
    let board = snapshot(&out, conn(0))
        .unwrap()
        .scoreboard
        .as_ref()
        .unwrap();
    assert_eq!(board[0].killing_blows, 1);
    assert_eq!(board[2].killing_blows, 0);
    assert_eq!(board.iter().map(|s| s.killing_blows).sum::<u16>(), 1);

    // 3. 1v1 mutual elimination draw: both fighters at one Pulse strike each other on the same tick.
    let mut fighters = vec![
        Combatant::new(Position { x: 0, z: 0 }, 0),
        Combatant::new(Position { x: 2_000, z: 0 }, 0),
    ];
    fighters[0].health = hit;
    fighters[1].health = hit;
    let mut mutual = running(Arena::restore(layout.clone(), 0, fighters, None).unwrap());
    mutual.receive(
        0,
        conn(0),
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(1),
            ..InputFrame::default()
        },
    );
    mutual.receive(
        1,
        conn(1),
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(0),
            ..InputFrame::default()
        },
    );
    let out = mutual.tick();
    let snap = snapshot(&out, conn(0)).unwrap();
    assert_eq!(snap.result, Some(WireResult::Draw));
    let board = snap.scoreboard.as_ref().unwrap();
    assert_eq!((board[0].killing_blows, board[1].killing_blows), (1, 1));

    // 4. Time-limit draw with zero combat still delivers an all-zero scoreboard.
    let timed = Arena::practice(layout.clone(), 1)
        .unwrap()
        .with_round_limit(2)
        .unwrap();
    let mut session = running(timed);
    assert_eq!(snapshot(&session.tick(), conn(0)).unwrap().scoreboard, None);
    let out = session.tick();
    let snap = snapshot(&out, conn(0)).unwrap();
    assert_eq!(snap.result, Some(WireResult::TimeLimitDraw));
    assert_eq!(snap.scoreboard, Some(vec![FighterScore::default(); 2]));

    // 5. Teammate healing (`actor != target`) credits `healing_done` to the caster (seat 0)
    // and `healing_received` to the recipient (seat 2) without swapping or duplicating.
    let mut fighters = vec![
        Combatant::new(Position { x: 0, z: 0 }, 0),
        Combatant::new(Position { x: 2_000, z: 0 }, 0),
        Combatant::new(Position { x: 4_000, z: 0 }, 0),
        Combatant::new(Position { x: 20_000, z: 0 }, 0),
    ];
    let mend = arena_sim::spells::SpellId::named("mend").spell().heal();
    let wounded = max_health(arena_sim::classes::Class::DEFAULT) * 3 / 5;
    assert!(
        wounded + mend <= max_health(arena_sim::classes::Class::DEFAULT),
        "the whole Mend lands"
    );
    // Still one hit from falling after what it regains meanwhile.
    fighters[1].health = 1;
    fighters[2].health = wounded;
    fighters[3].health = 0;
    let mut team_heal = running(Arena::restore(layout, 0, fighters, None).unwrap());
    team_heal.receive(
        0,
        conn(0),
        InputFrame {
            seq: 1,
            action: WireAction::Cast {
                spell: arena_protocol::WireSpell::named("mend"),
                target: Some(2),
            },
            ..InputFrame::default()
        },
    );
    for _ in 0..=arena_sim::spells::SpellId::named("mend").spell().cast_ticks {
        team_heal.tick();
    }
    // At least: at rest it also regains health by itself (ADR 0191), which
    // the scoreboard below does not credit.
    assert!(team_heal.arena().fighters()[2].health >= wounded + mend);
    // Seat 2 finishes enemy 1 to end the match and inspect the final scoreboard.
    team_heal.receive(
        2,
        conn(2),
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(1),
            ..InputFrame::default()
        },
    );
    let out = team_heal.tick();
    let board = snapshot(&out, conn(0))
        .unwrap()
        .scoreboard
        .as_ref()
        .unwrap();
    assert_eq!(
        (board[0].healing_done, board[0].healing_received),
        (mend, 0),
        "healer gets healing_done only"
    );
    assert_eq!(
        (board[2].healing_done, board[2].healing_received),
        (0, mend),
        "recipient gets healing_received only"
    );
    assert_eq!(board[2].killing_blows, 1);
}

#[test]
fn tick_encoded_matches_tick_bytes_on_finished_scoreboard_with_and_without_rejections() {
    for with_rejection in [false, true] {
        let mut plain = running(one_hit_from_victory());
        let mut encoded = running(one_hit_from_victory());
        for s in [&mut plain, &mut encoded] {
            s.receive(
                0,
                conn(0),
                InputFrame {
                    seq: 1,
                    action: InputFrame::pulse(1),
                    ..InputFrame::default()
                },
            );
            if with_rejection {
                // Seat 1 attempts an invalid movement axis so seat 1 gets a private rejection
                // on the exact final tick while seat 0 does not.
                s.receive(
                    1,
                    conn(1),
                    InputFrame {
                        seq: 1,
                        movement: [2_000, 0],
                        ..InputFrame::default()
                    },
                );
            }
        }
        let plain_frames: Vec<(ConnId, Vec<u8>)> = plain
            .tick()
            .into_iter()
            .filter_map(|out| match out {
                Out::Send { conn, message } => Some((conn, message.encode())),
                Out::Close { .. } => None,
            })
            .collect();
        let mut fast_frames = Vec::new();
        encoded.tick_encoded(|out| {
            if let EncodedOut::Frame { conn, frame } = out {
                fast_frames.push((conn, frame));
            }
        });
        assert_eq!(fast_frames, plain_frames, "with_rejection={with_rejection}");
        for (_, frame) in &fast_frames {
            let Ok(ServerMessage::Snapshot(snap)) = ServerMessage::decode(frame) else {
                panic!("expected decodable final snapshot");
            };
            assert!(snap.result.is_some());
            assert_eq!(snap.scoreboard.as_ref().map(Vec::len), Some(2));
        }
    }
}

#[test]
fn session_locks_first_appearance_per_seat_and_relays_to_connected_players() {
    use arena_protocol::WireAppearance;

    let look = |body: &str, hair: &str| WireAppearance {
        ancestry: "human".into(),
        body: body.into(),
        skin_tone: "natural".into(),
        hair_color: hair.into(),
        facial_hair_color: hair.into(),
        brow_color: hair.into(),
        eyes: "brown".into(),
        build: 20,
        muscle: 0,
        groups: vec![("hair".into(), "Hair_Buns".into())],
        variants: vec![],
    };
    let mut session = session_with(arena(1));
    let look0 = look("female", "auburn");
    let look1 = look("male", "black");

    let out0 = session.attach_with_appearance(0, conn(0), Some(look0.clone()));
    assert!(out0.iter().any(|item| matches!(
        item,
        Out::Send {
            conn: c,
            message: ServerMessage::Appearances(looks),
        } if *c == conn(0) && looks == &vec![Some(look0.clone()), None]
    )));

    let out1 = session.attach_with_appearance(1, conn(1), Some(look1.clone()));
    for seat_conn in [conn(0), conn(1)] {
        assert!(out1.iter().any(|item| matches!(
            item,
            Out::Send {
                conn: c,
                message: ServerMessage::Appearances(looks),
            } if *c == seat_conn && looks == &vec![Some(look0.clone()), Some(look1.clone())]
        )));
    }

    // Reconnecting with a different appearance does not replace the locked look.
    let rejoin = session.attach_with_appearance(0, 999, Some(look("male", "violet")));
    assert_eq!(
        session.appearances(),
        vec![Some(look0.clone()), Some(look1.clone())]
    );
    assert!(rejoin.iter().any(|item| matches!(
        item,
        Out::Send {
            conn: 999,
            message: ServerMessage::Appearances(looks),
        } if looks == &vec![Some(look0.clone()), Some(look1.clone())]
    )));

    // Joining first with None also locks None for the match (cannot inject a look on reconnect).
    let mut none_first = session_with(arena(1));
    none_first.attach_with_appearance(0, conn(0), None);
    none_first.attach_with_appearance(0, 888, Some(look0));
    assert_eq!(none_first.appearances(), vec![None, None]);
}

#[test]
fn session_spectators_enforce_anti_ghosting_delay_cap_privacy_and_finish_drain() {
    let limits = Limits {
        spectator_delay: 5,
        max_spectators: 2,
        linger: 3,
        ..Limits::default()
    };
    let short = arena(1).with_round_limit(6).unwrap();
    let mut session = Session::new(short, 1, limits, Arc::default());

    // Two spectators join while Waiting: never start the match before players arrive!
    let w1 = session.attach_spectator(10, 501);
    assert!(w1.iter().any(|item| matches!(
        item,
        Out::Send {
            conn: 501,
            message: ServerMessage::Welcome(Welcome {
                spectator: true,
                actor: 0,
                ..
            }),
        }
    )));
    session.tick();
    assert_eq!(session.phase(), Phase::Waiting);

    // Second spectator fits cap; third is refused with MatchFull; reconnecting with
    // the same player id replaces the old connection instead of hitting the cap.
    assert!(
        session
            .attach_spectator(20, 502)
            .iter()
            .any(|item| matches!(
                item,
                Out::Send {
                    conn: 502,
                    message: ServerMessage::Welcome(_)
                }
            ))
    );
    assert_eq!(
        session.attach_spectator(30, 503),
        vec![Out::Close {
            conn: 503,
            error: Some(ErrorCode::MatchFull),
        }]
    );
    let replaced = session.attach_spectator(20, 504);
    assert!(replaced.contains(&Out::Close {
        conn: 502,
        error: Some(ErrorCode::Replaced),
    }));
    assert_eq!(session.spectator_count(), 2);

    // Players join and transition Waiting -> Running.
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    session.tick();
    assert_eq!(session.phase(), Phase::Running);

    // Tick 1..5: players get live ticks 1..5; spectators get NOTHING yet (5-tick delay)!
    // Also trigger a private rejection on seat 0 on tick 1.
    session.receive(
        0,
        conn(0),
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(1),
            ..InputFrame::default()
        },
    );
    for expected_live in 1..=5u64 {
        let out = session.tick();
        assert_eq!(snapshot(&out, conn(0)).unwrap().tick, expected_live);
        assert!(
            snapshot(&out, 501).is_none(),
            "spectator must not receive live tick {expected_live} before delay expires"
        );
    }

    // Reconnecting mid-match must NEVER leak live ticks 1..5 (at most tick 0).
    let mid_reconnect = session.attach_spectator(10, 505);
    assert!(
        snapshot(&mid_reconnect, 505).is_none_or(|snap| snap.tick == 0),
        "mid-match spectator reconnect must not leak un-delayed live snapshot"
    );

    // Tick 6: round hits 6-tick time limit (Finished) for players; spectator receives tick 1
    // (6 - 5 = 1), with ZERO private Rejected events!
    let out = session.tick();
    assert!(matches!(session.phase(), Phase::Finished { .. }));
    let live_final = snapshot(&out, conn(0)).unwrap();
    assert_eq!(live_final.tick, 6);
    assert!(live_final.result.is_some());
    let spec_first = snapshot(&out, 505).unwrap();
    assert_eq!(spec_first.tick, 1);
    assert!(
        !spec_first
            .events
            .iter()
            .any(|e| matches!(e.event, WireEvent::Rejected(_))),
        "private Rejected event must never reach spectators"
    );

    // Subsequent finish ticks: players close after linger (3 ticks), while spectators
    // keep draining buffered delayed ticks 2..=6 (including final result & scoreboard)
    // before closing with MatchOver!
    let mut seats_closed = false;
    let mut spec_saw_final = false;
    let mut spec_closed = false;
    for _ in 0..12 {
        let out = session.tick();
        if out.iter().any(|item| {
            matches!(
                item,
                Out::Close {
                    conn: c,
                    error: Some(ErrorCode::MatchOver)
                } if *c == conn(0)
            )
        }) {
            seats_closed = true;
        }
        if let Some(snap) = snapshot(&out, 505)
            && snap.result.is_some()
        {
            assert_eq!(snap.tick, 6);
            assert!(snap.scoreboard.is_some());
            spec_saw_final = true;
        }
        if out.iter().any(|item| {
            matches!(
                item,
                Out::Close {
                    conn: 505,
                    error: Some(ErrorCode::MatchOver)
                }
            )
        }) {
            spec_closed = true;
            break;
        }
    }
    assert!(seats_closed, "seated players closed after normal linger");
    assert!(
        spec_saw_final,
        "spectators received delayed final result and scoreboard"
    );
    assert!(
        spec_closed,
        "spectators closed cleanly with MatchOver after drain"
    );
    assert!(session.is_ended());
}

#[test]
fn session_spectator_tick_encoded_drains_when_empty_refuses_stale_finished_and_handles_zero_linger()
{
    // 1. `tick_encoded` continues draining `spectator_queue` when all seats and spectators
    // temporarily disconnect, preventing burst overflows when a spectator reconnects.
    let limits = Limits {
        spectator_delay: 3,
        max_spectators: 2,
        linger: 3,
        grace: 30,
        ..Limits::default()
    };
    let mut session = Session::new(arena(1), 1, limits, Arc::default());
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    session.attach_spectator(10, 501);
    for _ in 0..4 {
        session.tick_encoded(|_| {});
    }
    session.detach(0, conn(0));
    session.detach(1, conn(1));
    session.detach_spectator(501);
    for _ in 0..5 {
        session.tick_encoded(|_| {});
    }
    let _ = session.attach_spectator(10, 502);
    let mut frames_on_next_tick = 0usize;
    session.tick_encoded(|item| {
        if matches!(item, EncodedOut::SharedFrame { conn: 502, .. }) {
            frames_on_next_tick += 1;
        }
    });
    assert!(
        frames_on_next_tick <= 1,
        "stale delayed entries must expire while empty, got {frames_on_next_tick}"
    );

    // 2. Stale `last_spectator_snapshot` (result: None) must NOT allow attaching during
    // `Phase::Finished` when no final result/scoreboard is queued.
    let short_limits = Limits {
        spectator_delay: 2,
        max_spectators: 2,
        linger: 4,
        ..Limits::default()
    };
    let short = arena(1).with_round_limit(6).unwrap();
    let mut stale_session = Session::new(short, 1, short_limits, Arc::default());
    stale_session.attach(0, conn(0));
    stale_session.attach(1, conn(1));
    stale_session.attach_spectator(10, 501);
    for _ in 0..4 {
        stale_session.tick();
    }
    stale_session.detach_spectator(501);
    for _ in 0..5 {
        stale_session.tick();
    }
    let late = stale_session.attach_spectator(11, 503);
    assert!(
        matches!(
            late.as_slice(),
            [Out::Close {
                conn: 503,
                error: Some(ErrorCode::MatchOver)
            }]
        ),
        "stale non-finished snapshot must not admit new spectators after finish: {late:?}"
    );

    // 3. `linger == 0` with `spectator_delay > 0` still delivers the final result & scoreboard
    // before closing spectators with `MatchOver`.
    let zero_linger = Limits {
        spectator_delay: 3,
        max_spectators: 2,
        linger: 0,
        ..Limits::default()
    };
    let short_zero = arena(1).with_round_limit(3).unwrap();
    let mut zsession = Session::new(short_zero, 1, zero_linger, Arc::default());
    zsession.attach(0, conn(0));
    zsession.attach(1, conn(1));
    zsession.attach_spectator(10, 501);
    let mut saw_final_board = false;
    let mut saw_close = false;
    for _ in 0..10 {
        let out = zsession.tick();
        if let Some(snap) = snapshot(&out, 501)
            && snap.result == Some(WireResult::TimeLimitDraw)
            && snap.scoreboard.is_some()
        {
            saw_final_board = true;
        }
        if out.iter().any(|item| {
            matches!(
                item,
                Out::Close {
                    conn: 501,
                    error: Some(ErrorCode::MatchOver)
                }
            )
        }) {
            saw_close = true;
            break;
        }
    }
    assert!(
        saw_final_board,
        "final scoreboard delivered even with linger == 0"
    );
    assert!(
        saw_close,
        "spectator closed with MatchOver after final delivery"
    );

    // 4. Default spectator delay is 0 (live/real-time): snapshots deliver on the same tick
    // and mid-match joins immediately receive the current live tick.
    assert_eq!(Limits::default().spectator_delay, 0);
    let mut live_session = Session::new(arena(1), 1, Limits::default(), Arc::default());
    live_session.attach(0, conn(0));
    live_session.attach(1, conn(1));
    live_session.tick(); // Waiting -> Running (tick 0)
    live_session.tick(); // tick 1
    let mid = live_session.attach_spectator(42, 601);
    assert!(mid.iter().any(|item| matches!(
        item,
        Out::Send {
            conn: 601,
            message: ServerMessage::Welcome(Welcome {
                spectator: true,
                tick: 1,
                ..
            })
        }
    )));
    assert_eq!(snapshot(&mid, 601).unwrap().tick, 1);
    let next = live_session.tick();
    assert_eq!(snapshot(&next, 601).unwrap().tick, 2);
}

#[test]
fn idle_seats_keep_regenerating_on_the_servers_clock() {
    use arena_sim::arena::{Combatant, Position};

    // Online play never depends on a client's frames: a seat whose browser
    // tab is hidden sends nothing, yet its pool refills with the server's
    // ticks (ADR 0051 contrasts this with practice mode).
    let layout = arena_map::colosseum().layout;
    let mut idle = Combatant::new(Position { x: 0, z: 2_500 }, 0);
    idle.set_resource(arena_sim::classes::Resource::Mana, 40);
    let fighters = vec![
        idle,
        Combatant::new(Position { x: 0, z: -2_500 }, arena_sim::arena::HALF_TURN),
    ];
    let mut session = running(Arena::restore(layout, 0, fighters, None).unwrap());
    let start = session.arena.tick();
    let start_resource = session.arena.fighters()[0].resource(arena_sim::classes::Resource::Mana);
    let regen = arena_sim::spells::class_kit(arena_sim::classes::Class::DEFAULT)
        .resource(arena_sim::classes::Resource::Mana)
        .and_then(|kit| kit.regen)
        .expect("arena resource regenerates");
    let ticks = 30 * regen.every_ticks;
    let mut last = None;
    for _ in 0..ticks {
        last = snapshot(&session.tick(), conn(0)).cloned().or(last);
    }
    assert_eq!(session.arena.tick(), start + ticks);
    let expected = start_resource + 30 * regen.amount;
    assert_eq!(
        session.arena.fighters()[0].resource(arena_sim::classes::Resource::Mana),
        expected
    );
    assert_eq!(
        last.unwrap().fighters[0]
            .combatant()
            .resource(arena_sim::classes::Resource::Mana),
        expected
    );
}

fn countdowns(out: &[Out]) -> Vec<(ConnId, u16)> {
    out.iter()
        .filter_map(|out| match out {
            Out::Send {
                conn,
                message: ServerMessage::Countdown { ticks },
            } => Some((*conn, *ticks)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_full_match_counts_down_before_the_rules_advance() {
    let mut session = Session::new(
        arena(1),
        42,
        Limits {
            countdown: 4,
            ..LIMITS
        },
        Arc::default(),
    );
    session.attach(0, conn(0));
    // Not everyone is in: no countdown yet.
    assert!(countdowns(&session.tick()).is_empty());
    session.attach(1, conn(1));
    // Everyone is in: both are told, once.
    let out = session.tick();
    assert_eq!(countdowns(&out), vec![(conn(0), 4), (conn(1), 4)]);
    assert_eq!(session.phase(), Phase::Waiting);
    // Held: inputs never act and snapshots stay at tick 0.
    session.receive(0, conn(0), frame(1));
    let out = session.tick();
    assert!(countdowns(&out).is_empty());
    assert_eq!(snapshot(&out, conn(0)).unwrap().tick, 0);
    assert_eq!(snapshot(&out, conn(0)).unwrap().ack, 1);
    let still = session.arena().fighters()[0].position;
    // A reconnect during the countdown hears what is left.
    let out = session.attach(1, conn(7));
    assert_eq!(countdowns(&out), vec![(conn(7), 3)]);
    // A spectator too, plus their delay (their snapshots come that much later).
    let out = session.attach_spectator(9, conn(8));
    assert_eq!(
        countdowns(&out),
        vec![(conn(8), 3 + LIMITS.spectator_delay as u16)]
    );
    session.tick();
    assert_eq!(session.phase(), Phase::Waiting);
    session.tick();
    assert_eq!(
        session.phase(),
        Phase::Running,
        "the last waiting tick: the rules move on the next, four after the announcement"
    );
    assert_eq!(session.arena().fighters()[0].position, still);
    // Running: the next tick advances the rules, and nobody hears a countdown.
    let out = session.tick();
    assert_eq!(snapshot(&out, conn(0)).unwrap().tick, 1);
    assert!(countdowns(&out).is_empty());
    assert!(countdowns(&session.attach(1, conn(1))).is_empty());
}

#[test]
fn without_a_countdown_a_full_match_starts_at_once() {
    let mut session = session_with(arena(1));
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    let out = session.tick();
    assert!(countdowns(&out).is_empty());
    assert_eq!(session.phase(), Phase::Running);
}

/// The server decides each seat's class and casts only from that seat's
/// kit (ADR 0095): a PlagueDoctor seat asking for a test-class spell is
/// refused with `NotInKit`, privately, and the snapshot names every
/// fighter's class.
#[test]
fn a_seat_cannot_cast_outside_its_class_kit() {
    use arena_protocol::{WireAction, WireClass, WireSpell};
    use arena_sim::classes::Class;
    use arena_sim::spells::SpellId;
    let mut arena = Arena::seated(
        arena_map::colosseum().layout,
        &[Class::PlagueDoctor, Class::Test],
    )
    .unwrap();
    // Close enough for every spell, standing still.
    let mut fighters = arena.fighters().to_vec();
    fighters[1].position = arena_sim::arena::Position {
        x: fighters[0].position.x,
        z: fighters[0].position.z - 3_000,
    };
    arena.restore_in_place(0, &fighters, None);
    let mut session = running(arena);
    let blight = SpellId::named("blight");
    let cast = |seq| InputFrame {
        seq,
        action: WireAction::Cast {
            spell: WireSpell::from(blight),
            target: Some(1),
        },
        ..InputFrame::default()
    };
    session.receive(0, conn(0), cast(1));
    let out = session.tick();
    let mine = snapshot(&out, conn(0)).unwrap();
    assert_eq!(mine.fighters[0].class, WireClass(Class::PlagueDoctor));
    assert_eq!(mine.fighters[1].class, WireClass(Class::Test));
    assert!(
        mine.events
            .iter()
            .any(|e| e.event == WireEvent::Rejected(WireRejection::NotInKit)),
        "{:?}",
        mine.events
    );
    assert!(mine.fighters[1].auras.0.is_empty());
    assert!(
        !snapshot(&out, conn(1))
            .unwrap()
            .events
            .iter()
            .any(|e| matches!(e.event, WireEvent::Rejected(_)))
    );
    // The test seat's kit has it.
    session.receive(
        1,
        conn(1),
        InputFrame {
            action: WireAction::Cast {
                spell: WireSpell::from(blight),
                target: Some(0),
            },
            ..cast(1)
        },
    );
    let out = session.tick();
    let theirs = snapshot(&out, conn(1)).unwrap();
    assert!(
        !theirs
            .events
            .iter()
            .any(|e| matches!(e.event, WireEvent::Rejected(_))),
        "{:?}",
        theirs.events
    );
    assert!(!theirs.fighters[0].auras.0.is_empty());
}

/// A 3v3 where every fighter, at half health, carries a full set of auras
/// that all act on the same tick: Blight and Wellspring from every fighter
/// pulse and expire, an incapacitate and a root break, and the rest
/// expire. The busiest tick auras can make.
fn every_aura_acts_at_once() -> Arena {
    use arena_sim::auras::{Aura, Auras, MAX_AURAS};
    use arena_sim::spells::SpellId;
    let mut fighters = arena(3).fighters().to_vec();
    for (index, fighter) in fighters.iter_mut().enumerate() {
        let enemy = (index + 1) % 6;
        let mut list: Vec<Aura> = Vec::new();
        for caster in 0..6 {
            for spell in ["blight", "wellspring"] {
                list.push(Aura {
                    spell: SpellId::named(spell),
                    effect: 0,
                    caster,
                    remaining_ticks: 0,
                    amount: 0,
                });
            }
        }
        for spell in ["slumber", "hobble", "mark_of_ruin", "thornbind"] {
            list.push(Aura {
                spell: SpellId::named(spell),
                effect: 0,
                caster: enemy,
                remaining_ticks: 0,
                amount: 0,
            });
        }
        assert_eq!(list.len(), MAX_AURAS);
        fighter.auras = Auras::from_list(&list).unwrap();
        fighter.health = fighter.max_health() / 2;
    }
    Arena::restore(arena_map::colosseum().layout, 0, fighters, None).unwrap()
}

#[test]
fn a_tick_of_many_pulsing_and_expiring_auras_stays_decodable_for_everyone() {
    // The rules alone: every aura makes its events in one tick (per fighter
    // 6 hits, 6 heals, 14 expiries, and the incapacitate's and the root's
    // breaks, each with its control event: the six pulses pass the root's
    // threshold, ADR 0118).
    let mut rules = every_aura_acts_at_once();
    let expected = rules.step(&[]).len();
    assert_eq!(expected, 6 * (6 + 6 + 14 + 2 + 2));

    let mut session = session_with(every_aura_acts_at_once());
    let mut encoded = session_with(every_aura_acts_at_once());
    for seat in 0..6 {
        session.attach(seat, conn(seat));
        encoded.attach(seat, conn(seat));
    }
    session.attach_spectator(1, 900);
    encoded.attach_spectator(1, 900);
    let mut busiest = 0;
    for _ in 0..3 {
        let out = session.tick();
        let mut frames = Vec::new();
        encoded.tick_encoded(|out| match out {
            EncodedOut::Frame { conn, frame } => frames.push((conn, frame)),
            EncodedOut::SharedFrame { conn, frame } => frames.push((conn, frame.to_vec())),
            EncodedOut::Close { .. } => panic!("unexpected close"),
        });
        for (conn, frame) in &frames {
            let Ok(ServerMessage::Snapshot(snapshot)) = ServerMessage::decode(frame) else {
                // Countdowns and other messages are not snapshots.
                continue;
            };
            assert!(snapshot.events.len() <= arena_protocol::MAX_EVENTS);
            busiest = busiest.max(snapshot.events.len());
            assert!(
                out.iter()
                    .any(|sent| matches!(sent, Out::Send { conn: to, .. } if to == conn)),
                "both paths send to {conn}"
            );
        }
        for sent in &out {
            if let Out::Send { message, .. } = sent {
                assert!(
                    ServerMessage::decode(&message.encode()).is_ok(),
                    "{message:?}"
                );
            }
        }
    }
    assert_eq!(busiest, expected, "the busy tick reached every seat whole");
}

/// Swings score like any hit (ADR 0099): the melee test fixture, standing
/// over an enemy with two swings of health left, is credited the damage and
/// the killing blow, and the snapshots carry `AutoAttack` hits that decode.
#[test]
fn auto_attacks_credit_damage_and_the_killing_blow() {
    use arena_sim::arena::Position;
    use arena_sim::classes::Class;
    let layout = arena_map::colosseum().layout;
    let seated = Arena::seated(layout.clone(), &[Class::TestMelee, Class::Test]).unwrap();
    let damage = arena_sim::spells::class_kit(Class::TestMelee)
        .auto_attack
        .unwrap()
        .damage;
    let mut fighters = seated.fighters().to_vec();
    fighters[1].position = Position {
        x: fighters[0].position.x + 1_000,
        z: fighters[0].position.z,
    };
    fighters[1].health = 2 * damage;
    fighters[0].engaged = Some(arena_sim::arena::Engaged {
        actor: 1,
        chosen: true,
    });
    let mut session = running(Arena::restore(layout, 0, fighters, None).unwrap());
    let mut swings = 0;
    for _ in 0..120 {
        let out = session.tick();
        if let Some(snapshot) = snapshot(&out, conn(1)) {
            let frame = ServerMessage::Snapshot(snapshot.clone()).encode();
            assert!(ServerMessage::decode(&frame).is_ok(), "{snapshot:?}");
            swings += snapshot
                .events
                .iter()
                .filter(|item| {
                    matches!(
                        item.event,
                        WireEvent::Hit {
                            actor: 0,
                            source: arena_protocol::WireSource::AutoAttack,
                            ..
                        }
                    )
                })
                .count();
        }
        if session.arena().result().is_some() {
            break;
        }
    }
    assert_eq!(
        session.arena().result(),
        Some(arena_sim::arena::RoundResult::Won { team: 0 })
    );
    assert_eq!(swings, 2);
    let board = session.scoreboard();
    assert_eq!(board[0].damage_done, 2 * damage);
    assert_eq!(board[0].killing_blows, 1);
    assert_eq!(board[1].damage_taken, 2 * damage);
    assert_eq!(board[1].killing_blows, 0);
    // The auto attack ended with its enemy (ADR 0099). Each match is a new
    // round: its session starts every weapon ready and engaged with nobody,
    // whatever the last match left.
    assert_eq!(session.arena().fighters()[0].engaged, None);
    let next = running(
        Arena::seated(
            arena_map::colosseum().layout,
            &[Class::TestMelee, Class::Test],
        )
        .unwrap(),
    );
    for fighter in next.arena().fighters() {
        assert_eq!(fighter.swing_remaining, 0);
        assert_eq!(fighter.engaged, None);
    }
}

/// A 2v2 where every fighter has a kit spell (and seat 0 its attack)
/// cooling down (ADR 0109).
fn cooling(team_size: usize) -> Arena {
    let arena = arena(team_size);
    let mut fighters = arena.fighters().to_vec();
    for (index, fighter) in fighters.iter_mut().enumerate() {
        fighter.cooldowns[SpellId::named("quell").index()] = 300 + index as u32;
    }
    fighters[0].cooldowns[SpellId::attack().index()] = 300;
    Arena::restore(arena.layout().clone(), 0, fighters, None).unwrap()
}

/// What `seat` was sent of each fighter's Quell cooldown.
fn quells(snapshot: &Snapshot) -> Vec<u32> {
    let quell = SpellId::named("quell").index();
    snapshot
        .fighters
        .iter()
        .map(|fighter| fighter.cooldowns[quell])
        .collect()
}

#[test]
fn each_seat_is_sent_only_its_own_kit_cooldowns_and_every_seat_the_same_hash() {
    let mut session = running(cooling(2));
    let mut encoded = running(cooling(2));
    let spectator = 900;
    session.attach_spectator(7, spectator);
    encoded.attach_spectator(7, spectator);
    for _ in 0..3 {
        let out = session.tick();
        let mut frames = Vec::new();
        encoded.tick_encoded(|out| match out {
            EncodedOut::Frame { conn, frame } => frames.push((conn, frame)),
            EncodedOut::SharedFrame { conn, frame } => frames.push((conn, frame.to_vec())),
            EncodedOut::Close { .. } => panic!("unexpected close"),
        });
        let hash = arena_protocol::shared_state_hash(session.arena());
        assert_ne!(hash, session.arena().state_hash(), "cooldowns left out");
        for seat in 0..4 {
            let sent = snapshot(&out, conn(seat)).unwrap();
            let cooling = quells(sent);
            for (index, &ticks) in cooling.iter().enumerate() {
                assert_eq!(ticks > 0, index == seat, "seat {seat}: {cooling:?}");
            }
            // Seat 0's attack cooldown is everyone's (the cast clip's cue).
            assert!(sent.fighters[0].cooldowns[SpellId::attack().index()] > 0);
            // The hash is the same for every seat, and each can check it.
            assert_eq!(sent.hash, hash);
            assert_eq!(sent.shared_hash(), hash);
            // The encoded path sends the same bytes.
            let frame = &frames.iter().find(|(to, _)| *to == conn(seat)).unwrap().1;
            assert_eq!(*frame, ServerMessage::Snapshot(sent.clone()).encode());
        }
        // A spectator sees no fighter's kit cooldowns.
        let watched = snapshot(&out, spectator).unwrap();
        assert_eq!(quells(watched), vec![0; 4]);
        assert!(watched.fighters.iter().all(FighterState::is_concealed));
        assert_eq!(watched.hash, hash);
        let frame = &frames.iter().find(|(to, _)| *to == spectator).unwrap().1;
        assert_eq!(*frame, ServerMessage::Snapshot(watched.clone()).encode());
    }
}

#[test]
fn a_rejoining_seat_gets_its_own_cooldowns_back() {
    let mut session = running(cooling(1));
    session.tick();
    session.detach(1, conn(1));
    session.tick();
    let out = session.attach(1, 555);
    let sent = snapshot(&out, 555).unwrap();
    let cooling = quells(sent);
    assert_eq!(cooling[0], 0, "not the other seat's");
    assert_eq!(
        cooling[1],
        session.arena().fighters()[1].cooldowns[SpellId::named("quell").index()]
    );
    assert!(cooling[1] > 0);
    // It decodes: only its own fighter is in full.
    let frame = ServerMessage::Snapshot(sent.clone()).encode();
    assert_eq!(
        ServerMessage::decode(&frame),
        Ok(ServerMessage::Snapshot(sent.clone()))
    );
}

/// A 1v1 of the melee fixture where seat 0 has raised two Test Ghouls
/// (ADR 0110) standing in reach of seat 1, who has one claw of health
/// left; seat 0 stands well out of its own weapon's reach. The nearer
/// ghoul has 1 health, so seat 1's swing kills it.
fn ghouls_at_the_kill() -> Arena {
    use arena_sim::arena::Position;
    use arena_sim::classes::Class;
    let layout = arena_map::colosseum().layout;
    let mut arena = Arena::seated(layout.clone(), &[Class::TestMelee, Class::TestMelee]).unwrap();
    let raise = ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("test_raise"),
        target: Some(0),
    };
    arena.step(&[raise]);
    for _ in 0..30 {
        arena.step(&[]);
    }
    arena.step(&[raise]);
    let mut fighters = arena.fighters().to_vec();
    let units: Vec<usize> = (2..fighters.len())
        .filter(|&actor| fighters[actor].unit.is_some() && fighters[actor].health > 0)
        .collect();
    assert_eq!(units.len(), 2, "{fighters:?}");
    let at = fighters[1].position;
    fighters[0].position = Position {
        x: at.x + 10_000,
        z: at.z,
    };
    fighters[units[0]].position = Position {
        x: at.x - 1_000,
        z: at.z,
    };
    fighters[units[0]].health = 1;
    fighters[units[1]].position = Position {
        x: at.x,
        z: at.z + 1_500,
    };
    fighters[1].health = 1;
    for fighter in &mut fighters {
        fighter.swing_remaining = 0;
        fighter.engaged = None;
    }
    fighters[1].engaged = Some(arena_sim::arena::Engaged {
        actor: units[0],
        chosen: true,
    });
    Arena::restore(layout, arena.tick(), fighters, None).unwrap()
}

#[test]
fn summons_score_for_their_owner_and_their_deaths_score_nobody() {
    let arena = ghouls_at_the_kill();
    let units: Vec<usize> = (2..arena.fighters().len())
        .filter(|&actor| arena.fighters()[actor].health > 0)
        .collect();
    let mut session = session_with(arena);
    assert_eq!(session.seats.len(), 2, "one seat a player");
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    let mut claws = 0;
    let mut kills = Vec::new();
    let mut last = None;
    for _ in 0..90 {
        let out = session.tick();
        if let Some(snapshot) = snapshot(&out, conn(0)) {
            let frame = ServerMessage::Snapshot(snapshot.clone()).encode();
            assert_eq!(
                ServerMessage::decode(&frame),
                Ok(ServerMessage::Snapshot(snapshot.clone())),
                "{snapshot:?}"
            );
            for item in &snapshot.events {
                match item.event {
                    WireEvent::Hit {
                        actor, target: 1, ..
                    } if units.contains(&usize::from(actor)) => claws += 1,
                    WireEvent::Died { actor, killer, .. } => kills.push((actor, killer)),
                    _ => {}
                }
            }
            last = Some(snapshot.clone());
        }
        if session.arena().result().is_some() {
            break;
        }
    }
    assert_eq!(
        session.arena().result(),
        Some(arena_sim::arena::RoundResult::Won { team: 0 })
    );
    assert!(claws > 0, "a ghoul clawed seat 1");
    // Seat 1 killed the frail ghoul; a ghoul killed seat 1.
    let died = |who: usize| kills.iter().find(|(actor, _)| usize::from(*actor) == who);
    assert_eq!(
        died(units[0]),
        Some(&(units[0] as u8, Some(1))),
        "{kills:?}"
    );
    let (_, killer) = died(1).unwrap();
    assert!(units.contains(&usize::from(killer.unwrap())), "{kills:?}");
    // The final snapshot carries one score a seat, and the ghouls' blows
    // and killing blow are their owner's; the ghoul's death is nobody's.
    let last = last.unwrap();
    let board = last.scoreboard.as_ref().unwrap();
    assert_eq!(board.len(), 2);
    assert_eq!(board, &session.scoreboard());
    assert!(board[0].damage_done > 0);
    assert_eq!(board[0].damage_done, board[1].damage_taken);
    assert_eq!(board[0].killing_blows, 1);
    assert_eq!(board[1].damage_done, 0, "{board:?}");
    assert_eq!(board[1].killing_blows, 0);
    assert_eq!(board[0].damage_taken, 0);
}

/// The preparation phase (ADR 0119) on the server: every `Welcome` names
/// its length, a seat rejoining mid-phase is welcomed with it and the tick,
/// so its client knows the gates are still closed; an attack in the phase
/// is refused to its sender alone as `Preparation`; the round clock waits.
#[test]
fn a_seat_rejoining_mid_preparation_is_told_the_phase() {
    let preparation = 12;
    let prepared = arena(1)
        .with_round_limit(30)
        .unwrap()
        .with_preparation(preparation)
        .unwrap();
    let mut session = session_with(prepared);
    let welcome = |out: &[Out], to: ConnId| {
        out.iter()
            .find_map(|out| match out {
                Out::Send {
                    conn,
                    message: ServerMessage::Welcome(welcome),
                } if *conn == to => Some(*welcome),
                _ => None,
            })
            .expect("a welcome")
    };
    let first = welcome(&session.attach(0, conn(0)), conn(0));
    assert_eq!(first.preparation_ticks, preparation);
    assert_eq!(first.tick, 0);
    session.attach(1, conn(1));
    session.tick();
    assert_eq!(session.phase(), Phase::Running);
    session.receive(
        1,
        conn(1),
        InputFrame {
            seq: 1,
            action: InputFrame::pulse(0),
            ..InputFrame::default()
        },
    );
    let out = session.tick();
    let refused = |to| {
        snapshot(&out, to)
            .unwrap()
            .events
            .iter()
            .any(|event| event.event == WireEvent::Rejected(WireRejection::Preparation))
    };
    assert!(refused(conn(1)));
    assert!(!refused(conn(0)));
    for _ in 0..4 {
        session.tick();
    }
    assert!(session.arena().preparing());
    session.detach(0, conn(0));
    let out = session.attach(0, 200);
    let again = welcome(&out, 200);
    assert_eq!(again.preparation_ticks, preparation);
    assert_eq!(again.tick, session.arena().tick());
    assert!(again.tick < preparation);
    assert_eq!(snapshot(&out, 200).unwrap().tick, again.tick);
    assert_eq!(session.arena().remaining_ticks(), 30);
    while session.arena().preparing() {
        session.tick();
    }
    assert_eq!(session.arena().remaining_ticks(), 30);
    session.tick();
    assert_eq!(session.arena().remaining_ticks(), 29);
    // The report counts the round's ticks, not the phase before it.
    while session.arena().result().is_none() {
        session.tick();
    }
    let report = session.report(5).expect("a result");
    assert_eq!(report.ticks, 30);
    assert_eq!(session.arena().tick(), preparation + 30);
}

/// The preparation phase replaces the frozen countdown (the user's
/// decision 2026-12-13, ADR 0119): a match with one starts its rules as
/// soon as everyone is in, the phase's first tick next.
#[test]
fn a_match_with_a_preparation_phase_skips_the_countdown() {
    let prepared = arena(1).with_preparation(12).unwrap();
    let mut session = Session::new(
        prepared,
        42,
        Limits {
            countdown: 4,
            ..LIMITS
        },
        Arc::default(),
    );
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    let out = session.tick();
    assert!(countdowns(&out).is_empty());
    assert_eq!(session.phase(), Phase::Running);
    session.tick();
    assert_eq!(session.arena().tick(), 1);
    assert!(session.arena().preparing());
}

/// Seat `actor` casts `spell` at `target`, accepted, and `then` ticks pass.
fn cast_in(arena: &mut Arena, actor: usize, spell: &str, target: usize, then: u32) {
    let events = arena.step(&[ArenaCommand::Cast {
        actor,
        spell: SpellId::named(spell),
        target: Some(target),
    }]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, arena_sim::arena::ArenaEvent::Rejected { .. })),
        "{spell}: {events:?}"
    );
    for _ in 0..then {
        arena.step(&[]);
    }
}

/// `classes` in the Colosseum around its middle, the two sides 3 m apart.
fn close_quarters(classes: &[arena_sim::classes::Class]) -> Arena {
    let layout = arena_map::colosseum().layout;
    let arena = Arena::seated(layout.clone(), classes).unwrap();
    let mut fighters = arena.fighters().to_vec();
    for (seat, fighter) in fighters.iter_mut().enumerate() {
        fighter.position = arena_sim::arena::Position {
            x: 3_000 * (seat / 2) as i32,
            z: if seat % 2 == 0 { 1_500 } else { -1_500 },
        };
    }
    Arena::restore(layout, 1, fighters, None).unwrap()
}

/// A 1v1 in the thick of it: seat 0 is hurt, pinned and slowed, has been
/// moved and stunned (diminishing returns running), and has a spell
/// cooling down, a spent charge of another, a free cast in its ledger,
/// resource spent, a swing timer running and a timed cast under way inside
/// its global cooldown.
fn in_the_thick_of_it() -> Arena {
    let mut arena = close_quarters(&[arena_sim::classes::Class::TestMelee; 2]);
    cast_in(&mut arena, 1, "test_misplace", 0, 45);
    cast_in(&mut arena, 1, "test_bash", 0, 150);
    cast_in(&mut arena, 0, "test_quickdraw", 1, 50);
    cast_in(&mut arena, 0, "test_quickdraw", 1, 50);
    cast_in(&mut arena, 0, "test_challenge", 1, 45);
    cast_in(&mut arena, 0, "test_lunge", 1, 45);
    cast_in(&mut arena, 1, "test_pin", 0, 1);
    cast_in(&mut arena, 0, "quell", 1, 50);
    cast_in(&mut arena, 1, "test_sweep", 0, 1);
    cast_in(&mut arena, 0, "rift_bolt", 1, 3);
    arena
}

/// Two sessions of the match `arena` is in, seat 0 refreshing its page in
/// one, `away` ticks between the old page and the new, and only letting go
/// of the keys in the other: equal, tick for tick, whatever the new page
/// asks for (another look), with a first snapshot that shows seat 0's
/// fighter exactly as the rules hold it. Returns that fighter.
fn refreshed(arena: &Arena, away: u32) -> arena_sim::arena::Combatant {
    let look = |hair: &str| WireAppearance {
        ancestry: "human".into(),
        body: "male".into(),
        skin_tone: "fair".into(),
        hair_color: hair.into(),
        facial_hair_color: "grey".into(),
        brow_color: "grey".into(),
        eyes: "blue".into(),
        build: 50,
        muscle: 0,
        groups: Vec::new(),
        variants: Vec::new(),
    };
    let start = || {
        let mut session = session_with(arena.clone());
        session.attach_with_appearance(0, conn(0), Some(look("black")));
        for seat in 1..session.seats.len() {
            session.attach(seat, conn(seat));
        }
        session.tick();
        assert_eq!(session.phase(), Phase::Running);
        session
    };
    let (mut refreshed, mut steady) = (start(), start());
    assert_eq!(refreshed.arena(), steady.arena());
    refreshed.detach(0, conn(0));
    for _ in 0..away {
        refreshed.tick();
        steady.tick();
    }
    let out = refreshed.attach_with_appearance(0, 900, Some(look("red")));
    assert_eq!(refreshed.arena(), steady.arena(), "away {away}");
    assert_eq!(
        refreshed.arena().state_hash(),
        steady.arena().state_hash(),
        "away {away}"
    );
    // The first thing the new page is sent is its fighter as it is.
    let ServerMessage::Snapshot(first) = ServerMessage::decode(
        &ServerMessage::Snapshot(snapshot(&out, 900).unwrap().clone()).encode(),
    )
    .unwrap() else {
        panic!("a snapshot");
    };
    assert_eq!(first.tick, refreshed.arena().tick());
    let held = refreshed.arena().fighters()[0].clone();
    let mut sent = held.clone();
    sent.ledger = Default::default();
    assert_eq!(first.fighters[0].combatant(), sent, "away {away}");
    assert_eq!(
        refreshed.appearances()[0],
        Some(look("black")),
        "the look stays locked"
    );
    // And so it goes on, to the same ends.
    for _ in 0..60 {
        refreshed.tick();
        steady.tick();
        assert_eq!(refreshed.arena(), steady.arena(), "away {away}");
    }
    held
}

/// The user, 2026-12-18: "Cooldowns are reset on refresh, need to make sure
/// this cannot be abused mid match to reset cds." A refresh in a match
/// gains nothing, mid fight.
#[test]
fn a_refresh_mid_match_changes_nothing_the_rules_hold() {
    let arena = in_the_thick_of_it();
    let (quell, quickdraw) = (SpellId::named("quell"), SpellId::named("test_quickdraw"));
    let me = &arena.fighters()[0];
    assert!(me.health < me.max_health());
    assert!(me.gcd_remaining > 1 && me.active_cast.is_some());
    assert!(me.cooldown_remaining(quell) > 0);
    assert_eq!(quickdraw.spell().charges, 2);
    assert_eq!(me.charges(quickdraw), 1, "a charge spent");
    assert!(me.swing_remaining > 1);
    assert!(me.auras.controls().has(arena_sim::spells::Control::Root));
    assert!(me.auras.iter().count() >= 3, "{:?}", me.auras);
    assert_ne!(me.diminishing, Default::default());
    assert!(!me.ledger.entries.is_empty(), "a free cast spent");
    // Away for no time at all, within the global cooldown, through the end
    // of the cast, and long enough for the round to move on.
    for away in [0, 2, 40, 120] {
        let held = refreshed(&arena, away);
        assert!(held.cooldown_remaining(quell) > 0, "away {away}");
        assert!(held.charges(quickdraw) < 2, "away {away}");
        assert_eq!(held.ledger.entries.is_empty(), away >= 40, "away {away}");
    }
}

/// Nor before the gates open (ADR 0119), where friendly spells are already
/// cast: a spent free cast and a cooldown stay spent in the phase. The
/// round starts everyone afresh, once, whoever refreshed.
#[test]
fn a_refresh_during_preparation_changes_nothing_the_rules_hold() {
    use arena_sim::classes::Class;
    let (pact, slip) = (SpellId::named("shade_pact"), SpellId::named("shadeslip"));
    let mut arena = close_quarters(&[
        Class::Nightblade,
        Class::TestMelee,
        Class::TestMelee,
        Class::TestMelee,
    ])
    .with_preparation(90)
    .unwrap();
    cast_in(&mut arena, 0, "shade_pact", 2, 30);
    cast_in(&mut arena, 0, "shadeslip", 2, 3);
    assert!(arena.preparing());
    let me = &arena.fighters()[0];
    assert!(me.cooldown_remaining(pact) > 0);
    assert!(!me.ledger.entries.is_empty(), "the free Shadeslip is spent");
    assert!(!arena.is_free_cast(0, slip, Some(2)));
    for away in [0, 20, 80] {
        let held = refreshed(&arena, away);
        let started = away == 80;
        assert_eq!(held.cooldown_remaining(pact) == 0, started, "away {away}");
        assert!(!held.ledger.entries.is_empty(), "away {away}");
    }
}

/// Nor for the fallen, whose side fights on: no health, and the cooldowns
/// they fell with.
#[test]
fn a_refresh_by_a_fallen_fighter_changes_nothing_the_rules_hold() {
    let arena = close_quarters(&[arena_sim::classes::Class::TestMelee; 4]);
    let mut fighters = arena.fighters().to_vec();
    fighters[0].health = 1;
    fighters[1].engaged = Some(arena_sim::arena::Engaged {
        actor: 0,
        chosen: true,
    });
    let mut arena = Arena::restore(arena_map::colosseum().layout, 1, fighters, None).unwrap();
    let quell = SpellId::named("quell");
    // It falls to the next swing at it.
    cast_in(&mut arena, 0, "quell", 1, 1);
    let me = &arena.fighters()[0];
    assert_eq!(me.health, 0);
    assert!(me.cooldown_remaining(quell) > 0);
    assert!(arena.result().is_none(), "its ally fights on");
    for away in [0, 2, 40, 120] {
        let held = refreshed(&arena, away);
        assert_eq!(held.health, 0, "away {away}");
        assert!(held.cooldown_remaining(quell) > 0, "away {away}");
    }
}

/// ADR 0114 amended 2026-12-18: the ledger is not in snapshots, so a page
/// that joins again is told, between `Welcome` and the snapshot, which free
/// casts it has already spent; a page that spent none hears nothing, nor
/// does anyone else.
#[test]
fn a_rejoining_seat_hears_which_free_casts_it_already_spent() {
    use arena_sim::classes::Class;
    let layout = arena_map::colosseum().layout;
    let classes = [
        Class::Nightblade,
        Class::TestMelee,
        Class::TestMelee,
        Class::TestMelee,
    ];
    let mut arena = Arena::seated(layout, &classes).unwrap();
    let (slip, pact) = (SpellId::named("shadeslip"), SpellId::named("shade_pact"));
    let cast = |spell| ArenaCommand::Cast {
        actor: 0,
        spell,
        target: Some(2),
    };
    arena.step(&[cast(pact)]);
    let told = |out: &[Out], to: ConnId| -> Vec<ServerMessage> {
        out.iter()
            .filter_map(|out| match out {
                Out::Send { conn, message } if *conn == to => Some(message.clone()),
                _ => None,
            })
            .filter(|message| !matches!(message, ServerMessage::Appearances(_)))
            .collect()
    };
    let mut session = running(arena.clone());
    session.detach(0, conn(0));
    let messages = told(&session.attach(0, 900), 900);
    assert!(
        matches!(
            messages[..],
            [ServerMessage::Welcome(_), ServerMessage::Snapshot(_)]
        ),
        "none spent yet: {messages:?}"
    );

    arena.step(&[cast(slip)]);
    assert!(!arena.is_free_cast(0, slip, Some(2)), "spent");
    let mut session = running(arena);
    session.detach(0, conn(0));
    for _ in 0..10 {
        session.tick();
    }
    let messages = told(&session.attach(0, 900), 900);
    let [
        ServerMessage::Welcome(_),
        ServerMessage::FreeCastsSpent(spent),
        ServerMessage::Snapshot(_),
    ] = &messages[..]
    else {
        panic!("{messages:?}");
    };
    let entry = session.arena().fighters()[0].ledger.entries[0];
    assert_eq!(
        spent[..],
        [arena_protocol::SpentFreeCast {
            spell: slip.into(),
            target: 2,
            ticks: entry.ticks,
        }]
    );
    for message in &messages {
        assert_eq!(
            ServerMessage::decode(&message.encode()).as_ref(),
            Ok(message)
        );
    }
    // The ally it was spent at hears nothing of it.
    let messages = told(&session.attach(2, 902), 902);
    assert_eq!(messages.len(), 2, "{messages:?}");
}

/// The last `Loading` each connection was sent: who has loaded, ticks left.
fn loadings(out: &[Out]) -> Vec<(ConnId, Vec<bool>, u16)> {
    out.iter()
        .filter_map(|out| match out {
            Out::Send {
                conn,
                message: ServerMessage::Loading { loaded, ticks },
            } => Some((*conn, loaded.clone(), *ticks)),
            _ => None,
        })
        .collect()
}

fn loading_session(limits: Limits) -> Session {
    let limits = Limits {
        load_timeout: 8,
        ..limits
    };
    Session::new(arena(1), 42, limits, Arc::default())
}

/// The fair start (ADR 0201): everyone joined is not enough.
#[test]
fn a_match_starts_when_everyone_has_loaded_the_map() {
    let mut session = loading_session(LIMITS);
    let out = session.attach(0, conn(0));
    assert_eq!(loadings(&out), [(conn(0), vec![false, false], 8)]);
    session.attach(1, conn(1));
    session.loaded(0, conn(0));
    let out = session.tick();
    assert_eq!(
        loadings(&out),
        [
            (conn(0), vec![true, false], 7),
            (conn(1), vec![true, false], 7)
        ]
    );
    assert_eq!(session.phase(), Phase::Waiting);
    // Told once, not every tick; saying it again changes nothing.
    session.loaded(0, conn(0));
    assert!(loadings(&session.tick()).is_empty());
    // Only the connection that holds the seat speaks for it.
    session.loaded(1, conn(0));
    session.loaded(9, conn(1));
    session.tick();
    assert_eq!(session.phase(), Phase::Waiting);
    session.loaded(1, conn(1));
    session.tick();
    assert_eq!(session.phase(), Phase::Running);
    // Late or repeated: nothing happens in a running match.
    session.loaded(1, conn(1));
    assert!(loadings(&session.tick()).is_empty());
}

#[test]
fn a_slow_loader_is_waited_for_only_so_long_and_a_missing_player_ends_it() {
    let mut session = loading_session(LIMITS);
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    session.loaded(0, conn(0));
    for _ in 0..7 {
        session.tick();
        assert_eq!(session.phase(), Phase::Waiting);
    }
    session.tick();
    assert_eq!(session.phase(), Phase::Running);
    // Someone who never came: the match does not start without them at the
    // loading limit, and closes at the joining limit as before.
    let mut session = loading_session(LIMITS);
    session.attach(0, conn(0));
    session.loaded(0, conn(0));
    for _ in 0..9 {
        session.tick();
        assert_eq!(session.phase(), Phase::Waiting);
    }
    assert_eq!(
        session.tick(),
        [Out::Close {
            conn: conn(0),
            error: Some(ErrorCode::MatchOver)
        }]
    );
    assert!(session.is_ended());
    // Joined past the loading limit: it starts at once.
    let mut session = loading_session(LIMITS);
    session.attach(0, conn(0));
    for _ in 0..9 {
        session.tick();
    }
    session.attach(1, conn(1));
    session.tick();
    assert_eq!(session.phase(), Phase::Running);
}

/// A reloaded page loads again, so its seat is not loaded until it says so;
/// spectators are told but never waited for.
#[test]
fn a_rejoining_player_loads_again_and_spectators_are_not_waited_for() {
    let mut session = loading_session(LIMITS);
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    session.loaded(0, conn(0));
    session.loaded(1, conn(1));
    session.detach(1, conn(1));
    session.tick();
    assert_eq!(session.phase(), Phase::Waiting, "gone while loading");
    session.attach(1, conn(7));
    session.loaded(1, conn(1));
    session.tick();
    assert_eq!(session.phase(), Phase::Waiting, "the old page's word");
    let out = session.attach_spectator(77, 900);
    assert_eq!(loadings(&out).len(), 1);
    session.loaded(1, conn(7));
    let out = session.tick();
    assert_eq!(session.phase(), Phase::Running);
    assert_eq!(loadings(&out).len(), 0, "nobody is loading any more");
}

/// With no preparation phase the countdown still follows the loading.
#[test]
fn the_countdown_follows_the_loading() {
    let mut session = loading_session(Limits {
        countdown: 4,
        ..LIMITS
    });
    session.attach(0, conn(0));
    session.attach(1, conn(1));
    assert!(countdowns(&session.tick()).is_empty());
    session.loaded(0, conn(0));
    session.loaded(1, conn(1));
    let out = session.tick();
    assert_eq!(countdowns(&out).len(), 2);
    assert!(loadings(&out).is_empty());
    // A page reloaded during it does not stop it.
    session.attach(1, conn(7));
    for _ in 0..3 {
        session.tick();
    }
    assert_eq!(session.phase(), Phase::Running);
}
