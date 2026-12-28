//! Rounds: practice sizes, relayout, killing blows, draws and the time limit.

use super::*;

#[test]
fn relayout_keeps_the_round_only_while_every_fighter_stays_walkable() {
    let mut arena = default_arena();
    arena.fighters[0].position = Position { x: 0, z: 0 };
    arena.fighters[0].health = 40;
    let mut moved = fixture();
    moved.pillars[0].center.x += 2_000;
    assert!(arena.relayout(moved.clone()));
    assert_eq!(arena.layout(), &moved);
    assert_eq!(arena.fighters()[0].health, 40);
    let mut covering = moved.clone();
    covering.pillars[0].center = Position { x: 0, z: 0 };
    assert!(!arena.relayout(covering));
    assert_eq!(arena.layout(), &moved, "a rejected layout changes nothing");
}

#[test]
fn practice_sizes_reject_friendly_fire_and_finish_only_after_team_elimination() {
    assert!(Arena::practice(fixture(), 0).is_none());
    assert!(Arena::practice(fixture(), 4).is_none());
    for size in 1..=3 {
        let mut arena = Arena::practice(fixture(), size).unwrap();
        assert_eq!(arena.fighters().len(), size * 2);
        for fighter in &mut arena.fighters {
            fighter.position = Position { x: 0, z: 0 };
        }
        let mut replay = arena.clone();
        let mut commands = Vec::new();
        if size > 1 {
            let before = arena.clone();
            assert_eq!(arena.can_attack(0, 2), Err(Rejection::InvalidTarget));
            assert_eq!(
                arena.step(&[ArenaCommand::Attack {
                    actor: 0,
                    target: 2
                }]),
                vec![rejected(0, Rejection::InvalidTarget)]
            );
            assert_eq!(arena.fighters, before.fighters);
            replay = arena.clone();
        }
        for target in (1..size * 2).step_by(2) {
            for _ in 0..pulses_to_kill() {
                while arena.fighters[0].cooldown_remaining(SpellId::named("pulse")) > 0 {
                    commands.push(Vec::new());
                    arena.step(&[]);
                }
                let command = vec![ArenaCommand::Attack { actor: 0, target }];
                arena.step(&command);
                commands.push(command);
            }
            assert_eq!(
                arena.result(),
                (target == size * 2 - 1).then_some(RoundResult::Won { team: 0 })
            );
            if arena.result().is_none() {
                assert_eq!(arena.can_attack(0, target), Err(Rejection::InvalidTarget));
                assert_eq!(arena.can_attack(target, 0), Err(Rejection::InvalidActor));
                let frozen = arena.fighters[target].clone();
                arena.step(&[
                    ArenaCommand::Move {
                        actor: target,
                        x: 1000,
                        z: 0,
                    },
                    ArenaCommand::Jump { actor: target },
                ]);
                commands.push(vec![
                    ArenaCommand::Move {
                        actor: target,
                        x: 1000,
                        z: 0,
                    },
                    ArenaCommand::Jump { actor: target },
                ]);
                assert_eq!(arena.fighters[target], frozen);
            }
        }
        for command in commands {
            replay.step(&command);
        }
        assert_eq!(arena, replay);
    }
}

/// How many Pulses fell a fighter of the default class, from the data.
fn pulses_to_kill() -> u32 {
    max_health(crate::classes::Class::DEFAULT).div_ceil(attack_damage())
}

#[test]
fn attack_checks_range_cooldown_and_match_end() {
    let mut arena = default_arena();
    assert_eq!(
        arena.step(&[ATTACK]),
        vec![rejected(0, Rejection::OutOfRange)]
    );
    let gap = arena.fighters()[0].position.z - arena.fighters()[1].position.z;
    for _ in 0..(gap - attack_range()) / MOVE_PER_TICK + 1 {
        arena.step(&[forward()]);
    }
    arena.step(&[ATTACK]);
    assert_eq!(
        arena.fighters()[1].health,
        max_health(crate::classes::Class::DEFAULT) - attack_damage()
    );
    assert_eq!(
        arena.fighters()[0].cooldown_remaining(SpellId::named("pulse")),
        SpellId::named("pulse").spell().cooldown_ticks - 1
    );
    while arena.fighters()[0].cooldown_remaining(SpellId::named("pulse")) > 0 {
        assert_eq!(
            arena.step(&[ATTACK]),
            vec![rejected(0, Rejection::Cooldown)]
        );
    }
    // The rest of the Pulses it takes to fell the opponent.
    for _ in 1..pulses_to_kill() {
        while arena.fighters()[0].cooldown_remaining(SpellId::named("pulse")) > 0 {
            arena.step(&[]);
        }
        arena.step(&[ATTACK]);
    }
    assert_eq!(arena.result(), Some(RoundResult::Won { team: 0 }));
    assert_eq!(
        arena.step(&[forward(), ATTACK]),
        vec![rejected(0, Rejection::MatchOver); 2]
    );
    assert_eq!(arena.fighters()[1].health, 0);
}

#[test]
fn simultaneous_lethal_hits_both_land_and_draw() {
    let mut arena = close_quarters(1, 3_000);
    arena.fighters[0].health = attack_damage();
    arena.fighters[1].health = attack_damage();
    let mut swapped = arena.clone();
    let commands = [
        ArenaCommand::Attack {
            actor: 0,
            target: 1,
        },
        ArenaCommand::Attack {
            actor: 1,
            target: 0,
        },
    ];
    let events = arena.step(&commands);
    let mut reversed = commands;
    reversed.reverse();
    assert_eq!(swapped.step(&reversed), events, "list order is irrelevant");
    assert_eq!(arena, swapped);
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
            },
            attacked(1, 0),
            ArenaEvent::Hit {
                actor: 1,
                target: 0,
                damage: attack_damage(),
                source: Source::Spell(SpellId::attack()),
                critical: false,
            },
            ArenaEvent::Died {
                actor: 0,
                killer: Some(1),
                source: Some(Source::Spell(SpellId::attack())),
            },
            ArenaEvent::Died {
                actor: 1,
                killer: Some(0),
                source: Some(Source::Spell(SpellId::attack())),
            },
            ArenaEvent::Finished(RoundResult::Draw),
        ]
    );
    assert_eq!(arena.result(), Some(RoundResult::Draw));
    assert!(arena.fighters.iter().all(|fighter| fighter.health == 0));
    // A finished round refuses everything and only advances the clock.
    let tick = arena.tick();
    assert_eq!(
        arena.step(&commands),
        vec![
            rejected(0, Rejection::MatchOver),
            rejected(1, Rejection::MatchOver)
        ]
    );
    assert_eq!(arena.tick(), tick + 1);
}

#[test]
fn focus_fire_hits_are_independent_and_the_last_standing_team_wins() {
    // 2v2: both enemies strike actor 0 (more than one hit's health, less
    // than two hits') and actor 2 strikes
    // back at actor 1 on the same tick. Each hit is judged on the shared
    // pre-attack state, so both land, actor 0 falls, and actor 0's own
    // attack still resolves because it acted in the same tick.
    let mut arena = close_quarters(2, 1_000);
    arena.fighters[0].health = attack_damage() + attack_damage() / 5;
    let commands = [
        ArenaCommand::Attack {
            actor: 3,
            target: 0,
        },
        ArenaCommand::Attack {
            actor: 1,
            target: 0,
        },
        ArenaCommand::Attack {
            actor: 0,
            target: 1,
        },
    ];
    let events = arena.step(&commands);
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
            },
            attacked(1, 0),
            ArenaEvent::Hit {
                actor: 1,
                target: 0,
                damage: attack_damage(),
                source: Source::Spell(SpellId::attack()),
                critical: false,
            },
            attacked(3, 0),
            ArenaEvent::Hit {
                actor: 3,
                target: 0,
                damage: attack_damage(),
                source: Source::Spell(SpellId::attack()),
                critical: false,
            },
            // Two hits took the fallen's last health: the second, in
            // event order, is the killing blow.
            ArenaEvent::Died {
                actor: 0,
                killer: Some(3),
                source: Some(Source::Spell(SpellId::attack())),
            },
        ]
    );
    assert_eq!(arena.fighters[0].health, 0);
    assert_eq!(
        arena.fighters[1].health,
        max_health(crate::classes::Class::DEFAULT) - attack_damage()
    );
    assert_eq!(arena.result(), None, "actor 2 still stands for team 0");
    assert!([0, 1, 3].iter().all(|&actor| {
        arena.fighters[actor].cooldown_remaining(SpellId::named("pulse"))
            == SpellId::named("pulse").spell().cooldown_ticks - 1
    }));
    // Last enemy of team 0 falls: team 1 wins.
    arena.fighters[2].health = attack_damage() / 2;
    while arena.can_attack(1, 2).is_err() {
        arena.step(&[]);
    }
    assert_eq!(
        arena
            .step(&[ArenaCommand::Attack {
                actor: 1,
                target: 2
            }])
            .last(),
        Some(&ArenaEvent::Finished(RoundResult::Won { team: 1 }))
    );
}

#[test]
fn a_round_still_running_after_twenty_minutes_is_a_time_limit_draw() {
    assert_eq!(MAX_ROUND_TICKS, 36_000);
    let mut arena = close_quarters(1, 3_000);
    assert_eq!(arena.max_round_ticks(), MAX_ROUND_TICKS);
    assert_eq!(arena.remaining_ticks(), MAX_ROUND_TICKS);
    arena.tick = MAX_ROUND_TICKS - 2;
    assert_eq!(arena.remaining_ticks(), 2);
    assert_eq!(arena.step(&[]), vec![]);
    assert_eq!(arena.result(), None);
    assert_eq!(arena.remaining_ticks(), 1);
    // The last tick still resolves, then the round ends in a time-limit draw.
    assert_eq!(
        arena.step(&[forward()]),
        vec![
            ArenaEvent::Moved { actor: 0 },
            ArenaEvent::Finished(RoundResult::TimeLimitDraw)
        ]
    );
    assert_eq!(arena.result(), Some(RoundResult::TimeLimitDraw));
    assert!(arena.result().unwrap().is_draw());
    assert_eq!(arena.tick(), MAX_ROUND_TICKS);
    assert_eq!(arena.remaining_ticks(), 0);
    // Subsequent ticks reject all commands and remaining_ticks stays at 0.
    assert_eq!(
        arena.step(&[forward()]),
        vec![rejected(0, Rejection::MatchOver)]
    );
    assert_eq!(arena.remaining_ticks(), 0);
    // An elimination on that last tick still wins.
    let mut arena = close_quarters(1, 3_000);
    arena.tick = MAX_ROUND_TICKS - 1;
    arena.fighters[1].health = attack_damage();
    assert_eq!(
        arena.step(&[ATTACK]).last(),
        Some(&ArenaEvent::Finished(RoundResult::Won { team: 0 }))
    );
    // Simultaneous mutual elimination on that last tick is a Draw, not a TimeLimitDraw.
    let mut mutual = close_quarters(1, 3_000);
    mutual.tick = MAX_ROUND_TICKS - 1;
    mutual.fighters[0].health = attack_damage();
    mutual.fighters[1].health = attack_damage();
    let events = mutual.step(&[
        ATTACK,
        ArenaCommand::Attack {
            actor: 1,
            target: 0,
        },
    ]);
    assert_eq!(
        events.last(),
        Some(&ArenaEvent::Finished(RoundResult::Draw))
    );
    assert_eq!(mutual.result(), Some(RoundResult::Draw));
    assert!(mutual.result().unwrap().is_draw());
    // Shorter round limits are bounded to 1..=MAX_ROUND_TICKS and replay deterministically.
    assert!(close_quarters(1, 3_000).with_round_limit(0).is_none());
    assert!(
        close_quarters(1, 3_000)
            .with_round_limit(MAX_ROUND_TICKS + 1)
            .is_none()
    );
    let mut short_a = close_quarters(1, 3_000).with_round_limit(3).unwrap();
    let mut short_b = short_a.clone();
    for expected_remaining in [2, 1, 0] {
        assert_eq!(short_a.step(&[]), short_b.step(&[]));
        assert_eq!(short_a.remaining_ticks(), expected_remaining);
    }
    assert_eq!(short_a.result(), Some(RoundResult::TimeLimitDraw));
    assert_eq!(short_a, short_b);
    // Tick and cooldown arithmetic near u64::MAX cannot overflow or panic.
    let mut saturated =
        Arena::restore(fixture(), u64::MAX, short_a.fighters().to_vec(), None).unwrap();
    assert_eq!(saturated.remaining_ticks(), 0);
    assert_eq!(
        saturated.step(&[ATTACK]),
        vec![
            attacked(0, 1),
            ArenaEvent::Hit {
                actor: 0,
                target: 1,
                damage: attack_damage(),
                source: Source::Spell(SpellId::attack()),
                critical: false,
            },
            ArenaEvent::Finished(RoundResult::TimeLimitDraw)
        ]
    );
    assert_eq!(
        saturated.fighters()[0].cooldown_remaining(SpellId::named("pulse")),
        SpellId::named("pulse").spell().cooldown_ticks
    );
    assert_eq!(saturated.tick(), u64::MAX);
}
