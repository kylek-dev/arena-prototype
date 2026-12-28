//! Seats: joining, loading, the countdown, leaving and coming back.

use super::*;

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
