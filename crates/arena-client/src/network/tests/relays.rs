//! Looks, names, tags and scores relayed by the server, in local order.
use arena_protocol::{PROTOCOL_VERSION, ServerMessage, Snapshot, Welcome, WireResult};
use arena_sim::arena::{Arena, RoundResult};
use bevy::prelude::*;

use crate::network::Phase;
use crate::network::seats::seat_order;
use crate::network::tests::{colosseum_hash, feed, joined, layout, snapshot, styled, welcome};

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
    assert!(!session.peopled(), "greeted, but nobody is known yet");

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
        crate::network::page::handles_json(session.handles()),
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
        crate::network::page::tags_json(session.tags()),
        r#"[{"admin":false},{"admin":true},{"admin":true},{"admin":false}]"#
    );
    assert_eq!(crate::network::page::tags_json(&[]), "null");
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
        crate::network::page::cosmetics_json(session.cosmetics()),
        r#"[null,{"glows":{"nightblade.off":"glow-any"},"name":"AshShown","title":"title-the-steady"},null,{"glows":{"nightblade.off":"glow-any"},"name":"BoShown","title":"title-the-steady"}]"#
    );
    assert_eq!(
        crate::network::page::cosmetics_json(&vec![Cosmetics::default(); 2]),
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
