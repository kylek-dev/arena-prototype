//! Inputs: order, limits, pacing, prediction and lag compensation.

use super::*;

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
