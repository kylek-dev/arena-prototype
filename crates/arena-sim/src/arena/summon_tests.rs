//! Summons and the pet AI (ADR 0110): raising beside the caster or each
//! enemy hit, caps (raised by an aura) with the oldest replaced, lifetimes,
//! dying with the owner, rounds decided by players only, the AI's target
//! rules (never breaking its owner's fear or incapacitate), attack and
//! guard orders, consuming summons for a scaled shield, the refusal
//! without summons, pet resource triggers, and determinism. The melee
//! fixture's summon spells are the subjects; amounts come from the data.

use super::*;
use crate::map::fixture;
use crate::spells::SummonId;

/// A match of the melee fixture, `team_size` a side, standing in a line a
/// little apart (even actors one team, odd the other).
fn fixture_match(team_size: usize, swings: bool) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(swings);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
    }
    arena
}

fn try_cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let spell = SpellId::named(spell);
    turn_to(arena, actor, target);
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target: Some(target),
    }])
}

fn cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let events = try_cast(arena, actor, spell, target);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    events
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn ghoul() -> SummonId {
    SummonId::named("test_ghoul").unwrap()
}

fn summoned(events: &[ArenaEvent]) -> Vec<usize> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .collect()
}

fn despawned(events: &[ArenaEvent]) -> Vec<(usize, Despawn)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Despawned { actor, why } => Some((actor, why)),
            _ => None,
        })
        .collect()
}

fn died(events: &[ArenaEvent], who: usize) -> bool {
    events
        .iter()
        .any(|event| matches!(*event, ArenaEvent::Died { actor, .. } if actor == who))
}

fn momentum(arena: &Arena, actor: usize) -> u32 {
    let slot = class_kit(Class::TestMelee)
        .slot(crate::classes::Resource::Momentum)
        .unwrap();
    arena.fighters[actor].resources.as_slice()[slot]
}

/// Raises `count` Test Ghouls for `owner`, returning their actors.
fn raise(arena: &mut Arena, owner: usize, count: usize) -> Vec<usize> {
    (0..count)
        .flat_map(|_| summoned(&cast(arena, owner, "test_raise", owner)))
        .collect()
}

#[test]
fn a_summon_rises_beside_its_owner_on_its_team_with_its_kinds_numbers() {
    let mut arena = fixture_match(1, false);
    let events = cast(&mut arena, 0, "test_raise", 0);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Summoned { actor: 0, unit: 2, kind, .. } if kind == ghoul()
    )));
    let unit = &arena.fighters[2];
    let def = ghoul().unit();
    assert_eq!(unit.unit.unwrap().owner, 0);
    assert_eq!(unit.health, def.max_health);
    assert_eq!(unit.max_health(), def.max_health);
    let rules = crate::data::CombatData::embedded().rules();
    assert_eq!(
        def.max_health,
        rules.summons.reference_health * 20 / 100,
        "the fixture's 20% of the reference pool"
    );
    let gap = arena.fighters[0]
        .position
        .distance_squared(unit.position)
        .unsigned_abs()
        .isqrt();
    assert!(gap > 0 && gap <= (2 * BODY_RADIUS) as u64 + 1, "{gap}");
    assert_eq!(arena.seats(), 2);
    assert_eq!(arena.owned(0, ghoul()).collect::<Vec<_>>(), vec![2]);
    // The next one keeps its owner's parity: a gone place pads the other
    // team's.
    assert_eq!(raise(&mut arena, 0, 1), vec![4]);
    assert_eq!(arena.fighters.len(), 5);
    assert_eq!(arena.fighters[3].health, 0);
    assert!(valid_fighters(&arena.fighters));
    // An enemy's takes the odd place.
    assert_eq!(raise(&mut arena, 1, 1), vec![3]);
    assert!(valid_fighters(&arena.fighters));
}

#[test]
fn past_its_cap_the_oldest_is_replaced_and_an_aura_raises_the_cap() {
    let mut arena = fixture_match(1, false);
    let first = raise(&mut arena, 0, 3);
    assert_eq!(arena.unit_cap(0, ghoul()), 3);
    let events = cast(&mut arena, 0, "test_raise", 0);
    assert_eq!(despawned(&events), vec![(first[0], Despawn::Replaced)]);
    assert!(!died(&events, first[0]), "a replaced summon did not die");
    // The new one takes a place of its own: the one the oldest left this
    // tick waits a tick.
    let new = summoned(&events);
    assert_eq!(new.len(), 1);
    assert_ne!(new[0], first[0]);
    assert_eq!(arena.owned(0, ghoul()).count(), 3);
    // Test Command (Gravetide's shape) raises the cap by 2.
    cast(&mut arena, 0, "test_command", 0);
    assert_eq!(arena.unit_cap(0, ghoul()), 5);
    let events: Vec<_> = (0..2)
        .flat_map(|_| cast(&mut arena, 0, "test_raise", 0))
        .collect();
    assert!(despawned(&events).is_empty());
    assert_eq!(arena.owned(0, ghoul()).count(), 5);
}

#[test]
fn a_summon_dissolves_at_the_end_of_its_lifetime_without_dying() {
    let mut arena = fixture_match(1, false);
    let unit = raise(&mut arena, 0, 1)[0];
    let lifetime = ghoul().unit().lifetime_ticks;
    let events = idle(&mut arena, lifetime - 2);
    assert!(despawned(&events).is_empty());
    let events = idle(&mut arena, 2);
    assert_eq!(despawned(&events), vec![(unit, Despawn::Expired)]);
    assert!(!died(&events, unit));
    assert_eq!(arena.fighters[unit].health, 0);
    assert_eq!(arena.owned(0, ghoul()).count(), 0);
}

#[test]
fn summons_go_with_their_owner_and_never_keep_a_team_in_the_round() {
    let mut arena = fixture_match(1, false);
    let units = raise(&mut arena, 0, 2);
    arena.fighters[0].health = 1;
    // Test Burst kills the owner: its summons go the same tick, and the
    // round is the other team's.
    let events = cast(&mut arena, 1, "test_burst", 0);
    assert!(died(&events, 0));
    let gone = despawned(&events);
    for unit in units {
        assert!(gone.contains(&(unit, Despawn::OwnerDied)), "{events:?}");
        assert!(!died(&events, unit));
    }
    assert_eq!(arena.result(), Some(RoundResult::Won { team: 1 }));
}

#[test]
fn a_summon_killed_by_an_enemy_dies_and_feeds_its_owners_pet_death_gain() {
    let mut arena = fixture_match(1, false);
    let unit = raise(&mut arena, 0, 1)[0];
    arena.fighters[unit].health = 1;
    let before = momentum(&arena, 0);
    let events = cast(&mut arena, 1, "test_burst", unit);
    assert!(died(&events, unit), "{events:?}");
    assert!(despawned(&events).is_empty());
    assert_eq!(momentum(&arena, 0), before + 10);
    assert_eq!(arena.result(), None);
}

#[test]
fn the_pet_ai_chases_its_owners_target_and_its_claws_feed_the_owner() {
    let mut arena = fixture_match(2, true);
    // The owner and its target out of each other's weapon reach.
    arena.fighters[3].position.x += 8_000;
    let unit = raise(&mut arena, 0, 1)[0];
    // The owner casts at enemy 3: the ghoul's focus.
    cast(&mut arena, 0, "test_burst", 3);
    assert_eq!(arena.fighters[unit].unit.unwrap().focus, Some(3));
    let events = idle(&mut arena, 90);
    let claws: Vec<_> = events
        .iter()
        .filter(|event| {
            matches!(
                **event,
                ArenaEvent::Hit { actor, source: Source::AutoAttack, .. } if actor == unit
            )
        })
        .collect();
    assert!(!claws.is_empty(), "the ghoul reached and clawed");
    assert!(
        claws
            .iter()
            .all(|event| matches!(**event, ArenaEvent::Hit { target: 3, .. }))
    );
    assert!(momentum(&arena, 0) >= 2 * claws.len() as u32);
}

#[test]
fn the_pet_ai_never_breaks_its_owners_incapacitate_and_falls_back_to_the_nearest() {
    let mut arena = fixture_match(2, true);
    let unit = raise(&mut arena, 0, 1)[0];
    // The owner saps enemy 1, standing beside it.
    cast(&mut arena, 0, "test_melee_sap", 1);
    let events = idle(&mut arena, 90);
    assert!(!events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Hit { actor, target: 1, .. } if actor == unit
    )));
    assert!(
        arena.fighters[1]
            .auras
            .controls()
            .has(Control::Incapacitate),
        "the sap held"
    );
    assert_eq!(
        arena.fighters[unit].engaged.map(|engaged| engaged.actor),
        Some(3),
        "the nearest enemy not held"
    );
}

#[test]
fn a_summon_beyond_its_leash_walks_back_to_its_owner() {
    let mut arena = fixture_match(1, false);
    let unit = raise(&mut arena, 0, 1)[0];
    // The only enemy far past the leash.
    arena.fighters[1].position.x -= 40_000;
    arena.fighters[unit].position.x += 5_000;
    idle(&mut arena, 60);
    let gap = arena.fighters[0]
        .position
        .distance_squared(arena.fighters[unit].position)
        .unsigned_abs()
        .isqrt();
    assert!(gap <= u64::from(ghoul().unit().follow_mm) + 300, "{gap}");
    assert_eq!(arena.fighters[unit].engaged, None);
}

#[test]
fn an_attack_order_needs_a_summon_and_sends_them_at_its_target_faster() {
    let mut arena = fixture_match(2, true);
    let events = try_cast(&mut arena, 0, "test_unleash", 3);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Rejected {
            actor: 0,
            reason: Rejection::NoSummons
        }
    )));
    assert_eq!(
        arena.can_cast(0, SpellId::named("test_unleash"), Some(3)),
        Err(Rejection::NoSummons)
    );
    let units = raise(&mut arena, 0, 2);
    cast(&mut arena, 0, "test_unleash", 3);
    let base = ghoul().unit().swing_ticks;
    for &unit in &units {
        let state = arena.fighters[unit].unit.unwrap();
        assert_eq!(state.order, crate::summons::Order::Attack { target: 3 });
        assert_eq!(state.swing_ticks(arena.tick), base * 100 / 150);
    }
    idle(&mut arena, 2);
    for &unit in &units {
        assert_eq!(
            arena.fighters[unit].engaged,
            Some(Engaged {
                actor: 3,
                chosen: true
            })
        );
    }
    // The order ends with its duration.
    idle(&mut arena, 6 * 30);
    let state = arena.fighters[units[0]].unit.unwrap();
    assert_eq!(state.order_at(arena.tick), crate::summons::Order::Free);
    assert_eq!(state.swing_ticks(arena.tick), base);
}

#[test]
fn a_guard_order_sends_at_most_its_count_to_follow_the_ally() {
    let mut arena = fixture_match(2, false);
    let units = raise(&mut arena, 0, 3);
    // Ally 2 walks off; two ghouls follow it.
    arena.fighters[2].position.x -= 12_000;
    cast(&mut arena, 0, "test_wardens", 2);
    let guarding: Vec<_> = units
        .iter()
        .filter(|&&unit| {
            arena.fighters[unit].unit.unwrap().order == crate::summons::Order::Guard { ally: 2 }
        })
        .collect();
    assert_eq!(guarding.len(), 2);
    idle(&mut arena, 90);
    let follow = u64::from(ghoul().unit().follow_mm) + 300;
    for &&unit in &guarding {
        let gap = arena.fighters[2]
            .position
            .distance_squared(arena.fighters[unit].position)
            .unsigned_abs()
            .isqrt();
        assert!(gap <= follow, "{gap}");
    }
}

#[test]
fn consuming_every_summon_scales_the_shield_and_none_is_refused() {
    let shield = |arena: &Arena| {
        arena.fighters[0]
            .auras
            .iter()
            .find(|aura| aura.spell == SpellId::named("test_ossuary"))
            .map(|aura| aura.amount)
    };
    let max = class_kit(Class::TestMelee).max_health;
    let mut arena = fixture_match(1, false);
    let events = try_cast(&mut arena, 0, "test_ossuary", 0);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Rejected {
            reason: Rejection::NoSummons,
            ..
        }
    )));
    assert_eq!(shield(&arena), None);
    let one = raise(&mut arena, 0, 1);
    let events = cast(&mut arena, 0, "test_ossuary", 0);
    assert_eq!(despawned(&events), vec![(one[0], Despawn::Consumed)]);
    assert_eq!(shield(&arena), Some(3 + max * 8 / 100));
    let mut arena = fixture_match(1, false);
    let three = raise(&mut arena, 0, 3);
    let events = cast(&mut arena, 0, "test_ossuary", 0);
    assert_eq!(despawned(&events).len(), 3);
    assert!(three.iter().all(|&unit| !died(&events, unit)));
    assert_eq!(shield(&arena), Some(3 + max * 24 / 100));
    assert_eq!(arena.owned(0, ghoul()).count(), 0);
}

fn set_momentum(arena: &mut Arena, actor: usize, amount: u32) {
    let slot = class_kit(Class::TestMelee)
        .slot(crate::classes::Resource::Momentum)
        .unwrap();
    arena.fighters[actor].resources.as_mut_slice()[slot] = amount;
}

#[test]
fn an_area_summon_raises_one_beside_each_enemy_it_hits_each_paid_for() {
    let mut arena = fixture_match(2, false);
    set_momentum(&mut arena, 0, 25);
    let events = cast(&mut arena, 0, "test_hands", 0);
    let units = summoned(&events);
    assert_eq!(units.len(), 2, "{events:?}");
    for (unit, enemy) in units.iter().zip([1, 3]) {
        let gap = arena.fighters[enemy]
            .position
            .distance_squared(arena.fighters[*unit].position)
            .unsigned_abs()
            .isqrt();
        assert!(gap <= (2 * BODY_RADIUS) as u64 + 1, "{gap}");
    }
    assert_eq!(momentum(&arena, 0), 5, "10 a ghoul");
}

#[test]
fn an_area_summon_raises_its_minimum_when_it_hits_anyone_and_skips_the_unpaid() {
    // One enemy hit: the minimum of two, both beside it.
    let mut arena = fixture_match(1, false);
    set_momentum(&mut arena, 0, 30);
    let events = cast(&mut arena, 0, "test_hands", 0);
    let units = summoned(&events);
    assert_eq!(units.len(), 2, "{events:?}");
    assert_eq!(momentum(&arena, 0), 10);
    // Enough for one: the other does not rise, and replaces nothing.
    let mut arena = fixture_match(1, false);
    set_momentum(&mut arena, 0, 15);
    assert_eq!(summoned(&cast(&mut arena, 0, "test_hands", 0)).len(), 1);
    assert_eq!(momentum(&arena, 0), 5);
    let events = cast(&mut arena, 0, "test_hands", 0);
    assert!(summoned(&events).is_empty() && despawned(&events).is_empty());
    assert_eq!(momentum(&arena, 0), 5);
    // No enemy hit: none rise and nothing is paid.
    let mut arena = fixture_match(1, false);
    arena.fighters[1].position.x += 20_000;
    set_momentum(&mut arena, 0, 30);
    assert!(summoned(&cast(&mut arena, 0, "test_hands", 0)).is_empty());
    assert_eq!(momentum(&arena, 0), 30);
}

#[test]
fn a_guard_order_without_summons_raises_one_beside_the_ally_to_guard() {
    let mut arena = fixture_match(2, false);
    arena.fighters[2].position.x -= 12_000;
    let events = cast(&mut arena, 0, "test_wardens", 2);
    let units = summoned(&events);
    assert_eq!(units.len(), 1, "{events:?}");
    let unit = units[0];
    let gap = arena.fighters[2]
        .position
        .distance_squared(arena.fighters[unit].position)
        .unsigned_abs()
        .isqrt();
    assert!(gap <= (2 * BODY_RADIUS) as u64 + 1, "{gap}");
    assert_eq!(
        arena.fighters[unit].unit.unwrap().order,
        crate::summons::Order::Guard { ally: 2 }
    );
    // With one, none rises.
    assert!(summoned(&cast(&mut arena, 0, "test_wardens", 2)).is_empty());
    assert_eq!(arena.owned(0, ghoul()).count(), 1);
    // It strikes an enemy that comes in reach, though its AI sends it at
    // nobody (ADR 0110); only a player's weapon never picks (ADR 0099).
    arena.set_auto_attacks(true);
    arena.fighters[1].position = arena.fighters[unit].position;
    let struck = (0..60).any(|_| {
        arena.step(&[]).iter().any(
            |event| matches!(*event, ArenaEvent::Hit { actor, target: 1, .. } if actor == unit),
        )
    });
    assert!(struck);
}

#[test]
fn a_stun_lasts_longer_with_a_summon_beside_its_target() {
    let clutch = |near: bool| {
        let mut arena = fixture_match(1, false);
        let unit = raise(&mut arena, 0, 1)[0];
        let at = arena.fighters[1].position;
        arena.fighters[unit].position = Position {
            x: at.x + if near { 1_000 } else { 6_000 },
            z: at.z,
        };
        cast(&mut arena, 0, "test_clutch", 1);
        arena.fighters[1]
            .auras
            .iter()
            .find(|aura| aura.spell == SpellId::named("test_clutch"))
            .map(|aura| aura.remaining_ticks)
            .unwrap()
    };
    let (near, far) = (clutch(true), clutch(false));
    assert_eq!(near - far, 45, "4 s against 2.5 s: {near} {far}");
}

#[test]
fn a_shared_self_spell_lands_on_the_casters_summons_too() {
    let mut arena = fixture_match(1, false);
    let unit = raise(&mut arena, 0, 1)[0];
    let other = raise(&mut arena, 1, 1)[0];
    let spell = SpellId::named("test_unchain");
    let bears = |arena: &Arena, who: usize| {
        arena.fighters[who]
            .auras
            .iter()
            .filter(|aura| aura.spell == spell)
            .count()
    };
    let walk = arena.fighters[unit].speed_percent();
    cast(&mut arena, 0, "test_unchain", 0);
    assert!(bears(&arena, 0) > 0);
    assert_eq!(bears(&arena, unit), bears(&arena, 0));
    assert!(arena.fighters[unit].speed_percent() > walk);
    assert_eq!(bears(&arena, other), 0, "not an enemy's summon");
}

#[test]
fn summons_take_area_damage_and_count_for_its_cap() {
    let mut arena = fixture_match(1, false);
    let units = raise(&mut arena, 0, 3);
    // Test Burst on the owner: its target and the two nearest enemies.
    let events = cast(&mut arena, 1, "test_burst", 0);
    let hit: Vec<_> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit { target, .. } => Some(target),
            _ => None,
        })
        .collect();
    assert_eq!(hit.len(), 3, "{events:?}");
    assert_eq!(hit[0], 0);
    assert!(hit[1..].iter().all(|target| units.contains(target)));
}

/// A hub world raises a player's summons (ADR 0110 amended 2026-12-15):
/// each in a slot of its own, a pet's, with a fresh id, on the friendly
/// team, and the roster stays one the rules accept.
#[test]
fn a_hub_world_raises_pets_into_slots_of_their_own() {
    let mut arena = Arena::hub();
    let joined = arena.join().unwrap();
    let at = arena.fighters[joined].position;
    arena.fighters[joined] = Combatant::of_class(Class::TestMelee, at, 0);
    let spell = SpellId::named("test_raise");
    let ids = arena.next_id();
    let events = arena.step(&[ArenaCommand::Cast {
        actor: joined,
        spell,
        target: Some(joined),
    }]);
    let units = summoned(&events);
    assert!(!units.is_empty(), "{events:?}");
    for (index, &unit) in units.iter().enumerate() {
        assert_eq!(arena.slots()[unit].occupant, Occupant::Summon);
        assert_eq!(arena.slots()[unit].id, ids + index as u32);
        assert_eq!(arena.team(unit), Some(0));
        assert_eq!(arena.fighters[unit].unit.unwrap().owner, joined);
    }
    assert!(valid_hub_roster(
        arena.slots(),
        &arena.fighters,
        arena.next_id()
    ));
}

#[test]
fn summons_replay_identically_restore_and_hash() {
    let run = || {
        let mut arena = fixture_match(2, true);
        raise(&mut arena, 0, 2);
        raise(&mut arena, 1, 1);
        cast(&mut arena, 0, "test_unleash", 1);
        idle(&mut arena, 45);
        arena
    };
    let first = run();
    let second = run();
    assert_eq!(first.state_hash(), second.state_hash());
    assert!(first.fighters.iter().any(|fighter| fighter.unit.is_some()));
    let mut restored = Arena::restore(fixture(), first.tick, first.fighters.clone(), first.result)
        .expect("a roster with summons restores");
    restored.set_auto_attacks(true);
    let mut original = first.clone();
    for _ in 0..30 {
        assert_eq!(original.step(&[]), restored.step(&[]));
    }
    assert_eq!(original.state_hash(), restored.state_hash());
    // A summon's state is hashed.
    let mut moved = first.clone();
    let unit = moved
        .fighters
        .iter()
        .position(|fighter| fighter.unit.is_some())
        .unwrap();
    moved.fighters[unit].unit.as_mut().unwrap().swing_percent += 1;
    assert_ne!(moved.state_hash(), first.state_hash());
}

#[test]
fn a_roster_with_summons_keeps_its_shape() {
    let mut arena = fixture_match(1, false);
    let unit = raise(&mut arena, 0, 1)[0];
    assert!(valid_match_roster(&arena.fighters));
    // Owned across the teams.
    let mut wrong = arena.fighters.clone();
    wrong[unit].unit.as_mut().unwrap().owner = 1;
    assert!(!valid_match_roster(&wrong));
    // A player after a summon.
    let mut wrong = arena.fighters.clone();
    wrong.push(Combatant::of_class(
        Class::TestMelee,
        Position { x: 45_000, z: 0 },
        0,
    ));
    assert!(!valid_match_roster(&wrong));
    // Owned by no player.
    let mut wrong = arena.fighters.clone();
    wrong[unit].unit.as_mut().unwrap().owner = 4;
    assert!(!valid_match_roster(&wrong));
    // A lifetime past its kind's.
    let mut wrong = arena.fighters.clone();
    wrong[unit].unit.as_mut().unwrap().expires += 1_000;
    assert!(!valid_fighters(&wrong));
}

/// Claws of `unit` on `target` among `events`.
fn claws_on(events: &[ArenaEvent], unit: usize, target: usize) -> usize {
    events
        .iter()
        .filter(|event| {
            matches!(
                **event,
                ArenaEvent::Hit { actor, target: hit, source: Source::AutoAttack, .. }
                    if actor == unit && hit == target
            )
        })
        .count()
}

#[test]
fn an_attack_order_stops_at_its_owners_own_incapacitate() {
    let mut arena = fixture_match(2, true);
    let unit = raise(&mut arena, 0, 1)[0];
    cast(&mut arena, 0, "test_unleash", 1);
    let events = idle(&mut arena, 45);
    assert!(claws_on(&events, unit, 1) > 0, "the order sent it at 1");
    // The owner incapacitates its own order's target: the ghoul leaves it
    // for the nearest enemy not held, while the order still runs.
    cast(&mut arena, 0, "test_melee_sap", 1);
    assert!(matches!(
        arena.fighters[unit].unit.unwrap().order_at(arena.tick),
        crate::summons::Order::Attack { target: 1 }
    ));
    let events = idle(&mut arena, 60);
    assert_eq!(claws_on(&events, unit, 1), 0, "{events:?}");
    assert!(
        arena.fighters[1]
            .auras
            .controls()
            .has(Control::Incapacitate),
        "the sap held"
    );
    assert_eq!(
        arena.fighters[unit].engaged.map(|engaged| engaged.actor),
        Some(3)
    );
}

/// An ordered summon's claws pause on its target while a teammate's sap
/// holds it, and resume once the control ends, the order running on (the
/// user's decision, 2026-12-12: swings never hit a unit under a control
/// damage breaks, whoever cast it).
#[test]
fn an_attack_order_pauses_on_a_teammates_incapacitate_and_resumes() {
    let mut arena = fixture_match(2, true);
    let unit = raise(&mut arena, 0, 1)[0];
    cast(&mut arena, 0, "test_unleash", 1);
    let events = idle(&mut arena, 45);
    assert!(claws_on(&events, unit, 1) > 0, "the order sent it at 1");
    let sap = SpellId::named("test_melee_sap");
    cast(&mut arena, 2, "test_melee_sap", 1);
    let events = idle(&mut arena, 30);
    assert_eq!(claws_on(&events, unit, 1), 0, "{events:?}");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::ControlBroken { .. }))
    );
    assert!(
        arena.fighters[1].auras.iter().any(|aura| aura.spell == sap),
        "the teammate's sap held"
    );
    assert!(matches!(
        arena.fighters[unit].unit.unwrap().order_at(arena.tick),
        crate::summons::Order::Attack { target: 1 }
    ));
    assert_eq!(
        arena.fighters[unit].engaged,
        Some(Engaged {
            actor: 1,
            chosen: true
        })
    );
    // The control ends (as if run out): the claws resume on the order's
    // target.
    arena.fighters[1]
        .auras
        .remove_where(|aura| aura.spell == sap);
    let events = idle(&mut arena, 30);
    assert!(claws_on(&events, unit, 1) > 0, "{events:?}");
}

#[test]
fn the_pet_ai_spares_a_teammates_incapacitate_even_on_its_owners_target() {
    let mut arena = fixture_match(2, true);
    let unit = raise(&mut arena, 0, 1)[0];
    // The owner chooses enemy 1 (its engaged target and the ghoul's
    // focus), then steps out of its own weapon's reach; its teammate saps 1.
    cast(&mut arena, 0, "test_burst", 1);
    assert_eq!(arena.fighters[unit].unit.unwrap().focus, Some(1));
    arena.fighters[0].position.x -= 8_000;
    cast(&mut arena, 2, "test_melee_sap", 1);
    let events = idle(&mut arena, 90);
    assert_eq!(claws_on(&events, unit, 1), 0, "{events:?}");
    assert!(
        arena.fighters[1]
            .auras
            .controls()
            .has(Control::Incapacitate),
        "the teammate's sap held"
    );
    // It falls back to the nearest enemy under no breakable control.
    assert_eq!(
        arena.fighters[unit].engaged,
        Some(Engaged {
            actor: 3,
            chosen: false
        })
    );
    assert!(claws_on(&events, unit, 3) > 0);
}

#[test]
fn a_place_a_summon_left_this_tick_is_not_taken_again_that_tick() {
    let mut arena = fixture_match(1, false);
    let pre_combat = arena.fighters.clone();
    let summon = QueuedSummon {
        owner: 0,
        spell: SpellId::named("test_raise"),
        kind: ghoul(),
        count: 1,
        place: arena.fighters[0].position,
        facing: 0,
        cost: None,
        min_total: 0,
        bound: None,
    };
    let mut events = Vec::new();
    let mut gone = [false; MAX_ROSTER];
    // Four in one tick past a cap of three: the first, risen this tick,
    // is replaced, and its place stays empty until the tick is over.
    for _ in 0..4 {
        arena.raise(&summon, &pre_combat, &mut events, &mut gone);
    }
    let risen = summoned(&events);
    assert_eq!(risen.len(), 4);
    assert_eq!(despawned(&events), vec![(risen[0], Despawn::Replaced)]);
    assert!(!risen[1..].contains(&risen[0]), "{risen:?}");
    assert_eq!(arena.owned(0, ghoul()).count(), 3);
    assert!(valid_match_roster(&arena.fighters));
}

#[test]
fn a_summon_killed_in_the_tick_it_is_consumed_counts_and_dies() {
    let max = class_kit(Class::TestMelee).max_health;
    let mut arena = fixture_match(1, false);
    let units = raise(&mut arena, 0, 2);
    arena.fighters[units[0]].health = 1;
    for actor in [0, 1] {
        arena.fighters[actor].gcd_remaining = 0;
        arena.fighters[actor].cooldowns.fill(0);
    }
    // The consume and the killing blow resolve against the same state at
    // the start of the tick: both summons count for the shield, but the
    // one killed dies (scored, `OnPetDeath`) instead of being consumed.
    let events = arena.step(&[
        ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("test_ossuary"),
            target: Some(0),
        },
        ArenaCommand::Cast {
            actor: 1,
            spell: SpellId::named("test_burst"),
            target: Some(units[0]),
        },
    ]);
    assert!(died(&events, units[0]), "{events:?}");
    assert_eq!(despawned(&events), vec![(units[1], Despawn::Consumed)]);
    let shield = arena.fighters[0]
        .auras
        .iter()
        .find(|aura| aura.spell == SpellId::named("test_ossuary"))
        .map(|aura| aura.amount);
    assert_eq!(shield, Some(3 + max * 16 / 100));
    assert_eq!(arena.owned(0, ghoul()).count(), 0);
}
