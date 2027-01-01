//! Hub worlds (ADR 0057): the arena's rules with a dynamic roster, one
//! friendly team, training enemies that never act and no end.

use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{
    ActorInput, Arena, ArenaCommand, ArenaEvent, Axes, BufferedCast, CastAction, Combatant,
    Despawn, Engaged, HUB_PET_PLACES, HUB_PLAYER_CAP, InterruptReason, MAX_LAG_COMP_TICKS,
    MAX_ROSTER, MAX_ROUND_TICKS, Occupant, Position, Rejection, Rules, Slot, Source,
    max_cast_buffer_ticks, max_health, vacant_fighter, valid_hub_roster,
};
use arena_sim::classes::Class;
use arena_sim::hub::{HEALING_POSTS, TRAINING_POSTS, plaza};
use arena_sim::spells::{SpellId, SummonId, class_kit};

const DUMMIES: usize = TRAINING_POSTS.len();
/// Every practice post: the training enemies, then the healing dummies.
const POSTS: usize = arena_sim::hub::POSTS;

fn cast(spell: SpellId, target: usize) -> ActorInput {
    ActorInput {
        action: Some(CastAction::Cast {
            spell,
            target: Some(target),
        }),
        ..ActorInput::default()
    }
}

fn inputs(pairs: &[(usize, ActorInput)]) -> Vec<ActorInput> {
    let len = pairs.iter().map(|(actor, _)| actor + 1).max().unwrap_or(0);
    let mut inputs = vec![ActorInput::default(); len];
    for &(actor, input) in pairs {
        inputs[actor] = input;
    }
    inputs
}

/// A world with `players` arrivals, each moved to `places[i]` (if given).
fn world(players: usize, places: &[Position]) -> (Arena, Vec<usize>) {
    let mut arena = Arena::hub();
    let slots: Vec<usize> = (0..players).map(|_| arena.join().unwrap()).collect();
    let mut fighters = arena.fighters().to_vec();
    for (&slot, &place) in slots.iter().zip(places) {
        fighters[slot].position = place;
    }
    let arena = Arena::restore_hub(
        arena.tick(),
        arena.slots().to_vec(),
        fighters,
        arena.next_id(),
    )
    .unwrap();
    (arena, slots)
}

fn rejected(events: &[ArenaEvent], actor: usize) -> Vec<Rejection> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Rejected { actor: a, reason } if a == actor => Some(reason),
            _ => None,
        })
        .collect()
}

const NEAR_DUMMY: Position = Position {
    x: TRAINING_POSTS[0].0.x,
    z: TRAINING_POSTS[0].0.z - 3_000,
};
/// Arrivals face the minster; from [`NEAR_DUMMY`] the enemy is behind them.
const TO_DUMMY: u16 = 1 << 15;

#[test]
fn a_new_world_has_its_training_enemies_and_no_players() {
    let arena = Arena::hub();
    assert_eq!(arena.rules(), Rules::Hub);
    assert_eq!(arena.players(), 0);
    assert_eq!(arena.fighters().len(), POSTS);
    // Healing dummies after the training enemies (ADR 0075 amended),
    // friendly and at 1 health.
    for (index, (home, facing)) in HEALING_POSTS.iter().enumerate() {
        let slot = arena.slots()[DUMMIES + index];
        assert_eq!(slot.occupant, Occupant::HealingDummy);
        assert_eq!(arena.team(DUMMIES + index), Some(0));
        assert_eq!(arena.fighters()[DUMMIES + index].position, *home);
        assert_eq!(arena.fighters()[DUMMIES + index].facing, *facing);
        assert_eq!(arena.fighters()[DUMMIES + index].health, 1);
    }
    for (index, (home, facing)) in TRAINING_POSTS.iter().enumerate() {
        let slot = arena.slots()[index];
        assert_eq!(slot.occupant, Occupant::TrainingEnemy);
        assert_eq!(arena.team(index), Some(1));
        assert_eq!(arena.fighters()[index].position, *home);
        assert_eq!(arena.fighters()[index].facing, *facing);
        assert_eq!(
            arena.fighters()[index].health,
            max_health(arena_sim::classes::Class::DEFAULT)
        );
        assert!(plaza().walkable(*home));
    }
    assert_eq!(arena.result(), None);
}

#[test]
fn players_join_with_fresh_ids_up_to_the_cap_and_reuse_vacant_slots() {
    let mut arena = Arena::hub();
    let slots: Vec<usize> = (0..HUB_PLAYER_CAP).map(|_| arena.join().unwrap()).collect();
    assert_eq!(slots, (POSTS..POSTS + HUB_PLAYER_CAP).collect::<Vec<_>>());
    assert!(arena.join().is_none(), "a full world takes nobody");
    assert!(arena.fighters().len() <= MAX_ROSTER);
    let ids: Vec<u32> = slots.iter().map(|&slot| arena.slots()[slot].id).collect();
    let distinct: std::collections::BTreeSet<u32> = ids.iter().copied().collect();
    assert_eq!(distinct.len(), HUB_PLAYER_CAP, "ids are distinct");
    for &slot in &slots {
        assert_eq!(arena.team(slot), Some(0));
        assert!(plaza().walkable(arena.fighters()[slot].position));
    }

    let leaver = slots[3];
    let old_id = arena.slots()[leaver].id;
    assert_eq!(arena.leave(leaver), Some(Vec::new()));
    assert_eq!(arena.slots()[leaver].occupant, Occupant::Vacant);
    assert_eq!(arena.team(leaver), None);
    assert_eq!(arena.players(), HUB_PLAYER_CAP - 1);
    assert_eq!(
        arena.leave(leaver),
        None,
        "a vacant slot cannot leave twice"
    );
    assert_eq!(arena.leave(0), None, "training enemies never leave");

    let newcomer = arena.join().unwrap();
    assert_eq!(newcomer, leaver, "the first vacant slot is reused");
    assert!(arena.slots()[newcomer].id > old_id, "never the old id");
    assert!(!ids.contains(&arena.slots()[newcomer].id));
    assert_eq!(
        arena.fighters()[newcomer].health,
        max_health(arena_sim::classes::Class::DEFAULT)
    );
}

#[test]
fn matches_have_no_roster_changes() {
    let mut arena = Arena::practice(match_layout(), 1).unwrap();
    assert_eq!(arena.rules(), Rules::Match);
    assert!(arena.join().is_none());
    assert_eq!(arena.leave(0), None);
    assert!(arena.slots().is_empty());
    assert_eq!(arena.team(0), Some(0));
    assert_eq!(arena.team(1), Some(1));
}

/// A small match layout: two rooms of spawns facing each other.
fn match_layout() -> arena_sim::map::Layout {
    use arena_sim::map::{Edge, Layout, Room, Spawn};
    let room = |team, edge| Room {
        team,
        edge,
        offset: 0,
        width: 8_000,
        depth: 6_000,
        held_back: 0,
        spawns: vec![
            Spawn {
                across: -2_000,
                back: 3_000,
            },
            Spawn {
                across: 0,
                back: 3_000,
            },
            Spawn {
                across: 2_000,
                back: 3_000,
            },
        ],
    };
    Layout {
        half_x: 30_000,
        half_z: 30_000,
        pillars: Vec::new(),
        rooms: vec![room(0, Edge::South), room(1, Edge::North)],
        areas: Vec::new(),
        blocks: Vec::new(),
        rounds: Vec::new(),
        risen: Vec::new(),
    }
}

#[test]
fn players_are_friendly_harmful_spells_hit_only_training_enemies() {
    let next_to = Position {
        x: NEAR_DUMMY.x + 2_000,
        z: NEAR_DUMMY.z,
    };
    let (mut arena, players) = world(2, &[NEAR_DUMMY, next_to]);
    let (a, b) = (players[0], players[1]);

    // Harmful at a player: refused.
    let events = arena.advance(&inputs(&[(a, cast(SpellId::named("pulse"), b))]));
    assert_eq!(rejected(&events, a), vec![Rejection::InvalidTarget]);
    assert_eq!(
        arena.fighters()[b].health,
        max_health(arena_sim::classes::Class::DEFAULT)
    );

    // Helpful at a training enemy: refused.
    let events = arena.advance(&inputs(&[(b, cast(SpellId::named("mend"), 0))]));
    assert_eq!(rejected(&events, b), vec![Rejection::InvalidTarget]);

    // Harmful at a training enemy: lands.
    let events = arena.advance(&inputs(&[(a, cast(SpellId::named("pulse"), 0))]));
    assert!(events.contains(&ArenaEvent::Hit {
        actor: a,
        target: 0,
        damage: SpellId::named("pulse").spell().damage(),
        source: Source::Spell(SpellId::named("pulse")),
        critical: false,
    }));
    assert_eq!(
        arena.fighters()[0].health,
        max_health(arena_sim::classes::Class::DEFAULT) - SpellId::named("pulse").spell().damage()
    );

    // Helpful at another player: starts (Mend is a timed cast).
    let events = arena.advance(&inputs(&[(b, cast(SpellId::named("mend"), a))]));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::CastStarted { actor, spell, target: Some(t), .. } if *actor == b && *t == a && *spell == SpellId::named("mend"))),
        "{events:?}"
    );
}

#[test]
fn training_enemies_and_vacant_slots_never_act() {
    let (mut arena, players) = world(2, &[NEAR_DUMMY]);
    arena.leave(players[1]).unwrap();
    let vacant = players[1];
    let everything = ActorInput {
        movement: Some(Axes { x: 1_000, z: 0 }),
        facing: Some(7),
        jump: true,
        action: Some(CastAction::Cast {
            spell: SpellId::named("pulse"),
            target: Some(players[0]),
        }),
        ..ActorInput::default()
    };
    let before = arena.fighters()[0].clone();
    let events = arena.advance(&inputs(&[(0, everything), (vacant, everything)]));
    assert_eq!(rejected(&events, 0), vec![Rejection::InvalidActor; 4]);
    assert_eq!(rejected(&events, vacant), vec![Rejection::InvalidActor; 4]);
    assert_eq!(arena.fighters()[0].position, before.position);
    assert_eq!(arena.fighters()[0].facing, before.facing);
    assert_eq!(
        arena.fighters()[players[0]].health,
        max_health(arena_sim::classes::Class::DEFAULT)
    );

    // Nobody can aim at a vacant slot.
    let events = arena.advance(&inputs(&[(
        players[0],
        cast(SpellId::named("mend"), vacant),
    )]));
    assert_eq!(
        rejected(&events, players[0]),
        vec![Rejection::InvalidTarget]
    );
}

#[test]
fn a_world_never_ends_and_training_enemies_never_fall_but_heal_to_full_at_rest() {
    let (mut arena, players) = world(1, &[NEAR_DUMMY]);
    let a = players[0];
    let full = max_health(arena_sim::classes::Class::DEFAULT);
    // Spammed for long enough to bring it down many times over: it stops
    // at 1 health and never falls, so the rotation is never cut off.
    let mut floored = false;
    let mut full_hits_at_one = 0;
    for _ in 0..60 * TICKS_PER_SECOND {
        let at_one = arena.fighters()[0].health == 1;
        let events = arena.advance(&inputs(&[(a, cast(SpellId::named("pulse"), 0))]));
        // A blow on it at its last health still shows its whole amount.
        full_hits_at_one += events
            .iter()
            .filter(
                |e| matches!(e, ArenaEvent::Hit { target: 0, damage, .. } if at_one && *damage > 1),
            )
            .count();
        assert!(!events.iter().any(|e| matches!(e, ArenaEvent::Finished(_))));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, ArenaEvent::Died { actor: 0, .. })),
            "a training enemy never falls"
        );
        assert!(
            !rejected(&events, a)
                .iter()
                .any(|r| matches!(r, Rejection::InvalidTarget)),
            "it stays a target"
        );
        assert!(arena.fighters()[0].health >= 1);
        floored |= arena.fighters()[0].health == 1;
    }
    assert!(floored, "the pulses bring it to its last health");
    assert!(full_hits_at_one > 0, "hits at 1 health keep their numbers");
    assert_eq!(arena.result(), None);
    assert_eq!(arena.slots()[0].respawn_at, None);
    assert!(arena.fighters()[0].tempo.in_combat());

    // Left alone, it heals to full on the tick it leaves combat, and not
    // before: until then it stays hurt.
    let rest = arena_sim::resources::combat_ticks();
    let mut healed = false;
    for _ in 0..=rest + 1 {
        let hurt = arena.fighters()[0].health < full;
        arena.advance(&[]);
        let enemy = &arena.fighters()[0];
        if enemy.tempo.in_combat() {
            assert!(enemy.health < full, "still hurt while in combat");
        } else {
            assert_eq!(enemy.health, full, "full once out of combat");
            healed |= hurt;
        }
    }
    assert!(healed, "it healed from hurt to full at rest");
    let enemy = arena.fighters()[0].clone();
    assert_eq!(enemy.position, TRAINING_POSTS[0].0);
    assert_eq!(arena.slots()[0].occupant, Occupant::TrainingEnemy);
}

#[test]
fn the_clock_never_ends_a_world() {
    let (mut arena, _) = world(1, &[]);
    for _ in 0..=MAX_ROUND_TICKS {
        assert!(arena.advance(&[]).is_empty());
    }
    assert_eq!(arena.result(), None);
    assert!(arena.tick() > MAX_ROUND_TICKS);
}

#[test]
fn leaving_interrupts_casts_aimed_at_the_leaver_so_a_newcomer_is_never_hit() {
    let next_to = Position {
        x: NEAR_DUMMY.x + 2_000,
        z: NEAR_DUMMY.z,
    };
    let (mut arena, players) = world(2, &[NEAR_DUMMY, next_to]);
    let (healer, leaver) = (players[0], players[1]);
    arena.advance(&inputs(&[(healer, cast(SpellId::named("mend"), leaver))]));
    assert!(arena.fighters()[healer].active_cast.is_some());

    let events = arena.leave(leaver).unwrap();
    assert_eq!(
        events,
        vec![ArenaEvent::CastInterrupted {
            actor: healer,
            spell: SpellId::named("mend"),
            reason: InterruptReason::TargetDead,
            by: None,
        }]
    );
    assert!(arena.fighters()[healer].active_cast.is_none());
    assert_eq!(
        arena.fighters()[healer].gcd_remaining,
        0,
        "the cast never completed"
    );
    let newcomer = arena.join().unwrap();
    assert_eq!(newcomer, leaver);
    for _ in 0..3 * TICKS_PER_SECOND {
        let events = arena.advance(&[]);
        assert!(!events.iter().any(|e| matches!(
            e,
            ArenaEvent::CastCompleted { .. } | ArenaEvent::Healed { .. }
        )));
    }
}

#[test]
fn hub_worlds_replay_identically_and_hash_their_roster() {
    let run = || {
        let mut arena = Arena::hub();
        let mut hashes = Vec::new();
        for tick in 0..200u32 {
            if tick % 40 == 0 {
                arena.join();
            }
            if tick == 120 {
                arena.leave(POSTS + 1);
            }
            let walk = ActorInput {
                movement: Some(Axes { x: 0, z: -1_000 }),
                jump: tick % 25 == 0,
                ..ActorInput::default()
            };
            let mut slots = vec![ActorInput::default(); arena.fighters().len()];
            for (actor, slot) in arena.slots().iter().enumerate() {
                if slot.occupant == Occupant::Player {
                    slots[actor] = walk;
                }
            }
            arena.advance(&slots);
            hashes.push(arena.state_hash());
        }
        (arena, hashes)
    };
    let (first, first_hashes) = run();
    let (second, second_hashes) = run();
    assert_eq!(first, second);
    assert_eq!(first_hashes, second_hashes);

    // The roster is part of the digest: same fighters, different slots.
    let mut slots = first.slots().to_vec();
    let fighters = first.fighters().to_vec();
    let player = slots
        .iter()
        .position(|slot| slot.occupant == Occupant::Player)
        .unwrap();
    let same = Arena::restore_hub(
        first.tick(),
        slots.clone(),
        fighters.clone(),
        first.next_id(),
    );
    assert_eq!(same.unwrap().state_hash(), first.state_hash());
    slots[player].id = first.next_id();
    let renumbered = Arena::restore_hub(
        first.tick(),
        slots.clone(),
        fighters.clone(),
        first.next_id() + 1,
    );
    assert_ne!(renumbered.unwrap().state_hash(), first.state_hash());
    slots[player].respawn_at = Some(1);
    let fallen = Arena::restore_hub(first.tick(), slots, fighters, first.next_id() + 1);
    assert_ne!(fallen.unwrap().state_hash(), first.state_hash());
}

#[test]
fn restore_hub_refuses_inconsistent_rosters() {
    let (arena, players) = world(2, &[]);
    let slots = arena.slots().to_vec();
    let fighters = arena.fighters().to_vec();
    let next = arena.next_id();
    let ok = |slots: Vec<_>, fighters: Vec<_>, next| Arena::restore_hub(0, slots, fighters, next);
    assert!(ok(slots.clone(), fighters.clone(), next).is_some());

    // Lengths differ.
    assert!(ok(slots[..slots.len() - 1].to_vec(), fighters.clone(), next).is_none());
    // Duplicate ids.
    let mut dup = slots.clone();
    dup[players[1]].id = dup[players[0]].id;
    assert!(ok(dup, fighters.clone(), next).is_none());
    // An id not yet handed out.
    let mut future = slots.clone();
    future[players[1]].id = next;
    assert!(ok(future, fighters.clone(), next).is_none());
    // A vacant slot with a standing fighter.
    let mut vacant = slots.clone();
    vacant[players[1]] = Slot::VACANT;
    assert!(ok(vacant.clone(), fighters.clone(), next).is_none());
    // ...or a placeholder other than the rules' own.
    let mut aimed = fighters.clone();
    aimed[players[1]] = vacant_fighter();
    assert!(ok(vacant.clone(), aimed.clone(), next).is_some());
    let mut moved = aimed.clone();
    moved[players[1]].position.x = 5;
    assert!(ok(vacant.clone(), moved, next).is_none());
    // A vacant slot with an id or a respawn, an occupied one with id 0.
    for broken in [
        Slot {
            id: 3,
            ..Slot::VACANT
        },
        Slot {
            respawn_at: Some(9),
            ..Slot::VACANT
        },
    ] {
        let mut bad = vacant.clone();
        bad[players[1]] = broken;
        assert!(ok(bad, aimed.clone(), next).is_none());
    }
    let mut zero = slots.clone();
    zero[players[0]].id = 0;
    assert!(ok(zero, fighters.clone(), next).is_none());
    // No next id 0 (id 0 marks a vacant slot).
    let empty = Arena::hub();
    assert!(ok(empty.slots().to_vec(), empty.fighters().to_vec(), 0).is_none());
    // More slots than a roster holds.
    let mut many_slots = vacant.clone();
    let mut many_fighters = aimed.clone();
    while many_slots.len() <= MAX_ROSTER {
        many_slots.push(Slot::VACANT);
        many_fighters.push(vacant_fighter());
    }
    assert!(ok(many_slots, many_fighters, next).is_none());
    // ...or aimed at.
    aimed[players[0]].buffered_cast = Some(arena_sim::arena::BufferedCast {
        spell: SpellId::named("mend"),
        target: Some(players[1]),
        point: None,
        turn: 0,
    });
    assert!(ok(vacant, aimed, next).is_none());
    // Training enemies never act: no cast, held spell or jump.
    let mut casting = fighters.clone();
    casting[0].buffered_cast = Some(BufferedCast {
        spell: SpellId::named("pulse"),
        target: Some(players[0]),
        point: None,
        turn: 0,
    });
    assert!(ok(slots.clone(), casting, next).is_none());
    let mut casting = fighters.clone();
    casting[0].active_cast = Some(arena_sim::arena::ActiveCastState {
        spell: SpellId::named("rift_bolt"),
        target: Some(players[0]),
        point: None,
        remaining_ticks: 1,
        total_ticks: 45,
    });
    assert!(ok(slots.clone(), casting, next).is_none());
    let mut jumping = fighters.clone();
    jumping[0].height = 10;
    assert!(ok(slots.clone(), jumping, next).is_none());
    // Too many players.
    let (full, _) = world(HUB_PLAYER_CAP, &[]);
    let mut slots = full.slots().to_vec();
    slots[0].occupant = Occupant::Player;
    assert!(ok(slots, full.fighters().to_vec(), full.next_id()).is_none());
}

#[test]
fn leaving_drops_held_casts_aimed_at_the_leaver() {
    let next_to = Position {
        x: NEAR_DUMMY.x + 2_000,
        z: NEAR_DUMMY.z,
    };
    let (mut arena, players) = world(2, &[NEAR_DUMMY, next_to]);
    let (healer, leaver) = (players[0], players[1]);
    // Pulse starts the GCD; Mend pressed during it is held (cast buffer).
    arena.advance(&inputs(&[(healer, cast(SpellId::named("pulse"), 0))]));
    let held = ActorInput {
        cast_buffer_ticks: max_cast_buffer_ticks(),
        ..cast(SpellId::named("mend"), leaver)
    };
    let mut gcd = arena.fighters()[healer].gcd_remaining;
    while gcd > u32::from(held.cast_buffer_ticks) {
        arena.advance(&[]);
        gcd = arena.fighters()[healer].gcd_remaining;
    }
    arena.advance(&inputs(&[(healer, held)]));
    assert!(arena.fighters()[healer].buffered_cast.is_some());
    assert_eq!(arena.leave(leaver), Some(Vec::new()));
    assert!(arena.fighters()[healer].buffered_cast.is_none());
}

#[test]
fn a_newcomer_in_a_reused_slot_cannot_be_hit_where_the_leaver_stood() {
    // The leaver stood beside a player; the newcomer arrives far away.
    let beside = Position {
        x: NEAR_DUMMY.x + 2_000,
        z: NEAR_DUMMY.z,
    };
    let (mut arena, players) = world(2, &[NEAR_DUMMY, beside]);
    let (caster, leaver) = (players[0], players[1]);
    for _ in 0..MAX_LAG_COMP_TICKS {
        arena.advance(&[]);
    }
    arena.leave(leaver).unwrap();
    let newcomer = arena.join().unwrap();
    assert_eq!(newcomer, leaver);
    assert!(
        arena.fighters()[newcomer]
            .position
            .distance_squared(arena.fighters()[caster].position)
            > 15_000i64.pow(2),
        "beyond the spell's 12 m"
    );
    let rewound = ActorInput {
        rewind_ticks: MAX_LAG_COMP_TICKS,
        ..cast(SpellId::named("mend"), newcomer)
    };
    let events = arena.advance(&inputs(&[(caster, rewound)]));
    assert_eq!(rejected(&events, caster), vec![Rejection::OutOfRange]);
}

#[test]
fn scripted_commands_work_with_a_full_roster() {
    let (mut arena, players) = world(HUB_PLAYER_CAP, &[NEAR_DUMMY]);
    let full = arena.fighters().len();
    assert_eq!(full, POSTS + HUB_PLAYER_CAP);
    let events = arena.step(&[
        ArenaCommand::Attack {
            actor: players[0],
            target: 0,
        },
        ArenaCommand::Jump {
            actor: *players.last().unwrap(),
        },
        ArenaCommand::Jump { actor: full },
        ArenaCommand::Jump { actor: 1 },
    ]);
    assert!(events.contains(&ArenaEvent::Hit {
        actor: players[0],
        target: 0,
        damage: SpellId::named("pulse").spell().damage(),
        source: Source::Spell(SpellId::named("pulse")),
        critical: false,
    }));
    assert!(events.contains(&ArenaEvent::Jumped {
        actor: *players.last().unwrap()
    }));
    assert_eq!(rejected(&events, full), vec![Rejection::InvalidActor]);
    assert_eq!(rejected(&events, 1), vec![Rejection::InvalidActor]);
    assert_eq!(
        arena.can_cast(0, SpellId::named("pulse"), Some(players[0])),
        Err(Rejection::InvalidActor)
    );
}

#[test]
fn a_world_out_of_ids_takes_nobody_and_changes_nothing() {
    let arena = Arena::hub();
    let mut arena = Arena::restore_hub(
        0,
        arena.slots().to_vec(),
        arena.fighters().to_vec(),
        u32::MAX,
    )
    .unwrap();
    let before = arena.clone();
    assert!(arena.join().is_none());
    assert_eq!(arena, before);
}

#[test]
fn a_world_has_no_clock_and_keeps_its_plaza() {
    let (mut arena, _) = world(1, &[]);
    for _ in 0..10 {
        arena.advance(&[]);
    }
    assert_eq!(arena.remaining_ticks(), arena.max_round_ticks());
    assert!(!arena.relayout(plaza()));
}

#[test]
fn plaza_pillars_stand_inside_their_columns() {
    for (pillar, column) in plaza().pillars.iter().zip(arena_sim::hub::PLANTERS) {
        for corner in pillar.corners() {
            assert!(
                corner.distance_squared(column.center) <= i64::from(column.radius).pow(2),
                "{corner:?} outside {column:?}"
            );
        }
    }
}

#[test]
fn aims_between_two_players_can_be_dropped() {
    let next_to = Position {
        x: NEAR_DUMMY.x + 2_000,
        z: NEAR_DUMMY.z,
    };
    let (mut arena, players) = world(2, &[NEAR_DUMMY, next_to]);
    let (healer, other) = (players[0], players[1]);
    arena.advance(&inputs(&[(healer, cast(SpellId::named("mend"), other))]));
    assert!(arena.fighters()[healer].active_cast.is_some());
    assert_eq!(arena.drop_aims(healer, 0), None, "not aimed there");
    assert!(arena.fighters()[healer].active_cast.is_some());
    assert_eq!(
        arena.drop_aims(healer, other),
        Some(ArenaEvent::CastInterrupted {
            actor: healer,
            spell: SpellId::named("mend"),
            reason: InterruptReason::TargetDead,
            by: None,
        })
    );
    assert!(arena.fighters()[healer].active_cast.is_none());
    assert_eq!(arena.fighters()[healer].gcd_remaining, 0);
    let mut practice = Arena::practice(match_layout(), 1).unwrap();
    assert_eq!(practice.drop_aims(0, 1), None);
}

// ---- Pets in hub worlds (ADR 0110 amended, 2026-12-15) ----------------

/// The pets standing (or waiting to regrow) in `arena` whose owner is
/// `owner`.
fn pets_of(arena: &Arena, owner: usize) -> Vec<usize> {
    (0..arena.fighters().len())
        .filter(|&actor| {
            arena.slots()[actor].occupant == Occupant::Summon
                && arena.fighters()[actor].health > 0
                && arena.fighters()[actor]
                    .unit
                    .is_some_and(|unit| unit.owner == owner)
        })
        .collect()
}

fn raised(events: &[ArenaEvent]) -> Vec<(usize, usize)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Summoned { actor, unit, .. } => Some((actor, unit)),
            _ => None,
        })
        .collect()
}

/// Whether `events` hold a blow by `actor` on training enemy `target`
/// (any source).
fn struck(events: &[ArenaEvent], actor: usize, target: usize) -> bool {
    events.iter().any(|event| {
        matches!(*event, ArenaEvent::Hit { actor: a, target: t, .. } if a == actor && t == target)
    })
}

/// A world of `players` arrivals at `places`, each playing `classes[i]`
/// (when given).
fn world_of(players: usize, places: &[Position], classes: &[Class]) -> (Arena, Vec<usize>) {
    let (mut arena, slots) = world(players, places);
    for (&slot, &class) in slots.iter().zip(classes) {
        if arena.fighters()[slot].class != class {
            arena.change_class(slot, class).unwrap();
        }
    }
    (arena, slots)
}

/// A world's parts with `players` arrivals (playing `classes[i]` when
/// given) where player `i` has `pets[i]` Ghouls out, the oldest first in
/// slot order: (slots, fighters, next id, the players' slots).
fn crowded_parts(
    players: usize,
    classes: &[Class],
    pets: &[usize],
) -> (Vec<Slot>, Vec<Combatant>, u32, Vec<usize>) {
    let (arena, slots) = world_of(players, &[], classes);
    let mut roster = arena.slots().to_vec();
    let mut fighters = arena.fighters().to_vec();
    let mut next = arena.next_id();
    let ghoul = SummonId::named("test_ghoul").unwrap();
    let mut born = 0;
    for (&owner, &count) in slots.iter().zip(pets) {
        for _ in 0..count {
            let at = fighters[owner].position;
            roster.push(Slot {
                occupant: Occupant::Summon,
                id: next,
                home: at,
                home_facing: 0,
                respawn_at: None,
            });
            let class = fighters[owner].class;
            fighters.push(Combatant::summoned(ghoul, owner, class, (at, 0), born));
            next += 1;
            born += 1;
        }
    }
    (roster, fighters, next, slots)
}

/// [`crowded_parts`], restored.
fn crowded(players: usize, classes: &[Class], pets: &[usize]) -> (Arena, Vec<usize>) {
    let (slots, fighters, next, players) = crowded_parts(players, classes, pets);
    let tick = u64::from(next);
    (
        Arena::restore_hub(tick, slots, fighters, next).expect("a valid crowded world"),
        players,
    )
}

/// Two Test Ghouls of the melee fixture `owner`, one after the other, as
/// `(owner, ghoul)`.
fn raise_two(arena: &mut Arena, owner: usize) -> Vec<(usize, usize)> {
    let raise = cast(SpellId::named("test_raise"), owner);
    let mut ghouls = raised(&arena.advance(&inputs(&[(owner, raise)])));
    for _ in 0..TICKS_PER_SECOND {
        arena.advance(&[]);
    }
    ghouls.extend(raised(&arena.advance(&inputs(&[(owner, raise)]))));
    assert_eq!(ghouls.len(), 2);
    ghouls
}

fn assert_valid(arena: &Arena) {
    assert!(valid_hub_roster(
        arena.slots(),
        arena.fighters(),
        arena.next_id()
    ));
    assert!(
        Arena::restore_hub(
            arena.tick(),
            arena.slots().to_vec(),
            arena.fighters().to_vec(),
            arena.next_id()
        )
        .is_some()
    );
}

/// The user's report of 2026-12-15: summons did not rise in the hub. Each
/// summoning class's pets rise there in slots of their own, a pet's, with
/// fresh ids, on the friendly team, and fight the training enemies.
#[test]
fn every_summoning_class_raises_its_pets_in_the_hub() {
    // The melee fixture's Test Ghouls (no roster class has a pack since the
    // Necromancer's redesign), which claw the training enemy beside their
    // owner.
    let (mut arena, players) = world_of(1, &[NEAR_DUMMY], &[Class::TestMelee]);
    let necro = players[0];
    let next = arena.next_id();
    let ghouls = raise_two(&mut arena, necro);
    for (index, &(owner, ghoul)) in ghouls.iter().enumerate() {
        assert_eq!(owner, necro);
        assert_eq!(arena.slots()[ghoul].occupant, Occupant::Summon);
        assert_eq!(arena.slots()[ghoul].id, next + index as u32);
        assert_eq!(arena.team(ghoul), Some(0));
        assert_eq!(arena.fighters()[ghoul].unit.unwrap().owner, necro);
    }
    assert_valid(&arena);
    let mut clawed = false;
    for _ in 0..5 * TICKS_PER_SECOND {
        let events = arena.advance(&[]);
        clawed |= ghouls.iter().any(|&(_, ghoul)| {
            events.iter().any(|event| {
                matches!(*event, ArenaEvent::Hit { actor, target, source: Source::AutoAttack, .. }
                    if actor == ghoul && arena.slots()[target].occupant == Occupant::TrainingEnemy)
            })
        });
        assert_valid(&arena);
    }
    assert!(clawed, "the Ghouls claw a training enemy");
    assert!(arena.fighters()[0].health >= 1, "it never falls");

    // The Nightblade's Umbral Double: a shade at the training enemy,
    // bound to it, repeating its owner's cuts on it.
    let (mut arena, players) = world_of(1, &[NEAR_DUMMY], &[Class::Nightblade]);
    let blade = players[0];
    let turn = ActorInput {
        facing: Some(TO_DUMMY),
        ..ActorInput::default()
    };
    arena.advance(&inputs(&[(blade, turn)]));
    let events = arena.advance(&inputs(&[(
        blade,
        cast(SpellId::named("umbral_double"), 0),
    )]));
    let shade = match raised(&events)[..] {
        [(owner, shade)] if owner == blade => shade,
        _ => panic!("one shade: {events:?}"),
    };
    assert_eq!(arena.slots()[shade].occupant, Occupant::Summon);
    assert_eq!(
        arena.fighters()[shade].unit.unwrap().order,
        arena_sim::summons::Order::Attack { target: 0 }
    );
    let mut mirrored = false;
    for _ in 0..3 * TICKS_PER_SECOND {
        let events = arena.advance(&inputs(&[(blade, cast(SpellId::named("twinfang_cut"), 0))]));
        mirrored |= struck(&events, shade, 0);
    }
    assert!(mirrored, "the shade repeats a cut on the training enemy");
    assert_valid(&arena);

    // The Wildkeeper's hound: at its side as the first tick begins,
    // and sent at a training enemy it bites it.
    let (mut arena, players) = world_of(1, &[NEAR_DUMMY], &[Class::Wildkeeper]);
    let keeper = players[0];
    assert!(pets_of(&arena, keeper).is_empty(), "not before a tick");
    arena.advance(&[]);
    let hound = match pets_of(&arena, keeper)[..] {
        [hound] => hound,
        ref other => panic!("one hound: {other:?}"),
    };
    assert_eq!(
        arena.fighters()[hound].unit.unwrap().kind,
        SummonId::named("rootbound_hound").unwrap()
    );
    assert_valid(&arena);
    arena.advance(&inputs(&[(
        keeper,
        cast(SpellId::named("send_the_hound"), 0),
    )]));
    let mut bitten = false;
    for _ in 0..5 * TICKS_PER_SECOND {
        bitten |= struck(&arena.advance(&[]), hound, 0);
    }
    assert!(bitten, "the hound bites the training enemy it was sent at");
    assert_eq!(pets_of(&arena, keeper), vec![hound], "one hound only");

    // A class change takes the old class's pets.
    arena.change_class(keeper, Class::Necromancer).unwrap();
    assert!(pets_of(&arena, keeper).is_empty());
    assert_eq!(arena.slots()[hound].occupant, Occupant::Vacant);
    arena.advance(&[]);
    assert!(
        pets_of(&arena, keeper).is_empty(),
        "no hound for a Necromancer"
    );
    assert_valid(&arena);
}

/// A companion goes with its owner's fall and comes back as they stand up.
#[test]
fn a_companion_comes_back_with_its_owner() {
    let (mut arena, players) = world_of(1, &[NEAR_DUMMY], &[Class::Wildkeeper]);
    let keeper = players[0];
    arena.advance(&[]);
    let hound = pets_of(&arena, keeper)[0];
    // The keeper falls (as only a test can make them in the hub).
    let mut fighters = arena.fighters().to_vec();
    fighters[keeper].health = 0;
    let mut arena = Arena::restore_hub(
        arena.tick(),
        arena.slots().to_vec(),
        fighters,
        arena.next_id(),
    )
    .unwrap();
    let events = arena.advance(&[]);
    assert!(events.contains(&ArenaEvent::Despawned {
        actor: hound,
        why: Despawn::OwnerDied
    }));
    arena.advance(&[]);
    assert_eq!(arena.slots()[hound].occupant, Occupant::Vacant);
    while arena.fighters()[keeper].health == 0 {
        assert!(pets_of(&arena, keeper).is_empty());
        arena.advance(&[]);
    }
    assert_eq!(pets_of(&arena, keeper).len(), 1, "back with its owner");
    assert_valid(&arena);
}

/// A leaver's pets go at once, their slots vacant; casts at them end.
#[test]
fn a_leavers_pets_go_with_them() {
    let next_to = Position {
        x: NEAR_DUMMY.x + 2_000,
        z: NEAR_DUMMY.z,
    };
    let (mut arena, players) = world_of(
        2,
        &[NEAR_DUMMY, next_to],
        &[Class::TestMelee, Class::DEFAULT],
    );
    let (necro, healer) = (players[0], players[1]);
    let ghouls: Vec<usize> = raise_two(&mut arena, necro)
        .into_iter()
        .map(|(_, ghoul)| ghoul)
        .collect();
    assert_eq!(ghouls.len(), 2);
    // A heal on a Ghoul is under way as its owner leaves.
    arena.advance(&inputs(&[(
        healer,
        cast(SpellId::named("mend"), ghouls[0]),
    )]));
    assert!(arena.fighters()[healer].active_cast.is_some());
    let events = arena.leave(necro).unwrap();
    assert!(events.contains(&ArenaEvent::CastInterrupted {
        actor: healer,
        spell: SpellId::named("mend"),
        reason: InterruptReason::TargetDead,
        by: None,
    }));
    assert!(!events.iter().any(|event| matches!(
        event,
        ArenaEvent::Despawned { .. } | ArenaEvent::Died { .. }
    )));
    for &ghoul in &ghouls {
        assert_eq!(arena.slots()[ghoul], Slot::VACANT);
        assert_eq!(arena.fighters()[ghoul], vacant_fighter());
    }
    assert_valid(&arena);
}

/// A pet that is gone (its lifetime over, or fallen) never stands up
/// again: its slot falls vacant as the next tick begins.
#[test]
fn a_gone_pet_never_stands_up_again() {
    let (mut arena, players) = world_of(1, &[NEAR_DUMMY], &[Class::TestMelee]);
    let necro = players[0];
    let pair = raise_two(&mut arena, necro);
    let ((_, ghoul), (_, other)) = (pair[0], pair[1]);
    // One falls (as only a test can make it in the hub).
    let mut fighters = arena.fighters().to_vec();
    fighters[other].health = 0;
    let mut arena = Arena::restore_hub(
        arena.tick(),
        arena.slots().to_vec(),
        fighters,
        arena.next_id(),
    )
    .unwrap();
    assert_eq!(arena.slots()[other].respawn_at, None);
    arena.advance(&[]);
    assert_eq!(arena.slots()[other], Slot::VACANT, "a fallen pet is gone");
    // The other dissolves at its lifetime's end, and its slot stays empty.
    let mut expired = None;
    for _ in 0..25 * TICKS_PER_SECOND {
        let tick = arena.tick();
        let events = arena.advance(&[]);
        if events.contains(&ArenaEvent::Despawned {
            actor: ghoul,
            why: Despawn::Expired,
        }) {
            expired = Some(tick);
            assert_eq!(
                arena.slots()[ghoul].occupant,
                Occupant::Summon,
                "to the tick's end"
            );
            assert_eq!(arena.slots()[ghoul].respawn_at, None);
        }
        if expired.is_some_and(|at| arena.tick() > at + 1) {
            assert_eq!(arena.slots()[ghoul], Slot::VACANT);
        }
        assert_valid(&arena);
    }
    assert!(expired.is_some());
}

/// Players come first: an arrival into a roster full of pets takes the
/// slot of the oldest pet of the player with the most out.
#[test]
fn an_arrival_into_a_world_full_of_pets_frees_a_pets_slot() {
    // Three players with 18, 18 and 16 Ghouls fill every place.
    let (mut arena, players) = crowded(3, &[], &[18, 18, 16]);
    assert_eq!(arena.fighters().len(), MAX_ROSTER);
    assert_valid(&arena);
    let oldest = POSTS + 3;
    assert_eq!(arena.fighters()[oldest].unit.unwrap().owner, players[0]);
    let (slot, events) = arena.arrive().expect("a join never fails for pets");
    assert_eq!(slot, oldest);
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(arena.slots()[slot].occupant, Occupant::Player);
    assert_eq!(pets_of(&arena, players[0]).len(), 17);
    assert_eq!(pets_of(&arena, players[1]).len(), 18);
    assert_eq!(arena.players(), 4);
    assert_eq!(arena.fighters().len(), MAX_ROSTER);
    assert_valid(&arena);
    arena.advance(&[]);
    assert_valid(&arena);
}

/// A full world (ADR 0110 amended, proposed): a rising pet takes the place
/// of the oldest pet of the player with the most out, if they have more
/// than the raiser would after it rose; otherwise it does not rise.
#[test]
fn a_full_world_shares_its_pet_places_fairly() {
    assert_eq!(HUB_PET_PLACES, 35);
    let classes = [Class::DEFAULT, Class::TestMelee];
    // A hound, another unit than the crowd's, whose own cap is no matter.
    let raise = |arena: &mut Arena, raiser: usize| {
        arena.advance(&inputs(&[(
            raiser,
            cast(SpellId::named("test_call_hound"), raiser),
        )]))
    };
    // 20 players, two of them with 18 and 17 Ghouls: every place is held.
    let mut pets = vec![18, 0, 17];
    pets.resize(HUB_PLAYER_CAP, 0);
    let (mut arena, players) = crowded(HUB_PLAYER_CAP, &classes, &pets);
    assert_eq!(arena.fighters().len(), MAX_ROSTER);
    let raiser = players[1];
    let oldest = POSTS + HUB_PLAYER_CAP;
    assert_eq!(arena.fighters()[oldest].unit.unwrap().owner, players[0]);
    let events = raise(&mut arena, raiser);
    assert!(events.contains(&ArenaEvent::Despawned {
        actor: oldest,
        why: Despawn::Replaced,
    }));
    assert_eq!(raised(&events), vec![(raiser, oldest)]);
    assert_eq!(arena.fighters()[oldest].unit.unwrap().owner, raiser);
    assert_eq!(pets_of(&arena, players[0]).len(), 17);
    assert_eq!(pets_of(&arena, raiser).len(), 1);
    assert_valid(&arena);

    // A raiser with 17 out, beside a player with 18: 18 is not more than
    // the raiser would have, so nothing rises and nothing is replaced.
    let mut pets = vec![18, 17, 0];
    pets.resize(HUB_PLAYER_CAP, 0);
    let (mut arena, players) = crowded(HUB_PLAYER_CAP, &classes, &pets);
    let before = arena.fighters().len();
    let events = raise(&mut arena, players[1]);
    assert!(raised(&events).is_empty(), "{events:?}");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Despawned { .. }))
    );
    assert_eq!(arena.fighters().len(), before);
    assert_eq!(pets_of(&arena, players[0]).len(), 18);
    assert_valid(&arena);
}

/// The roster check (shared with the wire): a pet's slot holds a summon
/// owned by a player's slot, never waiting to stand up, each player
/// within their limit; nobody else is a summon.
#[test]
fn a_pets_slot_is_checked() {
    let (slots, fighters, next, players) = crowded_parts(2, &[], &[1]);
    let pet = slots.len() - 1;
    assert!(valid_hub_roster(&slots, &fighters, next));
    let with_owner = |owner: usize| {
        let mut fighters = fighters.clone();
        fighters[pet].unit.as_mut().unwrap().owner = owner;
        valid_hub_roster(&slots, &fighters, next)
    };
    assert!(with_owner(players[1]), "any player");
    assert!(!with_owner(0), "not a training enemy");
    assert!(!with_owner(DUMMIES), "not a healing dummy");
    assert!(!with_owner(pet), "not a pet");
    // An owner's slot left vacant.
    let mut vacant = slots.clone();
    let mut gone = fighters.clone();
    vacant[players[0]] = Slot::VACANT;
    gone[players[0]] = vacant_fighter();
    assert!(!valid_hub_roster(&vacant, &gone, next));
    // A pet's slot without a summon, a summon in a player's slot.
    let mut plain = fighters.clone();
    plain[pet] = Combatant::new(slots[pet].home, 0);
    assert!(!valid_hub_roster(&slots, &plain, next));
    let mut player = slots.clone();
    player[pet].occupant = Occupant::Player;
    assert!(!valid_hub_roster(&player, &fighters, next));
    // A pet waiting to stand up.
    let mut waiting = slots.clone();
    waiting[pet].respawn_at = Some(5);
    assert!(!valid_hub_roster(&waiting, &fighters, next));
    // An order at a vacant slot.
    let mut ordered = fighters.clone();
    {
        let unit = ordered[pet].unit.as_mut().unwrap();
        unit.order = arena_sim::summons::Order::Guard { ally: players[1] };
        unit.order_until = 1_000;
    }
    assert!(valid_hub_roster(&slots, &ordered, next));
    let mut left = slots.clone();
    left[players[1]] = Slot::VACANT;
    ordered[players[1]] = vacant_fighter();
    assert!(!valid_hub_roster(&left, &ordered, next));
    // A player's engagement; a pet's at a friend.
    let mut engaged = fighters.clone();
    engaged[players[0]].engaged = Some(arena_sim::arena::Engaged {
        actor: 0,
        chosen: true,
    });
    assert!(!valid_hub_roster(&slots, &engaged, next));
    let mut engaged = fighters.clone();
    engaged[pet].engaged = Some(arena_sim::arena::Engaged {
        actor: 0,
        chosen: false,
    });
    assert!(valid_hub_roster(&slots, &engaged, next));
    engaged[pet].engaged = Some(arena_sim::arena::Engaged {
        actor: players[1],
        chosen: false,
    });
    assert!(!valid_hub_roster(&slots, &engaged, next));
    // One player past their limit (`summons.max_per_team`).
    let (slots, fighters, next, _) = crowded_parts(1, &[], &[19]);
    assert!(!valid_hub_roster(&slots, &fighters, next));
}

// ---- Healing dummies (ADR 0075 amended, 2026-12-15) -------------------

const NEAR_HEALING: Position = Position {
    x: HEALING_POSTS[0].0.x,
    z: HEALING_POSTS[0].0.z + 3_000,
};

/// The user's request of 2026-12-15: healing dummies are friendly, start
/// at 1 health, take heals, never harm, and once full drop back to 1 a
/// second later, not before.
#[test]
fn healing_dummies_fill_and_drop_back_to_one() {
    let dummy = DUMMIES;
    let (mut arena, players) = world(1, &[NEAR_HEALING]);
    let healer = players[0];
    let full = max_health(Class::DEFAULT);
    assert_eq!(arena.fighters()[dummy].health, 1);
    // Harmful at it: refused, as at a friend.
    let events = arena.advance(&inputs(&[(healer, cast(SpellId::named("pulse"), dummy))]));
    assert_eq!(rejected(&events, healer), vec![Rejection::InvalidTarget]);
    assert_valid(&arena);
    // A heal lands; every state on the way is one the wire takes.
    let mut healed = false;
    for _ in 0..3 * TICKS_PER_SECOND {
        let events = arena.advance(&inputs(&[(healer, cast(SpellId::named("mend"), dummy))]));
        assert_valid(&arena);
        healed |= events.iter().any(|event| {
            matches!(*event, ArenaEvent::Healed { actor, target, .. } if actor == healer && target == dummy)
        });
    }
    assert!(healed);
    assert!(arena.fighters()[dummy].health > 1);
    // Its inputs are refused; it stands on its post.
    let events = arena.advance(&inputs(&[(
        dummy,
        ActorInput {
            movement: Some(Axes { x: 1_000, z: 0 }),
            ..ActorInput::default()
        },
    )]));
    assert_eq!(rejected(&events, dummy), vec![Rejection::InvalidActor]);
    assert_eq!(arena.fighters()[dummy].position, HEALING_POSTS[0].0);

    // One short of full, a heal fills it: full for a second, then 1.
    let mut fighters = arena.fighters().to_vec();
    fighters[dummy].health = full - 1;
    let mut arena = Arena::restore_hub(
        arena.tick(),
        arena.slots().to_vec(),
        fighters,
        arena.next_id(),
    )
    .unwrap();
    while arena.fighters()[dummy].health < full {
        arena.advance(&inputs(&[(healer, cast(SpellId::named("mend"), dummy))]));
        assert_valid(&arena);
    }
    let reset = arena_sim::data::CombatData::embedded()
        .rules()
        .hub
        .healing_dummy_reset_ticks();
    assert_eq!(reset, TICKS_PER_SECOND);
    // States after each tick: the one the heal filled it, then each
    // until it drops.
    let mut full_states = 1;
    loop {
        arena.advance(&[]);
        assert_valid(&arena);
        if arena.fighters()[dummy].health != full {
            break;
        }
        full_states += 1;
        assert!(full_states <= reset);
    }
    assert_eq!(full_states, reset, "full for exactly a second");
    assert_eq!(arena.fighters()[dummy].health, 1);
    assert!(arena.fighters()[dummy].auras.is_empty());
    assert_eq!(arena.slots()[dummy].respawn_at, None);
    assert_eq!(arena.fighters()[dummy].position, HEALING_POSTS[0].0);
    // Left alone at 1, it stays at 1 (no regeneration, no heal at rest).
    for _ in 0..10 * TICKS_PER_SECOND {
        arena.advance(&[]);
        assert_valid(&arena);
    }
    assert_eq!(arena.fighters()[dummy].health, 1);
}

/// A healing dummy waits to drop back only while it is full: health taken
/// from it within the wait (the Bloodbinder's Exchanged Hearts swaps it
/// with a hurt ally's) stops the wait, every state stays one the wire
/// takes, and the wait starts over the next time it is full (the
/// fresh-eyes review of 2026-12-16).
#[test]
fn a_healing_dummy_that_loses_health_while_full_stops_waiting() {
    let dummy = DUMMIES;
    let (arena, players) = world_of(1, &[NEAR_HEALING], &[Class::Bloodbinder]);
    let binder = players[0];
    let full = arena.fighters()[dummy].max_health();
    // The dummy full, the Bloodbinder at a third of its health.
    let mut fighters = arena.fighters().to_vec();
    fighters[dummy].health = full;
    let hurt = fighters[binder].max_health() / 3;
    fighters[binder].health = hurt;
    let mut arena = Arena::restore_hub(
        arena.tick(),
        arena.slots().to_vec(),
        fighters,
        arena.next_id(),
    )
    .unwrap();
    arena.advance(&[]);
    assert_valid(&arena);
    let waiting = arena.slots()[dummy].respawn_at.expect("full: it waits");
    // Within the wait, swap hearts with it.
    let swap = cast(SpellId::named("exchanged_hearts"), dummy);
    arena.advance(&inputs(&[(binder, swap)]));
    assert_valid(&arena);
    assert!(arena.tick() < waiting);
    let health = arena.fighters()[dummy].health;
    assert!(health < full && health > 0, "{health}");
    assert_eq!(arena.slots()[dummy].respawn_at, None, "no longer full");
    // It keeps what the swap gave it past the old wait's end.
    while arena.tick() <= waiting + 1 {
        arena.advance(&[]);
        assert_valid(&arena);
    }
    assert_eq!(arena.fighters()[dummy].health, health);
    // Full again, it waits a whole second from then.
    let mut fighters = arena.fighters().to_vec();
    fighters[dummy].health = full;
    let mut arena = Arena::restore_hub(
        arena.tick(),
        arena.slots().to_vec(),
        fighters,
        arena.next_id(),
    )
    .unwrap();
    arena.advance(&[]);
    assert_valid(&arena);
    let reset = arena_sim::data::CombatData::embedded()
        .rules()
        .hub
        .healing_dummy_reset_ticks();
    assert_eq!(
        arena.slots()[dummy].respawn_at,
        Some(arena.tick() - 1 + reset)
    );
}

/// The roster check for healing dummies: never fallen, waiting to drop
/// back only while full, and still on its post.
#[test]
fn a_healing_dummys_slot_is_checked() {
    let arena = Arena::hub();
    let (slots, fighters, next) = (
        arena.slots().to_vec(),
        arena.fighters().to_vec(),
        arena.next_id(),
    );
    let dummy = DUMMIES;
    assert!(valid_hub_roster(&slots, &fighters, next));
    let mut fallen = fighters.clone();
    fallen[dummy].health = 0;
    assert!(!valid_hub_roster(&slots, &fallen, next));
    let mut waiting = slots.clone();
    waiting[dummy].respawn_at = Some(9);
    assert!(!valid_hub_roster(&waiting, &fighters, next));
    let mut full = fighters.clone();
    full[dummy].health = max_health(Class::DEFAULT);
    assert!(valid_hub_roster(&waiting, &full, next));
    let mut moved = fighters.clone();
    moved[dummy].position.x += 10;
    assert!(!valid_hub_roster(&slots, &moved, next));
}

/// Whether `events` show `actor`'s Shadeslip landing it (its teleport).
fn slipped(events: &[ArenaEvent], actor: usize) -> bool {
    events.iter().any(|event| {
        matches!(*event, ArenaEvent::Displaced { actor: a, target, spell, .. }
            if a == actor && target == actor && spell == SpellId::named("shadeslip"))
    })
}

/// Shade Pact's free Shadeslip at a healing dummy (ADR 0114 amended
/// 2026-12-16, the user's decision): one Shadeslip to the pacted unit
/// neither waits for Shadeslip's cooldown nor starts it, whether or not it
/// was cooling down; a second to the same pact pays as ever.
#[test]
fn shade_pact_on_a_healing_dummy_frees_one_shadeslip_from_its_cooldown() {
    let dummy = DUMMIES;
    let slip = SpellId::named("shadeslip");
    let pact = SpellId::named("shade_pact");
    let full = slip.spell().cooldown_ticks;
    let wait = |arena: &mut Arena, ticks: usize| {
        for _ in 0..ticks {
            arena.advance(&[]);
        }
    };

    // Ready: the free one leaves its cooldown at 0; the next starts it.
    let (mut arena, players) = world_of(1, &[NEAR_HEALING], &[Class::Nightblade]);
    let blade = players[0];
    assert!(!arena.is_free_cast(blade, slip, Some(dummy)), "no pact yet");
    let events = arena.advance(&inputs(&[(blade, cast(pact, dummy))]));
    assert_eq!(rejected(&events, blade), vec![]);
    assert!(arena.is_free_cast(blade, slip, Some(dummy)));
    assert!(
        !arena.is_free_cast(blade, slip, Some(0)),
        "a unit without the pact"
    );
    let events = arena.advance(&inputs(&[(blade, cast(slip, dummy))]));
    assert_eq!(rejected(&events, blade), vec![]);
    assert!(slipped(&events, blade));
    assert_eq!(arena.fighters()[blade].cooldown_remaining(slip), 0);
    assert!(!arena.is_free_cast(blade, slip, Some(dummy)), "spent");
    let events = arena.advance(&inputs(&[(blade, cast(slip, dummy))]));
    assert_eq!(rejected(&events, blade), vec![]);
    assert!(slipped(&events, blade));
    let started = arena.fighters()[blade].cooldown_remaining(slip);
    assert!(
        started + 1 >= full && started <= full,
        "{started} of {full}"
    );

    // Cooling down: the free one ignores it and its time left runs on.
    let (mut arena, players) = world_of(1, &[NEAR_HEALING], &[Class::Nightblade]);
    let blade = players[0];
    let events = arena.advance(&inputs(&[(blade, cast(slip, dummy))]));
    assert_eq!(rejected(&events, blade), vec![]);
    wait(&mut arena, 40);
    let events = arena.advance(&inputs(&[(blade, cast(slip, dummy))]));
    assert_eq!(rejected(&events, blade), vec![Rejection::Cooldown]);
    let events = arena.advance(&inputs(&[(blade, cast(pact, dummy))]));
    assert_eq!(rejected(&events, blade), vec![]);
    let cooling = arena.fighters()[blade].cooldown_remaining(slip);
    assert!(cooling > 0);
    let events = arena.advance(&inputs(&[(blade, cast(slip, dummy))]));
    assert_eq!(rejected(&events, blade), vec![]);
    assert!(slipped(&events, blade));
    assert_eq!(
        arena.fighters()[blade].cooldown_remaining(slip),
        cooling - 1
    );
    let events = arena.advance(&inputs(&[(blade, cast(slip, dummy))]));
    assert_eq!(rejected(&events, blade), vec![Rejection::Cooldown]);
}

/// The classes a player may be offered that fight with a weapon.
fn weapon_classes() -> Vec<Class> {
    let classes: Vec<Class> = Class::ALL
        .into_iter()
        .filter(|&class| {
            let kit = class_kit(class);
            kit.playable && kit.auto_attack.is_some()
        })
        .collect();
    assert!(classes.contains(&Class::Gladiator));
    assert!(classes.contains(&Class::Nightblade));
    assert!(classes.contains(&Class::Sunwarden));
    classes
}

/// The ticks (from 0) of `ticks` empty ticks on which `actor`'s weapon hit
/// `target`, asserting it swings at nobody else.
fn swings_at(arena: &mut Arena, actor: usize, target: usize, ticks: u32) -> Vec<u32> {
    let mut at = Vec::new();
    for tick in 0..ticks {
        for event in arena.advance(&[]) {
            if let ArenaEvent::Hit {
                actor: a,
                target: t,
                damage,
                source: Source::AutoAttack,
                ..
            } = event
                && a == actor
            {
                assert_eq!(t, target, "swings only at the enemy it chose");
                assert!(damage > 0);
                at.push(tick);
            }
        }
        assert_valid(arena);
    }
    at
}

/// The user's report of 2026-12-18: auto attacks did not work in the hub.
/// Every weapon class's attack input at a training enemy in reach is
/// accepted, and its weapon swings at the data's cadence (ADR 0099 amended).
#[test]
fn every_weapon_class_swings_at_the_training_enemy_it_attacks() {
    for class in weapon_classes() {
        let attack = class_kit(class).auto_attack.unwrap();
        let (mut arena, players) = world_of(1, &[NEAR_DUMMY], &[class]);
        let me = players[0];
        assert_eq!(arena.can_attack(me, 0), Ok(()), "{class:?}");
        let events = arena.advance(&inputs(&[(
            me,
            ActorInput {
                facing: Some(TO_DUMMY),
                action: ActorInput::attack(0),
                ..ActorInput::default()
            },
        )]));
        assert_eq!(rejected(&events, me), vec![], "{class:?}");
        // The timer starts ready: the first swing is this very tick's.
        assert!(struck(&events, me, 0), "{class:?}");
        assert_eq!(arena.fighters()[me].swing_remaining, attack.swing_ticks - 1);
        let every = attack.swing_ticks;
        assert_eq!(
            swings_at(&mut arena, me, 0, every * 3),
            [every - 1, every * 2 - 1, every * 3 - 1],
            "{class:?}"
        );
        // It is never felled, and it never swings back.
        assert!(arena.fighters()[0].health > 0);
        assert_eq!(
            arena.fighters()[me].health,
            arena.fighters()[me].max_health()
        );
    }
}

/// A spell cast at a training enemy engages the weapon with it, as in a
/// match (ADR 0099).
#[test]
fn a_spell_at_a_training_enemy_starts_the_swings() {
    let (mut arena, players) = world_of(1, &[NEAR_DUMMY], &[Class::Gladiator]);
    let me = players[0];
    let spell = *arena.fighters()[me]
        .kit()
        .iter()
        .find(|&&spell| {
            let def = spell.spell();
            def.cast_ticks == 0
                && !def.applies_breakable_control()
                && arena.can_cast(me, spell, Some(0)).is_ok()
        })
        .expect("an instant at an enemy");
    let facing_it = ActorInput {
        facing: Some(TO_DUMMY),
        ..cast(spell, 0)
    };
    let events = arena.advance(&inputs(&[(me, facing_it)]));
    assert_eq!(rejected(&events, me), vec![]);
    let every = class_kit(Class::Gladiator).auto_attack.unwrap().swing_ticks;
    assert!(!swings_at(&mut arena, me, 0, every + 1).is_empty());
}

/// The hub has no fights to start (ADR 0099): a weapon there never picks an
/// enemy by itself. Someone standing among the training enemies without
/// attacking hits nobody; one who attacked an enemy and stepped over to
/// another keeps to the one it chose, its swings waiting for reach.
#[test]
fn a_weapon_in_the_hub_never_picks_an_enemy_by_itself() {
    for class in weapon_classes() {
        let (mut arena, players) = world_of(1, &[NEAR_DUMMY], &[class]);
        let me = players[0];
        assert!(swings_at(&mut arena, me, 0, 120).is_empty(), "{class:?}");
        assert_eq!(arena.fighters()[me].engaged, None);
        // Engaged with the farther one: the one beside it is left alone.
        arena.advance(&inputs(&[(
            me,
            ActorInput {
                action: ActorInput::attack(1),
                ..ActorInput::default()
            },
        )]));
        assert!(swings_at(&mut arena, me, 1, 120).is_empty(), "{class:?}");
        assert_eq!(arena.fighters()[me].engaged.map(|e| e.actor), Some(1));
    }
}

/// Only training enemies may be attacked in the hub: no player, pet or
/// healing dummy, and no practice post attacks.
#[test]
fn weapons_in_the_hub_never_reach_players_or_healing_dummies() {
    let (mut arena, players) = world_of(
        2,
        &[NEAR_DUMMY, NEAR_DUMMY],
        &[Class::Gladiator, Class::Gladiator],
    );
    let (me, other) = (players[0], players[1]);
    for target in [me, other, DUMMIES] {
        assert_eq!(arena.can_attack(me, target), Err(Rejection::InvalidTarget));
        let events = arena.advance(&inputs(&[(
            me,
            ActorInput {
                action: ActorInput::attack(target),
                ..ActorInput::default()
            },
        )]));
        assert_eq!(rejected(&events, me), vec![Rejection::InvalidTarget]);
        assert_eq!(arena.fighters()[me].engaged, None);
    }
    assert!(arena.can_attack(0, me).is_err(), "a post never attacks");
    // A roster whose player is engaged with a friend is refused.
    let mut fighters = arena.fighters().to_vec();
    for (target, valid) in [(other, false), (DUMMIES, false), (0, true)] {
        fighters[me].engaged = Some(Engaged {
            actor: target,
            chosen: true,
        });
        assert_eq!(
            valid_hub_roster(arena.slots(), &fighters, arena.next_id()),
            valid,
            "{target}"
        );
    }
    // Nor one the rules never leave: picked, not chosen.
    fighters[me].engaged = Some(Engaged {
        actor: 0,
        chosen: false,
    });
    assert!(!valid_hub_roster(arena.slots(), &fighters, arena.next_id()));
}

/// The tank dummy (the user's request of 2026-12-21): the last practice
/// post.
const TANK: usize = POSTS - 1;

fn near_tank(dz: i32) -> Position {
    let (home, _) = arena_sim::hub::TANK_POSTS[0];
    Position {
        x: home.x,
        z: home.z + dz,
    }
}

/// The tank dummy's blows on `target` in `events`, with their damage.
fn tank_blows(events: &[ArenaEvent], target: usize) -> Vec<(u32, Source)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor,
                target: t,
                damage,
                source,
                ..
            } if actor == TANK && t == target => Some((damage, source)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_new_world_has_a_tank_dummy_last_an_enemy_on_its_post() {
    let arena = Arena::hub();
    let (home, facing) = arena_sim::hub::TANK_POSTS[0];
    assert_eq!(arena.slots()[TANK].occupant, Occupant::TankDummy);
    assert!(Occupant::TankDummy.is_post());
    assert_eq!(arena.team(TANK), Some(1));
    assert_eq!(arena.fighters()[TANK].position, home);
    assert_eq!(arena.fighters()[TANK].facing, facing);
    assert!(valid_hub_roster(
        arena.slots(),
        arena.fighters(),
        arena.next_id()
    ));
}

/// It never turns, so it needs no facing as a player's weapon does (ADR
/// 0167): it strikes on either side of its post.
#[test]
fn the_tank_dummy_strikes_all_round() {
    let hub = &arena_sim::data::CombatData::embedded().rules().hub;
    for dz in [-2_000, 2_000] {
        let (mut arena, players) = world(1, &[near_tank(dz)]);
        let blows: Vec<_> = (0..hub.tank_dummy_swing_ticks())
            .flat_map(|_| tank_blows(&arena.advance(&[]), players[0]))
            .collect();
        assert_eq!(blows, [(hub.tank_dummy_damage, Source::AutoAttack)], "{dz}");
    }
}

/// It strikes whoever stands nearest within its reach on each beat of
/// `hub.tank_dummy_swing_ms`, for `hub.tank_dummy_damage`, and leaves
/// alone anyone beyond its reach; it never moves, falls or engages.
#[test]
fn the_tank_dummy_strikes_the_nearest_player_in_reach_on_its_beat() {
    let hub = arena_sim::data::CombatData::embedded().rules().hub.clone();
    let beat = hub.tank_dummy_swing_ticks() as usize;
    let reach = hub.tank_dummy_reach_mm as i32;
    let (mut arena, players) = world(
        3,
        &[
            near_tank(2_000),
            near_tank(-(reach - 1_000)),
            near_tank(reach + 2_000),
        ],
    );
    let (nearest, farther, beyond) = (players[0], players[1], players[2]);
    let mut blows = [Vec::new(), Vec::new(), Vec::new()];
    for _ in 0..beat * 3 {
        let events = arena.advance(&[]);
        for (seen, player) in blows.iter_mut().zip([nearest, farther, beyond]) {
            seen.extend(tank_blows(&events, player));
        }
        assert!(valid_hub_roster(
            arena.slots(),
            arena.fighters(),
            arena.next_id()
        ));
    }
    assert_eq!(
        blows[0],
        vec![(hub.tank_dummy_damage, Source::AutoAttack); 3],
        "one blow a beat on the nearest"
    );
    assert!(blows[1].is_empty(), "only the nearest is struck");
    assert!(blows[2].is_empty(), "nobody beyond its reach");
    let full = max_health(arena.fighters()[nearest].class);
    assert_eq!(
        arena.fighters()[nearest].health,
        full - 3 * hub.tank_dummy_damage
    );
    let (home, facing) = arena_sim::hub::TANK_POSTS[0];
    let tank = &arena.fighters()[TANK];
    assert_eq!((tank.position, tank.facing), (home, facing));
    assert_eq!(tank.engaged, None);
    assert_eq!(tank.swing_remaining, 0);
}

/// Stepping out of its reach ends the blows; a player on its own,
/// anywhere else in the world, is never struck.
#[test]
fn the_tank_dummy_leaves_alone_who_stands_away() {
    let hub = arena_sim::data::CombatData::embedded().rules().hub.clone();
    let beat = hub.tank_dummy_swing_ticks() as usize;
    let (mut arena, players) = world(1, &[NEAR_DUMMY]);
    for _ in 0..beat * 3 {
        let events = arena.advance(&[]);
        assert!(tank_blows(&events, players[0]).is_empty());
    }
}

/// Players may hit it like any training enemy, and it never falls.
#[test]
fn the_tank_dummy_takes_blows_and_never_falls() {
    let (arena, players) = world_of(1, &[near_tank(2_000)], &[Class::Gladiator]);
    let me = players[0];
    let mut fighters = arena.fighters().to_vec();
    fighters[TANK].health = 1;
    let mut arena = Arena::restore_hub(
        arena.tick(),
        arena.slots().to_vec(),
        fighters,
        arena.next_id(),
    )
    .unwrap();
    let mut hit = false;
    for _ in 0..TICKS_PER_SECOND as usize * 4 {
        let events = arena.advance(&inputs(&[(
            me,
            ActorInput {
                action: ActorInput::attack(TANK),
                selected: Some(Some(TANK)),
                ..ActorInput::default()
            },
        )]));
        hit |= struck(&events, me, TANK);
        assert!(arena.fighters()[TANK].health >= 1);
        assert_eq!(arena.slots()[TANK].respawn_at, None);
    }
    assert!(hit, "the player's weapon reached it");
}

/// The user's report of 2026-12-21: a Bloodbinder's Kinbond on a healing
/// dummy vanished a second after heals filled it, as the dummy's reset
/// cleared its auras. The reset keeps the bond (and drops to 1 as ever).
#[test]
fn a_healing_dummy_keeps_its_kinbond_through_its_reset() {
    let dummy = DUMMIES;
    let (mut arena, players) = world_of(1, &[NEAR_HEALING], &[Class::Bloodbinder]);
    let binder = players[0];
    let kinbond = SpellId::named("kinbond");
    let bonded = |arena: &Arena| {
        arena.fighters()[dummy]
            .auras
            .iter()
            .any(|aura| aura.spell == kinbond && aura.caster == binder)
    };
    let events = arena.advance(&inputs(&[(binder, cast(kinbond, dummy))]));
    assert!(rejected(&events, binder).is_empty(), "{events:?}");
    assert!(bonded(&arena));
    // Full: it waits its second, then drops back to 1, still bonded.
    let mut fighters = arena.fighters().to_vec();
    fighters[dummy].health = fighters[dummy].max_health();
    let mut arena = Arena::restore_hub(
        arena.tick(),
        arena.slots().to_vec(),
        fighters,
        arena.next_id(),
    )
    .unwrap();
    let reset = arena_sim::data::CombatData::embedded()
        .rules()
        .hub
        .healing_dummy_reset_ticks();
    for _ in 0..reset + 3 {
        arena.advance(&[]);
        assert_valid(&arena);
    }
    assert_eq!(arena.fighters()[dummy].health, 1, "it reset");
    assert!(bonded(&arena), "the bond held");
    assert_eq!(
        arena_sim::links::bond_partner(arena.fighters(), binder),
        Some(dummy)
    );
}
