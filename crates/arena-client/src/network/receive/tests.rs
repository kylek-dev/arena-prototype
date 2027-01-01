use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{ActorInput, Arena, ArenaCommand, ArenaEvent, Axes, CastAction, Combatant};
use arena_sim::classes::Class;
use arena_sim::spells::SpellId;
use arena_sim::stats::StatPoints;
use bevy::prelude::*;

use crate::active_map::ActiveMap;
use crate::fighters::{binary_angle, fighter_world, world};
use crate::network::receive::{Net, network_receive};
use crate::orbit::{Orbit, SpectatorCamera};
use crate::practice::events::apply_practice_events;
use crate::practice::{Practice, simulate};
use crate::publish::spells::write_spells_json;
use crate::publish::write_cast_ends_json;
use crate::targeting::unit_tags;
use crate::test_rounds::PULSE;
use crate::{network, platform};

/// The user's report of 2026-12-16: Shadeslip at the healing dummy under
/// their Shade Pact showed its cooldown. In a network hub session the
/// slot shows no cooldown and is ready while the free cast is there
/// (ADR 0114), and shows it again once the free cast is spent, which
/// the client tells from the server's events (no ledger on the wire).
#[test]
fn a_free_shadeslip_shows_ready_until_spent_in_a_network_hub() {
    use arena_protocol::{ServerMessage, Snapshot, TickEvent, Welcome, WireEvent};
    use arena_sim::arena::{ActorInput, CastAction, Position};
    let slip = SpellId::named("shadeslip");
    let pact = SpellId::named("shade_pact");
    let dummy = arena_sim::hub::TRAINING_POSTS.len();
    let (post, _) = arena_sim::hub::HEALING_POSTS[0];
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    world
        .change_class(me, arena_sim::classes::Class::Nightblade)
        .unwrap();
    let mut fighters = world.fighters().to_vec();
    fighters[me].position = Position {
        x: post.x,
        z: post.z + 3_000,
    };
    let mut world = Arena::restore_hub(
        world.tick(),
        world.slots().to_vec(),
        fighters,
        world.next_id(),
    )
    .unwrap();
    let order = network::world_order(me, world.fighters().len());
    let local_of = |server: usize| order.iter().position(|&a| a == server).unwrap();
    let mut session = network::Session::default();
    let welcome = ServerMessage::Welcome(Welcome {
        protocol: arena_protocol::PROTOCOL_VERSION,
        actor: me as u8,
        team_size: 0,
        tick: 0,
        tick_rate: 30,
        round_ticks: arena_sim::arena::MAX_ROUND_TICKS,
        preparation_ticks: 0,
        rules: arena_protocol::RULES_VERSION,
        data: arena_protocol::data_version(),
        map: 7,
        spectator: false,
        hub: true,
    })
    .encode();
    let layout = arena_map::colosseum().layout;
    let mut frames = vec![welcome];
    let mut now = 0.0;
    // One server tick, `spell` cast at the dummy (if any), sent.
    let mut step = |world: &mut Arena, session: &mut network::Session, spell: Option<SpellId>| {
        let mut inputs = vec![ActorInput::default(); world.fighters().len()];
        inputs[me].action = spell.map(|spell| CastAction::Cast {
            spell,
            target: Some(dummy),
        });
        let events = world.advance(&inputs);
        let wire: Vec<TickEvent> = events
            .iter()
            .filter_map(|event| WireEvent::for_recipient(event, me))
            .map(|event| TickEvent {
                tick: world.tick(),
                event,
            })
            .collect();
        let connected = vec![true; world.fighters().len()];
        frames
            .push(ServerMessage::Snapshot(Snapshot::capture(world, 0, wire, &connected)).encode());
        now += 1.0 / 30.0;
        session.receive(
            &network::Feed {
                generation: 1,
                frames: std::mem::take(&mut frames),
            },
            now,
            &layout,
        );
    };
    // The bar as the client builds it: the world in local order, the
    // player's spent free casts on its rebuilt fighter.
    let bar = |world: &Arena, session: &network::Session| {
        let slots: Vec<_> = order.iter().map(|&slot| world.slots()[slot]).collect();
        let mut fighters: Vec<Combatant> = order
            .iter()
            .map(|&slot| {
                let mut fighter = world.fighters()[slot].clone();
                fighter.ledger = Default::default();
                fighter.auras.remap_casters(&local_of);
                fighter
            })
            .collect();
        fighters[0].ledger.entries = session.spent_free_casts(world.tick());
        let local = Arena::restore_hub(world.tick(), slots, fighters, world.next_id()).unwrap();
        let mut json = String::from("{");
        write_spells_json(&mut json, &local, Some(local_of(dummy)), 30.0);
        json.push('}');
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        (
            value["shadeslip"]["cooldown"].as_f64().unwrap(),
            value["shadeslip"]["status"].as_str().unwrap().to_owned(),
        )
    };
    // Shadeslip at the dummy with no pact: it cools down.
    step(&mut world, &mut session, Some(slip));
    let (cooldown, status) = bar(&world, &session);
    assert!(cooldown > 0.0);
    assert_eq!(status, "On cooldown");
    // Shade Pact on the dummy: Shadeslip to it is free, so ready.
    step(&mut world, &mut session, Some(pact));
    assert!(world.fighters()[me].cooldown_remaining(slip) > 0);
    assert_eq!(bar(&world, &session), (0.0, "Ready".to_owned()));
    // The free one spent: the cooldown shows again, as the server
    // would refuse the next.
    step(&mut world, &mut session, Some(slip));
    assert!(!world.is_free_cast(me, slip, Some(dummy)));
    let (cooldown, status) = bar(&world, &session);
    assert!(cooldown > 0.0);
    assert_eq!(status, "On cooldown");
}

/// The user, 2026-12-18: "Cooldowns are reset on refresh." The server
/// keeps them, but a page refreshed mid match knew nothing of a free
/// Shadeslip it had spent (ADR 0114: the ledger is in no snapshot), and
/// showed it ready under the pact while the server still held its
/// cooldown. The server now says so as the page joins, and the bar of a
/// page that joins again agrees with the rules on every tick.
#[test]
fn a_refreshed_page_shows_a_spent_free_shadeslip_cooling_down() {
    use arena_protocol::{ServerMessage, Snapshot, Welcome};
    use arena_sim::classes::Class;
    let (slip, pact) = (SpellId::named("shadeslip"), SpellId::named("shade_pact"));
    // The player sits in seat 1; its ally is server actor 3, local 2.
    let (me, ally) = (1, 3);
    let mut classes = [Class::TestMelee; 4];
    classes[me] = Class::Nightblade;
    let layout = arena_map::colosseum().layout;
    let mut server = Arena::seated(layout.clone(), &classes).unwrap();
    let cast = |spell| arena_sim::arena::ArenaCommand::Cast {
        actor: me,
        spell,
        target: Some(ally),
    };
    // Shadeslip on cooldown from before, then a pact and its free one.
    server.step(&[cast(slip)]);
    server.step(&[cast(pact)]);
    server.step(&[cast(slip)]);
    assert!(server.fighters()[me].cooldown_remaining(slip) > 0);
    assert!(!server.is_free_cast(me, slip, Some(ally)), "spent");

    // The refreshed page: a session that has seen nothing.
    let mut session = network::Session::default();
    let order = network::seat_order(me, 4);
    let local = |actor: usize| order.iter().position(|&a| a == actor).unwrap();
    let mut frames = vec![
        ServerMessage::Welcome(Welcome {
            protocol: arena_protocol::PROTOCOL_VERSION,
            actor: me as u8,
            team_size: 2,
            tick: server.tick(),
            tick_rate: 30,
            round_ticks: arena_sim::arena::MAX_ROUND_TICKS,
            preparation_ticks: 0,
            rules: arena_protocol::RULES_VERSION,
            data: arena_protocol::data_version(),
            map: ActiveMap::default().id(),
            spectator: false,
            hub: false,
        })
        .encode(),
        ServerMessage::free_casts_spent(&server.fighters()[me], &[])
            .expect("one to tell of")
            .encode(),
    ];
    let pacted = |server: &Arena| {
        server.fighters()[ally]
            .auras
            .iter()
            .any(|aura| aura.spell == pact && aura.remaining_ticks > 0)
    };
    let mut ticks = 0;
    while pacted(&server) {
        let snapshot = Snapshot::capture(&server, 0, Vec::new(), &[true; 4]).view(Some(me));
        frames.push(ServerMessage::Snapshot(snapshot).encode());
        session.receive(
            &network::Feed {
                generation: 1,
                frames: std::mem::take(&mut frames),
            },
            f64::from(ticks) / 30.0,
            &layout,
        );
        // The bar as the client builds it: the match in local order,
        // the spent free casts on the player's rebuilt fighter.
        let mut fighters: Vec<Combatant> = order
            .iter()
            .map(|&actor| {
                let mut fighter = server.fighters()[actor].clone();
                fighter.ledger = Default::default();
                fighter.engaged = None;
                fighter.auras.remap_casters(&local);
                fighter
            })
            .collect();
        fighters[0].ledger.entries = session.spent_free_casts(server.tick());
        let shown = Arena::restore(layout.clone(), server.tick(), fighters, None).unwrap();
        assert!(
            !shown.is_free_cast(0, slip, Some(local(ally))),
            "tick {ticks}: shown free, held by the server"
        );
        let mut json = String::from("{");
        write_spells_json(&mut json, &shown, Some(local(ally)), 30.0);
        json.push('}');
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(value["shadeslip"]["cooldown"].as_f64().unwrap() > 0.0);
        assert_eq!(value["shadeslip"]["status"], "On cooldown", "tick {ticks}");
        server.step(&[]);
        ticks += 1;
    }
    assert!(ticks > 100, "the pact ran on: {ticks}");
}

#[test]
fn network_matches_show_the_servers_state_from_this_seat_and_send_only_intent() {
    use arena_protocol::{ClientMessage, ServerMessage, Snapshot, Welcome};
    let _alone = platform::NETWORK_TESTS.lock();
    let mut app = App::new();
    app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
        .init_resource::<Net>()
        .init_resource::<Orbit>()
        .init_resource::<SpectatorCamera>()
        .init_resource::<ActiveMap>()
        .insert_resource(Time::<Real>::default())
        .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64))
        .add_systems(PreUpdate, network_receive)
        .add_systems(FixedUpdate, simulate);
    let sent = || std::mem::take(&mut *platform::SENT.lock().unwrap());
    sent();
    let feed = |frames| {
        *platform::NETWORK.lock().unwrap() = Some(network::Feed {
            generation: 1,
            frames,
        });
    };
    // The runtime greets the server itself; the engine sends nothing
    // until it is welcomed.
    feed(vec![]);
    app.world_mut().run_schedule(PreUpdate);
    assert!(sent().is_empty());
    // The server's 1v1, seen from seat 1, while seat 0 walks.
    let mut server = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    let mut frames = vec![
        ServerMessage::Welcome(Welcome {
            protocol: arena_protocol::PROTOCOL_VERSION,
            actor: 1,
            team_size: 1,
            tick: 0,
            tick_rate: 30,
            round_ticks: arena_sim::arena::MAX_ROUND_TICKS,
            preparation_ticks: 0,
            rules: arena_protocol::RULES_VERSION,
            data: arena_protocol::data_version(),
            map: ActiveMap::default().id(),
            spectator: false,
            hub: false,
        })
        .encode(),
    ];
    let mut history = Vec::new();
    for _ in 0..6 {
        server.step(&[ArenaCommand::Move {
            actor: 0,
            x: 0,
            z: -1000,
        }]);
        history.push(server.clone());
        frames.push(
            ServerMessage::Snapshot(Snapshot::capture(&server, 0, vec![], &[false, true])).encode(),
        );
    }
    feed(frames);
    app.world_mut().run_schedule(PreUpdate);
    {
        let practice = app.world().resource::<Practice>();
        // The view trails the newest tick (6) by three ticks.
        let shown = &history[2];
        assert_eq!(practice.arena.tick(), 3);
        assert_eq!(
            practice.arena.fighters()[0],
            shown.fighters()[1],
            "local 0 is seat 1"
        );
        assert_eq!(practice.arena.fighters()[1], shown.fighters()[0]);
        assert_eq!(practice.connected, Some(vec![true, false]));
        assert_eq!(
            practice.remote.as_ref().unwrap()[1],
            fighter_world(&shown.fighters()[0])
        );
    }
    // Attacking the selected enemy sends intent naming server actor 0
    // and never advances the rules locally.
    {
        let mut practice = app.world_mut().resource_mut::<Practice>();
        practice.selected = Some(1);
        practice.cast = Some(SpellId::named(PULSE));
    }
    app.world_mut().run_schedule(FixedUpdate);
    let inputs: Vec<_> = sent()
        .iter()
        .filter_map(|frame| match ClientMessage::decode(frame) {
            Ok(ClientMessage::Input(input)) => Some(input),
            _ => None,
        })
        .collect();
    let [input] = inputs[..] else {
        panic!("expected one input, got {inputs:?}");
    };
    assert_eq!(
        (input.seq, input.action),
        (1, arena_protocol::InputFrame::pulse(0))
    );
    assert_eq!(app.world().resource::<Practice>().arena.tick(), 3);
    assert!(platform::NETWORK_STATUS.lock().unwrap().is_some());
    // A step behind its target turns this player (ADR 0106): the heading
    // and the camera take the server's turn, and so does the next input.
    app.world_mut().resource_mut::<Practice>().facing = 0.3;
    app.world_mut().resource_mut::<Orbit>().yaw = 0.3;
    server.step(&[]);
    let turned = server.fighters()[1].facing;
    feed(vec![
        ServerMessage::Snapshot(Snapshot::capture(
            &server,
            1,
            vec![arena_protocol::TickEvent {
                tick: server.tick() - 1,
                event: arena_protocol::WireEvent::Displaced {
                    actor: 1,
                    target: 1,
                    spell: arena_protocol::WireSpell::named("test_shadestep"),
                    kind: arena_protocol::WireDisplacement::Teleport,
                    from: [0, 0],
                    to: [0, 1_500],
                },
            }],
            &[false, true],
        ))
        .encode(),
    ]);
    app.world_mut().run_schedule(PreUpdate);
    let heading = network::yaw(turned);
    assert!((app.world().resource::<Practice>().facing - heading).abs() < 1e-6);
    assert!((app.world().resource::<Orbit>().yaw - heading).abs() < 1e-6);
    app.world_mut().run_schedule(FixedUpdate);
    let facings: Vec<_> = sent()
        .iter()
        .filter_map(|frame| match ClientMessage::decode(frame) {
            Ok(ClientMessage::Input(input)) => Some(input.facing),
            _ => None,
        })
        .collect();
    assert_eq!(facings.last(), Some(&turned), "{facings:?}");
    // When the runtime ends the match, a fresh local practice round starts.
    *platform::NETWORK.lock().unwrap() = None;
    app.world_mut().run_schedule(PreUpdate);
    let practice = app.world().resource::<Practice>();
    assert!(app.world().resource::<Net>().session.is_none());
    assert_eq!(
        (
            practice.arena.tick(),
            practice.remote.is_none(),
            practice.scoreboard.is_none()
        ),
        (0, true, true)
    );
}

#[test]
fn a_step_behind_the_target_keeps_the_player_facing_it() {
    // Shadeslip lands behind the target facing it (ADR 0106). The
    // player's heading takes the turn, so the next tick's input (which
    // carries that heading) leaves the Nightblade facing the target.
    let mut practice = Practice::playing(
        &arena_map::colosseum(),
        1,
        Class::Nightblade,
        StatPoints::NONE,
    );
    assert_eq!(practice.player_class, Class::Nightblade);
    let shadeslip = SpellId::named("shadeslip");
    assert!(shadeslip.teleport_faces_target());
    assert!(!SpellId::named("test_blink").teleport_faces_target());
    let toward = |practice: &Practice| {
        let (me, it) = (&practice.arena.fighters()[0], &practice.arena.fighters()[1]);
        let forward = Quat::from_rotation_y(network::yaw(me.facing)) * Vec3::NEG_Z;
        let toward = (world(it.position) - world(me.position)).normalize();
        forward.dot(toward)
    };
    let step = |practice: &mut Practice, action| {
        let input = ActorInput {
            movement: Some(Axes { x: 0, z: 0 }),
            facing: Some(binary_angle(practice.facing)),
            action,
            ..default()
        };
        let events = practice.arena.advance(&[input]);
        apply_practice_events(practice, events);
    };
    // Walk into range of the target.
    let gap = |practice: &Practice| {
        let fighters = practice.arena.fighters();
        fighters[0].position.distance_squared(fighters[1].position)
    };
    while gap(&practice) > 20_000i64.pow(2) && practice.arena.tick() < 1_200 {
        let input = ActorInput {
            movement: Some(Axes { x: 0, z: -1_000 }),
            facing: Some(binary_angle(practice.facing)),
            ..default()
        };
        practice.arena.advance(&[input]);
    }
    assert!(gap(&practice) <= 20_000i64.pow(2), "in range");
    // Turned away from the target.
    practice.facing += std::f32::consts::PI;
    step(&mut practice, None);
    assert!(toward(&practice) < -0.9, "{}", toward(&practice));
    step(
        &mut practice,
        Some(CastAction::Cast {
            spell: shadeslip,
            target: Some(1),
        }),
    );
    assert!(toward(&practice) > 0.99, "turned: {}", toward(&practice));
    let heading = practice.turned.expect("the camera follows the turn");
    assert!((heading - practice.facing).abs() < 1e-6);
    step(&mut practice, None);
    assert!(toward(&practice) > 0.99, "kept: {}", toward(&practice));
}

#[test]
fn every_units_cast_endings_reach_the_page_and_only_the_players_set_feedback() {
    use arena_sim::arena::InterruptReason;
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    let feedback = practice.feedback;
    apply_practice_events(
        &mut practice,
        vec![
            ArenaEvent::CastStarted {
                actor: 1,
                spell: SpellId::named("rift_bolt"),
                target: Some(0),
                duration_ticks: 45,
            },
            ArenaEvent::CastCompleted {
                actor: 1,
                spell: SpellId::named("rift_bolt"),
                target: Some(0),
            },
            // An instant interrupt reports CastCompleted: no cast bar.
            ArenaEvent::CastCompleted {
                actor: 0,
                spell: SpellId::named("quell"),
                target: Some(3),
            },
            ArenaEvent::CastInterrupted {
                actor: 3,
                spell: SpellId::named("mend"),
                reason: InterruptReason::Interrupted,
                by: Some(arena_sim::arena::Interrupter {
                    actor: 0,
                    spell: SpellId::named("quell"),
                    lockout_ticks: SpellId::named("quell").spell().interrupt_lockout_ticks(),
                }),
            },
            ArenaEvent::CastInterrupted {
                actor: 2,
                spell: SpellId::named("rift_bolt"),
                reason: InterruptReason::Moved,
                by: None,
            },
        ],
    );
    // Another unit's interrupt is not the player's feedback.
    assert_eq!(practice.feedback, feedback);
    let mut json = String::new();
    write_cast_ends_json(&mut json, &practice.cast_ends, &unit_tags(&practice.arena));
    assert_eq!(
        json,
        concat!(
            r#"{"id":1,"actor":1,"spell":"rift_bolt","outcome":"completed"},"#,
            r#"{"id":2,"actor":3,"spell":"mend","outcome":"interrupted"},"#,
            r#"{"id":3,"actor":2,"spell":"rift_bolt","outcome":"cancelled"}"#,
        )
    );
    apply_practice_events(
        &mut practice,
        vec![ArenaEvent::CastInterrupted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            reason: InterruptReason::Moved,
            by: None,
        }],
    );
    assert_eq!(practice.feedback, "Cast cancelled by movement");
    // A vacant world slot has no tag and no ending on the page.
    json.clear();
    write_cast_ends_json(
        &mut json,
        &practice.cast_ends,
        &["Player".to_owned(), String::new()],
    );
    assert_eq!(
        json,
        r#"{"id":4,"actor":0,"spell":"rift_bolt","outcome":"cancelled"}"#
    );
}
