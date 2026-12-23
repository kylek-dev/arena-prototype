//! Control behaviour and aura rules (ADR 0118, matrix rows M63 and M64):
//! each control's behaviour (motion, breaking, immunity while held) from
//! its category's defaults in data with an ability's overrides; damage
//! thresholds with a grace, damage over time counting; overrides on the
//! Fear category (held still, immune, unbreakable; broken by any blow);
//! flight from the caster's companion and from the caster once it falls;
//! an aura on one unit at a time per caster; landing curing the caster's
//! own damage over time; strains passing by the caster's incapacitate; a
//! zone landing another ability's aura; hashing and restore mid-threshold.
//! The test class's controls and the melee fixture's slice 1.15 spells are
//! the subjects; amounts and times come from the data.

use super::*;
use crate::auras::GRACE_MARK;
use crate::map::fixture;
use crate::spells::{Breaks, ControlRules, FleeFrom, Motion};

/// A match of `class`, `team_size` a side (even actors one team, odd the
/// other), auto attacks off, standing in a line 1.2 m apart.
fn fixture_match(class: Class, team_size: usize) -> Arena {
    let mut arena = Arena::seated(fixture(), &vec![class; team_size * 2]).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
    }
    arena
}

fn put(arena: &mut Arena, actor: usize, x: i32, z: i32) {
    arena.fighters[actor].position = Position { x, z };
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn command(arena: &mut Arena, actor: usize, key: &str, target: usize) -> ArenaCommand {
    arena.fighters[actor].gcd_remaining = 0;
    arena.fighters[actor].cooldowns[spell(key).index()] = 0;
    ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }
}

/// Casts now with the GCD and cooldown cleared; it must not be refused.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let order = command(arena, actor, key, target);
    let events = arena.step(&[order]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{key}: {events:?}"
    );
    events
}

/// Casts `key` and steps until its control lands on `target` (a timed
/// cast completes), keeping `target` where it stands.
fn land(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let at = arena.fighters[target].position;
    let mut events = cast(arena, actor, key, target);
    for _ in 0..90 {
        if events.iter().any(
            |event| matches!(event, ArenaEvent::ControlApplied { target: t, .. } if *t == target),
        ) {
            return events;
        }
        put(arena, target, at.x, at.z);
        events = arena.step(&[]);
    }
    panic!("{key} never landed on {target}");
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

/// `target`'s control aura of `key` from `caster`, if it holds one.
fn held(arena: &Arena, target: usize, key: &str, caster: usize) -> Option<Aura> {
    arena.fighters[target]
        .auras
        .iter()
        .find(|aura| aura.spell == spell(key) && aura.caster == caster)
        .copied()
}

fn broken(events: &[ArenaEvent], target: usize) -> Option<(usize, Option<usize>)> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::ControlBroken {
            actor,
            target: t,
            by,
            ..
        } if t == target => Some((actor, by)),
        _ => None,
    })
}

fn rules_of(key: &str) -> ControlRules {
    crate::auras::aura_spec(spell(key), 0)
        .and_then(|spec| spec.hold)
        .expect("a control")
}

/// The threshold of a 30,000 reference fighter under `key`, in damage, and
/// its grace in ticks.
fn threshold(arena: &Arena, target: usize, key: &str) -> (u32, u32) {
    let Breaks::Threshold {
        percent,
        grace_ticks,
    } = rules_of(key).breaks
    else {
        panic!("{key} breaks past a threshold");
    };
    let max = arena.fighters[target].max_health();
    (
        (u64::from(max) * u64::from(percent) / 100) as u32,
        grace_ticks,
    )
}

fn damage_of(key: &str) -> u32 {
    match spell(key).spell().effects[0] {
        SpellEffect::Damage { amount, .. } => amount,
        SpellEffect::DamageOverTime {
            total_damage,
            duration_ticks,
            tick_interval_ticks,
            ..
        } => total_damage / (duration_ticks / tick_interval_ticks),
        ref other => panic!("{key}: {other:?}"),
    }
}

#[test]
fn each_category_takes_its_defaults_from_data_and_an_ability_overrides_them() {
    use crate::spells::Control;
    let data = crate::data::CombatData::embedded().rules();
    for (key, control) in [
        ("clout", Control::Stun),
        ("slumber", Control::Incapacitate),
        ("dread", Control::Fear),
        ("hush", Control::Silence),
        ("thornbind", Control::Root),
        ("wrench", Control::Disarm),
    ] {
        assert_eq!(
            rules_of(key),
            data.controls.default_rules(control),
            "{key} takes its category's defaults"
        );
    }
    // The user's defaults (2026-12-12): stun never breaks, incapacitate on
    // any damage, fear and root past a threshold; fear flees the caster,
    // silence and disarm leave the unit free.
    assert_eq!(rules_of("clout").breaks, Breaks::Never);
    assert_eq!(rules_of("slumber").breaks, Breaks::AnyDamage);
    for key in ["dread", "thornbind"] {
        assert!(matches!(
            rules_of(key).breaks,
            Breaks::Threshold {
                percent: 1..=100,
                ..
            }
        ));
    }
    assert_eq!(
        (rules_of("dread").motion, rules_of("dread").flee_from),
        (Motion::Flee, FleeFrom::Caster)
    );
    assert_eq!(rules_of("thornbind").motion, Motion::Still);
    assert_eq!(rules_of("hush").motion, Motion::Free);
    // Overrides on the Fear category: held still, immune and unbreakable;
    // broken by any blow; fleeing a companion. Their DR stays Fear's.
    let hold = rules_of("test_hold");
    assert_eq!((hold.motion, hold.breaks), (Motion::Still, Breaks::Never));
    assert!(hold.immunity.damage && hold.immunity.harmful && hold.immunity.untargetable);
    assert_eq!(rules_of("test_startle").breaks, Breaks::AnyDamage);
    assert_eq!(rules_of("test_howl").flee_from, FleeFrom::Companion);
    for key in ["test_hold", "test_startle", "test_howl"] {
        assert!(spell(key).spell().applies_control(Control::Fear), "{key}");
    }
    // Swings and pets hold off a control that takes control away and that
    // damage may break: not the unbreakable hold, not a root.
    assert!(spell("dread").spell().applies_breakable_control());
    assert!(spell("slumber").spell().applies_breakable_control());
    assert!(!spell("test_hold").spell().applies_breakable_control());
    assert!(!spell("thornbind").spell().applies_breakable_control());
    assert!(!spell("clout").spell().applies_breakable_control());
}

#[test]
fn a_fear_breaks_past_its_threshold_counting_only_blows_after_its_grace() {
    let mut arena = fixture_match(Class::Test, 2);
    land(&mut arena, 0, "dread", 1);
    let (limit, grace) = threshold(&arena, 1, "dread");
    let haft = damage_of("haft_strike");
    assert!(haft < limit && 2 * haft >= limit, "the test's blows");
    let aura = held(&arena, 1, "dread", 0).expect("feared");
    assert_ne!(aura.amount & GRACE_MARK, 0, "its grace is marked");
    // In the grace, two blows past the threshold: it holds.
    let place = |arena: &mut Arena| put(arena, 1, 45_000, -30_000 + 1_200);
    place(&mut arena);
    let orders = [
        command(&mut arena, 0, "haft_strike", 1),
        command(&mut arena, 2, "haft_strike", 1),
    ];
    let events = arena.step(&orders);
    assert_eq!(broken(&events, 1), None, "the grace ignores them");
    assert!(held(&arena, 1, "dread", 0).is_some());
    // Past the grace, one blow counts; the second reaches the threshold.
    for _ in 0..grace {
        place(&mut arena);
        arena.step(&[]);
    }
    place(&mut arena);
    let events = cast(&mut arena, 2, "haft_strike", 1);
    assert_eq!(broken(&events, 1), None);
    assert_eq!(held(&arena, 1, "dread", 0).unwrap().amount, haft);
    place(&mut arena);
    let events = cast(&mut arena, 2, "haft_strike", 1);
    assert_eq!(broken(&events, 1), Some((0, Some(2))));
    assert!(held(&arena, 1, "dread", 0).is_none());
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::AuraRemoved {
            target: 1,
            reason: AuraRemoval::Broken,
            ..
        }
    )));
}

/// Damage over time alone breaks a fear or a root once it has struck the
/// category's `periodic_percent` of the bearer's health (the user's
/// decision 2026-12-21: a root's share a little larger than a fear's).
#[test]
fn damage_over_time_counts_toward_a_threshold_and_a_root_breaks_too() {
    let per_pulse = damage_of("blight");
    let (fear, root) = (rules_of("dread"), rules_of("thornbind"));
    assert!(0 < fear.periodic_percent && fear.periodic_percent < root.periodic_percent);
    for key in ["dread", "thornbind"] {
        let mut arena = fixture_match(Class::Test, 2);
        cast(&mut arena, 2, "blight", 1);
        land(&mut arena, 0, key, 1);
        let (_, grace) = threshold(&arena, 1, key);
        let share = rules_of(key).periodic_percent;
        let limit = (u64::from(arena.fighters[1].max_health()) * u64::from(share) / 100) as u32;
        let pulses = limit.div_ceil(per_pulse);
        // The pulses after the grace break it on the one that reaches the
        // threshold, credited to the blight's caster.
        let mut counted = 0;
        let mut ticks = 0;
        loop {
            put(&mut arena, 1, 45_000, -30_000 + 1_200);
            let events = arena.step(&[]);
            ticks += 1;
            let pulsed = events.iter().any(|event| {
                matches!(
                    event,
                    ArenaEvent::Hit {
                        target: 1,
                        source: Source::Periodic(_),
                        ..
                    }
                )
            });
            if pulsed && ticks > grace {
                counted += 1;
            }
            if let Some(by) = broken(&events, 1) {
                assert_eq!(by, (0, Some(2)), "{key}");
                break;
            }
            assert!(ticks < 300, "{key} never broke");
        }
        assert_eq!(counted, pulses, "{key}");
    }
}

#[test]
fn a_fear_category_hold_keeps_still_immune_and_unbroken_and_a_startle_breaks_at_once() {
    let mut arena = fixture_match(Class::TestMelee, 2);
    cast(&mut arena, 0, "test_hold", 1);
    let at = arena.fighters[1].position;
    // Held still for its time: no flight, and blows are refused.
    let order = command(&mut arena, 2, "pulse", 1);
    let events = arena.step(&[order]);
    assert!(
        events.iter().any(|event| matches!(
            event,
            ArenaEvent::Rejected {
                reason: Rejection::Untargetable,
                ..
            }
        )),
        "untargetable to enemies: {events:?}"
    );
    idle(&mut arena, 20);
    assert_eq!(arena.fighters[1].position, at, "it stands still");
    assert!(arena.fighters[1].auras.controls().lost_control());
    assert!(arena.fighters[1].auras.immunity().damage);
    assert!(
        held(&arena, 1, "test_hold", 0).is_some(),
        "nothing broke it"
    );
    // It counts toward Fear's diminishing returns.
    let fear = crate::data::CombatData::embedded()
        .rules()
        .diminishing_returns
        .kinds
        .fear;
    assert_eq!(arena.fighters[1].diminishing.entry(fear).applications, 1);

    // A startle breaks on the first blow, in what would be a grace.
    let mut arena = fixture_match(Class::TestMelee, 2);
    cast(&mut arena, 0, "test_startle", 1);
    assert!(arena.fighters[1].auras.fear_source() == Some(0));
    put(&mut arena, 1, 45_000, -30_000 + 1_200);
    let events = cast(&mut arena, 2, "pulse", 1);
    assert_eq!(broken(&events, 1), Some((0, Some(2))));
}

#[test]
fn a_howl_flees_from_the_hound_then_from_the_caster_once_it_falls() {
    let mut arena = fixture_match(Class::TestMelee, 1);
    let raised = cast(&mut arena, 0, "test_call_hound", 0);
    let hound = raised
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .expect("the hound rose");
    // Caster to the south, hound to the east of the enemy.
    put(&mut arena, 0, 40_000, -20_000);
    put(&mut arena, hound, 47_000, -10_000);
    put(&mut arena, 1, 42_000, -10_000);
    cast(&mut arena, 0, "test_howl", 0);
    assert_eq!(arena.fighters[1].auras.fear_source(), Some(0));
    let start = arena.fighters[1].position;
    idle(&mut arena, 3);
    let now = arena.fighters[1].position;
    assert!(
        start.x - now.x > (now.z - start.z).abs() * 10,
        "away from the hound (west), not the caster: {start:?} → {now:?}"
    );
    // The hound falls: it flees from the caster (north).
    arena.fighters[hound].health = 0;
    put(&mut arena, 1, 40_000, -10_000);
    idle(&mut arena, 3);
    let then = arena.fighters[1].position;
    assert!(
        then.z > -10_000 && then.x == 40_000,
        "north, from the caster: {then:?}"
    );
}

#[test]
fn a_swoon_is_on_one_unit_at_a_time_and_cures_its_casters_own_strains() {
    let mut arena = fixture_match(Class::TestMelee, 2);
    // Unit 0's and unit 2's strains on 1; 0's swoon cures only 0's.
    cast(&mut arena, 0, "test_fever", 1);
    cast(&mut arena, 2, "test_fever", 1);
    let events = cast(&mut arena, 0, "test_swoon", 1);
    let cured: Vec<(usize, AuraRemoval)> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraRemoved {
                actor,
                target: 1,
                spell: s,
                reason,
                ..
            } if s == spell("test_fever") => Some((actor, reason)),
            _ => None,
        })
        .collect();
    assert!(!cured.is_empty());
    assert!(
        cured
            .iter()
            .all(|&cure| cure == (0, AuraRemoval::Dispelled))
    );
    assert!(held(&arena, 1, "test_fever", 0).is_none());
    assert!(held(&arena, 1, "test_fever", 2).is_some());
    // Another player's strain still breaks it, once its pulses reach the
    // incapacitate's share (not on the first, the user's decision
    // 2026-12-21).
    let share = rules_of("test_swoon").periodic_percent;
    assert!(share > 0);
    let mut pulses = 0;
    let by = loop {
        let events = arena.step(&[]);
        pulses += events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    ArenaEvent::Hit {
                        target: 1,
                        source: Source::Periodic(_),
                        ..
                    }
                )
            })
            .count();
        if let Some(by) = broken(&events, 1) {
            break by;
        }
        assert!(
            held(&arena, 1, "test_swoon", 0).is_some(),
            "it held until broken"
        );
    };
    assert_eq!(by, (0, Some(2)));
    assert!(pulses > 1, "one pulse does not break it");

    // A new cast on another unit ends the old one there (`Cancelled`).
    let mut arena = fixture_match(Class::TestMelee, 2);
    cast(&mut arena, 0, "test_swoon", 1);
    let events = cast(&mut arena, 0, "test_swoon", 3);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::AuraRemoved {
            actor: 0,
            target: 1,
            reason: AuraRemoval::Cancelled,
            ..
        }
    )));
    assert!(held(&arena, 1, "test_swoon", 0).is_none());
    assert!(held(&arena, 3, "test_swoon", 0).is_some());
    // Another caster's swoon stands beside it.
    cast(&mut arena, 2, "test_swoon", 1);
    cast(&mut arena, 0, "test_swoon", 3);
    assert!(held(&arena, 1, "test_swoon", 2).is_some());
}

#[test]
fn a_strain_passes_by_its_casters_incapacitate() {
    let rule = spell("test_fever")
        .spell()
        .spread
        .expect("Test Fever spreads");
    let mut arena = fixture_match(Class::TestMelee, 3);
    put(&mut arena, 0, 0, -12_000);
    put(&mut arena, 1, 0, 0);
    put(&mut arena, 3, 1_000, 0);
    put(&mut arena, 5, 2_000, 0);
    cast(&mut arena, 0, "test_fever", 1);
    cast(&mut arena, 0, "test_swoon", 3);
    let mut jumped = Vec::new();
    for _ in 0..rule.every_ticks + 1 {
        for event in arena.step(&[]) {
            if let ArenaEvent::Spread { from, to, .. } = event {
                jumped.push((from, to));
            }
        }
    }
    assert_eq!(jumped, [(1, 5)], "3, nearer, slumbers under 0's swoon");
    assert!(held(&arena, 3, "test_swoon", 0).is_some());
}

#[test]
fn a_flask_zone_lands_the_strain_itself_on_entering_and_each_second() {
    let mut arena = fixture_match(Class::TestMelee, 1);
    let point = Position { x: 45_000, z: 0 };
    put(&mut arena, 1, point.x + 1_000, point.z);
    arena.fighters[0].gcd_remaining = 0;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: spell("test_flask"),
        point,
    }]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    let mut events = Vec::new();
    for _ in 0..45 {
        put(&mut arena, 1, point.x + 1_000, point.z);
        events.extend(arena.step(&[]));
    }
    // The aura is Test Fever's own (the same strain), cast by unit 0.
    let landings = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                ArenaEvent::AuraApplied { actor: 0, target: 1, spell: s, effect: 0, .. }
                | ArenaEvent::AuraRefreshed { actor: 0, target: 1, spell: s, effect: 0, .. }
                    if *s == spell("test_fever")
            )
        })
        .count();
    assert!(landings >= 2, "on entering and each second: {landings}");
    let aura = held(&arena, 1, "test_fever", 0).expect("the strain");
    assert_eq!(aura.effect, 0);
    assert!(crate::procs::spread(&arena.fighters[0].auras, spell("test_fever")).is_some());
    assert!(spell("test_fever").lands_from_areas());
    assert!(!spell("test_rupture").lands_from_areas());
}

#[test]
fn a_threshold_in_progress_hashes_restores_and_validates() {
    let mut arena = fixture_match(Class::Test, 1);
    land(&mut arena, 0, "dread", 1);
    let (_, grace) = threshold(&arena, 1, "dread");
    idle(&mut arena, grace);
    put(&mut arena, 1, 45_000, -30_000 + 1_200);
    cast(&mut arena, 0, "haft_strike", 1);
    let aura = held(&arena, 1, "dread", 0).expect("feared");
    assert_eq!(aura.amount, damage_of("haft_strike"));
    let fighters = arena.fighters().to_vec();
    let restored = Arena::restore(fixture(), arena.tick(), fighters.clone(), None).unwrap();
    assert_eq!(restored.state_hash(), arena.state_hash());
    // The count is hashed.
    let mut other = fighters.clone();
    let slot = other[1]
        .auras
        .iter()
        .position(|a| a.spell == spell("dread"))
        .unwrap();
    other[1].auras.get_mut(slot).unwrap().amount += 1;
    let changed = Arena::restore(fixture(), arena.tick(), other, None).unwrap();
    assert_ne!(changed.state_hash(), arena.state_hash());
    // A count past the data's amounts, or an amount on a control without a
    // threshold, is refused.
    let mut bad = fighters.clone();
    bad[1].auras.get_mut(slot).unwrap().amount = crate::data::MAX_AMOUNT + 1;
    assert!(Arena::restore(fixture(), arena.tick(), bad, None).is_none());
    // A count at its threshold would have broken it; just below stands.
    let (limit, _) = threshold(&arena, 1, "dread");
    let mut at = fighters.clone();
    at[1].auras.get_mut(slot).unwrap().amount = limit;
    assert!(Arena::restore(fixture(), arena.tick(), at.clone(), None).is_none());
    at[1].auras.get_mut(slot).unwrap().amount = limit - 1;
    assert!(Arena::restore(fixture(), arena.tick(), at, None).is_some());
    let mut stunned = fixture_match(Class::Test, 1);
    cast(&mut stunned, 0, "clout", 1);
    let mut bad = stunned.fighters().to_vec();
    let slot = bad[1]
        .auras
        .iter()
        .position(|a| a.spell == spell("clout"))
        .unwrap();
    bad[1].auras.get_mut(slot).unwrap().amount = 1;
    assert!(Arena::restore(fixture(), stunned.tick(), bad, None).is_none());
}

/// `target`'s threshold count under `key` from `caster`: `None` while its
/// grace runs.
fn count(arena: &Arena, target: usize, key: &str, caster: usize) -> Option<u32> {
    let aura = held(arena, target, key, caster).expect("held");
    (aura.amount & GRACE_MARK == 0).then_some(aura.amount)
}

#[test]
fn a_blow_a_shield_takes_still_counts_toward_a_threshold() {
    let mut arena = fixture_match(Class::Test, 2);
    land(&mut arena, 0, "dread", 1);
    let (_, grace) = threshold(&arena, 1, "dread");
    idle(&mut arena, grace);
    // A friend's ward on 1 holds more than the blow.
    let ward = spell("test_ward");
    let holds = match ward.spell().effects[0] {
        SpellEffect::Shield { amount, .. } => amount,
        ref other => panic!("{other:?}"),
    };
    let haft = damage_of("haft_strike");
    assert!(holds > haft, "the ward takes the whole blow");
    let mut list: Vec<Aura> = arena.fighters[1].auras.iter().copied().collect();
    list.push(Aura {
        spell: ward,
        effect: 0,
        caster: 3,
        remaining_ticks: 240,
        amount: holds,
    });
    arena.fighters[1].auras = crate::auras::Auras::from_list(&list).unwrap();
    let health = arena.fighters[1].health;
    put(&mut arena, 1, 45_000, -30_000 + 1_200);
    let events = cast(&mut arena, 2, "haft_strike", 1);
    assert_eq!(arena.fighters[1].health, health, "absorbed: {events:?}");
    assert_eq!(count(&arena, 1, "dread", 0), Some(haft));
}

#[test]
fn two_threshold_controls_on_one_unit_count_apart_and_a_refresh_restarts_the_grace() {
    let mut arena = fixture_match(Class::Test, 2);
    land(&mut arena, 0, "dread", 1);
    let (_, grace) = threshold(&arena, 1, "dread");
    assert!(grace > 2);
    // Dread's grace runs out first, Thornbind's (landed later) still runs.
    idle(&mut arena, grace - 2);
    put(&mut arena, 1, 45_000, -30_000 + 1_200);
    cast(&mut arena, 2, "thornbind", 1);
    idle(&mut arena, 2);
    put(&mut arena, 1, 45_000, -30_000 + 1_200);
    let haft = damage_of("haft_strike");
    cast(&mut arena, 2, "haft_strike", 1);
    assert_eq!(count(&arena, 1, "dread", 0), Some(haft));
    assert_eq!(count(&arena, 1, "thornbind", 2), None, "in its grace");
    // Past Thornbind's grace too: each counts the next blow on its own.
    idle(&mut arena, grace);
    put(&mut arena, 1, 45_000, -30_000 + 1_200);
    let events = cast(&mut arena, 0, "haft_strike", 1);
    assert_eq!(
        broken(&events, 1),
        Some((0, Some(0))),
        "Dread reached 2 blows"
    );
    assert_eq!(count(&arena, 1, "thornbind", 2), Some(haft));

    // A refresh restarts the grace and drops the count.
    let mut arena = fixture_match(Class::Test, 2);
    land(&mut arena, 0, "dread", 1);
    idle(&mut arena, grace);
    put(&mut arena, 1, 45_000, -30_000 + 1_200);
    cast(&mut arena, 2, "haft_strike", 1);
    assert_eq!(count(&arena, 1, "dread", 0), Some(haft));
    land(&mut arena, 0, "dread", 1);
    assert_eq!(count(&arena, 1, "dread", 0), None, "a new grace");
    put(&mut arena, 1, 45_000, -30_000 + 1_200);
    let events = cast(&mut arena, 2, "haft_strike", 1);
    assert_eq!(broken(&events, 1), None);
    assert_eq!(count(&arena, 1, "dread", 0), None, "the grace ignores it");
}

#[test]
fn break_free_ends_an_immune_hold() {
    let mut arena = fixture_match(Class::TestMelee, 1);
    cast(&mut arena, 0, "test_hold", 1);
    assert!(arena.fighters[1].auras.immunity().damage);
    let events = cast(&mut arena, 1, "break_free", 1);
    assert!(held(&arena, 1, "test_hold", 0).is_none(), "{events:?}");
    assert!(!arena.fighters[1].auras.controls().lost_control());
    assert!(!arena.fighters[1].auras.immunity().damage);
}

#[test]
fn swings_keep_hitting_a_rooted_unit_and_pause_on_a_feared_one() {
    // A melee fighter (0) beside its enemy (1), its friend (2) the Test
    // class's controls.
    let mut arena = Arena::seated(
        fixture(),
        &[Class::TestMelee, Class::Test, Class::Test, Class::Test],
    )
    .unwrap();
    let stand = |arena: &mut Arena| {
        put(arena, 0, 45_000, -30_000);
        put(arena, 1, 45_000, -29_000);
        put(arena, 2, 45_000, -31_000);
        put(arena, 3, 50_000, -20_000);
    };
    stand(&mut arena);
    let swung = |events: &[ArenaEvent]| {
        events.iter().any(|event| {
            matches!(
                event,
                ArenaEvent::Hit {
                    actor: 0,
                    target: 1,
                    source: Source::AutoAttack,
                    ..
                }
            )
        })
    };
    // Rooted (a threshold control that does not take control away): the
    // swings go on while the root holds.
    cast(&mut arena, 2, "thornbind", 1);
    arena.fighters[0].engaged = crate::auto_attacks::on(1);
    let mut rooted_swings = 0;
    for _ in 0..90 {
        stand(&mut arena);
        turn_to(&mut arena, 0, 1);
        let rooted = held(&arena, 1, "thornbind", 2).is_some();
        let events = arena.step(&[]);
        if rooted && swung(&events) {
            rooted_swings += 1;
        }
    }
    assert!(rooted_swings > 0, "swung at the rooted unit");

    // Feared (it takes control away, and damage may break it): they pause.
    let mut arena = Arena::seated(
        fixture(),
        &[Class::TestMelee, Class::Test, Class::Test, Class::Test],
    )
    .unwrap();
    arena.set_auto_attacks(false);
    stand(&mut arena);
    land(&mut arena, 2, "dread", 1);
    arena.set_auto_attacks(true);
    arena.fighters[0].engaged = crate::auto_attacks::on(1);
    let mut feared_ticks = 0;
    for _ in 0..90 {
        stand(&mut arena);
        if held(&arena, 1, "dread", 2).is_none() {
            break;
        }
        feared_ticks += 1;
        let events = arena.step(&[]);
        assert!(!swung(&events), "no swing at the feared unit: {events:?}");
    }
    assert!(
        feared_ticks > 60,
        "the fear held through the swings: {feared_ticks}"
    );
}

/// An ability puts on another ability's aura itself (ADR 0118, amended
/// for the Nightblade's Hollow Rend giving Gloomscar): Test Wound lands
/// Test Sear's healing reduction as Test Sear's own aura, so a cast of
/// either starts that one aura over and the two never stack; harmful
/// immunity refuses it as it would Test Sear's.
#[test]
fn an_ability_puts_on_another_abilitys_aura_and_never_a_second() {
    let mut arena = fixture_match(Class::TestMelee, 1);
    let sear = |arena: &Arena| -> Vec<Aura> {
        arena.fighters[1]
            .auras
            .iter()
            .filter(|aura| aura.spell == spell("test_sear"))
            .copied()
            .collect()
    };
    let events = cast(&mut arena, 0, "test_wound", 1);
    assert!(
        events.iter().any(|event| matches!(
            event,
            ArenaEvent::AuraApplied { actor: 0, target: 1, spell: s, effect: 0, .. }
                if *s == spell("test_sear")
        )),
        "{events:?}"
    );
    let landed = sear(&arena);
    assert_eq!(landed.len(), 1);
    // Its full time, as Test Sear itself would put it on.
    let full = crate::auras::aura_spec(spell("test_sear"), 0)
        .unwrap()
        .duration_ticks;
    // (Less the tick it landed on, which counts down already.)
    let fresh = landed[0].remaining_ticks;
    assert!(fresh + 1 >= full && fresh <= full, "{fresh} of {full}");
    assert_eq!(landed[0].caster, 0);
    // The wound's own damage over time is there too, as its own aura.
    assert!(held(&arena, 1, "test_wound", 0).is_some());
    // A Test Sear cast, then another wound: still the one aura, started over.
    idle(&mut arena, 30);
    cast(&mut arena, 0, "test_sear", 1);
    assert_eq!(sear(&arena).len(), 1);
    idle(&mut arena, 30);
    let events = cast(&mut arena, 0, "test_wound", 1);
    assert!(
        events.iter().any(|event| matches!(
            event,
            ArenaEvent::AuraRefreshed { actor: 0, target: 1, spell: s, .. }
                if *s == spell("test_sear")
        )),
        "{events:?}"
    );
    let again = sear(&arena);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].remaining_ticks, fresh);
    // A target immune to harmful effects takes neither.
    let mut arena = fixture_match(Class::TestMelee, 1);
    cast(&mut arena, 1, "test_vanish", 1);
    cast(&mut arena, 0, "test_wound", 1);
    assert!(sear(&arena).is_empty());
    assert!(held(&arena, 1, "test_wound", 0).is_none());
}

/// Fear drives its bearer at its full pace, even on the first tick, when it
/// still looks at whom it flees from (ADR 0174).
#[test]
fn a_feared_fighter_does_not_back_away_slowly() {
    let mut arena = fixture_match(Class::Test, 1);
    land(&mut arena, 0, "dread", 1);
    let (from, at) = (arena.fighters[0].position, arena.fighters[1].position);
    arena.fighters[1].facing = crate::arena::binary_atan2(
        i64::from(at.x) - i64::from(from.x),
        i64::from(at.z) - i64::from(from.z),
    );
    assert!(faces(&arena.fighters[1], from), "it looks at its fearer");
    let pace = i64::from(MOVE_PER_TICK) * i64::from(arena.fighters[1].speed_percent()) / 100;
    arena.step(&[]);
    let went = at
        .distance_squared(arena.fighters[1].position)
        .unsigned_abs()
        .isqrt() as i64;
    assert!((went - pace).abs() <= 2, "{went} of {pace}");
}
