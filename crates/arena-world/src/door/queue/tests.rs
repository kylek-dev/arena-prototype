use super::*;

fn ticket_for(conn: QueueConn) -> ToClient {
    ToClient::World {
        instance: format!("{conn:016x}"),
        server: "ws://x/play".into(),
        ticket: "00".into(),
        expires: 0,
    }
}

#[test]
fn held_world_tickets_wait_for_an_answer_to_a_later_exchange() {
    let start = std::time::Instant::now();
    let mut worlds = Worlds::default();
    let mut directory = DirectoryState::default();
    // Exchange 1 is in flight when the ticket is placed: its answer
    // knows nothing of the newcomer, so the ticket waits for the next.
    let first = directory.request(start, &worlds, |_, _| false);
    assert!(!directory.may_start(start), "one at a time");
    directory.hold(1, ticket_for(1), start);
    assert!(directory.finished(1, true, start).is_empty());
    assert!(!directory.may_start(start), "not within the gap");
    // Exchange 2 fails: nothing is released.
    let later = start + DIRECTORY_GAP;
    assert!(directory.may_start(later));
    let second = directory.request(later, &worlds, |_, _| false);
    assert!(second.now_ms > first.now_ms, "the clock only rises");
    assert!(directory.finished(2, false, later).is_empty());
    assert_eq!(directory.held.len(), 1);
    // Exchange 3 answers: released.
    let last = later + DIRECTORY_GAP;
    let _ = directory.request(last, &worlds, |_, _| false);
    let released = directory.finished(3, true, last);
    assert_eq!(released.len(), 1);
    assert_eq!(released[0].0, 1);
    assert!(directory.held.is_empty());
    // Requests name every placed player.
    worlds
        .place(9, 99, Default::default(), |_, _| false, || 5, start)
        .unwrap();
    let request = directory.request(last + DIRECTORY_GAP, &worlds, |_, _| false);
    assert_eq!(request.players, Some(vec![99]));
}

#[test]
fn held_tickets_expire_and_are_dropped_with_their_connection() {
    let start = std::time::Instant::now();
    let mut directory = DirectoryState::default();
    directory.hold(1, ticket_for(1), start);
    directory.hold(2, ticket_for(2), start);
    directory.drop_held(2);
    assert!(directory.expire(start).is_empty());
    assert_eq!(
        directory.expire(start + super::super::worlds::CONFIRM_WITHIN),
        vec![1]
    );
    assert!(directory.held.is_empty());
    // Never asked: still "lately"; asked long ago and never answered: not.
    assert!(directory.answered_lately(start));
    let _ = directory.request(start, &Worlds::default(), |_, _| false);
    assert!(!directory.answered_lately(start + super::super::worlds::CONFIRM_WITHIN));
    let _ = directory.finished(1, true, start + super::super::worlds::CONFIRM_WITHIN);
    assert!(directory.answered_lately(start + super::super::worlds::CONFIRM_WITHIN));
}

#[test]
fn a_drop_is_told_to_the_rest_of_the_party_only() {
    use crate::economy::{ItemKind, Rarity};
    let now = Instant::now();
    let mut mm = Matchmaker::new(Duration::from_secs(15), |_| 0);
    for conn in 1..=4 {
        mm.connect(conn, Guest::from(conn), now);
    }
    let out = mm.create_party(1, now);
    let code = out
        .iter()
        .find_map(|out| match out {
            Out::Party { conn: 1, view } => view.code.clone(),
            _ => None,
        })
        .expect("an invite code");
    mm.join_party(2, &code, now);
    mm.join_party(3, &code, now);
    let holder = |account: u64, name: &str, number: u16| Holder {
        account: Some(account),
        handle: Handle::new(name, number),
        admin: false,
        class: None,
        stats: None,
        cosmetics: Default::default(),
    };
    let holders: HashMap<QueueConn, Holder> = [
        (1, holder(10, "Rook", 42)),
        (2, holder(20, "Wren", 7)),
        (3, holder(30, "Fenn", 1234)),
        (4, holder(40, "Lark", 1)),
    ]
    .into();
    let drop = super::super::rewards::ShownDrop {
        item: super::super::rewards::ShownItem {
            id: "dye-moss".into(),
            name: "Moss Dye".into(),
            kind: ItemKind::Dye,
            rarity: Rarity::Common,
            spell: None,
            position: None,
        },
        duplicate: false,
    };
    let mut chat = ChatState::default();
    let told = party_drop(&mm, &holders, &chat, &[1], &drop);
    let mut to: Vec<QueueConn> = told.iter().map(|(conn, _)| *conn).collect();
    to.sort_unstable();
    assert_eq!(to, vec![2, 3], "the party, not the dropper or player 4");
    assert_eq!(
        serde_json::to_string(&told[0].1).unwrap(),
        r#"{"type":"party_drop","from":"Rook#0042","drop":{"id":"dye-moss","name":"Moss Dye","kind":"dye","rarity":"common","spell":null,"duplicate":false}}"#
    );
    // A member who blocked the dropper hears nothing.
    chat.blocks.insert(3, [10].into());
    let told = party_drop(&mm, &holders, &chat, &[1], &drop);
    assert_eq!(
        told.iter().map(|(conn, _)| *conn).collect::<Vec<_>>(),
        vec![2]
    );
    // A party of one tells nobody.
    assert!(party_drop(&mm, &holders, &chat, &[4], &drop).is_empty());
}

#[test]
fn ending_a_match_unseats_only_its_players() {
    let mut chat = ChatState::default();
    let seat = |match_id, team| ChatSeat {
        match_id,
        team,
        at: Instant::now(),
    };
    chat.seat(1, seat(10, Some(0)));
    chat.seat(2, seat(10, None));
    chat.seat(3, seat(11, Some(1)));
    let mut ended = chat.end_match(10);
    ended.sort_unstable();
    assert_eq!(ended, vec![1, 2]);
    assert!(!chat.seats.contains_key(&1) && !chat.seats.contains_key(&2));
    assert!(chat.seats.contains_key(&3));
    assert!(!chat.members.contains_key(&10));
    assert!(chat.end_match(10).is_empty());
}

#[test]
fn a_reseated_player_keeps_the_new_seat_when_the_old_match_ends() {
    let mut chat = ChatState::default();
    let start = Instant::now();
    let seat = |match_id, at| ChatSeat {
        match_id,
        team: Some(0),
        at,
    };
    chat.seat(1, seat(10, start));
    chat.seat(2, seat(10, start));
    chat.seat(1, seat(11, start));
    assert_eq!(chat.end_match(10), vec![2]);
    assert_eq!(chat.seats.get(&1).map(|seat| seat.match_id), Some(11));
    // Seats past the in-match window are stale; fresh ones are not.
    assert!(chat.stale_matches(start + IN_MATCH / 2).is_empty());
    assert_eq!(chat.stale_matches(start + IN_MATCH), vec![11]);
}

#[test]
fn guest_ids_are_exactly_32_hex_digits() {
    assert_eq!(
        parse_guest(&"0f".repeat(16)),
        Some(0x0f0f_0f0f_0f0f_0f0f_0f0f_0f0f_0f0f_0f0f)
    );
    assert_eq!(parse_guest(&"0".repeat(31)), None);
    assert_eq!(parse_guest(&"0".repeat(33)), None);
    assert_eq!(parse_guest(&format!("+{}", "0".repeat(31))), None);
    assert_eq!(parse_guest(&"g".repeat(32)), None);
}

#[test]
fn class_choices_ride_on_entry_requests_and_are_checked() {
    let parse = |text: &str| serde_json::from_str::<FromClient>(text).unwrap();
    // Every entry request may name a class; without one it asks none.
    for (text, class) in [
        (
            r#"{"type":"queue","mode":"1v1","class":"test"}"#,
            Some("test"),
        ),
        (r#"{"type":"queue","mode":"1v1"}"#, None),
        (
            r#"{"type":"create_lobby","mode":"2v2","class":"plaguedoctor"}"#,
            Some("plaguedoctor"),
        ),
        (r#"{"type":"create_lobby"}"#, None),
        (
            r#"{"type":"join_lobby","code":"K7P2QX","class":"gladiator"}"#,
            Some("gladiator"),
        ),
        (
            r#"{"type":"challenge","handle":"Rook#0042","class":"nope"}"#,
            Some("nope"),
        ),
        (
            r#"{"type":"answer_challenge","from":"Rook#0042","accept":true,"class":"test"}"#,
            Some("test"),
        ),
        (r#"{"type":"set_class","class":"test"}"#, Some("test")),
        (r#"{"type":"cancel"}"#, None),
    ] {
        assert_eq!(requested_class(&parse(text)), class, "{text}");
    }
    // The class still rides to the request it came with.
    assert!(matches!(
        command(3, parse(r#"{"type":"queue","mode":"2v2","class":"test"}"#)),
        Ok(Command::Queue { conn: 3, .. })
    ));
    // `set_class` is the connection's alone.
    assert!(command(3, parse(r#"{"type":"set_class","class":"test"}"#)).is_err());
    for bad in [
        r#"{"type":"set_class"}"#,
        r#"{"type":"set_class","class":3}"#,
        r#"{"type":"set_class","class":"test","seat":1}"#,
        r#"{"type":"queue","mode":"1v1","class":4}"#,
        r#"{"type":"accept","class":"test"}"#,
    ] {
        assert!(serde_json::from_str::<FromClient>(bad).is_err(), "{bad}");
    }
    // Refusal codes: unknown ids and unbuilt kits apart.
    let unknown = ticket::seat_class(Some("nope")).unwrap_err();
    assert_eq!(class_refusal(&unknown), "unknown_class");
    // Any class the data marks unplayable (none once every kit is built).
    if let Some(unbuilt) = Class::ALL.into_iter().find(|&c| !ticket::is_seatable(c)) {
        let error = ticket::seat_class(Some(unbuilt.id())).unwrap_err();
        assert_eq!(class_refusal(&error), "class_unavailable");
    }
    assert_eq!(ticket::seat_class(Some("test")), Ok(Class::DEFAULT));
    // A test fixture is never offered at the door (ADR 0099).
    let fixture = ticket::offered_class(Some("test_melee")).unwrap_err();
    assert_eq!(class_refusal(&fixture), "class_unavailable");
}

/// Builds (ADR 0168) ride on the same requests as classes; one over the
/// budget or with a negative number refuses the whole request, its class
/// too, and an unreadable one is no message at all.
#[test]
fn builds_ride_on_entry_requests_and_are_checked() {
    let parse = |text: &str| serde_json::from_str::<FromClient>(text);
    let budget = arena_sim::data::CombatData::embedded().rules().stats.points;
    let wrap = |stats: &str| {
        [
            format!(r#"{{"type":"set_stats","stats":{stats}}}"#),
            format!(r#"{{"type":"queue","mode":"1v1","stats":{stats}}}"#),
            format!(r#"{{"type":"create_lobby","stats":{stats}}}"#),
            format!(r#"{{"type":"join_lobby","code":"K7P2QX","stats":{stats}}}"#),
            format!(r#"{{"type":"challenge","handle":"Rook#0042","stats":{stats}}}"#),
            format!(
                r#"{{"type":"answer_challenge","from":"Rook#0042","accept":true,"stats":{stats}}}"#
            ),
        ]
    };
    let build = |cast: i64, crit: i64, defense: i64| {
        format!(r#"{{"cast_speed":{cast},"crit":{crit},"defense":{defense},"ruin":0}}"#)
    };
    for text in wrap(&build(1, 2, 3)) {
        let chosen = choices(3, &parse(&text).unwrap()).unwrap();
        assert!(
            matches!(
                chosen[..],
                [Command::SetStats {
                    conn: 3,
                    stats: StatPoints {
                        cast_speed: 1,
                        crit: 2,
                        defense: 3,
                        ruin: 0
                    }
                }]
            ),
            "{text}"
        );
    }
    // The whole budget in one stat, or none of it.
    for (points, ok) in [
        (0, true),
        (budget.into(), true),
        (i64::from(budget) + 1, false),
    ] {
        let message = parse(&wrap(&build(0, 0, points))[0]).unwrap();
        assert_eq!(choices(1, &message).is_ok(), ok, "{points}");
    }
    for bad in [
        build(-1, 0, 0),
        build(-1, 1, 0),
        build(i64::from(budget), 1, 0),
        // Would fit if it wrapped to a byte.
        build(256, 0, 0),
        build(0, i64::MAX, i64::MAX),
    ] {
        for text in wrap(&bad) {
            assert!(
                matches!(choices(1, &parse(&text).unwrap()), Err("invalid_stats")),
                "{text}"
            );
        }
    }
    // Class and build together: both, or neither.
    let both = |stats: &str| {
        parse(&format!(
            r#"{{"type":"queue","mode":"1v1","class":"nightblade","stats":{stats}}}"#
        ))
        .unwrap()
    };
    assert_eq!(choices(1, &both(&build(1, 1, 1))).unwrap().len(), 2);
    assert!(choices(1, &both(&build(200, 0, 0))).is_err());
    // Naming none asks for none.
    for none in [
        r#"{"type":"queue","mode":"1v1"}"#,
        r#"{"type":"queue","mode":"1v1","stats":null}"#,
    ] {
        assert!(choices(1, &parse(none).unwrap()).unwrap().is_empty());
    }
    for bad in [
        r#"{"type":"set_stats"}"#,
        r#"{"type":"set_stats","stats":{"cast_speed":1,"crit":1}}"#,
        r#"{"type":"set_stats","stats":{"cast_speed":1,"crit":1,"defense":1,"ruin":0,"mastery":1}}"#,
        r#"{"type":"set_stats","stats":{"cast_speed":1.5,"crit":1,"defense":1,"ruin":0}}"#,
        r#"{"type":"set_stats","stats":{"cast_speed":"1","crit":1,"defense":1,"ruin":0}}"#,
        r#"{"type":"accept","stats":{"cast_speed":1,"crit":1,"defense":1,"ruin":0}}"#,
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
    // `set_stats` is the connection's alone.
    assert!(command(3, parse(&wrap(&build(1, 1, 1))[0]).unwrap()).is_err());
}

/// A door-formed seat has its player's build, or the default one.
#[test]
fn door_seats_have_the_chosen_build_or_the_default() {
    assert_eq!(
        door_seat(Holder::default(), false).stats,
        Some(StatPoints::default_build())
    );
    let none = Holder {
        stats: Some(StatPoints::NONE),
        ..Holder::default()
    };
    assert_eq!(door_seat(none, true).stats, Some(StatPoints::NONE));
}

#[test]
fn client_messages_parse_strictly() {
    let parse = |text: &str| serde_json::from_str::<FromClient>(text);
    assert!(matches!(
        parse(r#"{"type":"hello","guest":"ab"}"#),
        Ok(FromClient::Hello { .. })
    ));
    assert!(matches!(
        parse(r#"{"type":"join_party","code":"K7P2QX"}"#),
        Ok(FromClient::JoinParty { .. })
    ));
    assert!(matches!(
        parse(r#"{"type":"accept"}"#),
        Ok(FromClient::Accept {})
    ));
    for bad in [
        r#"{"type":"start"}"#,
        r#"{"type":"accept","seat":1}"#,
        r#"{"type":"queue","mode":"1v1","party":2}"#,
        r#"{"mode":"1v1"}"#,
        "ready",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
    assert!(command(1, parse(r#"{"type":"queue","mode":"4v4"}"#).unwrap()).is_err());
    assert!(command(1, parse(r#"{"type":"hello","guest":"ab"}"#).unwrap()).is_err());
    assert_eq!(
        serde_json::to_string(&ToClient::party(
            PartyView {
                code: Some("K7P2QX".into()),
                members: 2,
                leader: true,
                queue: Some(Queue::unranked(Mode::Team2v2)),
            },
            vec![Some("Rook#0042".into())]
        ))
        .unwrap(),
        r#"{"type":"party","code":"K7P2QX","members":2,"leader":true,"queue":"2v2","mates":["Rook#0042"]}"#
    );
    // Challenges (ADR 0060): strict fields; an overlong name names nobody.
    assert!(matches!(
        command(7, parse(r#"{"type":"challenge","handle":"Rook#0042"}"#).unwrap()),
        Ok(Command::Challenge { conn: 7, handle }) if handle == "Rook#0042"
    ));
    let long = format!(r#"{{"type":"challenge","handle":"{}"}}"#, "x".repeat(400));
    assert!(matches!(
        command(7, parse(&long).unwrap()),
        Ok(Command::Challenge { handle, .. }) if handle.is_empty()
    ));
    assert!(matches!(
        command(
            7,
            parse(r#"{"type":"answer_challenge","from":"Rook#0042","accept":false}"#).unwrap()
        ),
        Ok(Command::AnswerChallenge { accept: false, from, .. }) if from == "Rook#0042"
    ));
    assert!(matches!(
        command(7, parse(r#"{"type":"withdraw_challenge"}"#).unwrap()),
        Ok(Command::WithdrawChallenge { conn: 7 })
    ));
    for bad in [
        r#"{"type":"withdraw_challenge","handle":"Rook#0042"}"#,
        r#"{"type":"challenge"}"#,
        r#"{"type":"challenge","handle":"Rook#0042","mode":"2v2"}"#,
        r#"{"type":"answer_challenge","from":"Rook#0042"}"#,
        r#"{"type":"answer_challenge","from":"Rook#0042","accept":"yes"}"#,
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
    assert_eq!(
        serde_json::to_string(&ToClient::ChallengeEnded {
            with: "Rook#0042".into(),
            reason: "declined".into(),
        })
        .unwrap(),
        r#"{"type":"challenge_ended","with":"Rook#0042","reason":"declined"}"#
    );
    // Custom lobby requests parse strictly and reject free-form map/mode fields.
    assert!(matches!(
        parse(r#"{"type":"create_lobby","mode":"2v2"}"#),
        Ok(FromClient::CreateLobby { .. })
    ));
    assert!(matches!(
        parse(
            r#"{"type":"set_lobby_settings","settings":{"version":1,"map":"colosseum","round_seconds":600}}"#
        ),
        Ok(FromClient::SetLobbySettings { .. })
    ));
    assert!(
            parse(r#"{"type":"set_lobby_settings","settings":{"version":1,"map":"../etc/passwd","round_seconds":600}}"#)
                .is_err()
        );
    assert!(
            parse(r#"{"type":"set_lobby_settings","settings":{"version":1,"map":"colosseum","round_seconds":600,"extra":1}}"#)
                .is_err()
        );
    assert!(
        command(
            1,
            parse(r#"{"type":"set_lobby_mode","mode":"4v4"}"#).unwrap()
        )
        .is_err()
    );
}
