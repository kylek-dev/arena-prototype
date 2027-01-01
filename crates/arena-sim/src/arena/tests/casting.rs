//! Timed casts, the global cooldown, the cast buffer, interrupts and lockouts.

use super::*;

#[test]
fn timed_casts_enforce_gcd_per_spell_cooldowns_resources_and_completion_rechecks() {
    use crate::spells::SpellId;

    // Start Rift Bolt at 10 m (within 12 m Rift Bolt range, outside 6 m Pulse range).
    let mut arena = close_quarters(1, 10_000);
    let cast_bolt = ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
    };
    assert_eq!(
        arena.step(&[cast_bolt]),
        vec![ArenaEvent::CastStarted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            duration_ticks: SpellId::named("rift_bolt").spell().cast_ticks,
        }]
    );
    // Resource is NOT spent at cast start; GCD started (29 - 1 = 28 after tick 0);
    // personal CD not started yet.
    assert_eq!(
        arena.fighters()[0].resource(crate::classes::Resource::Mana),
        max_resource(
            crate::classes::Class::DEFAULT,
            crate::classes::Resource::Mana
        )
    );
    assert_eq!(arena.fighters()[0].gcd_remaining, 28);
    assert_eq!(
        arena.fighters()[0].cooldown_remaining(SpellId::named("rift_bolt")),
        0
    );
    assert_eq!(
        arena.fighters()[0].active_cast,
        Some(ActiveCastState {
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            point: None,
            remaining_ticks: SpellId::named("rift_bolt").spell().cast_ticks,
            total_ticks: SpellId::named("rift_bolt").spell().cast_ticks,
        })
    );

    // Cannot start another spell (even off-GCD Quell) while already casting.
    assert_eq!(
        arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("quell"),
            target: Some(1),
        }]),
        vec![rejected(0, Rejection::AlreadyCasting)]
    );
    assert_eq!(
        arena.fighters()[0].active_cast.unwrap().remaining_ticks,
        SpellId::named("rift_bolt").spell().cast_ticks - 1
    );

    // Stand still until the completion tick (tick 45): Rift Bolt completes and hits for 40.
    for _ in 2..SpellId::named("rift_bolt").spell().cast_ticks {
        assert_eq!(arena.step(&[]), vec![]);
    }
    assert_eq!(
        arena.fighters()[1].health,
        max_health(crate::classes::Class::DEFAULT)
    );
    assert_eq!(
        arena.step(&[]),
        vec![
            ArenaEvent::CastCompleted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
            },
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage: SpellId::named("rift_bolt").spell().damage(),
                source: Source::Spell(SpellId::named("rift_bolt")),
                critical: false,
            },
        ]
    );
    assert_eq!(
        arena.fighters()[1].health,
        max_health(crate::classes::Class::DEFAULT) - SpellId::named("rift_bolt").spell().damage()
    );
    assert_eq!(arena.fighters()[0].active_cast, None);
    assert_eq!(
        arena.fighters()[0].cooldown_remaining(SpellId::named("rift_bolt")),
        SpellId::named("rift_bolt").spell().cooldown_ticks - 1
    );
    // The pool stayed full (regen capped) for the whole cast; the cost is
    // charged only now, on the completion tick.
    assert_eq!(
        arena.fighters()[0].resource(crate::classes::Resource::Mana),
        max_resource(
            crate::classes::Class::DEFAULT,
            crate::classes::Resource::Mana
        ) - SpellId::named("rift_bolt")
            .spell()
            .cost(crate::classes::Resource::Mana)
    );

    // Re-check range on completion tick: enemy walks past 12 m just before completion.
    let mut range_loss = close_quarters(1, 11_900);
    range_loss.step(&[cast_bolt]);
    for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
        assert_eq!(range_loss.step(&[]), vec![]);
    }
    let events = range_loss.step(&[ArenaCommand::Move {
        actor: 1,
        x: 1000,
        z: 0,
    }]);
    assert!(events.contains(&ArenaEvent::CastInterrupted {
        actor: 0,
        spell: SpellId::named("rift_bolt"),
        reason: InterruptReason::OutOfRange,
        by: None,
    }));
    assert_eq!(
        range_loss.fighters()[1].health,
        max_health(crate::classes::Class::DEFAULT)
    );
    assert_eq!(
        range_loss.fighters()[0].resource(crate::classes::Resource::Mana),
        max_resource(
            crate::classes::Class::DEFAULT,
            crate::classes::Resource::Mana
        ),
        "a cast that fails its completion re-check spends nothing"
    );
    assert_eq!(
        range_loss.fighters()[0].cooldown_remaining(SpellId::named("rift_bolt")),
        0,
        "interrupted cast does not start personal cooldown"
    );

    // Re-check line of sight on completion tick: enemy ducks behind a pillar while staying in 12 m range.
    let pillar = pillars()[0];
    let mut los_loss = default_arena();
    los_loss.fighters[0].position = Position {
        x: pillar.center.x - pillar.half_x - 500,
        z: pillar.center.z + pillar.half_z + 200,
    };
    los_loss.fighters[1].position = Position {
        x: pillar.center.x + pillar.half_x + 500,
        z: pillar.center.z + pillar.half_z + 200,
    };
    assert_eq!(
        los_loss.step(&[cast_bolt]),
        vec![ArenaEvent::CastStarted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            duration_ticks: SpellId::named("rift_bolt").spell().cast_ticks,
        }]
    );
    for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
        // Enemy steps behind the pillar mid-cast; cast continues until completion re-check.
        if los_loss.tick() == 10 {
            los_loss.fighters[1].position.z = pillar.center.z;
        }
        assert_eq!(los_loss.step(&[]), vec![]);
    }
    assert_eq!(
        los_loss.step(&[]),
        vec![ArenaEvent::CastInterrupted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            reason: InterruptReason::LineOfSight,
            by: None,
        }]
    );
    assert_eq!(
        los_loss.fighters()[1].health,
        max_health(crate::classes::Class::DEFAULT)
    );
    assert_eq!(
        los_loss.fighters()[0].resource(crate::classes::Resource::Mana),
        max_resource(
            crate::classes::Class::DEFAULT,
            crate::classes::Resource::Mana
        )
    );

    // Friendly heal (Mend) heals self or teammate up to max_health(crate::classes::Class::DEFAULT), never enemy.
    let mut heal_arena = close_quarters(2, 2_000);
    heal_arena.fighters[2].health = 50;
    assert_eq!(
        heal_arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("mend"),
            target: Some(1),
        }]),
        vec![rejected(0, Rejection::InvalidTarget)]
    );
    assert_eq!(
        heal_arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("mend"),
            target: Some(2),
        }]),
        vec![ArenaEvent::CastStarted {
            actor: 0,
            spell: SpellId::named("mend"),
            target: Some(2),
            duration_ticks: SpellId::named("mend").spell().cast_ticks,
        }]
    );
    assert_eq!(
        heal_arena.fighters()[0].resource(crate::classes::Resource::Mana),
        max_resource(
            crate::classes::Class::DEFAULT,
            crate::classes::Resource::Mana
        )
    );
    for _ in 1..SpellId::named("mend").spell().cast_ticks {
        heal_arena.step(&[]);
    }
    assert_eq!(
        heal_arena.step(&[]),
        vec![
            ArenaEvent::CastCompleted {
                actor: 0,
                spell: SpellId::named("mend"),
                target: Some(2),
            },
            ArenaEvent::Healed {
                actor: 0,
                target: 2,
                amount: SpellId::named("mend").spell().heal(),
                source: Source::Spell(SpellId::named("mend")),
                critical: false,
            },
        ]
    );
    assert_eq!(
        heal_arena.fighters()[2].health,
        50 + SpellId::named("mend").spell().heal()
    );
    assert_eq!(
        heal_arena.fighters()[0].resource(crate::classes::Resource::Mana),
        max_resource(
            crate::classes::Class::DEFAULT,
            crate::classes::Resource::Mana
        ) - SpellId::named("mend")
            .spell()
            .cost(crate::classes::Resource::Mana)
    );
    assert_eq!(
        heal_arena.fighters()[0].cooldown_remaining(SpellId::named("mend")),
        SpellId::named("mend").spell().cooldown_ticks - 1
    );

    // Insufficient resource rejects cleanly without starting cooldown or GCD.
    let mut oom = close_quarters(1, 3_000);
    oom.fighters[0].set_resource(
        crate::classes::Resource::Mana,
        SpellId::named("pulse")
            .spell()
            .cost(crate::classes::Resource::Mana)
            - 1,
    );
    assert_eq!(
        oom.step(&[ATTACK]),
        vec![rejected(0, Rejection::NotEnoughResource)]
    );
    assert_eq!(oom.fighters()[0].gcd_remaining, 0);
    assert_eq!(
        oom.fighters()[0].cooldown_remaining(SpellId::named("pulse")),
        0
    );
}

fn press(spell: SpellId, cast_buffer_ticks: u8) -> ActorInput {
    ActorInput {
        action: Some(CastAction::Cast {
            spell,
            target: Some(1),
        }),
        cast_buffer_ticks,
        ..ActorInput::default()
    }
}

/// Steps idle ticks until actor 0's GCD reads `gcd` after a tick.
fn idle_until_gcd(arena: &mut Arena, gcd: u32) {
    while arena.fighters()[0].gcd_remaining > gcd {
        assert_eq!(arena.advance(&[]), vec![]);
    }
    assert_eq!(arena.fighters()[0].gcd_remaining, gcd);
}

#[test]
fn cast_buffer_holds_a_press_until_the_gcd_ends() {
    let buffered = Some(BufferedCast {
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
        point: None,
        turn: 0,
    });
    let mut arena = close_quarters(1, 5_000);
    arena.advance(&[press(SpellId::named("pulse"), 0)]);

    // One tick outside the window, a window of 0, or one past the cap: rejected as before.
    idle_until_gcd(&mut arena, max_cast_buffer_ticks() as u32 + 1);
    for buffer in [max_cast_buffer_ticks(), 0, u8::MAX] {
        assert_eq!(
            arena
                .clone()
                .advance(&[press(SpellId::named("rift_bolt"), buffer)]),
            vec![rejected(0, Rejection::GlobalCooldown)]
        );
    }

    // Inside the window: held without a rejection, and fired on the first
    // tick the GCD is over, with no gap.
    idle_until_gcd(&mut arena, max_cast_buffer_ticks() as u32);
    let mut held = arena.clone();
    assert_eq!(
        held.advance(&[press(SpellId::named("rift_bolt"), 12)]),
        vec![]
    );
    assert_eq!(held.fighters()[0].buffered_cast, buffered);
    for _ in 1..max_cast_buffer_ticks() {
        assert_eq!(held.advance(&[]), vec![]);
    }
    assert_eq!(held.fighters()[0].gcd_remaining, 0);
    assert_eq!(
        held.advance(&[]),
        vec![ArenaEvent::CastStarted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            duration_ticks: crate::spells::SpellId::named("rift_bolt")
                .spell()
                .cast_ticks,
        }]
    );
    assert_eq!(held.fighters()[0].buffered_cast, None);

    // The latest press replaces the held spell.
    let mut replaced = arena.clone();
    replaced.advance(&[press(SpellId::named("rift_bolt"), 12)]);
    replaced.advance(&[ActorInput {
        action: Some(CastAction::Cast {
            spell: SpellId::named("mend"),
            target: Some(0),
        }),
        cast_buffer_ticks: 12,
        ..ActorInput::default()
    }]);
    assert_eq!(
        replaced.fighters()[0].buffered_cast,
        Some(BufferedCast {
            spell: SpellId::named("mend"),
            target: Some(0),
            point: None,
            turn: 0,
        })
    );

    // Cancelling with only a held spell drops it, silently.
    let mut cancelled = arena.clone();
    cancelled.advance(&[press(SpellId::named("rift_bolt"), 12)]);
    assert_eq!(
        cancelled.step(&[ArenaCommand::CancelCast { actor: 0 }]),
        vec![]
    );
    assert_eq!(cancelled.fighters()[0].buffered_cast, None);

    // A held spell is validated when it fires: moving then rejects a stationary cast.
    let mut moved = arena.clone();
    moved.advance(&[press(SpellId::named("rift_bolt"), 12)]);
    for _ in 1..max_cast_buffer_ticks() {
        moved.advance(&[]);
    }
    assert_eq!(
        moved.step(&[forward()]),
        vec![
            ArenaEvent::Moved { actor: 0 },
            rejected(0, Rejection::Moving)
        ]
    );
    assert_eq!(moved.fighters()[0].buffered_cast, None);

    // Snapshots carry the held spell: restoring keeps hash parity.
    let mut restored = arena.clone();
    assert!(restored.restore_in_place(held.tick(), held.fighters(), held.result()));
    assert_eq!(restored.state_hash(), held.state_hash());
}

#[test]
fn cast_buffer_waits_out_the_spells_own_cooldown_too() {
    // Pulse's 30-tick cooldown outlasts its 29-tick GCD by one tick: a
    // second Pulse held during the GCD fires when the cooldown ends.
    let mut arena = close_quarters(1, 5_000);
    arena.advance(&[press(SpellId::named("pulse"), 0)]);
    idle_until_gcd(&mut arena, 9);
    assert_eq!(
        arena.fighters()[0].ticks_until_free(SpellId::named("pulse")),
        10
    );
    assert_eq!(arena.advance(&[press(SpellId::named("pulse"), 12)]), vec![]);
    let mut fired = None;
    for tick in 1..=max_cast_buffer_ticks() {
        let events = arena.advance(&[]);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, ArenaEvent::Rejected { .. })),
            "{events:?}"
        );
        if events.contains(&ArenaEvent::Hit {
            actor: 0,
            target: 1,
            damage: attack_damage(),
            source: Source::Spell(SpellId::attack()),
            critical: false,
        }) {
            fired = Some(tick);
            break;
        }
    }
    assert_eq!(fired, Some(10), "fires 10 ticks after the press read 10");
    assert_eq!(arena.fighters()[0].buffered_cast, None);
}

#[test]
fn cast_buffer_fires_on_the_tick_a_cast_lands_and_drops_on_interrupt() {
    use crate::spells::SpellId;

    let mut arena = close_quarters(1, 5_000);
    arena.advance(&[press(SpellId::named("rift_bolt"), 0)]);
    // A press during the GCD part of the cast reports the cast as the blocker.
    while arena.fighters()[0].active_cast.unwrap().remaining_ticks > 5 {
        arena.advance(&[]);
    }
    assert_eq!(
        arena.fighters()[0].ticks_until_free(SpellId::named("pulse")),
        5
    );
    assert_eq!(
        arena.fighters()[0].ticks_until_free(SpellId::named("quell")),
        5
    );

    // Pulse pressed 5 ticks before Rift Bolt lands fires on its completion tick.
    // The press tick's own countdown makes the cast land 5 ticks later,
    // counting the press tick.
    let mut chained = arena.clone();
    assert_eq!(
        chained.advance(&[press(SpellId::named("pulse"), 12)]),
        vec![]
    );
    for _ in 2..5 {
        assert_eq!(chained.advance(&[]), vec![]);
    }
    assert_eq!(
        chained.advance(&[]),
        vec![
            ArenaEvent::CastCompleted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
            },
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage: SpellId::named("rift_bolt").spell().damage(),
                source: Source::Spell(SpellId::named("rift_bolt")),
                critical: false,
            },
            attacked(0, 1),
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage: attack_damage(),
                source: Source::Spell(SpellId::attack()),
                critical: false,
            },
        ]
    );

    // An interrupt drops the held spell along with the cast.
    let mut interrupted = arena.clone();
    interrupted.advance(&[press(SpellId::named("pulse"), 12)]);
    interrupted.step(&[ArenaCommand::Cast {
        actor: 1,
        spell: SpellId::named("quell"),
        target: Some(0),
    }]);
    assert_eq!(interrupted.fighters()[0].active_cast, None);
    assert_eq!(interrupted.fighters()[0].buffered_cast, None);
}

#[test]
fn only_completed_casts_keep_their_gcd() {
    use crate::spells::SpellId;

    let cast_bolt = ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
    };
    let pulse = ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("pulse"),
        target: Some(1),
    };

    // Cancelled and moved-out-of casts refund the GCD, so Pulse fires on the next tick.
    for cancel in [ArenaCommand::CancelCast { actor: 0 }, forward()] {
        let mut arena = close_quarters(1, 5_000);
        arena.step(&[cast_bolt]);
        for _ in 0..5 {
            arena.step(&[]);
        }
        assert_eq!(arena.fighters()[0].gcd_remaining, 23);
        assert_eq!(
            arena.can_cast(0, SpellId::named("pulse"), Some(1)),
            Err(Rejection::AlreadyCasting)
        );
        let events = arena.step(&[cancel]);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, ArenaEvent::CastInterrupted { actor: 0, .. }))
        );
        assert_eq!(arena.fighters()[0].gcd_remaining, 0);
        assert_eq!(arena.can_cast(0, SpellId::named("pulse"), Some(1)), Ok(()));
        let events = arena.step(&[pulse]);
        assert!(events.contains(&ArenaEvent::Hit {
            actor: 0,
            target: 1,
            damage: SpellId::named("pulse").spell().damage(),
            source: Source::Spell(SpellId::named("pulse")),
            critical: false,
        }));
    }

    // A completed cast keeps its GCD: it ran out during the 45-tick cast,
    // exactly as before, and an instant keeps its full GCD.
    let mut arena = close_quarters(1, 5_000);
    arena.step(&[cast_bolt]);
    for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
        arena.step(&[]);
    }
    assert!(arena.step(&[]).contains(&ArenaEvent::CastCompleted {
        actor: 0,
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
    }));
    assert_eq!(arena.fighters()[0].gcd_remaining, 0);
    arena.step(&[pulse]);
    assert_eq!(arena.fighters()[0].gcd_remaining, 28);
}

#[test]
fn interrupts_off_gcd_lockout_movement_cancel_and_fake_casting_work_authoritatively() {
    use crate::spells::SpellId;

    let mut arena = close_quarters(1, 5_000);
    // Actor 1 fires Pulse (starts GCD = 29), Actor 0 starts Rift Bolt on tick 0.
    let events = arena.step(&[
        ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        },
        ArenaCommand::Attack {
            actor: 1,
            target: 0,
        },
    ]);
    assert!(
        events.contains(&ArenaEvent::CastStarted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            duration_ticks: crate::spells::SpellId::named("rift_bolt")
                .spell()
                .cast_ticks,
        })
    );
    assert!(events.contains(&ArenaEvent::Hit {
        actor: 1,
        target: 0,
        damage: attack_damage(),
        source: Source::Spell(SpellId::attack()),
        critical: false,
    }));
    // Actor 1 is on GCD (28 ticks left) and cannot cast Rift Bolt,
    // but CAN cast off-GCD Quell to interrupt Actor 0!
    assert_eq!(
        arena.can_cast(1, SpellId::named("rift_bolt"), Some(0)),
        Err(Rejection::GlobalCooldown)
    );
    assert_eq!(arena.can_cast(1, SpellId::named("quell"), Some(0)), Ok(()));
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 1,
        spell: SpellId::named("quell"),
        target: Some(0),
    }]);
    assert_eq!(
        events,
        vec![
            ArenaEvent::CastCompleted {
                actor: 1,
                spell: SpellId::named("quell"),
                target: Some(0),
            },
            ArenaEvent::CastInterrupted {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                reason: InterruptReason::Interrupted,
                by: Some(Interrupter {
                    actor: 1,
                    spell: SpellId::named("quell"),
                    lockout_ticks: SpellId::named("quell").spell().interrupt_lockout_ticks(),
                }),
            },
        ]
    );
    assert_eq!(arena.fighters()[0].active_cast, None);
    // Rift Bolt's school is locked (ADR 0107), for Quell's lockout.
    let bolt_school = SpellId::named("rift_bolt").spell().school.unwrap();
    assert_eq!(
        arena.fighters()[0].lockouts.remaining(bolt_school),
        SpellId::named("quell").spell().interrupt_lockout_ticks() - 1
    );
    // The interrupted cast spent no resource, refunded its GCD, and its
    // personal cooldown did NOT start.
    assert_eq!(
        arena.fighters()[0].resource(crate::classes::Resource::Mana),
        max_resource(
            crate::classes::Class::DEFAULT,
            crate::classes::Resource::Mana
        )
    );
    assert_eq!(arena.fighters()[0].gcd_remaining, 0);
    assert_eq!(
        arena.fighters()[0].cooldown_remaining(SpellId::named("rift_bolt")),
        0
    );
    // Quell spent its cost and started its 6 s cooldown without resetting Actor 1's GCD.
    assert_eq!(
        arena.fighters()[1].cooldown_remaining(SpellId::named("quell")),
        SpellId::named("quell").spell().cooldown_ticks - 1
    );
    assert_eq!(
        arena.fighters()[1].resource(crate::classes::Resource::Mana),
        max_resource(
            crate::classes::Class::DEFAULT,
            crate::classes::Resource::Mana
        ) - crate::spells::SpellId::named("pulse")
            .spell()
            .cost(crate::classes::Resource::Mana)
            - SpellId::named("quell")
                .spell()
                .cost(crate::classes::Resource::Mana)
    );
    // During lockout, Actor 0 cannot cast a spell of the locked
    // school (the attack shares Rift Bolt's).
    assert_eq!(SpellId::attack().spell().school, Some(bolt_school));
    assert_eq!(
        arena.step(&[ATTACK]),
        vec![rejected(0, Rejection::Silenced)]
    );
    for _ in 0..SpellId::named("quell").spell().interrupt_lockout_ticks() {
        arena.step(&[]);
    }
    assert!(arena.fighters()[0].lockouts.is_empty());
    assert_eq!(arena.can_attack(0, 1), Ok(()));

    // Fake-casting (juke): cancelling via movement or CancelCast on the same tick
    // as an enemy Quell makes Quell whiff with no lockout!
    for juke_by_move in [false, true] {
        let mut juke = close_quarters(1, 5_000);
        juke.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        }]);
        let mut commands = vec![ArenaCommand::Cast {
            actor: 1,
            spell: SpellId::named("quell"),
            target: Some(0),
        }];
        if juke_by_move {
            commands.push(forward());
        } else {
            commands.push(ArenaCommand::CancelCast { actor: 0 });
        }
        let mut swapped = juke.clone();
        let events = juke.step(&commands);
        commands.reverse();
        assert_eq!(swapped.step(&commands), events, "order independent");
        assert_eq!(juke, swapped);
        assert!(juke.fighters()[0].lockouts.is_empty());
        assert_eq!(
            juke.fighters()[0].resource(crate::classes::Resource::Mana),
            max_resource(
                crate::classes::Class::DEFAULT,
                crate::classes::Resource::Mana
            ),
            "a cancelled or moved-out-of cast spends nothing"
        );
        assert_eq!(
            juke.fighters()[0].gcd_remaining,
            0,
            "a cast that does not complete refunds its GCD"
        );
        assert_eq!(
            juke.fighters()[1].cooldown_remaining(SpellId::named("quell")),
            SpellId::named("quell").spell().cooldown_ticks - 1,
            "baited interrupt still enters cooldown"
        );
        assert!(events.contains(&ArenaEvent::CastInterrupted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            reason: if juke_by_move {
                InterruptReason::Moved
            } else {
                InterruptReason::Cancelled
            },
            by: None,
        }));
    }

    // Cannot start a stationary cast while moving; CancelCast while idle rejects.
    let mut move_start = close_quarters(1, 5_000);
    assert_eq!(
        move_start.step(&[
            forward(),
            ArenaCommand::Cast {
                actor: 0,
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
            },
        ]),
        vec![
            ArenaEvent::Moved { actor: 0 },
            rejected(0, Rejection::Moving),
        ]
    );
    assert_eq!(
        move_start.fighters()[0].resource(crate::classes::Resource::Mana),
        max_resource(
            crate::classes::Class::DEFAULT,
            crate::classes::Resource::Mana
        )
    );
    assert_eq!(
        move_start.step(&[ArenaCommand::CancelCast { actor: 0 }]),
        vec![rejected(0, Rejection::NotCasting)]
    );

    // A lethal hit interrupts an in-progress cast as CasterDead and never leaves a dead caster casting.
    let mut lethal = close_quarters(1, 5_000);
    lethal.fighters[0].health = attack_damage();
    lethal.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("rift_bolt"),
        target: Some(1),
    }]);
    let events = lethal.step(&[ArenaCommand::Attack {
        actor: 1,
        target: 0,
    }]);
    assert!(events.contains(&ArenaEvent::CastInterrupted {
        actor: 0,
        spell: SpellId::named("rift_bolt"),
        reason: InterruptReason::CasterDead,
        by: None,
    }));
    assert_eq!(lethal.fighters()[0].active_cast, None);
}
