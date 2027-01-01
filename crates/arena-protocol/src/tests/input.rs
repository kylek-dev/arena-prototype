//! The input frame and how held inputs merge.

use super::*;

/// The attack input crosses as a target alone (ADR 0125): merged into the
/// slot it is the rules' `CastAction::Attack`, carrying the cast buffer a
/// caster's basic spell uses; any action decodes as valid.
#[test]
fn the_attack_input_merges_as_the_rules_attack() {
    let frame = InputFrame {
        seq: 1,
        action: WireAction::Attack { target: 1 },
        cast_buffer: 2,
        ..InputFrame::default()
    };
    assert!(frame.action.is_valid());
    let mut slot = arena_sim::arena::ActorInput::default();
    frame.merge_into(&mut slot);
    assert_eq!(
        slot.action,
        Some(arena_sim::arena::CastAction::Attack { target: 1 })
    );
    assert_eq!(slot.cast_buffer_ticks, 2);
    let message = ClientMessage::Input(frame);
    assert_eq!(ClientMessage::decode(&message.encode()), Ok(message));
}

/// A buff cancel crosses in the input (protocol 50, ADR 0146): it
/// round-trips, merges into the slot beside the frame's action, and a later
/// frame without one keeps it until the tick; decoding accepts the
/// `AuraRemoved` (`Cancelled`) the rules send for it, of a buff but not of a
/// debuff no other rule cancels.
#[test]
fn an_aura_cancel_crosses_in_the_input_and_merges_beside_the_action() {
    let renew = WireSpell::named("test_renew");
    let frame = InputFrame {
        seq: 9,
        action: InputFrame::pulse(1),
        cancel_aura: Some(renew),
        ..InputFrame::default()
    };
    let message = ClientMessage::Input(frame);
    assert_eq!(ClientMessage::decode(&message.encode()), Ok(message));
    let mut slot = ActorInput::default();
    frame.merge_into(&mut slot);
    InputFrame {
        seq: 10,
        ..InputFrame::default()
    }
    .merge_into(&mut slot);
    assert_eq!(slot.cancel_aura, Some(SpellId::named("test_renew")));
    assert_eq!(slot.action, ActorInput::pulse(1));
    // A spell index the data lacks never decodes.
    let mut bytes = ClientMessage::Input(InputFrame {
        cancel_aura: Some(renew),
        ..InputFrame::default()
    })
    .encode();
    bytes.truncate(bytes.len() - postcard::to_allocvec(&renew).unwrap().len());
    bytes.extend(postcard::to_allocvec(&u16::MAX).unwrap());
    assert!(ClientMessage::decode(&bytes).is_err());
    // The removal the rules send decodes for a buff, not for a debuff.
    let removal = |spell: &str| {
        let spell = SpellId::named(spell);
        let effect = (0..8)
            .find(|&effect| arena_sim::auras::aura_spec(spell, effect).is_some())
            .unwrap();
        WireEvent::AuraRemoved {
            actor: 0,
            target: 0,
            spell: spell.into(),
            effect,
            reason: WireAuraRemoval::Cancelled,
        }
    };
    let classes = [Class::TestMelee; 2];
    assert!(removal("test_renew").is_valid(&classes));
    assert!(removal("test_veil").is_valid(&classes));
    assert!(!removal("test_venom").is_valid(&classes));
}

#[test]
fn merged_inputs_keep_one_command_of_each_kind_and_never_lose_a_press() {
    let mut slot = ActorInput::default();
    input(1).merge_into(&mut slot);
    InputFrame {
        seq: 2,
        movement: [5, 6],
        facing: 9,
        jump: false,
        action: WireAction::None,
        view_tick: 0,
        cast_buffer: 0,
        target: Some(5),
        cancel_aura: None,
    }
    .merge_into(&mut slot);
    assert_eq!(
        slot,
        ActorInput {
            movement: Some(Axes { x: 5, z: 6 }),
            facing: Some(9),
            jump: true,
            action: ActorInput::pulse(3),
            rewind_ticks: 0,
            cast_buffer_ticks: 0,
            // The latest frame's selection, not the press's target.
            selected: Some(Some(5)),
            cancel_aura: None,
        }
    );
    InputFrame {
        action: WireAction::Cast {
            spell: WireSpell::named("rift_bolt"),
            target: Some(1),
        },
        ..InputFrame::default()
    }
    .merge_into(&mut slot);
    assert_eq!(
        slot.action,
        Some(CastAction::Cast {
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        }),
        "the latest combat action wins"
    );
    InputFrame {
        action: WireAction::CancelCast,
        ..InputFrame::default()
    }
    .merge_into(&mut slot);
    assert_eq!(slot.action, Some(CastAction::Cancel));
    // A cast carries its frame's cast buffer, capped by the rules.
    for (sent, kept) in [
        (7, 7),
        (max_cast_buffer_ticks(), max_cast_buffer_ticks()),
        (u8::MAX, 12),
    ] {
        let mut slot = ActorInput::default();
        InputFrame {
            action: InputFrame::pulse(1),
            cast_buffer: sent,
            ..InputFrame::default()
        }
        .merge_into(&mut slot);
        assert_eq!(slot.cast_buffer_ticks, kept);
    }
    // A client-chosen target is only intent: the rules still judge it.
    let mut arena = colosseum(1);
    let mut slot = ActorInput::default();
    InputFrame {
        action: InputFrame::pulse(u8::MAX),
        ..InputFrame::default()
    }
    .merge_into(&mut slot);
    assert_eq!(
        arena.advance(&[slot]),
        vec![
            ArenaEvent::Moved { actor: 0 },
            ArenaEvent::Rejected {
                actor: 0,
                reason: Rejection::InvalidTarget
            }
        ]
    );
}

/// Ground casts on the wire (ADR 0101): a point round-trips and merges into
/// the rules' `CastAt`; decoding refuses a point beyond the bounds, a point
/// on a spell that is not a ground spell, a ground spell without a point,
/// and a snapshot whose cast breaks the same rule.
#[test]
fn ground_points_decode_only_for_ground_spells_and_in_bounds() {
    let blast = WireSpell::named("test_ground_blast");
    let frame = |action: WireAction| {
        ClientMessage::Input(InputFrame {
            seq: 1,
            action,
            cast_buffer: 4,
            ..InputFrame::default()
        })
    };
    let edge = arena_sim::arena::MAX_GROUND_COORD;
    for (point, turn) in [
        (WirePoint { x: 0, z: 0 }, 0),
        (WirePoint { x: edge, z: -edge }, 2_730),
        (WirePoint { x: -edge, z: edge }, u16::MAX),
    ] {
        let message = frame(WireAction::CastAt {
            spell: blast,
            point,
            turn,
        });
        assert_eq!(
            ClientMessage::decode(&message.encode()),
            Ok(message.clone())
        );
        let ClientMessage::Input(input) = message else {
            unreachable!()
        };
        let mut slot = ActorInput::default();
        input.merge_into(&mut slot);
        assert_eq!(
            slot.action,
            Some(CastAction::CastAt {
                spell: SpellId::named("test_ground_blast"),
                point: point.into(),
                turn,
            })
        );
        assert_eq!(slot.cast_buffer_ticks, 4.min(max_cast_buffer_ticks()));
    }
    // A coordinate a millimetre past the bounds, either way, on either axis.
    for point in [
        WirePoint { x: edge + 1, z: 0 },
        WirePoint { x: 0, z: -edge - 1 },
        WirePoint {
            x: i32::MIN,
            z: i32::MAX,
        },
    ] {
        assert_eq!(
            ClientMessage::decode(
                &frame(WireAction::CastAt {
                    spell: blast,
                    point,
                    turn: 0,
                })
                .encode()
            ),
            Err(DecodeError::Malformed),
            "{point:?}"
        );
        assert!(
            postcard::from_bytes::<WirePoint>(&postcard::to_allocvec(&point).unwrap()).is_err()
        );
    }
    // A point on a unit spell, and a ground spell at a unit or at nothing.
    for action in [
        WireAction::CastAt {
            spell: WireSpell::named("pulse"),
            point: WirePoint { x: 0, z: 0 },
            turn: 0,
        },
        WireAction::Cast {
            spell: blast,
            target: Some(1),
        },
        WireAction::Cast {
            spell: blast,
            target: None,
        },
    ] {
        assert_eq!(
            ClientMessage::decode(&frame(action).encode()),
            Err(DecodeError::OverLimit),
            "{action:?}"
        );
    }
    // Snapshots: a ground cast keeps its point, and a cast breaking the rule
    // (a ground cast without a point, a point on another spell) is refused.
    let mut arena = Arena::seated(
        arena_map::colosseum().layout,
        &[
            arena_sim::classes::Class::TestMelee,
            arena_sim::classes::Class::Test,
        ],
    )
    .unwrap();
    let point = arena_sim::arena::Position {
        x: arena.fighters()[0].position.x,
        z: arena.fighters()[0].position.z + 4_000,
    };
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: SpellId::named("test_ground_mend"),
        point,
    }]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    let snapshot = Snapshot::capture(&arena, 0, Vec::new(), &[true, true]);
    assert_eq!(
        snapshot.fighters[0].active_cast.and_then(|cast| cast.point),
        Some(point.into())
    );
    let message = ServerMessage::Snapshot(snapshot.clone());
    assert_eq!(ServerMessage::decode(&message.encode()), Ok(message));
    let broken = |edit: fn(&mut WireCast)| {
        let mut snapshot = snapshot.clone();
        edit(snapshot.fighters[0].active_cast.as_mut().unwrap());
        ServerMessage::decode(&ServerMessage::Snapshot(snapshot).encode())
    };
    assert_eq!(
        broken(|cast| cast.point = None),
        Err(DecodeError::OverLimit)
    );
    assert_eq!(
        broken(|cast| cast.target = Some(1)),
        Err(DecodeError::OverLimit)
    );
}
