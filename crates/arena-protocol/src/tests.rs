use super::*;
use arena_sim::arena::ArenaCommand;
use arena_sim::data::MAX_FIXTURE_KIT_ABILITIES;
use arena_sim::stats::StatPoints;

mod events;
mod frames;
mod identity;
mod input;
mod layout;
mod snapshots;
mod walls;
use events::*;
mod privacy;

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
            turn: u16::MAX,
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

/// A 1v1 snapshot frame carrying exactly the event encoded as `event`
/// (bytes), at tick 1: the frame of a snapshot without events, with its
/// empty event list replaced.
/// The varint of the first spell index the data does not define: one byte
/// below 128 spells, two from there (ADR 0093's varint `WireSpell`).
fn past_every_spell() -> Vec<u8> {
    postcard::to_allocvec(&u32::try_from(SpellId::count()).unwrap()).unwrap()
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

/// What the class redesign's rules (ADR 0231) put on the wire, decoded as
/// the rules sent it: a delayed curse's end, the further hit of a spending
/// cast, counters and stances among the auras.
#[test]
fn the_class_redesigns_rules_cross_the_wire() {
    let layout = arena_map::colosseum().layout;
    let mut arena = Arena::seated(layout.clone(), &[Class::TestMelee; 2]).unwrap();
    let mut fighters = arena.fighters().to_vec();
    fighters[1].position = Position {
        x: fighters[0].position.x + 1_500,
        z: fighters[0].position.z,
    };
    fighters[0].resources.as_mut_slice().fill(50);
    arena = Arena::restore(layout, 0, fighters, None).unwrap();
    arena.set_auto_attacks(false);
    let casts = [
        ("test_knell", 1),
        ("test_maw", 1),
        ("test_pike", 1),
        ("test_cut", 1),
        ("test_boneward", 0),
        ("test_rot", 1),
    ];
    let mut hits = Vec::new();
    for tick in 0..600u32 {
        let command = (tick % 50 == 0)
            .then(|| casts.get(tick as usize / 50))
            .flatten()
            .map(|&(key, target)| ArenaCommand::Cast {
                actor: 0,
                spell: SpellId::named(key),
                target: Some(target),
            });
        let events: Vec<TickEvent> = arena
            .step(command.as_slice())
            .iter()
            .filter_map(WireEvent::for_spectator)
            .map(|event| TickEvent {
                tick: u64::from(tick),
                event,
            })
            .collect();
        hits.extend(events.iter().filter_map(|item| match item.event {
            WireEvent::Hit { source, .. } => Some(source),
            _ => None,
        }));
        let sent = ServerMessage::Snapshot(Snapshot::capture(&arena, 0, events, &[true, true]));
        assert_eq!(ServerMessage::decode(&sent.encode()), Ok(sent), "{tick}");
    }
    for source in [
        WireSource::Periodic(WireSpell::named("test_knell")),
        WireSource::Spell(WireSpell::named("test_maw")),
    ] {
        assert!(hits.contains(&source), "{source:?}");
    }
    let held = arena.fighters()[0].auras.iter();
    assert!(held.count() >= 2, "a stance and counters");
}
