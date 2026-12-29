//! Hub worlds: slots, their holders, deltas and free casts across snapshots.
use arena_protocol::{ClientMessage, Handle, InputFrame, ServerMessage, Snapshot, Tags};
use arena_sim::arena::{ActorInput, Arena, Axes, Combatant, Occupant};
use arena_sim::spells::SpellId;
use bevy::prelude::*;

use crate::network::seats::world_order;
use crate::network::tests::{
    feed, hub_tick, hub_welcome, layout, nightblade_hub, snapshot, styled, world_snapshot,
};
use crate::network::view::place;
use crate::network::{Phase, Session};

fn member(arena: &Arena, slot: usize, name: &str) -> Vec<u8> {
    ServerMessage::Member(Box::new(arena_protocol::Member {
        id: arena.slots()[slot].id,
        handle: Handle::new(name, 1),
        tags: Tags::default(),
        appearance: None,
        cosmetics: styled(name),
    }))
    .encode()
}

#[test]
fn a_hub_world_puts_this_player_first_and_relays_who_holds_each_slot() {
    let mut world = Arena::hub();
    let first = world.join().unwrap();
    let me = world.join().unwrap();
    world.advance(&[]);
    let mut session = Session::default();
    session.receive(
        &feed(
            1,
            vec![
                hub_welcome(me as u8),
                member(&world, first, "Ann"),
                member(&world, me, "Bo"),
                world_snapshot(&world, 0),
            ],
        ),
        0.0,
        &layout(),
    );
    assert!(session.is_hub() && session.peopled());
    assert_eq!(session.phase, Phase::Playing);
    assert_eq!(session.stats.hash_mismatches, 0);
    let view = session.view(0.0, 0.0).unwrap();
    let (slots, _) = view.world.as_ref().unwrap();
    // Local 0 is this player; the rest follow in slot order.
    assert_eq!(slots[0].id, world.slots()[me].id);
    assert_eq!(world_order(me, world.fighters().len())[0], me);
    assert_eq!(view.fighters[0], world.fighters()[me]);
    // Handles follow the local order; training enemies have none.
    let handles = session.handles();
    assert_eq!(handles[0], Handle::new("Bo", 1));
    let ann = world_order(me, world.fighters().len())
        .iter()
        .position(|&slot| slot == first)
        .unwrap();
    assert_eq!(handles[ann], Handle::new("Ann", 1));
    assert_eq!(handles[1], None, "a training enemy");
    // So do display names, titles and glows (ADR 0151); a training enemy
    // has none.
    let cosmetics = session.cosmetics();
    assert_eq!(cosmetics[0], styled("Bo"));
    assert_eq!(cosmetics[ann], styled("Ann"));
    assert_eq!(cosmetics[1], arena_protocol::Cosmetics::default());
    // Someone leaving: their entry goes.
    session.receive(
        &feed(
            1,
            vec![
                ServerMessage::MemberLeft {
                    id: world.slots()[first].id,
                }
                .encode(),
            ],
        ),
        0.0,
        &layout(),
    );
    assert_eq!(session.handles()[ann], None);
    assert_eq!(
        session.cosmetics()[ann],
        arena_protocol::Cosmetics::default()
    );
}

#[test]
fn a_hub_world_predicts_movement_and_casts_at_local_targets() {
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    world.advance(&[]);
    let mut session = Session::default();
    session.receive(
        &feed(1, vec![hub_welcome(me as u8), world_snapshot(&world, 0)]),
        0.0,
        &layout(),
    );
    // Walking is predicted at once.
    let before = session.predicted().unwrap().position;
    session.input([1_000, 0], 0, false, None, 0.1).unwrap();
    assert_ne!(session.predicted().unwrap().position, before);
    // A cast at local 1 (the first training enemy, slot 0) names slot 0.
    let frame = session.input([0, 0], 0, false, Some(1), 0.2).unwrap();
    let Ok(ClientMessage::Input(input)) = ClientMessage::decode(&frame) else {
        panic!("an input");
    };
    assert_eq!(input.action, InputFrame::pulse(0));
}

#[test]
fn a_reused_slot_is_drawn_where_its_new_holder_stands() {
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    let other = world.join().unwrap();
    world.advance(&[]);
    let mut session = Session::default();
    session.receive(
        &feed(1, vec![hub_welcome(me as u8), world_snapshot(&world, 0)]),
        0.0,
        &layout(),
    );
    // The other player walks away, leaves, and a newcomer takes the slot.
    let mut fighters = world.fighters().to_vec();
    fighters[other].position.x += 20_000;
    let moved = Arena::restore_hub(
        world.tick(),
        world.slots().to_vec(),
        fighters,
        world.next_id(),
    )
    .unwrap();
    session.receive(&feed(1, vec![world_snapshot(&moved, 0)]), 0.0, &layout());
    let mut world = moved;
    world.leave(other).unwrap();
    assert_eq!(world.join(), Some(other));
    world.advance(&[]);
    world.advance(&[]);
    session.receive(&feed(1, vec![world_snapshot(&world, 0)]), 1.0, &layout());
    let local = world_order(me, world.fighters().len())
        .iter()
        .position(|&slot| slot == other)
        .unwrap();
    // Halfway between the two snapshots, the newcomer is not drawn gliding
    // from where the leaver stood.
    for _ in 0..5 {
        if let Some(view) = session.view(0.02, 1.0) {
            let at = view.positions[local];
            let home = place(&world.fighters()[other]);
            if view.world.as_ref().unwrap().0[local].id == world.slots()[other].id {
                assert!(at.distance(home) < 0.01, "{at:?} vs {home:?}");
            }
        }
    }
}

/// The user's report of 2026-12-16: healing dummies showed "Disconnected"
/// and the latency "…". A hub player sits past the eight practice posts;
/// its round trip is measured and reported with its seat, and only a
/// player is ever unattached.
#[test]
fn a_hub_player_measures_its_round_trip_and_posts_are_never_disconnected() {
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    world.advance(&[]);
    assert!(me >= arena_sim::hub::POSTS, "a player sits past the posts");
    // The server marks only attached players connected.
    let mut connected = vec![false; world.fighters().len()];
    connected[me] = true;
    let mut session = Session::default();
    session.receive(
        &feed(
            1,
            vec![
                hub_welcome(me as u8),
                snapshot(&world, 0, Vec::new(), &connected),
            ],
        ),
        0.0,
        &layout(),
    );
    let frame = session.ping(0.0).expect("a hub player pings");
    let Ok(ClientMessage::Ping { nonce }) = ClientMessage::decode(&frame) else {
        panic!("a ping");
    };
    session.receive(
        &feed(1, vec![ServerMessage::Pong { nonce }.encode()]),
        0.02,
        &layout(),
    );
    let status: serde_json::Value = serde_json::from_str(&session.status_json()).unwrap();
    assert_eq!(status["seat"].as_u64(), Some(me as u64));
    assert!(
        (status["rttMs"].as_f64().unwrap() - 20.0).abs() < 0.5,
        "{status}"
    );
    let newest = session.snapshots.back().unwrap();
    let (slots, _) = newest.world.as_ref().unwrap();
    let mut posts = 0;
    for (local, slot) in slots.iter().enumerate() {
        if slot.occupant == Occupant::Player {
            continue;
        }
        posts += usize::from(slot.occupant != Occupant::Vacant);
        assert!(newest.connected[local], "{local}: {:?}", slot.occupant);
    }
    assert_eq!(posts, arena_sim::hub::POSTS);
    // A player whose socket is gone still shows as such.
    let other = world.join().unwrap();
    world.advance(&[]);
    let mut connected = vec![false; world.fighters().len()];
    connected[me] = true;
    session.receive(
        &feed(1, vec![snapshot(&world, 0, Vec::new(), &connected)]),
        0.05,
        &layout(),
    );
    let newest = session.snapshots.back().unwrap();
    let (slots, _) = newest.world.as_ref().unwrap();
    let local = slots
        .iter()
        .position(|slot| slot.id == world.slots()[other].id)
        .unwrap();
    assert!(!newest.connected[local]);
}

/// The tank dummy's blows carry no weapon, and a snapshot with one was
/// refused whole: every later delta built on it, so a hub world stood
/// still for up to a keyframe on each beat (the user's report of
/// 2026-12-21: the cast bar froze beside it). Every tick arrives, and the
/// cast runs down through the blows.
#[test]
fn casting_beside_the_tank_dummy_loses_no_snapshot() {
    use arena_sim::classes::Class;
    let bolt = SpellId::named("rift_bolt");
    let tank = arena_sim::hub::POSTS - 1;
    let (post, _) = arena_sim::hub::TANK_POSTS[0];
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    if world.fighters()[me].class != Class::Test {
        world.change_class(me, Class::Test).unwrap();
    }
    let mut fighters = world.fighters().to_vec();
    fighters[me].position = arena_sim::arena::Position {
        x: post.x,
        z: post.z + 2_000,
    };
    let mut world = Arena::restore_hub(
        world.tick(),
        world.slots().to_vec(),
        fighters,
        world.next_id(),
    )
    .unwrap();
    let mut session = Session::default();
    session.receive(
        &feed(1, vec![hub_welcome(me as u8), world_snapshot(&world, 0)]),
        0.0,
        &layout(),
    );
    let hub = &arena_sim::data::CombatData::embedded().rules().hub;
    let full = world.fighters()[me].health;
    let before = session.stats.snapshots;
    let ticks = u64::from(hub.tank_dummy_swing_ticks()) * 3;
    let mut casting = 0;
    for _ in 0..ticks {
        let idle = world.fighters()[me].active_cast.is_none();
        hub_tick(&mut world, &mut session, me, idle.then_some((bolt, tank)));
        let shown = session.snapshots.back().unwrap();
        assert_eq!(shown.tick, world.tick(), "the newest tick arrived");
        assert_eq!(
            shown.fighters[0]
                .active_cast
                .map(|cast| cast.remaining_ticks),
            world.fighters()[me]
                .active_cast
                .map(|cast| cast.remaining_ticks)
        );
        casting += u64::from(shown.fighters[0].active_cast.is_some());
    }
    // Two casts, until its mana is gone: past the second blow.
    assert!(
        casting > u64::from(hub.tank_dummy_swing_ticks()),
        "it cast through a blow: {casting}"
    );
    assert!(world.fighters()[me].health < full, "and was struck");
    assert_eq!(session.stats.snapshots, before + ticks);
    assert_eq!(session.stats.hash_mismatches, 0);
}

/// Whether the client, with its record of spent free casts on its rebuilt
/// fighter, takes `spell` at the dummy as free now.
fn free_for_client(
    world: &Arena,
    session: &Session,
    me: usize,
    spell: SpellId,
    dummy: usize,
) -> bool {
    let order = world_order(me, world.fighters().len());
    let local = |server: usize| order.iter().position(|&a| a == server).unwrap();
    let slots: Vec<_> = order.iter().map(|&slot| world.slots()[slot]).collect();
    let mut fighters: Vec<Combatant> = order
        .iter()
        .map(|&slot| {
            let mut fighter = world.fighters()[slot].clone();
            fighter.ledger = Default::default();
            fighter.auras.remap_casters(&local);
            fighter
        })
        .collect();
    fighters[0].ledger.entries = session.spent_free_casts(world.tick());
    Arena::restore_hub(world.tick(), slots, fighters, world.next_id())
        .unwrap()
        .is_free_cast(0, spell, Some(local(dummy)))
}

/// ADR 0114 amended 2026-12-16: a free Shadeslip while Shadeslip is ready
/// leaves its cooldown at 0, and the client still records it spent; a
/// fresh pact makes it free again; a new Welcome or connection forgets the
/// record.
#[test]
fn a_ready_free_cast_is_recorded_spent_until_a_fresh_pact_or_a_new_connection() {
    let slip = SpellId::named("shadeslip");
    let pact = SpellId::named("shade_pact");
    let (mut world, me, dummy, mut session) = nightblade_hub();
    hub_tick(&mut world, &mut session, me, Some((pact, dummy)));
    assert!(free_for_client(&world, &session, me, slip, dummy));
    hub_tick(&mut world, &mut session, me, Some((slip, dummy)));
    assert_eq!(
        world.fighters()[me].cooldown_remaining(slip),
        0,
        "free: not started"
    );
    assert_eq!(session.spent_free_casts(world.tick()).len(), 1);
    assert!(!world.is_free_cast(me, slip, Some(dummy)));
    assert!(!free_for_client(&world, &session, me, slip, dummy), "spent");
    // A fresh pact (its cooldown cleared for the test) is free again.
    for _ in 0..45 {
        hub_tick(&mut world, &mut session, me, None);
    }
    let mut fighters = world.fighters().to_vec();
    fighters[me].cooldowns[pact.index()] = 0;
    world = Arena::restore_hub(
        world.tick(),
        world.slots().to_vec(),
        fighters,
        world.next_id(),
    )
    .unwrap();
    hub_tick(&mut world, &mut session, me, Some((pact, dummy)));
    assert!(world.is_free_cast(me, slip, Some(dummy)));
    assert!(
        free_for_client(&world, &session, me, slip, dummy),
        "a fresh pact"
    );
    // Spent again, then a Welcome forgets the record, as does a new socket.
    hub_tick(&mut world, &mut session, me, Some((slip, dummy)));
    assert!(!session.spent_free_casts(world.tick()).is_empty());
    session.receive(&feed(1, vec![hub_welcome(me as u8)]), 10.0, &layout());
    assert!(session.spent_free_casts(world.tick()).is_empty());
    let (mut world, me, dummy, mut session) = nightblade_hub();
    hub_tick(&mut world, &mut session, me, Some((pact, dummy)));
    hub_tick(&mut world, &mut session, me, Some((slip, dummy)));
    assert!(!session.spent_free_casts(world.tick()).is_empty());
    session.receive(&feed(2, vec![]), 10.0, &layout());
    assert!(session.spent_free_casts(world.tick()).is_empty());
}

/// Without the snapshot of the tick before, the evidence is not certain:
/// nothing is recorded (the fresh-eyes review of 2026-12-16).
#[test]
fn a_free_cast_seen_across_a_gap_is_not_recorded() {
    let slip = SpellId::named("shadeslip");
    let pact = SpellId::named("shade_pact");
    let (mut world, me, dummy, mut session) = nightblade_hub();
    hub_tick(&mut world, &mut session, me, Some((pact, dummy)));
    // A tick the client never hears of.
    world.advance(&[]);
    hub_tick(&mut world, &mut session, me, Some((slip, dummy)));
    assert_eq!(world.fighters()[me].cooldown_remaining(slip), 0);
    assert!(session.spent_free_casts(world.tick()).is_empty());
}

#[test]
fn world_deltas_apply_to_the_last_snapshot_and_wait_for_a_full_one_otherwise() {
    use arena_protocol::delta::SnapshotDelta;
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    world.advance(&[]);
    let first = Snapshot::capture(&world, 0, Vec::new(), &[true; 16]);
    let mut session = Session::default();
    session.receive(
        &feed(
            1,
            vec![
                hub_welcome(me as u8),
                ServerMessage::Snapshot(first.clone()).encode(),
            ],
        ),
        0.0,
        &layout(),
    );
    let mut inputs = vec![ActorInput::default(); world.fighters().len()];
    inputs[me].movement = Some(Axes { x: 1_000, z: 0 });
    world.advance(&inputs);
    let second = Snapshot::capture(&world, 1, Vec::new(), &[true; 16]);
    let (delta, _) = SnapshotDelta::from_pair(&first, &second).unwrap();
    let frame = |base: u64, body: Vec<u8>| {
        ServerMessage::WorldDelta(Box::new(arena_protocol::WorldDelta { base, body })).encode()
    };
    session.receive(
        &feed(1, vec![frame(first.tick, delta.encode())]),
        0.1,
        &layout(),
    );
    assert_eq!(session.stats.skipped_deltas, 0);
    assert_eq!(session.stats.hash_mismatches, 0);
    assert_eq!(session.snapshots.back().unwrap().tick, second.tick);
    // A delta whose base this client never had waits for a full one.
    session.receive(
        &feed(1, vec![frame(first.tick, delta.encode())]),
        0.2,
        &layout(),
    );
    assert_eq!(session.stats.skipped_deltas, 1);
}
