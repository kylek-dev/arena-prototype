//! Bounded lag compensation of targets.

use super::*;

#[test]
fn bounded_lag_comp_rewinds_fleeing_target_without_range_creep_or_overflow() {
    // Place enemy at 5,800 mm (in Pulse 6,000 mm range) and record that tick.
    let mut base = close_quarters(1, 5_800);
    base.position_history.clear();
    base.position_history.push(&base.fighters);

    // Enemy flees +X at 240 mm/tick for 3 ticks: 5,800 -> 6,040 -> 6,280 -> 6,520 mm.
    let flee = ActorInput {
        movement: Some(Axes { x: 1000, z: 0 }),
        ..ActorInput::default()
    };
    for _ in 0..3 {
        base.advance(&[ActorInput::default(), flee]);
    }
    assert_eq!(base.fighters[1].position.x, 6_520);

    // Present-tick cast (rewind_ticks = 0) rejects OutOfRange.
    let mut strict = base.clone();
    assert_eq!(
        strict.advance(&[
            ActorInput {
                action: ActorInput::pulse(1),
                rewind_ticks: 0,
                ..ActorInput::default()
            },
            ActorInput::default(),
        ]),
        vec![rejected(0, Rejection::OutOfRange)]
    );

    // Rewinding 4 ticks reaches the tick before fleeing (5,800 mm, in range): succeeds!
    // Note: on the cast tick itself `pre_combat` is at 6,520 (post_tick = 4), so
    // 4 ticks ago is tick 0 (5,800 mm) and 3 ticks ago is tick 1 (6,040 mm).
    let mut rewound = base.clone();
    let events = rewound.advance(&[
        ActorInput {
            action: ActorInput::pulse(1),
            rewind_ticks: 4,
            ..ActorInput::default()
        },
        ActorInput::default(),
    ]);
    assert_eq!(
        events,
        vec![
            attacked(0, 1),
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage: attack_damage(),
                source: Source::Spell(SpellId::attack()),
                critical: false,
            }
        ]
    );

    // Interpolation bracket `[clamped, clamped - 1]`: if target was in range at
    // `clamped - 1` (e.g., walking into range at 5,800 mm 4 ticks ago while at
    // 6,040 mm 5 ticks ago), `rewind_ticks = 5` still hits cleanly.
    let mut bracket = close_quarters(1, 6_040);
    bracket.position_history.clear();
    bracket.position_history.push(&bracket.fighters); // 5 ticks ago: 6,040 (out)
    let approach = ActorInput {
        movement: Some(Axes { x: -1000, z: 0 }),
        ..ActorInput::default()
    };
    bracket.advance(&[ActorInput::default(), approach]); // 4 ticks ago: 5,800 (in)
    for _ in 0..3 {
        bracket.advance(&[ActorInput::default(), flee]); // 6,040 -> 6,280 -> 6,520
    }
    let events = bracket.advance(&[
        ActorInput {
            action: ActorInput::pulse(1),
            rewind_ticks: 5,
            ..ActorInput::default()
        },
        ActorInput::default(),
    ]);
    assert!(events.iter().any(|e| matches!(e, ArenaEvent::Hit { .. })));

    // Hard cap: fleeing for MAX_LAG_COMP_TICKS + 1 ticks leaves EVERY slot in
    // history out of range; even `rewind_ticks = u8::MAX` must reject OutOfRange.
    let mut capped = close_quarters(1, 5_800);
    capped.position_history.clear();
    capped.position_history.push(&capped.fighters);
    for _ in 0..=MAX_LAG_COMP_TICKS {
        capped.advance(&[ActorInput::default(), flee]);
    }
    assert_eq!(
        capped.advance(&[
            ActorInput {
                action: ActorInput::pulse(1),
                rewind_ticks: u8::MAX,
                ..ActorInput::default()
            },
            ActorInput::default(),
        ]),
        vec![rejected(0, Rejection::OutOfRange)]
    );

    // Zero range creep against stationary targets: standing 1 mm out of range
    // (6,001 mm) is ALWAYS rejected even with full `MAX_LAG_COMP_TICKS` rewind.
    let mut stationary = close_quarters(1, attack_range() + 1);
    stationary.position_history.clear();
    for _ in 0..MAX_LAG_COMP_TICKS {
        stationary.advance(&[]);
    }
    assert_eq!(
        stationary.advance(&[ActorInput {
            action: ActorInput::pulse(1),
            rewind_ticks: MAX_LAG_COMP_TICKS,
            ..ActorInput::default()
        }]),
        vec![rejected(0, Rejection::OutOfRange)]
    );
}

#[test]
fn bounded_lag_comp_respects_pillar_los_no_mix_and_match_and_strict_completion() {
    use crate::spells::SpellId;
    let layout = fixture();
    let pillar = layout.pillars[0];
    // Caster sits directly south of pillar[0]; target starts east of the
    // pillar in clear view, then steps directly north behind the pillar.
    let caster_pos = Position {
        x: pillar.center.x,
        z: pillar.center.z + pillar.half_z + 1_000,
    };
    let hidden_pos = Position {
        x: pillar.center.x,
        z: pillar.center.z - pillar.half_z - 1_000,
    };
    let visible_pos = Position {
        x: pillar.center.x + pillar.half_x + 1_500,
        z: caster_pos.z,
    };
    assert!(layout.walkable(caster_pos));
    assert!(layout.walkable(hidden_pos));
    assert!(layout.walkable(visible_pos));
    assert!(layout.line_of_sight(caster_pos, visible_pos));
    assert!(!layout.line_of_sight(caster_pos, hidden_pos));
    assert!(
        caster_pos.distance_squared(hidden_pos)
            <= i64::from(SpellId::named("rift_bolt").spell().range).pow(2)
    );
    assert!(
        caster_pos.distance_squared(visible_pos)
            <= i64::from(SpellId::named("rift_bolt").spell().range).pow(2)
    );

    let mut arena = Arena::practice(layout.clone(), 1).unwrap();
    arena.fighters[0].position = caster_pos;
    arena.fighters[1].position = visible_pos;
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters); // 3 ticks ago: visible & in range
    arena.fighters[1].position = hidden_pos;
    arena.advance(&[]); // 2 ticks ago: hidden
    arena.advance(&[]); // 1 tick ago: hidden

    // Present tick rejects LineOfSight; rewinding 3 ticks starts RiftBolt cleanly.
    let mut strict = arena.clone();
    assert_eq!(
        strict.advance(&[ActorInput {
            action: Some(CastAction::Cast {
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
            }),
            rewind_ticks: 0,
            ..ActorInput::default()
        }]),
        vec![rejected(0, Rejection::LineOfSight)]
    );

    let mut rewound = arena.clone();
    let events = rewound.advance(&[ActorInput {
        action: Some(CastAction::Cast {
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
        }),
        rewind_ticks: 3,
        ..ActorInput::default()
    }]);
    assert!(events.iter().any(|e| matches!(
        e,
        ArenaEvent::CastStarted { spell, .. } if *spell == SpellId::named("rift_bolt")
    )));

    // Timed cast completions (Phase 4a) do NOT rewind: target staying hidden
    // interrupts RiftBolt on its completion tick as LineOfSight.
    for _ in 1..SpellId::named("rift_bolt").spell().cast_ticks {
        assert_eq!(rewound.advance(&[]), vec![]);
    }
    assert_eq!(
        rewound.advance(&[]),
        vec![ArenaEvent::CastInterrupted {
            actor: 0,
            spell: SpellId::named("rift_bolt"),
            reason: InterruptReason::LineOfSight,
            by: None,
        }]
    );

    // No mix-and-match across ticks: target was visible but OUT OF RANGE 3 ticks ago,
    // and is IN RANGE but BEHIND PILLAR on the present tick -> must still reject!
    let far_visible = Position {
        x: caster_pos.x + 15_000,
        z: caster_pos.z,
    };
    assert!(layout.line_of_sight(caster_pos, far_visible));
    assert!(
        caster_pos.distance_squared(far_visible)
            > i64::from(SpellId::named("rift_bolt").spell().range).pow(2)
    );
    let mut mix = Arena::practice(layout.clone(), 1).unwrap();
    mix.fighters[0].position = caster_pos;
    mix.fighters[1].position = far_visible;
    mix.position_history.clear();
    mix.position_history.push(&mix.fighters);
    mix.fighters[1].position = hidden_pos;
    mix.advance(&[]);
    mix.advance(&[]);
    assert_eq!(
        mix.advance(&[ActorInput {
            action: Some(CastAction::Cast {
                spell: SpellId::named("rift_bolt"),
                target: Some(1),
            }),
            rewind_ticks: 3,
            ..ActorInput::default()
        }]),
        vec![rejected(0, Rejection::LineOfSight)]
    );

    // Target liveness is strictly present-tick: a dead target cannot be hit via rewind
    // (2v2 keeps the match running via the living teammate).
    let mut dead = close_quarters(2, 3_000);
    dead.position_history.clear();
    dead.position_history.push(&dead.fighters);
    dead.fighters[1].health = 0;
    assert_eq!(
        dead.advance(&[ActorInput {
            action: ActorInput::pulse(1),
            rewind_ticks: 1,
            ..ActorInput::default()
        }]),
        vec![rejected(0, Rejection::InvalidTarget)]
    );

    // Relayout clears position history so pre-relayout positions cannot be reused.
    let mut relayout_arena = close_quarters(1, 5_800);
    relayout_arena.position_history.clear();
    relayout_arena
        .position_history
        .push(&relayout_arena.fighters);
    relayout_arena.fighters[1].position.x = 6_500;
    assert!(relayout_arena.relayout(layout));
    assert_eq!(
        relayout_arena.advance(&[ActorInput {
            action: ActorInput::pulse(1),
            rewind_ticks: 1,
            ..ActorInput::default()
        }]),
        vec![rejected(0, Rejection::OutOfRange)]
    );
}

#[test]
fn lag_comp_replay_is_deterministic() {
    let mut a = close_quarters(1, 5_800);
    let mut b = a.clone();
    let flee = ActorInput {
        movement: Some(Axes { x: 1000, z: 0 }),
        ..ActorInput::default()
    };
    let cast = ActorInput {
        action: ActorInput::pulse(1),
        rewind_ticks: 3,
        ..ActorInput::default()
    };
    for tick in 0..8 {
        let slots = if tick == 3 {
            [cast, flee]
        } else {
            [ActorInput::default(), flee]
        };
        assert_eq!(a.advance(&slots), b.advance(&slots));
        assert_eq!(a.state_hash(), b.state_hash());
        assert_eq!(a, b);
        assert_eq!(a.position_history, b.position_history);
    }
}
