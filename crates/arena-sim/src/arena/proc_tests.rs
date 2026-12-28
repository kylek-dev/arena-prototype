//! Procs, ability modifiers, costs and cooldowns in matches (ADR 0114,
//! matrix rows M55–M58): event triggers with internal cooldowns, once per
//! attacker and one level deep; Sun Tithe's lowest-ally shield; modifiers
//! that make a cast instant, stronger, empowered and splashing; halved
//! costs and health paid in a resource; charges, shared cooldowns, resets,
//! reductions, free casts and kill refunds; the per-second gain cap and
//! marked dealers; aura-end triggers; pet swings that refresh and slow;
//! heals while the companion is down; and determinism, hashing and
//! restore. The melee fixture's slice 1.13a spells are the subjects;
//! amounts come from the data.

use super::*;
use crate::map::fixture;
use crate::procs::{Entry, Mark};

/// A `team_size` match of the melee fixture in a line a little apart (even
/// actors one team, odd the other), facing +z, auto attacks off.
fn fixture_match(team_size: usize) -> Arena {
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
    assert_eq!(rejection(&events), None, "{key}: {events:?}");
    events
}

fn rejection(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn momentum(arena: &Arena, actor: usize) -> u32 {
    arena.fighters[actor].resource(Resource::Momentum)
}

fn mana(arena: &Arena, actor: usize) -> u32 {
    arena.fighters[actor].resource(Resource::Mana)
}

fn dealt(events: &[ArenaEvent], actor: usize, target: usize) -> u32 {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor: by,
                target: to,
                damage,
                ..
            } if by == actor && to == target => Some(damage),
            _ => None,
        })
        .sum()
}

fn healed(events: &[ArenaEvent], target: usize) -> u32 {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                target: to, amount, ..
            } if to == target => Some(amount),
            _ => None,
        })
        .sum()
}

/// What `actor`'s shields of `key` hold.
fn shield_of(arena: &Arena, actor: usize, key: &str) -> u32 {
    arena.fighters[actor]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell(key) && aura.is_shield())
        .map(|aura| aura.amount)
        .sum()
}

fn bears(arena: &Arena, actor: usize, key: &str, caster: usize) -> Option<Aura> {
    arena.fighters[actor]
        .auras
        .iter()
        .find(|aura| aura.spell == spell(key) && aura.caster == caster)
        .copied()
}

/// The `percent` of a `Trigger` shield of `key`'s procs, from the data.
fn trigger_percent(key: &str, nth: usize) -> u32 {
    spell(key)
        .spell()
        .leaves()
        .into_iter()
        .filter_map(|effect| match *effect {
            SpellEffect::Shield {
                scale: Some(crate::spells::ShieldScale::Trigger(percent)),
                ..
            } => Some(percent),
            _ => None,
        })
        .nth(nth)
        .expect("a Trigger shield")
}

fn damage_of(key: &str) -> u32 {
    spell(key)
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::Damage { amount, .. } => Some(amount),
            _ => None,
        })
        .expect("deals damage")
}

fn modify_of(key: &str) -> crate::procs::Modify {
    spell(key)
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match effect {
            SpellEffect::ModifyAbilities { modify, .. } => Some(modify.clone()),
            _ => None,
        })
        .expect("a modifier")
}

fn rule_of(key: &str, nth: usize) -> crate::procs::ProcRule {
    spell(key)
        .spell()
        .leaves()
        .into_iter()
        .filter_map(|effect| match effect {
            SpellEffect::Proc { rule, .. } => Some((**rule).clone()),
            _ => None,
        })
        .nth(nth)
        .expect("a proc")
}

fn gain_amount(rule: &crate::procs::ProcRule) -> u32 {
    rule.effects
        .iter()
        .find_map(|effect| match *effect {
            SpellEffect::GainResource { amount, .. } => Some(amount),
            _ => None,
        })
        .expect("a gain")
}

#[test]
fn a_hit_taken_fires_its_proc_within_the_internal_cooldown() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_retort", 0);
    let rule = rule_of("test_retort", 0);
    let gain = gain_amount(&rule);
    let before = momentum(&arena, 0);
    cast(&mut arena, 1, "test_vein_hook", 0);
    assert_eq!(momentum(&arena, 0), before + gain);
    // Within its internal cooldown a second blow fires nothing.
    cast(&mut arena, 1, "test_vein_hook", 0);
    assert_eq!(momentum(&arena, 0), before + gain);
    assert!(
        arena.fighters[0]
            .ledger
            .holds(|entry| entry.mark == Mark::Cooldown)
    );
    idle(&mut arena, rule.cooldown_ticks);
    cast(&mut arena, 1, "test_vein_hook", 0);
    assert_eq!(momentum(&arena, 0), before + 2 * gain);
    // Damage over time is no direct blow.
    idle(&mut arena, rule.cooldown_ticks);
    let at = momentum(&arena, 0);
    cast(&mut arena, 1, "test_venom", 0);
    idle(&mut arena, 40);
    assert_eq!(momentum(&arena, 0), at);
}

#[test]
fn a_parry_grants_momentum_through_a_proc() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_guard", 0);
    cast(&mut arena, 0, "test_retort", 0);
    let before = momentum(&arena, 0);
    // Actor 1 stands in front of 0 (0 faces +z), within melee reach.
    arena.fighters[1].facing = 0;
    let events = cast(&mut arena, 1, "test_cleave", 0);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Parried { target: 0, .. })),
        "{events:?}"
    );
    assert_eq!(
        momentum(&arena, 0),
        before + gain_amount(&rule_of("test_retort", 1))
    );
}

#[test]
fn damage_dealt_becomes_a_shield_and_tithes_the_lowest_ally() {
    let mut arena = fixture_match(2);
    // Under Test Bell the passive tithe acts; actor 2 is the hurt ally.
    cast(&mut arena, 0, "test_bell", 0);
    cast(&mut arena, 0, "test_retort", 0);
    arena.fighters[2].health = 20_000;
    let events = cast(&mut arena, 0, "test_lunge", 1);
    let hit = dealt(&events, 0, 1);
    assert!(hit > 0);
    assert_eq!(
        shield_of(&arena, 0, "test_retort"),
        hit * trigger_percent("test_retort", 0) / 100
    );
    assert_eq!(
        shield_of(&arena, 2, "test_reflexes"),
        hit * trigger_percent("test_reflexes", 0) / 100
    );
    // With no ally in reach the tithe shields the dealer itself.
    arena.fighters[2].position = Position {
        x: 5_000,
        z: 30_000,
    };
    let events = cast(&mut arena, 0, "test_lunge", 1);
    let hit = dealt(&events, 0, 1);
    assert_eq!(
        shield_of(&arena, 0, "test_reflexes"),
        hit * trigger_percent("test_reflexes", 0) / 100
    );
    // One level deep: the tick after, nothing fires again.
    let after = idle(&mut arena, 1);
    assert!(
        !after
            .iter()
            .any(|event| matches!(event, ArenaEvent::AuraApplied { .. }))
    );
}

#[test]
fn a_tithe_under_the_rally_takes_its_larger_share() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_bell", 0);
    cast(&mut arena, 0, "test_rally", 0);
    arena.fighters[2].health = 20_000;
    let events = cast(&mut arena, 0, "test_lunge", 1);
    let hit = dealt(&events, 0, 1);
    assert_eq!(
        shield_of(&arena, 2, "test_reflexes"),
        hit * trigger_percent("test_reflexes", 1) / 100
    );
}

#[test]
fn the_shroud_hits_back_once_per_attacker_per_shroud() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_quarantine", 2);
    cast(&mut arena, 1, "test_vein_hook", 2);
    let first = bears(&arena, 1, "test_quarantine", 0).expect("contaminated");
    idle(&mut arena, 30);
    cast(&mut arena, 1, "test_vein_hook", 2);
    let again = bears(&arena, 1, "test_quarantine", 0).expect("still contaminated");
    assert!(
        again.remaining_ticks < first.remaining_ticks,
        "not refreshed"
    );
    // Another attacker is contaminated in turn.
    cast(&mut arena, 3, "test_vein_hook", 2);
    assert!(bears(&arena, 3, "test_quarantine", 0).is_some());
    // A new shroud starts over.
    cast(&mut arena, 0, "test_quarantine", 2);
    cast(&mut arena, 1, "test_vein_hook", 2);
    let fresh = bears(&arena, 1, "test_quarantine", 0).unwrap();
    assert!(fresh.remaining_ticks > again.remaining_ticks);
    // Contaminated, the attacker deals less.
    let quarantined = dealt(&cast(&mut arena, 1, "test_vein_hook", 0), 1, 0);
    let mut clean = fixture_match(2);
    let plain = dealt(&cast(&mut clean, 1, "test_vein_hook", 0), 1, 0);
    assert!(quarantined < plain);
}

#[test]
fn a_modifier_makes_a_cast_instant_stronger_empowered_and_splashing() {
    let mut plain = fixture_match(2);
    // Actor 3 stands within the splash's reach of actor 1.
    let base = damage_of("test_quickdraw");
    let started = press(&mut plain, 0, "test_quickdraw", 1);
    assert!(
        started
            .iter()
            .any(|event| matches!(event, ArenaEvent::CastStarted { .. }))
    );
    let events = idle(&mut plain, 50);
    assert_eq!(dealt(&events, 0, 1), base, "not empowered");
    assert_eq!(dealt(&events, 0, 3), 0);

    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_rally", 0);
    let modify = modify_of("test_rally");
    let events = cast(&mut arena, 0, "test_quickdraw", 1);
    let main = dealt(&events, 0, 1);
    // Instant, 50% more, and the Empowered extra.
    let extra = 500;
    assert_eq!(
        main,
        crate::procs::scaled(base, modify.amount_percent)
            + crate::procs::scaled(extra, modify.amount_percent)
    );
    let splash = modify.splash.expect("a splash");
    assert_eq!(
        dealt(&events, 0, 3),
        crate::procs::scaled(base, modify.amount_percent) * splash.percent / 100
            + crate::procs::scaled(extra, modify.amount_percent) * splash.percent / 100
    );
    // Not on a friend.
    assert_eq!(dealt(&events, 0, 2), 0);
}

#[test]
fn costs_halve_cooldowns_shorten_and_health_costs_move_to_mana() {
    let mut arena = fixture_match(2);
    let lunge = spell("test_lunge");
    let offering = spell("test_offering");
    let full = lunge.spell().resource_costs[0].amount;
    cast(&mut arena, 0, "test_lunge", 1);
    let long = arena.fighters[0].cooldowns[lunge.index()];
    cast(&mut arena, 0, "test_bell", 0);
    let modify = modify_of("test_bell");
    // A running cooldown is cut to the modifier's (then counted down as
    // the tick ended).
    assert_eq!(
        arena.fighters[0].cooldowns[lunge.index()],
        (long - 1).min(modify.cooldown_ticks.unwrap()) - 1
    );
    let def = arena.fighters[0].spell(lunge);
    assert_eq!(def.resource_costs[0].amount, full / 2);
    assert_eq!(def.cooldown_ticks, modify.cooldown_ticks.unwrap());
    let offered = arena.fighters[0].spell(offering);
    assert_eq!(offered.health_cost, 0);
    let pool = crate::data::CombatData::embedded()
        .rules()
        .summons
        .reference_health;
    let health = offering.spell().health_cost;
    let paid = (health * 100).div_ceil(pool);
    assert_eq!(
        offered.resource_costs,
        vec![crate::spells::ResourceAmount {
            resource: Resource::Mana,
            amount: paid / 2,
        }],
        "a substituted cost is halved like the others"
    );
    // Cast on the ally: the caster loses no health.
    let health_before = arena.fighters[0].health;
    assert_eq!(rejection(&press(&mut arena, 0, "test_offering", 2)), None);
    let events = idle(&mut arena, 60);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::CastCompleted { actor: 0, .. }))
    );
    assert_eq!(arena.fighters[0].health, health_before);
}

#[test]
fn a_cooldown_modifier_leaves_charges_alone() {
    let mut arena = fixture_match(1);
    let lunge = spell("test_lunge");
    let quickdraw = spell("test_quickdraw");
    cast(&mut arena, 0, "test_bell", 0);
    let shorter = modify_of("test_bell").cooldown_ticks.unwrap();
    assert!(shorter < lunge.spell().cooldown_ticks);
    // The Bell's 2 s replaces Test Lunge's 10 s, but not on a copy with
    // two charges: its charge maths keep its own recharge.
    let mut plain = lunge.definition();
    crate::procs::modified(&mut plain, &arena.fighters[0].auras);
    assert_eq!(plain.cooldown_ticks, shorter);
    let mut charged = lunge.definition();
    charged.charges = 2;
    crate::procs::modified(&mut charged, &arena.fighters[0].auras);
    assert_eq!(charged.cooldown_ticks, lunge.spell().cooldown_ticks);
    // Two charges give two casts, then a wait of one full recharge, as
    // the slot counts it.
    cast(&mut arena, 0, "test_rally", 0);
    arena.fighters[0].cooldowns[quickdraw.index()] = 0;
    for _ in 0..2 {
        assert_eq!(rejection(&press(&mut arena, 0, "test_quickdraw", 1)), None);
    }
    assert_eq!(arena.fighters[0].charges(quickdraw), 0);
    assert_eq!(
        rejection(&press(&mut arena, 0, "test_quickdraw", 1)),
        Some(Rejection::Cooldown)
    );
    let wait = arena.fighters[0].cooldown_remaining(quickdraw);
    assert!(wait <= quickdraw.spell().cooldown_ticks);
    idle(&mut arena, wait);
    assert_eq!(arena.fighters[0].charges(quickdraw), 1);
}

#[test]
fn a_category_filter_reads_the_hit_leaf_not_the_spell() {
    // Test Crucible's Physical blow tithes; its Radiant hit does not.
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_bell", 0);
    arena.fighters[2].health = 20_000;
    let mut events = cast(&mut arena, 0, "test_crucible", 1);
    events.extend(idle(&mut arena, 40));
    let hits: Vec<u32> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage,
                source: Source::Spell(of),
                ..
            } if of == spell("test_crucible") => Some(damage),
            _ => None,
        })
        .collect();
    assert_eq!(hits.len(), 2, "{events:?}");
    assert_eq!(
        shield_of(&arena, 2, "test_reflexes"),
        hits[0] * trigger_percent("test_reflexes", 0) / 100
    );
}

#[test]
fn a_heal_paid_in_mana_reaches_its_caster_through_a_link() {
    // Lifeprice: a health-cost heal never reaches its caster; under Test
    // Bell (Ichor Carapace) its cost is Mana, so the overheal flows back.
    let overflow = |bell: bool| {
        let mut arena = fixture_match(2);
        if bell {
            cast(&mut arena, 0, "test_bell", 0);
        }
        cast(&mut arena, 0, "test_kinbond", 2);
        arena.fighters[0].health = 20_000;
        assert_eq!(rejection(&press(&mut arena, 0, "test_offering", 2)), None);
        healed(&idle(&mut arena, 60), 0)
    };
    assert_eq!(overflow(false), 0);
    assert!(overflow(true) > 0);
}

#[test]
fn charges_recharge_one_after_another() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_rally", 0);
    let quickdraw = spell("test_quickdraw");
    let per = quickdraw.spell().cooldown_ticks;
    assert_eq!(arena.fighters[0].charges(quickdraw), 2);
    assert_eq!(rejection(&press(&mut arena, 0, "test_quickdraw", 1)), None);
    assert_eq!(arena.fighters[0].charges(quickdraw), 1);
    assert_eq!(arena.fighters[0].cooldown_remaining(quickdraw), 0);
    assert_eq!(rejection(&press(&mut arena, 0, "test_quickdraw", 1)), None);
    assert_eq!(arena.fighters[0].charges(quickdraw), 0);
    assert_eq!(
        rejection(&press(&mut arena, 0, "test_quickdraw", 1)),
        Some(Rejection::Cooldown)
    );
    // The first charge comes back a full cooldown after it was spent.
    let wait = arena.fighters[0].cooldown_remaining(quickdraw);
    assert!(wait > 0 && wait <= per);
    idle(&mut arena, wait);
    assert_eq!(arena.fighters[0].charges(quickdraw), 1);
    idle(&mut arena, per);
    assert_eq!(arena.fighters[0].charges(quickdraw), 2);
    assert_eq!(arena.fighters[0].cooldowns[quickdraw.index()], 0);
}

#[test]
fn a_shared_cooldown_leaves_its_partner_waiting() {
    let mut arena = fixture_match(1);
    let quickdraw = spell("test_quickdraw");
    let (shared, ticks) = spell("test_lunge").spell().shared_cooldown.clone();
    assert_eq!(shared, vec![quickdraw]);
    cast(&mut arena, 0, "test_lunge", 1);
    assert_eq!(arena.fighters[0].charges(quickdraw), 0);
    // Counted down once as the tick ended.
    assert_eq!(arena.fighters[0].cooldown_remaining(quickdraw), ticks - 1);
    idle(&mut arena, ticks - 1);
    assert_eq!(arena.fighters[0].charges(quickdraw), 1);
}

#[test]
fn cooldowns_reset_on_an_interrupt_and_shorten_on_a_control_or_a_cast() {
    let mut arena = fixture_match(1);
    let lunge = spell("test_lunge");
    cast(&mut arena, 0, "test_drill", 0);
    cast(&mut arena, 0, "test_lunge", 1);
    let full = arena.fighters[0].cooldowns[lunge.index()];
    assert!(full > 0);
    // Actor 1 starts a timed cast; actor 0 interrupts it.
    press(&mut arena, 1, "test_quickdraw", 0);
    assert!(arena.fighters[1].active_cast.is_some());
    let events = cast(&mut arena, 0, "test_kick", 1);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::CastInterrupted { by: Some(_), .. }))
    );
    assert_eq!(arena.fighters[0].cooldowns[lunge.index()], 0);
    // A control landed takes its share off.
    cast(&mut arena, 0, "test_lunge", 1);
    let before = arena.fighters[0].cooldowns[lunge.index()];
    let by = match rule_of("test_drill", 1).effects[0] {
        SpellEffect::ReduceCooldown { by_ticks, .. } => by_ticks,
        _ => unreachable!(),
    };
    arena.fighters[1].auras.clear();
    arena.fighters[1].diminishing.clear();
    cast(&mut arena, 0, "test_bash", 1);
    let after = arena.fighters[0].cooldowns[lunge.index()];
    assert_eq!(after, before - 1 - by, "{before} {after}");
    // A cast's own `ReduceCooldown` too.
    let at = arena.fighters[0].cooldowns[lunge.index()];
    cast(&mut arena, 0, "test_rally", 0);
    assert_eq!(
        arena.fighters[0].cooldowns[lunge.index()],
        (at - 1).saturating_sub(by)
    );
}

#[test]
fn a_free_cast_ignores_the_cooldown_once_per_aura() {
    let mut arena = fixture_match(1);
    let lunge = spell("test_lunge");
    cast(&mut arena, 0, "test_lunge", 1);
    assert_eq!(
        rejection(&press(&mut arena, 0, "test_lunge", 1)),
        Some(Rejection::Cooldown)
    );
    cast(&mut arena, 0, "test_challenge", 1);
    let cooling = arena.fighters[0].cooldowns[lunge.index()];
    assert_eq!(rejection(&press(&mut arena, 0, "test_lunge", 1)), None);
    // Its cooldown ran on untouched.
    assert_eq!(arena.fighters[0].cooldowns[lunge.index()], cooling - 1);
    assert_eq!(
        rejection(&press(&mut arena, 0, "test_lunge", 1)),
        Some(Rejection::Cooldown)
    );
    // A new aura allows another.
    idle(&mut arena, 5);
    arena.fighters[0].cooldowns[spell("test_challenge").index()] = 0;
    press(&mut arena, 0, "test_challenge", 1);
    assert_eq!(rejection(&press(&mut arena, 0, "test_lunge", 1)), None);
}

/// ADR 0114 amended 2026-12-16 (the user's decision): a free cast neither
/// waits for its cooldown nor starts it, so a ready one at a marked unit
/// leaves it ready; the next at the same aura starts it.
#[test]
fn a_ready_free_cast_starts_no_cooldown() {
    let mut arena = fixture_match(1);
    let lunge = spell("test_lunge");
    cast(&mut arena, 0, "test_challenge", 1);
    assert_eq!(arena.fighters[0].cooldowns[lunge.index()], 0);
    assert!(arena.is_free_cast(0, lunge, Some(1)));
    assert_eq!(rejection(&press(&mut arena, 0, "test_lunge", 1)), None);
    assert_eq!(arena.fighters[0].cooldowns[lunge.index()], 0);
    assert!(!arena.is_free_cast(0, lunge, Some(1)));
    idle(&mut arena, 5);
    arena.fighters[0].gcd_remaining = 0;
    assert_eq!(rejection(&press(&mut arena, 0, "test_lunge", 1)), None);
    assert!(arena.fighters[0].cooldowns[lunge.index()] > 0);
}

#[test]
fn a_full_ledger_spends_no_free_cast() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_lunge", 1);
    cast(&mut arena, 0, "test_challenge", 1);
    let filler = Entry {
        mark: Mark::Cooldown,
        spell: spell("test_retort"),
        leaf: 0,
        caster: 0,
        other: 0,
        ticks: 1_000,
        amount: 0,
    };
    let ledger = &mut arena.fighters[0].ledger;
    while ledger.push(filler) {}
    assert_eq!(ledger.entries.len(), crate::procs::MAX_ENTRIES);
    assert_eq!(
        rejection(&press(&mut arena, 0, "test_lunge", 1)),
        Some(Rejection::Cooldown)
    );
}

#[test]
fn a_kill_within_the_window_refunds_the_cost() {
    let run = |health: u32| {
        let mut arena = fixture_match(2);
        arena.fighters[1].health = health;
        cast(&mut arena, 0, "test_lunge", 1);
        idle(&mut arena, 3);
        (mana(&arena, 0), arena.fighters[1].health)
    };
    let (kept, alive) = run(30_000);
    let (refunded, dead) = run(1);
    assert!(alive > 0);
    assert_eq!(dead, 0);
    let cost = spell("test_lunge").spell().resource_costs[0].amount;
    assert_eq!(refunded, (kept + cost).min(100));
    // A death after the window refunds nothing.
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_lunge", 1);
    let window = spell("test_lunge").spell().refund_ticks;
    idle(&mut arena, window + 1);
    assert!(
        !arena.fighters[0]
            .ledger
            .holds(|entry| entry.mark == Mark::Refund)
    );
}

#[test]
fn a_capped_gain_grants_at_most_its_share_a_second_from_marked_dealers() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_bell", 0);
    // Unmarked, the dealer's blows grant nothing.
    let before = momentum(&arena, 0);
    cast(&mut arena, 1, "test_vein_hook", 0);
    assert_eq!(momentum(&arena, 0), before);
    cast(&mut arena, 0, "test_challenge", 1);
    // Start just after a second turns.
    while !(arena.tick() + 1).is_multiple_of(TICKS_PER_SECOND) {
        arena.step(&[]);
    }
    arena.step(&[]);
    let start = momentum(&arena, 0);
    for _ in 0..4 {
        cast(&mut arena, 1, "test_vein_hook", 0);
    }
    assert_eq!(
        momentum(&arena, 0),
        start + 6,
        "4 a blow, at most 6 a second"
    );
    while !arena.tick().is_multiple_of(TICKS_PER_SECOND) {
        arena.step(&[]);
    }
    cast(&mut arena, 1, "test_vein_hook", 0);
    assert_eq!(momentum(&arena, 0), start + 10, "a new second");
}

#[test]
fn an_aura_end_fires_on_expiry_but_not_on_a_dispel() {
    let mut arena = fixture_match(1);
    let hound = cast(&mut arena, 0, "test_call_hound", 0)
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .unwrap();
    arena.fighters[hound].position = Position {
        x: 40_000,
        z: -30_000,
    };
    arena.fighters[0].health = 20_000;
    cast(&mut arena, 0, "test_rally", 0);
    let before = momentum(&arena, 0);
    let duration = bears(&arena, 0, "test_rally", 0).unwrap().remaining_ticks;
    // It runs out the tick after its last (it is removed at 0).
    let events = idle(&mut arena, duration + 1);
    assert!(healed(&events, 0) > 0);
    assert_eq!(momentum(&arena, 0), before + 10);
    let gap = arena.fighters[0]
        .position
        .distance_squared(arena.fighters[hound].position)
        .unsigned_abs();
    assert!(gap <= 2_000u64.pow(2), "beside the hound");
    // Dispelled, it fires nothing.
    cast(&mut arena, 0, "test_rally", 0);
    let at = momentum(&arena, 0);
    let mut purged = false;
    for _ in 0..4 {
        cast(&mut arena, 1, "test_lye", 0);
        purged |= bears(&arena, 0, "test_rally", 0).is_none();
    }
    assert!(purged);
    let events = idle(&mut arena, duration + 1);
    assert_eq!(healed(&events, 0), 0);
    // Momentum only decays out of combat.
    assert!(momentum(&arena, 0) <= at);
}

#[test]
fn an_aura_end_leaves_its_bearer_when_the_companion_is_out_of_range() {
    let mut arena = fixture_match(1);
    let hound = cast(&mut arena, 0, "test_call_hound", 0)
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .unwrap();
    arena.fighters[0].health = 20_000;
    cast(&mut arena, 0, "test_rally", 0);
    let duration = bears(&arena, 0, "test_rally", 0).unwrap().remaining_ticks;
    let range = rule_of("test_rally", 0).range_mm;
    idle(&mut arena, duration - 1);
    // Farther than the proc's range as it runs out.
    arena.fighters[hound].position = Position { x: 0, z: 30_000 };
    let at = arena.fighters[0].position;
    assert!(
        at.distance_squared(arena.fighters[hound].position)
            .unsigned_abs()
            > u64::from(range).pow(2)
    );
    let events = idle(&mut arena, 2);
    assert!(healed(&events, 0) > 0, "the rally ran out");
    assert!(bears(&arena, 0, "test_rally", 0).is_none());
    let moved = arena.fighters[0]
        .position
        .distance_squared(at)
        .unsigned_abs();
    assert!(moved < 1_000u64.pow(2), "stays where it sank");
}

#[test]
fn a_ghoul_swing_refreshes_the_owners_venom() {
    let mut arena = fixture_match(1);
    cast(&mut arena, 0, "test_bell", 0);
    let ghoul = cast(&mut arena, 0, "test_raise", 0)
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .unwrap();
    cast(&mut arena, 0, "test_venom", 1);
    // Some of the venom's time runs out before the claws start.
    idle(&mut arena, 30);
    arena.set_auto_attacks(true);
    let mut refreshed = false;
    for _ in 0..100 {
        let left = bears(&arena, 1, "test_venom", 0).unwrap().remaining_ticks;
        let events = arena.step(&[]);
        let bit = events.iter().any(|event| {
            matches!(
                *event,
                ArenaEvent::Hit {
                    actor,
                    target: 1,
                    source: Source::AutoAttack,
                    ..
                } if actor == ghoul
            )
        });
        let now = bears(&arena, 1, "test_venom", 0).unwrap().remaining_ticks;
        if bit {
            assert!(now > left, "a claw starts the venom over: {left} -> {now}");
            refreshed = true;
            break;
        }
        assert!(now < left);
    }
    assert!(refreshed, "the ghoul struck");
}

#[test]
fn heals_grow_while_the_companion_is_down() {
    let heal_with = |kill: bool| {
        let mut arena = fixture_match(2);
        let hound = cast(&mut arena, 0, "test_call_hound", 0)
            .iter()
            .find_map(|event| match *event {
                ArenaEvent::Summoned { unit, .. } => Some(unit),
                _ => None,
            })
            .unwrap();
        if kill {
            arena.fighters[hound].health = 1;
            arena.fighters[hound].position = arena.fighters[1].position;
            cast(&mut arena, 1, "test_vein_hook", hound);
            assert_eq!(arena.fighters[hound].health, 0);
            assert!(companion_down(&arena.fighters, 0));
        }
        arena.fighters[2].health = 10_000;
        press(&mut arena, 0, "test_offering", 2);
        healed(&idle(&mut arena, 50), 2)
    };
    let up = heal_with(false);
    let down = heal_with(true);
    assert_eq!(down, up * 110 / 100);
}

#[test]
fn pet_swings_refresh_the_owners_aura_and_slow_under_attack() {
    let mut arena = fixture_match(1);
    arena.set_auto_attacks(true);
    cast(&mut arena, 0, "test_bell", 0);
    let hound = cast(&mut arena, 0, "test_call_hound", 0)
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .unwrap();
    cast(&mut arena, 0, "test_send", 1);
    let mut slowed = false;
    for _ in 0..120 {
        arena.step(&[]);
        slowed |= bears(&arena, 1, "test_reflexes", 0).is_some();
        if slowed {
            break;
        }
    }
    assert!(slowed, "the hound's bite under Attack slows");
    let _ = hound;
}

#[test]
fn procs_and_ledgers_hash_restore_and_play_the_same() {
    let script = |arena: &mut Arena| -> Vec<ArenaEvent> {
        let mut events = Vec::new();
        events.extend(cast(arena, 0, "test_bell", 0));
        events.extend(cast(arena, 0, "test_retort", 0));
        events.extend(cast(arena, 0, "test_challenge", 1));
        events.extend(cast(arena, 0, "test_lunge", 1));
        events.extend(cast(arena, 1, "test_vein_hook", 0));
        events.extend(idle(arena, 5));
        events
    };
    let mut a = fixture_match(2);
    let mut b = fixture_match(2);
    assert_eq!(script(&mut a), script(&mut b));
    assert_eq!(a.state_hash(), b.state_hash());
    assert!(!a.fighters[0].ledger.is_empty(), "the ledger remembers");
    let mut restored = Arena::restore(fixture(), a.tick(), a.fighters.clone(), None).unwrap();
    restored.set_auto_attacks(false);
    assert_eq!(restored.state_hash(), a.state_hash());
    for _ in 0..40 {
        assert_eq!(restored.step(&[]), a.step(&[]));
        assert_eq!(restored.state_hash(), a.state_hash());
    }
    // A ledger naming a unit off the roster is refused.
    let mut broken = a.fighters.clone();
    broken[0].ledger.push(Entry {
        mark: Mark::Unit,
        spell: spell("test_quarantine"),
        leaf: 0,
        caster: 0,
        other: 99,
        ticks: 5,
        amount: 0,
    });
    assert!(Arena::restore(fixture(), a.tick(), broken, None).is_none());
}
