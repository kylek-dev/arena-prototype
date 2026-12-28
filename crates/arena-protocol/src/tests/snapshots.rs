//! Snapshots: the state they carry and the impossible ones refused.

use super::*;

#[test]
fn snapshots_carry_the_authoritative_state_and_its_hash() {
    let mut arena = colosseum(2);
    arena.step(&[
        ArenaCommand::Face {
            actor: 2,
            facing: 77,
        },
        ArenaCommand::Jump { actor: 3 },
        ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("mend"),
            target: Some(0),
        },
    ]);
    let snapshot = Snapshot::capture(&arena, 41, Vec::new(), &[true, false, true]);
    assert_eq!(snapshot.tick, 1);
    assert_eq!(snapshot.ack, 41);
    assert_eq!(snapshot.hash, shared_state_hash(&arena));
    assert_eq!(snapshot.result, None);
    assert_eq!(snapshot.fighters.len(), 4);
    for (index, (wire, fighter)) in snapshot.fighters.iter().zip(arena.fighters()).enumerate() {
        // Actor 3 has no entry: missing means disconnected.
        let connected = index != 1 && index != 3;
        assert_eq!(*wire, FighterState::new(fighter, connected));
        assert_eq!(wire.connected, connected);
        assert_eq!(wire.health, fighter.health);
        assert_eq!(wire.resources.0, fighter.resources);
        assert_eq!(wire.gcd_remaining, fighter.gcd_remaining);
        assert_eq!((wire.x, wire.z), (fighter.position.x, fighter.position.z));
    }
    assert_eq!(snapshot.fighters[2].facing, 77);
    assert!(snapshot.fighters[0].active_cast.is_some());
    // Wire state converts back to the exact rule state.
    let fighters: Vec<_> = snapshot
        .fighters
        .iter()
        .map(FighterState::combatant)
        .collect();
    assert_eq!(fighters, arena.fighters());
    for result in [
        RoundResult::Draw,
        RoundResult::TimeLimitDraw,
        RoundResult::Won { team: 1 },
    ] {
        assert_eq!(RoundResult::from(WireResult::from(result)), result);
    }
    for reason in [
        Rejection::Cooldown,
        Rejection::GlobalCooldown,
        Rejection::AlreadyCasting,
        Rejection::NotEnoughResource,
        Rejection::Moving,
        Rejection::Silenced,
        Rejection::NotCasting,
        Rejection::LineOfSight,
        Rejection::Duplicate,
    ] {
        assert_eq!(Rejection::from(WireRejection::from(reason)), reason);
    }
    for interrupt in [
        InterruptReason::Cancelled,
        InterruptReason::Moved,
        InterruptReason::Interrupted,
        InterruptReason::Silenced,
        InterruptReason::OutOfRange,
        InterruptReason::LineOfSight,
        InterruptReason::TargetDead,
        InterruptReason::CasterDead,
    ] {
        assert_eq!(
            InterruptReason::from(WireInterruptReason::from(interrupt)),
            interrupt
        );
    }
    assert!(snapshot.fighters[3].height > 0);
}

#[test]
fn welcome_and_snapshot_bounds_reject_invalid_teams_actors_and_results() {
    let base_welcome = Welcome {
        protocol: PROTOCOL_VERSION,
        actor: 0,
        team_size: 1,
        tick: 0,
        tick_rate: 30,
        round_ticks: MAX_ROUND_TICKS,
        preparation_ticks: 0,
        rules: RULES_VERSION,
        data: data_version(),
        map: 1,
        spectator: false,
        hub: false,
    };
    let bad_welcomes = [
        Welcome {
            team_size: 0,
            ..base_welcome
        },
        Welcome {
            team_size: (MAX_FIGHTERS / 2) as u8 + 1,
            ..base_welcome
        },
        Welcome {
            actor: 2,
            team_size: 1,
            ..base_welcome
        },
        Welcome {
            actor: 6,
            team_size: 3,
            ..base_welcome
        },
        Welcome {
            actor: 1,
            spectator: true,
            ..base_welcome
        },
        Welcome {
            tick_rate: 0,
            ..base_welcome
        },
        Welcome {
            round_ticks: 0,
            preparation_ticks: 0,
            ..base_welcome
        },
        Welcome {
            round_ticks: MAX_ROUND_TICKS + 1,
            preparation_ticks: 0,
            ..base_welcome
        },
        // A preparation phase past a minute (ADR 0119).
        Welcome {
            preparation_ticks: arena_sim::arena::MAX_PREPARATION_TICKS + 1,
            ..base_welcome
        },
    ];
    // A hub world has no rounds, so no phase.
    assert_eq!(
        ServerMessage::decode(
            &ServerMessage::Welcome(Welcome {
                preparation_ticks: 1,
                ..hub_welcome()
            })
            .encode()
        ),
        Err(DecodeError::OverLimit)
    );
    // The longest phase is accepted.
    let longest = Welcome {
        preparation_ticks: arena_sim::arena::MAX_PREPARATION_TICKS,
        ..base_welcome
    };
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Welcome(longest).encode()),
        Ok(ServerMessage::Welcome(longest))
    );
    for welcome in bad_welcomes {
        assert_eq!(
            ServerMessage::decode(&ServerMessage::Welcome(welcome).encode()),
            Err(DecodeError::OverLimit),
            "{welcome:?}"
        );
    }
    // Spectators never receive private Rejected events.
    assert_eq!(
        WireEvent::for_spectator(&ArenaEvent::Rejected {
            actor: 0,
            reason: Rejection::OutOfRange,
        }),
        None
    );
    assert!(
        WireEvent::for_spectator(&ArenaEvent::Hit {
            actor: 0,
            target: 1,
            damage: 25,
            source: Source::Spell(SpellId::named("pulse")),
            critical: false,
        })
        .is_some()
    );

    let base_snap = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let bad_snapshots = vec![
        // Empty or odd fighter rosters cannot represent a valid team match.
        Snapshot {
            fighters: Vec::new(),
            ..base_snap.clone()
        },
        Snapshot {
            fighters: vec![base_snap.fighters[0].clone()],
            ..base_snap.clone()
        },
        Snapshot {
            fighters: vec![base_snap.fighters[0].clone(); 3],
            ..base_snap.clone()
        },
        // Invalid team index in snapshot result or Finished event.
        Snapshot {
            result: Some(WireResult::Won { team: 2 }),
            ..base_snap.clone()
        },
        Snapshot {
            events: vec![TickEvent {
                tick: 1,
                event: WireEvent::Finished(WireResult::Won { team: 2 }),
            }],
            ..base_snap.clone()
        },
        // Out-of-roster actor indices for a 1v1 (2-fighter) snapshot.
        Snapshot {
            events: vec![TickEvent {
                tick: 1,
                event: WireEvent::Jumped { actor: 2 },
            }],
            ..base_snap.clone()
        },
        Snapshot {
            events: vec![TickEvent {
                tick: 1,
                event: WireEvent::Hit {
                    actor: 0,
                    target: 3,
                    damage: 10,
                    source: WireSource::Spell(WireSpell::named("pulse")),
                    critical: false,
                },
            }],
            ..base_snap.clone()
        },
        Snapshot {
            events: vec![TickEvent {
                tick: 1,
                event: WireEvent::Healed {
                    actor: 2,
                    target: 0,
                    amount: 10,
                    source: WireSource::Spell(WireSpell::named("mend")),
                    critical: false,
                },
            }],
            ..base_snap.clone()
        },
        Snapshot {
            events: vec![TickEvent {
                tick: 1,
                event: WireEvent::CastCompleted {
                    actor: 0,
                    spell: WireSpell::named("rift_bolt"),
                    target: Some(2),
                },
            }],
            ..base_snap.clone()
        },
        Snapshot {
            events: vec![TickEvent {
                tick: 1,
                event: WireEvent::CastInterrupted {
                    actor: 0,
                    spell: WireSpell::named("rift_bolt"),
                    reason: WireInterruptReason::Interrupted,
                    by: Some(WireInterrupter {
                        actor: 2,
                        spell: WireSpell::named("quell"),
                        lockout_ticks: 60,
                    }),
                },
            }],
            ..base_snap.clone()
        },
        // Scoreboard cannot appear on an unfinished snapshot.
        Snapshot {
            result: None,
            scoreboard: Some(vec![FighterScore::default(); 2]),
            ..base_snap.clone()
        },
        // Scoreboard length must match the roster count.
        Snapshot {
            result: Some(WireResult::Draw),
            scoreboard: Some(Vec::new()),
            ..base_snap.clone()
        },
        Snapshot {
            result: Some(WireResult::Draw),
            scoreboard: Some(vec![FighterScore::default(); 1]),
            ..base_snap.clone()
        },
        Snapshot {
            result: Some(WireResult::Draw),
            scoreboard: Some(vec![FighterScore::default(); 3]),
            ..base_snap.clone()
        },
        Snapshot {
            result: Some(WireResult::TimeLimitDraw),
            scoreboard: Some(vec![FighterScore::default(); MAX_FIGHTERS + 1]),
            ..base_snap.clone()
        },
        // Instant spells cannot produce CastInterrupted.
        Snapshot {
            events: vec![TickEvent {
                tick: 1,
                event: WireEvent::CastInterrupted {
                    actor: 0,
                    spell: WireSpell::named("pulse"),
                    reason: WireInterruptReason::Interrupted,
                    by: Some(WireInterrupter {
                        actor: 1,
                        spell: WireSpell::named("quell"),
                        lockout_ticks: 60,
                    }),
                },
            }],
            ..base_snap.clone()
        },
        Snapshot {
            events: vec![TickEvent {
                tick: 1,
                event: WireEvent::CastInterrupted {
                    actor: 0,
                    spell: WireSpell::named("quell"),
                    reason: WireInterruptReason::Cancelled,
                    by: None,
                },
            }],
            ..base_snap.clone()
        },
    ];
    for snap in bad_snapshots {
        assert_eq!(
            ServerMessage::decode(&ServerMessage::Snapshot(snap.clone()).encode()),
            Err(DecodeError::OverLimit),
            "{snap:?}"
        );
    }

    assert_eq!(ServerMessage::decode(&[]), Err(DecodeError::Empty));
    assert_eq!(
        ServerMessage::decode(&vec![0; MAX_SERVER_FRAME + 1]),
        Err(DecodeError::Oversized)
    );
}

#[test]
fn snapshots_refuse_auras_the_rules_could_not_hold() {
    use arena_sim::auras::{Aura, Auras};
    let aura = |caster, remaining_ticks| Aura {
        spell: SpellId::named("clout"),
        effect: 0,
        caster,
        remaining_ticks,
        amount: 0,
    };
    let with = |auras: &[Aura]| {
        let mut snapshot = Snapshot::capture(&colosseum(1), 3, Vec::new(), &[true, true]);
        snapshot.fighters[1].auras = WireAuras(Auras::from_list(auras).unwrap());
        ServerMessage::decode(&ServerMessage::Snapshot(snapshot).encode())
    };
    assert!(with(&[aura(0, 60)]).is_ok());
    // A caster off the roster, a timer longer than the effect lasts, the
    // same caster's effect twice, an effect without an aura.
    assert!(with(&[aura(2, 60)]).is_err());
    assert!(with(&[aura(0, 61)]).is_err());
    assert!(with(&[aura(0, 30), aura(0, 20)]).is_err());
    assert!(
        with(&[Aura {
            spell: SpellId::named("pulse"),
            ..aura(0, 1)
        }])
        .is_err()
    );
    // Shields (ADR 0103): one holds something, no other aura holds an
    // amount, and together they hold at most the data's share of health.
    let ward = |caster, amount| Aura {
        spell: SpellId::named("test_ward"),
        amount,
        ..aura(caster, 60)
    };
    let cap = arena_sim::arena::shield_cap(arena_sim::arena::max_health(Class::DEFAULT));
    assert!(with(&[ward(0, 1)]).is_ok());
    assert!(with(&[ward(0, cap / 2), ward(1, cap - cap / 2)]).is_ok());
    assert!(with(&[ward(0, cap / 2), ward(1, cap - cap / 2 + 1)]).is_err());
    assert!(with(&[ward(0, 0)]).is_err());
    assert!(
        with(&[Aura {
            amount: 1,
            ..aura(0, 60)
        }])
        .is_err()
    );
}

/// Telegraphs and zones travel in the snapshot (ADR 0102): a valid list
/// round trips, in full and in deltas, where a plain countdown costs no
/// bytes; areas the rules could not hold are refused.
#[test]
fn snapshots_carry_areas_and_refuse_impossible_ones() {
    use arena_sim::zones::{GroundArea, Stage};
    use delta::SnapshotDelta;
    let layout = arena_map::colosseum().layout;
    let arena = Arena::seated(layout, &[Class::TestMelee, Class::TestMelee]).unwrap();
    let flare = SpellId::named("test_ground_flare");
    let eddy = SpellId::named("test_ground_eddy");
    let telegraph = GroundArea {
        spell: flare,
        centre: Position {
            x: 1_000,
            z: -2_000,
        },
        aim: 0,
        stage: Stage::Telegraph,
        remaining_ticks: 20,
        holders: 0,
        entered: 0,
        anchor: None,
    };
    let zone = GroundArea {
        spell: eddy,
        stage: Stage::Zone,
        remaining_ticks: 90,
        holders: 0b10,
        entered: 0b10,
        ..telegraph
    };
    let with = |areas: Vec<GroundArea>| {
        let mut snapshot = Snapshot::capture(&arena, 3, Vec::new(), &[true, true]);
        snapshot.fighters[0].areas = WireAreas(areas);
        snapshot.hash = Arena::hash_state(
            snapshot.tick,
            &snapshot
                .fighters
                .iter()
                .map(FighterState::combatant)
                .collect::<Vec<_>>(),
            None,
        );
        snapshot
    };
    let good = with(vec![telegraph, zone]);
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(good.clone()).encode()),
        Ok(ServerMessage::Snapshot(good.clone()))
    );
    // A delta: counting down is free; a change is sent and applied.
    let mut later = with(vec![
        GroundArea {
            remaining_ticks: 10,
            ..telegraph
        },
        GroundArea {
            remaining_ticks: 80,
            ..zone
        },
    ]);
    later.tick = good.tick + 10;
    let (delta, _) = SnapshotDelta::from_pair(&good, &later).unwrap();
    assert_eq!(delta.fighters[0].mask & delta::MASK_AREAS, 0);
    assert_eq!(
        SnapshotDelta::apply(&good, &delta.encode()),
        Ok(later.clone())
    );
    let mut changed = later.clone();
    changed.fighters[0].areas.0[1].holders = 0b11;
    let (delta, _) = SnapshotDelta::from_pair(&good, &changed).unwrap();
    assert_eq!(
        delta.fighters[0].mask & delta::MASK_AREAS,
        delta::MASK_AREAS
    );
    assert_eq!(SnapshotDelta::apply(&good, &delta.encode()), Ok(changed));
    // An area that runs out is gone without a word.
    let mut ended = later.clone();
    ended.tick = good.tick + 20;
    ended.fighters[0].areas.0.remove(0);
    ended.fighters[0].areas.0[0].remaining_ticks = 70;
    let (delta, _) = SnapshotDelta::from_pair(&good, &ended).unwrap();
    assert_eq!(delta.fighters[0].mask & delta::MASK_AREAS, 0);
    assert_eq!(SnapshotDelta::apply(&good, &delta.encode()), Ok(ended));
    // Refused: a spell the class does not know, the same spell twice, a
    // telegraph past its delay or holding units, a zone past its duration,
    // over its cap or naming a seat off the roster, an aim on a circle, a
    // centre off the floor.
    let decodes =
        |areas| ServerMessage::decode(&ServerMessage::Snapshot(with(areas)).encode()).is_ok();
    let bad = [
        vec![GroundArea {
            spell: SpellId::named("pulse"),
            ..telegraph
        }],
        vec![telegraph, telegraph],
        vec![GroundArea {
            remaining_ticks: 31,
            ..telegraph
        }],
        vec![GroundArea {
            holders: 1,
            ..telegraph
        }],
        vec![GroundArea {
            remaining_ticks: 91,
            ..zone
        }],
        // Eddy holds two (the roster here is two, so three is off it too).
        vec![GroundArea {
            holders: 0b111,
            ..zone
        }],
        vec![GroundArea {
            entered: 0b100,
            ..zone
        }],
        vec![GroundArea { aim: 1, ..zone }],
        vec![GroundArea {
            centre: Position {
                x: arena_sim::arena::MAX_GROUND_COORD + 1,
                z: 0,
            },
            ..zone
        }],
        vec![GroundArea {
            remaining_ticks: 0,
            ..zone
        }],
    ];
    for areas in bad {
        assert!(!decodes(areas.clone()), "{areas:?}");
    }
}

/// Each fighter's class travels in the snapshot (ADR 0095): a mixed match
/// round trips; a class past the last one, or one the data cannot seat, is
/// refused; and the resources must be the class's.
#[test]
fn seat_classes_decode_within_bounds() {
    let layout = arena_map::colosseum().layout;
    let arena = Arena::seated(layout, &[Class::PlagueDoctor, Class::Test]).unwrap();
    let snapshot = Snapshot::capture(&arena, 0, Vec::new(), &[true, true]);
    assert_eq!(snapshot.fighters[0].class, WireClass(Class::PlagueDoctor));
    assert_eq!(snapshot.fighters[1].class, WireClass(Class::Test));
    let frame = ServerMessage::Snapshot(snapshot.clone()).encode();
    assert_eq!(
        ServerMessage::decode(&frame),
        Ok(ServerMessage::Snapshot(snapshot.clone()))
    );
    // The class byte of fighter 0 sits right after the fighter count.
    let fighters = postcard::to_allocvec(&snapshot.fighters).unwrap();
    let at = frame
        .windows(fighters.len())
        .position(|window| window == fighters)
        .expect("the fighters are in the frame")
        + 1;
    assert_eq!(frame[at], Class::PlagueDoctor.index());
    for bad in [u8::try_from(Class::ALL.len()).unwrap(), u8::MAX] {
        let mut frame = frame.clone();
        frame[at] = bad;
        assert!(ServerMessage::decode(&frame).is_err(), "class {bad}");
    }
    // A class without a kit would not be seated (`playable`); every
    // roster class has one since the Wildkeeper, the Bloodbinder and the
    // Tidesinger.
    for class in Class::ALL {
        assert!(arena_sim::spells::class_kit(class).playable, "{class:?}");
    }
    // A cast outside the fighter's kit is not a state the rules make.
    let mut outside = snapshot;
    outside.fighters[0].active_cast = Some(WireCast {
        spell: SpellId::named("slumber").into(),
        target: Some(1),
        point: None,
        remaining_ticks: 10,
        total_ticks: 45,
    });
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(outside).encode()),
        Err(DecodeError::OverLimit)
    );
}

/// 20: a snapshot fighter's diminishing returns must be a state the rules
/// could hold (ADR 0098); the fallen carry none.
#[test]
fn snapshots_refuse_impossible_diminishing_returns() {
    use arena_sim::diminishing::{DrEntry, DrKind};
    let base = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let window = arena_sim::data::ticks(
        arena_sim::data::CombatData::embedded()
            .rules()
            .diminishing_returns
            .reset_window_ms,
    );
    let with = |entry: DrEntry, health: Option<u32>| {
        let mut snapshot = base.clone();
        snapshot.fighters[1]
            .diminishing
            .0
            .set(DrKind::Silence, entry);
        if let Some(health) = health {
            snapshot.fighters[1].health = health;
        }
        ServerMessage::decode(&ServerMessage::Snapshot(snapshot).encode())
    };
    let good = DrEntry {
        applications: 2,
        ticks_left: window,
    };
    assert!(with(good, None).is_ok());
    for bad in [
        DrEntry {
            applications: 3,
            ticks_left: 1,
        },
        DrEntry {
            applications: 1,
            ticks_left: window + 1,
        },
    ] {
        assert_eq!(with(bad, None), Err(DecodeError::OverLimit), "{bad:?}");
    }
    assert_eq!(with(good, Some(0)), Err(DecodeError::OverLimit));
}

/// 29: a snapshot fighter's lockouts must be a state the rules could hold
/// (ADR 0107): each on the school of a timed spell of its kit, no longer
/// than the data's longest time.
#[test]
fn snapshots_refuse_impossible_lockouts() {
    let base = Snapshot::capture(&colosseum(1), 0, Vec::new(), &[true, true]);
    let longest = arena_sim::data::ticks(arena_sim::data::MAX_TIME_MS);
    let with = |school: arena_sim::schools::School, ticks: u32| {
        let mut snapshot = base.clone();
        snapshot.fighters[1].lockouts.0.set(school, ticks);
        ServerMessage::decode(&ServerMessage::Snapshot(snapshot).encode())
    };
    let bolt = SpellId::named("rift_bolt").spell().school.unwrap();
    assert!(with(bolt, longest).is_ok());
    assert_eq!(with(bolt, longest + 1), Err(DecodeError::OverLimit));
    // A school no timed spell of the default class's kit is of.
    let kit = &arena_sim::spells::class_kit(arena_sim::classes::Class::DEFAULT).spells;
    let foreign = arena_sim::schools::School::all()
        .find(|&school| !arena_sim::arena::lockable(kit, school))
        .unwrap();
    assert_eq!(with(foreign, 1), Err(DecodeError::OverLimit));
}

/// Channels on the wire (ADR 0115): a channel rides the existing cast
/// fields, one whose pulses stay where it began carrying that place as its
/// point. Its snapshot round-trips; without the point, or with a point on
/// a channel that follows its caster, it is refused.
#[test]
fn channels_decode_with_their_fixed_point_only() {
    let mut arena = Arena::seated(
        arena_map::colosseum().layout,
        &[
            arena_sim::classes::Class::TestMelee,
            arena_sim::classes::Class::Test,
        ],
    )
    .unwrap();
    let at = arena.fighters()[0].position;
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("test_wake"),
        target: Some(0),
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
        Some(at.into())
    );
    let message = ServerMessage::Snapshot(snapshot.clone());
    assert_eq!(ServerMessage::decode(&message.encode()), Ok(message));
    let mut lost = snapshot.clone();
    lost.fighters[0].active_cast.as_mut().unwrap().point = None;
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(lost).encode()),
        Err(DecodeError::OverLimit)
    );
    let mut following = snapshot;
    let cast = following.fighters[0].active_cast.as_mut().unwrap();
    cast.spell = WireSpell::named("test_floodtide");
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(following).encode()),
        Err(DecodeError::OverLimit)
    );
}

/// 30: a fighter's resource timing (ADR 0108) is its holds with trailing
/// zeros dropped, then its beat (`None` 0, or `Some` 1, school, ticks);
/// decoding refuses too many holds, an unknown school and an empty beat,
/// and a snapshot refuses a tempo its class could not hold.
#[test]
fn tempo_is_pinned_and_checked() {
    use arena_sim::resources::{Beat, Tempo};
    let song = arena_sim::schools::School::all()
        .find(|school| {
            arena_sim::data::CombatData::embedded().rules().schools[school.index()].id == "Song"
        })
        .unwrap();
    let tempo = Tempo {
        holds: [0, 180, 0, 0],
        beat: Some(Beat {
            school: song,
            ticks_left: 90,
        }),
        combat: 150,
    };
    // Its ticks left in combat last (ADR 0112, protocol 35).
    let bytes = [2, 0, 0xB4, 0x01, 1, song.index() as u8, 90, 0x96, 0x01];
    assert_eq!(postcard::to_allocvec(&WireTempo(tempo)).unwrap(), bytes);
    assert_eq!(
        postcard::from_bytes::<WireTempo>(&bytes),
        Ok(WireTempo(tempo))
    );
    assert_eq!(
        postcard::to_allocvec(&WireTempo::default()).unwrap(),
        [0, 0, 0]
    );
    let schools = arena_sim::schools::School::count() as u8;
    for bad in [
        &[5, 1, 1, 1, 1, 1, 0][..],
        &[0, 1, schools, 5],
        &[0, 1, 0, 0],
    ] {
        assert!(postcard::from_bytes::<WireTempo>(bad).is_err(), "{bad:?}");
    }
    // A snapshot of a hold on a resource that never waits is refused.
    let mut snapshot = Snapshot::capture(&colosseum(1), 1, Vec::new(), &[true; MAX_FIGHTERS]);
    let frame = ServerMessage::Snapshot(snapshot.clone()).encode();
    assert!(ServerMessage::decode(&frame).is_ok());
    let mut held = snapshot.clone();
    held.fighters[0].tempo = WireTempo(Tempo {
        holds: [5, 0, 0, 0],
        beat: None,
        combat: 0,
    });
    let frame = ServerMessage::Snapshot(held).encode();
    assert!(ServerMessage::decode(&frame).is_err());
    // So is one in combat longer than combat lasts (ADR 0112).
    snapshot.fighters[0].tempo = WireTempo(Tempo {
        combat: arena_sim::resources::combat_ticks() + 1,
        ..Tempo::IDLE
    });
    let frame = ServerMessage::Snapshot(snapshot).encode();
    assert!(ServerMessage::decode(&frame).is_err());
}

/// 38: ground anchors (ADR 0117) travel whole in snapshots and deltas, to
/// everyone, a hidden owner's included; only their events that tell where
/// a hidden owner stands are withheld; a snapshot refuses anchors the
/// rules could not hold.
#[test]
fn anchors_reach_everyone_and_impossible_ones_are_refused() {
    let (arena, _) = stealth_snapshot();
    let layout = arena_map::colosseum().layout;
    let mut fighters = arena.fighters().to_vec();
    let at = fighters[0].position;
    let tear = |dx: i32, flare| arena_sim::anchors::Anchor {
        kind: arena_sim::anchors::AnchorKind::named("test_tear").unwrap(),
        centre: Position {
            x: at.x + dx,
            z: at.z,
        },
        remaining_ticks: 300,
        flare,
    };
    fighters[0].anchors = vec![
        tear(2_000, None),
        tear(
            -2_000,
            Some(arena_sim::anchors::Flare {
                spell: SpellId::named("test_collapse"),
                remaining_ticks: 6,
            }),
        ),
    ];
    let arena = Arena::restore(layout, arena.tick(), fighters.clone(), None).unwrap();
    let snapshot = Snapshot::capture(&arena, 0, Vec::new(), &[true; 4]);
    for viewer in [Some(0), Some(1), Some(2), Some(3), None] {
        let view = snapshot.clone().view(viewer);
        // The far enemy sees the owner hidden, its anchors still there.
        assert_eq!(view.fighters[0].hidden, viewer == Some(1), "{viewer:?}");
        assert_eq!(
            view.fighters[0].anchors.0, fighters[0].anchors,
            "{viewer:?}"
        );
        let frame = ServerMessage::Snapshot(view.clone()).encode();
        assert_eq!(
            ServerMessage::decode(&frame),
            Ok(ServerMessage::Snapshot(view)),
            "{viewer:?}"
        );
    }
    // Their events name no hidden unit's place.
    let opened = WireEvent::Anchor {
        actor: 0,
        kind: 0,
        at: [at.x, at.z],
        change: WireAnchorChange::Opened(WireSpell::named("test_score")),
    };
    assert!(!opened.reveals(1));
    // But a hidden owner stepping onto its own anchor tells where it now
    // stands: kept from those it is hidden from; another's use, an
    // expiry or a drop is not.
    let stepped = WireEvent::Anchor {
        actor: 0,
        kind: 0,
        at: [at.x, at.z],
        change: WireAnchorChange::Consumed(WireSpell::named("test_step")),
    };
    assert!(stepped.reveals(1));
    assert!(!stepped.reveals(1 << 1));
    for change in [
        WireAnchorChange::Consumed(WireSpell::named("test_rift")),
        WireAnchorChange::Consumed(WireSpell::named("test_collapse")),
        WireAnchorChange::Expired,
        WireAnchorChange::Dropped,
    ] {
        let event = WireEvent::Anchor {
            actor: 0,
            kind: 0,
            at: [at.x, at.z],
            change,
        };
        assert!(!event.reveals(1), "{change:?}");
    }
    // A delta sends them only when they differ from countdown.
    use delta::SnapshotDelta;
    let mut later = snapshot.clone();
    later.tick += 2;
    for anchor in &mut later.fighters[0].anchors.0 {
        match anchor.flare.as_mut() {
            Some(flare) => flare.remaining_ticks -= 2,
            None => anchor.remaining_ticks -= 2,
        }
    }
    let (delta, _) = SnapshotDelta::from_pair(&snapshot, &later).unwrap();
    assert_eq!(delta.fighters[0].mask & delta::MASK_ANCHORS, 0);
    later.fighters[0].anchors.0.remove(1);
    let (delta, _) = SnapshotDelta::from_pair(&snapshot, &later).unwrap();
    assert_eq!(
        delta.fighters[0].mask & delta::MASK_ANCHORS,
        delta::MASK_ANCHORS
    );
    // Anchors the rules could not hold: on a summon-free fighter past its
    // kind's highest cap, a flare longer than its spell's delay, a flare
    // of a spell that uses another kind or none, none left.
    let refused = |edit: &dyn Fn(&mut Vec<arena_sim::anchors::Anchor>)| {
        let mut forged = snapshot.clone();
        edit(&mut forged.fighters[0].anchors.0);
        let frame = ServerMessage::Snapshot(forged).encode();
        assert!(ServerMessage::decode(&frame).is_err());
    };
    // Four idle Tears (flaring ones do not count toward the cap).
    refused(&|anchors| {
        anchors[1].flare = None;
        anchors.extend([tear(0, None), tear(1, None)]);
    });
    refused(&|anchors| {
        anchors[1].flare.as_mut().unwrap().remaining_ticks = 13;
    });
    refused(&|anchors| {
        anchors[1].flare.as_mut().unwrap().spell = SpellId::named("test_score");
    });
    refused(&|anchors| anchors[0].remaining_ticks = 0);
    refused(&|anchors| anchors[0].remaining_ticks = 451);
}
