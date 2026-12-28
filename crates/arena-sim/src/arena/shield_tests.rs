//! Shields and modifiers in matches (ADR 0103): absorbs drain before health
//! in the data's order and report `Absorbed`, stack up to the per-unit cap,
//! fire their triggers on depletion and removal but not on expiry, scale
//! with their inputs; healing reduction, refreshes, healing done scaled by
//! missing health, filtered damage modifiers, the whole pipeline with known
//! numbers, its clamps, and restores and hashes that cover what shields
//! hold. Amounts come from the melee fixture's data, so retuning keeps the
//! tests true.

use super::*;
use crate::auras::{Blow, clamp_damage_percent, clamp_healing_percent, modified_amount};
use crate::data::{CombatData, ConsumeOrder, Recipient};
use crate::map::fixture;
use crate::spells::{DamageCategory, ShieldScale};

/// A `team_size` match of the melee fixture (the shield spells), auto
/// attacks off, everyone within a few metres of each other on open floor.
/// Teams are actor parity: 0, 2, 4 against 1, 3, 5.
fn fixture_match(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
    }
    arena
}

/// Every `(actor, spell, target)` casts now, ready; this tick's events.
fn casts(arena: &mut Arena, list: &[(usize, &str, usize)]) -> Vec<ArenaEvent> {
    let commands: Vec<_> = list
        .iter()
        .map(|&(actor, spell, target)| {
            let spell = SpellId::named(spell);
            let fighter = &mut arena.fighters[actor];
            fighter.gcd_remaining = 0;
            fighter.cooldowns[spell.index()] = 0;
            ArenaCommand::Cast {
                actor,
                spell,
                target: Some(target),
            }
        })
        .collect();
    let events = arena.step(&commands);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    events
}

fn cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    casts(arena, &[(actor, spell, target)])
}

/// The first `Shield` of `spell` in the data: (amount, duration).
fn shield_of(spell: &str) -> (u32, u32) {
    SpellId::named(spell)
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Shield {
                amount,
                duration_ticks,
                ..
            } => Some((*amount, *duration_ticks)),
            _ => None,
        })
        .expect("a shield spell")
}

/// `unit`'s shields as (spell, caster, amount), in the order they landed.
fn shields(arena: &Arena, unit: usize) -> Vec<(SpellId, usize, u32)> {
    arena.fighters[unit]
        .auras
        .iter()
        .filter(|aura| aura.is_shield())
        .map(|aura| (aura.spell, aura.caster, aura.amount))
        .collect()
}

/// This tick's absorbs as (target, amount, shield spell, shield caster).
fn absorbed(events: &[ArenaEvent]) -> Vec<(usize, u32, SpellId, usize)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Absorbed {
                target,
                amount,
                shield,
                shield_caster,
                ..
            } => Some((target, amount, shield, shield_caster)),
            _ => None,
        })
        .collect()
}

/// This tick's hits as (actor, target, damage).
fn hits(events: &[ArenaEvent]) -> Vec<(usize, usize, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                ..
            } => Some((actor, target, damage)),
            _ => None,
        })
        .collect()
}

/// This tick's heals as (target, amount).
fn heals(events: &[ArenaEvent]) -> Vec<(usize, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed { target, amount, .. } => Some((target, amount)),
            _ => None,
        })
        .collect()
}

fn removed(events: &[ArenaEvent], spell: &str) -> Vec<(usize, AuraRemoval)> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraRemoved {
                target,
                spell: of,
                reason,
                ..
            } if of == spell => Some((target, reason)),
            _ => None,
        })
        .collect()
}

fn energy(arena: &Arena, unit: usize) -> u32 {
    arena.fighters[unit].resource(crate::classes::Resource::Energy)
}

#[test]
fn a_shield_takes_a_blow_before_health_and_says_so() {
    let mut arena = fixture_match(1);
    let (ward, _) = shield_of("test_ward");
    let strike = SpellId::named("test_strike").spell().damage();
    let max = arena.fighters[1].max_health();
    let events = cast(&mut arena, 1, "test_ward", 1);
    assert_eq!(shields(&arena, 1), [(SpellId::named("test_ward"), 1, ward)]);
    assert!(events.contains(&ArenaEvent::AuraApplied {
        actor: 1,
        target: 1,
        spell: SpellId::named("test_ward"),
        effect: 0,
        duration_ticks: shield_of("test_ward").1,
    }));

    // A blow larger than the shield: the shield takes what it holds, health
    // the rest, and the drained shield is gone (broken by damage).
    assert!(strike > ward, "the fixture's blow outweighs the ward");
    let events = cast(&mut arena, 0, "test_strike", 1);
    assert_eq!(
        absorbed(&events),
        [(1, ward, SpellId::named("test_ward"), 1)]
    );
    assert_eq!(hits(&events), [(0, 1, strike - ward)]);
    assert_eq!(arena.fighters[1].health, max - (strike - ward));
    assert_eq!(removed(&events, "test_ward"), [(1, AuraRemoval::Broken)]);
    assert!(shields(&arena, 1).is_empty());
    // `Absorbed` comes before its hit, naming the same blow.
    let first = events
        .iter()
        .position(|event| matches!(event, ArenaEvent::Absorbed { .. }))
        .unwrap();
    assert!(matches!(
        events[first],
        ArenaEvent::Absorbed {
            actor: 0,
            target: 1,
            source: Source::Spell(spell),
            ..
        } if spell == SpellId::named("test_strike")
    ));
    assert!(matches!(events[first + 2], ArenaEvent::Hit { .. }));
}

#[test]
fn a_fully_absorbed_blow_leaves_health_and_the_shield_holds_the_rest() {
    let mut arena = fixture_match(1);
    let (ward, _) = shield_of("test_ward");
    let reopen = SpellId::named("test_reopen").spell().damage();
    assert!(reopen < ward);
    cast(&mut arena, 1, "test_ward", 1);
    let max = arena.fighters[1].max_health();
    let events = cast(&mut arena, 0, "test_reopen", 1);
    assert_eq!(
        absorbed(&events),
        [(1, reopen, SpellId::named("test_ward"), 1)]
    );
    // The hit is still reported, with nothing reaching health.
    assert_eq!(hits(&events), [(0, 1, 0)]);
    assert_eq!(arena.fighters[1].health, max);
    assert_eq!(
        shields(&arena, 1),
        [(SpellId::named("test_ward"), 1, ward - reopen)]
    );
    assert!(removed(&events, "test_ward").is_empty());
}

#[test]
fn shields_drain_oldest_first_and_each_absorb_names_its_shield() {
    assert_eq!(
        CombatData::embedded().rules().shields.consume_order,
        ConsumeOrder::Oldest
    );
    let mut arena = fixture_match(2);
    let (ward, _) = shield_of("test_ward");
    let (clot, _) = shield_of("test_clot_ward");
    // Ward from 3 first, then a clot ward from 1, both on 1.
    cast(&mut arena, 3, "test_ward", 1);
    cast(&mut arena, 1, "test_clot_ward", 1);
    let strike = SpellId::named("test_strike").spell().damage();
    assert!(strike > ward && strike < ward + clot);
    let events = cast(&mut arena, 0, "test_strike", 1);
    assert_eq!(
        absorbed(&events),
        [
            (1, ward, SpellId::named("test_ward"), 3),
            (1, strike - ward, SpellId::named("test_clot_ward"), 1),
        ]
    );
    assert_eq!(hits(&events), [(0, 1, 0)]);
    assert_eq!(
        shields(&arena, 1),
        [(SpellId::named("test_clot_ward"), 1, ward + clot - strike)]
    );
}

#[test]
fn every_consume_order_picks_its_shield_ties_to_the_first_landed() {
    let aura = |spell: &str, caster, remaining_ticks, amount| Aura {
        spell: SpellId::named(spell),
        effect: 0,
        caster,
        remaining_ticks,
        amount,
    };
    let auras = Auras::from_list(&[
        aura("test_ward", 0, 100, 500),
        aura("blight", 1, 50, 0),
        aura("test_ward", 1, 30, 900),
        aura("test_clot_ward", 0, 30, 500),
    ])
    .unwrap();
    assert_eq!(auras.shields_in_order(ConsumeOrder::Oldest), [0, 2, 3]);
    assert_eq!(auras.shields_in_order(ConsumeOrder::Newest), [3, 2, 0]);
    assert_eq!(auras.shields_in_order(ConsumeOrder::Smallest), [0, 3, 2]);
    assert_eq!(
        auras.shields_in_order(ConsumeOrder::SoonestToExpire),
        [2, 3, 0]
    );
    assert_eq!(auras.absorb_total(), 1_900);
}

#[test]
fn shields_stack_to_the_cap_and_one_without_room_does_not_land() {
    let mut arena = fixture_match(2);
    let max = arena.fighters[1].max_health();
    let cap = shield_cap(max);
    let (ward, _) = shield_of("test_ward");
    let SpellEffect::Shield {
        amount,
        scale: Some(scale),
        ..
    } = SpellId::named("test_hide").spell().effects[0]
    else {
        panic!("the hide is scaled");
    };
    let hide = amount + scale.bonus((max, max), max, 0, 0);
    // Two wards (different casters add up), then the hide past the cap.
    cast(&mut arena, 1, "test_ward", 1);
    cast(&mut arena, 3, "test_ward", 1);
    assert!(
        2 * ward < cap && 2 * ward + hide > cap,
        "the fixture reaches the cap"
    );
    let events = cast(&mut arena, 1, "test_hide", 1);
    assert_eq!(
        shields(&arena, 1),
        [
            (SpellId::named("test_ward"), 1, ward),
            (SpellId::named("test_ward"), 3, ward),
            (SpellId::named("test_hide"), 1, cap - 2 * ward),
        ]
    );
    assert_eq!(arena.fighters[1].auras.absorb_total(), cap);
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, ArenaEvent::AuraApplied { .. }))
            .count(),
        1
    );
    // At the cap, a new shield finds no room: no aura, no event.
    let events = cast(&mut arena, 3, "test_clot_ward", 1);
    assert!(!events.iter().any(|event| matches!(
        event,
        ArenaEvent::AuraApplied { .. } | ArenaEvent::AuraRefreshed { .. }
    )));
    assert_eq!(shields(&arena, 1).len(), 3);
    // A refresh counts only the others: the ward from 1 comes back full.
    cast(&mut arena, 0, "test_reopen", 1);
    let events = cast(&mut arena, 1, "test_ward", 1);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::AuraRefreshed { spell, .. } if *spell == SpellId::named("test_ward")
    )));
    assert_eq!(arena.fighters[1].auras.absorb_total(), cap);
    assert!(arena.fighters[1].is_valid(arena.fighters.len()));
}

#[test]
fn expiry_fires_nothing_depletion_and_removal_fire_their_own_triggers() {
    let clot = SpellId::named("test_clot_ward");
    let SpellEffect::Shield {
        amount,
        duration_ticks,
        on_depleted: Some(ref depleted),
        on_removed: Some(ref removed_trigger),
        ..
    } = clot.spell().effects[0].clone()
    else {
        panic!("the clot ward has both triggers");
    };
    assert_eq!(depleted.to, Recipient::Caster);
    assert_eq!(removed_trigger.to, Recipient::Bearer);
    let SpellEffect::GainResource { amount: gain, .. } = depleted.effects[0] else {
        panic!("the clot ward refunds a resource");
    };
    assert!(matches!(
        removed_trigger.effects[0],
        SpellEffect::MovementSpeed { percentage, .. } if percentage > 0
    ));
    let trigger_aura = |events: &[ArenaEvent]| {
        events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::AuraApplied {
                    target,
                    spell,
                    effect,
                    ..
                } if spell == clot && effect > 0 => Some((target, effect)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    // Expiry: 2 wards 0; it runs out; nobody gains, nobody quickens.
    let mut arena = fixture_match(2);
    cast(&mut arena, 2, "test_clot_ward", 0);
    let mut all = Vec::new();
    for _ in 0..=duration_ticks {
        all.extend(arena.step(&[]));
    }
    assert_eq!(removed(&all, "test_clot_ward"), [(0, AuraRemoval::Expired)]);
    assert_eq!(energy(&arena, 2), 0);
    assert!(trigger_aura(&all).is_empty());
    assert_eq!(arena.fighters[0].auras.speed_percent(), 100);

    // Depletion: an enemy drains it; its caster (2), not its bearer (0),
    // gains the refund.
    let mut arena = fixture_match(2);
    cast(&mut arena, 2, "test_clot_ward", 0);
    let events = cast(&mut arena, 1, "test_strike", 0);
    assert_eq!(
        removed(&events, "test_clot_ward"),
        [(0, AuraRemoval::Broken)]
    );
    assert_eq!(absorbed(&events), [(0, amount, clot, 2)]);
    assert_eq!(energy(&arena, 2), gain);
    assert_eq!(energy(&arena, 0), 0);
    assert!(trigger_aura(&events).is_empty());

    // Removal: an enemy strips it; its bearer (0) is quickened by the
    // removal trigger (numbered after the depletion trigger's effects), the
    // caster gains nothing, and the stripping blow reaches health whole.
    let mut arena = fixture_match(2);
    cast(&mut arena, 2, "test_clot_ward", 0);
    let max = arena.fighters[0].max_health();
    let events = cast(&mut arena, 1, "test_guardbreak", 0);
    let breaker = SpellId::named("test_guardbreak").spell().damage();
    assert_eq!(
        removed(&events, "test_clot_ward"),
        [(0, AuraRemoval::Dispelled)]
    );
    assert!(events.contains(&ArenaEvent::Dispelled {
        actor: 1,
        target: 0,
        spell: SpellId::named("test_guardbreak"),
        aura_caster: 2,
        aura: clot,
    }));
    assert!(absorbed(&events).is_empty());
    assert_eq!(hits(&events), [(1, 0, breaker)]);
    assert_eq!(arena.fighters[0].health, max - breaker);
    let effect = (1 + depleted.effects.len()) as u8;
    assert_eq!(trigger_aura(&events), [(0, effect)]);
    assert!(arena.fighters[0].auras.speed_percent() > 100);
    assert_eq!(energy(&arena, 2), 0);
}

#[test]
fn remove_shields_strips_every_shield_newest_first_and_only_shields() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 1, "test_ward", 1);
    cast(&mut arena, 3, "test_clot_ward", 1);
    cast(&mut arena, 0, "test_sear", 1);
    let events = cast(&mut arena, 0, "test_guardbreak", 1);
    let stripped: Vec<_> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Dispelled { aura, .. } => Some(aura),
            _ => None,
        })
        .collect();
    assert_eq!(
        stripped,
        [
            SpellId::named("test_clot_ward"),
            SpellId::named("test_ward")
        ]
    );
    assert!(shields(&arena, 1).is_empty());
    // The healing reduction is no shield: it stays.
    assert!(
        arena.fighters[1]
            .auras
            .iter()
            .any(|aura| aura.spell == SpellId::named("test_sear"))
    );
}

#[test]
fn a_scaled_shield_reads_its_input() {
    let mut arena = fixture_match(1);
    let max = arena.fighters[0].max_health();
    let SpellEffect::Shield {
        amount,
        scale: Some(scale),
        ..
    } = SpellId::named("test_hide").spell().effects[0]
    else {
        panic!("the hide is scaled");
    };
    assert!(matches!(scale, ShieldScale::CasterMaxHealth(_)));
    cast(&mut arena, 0, "test_hide", 0);
    let expected = amount + scale.bonus((max, max), max, 0, 0);
    assert!(expected > 0);
    assert_eq!(
        shields(&arena, 0),
        [(SpellId::named("test_hide"), 0, expected)]
    );
    // Each input, by hand.
    assert_eq!(
        ShieldScale::CasterMaxHealth(15).bonus((10, 30_000), 0, 0, 0),
        4_500
    );
    assert_eq!(
        ShieldScale::TargetMaxHealth(10).bonus((0, 0), 20_000, 0, 0),
        2_000
    );
    assert_eq!(
        ShieldScale::CasterMissingHealth(50).bonus((10_000, 30_000), 0, 0, 0),
        10_000
    );
    // Ossuary Mantle's rule: 8% of the caster's maximum health per summon
    // consumed, at most 24% more (summons arrive with slice 1.10; the
    // match counts none until then).
    let per_summon = ShieldScale::PerSummon {
        percent_per: 8,
        max_percent: 24,
    };
    assert_eq!(per_summon.bonus((0, 30_000), 0, 0, 0), 0);
    assert_eq!(per_summon.bonus((0, 30_000), 0, 2, 0), 4_800);
    assert_eq!(per_summon.bonus((0, 30_000), 0, 9, 0), 7_200);
}

#[test]
fn an_adding_shield_tops_up_to_its_own_cap_and_a_recast_drains_last() {
    let mut arena = fixture_match(2);
    let tithe = SpellId::named("test_tithe_ward");
    let SpellEffect::Shield {
        amount,
        stack,
        max_percent: Some(percent),
        ..
    } = tithe.spell().effects[0]
    else {
        panic!("the tithe ward adds up to its own cap");
    };
    assert_eq!(stack, crate::data::ShieldStack::Add);
    let max = arena.fighters[1].max_health();
    let own_cap = max * percent / 100;
    assert!(2 * amount < own_cap && 3 * amount > own_cap && own_cap < shield_cap(max));
    // Each recast adds, its time starting over, up to the shield's cap.
    cast(&mut arena, 1, "test_tithe_ward", 1);
    for _ in 0..10 {
        arena.step(&[]);
    }
    let events = cast(&mut arena, 1, "test_tithe_ward", 1);
    assert!(events.contains(&ArenaEvent::AuraRefreshed {
        actor: 1,
        target: 1,
        spell: tithe,
        effect: 0,
        duration_ticks: shield_of("test_tithe_ward").1,
    }));
    assert_eq!(shields(&arena, 1), [(tithe, 1, 2 * amount)]);
    cast(&mut arena, 1, "test_tithe_ward", 1);
    assert_eq!(shields(&arena, 1), [(tithe, 1, own_cap)]);
    // Another caster's tithe is its own shield.
    cast(&mut arena, 3, "test_tithe_ward", 1);
    assert_eq!(
        shields(&arena, 1),
        [(tithe, 1, own_cap), (tithe, 3, amount)]
    );
    // A recast moves to the end: the other caster's shield drains first.
    cast(&mut arena, 1, "test_tithe_ward", 1);
    assert_eq!(
        shields(&arena, 1),
        [(tithe, 3, amount), (tithe, 1, own_cap)]
    );
    let reopen = SpellId::named("test_reopen").spell().damage();
    let events = cast(&mut arena, 0, "test_reopen", 1);
    assert_eq!(absorbed(&events), [(1, reopen, tithe, 3)]);
    // The unit's cap for all shields still holds over a shield's own.
    let mut arena = fixture_match(2);
    let (ward, _) = shield_of("test_ward");
    cast(&mut arena, 1, "test_ward", 1);
    cast(&mut arena, 3, "test_ward", 1);
    cast(&mut arena, 3, "test_tithe_ward", 1);
    let room = shield_cap(max) - 2 * ward - amount;
    assert!(room > 0 && room < amount);
    cast(&mut arena, 1, "test_tithe_ward", 1);
    assert_eq!(shields(&arena, 1)[3], (tithe, 1, room));
    assert!(arena.fighters[1].is_valid(arena.fighters.len()));
}

#[test]
fn a_replacing_recast_starts_over_and_drains_as_the_newest() {
    let mut arena = fixture_match(2);
    let (ward, _) = shield_of("test_ward");
    let ward_id = SpellId::named("test_ward");
    cast(&mut arena, 1, "test_ward", 1);
    cast(&mut arena, 3, "test_ward", 1);
    cast(&mut arena, 0, "test_reopen", 1);
    let reopen = SpellId::named("test_reopen").spell().damage();
    assert_eq!(
        shields(&arena, 1),
        [(ward_id, 1, ward - reopen), (ward_id, 3, ward)]
    );
    cast(&mut arena, 1, "test_ward", 1);
    assert_eq!(shields(&arena, 1), [(ward_id, 3, ward), (ward_id, 1, ward)]);
}

#[test]
fn a_strip_reads_before_the_first_blow_on_its_unit() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 1, "test_ward", 1);
    let events = cast(&mut arena, 0, "test_guardbreak", 1);
    let first_hit = events
        .iter()
        .position(|event| matches!(event, ArenaEvent::Hit { target: 1, .. }))
        .unwrap();
    let dispelled = events
        .iter()
        .position(|event| matches!(event, ArenaEvent::Dispelled { target: 1, .. }))
        .unwrap();
    let removed_at = events
        .iter()
        .position(|event| {
            matches!(
                event,
                ArenaEvent::AuraRemoved {
                    target: 1,
                    reason: AuraRemoval::Dispelled,
                    ..
                }
            )
        })
        .unwrap();
    assert!(
        removed_at < dispelled && dispelled < first_hit,
        "{events:?}"
    );
}

#[test]
fn a_bearer_felled_through_its_shield_fires_no_trigger() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 2, "test_clot_ward", 0);
    let (clot, _) = shield_of("test_clot_ward");
    let strike = SpellId::named("test_strike").spell().damage();
    arena.fighters[0].health = strike - clot;
    let events = cast(&mut arena, 1, "test_strike", 0);
    assert_eq!(arena.fighters[0].health, 0);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Died { actor: 0, .. }))
    );
    assert_eq!(
        removed(&events, "test_clot_ward"),
        [(0, AuraRemoval::Broken)]
    );
    // No refund for the caster.
    assert_eq!(energy(&arena, 2), 0);
}

#[test]
fn healing_reduction_cuts_heals_and_reductions_stack() {
    let mut arena = fixture_match(2);
    let succor = SpellId::named("test_succor").spell().heal();
    let SpellEffect::HealingTaken { percentage, .. } =
        SpellId::named("test_sear").spell().effects[0]
    else {
        panic!("the sear cuts healing");
    };
    arena.fighters[0].health = 1;
    let events = cast(&mut arena, 2, "test_succor", 0);
    assert_eq!(heals(&events), [(0, succor)]);
    cast(&mut arena, 1, "test_sear", 0);
    arena.fighters[0].health = 1;
    let reduced = modified_amount(succor, 0, i32::from(percentage));
    assert!(reduced < succor);
    let events = cast(&mut arena, 2, "test_succor", 0);
    assert_eq!(heals(&events), [(0, reduced)]);
    // A second reduction from another caster stacks: every healing-taken
    // change is summed, then clamped (changed by the user, 2026-12-12).
    cast(&mut arena, 3, "test_sear", 0);
    assert_eq!(
        arena.fighters[0]
            .auras
            .iter()
            .filter(|aura| aura.spell == SpellId::named("test_sear"))
            .count(),
        2
    );
    arena.fighters[0].health = 1;
    let twice = clamp_healing_percent(2 * i32::from(percentage));
    assert_eq!(arena.fighters[0].auras.healing_taken_percent(), twice);
    let stacked = modified_amount(succor, 0, twice);
    assert!(stacked < reduced);
    let events = cast(&mut arena, 2, "test_succor", 0);
    assert_eq!(heals(&events), [(0, stacked)]);
    // A spread copy's cap is data, for slice 1.13.
    assert!(matches!(
        SpellId::named("test_sear").spell().effects[0],
        SpellEffect::HealingTaken {
            spread_max_ticks: Some(spread),
            duration_ticks,
            ..
        } if spread < duration_ticks
    ));
}

#[test]
fn a_refresh_starts_the_casters_own_aura_over() {
    let mut arena = fixture_match(2);
    let sear = SpellId::named("test_sear");
    let full = sear.spell().effects[0].aura_duration().unwrap();
    cast(&mut arena, 1, "test_sear", 0);
    for _ in 0..30 {
        arena.step(&[]);
    }
    let left = |arena: &Arena| {
        arena.fighters[0]
            .auras
            .iter()
            .find(|aura| aura.spell == sear)
            .map(|aura| aura.remaining_ticks)
    };
    // It landed at full and lost a tick at the end of each tick since.
    assert_eq!(left(&arena), Some(full - 31));
    // Another caster's refresh does not touch it.
    cast(&mut arena, 3, "test_reopen", 0);
    assert_eq!(left(&arena), Some(full - 32));
    let events = cast(&mut arena, 1, "test_reopen", 0);
    assert!(events.contains(&ArenaEvent::AuraRefreshed {
        actor: 1,
        target: 0,
        spell: sear,
        effect: 0,
        duration_ticks: full,
    }));
    // Refreshed after this tick's decay: full, less the tick just ended.
    assert_eq!(left(&arena), Some(full - 1));
    // Nothing to refresh: no event.
    let events = cast(&mut arena, 1, "test_reopen", 2);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::AuraRefreshed { .. }))
    );
}

#[test]
fn healing_done_grows_with_the_healers_missing_health_to_its_cap() {
    let mut arena = fixture_match(2);
    let succor = SpellId::named("test_succor").spell().heal();
    let SpellEffect::HealingDone {
        missing_health: Some(bonus),
        percentage,
        ..
    } = SpellId::named("test_bled_thin").spell().effects[0]
    else {
        panic!("bled thin scales with missing health");
    };
    cast(&mut arena, 2, "test_bled_thin", 2);
    let max = arena.fighters[2].max_health();
    for (health, steps) in [
        (max, 0),
        (max / 2, 50 / bonus.every_percent),
        (max / 10, 90 / bonus.every_percent),
    ] {
        arena.fighters[2].health = health;
        arena.fighters[0].health = 1;
        let percent = i32::from(percentage) + (steps * bonus.percent).min(bonus.max_percent) as i32;
        assert_eq!(bonus.percent(health, max) + i32::from(percentage), percent);
        let events = cast(&mut arena, 2, "test_succor", 0);
        assert_eq!(heals(&events), [(0, modified_amount(succor, percent, 0))]);
    }
    // At 10% health the bonus is at its cap.
    assert_eq!(bonus.percent(max / 10, max), bonus.max_percent as i32);
    assert_eq!(bonus.percent(max, max), 0);
    assert_eq!(bonus.percent(0, 0), 0);
}

#[test]
fn filtered_damage_modifiers_count_only_their_category_and_units() {
    let mut arena = fixture_match(2);
    let reopen = SpellId::named("test_reopen").spell().damage();
    let pulse = SpellId::named("pulse").spell().damage();
    let effects = &SpellId::named("test_challenge").spell().effects;
    let (
        SpellEffect::DamageDone {
            percentage: done,
            filter: done_filter,
            ..
        },
        SpellEffect::DamageTaken {
            percentage: taken,
            filter: taken_filter,
            ..
        },
    ) = (&effects[0], &effects[1])
    else {
        panic!("the challenge holds both modifiers");
    };
    assert!(done_filter.except_caster && done_filter.category.is_none());
    assert_eq!(taken_filter.category, Some(DamageCategory::Shadow));
    cast(&mut arena, 0, "test_challenge", 1);
    // 1 hits its challenger (0) in full, anyone else for less.
    let events = cast(&mut arena, 1, "test_reopen", 0);
    assert_eq!(hits(&events), [(1, 0, reopen)]);
    let events = cast(&mut arena, 1, "test_reopen", 2);
    assert_eq!(
        hits(&events),
        [(1, 2, modified_amount(reopen, i32::from(*done), 0))]
    );
    // 1 takes more Shadow damage (the pulse) but not more Physical.
    let events = cast(&mut arena, 0, "pulse", 1);
    assert_eq!(
        hits(&events),
        [(0, 1, modified_amount(pulse, 0, i32::from(*taken)))]
    );
    let events = cast(&mut arena, 2, "test_reopen", 1);
    assert_eq!(hits(&events), [(2, 1, reopen)]);
    // The same filters, read directly.
    let auras = &arena.fighters[1].auras;
    let blow = |categories, dealer, taker| Blow {
        categories,
        dealer,
        taker,
        spell: None,
    };
    let shadow = [DamageCategory::Shadow];
    let physical = [DamageCategory::Physical];
    assert_eq!(auras.damage_done_percent_for(blow(&physical, 1, 0), 0), 0);
    assert_eq!(
        auras.damage_done_percent_for(blow(&physical, 1, 2), 0),
        i32::from(*done)
    );
    assert_eq!(
        auras.damage_taken_percent_for(blow(&shadow, 0, 1)),
        i32::from(*taken)
    );
    assert_eq!(auras.damage_taken_percent_for(blow(&physical, 0, 1)), 0);
}

#[test]
fn the_pipeline_runs_done_then_taken_then_shields_then_health() {
    let mut arena = fixture_match(1);
    let max = arena.fighters[1].max_health();
    let aura = |spell: &str, caster, amount| Aura {
        spell: SpellId::named(spell),
        effect: 0,
        caster,
        remaining_ticks: 30,
        amount,
    };
    let challenge_taken = Aura {
        effect: 1,
        ..aura("test_challenge", 0, 0)
    };
    // The caster deals more (fervor), the target takes more (mark of ruin,
    // and the challenge's Shadow modifier) and holds a ward.
    arena.fighters[0].auras = Auras::from_list(&[aura("fervor", 0, 0)]).unwrap();
    let (ward, _) = shield_of("test_ward");
    arena.fighters[1].auras = Auras::from_list(&[
        aura("mark_of_ruin", 0, 0),
        challenge_taken,
        aura("test_ward", 1, ward),
    ])
    .unwrap();
    let percent = |spell: &str, effect: usize| match SpellId::named(spell).spell().leaves()[effect]
    {
        SpellEffect::DamageDone { percentage, .. }
        | SpellEffect::DamageTaken { percentage, .. } => i32::from(*percentage),
        _ => panic!("{spell} modifies damage"),
    };
    let done = percent("fervor", 0);
    let taken = percent("mark_of_ruin", 0) + percent("test_challenge", 1);
    let strike = SpellId::named("test_strike").spell().damage();
    // base → caster's damage done → target's damage taken (one product,
    // whole numbers rounded down) → shields → health.
    let blow = strike * (100 + done as u32) / 100 * (100 + taken as u32) / 100;
    assert_eq!(modified_damage(strike, done, taken), blow);
    let events = cast(&mut arena, 0, "test_strike", 1);
    assert_eq!(
        absorbed(&events),
        [(1, ward, SpellId::named("test_ward"), 1)]
    );
    assert_eq!(hits(&events), [(0, 1, blow - ward)]);
    assert_eq!(arena.fighters[1].health, max - (blow - ward));

    // Healing: base → healer's healing done → target's healing taken.
    let mut arena = fixture_match(2);
    cast(&mut arena, 2, "test_bled_thin", 2);
    cast(&mut arena, 1, "test_sear", 0);
    let max = arena.fighters[2].max_health();
    arena.fighters[2].health = max / 2;
    arena.fighters[0].health = 1;
    let SpellEffect::HealingDone {
        missing_health: Some(bonus),
        ..
    } = SpellId::named("test_bled_thin").spell().effects[0]
    else {
        panic!();
    };
    let SpellEffect::HealingTaken { percentage, .. } =
        SpellId::named("test_sear").spell().effects[0]
    else {
        panic!();
    };
    let succor = SpellId::named("test_succor").spell().heal();
    let expected = modified_amount(succor, bonus.percent(max / 2, max), i32::from(percentage));
    let events = cast(&mut arena, 2, "test_succor", 0);
    assert_eq!(heals(&events), [(0, expected)]);
}

#[test]
fn modifiers_clamp_to_the_data_limits() {
    let limits = &CombatData::embedded().rules().modifier_limits;
    assert_eq!(clamp_healing_percent(-1_000), limits.min_healing_percent);
    assert_eq!(clamp_healing_percent(1_000), limits.max_healing_percent);
    assert_eq!(clamp_damage_percent(-1_000), limits.min_damage_percent);
    // Sixteen fervors (each +25% from another caster) clamp, filtered sum
    // or not.
    let fervor = |caster| Aura {
        spell: SpellId::named("fervor"),
        effect: 0,
        caster,
        remaining_ticks: 30,
        amount: 0,
    };
    let list: Vec<_> = (0..crate::auras::MAX_AURAS).map(fervor).collect();
    let auras = Auras::from_list(&list).unwrap();
    let blow = Blow {
        categories: &[DamageCategory::Shadow],
        dealer: 0,
        taker: 1,
        spell: None,
    };
    assert_eq!(
        auras.damage_done_percent_for(blow, 0),
        limits.max_damage_percent
    );
    assert_eq!(auras.damage_done_percent_plus(0), limits.max_damage_percent);
    // Healing modifiers clamp too: a healer with every bonus at its cap.
    let thin = |caster| Aura {
        spell: SpellId::named("test_bled_thin"),
        effect: 0,
        caster,
        remaining_ticks: 30,
        amount: 0,
    };
    let list: Vec<_> = (0..crate::auras::MAX_AURAS).map(thin).collect();
    let auras = Auras::from_list(&list).unwrap();
    assert_eq!(
        auras.healing_done_percent(1, 30_000, 1_000),
        limits.max_healing_percent
    );
    let sears: Vec<_> = (0..4)
        .map(|caster| Aura {
            spell: SpellId::named("test_sear"),
            ..thin(caster)
        })
        .collect();
    let SpellEffect::HealingTaken { percentage, .. } =
        SpellId::named("test_sear").spell().effects[0]
    else {
        panic!();
    };
    // Healing-taken changes sum (the user's decision, 2026-12-12), then
    // clamp to the limits.
    assert_eq!(
        Auras::from_list(&sears).unwrap().healing_taken_percent(),
        clamp_healing_percent(4 * i32::from(percentage))
    );
    assert_eq!(
        Auras::from_list(&sears[..1])
            .unwrap()
            .healing_taken_percent(),
        clamp_healing_percent(i32::from(percentage))
    );
}

#[test]
fn shields_and_triggers_never_depend_on_command_order() {
    let run = |reversed: bool| {
        let mut arena = fixture_match(2);
        let mut list = vec![
            (1, "test_ward", 1),
            (3, "test_clot_ward", 1),
            (0, "test_sear", 1),
        ];
        if reversed {
            list.reverse();
        }
        casts(&mut arena, &list);
        let mut list = vec![(0, "pulse", 1), (2, "test_guardbreak", 1)];
        if reversed {
            list.reverse();
        }
        let events = casts(&mut arena, &list);
        (arena.state_hash(), events)
    };
    let (hash, events) = run(false);
    assert_eq!(run(true).0, hash);
    // The removal lands before the blows: nothing is absorbed.
    assert!(absorbed(&events).is_empty());
}

#[test]
fn restores_and_hashes_cover_what_shields_hold() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 1, "test_ward", 1);
    let fighters = arena.fighters.clone();
    let restored = Arena::restore(fixture(), arena.tick(), fighters.clone(), None)
        .unwrap()
        .with_seed(arena.seed());
    assert_eq!(restored.state_hash(), arena.state_hash());
    // What it holds is state: another amount, another hash.
    let mut drained = fighters.clone();
    drained[1].auras.get_mut(0).unwrap().amount -= 1;
    let other = Arena::restore(fixture(), arena.tick(), drained, None).unwrap();
    assert_ne!(other.state_hash(), restored.state_hash());
    // Over the cap, empty, or an amount on an aura that holds none (a slow;
    // damage over time may hold an ambush's or a finisher's pulse):
    // refused.
    let cap = shield_cap(fighters[1].max_health());
    for amount in [cap + 1, 0] {
        let mut bad = fighters.clone();
        bad[1].auras.get_mut(0).unwrap().amount = amount;
        assert!(
            Arena::restore(fixture(), 0, bad, None).is_none(),
            "{amount}"
        );
    }
    let mut bad = fighters.clone();
    bad[1].auras = Auras::from_list(&[Aura {
        spell: SpellId::named("hobble"),
        effect: 0,
        caster: 0,
        remaining_ticks: 30,
        amount: 5,
    }])
    .unwrap();
    assert!(Arena::restore(fixture(), 0, bad, None).is_none());
}

/// Health differs by class (the user's decision, 2026-12-12): two classes
/// with different pools in one match each start at, heal to, and are
/// checked against their own pool, and effects sized by health read the
/// unit's own pool (a scaled shield, the shield cap). The shipped pools
/// are all the reference 30,000 until Phase 3a, so the test sets two.
#[test]
fn classes_with_different_health_pools_share_a_match() {
    use crate::arena::test_pools;
    let (big, small) = (45_000, 24_000);
    test_pools::set(Class::TestMelee, big);
    test_pools::set(Class::DEFAULT, small);
    let classes = [
        Class::TestMelee,
        Class::TestMelee,
        Class::DEFAULT,
        Class::DEFAULT,
        Class::TestMelee,
        Class::TestMelee,
    ];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
    }
    // Each starts full at its own pool.
    let pools: Vec<_> = arena.fighters.iter().map(Combatant::max_health).collect();
    assert_eq!(pools, [big, big, small, small, big, big]);
    assert!(arena.fighters.iter().all(|f| f.health == f.max_health()));
    // A heal stops at the healed unit's own pool.
    arena.fighters[2].health = small - 100;
    arena.fighters[0].health = big - 100;
    let events = cast(&mut arena, 0, "test_succor", 2);
    assert_eq!(heals(&events), [(2, 100)]);
    let events = cast(&mut arena, 4, "test_succor", 0);
    assert_eq!(heals(&events), [(0, 100)]);
    assert_eq!(
        (arena.fighters[0].health, arena.fighters[2].health),
        (big, small)
    );
    // A shield scaled by the caster's health reads its own pool, within
    // its own cap.
    let SpellEffect::Shield {
        amount,
        scale: Some(scale),
        ..
    } = SpellId::named("test_hide").spell().effects[0]
    else {
        panic!("the hide is scaled");
    };
    let hide = (amount + scale.bonus((big, big), big, 0, 0)).min(shield_cap(big));
    assert_ne!(hide, amount + scale.bonus((30_000, 30_000), 30_000, 0, 0));
    cast(&mut arena, 0, "test_hide", 0);
    assert_eq!(shields(&arena, 0), [(SpellId::named("test_hide"), 0, hide)]);
    // Checked against its own pool: the larger pool's health on the
    // smaller class is refused.
    let mut fighters = arena.fighters.clone();
    assert!(fighters.iter().all(|f| f.is_valid(fighters.len())));
    fighters[2].health = small + 1;
    assert!(!fighters[2].is_valid(fighters.len()));
    assert!(Arena::restore(fixture(), arena.tick(), fighters, None).is_none());
}
