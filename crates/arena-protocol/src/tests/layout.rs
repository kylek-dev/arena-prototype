//! The pinned bytes of every message: a change here is a protocol change.

use super::*;

#[test]
fn the_wire_layout_is_pinned() {
    // Golden frames: changing them requires a PROTOCOL_VERSION bump.
    assert_eq!(PROTOCOL_VERSION, 61);
    // Cosmetics (protocol 51, ADR 0151): server variant 12, a list of
    // (name, title, glows); a name is 16 bytes, padded with zeros; a glow
    // is its class's wire index, the hand and its id.
    let mut rook = vec![1];
    rook.extend_from_slice(b"Rook\0\0\0\0\0\0\0\0\0\0\0\0");
    assert_eq!(
        ServerMessage::Cosmetics(vec![
            Cosmetics {
                name: DisplayName::new("Rook"),
                title: Some("t-a".into()),
                glows: vec![WornGlow {
                    class: WireClass(Class::Nightblade),
                    off: true,
                    glow: "g".into(),
                }],
            },
            Cosmetics::default(),
        ])
        .encode(),
        [
            &[12, 2][..],
            &rook,
            &[1, 3, b't', b'-', b'a'],
            &[1, Class::Nightblade.index(), 1, 1, b'g'],
            &[0, 0, 0],
        ]
        .concat()
    );
    // Restyle: client variant 5, the ticket's length and bytes.
    assert_eq!(
        ClientMessage::Restyle {
            ticket: vec![0xAB, 0xCD]
        }
        .encode(),
        [5, 2, 0xAB, 0xCD]
    );
    assert_eq!(
        ClientMessage::Hello {
            protocol: 45,
            ticket: vec![0xAB, 0xCD],
            appearance: None,
            class: None,
            stats: None,
        }
        .encode(),
        [0, 45, 2, 0xAB, 0xCD, 0, 0, 0]
    );
    // Hello.class (ADR 0128): an Option after the appearance, the class's
    // wire index.
    assert_eq!(
        ClientMessage::Hello {
            protocol: 45,
            ticket: vec![0xAB, 0xCD],
            appearance: None,
            class: Some(WireClass(Class::Gladiator)),
            stats: None,
        }
        .encode(),
        [0, 45, 2, 0xAB, 0xCD, 0, 1, Class::Gladiator.index(), 0]
    );
    // Hello.stats (protocol 54, ADR 0168): an Option after the class, then
    // cast speed, critical strikes, defense and (56) Ruin, a byte each.
    let stats = WireStats(StatPoints {
        cast_speed: 1,
        crit: 2,
        defense: 3,
        ruin: 4,
    });
    assert_eq!(
        ClientMessage::Hello {
            protocol: 45,
            ticket: vec![0xAB, 0xCD],
            appearance: None,
            class: None,
            stats: Some(stats),
        }
        .encode(),
        [0, 45, 2, 0xAB, 0xCD, 0, 0, 1, 1, 2, 3, 4]
    );
    // SetStats: variant 6, the same four bytes.
    assert_eq!(ClientMessage::SetStats { stats }.encode(), [6, 1, 2, 3, 4]);
    assert_eq!(
        ClientMessage::decode(&[6, 1, 2, 3, 4]),
        Ok(ClientMessage::SetStats { stats })
    );
    assert!(ClientMessage::decode(&[6, 1, 2, 3]).is_err());
    // Loaded: variant 7, nothing else (ADR 0201).
    assert_eq!(ClientMessage::Loaded.encode(), [7]);
    assert_eq!(ClientMessage::decode(&[7]), Ok(ClientMessage::Loaded));
    // SetClass: variant 3, the class's wire index as one byte (ADR 0128);
    // an index past the last class does not decode.
    let index = Class::Nightblade.index();
    assert_eq!(
        ClientMessage::SetClass {
            class: WireClass(Class::Nightblade),
        }
        .encode(),
        [3, index]
    );
    assert_eq!(
        ClientMessage::decode(&[3, index]),
        Ok(ClientMessage::SetClass {
            class: WireClass(Class::Nightblade),
        })
    );
    assert!(ClientMessage::decode(&[3, Class::ALL.len() as u8]).is_err());
    assert!(ClientMessage::decode(&[3]).is_err());
    // Countdown: variant 10, ticks as a varint (150 = 0x96 0x01).
    assert_eq!(
        ServerMessage::Countdown { ticks: 150 }.encode(),
        [10, 0x96, 0x01]
    );
    // Loading: variant 13, a flag a seat, then ticks as a varint.
    assert_eq!(
        ServerMessage::Loading {
            loaded: vec![true, false],
            ticks: 150
        }
        .encode(),
        [13, 2, 1, 0, 0x96, 0x01]
    );
    // FreeCastsSpent: variant 11, a list of spell, target and ticks (all
    // varints, the target a byte).
    let slip = postcard::to_allocvec(&WireSpell::named("shadeslip")).unwrap();
    assert_eq!(
        ServerMessage::FreeCastsSpent(vec![SpentFreeCast {
            spell: WireSpell::named("shadeslip"),
            target: 2,
            ticks: 150,
        }])
        .encode(),
        [&[11, 1][..], &slip, &[2, 0x96, 0x01]].concat()
    );
    let compact = WireAppearance {
        ancestry: "elf".into(),
        body: "male".into(),
        skin_tone: "fair".into(),
        hair_color: "black".into(),
        facial_hair_color: "grey".into(),
        brow_color: "ash".into(),
        eyes: "blue".into(),
        build: 50,
        muscle: 100,
        groups: vec![("hair".into(), "Hair_Long".into())],
        variants: vec![("Ranger".into(), "green".into())],
    };
    assert_eq!(
        ClientMessage::Hello {
            protocol: 39,
            ticket: vec![0xAB, 0xCD],
            appearance: Some(Box::new(compact.clone())),
            class: None,
            stats: None,
        }
        .encode(),
        [
            0, 39, 2, 0xAB, 0xCD, 1, // Hello variant 0, protocol 39, ticket, Some
            3, b'e', b'l', b'f', // ancestry
            4, b'm', b'a', b'l', b'e', // body
            4, b'f', b'a', b'i', b'r', // skin_tone
            5, b'b', b'l', b'a', b'c', b'k', // hair_color
            4, b'g', b'r', b'e', b'y', // facial_hair_color
            3, b'a', b's', b'h', // brow_color (protocol 58)
            4, b'b', b'l', b'u', b'e', // eyes
            50,   // build
            100,  // muscle (protocol 58)
            1, 4, b'h', b'a', b'i', b'r', 9, b'H', b'a', b'i', b'r', b'_', b'L', b'o', b'n',
            b'g', // groups
            1, 6, b'R', b'a', b'n', b'g', b'e', b'r', 5, b'g', b'r', b'e', b'e',
            b'n', // variants
            0,    // class: None
            0,    // stats: None (protocol 54)
        ]
    );
    // SetLook (protocol 46): variant 4, then the look's bytes exactly as
    // in `Hello` (after its `Some` and before its class and build).
    let hello = ClientMessage::Hello {
        protocol: 39,
        ticket: vec![0xAB, 0xCD],
        appearance: Some(Box::new(compact.clone())),
        class: None,
        stats: None,
    }
    .encode();
    let mut set_look = vec![4];
    set_look.extend_from_slice(&hello[6..hello.len() - 2]);
    assert_eq!(set_look[1..5], [3, b'e', b'l', b'f']);
    assert_eq!(
        ClientMessage::SetLook {
            appearance: Box::new(compact.clone()),
        }
        .encode(),
        set_look
    );
    assert_eq!(
        ServerMessage::Welcome(Welcome {
            protocol: 7,
            actor: 0,
            team_size: 2,
            tick: 10,
            tick_rate: 30,
            round_ticks: 600,
            preparation_ticks: 450,
            rules: RULES_VERSION,
            data: 300,
            map: 1,
            spectator: true,
            hub: false,
        })
        .encode(),
        // variant 0, protocol 7, actor 0, team_size 2, tick 10, tick_rate 30,
        // round_ticks 600 (0xD8 0x04), preparation_ticks 450 (0xC2 0x03,
        // protocol 40, ADR 0119), rules 78, data 300 (0xAC 0x02), map 1,
        // spectator true (1), hub false (0).
        [
            0, 7, 0, 2, 10, 30, 0xD8, 0x04, 0xC2, 0x03, 78, 0xAC, 0x02, 1, 1, 0
        ]
    );
    // 18: a fighter's class is one byte, its index in `Class::ALL`; an
    // index past the last class is refused (ADR 0095).
    assert_eq!(
        postcard::to_allocvec(&WireClass(Class::Test)).unwrap(),
        [Class::Test.index()]
    );
    for class in Class::ALL {
        assert_eq!(
            postcard::from_bytes::<WireClass>(&[class.index()]),
            Ok(WireClass(class))
        );
    }
    let past = u8::try_from(Class::ALL.len()).unwrap();
    assert!(postcard::from_bytes::<WireClass>(&[past]).is_err());
    assert!(postcard::from_bytes::<WireClass>(&[u8::MAX]).is_err());
    // 18: the class leads each fighter of a snapshot.
    let snapshot = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let frame = ServerMessage::Snapshot(snapshot.clone()).encode();
    let fighters = postcard::to_allocvec(&snapshot.fighters).unwrap();
    assert_eq!(fighters[..2], [2, Class::DEFAULT.index()]);
    assert!(
        frame
            .windows(fighters.len())
            .any(|window| window == fighters)
    );
    // 21: the swing timer, a varint, then the engagement (`None` 0, or
    // `Some` 1, actor, chosen) follow the diminishing returns (ADR 0099);
    // 24: then the areas (an empty list 0) (ADR 0102); 28: then the timed
    // move (`None` 0) (ADR 0106); 30: the tempo (no holds 0, no beat 0);
    // 32: a summon's own state (`None` 0) before `connected` (ADR 0110);
    // 35: the tempo's ticks in combat (0) last in it, and `hidden` (false
    // 0) after `connected` (ADR 0112); 38: the anchors (an empty list 0)
    // after the summon's state (ADR 0117); 54: then the stat points (cast
    // speed, critical strikes, defense; 56: Ruin), a byte each (ADR 0168), and
    // then the wall it raised (`None` 0) (ADR 0232).
    let mut fighter = snapshot.fighters[0].clone();
    fighter.swing_remaining = 300;
    let bytes = postcard::to_allocvec(&fighter).unwrap();
    assert_eq!(
        bytes[bytes.len() - 17..],
        [0xAC, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0]
    );
    // The build is those four bytes and nothing else of the fighter.
    let mut built = fighter.clone();
    built.stats = stats;
    let mut expected = bytes.clone();
    expected[bytes.len() - 7..bytes.len() - 3].copy_from_slice(&[1, 2, 3, 4]);
    assert_eq!(postcard::to_allocvec(&built).unwrap(), expected);
    fighter.engaged = Some(WireEngaged {
        actor: 1,
        chosen: true,
    });
    let bytes = postcard::to_allocvec(&fighter).unwrap();
    assert_eq!(
        bytes[bytes.len() - 19..],
        [
            0xAC, 0x02, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0
        ]
    );
    // 28: a move is `Some` 1, its kind, spell index, goal (0 a point and
    // its `[x, z]` as zigzag varints, or 1 a unit and its stop), step and
    // ticks left as varints, and whether it makes its unit untargetable.
    // A spell index is a varint: one byte below 128, two from there.
    let spell_bytes = |key: &str| postcard::to_allocvec(&WireSpell::named(key)).unwrap();
    let tail = |parts: &[&[u8]]| parts.concat();
    fighter.motion = Some(WireMotion {
        kind: WireDisplacement::Knockback,
        spell: WireSpell::named("test_shove"),
        goal: WireMotionGoal::Point([1, -1]),
        step_mm: 100,
        remaining_ticks: 5,
        untargetable: false,
    });
    let bytes = postcard::to_allocvec(&fighter).unwrap();
    let expected = tail(&[
        &[1, 0],
        &spell_bytes("test_shove"),
        &[0, 2, 1, 100, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0],
    ]);
    assert_eq!(bytes[bytes.len() - expected.len()..], expected);
    fighter.motion = Some(WireMotion {
        kind: WireDisplacement::Charge,
        spell: WireSpell::named("test_rush"),
        goal: WireMotionGoal::Unit {
            actor: 1,
            stop_mm: 1_500,
        },
        step_mm: 1_000,
        remaining_ticks: 90,
        untargetable: false,
    });
    let bytes = postcard::to_allocvec(&fighter).unwrap();
    let expected = tail(&[
        &[1, 3],
        &spell_bytes("test_rush"),
        &[
            1, 1, 0xDC, 0x0B, 0xE8, 0x07, 90, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0,
        ],
    ]);
    assert_eq!(bytes[bytes.len() - expected.len()..], expected);
    // 25: an aura is its spell index, effect, caster, ticks left and what
    // it holds as a varint (a shield's amount, 0 for other auras; ADR 0103).
    let ward = WireSpell::named("test_ward");
    let shield = arena_sim::auras::Aura {
        spell: ward.into(),
        effect: 0,
        caster: 1,
        remaining_ticks: 40,
        amount: 6_000,
    };
    let aura_bytes = tail(&[&[1], &spell_bytes("test_ward"), &[0, 1, 40, 0xF0, 0x2E]]);
    let auras = WireAuras(arena_sim::auras::Auras::from_list(&[shield]).unwrap());
    assert_eq!(postcard::to_allocvec(&auras).unwrap(), aura_bytes);
    assert_eq!(postcard::from_bytes::<WireAuras>(&aura_bytes), Ok(auras));
    // 24: an area is its spell index, the centre's x and z as zigzag
    // varints, the aim, the stage (0 telegraph, 1 zone), the ticks left and
    // the slot and entry bits as varints; at most `MAX_FIGHTER_AREAS`, and
    // only stages 0 and 1, are read.
    let eddy = WireSpell::named("test_ground_eddy");
    let zone = arena_sim::zones::GroundArea {
        spell: eddy.into(),
        centre: Position { x: -2, z: 300 },
        aim: 0,
        stage: arena_sim::zones::Stage::Zone,
        remaining_ticks: 40,
        holders: 0b10,
        entered: 0b1010,
        anchor: None,
    };
    // 33: the unit it follows, none here (ADR 0111).
    let eddy_bytes = spell_bytes("test_ground_eddy");
    let area_bytes = tail(&[&[1], &eddy_bytes, &[3, 0xD8, 0x04, 0, 1, 40, 2, 10, 0]]);
    assert_eq!(
        postcard::to_allocvec(&WireAreas(vec![zone])).unwrap(),
        area_bytes
    );
    assert_eq!(
        postcard::from_bytes::<WireAreas>(&area_bytes),
        Ok(WireAreas(vec![zone]))
    );
    let mut bad_stage = area_bytes.clone();
    bad_stage[5 + eddy_bytes.len()] = 2;
    assert!(postcard::from_bytes::<WireAreas>(&bad_stage).is_err());
    let count = u8::try_from(arena_sim::zones::MAX_FIGHTER_AREAS + 1).unwrap();
    let mut too_many = vec![count];
    for _ in 0..count {
        too_many.extend_from_slice(&area_bytes[1..]);
    }
    assert!(postcard::from_bytes::<WireAreas>(&too_many).is_err());
    // 24: `AreaResolved` is event variant 19: actor, spell.
    let flare = WireSpell::named("test_ground_flare");
    assert_eq!(
        postcard::to_allocvec(&WireEvent::AreaResolved {
            actor: 1,
            spell: flare
        })
        .unwrap(),
        tail(&[&[19, 1], &spell_bytes("test_ground_flare")])
    );
    // 26: `Immune` and `Parried` are event variants 20 and 21: actor,
    // target, then the source (`Spell` 0, `Periodic` 1, `AutoAttack` 2); a
    // `Cancelled` removal is reason 4; `Untargetable` and `CannotAct` are
    // the rejections after `InvalidPoint`, and `Untargetable` the
    // interrupt reason after `Disarmed` (ADR 0104).
    let sear = WireSpell::named("test_sear");
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Immune {
            actor: 0,
            target: 1,
            source: WireSource::Spell(sear),
        })
        .unwrap(),
        tail(&[&[20, 0, 1, 0], &spell_bytes("test_sear")])
    );
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Parried {
            actor: 1,
            target: 0,
            source: WireSource::AutoAttack,
        })
        .unwrap(),
        [21, 1, 0, 2]
    );
    assert_eq!(
        postcard::to_allocvec(&WireAuraRemoval::Cancelled).unwrap(),
        [4]
    );
    assert_eq!(
        postcard::to_allocvec(&WireRejection::Untargetable).unwrap(),
        [19]
    );
    assert_eq!(
        postcard::to_allocvec(&WireRejection::CannotAct).unwrap(),
        [20]
    );
    assert_eq!(
        postcard::to_allocvec(&WireInterruptReason::Untargetable).unwrap(),
        [10]
    );
    // 18: `NotInKit` is the rejection after `Disarmed`.
    assert_eq!(
        postcard::to_allocvec(&WireRejection::NotInKit).unwrap(),
        [17]
    );
    // 23: `InvalidPoint` follows it; a ground cast is `WireAction` variant 3,
    // the spell index then the point's x and z as zigzag varints
    // (−2 is 3, 300 is 0xD8 0x04); a cast's point follows its target, `None`
    // 0 or `Some` 1 and the point (ADR 0101). 61: a wall's turn comes last,
    // a varint (300 is 0xAC 0x02, ADR 0232).
    assert_eq!(
        postcard::to_allocvec(&WireRejection::InvalidPoint).unwrap(),
        [18]
    );
    let blast = WireSpell::named("test_ground_blast");
    assert_eq!(
        postcard::to_allocvec(&WireAction::CastAt {
            spell: blast,
            point: WirePoint { x: -2, z: 300 },
            turn: 300,
        })
        .unwrap(),
        tail(&[
            &[3],
            &spell_bytes("test_ground_blast"),
            &[3, 0xD8, 0x04, 0xAC, 0x02]
        ])
    );
    // 42: the attack input is `WireAction` variant 4 with its target
    // (ADR 0125).
    assert_eq!(
        postcard::to_allocvec(&WireAction::Attack { target: 5 }).unwrap(),
        [4, 5]
    );
    assert_eq!(
        postcard::to_allocvec(&WireCast {
            spell: WireSpell::named("test_ground_mend"),
            target: None,
            point: Some(WirePoint { x: 1, z: -1 }),
            remaining_ticks: 20,
            total_ticks: 45,
        })
        .unwrap(),
        tail(&[&spell_bytes("test_ground_mend"), &[0, 1, 2, 1, 20, 45]])
    );
    assert_eq!(
        postcard::to_allocvec(&WireBufferedCast {
            spell: blast,
            target: None,
            point: None,
            turn: 300,
        })
        .unwrap(),
        tail(&[&spell_bytes("test_ground_blast"), &[0, 0, 0xAC, 0x02]])
    );
    // 17: resources are a length-prefixed list of varints, one per resource
    // of the class (30,000 is 0xB0 0xEA 0x01); more than MAX_RESOURCES is
    // refused.
    let resources = Resources::from_slice(&[30_000, 0]).unwrap();
    assert_eq!(
        postcard::to_allocvec(&WireResources(resources)).unwrap(),
        [2, 0xB0, 0xEA, 0x01, 0]
    );
    assert_eq!(
        postcard::from_bytes::<WireResources>(&[2, 0xB0, 0xEA, 0x01, 0]),
        Ok(WireResources(resources))
    );
    let mut too_many = vec![u8::try_from(MAX_RESOURCES + 1).unwrap()];
    too_many.extend(vec![1; MAX_RESOURCES + 1]);
    assert!(postcard::from_bytes::<WireResources>(&too_many).is_err());
    // 17: health and amounts are u32 varints: a hit of 30,000 and one of
    // u32::MAX (five bytes) in a Hit event (variant 4).
    // 19: then the source: variant 0 `Spell` or 1 `Periodic` and the spell
    // index (one byte below 128), or 2 `AutoAttack`, 3 `Environment`.
    // 55: then whether it struck critically.
    let pulse = spell_bytes("pulse");
    let mend = spell_bytes("mend");
    let blight = spell_bytes("blight");
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Hit {
            actor: 1,
            target: 2,
            damage: 30_000,
            source: WireSource::Spell(WireSpell::named("pulse")),
            critical: false,
        })
        .unwrap(),
        tail(&[&[4, 1, 2, 0xB0, 0xEA, 0x01, 0], &pulse, &[0]])
    );
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Healed {
            actor: 1,
            target: 2,
            amount: u32::MAX,
            source: WireSource::Spell(WireSpell::named("mend")),
            critical: true,
        })
        .unwrap(),
        tail(&[&[5, 1, 2, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F, 0], &mend, &[1]])
    );
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Hit {
            actor: 0,
            target: 1,
            damage: 5,
            source: WireSource::Periodic(WireSpell::named("blight")),
            critical: false,
        })
        .unwrap(),
        tail(&[&[4, 0, 1, 5, 1], &blight, &[0]])
    );
    assert_eq!(postcard::to_allocvec(&WireSource::AutoAttack).unwrap(), [2]);
    assert_eq!(
        postcard::to_allocvec(&WireSource::Environment).unwrap(),
        [3]
    );
    // 19: an interrupter is (actor, spell, lockout ticks) after `Some`.
    let quell = spell_bytes("quell");
    let rift_bolt = spell_bytes("rift_bolt");
    assert_eq!(
        postcard::to_allocvec(&WireEvent::CastInterrupted {
            actor: 1,
            spell: WireSpell::named("rift_bolt"),
            reason: WireInterruptReason::Interrupted,
            by: Some(WireInterrupter {
                actor: 0,
                spell: WireSpell::named("quell"),
                lockout_ticks: 60,
            }),
        })
        .unwrap(),
        tail(&[&[3, 1], &rift_bolt, &[2, 1, 0], &quell, &[60]])
    );
    // 19: the new events follow `Rejected` (7), in this order.
    assert_eq!(
        postcard::to_allocvec(&WireEvent::AuraApplied {
            actor: 0,
            target: 1,
            spell: WireSpell::named("blight"),
            effect: 0,
            duration_ticks: 180,
        })
        .unwrap(),
        tail(&[&[8, 0, 1], &blight, &[0, 0xB4, 0x01]])
    );
    assert_eq!(
        postcard::to_allocvec(&WireEvent::AuraRemoved {
            actor: 0,
            target: 1,
            spell: WireSpell::named("blight"),
            effect: 0,
            reason: WireAuraRemoval::Replaced,
        })
        .unwrap(),
        tail(&[&[10, 0, 1], &blight, &[0, 3]])
    );
    let first_bytes = |event: WireEvent| postcard::to_allocvec(&event).unwrap()[0];
    for (variant, event) in reserved_and_new_events().into_iter().enumerate() {
        assert_eq!(usize::from(first_bytes(event)), 8 + variant, "{event:?}");
    }
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Died {
            actor: 1,
            killer: Some(0),
            source: Some(WireSource::Spell(WireSpell::named("pulse"))),
        })
        .unwrap(),
        tail(&[&[17, 1, 1, 0, 1, 0], &pulse])
    );
    // 20: `ControlResisted` follows `Died`: actor, target, spell, control,
    // then the reason (0 `Diminished`, 1 `Immune`).
    let clout = spell_bytes("clout");
    assert_eq!(
        postcard::to_allocvec(&WireEvent::ControlResisted {
            actor: 0,
            target: 1,
            spell: WireSpell::named("clout"),
            control: WireControl::Stun,
            reason: WireResisted::Immune,
        })
        .unwrap(),
        tail(&[&[18, 0, 1], &clout, &[0, 1]])
    );
    // 20: a fighter's diminishing returns are a list of (kind, applications,
    // ticks left) for each kind with a window, in kind order (600 ticks is
    // 0xD8 0x04), after its auras.
    let mut dr = arena_sim::diminishing::Diminishing::EMPTY;
    dr.set(
        arena_sim::diminishing::DrKind::Fear,
        arena_sim::diminishing::DrEntry {
            applications: 2,
            ticks_left: 600,
        },
    );
    dr.set(
        arena_sim::diminishing::DrKind::Displacement,
        arena_sim::diminishing::DrEntry {
            applications: 1,
            ticks_left: 3,
        },
    );
    let bytes = [2, 2, 2, 0xD8, 0x04, 6, 1, 3];
    assert_eq!(postcard::to_allocvec(&WireDiminishing(dr)).unwrap(), bytes);
    assert_eq!(
        postcard::from_bytes::<WireDiminishing>(&bytes),
        Ok(WireDiminishing(dr))
    );
    assert_eq!(
        postcard::to_allocvec(&WireDiminishing::default()).unwrap(),
        [0]
    );
    // Out of order, repeated, unknown kinds and empty entries are refused.
    for bad in [
        &[2, 6, 1, 3, 2, 2, 88][..],
        &[2, 2, 1, 3, 2, 1, 3],
        &[1, 7, 1, 3],
        &[1, 2, 0, 0],
    ] {
        assert!(
            postcard::from_bytes::<WireDiminishing>(bad).is_err(),
            "{bad:?}"
        );
    }
    let mut fighter = FighterState::new(&colosseum(1).fighters()[0], true);
    fighter.diminishing = WireDiminishing(dr);
    let encoded = postcard::to_allocvec(&fighter).unwrap();
    let auras = postcard::to_allocvec(&fighter.auras).unwrap();
    // 21: the swing timer and the engagement (0 and none here), and 24: the
    // areas (none), 28: the timed move (none), and 30: the resource
    // timing (no holds, no beat, 35: out of combat), and 32: a summon's
    // state (none), and 38: the anchors (none), and 54: the stat points
    // (none), and the wall (none, ADR 0232), sit between the DR and
    // `connected`; 35: `hidden` last.
    let tail = [
        &auras[..],
        &bytes[..],
        &[0, 0, 0, 0],
        &[0, 0, 0],
        &[0],
        &[0],
        &[0, 0, 0, 0],
        &[0],
        &[1],
        &[0],
    ]
    .concat();
    assert!(
        encoded.ends_with(&tail),
        "auras, DR, swing timer, engagement, areas, motion, tempo, unit, anchors, stats, wall, connected, hidden"
    );
    // 32: a summon's state is `Some` 1, its kind, owner, birth and expiry
    // ticks, order (0 free, 1 attack and its target, 2 guard and its ally),
    // its end, the swing haste and the focus (ADR 0110).
    let unit = WireUnit {
        kind: 0,
        owner: 1,
        born: 2,
        expires: 602,
        order: WireOrder::Attack(3),
        order_until: 200,
        swing_percent: 50,
        focus: Some(3),
    };
    let unit_bytes = [1, 0, 1, 2, 0xDA, 0x04, 1, 3, 0xC8, 0x01, 50, 1, 3];
    assert_eq!(postcard::to_allocvec(&Some(unit)).unwrap(), unit_bytes);
    assert_eq!(
        postcard::from_bytes::<Option<WireUnit>>(&unit_bytes),
        Ok(Some(unit))
    );
    let mut bad_order = unit_bytes;
    bad_order[6] = 4;
    assert!(postcard::from_bytes::<Option<WireUnit>>(&bad_order).is_err());
    // 32: why a summon left (0 expired .. 3 its owner died).
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Despawned {
            actor: 2,
            why: WireDespawn::OwnerDied
        })
        .unwrap(),
        [23, 2, 3]
    );
    assert!(postcard::from_bytes::<WireDespawn>(&[4]).is_err());
    // 33 (ADR 0111): `Regrown` is event variant 24: the owner, its unit;
    // `Hold` is order 3, after `Guard`; `NoCompanion` the rejection after
    // `NoSummons`.
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Regrown { actor: 0, unit: 2 }).unwrap(),
        [24, 0, 2]
    );
    assert_eq!(postcard::to_allocvec(&WireOrder::Hold(3)).unwrap(), [3, 3]);
    assert_eq!(
        postcard::to_allocvec(&WireRejection::NoCompanion).unwrap(),
        [postcard::to_allocvec(&WireRejection::NoSummons).unwrap()[0] + 1]
    );
    // 36 (ADR 0113): `Transferred` is event variant 25: the actor, from,
    // to, the amount as a varint (1 000 is 0xE8 0x07), the kind (`Shared`
    // is 1) and the link (a `Some` spell); `NoBond` the rejection after
    // `NoCompanion`.
    let link = WireSpell::from(SpellId::named("test_communion"));
    let mut transferred = vec![25, 0, 1, 2, 0xE8, 0x07, 1, 1];
    transferred.extend(postcard::to_allocvec(&link).unwrap());
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Transferred {
            actor: 0,
            from: 1,
            to: 2,
            amount: 1_000,
            kind: WireTransfer::Shared,
            link: Some(link),
        })
        .unwrap(),
        transferred
    );
    assert_eq!(
        postcard::to_allocvec(&WireRejection::NoBond).unwrap(),
        [postcard::to_allocvec(&WireRejection::NoCompanion).unwrap()[0] + 1]
    );
    // 37 (ADR 0116): `Spread` is event variant 26: the actor, from, to and
    // the spell; `Consumed` the aura removal after `Cancelled`.
    let fever = WireSpell::named("test_fever");
    let mut spread = vec![26, 0, 1, 2];
    spread.extend(postcard::to_allocvec(&fever).unwrap());
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Spread {
            actor: 0,
            from: 1,
            to: 2,
            spell: fever,
        })
        .unwrap(),
        spread
    );
    assert_eq!(
        postcard::to_allocvec(&WireAuraRemoval::Consumed).unwrap(),
        [5]
    );
    // 38 (ADR 0117): `Anchor` is event variant 27: the actor, the kind, the
    // point as zigzag varints, then the change (`Opened` 0 and its spell,
    // `Expired` 1, `Replaced` 2, `Consumed` 3 and its spell, `Dropped` 4);
    // `NoAnchor` the rejection after `NoBond`.
    let score = WireSpell::named("test_score");
    let mut opened = vec![27, 1, 0, 3, 0xD8, 0x04, 0];
    opened.extend(postcard::to_allocvec(&score).unwrap());
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Anchor {
            actor: 1,
            kind: 0,
            at: [-2, 300],
            change: WireAnchorChange::Opened(score),
        })
        .unwrap(),
        opened
    );
    assert_eq!(
        postcard::to_allocvec(&WireAnchorChange::Dropped).unwrap(),
        [4]
    );
    assert_eq!(
        postcard::to_allocvec(&WireRejection::NoAnchor).unwrap(),
        [26]
    );
    // 41 (ADR 0123): `AuraCleared` is event variant 28: the caster, the
    // fallen, the spell, the effect, then the ticks left as a varint.
    assert_eq!(
        postcard::to_allocvec(&WireEvent::AuraCleared {
            actor: 0,
            target: 1,
            spell: WireSpell::named("blight"),
            effect: 0,
            remaining_ticks: 150,
        })
        .unwrap(),
        [&[28, 0, 1][..], &blight, &[0, 0x96, 0x01]].concat()
    );
    // An anchor is its kind, the centre as zigzag varints, its ticks left,
    // then its flare (`None` 0, or `Some` 1, the spell and its ticks left);
    // at most `MAX_FIGHTER_ANCHORS` are read.
    let collapse = WireSpell::named("test_collapse");
    let tear = arena_sim::anchors::Anchor {
        kind: arena_sim::anchors::AnchorKind(0),
        centre: Position { x: -2, z: 300 },
        remaining_ticks: 400,
        flare: Some(arena_sim::anchors::Flare {
            spell: collapse.into(),
            remaining_ticks: 12,
        }),
    };
    let mut anchor_bytes = vec![1, 0, 3, 0xD8, 0x04, 0x90, 0x03, 1];
    anchor_bytes.extend(postcard::to_allocvec(&collapse).unwrap());
    anchor_bytes.push(12);
    assert_eq!(
        postcard::to_allocvec(&WireAnchors(vec![tear])).unwrap(),
        anchor_bytes
    );
    assert_eq!(
        postcard::from_bytes::<WireAnchors>(&anchor_bytes),
        Ok(WireAnchors(vec![tear]))
    );
    let count = u8::try_from(arena_sim::anchors::MAX_FIGHTER_ANCHORS + 1).unwrap();
    let mut too_many = vec![count];
    for _ in 0..count {
        too_many.extend_from_slice(&anchor_bytes[1..]);
    }
    assert!(postcard::from_bytes::<WireAnchors>(&too_many).is_err());
    // A wall (ADR 0232) is its spell, the centre as zigzag varints, its
    // aim and half length, the ticks it turns solid and goes on, and its
    // health; its events are variant 29: the owner, the spell, and the
    // change (`Struck` is 1: who, how much).
    let raises = WireSpell::named("test_wall");
    let wall = WireWall {
        spell: raises,
        x: -2,
        z: 300,
        aim: 5,
        half_length: 4_000,
        solid_at: 600,
        ends_at: 750,
        health: 6_000,
    };
    let raised = postcard::to_allocvec(&raises).unwrap();
    assert_eq!(
        postcard::to_allocvec(&wall).unwrap(),
        [
            &raised[..],
            &[
                3, 0xD8, 0x04, 5, 0xA0, 0x1F, 0xD8, 0x04, 0xEE, 0x05, 0xF0, 0x2E
            ]
        ]
        .concat()
    );
    assert_eq!(
        postcard::to_allocvec(&WireEvent::Wall {
            actor: 0,
            spell: raises,
            change: WireWallChange::Struck { by: 1, amount: 9 },
        })
        .unwrap(),
        [&[29, 0][..], &raised, &[1, 1, 9]].concat()
    );
    // 29: a fighter's lockouts are a list of (school, ticks left) for each
    // locked school, in school order (600 ticks is 0xD8 0x04), after the
    // GCD and before the cooldowns (ADR 0107).
    let bolt = SpellId::named("rift_bolt").spell().school.unwrap();
    let mend = SpellId::named("mend").spell().school.unwrap();
    assert!(bolt < mend, "the test data's order");
    let (b, m) = (bolt.index() as u8, mend.index() as u8);
    let mut locks = arena_sim::schools::Lockouts::EMPTY;
    locks.set(bolt, 600);
    locks.set(mend, 3);
    let bytes = [2, b, 0xD8, 0x04, m, 3];
    assert_eq!(postcard::to_allocvec(&WireLockouts(locks)).unwrap(), bytes);
    assert_eq!(
        postcard::from_bytes::<WireLockouts>(&bytes),
        Ok(WireLockouts(locks))
    );
    assert_eq!(
        postcard::to_allocvec(&WireLockouts::default()).unwrap(),
        [0]
    );
    // Out of order, repeated, unknown schools and empty locks are refused.
    let unknown = u8::try_from(arena_sim::schools::School::count()).unwrap();
    for bad in [
        &[2, m, 3, b, 3][..],
        &[2, b, 3, b, 3],
        &[1, unknown, 3],
        &[1, b, 0],
    ] {
        assert!(
            postcard::from_bytes::<WireLockouts>(bad).is_err(),
            "{bad:?}"
        );
    }
    let mut fighter = FighterState::new(&colosseum(1).fighters()[0], true);
    fighter.gcd_remaining = 7;
    fighter.lockouts = WireLockouts(locks);
    let encoded = postcard::to_allocvec(&fighter).unwrap();
    let cooldowns = postcard::to_allocvec(&fighter.cooldowns).unwrap();
    let middle = [&[7][..], &bytes[..], &cooldowns[..]].concat();
    assert!(
        encoded.windows(middle.len()).any(|window| window == middle),
        "GCD, lockouts, cooldowns"
    );
    // 16: a spell is its index in the combat data (ADR 0093), a varint; the
    // indices come from the data, so the bytes are built from them.
    let blight_id = SpellId::named("blight");
    // One varint byte below 128, two from there (low seven bits first).
    let index = blight_id.index();
    let b: Vec<u8> = if index < 0x80 {
        vec![index as u8]
    } else {
        vec![(index & 0x7F) as u8 | 0x80, (index >> 7) as u8]
    };
    assert_eq!(
        postcard::to_allocvec(&WireSpell::from(blight_id)).unwrap(),
        b
    );
    // An index the data does not define is refused at decode.
    let past = u16::try_from(SpellId::count()).unwrap();
    assert!(postcard::from_bytes::<WireSpell>(&postcard::to_allocvec(&past).unwrap()).is_err());
    assert_eq!(
        postcard::from_bytes::<WireSpell>(&postcard::to_allocvec(&(past - 1)).unwrap()),
        Ok(WireSpell::from(
            SpellId::from_index(SpellId::count() - 1).unwrap()
        ))
    );
    // 15: auras are a length-prefixed list of (spell, effect, caster,
    // remaining ticks); 179 is 0xB3 0x01. 25: then the amount a shield
    // holds (0 here, ADR 0103).
    let blight = arena_sim::auras::Auras::from_list(&[arena_sim::auras::Aura {
        spell: blight_id,
        effect: 0,
        caster: 1,
        remaining_ticks: 179,
        amount: 0,
    }])
    .unwrap();
    assert_eq!(
        postcard::to_allocvec(&WireAuras(blight)).unwrap(),
        [&[1][..], &b, &[0, 1, 0xB3, 0x01, 0]].concat()
    );
    assert_eq!(
        postcard::from_bytes::<WireAuras>(&[&[1][..], &b, &[0, 1, 0xB3, 0x01, 0]].concat()),
        Ok(WireAuras(blight))
    );
    // More than MAX_AURAS is refused.
    let mut too_many = vec![17];
    too_many.extend([&b[..], &[0, 1, 1, 0]].concat().repeat(17));
    assert!(postcard::from_bytes::<WireAuras>(&too_many).is_err());
    // 16: cooldowns list only the spells cooling down, as (gap, ticks)
    // pairs in index order: spell 1 at 5 ticks and the last spell at 300
    // (0xAC 0x02).
    let last = SpellId::count() - 1;
    let mut cooldowns = WireCooldowns::default();
    cooldowns[1] = 5;
    cooldowns[last] = 300;
    // The gap is a varint too (one byte until the data passes 129 spells).
    let gap = postcard::to_allocvec(&u32::try_from(last - 2).unwrap()).unwrap();
    let golden = [&[2, 1, 5][..], &gap, &[0xAC, 0x02]].concat();
    assert_eq!(postcard::to_allocvec(&cooldowns).unwrap(), golden);
    assert_eq!(
        postcard::from_bytes::<WireCooldowns>(&golden),
        Ok(cooldowns)
    );
    assert_eq!(
        postcard::to_allocvec(&WireCooldowns::default()).unwrap(),
        [0]
    );
    // A zero entry, an index past the data's spells and more entries than
    // spells are refused.
    assert!(postcard::from_bytes::<WireCooldowns>(&[1, 1, 0]).is_err());
    let past = u32::try_from(SpellId::count()).unwrap();
    let past = postcard::to_allocvec(&[(past, 5u32)]).unwrap();
    assert!(postcard::from_bytes::<WireCooldowns>(&past).is_err());
    let too_many = postcard::to_allocvec(&vec![(0u32, 1u32); SpellId::count() + 1]).unwrap();
    assert!(postcard::from_bytes::<WireCooldowns>(&too_many).is_err());
    // Hub worlds (12): the member relay is variants 7 and 8.
    assert_eq!(
        ServerMessage::Member(Box::new(Member {
            id: 300,
            handle: None,
            tags: Tags { admin: true },
            appearance: None,
            cosmetics: Cosmetics::default(),
        }))
        .encode(),
        // variant 7, id 300 (varint), no handle, admin, no look, and no
        // display name, title or glows (51).
        [7, 0xAC, 0x02, 0, 1, 0, 0, 0, 0]
    );
    assert_eq!(ServerMessage::MemberLeft { id: 7 }.encode(), [8, 7]);
    // 13: a world delta is variant 9, its base tick, then the delta bytes.
    assert_eq!(
        ServerMessage::WorldDelta(Box::new(WorldDelta {
            base: 300,
            body: vec![1, 2],
        }))
        .encode(),
        [9, 0xAC, 0x02, 2, 1, 2]
    );
    assert_eq!(
        ClientMessage::Input(InputFrame {
            view_tick: 120,
            cast_buffer: 12,
            ..input(300)
        })
        .encode(),
        // variant 1, seq 300 (varint), x -1000 / z 707 (zigzag varints),
        // facing 0xC000, jump, WireAction::Cast { the attack spell's index
        // (a varint), Some(3) }, view_tick 120, cast_buffer 12; 49: the
        // selected target, Some(3) (ADR 0099 amended 2026-12-18); 50: no
        // aura cancelled, None (ADR 0146).
        [
            &[
                1, 0xAC, 0x02, 0xCF, 0x0F, 0x86, 0x0B, 0x80, 0x80, 0x03, 1, 1
            ][..],
            &postcard::to_allocvec(&WireSpell::from(SpellId::attack())).unwrap(),
            &[1, 3, 120, 12, 1, 3, 0],
        ]
        .concat()
    );
    // 50: a cancelled aura is Some, then its spell's index (a varint).
    assert_eq!(
        ClientMessage::Input(InputFrame {
            cancel_aura: Some(WireSpell::from(SpellId::attack())),
            ..InputFrame::default()
        })
        .encode(),
        [
            &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1][..],
            &postcard::to_allocvec(&WireSpell::from(SpellId::attack())).unwrap(),
        ]
        .concat()
    );
    // Scoreboard golden suffix: `scoreboard: None, roster: None, events: []`
    // ends in `[0, 0, 0]`; `scoreboard: Some([s0, s1])` pins exact
    // `FighterScore` field order.
    let mut base_finished = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    base_finished.result = Some(WireResult::Won { team: 0 });
    let without_board = ServerMessage::Snapshot(base_finished.clone()).encode();
    assert_eq!(&without_board[without_board.len() - 3..], &[0, 0, 0]);
    let with_board = ServerMessage::Snapshot(base_finished.with_scoreboard(vec![
        FighterScore {
            damage_done: 125,
            damage_taken: 40,
            healing_done: 30,
            healing_received: 0,
            killing_blows: 1,
        },
        FighterScore {
            damage_done: 40,
            damage_taken: 125,
            healing_done: 0,
            healing_received: 0,
            killing_blows: 0,
        },
    ]))
    .encode();
    let prefix_len = without_board.len() - 3;
    assert_eq!(&with_board[..prefix_len], &without_board[..prefix_len]);
    assert_eq!(
        &with_board[prefix_len..],
        &[1, 2, 125, 40, 30, 0, 1, 40, 125, 0, 0, 0, 0, 0]
    );
    // A hub world's roster sits between `scoreboard` and `events`.
    let roster = WireRoster {
        slots: vec![WireSlot {
            occupant: WireOccupant::TrainingEnemy,
            id: 1,
            home: [-3, 2],
            home_facing: 0x8000,
            respawn_at: Some(5),
        }],
        next_id: 2,
    };
    // One slot: occupant 2, id 1, home -3 / 2 (zigzag 5, 4), facing 0x8000
    // (varint), respawn Some(5); next id 2.
    assert_eq!(
        postcard::to_allocvec(&roster).unwrap(),
        [1, 2, 1, 5, 4, 0x80, 0x80, 0x02, 1, 5, 2]
    );
    // Protocol 45 (ADR 0110 and ADR 0075 amended): a pet's slot is
    // occupant 3, a healing dummy's 4.
    for (occupant, byte) in [(WireOccupant::Summon, 3), (WireOccupant::HealingDummy, 4)] {
        assert_eq!(postcard::to_allocvec(&occupant).unwrap(), [byte]);
    }
    let world = ServerMessage::Snapshot(Snapshot::capture(&Arena::hub(), 0, Vec::new(), &[]));
    let world = world.encode();
    let roster = postcard::to_allocvec(&WireRoster::of(&Arena::hub()).unwrap()).unwrap();
    // ..., scoreboard None (0), roster Some (1), the roster, events [] (0).
    let mut suffix = vec![0, 1];
    suffix.extend_from_slice(&roster);
    suffix.push(0);
    assert_eq!(&world[world.len() - suffix.len()..], suffix.as_slice());
    // The browser runtime reads these two-byte error frames itself (so a
    // tab whose engine is paused still stops on a final error); its tests
    // pin the same table in web/src/domain/network.ts.
    let codes = [
        ErrorCode::VersionMismatch,
        ErrorCode::BadTicket,
        ErrorCode::MatchFull,
        ErrorCode::MatchOver,
        ErrorCode::RateLimited,
        ErrorCode::Malformed,
        ErrorCode::HelloTimeout,
        ErrorCode::ServerShutdown,
        ErrorCode::Replaced,
        ErrorCode::ClassNotOffered,
    ];
    for (index, code) in codes.into_iter().enumerate() {
        assert_eq!(ServerMessage::Error(code).encode(), [3, index as u8]);
    }
    // Welcome is variant 0, which the runtime keeps when trimming a backlog.
    assert_eq!(server_samples()[0].encode()[0], 0);
    assert_eq!(server_samples()[1].encode()[0], 0);
    assert_eq!(server_samples()[2].encode()[0], 1);
}
