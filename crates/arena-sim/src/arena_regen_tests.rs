//! Regeneration in and out of combat (ADR 0191): health comes back only
//! out of combat, from the tick combat ends to the next blow; a resource
//! may regenerate at another rate there; who counts as in combat (damage
//! over time, a helper of someone fighting, a summon's owner); and who
//! regains nothing (the fallen, the stealthed, summons). Numbers come from
//! the data, so retuning keeps the tests true.

use super::*;
use crate::map::fixture;
use crate::spells::Regen;

/// A match of `classes` (even actors one team, odd the other) standing in a
/// line on open floor, auto attacks off.
fn seated(classes: &[Class]) -> Arena {
    let mut arena = Arena::seated(fixture(), classes).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
    }
    arena
}

fn duel() -> Arena {
    seated(&[Class::TestMelee; 2])
}

fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let spell = SpellId::named(key);
    turn_to(arena, actor, target);
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
    let events = arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target: Some(target),
    }]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{key}: {events:?}"
    );
    events
}

fn idle(arena: &mut Arena, ticks: u64) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn rules() -> &'static crate::data::HealthRegenRules {
    &crate::data::CombatData::embedded().rules().health_regen
}

fn every() -> u64 {
    u64::from(crate::data::ticks(rules().every_ms))
}

fn step_of(arena: &Arena, actor: usize) -> u32 {
    rules().step(arena.fighters[actor].max_health(), rules().match_permille)
}

/// How many of the ticks `from + 1..=to` are multiples of `every`.
fn steps(from: u64, to: u64, every: u64) -> u32 {
    (to / every - from / every) as u32
}

/// Nothing while combat lasts, then its share a second from the very next
/// step, until a blow stops it at once.
#[test]
fn health_comes_back_from_the_tick_combat_ends_until_the_next_blow() {
    let mut arena = duel();
    arena.fighters[0].health = 10_000;
    cast(&mut arena, 1, "pulse", 0);
    let hurt = arena.fighters[0].health;
    assert!(hurt < 10_000);
    let mut left = 0;
    while arena.fighters[0].tempo.in_combat() {
        assert_eq!(arena.fighters[0].health, hurt, "in combat");
        arena.step(&[]);
        left += 1;
        assert!(left <= crate::resources::combat_ticks());
    }
    assert_eq!(arena.fighters[0].health, hurt, "combat's own last tick");
    let from = arena.tick();
    let step = step_of(&arena, 0);
    assert!(step > 0);
    for _ in 0..every() * 4 {
        let events = arena.step(&[]);
        assert!(events.is_empty(), "never an event: {events:?}");
        assert_eq!(
            arena.fighters[0].health,
            hurt + step * steps(from, arena.tick(), every())
        );
    }
    // A second restores its percentage of the pool.
    let before = arena.fighters[0].health;
    idle(&mut arena, TICKS_PER_SECOND);
    let max = arena.fighters[0].max_health();
    assert_eq!(
        arena.fighters[0].health - before,
        max * rules().match_permille / 1_000
    );
    cast(&mut arena, 1, "pulse", 0);
    let hurt = arena.fighters[0].health;
    idle(&mut arena, every() * 4);
    assert_eq!(arena.fighters[0].health, hurt, "stopped by the blow");
}

/// It stops at the class's pool, and the fallen stay down.
#[test]
fn health_stops_at_full_and_the_fallen_regain_nothing() {
    let mut arena = seated(&[Class::TestMelee; 4]);
    let max = arena.fighters[0].max_health();
    arena.fighters[0].health = max - 1;
    arena.fighters[2].health = 0;
    idle(&mut arena, every() * 3);
    assert_eq!(arena.fighters[0].health, max);
    assert_eq!(arena.fighters[2].health, 0);
}

/// Practice and hub worlds give it back at their own rate.
#[test]
fn practice_gives_health_back_at_the_world_rate() {
    let mut arena = duel();
    arena.set_practice(true);
    arena.fighters[0].health = 1;
    idle(&mut arena, every());
    let max = arena.fighters[0].max_health();
    assert_eq!(
        arena.fighters[0].health,
        1 + rules().step(max, rules().world_permille)
    );
    // A full bar takes minutes, here too (the user, 2026-12-25).
    assert!((1..=5).contains(&rules().world_permille));
}

/// Healing taken changes it as it does a heal, and stealth stops it.
#[test]
fn healing_taken_changes_it_and_stealth_stops_it() {
    let mut arena = duel();
    cast(&mut arena, 1, "test_gash", 0);
    let percent = arena.fighters[0].auras.healing_taken_percent();
    assert!(percent < 0);
    arena.fighters[0].tempo.combat = 0;
    arena.fighters[0].health = 10_000;
    let from = arena.tick();
    idle(&mut arena, every() * 3);
    assert_eq!(
        arena.fighters[0].health,
        10_000
            + crate::auras::rated(step_of(&arena, 0), percent) * steps(from, arena.tick(), every())
    );
    // Veiled: nothing, until the Veil is gone.
    let mut arena = duel();
    arena.fighters[0].health = 10_000;
    cast(&mut arena, 0, "test_veil", 0);
    idle(&mut arena, every() * 5);
    assert!(crate::stealth::is_stealthed(&arena.fighters[0].auras));
    assert_eq!(arena.fighters[0].health, 10_000);
    arena.fighters[0].auras.clear();
    idle(&mut arena, every());
    assert_eq!(arena.fighters[0].health, 10_000 + step_of(&arena, 0));
}

/// Damage over time holds both sides in combat for as long as it ticks.
#[test]
fn damage_over_time_holds_combat() {
    let mut arena = duel();
    cast(&mut arena, 0, "test_venom", 1);
    let mut last = arena.tick();
    let mut pulses = 0;
    for _ in 0..TICKS_PER_SECOND * 30 {
        let events = arena.step(&[]);
        if events.iter().any(|event| {
            matches!(
                event,
                ArenaEvent::Hit {
                    source: Source::Periodic(_),
                    ..
                }
            )
        }) {
            last = arena.tick();
            pulses += 1;
        }
        // The tick of the blow is the first of the count.
        let fighting = arena.tick() - last + 1 < u64::from(crate::resources::combat_ticks());
        if pulses > 0 {
            assert_eq!(arena.fighters[0].tempo.in_combat(), fighting);
            assert_eq!(arena.fighters[1].tempo.in_combat(), fighting);
        }
    }
    assert!(pulses > 1);
}

/// Healing someone who fights holds the healer in combat as long as they
/// are, never longer; healing someone at rest does not.
#[test]
fn a_healer_shares_the_combat_of_whom_it_heals() {
    let mut arena = seated(&[Class::TestMelee; 4]);
    arena.fighters[2].health = 10_000;
    let mend = SpellId::named("mend").spell().cast_ticks;
    cast(&mut arena, 0, "mend", 2);
    let events = idle(&mut arena, u64::from(mend) + 1);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Healed { target: 2, .. }))
    );
    assert!(!arena.fighters[0].tempo.in_combat(), "both at rest");
    cast(&mut arena, 1, "pulse", 2);
    assert!(!arena.fighters[0].tempo.in_combat());
    cast(&mut arena, 0, "mend", 2);
    idle(&mut arena, u64::from(mend) + 1);
    assert!(arena.fighters[0].tempo.in_combat());
    assert_eq!(
        arena.fighters[0].tempo.combat,
        arena.fighters[2].tempo.combat
    );
}

/// A summon's fight is its owner's; the summon itself regains nothing.
#[test]
fn a_companion_holds_its_owner_in_combat_and_regains_nothing() {
    let mut arena = seated(&[Class::Wildkeeper, Class::TestMelee]);
    let hound = arena
        .fighters
        .iter()
        .position(|fighter| fighter.unit.is_some())
        .expect("the hound");
    arena.fighters[hound].position = arena.fighters[1].position;
    arena.fighters[hound].health = 5_000;
    idle(&mut arena, every() * 3);
    assert_eq!(arena.fighters[hound].health, 5_000);
    assert!(!arena.fighters[0].tempo.in_combat());
    cast(&mut arena, 1, "pulse", hound);
    assert!(arena.fighters[hound].health < 5_000);
    assert!(arena.fighters[0].tempo.in_combat());
    assert!(!arena.fighters[hound].tempo.in_combat());
}

/// Every class resource that regenerates does so at its combat rate in
/// combat and its other rate out of it, changing with the combat timer.
#[test]
fn each_resource_regenerates_by_its_two_rates() {
    let due = |rate: Option<Regen>, tick: u64| {
        rate.filter(|rate| tick.is_multiple_of(rate.every_ticks))
            .map_or(0, |rate| rate.amount)
    };
    let mut slower = 0;
    for class in Class::ALL {
        if !crate::data::CombatData::embedded().is_offered(class) {
            continue;
        }
        for (slot, kit) in class_kit(class).resources.iter().enumerate() {
            if kit.regen.is_none() && kit.regen_out_of_combat.is_none() {
                continue;
            }
            assert!(kit.decay.is_none(), "{class:?} {:?}", kit.resource);
            let mut arena = seated(&[class, Class::Test]);
            let combat = 60;
            arena.fighters[0].tempo.combat = combat;
            arena.fighters[0].resources.as_mut_slice()[slot] = 0;
            let mut expected = 0;
            for _ in 0..240 {
                let fighting = arena.fighters[0].tempo.in_combat();
                arena.step(&[]);
                let rate = if fighting {
                    kit.regen
                } else {
                    kit.regen_out_of_combat
                };
                expected = (expected + due(rate, arena.tick())).min(kit.max);
                assert_eq!(
                    arena.fighters[0].resources.as_slice()[slot],
                    expected,
                    "{class:?} {:?} tick {}",
                    kit.resource,
                    arena.tick()
                );
            }
            if kit.regen != kit.regen_out_of_combat {
                slower += 1;
            }
        }
    }
    assert!(slower >= 1, "Mana has two rates");
}

/// The same commands give the same states, regeneration included.
#[test]
fn regeneration_is_deterministic() {
    let run = || {
        let mut arena = seated(&[Class::PlagueDoctor, Class::TestMelee]);
        arena.fighters[0].health = 10_000;
        arena.fighters[1].health = 12_345;
        cast(&mut arena, 1, "pulse", 0);
        (0..400)
            .map(|_| {
                arena.step(&[]);
                arena.state_hash()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}
