use super::*;
use arena_protocol::{Handle, WireAction, WireOccupant};

/// The first player's slot: after the training enemies and the healing
/// dummies (ADR 0075 amended 2026-12-15).
const FIRST_PLAYER: usize = arena_sim::hub::POSTS;

/// Every snapshot in full, so tests read each tick's alone; deltas have
/// tests of their own.
const LIMITS: WorldLimits = WorldLimits {
    queue: 32,
    grace: 5,
    idle: 20,
    keyframe_every: 1,
    class_cooldown: 6,
    look_cooldown: 4,
    stats_cooldown: 5,
};

fn world() -> World {
    World::new(0xAB, Arc::default(), None, LIMITS, Arc::default())
}

fn sent(out: &[Out], to: ConnId) -> Vec<ServerMessage> {
    out.iter()
        .filter_map(|out| match out {
            Out::Send { conn, message } if *conn == to => Some(message.clone()),
            _ => None,
        })
        .collect()
}

fn closed(out: &[Out], to: ConnId) -> Option<Option<ErrorCode>> {
    out.iter().find_map(|out| match out {
        Out::Close { conn, error } if *conn == to => Some(*error),
        _ => None,
    })
}

/// `player` joins as the test class: these tests play its kit (Pulse, Rift
/// Bolt and its test spells), an explicit setup the server never offers a
/// player (slice 4.1). A join naming no class plays the player default
/// (`an_arrival_naming_no_class_plays_the_player_default`).
fn join(world: &mut World, player: u64, conn: ConnId) -> Vec<Out> {
    world.attach(
        player,
        conn,
        Handle::new("Rook", player as u16),
        Tags::default(),
        None,
        Some(arena_sim::classes::Class::DEFAULT),
    )
}

fn snapshot_for(out: &[Out], to: ConnId) -> Snapshot {
    sent(out, to)
        .into_iter()
        .rev()
        .find_map(|message| match message {
            ServerMessage::Snapshot(snapshot) => Some(snapshot),
            _ => None,
        })
        .expect("a snapshot")
}

fn member_ids(messages: &[ServerMessage]) -> Vec<u32> {
    messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::Member(member) => Some(member.id),
            _ => None,
        })
        .collect()
}

fn input(seq: u32, x: i16) -> InputFrame {
    InputFrame {
        seq,
        movement: [x, 0],
        facing: 0,
        jump: false,
        action: WireAction::None,
        view_tick: 0,
        cast_buffer: 0,
        target: None,
        cancel_aura: None,
    }
}

#[test]
fn arrivals_are_welcomed_into_a_slot_and_hear_who_is_there() {
    let mut world = world();
    let out = join(&mut world, 1, 10);
    let messages = sent(&out, 10);
    let ServerMessage::Welcome(welcome) = &messages[0] else {
        panic!("welcome first: {messages:?}");
    };
    assert!(welcome.hub && !welcome.spectator);
    assert_eq!(usize::from(welcome.actor), FIRST_PLAYER);
    assert_eq!(welcome.team_size, 0);
    let first_id = world.arena().slots()[FIRST_PLAYER].id;
    assert_eq!(member_ids(&messages), vec![first_id]);
    let snapshot = snapshot_for(&out, 10);
    assert!(snapshot.hub_arena().is_some());
    assert_eq!(
        snapshot.hash,
        arena_protocol::shared_state_hash(world.arena())
    );

    // The second arrival: the first hears of them, they hear of both.
    let out = join(&mut world, 2, 20);
    let second_id = world.arena().slots()[FIRST_PLAYER + 1].id;
    assert_eq!(member_ids(&sent(&out, 10)), vec![second_id]);
    assert_eq!(member_ids(&sent(&out, 20)), vec![first_id, second_id]);
    assert_eq!(world.report().players, vec![1, 2]);
    assert_eq!(world.report().instance, "00000000000000ab");
}

#[test]
fn a_full_world_turns_arrivals_away() {
    let mut world = world();
    for player in 0..HUB_PLAYER_CAP as u64 {
        assert!(closed(&join(&mut world, player, player), player).is_none());
    }
    let out = join(&mut world, 99, 99);
    assert_eq!(closed(&out, 99), Some(Some(ErrorCode::MatchFull)));
}

#[test]
fn a_reconnect_takes_the_same_place_back_and_replaces_the_old_connection() {
    let mut world = world();
    join(&mut world, 1, 10);
    let slot = world.players[0].slot;
    world.receive(10, input(1, 1_000));
    world.tick();
    let out = join(&mut world, 1, 11);
    assert_eq!(closed(&out, 10), Some(Some(ErrorCode::Replaced)));
    let ServerMessage::Welcome(welcome) = &sent(&out, 11)[0] else {
        panic!("welcome");
    };
    assert_eq!(usize::from(welcome.actor), slot);
    assert_eq!(world.player_count(), 1);
    // The new connection starts its own sequence.
    world.receive(11, input(1, 1_000));
    assert_eq!(world.players[0].pending.len(), 1);
    // The old one no longer acts.
    world.receive(10, input(5, 1_000));
    assert_eq!(world.players[0].pending.len(), 1);
}

#[test]
fn inputs_move_players_one_per_tick_and_are_acknowledged() {
    let mut world = world();
    join(&mut world, 1, 10);
    let slot = world.players[0].slot;
    let before = world.arena().fighters()[slot].position;
    for seq in 1..=3 {
        world.receive(10, input(seq, 1_000));
    }
    world.receive(10, input(2, 1_000)); // a repeat: dropped
    let out = world.tick();
    let snapshot = snapshot_for(&out, 10);
    assert_eq!(snapshot.ack, 1);
    assert_eq!(snapshot.queued, 2);
    assert!(world.arena().fighters()[slot].position.x > before.x);
    world.tick();
    let out = world.tick();
    assert_eq!(snapshot_for(&out, 10).ack, 3);
}

#[test]
fn players_who_stay_away_leave_after_their_grace() {
    let mut world = world();
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    let leaver = world.players[1].slot;
    let leaver_id = world.players[1].member.id;
    world.detach(20);
    for _ in 0..LIMITS.grace - 1 {
        let out = world.tick();
        assert!(
            sent(&out, 10)
                .iter()
                .all(|m| !matches!(m, ServerMessage::MemberLeft { .. }))
        );
    }
    let out = world.tick();
    let messages = sent(&out, 10);
    assert!(messages.contains(&ServerMessage::MemberLeft { id: leaver_id }));
    let snapshot = snapshot_for(&out, 10);
    assert_eq!(
        snapshot.roster.unwrap().slots[leaver].occupant,
        WireOccupant::Vacant
    );
    assert_eq!(world.report().players, vec![1]);
}

#[test]
fn an_empty_world_ends_after_its_idle_time_and_not_before() {
    let mut world = world();
    join(&mut world, 1, 10);
    for _ in 0..3 * LIMITS.idle {
        world.tick();
    }
    assert!(!world.is_ended(), "someone is there");
    world.detach(10);
    for _ in 0..LIMITS.grace {
        world.tick();
    }
    assert_eq!(world.player_count(), 0);
    for _ in 0..LIMITS.idle - 1 {
        world.tick();
    }
    assert!(!world.is_ended());
    world.tick();
    assert!(world.is_ended());
    let out = join(&mut world, 3, 30);
    assert_eq!(closed(&out, 30), Some(Some(ErrorCode::ServerShutdown)));
}

#[test]
fn blocked_players_never_see_each_other() {
    let mut world = world();
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    join(&mut world, 3, 30);
    let (a, b) = (world.players[0].slot, world.players[1].slot);
    let (a_id, b_id) = (world.players[0].member.id, world.players[1].member.id);

    let out = world.set_blocks(block_set([(2, 1)]));
    assert_eq!(sent(&out, 10), vec![ServerMessage::MemberLeft { id: b_id }]);
    assert_eq!(sent(&out, 20), vec![ServerMessage::MemberLeft { id: a_id }]);
    assert!(sent(&out, 30).is_empty(), "others are not told");
    assert!(
        world.set_blocks(block_set([(1, 2)])).is_empty(),
        "the same pairs again"
    );

    // B jumps; C mends B.
    let jump = InputFrame {
        jump: true,
        ..input(1, 0)
    };
    world.receive(20, jump);
    world.receive(
        30,
        InputFrame {
            action: WireAction::Cast {
                spell: arena_protocol::WireSpell::named("mend"),
                target: Some(b as u8),
            },
            ..input(1, 0)
        },
    );
    // A tries to mend B, whom A cannot see: nothing happens.
    world.receive(
        10,
        InputFrame {
            action: WireAction::Cast {
                spell: arena_protocol::WireSpell::named("mend"),
                target: Some(b as u8),
            },
            ..input(1, 0)
        },
    );
    let out = world.tick();
    assert!(world.arena().fighters()[a].active_cast.is_none());
    let c = world.players[2].slot;
    assert!(world.arena().fighters()[c].active_cast.is_some());

    let seen_by_a = snapshot_for(&out, 10);
    let roster = seen_by_a.roster.as_ref().unwrap();
    assert_eq!(roster.slots[b].occupant, WireOccupant::Vacant);
    assert_eq!(
        seen_by_a.fighters[b],
        FighterState::new(&vacant_fighter(), false)
    );
    assert_eq!(seen_by_a.fighters[c].active_cast.unwrap().target, None);
    // Only A's own refusal, as for an empty slot; nothing about B.
    assert_eq!(
        seen_by_a
            .events
            .iter()
            .map(|item| item.event)
            .collect::<Vec<_>>(),
        vec![WireEvent::Rejected(
            arena_protocol::WireRejection::InvalidTarget
        )]
    );
    // What A sees is a world the rules could hold, and the hash is its own.
    assert_eq!(seen_by_a.hash, seen_by_a.shared_hash());
    assert_ne!(
        seen_by_a.hash,
        arena_protocol::shared_state_hash(world.arena())
    );
    let decoded = ServerMessage::decode(&ServerMessage::Snapshot(seen_by_a).encode());
    assert!(decoded.is_ok());
    // C sees everyone, with the true hash.
    let seen_by_c = snapshot_for(&out, 30);
    assert_eq!(
        seen_by_c.hash,
        arena_protocol::shared_state_hash(world.arena())
    );
    assert!(!seen_by_c.events.is_empty());

    // Unblocked: they see each other again.
    let out = world.set_blocks(block_set([]));
    assert_eq!(member_ids(&sent(&out, 10)), vec![b_id]);
    assert_eq!(member_ids(&sent(&out, 20)), vec![a_id]);
}

/// A blocked player's pets (ADR 0110 amended, 2026-12-15) are hidden with
/// them, and another pet's order and focus aimed at the hidden player are
/// shown gone; what is sent is still a world the rules could hold.
#[test]
fn a_blocked_players_pets_are_hidden_with_them() {
    use arena_sim::classes::Class;
    use arena_sim::summons::Order;
    let mut world = world();
    let attach = |world: &mut World, player: u64, conn: ConnId, class: Class| {
        world.attach(
            player,
            conn,
            Handle::new("Rook", player as u16),
            Tags::default(),
            None,
            Some(class),
        )
    };
    attach(&mut world, 1, 10, Class::Wildkeeper);
    attach(&mut world, 2, 20, Class::DEFAULT);
    attach(&mut world, 3, 30, Class::Wildkeeper);
    let (a, c) = (world.players[0].slot, world.players[2].slot);
    // Their hounds rise as the next tick begins.
    world.tick();
    let pet_of = |world: &World, owner: usize| {
        (0..world.arena().fighters().len())
            .find(|&slot| {
                world.arena().fighters()[slot]
                    .unit
                    .is_some_and(|unit| unit.owner == owner)
            })
            .expect("a hound")
    };
    let (a_pet, c_pet) = (pet_of(&world, a), pet_of(&world, c));
    // C's hound guards A, its eye on A.
    let mut fighters = world.arena().fighters().to_vec();
    let unit = fighters[c_pet].unit.as_mut().unwrap();
    unit.order = Order::Guard { ally: a };
    unit.order_until = world.arena().tick() + 300;
    unit.focus = Some(a);
    world.arena = Arena::restore_hub(
        world.arena().tick(),
        world.arena().slots().to_vec(),
        fighters,
        world.arena().next_id(),
    )
    .expect("a world the rules could hold");

    world.set_blocks(block_set([(2, 1)]));
    let out = world.tick();
    let seen_by_b = snapshot_for(&out, 20);
    let roster = seen_by_b.roster.as_ref().unwrap();
    assert_eq!(roster.slots[a].occupant, WireOccupant::Vacant);
    assert_eq!(
        roster.slots[a_pet].occupant,
        WireOccupant::Vacant,
        "A's hound too"
    );
    assert_eq!(
        seen_by_b.fighters[a_pet],
        FighterState::new(&vacant_fighter(), false)
    );
    assert_eq!(roster.slots[c_pet].occupant, WireOccupant::Summon);
    let unit = seen_by_b.fighters[c_pet].unit.unwrap();
    assert_eq!(unit.order, WireOrder::Free, "no order at a hidden player");
    assert_eq!((unit.order_until, unit.swing_percent), (0, 0));
    assert_eq!(unit.focus, None);
    assert_eq!(seen_by_b.hash, seen_by_b.shared_hash());
    let Ok(ServerMessage::Snapshot(decoded)) =
        ServerMessage::decode(&ServerMessage::Snapshot(seen_by_b).encode())
    else {
        panic!("decodes");
    };
    assert!(decoded.hub_arena().is_some());
    // C sees A, A's hound and its own hound's order.
    let seen_by_c = snapshot_for(&out, 30);
    let roster = seen_by_c.roster.as_ref().unwrap();
    assert_eq!(roster.slots[a_pet].occupant, WireOccupant::Summon);
    assert_eq!(
        seen_by_c.fighters[c_pet].unit.unwrap().order,
        WireOrder::Guard(a as u8)
    );
}

/// The attack input (ADR 0125) at a blocked player is refused before the
/// rules see it, as a cast at them is: only an empty slot's refusal.
#[test]
fn the_attack_input_never_reaches_a_blocked_player() {
    let mut world = world();
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    let (a, b) = (world.players[0].slot, world.players[1].slot);
    world.set_blocks(block_set([(2, 1)]));
    world.receive(
        10,
        InputFrame {
            action: WireAction::Attack { target: b as u8 },
            ..input(1, 0)
        },
    );
    let out = world.tick();
    let fighter = &world.arena().fighters()[a];
    assert!(fighter.active_cast.is_none());
    assert_eq!(fighter.engaged, None);
    assert_eq!(fighter.gcd_remaining, 0);
    assert_eq!(
        snapshot_for(&out, 10)
            .events
            .iter()
            .map(|item| item.event)
            .collect::<Vec<_>>(),
        vec![WireEvent::Rejected(
            arena_protocol::WireRejection::InvalidTarget
        )]
    );
}

#[test]
fn a_blocked_arrival_is_hidden_from_the_start() {
    let mut world = world();
    join(&mut world, 1, 10);
    world.set_blocks(block_set([(1, 2)]));
    let out = join(&mut world, 2, 20);
    assert!(member_ids(&sent(&out, 10)).is_empty());
    let b = world.players[1].slot;
    let theirs = sent(&out, 20);
    assert_eq!(member_ids(&theirs), vec![world.players[1].member.id]);
    let a = world.players[0].slot;
    let first = snapshot_for(&out, 20);
    assert_eq!(
        first.roster.unwrap().slots[a].occupant,
        WireOccupant::Vacant
    );
    let out = world.tick();
    let seen_by_a = snapshot_for(&out, 10);
    assert_eq!(
        seen_by_a.roster.unwrap().slots[b].occupant,
        WireOccupant::Vacant
    );
}

#[test]
fn shutting_down_closes_everyone() {
    let mut world = world();
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    let out = world.shut_down();
    assert_eq!(closed(&out, 10), Some(Some(ErrorCode::ServerShutdown)));
    assert_eq!(closed(&out, 20), Some(Some(ErrorCode::ServerShutdown)));
    assert!(world.is_ended());
    assert!(world.tick().is_empty());
}

#[test]
fn a_fresh_world_starts_with_the_servers_blocks() {
    let mut world = World::new(1, block_set([(1, 2)]), None, LIMITS, Arc::default());
    join(&mut world, 1, 10);
    let out = join(&mut world, 2, 20);
    assert!(member_ids(&sent(&out, 10)).is_empty());
    assert_eq!(
        member_ids(&sent(&out, 20)),
        vec![world.players[1].member.id]
    );
}

#[test]
fn a_block_ends_casts_between_the_pair() {
    let mut world = world();
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    let (a, b) = (world.players[0].slot, world.players[1].slot);
    // Stand them side by side and have A start mending B.
    world.receive(
        10,
        InputFrame {
            action: WireAction::Cast {
                spell: arena_protocol::WireSpell::named("mend"),
                target: Some(b as u8),
            },
            ..input(1, 0)
        },
    );
    world.tick();
    assert!(
        world.arena().fighters()[a].active_cast.is_some(),
        "neighbours in range"
    );
    world.set_blocks(block_set([(1, 2)]));
    assert!(world.arena().fighters()[a].active_cast.is_none());
    let out = world.tick();
    let mine = snapshot_for(&out, 10);
    assert!(mine.events.iter().any(|item| matches!(
        item.event,
        WireEvent::CastInterrupted { actor, .. } if usize::from(actor) == a
    )));
}

#[test]
fn a_hidden_players_auras_on_others_are_hidden_too() {
    let mut world = world();
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    join(&mut world, 3, 30);
    let (b, c) = (world.players[1].slot, world.players[2].slot);
    // B lays healing over time on C, a neighbour.
    world.receive(
        20,
        InputFrame {
            action: WireAction::Cast {
                spell: arena_protocol::WireSpell::named("wellspring"),
                target: Some(c as u8),
            },
            ..input(1, 0)
        },
    );
    world.tick();
    assert!(
        world.arena().fighters()[c]
            .auras
            .iter()
            .any(|aura| aura.caster == b),
        "neighbours in range"
    );
    world.set_blocks(block_set([(1, 2)]));
    let out = world.tick();
    let seen_by_a = snapshot_for(&out, 10);
    assert!(
        seen_by_a.fighters[c].auras.0.is_empty(),
        "nothing of B shows"
    );
    assert_eq!(seen_by_a.hash, seen_by_a.shared_hash());
    let seen_by_c = snapshot_for(&out, 30);
    assert_eq!(seen_by_c.fighters[c].auras.0.len(), 1);
}

#[test]
fn reconnecting_after_a_block_changes_gets_the_right_members() {
    let mut world = world();
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    world.detach(10);
    world.set_blocks(block_set([(1, 2)]));
    world.tick();
    let out = join(&mut world, 1, 11);
    assert_eq!(
        member_ids(&sent(&out, 11)),
        vec![world.players[0].member.id]
    );
    // B's grace runs out later: A, who blocked them, hears nothing.
    world.detach(20);
    let mut heard = Vec::new();
    for _ in 0..=LIMITS.grace {
        heard.extend(sent(&world.tick(), 11));
    }
    assert!(
        !heard
            .iter()
            .any(|message| matches!(message, ServerMessage::MemberLeft { .. }))
    );
    assert_eq!(world.player_count(), 1);
}

#[test]
fn the_map_digest_names_the_plaza_layout() {
    assert_eq!(plaza_digest(), plaza_digest());
    let mut world = world();
    let out = join(&mut world, 1, 10);
    let ServerMessage::Welcome(welcome) = &sent(&out, 10)[0] else {
        panic!("welcome");
    };
    assert_eq!(welcome.map, plaza_digest());
}

#[test]
fn only_players_the_door_placed_may_be_in_a_world() {
    let mut world = world();
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    let b_id = world.players[1].member.id;
    let allowed: Allowed = Some(Arc::new([1].into_iter().collect()));
    let out = world.set_allowed(allowed);
    assert_eq!(closed(&out, 20), Some(Some(ErrorCode::MatchOver)));
    let out = world.tick();
    assert!(sent(&out, 10).contains(&ServerMessage::MemberLeft { id: b_id }));
    assert_eq!(world.report().players, vec![1]);
    // Their ticket no longer lets them in.
    assert_eq!(
        closed(&join(&mut world, 2, 21), 21),
        Some(Some(ErrorCode::BadTicket))
    );
    assert!(
        closed(&join(&mut world, 1, 11), 11).is_none(),
        "the placed one may reconnect"
    );
}

#[test]
fn snapshots_go_as_deltas_between_keyframes_and_in_full_after_a_drop() {
    let mut world = World::new(
        1,
        Arc::default(),
        None,
        WorldLimits {
            keyframe_every: 4,
            ..LIMITS
        },
        Arc::default(),
    );
    let out = join(&mut world, 1, 10);
    let mut client = snapshot_for(&out, 10);
    let mut kinds = Vec::new();
    for seq in 1..=9 {
        world.receive(10, input(seq, 1_000));
        let out = world.tick();
        match sent(&out, 10).pop().unwrap() {
            ServerMessage::Snapshot(snapshot) => {
                kinds.push('F');
                client = snapshot;
            }
            ServerMessage::WorldDelta(delta) => {
                kinds.push('d');
                // A client rebuilds exactly what the server holds.
                client = delta.apply(&client).unwrap();
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(Some(&client), world.players[0].sent.as_ref());
        assert_eq!(client.hash, client.shared_hash());
        if seq == 6 {
            // The connection could not take a frame: the next goes in full.
            world.resend_full(10);
        }
    }
    // The join sent a full one; then three deltas a keyframe, and a full
    // one right after the drop.
    assert_eq!(kinds.iter().collect::<String>(), "dddFddFdd");
}

/// Moves the fighter in `slot` to `at` (as walking there would).
fn place(world: &mut World, slot: usize, at: arena_sim::arena::Position) {
    let mut fighters = world.arena.fighters().to_vec();
    fighters[slot].position = at;
    world.arena = Arena::restore_hub(
        world.arena.tick(),
        world.arena.slots().to_vec(),
        fighters,
        world.arena.next_id(),
    )
    .unwrap();
}

#[test]
fn players_far_apart_stay_in_view() {
    use arena_sim::arena::Position;
    let mut world = world();
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    let (a, b) = (world.players[0].slot, world.players[1].slot);
    // The yard's far corner and the overlook's, about as far apart as two
    // players can be.
    place(
        &mut world,
        a,
        Position {
            x: -37_000,
            z: 8_000,
        },
    );
    place(
        &mut world,
        b,
        Position {
            x: 32_000,
            z: -1_000,
        },
    );
    let out = world.tick();
    for (conn, other) in [(10, b), (20, a)] {
        let roster = snapshot_for(&out, conn).roster.unwrap();
        assert_ne!(roster.slots[other].occupant, WireOccupant::Vacant);
        assert_eq!(roster.slots[0].occupant, WireOccupant::TrainingEnemy);
    }
}

#[test]
fn a_delta_chain_follows_someone_out_of_view_and_back() {
    let mut world = World::new(
        1,
        Arc::default(),
        None,
        WorldLimits {
            keyframe_every: 100,
            ..LIMITS
        },
        Arc::default(),
    );
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    let out = world.tick();
    let ServerMessage::Snapshot(first) = sent(&out, 10).pop().unwrap() else {
        panic!("full after the second arrival changed the roster");
    };
    let mut client_a = first;
    let b = world.players[1].slot;
    let mut seen = Vec::new();
    for step in 0..6 {
        // A blocks B for two ticks: B's slot goes vacant in A's deltas.
        let blocks = if (2..4).contains(&step) {
            block_set([(1, 2)])
        } else {
            block_set([])
        };
        world.set_blocks(blocks);
        // B jumps every tick: an event A must not hear while B is away.
        world.receive(
            20,
            InputFrame {
                jump: true,
                ..input(step + 1, 0)
            },
        );
        let out = world.tick();
        match sent(&out, 10).pop().unwrap() {
            ServerMessage::WorldDelta(delta) => client_a = delta.apply(&client_a).unwrap(),
            ServerMessage::Snapshot(snapshot) => client_a = snapshot,
            other => panic!("{other:?}"),
        }
        assert_eq!(client_a.hash, client_a.shared_hash());
        let shown = client_a.roster.as_ref().unwrap().slots[b].occupant != WireOccupant::Vacant;
        if !shown {
            assert!(
                !client_a
                    .events
                    .iter()
                    .any(|item| matches!(item.event, WireEvent::Jumped { actor } if usize::from(actor) == b)),
                "no event about someone out of view"
            );
        }
        seen.push(shown);
    }
    assert_eq!(seen, [true, true, false, false, true, true]);
}

/// Gives every fighter in `slots` a Quell cooldown of `300 + slot` ticks
/// (ADR 0109).
fn cool_down(world: &mut World, slots: &[usize]) {
    let quell = arena_sim::spells::SpellId::named("quell").index();
    let mut fighters = world.arena.fighters().to_vec();
    for &slot in slots {
        fighters[slot].cooldowns[quell] = 300 + slot as u32;
    }
    world.arena = Arena::restore_hub(
        world.arena.tick(),
        world.arena.slots().to_vec(),
        fighters,
        world.arena.next_id(),
    )
    .unwrap();
}

fn quell_of(snapshot: &Snapshot, slot: usize) -> u32 {
    snapshot.fighters[slot].cooldowns[arena_sim::spells::SpellId::named("quell").index()]
}

#[test]
fn each_player_is_sent_only_their_own_kit_cooldowns_also_after_a_rejoin() {
    let mut world = World::new(
        1,
        Arc::default(),
        None,
        WorldLimits {
            keyframe_every: 4,
            ..LIMITS
        },
        Arc::default(),
    );
    let mut clients = Vec::new();
    for player in 1..=3u64 {
        let out = join(&mut world, player, 10 + player);
        clients.push(snapshot_for(&out, 10 + player));
    }
    let slots: Vec<usize> = world.players.iter().map(|player| player.slot).collect();
    cool_down(&mut world, &slots);
    for _ in 0..6 {
        let out = world.tick();
        let hash = arena_protocol::shared_state_hash(world.arena());
        for (index, client) in clients.iter_mut().enumerate() {
            let conn = 11 + index as ConnId;
            *client = match sent(&out, conn).pop().unwrap() {
                ServerMessage::Snapshot(snapshot) => snapshot,
                ServerMessage::WorldDelta(delta) => delta.apply(client).unwrap(),
                other => panic!("{other:?}"),
            };
            for (other, &slot) in slots.iter().enumerate() {
                assert_eq!(quell_of(client, slot) > 0, other == index);
            }
            // Every player gets the same hash and can check it.
            assert_eq!(client.hash, hash);
            assert_eq!(client.shared_hash(), hash);
        }
    }
    // A rejoin's first snapshot carries the player's own cooldowns again.
    world.detach(12);
    world.tick();
    let out = join(&mut world, 2, 99);
    let back = snapshot_for(&out, 99);
    assert_eq!(
        quell_of(&back, slots[1]),
        world.arena().fighters()[slots[1]].cooldowns
            [arena_sim::spells::SpellId::named("quell").index()]
    );
    assert!(quell_of(&back, slots[1]) > 0);
    assert_eq!(quell_of(&back, slots[0]), 0);
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(back.clone()).encode()),
        Ok(ServerMessage::Snapshot(back))
    );
}

#[test]
fn a_class_choice_swaps_the_players_fighter_at_once() {
    use arena_sim::classes::Class;
    let mut world = world();
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    let (a, b) = (world.players[0].slot, world.players[1].slot);
    // A lays healing over time on B, a neighbour, and is hurt.
    world.receive(
        10,
        InputFrame {
            action: WireAction::Cast {
                spell: arena_protocol::WireSpell::named("wellspring"),
                target: Some(b as u8),
            },
            ..input(1, 0)
        },
    );
    world.tick();
    assert!(
        world.arena().fighters()[b]
            .auras
            .iter()
            .any(|aura| aura.caster == a),
        "neighbours in range"
    );
    let mut fighters = world.arena.fighters().to_vec();
    fighters[a].health /= 2;
    world.arena = Arena::restore_hub(
        world.arena.tick(),
        world.arena.slots().to_vec(),
        fighters,
        world.arena.next_id(),
    )
    .unwrap();

    world.set_class(10, Class::Gladiator);
    let out = world.tick();
    // Everyone sees the new class from the next snapshot: full health, and
    // nothing of the old kit on others.
    for conn in [10, 20] {
        let snapshot = snapshot_for(&out, conn);
        let fighter = &snapshot.fighters[a];
        assert_eq!(fighter.class.0, Class::Gladiator);
        assert_eq!(
            fighter.health,
            arena_sim::arena::max_health(Class::Gladiator)
        );
        assert!(fighter.auras.0.is_empty());
        assert!(snapshot.fighters[b].auras.0.is_empty());
        assert!(snapshot.hub_arena().is_some());
    }
    // The world's training enemies and the other player keep their class.
    assert_eq!(world.arena().fighters()[b].class, Class::DEFAULT);

    // A choice from a connection that is no longer the player's changes
    // nothing; nor does one for a class no seat may play. (The new
    // connection names no class, so joining changes nothing either.)
    world.attach(1, 11, Handle::new("Rook", 1), Tags::default(), None, None);
    for _ in 0..LIMITS.class_cooldown {
        world.tick();
    }
    world.set_class(10, Class::DEFAULT);
    assert_eq!(world.arena().fighters()[a].class, Class::Gladiator);
    if let Some(unplayable) = Class::ALL
        .into_iter()
        .find(|&class| !arena_sim::spells::class_kit(class).playable)
    {
        world.set_class(11, unplayable);
        assert_eq!(world.arena().fighters()[a].class, Class::Gladiator);
    }
    world.set_class(11, Class::DEFAULT);
    assert_eq!(world.arena().fighters()[a].class, Class::DEFAULT);
}

#[test]
fn class_changes_wait_out_their_cooldown_and_the_latest_choice_wins() {
    use arena_sim::classes::Class;
    let mut world = world();
    join(&mut world, 1, 10);
    let a = world.players[0].slot;
    world.set_class(10, Class::Gladiator);
    assert_eq!(world.arena().fighters()[a].class, Class::Gladiator);
    // Sooner than the cooldown: the choices wait, the last one winning.
    world.set_class(10, Class::Nightblade);
    world.set_class(10, Class::DEFAULT);
    world.set_class(10, Class::Nightblade);
    for _ in 1..LIMITS.class_cooldown {
        world.tick();
        assert_eq!(world.arena().fighters()[a].class, Class::Gladiator);
    }
    let out = world.tick();
    assert_eq!(world.arena().fighters()[a].class, Class::Nightblade);
    assert_eq!(
        snapshot_for(&out, 10).fighters[a].class.0,
        Class::Nightblade
    );
    // Within the next cooldown, the latest choice again waits for it.
    world.set_class(10, Class::Nightblade);
    world.set_class(10, Class::Gladiator);
    assert_eq!(world.arena().fighters()[a].class, Class::Nightblade);
    for _ in 0..LIMITS.class_cooldown {
        world.tick();
    }
    assert_eq!(world.arena().fighters()[a].class, Class::Gladiator);
}

fn build(cast_speed: u8, crit: u8, defense: u8) -> arena_sim::stats::StatPoints {
    arena_sim::stats::StatPoints {
        cast_speed,
        crit,
        defense,
        ruin: 0,
    }
}

/// `player` arrives (or comes back) with the build of its `Hello`.
fn join_with(
    world: &mut World,
    player: u64,
    conn: ConnId,
    stats: Option<arena_sim::stats::StatPoints>,
) -> Vec<Out> {
    world.attach_styled(
        player,
        conn,
        Handle::new("Rook", player as u16),
        Tags::default(),
        None,
        None,
        stats,
        None,
    )
}

/// ADR 0168: an arrival has the build it names or the default one, from its
/// first snapshot; a change applies at once, to everyone's eyes and with no
/// other effect on the fighter.
#[test]
fn a_hub_player_joins_with_its_build_and_changes_it_at_once() {
    let mut world = world();
    let first = join_with(&mut world, 1, 10, Some(build(1, 2, 3)));
    join_with(&mut world, 2, 20, None);
    let (a, b) = (world.players[0].slot, world.players[1].slot);
    assert_eq!(snapshot_for(&first, 10).fighters[a].stats.0, build(1, 2, 3));
    assert_eq!(
        world.arena().fighters()[b].stats,
        arena_sim::stats::StatPoints::default_build()
    );
    let before = world.arena().fighters()[a].clone();
    world.set_stats(10, build(0, 0, 5));
    let mut expected = before;
    expected.stats = build(0, 0, 5);
    assert_eq!(world.arena().fighters()[a], expected);
    let out = world.tick();
    for conn in [10, 20] {
        let snapshot = snapshot_for(&out, conn);
        assert_eq!(snapshot.fighters[a].stats.0, build(0, 0, 5));
        assert!(snapshot.hub_arena().is_some());
    }
    // One over the budget, and one from a connection that was replaced,
    // change nothing; nor does coming back without naming one.
    for _ in 0..LIMITS.stats_cooldown {
        world.tick();
    }
    world.set_stats(10, build(255, 0, 0));
    assert_eq!(world.arena().fighters()[a].stats, build(0, 0, 5));
    join_with(&mut world, 1, 11, None);
    world.set_stats(10, build(1, 1, 1));
    assert_eq!(world.arena().fighters()[a].stats, build(0, 0, 5));
    // Coming back with another one is a change.
    let back = join_with(&mut world, 1, 12, Some(build(4, 4, 4)));
    assert_eq!(snapshot_for(&back, 12).fighters[a].stats.0, build(4, 4, 4));
}

#[test]
fn build_changes_wait_out_their_cooldown_and_the_latest_choice_wins() {
    let mut world = world();
    join_with(&mut world, 1, 10, Some(build(1, 0, 0)));
    let a = world.players[0].slot;
    world.set_stats(10, build(2, 0, 0));
    assert_eq!(world.arena().fighters()[a].stats, build(2, 0, 0));
    world.set_stats(10, build(3, 0, 0));
    world.set_stats(10, build(4, 0, 0));
    for _ in 1..LIMITS.stats_cooldown {
        world.tick();
        assert_eq!(world.arena().fighters()[a].stats, build(2, 0, 0));
    }
    let out = world.tick();
    assert_eq!(snapshot_for(&out, 10).fighters[a].stats.0, build(4, 0, 0));
    // Changing back to the build being played forgets the waiting one.
    world.set_stats(10, build(5, 0, 0));
    world.set_stats(10, build(4, 0, 0));
    for _ in 0..=LIMITS.stats_cooldown {
        world.tick();
        assert_eq!(world.arena().fighters()[a].stats, build(4, 0, 0));
    }
}

/// `Arena::change_class` makes a fighter without points: the world gives
/// the player's build back, at once and when the change waited, and a
/// `SetStats` right after the `SetClass` holds either way.
#[test]
fn a_class_change_keeps_the_players_build() {
    use arena_sim::classes::Class;
    let mut world = world();
    join_with(&mut world, 1, 10, Some(build(7, 8, 9)));
    let a = world.players[0].slot;
    world.set_class(10, Class::Nightblade);
    let fighter = &world.arena().fighters()[a];
    assert_eq!(
        (fighter.class, fighter.stats),
        (Class::Nightblade, build(7, 8, 9))
    );
    world.set_stats(10, build(1, 1, 1));
    assert_eq!(world.arena().fighters()[a].stats, build(1, 1, 1));
    // Both too soon: both wait, and both land.
    world.set_class(10, Class::PlagueDoctor);
    world.set_stats(10, build(2, 2, 2));
    for _ in 0..LIMITS.class_cooldown.max(LIMITS.stats_cooldown) {
        world.tick();
    }
    let fighter = &world.arena().fighters()[a];
    assert_eq!(
        (fighter.class, fighter.stats),
        (Class::PlagueDoctor, build(2, 2, 2))
    );
}

/// A fallen hub player stands up with the build it had (ADR 0168).
#[test]
fn a_fallen_player_stands_up_with_its_build() {
    let mut world = world();
    join_with(&mut world, 1, 10, Some(build(7, 8, 9)));
    let a = world.players[0].slot;
    let mut fighters = world.arena.fighters().to_vec();
    let mut slots = world.arena.slots().to_vec();
    fighters[a].health = 0;
    slots[a].respawn_at = Some(world.arena.tick() + 1);
    world.arena =
        Arena::restore_hub(world.arena.tick(), slots, fighters, world.arena.next_id()).unwrap();
    for _ in 0..3 {
        world.tick();
    }
    let fighter = &world.arena().fighters()[a];
    assert!(fighter.health > 0, "stood up");
    assert_eq!(fighter.stats, build(7, 8, 9));
}

#[test]
fn every_offered_class_is_one_a_hub_player_may_change_to() {
    use arena_sim::classes::Class;
    let offered: Vec<Class> = Class::ALL
        .into_iter()
        .filter(|&class| arena_sim::data::CombatData::embedded().is_offered(class))
        .collect();
    assert!(offered.contains(&Class::Sunwarden));
    let mut world = world();
    join(&mut world, 1, 10);
    let a = world.players[0].slot;
    for class in offered {
        for _ in 0..LIMITS.class_cooldown {
            world.tick();
        }
        world.set_class(10, class);
        world.tick();
        let fighter = &world.arena().fighters()[a];
        assert_eq!(fighter.class, class);
        assert_eq!(fighter.health, arena_sim::arena::max_health(class));
    }
}

/// A player whose `Hello` names no class joins as the player default
/// (slice 4.1), never the test class.
#[test]
fn an_arrival_naming_no_class_plays_the_player_default() {
    use arena_sim::classes::Class;
    let mut world = world();
    let out = world.attach(1, 10, Handle::new("Rook", 1), Tags::default(), None, None);
    let a = world.players[0].slot;
    let snapshot = snapshot_for(&out, 10);
    assert_eq!(snapshot.fighters[a].class.0, Class::PLAYER_DEFAULT);
    assert_ne!(Class::PLAYER_DEFAULT, Class::DEFAULT);
    assert_eq!(
        snapshot.fighters[a].health,
        arena_sim::arena::max_health(Class::PLAYER_DEFAULT)
    );
}

#[test]
fn an_arrival_joins_as_its_class_and_a_change_goes_out_as_a_delta() {
    use arena_sim::classes::Class;
    let mut world = World::new(
        1,
        Arc::default(),
        None,
        WorldLimits {
            keyframe_every: 30,
            ..LIMITS
        },
        Arc::default(),
    );
    let out = world.attach(
        1,
        10,
        Handle::new("Rook", 1),
        Tags::default(),
        None,
        Some(Class::Gladiator),
    );
    let a = world.players[0].slot;
    // Its first snapshot already shows the class, at full health.
    let mut client = snapshot_for(&out, 10);
    assert_eq!(client.fighters[a].class.0, Class::Gladiator);
    assert_eq!(
        client.fighters[a].health,
        arena_sim::arena::max_health(Class::Gladiator)
    );
    for _ in 0..LIMITS.class_cooldown {
        world.tick();
    }
    world.resend_full(10);
    let out = world.tick();
    client = snapshot_for(&out, 10);
    world.set_class(10, Class::Nightblade);
    let out = world.tick();
    let ServerMessage::WorldDelta(delta) = sent(&out, 10).pop().unwrap() else {
        panic!("a delta between keyframes");
    };
    let next = delta.apply(&client).unwrap();
    assert_eq!(next.fighters[a].class.0, Class::Nightblade);
    assert_eq!(
        next.fighters[a].health,
        arena_sim::arena::max_health(Class::Nightblade)
    );
    assert_eq!(Some(&next), world.players[0].sent.as_ref());
    assert!(next.hub_arena().is_some());
}

fn look(body: &str, hair: &str) -> WireAppearance {
    WireAppearance {
        ancestry: "human".into(),
        body: body.into(),
        skin_tone: "fair".into(),
        hair_color: hair.into(),
        facial_hair_color: hair.into(),
        brow_color: hair.into(),
        eyes: "brown".into(),
        build: 50,
        muscle: 30,
        groups: vec![("hair".into(), "short".into())],
        variants: Vec::new(),
    }
}

/// The looks `messages` relay, in order: `(fighter id, look)`.
fn relayed_looks(messages: &[ServerMessage]) -> Vec<(u32, Option<WireAppearance>)> {
    messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::Member(member) => Some((member.id, member.appearance.clone())),
            _ => None,
        })
        .collect()
}

/// A hub player's look change (ADR 0057 amended 2026-12-17) goes out at
/// once as a fresh `Member` to everyone who may see them, they too, with
/// their handle and tags kept; a player blocked either way hears nothing,
/// and a replaced connection or the look already shown changes nothing.
#[test]
fn a_look_change_is_relayed_at_once_to_everyone_who_may_see_the_player() {
    let mut world = world();
    world.attach(
        1,
        10,
        Handle::new("Rook", 1),
        Tags::default(),
        Some(look("male", "black")),
        None,
    );
    join(&mut world, 2, 20);
    join(&mut world, 3, 30);
    let id = world.arena().slots()[world.players[0].slot].id;
    world.set_blocks(block_set([(3, 1)]));

    let out = world.set_look(10, look("female", "black"));
    for conn in [10, 20] {
        assert_eq!(
            relayed_looks(&sent(&out, conn)),
            vec![(id, Some(look("female", "black")))],
        );
    }
    assert!(sent(&out, 30).is_empty(), "a blocked player hears nothing");
    let member = &world.players[0].member;
    assert_eq!(member.handle, Handle::new("Rook", 1));
    assert_eq!(member.appearance, Some(look("female", "black")));

    // Someone arriving later hears the new look.
    let out = join(&mut world, 4, 40);
    assert!(relayed_looks(&sent(&out, 40)).contains(&(id, Some(look("female", "black")))));

    // The look already shown is not relayed again, and starts no cooldown
    // wait.
    for _ in 0..LIMITS.look_cooldown {
        world.tick();
    }
    assert!(world.set_look(10, look("female", "black")).is_empty());
    // A replaced connection changes nothing.
    world.attach(1, 11, Handle::new("Rook", 1), Tags::default(), None, None);
    assert!(world.set_look(10, look("male", "red")).is_empty());
    assert_eq!(
        world.players[0].member.appearance,
        Some(look("female", "black"))
    );
    assert!(!world.set_look(11, look("male", "red")).is_empty());
}

/// Looks sent within the cooldown wait for it, the latest winning, and the
/// tick relays it before its snapshot; the player's last look is never lost.
#[test]
fn look_changes_wait_out_their_cooldown_and_the_latest_look_wins() {
    let mut world = world();
    join(&mut world, 1, 10);
    join(&mut world, 2, 20);
    let id = world.arena().slots()[world.players[0].slot].id;
    // Joining starts no cooldown: the first change goes out at once.
    assert_eq!(
        relayed_looks(&sent(&world.set_look(10, look("female", "black")), 20)),
        vec![(id, Some(look("female", "black")))],
    );
    assert!(world.set_look(10, look("male", "black")).is_empty());
    assert!(world.set_look(10, look("male", "red")).is_empty());
    assert!(world.set_look(10, look("female", "blonde")).is_empty());
    for _ in 1..LIMITS.look_cooldown {
        let out = world.tick();
        assert!(relayed_looks(&sent(&out, 20)).is_empty());
    }
    let out = world.tick();
    let messages = sent(&out, 20);
    assert_eq!(
        relayed_looks(&messages),
        vec![(id, Some(look("female", "blonde")))],
    );
    let member_at = messages
        .iter()
        .position(|m| matches!(m, ServerMessage::Member(_)))
        .unwrap();
    let snapshot_at = messages
        .iter()
        .position(|m| matches!(m, ServerMessage::Snapshot(_) | ServerMessage::WorldDelta(_)))
        .unwrap();
    assert!(
        member_at < snapshot_at,
        "the look arrives before the snapshot"
    );
    // Waiting on the look already shown (changed back) relays nothing.
    world.set_look(10, look("male", "red"));
    world.set_look(10, look("female", "blonde"));
    for _ in 0..LIMITS.look_cooldown {
        assert!(relayed_looks(&sent(&world.tick(), 20)).is_empty());
    }
}

/// A reconnect whose `Hello` carries another look (a reload after changing
/// it) shows it: everyone else hears it, and the new connection hears it
/// with everyone after its `Welcome`.
#[test]
fn a_reconnect_with_another_look_shows_it() {
    let mut world = world();
    world.attach(
        1,
        10,
        Handle::new("Rook", 1),
        Tags::default(),
        Some(look("male", "black")),
        None,
    );
    join(&mut world, 2, 20);
    let id = world.arena().slots()[world.players[0].slot].id;
    world.detach(10);
    let out = world.attach(
        1,
        11,
        Handle::new("Rook", 1),
        Tags::default(),
        Some(look("female", "black")),
        None,
    );
    assert_eq!(
        relayed_looks(&sent(&out, 20)),
        vec![(id, Some(look("female", "black")))],
    );
    let own = sent(&out, 11);
    assert!(matches!(own[0], ServerMessage::Welcome(_)));
    assert!(relayed_looks(&own).contains(&(id, Some(look("female", "black")))));
    // A reconnect naming no look keeps the one shown.
    world.detach(11);
    world.attach(1, 12, Handle::new("Rook", 1), Tags::default(), None, None);
    assert_eq!(
        world.players[0].member.appearance,
        Some(look("female", "black"))
    );
}

/// The user's report of 2026-12-18, "autoattacks don't work in the hub": a
/// weapon class presses the attack input at a training enemy over the wire,
/// is refused nothing, and the enemy is hit by its weapon in snapshots a
/// client decodes (ADR 0099 amended).
#[test]
fn a_weapon_class_auto_attacks_a_training_enemy_over_the_wire() {
    use arena_protocol::WireSource;
    let mut world = world();
    world.attach(
        1,
        10,
        Handle::new("Rook", 1),
        Tags::default(),
        None,
        Some(arena_sim::classes::Class::Gladiator),
    );
    let slot = world.players[0].slot;
    let (post, _) = arena_sim::hub::TRAINING_POSTS[0];
    place(
        &mut world,
        slot,
        arena_sim::arena::Position {
            x: post.x,
            z: post.z - 3_000,
        },
    );
    world.resend_full(10);
    world.receive(
        10,
        InputFrame {
            action: WireAction::Attack { target: 0 },
            target: Some(0),
            // South, at the post: a swing needs its target in front.
            facing: arena_sim::arena::HALF_TURN,
            ..input(1, 0)
        },
    );
    let mut swings = 0;
    for _ in 0..200 {
        world.resend_full(10);
        let snapshot = snapshot_for(&world.tick(), 10);
        let frame = ServerMessage::Snapshot(snapshot.clone()).encode();
        assert_eq!(
            ServerMessage::decode(&frame),
            Ok(ServerMessage::Snapshot(snapshot.clone()))
        );
        for event in &snapshot.events {
            match event.event {
                WireEvent::Rejected(reason) => panic!("refused: {reason:?}"),
                WireEvent::Hit {
                    actor,
                    target: 0,
                    source: WireSource::AutoAttack,
                    ..
                } if usize::from(actor) == slot => swings += 1,
                _ => {}
            }
        }
    }
    assert_eq!(swings, 3, "every 3 s from the first tick, in 200 ticks");
}

/// ADR 0114 amended 2026-12-18: a connection that drops and comes back
/// within the grace keeps its fighter, so it is told its spent free casts as
/// in a match, but nothing at a unit it may no longer see.
#[test]
fn a_returning_player_hears_which_free_casts_it_already_spent() {
    use arena_sim::classes::Class;
    use arena_sim::spells::SpellId;
    let slip = SpellId::named("shadeslip");
    let mut world = world();
    world.attach(1, 10, None, Tags::default(), None, Some(Class::Nightblade));
    join(&mut world, 2, 20);
    let (me, ally) = (world.players[0].slot, world.players[1].slot);
    for (seq, spell) in [(1, "shade_pact"), (2, "shadeslip")] {
        world.receive(
            10,
            InputFrame {
                action: WireAction::Cast {
                    spell: arena_protocol::WireSpell::named(spell),
                    target: Some(ally as u8),
                },
                ..input(seq, 0)
            },
        );
        world.tick();
    }
    assert!(!world.arena().is_free_cast(me, slip, Some(ally)));
    let told = |out: &[Out], conn| -> Vec<ServerMessage> {
        sent(out, conn)
            .into_iter()
            .filter(|message| matches!(message, ServerMessage::FreeCastsSpent(_)))
            .collect()
    };
    world.detach(10);
    world.tick();
    let out = world.attach(1, 11, None, Tags::default(), None, None);
    let ticks = world.arena().fighters()[me].ledger.entries[0].ticks;
    assert_eq!(
        told(&out, 11),
        vec![ServerMessage::FreeCastsSpent(vec![
            arena_protocol::SpentFreeCast {
                spell: slip.into(),
                target: ally as u8,
                ticks,
            }
        ])]
    );
    world.set_blocks(block_set([(1, 2)]));
    let out = world.attach(1, 12, None, Tags::default(), None, None);
    assert!(told(&out, 12).is_empty(), "a blocked player is not named");
}

/// Cosmetics as a door would sign them (ADR 0151): a display name, a
/// title and a glow, all ids.
fn styled(name: &str, title: &str) -> arena_protocol::Cosmetics {
    arena_protocol::Cosmetics {
        name: arena_protocol::DisplayName::new(name),
        title: Some(title.into()),
        glows: vec![arena_protocol::WornGlow {
            class: arena_protocol::WireClass(arena_sim::classes::Class::Nightblade),
            off: false,
            glow: "glow-any".into(),
        }],
    }
}

/// The cosmetics `messages` relay, in order: `(fighter id, cosmetics)`.
fn relayed_styles(messages: &[ServerMessage]) -> Vec<(u32, arena_protocol::Cosmetics)> {
    messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::Member(member) => Some((member.id, member.cosmetics.clone())),
            _ => None,
        })
        .collect()
}

/// Every hub player's display name, title and glows (ADR 0151, ADR 0150
/// amended) reach everyone who may see them with their `Member` entry: on
/// arriving, and as a fresh `Member` when they change. Who, never where:
/// a restyle sends nothing but `Member` entries, never to a player blocked
/// either way, and a stale or invalid one changes nothing.
#[test]
fn the_roster_carries_names_titles_and_glows_and_restyles_tell_who_not_where() {
    let mut world = world();
    let first = world.attach_styled(
        1,
        10,
        Handle::new("Rook", 1),
        Tags::default(),
        None,
        None,
        None,
        Some(styled("Rooky", "title-the-steady")),
    );
    assert!(matches!(sent(&first, 10)[0], ServerMessage::Welcome(_)));
    let id = world.arena().slots()[world.players[0].slot].id;
    // Someone arriving hears who is there, cosmetics and all.
    let out = join(&mut world, 2, 20);
    assert!(relayed_styles(&sent(&out, 20)).contains(&(id, styled("Rooky", "title-the-steady"))));
    join(&mut world, 3, 30);
    world.set_blocks(block_set([(3, 1)]));

    let out = world.restyle(10, styled("Rooky", "title-the-bold"));
    for conn in [10, 20] {
        assert_eq!(
            relayed_styles(&sent(&out, conn)),
            vec![(id, styled("Rooky", "title-the-bold"))]
        );
    }
    assert!(sent(&out, 30).is_empty(), "a blocked player hears nothing");
    assert!(
        out.iter().all(|out| matches!(
            out,
            Out::Send {
                message: ServerMessage::Member(_),
                ..
            }
        )),
        "a restyle carries no snapshot, so no position"
    );
    // The handle, tags and look stay.
    let member = &world.players[0].member;
    assert_eq!(member.handle, Handle::new("Rook", 1));
    // The same again relays nothing; within the cooldown the latest waits.
    for _ in 0..LIMITS.look_cooldown {
        world.tick();
    }
    assert!(
        world
            .restyle(10, styled("Rooky", "title-the-bold"))
            .is_empty()
    );
    let mut bad = styled("Rooky", "title-the-steady");
    bad.title = Some("Not An Id".into());
    assert!(world.restyle(10, bad).is_empty());
    assert_eq!(
        world.players[0].member.cosmetics,
        styled("Rooky", "title-the-bold")
    );
    // A reconnect with a newer ticket shows its cosmetics; one through
    // `attach` alone (no ticket cosmetics) keeps those shown.
    world.detach(10);
    let out = world.attach_styled(
        1,
        11,
        Handle::new("Rook", 1),
        Tags::default(),
        None,
        None,
        None,
        Some(styled("Rooky", "title-the-unbroken")),
    );
    assert_eq!(
        relayed_styles(&sent(&out, 20)),
        vec![(id, styled("Rooky", "title-the-unbroken"))]
    );
    world.detach(11);
    world.attach(1, 12, Handle::new("Rook", 1), Tags::default(), None, None);
    assert_eq!(
        world.players[0].member.cosmetics,
        styled("Rooky", "title-the-unbroken")
    );
    // A replaced connection's restyle changes nothing.
    assert!(
        world
            .restyle(11, styled("Rooky", "title-the-steady"))
            .is_empty()
    );
}
