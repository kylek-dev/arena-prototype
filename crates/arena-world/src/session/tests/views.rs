//! What each seat and spectator is sent.

use super::*;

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
