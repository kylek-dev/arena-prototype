//! The end of a match: results, scores and killing blows.

use super::*;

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
