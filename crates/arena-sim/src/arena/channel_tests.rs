//! Channels and casting while moving in matches (ADR 0115, matrix rows
//! M59 and M23's moving part): pulses spread evenly over a channel, the
//! last as it ends; costs, cooldown and GCD paid as it starts; its
//! `on_complete` only after a full run; ending it by cancelling, moving,
//! another cast, an interrupt (which locks its school), a stun or death;
//! walking at the channel's speed; areas that follow the caster or stay
//! where it began; procs on each pulse; a timed cast that walking does not
//! stop; and determinism, hashing and restore mid-channel. The melee
//! fixture's slice 1.13b spells are the subjects; amounts come from the
//! data.

use super::*;
use crate::map::fixture;

/// A 2v2 of the melee fixture in a line 1.2 m apart (even actors one team,
/// odd the other), auto attacks off.
fn fixture_match() -> Arena {
    let mut arena = Arena::seated(fixture(), &[Class::TestMelee; 4]).unwrap();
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

fn channel(key: &str) -> &'static crate::spells::Channel {
    spell(key).spell().channel.as_ref().expect("a channel")
}

/// The first amount of `key`'s first effect, from the data.
fn amount(key: &str) -> u32 {
    match spell(key).spell().effects[0] {
        SpellEffect::Damage { amount, .. } | SpellEffect::Heal { amount, .. } => amount,
        ref other => panic!("{key}: {other:?}"),
    }
}

/// Casts with the GCD and the cooldown cleared; it must not be refused.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    arena.fighters[actor].gcd_remaining = 0;
    arena.fighters[actor].cooldowns[spell(key).index()] = 0;
    let events = arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }]);
    assert_eq!(rejection(&events), None, "{key}: {events:?}");
    events
}

fn rejection(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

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

fn heals(events: &[ArenaEvent], target: usize) -> Vec<u32> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                target: to, amount, ..
            } if to == target => Some(amount),
            _ => None,
        })
        .collect()
}

fn ended(events: &[ArenaEvent], actor: usize) -> Option<InterruptReason> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::CastInterrupted {
            actor: who, reason, ..
        } if who == actor => Some(reason),
        _ => None,
    })
}

fn completed(events: &[ArenaEvent], actor: usize, key: &str) -> bool {
    events.iter().any(|event| {
        matches!(*event, ArenaEvent::CastCompleted { actor: who, spell: s, .. }
            if who == actor && s == spell(key))
    })
}

/// The ticks, counted from the cast, on which `actor` strikes `target`.
fn pulse_ticks(log: &[(u32, ArenaEvent)], actor: usize, target: usize) -> Vec<u32> {
    log.iter()
        .filter(|(_, event)| {
            matches!(*event, ArenaEvent::Hit { actor: by, target: to, .. } if by == actor && to == target)
        })
        .map(|(tick, _)| *tick)
        .collect()
}

/// Steps `ticks` times with `commands` each tick, tagging events with the
/// tick number from 1.
fn run(arena: &mut Arena, ticks: u32, commands: &[ArenaCommand]) -> Vec<(u32, ArenaEvent)> {
    (1..=ticks)
        .flat_map(|tick| {
            arena
                .step(commands)
                .into_iter()
                .map(move |event| (tick, event))
        })
        .collect()
}

fn events(log: &[(u32, ArenaEvent)]) -> Vec<ArenaEvent> {
    log.iter().map(|(_, event)| *event).collect()
}

const AWAY: ArenaCommand = ArenaCommand::Move {
    actor: 0,
    x: 0,
    z: -1_000,
};

#[test]
fn a_channel_pays_as_it_starts_and_pulses_evenly_to_its_end() {
    let mut arena = fixture_match();
    let key = "test_millwheel";
    let cost = spell(key).spell().resource_costs[0].amount;
    arena.fighters[0].set_resource(Resource::Momentum, cost);
    cast(&mut arena, 0, "test_pin", 3);
    let started = cast(&mut arena, 0, key, 1);
    let total = spell(key).spell().cast_ticks;
    assert!(started.contains(&ArenaEvent::CastStarted {
        actor: 0,
        spell: spell(key),
        target: Some(1),
        duration_ticks: total,
    }));
    // Paid, cooling down and on the GCD at once; nothing struck yet.
    let fighter = &arena.fighters[0];
    assert_eq!(fighter.resource(Resource::Momentum), 0);
    // (The tick it started already counted one off.)
    assert_eq!(
        fighter.cooldown_remaining(spell(key)),
        spell(key).spell().cooldown_ticks - 1
    );
    assert!(fighter.gcd_remaining > 0);
    assert!(hits(&started, 0, 1).is_empty());
    // The pulses: evenly over the channel, the last on its final tick, on
    // the target and the other enemy within reach (3.6 m away, marked
    // with the caster's Test Pin before the channel began).
    let log = run(&mut arena, total, &[]);
    let rules = channel(key);
    let expected: Vec<u32> = (1..=total)
        .filter(|&elapsed| rules.pulses_at(total - elapsed, total))
        .collect();
    assert_eq!(expected.len() as u32, rules.pulses);
    assert_eq!(expected.last(), Some(&total));
    assert_eq!(pulse_ticks(&log, 0, 1), expected);
    assert_eq!(pulse_ticks(&log, 0, 3), expected);
    assert!(
        hits(&events(&log), 0, 1)
            .iter()
            .all(|&damage| damage == amount(key))
    );
    // It completes on its last tick, and no one is hit after.
    assert!(log.iter().any(|(tick, event)| *tick == total
        && matches!(*event, ArenaEvent::CastCompleted { actor: 0, spell: s, target: Some(1) } if s == spell(key))));
    assert!(arena.fighters[0].active_cast.is_none());
    assert!(hits(&arena.step(&[]), 0, 1).is_empty());
    // Its start condition: the target within its range.
    arena.fighters[0].set_resource(Resource::Momentum, cost);
    arena.fighters[1].position.z += 10_000;
    arena.fighters[0].cooldowns[spell(key).index()] = 0;
    arena.fighters[0].gcd_remaining = 0;
    let refused = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: spell(key),
        target: Some(1),
    }]);
    assert_eq!(rejection(&refused), Some(Rejection::OutOfRange));
}

#[test]
fn a_moving_channel_slows_its_walk_and_its_pulses_follow_the_caster() {
    let mut arena = fixture_match();
    let key = "test_millwheel";
    arena.fighters[0].set_resource(Resource::Momentum, 100);
    cast(&mut arena, 0, key, 1);
    // Unit 0 walks sideways away from its target beside its ally 2, which
    // walks the same way unslowed.
    let from = (arena.fighters[0].position, arena.fighters[2].position);
    let total = spell(key).spell().cast_ticks;
    let walk = [
        ArenaCommand::Move {
            actor: 0,
            x: -1_000,
            z: 0,
        },
        ArenaCommand::Move {
            actor: 2,
            x: -1_000,
            z: 0,
        },
    ];
    let log = run(&mut arena, 10, &walk);
    assert_eq!(ended(&events(&log), 0), None, "walking keeps it");
    let slowed = from.0.x - arena.fighters[0].position.x;
    let free = from.1.x - arena.fighters[2].position.x;
    assert!(slowed > 0 && free > 0);
    let percent = i32::try_from(channel(key).move_percent).unwrap();
    assert_eq!(
        slowed,
        10 * (free / 10 * percent / 100),
        "{slowed} of {free}"
    );
    // It stands until the first pulse, then walks on out of reach.
    let first = (1..=total)
        .find(|&elapsed| channel(key).pulses_at(total - elapsed, total))
        .unwrap();
    let stand = run(&mut arena, first - 10, &[]);
    let rest = run(&mut arena, total - first, &walk);
    let log: Vec<(u32, ArenaEvent)> = log.into_iter().chain(stand).chain(rest).collect();
    // The first pulse strikes the target where the caster stood near it;
    // once the caster has walked out of reach the pulses miss it.
    let struck = pulse_ticks(&log, 0, 1);
    assert!(!struck.is_empty(), "the first pulse lands");
    assert!(
        (struck.len() as u32) < channel(key).pulses,
        "later pulses follow the caster away: {struck:?}"
    );
    assert!(completed(&events(&log), 0, key));
    // Its speed is back once it ends.
    let at = arena.fighters[0].position.x;
    arena.step(&walk);
    assert_eq!(at - arena.fighters[0].position.x, free / 10);
}

#[test]
fn pulses_that_do_not_follow_stay_where_the_channel_began() {
    let mut arena = fixture_match();
    let key = "test_wake";
    let start = arena.fighters[0].position;
    cast(&mut arena, 0, key, 0);
    // The cast keeps where it began as its point.
    assert_eq!(arena.fighters[0].active_cast.unwrap().point, Some(start));
    let total = spell(key).spell().cast_ticks;
    let log = run(&mut arena, total, &[AWAY]);
    assert!(completed(&events(&log), 0, key));
    // Far from where it began, it still strikes enemy 1 there each pulse.
    assert!(start.distance_squared(arena.fighters[0].position) > 5_000_i64.pow(2));
    assert_eq!(
        pulse_ticks(&log, 0, 1).len() as u32,
        channel(key).pulses,
        "every pulse at the start"
    );
    // A fixed channel without its point is refused on restore.
    let mut arena = fixture_match();
    cast(&mut arena, 0, key, 0);
    let mut fighters = arena.fighters.clone();
    fighters[0].active_cast.as_mut().unwrap().point = None;
    assert!(Arena::restore(fixture(), arena.tick, fighters, None).is_none());
}

#[test]
fn only_a_full_run_completes_and_ending_early_keeps_what_it_paid() {
    let key = "test_floodtide";
    let total = spell(key).spell().cast_ticks;
    let venom = spell("test_venom");
    let poisoned = |arena: &Arena, actor: usize| {
        arena.fighters[actor]
            .auras
            .iter()
            .any(|aura| aura.spell == venom)
    };
    let setup = || {
        let mut arena = fixture_match();
        cast(&mut arena, 1, "test_venom", 0);
        cast(&mut arena, 1, "test_venom", 2);
        for actor in [0, 2] {
            arena.fighters[actor].health = 20_000;
        }
        arena
    };
    // A full run: eight pulses heal the caster and its ally, then one
    // harmful effect comes off each and the completion's Energy lands.
    let mut arena = setup();
    cast(&mut arena, 0, key, 0);
    let log = run(&mut arena, total, &[]);
    let all = events(&log);
    let pulses = channel(key).pulses as usize;
    assert_eq!(heals(&all, 0).len(), pulses);
    assert_eq!(heals(&all, 2).len(), pulses);
    assert!(heals(&all, 2).iter().all(|&heal| heal >= amount(key)));
    assert!(completed(&all, 0, key));
    assert!(!poisoned(&arena, 0) && !poisoned(&arena, 2), "cleansed");
    assert!(all.iter().any(|event| matches!(
        *event,
        ArenaEvent::Dispelled {
            actor: 0,
            target: 2,
            ..
        }
    )));
    assert!(
        arena.fighters[0].resource(Resource::Energy) > 0,
        "the completion's gain"
    );
    // Cancelled halfway: the pulses so far landed, no cleanse, no gain;
    // the cooldown and the GCD it started keep running.
    let mut arena = setup();
    cast(&mut arena, 0, key, 0);
    let half = run(&mut arena, total / 2, &[]);
    let cancelled = arena.step(&[ArenaCommand::CancelCast { actor: 0 }]);
    assert_eq!(ended(&cancelled, 0), Some(InterruptReason::Cancelled));
    assert_eq!(heals(&events(&half), 2).len(), pulses / 2);
    assert!(poisoned(&arena, 0) && poisoned(&arena, 2));
    assert_eq!(arena.fighters[0].resource(Resource::Energy), 0);
    assert!(arena.fighters[0].cooldown_remaining(spell(key)) > 0);
    let rest = run(&mut arena, total, &[]);
    assert!(heals(&events(&rest), 2).is_empty() && !completed(&events(&rest), 0, key));
    // It must stand still: walking ends it.
    let mut arena = setup();
    cast(&mut arena, 0, key, 0);
    let gcd = arena.fighters[0].gcd_remaining;
    let moved = arena.step(&[AWAY]);
    assert_eq!(ended(&moved, 0), Some(InterruptReason::Moved));
    assert_eq!(arena.fighters[0].gcd_remaining, gcd - 1, "the GCD is kept");
}

#[test]
fn interrupts_lock_a_channels_school_and_controls_and_death_end_it() {
    let key = "test_floodtide";
    let school = spell(key).spell().school.expect("a school");
    assert!(lockable(arena_kit_of(Class::TestMelee), school));
    // Quell: interrupted, its school locked.
    let mut arena = fixture_match();
    cast(&mut arena, 0, key, 0);
    run(&mut arena, 5, &[]);
    let quelled = cast(&mut arena, 1, "quell", 0);
    assert_eq!(ended(&quelled, 0), Some(InterruptReason::Interrupted));
    assert!(arena.fighters[0].lockouts.against(spell(key).spell()) > 0);
    assert!(arena.fighters[0].active_cast.is_none());
    // A stun ends it.
    let mut arena = fixture_match();
    cast(&mut arena, 0, key, 0);
    run(&mut arena, 5, &[]);
    let mut stunned = cast(&mut arena, 1, "test_bash", 0);
    stunned.extend(arena.step(&[]));
    assert_eq!(ended(&stunned, 0), Some(InterruptReason::Stunned));
    // Its caster's death ends it.
    let mut arena = fixture_match();
    cast(&mut arena, 0, key, 0);
    arena.fighters[0].health = 1;
    let killed = cast(&mut arena, 1, "test_burst", 0);
    assert_eq!(ended(&killed, 0), Some(InterruptReason::CasterDead));
}

fn arena_kit_of(class: Class) -> &'static [SpellId] {
    &class_kit(class).spells
}

#[test]
fn another_cast_ends_a_channel_unless_it_is_refused_or_in_its_last_buffer() {
    let key = "test_millwheel";
    let start = |arena: &mut Arena| {
        arena.fighters[0].set_resource(Resource::Momentum, 100);
        cast(arena, 0, key, 1);
        let gcd = arena.fighters[0].gcd_remaining;
        run(arena, gcd, &[]);
    };
    // A cast that can go ends it.
    let mut arena = fixture_match();
    start(&mut arena);
    let pressed = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: spell("test_draught"),
        target: Some(0),
    }]);
    assert_eq!(ended(&pressed, 0), Some(InterruptReason::Cancelled));
    assert!(pressed.iter().any(|event| matches!(*event,
        ArenaEvent::CastStarted { actor: 0, spell: s, .. } if s == spell("test_draught"))));
    // One that cannot (the channel's own cooldown) leaves it running.
    let mut arena = fixture_match();
    start(&mut arena);
    let refused = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: spell(key),
        target: Some(1),
    }]);
    assert_eq!(rejection(&refused), Some(Rejection::Cooldown));
    assert_eq!(ended(&refused, 0), None);
    assert!(arena.fighters[0].active_cast.is_some());
    // In its last cast buffer a press is held until it completes, and
    // then fires.
    let mut arena = fixture_match();
    start(&mut arena);
    let buffer = max_cast_buffer_ticks();
    let left = arena.fighters[0].active_cast.unwrap().remaining_ticks;
    run(&mut arena, left - u32::from(buffer), &[]);
    let mut inputs = [ActorInput::default(); 4];
    inputs[0].action = Some(CastAction::Cast {
        spell: spell("test_draught"),
        target: Some(0),
    });
    inputs[0].cast_buffer_ticks = buffer;
    let held = arena.advance(&inputs);
    assert_eq!(ended(&held, 0), None);
    assert!(arena.fighters[0].buffered_cast.is_some());
    let log = run(&mut arena, u32::from(buffer), &[]);
    let all = events(&log);
    assert!(completed(&all, 0, key), "the channel ran its full length");
    assert!(all.iter().any(|event| matches!(*event,
        ArenaEvent::CastStarted { actor: 0, spell: s, .. } if s == spell("test_draught"))));
}

#[test]
fn a_timed_cast_cast_while_moving_completes_on_the_move_and_instants_always_do() {
    let mut arena = fixture_match();
    arena.fighters[0].health = 20_000;
    let key = "test_draught";
    assert!(spell(key).spell().cast_ticks > 0 && spell(key).spell().can_cast_while_moving);
    arena.fighters[0].gcd_remaining = 0;
    let started = arena.step(&[
        AWAY,
        ArenaCommand::Cast {
            actor: 0,
            spell: spell(key),
            target: Some(0),
        },
    ]);
    assert_eq!(rejection(&started), None, "started while walking");
    let log = run(&mut arena, spell(key).spell().cast_ticks, &[AWAY]);
    let all = events(&log);
    assert_eq!(ended(&all, 0), None);
    assert!(completed(&all, 0, key));
    assert_eq!(heals(&all, 0).len(), 1);
    assert!(heals(&all, 0)[0] >= amount(key));
    // An instant needs no flag: the sap says false and still goes.
    let sap = spell("test_melee_sap").spell();
    assert!(sap.cast_ticks == 0 && !sap.can_cast_while_moving);
    arena.fighters[0].gcd_remaining = 0;
    arena.fighters[0].position = Position {
        x: 45_000,
        z: -30_000,
    };
    arena.fighters[1].position = Position {
        x: 45_000,
        z: -29_000,
    };
    let sapped = arena.step(&[
        ArenaCommand::Move {
            actor: 0,
            x: 1_000,
            z: 0,
        },
        ArenaCommand::Cast {
            actor: 0,
            spell: spell("test_melee_sap"),
            target: Some(1),
        },
    ]);
    assert_eq!(rejection(&sapped), None, "{sapped:?}");
}

#[test]
fn procs_fire_on_each_pulse() {
    let mut arena = fixture_match();
    arena.fighters[2].health = 10_000;
    arena.fighters[0].set_resource(Resource::Momentum, 100);
    cast(&mut arena, 0, "test_bell", 0);
    cast(&mut arena, 0, "test_millwheel", 1);
    let shield = |arena: &Arena| {
        arena.fighters[2]
            .auras
            .iter()
            .filter(|aura| aura.spell == spell("test_reflexes") && aura.is_shield())
            .map(|aura| aura.amount)
            .sum::<u32>()
    };
    let total = spell("test_millwheel").spell().cast_ticks;
    let rules = channel("test_millwheel");
    let mut grown = Vec::new();
    for elapsed in 1..=total {
        let before = shield(&arena);
        arena.step(&[]);
        if rules.pulses_at(total - elapsed, total) {
            grown.push(shield(&arena) > before);
        }
    }
    assert_eq!(grown.len() as u32, rules.pulses);
    // Every pulse's blows shield the hurt ally until its cap.
    assert!(grown[0] && grown[1], "{grown:?}");
}

#[test]
fn channels_are_deterministic_hashed_and_restored_mid_way() {
    let script = |arena: &mut Arena| {
        arena.fighters[0].set_resource(Resource::Momentum, 100);
        cast(arena, 0, "test_millwheel", 1);
        cast(arena, 2, "test_wake", 2);
        run(arena, 20, &[AWAY]);
    };
    let mut first = fixture_match();
    let mut second = fixture_match();
    script(&mut first);
    script(&mut second);
    assert_eq!(first.state_hash(), second.state_hash());
    // Mid-channel the cast is hashed: another moment differs.
    let mut later = first.clone();
    later.fighters[0]
        .active_cast
        .as_mut()
        .unwrap()
        .remaining_ticks -= 1;
    assert_ne!(first.state_hash(), later.state_hash());
    // Restored mid-way, it runs on exactly as the original.
    let mut restored = Arena::restore(fixture(), first.tick, first.fighters.clone(), None).unwrap();
    restored.set_auto_attacks(false);
    restored.position_history.push(&restored.fighters);
    let total = spell("test_millwheel").spell().cast_ticks;
    let original = run(&mut first, total, &[AWAY]);
    let again = run(&mut restored, total, &[AWAY]);
    assert_eq!(events(&original), events(&again));
    assert_eq!(first.state_hash(), restored.state_hash());
}

#[test]
fn a_replay_only_counts_a_channel_down() {
    let mut arena = fixture_match();
    arena.fighters[0].set_resource(Resource::Momentum, 100);
    cast(&mut arena, 0, "test_millwheel", 1);
    let mut replay = arena.clone();
    replay.set_replaying(true);
    let total = spell("test_millwheel").spell().cast_ticks;
    let log = run(&mut replay, total, &[AWAY]);
    // Slowed as on the server, but never pulsing or completing.
    assert!(events(&log).iter().all(|event| !matches!(
        event,
        ArenaEvent::Hit { .. } | ArenaEvent::CastCompleted { .. }
    )));
    assert!(replay.fighters[0].active_cast.is_none());
    let walked = run(&mut arena, total, &[AWAY]);
    assert!(completed(&events(&walked), 0, "test_millwheel"));
    assert_eq!(replay.fighters[0].position, arena.fighters[0].position);
}

/// Millwheel's blows of `actor` on `target`.
fn struck(events: &[ArenaEvent], target: usize) -> u32 {
    let count = events
        .iter()
        .filter(|event| {
            matches!(**event, ArenaEvent::Hit { actor: 0, target: to, source: Source::Spell(s), .. }
                if to == target && s == spell("test_millwheel"))
        })
        .count();
    u32::try_from(count).unwrap()
}

/// ADR 0115: Millwheel's area reaches its target and only enemies bearing
/// the caster's marks (`IsCastTarget` in an `Any` filter), and its target
/// comes first, so nearer marked enemies never push it out of the cap.
#[test]
fn millwheel_strikes_its_target_and_marked_enemies_the_target_first() {
    let key = "test_millwheel";
    let total = spell(key).spell().cast_ticks;
    let pulses = channel(key).pulses;
    // Enemy 3 stands within 4 m unmarked: only the target is struck.
    let mut arena = fixture_match();
    arena.fighters[0].set_resource(Resource::Momentum, 100);
    let mut log = cast(&mut arena, 0, key, 1);
    log.extend(events(&run(&mut arena, total, &[])));
    assert!(completed(&log, 0, key));
    assert_eq!((struck(&log, 1), struck(&log, 3)), (pulses, 0));
    // Marked with the caster's Test Venom, it is struck too.
    let mut arena = fixture_match();
    arena.fighters[0].set_resource(Resource::Momentum, 100);
    cast(&mut arena, 0, "test_venom", 3);
    let mut log = cast(&mut arena, 0, key, 1);
    log.extend(events(&run(&mut arena, total, &[])));
    assert_eq!((struck(&log, 1), struck(&log, 3)), (pulses, pulses));
    // In a 3v3 with a summon, three marked enemies stand nearer than the
    // target: the target keeps its place, two of them take the rest.
    let mut arena = Arena::seated(fixture(), &[Class::TestMelee; 6]).unwrap();
    arena.set_auto_attacks(false);
    cast(&mut arena, 3, "test_raise", 3);
    let ghoul = (0..arena.fighters.len())
        .find(|&unit| {
            arena.fighters[unit]
                .unit
                .is_some_and(|unit| unit.owner == 3)
        })
        .expect("a ghoul");
    let places = [
        (0, 45_000, -30_000),
        (1, 45_000, -29_000),
        (2, 45_000, -34_000),
        (3, 46_000, -30_000),
        (4, 44_000, -34_000),
        (5, 45_000, -26_800),
        (ghoul, 44_000, -30_000),
    ];
    for (unit, x, z) in places {
        arena.fighters[unit].position = Position { x, z };
    }
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
    arena.fighters[0].set_resource(Resource::Momentum, 100);
    arena.fighters[0].set_resource(Resource::Mana, 100);
    for marked in [1, 3, ghoul] {
        cast(&mut arena, 0, "test_pin", marked);
    }
    let mut log = cast(&mut arena, 0, key, 5);
    log.extend(events(&run(&mut arena, total, &[])));
    assert!(completed(&log, 0, key));
    assert_eq!(struck(&log, 5), pulses, "the target keeps its place");
    assert_eq!(
        struck(&log, 1) + struck(&log, 3) + struck(&log, ghoul),
        2 * pulses,
        "two marked enemies take the rest of the cap"
    );
}

/// ADR 0115: a press ends a channel only if the real cast path, lag
/// compensation and all, accepts it. A spell whose target has just stepped
/// out of range goes off with the rewound view (the target was beside the
/// caster a few ticks ago) and ends the channel; without rewinding it is
/// refused, and the channel runs on.
#[test]
fn a_press_ends_a_channel_only_if_the_lag_compensated_path_accepts_it() {
    let key = "test_floodtide";
    let press = |rewind_ticks: u8| {
        let mut arena = fixture_match();
        cast(&mut arena, 0, key, 0);
        let gcd = arena.fighters[0].gcd_remaining;
        run(&mut arena, gcd, &[]);
        // Enemy 1 stood beside the caster until now, and is 6 m away.
        arena.fighters[1].position.z += 6_000;
        let mut inputs = [ActorInput::default(); 4];
        inputs[0].action = Some(CastAction::Cast {
            spell: spell("test_melee_sap"),
            target: Some(1),
        });
        inputs[0].rewind_ticks = rewind_ticks;
        let events = arena.advance(&inputs);
        (events, arena.fighters[0].active_cast.is_some())
    };
    let (accepted, running) = press(3);
    assert_eq!(rejection(&accepted), None, "{accepted:?}");
    assert_eq!(ended(&accepted, 0), Some(InterruptReason::Cancelled));
    assert!(!running);
    let (refused, running) = press(0);
    assert_eq!(rejection(&refused), Some(Rejection::OutOfRange));
    assert_eq!(ended(&refused, 0), None);
    assert!(running, "the channel runs on");
}

/// ADR 0115: a channel's pulses pick their units through its area, so it
/// runs on when its target dies or slips into stealth.
#[test]
fn a_channel_runs_on_when_its_target_dies_or_slips_into_stealth() {
    let key = "test_millwheel";
    let total = spell(key).spell().cast_ticks;
    // The target dies to an ally's blow after the channel starts.
    let mut arena = fixture_match();
    arena.fighters[0].set_resource(Resource::Momentum, 100);
    cast(&mut arena, 0, key, 1);
    arena.fighters[1].health = 1;
    let mut log = cast(&mut arena, 2, "test_burst", 1);
    assert_eq!(arena.fighters[1].health, 0);
    log.extend(events(&run(&mut arena, total, &[])));
    assert_eq!(ended(&log, 0), None, "{log:?}");
    assert!(completed(&log, 0, key));
    // The target stealths after the channel starts.
    let mut arena = fixture_match();
    arena.fighters[0].set_resource(Resource::Momentum, 100);
    cast(&mut arena, 0, key, 1);
    let mut log = cast(&mut arena, 1, "test_veil", 1);
    assert!(crate::stealth::is_stealthed(&arena.fighters[1].auras));
    log.extend(events(&run(&mut arena, total, &[])));
    assert_eq!(ended(&log, 0), None, "{log:?}");
    assert!(completed(&log, 0, key));
}
