//! Spell-aware combat events (ADR 0096): one test per kind the rules emit
//! today. Amounts and durations are read from the data, so retuning never
//! breaks them.

use super::*;
use crate::auras::{MAX_AURAS, aura_spec};
use crate::map::fixture;
use crate::spells::max_resource;

/// A team-size `team_size` match with fighters `spacing` apart along +X.
fn duel(team_size: usize, spacing: i32) -> Arena {
    let mut arena = Arena::practice(fixture(), team_size).unwrap();
    for (index, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: index as i32 * spacing,
            z: 0,
        };
    }
    arena
}

/// `actor` casts `spell`, ready for it: no GCD or cooldown, a full pool.
fn cast(arena: &mut Arena, actor: usize, spell: SpellId, target: Option<usize>) -> Vec<ArenaEvent> {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
    fighter.set_resource(Resource::Mana, max_resource(Class::DEFAULT, Resource::Mana));
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target,
    }])
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn named(key: &str) -> SpellId {
    SpellId::named(key)
}

/// What an instant cast says as it goes off, before what it does.
fn completed(actor: usize, spell: SpellId, target: usize) -> ArenaEvent {
    ArenaEvent::CastCompleted {
        actor,
        spell,
        target: Some(target),
    }
}

/// The aura `spell`'s first effect leaves, from the data.
fn duration(spell: &str) -> u32 {
    aura_spec(named(spell), 0).unwrap().duration_ticks
}

#[test]
fn a_direct_hit_names_its_spell() {
    let mut arena = duel(1, 5_000);
    let events = cast(&mut arena, 0, named("pulse"), Some(1));
    assert_eq!(
        events,
        vec![
            completed(0, named("pulse"), 1),
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage: named("pulse").spell().damage(),
                source: Source::Spell(named("pulse")),
                critical: false,
            }
        ]
    );
}

#[test]
fn damage_over_time_pulses_are_periodic_hits_of_their_spell() {
    let mut arena = duel(1, 5_000);
    cast(&mut arena, 0, named("blight"), Some(1));
    let events = idle(&mut arena, duration("blight"));
    let pulses: Vec<_> = events
        .iter()
        .filter(|event| matches!(event, ArenaEvent::Hit { .. }))
        .collect();
    assert!(!pulses.is_empty());
    for pulse in pulses {
        let ArenaEvent::Hit { actor, source, .. } = *pulse else {
            unreachable!()
        };
        assert_eq!(actor, 0);
        assert_eq!(source, Source::Periodic(named("blight")));
        assert!(source.is_periodic());
        assert_eq!(source.spell(), Some(named("blight")));
    }
}

#[test]
fn a_heal_names_its_spell_and_a_heal_over_time_pulse_is_periodic() {
    let mut arena = duel(2, 3_000);
    arena.fighters[2].health = max_health(Class::DEFAULT) / 4;
    // A timed heal lands when its cast completes.
    let mut events = cast(&mut arena, 0, named("mend"), Some(2));
    events.extend(idle(&mut arena, named("mend").spell().cast_ticks));
    assert!(events.contains(&ArenaEvent::Healed {
        actor: 0,
        target: 2,
        amount: named("mend").spell().heal(),
        source: Source::Spell(named("mend")),
        critical: false,
    }));

    cast(&mut arena, 0, named("wellspring"), Some(2));
    let heals: Vec<Source> = idle(&mut arena, duration("wellspring"))
        .into_iter()
        .filter_map(|event| match event {
            ArenaEvent::Healed {
                actor: 0,
                target: 2,
                source,
                ..
            } => Some(source),
            _ => None,
        })
        .collect();
    assert!(!heals.is_empty());
    assert!(
        heals
            .iter()
            .all(|&source| source == Source::Periodic(named("wellspring")))
    );
}

#[test]
fn auras_report_applied_refreshed_and_expired() {
    let mut arena = duel(1, 5_000);
    let blight = named("blight");
    let full = duration("blight");
    let events = cast(&mut arena, 0, blight, Some(1));
    assert_eq!(
        events,
        vec![
            completed(0, blight, 1),
            ArenaEvent::AuraApplied {
                actor: 0,
                target: 1,
                spell: blight,
                effect: 0,
                duration_ticks: full,
            }
        ]
    );
    idle(&mut arena, 3);
    let events = cast(&mut arena, 0, blight, Some(1));
    assert!(events.contains(&ArenaEvent::AuraRefreshed {
        actor: 0,
        target: 1,
        spell: blight,
        effect: 0,
        duration_ticks: full,
    }));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::AuraApplied { .. }))
    );
    let events = idle(&mut arena, full);
    let removed = ArenaEvent::AuraRemoved {
        actor: 0,
        target: 1,
        spell: blight,
        effect: 0,
        reason: AuraRemoval::Expired,
    };
    assert_eq!(events.iter().filter(|&&e| e == removed).count(), 1);
    assert_eq!(events.last(), Some(&removed), "on its last tick");
    assert!(arena.fighters()[1].auras.is_empty());
}

#[test]
fn a_full_bearer_reports_the_aura_a_new_one_replaced() {
    let mut arena = duel(1, 5_000);
    let hobble = named("hobble");
    let list: Vec<Aura> = (0..MAX_AURAS as u32)
        .map(|index| Aura {
            spell: hobble,
            effect: 0,
            caster: 0,
            remaining_ticks: 10 + index,
            amount: 0,
        })
        .collect();
    arena.fighters[1].auras = Auras::from_list(&list).unwrap();
    // Not the same spell effect, so nothing refreshes: the shortest goes.
    let events = cast(&mut arena, 0, named("blight"), Some(1));
    assert_eq!(
        events,
        vec![
            completed(0, named("blight"), 1),
            ArenaEvent::AuraRemoved {
                actor: 0,
                target: 1,
                spell: hobble,
                effect: 0,
                reason: AuraRemoval::Replaced,
            },
            ArenaEvent::AuraApplied {
                actor: 0,
                target: 1,
                spell: named("blight"),
                effect: 0,
                duration_ticks: duration("blight"),
            },
        ]
    );
}

#[test]
fn crowd_control_reports_applied_and_broken_by_whose_damage() {
    let mut arena = duel(2, 3_000);
    let slumber = named("slumber");
    let mut events = cast(&mut arena, 0, slumber, Some(1));
    events.extend(idle(&mut arena, slumber.spell().cast_ticks));
    let applied = ArenaEvent::ControlApplied {
        actor: 0,
        target: 1,
        spell: slumber,
        control: Control::Incapacitate,
        duration_ticks: duration("slumber"),
    };
    let aura = ArenaEvent::AuraApplied {
        actor: 0,
        target: 1,
        spell: slumber,
        effect: 0,
        duration_ticks: duration("slumber"),
    };
    let at = |event: &ArenaEvent| events.iter().position(|e| e == event);
    assert!(at(&aura).unwrap() < at(&applied).unwrap(), "{events:?}");

    // A teammate's blow breaks it.
    let events = cast(&mut arena, 2, named("pulse"), Some(1));
    assert_eq!(
        &events[2..],
        &[
            ArenaEvent::AuraRemoved {
                actor: 0,
                target: 1,
                spell: slumber,
                effect: 0,
                reason: AuraRemoval::Broken,
            },
            ArenaEvent::ControlBroken {
                actor: 0,
                target: 1,
                spell: slumber,
                control: Control::Incapacitate,
                by: Some(2),
            },
        ]
    );

    // A stun is not broken by damage, and no event says otherwise.
    let events = cast(&mut arena, 0, named("clout"), Some(1));
    assert!(events.contains(&ArenaEvent::ControlApplied {
        actor: 0,
        target: 1,
        spell: named("clout"),
        control: Control::Stun,
        duration_ticks: duration("clout"),
    }));
    let events = cast(&mut arena, 2, named("pulse"), Some(1));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::ControlBroken { .. }))
    );
}

#[test]
fn an_interrupt_names_the_interrupter_its_spell_and_the_lockout() {
    let mut arena = duel(1, 5_000);
    cast(&mut arena, 1, named("slumber"), Some(0));
    assert!(arena.fighters()[1].is_casting());
    let events = cast(&mut arena, 0, named("quell"), Some(1));
    let lockout = named("quell").spell().interrupt_lockout_ticks();
    assert!(lockout > 0);
    assert!(
        events.contains(&ArenaEvent::CastInterrupted {
            actor: 1,
            spell: named("slumber"),
            reason: InterruptReason::Interrupted,
            by: Some(Interrupter {
                actor: 0,
                spell: named("quell"),
                lockout_ticks: lockout,
            }),
        }),
        "{events:?}"
    );
}

#[test]
fn a_death_names_the_killer_and_the_killing_spell_once() {
    let mut arena = duel(2, 3_000);
    // Blight on the target, then a blow that kills it on a pulse tick.
    cast(&mut arena, 2, named("blight"), Some(1));
    arena.fighters[1].health = 1;
    let events = idle(&mut arena, duration("blight"));
    let deaths: Vec<_> = events
        .iter()
        .filter(|event| matches!(event, ArenaEvent::Died { .. }))
        .collect();
    assert_eq!(
        deaths,
        vec![&ArenaEvent::Died {
            actor: 1,
            killer: Some(2),
            source: Some(Source::Periodic(named("blight"))),
        }]
    );
    // The fallen's auras go with it: no AuraRemoved for them.
    assert!(arena.fighters()[1].auras.is_empty());
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::AuraRemoved { .. }))
    );

    // A direct blow kills on the spot, before the round ends.
    let mut arena = duel(1, 5_000);
    arena.fighters[1].health = 1;
    let events = cast(&mut arena, 0, named("pulse"), Some(1));
    assert_eq!(
        events,
        vec![
            completed(0, named("pulse"), 1),
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage: 1,
                source: Source::Spell(named("pulse")),
                critical: false,
            },
            ArenaEvent::Died {
                actor: 1,
                killer: Some(0),
                source: Some(Source::Spell(named("pulse"))),
            },
            ArenaEvent::Finished(RoundResult::Won { team: 0 }),
        ]
    );
}

#[test]
fn a_death_lists_the_auras_it_cleared_after_it() {
    // The user's decision (2026-12-12, ADR 0123): Blight and Hobble on
    // the target when a blow kills it are listed, caster, effect and time
    // left, right after its `Died`.
    let mut arena = duel(2, 3_000);
    cast(&mut arena, 2, named("blight"), Some(1));
    cast(&mut arena, 0, named("hobble"), Some(1));
    let held: Vec<crate::auras::Aura> = arena.fighters()[1].auras.iter().copied().collect();
    assert_eq!(held.len(), 2, "{held:?}");
    arena.fighters[1].health = 1;
    let events = cast(&mut arena, 0, named("pulse"), Some(1));
    let died = events
        .iter()
        .position(|event| matches!(event, ArenaEvent::Died { actor: 1, .. }))
        .expect("the blow kills");
    let cleared: Vec<ArenaEvent> = events[died + 1..]
        .iter()
        .take_while(|event| matches!(event, ArenaEvent::AuraCleared { .. }))
        .copied()
        .collect();
    // Each as it stood when the blow landed: auras count down at the
    // tick's end, which the fallen does not reach with them.
    let expected: Vec<ArenaEvent> = held
        .iter()
        .map(|aura| ArenaEvent::AuraCleared {
            actor: aura.caster,
            target: 1,
            spell: aura.spell,
            effect: aura.effect,
            remaining_ticks: aura.remaining_ticks,
            concealed_from: 0,
        })
        .collect();
    assert_eq!(cleared, expected);
    assert!(arena.fighters()[1].auras.is_empty());
    assert_eq!(
        ArenaEvent::AuraCleared {
            actor: 2,
            target: 1,
            spell: named("blight"),
            effect: 0,
            remaining_ticks: 1,
            concealed_from: 0,
        }
        .actors(),
        [Some(2), Some(1), None]
    );

    // A fallen with no auras lists none.
    let mut arena = duel(1, 5_000);
    arena.fighters[1].health = 1;
    let events = cast(&mut arena, 0, named("pulse"), Some(1));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::AuraCleared { .. }))
    );
}

#[test]
fn events_name_every_actor_they_involve() {
    let spell = named("pulse");
    let at = Position { x: 0, z: 0 };
    let cases = [
        (
            ArenaEvent::CastInterrupted {
                actor: 1,
                spell,
                reason: InterruptReason::Interrupted,
                by: Some(Interrupter {
                    actor: 2,
                    spell,
                    lockout_ticks: 1,
                }),
            },
            [Some(1), Some(2), None],
        ),
        (
            ArenaEvent::ControlBroken {
                actor: 0,
                target: 1,
                spell,
                control: Control::Incapacitate,
                by: Some(3),
            },
            [Some(0), Some(1), Some(3)],
        ),
        (
            ArenaEvent::Absorbed {
                actor: 0,
                target: 1,
                amount: 5,
                source: Source::AutoAttack,
                shield_caster: 3,
                shield: spell,
            },
            [Some(0), Some(1), Some(3)],
        ),
        (
            ArenaEvent::Dispelled {
                actor: 0,
                target: 1,
                spell,
                aura_caster: 2,
                aura: spell,
            },
            [Some(0), Some(1), Some(2)],
        ),
        (
            ArenaEvent::Displaced {
                actor: 0,
                target: 1,
                spell,
                kind: Displacement::Knockback,
                from: at,
                to: at,
            },
            [Some(0), Some(1), None],
        ),
        (
            ArenaEvent::Summoned {
                actor: 4,
                unit: 6,
                spell,
                kind: crate::spells::SummonId(0),
            },
            [Some(4), Some(6), None],
        ),
        (
            ArenaEvent::Despawned {
                actor: 6,
                why: crate::arena::Despawn::Expired,
            },
            [Some(6), None, None],
        ),
        (
            ArenaEvent::Died {
                actor: 1,
                killer: Some(0),
                source: Some(Source::Environment),
            },
            [Some(1), Some(0), None],
        ),
    ];
    for (event, named) in cases {
        assert_eq!(event.actors(), named, "{event:?}");
    }
}

#[test]
fn spell_events_replay_identically() {
    let run = || {
        let mut arena = duel(2, 3_000);
        let mut all = cast(&mut arena, 0, named("blight"), Some(1));
        all.extend(cast(&mut arena, 2, named("clout"), Some(1)));
        all.extend(cast(&mut arena, 1, named("wellspring"), Some(1)));
        all.extend(idle(&mut arena, duration("blight") + 2));
        (all, arena.state_hash())
    };
    assert_eq!(run(), run());
}
