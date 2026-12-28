//! Handles, tags, display names, cosmetics and builds.

use super::*;

#[test]
fn handles_are_bounded_server_set_names_and_numbers() {
    let handle = Handle::new("Rook7", 42).unwrap();
    assert_eq!(handle.to_string(), "Rook7#0042");
    assert_eq!(handle.name(), "Rook7");
    for (name, number) in [
        ("ab", 1),                // too short
        ("abcdefghijklmnopq", 1), // 17: too long
        ("7rook", 1),             // starts with a digit
        ("ro ok", 1),             // space
        ("rök", 1),               // not ASCII
        ("rook", 0),              // number 0
        ("rook", MAX_HANDLE_NUMBER + 1),
    ] {
        assert!(Handle::new(name, number).is_none(), "{name:?} #{number}");
    }
    assert!(
        Handle::new("abcdefghijklmnop", MAX_HANDLE_NUMBER).is_some(),
        "16 and 9999 fit"
    );
    // The wire layout: Handles is variant 5, then the seats.
    let message = ServerMessage::Handles(vec![Some(handle), None]);
    let mut expected = vec![5, 2, 1];
    expected.extend_from_slice(b"Rook7");
    expected.extend_from_slice(&[0; 11]);
    expected.extend_from_slice(&[42, 0]);
    assert_eq!(message.encode(), expected);
    assert_eq!(ServerMessage::decode(&message.encode()), Ok(message));
}

#[test]
fn hostile_handles_are_refused_at_decode() {
    let encoded = |handles: Vec<Option<Handle>>| ServerMessage::Handles(handles).encode();
    let rook = Handle::new("Rook", 1).unwrap();
    // Seat counts outside 2..=6 or odd.
    assert!(ServerMessage::decode(&encoded(vec![Some(rook)])).is_err());
    assert!(ServerMessage::decode(&encoded(vec![None; 8])).is_err());
    assert!(ServerMessage::decode(&encoded(vec![None; 3])).is_err());
    // Bytes that no valid Handle encodes: garbage after the padding starts,
    // a space in the name, number 0.
    let mut frame = encoded(vec![Some(rook), None]);
    frame[3 + 5] = b'x'; // a byte after the zero that ends "Rook"
    let mut frame2 = encoded(vec![Some(rook), None]);
    frame2[3 + 1] = b' ';
    let mut frame3 = encoded(vec![Some(rook), None]);
    frame3[3 + 16] = 0; // number 1 -> 0
    for bad in [frame, frame2, frame3] {
        assert!(ServerMessage::decode(&bad).is_err(), "{bad:?}");
    }
}

#[test]
fn tags_are_one_flag_byte_per_seat_for_two_to_six_seats() {
    let message = ServerMessage::Tags(vec![Tags { admin: true }, Tags::default()]);
    assert_eq!(message.encode(), [6, 2, 1, 0]);
    assert_eq!(ServerMessage::decode(&message.encode()), Ok(message));
    for bad in [
        vec![6, 1, 1],
        vec![6, 3, 0, 0, 0],
        vec![6, 8, 0, 0, 0, 0, 0, 0, 0, 0],
        vec![6, 2, 2, 0],
    ] {
        assert!(ServerMessage::decode(&bad).is_err(), "{bad:?}");
    }
}

/// Display names keep a handle name's rules (ADR 0151): never a `#`, a
/// space or anything but ASCII letters and digits after a letter.
#[test]
fn display_names_keep_a_handle_names_rules() {
    for fine in ["Rook", "abc", "abcdefghijklmnop", "Gladiator7"] {
        let name = DisplayName::new(fine).unwrap();
        assert_eq!(name.as_str(), fine);
        assert!(name.is_valid());
    }
    for bad in [
        "ab",
        "abcdefghijklmnopq",
        "7Rook",
        "Rook#0001",
        "Rook Seven",
        "Ro_ok",
        "",
    ] {
        assert_eq!(DisplayName::new(bad), None, "{bad}");
    }
    let handle = Handle::new("Guest", 42).unwrap();
    assert_eq!(DisplayName::from(handle).to_string(), "Guest");
    // A decoded name with bytes after its end is refused.
    let mut bytes = postcard::to_allocvec(&DisplayName::new("Rook").unwrap()).unwrap();
    bytes[6] = b'x';
    let odd: DisplayName = postcard::from_bytes(&bytes).unwrap();
    assert!(!odd.is_valid());
}

/// Cosmetics carry ids only, within limits, one glow per class and hand
/// (ADR 0151, ADR 0150 amended).
#[test]
fn cosmetics_carry_ids_within_limits_and_one_glow_per_hand() {
    assert!(widest_cosmetics().is_valid());
    assert!(Cosmetics::default().is_valid());
    for id in ["glow-a", "title-the-steady", "a", "x9-"] {
        assert!(is_item_id(id), "{id}");
    }
    let long = "a".repeat(MAX_ITEM_ID + 1);
    for id in [
        "",
        "Glow",
        "9glow",
        "-glow",
        "glow_ember",
        "glow ember",
        long.as_str(),
    ] {
        assert!(!is_item_id(id), "{id}");
    }
    let glow = |class, off, id: &str| WornGlow {
        class: WireClass(class),
        off,
        glow: id.to_owned(),
    };
    let twice = Cosmetics {
        glows: vec![
            glow(Class::Nightblade, false, "glow-a"),
            glow(Class::Nightblade, false, "glow-b"),
        ],
        ..Cosmetics::default()
    };
    assert!(!twice.is_valid());
    let bad_title = Cosmetics {
        title: Some("The Steady".into()),
        ..Cosmetics::default()
    };
    assert!(!bad_title.is_valid());
    let mut too_many = widest_cosmetics();
    too_many.glows.push(too_many.glows[0].clone());
    assert!(!too_many.is_valid());
    // A seat keeps its class's glows only.
    let both = Cosmetics {
        glows: vec![
            glow(Class::Nightblade, false, "glow-a"),
            glow(Class::Gladiator, true, "glow-b"),
            glow(Class::Nightblade, true, "glow-c"),
        ],
        ..Cosmetics::default()
    };
    let seat = both.for_class(Class::Nightblade);
    assert_eq!(
        seat.glows
            .iter()
            .map(|g| g.glow.as_str())
            .collect::<Vec<_>>(),
        ["glow-a", "glow-c"]
    );
    // A relay or member with invalid cosmetics does not decode.
    let relay = ServerMessage::Cosmetics(vec![twice.clone(), Cosmetics::default()]).encode();
    assert_eq!(ServerMessage::decode(&relay), Err(DecodeError::OverLimit));
    let odd = ServerMessage::Cosmetics(vec![Cosmetics::default(); 3]).encode();
    assert_eq!(ServerMessage::decode(&odd), Err(DecodeError::OverLimit));
    let member = ServerMessage::Member(Box::new(Member {
        cosmetics: twice,
        ..sample_member()
    }))
    .encode();
    assert_eq!(ServerMessage::decode(&member), Err(DecodeError::OverLimit));
    let restyle = ClientMessage::Restyle {
        ticket: vec![0; MAX_TICKET + 1],
    }
    .encode();
    assert_eq!(ClientMessage::decode(&restyle), Err(DecodeError::OverLimit));
}

/// The variants a page tells apart by their first byte keep their places
/// (`web/src/domain/network.ts`): `Cosmetics` is server variant 12 and
/// `Restyle` client variant 5.
#[test]
fn cosmetics_and_restyle_variants_keep_their_places() {
    assert_eq!(
        ServerMessage::Cosmetics(vec![Cosmetics::default(); 2]).encode()[0],
        12
    );
    assert_eq!(
        ClientMessage::Restyle {
            ticket: vec![0xab, 0xcd]
        }
        .encode(),
        [5, 2, 0xab, 0xcd]
    );
}

/// ADR 0168: a build survives the wire within the budget and is refused
/// over it, in every message that carries one; its delta holds it only when
/// it changed.
#[test]
fn builds_round_trip_within_the_budget_and_never_over_it() {
    let budget = arena_sim::data::CombatData::embedded().rules().stats.points as u8;
    let build = |cast_speed, crit, defense| {
        WireStats(StatPoints {
            cast_speed,
            crit,
            defense,
            ruin: 0,
        })
    };
    let ruin = |ruin| {
        WireStats(StatPoints {
            ruin,
            ..StatPoints::NONE
        })
    };
    let hello = |stats| ClientMessage::Hello {
        protocol: PROTOCOL_VERSION,
        ticket: vec![1, 2],
        appearance: None,
        class: Some(WireClass(Class::Gladiator)),
        stats,
    };
    let full = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let mut next = full.clone();
    next.tick += 1;
    for (stats, ok) in [
        (build(0, 0, 0), true),
        (WireStats(StatPoints::default_build()), true),
        (build(budget, 0, 0), true),
        (build(0, budget, 0), true),
        (build(1, 0, budget - 1), true),
        (ruin(budget), true),
        (ruin(budget + 1), false),
        (build(1, 0, budget), false),
        (build(budget + 1, 0, 0), false),
        // Together they would wrap a byte to within the budget.
        (build(255, 1, 0), false),
        (build(255, 255, 255), false),
    ] {
        let set = ClientMessage::SetStats { stats };
        let hello = hello(Some(stats));
        for message in [set, hello] {
            let decoded = ClientMessage::decode(&message.encode());
            if ok {
                assert_eq!(decoded, Ok(message));
            } else {
                assert_eq!(decoded, Err(DecodeError::Malformed), "{stats:?}");
            }
        }
        // In a snapshot, seen by every recipient, under a hash that covers
        // it.
        let mut arena = colosseum(1);
        assert_eq!(arena.set_stats(1, stats.0), ok);
        if ok {
            let snapshot = Snapshot::capture(&arena, 0, Vec::new(), &[true, true]);
            for viewer in [Some(0), Some(1), None] {
                let view = snapshot.clone().view(viewer);
                let frame = ServerMessage::Snapshot(view.clone()).encode();
                assert_eq!(
                    ServerMessage::decode(&frame),
                    Ok(ServerMessage::Snapshot(view.clone()))
                );
                assert_eq!(view.fighters[1].stats, stats);
                assert_eq!(view.shared_hash(), view.hash);
            }
            assert_eq!(snapshot.hash == full.hash, stats == build(0, 0, 0));
        } else {
            let mut forged = full.clone();
            forged.fighters[1].stats = stats;
            assert_eq!(
                ServerMessage::decode(&ServerMessage::Snapshot(forged).encode()),
                Err(DecodeError::Malformed)
            );
        }
        // A delta: the mask bit and four bytes, only when it changed.
        next.fighters[1].stats = stats;
        let (delta, _) = delta::SnapshotDelta::from_pair(&full, &next).unwrap();
        let changed = stats != full.fighters[1].stats;
        assert_eq!(delta.fighters[0].mask & delta::MASK_STATS, 0);
        assert_eq!(delta.fighters[1].mask & delta::MASK_STATS != 0, changed);
        let applied = delta::SnapshotDelta::apply(&full, &delta.encode());
        if ok {
            assert_eq!(applied, Ok(next.clone()));
        } else {
            assert_eq!(applied, Err(DecodeError::Malformed));
        }
        if ok && changed {
            // Unchanged since: nothing of it is sent, and it stays.
            let mut later = next.clone();
            later.tick += 1;
            let (delta, _) = delta::SnapshotDelta::from_pair(&next, &later).unwrap();
            assert_eq!(delta.fighters[1].mask & delta::MASK_STATS, 0);
            assert_eq!(
                delta::SnapshotDelta::apply(&next, &delta.encode()),
                Ok(later)
            );
        }
    }
}
