//! Events: who is sent which, and the impossible ones refused.

use super::*;

/// One of each event added in protocols 19 and 20, in variant order, each
/// valid in a 1v1 (actors 0 and 1).
pub(super) fn reserved_and_new_events() -> Vec<WireEvent> {
    let pulse = WireSpell::named("pulse");
    let blight = WireSpell::named("blight");
    let slumber = WireSpell::named("slumber");
    let clout = WireSpell::named("clout");
    vec![
        WireEvent::AuraApplied {
            actor: 0,
            target: 1,
            spell: blight,
            effect: 0,
            duration_ticks: 180,
        },
        WireEvent::AuraRefreshed {
            actor: 0,
            target: 1,
            spell: blight,
            effect: 0,
            duration_ticks: 180,
        },
        WireEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: blight,
            effect: 0,
            reason: WireAuraRemoval::Expired,
        },
        WireEvent::ControlApplied {
            actor: 0,
            target: 1,
            spell: slumber,
            control: WireControl::Incapacitate,
            duration_ticks: 180,
        },
        WireEvent::ControlBroken {
            actor: 0,
            target: 1,
            spell: slumber,
            control: WireControl::Incapacitate,
            by: Some(1),
        },
        WireEvent::Absorbed {
            actor: 1,
            target: 0,
            amount: 30_000,
            source: WireSource::Spell(pulse),
            shield_caster: 0,
            shield: WireSpell::named("test_ward"),
        },
        WireEvent::Dispelled {
            actor: 1,
            target: 0,
            spell: WireSpell::named("test_guardbreak"),
            aura_caster: 0,
            aura: WireSpell::named("test_ward"),
        },
        // 28: from a spell that moves that way, between points in bounds
        // (ADR 0106).
        WireEvent::Displaced {
            actor: 1,
            target: 0,
            spell: WireSpell::named("test_shove"),
            kind: WireDisplacement::Knockback,
            from: [-arena_sim::arena::MAX_GROUND_COORD, 0],
            to: [arena_sim::arena::MAX_GROUND_COORD, -1],
        },
        // 32: a player's spell that raises that kind (ADR 0110).
        WireEvent::Summoned {
            actor: 1,
            unit: 0,
            spell: WireSpell::named("test_raise"),
            kind: ghoul_kind(),
        },
        WireEvent::Died {
            actor: 1,
            killer: Some(0),
            source: Some(WireSource::Periodic(blight)),
        },
        WireEvent::ControlResisted {
            actor: 0,
            target: 1,
            spell: clout,
            control: WireControl::Stun,
            reason: WireResisted::Diminished,
        },
    ]
}

#[test]
fn recipients_see_only_their_own_rejections_and_no_movement_noise() {
    let mut arena = colosseum(1);
    let events = arena.step(&[
        ArenaCommand::Move {
            actor: 0,
            x: 0,
            z: -1000,
        },
        ArenaCommand::Jump { actor: 1 },
        ArenaCommand::Attack {
            actor: 0,
            target: 1,
        },
        ArenaCommand::Attack {
            actor: 1,
            target: 1,
        },
    ]);
    let seen = |recipient| -> Vec<WireEvent> {
        events
            .iter()
            .filter_map(|event| WireEvent::for_recipient(event, recipient))
            .collect()
    };
    assert_eq!(
        seen(0),
        vec![
            WireEvent::Jumped { actor: 1 },
            WireEvent::Rejected(WireRejection::OutOfRange)
        ]
    );
    assert_eq!(
        seen(1),
        vec![
            WireEvent::Jumped { actor: 1 },
            WireEvent::Rejected(WireRejection::InvalidTarget)
        ]
    );
    // Cast/interrupt/heal events translate cleanly and drop out-of-range actor indices.
    assert_eq!(
        WireEvent::for_recipient(
            &ArenaEvent::CastStarted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
                duration_ticks: 45,
            },
            1
        ),
        Some(WireEvent::CastStarted {
            actor: 0,
            spell: WireSpell::named("rift_bolt"),
            target: Some(1),
            duration_ticks: 45,
        })
    );
    assert_eq!(
        WireEvent::for_recipient(
            &ArenaEvent::CastInterrupted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                reason: InterruptReason::Interrupted,
                by: Some(Interrupter {
                    actor: 1,
                    spell: SpellId::named("quell"),
                    lockout_ticks: 60
                }),
            },
            0
        ),
        Some(WireEvent::CastInterrupted {
            actor: 0,
            spell: WireSpell::named("rift_bolt"),
            reason: WireInterruptReason::Interrupted,
            by: Some(WireInterrupter {
                actor: 1,
                spell: WireSpell::named("quell"),
                lockout_ticks: 60
            }),
        })
    );
    assert_eq!(
        WireEvent::for_recipient(
            &ArenaEvent::Healed {
                actor: 0,
                target: 2,
                amount: 30,
                source: Source::Spell(SpellId::named("mend")),
                critical: false,
            },
            1
        ),
        Some(WireEvent::Healed {
            actor: 0,
            target: 2,
            amount: 30,
            source: WireSource::Spell(WireSpell::named("mend")),
            critical: false,
        })
    );
    // Scripted commands naming impossible actors never reach anyone.
    assert_eq!(
        WireEvent::for_recipient(&ArenaEvent::Jumped { actor: 300 }, 0),
        None
    );
    assert_eq!(
        WireEvent::for_recipient(
            &ArenaEvent::Rejected {
                actor: usize::MAX,
                reason: Rejection::InvalidActor
            },
            0
        ),
        None
    );
    assert_eq!(
        WireEvent::for_recipient(&ArenaEvent::Finished(RoundResult::Draw), 3),
        Some(WireEvent::Finished(WireResult::Draw))
    );
    assert_eq!(
        WireEvent::for_recipient(&ArenaEvent::Finished(RoundResult::TimeLimitDraw), 3),
        Some(WireEvent::Finished(WireResult::TimeLimitDraw))
    );
}

/// `bytes` with the one-byte spell index at `at` replaced by
/// [`past_every_spell`].
fn with_spell_past(bytes: &[u8], at: usize) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes.splice(at..=at, past_every_spell());
    bytes
}

fn frame_with_event_bytes(event: &[u8]) -> Vec<u8> {
    let base = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let mut frame = ServerMessage::Snapshot(base).encode();
    assert_eq!(frame.pop(), Some(0), "events are last, empty");
    frame.extend([1, 1]);
    frame.extend(event);
    frame
}

/// The kind Test Raise raises (its unit's place in the data's units, which
/// a class's units ahead of the fixture's move).
fn ghoul_kind() -> u16 {
    arena_sim::spells::SummonId::named("test_ghoul")
        .expect("the fixture's ghoul")
        .index() as u16
}

#[test]
fn every_new_event_round_trips_and_malformed_bytes_are_refused() {
    let base = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let count = SpellId::count();
    // Per event: the byte of a spell index, and the byte of an enum with its
    // first value out of range.
    let at: [(usize, Option<(usize, u8)>); 11] = [
        (3, None),
        (3, None),
        // 37: `Consumed` is reason 5, so 6 is past the last.
        (3, Some((5, 6))),
        (3, Some((4, 6))),
        (3, Some((4, 6))),
        (7, Some((6, 4))),
        (3, None),
        // 28: `Dash` is kind 5, so 6 is past the last.
        (3, Some((4, 6))),
        (3, None),
        (6, Some((5, 4))),
        // 20: `ControlResisted`, its reason past `Immune` too (below).
        (3, Some((4, 6))),
    ];
    for (event, (spell_at, enum_at)) in reserved_and_new_events().into_iter().zip(at) {
        let snapshot = Snapshot {
            events: vec![TickEvent { tick: 1, event }],
            ..base.clone()
        };
        let frame = ServerMessage::Snapshot(snapshot.clone()).encode();
        assert_eq!(
            ServerMessage::decode(&frame),
            Ok(ServerMessage::Snapshot(snapshot)),
            "{event:?}"
        );
        let bytes = postcard::to_allocvec(&event).unwrap();
        assert_eq!(frame_with_event_bytes(&bytes), frame);
        // Truncated, an unknown event variant, a spell the data lacks, an
        // enum past its last value: all malformed.
        let malformed = |bytes: &[u8]| {
            assert_eq!(
                ServerMessage::decode(&frame_with_event_bytes(bytes)),
                Err(DecodeError::Malformed),
                "{event:?} as {bytes:?}"
            );
        };
        malformed(&bytes[..bytes.len() - 1]);
        let mut unknown = bytes.clone();
        unknown[0] = 24;
        malformed(&unknown);
        // The spell index is a varint: one byte below 128, else two (the
        // data's spells past 127), which moves what follows it by one.
        let wide = usize::from(bytes[spell_at] >= 0x80);
        let index = if wide == 1 {
            usize::from(bytes[spell_at] & 0x7F) | usize::from(bytes[spell_at + 1]) << 7
        } else {
            usize::from(bytes[spell_at])
        };
        assert!(
            index < count && (wide == 0 || bytes[spell_at + 1] < 0x80),
            "{event:?}: byte {spell_at} is a spell"
        );
        let mut past = bytes.clone();
        past.splice(spell_at..=spell_at + wide, past_every_spell());
        malformed(&past);
        if let Some((at, value)) = enum_at {
            let mut out_of_range = bytes.clone();
            out_of_range[if at > spell_at { at + wide } else { at }] = value;
            malformed(&out_of_range);
        }
    }
    // 24: a zone's tick heals as a periodic source, its end hits as the
    // spell; not the other way round.
    let font = WireSpell::named("test_ground_font");
    let eddy = WireSpell::named("test_ground_eddy");
    assert!(WireSource::Periodic(font).is_valid(true, false));
    assert!(!WireSource::Periodic(font).is_valid(false, false));
    assert!(WireSource::Spell(eddy).is_valid(false, false));
    assert!(!WireSource::Periodic(eddy).is_valid(false, false));
    // 24: `AreaResolved` round trips for a telegraphed spell only; a spell
    // the data lacks, or one without a delay, is refused.
    let flare = WireSpell::named("test_ground_flare");
    let resolved = WireEvent::AreaResolved {
        actor: 1,
        spell: flare,
    };
    let snapshot = Snapshot {
        events: vec![TickEvent {
            tick: 1,
            event: resolved,
        }],
        ..base.clone()
    };
    let frame = ServerMessage::Snapshot(snapshot.clone()).encode();
    assert_eq!(
        ServerMessage::decode(&frame),
        Ok(ServerMessage::Snapshot(snapshot))
    );
    let bytes = postcard::to_allocvec(&resolved).unwrap();
    assert!(ServerMessage::decode(&frame_with_event_bytes(&with_spell_past(&bytes, 2))).is_err());
    for bad in ["test_ground_font", "pulse"] {
        let bytes = postcard::to_allocvec(&WireEvent::AreaResolved {
            actor: 1,
            spell: WireSpell::named(bad),
        })
        .unwrap();
        assert!(ServerMessage::decode(&frame_with_event_bytes(&bytes)).is_err());
    }
    let mut far = bytes.clone();
    far[1] = 2;
    assert!(ServerMessage::decode(&frame_with_event_bytes(&far)).is_err());
    // 20: a resist reason past `Rooted` (34) is malformed; `Rooted` in a
    // `ControlResisted` is one the rules never send.
    let resisted = reserved_and_new_events().pop().unwrap();
    let mut bytes = postcard::to_allocvec(&resisted).unwrap();
    assert_eq!(bytes[0], 18);
    // The reason is last (the spell index before it may take two bytes).
    let reason = bytes.len() - 1;
    bytes[reason] = 3;
    assert_eq!(
        ServerMessage::decode(&frame_with_event_bytes(&bytes)),
        Err(DecodeError::Malformed)
    );
    bytes[reason] = 2;
    assert_eq!(
        ServerMessage::decode(&frame_with_event_bytes(&bytes)),
        Err(DecodeError::OverLimit)
    );
}

#[test]
fn events_the_rules_could_not_send_are_refused() {
    let base = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let pulse = WireSpell::named("pulse");
    let blight = WireSpell::named("blight");
    let slumber = WireSpell::named("slumber");
    let wellspring = WireSpell::named("wellspring");
    let kinbond = WireSpell::named("test_kinbond");
    let transfer = |from, to, kind, link, amount| WireEvent::Transferred {
        actor: 1,
        from,
        to,
        amount,
        kind,
        link,
    };
    let aura = |actor, target, spell, effect, duration_ticks| WireEvent::AuraApplied {
        actor,
        target,
        spell,
        effect,
        duration_ticks,
    };
    // The fixture's Test Tear (the Riftcaller's Tear is kind 0).
    let test_tear = arena_sim::anchors::AnchorKind::named("test_tear")
        .unwrap()
        .0;
    let anchor = |actor, kind, at, change| WireEvent::Anchor {
        actor,
        kind,
        at,
        change,
    };
    let raises = WireSpell::named("test_wall");
    let wall = |actor, spell, change| WireEvent::Wall {
        actor,
        spell,
        change,
    };
    let bad = [
        // Actors outside the roster, in every field that names one.
        aura(2, 1, blight, 0, 180),
        WireEvent::AuraRefreshed {
            actor: 0,
            target: 2,
            spell: blight,
            effect: 0,
            duration_ticks: 180,
        },
        WireEvent::ControlBroken {
            actor: 0,
            target: 1,
            spell: slumber,
            control: WireControl::Incapacitate,
            by: Some(2),
        },
        WireEvent::Absorbed {
            actor: 1,
            target: 0,
            amount: 1,
            source: WireSource::AutoAttack,
            shield_caster: 2,
            shield: WireSpell::named("test_ward"),
        },
        WireEvent::Dispelled {
            actor: 1,
            target: 0,
            spell: WireSpell::named("test_guardbreak"),
            aura_caster: 2,
            aura: WireSpell::named("test_ward"),
        },
        // Shields (ADR 0103): an absorb by a spell without a shield, or of
        // nothing; a strip by a spell that strips none, or of an aura that
        // is no shield; a drained or stripped aura that is no shield.
        WireEvent::Absorbed {
            actor: 1,
            target: 0,
            amount: 1,
            source: WireSource::Spell(pulse),
            shield_caster: 0,
            shield: pulse,
        },
        WireEvent::Absorbed {
            actor: 1,
            target: 0,
            amount: 0,
            source: WireSource::Spell(pulse),
            shield_caster: 0,
            shield: WireSpell::named("test_ward"),
        },
        WireEvent::Dispelled {
            actor: 1,
            target: 0,
            spell: pulse,
            aura_caster: 0,
            aura: WireSpell::named("test_ward"),
        },
        WireEvent::Dispelled {
            actor: 1,
            target: 0,
            spell: WireSpell::named("test_guardbreak"),
            aura_caster: 0,
            aura: blight,
        },
        WireEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: blight,
            effect: 0,
            reason: WireAuraRemoval::Broken,
        },
        // A cleanse takes no buff, a purge no debuff (ADR 0105).
        WireEvent::Dispelled {
            actor: 0,
            target: 0,
            spell: WireSpell::named("test_rinse"),
            aura_caster: 0,
            aura: WireSpell::named("test_ward"),
        },
        WireEvent::Dispelled {
            actor: 1,
            target: 0,
            spell: WireSpell::named("test_lye"),
            aura_caster: 1,
            aura: WireSpell::named("test_brand"),
        },
        WireEvent::Displaced {
            actor: 1,
            target: 2,
            spell: pulse,
            kind: WireDisplacement::Pull,
            from: [0, 0],
            to: [0, 0],
        },
        WireEvent::Summoned {
            actor: 2,
            unit: 0,
            spell: WireSpell::named("test_raise"),
            kind: ghoul_kind(),
        },
        // A spell that raises nothing, a kind the data lacks, a summon
        // raising itself (ADR 0110).
        WireEvent::Summoned {
            actor: 0,
            unit: 1,
            spell: pulse,
            kind: 0,
        },
        WireEvent::Summoned {
            actor: 0,
            unit: 1,
            spell: WireSpell::named("test_raise"),
            kind: u16::MAX,
        },
        WireEvent::Summoned {
            actor: 1,
            unit: 1,
            spell: WireSpell::named("test_raise"),
            kind: ghoul_kind(),
        },
        // Only a summon despawns.
        WireEvent::Despawned {
            actor: 0,
            why: WireDespawn::Expired,
        },
        // Only a player's summon regrows (ADR 0111).
        WireEvent::Regrown { actor: 0, unit: 0 },
        WireEvent::Regrown { actor: 1, unit: 0 },
        // A move to the same unit, of nothing, by a spell with no link,
        // a share without one, a swap by a spell that does not swap
        // (ADR 0113).
        transfer(1, 1, WireTransfer::Redirected, Some(kinbond), 100),
        transfer(1, 0, WireTransfer::Redirected, Some(kinbond), 0),
        transfer(1, 0, WireTransfer::Redirected, Some(pulse), 100),
        transfer(1, 0, WireTransfer::Shared, None, 100),
        transfer(1, 0, WireTransfer::Swapped, Some(kinbond), 100),
        transfer(1, 2, WireTransfer::Echoed, Some(kinbond), 100),
        // A jump from a unit to itself, or of a spell that does not spread;
        // a consume of an aura no spell consumes (ADR 0116).
        WireEvent::Spread {
            actor: 0,
            from: 1,
            to: 1,
            spell: WireSpell::named("test_fever"),
        },
        WireEvent::Spread {
            actor: 0,
            from: 1,
            to: 0,
            spell: blight,
        },
        WireEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: blight,
            effect: 0,
            reason: WireAuraRemoval::Consumed,
        },
        // A leashless link does not break, nor a link that is no bond
        // move.
        WireEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: WireSpell::named("test_communion"),
            effect: 0,
            reason: WireAuraRemoval::Broken,
        },
        WireEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: WireSpell::named("test_shade_pact"),
            effect: 0,
            reason: WireAuraRemoval::Cancelled,
        },
        WireEvent::Died {
            actor: 1,
            killer: Some(2),
            source: Some(WireSource::Spell(pulse)),
        },
        WireEvent::CastInterrupted {
            actor: 0,
            spell: WireSpell::named("rift_bolt"),
            reason: WireInterruptReason::Interrupted,
            by: Some(WireInterrupter {
                actor: 2,
                spell: WireSpell::named("quell"),
                lockout_ticks: 60,
            }),
        },
        // An aura its spell does not leave, an effect index past the
        // spell's or the limit, and a zero duration.
        aura(0, 1, pulse, 0, 180),
        aura(0, 1, blight, 1, 180),
        aura(0, 1, blight, u8::MAX, 180),
        aura(0, 1, blight, 0, 0),
        WireEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: blight,
            effect: 3,
            reason: WireAuraRemoval::Expired,
        },
        // Crowd control its spell does not apply.
        WireEvent::ControlApplied {
            actor: 0,
            target: 1,
            spell: slumber,
            control: WireControl::Stun,
            duration_ticks: 180,
        },
        WireEvent::ControlApplied {
            actor: 0,
            target: 1,
            spell: slumber,
            control: WireControl::Incapacitate,
            duration_ticks: 0,
        },
        WireEvent::ControlBroken {
            actor: 0,
            target: 1,
            spell: blight,
            control: WireControl::Incapacitate,
            by: None,
        },
        // A periodic pulse of a spell that does not pulse that way.
        WireEvent::Hit {
            actor: 0,
            target: 1,
            damage: 5,
            source: WireSource::Periodic(pulse),
            critical: false,
        },
        WireEvent::Hit {
            actor: 0,
            target: 1,
            damage: 5,
            source: WireSource::Periodic(wellspring),
            critical: false,
        },
        WireEvent::Healed {
            actor: 0,
            target: 1,
            amount: 5,
            source: WireSource::Periodic(blight),
            critical: false,
        },
        // A killing blow with a killer but no source, or a source but no
        // killer.
        WireEvent::Died {
            actor: 1,
            killer: Some(0),
            source: None,
        },
        WireEvent::Died {
            actor: 1,
            killer: None,
            source: Some(WireSource::Environment),
        },
        // Ground anchors (ADR 0117): a kind the data lacks, a point off
        // the floor, an owner outside the roster, opened by a spell that
        // opens none, consumed by one that only opens it.
        anchor(
            0,
            u8::try_from(arena_sim::anchors::AnchorKind::count()).unwrap(),
            [0, 0],
            WireAnchorChange::Expired,
        ),
        anchor(
            0,
            test_tear,
            [arena_sim::arena::MAX_GROUND_COORD + 1, 0],
            WireAnchorChange::Expired,
        ),
        anchor(2, test_tear, [0, 0], WireAnchorChange::Dropped),
        anchor(0, test_tear, [0, 0], WireAnchorChange::Opened(pulse)),
        anchor(
            0,
            test_tear,
            [0, 0],
            WireAnchorChange::Consumed(WireSpell::named("test_score")),
        ),
        // Walls (ADR 0232): of a spell that raises none, an owner outside
        // the roster, struck by its owner, for nothing or for more than it
        // has.
        wall(0, pulse, WireWallChange::Raised),
        wall(2, raises, WireWallChange::Gone),
        wall(0, raises, WireWallChange::Broken { by: 0 }),
        wall(0, raises, WireWallChange::Struck { by: 1, amount: 0 }),
        wall(
            0,
            raises,
            WireWallChange::Struck {
                by: 1,
                amount: u32::MAX,
            },
        ),
    ];
    for event in bad {
        let snapshot = Snapshot {
            events: vec![TickEvent { tick: 1, event }],
            ..base.clone()
        };
        assert_eq!(
            ServerMessage::decode(&ServerMessage::Snapshot(snapshot).encode()),
            Err(DecodeError::OverLimit),
            "{event:?}"
        );
    }
    // The same kinds, valid: periodic pulses of the right kind, and a death
    // with no killing blow known.
    for event in [
        WireEvent::Hit {
            actor: 0,
            target: 1,
            damage: 5,
            source: WireSource::Periodic(blight),
            critical: false,
        },
        WireEvent::Healed {
            actor: 0,
            target: 1,
            amount: 5,
            source: WireSource::Periodic(wellspring),
            critical: false,
        },
        WireEvent::Died {
            actor: 1,
            killer: None,
            source: None,
        },
        // Dispels (ADR 0105): a purge takes any buff, a cleanse any
        // debuff, each with its aura's removal (a heal over time included).
        WireEvent::Dispelled {
            actor: 0,
            target: 1,
            spell: WireSpell::named("test_lye"),
            aura_caster: 1,
            aura: WireSpell::named("test_renew"),
        },
        WireEvent::Dispelled {
            actor: 1,
            target: 1,
            spell: WireSpell::named("test_rinse"),
            aura_caster: 0,
            aura: WireSpell::named("test_brand"),
        },
        WireEvent::Dispelled {
            actor: 1,
            target: 1,
            spell: WireSpell::named("test_shoulder"),
            aura_caster: 0,
            aura: WireSpell::named("test_gash"),
        },
        WireEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: wellspring,
            effect: 0,
            reason: WireAuraRemoval::Dispelled,
        },
        // Links (ADR 0113): each move by a link of its kind, a guard's
        // share by none; a bond snapping or moving.
        transfer(1, 0, WireTransfer::Redirected, Some(kinbond), 100),
        transfer(1, 0, WireTransfer::Redirected, None, 100),
        transfer(
            1,
            0,
            WireTransfer::Shared,
            Some(WireSpell::named("test_communion")),
            1,
        ),
        transfer(0, 1, WireTransfer::Overhealed, Some(kinbond), 100),
        // Anchors (ADR 0117): opened by the spell that opens the kind,
        // consumed by those that use it, and closed by the rules.
        anchor(
            1,
            test_tear,
            [-5, 5],
            WireAnchorChange::Opened(WireSpell::named("test_score")),
        ),
        anchor(
            0,
            test_tear,
            [0, 0],
            WireAnchorChange::Consumed(WireSpell::named("test_collapse")),
        ),
        anchor(
            0,
            test_tear,
            [0, 0],
            WireAnchorChange::Consumed(WireSpell::named("test_step")),
        ),
        anchor(
            0,
            test_tear,
            [0, 0],
            WireAnchorChange::Consumed(WireSpell::named("test_rift")),
        ),
        anchor(0, test_tear, [0, 0], WireAnchorChange::Replaced),
        anchor(1, test_tear, [0, 0], WireAnchorChange::Dropped),
        transfer(
            0,
            1,
            WireTransfer::Swapped,
            Some(WireSpell::named("test_hearts")),
            100,
        ),
        WireEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: kinbond,
            effect: 0,
            reason: WireAuraRemoval::Broken,
        },
        WireEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: kinbond,
            effect: 0,
            reason: WireAuraRemoval::Cancelled,
        },
        // A strain's jump and its consume (ADR 0116), the fixture's
        // consume in a branch.
        WireEvent::Spread {
            actor: 0,
            from: 1,
            to: 0,
            spell: WireSpell::named("test_fever"),
        },
        WireEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: WireSpell::named("test_fever"),
            effect: 1,
            reason: WireAuraRemoval::Consumed,
        },
    ] {
        assert!(event.is_valid(&[Class::DEFAULT; 2]), "{event:?}");
    }
    assert!(
        SpellId::named("test_rupture")
            .spell()
            .effects
            .iter()
            .all(|effect| !matches!(effect, SpellEffect::ConsumeAura { .. })),
        "Test Rupture consumes only in its branch"
    );
}

#[test]
fn every_rules_event_reaches_players_and_spectators_alike() {
    // New events are public (auras are in every fighter's state already);
    // only rejections stay private to their actor.
    let spell = SpellId::named("blight");
    let events = [
        ArenaEvent::AuraApplied {
            actor: 0,
            target: 1,
            spell,
            effect: 0,
            duration_ticks: 180,
        },
        ArenaEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: SpellId::named("slumber"),
            effect: 0,
            reason: AuraRemoval::Broken,
        },
        ArenaEvent::ControlApplied {
            actor: 0,
            target: 1,
            spell: SpellId::named("slumber"),
            control: Control::Incapacitate,
            duration_ticks: 180,
        },
        ArenaEvent::Died {
            actor: 1,
            killer: Some(0),
            source: Some(Source::Periodic(spell)),
        },
        ArenaEvent::Wall {
            actor: 1,
            spell: SpellId::named("test_wall"),
            change: arena_sim::arena::WallChange::Struck { by: 0, amount: 7 },
        },
    ];
    for event in events {
        let seen = WireEvent::for_spectator(&event).expect("public");
        assert_eq!(WireEvent::for_recipient(&event, 1), Some(seen));
        assert!(seen.is_valid(&[Class::DEFAULT; 2]));
    }
    // An actor past the wire's range is withheld, not truncated.
    assert_eq!(
        WireEvent::for_recipient(
            &ArenaEvent::Died {
                actor: 1,
                killer: Some(MAX_WORLD_FIGHTERS),
                source: Some(Source::Environment),
            },
            0
        ),
        None
    );
}

#[test]
fn a_tick_past_the_event_limit_drops_aura_bookkeeping_first_and_keeps_finished() {
    let tick = |event| TickEvent { tick: 1, event };
    let hit = WireEvent::Hit {
        actor: 0,
        target: 1,
        damage: 5,
        source: WireSource::Periodic(WireSpell::named("blight")),
        critical: false,
    };
    let expired = WireEvent::AuraRemoved {
        actor: 0,
        target: 1,
        spell: WireSpell::named("blight"),
        effect: 0,
        reason: WireAuraRemoval::Expired,
    };
    let finished = WireEvent::Finished(WireResult::Draw);

    // Under the limit: untouched.
    let mut events = vec![tick(hit); MAX_EVENTS];
    fit_events(&mut events);
    assert_eq!(events, vec![tick(hit); MAX_EVENTS]);

    // Over it with aura events: the latest aura events go, the rest stay in order.
    let mut events = vec![tick(expired); 10];
    events.extend(vec![tick(hit); MAX_EVENTS]);
    events.push(tick(expired));
    events.push(tick(finished));
    fit_events(&mut events);
    assert_eq!(events.len(), MAX_EVENTS);
    assert_eq!(events.first(), Some(&tick(hit)));
    assert_eq!(events.last(), Some(&tick(finished)));
    assert!(!events.contains(&tick(expired)));

    // 24: then periodic hits and heals (over time and zone ticks), the
    // latest first, before any spell's own hit.
    let struck = WireEvent::Hit {
        actor: 0,
        target: 1,
        damage: 5,
        source: WireSource::Spell(WireSpell::named("pulse")),
        critical: false,
    };
    let mut events = vec![tick(expired); 4];
    events.extend(vec![tick(hit); 20]);
    events.extend(vec![tick(struck); MAX_EVENTS - 10]);
    events.push(tick(finished));
    fit_events(&mut events);
    assert_eq!(events.len(), MAX_EVENTS);
    assert!(!events.contains(&tick(expired)));
    assert_eq!(events.iter().filter(|item| **item == tick(hit)).count(), 9);
    assert_eq!(
        events.iter().filter(|item| **item == tick(struck)).count(),
        MAX_EVENTS - 10
    );
    assert_eq!(events.last(), Some(&tick(finished)));

    // 25: a periodic pulse's absorb goes with the periodic group (ADR 0103).
    let soaked = WireEvent::Absorbed {
        actor: 0,
        target: 1,
        amount: 5,
        source: WireSource::Periodic(WireSpell::named("blight")),
        shield_caster: 1,
        shield: WireSpell::named("test_ward"),
    };
    let mut events = vec![tick(soaked); 20];
    events.extend(vec![tick(struck); MAX_EVENTS - 10]);
    fit_events(&mut events);
    assert_eq!(
        events.iter().filter(|item| **item == tick(soaked)).count(),
        10
    );
    assert_eq!(
        events.iter().filter(|item| **item == tick(struck)).count(),
        MAX_EVENTS - 10
    );

    // Still over with no aura or periodic events left: the latest go,
    // `Finished` stays.
    let mut events = vec![tick(struck); MAX_EVENTS + 40];
    events.push(tick(finished));
    fit_events(&mut events);
    assert_eq!(events.len(), MAX_EVENTS);
    assert_eq!(events.last(), Some(&tick(finished)));

    // Whatever was fitted decodes.
    let base = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let snapshot = Snapshot { events, ..base };
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(snapshot.clone()).encode()),
        Ok(ServerMessage::Snapshot(snapshot))
    );
}

#[test]
fn emitted_events_must_match_what_their_spells_do() {
    let base = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let spell = WireSpell::named;
    let interrupted = |reason, by_spell: &str, lockout_ticks| WireEvent::CastInterrupted {
        actor: 0,
        spell: spell("rift_bolt"),
        reason,
        by: Some(WireInterrupter {
            actor: 1,
            spell: spell(by_spell),
            lockout_ticks,
        }),
    };
    let removed = |aura: &str, reason| WireEvent::AuraRemoved {
        actor: 0,
        target: 1,
        spell: spell(aura),
        effect: 0,
        reason,
    };
    let hit = |source| WireEvent::Hit {
        actor: 0,
        target: 1,
        damage: 5,
        source,
        critical: false,
    };
    let healed = |source| WireEvent::Healed {
        actor: 0,
        target: 1,
        amount: 5,
        source,
        critical: false,
    };
    let bad = [
        // An interrupter on a cast that ended for another reason, one whose
        // spell does not interrupt, and one with no lockout.
        interrupted(WireInterruptReason::Moved, "quell", 60),
        interrupted(WireInterruptReason::Interrupted, "pulse", 60),
        interrupted(WireInterruptReason::Interrupted, "quell", 0),
        // Damage breaks only a control it may break (ADR 0118): never a
        // stun.
        removed("clout", WireAuraRemoval::Broken),
        removed("blight", WireAuraRemoval::Broken),
        // A direct hit from a spell that deals no direct damage, a direct
        // heal from one that does not heal.
        hit(WireSource::Spell(spell("mend"))),
        hit(WireSource::Spell(spell("blight"))),
        healed(WireSource::Spell(spell("pulse"))),
        healed(WireSource::Spell(spell("wellspring"))),
        // A killing blow from a spell that deals no damage.
        WireEvent::Died {
            actor: 1,
            killer: Some(0),
            source: Some(WireSource::Spell(spell("mend"))),
        },
        // 20: crowd control resisted from a spell that does not apply it.
        WireEvent::ControlResisted {
            actor: 0,
            target: 1,
            spell: spell("clout"),
            control: WireControl::Root,
            reason: WireResisted::Diminished,
        },
        WireEvent::ControlResisted {
            actor: 0,
            target: 2,
            spell: spell("clout"),
            control: WireControl::Stun,
            reason: WireResisted::Diminished,
        },
    ];
    for event in bad {
        let snapshot = Snapshot {
            events: vec![TickEvent { tick: 1, event }],
            ..base.clone()
        };
        assert_eq!(
            ServerMessage::decode(&ServerMessage::Snapshot(snapshot).encode()),
            Err(DecodeError::OverLimit),
            "{event:?}"
        );
    }
    for good in [
        interrupted(WireInterruptReason::Interrupted, "quell", 60),
        removed("slumber", WireAuraRemoval::Broken),
        removed("clout", WireAuraRemoval::Expired),
        hit(WireSource::Spell(spell("pulse"))),
        healed(WireSource::Spell(spell("mend"))),
        // 20: the damage and heals of a `Conditional`'s branches count.
        hit(WireSource::Spell(spell("test_verdict"))),
        healed(WireSource::Spell(spell("test_tend"))),
        // Rules 48: a blow's leech heals under the blow's spell (Vein Hook).
        healed(WireSource::Spell(spell("vein_hook"))),
        WireEvent::ControlResisted {
            actor: 0,
            target: 1,
            spell: spell("thornbind"),
            control: WireControl::Root,
            reason: WireResisted::Diminished,
        },
    ] {
        assert!(good.is_valid(&[Class::DEFAULT; 2]), "{good:?}");
    }
}

/// 21: an auto attack (a hit, a killing blow or an absorbed blow naming
/// one) comes only from a fighter whose class has a weapon, by the classes
/// of the snapshot's fighters, and never heals (ADR 0099).
#[test]
fn auto_attacks_come_only_from_fighters_with_a_weapon() {
    let layout = arena_map::colosseum().layout;
    let arena = Arena::seated(layout, &[Class::TestMelee, Class::Test]).unwrap();
    let base = Snapshot::capture(&arena, 0, Vec::new(), &[true, true]);
    let classes = [Class::TestMelee, Class::Test];
    let hit = |actor, target| WireEvent::Hit {
        actor,
        target,
        damage: 300,
        source: WireSource::AutoAttack,
        critical: false,
    };
    let died = |actor, killer| WireEvent::Died {
        actor,
        killer: Some(killer),
        source: Some(WireSource::AutoAttack),
    };
    let absorbed = |actor, target| WireEvent::Absorbed {
        actor,
        target,
        amount: 1,
        source: WireSource::AutoAttack,
        shield_caster: target,
        shield: WireSpell::named("test_ward"),
    };
    let decodes = |event: WireEvent| {
        let snapshot = Snapshot {
            events: vec![TickEvent { tick: 1, event }],
            ..base.clone()
        };
        let frame = ServerMessage::Snapshot(snapshot.clone()).encode();
        match ServerMessage::decode(&frame) {
            Ok(decoded) => {
                assert_eq!(decoded, ServerMessage::Snapshot(snapshot));
                true
            }
            Err(error) => {
                assert_eq!(error, DecodeError::OverLimit);
                false
            }
        }
    };
    // The armed fighter (actor 0) may swing; the test class (actor 1) has
    // no weapon.
    for (event, valid) in [
        (hit(0, 1), true),
        (died(1, 0), true),
        (absorbed(0, 1), true),
        (hit(1, 0), false),
        (died(0, 1), false),
        (absorbed(1, 0), false),
        (
            WireEvent::Healed {
                actor: 0,
                target: 0,
                amount: 5,
                source: WireSource::AutoAttack,
                critical: false,
            },
            false,
        ),
    ] {
        assert_eq!(event.is_valid(&classes), valid, "{event:?}");
        assert_eq!(decodes(event), valid, "{event:?}");
    }
    // A hub world's tank dummy swings without a weapon (ADR 0075); only it.
    assert!(hit(1, 0).is_valid_with(&classes, &[], &[false, true]));
    assert!(died(0, 1).is_valid_with(&classes, &[], &[false, true]));
    assert!(!hit(1, 0).is_valid_with(&classes, &[], &[true, false]));
    // A class past the roster arms nobody; the environment needs no weapon.
    assert!(!hit(0, 1).is_valid(&[Class::Test, Class::Test]));
    assert!(
        WireEvent::Hit {
            actor: 1,
            target: 0,
            damage: 1,
            source: WireSource::Environment,
            critical: false,
        }
        .is_valid(&classes)
    );
    // The rules' own swings pass: a melee fighter in reach of its enemy.
    let mut fighters = arena.fighters().to_vec();
    fighters[1].position = Position {
        x: fighters[0].position.x + 1_000,
        z: fighters[0].position.z,
    };
    fighters[0].engaged = Some(arena_sim::arena::Engaged {
        actor: 1,
        chosen: true,
    });
    let mut arena = Arena::restore(arena_map::colosseum().layout, 0, fighters, None).unwrap();
    let events = arena.step(&[]);
    let swing = events
        .iter()
        .find_map(|event| {
            WireEvent::for_spectator(event).filter(|seen| {
                matches!(
                    seen,
                    WireEvent::Hit {
                        source: WireSource::AutoAttack,
                        ..
                    }
                )
            })
        })
        .expect("the melee fighter swings");
    assert!(swing.is_valid(&classes));
    let snapshot = Snapshot::capture(
        &arena,
        0,
        vec![TickEvent {
            tick: 0,
            event: swing,
        }],
        &[true, true],
    );
    assert_eq!(
        snapshot.fighters[0].swing_remaining,
        arena.fighters()[0].swing_remaining
    );
    assert!(snapshot.fighters[0].swing_remaining > 0);
    assert_eq!(
        snapshot.fighters[0].engaged,
        Some(WireEngaged {
            actor: 1,
            chosen: true
        })
    );
    // An engagement on a friend is refused.
    let mut friendly = snapshot.clone();
    friendly.fighters[0].engaged = Some(WireEngaged {
        actor: 0,
        chosen: true,
    });
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(friendly).encode()),
        Err(DecodeError::OverLimit)
    );
    let decoded = ServerMessage::decode(&ServerMessage::Snapshot(snapshot.clone()).encode());
    assert_eq!(decoded, Ok(ServerMessage::Snapshot(snapshot)));
}

/// Immunity, parry and removal events (ADR 0104) round trip when the rules
/// could send them, and are refused when they could not.
#[test]
fn immunity_parry_and_removal_events_decode_only_when_the_rules_could_send_them() {
    let base = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let spell = WireSpell::named;
    let decodes = |event: WireEvent| {
        let snapshot = Snapshot {
            events: vec![TickEvent { tick: 1, event }],
            ..base.clone()
        };
        ServerMessage::decode(&ServerMessage::Snapshot(snapshot.clone()).encode())
            == Ok(ServerMessage::Snapshot(snapshot))
    };
    let immune = |source| WireEvent::Immune {
        actor: 0,
        target: 1,
        source,
    };
    let parried = |actor, source| WireEvent::Parried {
        actor,
        target: 1 - actor,
        source,
    };
    let removed = |of: &str, reason| WireEvent::AuraRemoved {
        actor: 0,
        target: 1,
        spell: spell(of),
        effect: 0,
        reason,
    };
    let dispelled = |by: &str, of: &str| WireEvent::Dispelled {
        actor: 1,
        target: 1,
        spell: spell(by),
        aura_caster: 0,
        aura: spell(of),
    };
    // A blow, a pulse or a harmful spell an immunity took.
    for event in [
        immune(WireSource::Spell(spell("pulse"))),
        immune(WireSource::Periodic(spell("blight"))),
        immune(WireSource::Spell(spell("test_sear"))),
        immune(WireSource::Spell(spell("test_bash"))),
        immune(WireSource::Spell(spell("test_guardbreak"))),
        // A weapon blow from the front: a weapon ability, or a swing from a
        // class with a weapon (the colosseum's 1v1 is the test class, which
        // has none: its haft strike is the weapon ability).
        parried(0, WireSource::Spell(spell("haft_strike"))),
        parried(1, WireSource::Spell(spell("test_cleave"))),
        // An immunity ended early, its quickening too.
        removed("test_seal", WireAuraRemoval::Cancelled),
        removed("test_vanish", WireAuraRemoval::Cancelled),
        // Crowd control, slows and damage over time a removal took.
        removed("blight", WireAuraRemoval::Dispelled),
        removed("slumber", WireAuraRemoval::Dispelled),
        removed("hobble", WireAuraRemoval::Dispelled),
        dispelled("test_antidote", "blight"),
        dispelled("break_free", "slumber"),
        dispelled("test_unchain", "test_pin"),
        // Since protocol 27 any aura may be taken by an effect (ADR 0105).
        removed("quicken", WireAuraRemoval::Dispelled),
    ] {
        assert!(decodes(event), "{event:?}");
    }
    for event in [
        // A heal never meets an immunity; nor does an environment blow.
        immune(WireSource::Spell(spell("mend"))),
        immune(WireSource::Spell(spell("wellspring"))),
        immune(WireSource::Environment),
        WireEvent::Immune {
            actor: 0,
            target: 2,
            source: WireSource::Spell(spell("pulse")),
        },
        // Only weapon blows are parried, and swings only from a weapon.
        parried(0, WireSource::Spell(spell("pulse"))),
        parried(0, WireSource::Periodic(spell("blight"))),
        parried(0, WireSource::AutoAttack),
        parried(0, WireSource::Environment),
        // Only an immunity that ends early, or a buff its bearer may
        // cancel (ADR 0146), is cancelled: not a debuff, nor a buff whose
        // data says `no_cancel`.
        removed("blight", WireAuraRemoval::Cancelled),
        removed("test_hide", WireAuraRemoval::Cancelled),
        // A removal takes no buff (a purge does, ADR 0105), and a spell
        // without one removes nothing.
        dispelled("test_antidote", "wellspring"),
        dispelled("pulse", "blight"),
    ] {
        assert!(!decodes(event), "{event:?}");
    }
}

/// A tick over the event limit drops immunity's periodic pulses with the
/// other periodic events (ADR 0104).
#[test]
fn fitting_events_drops_refused_pulses_with_the_periodic_ones() {
    let pulse = |tick| TickEvent {
        tick,
        event: WireEvent::Immune {
            actor: 0,
            target: 1,
            source: WireSource::Periodic(WireSpell::named("blight")),
        },
    };
    let blow = TickEvent {
        tick: 1,
        event: WireEvent::Immune {
            actor: 0,
            target: 1,
            source: WireSource::Spell(WireSpell::named("pulse")),
        },
    };
    let mut events: Vec<_> = (0..MAX_EVENTS as u64).map(pulse).collect();
    events.push(blow);
    fit_events(&mut events);
    assert_eq!(events.len(), MAX_EVENTS);
    assert_eq!(events.last(), Some(&blow));
}

/// Protocol 28 (ADR 0106): a fighter's timed move round trips in
/// snapshots and deltas and is checked against the rules; `Displaced` only
/// from a spell that moves that way between points in bounds;
/// `DisplacementResisted` only from a spell that moves an enemy.
#[test]
fn moves_round_trip_and_are_checked() {
    use delta::SnapshotDelta;
    let base = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let knock = WireMotion {
        kind: WireDisplacement::Knockback,
        spell: WireSpell::named("test_shove"),
        goal: WireMotionGoal::Point([3_000, -2_000]),
        step_mm: 600,
        remaining_ticks: 9,
        untargetable: false,
    };
    let mut moving = base.clone();
    moving.fighters[1].motion = Some(knock);
    let frame = ServerMessage::Snapshot(moving.clone()).encode();
    assert_eq!(
        ServerMessage::decode(&frame),
        Ok(ServerMessage::Snapshot(moving.clone()))
    );
    // Moves the rules could not hold: a knockback following a unit, a
    // spell that does not move that way, an untargetable knockback, a step
    // past the longest, no ticks left, a point off the bounds.
    let bad = [
        WireMotion {
            goal: WireMotionGoal::Unit {
                actor: 0,
                stop_mm: 0,
            },
            ..knock
        },
        WireMotion {
            spell: WireSpell::named("pulse"),
            ..knock
        },
        WireMotion {
            kind: WireDisplacement::Pull,
            ..knock
        },
        WireMotion {
            untargetable: true,
            ..knock
        },
        WireMotion {
            step_mm: arena_sim::forced::MAX_MOTION_STEP_MM + 1,
            ..knock
        },
        WireMotion {
            remaining_ticks: 0,
            ..knock
        },
        WireMotion {
            goal: WireMotionGoal::Point([i32::MAX, 0]),
            ..knock
        },
        WireMotion {
            kind: WireDisplacement::Charge,
            spell: WireSpell::named("test_rush"),
            goal: WireMotionGoal::Unit {
                actor: 2,
                stop_mm: 0,
            },
            ..knock
        },
    ];
    for motion in bad {
        let mut snapshot = base.clone();
        snapshot.fighters[1].motion = Some(motion);
        let frame = ServerMessage::Snapshot(snapshot).encode();
        assert!(ServerMessage::decode(&frame).is_err(), "{motion:?}");
    }
    // A move in a delta: sent when it begins or changes, counted down
    // otherwise, and gone when it ends.
    let (delta, _) = SnapshotDelta::from_pair(&base, &moving).unwrap();
    assert_eq!(
        delta.fighters[1].mask & delta::MASK_MOTION,
        delta::MASK_MOTION
    );
    assert_eq!(
        SnapshotDelta::apply(&base, &delta.encode()),
        Ok(moving.clone())
    );
    let mut later = moving.clone();
    later.tick += 3;
    later.fighters[1].motion = Some(WireMotion {
        remaining_ticks: 6,
        ..knock
    });
    let (delta, _) = SnapshotDelta::from_pair(&moving, &later).unwrap();
    assert_eq!(delta.fighters[1].mask & delta::MASK_MOTION, 0);
    assert_eq!(
        SnapshotDelta::apply(&moving, &delta.encode()),
        Ok(later.clone())
    );
    let mut stopped = later.clone();
    stopped.tick += 1;
    stopped.fighters[1].motion = None;
    let (delta, _) = SnapshotDelta::from_pair(&later, &stopped).unwrap();
    assert_eq!(
        delta.fighters[1].mask & delta::MASK_MOTION,
        delta::MASK_MOTION
    );
    assert_eq!(SnapshotDelta::apply(&later, &delta.encode()), Ok(stopped));
    let classes: Vec<Class> = base.fighters.iter().map(|f| f.class.0).collect();
    // Events.
    let shove = WireSpell::named("test_shove");
    let displaced = |spell, kind, to: [i32; 2]| WireEvent::Displaced {
        actor: 0,
        target: 1,
        spell,
        kind,
        from: [0, 0],
        to,
    };
    assert!(displaced(shove, WireDisplacement::Knockback, [5, 5]).is_valid(&classes));
    assert!(
        displaced(
            WireSpell::named("test_ashen"),
            WireDisplacement::Dash,
            [5, 5]
        )
        .is_valid(&classes)
    );
    assert!(
        displaced(
            WireSpell::named("test_crossing"),
            WireDisplacement::Teleport,
            [5, 5]
        )
        .is_valid(&classes)
    );
    assert!(!displaced(shove, WireDisplacement::Pull, [5, 5]).is_valid(&classes));
    assert!(
        !displaced(
            WireSpell::named("pulse"),
            WireDisplacement::Knockback,
            [5, 5]
        )
        .is_valid(&classes)
    );
    assert!(!displaced(shove, WireDisplacement::Knockback, [i32::MIN, 5]).is_valid(&classes));
    let resisted = |spell, target| WireEvent::DisplacementResisted {
        actor: 0,
        target,
        spell,
        reason: WireResisted::Immune,
    };
    assert!(resisted(shove, 1).is_valid(&classes));
    assert!(resisted(WireSpell::named("test_misplace"), 1).is_valid(&classes));
    assert!(!resisted(shove, 0).is_valid(&classes));
    assert!(!resisted(shove, 2).is_valid(&classes));
    assert!(!resisted(WireSpell::named("test_ashen"), 1).is_valid(&classes));
    assert!(!resisted(WireSpell::named("pulse"), 1).is_valid(&classes));
    // 34: a root refuses a knockback or a pull, never a teleport.
    let rooted = |spell| WireEvent::DisplacementResisted {
        actor: 0,
        target: 1,
        spell,
        reason: WireResisted::Rooted,
    };
    assert!(rooted(shove).is_valid(&classes));
    assert!(!rooted(WireSpell::named("test_misplace")).is_valid(&classes));
    assert_eq!(
        postcard::to_allocvec(&WireResisted::Rooted).unwrap(),
        [postcard::to_allocvec(&WireResisted::Immune).unwrap()[0] + 1]
    );
    // `DisplacementResisted` is event variant 22: actor, target, spell (a
    // varint: one or two bytes), reason.
    let mut expected = vec![22, 0, 1];
    expected.extend(postcard::to_allocvec(&shove).unwrap());
    expected.push(1);
    let event = resisted(shove, 1);
    assert_eq!(postcard::to_allocvec(&event).unwrap(), expected);
    let snapshot = Snapshot {
        events: vec![TickEvent { tick: 1, event }],
        ..base.clone()
    };
    let frame = ServerMessage::Snapshot(snapshot.clone()).encode();
    assert_eq!(
        ServerMessage::decode(&frame),
        Ok(ServerMessage::Snapshot(snapshot))
    );
    // `Rooted` is the rejection after `CannotAct`, and `TooClose` (variant
    // 22) the last.
    assert_eq!(
        postcard::to_allocvec(&WireRejection::Rooted).unwrap(),
        [postcard::to_allocvec(&WireRejection::CannotAct).unwrap()[0] + 1]
    );
    assert_eq!(
        postcard::to_allocvec(&WireRejection::TooClose).unwrap(),
        [22]
    );
    // 32: `NoSummons` (ADR 0110); 33: `NoCompanion` (ADR 0111); 36:
    // `NoBond` (ADR 0113); 38: `NoAnchor` (ADR 0117); 40: `Preparation`
    // (ADR 0119) the last.
    assert_eq!(
        postcard::to_allocvec(&WireRejection::NoSummons).unwrap(),
        [23]
    );
    assert_eq!(
        postcard::to_allocvec(&WireRejection::NoCompanion).unwrap(),
        [24]
    );
    assert_eq!(postcard::to_allocvec(&WireRejection::NoBond).unwrap(), [25]);
    assert_eq!(
        postcard::to_allocvec(&WireRejection::NoAnchor).unwrap(),
        [26]
    );
    // 40: `Preparation` (ADR 0119); 42: `NoSwings` (ADR 0125) the last.
    assert_eq!(
        postcard::to_allocvec(&WireRejection::Preparation).unwrap(),
        [27]
    );
    assert_eq!(
        postcard::to_allocvec(&WireRejection::NoSwings).unwrap(),
        [28]
    );
    assert_eq!(
        Rejection::from(WireRejection::NoSwings),
        Rejection::NoSwings
    );
    assert_eq!(
        WireRejection::from(Rejection::NoSwings),
        WireRejection::NoSwings
    );
    assert_eq!(
        Rejection::from(WireRejection::Preparation),
        Rejection::Preparation
    );
    assert_eq!(
        WireRejection::from(Rejection::Preparation),
        WireRejection::Preparation
    );
    // 57: `NotFacing` (ADR 0167) the last, as of the interrupts.
    assert_eq!(
        postcard::to_allocvec(&WireRejection::NotFacing).unwrap(),
        [29]
    );
    assert_eq!(
        Rejection::from(WireRejection::NotFacing),
        Rejection::NotFacing
    );
    assert_eq!(
        WireRejection::from(Rejection::NotFacing),
        WireRejection::NotFacing
    );
    assert_eq!(
        postcard::to_allocvec(&WireInterruptReason::NotFacing).unwrap(),
        [11]
    );
    assert_eq!(
        WireInterruptReason::from(InterruptReason::from(WireInterruptReason::NotFacing)),
        WireInterruptReason::NotFacing
    );
    assert!(postcard::from_bytes::<WireRejection>(&[30]).is_err());
}

/// 39: control behaviour (ADR 0118): a control damage may break may be
/// `Broken` (a fear or a root past their thresholds), an aura on one unit
/// at a time per caster `Cancelled`; a control aura's amount is its
/// threshold's state, refused on a control without one; and an aura a
/// zone lands for another spell is withheld on a hidden unit as an area
/// spell's.
#[test]
fn control_behaviour_events_and_auras_decode_as_the_rules_make_them() {
    let spell = WireSpell::named;
    let removed = |aura: &str, reason| WireEvent::AuraRemoved {
        actor: 0,
        target: 1,
        spell: spell(aura),
        effect: 0,
        reason,
    };
    for good in [
        removed("dread", WireAuraRemoval::Broken),
        removed("thornbind", WireAuraRemoval::Broken),
        removed("test_startle", WireAuraRemoval::Broken),
        removed("test_swoon", WireAuraRemoval::Cancelled),
    ] {
        assert!(good.is_valid(&[Class::DEFAULT; 2]), "{good:?}");
    }
    for bad in [
        removed("test_hold", WireAuraRemoval::Broken),
        removed("hush", WireAuraRemoval::Broken),
        removed("slumber", WireAuraRemoval::Cancelled),
    ] {
        assert!(!bad.is_valid(&[Class::DEFAULT; 2]), "{bad:?}");
    }

    // A fear's count, or its grace's end, decodes; an amount on a stun
    // does not.
    let aura = |key: &str, amount| arena_sim::auras::Aura {
        spell: SpellId::named(key),
        effect: 0,
        caster: 0,
        remaining_ticks: 30,
        amount,
    };
    let with = |held: arena_sim::auras::Aura| {
        let mut snapshot = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
        snapshot.fighters[1].auras =
            WireAuras(arena_sim::auras::Auras::from_list(&[held]).unwrap());
        ServerMessage::decode(&ServerMessage::Snapshot(snapshot.clone()).encode())
            .map(|_| ())
            .map_err(|_| held)
    };
    assert_eq!(with(aura("dread", 2_000)), Ok(()));
    assert_eq!(
        with(aura("dread", arena_sim::auras::GRACE_MARK | 15)),
        Ok(())
    );
    assert!(with(aura("dread", arena_sim::auras::GRACE_MARK | 9_999)).is_err());
    assert!(with(aura("clout", 1)).is_err());

    // Test Flask's zone lands Test Fever's strain: its landing and pulses
    // on a hidden unit are withheld as an area spell's.
    let fever = spell("test_fever");
    assert!(SpellId::named("test_fever").spell().area.is_none());
    for event in [
        WireEvent::AuraApplied {
            actor: 1,
            target: 0,
            spell: fever,
            effect: 0,
            duration_ticks: 30,
        },
        WireEvent::Hit {
            actor: 1,
            target: 0,
            damage: 100,
            source: WireSource::Periodic(fever),
            critical: false,
        },
    ] {
        assert!(event.reveals(1), "{event:?}");
        assert!(!event.reveals(1 << 3), "{event:?}");
    }
    assert!(
        !WireEvent::Hit {
            actor: 1,
            target: 0,
            damage: 100,
            source: WireSource::Periodic(spell("blight")),
            critical: false,
        }
        .reveals(1)
    );
}

/// A companion's leap at a unit crosses the wire mid-flight (rules 48):
/// the Wildkeeper's Bowl Over, the hound leaping at an enemy. Before, the
/// wire took a chase only as a charge, so the frame was refused.
#[test]
fn a_companions_leap_at_a_unit_round_trips() {
    use arena_sim::classes::Class;
    let mut arena = Arena::seated(
        arena_map::colosseum().layout,
        &[Class::Wildkeeper, Class::Necromancer],
    )
    .unwrap();
    let hound = arena
        .fighters()
        .iter()
        .position(|fighter| fighter.unit.is_some())
        .unwrap();
    // The enemy 25 m from the hound on the open floor.
    let mut fighters = arena.fighters().to_vec();
    fighters[0].position = arena_sim::arena::Position { x: 0, z: 20_000 };
    fighters[hound].position = arena_sim::arena::Position { x: 0, z: 15_000 };
    fighters[1].position = arena_sim::arena::Position { x: 0, z: -10_000 };
    arena = Arena::restore(arena.layout().clone(), arena.tick(), fighters, None).unwrap();
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("bowl_over"),
        target: Some(1),
    }]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    assert!(arena.fighters()[hound].motion.is_some(), "mid-leap");
    let snapshot = Snapshot::capture(&arena, 1, Vec::new(), &[true; 2]).view(Some(0));
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(snapshot.clone()).encode()),
        Ok(ServerMessage::Snapshot(snapshot))
    );
}
