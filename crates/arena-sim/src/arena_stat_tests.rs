//! Stat points in matches and hub worlds (ADR 0164): cast speed on timed
//! casts and the global cooldown but never on channels, critical strikes on
//! direct spell damage, swings and direct heals but never on pulses, defense on
//! everything others do to a unit, each once and before its shields, Ruin
//! (ADR 0165) on all damage a unit does to others, once, and
//! who may be given a build when. Amounts and rates come from the data, so
//! retuning keeps the tests true.

use super::*;
use crate::data::CombatData;
use crate::formulas::{critical_damage, defended_damage, hastened_ticks, ruinous_damage};
use crate::links::{percent_of, split};
use crate::map::fixture;
use crate::stats::StatPoints;

const CAST_SPEED: fn(u8) -> StatPoints = |cast_speed| StatPoints {
    cast_speed,
    ..StatPoints::NONE
};
const CRIT: fn(u8) -> StatPoints = |crit| StatPoints {
    crit,
    ..StatPoints::NONE
};
const DEFENSE: fn(u8) -> StatPoints = |defense| StatPoints {
    defense,
    ..StatPoints::NONE
};
const RUIN: fn(u8) -> StatPoints = |ruin| StatPoints {
    ruin,
    ..StatPoints::NONE
};

fn rules() -> &'static crate::data::CombatRules {
    CombatData::embedded().rules()
}

/// The whole budget.
fn budget() -> u8 {
    rules().stats.points as u8
}

/// What `points` of defense leave of `damage`.
fn after_defense(damage: u32, points: u8) -> u32 {
    defended_damage(damage, DEFENSE(points).defense_permille(rules()))
}

/// Fighters of `class` 1.2 m apart on open floor (even actors one team,
/// odd the other), auto attacks off.
fn line(class: Class, team_size: usize) -> Arena {
    let mut arena = Arena::seated(fixture(), &vec![class; team_size * 2]).unwrap();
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

/// Casts with the GCD, the cooldown and the resources ready; it must not
/// be refused.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell(key).index()] = 0;
    for resource in [Resource::Mana, Resource::Momentum, Resource::Energy] {
        fighter.set_resource(resource, u32::MAX);
    }
    let events = arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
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

/// The damage of every hit `actor` landed on `target`.
fn hits(events: &[ArenaEvent], actor: usize, target: usize) -> Vec<u32> {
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
        .collect()
}

fn dealt(events: &[ArenaEvent], actor: usize, target: usize) -> u32 {
    hits(events, actor, target).iter().sum()
}

/// The amount of `key`'s first `Damage` or `Heal`, from the data.
fn amount(key: &str) -> u32 {
    spell(key)
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::Damage { amount, .. } | SpellEffect::Heal { amount, .. } => Some(amount),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} deals or heals"))
}

/// Puts `key`'s first timed effect on `bearer`, about to pulse.
fn about_to_pulse(arena: &mut Arena, key: &str, caster: usize, bearer: usize) {
    let (effect, interval) = (0..spell(key).spell().leaves().len() as u8)
        .find_map(
            |effect| match crate::auras::aura_spec(spell(key), effect)?.effect {
                AuraEffect::DamageOverTime { interval, .. }
                | AuraEffect::HealOverTime { interval, .. } => Some((effect, interval)),
                _ => None,
            },
        )
        .unwrap_or_else(|| panic!("{key} pulses"));
    arena.fighters[bearer].auras.apply(Aura {
        spell: spell(key),
        effect,
        caster,
        remaining_ticks: interval,
        amount: 0,
    });
}

/// Hits of the plain attack spell, one a tick, from actor 0 to actor 1.
fn volley(seed: u64, stats: StatPoints, blows: usize) -> Vec<u32> {
    let mut arena = line(Class::Test, 1).with_seed(seed);
    assert!(arena.set_stats(0, stats));
    (0..blows)
        .flat_map(|_| {
            arena.fighters[1].health = max_health(Class::Test);
            hits(&cast(&mut arena, 0, "pulse", 1), 0, 1)
        })
        .collect()
}

#[test]
fn a_fighter_without_points_plays_as_before() {
    // The attack never strikes critically, whatever the seed, and a cast
    // takes the data's time.
    assert!(!rules().crit.enabled);
    let pulse = amount("pulse");
    assert!(
        volley(7, StatPoints::NONE, 300)
            .iter()
            .all(|&hit| hit == pulse)
    );
    let fighter = Combatant::new(Position { x: 0, z: 0 }, 0);
    let bolt = spell("rift_bolt");
    assert_eq!(fighter.stats, StatPoints::NONE);
    assert_eq!(fighter.cast_ticks(bolt), bolt.spell().cast_ticks);
    assert_eq!(
        fighter.gcd_ticks(),
        crate::spells::calculate_gcd_ticks(ARENA_HASTE_PERCENTAGE, 100)
    );
    // Setting no points is no change to the hash either.
    let mut arena = line(Class::Test, 1);
    let hash = arena.state_hash();
    assert!(arena.set_stats(0, StatPoints::NONE));
    assert_eq!(arena.state_hash(), hash);
}

#[test]
fn hastened_times_round_up_and_keep_a_tick() {
    // 45 ticks at 5%, 10% and 15%: 42.9, 40.9 and 39.1, rounded up.
    assert_eq!(
        [0, 50, 100, 150].map(|permille| hastened_ticks(45, permille)),
        [45, 43, 41, 40]
    );
    assert_eq!(hastened_ticks(44, 100), 40, "an exact time stays exact");
    assert_eq!(hastened_ticks(1, 1_000), 1);
    assert_eq!(hastened_ticks(0, 150), 0, "instant stays instant");
    // Defense rounds down, like every damage modifier.
    assert_eq!(defended_damage(999, 150), 849);
    assert_eq!(defended_damage(999, 0), 999);
    assert_eq!(defended_damage(u32::MAX, 0), u32::MAX);
}

#[test]
fn a_timed_cast_runs_at_its_casters_speed_and_the_gcd_with_it() {
    let bolt = spell("rift_bolt");
    let base = bolt.spell().cast_ticks;
    for points in [0, 1, budget() / 3, budget() / 2, budget()] {
        let stats = CAST_SPEED(points);
        let permille = u32::from(points) * rules().stats.cast_speed_permille;
        let ticks = (base * 1_000).div_ceil(1_000 + permille);
        let gcd = crate::spells::calculate_gcd_ticks(ARENA_HASTE_PERCENTAGE + permille / 10, 100);
        let mut arena = line(Class::Test, 1);
        assert!(arena.set_stats(0, stats));
        assert_eq!(arena.fighters[0].cast_ticks(bolt), ticks, "{points}");
        assert_eq!(arena.fighters[0].gcd_ticks(), gcd, "{points}");
        let events = cast(&mut arena, 0, "rift_bolt", 1);
        assert!(events.contains(&ArenaEvent::CastStarted {
            actor: 0,
            spell: bolt,
            target: Some(1),
            duration_ticks: ticks,
        }));
        // The tick that starts a global cooldown already counts one down.
        assert_eq!(arena.fighters[0].gcd_remaining, gcd - 1, "{points}");
        // It lands on exactly its last tick.
        for _ in 1..ticks {
            assert!(hits(&arena.step(&[]), 0, 1).is_empty());
            assert!(arena.fighters[0].is_valid(2));
        }
        assert_eq!(hits(&arena.step(&[]), 0, 1).len(), 1, "{points}");
        // An instant spell starts the same global cooldown.
        cast(&mut arena, 0, "pulse", 1);
        assert_eq!(arena.fighters[0].gcd_remaining, gcd - 1, "{points}");
    }
    // The whole budget is a real gain on both.
    let mut fast = Combatant::new(Position { x: 0, z: 0 }, 0);
    let slow = fast.gcd_ticks();
    fast.stats = CAST_SPEED(budget());
    assert!(fast.cast_ticks(bolt) < base && fast.gcd_ticks() < slow);
}

#[test]
fn a_channel_keeps_its_length_and_its_pulses() {
    let channel = spell("test_floodtide");
    let length = channel.spell().cast_ticks;
    let play = |stats| {
        let mut arena = line(Class::TestMelee, 1);
        assert!(arena.set_stats(0, stats));
        assert_eq!(arena.fighters[0].cast_ticks(channel), length);
        arena.fighters[0].health = 1;
        let mut log = cast(&mut arena, 0, "test_floodtide", 0);
        assert_eq!(arena.fighters[0].active_cast.unwrap().total_ticks, length);
        let mut at = Vec::new();
        for tick in 1..=length {
            log = arena.step(&[]);
            if log.iter().any(|e| matches!(e, ArenaEvent::Healed { .. })) {
                at.push(tick);
            }
        }
        assert!(
            log.iter()
                .any(|e| matches!(e, ArenaEvent::CastCompleted { actor: 0, .. }))
        );
        at
    };
    let slow = play(StatPoints::NONE);
    assert_eq!(
        slow.len(),
        channel.spell().channel.as_ref().unwrap().pulses as usize
    );
    assert_eq!(play(CAST_SPEED(budget())), slow);
}

#[test]
fn a_build_changed_mid_cast_leaves_the_cast_and_no_forged_length_passes() {
    let bolt = spell("rift_bolt");
    let base = bolt.spell().cast_ticks;
    let fastest = {
        let mut fighter = Combatant::new(Position { x: 0, z: 0 }, 0);
        fighter.stats = CAST_SPEED(budget());
        fighter.cast_ticks(bolt)
    };
    let mut world = Arena::hub();
    let a = world.join().unwrap();
    let b = world.join().unwrap();
    world.fighters[b].position = world.fighters[a].position;
    let restored = |world: &Arena| {
        Arena::restore_hub(
            world.tick(),
            world.slots().to_vec(),
            world.fighters().to_vec(),
            world.next_id(),
        )
    };
    for (before, after) in [
        (CAST_SPEED(budget()), StatPoints::NONE),
        (StatPoints::NONE, CAST_SPEED(budget())),
    ] {
        assert!(world.set_stats(a, before));
        cast(&mut world, a, "mend", b);
        let mend = spell("mend").spell().cast_ticks;
        let expected = hastened_ticks(mend, before.cast_speed_permille(rules()));
        assert!(world.set_stats(a, after), "a build applies at once");
        let running = world.fighters[a].active_cast.unwrap();
        assert_eq!(running.total_ticks, expected);
        assert!(world.fighters[a].is_valid(world.fighters.len()));
        // A restored copy plays on just the same.
        let mut copy = restored(&world).expect("a running cast is valid");
        for _ in 0..expected {
            assert_eq!(world.step(&[]), copy.step(&[]));
            assert_eq!(world.state_hash(), copy.state_hash());
        }
        assert_eq!(world.fighters[a].active_cast, None);
    }

    // The lengths the rules can make, and no other.
    let mut arena = line(Class::Test, 1);
    cast(&mut arena, 0, "rift_bolt", 1);
    let valid = |arena: &mut Arena, total: u32| {
        let cast = arena.fighters[0].active_cast.as_mut().unwrap();
        cast.total_ticks = total;
        cast.remaining_ticks = 1;
        arena.fighters[0].is_valid(2)
    };
    assert!(valid(&mut arena, base) && valid(&mut arena, fastest));
    assert!(!valid(&mut arena, base + 1) && !valid(&mut arena, fastest - 1));
    let mut arena = line(Class::TestMelee, 1);
    cast(&mut arena, 0, "test_floodtide", 0);
    let length = spell("test_floodtide").spell().cast_ticks;
    assert!(valid(&mut arena, length));
    assert!(!valid(&mut arena, length - 1) && !valid(&mut arena, length + 1));
}

/// Checks that about `permille` of `hits` are critical strikes of `plain`
/// and the rest plain.
#[track_caller]
fn assert_crit_rate(hits: &[u32], plain: u32, permille: u32) {
    let crit = critical_damage(rules(), plain);
    assert!(crit > plain);
    assert!(hits.iter().all(|&hit| hit == plain || hit == crit));
    let crits = hits.iter().filter(|&&hit| hit == crit).count() as u32;
    let rate = crits * 1_000 / hits.len() as u32;
    assert!(
        rate.abs_diff(permille) <= 40,
        "{rate} permille, not about {permille}"
    );
}

#[test]
fn spells_strike_critically_as_often_as_the_build_says_and_replay_the_same() {
    let pulse = amount("pulse");
    for points in [budget() / 3, budget()] {
        let hits = volley(11, CRIT(points), 2_000);
        assert_crit_rate(&hits, pulse, CRIT(points).crit_permille(rules()));
        assert_eq!(hits, volley(11, CRIT(points), 2_000), "a replay");
        assert_ne!(hits, volley(12, CRIT(points), 2_000), "another seed");
    }
    // More points keep every critical strike fewer points had.
    let (few, many) = (volley(5, CRIT(5), 500), volley(5, CRIT(budget()), 500));
    assert!(few.iter().zip(&many).all(|(few, many)| few <= many));
}

#[test]
fn a_build_adds_to_the_global_chance_and_leaves_its_rolls() {
    let mut on = rules().clone();
    on.crit.enabled = true;
    let bolt = spell("rift_bolt");
    let crit = critical_damage(&on, 1_000);
    let struck = |rules: &crate::data::CombatRules, build: u32| -> Vec<bool> {
        (0..4_000)
            .map(|tick| {
                let (damage, critical) =
                    Rolls { seed: 3, tick }.damage(rules, 1_000, (0, 1), bolt, 0, build);
                assert_eq!(critical, damage == crit, "marked exactly when it is");
                critical
            })
            .collect()
    };
    // Alone it rolls exactly as it did before builds: the two-digit roll.
    let global = struck(&on, 0);
    let before: Vec<bool> = (0..4_000)
        .map(|tick| {
            let roll = Rolls { seed: 3, tick }.percent(0, 1, bolt, 0, 0);
            crate::formulas::crit_damage(&on, 1_000, on.crit.chance_percent, roll) == crit
        })
        .collect();
    assert_eq!(global, before);
    let both = struck(&on, 105);
    assert!(
        global
            .iter()
            .zip(&both)
            .all(|(global, both)| both >= global)
    );
    let rate = both.iter().filter(|&&crit| crit).count() as u32 * 1_000 / 4_000;
    assert!(
        rate.abs_diff(on.crit.chance_percent * 10 + 105) <= 30,
        "{rate}"
    );
    assert!(struck(rules(), 0).iter().all(|&crit| !crit), "off is off");
}

#[test]
fn swings_strike_critically_on_rolls_of_their_own() {
    let damage = class_kit(Class::TestMelee).auto_attack.unwrap().damage;
    let play = |seed: u64, stats: StatPoints| {
        let mut arena = line(Class::TestMelee, 1).with_seed(seed);
        arena.set_auto_attacks(true);
        assert!(arena.set_stats(0, stats));
        arena.fighters[0].engaged = crate::auto_attacks::on(1);
        (0..2_000)
            .flat_map(|_| {
                arena.fighters[0].swing_remaining = 0;
                arena.fighters[1].health = max_health(Class::TestMelee);
                hits(&arena.step(&[]), 0, 1)
            })
            .collect::<Vec<u32>>()
    };
    let hits = play(21, CRIT(budget()));
    assert_eq!(hits.len(), 2_000);
    assert_crit_rate(&hits, damage, CRIT(budget()).crit_permille(rules()));
    assert_eq!(hits, play(21, CRIT(budget())), "a replay");
    assert_ne!(hits, play(22, CRIT(budget())), "another seed");
    assert!(play(21, StatPoints::NONE).iter().all(|&hit| hit == damage));
    // No spell shares a swing's rolls.
    let critical = |tick, swing: bool| {
        let rolls = Rolls { seed: 21, tick };
        if swing {
            rolls.swing_damage(rules(), 1_000, 0, 1, 300)
        } else {
            rolls.damage(rules(), 1_000, (0, 1), spell("pulse"), 0, 300)
        }
        .1
    };
    assert!((0..200).any(|tick| critical(tick, true) != critical(tick, false)));
}

#[test]
fn a_critical_strike_is_marked_in_the_events_a_tick_sends() {
    let mut arena = line(Class::TestMelee, 1).with_seed(4);
    arena.set_auto_attacks(true);
    assert!(arena.set_stats(0, CRIT(budget())));
    arena.fighters[0].engaged = crate::auto_attacks::on(1);
    let swing = class_kit(Class::TestMelee).auto_attack.unwrap().damage;
    let mut marked = [0; 2];
    for _ in 0..300 {
        arena.fighters[0].swing_remaining = 0;
        arena.fighters[1].health = max_health(Class::TestMelee);
        for event in arena.step(&[]) {
            if let ArenaEvent::Hit {
                damage, critical, ..
            } = event
            {
                assert_eq!(critical, damage > swing);
                marked[usize::from(critical)] += 1;
            }
        }
    }
    assert!(marked[0] > 0 && marked[1] > 0, "{marked:?}");
}

#[test]
fn pulses_never_strike_critically_and_direct_heals_do() {
    let mut pulses = Vec::new();
    let mut heals = Vec::new();
    let mut arena = line(Class::TestMelee, 2).with_seed(9);
    assert!(arena.set_stats(0, CRIT(budget())));
    for _ in 0..200 {
        for actor in [1, 2] {
            arena.fighters[actor].auras = Auras::EMPTY;
            arena.fighters[actor].health = max_health(Class::TestMelee) / 2;
        }
        about_to_pulse(&mut arena, "test_venom", 0, 1);
        about_to_pulse(&mut arena, "test_renew", 0, 2);
        let events = arena.step(&[]);
        pulses.extend(hits(&events, 0, 1));
        heals.extend(events.iter().filter_map(|event| match *event {
            ArenaEvent::Healed {
                target: 2, amount, ..
            } => Some(amount),
            _ => None,
        }));
    }
    for ticks in [&pulses, &heals] {
        assert_eq!(ticks.len(), 200);
        assert!(ticks[0] > 0 && ticks.iter().all(|amount| amount == &ticks[0]));
    }
    // Direct heals do, on others and on the healer, marked for the log.
    let heals =
        |(class, key, healed): (Class, &str, usize), stats: StatPoints| -> Vec<(u32, bool)> {
            let mut arena = line(class, 2);
            let ticks = spell(key).spell().cast_ticks;
            (0..2_000)
                .flat_map(|index| {
                    // A new match before the clock runs out.
                    if index % 50 == 0 {
                        arena = line(class, 2).with_seed(9 + index);
                        assert!(arena.set_stats(0, stats));
                    }
                    arena.fighters[healed].health = 1;
                    let mut events = cast(&mut arena, 0, key, healed);
                    for _ in 0..ticks {
                        events.extend(arena.step(&[]));
                    }
                    events
                })
                .filter_map(|event| match event {
                    ArenaEvent::Healed {
                        amount,
                        critical,
                        target,
                        ..
                    } if target == healed => Some((amount, critical)),
                    _ => None,
                })
                .collect()
        };
    for healed in [
        (Class::TestMelee, "test_succor", 2),
        (Class::Test, "mend", 0),
    ] {
        let plain = heals(healed, StatPoints::NONE);
        assert!(!plain.is_empty());
        assert!(plain.iter().all(|heal| *heal == (plain[0].0, false)));
        let build = CRIT(budget());
        let struck = heals(healed, build);
        let amounts: Vec<u32> = struck.iter().map(|heal| heal.0).collect();
        assert_crit_rate(&amounts, plain[0].0, build.crit_permille(rules()));
        assert!(
            struck
                .iter()
                .all(|&(amount, critical)| critical == (amount > plain[0].0))
        );
    }
}

#[test]
fn defense_lessens_hits_swings_and_pulses_of_others_only() {
    let points = budget();
    // A hit.
    let mut arena = line(Class::TestMelee, 1);
    assert!(arena.set_stats(1, DEFENSE(points)));
    let pulse = amount("pulse");
    let left = after_defense(pulse, points);
    assert!(left < pulse);
    let health = arena.fighters[1].health;
    assert_eq!(hits(&cast(&mut arena, 0, "pulse", 1), 0, 1), [left]);
    assert_eq!(arena.fighters[1].health, health - left);
    // Its own blows are not lessened by it, nor by its target's lack of it.
    assert_eq!(hits(&cast(&mut arena, 1, "pulse", 0), 1, 0), [pulse]);
    // It comes after damage-taken modifiers.
    cast(&mut arena, 1, "test_antidote", 1);
    assert_eq!(
        hits(&cast(&mut arena, 0, "pulse", 1), 0, 1),
        [after_defense(pulse / 2, points)]
    );

    // A swing.
    let damage = class_kit(Class::TestMelee).auto_attack.unwrap().damage;
    let mut arena = line(Class::TestMelee, 1);
    arena.set_auto_attacks(true);
    assert!(arena.set_stats(1, DEFENSE(points)));
    arena.fighters[0].engaged = crate::auto_attacks::on(1);
    assert_eq!(
        hits(&arena.step(&[]), 0, 1),
        [after_defense(damage, points)]
    );

    // A pulse from an enemy, and one of its own.
    for (caster, points) in [(0, points), (1, 0)] {
        let pulse = |stats| {
            let mut arena = line(Class::TestMelee, 1);
            assert!(arena.set_stats(1, stats));
            about_to_pulse(&mut arena, "test_venom", caster, 1);
            dealt(&arena.step(&[]), caster, 1)
        };
        let whole = pulse(StatPoints::NONE);
        assert!(whole > 0);
        assert_eq!(pulse(DEFENSE(budget())), after_defense(whole, points));
    }
}

/// What `damage` becomes with every point in Ruin.
fn ruined(damage: u32) -> u32 {
    ruinous_damage(damage, RUIN(budget()).ruin_permille(rules()))
}

#[test]
fn ruin_raises_hits_swings_and_pulses_on_others_once_and_never_heals() {
    // A hit, before the target's defense; not on what others deal to it.
    let mut arena = line(Class::TestMelee, 1);
    assert!(arena.set_stats(0, RUIN(budget())));
    let pulse = amount("pulse");
    assert!(ruined(pulse) > pulse);
    assert_eq!(
        hits(&cast(&mut arena, 0, "pulse", 1), 0, 1),
        [ruined(pulse)]
    );
    assert_eq!(hits(&cast(&mut arena, 1, "pulse", 0), 1, 0), [pulse]);
    let mut arena = line(Class::TestMelee, 1);
    assert!(arena.set_stats(0, RUIN(budget())));
    assert!(arena.set_stats(1, DEFENSE(budget())));
    assert_eq!(
        hits(&cast(&mut arena, 0, "pulse", 1), 0, 1),
        [after_defense(ruined(pulse), budget())]
    );

    // A swing.
    let damage = class_kit(Class::TestMelee).auto_attack.unwrap().damage;
    let mut arena = line(Class::TestMelee, 1);
    arena.set_auto_attacks(true);
    assert!(arena.set_stats(0, RUIN(budget())));
    arena.fighters[0].engaged = crate::auto_attacks::on(1);
    assert_eq!(hits(&arena.step(&[]), 0, 1), [ruined(damage)]);

    // A pulse on an enemy, but not one of its own on itself.
    let pulse = |target: usize, stats| {
        let mut arena = line(Class::TestMelee, 1);
        assert!(arena.set_stats(0, stats));
        about_to_pulse(&mut arena, "test_venom", 0, target);
        dealt(&arena.step(&[]), 0, target)
    };
    for target in [0, 1] {
        let whole = pulse(target, StatPoints::NONE);
        assert!(whole > 0);
        let raised = if target == 0 { whole } else { ruined(whole) };
        assert_eq!(pulse(target, RUIN(budget())), raised);
    }

    // A heal.
    let healed = |stats| {
        let mut arena = line(Class::TestMelee, 2);
        assert!(arena.set_stats(0, stats));
        arena.fighters[2].health = 1;
        cast(&mut arena, 0, "test_succor", 2);
        arena.fighters[2].health
    };
    assert_eq!(healed(RUIN(budget())), healed(StatPoints::NONE));
}

#[test]
fn ruin_and_a_critical_strike_multiply() {
    let half = budget() / 2;
    let stats = StatPoints {
        crit: half,
        ruin: half,
        ..StatPoints::NONE
    };
    let mut arena = line(Class::Test, 1).with_seed(4);
    assert!(arena.set_stats(0, stats));
    let hit = ruinous_damage(amount("pulse"), stats.ruin_permille(rules()));
    let seen: std::collections::BTreeSet<u32> = (0..100)
        .flat_map(|_| {
            arena.fighters[1].health = max_health(Class::Test);
            hits(&cast(&mut arena, 0, "pulse", 1), 0, 1)
        })
        .collect();
    assert_eq!(seen, [hit, critical_damage(rules(), hit)].into());
}

#[test]
fn a_blow_that_links_move_or_share_is_raised_by_ruin_once() {
    for (link, on, team) in [("test_kinbond", 2, 2), ("test_communion", 0, 3)] {
        let parts = |stats| -> Vec<u32> {
            let mut arena = line(Class::TestMelee, team);
            assert!(arena.set_stats(1, stats));
            cast(&mut arena, 0, link, on);
            let events = cast(&mut arena, 1, "pulse", 2);
            (0..team).map(|ally| dealt(&events, 1, ally * 2)).collect()
        };
        let plain = parts(StatPoints::NONE);
        let raised = parts(RUIN(budget()));
        assert!(plain.iter().filter(|&&part| part > 0).count() > 1);
        for (plain, raised) in plain.into_iter().zip(raised) {
            // Rounding, of the whole or of a part, moves a few points.
            assert!(
                ruined(plain).abs_diff(raised) <= 3,
                "{link}: {plain} {raised}"
            );
        }
    }
}

#[test]
fn an_area_blow_meets_each_targets_own_defense() {
    let mut arena = line(Class::TestMelee, 2);
    assert!(arena.set_stats(3, DEFENSE(budget())));
    let burst = amount("test_burst");
    let events = cast(&mut arena, 0, "test_burst", 1);
    assert_eq!(hits(&events, 0, 1), [burst]);
    assert_eq!(hits(&events, 0, 3), [after_defense(burst, budget())]);
}

#[test]
fn a_critical_strike_is_defended_whole() {
    let mut arena = line(Class::Test, 1).with_seed(4);
    assert!(arena.set_stats(0, CRIT(budget())));
    assert!(arena.set_stats(1, DEFENSE(budget())));
    let pulse = amount("pulse");
    let seen: std::collections::BTreeSet<u32> = (0..100)
        .flat_map(|_| {
            arena.fighters[1].health = max_health(Class::Test);
            hits(&cast(&mut arena, 0, "pulse", 1), 0, 1)
        })
        .collect();
    let both = [pulse, critical_damage(rules(), pulse)].map(|hit| after_defense(hit, budget()));
    assert_eq!(seen, both.into());
}

#[test]
fn a_moved_part_meets_its_receivers_defense_once() {
    let points = budget();
    let pulse = amount("pulse");
    let bond = spell("test_kinbond")
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::Link { rules, .. } => rules.redirect,
            _ => None,
        })
        .map(|redirect| u32::from(redirect.percent))
        .expect("Test Kinbond redirects");
    let part = percent_of(pulse, bond);
    // The struck ally's defense leaves the caster's part alone, and the
    // caster's leaves the ally's.
    for (tough, struck, moved) in [
        (2, after_defense(pulse - part, points), part),
        (0, pulse - part, after_defense(part, points)),
    ] {
        let mut arena = line(Class::TestMelee, 2);
        assert!(arena.set_stats(tough, DEFENSE(points)));
        cast(&mut arena, 0, "test_kinbond", 2);
        let events = cast(&mut arena, 1, "pulse", 2);
        assert_eq!(dealt(&events, 1, 2), struck);
        assert_eq!(dealt(&events, 1, 0), moved);
    }
    // An even share: the blow splits whole, then each defends its own.
    let (each, left) = split(pulse, 3);
    let mut arena = line(Class::TestMelee, 3);
    for unit in [2, 4] {
        assert!(arena.set_stats(unit, DEFENSE(points)));
    }
    cast(&mut arena, 0, "test_communion", 0);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(dealt(&events, 1, 2), after_defense(each + left, points));
    assert_eq!(dealt(&events, 1, 4), after_defense(each, points));
    assert_eq!(dealt(&events, 1, 0), each);
}

#[test]
fn shields_absorb_what_defense_leaves() {
    let mut arena = line(Class::TestMelee, 1);
    assert!(arena.set_stats(1, DEFENSE(budget())));
    let strike = after_defense(spell("test_strike").spell().damage(), budget());
    cast(&mut arena, 1, "test_ward", 1);
    let ward = arena.fighters[1].auras.absorb_total();
    let events = cast(&mut arena, 0, "test_strike", 1);
    let absorbed: u32 = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Absorbed { amount, .. } => Some(amount),
            _ => None,
        })
        .sum();
    assert_eq!(absorbed, ward.min(strike));
    assert_eq!(dealt(&events, 0, 1), strike - absorbed);
}

#[test]
fn a_match_takes_builds_before_it_starts_and_practice_at_any_time() {
    let build = StatPoints::default_build();
    let over = StatPoints {
        cast_speed: budget(),
        crit: 1,
        defense: 0,
        ruin: 0,
    };
    let mut arena = line(Class::TestMelee, 1);
    assert!(!arena.set_stats(0, over) && !arena.set_practice_stats(0, over));
    assert!(!arena.set_stats(2, build) && !arena.set_practice_stats(2, build));
    assert_eq!(arena.fighters[0].stats, StatPoints::NONE);
    assert!(arena.set_stats(0, build));
    // A summon has none and gets none.
    let ghoul = Combatant {
        stats: build,
        ..Combatant::summoned(
            crate::spells::SummonId::named("test_ghoul").unwrap(),
            0,
            Class::TestMelee,
            (Position { x: 0, z: 0 }, 0),
            0,
        )
    };
    assert!(!ghoul.is_valid(3));
    assert!(
        Combatant {
            stats: StatPoints::NONE,
            ..ghoul.clone()
        }
        .is_valid(3)
    );
    let mut crowded = line(Class::TestMelee, 1);
    crowded.fighters.push(ghoul);
    assert!(!crowded.set_stats(2, build) && !crowded.set_practice_stats(2, build));
    // Once the first tick has run a match keeps its builds...
    arena.step(&[]);
    assert!(!arena.set_stats(0, StatPoints::NONE));
    assert_eq!(arena.fighters[0].stats, build);
    // ... and local practice does not.
    assert!(arena.set_practice_stats(0, DEFENSE(1)));
    assert_eq!(arena.fighters[0].stats, DEFENSE(1));
    // A build over the budget is no state of the rules.
    arena.fighters[0].stats = over;
    assert!(!arena.fighters[0].is_valid(2));
}

#[test]
fn a_hub_player_keeps_their_build_until_they_go_or_change_class() {
    let build = StatPoints::default_build();
    let mut world = Arena::hub();
    let posts = world.slots().len();
    let a = world.join().unwrap();
    assert!(!world.set_stats(posts + 5, build), "no such slot");
    for post in (0..world.slots().len()).filter(|&slot| slot != a) {
        assert!(!world.set_stats(post, build), "a practice post");
    }
    world.step(&[]);
    assert!(world.set_stats(a, build), "at any time");

    // They stand up again with it.
    world.fighters[a].health = 0;
    world.slots[a].respawn_at = Some(world.tick());
    world.step(&[]);
    assert!(world.fighters[a].health > 0);
    assert_eq!(world.fighters[a].stats, build);

    // A post with points is no hub world.
    let post = (0..world.slots().len()).find(|&slot| slot != a).unwrap();
    let roster = |world: &Arena| valid_hub_roster(world.slots(), world.fighters(), world.next_id());
    assert!(roster(&world));
    world.fighters[post].stats = build;
    assert!(!roster(&world));
    world.fighters[post].stats = StatPoints::NONE;

    // A new class starts without: its build is the caller's to set.
    assert!(world.change_class(a, Class::Gladiator).is_some());
    assert_eq!(world.fighters[a].stats, StatPoints::NONE);
    // Nobody inherits a leaver's.
    assert!(world.set_stats(a, build));
    assert!(world.leave(a).is_some());
    assert!(!world.set_stats(a, build), "a vacant slot");
    assert_eq!(world.join(), Some(a));
    assert_eq!(world.fighters[a].stats, StatPoints::NONE);
}

#[test]
fn builds_are_hashed_and_restored() {
    let hash = |stats| {
        let mut arena = line(Class::Test, 1);
        assert!(arena.set_stats(0, stats));
        arena.state_hash()
    };
    let hashes: std::collections::BTreeSet<u64> =
        [StatPoints::NONE, CAST_SPEED(1), CRIT(1), DEFENSE(1)]
            .map(hash)
            .into();
    assert_eq!(hashes.len(), 4);

    // A restored match with a hastened cast under way plays on the same.
    let mut arena = line(Class::Test, 1).with_seed(6);
    for actor in [0, 1] {
        assert!(arena.set_stats(actor, StatPoints::default_build()));
    }
    cast(&mut arena, 0, "rift_bolt", 1);
    let mut copy = Arena::restore(fixture(), arena.tick(), arena.fighters().to_vec(), None)
        .expect("a hastened cast is valid")
        .with_seed(6);
    copy.set_auto_attacks(false);
    for _ in 0..spell("rift_bolt").spell().cast_ticks {
        assert_eq!(arena.step(&[]), copy.step(&[]));
        assert_eq!(arena.state_hash(), copy.state_hash());
    }
    assert!(arena.fighters[1].health < max_health(Class::Test));
}
