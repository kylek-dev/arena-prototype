//! Whole frames: round trips, size limits, malformed and arbitrary bytes.

use super::*;

fn client_samples() -> Vec<ClientMessage> {
    vec![
        ClientMessage::Hello {
            protocol: PROTOCOL_VERSION,
            ticket: vec![7; MAX_TICKET],
            appearance: None,
            class: None,
            stats: None,
        },
        ClientMessage::Hello {
            protocol: PROTOCOL_VERSION,
            ticket: vec![7; 64],
            appearance: Some(Box::new(sample_appearance())),
            class: None,
            stats: None,
        },
        ClientMessage::Hello {
            protocol: 0,
            ticket: Vec::new(),
            appearance: None,
            class: None,
            stats: None,
        },
        ClientMessage::Input(input(u32::MAX)),
        ClientMessage::Input(InputFrame {
            seq: 42,
            action: WireAction::CancelCast,
            view_tick: u64::MAX,
            ..InputFrame::default()
        }),
        ClientMessage::Input(InputFrame::default()),
        // A ground cast at the farthest point the wire allows (ADR 0101).
        ClientMessage::Input(InputFrame {
            seq: u32::MAX,
            action: WireAction::CastAt {
                spell: WireSpell::named("test_ground_blast"),
                point: WirePoint {
                    x: -arena_sim::arena::MAX_GROUND_COORD,
                    z: arena_sim::arena::MAX_GROUND_COORD,
                },
                turn: 0,
            },
            cast_buffer: u8::MAX,
            view_tick: u64::MAX,
            ..InputFrame::default()
        }),
        // The attack input (ADR 0125).
        ClientMessage::Input(InputFrame {
            seq: 7,
            action: WireAction::Attack { target: u8::MAX },
            cast_buffer: 3,
            ..InputFrame::default()
        }),
        ClientMessage::Ping { nonce: 0xDEAD_BEEF },
        // A class choice (ADR 0128).
        ClientMessage::SetClass {
            class: WireClass(Class::Gladiator),
        },
        ClientMessage::Loaded,
        // A build (ADR 0168), alone and in a hello.
        ClientMessage::SetStats {
            stats: WireStats(StatPoints::default_build()),
        },
        ClientMessage::Hello {
            protocol: PROTOCOL_VERSION,
            ticket: vec![7; MAX_TICKET],
            appearance: Some(Box::new(sample_appearance())),
            class: Some(WireClass(Class::Gladiator)),
            stats: Some(WireStats(StatPoints::default_build())),
        },
        // A look change (protocol 46, ADR 0057 amended 2026-12-17).
        ClientMessage::SetLook {
            appearance: Box::new(sample_appearance()),
        },
        // A cosmetics change (protocol 51, ADR 0151): the longest ticket.
        ClientMessage::Restyle {
            ticket: vec![9; MAX_TICKET],
        },
    ]
}

#[test]
fn every_message_round_trips_within_its_frame_limit() {
    for message in client_samples() {
        let frame = message.encode();
        assert!(frame.len() <= MAX_CLIENT_FRAME, "{message:?}");
        assert_eq!(ClientMessage::decode(&frame), Ok(message));
    }
    for message in server_samples() {
        let frame = message.encode();
        assert!(frame.len() <= MAX_SERVER_FRAME, "{}", frame.len());
        assert_eq!(ServerMessage::decode(&frame), Ok(message));
    }
}

/// `fighter` at its widest on the wire (ADR 0100): every aura a full
/// shield, every diminishing-returns window and lockout as long as the
/// data allows, a move to the far corner and the longest tempo.
fn widen(fighter: &mut FighterState) {
    widen_auras(fighter);
    widen_motion(fighter);
    widen_kit_state(fighter);
    // Its wall (ADR 0232), at the floor's far corner, as late as ticks go.
    fighter.wall = Some(WireWall {
        spell: WireSpell(u16::MAX),
        x: -arena_sim::arena::MAX_GROUND_COORD,
        z: -arena_sim::arena::MAX_GROUND_COORD,
        aim: u16::MAX,
        half_length: arena_sim::walls::MAX_WALL_WIDTH_MM / 2,
        solid_at: u64::MAX,
        ends_at: u64::MAX,
        health: arena_sim::data::MAX_AMOUNT,
    });
}

/// A unit (a hub world's pet, ADR 0110 amended) at its widest: what a
/// unit may hold (`Combatant::is_valid_unit`), its auras, diminishing
/// returns and a move; no lockouts, tempo or anchors, which a unit never
/// has.
fn widen_unit(fighter: &mut FighterState) {
    widen_auras(fighter);
    widen_motion(fighter);
}

/// Every aura holding the widest amount and every running
/// diminishing-returns window as long as data may make it.
fn widen_auras(fighter: &mut FighterState) {
    let longest = arena_sim::data::ticks(arena_sim::data::MAX_TIME_MS);
    // Every aura holding the widest amount (ADR 0103): five bytes, as a
    // threshold control's grace mark takes (ADR 0118; a shield's takes at
    // most four). (No rule holds this on a shield, and their cap together
    // would refuse it on decode; the frame only bounds the encoding.)
    let shields: Vec<_> = fighter
        .auras
        .0
        .iter()
        .map(|aura| arena_sim::auras::Aura {
            spell: SpellId::named("test_ward"),
            amount: arena_sim::auras::GRACE_MARK | arena_sim::data::MAX_AMOUNT,
            ..*aura
        })
        .collect();
    fighter.auras = WireAuras(arena_sim::auras::Auras::from_list(&shields).unwrap());
    let active: Vec<_> = fighter.diminishing.0.active().collect();
    for (kind, entry) in active {
        fighter.diminishing.0.set(
            kind,
            arena_sim::diminishing::DrEntry {
                ticks_left: longest,
                ..entry
            },
        );
    }
}

/// 28: a move to the floor's far corner at the longest step and time
/// (ADR 0106).
fn widen_motion(fighter: &mut FighterState) {
    let corner = arena_sim::arena::MAX_GROUND_COORD;
    fighter.motion = Some(WireMotion {
        kind: WireDisplacement::Dash,
        spell: WireSpell::named("test_ashen"),
        goal: WireMotionGoal::Point([-corner, -corner]),
        step_mm: arena_sim::forced::MAX_MOTION_STEP_MM,
        remaining_ticks: arena_sim::forced::MAX_MOTION_TICKS,
        untargetable: true,
    });
}

/// A fighter's own state at its widest: its lockouts, tempo and ground
/// anchors.
fn widen_kit_state(fighter: &mut FighterState) {
    let longest = arena_sim::data::ticks(arena_sim::data::MAX_TIME_MS);
    // 29: as many schools locked as any class's timed spells span
    // (ADR 0107), each as long as the data allows: the most a
    // fighter's lockouts take.
    let most = arena_sim::classes::Class::ALL
        .into_iter()
        .map(|class| every_lock(class).0.active().count())
        .max()
        .unwrap_or(0);
    let mut locks = arena_sim::schools::Lockouts::EMPTY;
    for school in arena_sim::schools::School::all().take(most) {
        locks.set(school, longest);
    }
    fighter.lockouts = WireLockouts(locks);
    let corner = arena_sim::arena::MAX_GROUND_COORD;
    // 30: every resource held as long as a resource rule may wait,
    // and a beat as long (ADR 0108): the most a fighter's tempo takes.
    let wait = arena_sim::data::ticks(arena_sim::data::MAX_RESOURCE_WAIT_MS);
    let last = arena_sim::schools::School::all().last().unwrap();
    fighter.tempo = WireTempo(arena_sim::resources::Tempo {
        holds: [wait; arena_sim::spells::MAX_RESOURCES],
        beat: Some(arena_sim::resources::Beat {
            school: last,
            ticks_left: wait,
        }),
        // In combat as long as it lasts (ADR 0112).
        combat: arena_sim::resources::combat_ticks(),
    });
    // 38: as many ground anchors as a fighter holds, at the floor's far
    // corner, as long as a kind may last, each flaring as long as an area
    // may wait (ADR 0117).
    let collapse = SpellId::named("test_collapse");
    fighter.anchors = WireAnchors(vec![
        arena_sim::anchors::Anchor {
            kind: arena_sim::anchors::AnchorKind(0),
            centre: Position {
                x: -corner,
                z: -corner,
            },
            remaining_ticks: arena_sim::data::ticks(arena_sim::anchors::MAX_ANCHOR_LIFETIME_MS),
            flare: Some(arena_sim::anchors::Flare {
                spell: collapse,
                remaining_ticks: arena_sim::data::ticks(arena_sim::data::MAX_DELAY_MS),
            }),
        };
        arena_sim::anchors::MAX_FIGHTER_ANCHORS
    ]);
}

/// The largest frame the server can send (ADR 0100): a full hub world of
/// [`busy_world`] with every diminishing-returns window as long as data
/// may make it (ten minutes) and every aura a full shield (ADR 0103), plus
/// the bytes two-byte spell indices would
/// add with data of up to `MAX_SPELLS` spells, fits the frame limit. Since
/// protocol 31 (ADR 0109) it is one player's view: their own full kit
/// cooling down and their buffered cast, and every other fighter with its
/// attack's cooldown only.
#[test]
fn the_largest_world_snapshot_fits_a_frame() {
    let mut snapshot = busy_world();
    // Each fighter at its widest for what it is (the fresh-eyes review of
    // 2026-12-16): a player in full; a practice post with everything the
    // roster check lets it hold but a move (it is pinned to its post); a
    // pet with only what a unit may hold.
    let occupants: Vec<WireOccupant> = snapshot
        .roster
        .as_ref()
        .unwrap()
        .slots
        .iter()
        .map(|slot| slot.occupant)
        .collect();
    for (fighter, occupant) in snapshot.fighters.iter_mut().zip(occupants).skip(1) {
        match occupant {
            WireOccupant::Summon => widen_unit(fighter),
            WireOccupant::TrainingEnemy | WireOccupant::HealingDummy => {
                widen_auras(fighter);
                widen_kit_state(fighter);
            }
            _ => widen(fighter),
        }
    }
    // Exactly one fighter in full (ADR 0109), the rest concealed.
    assert_eq!(
        snapshot
            .fighters
            .iter()
            .filter(|fighter| !fighter.is_concealed())
            .count(),
        1
    );
    let pets = snapshot
        .fighters
        .iter()
        .filter(|fighter| fighter.unit.is_some())
        .count();
    let frame = ServerMessage::Snapshot(snapshot).encode();
    // With more than 127 spells an index takes two bytes: each fighter's
    // cast, auras, areas, anchors' flares, move and attack cooldown gap,
    // both spells of each event, and the recipient's buffered cast and at
    // most seven cooldown gaps of 128 or more among its kit's entries. A
    // pet (ADR 0110 amended) holds no cast, cooldown, area or anchor, so
    // only its auras and its move.
    let wider = (MAX_WORLD_FIGHTERS - pets)
        * (3 + arena_sim::auras::MAX_AURAS
            + arena_sim::zones::MAX_FIGHTER_AREAS
            + arena_sim::anchors::MAX_FIGHTER_ANCHORS)
        + pets * (1 + arena_sim::auras::MAX_AURAS)
        + (1 + 7)
        + 2 * MAX_EVENTS;
    println!(
        "largest world snapshot: {} bytes, {} with two-byte spell indices, limit {MAX_SERVER_FRAME}",
        frame.len(),
        frame.len() + wider
    );
    assert!(
        frame.len() + wider <= MAX_SERVER_FRAME,
        "{} + {wider} bytes",
        frame.len()
    );
}

/// The largest match frame with summons (ADR 0110): six players at their
/// widest (one in full, as [`busy_world`]'s), then summon places up to
/// `MAX_MATCH_FIGHTERS`, each summon at its widest (full shields, every
/// diminishing-returns window, a move, an engagement, its own state with
/// the longest varints), a full scoreboard and the most events, fits the
/// frame limit with two-byte spell indices. Companions (ADR 0111) are
/// summons in these places, a companion on every player included, and
/// each player's areas carry an anchor (19,247 bytes at protocol 33).
#[test]
fn the_largest_match_with_summons_fits_a_frame() {
    let world = busy_world();
    let players = MAX_FIGHTERS;
    // The world's last players: its viewer (in full) and five concealed.
    let last_player = arena_sim::hub::POSTS + arena_sim::arena::HUB_PLAYER_CAP;
    let mut fighters: Vec<FighterState> =
        world.fighters[last_player - players..last_player].to_vec();
    for fighter in &mut fighters {
        widen(fighter);
    }
    let last = (MAX_MATCH_FIGHTERS - 1) as u8;
    let mut summon = fighters[0].clone();
    summon.conceal();
    summon.cooldowns = WireCooldowns(vec![0; SpellId::count()]);
    summon.resources = WireResources::default();
    summon.gcd_remaining = 0;
    summon.lockouts = WireLockouts(arena_sim::schools::Lockouts::EMPTY);
    summon.active_cast = None;
    summon.areas = WireAreas(Vec::new());
    // 38: a summon holds no anchors (ADR 0117).
    summon.anchors = WireAnchors(Vec::new());
    summon.wall = None;
    summon.tempo = WireTempo(arena_sim::resources::Tempo::IDLE);
    summon.health = arena_sim::data::MAX_AMOUNT;
    summon.swing_remaining = u32::MAX;
    summon.engaged = Some(WireEngaged {
        actor: last,
        chosen: true,
    });
    summon.unit = Some(WireUnit {
        kind: u16::MAX,
        owner: last,
        born: u64::MAX,
        expires: u64::MAX,
        order: WireOrder::Attack(last),
        order_until: u64::MAX,
        swing_percent: u16::MAX,
        focus: Some(last),
    });
    fighters.resize(MAX_MATCH_FIGHTERS, summon);
    let snapshot = Snapshot {
        tick: u64::MAX,
        ack: u32::MAX,
        queued: u8::MAX,
        hash: u64::MAX,
        result: Some(WireResult::Won { team: 1 }),
        fighters,
        scoreboard: Some(vec![
            FighterScore {
                damage_done: u32::MAX,
                damage_taken: u32::MAX,
                healing_done: u32::MAX,
                healing_received: u32::MAX,
                killing_blows: u16::MAX,
            };
            players
        ]),
        roster: None,
        events: world.events.clone(),
    };
    let frame = ServerMessage::Snapshot(snapshot).encode();
    let wider = MAX_MATCH_FIGHTERS
        * (3 + arena_sim::auras::MAX_AURAS
            + arena_sim::zones::MAX_FIGHTER_AREAS
            + arena_sim::anchors::MAX_FIGHTER_ANCHORS)
        + (1 + 7)
        + 2 * MAX_EVENTS;
    println!(
        "largest match with summons: {} bytes, {} with two-byte spell indices, limit {MAX_SERVER_FRAME}",
        frame.len(),
        frame.len() + wider
    );
    assert!(
        frame.len() + wider <= MAX_SERVER_FRAME,
        "{} + {wider} bytes",
        frame.len()
    );
}

/// A match with summons (ADR 0110) round-trips: the players, then their
/// summons, each with its own state, the events that raised and ended
/// them; a summon on the wrong team, owned by no player, or a score per
/// fighter rather than per player is refused.
#[test]
fn a_match_with_summons_round_trips_and_its_shape_is_checked() {
    let mut arena = Arena::seated(
        arena_map::colosseum().layout,
        &[arena_sim::classes::Class::TestMelee; 2],
    )
    .unwrap();
    let raise = |arena: &mut Arena| {
        arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("test_raise"),
            target: Some(0),
        }])
    };
    let mut events = raise(&mut arena);
    for _ in 0..15 {
        events.extend(arena.step(&[]));
    }
    events.extend(raise(&mut arena));
    let wire: Vec<TickEvent> = events
        .iter()
        .filter_map(WireEvent::for_spectator)
        .map(|event| TickEvent { tick: 1, event })
        .collect();
    assert!(wire.iter().any(|item| matches!(
        item.event,
        WireEvent::Summoned {
            actor: 0,
            unit: 2,
            ..
        }
    )));
    let snapshot = Snapshot::capture(&arena, 1, wire, &[true; 2]).view(Some(0));
    assert_eq!(snapshot.fighters.len(), 5);
    assert!(snapshot.fighters[2].unit.is_some());
    assert!(snapshot.fighters[3].unit.is_some(), "a gone place pads");
    let frame = ServerMessage::Snapshot(snapshot.clone()).encode();
    assert_eq!(
        ServerMessage::decode(&frame),
        Ok(ServerMessage::Snapshot(snapshot.clone()))
    );
    let refused = |snapshot: Snapshot| {
        assert_eq!(
            ServerMessage::decode(&ServerMessage::Snapshot(snapshot).encode()),
            Err(DecodeError::OverLimit)
        );
    };
    // Owned across the teams.
    let mut wrong = snapshot.clone();
    wrong.fighters[2].unit.as_mut().unwrap().owner = 1;
    refused(wrong);
    // Owned by a summon.
    let mut wrong = snapshot.clone();
    wrong.fighters[4].unit.as_mut().unwrap().owner = 2;
    refused(wrong);
    // A player after the summons.
    let mut wrong = snapshot.clone();
    wrong.fighters.push(wrong.fighters[1].clone());
    refused(wrong);
    // A kind the data lacks.
    let mut wrong = snapshot.clone();
    wrong.fighters[2].unit.as_mut().unwrap().kind = u16::MAX;
    refused(wrong);
    // A despawn of a player.
    let mut wrong = snapshot.clone();
    wrong.events = vec![TickEvent {
        tick: 1,
        event: WireEvent::Despawned {
            actor: 1,
            why: WireDespawn::Expired,
        },
    }];
    refused(wrong);
    // A summon's despawn is fine.
    let mut right = snapshot.clone();
    right.events = vec![TickEvent {
        tick: 1,
        event: WireEvent::Despawned {
            actor: 2,
            why: WireDespawn::OwnerDied,
        },
    }];
    let frame = ServerMessage::Snapshot(right.clone()).encode();
    assert_eq!(
        ServerMessage::decode(&frame),
        Ok(ServerMessage::Snapshot(right))
    );
    // A scoreboard holds one score a player.
    let mut over = snapshot.clone();
    over.result = Some(WireResult::Won { team: 0 });
    over.scoreboard = Some(vec![FighterScore::default(); 5]);
    refused(over.clone());
    over.scoreboard = Some(vec![FighterScore::default(); 2]);
    let frame = ServerMessage::Snapshot(over.clone()).encode();
    assert_eq!(
        ServerMessage::decode(&frame),
        Ok(ServerMessage::Snapshot(over))
    );
}

#[test]
fn ordinary_traffic_is_small() {
    // Budgets, not measurements of a network: at 30 Hz a 3v3 snapshot
    // without events costs each player under 8 KB/s (only the spells cooling
    // down are sent since ADR 0093, so kits of any size cost the same while
    // idle), and input under 0.6 KB/s. 266 bytes are 8 KB/s; a build's
    // fourth stat (protocol 56) brought it from 253 to 259.
    assert!(ClientMessage::Input(input(1_000_000)).encode().len() <= 22);
    let quiet = ServerMessage::Snapshot(Snapshot::capture(
        &colosseum(3),
        70_000,
        Vec::new(),
        &[true; MAX_FIGHTERS],
    ));
    assert!(quiet.encode().len() <= 266, "{}", quiet.encode().len());
}

#[test]
fn malformed_frames_are_rejected_not_trusted() {
    let hello = client_samples()[0].encode();
    assert_eq!(ClientMessage::decode(&[]), Err(DecodeError::Empty));
    assert_eq!(
        ClientMessage::decode(&vec![2; MAX_CLIENT_FRAME + 1]),
        Err(DecodeError::Oversized)
    );
    // Truncated anywhere.
    for cut in 1..hello.len() {
        assert_eq!(
            ClientMessage::decode(&hello[..cut]),
            Err(DecodeError::Malformed),
            "{cut}"
        );
    }
    // Trailing bytes.
    let mut padded = ClientMessage::Ping { nonce: 1 }.encode();
    padded.push(0);
    assert_eq!(ClientMessage::decode(&padded), Err(DecodeError::Malformed));
    // Unknown variants, invalid bool and enum/option tags.
    assert_eq!(ClientMessage::decode(&[9, 0]), Err(DecodeError::Malformed));
    let mut bad_bool = ClientMessage::Input(input(1)).encode();
    let jump = bad_bool.len() - 9;
    bad_bool[jump] = 2;
    assert_eq!(
        ClientMessage::decode(&bad_bool),
        Err(DecodeError::Malformed)
    );
    let mut bad_action = ClientMessage::Input(input(1)).encode();
    let action_tag = bad_action.len() - 8;
    // Past every spell the data holds (a varint of one or more bytes).
    bad_action.splice(action_tag..=action_tag, past_every_spell());
    assert_eq!(
        ClientMessage::decode(&bad_action),
        Err(DecodeError::Malformed)
    );
    let mut bad_spell = ClientMessage::Input(input(1)).encode();
    let spell_tag = bad_spell.len() - 7;
    bad_spell[spell_tag] = 99;
    assert_eq!(
        ClientMessage::decode(&bad_spell),
        Err(DecodeError::Malformed)
    );
    // A length prefix promising more than the frame holds.
    assert_eq!(
        ClientMessage::decode(&[0, 1, 0xFF, 0xFF, 0x03, 1, 2]),
        Err(DecodeError::Malformed)
    );
    // Well formed but over a field limit.
    let long = ClientMessage::Hello {
        protocol: PROTOCOL_VERSION,
        ticket: vec![0; MAX_TICKET + 1],
        appearance: None,
        class: None,
        stats: None,
    };
    assert_eq!(
        ClientMessage::decode(&long.encode()),
        Err(DecodeError::OverLimit)
    );
    // Malformed / oversized appearance identifiers, counts, duplicates, and morph weight.
    let mut bad_looks = vec![
        WireAppearance {
            ancestry: "".into(),
            ..sample_appearance()
        },
        WireAppearance {
            body: "../etc/passwd".into(),
            ..sample_appearance()
        },
        WireAppearance {
            skin_tone: "a/b".into(),
            ..sample_appearance()
        },
        WireAppearance {
            hair_color: "x".repeat(MAX_APPEARANCE_ID + 1),
            ..sample_appearance()
        },
        WireAppearance {
            facial_hair_color: "no.dots".into(),
            ..sample_appearance()
        },
        WireAppearance {
            brow_color: "".into(),
            ..sample_appearance()
        },
        WireAppearance {
            brow_color: "../brows".into(),
            ..sample_appearance()
        },
        WireAppearance {
            eyes: "has space".into(),
            ..sample_appearance()
        },
        WireAppearance {
            build: 101,
            ..sample_appearance()
        },
        WireAppearance {
            muscle: 101,
            ..sample_appearance()
        },
        WireAppearance {
            groups: vec![("hair".into(), "A".into()), ("hair".into(), "B".into())],
            ..sample_appearance()
        },
        WireAppearance {
            groups: (0..=MAX_APPEARANCE_GROUPS)
                .map(|i| (format!("g{i}"), "v".into()))
                .collect(),
            ..sample_appearance()
        },
        WireAppearance {
            variants: vec![("Skin".into(), "a".into()), ("Skin".into(), "b".into())],
            ..sample_appearance()
        },
        WireAppearance {
            variants: (0..=MAX_APPEARANCE_VARIANTS)
                .map(|i| (format!("m{i}"), "v".into()))
                .collect(),
            ..sample_appearance()
        },
    ];
    for bad in bad_looks.drain(..) {
        let hello = ClientMessage::Hello {
            protocol: PROTOCOL_VERSION,
            ticket: vec![1, 2],
            appearance: Some(Box::new(bad.clone())),
            class: None,
            stats: None,
        };
        assert_eq!(
            ClientMessage::decode(&hello.encode()),
            Err(DecodeError::OverLimit)
        );
        let set_look = ClientMessage::SetLook {
            appearance: Box::new(bad.clone()),
        };
        assert_eq!(
            ClientMessage::decode(&set_look.encode()),
            Err(DecodeError::OverLimit)
        );
        let server_msg = ServerMessage::Appearances(vec![Some(bad), None]);
        assert_eq!(
            ServerMessage::decode(&server_msg.encode()),
            Err(DecodeError::OverLimit)
        );
    }
    // Invalid roster lengths in ServerMessage::Appearances (empty, odd, > MAX_FIGHTERS).
    for bad_len in [0, 1, 3, 5, MAX_FIGHTERS + 2] {
        let server_msg = ServerMessage::Appearances(vec![None; bad_len]);
        assert_eq!(
            ServerMessage::decode(&server_msg.encode()),
            Err(DecodeError::OverLimit)
        );
    }
    // Oversized Hello exceeding MAX_CLIENT_FRAME is rejected as Oversized.
    let huge_hello = ClientMessage::Hello {
        protocol: PROTOCOL_VERSION,
        ticket: vec![0; MAX_TICKET],
        appearance: Some(Box::new(WireAppearance {
            groups: (0..MAX_APPEARANCE_GROUPS)
                .map(|i| (format!("g{i:0>30}"), "v".repeat(MAX_APPEARANCE_ID)))
                .collect(),
            ..sample_appearance()
        })),
        class: None,
        stats: None,
    };
    assert_eq!(
        ClientMessage::decode(&huge_hello.encode()),
        Err(DecodeError::Oversized)
    );
    // Bad group/variant keys & raw invalid UTF-8 bytes inside WireAppearance are rejected.
    for bad_pair in [
        WireAppearance {
            groups: vec![("../bad".into(), "ok".into())],
            ..sample_appearance()
        },
        WireAppearance {
            groups: vec![("hair".into(), "".into())],
            ..sample_appearance()
        },
        WireAppearance {
            variants: vec![("bad key".into(), "ok".into())],
            ..sample_appearance()
        },
    ] {
        let hello = ClientMessage::Hello {
            protocol: PROTOCOL_VERSION,
            ticket: vec![1, 2],
            appearance: Some(Box::new(bad_pair)),
            class: None,
            stats: None,
        };
        assert_eq!(
            ClientMessage::decode(&hello.encode()),
            Err(DecodeError::OverLimit)
        );
    }
    let bad_utf8_hello = [0, PROTOCOL_VERSION as u8, 1, 0xAA, 1, 2, 0xFF, 0xFE];
    assert_eq!(
        ClientMessage::decode(&bad_utf8_hello),
        Err(DecodeError::Malformed)
    );
    let mut crowded = Snapshot::capture(&colosseum(3), 0, Vec::new(), &[]);
    crowded.fighters.push(crowded.fighters[0].clone());
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(crowded).encode()),
        Err(DecodeError::OverLimit)
    );
    let mut noisy = busy_snapshot();
    noisy.events.push(noisy.events[0]);
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(noisy).encode()),
        Err(DecodeError::OverLimit)
    );
    for invalid_round_ticks in [0, MAX_ROUND_TICKS + 1] {
        let bad_welcome = ServerMessage::Welcome(Welcome {
            protocol: PROTOCOL_VERSION,
            actor: 0,
            team_size: 1,
            tick: 0,
            tick_rate: 30,
            round_ticks: invalid_round_ticks,
            preparation_ticks: 0,
            rules: RULES_VERSION,
            data: data_version(),
            map: 1,
            spectator: false,
            hub: false,
        });
        assert_eq!(
            ServerMessage::decode(&bad_welcome.encode()),
            Err(DecodeError::OverLimit)
        );
    }

    // Corrupted combat/cast invariants in snapshots are rejected at decode time.
    let base_snap = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let bad_snapshots = vec![
        {
            let mut s = base_snap.clone();
            s.fighters[0].health =
                arena_sim::arena::max_health(arena_sim::classes::Class::DEFAULT) + 1;
            s
        },
        {
            let mut s = base_snap.clone();
            let max = arena_sim::spells::max_resource(
                arena_sim::classes::Class::DEFAULT,
                arena_sim::classes::Resource::Mana,
            );
            s.fighters[0].resources.0.as_mut_slice()[0] = max + 1;
            s
        },
        {
            // One value short of the class's resources.
            let mut s = base_snap.clone();
            let values = s.fighters[0].resources.0.as_slice().to_vec();
            s.fighters[0].resources.0 = Resources::from_slice(&values[..values.len() - 1]).unwrap();
            s
        },
        {
            // One value more than the class's resources.
            let mut s = base_snap.clone();
            let mut values = s.fighters[0].resources.0.as_slice().to_vec();
            values.push(0);
            s.fighters[0].resources.0 = Resources::from_slice(&values).unwrap();
            s
        },
        {
            let mut s = base_snap.clone();
            s.fighters[0].health = u32::MAX;
            s
        },
        {
            let mut s = base_snap.clone();
            s.fighters[0].active_cast = Some(WireCast {
                spell: WireSpell::named("pulse"),
                target: Some(1),
                point: None,
                remaining_ticks: 1,
                total_ticks: 1,
            });
            s
        },
        {
            let mut s = base_snap.clone();
            s.fighters[0].active_cast = Some(WireCast {
                spell: WireSpell::named("rift_bolt"),
                target: Some(1),
                point: None,
                remaining_ticks: 0,
                total_ticks: 45,
            });
            s
        },
        {
            let mut s = base_snap.clone();
            s.fighters[0].active_cast = Some(WireCast {
                spell: WireSpell::named("rift_bolt"),
                target: Some(1),
                point: None,
                remaining_ticks: 46,
                total_ticks: 45,
            });
            s
        },
        {
            let mut s = base_snap.clone();
            s.fighters[0].active_cast = Some(WireCast {
                spell: WireSpell::named("rift_bolt"),
                target: Some(2),
                point: None,
                remaining_ticks: 10,
                total_ticks: 45,
            });
            s
        },
        {
            let mut s = base_snap.clone();
            s.fighters[0].health = 0;
            s.fighters[0].active_cast = Some(WireCast {
                spell: WireSpell::named("rift_bolt"),
                target: Some(1),
                point: None,
                remaining_ticks: 10,
                total_ticks: 45,
            });
            s
        },
        {
            let mut s = base_snap.clone();
            s.events.push(TickEvent {
                tick: 1,
                event: WireEvent::CastStarted {
                    actor: 0,
                    spell: WireSpell::named("rift_bolt"),
                    target: Some(1),
                    duration_ticks: 0,
                },
            });
            s
        },
        {
            let mut s = base_snap.clone();
            s.events.push(TickEvent {
                tick: 1,
                event: WireEvent::CastStarted {
                    actor: 0,
                    spell: WireSpell::named("pulse"),
                    target: Some(1),
                    duration_ticks: 10,
                },
            });
            s
        },
    ];
    for bad in bad_snapshots {
        assert_eq!(
            ServerMessage::decode(&ServerMessage::Snapshot(bad).encode()),
            Err(DecodeError::OverLimit)
        );
    }
}

#[test]
fn arbitrary_bytes_never_panic_and_decoded_messages_respect_limits() {
    // Deterministic xorshift noise, plus mutations of valid frames.
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let seeds: Vec<Vec<u8>> = client_samples().iter().map(ClientMessage::encode).collect();
    for round in 0..20_000 {
        let frame: Vec<u8> = if round % 2 == 0 {
            let length = (next() % 48) as usize;
            (0..length).map(|_| next() as u8).collect()
        } else {
            let mut frame = seeds[round / 2 % seeds.len()].clone();
            let at = next() as usize % frame.len();
            frame[at] = next() as u8;
            frame
        };
        if let Ok(message) = ClientMessage::decode(&frame) {
            if let ClientMessage::Hello { ticket, .. } = &message {
                assert!(ticket.len() <= MAX_TICKET);
            }
            // Anything accepted re-decodes to itself.
            assert_eq!(ClientMessage::decode(&message.encode()), Ok(message));
        }
        let _ = ServerMessage::decode(&frame);
        let _ = peek_hello_protocol(&frame);
    }
}

#[test]
fn a_hello_reveals_its_version_even_from_a_future_client() {
    let current = ClientMessage::Hello {
        protocol: PROTOCOL_VERSION,
        ticket: vec![1, 2, 3],
        appearance: None,
        class: None,
        stats: None,
    };
    assert_eq!(
        peek_hello_protocol(&current.encode()),
        Some(PROTOCOL_VERSION)
    );
    // A future Hello with fields this build does not know.
    let future = [0, 0xE7, 0x07, 0x42, 0x42, 0x42];
    assert_eq!(peek_hello_protocol(&future), Some(999));
    assert_eq!(ClientMessage::decode(&future), Err(DecodeError::Malformed));
    assert_eq!(
        peek_hello_protocol(&ClientMessage::Ping { nonce: 0 }.encode()),
        None
    );
    assert_eq!(peek_hello_protocol(&[]), None);
    assert_eq!(peek_hello_protocol(&[0]), None);
}

#[test]
fn the_debug_dump_is_readable_json() {
    let json = ClientMessage::Input(input(5)).to_debug_json();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["Input"]["seq"], 5);
    // A spell shows as its data id (ADR 0093).
    assert_eq!(value["Input"]["action"]["Cast"]["spell"], "pulse");
    assert_eq!(value["Input"]["action"]["Cast"]["target"], 3);
    let json = ServerMessage::Error(ErrorCode::BadTicket).to_debug_json();
    assert_eq!(json, r#"{"Error":"BadTicket"}"#);
    let snapshot = ServerMessage::Snapshot(busy_snapshot()).to_debug_json();
    let value: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    assert_eq!(value["Snapshot"]["fighters"].as_array().unwrap().len(), 6);
    assert_eq!(value["Snapshot"]["scoreboard"].as_array().unwrap().len(), 6);
}

#[test]
fn encoded_snapshot_body_matches_full_server_message_bytes() {
    let mut snapshots = vec![
        Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, false]),
        busy_snapshot(),
    ];
    let mut with_queued = Snapshot::capture(
        &colosseum(3),
        123_456,
        vec![TickEvent {
            tick: 7,
            event: WireEvent::Jumped { actor: 2 },
        }],
        &[true; MAX_FIGHTERS],
    );
    with_queued.queued = 9;
    with_queued.result = Some(WireResult::Draw);
    with_queued.scoreboard = Some(
        (0..MAX_FIGHTERS as u32)
            .map(|i| FighterScore {
                damage_done: i * 25,
                damage_taken: (5 - i) * 20,
                healing_done: i * 10,
                healing_received: i * 5,
                killing_blows: u16::from(i == 0),
            })
            .collect(),
    );
    snapshots.push(with_queued);
    // Hub worlds: the roster sits between the scoreboard and the events.
    snapshots.push(Snapshot::capture(&Arena::hub(), 0, Vec::new(), &[]));
    snapshots.push(busy_world());

    for snapshot in snapshots {
        // The body holds every fighter in full; each recipient's frame is
        // its own view (ADR 0109): a seat's or a spectator's.
        let with_shared = EncodedSnapshotBody::new(
            snapshot.tick,
            snapshot.hash,
            snapshot.result,
            &snapshot.fighters,
            snapshot.scoreboard.as_deref(),
            snapshot.roster.as_ref(),
            Some(&snapshot.events),
        );
        let with_per_seat = EncodedSnapshotBody::new(
            snapshot.tick,
            snapshot.hash,
            snapshot.result,
            &snapshot.fighters,
            snapshot.scoreboard.as_deref(),
            snapshot.roster.as_ref(),
            None,
        );
        let viewers = std::iter::once(None).chain((0..snapshot.fighters.len()).map(Some));
        for viewer in viewers {
            let view = snapshot.clone().view(viewer);
            let expected = ServerMessage::Snapshot(view.clone()).encode();
            assert_eq!(
                with_shared.encode_for_seat(viewer, snapshot.ack, snapshot.queued, &[]),
                expected
            );
            assert_eq!(
                with_per_seat.encode_for_seat(
                    viewer,
                    snapshot.ack,
                    snapshot.queued,
                    &snapshot.events
                ),
                expected
            );
            assert_eq!(
                ServerMessage::decode(&expected),
                Ok(ServerMessage::Snapshot(view))
            );
        }
    }
}

#[test]
fn adversarial_postcard_wire_corpus_never_panics_or_ooms() {
    // Overlong varint continuation chains must fail fast as Malformed.
    let mut overlong_variant = vec![0x80; 16];
    overlong_variant.push(0x01);
    assert_eq!(
        ClientMessage::decode(&overlong_variant),
        Err(DecodeError::Malformed)
    );
    assert_eq!(
        ServerMessage::decode(&overlong_variant),
        Err(DecodeError::Malformed)
    );
    assert_eq!(peek_hello_protocol(&overlong_variant), None);

    // Huge Vec length prefixes claiming gigabytes in a tiny frame must not allocate or panic.
    let huge_len_varint: [u8; 10] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01];
    let mut huge_ticket = vec![0, PROTOCOL_VERSION as u8];
    huge_ticket.extend_from_slice(&huge_len_varint);
    assert_eq!(
        ClientMessage::decode(&huge_ticket),
        Err(DecodeError::Malformed)
    );
    // Snapshot variant 1, tick 0, ack 0, queued 0, hash 0, result None (0), fighters len = u64::MAX.
    let mut huge_fighters = vec![1, 0, 0, 0, 0, 0];
    huge_fighters.extend_from_slice(&huge_len_varint);
    assert_eq!(
        ServerMessage::decode(&huge_fighters),
        Err(DecodeError::Malformed)
    );
    // Snapshot with 2 valid fighters, then events len = u64::MAX.
    let mut huge_events = ServerMessage::Snapshot(Snapshot::capture(
        &colosseum(1),
        0,
        Vec::new(),
        &[true, true],
    ))
    .encode();
    // Replace trailing 0-length events varint with huge length prefix.
    assert_eq!(huge_events.pop(), Some(0));
    huge_events.extend_from_slice(&huge_len_varint);
    assert_eq!(
        ServerMessage::decode(&huge_events),
        Err(DecodeError::Malformed)
    );
    // Snapshot with scoreboard Option = Some (1) and Vec len = u64::MAX must fail without OOM.
    let mut huge_scoreboard = ServerMessage::Snapshot(Snapshot::capture(
        &colosseum(1),
        0,
        Vec::new(),
        &[true, true],
    ))
    .encode();
    // Pop trailing `[0 (scoreboard None), 0 (events len)]` and inject `Some` + huge Vec len.
    assert_eq!(huge_scoreboard.pop(), Some(0));
    assert_eq!(huge_scoreboard.pop(), Some(0));
    huge_scoreboard.push(1);
    huge_scoreboard.extend_from_slice(&huge_len_varint);
    assert_eq!(
        ServerMessage::decode(&huge_scoreboard),
        Err(DecodeError::Malformed)
    );
    // Invalid Option tag (2) for scoreboard.
    let mut bad_scoreboard_tag = ServerMessage::Snapshot(Snapshot::capture(
        &colosseum(1),
        0,
        Vec::new(),
        &[true, true],
    ))
    .encode();
    let tag_idx = bad_scoreboard_tag.len() - 2;
    bad_scoreboard_tag[tag_idx] = 2;
    assert_eq!(
        ServerMessage::decode(&bad_scoreboard_tag),
        Err(DecodeError::Malformed)
    );

    // Invalid ServerMessage and ErrorCode discriminants.
    assert_eq!(ServerMessage::decode(&[4]), Err(DecodeError::Malformed));
    // Index 9 is `ClassNotOffered` (protocol 44); 10 is past the last code.
    assert_eq!(ServerMessage::decode(&[3, 10]), Err(DecodeError::Malformed));
    assert_eq!(
        ServerMessage::decode(&[3, 0xFF, 0x01]),
        Err(DecodeError::Malformed)
    );

    // peek_hello_protocol boundaries: oversized frame, truncated protocol varint, overlong protocol.
    let mut oversized_hello = vec![0, PROTOCOL_VERSION as u8];
    oversized_hello.resize(MAX_CLIENT_FRAME + 1, 0);
    assert_eq!(peek_hello_protocol(&oversized_hello), None);
    assert_eq!(peek_hello_protocol(&[0, 0x80]), None);
    let mut overlong_proto = vec![0];
    overlong_proto.extend_from_slice(&[0x80; 12]);
    overlong_proto.push(0x01);
    assert_eq!(peek_hello_protocol(&overlong_proto), None);
}

#[test]
fn fuzz_client_and_server_frames_preserve_all_wire_invariants() {
    let mut state = 0xD1B5_4A32_D192_ED03_u64;
    let mut next = || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_F491_4F6C_DD1D)
    };
    let client_seeds: Vec<Vec<u8>> = client_samples().iter().map(ClientMessage::encode).collect();
    let server_seeds: Vec<Vec<u8>> = server_samples().iter().map(ServerMessage::encode).collect();

    let mutate =
        |seeds: &[Vec<u8>], max_len: usize, round: usize, next: &mut dyn FnMut() -> u64| {
            match round % 7 {
                // Pure random bytes (short and near-limit).
                0 => {
                    let len = if round.is_multiple_of(49) {
                        max_len.saturating_sub(16) + (next() as usize % 33)
                    } else {
                        next() as usize % 96
                    };
                    (0..len).map(|_| next() as u8).collect()
                }
                // Single bit flip in a valid seed.
                1 => {
                    let mut frame = seeds[(next() as usize) % seeds.len()].clone();
                    let at = (next() as usize) % frame.len();
                    frame[at] ^= 1 << (next() % 8);
                    frame
                }
                // Multi-byte overwrite in a valid seed.
                2 => {
                    let mut frame = seeds[(next() as usize) % seeds.len()].clone();
                    for _ in 0..=next() % 3 {
                        let at = (next() as usize) % frame.len();
                        frame[at] = next() as u8;
                    }
                    frame
                }
                // Truncation at a random offset.
                3 => {
                    let mut frame = seeds[(next() as usize) % seeds.len()].clone();
                    let cut = (next() as usize) % frame.len();
                    frame.truncate(cut);
                    frame
                }
                // Byte insertion or trailing append.
                4 => {
                    let mut frame = seeds[(next() as usize) % seeds.len()].clone();
                    let at = (next() as usize) % (frame.len() + 1);
                    frame.insert(at, next() as u8);
                    frame
                }
                // Byte deletion.
                5 => {
                    let mut frame = seeds[(next() as usize) % seeds.len()].clone();
                    let at = (next() as usize) % frame.len();
                    frame.remove(at);
                    frame
                }
                // Cross-frame splice between two valid seeds.
                _ => {
                    let a = &seeds[(next() as usize) % seeds.len()];
                    let b = &seeds[(next() as usize) % seeds.len()];
                    let cut_a = (next() as usize) % (a.len() + 1);
                    let cut_b = (next() as usize) % (b.len() + 1);
                    let mut frame = Vec::with_capacity(cut_a + (b.len() - cut_b));
                    frame.extend_from_slice(&a[..cut_a]);
                    frame.extend_from_slice(&b[cut_b..]);
                    frame
                }
            }
        };

    for round in 0..12_000 {
        let frame = mutate(&client_seeds, MAX_CLIENT_FRAME, round, &mut next);
        let peeked = peek_hello_protocol(&frame);
        if let Ok(message) = ClientMessage::decode(&frame) {
            assert!(frame.len() <= MAX_CLIENT_FRAME);
            match &message {
                ClientMessage::Hello {
                    protocol,
                    ticket,
                    appearance,
                    ..
                } => {
                    assert!(ticket.len() <= MAX_TICKET);
                    assert!(appearance.as_deref().is_none_or(WireAppearance::is_valid));
                    assert_eq!(peeked, Some(*protocol));
                }
                _ => assert_eq!(peeked, None),
            }
            let reencoded = message.encode();
            assert_eq!(ClientMessage::decode(&reencoded), Ok(message.clone()));
            assert!(serde_json::from_str::<serde_json::Value>(&message.to_debug_json()).is_ok());
        }
    }

    let mut hub_seen = 0u32;
    for round in 0..12_000 {
        let frame = mutate(&server_seeds, MAX_SERVER_FRAME, round, &mut next);
        if let Ok(message) = ServerMessage::decode(&frame) {
            assert!(frame.len() <= MAX_SERVER_FRAME);
            match &message {
                ServerMessage::Welcome(welcome) if welcome.hub => {
                    assert!(!welcome.spectator);
                    assert_eq!(welcome.team_size, 0);
                    assert!(usize::from(welcome.actor) < MAX_WORLD_FIGHTERS);
                    assert!(welcome.tick_rate > 0);
                    assert_eq!(welcome.round_ticks, MAX_ROUND_TICKS);
                }
                ServerMessage::Welcome(welcome) => {
                    assert!((1..=MAX_FIGHTERS / 2).contains(&usize::from(welcome.team_size)));
                    assert!(usize::from(welcome.actor) < usize::from(welcome.team_size) * 2);
                    assert!(welcome.tick_rate > 0);
                    assert!((1..=MAX_ROUND_TICKS).contains(&welcome.round_ticks));
                }
                ServerMessage::Snapshot(snapshot) => {
                    let count = snapshot.fighters.len();
                    if snapshot.roster.is_some() {
                        hub_seen += 1;
                        assert!((1..=MAX_WORLD_FIGHTERS).contains(&count));
                        assert!(snapshot.result.is_none() && snapshot.scoreboard.is_none());
                        assert!(snapshot.hub_arena().is_some(), "a decoded world restores");
                    } else {
                        assert!((2..=MAX_FIGHTERS).contains(&count) && count.is_multiple_of(2));
                    }
                    assert!(snapshot.events.len() <= MAX_EVENTS);
                    if let Some(WireResult::Won { team }) = snapshot.result {
                        assert!(team <= 1);
                    }
                    if let Some(scores) = &snapshot.scoreboard {
                        assert!(snapshot.result.is_some());
                        assert_eq!(scores.len(), count);
                    }
                    for fighter in &snapshot.fighters {
                        // 20: diminishing returns included (ADR 0098).
                        // 21: the swing timer within its class's swing time
                        // (a summon's, its unit's: a hub world's pets, ADR
                        // 0110 amended).
                        let combatant = fighter.combatant();
                        assert!(combatant.is_valid(count));
                        assert!(
                            fighter.swing_remaining
                                <= combatant.unit.map_or_else(
                                    || {
                                        arena_sim::spells::class_kit(fighter.class.0)
                                            .auto_attack
                                            .map_or(0, |attack| attack.swing_ticks)
                                    },
                                    |unit| unit.kind.unit().swing_ticks
                                )
                        );
                        // 17: 32-bit health within the pool, and one value per
                        // resource of the class, each within its maximum.
                        // 18: a class that can be seated.
                        // A summon (a hub world's pet) has its unit's pool
                        // and no resources (ADR 0110).
                        let class = fighter.class.0;
                        let kit = arena_sim::spells::class_kit(class);
                        assert!(kit.playable);
                        let values = fighter.resources.0.as_slice();
                        if let Some(unit) = combatant.unit {
                            assert!(fighter.health <= unit.kind.unit().max_health);
                            assert!(values.is_empty());
                        } else {
                            assert!(fighter.health <= arena_sim::arena::max_health(class));
                            let kits = &kit.resources;
                            assert!(values.len() == kits.len() && values.len() <= MAX_RESOURCES);
                            assert!(values.iter().zip(kits).all(|(&v, kit)| v <= kit.max));
                        }
                    }
                    for item in &snapshot.events {
                        match item.event {
                            WireEvent::Jumped { actor } => assert!(usize::from(actor) < count),
                            WireEvent::CastStarted {
                                actor,
                                spell,
                                target,
                                duration_ticks,
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(target.is_none_or(|t| usize::from(t) < count));
                                assert!(SpellId::from(spell).definition().cast_ticks > 0);
                                assert!(duration_ticks > 0);
                            }
                            WireEvent::CastCompleted { actor, target, .. } => {
                                assert!(usize::from(actor) < count);
                                assert!(target.is_none_or(|t| usize::from(t) < count));
                            }
                            WireEvent::CastInterrupted {
                                actor, spell, by, ..
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(by.is_none_or(|b| usize::from(b.actor) < count));
                                assert!(SpellId::from(spell).definition().cast_ticks > 0);
                            }
                            WireEvent::Hit {
                                actor,
                                target,
                                source,
                                ..
                            }
                            | WireEvent::Healed {
                                actor,
                                target,
                                source,
                                ..
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(target) < count);
                                // 21: swings only from a class with a weapon,
                                // and never as heals (ADR 0099).
                                if source == WireSource::AutoAttack {
                                    let class = snapshot.fighters[usize::from(actor)].class.0;
                                    assert!(
                                        arena_sim::spells::class_kit(class).auto_attack.is_some()
                                    );
                                    assert!(matches!(item.event, WireEvent::Hit { .. }));
                                }
                                if let WireSource::Periodic(spell) = source {
                                    assert!(SpellId::from(spell).spell().effects.iter().any(
                                        |effect| matches!(
                                            effect,
                                            SpellEffect::DamageOverTime { .. }
                                                | SpellEffect::HealOverTime { .. }
                                        )
                                    ));
                                }
                            }
                            WireEvent::AuraApplied {
                                actor,
                                target,
                                spell,
                                effect,
                                duration_ticks,
                            }
                            | WireEvent::AuraRefreshed {
                                actor,
                                target,
                                spell,
                                effect,
                                duration_ticks,
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(target) < count);
                                assert!(aura_spec(spell.into(), effect).is_some());
                                assert!(duration_ticks > 0);
                            }
                            WireEvent::AuraRemoved {
                                actor,
                                target,
                                spell,
                                effect,
                                ..
                            }
                            | WireEvent::AuraCleared {
                                actor,
                                target,
                                spell,
                                effect,
                                ..
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(target) < count);
                                assert!(aura_spec(spell.into(), effect).is_some());
                            }
                            WireEvent::ControlApplied {
                                actor,
                                target,
                                duration_ticks,
                                ..
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(target) < count);
                                assert!(duration_ticks > 0);
                            }
                            WireEvent::ControlBroken {
                                actor, target, by, ..
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(target) < count);
                                assert!(by.is_none_or(|b| usize::from(b) < count));
                            }
                            // 20: resisted crowd control its spell applies.
                            WireEvent::ControlResisted {
                                actor,
                                target,
                                spell,
                                control,
                                ..
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(target) < count);
                                assert!(
                                    SpellId::from(spell).spell().applies_control(control.into())
                                );
                            }
                            WireEvent::Absorbed {
                                actor,
                                target,
                                shield_caster,
                                ..
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(target) < count);
                                assert!(usize::from(shield_caster) < count);
                            }
                            WireEvent::Dispelled {
                                actor,
                                target,
                                aura_caster,
                                ..
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(target) < count);
                                assert!(usize::from(aura_caster) < count);
                            }
                            WireEvent::Displaced { actor, target, .. }
                            | WireEvent::DisplacementResisted { actor, target, .. }
                            | WireEvent::Immune { actor, target, .. }
                            | WireEvent::Parried { actor, target, .. } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(target) < count);
                            }
                            WireEvent::Summoned { actor, unit, .. } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(unit) < count);
                            }
                            WireEvent::Despawned { actor, .. } => {
                                assert!(usize::from(actor) < count);
                            }
                            WireEvent::Regrown { actor, unit } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(unit) < count);
                            }
                            // 36: a link moved part of a blow or heal.
                            WireEvent::Transferred {
                                actor,
                                from,
                                to,
                                amount,
                                ..
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(from) < count);
                                assert!(usize::from(to) < count);
                                assert!(from != to && amount > 0);
                            }
                            // 37: a strain jumped (ADR 0116).
                            WireEvent::Spread {
                                actor, from, to, ..
                            } => {
                                assert!(usize::from(actor) < count);
                                assert!(usize::from(from) < count);
                                assert!(usize::from(to) < count);
                                assert!(from != to);
                            }
                            // 38: a ground anchor opened or closed (ADR 0117).
                            WireEvent::Anchor { actor, kind, .. } => {
                                assert!(usize::from(actor) < count);
                                assert!(arena_sim::anchors::AnchorKind::from_index(kind).is_some());
                            }
                            // A wall rose, was struck or went (ADR 0232).
                            WireEvent::Wall { actor, spell, .. } => {
                                assert!(usize::from(actor) < count);
                                assert!(arena_sim::walls::rule_of(spell.into()).is_some());
                            }
                            // 24: a telegraphed spell's area acted.
                            WireEvent::AreaResolved { actor, spell } => {
                                assert!(usize::from(actor) < count);
                                assert!(
                                    SpellId::from(spell)
                                        .spell()
                                        .area
                                        .as_ref()
                                        .is_some_and(|area| area.delay_ticks > 0)
                                );
                            }
                            WireEvent::Died {
                                actor,
                                killer,
                                source,
                            } => {
                                assert!(usize::from(actor) < count);
                                assert_eq!(killer.is_some(), source.is_some());
                                assert!(killer.is_none_or(|k| usize::from(k) < count));
                            }
                            WireEvent::Finished(WireResult::Won { team }) => assert!(team <= 1),
                            WireEvent::Finished(_) | WireEvent::Rejected(_) => {}
                        }
                    }
                    let body = EncodedSnapshotBody::new(
                        snapshot.tick,
                        snapshot.hash,
                        snapshot.result,
                        &snapshot.fighters,
                        snapshot.scoreboard.as_deref(),
                        snapshot.roster.as_ref(),
                        Some(&snapshot.events),
                    );
                    // At most one fighter is in full (ADR 0109): the
                    // recipient's own.
                    let viewer = snapshot
                        .fighters
                        .iter()
                        .position(|fighter| !fighter.is_concealed());
                    assert_eq!(
                        body.encode_for_seat(viewer, snapshot.ack, snapshot.queued, &[]),
                        message.encode()
                    );
                }
                ServerMessage::Pong { .. } | ServerMessage::Error(_) => {}
                ServerMessage::Appearances(looks) => {
                    let count = looks.len();
                    assert!((2..=MAX_FIGHTERS).contains(&count) && count.is_multiple_of(2));
                    for look in looks.iter().flatten() {
                        assert!(look.is_valid());
                    }
                }
                ServerMessage::Tags(tags) => {
                    let count = tags.len();
                    assert!((2..=MAX_FIGHTERS).contains(&count) && count.is_multiple_of(2));
                }
                ServerMessage::Member(member) => assert!(member.is_valid()),
                ServerMessage::Cosmetics(cosmetics) => {
                    assert!((2..=MAX_FIGHTERS).contains(&cosmetics.len()));
                    assert!(cosmetics.iter().all(Cosmetics::is_valid));
                }
                ServerMessage::MemberLeft { id } => assert_ne!(*id, 0),
                ServerMessage::WorldDelta(delta) => assert!(!delta.body.is_empty()),
                ServerMessage::Countdown { ticks } => {
                    assert!((1..=MAX_COUNTDOWN_TICKS).contains(ticks));
                }
                ServerMessage::Loading { loaded, ticks } => {
                    let count = loaded.len();
                    assert!((2..=MAX_FIGHTERS).contains(&count) && count.is_multiple_of(2));
                    assert!(*ticks <= MAX_COUNTDOWN_TICKS);
                }
                ServerMessage::FreeCastsSpent(spent) => {
                    assert!((1..=arena_sim::procs::MAX_ENTRIES).contains(&spent.len()));
                    for spent in spent {
                        assert!(usize::from(spent.target) < MAX_WORLD_FIGHTERS);
                        assert!(spent.ticks > 0);
                    }
                }
                ServerMessage::Handles(handles) => {
                    let count = handles.len();
                    assert!((2..=MAX_FIGHTERS).contains(&count) && count.is_multiple_of(2));
                    for handle in handles.iter().flatten() {
                        assert!(handle.is_valid(), "{:?}", handle.name());
                    }
                }
            }
            let reencoded = message.encode();
            assert_eq!(ServerMessage::decode(&reencoded), Ok(message.clone()));
            assert!(serde_json::from_str::<serde_json::Value>(&message.to_debug_json()).is_ok());
        }
    }
    assert!(hub_seen > 0, "hub world snapshots were exercised");
}
