use super::*;
use arena_sim::arena::ArenaCommand;
use arena_sim::data::MAX_FIXTURE_KIT_ABILITIES;
use arena_sim::stats::StatPoints;

/// Every school an interrupt can lock on `class` (a timed spell of its
/// kit is of it), each for the longest time the data allows (ADR 0107).
fn every_lock(class: arena_sim::classes::Class) -> WireLockouts {
    let longest = arena_sim::data::ticks(arena_sim::data::MAX_TIME_MS);
    let kit = &arena_sim::spells::class_kit(class).spells;
    let mut locks = arena_sim::schools::Lockouts::EMPTY;
    for school in arena_sim::schools::School::all() {
        if arena_sim::arena::lockable(kit, school) {
            locks.set(school, longest);
        }
    }
    WireLockouts(locks)
}

fn colosseum(team_size: usize) -> Arena {
    Arena::practice(arena_map::colosseum().layout, team_size).unwrap()
}

fn input(seq: u32) -> InputFrame {
    InputFrame {
        seq,
        movement: [-1000, 707],
        facing: 0xC000,
        jump: true,
        action: InputFrame::pulse(3),
        view_tick: 0,
        cast_buffer: 0,
        target: Some(3),
        cancel_aura: None,
    }
}

fn sample_appearance() -> WireAppearance {
    WireAppearance {
        ancestry: "human".into(),
        body: "female".into(),
        skin_tone: "natural".into(),
        hair_color: "auburn".into(),
        facial_hair_color: "auburn".into(),
        brow_color: "dark-brown".into(),
        eyes: "brown".into(),
        build: 30,
        muscle: 65,
        groups: vec![
            ("hair".into(), "Hair_Buns".into()),
            ("torso".into(), "Ranger".into()),
        ],
        variants: vec![("Ranger".into(), "green".into())],
    }
}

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

/// Cosmetics at their widest (ADR 0151): the longest name and title id,
/// and a glow of the longest id on both hands of every class.
fn widest_cosmetics() -> Cosmetics {
    let id = |c: char| format!("g{}", c.to_string().repeat(MAX_ITEM_ID - 1));
    Cosmetics {
        name: DisplayName::new("abcdefghijklmnop"),
        title: Some(id('t')),
        glows: Class::ALL
            .into_iter()
            .flat_map(|class| {
                [false, true].map(|off| WornGlow {
                    class: WireClass(class),
                    off,
                    glow: id('x'),
                })
            })
            .collect(),
    }
}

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

/// A 1v1 snapshot with health and every resource at values that take
/// several varint bytes (ADR 0094), for the fuzzer to mutate.
fn scaled_snapshot() -> Snapshot {
    let mut arena = colosseum(1);
    arena.step(&[ArenaCommand::Jump { actor: 1 }]);
    let mut fighters = arena.fighters().to_vec();
    fighters[0].health = arena_sim::arena::max_health(arena_sim::classes::Class::DEFAULT) / 3 + 1;
    for (value, kit) in fighters[1]
        .resources
        .as_mut_slice()
        .iter_mut()
        .zip(&arena_sim::spells::class_kit(arena_sim::classes::Class::DEFAULT).resources)
    {
        *value = kit.max / 2 + 1;
    }
    // 20: diminishing returns with windows of several varint bytes.
    for (kind, applications) in [
        (arena_sim::diminishing::DrKind::Stun, 2),
        (arena_sim::diminishing::DrKind::Displacement, 1),
    ] {
        fighters[1].diminishing.set(
            kind,
            arena_sim::diminishing::DrEntry {
                applications,
                ticks_left: 599,
            },
        );
    }
    let arena = Arena::restore(arena.layout().clone(), arena.tick(), fighters, None).unwrap();
    let events = vec![TickEvent {
        tick: 0,
        event: WireEvent::Hit {
            actor: 1,
            target: 0,
            damage: arena_sim::arena::max_health(arena_sim::classes::Class::DEFAULT) / 3,
            source: WireSource::Spell(WireSpell::named("pulse")),
            critical: false,
        },
    }];
    Snapshot::capture(&arena, 9, events, &[true, true])
}

/// A 1v1 with the melee test fixture mid-swing and its swing as an event
/// (protocol 21, ADR 0099), for the fuzzer to mutate.
fn melee_snapshot() -> Snapshot {
    let layout = arena_map::colosseum().layout;
    let arena = Arena::seated(layout.clone(), &[Class::TestMelee, Class::Test]).unwrap();
    let mut fighters = arena.fighters().to_vec();
    fighters[1].position = Position {
        x: fighters[0].position.x + 1_000,
        z: fighters[0].position.z,
    };
    fighters[0].engaged = Some(arena_sim::arena::Engaged {
        actor: 1,
        chosen: true,
    });
    let mut arena = Arena::restore(layout, 0, fighters, None).unwrap();
    let events: Vec<TickEvent> = arena
        .step(&[])
        .iter()
        .filter_map(WireEvent::for_spectator)
        .map(|event| TickEvent { tick: 0, event })
        .collect();
    assert!(events.iter().any(|item| matches!(
        item.event,
        WireEvent::Hit {
            source: WireSource::AutoAttack,
            ..
        }
    )));
    Snapshot::capture(&arena, 3, events, &[true, true])
}

/// A full 3v3 snapshot with every event kind (protocol 19's new and reserved
/// ones too), at the event limit.
fn busy_snapshot() -> Snapshot {
    let mut arena = colosseum(3);
    arena.step(&[ArenaCommand::Jump { actor: 4 }]);
    let mut events = Vec::new();
    let added = reserved_and_new_events();
    for index in 0..MAX_EVENTS {
        let event = match index % (8 + added.len()) {
            extra @ 8.. => added[extra - 8],
            0 => WireEvent::Jumped { actor: 5 },
            1 => WireEvent::Hit {
                actor: 1,
                target: 4,
                damage: u32::MAX,
                source: WireSource::Spell(WireSpell::named("pulse")),
                critical: false,
            },
            2 => WireEvent::Rejected(WireRejection::LineOfSight),
            3 => WireEvent::Finished(WireResult::Won { team: 1 }),
            4 => WireEvent::CastStarted {
                actor: 0,
                spell: WireSpell::named("rift_bolt"),
                target: Some(1),
                duration_ticks: 45,
            },
            5 => WireEvent::CastCompleted {
                actor: 0,
                spell: WireSpell::named("rift_bolt"),
                target: Some(1),
            },
            6 => WireEvent::CastInterrupted {
                actor: 2,
                spell: WireSpell::named("mend"),
                reason: WireInterruptReason::Interrupted,
                by: Some(WireInterrupter {
                    actor: 3,
                    spell: WireSpell::named("quell"),
                    lockout_ticks: 60,
                }),
            },
            _ => WireEvent::Healed {
                actor: 2,
                target: 0,
                amount: 30,
                source: WireSource::Spell(WireSpell::named("mend")),
                critical: false,
            },
        };
        events.push(TickEvent {
            tick: u64::MAX - index as u64,
            event,
        });
    }
    let mut snapshot = Snapshot::capture(&arena, u32::MAX, events, &[true; MAX_FIGHTERS]);
    snapshot.result = Some(WireResult::Won { team: 1 });
    snapshot.scoreboard = Some(vec![
        FighterScore {
            damage_done: u32::MAX,
            damage_taken: u32::MAX,
            healing_done: u32::MAX,
            healing_received: u32::MAX,
            killing_blows: u16::MAX,
        };
        MAX_FIGHTERS
    ]);
    for (index, fighter) in snapshot.fighters.iter_mut().enumerate() {
        // Worst-case varints everywhere while respecting valid invariants.
        fighter.x = i32::MIN;
        fighter.z = i32::MAX;
        fighter.gcd_remaining = u32::MAX;
        fighter.lockouts = every_lock(fighter.class.0);
        // Seat 0's view (ADR 0109): its own kit cooling down, every other
        // fighter's attack only.
        fighter.cooldowns = WireCooldowns(vec![u32::MAX; SpellId::count()]);
        if index > 0 {
            fighter.conceal();
            fighter.cooldowns[SpellId::attack().index()] = u32::MAX;
        }
        fighter.active_cast = Some(WireCast {
            spell: WireSpell::named("rift_bolt"),
            target: Some(5),
            point: None,
            remaining_ticks: 45,
            total_ticks: 45,
        });
    }
    snapshot
}

/// `arena` with a pet in every place after its slots (ADR 0110 amended,
/// 2026-12-15), up to [`MAX_WORLD_FIGHTERS`], each owned in turn by
/// `owners` (at most `summons.max_per_team` each) and at its widest that
/// the rules allow: the last unit kind, the latest birth, an attack order
/// and focus on a training enemy, its claws engaged with it, a full swing
/// timer and haste.
fn with_pets(arena: Arena, owners: &[usize]) -> Arena {
    let mut slots = arena.slots().to_vec();
    let mut fighters = arena.fighters().to_vec();
    let mut next = arena.next_id();
    let limit = arena_sim::data::CombatData::embedded()
        .rules()
        .summons
        .max_per_team as usize;
    let kind =
        arena_sim::spells::SummonId::from_index((arena_sim::spells::SummonId::count() - 1) as u16)
            .unwrap();
    let lifetime = u64::from(kind.unit().lifetime_ticks);
    let mut pets = 0;
    while fighters.len() < MAX_WORLD_FIGHTERS {
        let owner = owners[pets / limit];
        let home = fighters[owner].position;
        slots.push(Slot {
            occupant: arena_sim::arena::Occupant::Summon,
            id: next,
            home,
            home_facing: u16::MAX,
            respawn_at: None,
        });
        let born = u64::MAX - lifetime;
        let mut pet = Combatant::summoned(kind, owner, fighters[owner].class, (home, 0), born);
        let unit = pet.unit.as_mut().unwrap();
        unit.order = arena_sim::summons::Order::Attack { target: 3 };
        unit.order_until = u64::MAX;
        unit.swing_percent = 300;
        unit.focus = Some(3);
        pet.engaged = Some(arena_sim::arena::Engaged {
            actor: 3,
            chosen: true,
        });
        // The longest a unit's swing timer may run.
        pet.swing_remaining = kind.unit().swing_ticks;
        fighters.push(pet);
        next += 1;
        pets += 1;
    }
    Arena::restore_hub(arena.tick(), slots, fighters, next).expect("a valid world of pets")
}

/// A full hub world at its largest: every player slot taken but one left
/// vacant, casts between players, every practice post full of the longest
/// auras and waiting as long as a wait may (ADR 0075 amended), every
/// other place a pet (ADR 0110 amended), worst-case varints.
fn busy_world() -> Snapshot {
    let mut arena = Arena::hub();
    let players: Vec<usize> = (0..arena_sim::arena::HUB_PLAYER_CAP)
        .map(|_| arena.join().unwrap())
        .collect();
    arena.leave(players[0]).unwrap();
    let arena = with_pets(arena, &players[1..]);
    let mut snapshot = Snapshot::capture(&arena, u32::MAX, Vec::new(), &[true; MAX_WORLD_FIGHTERS]);
    let longest = arena_sim::data::ticks(arena_sim::data::MAX_TIME_MS);
    let dr = &arena_sim::data::CombatData::embedded()
        .rules()
        .diminishing_returns;
    let landing = dr.steps_percent.iter().filter(|&&step| step > 0).count() as u8;
    let window = arena_sim::data::ticks(dr.reset_window_ms);
    for &player in &players[1..] {
        let fighter = &mut snapshot.fighters[player];
        fighter.x = i32::MIN;
        fighter.z = i32::MAX;
        fighter.gcd_remaining = u32::MAX;
        // A full kit cooling down (ADR 0100): the rules start a cooldown
        // only on a spell of the fighter's kit, which holds at most
        // `MAX_FIXTURE_KIT_ABILITIES` (a test fixture's, ADR 0104), and
        // none longer than the data's longest time.
        let mut cooldowns = vec![0; SpellId::count()];
        for ticks in cooldowns.iter_mut().take(MAX_FIXTURE_KIT_ABILITIES) {
            *ticks = longest;
        }
        fighter.cooldowns = WireCooldowns(cooldowns);
        // Every diminishing-returns kind running, as long as the data's
        // window lets it.
        for kind in arena_sim::diminishing::DrKind::ALL {
            fighter.diminishing.0.set(
                kind,
                arena_sim::diminishing::DrEntry {
                    applications: landing,
                    ticks_left: window,
                },
            );
        }
        // The widest casts (ADR 0101): a ground cast and a held ground
        // cast, each at a point as far out as the wire allows, so the class
        // that has ground spells.
        fighter.class = WireClass(arena_sim::classes::Class::TestMelee);
        fighter.resources = WireResources(arena_sim::arena::Resources::start(
            arena_sim::classes::Class::TestMelee,
        ));
        // Every school its timed spells belong to locked (ADR 0107).
        fighter.lockouts = every_lock(arena_sim::classes::Class::TestMelee);
        let far = WirePoint {
            x: -arena_sim::arena::MAX_GROUND_COORD,
            z: arena_sim::arena::MAX_GROUND_COORD,
        };
        let mend = SpellId::named("test_ground_mend").definition().cast_ticks;
        fighter.active_cast = Some(WireCast {
            spell: WireSpell::named("test_ground_mend"),
            target: None,
            point: Some(far),
            remaining_ticks: mend,
            total_ticks: mend,
        });
        fighter.buffered_cast = Some(WireBufferedCast {
            spell: WireSpell::named("test_ground_blast"),
            target: None,
            point: Some(far),
        });
        // A full set of the longest auras, each from another player.
        let auras: Vec<arena_sim::auras::Aura> = players[1..=arena_sim::auras::MAX_AURAS]
            .iter()
            .map(|&caster| arena_sim::auras::Aura {
                spell: SpellId::named("fervor"),
                effect: 0,
                caster,
                remaining_ticks: SpellId::named("fervor").definition().effects[0]
                    .aura_duration()
                    .unwrap(),
                amount: 0,
            })
            .collect();
        fighter.auras = WireAuras(arena_sim::auras::Auras::from_list(&auras).unwrap());
        // The most areas (ADR 0102): the class's four telegraphed or zone
        // spells, each as far out as the floor allows, zones with full slots
        // naming the last seats and every seat entered.
        fighter.areas = WireAreas(
            [
                "test_ground_flare",
                "test_ground_mire",
                "test_ground_font",
                "test_ground_eddy",
            ]
            .into_iter()
            .map(|name| widest_area(SpellId::named(name)))
            .collect(),
        );
    }
    // Every practice post at full health, waiting as long as a wait may
    // (a healing dummy waits only while full; the roster check lets a
    // training enemy wait standing too), and every post and pet bearing a
    // full set of the longest auras, each from another player, with every
    // diminishing-returns kind running.
    let posts = arena_sim::hub::POSTS;
    for post in 0..posts {
        snapshot.fighters[post].health = snapshot.fighters[post].combatant().max_health();
        snapshot.roster.as_mut().unwrap().slots[post].respawn_at = Some(u64::MAX);
    }
    for pet in (0..posts).chain(players.last().unwrap() + 1..snapshot.fighters.len()) {
        let fighter = &mut snapshot.fighters[pet];
        let auras: Vec<arena_sim::auras::Aura> = players[1..=arena_sim::auras::MAX_AURAS]
            .iter()
            .map(|&caster| arena_sim::auras::Aura {
                spell: SpellId::named("fervor"),
                effect: 0,
                caster,
                remaining_ticks: SpellId::named("fervor").definition().effects[0]
                    .aura_duration()
                    .unwrap(),
                amount: 0,
            })
            .collect();
        fighter.auras = WireAuras(arena_sim::auras::Auras::from_list(&auras).unwrap());
        for kind in arena_sim::diminishing::DrKind::ALL {
            fighter.diminishing.0.set(
                kind,
                arena_sim::diminishing::DrEntry {
                    applications: landing,
                    ticks_left: window,
                },
            );
        }
    }
    // One player's view (ADR 0109): the last player's own kit and
    // buffered cast in full, every other fighter concealed but for its
    // attack's cooldown, as long as any.
    let viewer = *players.last().unwrap();
    snapshot = snapshot.view(Some(viewer));
    for (index, fighter) in snapshot.fighters.iter_mut().enumerate() {
        if index != viewer && players[1..].contains(&index) {
            fighter.cooldowns[SpellId::attack().index()] = longest;
        }
    }
    snapshot.hub_arena().unwrap();
    snapshot.hash = snapshot.shared_hash();
    // The most events a snapshot carries, naming the last slots.
    snapshot.events = (0..MAX_EVENTS)
        .map(|index| TickEvent {
            tick: u64::MAX - index as u64,
            event: WireEvent::CastInterrupted {
                actor: (MAX_WORLD_FIGHTERS - 1 - index % 4) as u8,
                spell: WireSpell::named("mend"),
                reason: WireInterruptReason::Interrupted,
                by: Some(WireInterrupter {
                    actor: (MAX_WORLD_FIGHTERS - 1) as u8,
                    spell: WireSpell::named("quell"),
                    lockout_ticks: 60,
                }),
            },
        })
        .collect();
    snapshot
}

/// `spell`'s area at its widest on the wire: still a telegraph if it has a
/// delay, else its zone, far out, its slots full of the last seats.
fn widest_area(spell: SpellId) -> arena_sim::zones::GroundArea {
    use arena_sim::zones::{GroundArea, Stage};
    let area = spell.spell().area.clone().unwrap();
    let all = u64::MAX >> (64 - MAX_WORLD_FIGHTERS);
    let far = Position {
        x: -arena_sim::arena::MAX_GROUND_COORD,
        z: arena_sim::arena::MAX_GROUND_COORD,
    };
    // A circle may follow a unit (ADR 0111): one byte more.
    let anchor = matches!(area.shape, arena_sim::area::Shape::Circle { .. }).then_some(0);
    match &area.zone {
        Some(zone) if area.delay_ticks == 0 => {
            let slots = usize::from(area.max_targets);
            GroundArea {
                spell,
                centre: far,
                aim: 0,
                stage: Stage::Zone,
                remaining_ticks: zone.duration_ticks,
                holders: all & !(all >> slots),
                entered: all,
                anchor,
            }
        }
        _ => GroundArea {
            spell,
            centre: far,
            aim: 0,
            stage: Stage::Telegraph,
            remaining_ticks: area.delay_ticks,
            holders: 0,
            entered: 0,
            anchor,
        },
    }
}

fn hub_welcome() -> Welcome {
    Welcome {
        protocol: PROTOCOL_VERSION,
        actor: (MAX_WORLD_FIGHTERS - 1) as u8,
        team_size: 0,
        tick: u64::MAX,
        tick_rate: 30,
        round_ticks: MAX_ROUND_TICKS,
        preparation_ticks: 0,
        rules: RULES_VERSION,
        data: data_version(),
        map: u64::MAX,
        spectator: false,
        hub: true,
    }
}

fn sample_member() -> Member {
    Member {
        id: u32::MAX,
        handle: Handle::new("abcdefghijklmnop", 9999),
        tags: Tags { admin: true },
        appearance: Some(sample_appearance()),
        cosmetics: Cosmetics::default(),
    }
}

fn server_samples() -> Vec<ServerMessage> {
    vec![
        ServerMessage::Welcome(Welcome {
            protocol: PROTOCOL_VERSION,
            actor: 5,
            team_size: 3,
            tick: 1_234_567,
            tick_rate: 30,
            round_ticks: MAX_ROUND_TICKS,
            preparation_ticks: arena_sim::arena::MAX_PREPARATION_TICKS,
            rules: RULES_VERSION,
            data: data_version(),
            map: u64::MAX,
            spectator: false,
            hub: false,
        }),
        ServerMessage::Welcome(Welcome {
            protocol: PROTOCOL_VERSION,
            actor: 0,
            team_size: 2,
            tick: 42,
            tick_rate: 30,
            round_ticks: MAX_ROUND_TICKS,
            preparation_ticks: 0,
            rules: RULES_VERSION,
            data: data_version(),
            map: 1,
            spectator: true,
            hub: false,
        }),
        ServerMessage::Snapshot(Snapshot::capture(
            &colosseum(1),
            0,
            Vec::new(),
            &[true, false],
        )),
        ServerMessage::Snapshot(busy_snapshot()),
        ServerMessage::Snapshot(scaled_snapshot()),
        ServerMessage::Snapshot(melee_snapshot()),
        ServerMessage::Pong { nonce: 1 },
        ServerMessage::Countdown { ticks: 150 },
        ServerMessage::Loading {
            loaded: vec![true, false],
            ticks: 150,
        },
        ServerMessage::FreeCastsSpent(vec![SpentFreeCast {
            spell: WireSpell::named("shadeslip"),
            target: 2,
            ticks: 150,
        }]),
        ServerMessage::Error(ErrorCode::VersionMismatch),
        ServerMessage::Error(ErrorCode::ServerShutdown),
        ServerMessage::Appearances(vec![Some(sample_appearance()), None]),
        ServerMessage::Appearances(vec![Some(sample_appearance()); MAX_FIGHTERS]),
        ServerMessage::Handles(vec![Handle::new("Rook7", 42), None]),
        ServerMessage::Handles(vec![Handle::new("abcdefghijklmnop", 9999); MAX_FIGHTERS]),
        ServerMessage::Tags(vec![Tags { admin: true }, Tags::default()]),
        ServerMessage::Welcome(hub_welcome()),
        ServerMessage::Snapshot(Snapshot::capture(&Arena::hub(), 0, Vec::new(), &[])),
        ServerMessage::Snapshot(busy_world()),
        ServerMessage::Member(Box::new(sample_member())),
        ServerMessage::Member(Box::new(Member {
            id: 1,
            handle: None,
            tags: Tags::default(),
            appearance: None,
            cosmetics: Cosmetics::default(),
        })),
        ServerMessage::Member(Box::new(Member {
            cosmetics: widest_cosmetics(),
            ..sample_member()
        })),
        ServerMessage::Cosmetics(vec![widest_cosmetics(), Cosmetics::default()]),
        ServerMessage::Cosmetics(vec![widest_cosmetics(); MAX_FIGHTERS]),
        ServerMessage::MemberLeft { id: 7 },
        ServerMessage::WorldDelta(Box::new(WorldDelta {
            base: u64::MAX,
            body: vec![1, 0, 0, 0, 0, 0, 0, 0, 0],
        })),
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

/// One of each event added in protocols 19 and 20, in variant order, each
/// valid in a 1v1 (actors 0 and 1).
fn reserved_and_new_events() -> Vec<WireEvent> {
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
fn the_wire_layout_is_pinned() {
    // Golden frames: changing them requires a PROTOCOL_VERSION bump.
    assert_eq!(PROTOCOL_VERSION, 59);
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
        // protocol 40, ADR 0119), rules 76, data 300 (0xAC 0x02), map 1,
        // spectator true (1), hub false (0).
        [
            0, 7, 0, 2, 10, 30, 0xD8, 0x04, 0xC2, 0x03, 76, 0xAC, 0x02, 1, 1, 0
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
    // speed, critical strikes, defense; 56: Ruin), a byte each (ADR 0168).
    let mut fighter = snapshot.fighters[0].clone();
    fighter.swing_remaining = 300;
    let bytes = postcard::to_allocvec(&fighter).unwrap();
    assert_eq!(
        bytes[bytes.len() - 16..],
        [0xAC, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0]
    );
    // The build is those four bytes and nothing else of the fighter.
    let mut built = fighter.clone();
    built.stats = stats;
    let mut expected = bytes.clone();
    expected[bytes.len() - 6..bytes.len() - 2].copy_from_slice(&[1, 2, 3, 4]);
    assert_eq!(postcard::to_allocvec(&built).unwrap(), expected);
    fighter.engaged = Some(WireEngaged {
        actor: 1,
        chosen: true,
    });
    let bytes = postcard::to_allocvec(&fighter).unwrap();
    assert_eq!(
        bytes[bytes.len() - 18..],
        [0xAC, 0x02, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0]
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
        &[0, 2, 1, 100, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0],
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
            1, 1, 0xDC, 0x0B, 0xE8, 0x07, 90, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0,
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
    // 0 or `Some` 1 and the point (ADR 0101).
    assert_eq!(
        postcard::to_allocvec(&WireRejection::InvalidPoint).unwrap(),
        [18]
    );
    let blast = WireSpell::named("test_ground_blast");
    assert_eq!(
        postcard::to_allocvec(&WireAction::CastAt {
            spell: blast,
            point: WirePoint { x: -2, z: 300 },
        })
        .unwrap(),
        tail(&[&[3], &spell_bytes("test_ground_blast"), &[3, 0xD8, 0x04]])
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
        })
        .unwrap(),
        tail(&[&spell_bytes("test_ground_blast"), &[0, 0]])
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
    // (none), sit between the DR and `connected`; 35: `hidden` last.
    let tail = [
        &auras[..],
        &bytes[..],
        &[0, 0, 0, 0],
        &[0, 0, 0],
        &[0],
        &[0],
        &[0, 0, 0, 0],
        &[1],
        &[0],
    ]
    .concat();
    assert!(
        encoded.ends_with(&tail),
        "auras, DR, swing timer, engagement, areas, motion, tempo, unit, anchors, stats, connected, hidden"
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

/// A 1v1 snapshot frame carrying exactly the event encoded as `event`
/// (bytes), at tick 1: the frame of a snapshot without events, with its
/// empty event list replaced.
/// The varint of the first spell index the data does not define: one byte
/// below 128 spells, two from there (ADR 0093's varint `WireSpell`).
fn past_every_spell() -> Vec<u8> {
    postcard::to_allocvec(&u32::try_from(SpellId::count()).unwrap()).unwrap()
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
    for point in [
        WirePoint { x: 0, z: 0 },
        WirePoint { x: edge, z: -edge },
        WirePoint { x: -edge, z: edge },
    ] {
        let message = frame(WireAction::CastAt {
            spell: blast,
            point,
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
                    point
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

/// A 1v1 where both fighters have a kit spell and their attack cooling
/// down and a buffered cast (ADR 0109).
fn cooling_arena() -> Arena {
    let arena = colosseum(1);
    let mut fighters = arena.fighters().to_vec();
    for (index, fighter) in fighters.iter_mut().enumerate() {
        fighter.cooldowns[SpellId::named("quell").index()] = 200 + index as u32;
        fighter.cooldowns[SpellId::attack().index()] = 20 + index as u32;
        fighter.gcd_remaining = 10;
        fighter.buffered_cast = Some(BufferedCast {
            spell: SpellId::named("mend"),
            target: Some(index),
            point: None,
        });
    }
    Arena::restore(arena.layout().clone(), 7, fighters, None).unwrap()
}

#[test]
fn only_the_owner_is_sent_its_kit_cooldowns_and_buffered_cast() {
    let arena = cooling_arena();
    let quell = SpellId::named("quell").index();
    let attack = SpellId::attack().index();
    let full = Snapshot::capture(&arena, 0, Vec::new(), &[true, true]);
    // Two fighters in full is never sent: decoding refuses it.
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(full.clone()).encode()),
        Err(DecodeError::OverLimit)
    );
    for seat in 0..2 {
        let view = full.clone().view(Some(seat));
        let other = 1 - seat;
        let own = &view.fighters[seat];
        assert_eq!(own.cooldowns[quell], 200 + seat as u32);
        assert_eq!(own.cooldowns[attack], 20 + seat as u32);
        assert!(own.buffered_cast.is_some());
        assert!(!own.is_concealed());
        // The other fighter: its attack's cooldown (the cast clip's cue)
        // and nothing else of its kit, and no buffered cast.
        let theirs = &view.fighters[other];
        assert!(theirs.is_concealed());
        assert_eq!(theirs.cooldowns[quell], 0);
        assert_eq!(theirs.cooldowns[attack], 20 + other as u32);
        assert_eq!(theirs.buffered_cast, None);
        let frame = ServerMessage::Snapshot(view.clone()).encode();
        assert_eq!(
            ServerMessage::decode(&frame),
            Ok(ServerMessage::Snapshot(view.clone()))
        );
        // Every seat gets the same hash, which each can check from what it
        // was sent; it leaves out what only owners see.
        assert_eq!(view.hash, full.hash);
        assert_eq!(view.shared_hash(), view.hash);
        assert_eq!(view.hash, shared_state_hash(&arena));
        assert_ne!(view.hash, arena.state_hash());
    }
    // A spectator: every fighter concealed, and the same hash.
    let watching = full.clone().view(None);
    assert!(watching.fighters.iter().all(FighterState::is_concealed));
    assert_eq!(watching.shared_hash(), full.hash);
    // A concealed view is smaller than the full state.
    assert!(
        ServerMessage::Snapshot(watching).encode().len()
            < ServerMessage::Snapshot(full).encode().len()
    );
}

#[test]
fn world_deltas_stay_lossless_when_whose_view_changes() {
    let (mut arena, players) = {
        let mut arena = Arena::hub();
        let players: Vec<usize> = (0..4).map(|_| arena.join().unwrap()).collect();
        (arena, players)
    };
    arena.advance(&[]);
    let mut fighters = arena.fighters().to_vec();
    for &slot in &players {
        fighters[slot].cooldowns[SpellId::named("quell").index()] = 90 + slot as u32;
        fighters[slot].cooldowns[SpellId::attack().index()] = 9;
    }
    let base_arena = Arena::restore_hub(
        arena.tick(),
        arena.slots().to_vec(),
        fighters,
        arena.next_id(),
    )
    .unwrap();
    let mut next_arena = base_arena.clone();
    next_arena.advance(&[]);
    let capture = |arena: &Arena| Snapshot::capture(arena, 0, Vec::new(), &[true; 64]);
    let (base, next) = (capture(&base_arena), capture(&next_arena));
    // The same viewer (cooldowns counting down), a different one (another
    // fighter now in full), and from or to a spectator's view.
    let pairs = [
        (Some(players[0]), Some(players[0])),
        (Some(players[0]), Some(players[1])),
        (None, Some(players[2])),
        (Some(players[3]), None),
    ];
    for (from, to) in pairs {
        let prev = base.clone().view(from);
        let curr = next.clone().view(to);
        let (delta, _) = delta::SnapshotDelta::from_pair(&prev, &curr).expect("a delta");
        let rebuilt = delta::SnapshotDelta::apply(&prev, &delta.encode()).expect("applies");
        assert_eq!(rebuilt, curr, "{from:?} -> {to:?}");
        assert_eq!(rebuilt.shared_hash(), rebuilt.hash);
    }
}

/// A 2v2 of the melee fixture on the colosseum where fighter 0 has just
/// stealthed (ADR 0112): enemy 1 and teammate 2 far from it, enemy 3
/// beside it. The snapshot is the server's capture, every fighter in full,
/// with the tick's events.
fn stealth_snapshot() -> (Arena, Snapshot) {
    let layout = arena_map::colosseum().layout;
    let arena = Arena::seated(layout.clone(), &[Class::TestMelee; 4]).unwrap();
    let mut fighters = arena.fighters().to_vec();
    let at = fighters[0].position;
    let place = |dx: i32| Position {
        x: at.x + dx,
        z: at.z,
    };
    fighters[1].position = place(8_000);
    fighters[2].position = place(-8_000);
    fighters[3].position = place(1_000);
    let mut arena = Arena::restore(layout, 0, fighters, None).unwrap();
    let events: Vec<TickEvent> = arena
        .step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("test_veil"),
            target: Some(0),
        }])
        .iter()
        .filter_map(WireEvent::for_spectator)
        .map(|event| TickEvent { tick: 1, event })
        .collect();
    assert!(arena_sim::stealth::is_stealthed(&arena.fighters()[0].auras));
    let snapshot = Snapshot::capture(&arena, 0, events, &[true; 4]);
    (arena, snapshot)
}

#[test]
fn what_areas_do_to_a_hidden_unit_is_not_sent_to_those_it_hides_from() {
    let (_, mut snapshot) = stealth_snapshot();
    let nova = WireSpell::named("test_nova");
    let bolt = WireSpell::named("rift_bolt");
    assert!(SpellId::named("test_nova").spell().area.is_some());
    assert!(SpellId::named("rift_bolt").spell().area.is_none());
    let hit = |actor, target, source| WireEvent::Hit {
        actor,
        target,
        damage: 100,
        source,
        critical: false,
    };
    let dropped = [
        hit(1, 0, WireSource::Spell(nova)),
        hit(1, 0, WireSource::Periodic(nova)),
        WireEvent::AuraApplied {
            actor: 1,
            target: 0,
            spell: nova,
            effect: 0,
            duration_ticks: 30,
        },
        WireEvent::ControlApplied {
            actor: 1,
            target: 0,
            spell: nova,
            control: WireControl::Root,
            duration_ticks: 30,
        },
        WireEvent::Immune {
            actor: 1,
            target: 0,
            source: WireSource::Spell(nova),
        },
    ];
    let kept = [
        // Its own area on a unit it can be seen hitting, and blows that
        // are not an area's.
        hit(0, 1, WireSource::Spell(nova)),
        hit(1, 0, WireSource::Spell(bolt)),
        hit(1, 0, WireSource::Periodic(bolt)),
        hit(3, 0, WireSource::AutoAttack),
    ];
    snapshot.events = dropped
        .iter()
        .chain(&kept)
        .map(|&event| TickEvent { tick: 1, event })
        .collect();
    for event in &dropped {
        assert!(event.reveals(1), "{event:?}");
    }
    for event in &kept {
        assert!(!event.reveals(1), "{event:?}");
    }
    let sent = |viewer| -> Vec<WireEvent> {
        snapshot
            .clone()
            .view(viewer)
            .events
            .iter()
            .map(|item| item.event)
            .collect()
    };
    assert_eq!(sent(Some(1)), kept.to_vec());
    // Its teammate, the enemy within its radius and spectators get all.
    for viewer in [Some(0), Some(2), Some(3), None] {
        assert_eq!(sent(viewer).len(), dropped.len() + kept.len(), "{viewer:?}");
    }
}

#[test]
fn a_stealthed_enemy_beyond_detection_is_sent_hidden_and_the_hash_holds() {
    let (_, snapshot) = stealth_snapshot();
    assert_eq!(snapshot.hidden_from(1), 1);
    for viewer in [Some(0), Some(1), Some(2), Some(3), None] {
        let view = snapshot.clone().view(viewer);
        let hidden = view.fighters[0].hidden;
        // Only the far enemy is blind to it; its teammate, the enemy
        // within its radius and spectators see it.
        assert_eq!(hidden, viewer == Some(1), "{viewer:?}");
        if hidden {
            let fighter = &view.fighters[0];
            assert!(fighter.is_hidden_form());
            assert_eq!((fighter.x, fighter.z, fighter.facing), (0, 0, 0));
            assert!(fighter.auras.0.is_empty());
            assert_eq!(fighter.health, snapshot.fighters[0].health);
            assert!(
                view.events.iter().all(|item| !item.event.reveals(1)),
                "{:?}",
                view.events
            );
        }
        // Every recipient checks the same hash from what it was sent.
        let frame = ServerMessage::Snapshot(view.clone()).encode();
        let Ok(ServerMessage::Snapshot(decoded)) = ServerMessage::decode(&frame) else {
            panic!("{viewer:?} decodes");
        };
        assert_eq!(decoded, view);
        assert_eq!(decoded.shared_hash(), snapshot.hash, "{viewer:?}");
        // The once-a-tick encoding gives each seat the same frame.
        for shared in [Some(&snapshot.events[..]), None] {
            let body = EncodedSnapshotBody::new(
                snapshot.tick,
                snapshot.hash,
                snapshot.result,
                &snapshot.fighters,
                snapshot.scoreboard.as_deref(),
                snapshot.roster.as_ref(),
                shared,
            );
            assert_eq!(
                body.encode_for_seat(viewer, 0, 0, &snapshot.events),
                frame,
                "{viewer:?}"
            );
        }
    }
    // A hidden fighter not in its hidden form is refused.
    let mut forged = snapshot.clone().view(Some(1));
    forged.fighters[0].x = 5;
    let frame = ServerMessage::Snapshot(forged).encode();
    assert!(ServerMessage::decode(&frame).is_err());
    let mut forged = snapshot.view(Some(2));
    forged.fighters[0].hidden = true;
    let frame = ServerMessage::Snapshot(forged).encode();
    assert!(ServerMessage::decode(&frame).is_err());
}

#[test]
fn a_tether_to_a_hidden_unit_is_not_sent_to_those_it_hides_from() {
    // The stealthed fighter 0's bond on its teammate 2, and 2's own link
    // on 0 (ADR 0113).
    let layout = arena_map::colosseum().layout;
    let (arena, _) = stealth_snapshot();
    let mut fighters = arena.fighters().to_vec();
    let link = |spell: &str, caster| arena_sim::auras::Aura {
        spell: SpellId::named(spell),
        effect: 0,
        caster,
        remaining_ticks: 90,
        amount: 0,
    };
    fighters[2].auras.apply(link("test_kinbond", 0));
    fighters[0].auras.apply(link("test_shade_pact", 2));
    let arena = Arena::restore(layout, arena.tick(), fighters, None).unwrap();
    let snapshot = Snapshot::capture(&arena, 0, Vec::new(), &[true; 4]);
    let links = |view: &Snapshot, unit: usize| {
        view.fighters[unit]
            .auras
            .0
            .iter()
            .filter(|aura| arena_sim::links::link_of(aura).is_some())
            .count()
    };
    for viewer in [Some(0), Some(1), Some(2), Some(3), None] {
        let view = snapshot.clone().view(viewer);
        // The far enemy sees no tether from the hidden unit; the rest see
        // both.
        let blind = viewer == Some(1);
        assert_eq!(links(&view, 2), usize::from(!blind), "{viewer:?}");
        assert_eq!(links(&view, 0), usize::from(!blind), "{viewer:?}");
        let frame = ServerMessage::Snapshot(view.clone()).encode();
        let Ok(ServerMessage::Snapshot(decoded)) = ServerMessage::decode(&frame) else {
            panic!("{viewer:?} decodes");
        };
        assert_eq!(decoded.shared_hash(), snapshot.hash, "{viewer:?}");
    }
    // A move naming the hidden unit is kept from those it hides from.
    let moved = WireEvent::Transferred {
        actor: 1,
        from: 2,
        to: 0,
        amount: 100,
        kind: WireTransfer::Redirected,
        link: Some(WireSpell::named("test_kinbond")),
    };
    assert!(moved.reveals(1));
    assert!(!moved.reveals(1 << 3));
    // So is a jump to or from it (ADR 0116).
    let jumped = WireEvent::Spread {
        actor: 1,
        from: 2,
        to: 0,
        spell: WireSpell::named("test_fever"),
    };
    assert!(jumped.reveals(1));
    assert!(jumped.reveals(1 << 2));
    assert!(!jumped.reveals(1 << 3));
    // So is a link the hidden unit cast landing, refreshing or ending; its
    // other auras' events and another's links are not.
    let kinbond = WireSpell::named("test_kinbond");
    let landed = |actor, spell| WireEvent::AuraApplied {
        actor,
        target: 2,
        spell,
        effect: 0,
        duration_ticks: 90,
    };
    let ended = |actor, reason| WireEvent::AuraRemoved {
        actor,
        target: 2,
        spell: kinbond,
        effect: 0,
        reason,
    };
    assert!(landed(0, kinbond).reveals(1));
    assert!(ended(0, WireAuraRemoval::Broken).reveals(1));
    assert!(ended(0, WireAuraRemoval::Cancelled).reveals(1));
    assert!(!landed(2, kinbond).reveals(1));
    assert!(!landed(0, WireSpell::named("test_ward")).reveals(1));
    assert!(!landed(0, kinbond).reveals(1 << 3));
}

#[test]
fn a_death_never_lists_an_aura_its_recipient_could_not_see() {
    // ADR 0123: the stealthed fighter 0's bond on its teammate 2 when 2
    // falls (2 itself in plain sight) is a tether to a hidden unit; the far enemy 1 is not sent it,
    // as it was never sent the bond itself. Its other auras and every
    // other recipient's list stay whole.
    let (_, mut snapshot) = stealth_snapshot();
    assert_eq!(snapshot.hidden_from(1), 1);
    let cleared = |actor, spell| WireEvent::AuraCleared {
        actor,
        target: 2,
        spell: WireSpell::named(spell),
        effect: 0,
        remaining_ticks: 60,
    };
    let bond = cleared(0, "test_kinbond");
    let others = [cleared(0, "test_ward"), cleared(3, "blight")];
    assert!(bond.is_valid(&[Class::DEFAULT; 4]));
    assert!(bond.reveals(1));
    assert!(!bond.reveals(1 << 3));
    snapshot.events = std::iter::once(WireEvent::Died {
        actor: 2,
        killer: Some(3),
        source: Some(WireSource::Spell(WireSpell::named("pulse"))),
    })
    .chain([bond])
    .chain(others)
    .map(|event| TickEvent { tick: 1, event })
    .collect();
    for viewer in [Some(0), Some(1), Some(2), Some(3), None] {
        let view = snapshot.clone().view(viewer);
        let sent: Vec<WireEvent> = view.events.iter().map(|item| item.event).collect();
        assert_eq!(sent.contains(&bond), viewer != Some(1), "{viewer:?}");
        assert!(
            others.iter().all(|event| sent.contains(event)),
            "{viewer:?}"
        );
        // What the seat is encoded is what it decodes.
        let body = EncodedSnapshotBody::new(
            snapshot.tick,
            snapshot.hash,
            snapshot.result,
            &snapshot.fighters,
            snapshot.scoreboard.as_deref(),
            snapshot.roster.as_ref(),
            Some(&snapshot.events[..]),
        );
        let Ok(ServerMessage::Snapshot(decoded)) =
            ServerMessage::decode(&body.encode_for_seat(viewer, 0, 0, &snapshot.events))
        else {
            panic!("{viewer:?} decodes");
        };
        assert_eq!(decoded.events, view.events, "{viewer:?}");
    }
    // An aura effect its spell does not leave is refused.
    let forged = WireEvent::AuraCleared {
        actor: 0,
        target: 1,
        spell: WireSpell::named("pulse"),
        effect: 0,
        remaining_ticks: 1,
    };
    assert!(!forged.is_valid(&[Class::DEFAULT; 2]));
    let past = WireEvent::AuraCleared {
        actor: 0,
        target: 2,
        spell: WireSpell::named("blight"),
        effect: 0,
        remaining_ticks: 1,
    };
    assert!(!past.is_valid(&[Class::DEFAULT; 2]));
}

#[test]
fn a_stealthed_fallen_lists_its_cleared_auras_only_to_those_who_saw_it() {
    // ADR 0123: the sim marks each cleared aura with the enemies the fallen
    // was hidden from; they are not sent it, its teammates, the fallen,
    // a near enemy and spectators are.
    let cleared = |concealed_from| ArenaEvent::AuraCleared {
        actor: 2,
        target: 0,
        spell: SpellId::named("blight"),
        effect: 0,
        remaining_ticks: 60,
        concealed_from,
    };
    let wire = WireEvent::AuraCleared {
        actor: 2,
        target: 0,
        spell: WireSpell::named("blight"),
        effect: 0,
        remaining_ticks: 60,
    };
    let hidden = cleared(0b1010);
    for recipient in 0..4 {
        let sent = WireEvent::for_recipient(&hidden, recipient);
        assert_eq!(
            sent,
            (recipient % 2 == 0).then_some(wire),
            "recipient {recipient}"
        );
        assert_eq!(WireEvent::for_recipient(&cleared(0), recipient), Some(wire));
    }
    assert_eq!(WireEvent::for_spectator(&hidden), Some(wire));
    // The world server then encodes per seat rather than one shared list.
    assert!(differs_by_recipient(&[hidden]));
    assert!(!differs_by_recipient(&[cleared(0)]));
    assert!(differs_by_recipient(&[ArenaEvent::Rejected {
        actor: 0,
        reason: arena_sim::arena::Rejection::InvalidTarget,
    }]));
}

#[test]
fn deltas_follow_a_unit_into_and_out_of_hiding() {
    let layout = arena_map::colosseum().layout;
    let (arena, stealthed) = stealth_snapshot();
    // Before: nobody stealthed. After: enemy 1 walks within the radius.
    let mut before = arena.fighters().to_vec();
    before[0].auras = arena_sim::auras::Auras::EMPTY;
    let plain = Arena::restore(layout.clone(), arena.tick(), before, None).unwrap();
    let plain = Snapshot::capture(&plain, 0, Vec::new(), &[true; 4]);
    let mut after = arena.fighters().to_vec();
    after[1].position = Position {
        x: after[0].position.x + 2_000,
        z: after[0].position.z,
    };
    let near = Arena::restore(layout, arena.tick(), after, None).unwrap();
    let near = Snapshot::capture(&near, 0, Vec::new(), &[true; 4]);
    let views = [
        plain.view(Some(1)),
        stealthed.view(Some(1)),
        near.view(Some(1)),
    ];
    assert!(!views[0].fighters[0].hidden);
    assert!(views[1].fighters[0].hidden);
    assert!(!views[2].fighters[0].hidden);
    for pair in views.windows(2) {
        let (delta, _) = delta::SnapshotDelta::from_pair(&pair[0], &pair[1]).expect("a delta");
        assert_ne!(delta.fighters[0].mask & delta::MASK_HIDDEN_FLIP, 0);
        let rebuilt = delta::SnapshotDelta::apply(&pair[0], &delta.encode()).expect("applies");
        assert_eq!(rebuilt, pair[1]);
        assert_eq!(rebuilt.shared_hash(), rebuilt.hash);
    }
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

/// A hidden fighter keeps its build (ADR 0168), as it keeps its class, so
/// every recipient still checks the one shared hash.
#[test]
fn a_hidden_fighters_build_is_sent_and_the_hash_holds() {
    let stats = StatPoints {
        cast_speed: 1,
        crit: 2,
        defense: 3,
        ruin: 0,
    };
    let (arena, _) = stealth_snapshot();
    let mut fighters = arena.fighters().to_vec();
    fighters[0].stats = stats;
    let mut snapshot = Snapshot::capture(&arena, 0, Vec::new(), &[true; 4]);
    snapshot.fighters[0].stats = WireStats(stats);
    snapshot.hash = snapshot.shared_hash();
    assert_eq!(
        snapshot.hash,
        shared_hash(arena.tick(), &fighters, None, None)
    );
    for viewer in [Some(0), Some(1), Some(2), Some(3), None] {
        let view = snapshot.clone().view(viewer);
        assert_eq!(view.fighters[0].hidden, viewer == Some(1));
        assert_eq!(view.fighters[0].stats.0, stats, "{viewer:?}");
        let frame = ServerMessage::Snapshot(view).encode();
        let Ok(ServerMessage::Snapshot(decoded)) = ServerMessage::decode(&frame) else {
            panic!("{viewer:?} decodes");
        };
        assert_eq!(decoded.shared_hash(), snapshot.hash, "{viewer:?}");
    }
}
