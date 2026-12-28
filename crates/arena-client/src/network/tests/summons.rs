//! Summons in local numbering, from either seat.
use arena_protocol::{ClientMessage, ServerMessage, Snapshot};
use arena_sim::arena::{Arena, ArenaCommand};
use arena_sim::spells::SpellId;
use bevy::prelude::*;

use crate::network::seats::SummonPlaces;
use crate::network::tests::{feed, joined, layout};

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
