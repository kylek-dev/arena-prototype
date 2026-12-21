//! Behavioural tests for slice 1.1 (ADR 0098): diminishing returns per
//! target and DR kind, spell conditions and conditional amounts, passives,
//! and critical strikes and resilience staying off unless the data enables
//! them. Expected numbers come from the data, so retuning keeps them true.

use super::*;
use crate::data::CombatData;
use crate::diminishing::{DrEntry, DrKind};
use crate::map::fixture;
use crate::spells::{AmountScale, Control, DamageCategory, max_resource};

fn rules() -> &'static CombatRules {
    CombatData::embedded().rules()
}

/// Fighters `spacing` apart along +X, everyone's pool full.
fn line(team_size: usize, spacing: i32) -> Arena {
    let mut arena = Arena::practice(fixture(), team_size).unwrap();
    place(&mut arena, spacing);
    arena
}

fn place(arena: &mut Arena, spacing: i32) {
    for (index, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: index as i32 * spacing,
            z: 0,
        };
    }
}

/// Readies `actor` to cast `spell` now: no GCD, no cooldown, full mana.
fn ready(arena: &mut Arena, actor: usize, spell: SpellId) {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
    fighter.set_resource(
        crate::classes::Resource::Mana,
        max_resource(fighter.class, crate::classes::Resource::Mana),
    );
}

/// `actor` casts `spell` at `target`, waiting out a timed cast; every event.
fn cast(arena: &mut Arena, actor: usize, spell: SpellId, target: usize) -> Vec<ArenaEvent> {
    ready(arena, actor, spell);
    let mut events = arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target: Some(target),
    }]);
    while arena.fighters[actor].active_cast.is_some() {
        events.extend(arena.step(&[]));
    }
    events
}

/// What one crowd control application did: `Some(duration)` when it
/// landed, `None` when diminishing returns resisted it.
fn control_outcome(events: &[ArenaEvent], target: usize) -> Option<u32> {
    let landed = events.iter().find_map(|event| match *event {
        ArenaEvent::ControlApplied {
            target: on,
            duration_ticks,
            ..
        } if on == target => Some(duration_ticks),
        _ => None,
    });
    let resisted = events.iter().any(|event| {
        matches!(*event, ArenaEvent::ControlResisted { target: on, reason: Resisted::Diminished, .. } if on == target)
    });
    assert!(
        landed.is_some() != resisted,
        "exactly one of applied or resisted: {events:?}"
    );
    if resisted {
        assert!(
            !events.iter().any(|event| matches!(
                *event,
                ArenaEvent::AuraApplied { target: on, .. } | ArenaEvent::AuraRefreshed { target: on, .. } if on == target
            )),
            "a resisted control leaves no aura"
        );
    }
    landed
}

/// The test spell that applies `control`, and its full duration.
fn control_spell(control: Control) -> (SpellId, u32) {
    let key = match control {
        Control::Stun => "clout",
        Control::Incapacitate => "slumber",
        Control::Fear => "dread",
        Control::Silence => "hush",
        Control::Root => "thornbind",
        Control::Disarm => "wrench",
    };
    let spell = SpellId::named(key);
    let duration = spell
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::CrowdControl {
                control: c,
                duration_ticks,
                ..
            } if c == control => Some(duration_ticks),
            _ => None,
        })
        .expect("the test spell applies its control");
    (spell, duration)
}

/// Every duration the steps in `combat.toml` give, in order, ending with
/// the first immune one (`None`).
fn expected_steps(full: u32) -> Vec<Option<u32>> {
    let mut out = Vec::new();
    for prior in 0..=u8::MAX {
        let ticks = crate::formulas::cc_duration_ticks(rules(), full, prior);
        out.push((ticks > 0).then_some(ticks));
        if ticks == 0 {
            break;
        }
    }
    out
}

/// What the second application within a window lasts, per the data.
fn second(full: u32) -> Option<u32> {
    expected_steps(full).get(1).copied().flatten()
}

/// Applies `control` from actor 0 to actor 1 once, the target cleared of
/// auras and back in place first.
fn apply_once(arena: &mut Arena, control: Control) -> Option<u32> {
    let (spell, _) = control_spell(control);
    arena.fighters[1].auras.clear();
    place(arena, 2_000);
    let events = cast(arena, 0, spell, 1);
    control_outcome(&events, 1)
}

#[test]
fn every_control_diminishes_full_half_then_immune_per_its_kind() {
    // Whatever the steps in the data, each application follows them in
    // turn and the last is immune (validation makes the last step 0).
    for control in Control::ALL {
        let mut arena = line(1, 2_000);
        let (_, full) = control_spell(control);
        let steps = expected_steps(full);
        assert_eq!(steps.last(), Some(&None));
        for (index, expected) in steps.iter().enumerate() {
            assert_eq!(
                apply_once(&mut arena, control),
                *expected,
                "{control:?} application {}",
                index + 1
            );
        }
        // Still immune: an immune application does not count or extend.
        let kind = rules().diminishing_returns.kinds.of(control);
        let before = arena.fighters[1].diminishing.entry(kind);
        assert_eq!(apply_once(&mut arena, control), None);
        let after = arena.fighters[1].diminishing.entry(kind);
        assert_eq!(after.applications, before.applications);
        assert!(
            after.ticks_left < before.ticks_left,
            "the window kept running"
        );
    }
}

#[test]
fn the_window_resets_its_length_after_the_last_application() {
    let window = crate::data::ticks(rules().diminishing_returns.reset_window_ms);
    let (_, full) = control_spell(Control::Stun);
    let mut arena = line(1, 2_000);
    assert_eq!(apply_once(&mut arena, Control::Stun), Some(full));
    // The window counts from the last application: one tick short, the
    // next stun is still diminished; at the window, it is full again.
    let mut short = arena.clone();
    for _ in 0..window - 2 {
        short.step(&[]);
    }
    assert_eq!(apply_once(&mut short, Control::Stun), second(full));
    for _ in 0..window - 1 {
        arena.step(&[]);
    }
    assert!(arena.fighters[1].diminishing.is_empty());
    assert_eq!(apply_once(&mut arena, Control::Stun), Some(full));
    // A second application restarts the window from itself.
    assert_eq!(apply_once(&mut arena, Control::Stun), second(full));
    let kind = rules().diminishing_returns.kinds.of(Control::Stun);
    assert_eq!(
        arena.fighters[1].diminishing.entry(kind).ticks_left,
        window - 1
    );
}

#[test]
fn kinds_keep_separate_counters() {
    let kinds = &rules().diminishing_returns.kinds;
    let mut arena = line(1, 2_000);
    apply_once(&mut arena, Control::Stun);
    apply_once(&mut arena, Control::Stun);
    assert_eq!(apply_once(&mut arena, Control::Stun), None);
    for control in Control::ALL {
        if kinds.of(control) == kinds.of(Control::Stun) {
            continue;
        }
        let (_, full) = control_spell(control);
        assert_eq!(
            apply_once(&mut arena, control),
            Some(full),
            "{control:?} has its own counter"
        );
    }
    // Displacement is a kind too, tracked like the others, untouched by
    // any control (slice 1.7 applies it).
    assert_eq!(
        arena.fighters[1].diminishing.entry(DrKind::Displacement),
        DrEntry::default()
    );
}

#[test]
fn displacement_dr_is_fighter_state_that_decays_and_is_hashed() {
    let window = crate::data::ticks(rules().diminishing_returns.reset_window_ms);
    let mut arena = line(1, 2_000);
    let before = arena.state_hash();
    let full = 8_000;
    let dr = &mut arena.fighters[1].diminishing;
    // Displacements follow the same steps, ending with no movement.
    for (index, expected) in expected_steps(full).into_iter().enumerate() {
        assert_eq!(
            dr.apply(DrKind::Displacement, full, rules()),
            expected,
            "displacement {}",
            index + 1
        );
    }
    assert_ne!(arena.state_hash(), before);
    let restored = Arena::restore(
        arena.layout().clone(),
        arena.tick(),
        arena.fighters().to_vec(),
        None,
    )
    .expect("a displacement window restores");
    assert_eq!(restored.state_hash(), arena.state_hash());
    for _ in 0..window {
        arena.step(&[]);
    }
    assert!(arena.fighters[1].diminishing.is_empty());
}

#[test]
fn each_target_has_its_own_dr_and_one_tick_counts_in_actor_order() {
    let (spell, full) = control_spell(Control::Stun);
    // Actor 0 stuns actor 1 twice; actor 3 is a fresh target: full.
    let mut arena = line(2, 2_000);
    apply_once(&mut arena, Control::Stun);
    assert_eq!(apply_once(&mut arena, Control::Stun), second(full));
    let events = cast(&mut arena, 0, spell, 3);
    assert_eq!(control_outcome(&events, 3), Some(full));

    // Two casters stun one target on the same tick: the first in actor
    // order lands in full, the second diminished, whatever the command
    // order.
    let mut both = line(2, 2_000);
    ready(&mut both, 0, spell);
    ready(&mut both, 2, spell);
    let mut reversed = both.clone();
    let commands = [
        ArenaCommand::Cast {
            actor: 0,
            spell,
            target: Some(1),
        },
        ArenaCommand::Cast {
            actor: 2,
            spell,
            target: Some(1),
        },
    ];
    let events = both.step(&commands);
    let durations: Vec<_> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::ControlApplied {
                actor,
                duration_ticks,
                ..
            } => Some((actor, duration_ticks)),
            _ => None,
        })
        .collect();
    let expected: Vec<_> = [(0, Some(full)), (2, second(full))]
        .into_iter()
        .filter_map(|(actor, ticks)| Some((actor, ticks?)))
        .collect();
    assert_eq!(durations, expected);
    let mut flipped = commands;
    flipped.reverse();
    assert_eq!(reversed.step(&flipped), events);
    assert_eq!(reversed, both);
}

/// A caster refreshing its own control at a diminished duration never
/// shortens what is left of it; the refresh still counts (ADR 0098).
#[test]
fn a_diminished_refresh_keeps_the_longer_control() {
    let (spell, full) = control_spell(Control::Stun);
    let Some(diminished) = second(full) else {
        return; // The data makes the second immune: nothing to refresh.
    };
    let mut arena = line(1, 2_000);
    assert_eq!(
        control_outcome(&cast(&mut arena, 0, spell, 1), 1),
        Some(full)
    );
    let held = |arena: &Arena| {
        arena.fighters[1]
            .auras
            .iter()
            .find(|aura| aura.spell == spell)
            .map(|aura| aura.remaining_ticks)
    };
    let left = held(&arena).expect("stunned");
    assert!(left > diminished, "the data leaves room to shorten it");
    let events = cast(&mut arena, 0, spell, 1);
    // Refreshed for what was left (the tick's decay aside), not shortened.
    assert_eq!(control_outcome(&events, 1), Some(left));
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::AuraRefreshed { target: 1, duration_ticks, .. } if duration_ticks == left
    )));
    assert_eq!(held(&arena), Some(left - 1));
    let kind = rules().diminishing_returns.kinds.of(Control::Stun);
    assert_eq!(arena.fighters[1].diminishing.entry(kind).applications, 2);

    // Once less is left than the diminished duration, the refresh gives it.
    let mut later = line(1, 2_000);
    cast(&mut later, 0, spell, 1);
    while held(&later).is_some_and(|left| left >= diminished) {
        later.step(&[]);
    }
    let events = cast(&mut later, 0, spell, 1);
    assert_eq!(control_outcome(&events, 1), Some(diminished));
}

/// Passive bonuses join the caster's damage-done auras and the total stays
/// within `modifier_limits`, however many there are (ADR 0098).
#[test]
fn passives_and_damage_done_auras_stay_within_the_limits() {
    let max = rules().modifier_limits.max_damage_percent;
    let verdict = SpellId::named("test_verdict");
    let shadow = [DamageCategory::Shadow];
    let each = u16::try_from(max).unwrap();
    let passives = crate::spells::Passives {
        effects: vec![
            SpellEffect::IncreaseSpellDamage {
                spell: verdict,
                percentage: each,
            },
            SpellEffect::IncreaseCategoryDamage {
                category: DamageCategory::Shadow,
                percentage: each,
            },
        ],
    };
    assert_eq!(passives.damage_bonus_percent(verdict, &shadow), 2 * max);
    let capped = crate::auras::modified_damage(1_000, max, 0);
    assert_eq!(passives.damage(verdict, &shadow, 1_000), capped);

    // With a damage-done aura on the caster the sum is clamped once.
    let mut arena = line(1, 2_000);
    cast(&mut arena, 0, SpellId::named("fervor"), 0);
    let auras = arena.fighters[0].auras;
    let aura = auras.damage_done_percent();
    assert!(aura > 0, "fervor raises damage done");
    assert_eq!(auras.damage_done_percent_plus(max), max);
    assert_eq!(auras.damage_done_percent_plus(0), aura);
    // In a match: the shipped passive plus the aura, as one modifier.
    let bonus = class_kit(Class::Test)
        .passives
        .damage_bonus_percent(verdict, &shadow);
    let high = leaf_amount(verdict, 0);
    let events = cast(&mut arena, 0, verdict, 1);
    assert_eq!(
        spell_hits(&events, verdict),
        [crate::auras::modified_damage(
            high,
            crate::auras::clamp_damage_percent(aura + bonus),
            0
        )]
    );
}

#[test]
fn death_clears_diminishing_returns() {
    let mut arena = line(1, 2_000);
    apply_once(&mut arena, Control::Root);
    assert!(!arena.fighters[1].diminishing.is_empty());
    arena.fighters[1].health = 1;
    let events = cast(&mut arena, 0, SpellId::attack(), 1);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Died { actor: 1, .. }))
    );
    assert!(arena.fighters[1].diminishing.is_empty());
}

#[test]
fn restore_rejects_impossible_diminishing_returns() {
    let arena = line(1, 2_000);
    let window = crate::data::ticks(rules().diminishing_returns.reset_window_ms);
    let landing = rules()
        .diminishing_returns
        .steps_percent
        .iter()
        .filter(|&&step| step > 0)
        .count() as u8;
    let with = |entry: DrEntry, health: Option<u32>| {
        let mut fighters = arena.fighters().to_vec();
        fighters[1].diminishing.set(DrKind::Fear, entry);
        if let Some(health) = health {
            fighters[1].health = health;
        }
        Arena::restore(arena.layout().clone(), 0, fighters, None)
    };
    let good = DrEntry {
        applications: landing,
        ticks_left: window,
    };
    assert!(with(good, None).is_some());
    for bad in [
        DrEntry {
            applications: landing + 1,
            ticks_left: 1,
        },
        DrEntry {
            applications: 1,
            ticks_left: window + 1,
        },
        DrEntry {
            applications: 1,
            ticks_left: 0,
        },
        DrEntry {
            applications: 0,
            ticks_left: 3,
        },
    ] {
        assert!(with(bad, None).is_none(), "{bad:?}");
    }
    assert!(with(good, Some(0)).is_none(), "the fallen carry no DR");
}

/// The amount of `spell`'s `branch`th leaf (a damage or heal).
fn leaf_amount(spell: SpellId, leaf: usize) -> u32 {
    match *spell.spell().leaves()[leaf] {
        SpellEffect::Damage { amount, .. } | SpellEffect::Heal { amount, .. } => amount,
        ref other => panic!("leaf {leaf} of {spell:?} is {other:?}"),
    }
}

fn spell_hits(events: &[ArenaEvent], spell: SpellId) -> Vec<u32> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                damage,
                source: Source::Spell(of),
                ..
            } if of == spell => Some(damage),
            _ => None,
        })
        .collect()
}

fn spell_heals(events: &[ArenaEvent], spell: SpellId) -> Vec<u32> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                amount,
                source: Source::Spell(of),
                ..
            } if of == spell => Some(amount),
            _ => None,
        })
        .collect()
}

#[test]
fn a_gated_conditional_picks_its_branch_and_amount_from_target_health() {
    let verdict = SpellId::named("test_verdict");
    let passives = &class_kit(Class::Test).passives;
    let shadow = [DamageCategory::Shadow];
    let (high, low) = (leaf_amount(verdict, 0), leaf_amount(verdict, 1));
    assert_ne!(high, low, "the branches carry their own amounts");
    // The test class's passive raises it (ADR 0098).
    assert!(passives.damage_bonus_percent(verdict, &shadow) > 0);
    let pool = max_health(Class::Test);

    // Full health: above the gate's top, the first branch.
    let mut arena = line(1, 2_000);
    let events = cast(&mut arena, 0, verdict, 1);
    assert_eq!(
        spell_hits(&events, verdict),
        [passives.damage(verdict, &shadow, high)]
    );
    assert_ne!(passives.damage(verdict, &shadow, high), high);

    // Between the thresholds the cast gate refuses it.
    let mut arena = line(1, 2_000);
    arena.fighters[1].health = pool / 2;
    let events = cast(&mut arena, 0, verdict, 1);
    assert!(spell_hits(&events, verdict).is_empty());
    assert!(events.contains(&ArenaEvent::Rejected {
        actor: 0,
        reason: Rejection::InvalidTarget
    }));

    // Below the bottom threshold: the other branch, at most what is left.
    let mut arena = line(1, 2_000);
    arena.fighters[1].health = pool / 10;
    let events = cast(&mut arena, 0, verdict, 1);
    assert_eq!(
        spell_hits(&events, verdict),
        [passives.damage(verdict, &shadow, low).min(pool / 10)]
    );
}

#[test]
fn a_count_scaled_amount_counts_the_casters_own_auras() {
    let mercy = SpellId::named("test_mercy");
    let SpellEffect::Damage {
        amount,
        ref categories,
        scale: Some(ref scale),
    } = mercy.spell().effects[0]
    else {
        panic!("test_mercy is a count-scaled damage");
    };
    let passives = &class_kit(Class::Test).passives;
    let expect = |count| passives.damage(mercy, categories, scale.amount(amount, count));
    let auras: Vec<SpellId> = scale.auras.clone();
    assert!(auras.len() >= 2);
    let mut arena = line(2, 2_000);
    let mut counts = Vec::new();
    for count in 0..=auras.len() {
        if count > 0 {
            cast(&mut arena, 0, auras[count - 1], 1);
        }
        let events = cast(&mut arena, 0, mercy, 1);
        counts.push(spell_hits(&events, mercy)[0]);
        assert_eq!(counts[count], expect(count as u32), "{count} auras");
    }
    // The cap holds: the shipped fixture caps below base + per × all.
    let uncapped = AmountScale {
        max: u32::MAX,
        ..scale.clone()
    };
    assert!(scale.amount(amount, auras.len() as u32) < uncapped.amount(amount, auras.len() as u32));

    // Another caster's auras do not count.
    let mut arena = line(2, 2_000);
    for &aura in &auras {
        cast(&mut arena, 2, aura, 1);
    }
    let events = cast(&mut arena, 0, mercy, 1);
    assert_eq!(spell_hits(&events, mercy), [expect(0)]);
}

#[test]
fn a_conditional_heal_reads_the_casters_own_aura_on_the_target() {
    let tend = SpellId::named("test_tend");
    let wellspring = SpellId::named("wellspring");
    let (more, less) = (leaf_amount(tend, 0), leaf_amount(tend, 1));
    let pool = max_health(Class::Test);
    let mut arena = line(2, 2_000);
    // Actor 2 heals its teammate 0, who has lost half its health.
    arena.fighters[0].health = pool / 2;
    let events = cast(&mut arena, 2, tend, 0);
    assert_eq!(spell_heals(&events, tend), [less]);
    // Another caster's Wellspring is not the healer's own.
    cast(&mut arena, 0, wellspring, 0);
    let events = cast(&mut arena, 2, tend, 0);
    assert_eq!(spell_heals(&events, tend), [less]);
    cast(&mut arena, 2, wellspring, 0);
    let events = cast(&mut arena, 2, tend, 0);
    assert_eq!(spell_heals(&events, tend), [more]);
}

#[test]
fn crits_and_resilience_stay_off_unless_the_data_enables_them() {
    // Off in the shipped data: a seeded match deals exactly what it did.
    assert!(!rules().crit.enabled && !rules().resilience.enabled);
    let mut seeded = line(1, 2_000).with_seed(0xDEAD_BEEF);
    let mut plain = line(1, 2_000);
    for _ in 0..20 {
        let a = cast(&mut seeded, 0, SpellId::attack(), 1);
        let b = cast(&mut plain, 0, SpellId::attack(), 1);
        assert_eq!(spell_hits(&a, SpellId::attack()), [attack_damage()]);
        assert_eq!(a, b);
        seeded.fighters[1].health = max_health(Class::Test);
        plain.fighters[1].health = max_health(Class::Test);
    }

    // Enabled (in a copy of the rules): every roll comes from the seed, the
    // tick and the hit, so the same inputs always roll the same.
    let mut on = rules().clone();
    on.crit.enabled = true;
    on.crit.chance_percent = 50;
    on.resilience.enabled = true;
    let spell = SpellId::attack();
    let roll = |seed, tick| {
        Rolls { seed, tick }
            .damage(&on, 1_000, (0, 1), spell, 0, 0)
            .0
    };
    let first: Vec<u32> = (0..200).map(|tick| roll(7, tick)).collect();
    let again: Vec<u32> = (0..200).map(|tick| roll(7, tick)).collect();
    assert_eq!(first, again, "deterministic");
    let crit = 1_000 * on.crit.damage_percent / 100;
    assert!(first.iter().any(|&damage| damage > 1_000), "some crit");
    assert!(first.iter().any(|&damage| damage <= 1_000), "some do not");
    assert!(first.iter().all(|&damage| damage <= crit));
    let other: Vec<u32> = (0..200).map(|tick| roll(8, tick)).collect();
    assert_ne!(first, other, "another seed rolls otherwise");
}
