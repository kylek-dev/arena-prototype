//! The rules the class redesign's kits are written with (ADR 0231), each
//! on its `test_melee` fixtures; amounts and times come from the data.

use super::*;
use crate::data::ticks;
use crate::map::fixture;

/// A `team_size` match of the melee fixture in a line 1.2 m apart (even
/// actors one team, odd the other), auto attacks and critical strikes off.
fn arena_of(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
        fighter.facing = 32_768;
    }
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
    arena
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

/// Casts with the GCD cleared, the cooldown as it stands.
fn press(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    arena.fighters[actor].gcd_remaining = 0;
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }])
}

/// Casts with the GCD and the cooldown cleared; it must not be refused.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    arena.fighters[actor].cooldowns[spell(key).index()] = 0;
    let events = press(arena, actor, key, target);
    assert_eq!(refusal(&events), None, "{key}: {events:?}");
    events
}

fn refusal(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn aura(arena: &Arena, bearer: usize, key: &str, caster: usize) -> Option<Aura> {
    arena.fighters[bearer]
        .auras
        .iter()
        .find(|aura| aura.spell == spell(key) && aura.caster == caster)
        .copied()
}

fn held(arena: &Arena, actor: usize, resource: Resource) -> u32 {
    arena.fighters[actor].resource(resource)
}

#[allow(dead_code)]
fn set(arena: &mut Arena, actor: usize, resource: Resource, value: u32) {
    let slot = arena.fighters[actor].class_kit().slot(resource).unwrap();
    arena.fighters[actor].resources.as_mut_slice()[slot] = value;
}

/// The arena restored from its state steps and hashes as it does.
fn replays(arena: &Arena, ticks: u32) {
    let mut a = arena.clone();
    let mut b = Arena::restore(fixture(), a.tick(), a.fighters.clone(), None)
        .expect("a state the rules reach is valid");
    b.set_auto_attacks(false);
    assert_eq!(a.state_hash(), b.state_hash());
    for _ in 0..ticks {
        assert_eq!(a.step(&[]), b.step(&[]));
        assert_eq!(a.state_hash(), b.state_hash());
    }
}

// Renewal.

#[test]
fn a_recast_in_the_last_seconds_adds_the_full_duration_and_rewards_once() {
    let mut arena = arena_of(1);
    cast(&mut arena, 0, "test_wither", 1);
    let full = ticks(12_000);
    let within = ticks(3_000);
    // One tick early: the recast only starts over.
    while aura(&arena, 1, "test_wither", 0).unwrap().remaining_ticks > within + 1 {
        idle(&mut arena, 1);
    }
    let mut early = arena.clone();
    cast(&mut early, 0, "test_wither", 1);
    assert_eq!(
        aura(&early, 1, "test_wither", 0).unwrap().remaining_ticks,
        full - 1
    );
    assert_eq!(held(&early, 0, Resource::Momentum), 0);
    assert!(aura(&early, 0, "test_kindled", 0).is_none());
    // In the window: what is left is kept, and the caster is rewarded.
    idle(&mut arena, 1);
    cast(&mut arena, 0, "test_wither", 1);
    assert_eq!(
        aura(&arena, 1, "test_wither", 0).unwrap().remaining_ticks,
        full + within - 1
    );
    assert_eq!(held(&arena, 0, Resource::Momentum), 5);
    assert!(aura(&arena, 0, "test_kindled", 0).is_some());
    replays(&arena, 60);
    // Again at once: no second reward, and no time beyond a full one.
    cast(&mut arena, 0, "test_wither", 1);
    assert_eq!(
        aura(&arena, 1, "test_wither", 0).unwrap().remaining_ticks,
        full - 1
    );
    assert_eq!(held(&arena, 0, Resource::Momentum), 5);
}

#[test]
fn a_renewed_damage_over_time_loses_no_pulse() {
    let mut arena = arena_of(1);
    let pulses = |events: &[ArenaEvent]| {
        events
            .iter()
            .filter(|event| {
                matches!(event, ArenaEvent::Hit { source: Source::Periodic(of), .. } if *of == spell("test_wither"))
            })
            .count()
    };
    let mut events = cast(&mut arena, 0, "test_wither", 1);
    events.extend(idle(&mut arena, ticks(10_000)));
    events.extend(cast(&mut arena, 0, "test_wither", 1));
    events.extend(idle(&mut arena, ticks(14_000) + 5));
    assert_eq!(pulses(&events), 12, "two full durations");
    assert!(aura(&arena, 1, "test_wither", 0).is_none());
}

#[test]
fn only_the_casters_own_aura_renews_and_a_refused_recast_gives_nothing() {
    let mut arena = arena_of(2);
    cast(&mut arena, 0, "test_wither", 1);
    idle(&mut arena, ticks(10_000));
    // A friend's cast lands its own aura.
    cast(&mut arena, 2, "test_wither", 1);
    assert_eq!(held(&arena, 2, Resource::Momentum), 0);
    assert!(aura(&arena, 2, "test_kindled", 2).is_none());
    // The target immune to harmful effects: nothing renewed.
    cast(&mut arena, 1, "test_seal", 1);
    let before = aura(&arena, 1, "test_wither", 0).unwrap().remaining_ticks;
    cast(&mut arena, 0, "test_wither", 1);
    assert!(aura(&arena, 1, "test_wither", 0).is_none_or(|held| held.remaining_ticks <= before));
    assert_eq!(held(&arena, 0, Resource::Momentum), 0);
}
