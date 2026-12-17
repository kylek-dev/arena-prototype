//! Behavioural tests for melee auto attacks (slice 1.2, ADR 0099). Every
//! roster melee class waits for its kit (`playable = false`), so these seat
//! the `test_melee` fixture class, and put a Gladiator (two-handed) in a
//! seat by hand where its weapon is wanted. Expected numbers come from the
//! data, so retuning keeps them true.

use super::*;
use crate::auto_attacks::AutoAttack;
use crate::data::{CombatData, Weapon};
use crate::map::Pillar;
use crate::map::fixture;
use crate::spells::{Control, max_resource};

fn reach() -> i32 {
    CombatData::embedded().rules().melee_reach_mm as i32
}

fn attack_of(class: Class) -> AutoAttack {
    class_kit(class)
        .auto_attack
        .unwrap_or_else(|| panic!("{class:?} has a weapon"))
}

/// A 1v1: actor 0 plays `class` (seated by hand when no seat may play it
/// yet), actor 1 the default test class, `spacing` apart along +X.
fn duel(class: Class, spacing: i32) -> Arena {
    let mut arena = Arena::seated(fixture(), &[Class::TestMelee, Class::DEFAULT]).unwrap();
    arena.fighters[0] = Combatant::of_class(class, Position { x: 0, z: 0 }, 0);
    arena.fighters[1].position = Position { x: spacing, z: 0 };
    arena
}

/// Every auto attack hit in `events`: (attacker, target, damage).
fn swings(events: &[ArenaEvent]) -> Vec<(usize, usize, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                source: Source::AutoAttack,
            } => Some((actor, target, damage)),
            _ => None,
        })
        .collect()
}

/// Steps `ticks` idle ticks; the ticks (from the first, 0) on which actor
/// 0 swung, and every event.
fn swing_ticks(arena: &mut Arena, ticks: u32) -> (Vec<u32>, Vec<ArenaEvent>) {
    let mut at = Vec::new();
    let mut all = Vec::new();
    for tick in 0..ticks {
        let events = arena.step(&[]);
        if swings(&events).iter().any(|&(actor, ..)| actor == 0) {
            at.push(tick);
        }
        all.extend(events);
    }
    (at, all)
}

/// The two weapons of TEMPLATE.md "Auto attacks", each on its own cadence:
/// the first swing the tick an enemy is in reach, then one every swing
/// time, each for the data's damage, at one target only.
#[test]
fn each_weapon_swings_on_its_own_cadence_for_its_damage() {
    for (class, weapon) in [
        (Class::Gladiator, Weapon::TwoHanded),
        (Class::TestMelee, Weapon::OneHanded),
    ] {
        let attack = attack_of(class);
        assert_eq!(attack.weapon, weapon);
        let file = CombatData::embedded().class_of(class).unwrap();
        assert_eq!(
            attack.swing_ticks,
            crate::data::ticks(file.auto_attack.swing_ms.unwrap())
        );
        let mut arena = duel(class, reach());
        let health = arena.fighters[1].health;
        let s = attack.swing_ticks;
        let (at, events) = swing_ticks(&mut arena, 3 * s + 1);
        assert_eq!(at, [0, s, 2 * s, 3 * s], "{class:?}");
        assert!(
            swings(&events)
                .iter()
                .all(|&hit| hit == (0, 1, attack.damage)),
            "{class:?}"
        );
        assert_eq!(arena.fighters[1].health, health - 4 * attack.damage);
        // The timer restarted on the last swing and has counted down since.
        assert_eq!(arena.fighters[0].swing_remaining, s - 1);
    }
}

/// Casters and healers have no weapon and never swing (ADR 0091).
#[test]
fn classes_without_a_weapon_never_swing() {
    for class in [Class::Test, Class::PlagueDoctor, Class::Necromancer] {
        assert_eq!(class_kit(class).auto_attack, None, "{class:?}");
    }
    let mut arena = Arena::practice(fixture(), 1).unwrap();
    arena.fighters[1].position = Position {
        x: arena.fighters[0].position.x + 500,
        z: arena.fighters[0].position.z,
    };
    let (_, events) = swing_ticks(&mut arena, 90);
    assert!(swings(&events).is_empty());
}

/// Each swing grants its class's per-swing resource (`OnSwing`), capped.
#[test]
fn swings_build_the_per_swing_resource() {
    let kit = class_kit(Class::TestMelee);
    let (slot, energy) = kit
        .resources
        .iter()
        .enumerate()
        .find(|(_, resource)| resource.on_swing > 0)
        .expect("the fixture gains a resource per swing");
    assert!(energy.regen.is_none() && energy.decay.is_none());
    let mut arena = duel(Class::TestMelee, reach());
    let start = arena.fighters[0].resources.as_slice()[slot];
    let s = attack_of(Class::TestMelee).swing_ticks;
    swing_ticks(&mut arena, 2 * s + 1);
    assert_eq!(
        arena.fighters[0].resources.as_slice()[slot],
        (start + 3 * energy.on_swing).min(energy.max)
    );
    // Full, it stays full.
    arena.fighters[0].resources.as_mut_slice()[slot] = energy.max;
    swing_ticks(&mut arena, s);
    assert_eq!(arena.fighters[0].resources.as_slice()[slot], energy.max);
    // The roster's melee classes read theirs from the data too.
    for (class, resource) in [
        (Class::Gladiator, Resource::Momentum),
        (Class::Nightblade, Resource::Energy),
        (Class::Sunwarden, Resource::Zeal),
    ] {
        let file = CombatData::embedded().class_of(class).unwrap();
        let gains: u32 = file
            .resources
            .iter()
            .filter(|r| r.id == resource.name())
            .flat_map(|r| &r.gains)
            .filter(|gain| gain.trigger == crate::data::GainTrigger::OnSwing)
            .map(|gain| gain.amount)
            .sum();
        assert!(gains > 0, "{class:?}");
        assert_eq!(class_kit(class).resource(resource).unwrap().on_swing, gains);
    }
}

/// No swing beyond melee reach or out of sight, at a friend or at the
/// fallen; stepping into reach with the timer ready swings at once.
#[test]
fn swings_need_a_living_enemy_in_reach_and_sight() {
    // One millimetre too far: nothing, while the timer stays ready.
    let mut arena = duel(Class::TestMelee, reach() + 1);
    let (at, _) = swing_ticks(&mut arena, 60);
    assert!(at.is_empty());
    assert_eq!(arena.fighters[0].swing_remaining, 0);
    // Walking in swings on the tick it arrives (movement resolves first).
    let events = arena.step(&[ArenaCommand::Move {
        actor: 0,
        x: AXIS_LIMIT,
        z: 0,
    }]);
    assert_eq!(
        swings(&events),
        [(0, 1, attack_of(Class::TestMelee).damage)]
    );

    // A pillar between them blocks the swing.
    let mut arena = duel(Class::TestMelee, reach());
    arena.layout.pillars.push(Pillar {
        center: Position {
            x: reach() / 2,
            z: 0,
        },
        half_x: 100,
        half_z: 100,
    });
    assert!(swing_ticks(&mut arena, 60).0.is_empty());

    // The fallen are not swung at.
    let mut arena = duel(Class::TestMelee, reach());
    arena.fighters[1].health = 0;
    assert!(swing_ticks(&mut arena, 60).0.is_empty());

    // A friend in reach is not swung at; the enemy beyond reach is not
    // either, and once the enemy is nearest in reach it is.
    let mut arena = Arena::seated(
        fixture(),
        &[
            Class::TestMelee,
            Class::DEFAULT,
            Class::DEFAULT,
            Class::DEFAULT,
        ],
    )
    .unwrap();
    let place = |x| Position { x, z: 0 };
    arena.fighters[0].position = place(0);
    arena.fighters[2].position = place(500);
    arena.fighters[1].position = place(reach() + 1);
    arena.fighters[3].position = place(-(reach() + 1));
    assert!(swing_ticks(&mut arena, 30).0.is_empty());
    // Two enemies in reach: the nearer is hit, a tie to the lower actor.
    arena.fighters[1].position = place(reach());
    arena.fighters[3].position = place(-reach() + 1);
    assert_eq!(swings(&arena.step(&[]))[0].1, 3);
    let mut arena = Arena::seated(
        fixture(),
        &[
            Class::TestMelee,
            Class::DEFAULT,
            Class::DEFAULT,
            Class::DEFAULT,
        ],
    )
    .unwrap();
    arena.fighters[0].position = place(0);
    arena.fighters[1].position = place(reach());
    arena.fighters[3].position = place(-reach());
    assert_eq!(
        swings(&arena.step(&[])),
        [(0, 1, attack_of(Class::TestMelee).damage)]
    );
}

/// Moving does not stop swings: a fighter circling its enemy inside reach
/// keeps its cadence.
#[test]
fn swings_continue_while_moving() {
    let mut arena = duel(Class::TestMelee, 1_000);
    let s = attack_of(Class::TestMelee).swing_ticks;
    let mut at = Vec::new();
    for tick in 0..=2 * s {
        // Strafe back and forth across the enemy's line.
        let z = if (tick / 4) % 2 == 0 {
            AXIS_LIMIT
        } else {
            -AXIS_LIMIT
        };
        let events = arena.step(&[ArenaCommand::Move { actor: 0, x: 0, z }]);
        assert!(
            arena.fighters[0]
                .position
                .distance_squared(arena.fighters[1].position)
                <= i64::from(reach()).pow(2)
        );
        if !swings(&events).is_empty() {
            at.push(tick);
        }
    }
    assert_eq!(at, [0, s, 2 * s]);
}

/// A timed cast stops swings while it runs; the timer keeps counting, so
/// the first swing after it lands as the cast ends if the time is up.
#[test]
fn casting_stops_swings_until_the_cast_ends() {
    let mut arena = duel(Class::TestMelee, reach());
    let bolt = SpellId::named("rift_bolt");
    assert!(arena.fighters[0].knows(bolt));
    let cast_ticks = bolt.spell().cast_ticks;
    let s = attack_of(Class::TestMelee).swing_ticks;
    assert!(cast_ticks > 1, "a timed cast");
    // The cast starts this tick: no swing on it, though the timer is ready.
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: bolt,
        target: Some(1),
    }]);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::CastStarted { actor: 0, .. }))
    );
    assert!(swings(&events).is_empty());
    let mut casting = Vec::new();
    let mut after = None;
    for tick in 1..cast_ticks + s {
        let events = arena.step(&[]);
        let swung = swings(&events).iter().any(|&(actor, ..)| actor == 0);
        if arena.fighters[0].active_cast.is_some() {
            casting.push(swung);
        } else if swung && after.is_none() {
            after = Some(tick);
        }
    }
    assert!(!casting.is_empty() && casting.iter().all(|&swung| !swung));
    // The cast completes on tick `cast_ticks` (counting its start as 0),
    // and the ready weapon swings on that very tick.
    assert_eq!(after, Some(cast_ticks));
}

/// Swings are weapon blows: a disarm stops them, and so do the controls
/// that take control away (stun, incapacitate, fear); a silence and a root
/// do not (TEMPLATE.md "Auto attacks").
#[test]
fn a_disarm_and_lost_control_stop_swings_but_a_silence_does_not() {
    let s = attack_of(Class::TestMelee).swing_ticks;
    let held = 10;
    for (spell, control, stops) in [
        ("wrench", Control::Disarm, true),
        ("clout", Control::Stun, true),
        ("slumber", Control::Incapacitate, true),
        ("dread", Control::Fear, true),
        ("hush", Control::Silence, false),
        ("thornbind", Control::Root, false),
    ] {
        let spell = SpellId::named(spell);
        assert!(spell.spell().applies_control(control));
        let mut arena = duel(Class::TestMelee, 1_000);
        arena.fighters[0].auras.apply(Aura {
            spell,
            effect: 0,
            caster: 1,
            remaining_ticks: held - 1,
            amount: 0,
        });
        let (at, _) = swing_ticks(&mut arena, held + s);
        if stops {
            assert!(at.iter().all(|&tick| tick >= held), "{control:?}: {at:?}");
            if control != Control::Fear {
                // Ready all along, it swings the tick the control ends.
                assert_eq!(at, [held], "{control:?}");
            }
        } else {
            assert_eq!(at, [0, s], "{control:?}");
        }
    }
    // A disarm cast for real: the swings stop, the melee fighter's own
    // spells (no weapon blows) do not.
    let mut arena = duel(Class::TestMelee, 1_000);
    arena.fighters[0].swing_remaining = 1;
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 1,
        spell: SpellId::named("wrench"),
        target: Some(0),
    }]);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::ControlApplied {
            target: 0,
            control: Control::Disarm,
            ..
        }
    )));
    assert!(!SpellId::attack().is_weapon_blow());
    assert_eq!(arena.can_attack(0, 1), Ok(()));
    let (at, _) = swing_ticks(&mut arena, 3 * s);
    assert!(at.is_empty());
}

/// An interrupt lockout locks spells, not the weapon.
#[test]
fn an_interrupt_lockout_does_not_stop_swings() {
    let mut arena = duel(Class::TestMelee, 1_000);
    for school in crate::schools::School::all() {
        arena.fighters[0].lockouts.lock(school, 90);
    }
    assert_eq!(swing_ticks(&mut arena, 1).0, [0]);
}

/// A swing is a hit like any other: damage modifiers apply, it breaks an
/// incapacitate, and a killing swing names its swinger and `AutoAttack`.
#[test]
fn swings_take_modifiers_pause_on_incapacitates_and_kill() {
    let damage = attack_of(Class::TestMelee).damage;
    let done = SpellId::named("fervor");
    let taken = SpellId::named("mark_of_ruin");
    let mut arena = duel(Class::TestMelee, 1_000);
    arena.fighters[0].auras.apply(Aura {
        spell: done,
        effect: 0,
        caster: 0,
        remaining_ticks: 30,
        amount: 0,
    });
    arena.fighters[1].auras.apply(Aura {
        spell: taken,
        effect: 0,
        caster: 0,
        remaining_ticks: 30,
        amount: 0,
    });
    let expected = modified_damage(
        damage,
        arena.fighters[0].auras.damage_done_percent(),
        arena.fighters[1].auras.damage_taken_percent(),
    );
    assert_ne!(expected, damage, "the modifiers change it");
    assert_eq!(swings(&arena.step(&[])), [(0, 1, expected)]);

    // A chosen enemy (cast at) under an incapacitate, anyone's, is not
    // swung at (changed by the user, 2026-12-12): the swings pause with the
    // timer ready, the engagement stays, and they resume when it ends.
    let mut arena = duel(Class::TestMelee, 1_000);
    let slumber = SpellId::named("slumber");
    let held = 20;
    arena.fighters[1].auras.apply(Aura {
        spell: slumber,
        effect: 0,
        caster: 0,
        remaining_ticks: held,
        amount: 0,
    });
    let chosen = Some(Engaged {
        actor: 1,
        chosen: true,
    });
    arena.fighters[0].engaged = chosen;
    let (at, events) = swing_ticks(&mut arena, held - 1);
    assert!(at.is_empty(), "{at:?}");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::ControlBroken { .. }))
    );
    assert_eq!(arena.fighters[0].engaged, chosen);
    assert_eq!(arena.fighters[0].swing_remaining, 0);
    let (at, events) = swing_ticks(&mut arena, 3);
    assert_eq!(at.len(), 1, "{at:?}");
    assert_eq!(swings(&events), [(0, 1, damage)]);
    assert_eq!(arena.fighters[0].engaged, chosen);
    // A spell still breaks it on purpose, and the swings follow.
    let mut arena = duel(Class::TestMelee, 1_000);
    arena.fighters[1].auras.apply(Aura {
        spell: slumber,
        effect: 0,
        caster: 0,
        remaining_ticks: 90,
        amount: 0,
    });
    arena.fighters[0].engaged = chosen;
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::attack(),
        target: Some(1),
    }]);
    assert!(swings(&events).is_empty());
    assert!(events.contains(&ArenaEvent::ControlBroken {
        actor: 0,
        target: 1,
        spell: slumber,
        control: Control::Incapacitate,
        by: Some(0),
    }));
    assert_eq!(swings(&arena.step(&[])), [(0, 1, damage)]);

    let mut arena = duel(Class::TestMelee, 1_000);
    arena.fighters[1].health = damage;
    let events = arena.step(&[]);
    assert!(events.contains(&ArenaEvent::Died {
        actor: 1,
        killer: Some(0),
        source: Some(Source::AutoAttack),
    }));
    assert_eq!(arena.result(), Some(RoundResult::Won { team: 0 }));
    // A swing never takes more than the health left.
    let mut arena = duel(Class::TestMelee, 1_000);
    arena.fighters[1].health = 1;
    assert_eq!(swings(&arena.step(&[])), [(0, 1, 1)]);
}

/// The swing timer is authoritative state: restored, hashed and checked.
#[test]
fn the_swing_timer_is_restored_hashed_and_checked() {
    let s = attack_of(Class::TestMelee).swing_ticks;
    let mut arena = Arena::seated(fixture(), &[Class::TestMelee, Class::DEFAULT]).unwrap();
    arena.fighters[1].position = Position {
        x: arena.fighters[0].position.x + 1_000,
        z: arena.fighters[0].position.z,
    };
    arena.step(&[]);
    assert_eq!(arena.fighters[0].swing_remaining, s - 1);
    // Restored mid-cycle, it continues exactly like the original.
    let mut copy = Arena::restore(fixture(), arena.tick(), arena.fighters.clone(), None).unwrap();
    assert_eq!(copy.state_hash(), arena.state_hash());
    for _ in 0..2 * s {
        assert_eq!(copy.step(&[]), arena.step(&[]));
        assert_eq!(copy.state_hash(), arena.state_hash());
    }
    // The hash covers it.
    let before = arena.state_hash();
    arena.fighters[0].swing_remaining = arena.fighters[0].swing_remaining.saturating_sub(1);
    assert_ne!(arena.state_hash(), before);
    // A timer past its class's swing time, or any timer on a class
    // without a weapon, is refused.
    let mut fighters = arena.fighters.clone();
    fighters[0].swing_remaining = s;
    assert!(fighters[0].is_valid(2));
    fighters[0].swing_remaining = s + 1;
    assert!(!fighters[0].is_valid(2));
    assert!(Arena::restore(fixture(), 0, fighters.clone(), None).is_none());
    fighters[0].swing_remaining = 0;
    fighters[1].swing_remaining = 1;
    assert!(!fighters[1].is_valid(2));
    assert!(Arena::restore(fixture(), 0, fighters, None).is_none());
}

/// Auto attacks replay identically, and an arena with them turned off (a
/// client replaying its own movement) never swings.
#[test]
fn swings_replay_identically_and_can_be_turned_off() {
    let run = |on: bool| {
        let mut arena = Arena::seated(
            fixture(),
            &[
                Class::TestMelee,
                Class::TestMelee,
                Class::DEFAULT,
                Class::DEFAULT,
            ],
        )
        .unwrap();
        for (index, x) in [0, 1_500, 600, 2_500].into_iter().enumerate() {
            arena.fighters[index].position = Position { x, z: 0 };
        }
        arena.set_auto_attacks(on);
        assert_eq!(arena.auto_attacks(), on);
        let mut log = Vec::new();
        for tick in 0..120u32 {
            let commands = if tick % 20 == 0 {
                vec![ArenaCommand::Move {
                    actor: 1,
                    x: -AXIS_LIMIT,
                    z: 0,
                }]
            } else {
                Vec::new()
            };
            log.extend(arena.step(&commands));
        }
        (log, arena.state_hash())
    };
    let (log, hash) = run(true);
    assert!(swings(&log).len() > 4);
    assert_eq!(run(true), (log, hash));
    let (off, _) = run(false);
    assert!(swings(&off).is_empty());
    assert!(
        max_resource(Class::TestMelee, Resource::Energy) > 0,
        "the fixture holds Energy"
    );
}

/// A 2v2 on the fixture: the melee fighter (actor 0) at the origin, its
/// test-class teammate (2) beside it, the enemies (1, 3) at `xs`.
fn melee_2v2(xs: [i32; 2]) -> Arena {
    let mut arena = Arena::seated(
        fixture(),
        &[
            Class::TestMelee,
            Class::DEFAULT,
            Class::DEFAULT,
            Class::DEFAULT,
        ],
    )
    .unwrap();
    let place = |x| Position { x, z: 0 };
    arena.fighters[0].position = place(0);
    arena.fighters[2].position = place(-500);
    arena.fighters[1].position = place(xs[0]);
    arena.fighters[3].position = place(xs[1]);
    arena
}

/// A swing never hits an enemy under a control damage breaks, so a
/// teammate's slumber holds: the melee fighter swings at the other enemy,
/// or at nobody, or pauses on the enemy it chose (ADR 0099).
#[test]
fn swings_never_pick_an_enemy_whose_control_they_break() {
    let slumbered = |arena: &Arena| {
        arena.fighters[1]
            .auras
            .controls()
            .has(Control::Incapacitate)
    };
    // The teammate (2) slumbers the nearer enemy (1), which the swings
    // picked while the slumber was cast.
    let mut arena = melee_2v2([500, 1_500]);
    arena.step(&[ArenaCommand::Cast {
        actor: 2,
        spell: SpellId::named("slumber"),
        target: Some(1),
    }]);
    for _ in 0..SpellId::named("slumber").spell().cast_ticks {
        arena.step(&[]);
    }
    assert!(slumbered(&arena));
    let s = attack_of(Class::TestMelee).swing_ticks;
    let (_, events) = swing_ticks(&mut arena, 2 * s);
    assert!(slumbered(&arena));
    assert!(swings(&events).iter().all(|&(_, target, _)| target == 3));
    assert!(!swings(&events).is_empty());
    assert_eq!(
        arena.fighters[0].engaged,
        Some(Engaged {
            actor: 3,
            chosen: false
        })
    );
    // With only the slumbered enemy in reach, nobody is swung at.
    let mut arena = melee_2v2([500, 3 * reach()]);
    arena.fighters[1].auras.apply(Aura {
        spell: SpellId::named("slumber"),
        effect: 0,
        caster: 2,
        remaining_ticks: 3 * s,
        amount: 0,
    });
    let (at, _) = swing_ticks(&mut arena, 2 * s);
    assert!(at.is_empty());
    assert!(slumbered(&arena));
    // An enemy the swings picked by themselves and a teammate then
    // slumbers is left alone too.
    let mut arena = melee_2v2([500, 1_500]);
    assert_eq!(
        swings(&arena.step(&[])),
        [(0, 1, attack_of(Class::TestMelee).damage)]
    );
    arena.fighters[1].auras.apply(Aura {
        spell: SpellId::named("slumber"),
        effect: 0,
        caster: 2,
        remaining_ticks: 3 * s,
        amount: 0,
    });
    let (_, events) = swing_ticks(&mut arena, 2 * s);
    assert!(slumbered(&arena));
    assert!(swings(&events).iter().all(|&(_, target, _)| target == 3));
    // An enemy the fighter chose (cast at) and a teammate then slumbers:
    // the swings pause, on the other enemy too, and the engagement stays
    // (changed by the user, 2026-12-12).
    let mut arena = melee_2v2([500, 1_500]);
    let chosen = Some(Engaged {
        actor: 1,
        chosen: true,
    });
    arena.fighters[0].engaged = chosen;
    arena.fighters[1].auras.apply(Aura {
        spell: SpellId::named("slumber"),
        effect: 0,
        caster: 2,
        remaining_ticks: 3 * s,
        amount: 0,
    });
    let (at, _) = swing_ticks(&mut arena, 2 * s);
    assert!(at.is_empty(), "{at:?}");
    assert!(slumbered(&arena));
    assert_eq!(arena.fighters[0].engaged, chosen);
}

/// A spell cast at an enemy engages the weapon with it: the swings go to
/// it, not to a nearer enemy; out of reach, the nearest in reach is engaged
/// instead (ADR 0099).
#[test]
fn swings_follow_the_enemy_the_fighter_cast_at() {
    let damage = attack_of(Class::TestMelee).damage;
    let mut arena = melee_2v2([500, 1_500]);
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::attack(),
        target: Some(3),
    }]);
    assert_eq!(swings(&events), [(0, 3, damage)]);
    assert_eq!(
        arena.fighters[0].engaged,
        Some(Engaged {
            actor: 3,
            chosen: true
        })
    );
    let s = attack_of(Class::TestMelee).swing_ticks;
    let (_, events) = swing_ticks(&mut arena, s);
    assert_eq!(swings(&events), [(0, 3, damage)]);
    // Chosen, it loses the swings once the fighter incapacitates it
    // itself: the sap engages nobody, and the swings pick the other enemy.
    arena.fighters[0].gcd_remaining = 0;
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("test_melee_sap"),
        target: Some(3),
    }]);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::ControlApplied {
            target: 3,
            control: Control::Incapacitate,
            ..
        }
    )));
    let (_, events) = swing_ticks(&mut arena, 2 * s);
    assert!(
        arena.fighters[3]
            .auras
            .controls()
            .has(Control::Incapacitate)
    );
    assert!(swings(&events).iter().all(|&(_, target, _)| target == 1));
    assert!(!swings(&events).is_empty());
    // A friendly spell engages nobody.
    let mut arena = melee_2v2([500, 1_500]);
    arena.fighters[0].swing_remaining = 5;
    arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("mend"),
        target: Some(2),
    }]);
    assert_eq!(arena.fighters[0].engaged, None);
    // The engaged enemy steps out of reach: the nearest in reach is
    // engaged instead.
    let mut arena = melee_2v2([500, 1_500]);
    arena.fighters[0].engaged = Some(Engaged {
        actor: 3,
        chosen: true,
    });
    arena.fighters[3].position = Position {
        x: reach() + 1,
        z: 0,
    };
    assert_eq!(swings(&arena.step(&[])), [(0, 1, damage)]);
    assert_eq!(
        arena.fighters[0].engaged,
        Some(Engaged {
            actor: 1,
            chosen: false
        })
    );
}

/// The engagement is authoritative state: hashed, restored and checked; it
/// goes with its fighter's death, and the hub has no swings and no
/// engagements. A fallen fighter never swings.
#[test]
fn the_engagement_is_checked_and_the_hub_and_the_fallen_never_swing() {
    let mut arena = duel(Class::TestMelee, 1_000);
    arena.fighters = Arena::seated(fixture(), &[Class::TestMelee, Class::DEFAULT])
        .unwrap()
        .fighters;
    arena.fighters[1].position = Position {
        x: arena.fighters[0].position.x + 1_000,
        z: arena.fighters[0].position.z,
    };
    arena.step(&[]);
    let engaged = Some(Engaged {
        actor: 1,
        chosen: false,
    });
    assert_eq!(arena.fighters[0].engaged, engaged);
    let copy = Arena::restore(fixture(), arena.tick(), arena.fighters.clone(), None).unwrap();
    assert_eq!(copy.state_hash(), arena.state_hash());
    let mut fighters = arena.fighters.clone();
    // A friend, an actor past the roster, a class without a weapon and a
    // fallen fighter are refused.
    for bad in [
        |f: &mut Vec<Combatant>| {
            f[0].engaged = Some(Engaged {
                actor: 0,
                chosen: true,
            })
        },
        |f: &mut Vec<Combatant>| {
            f[0].engaged = Some(Engaged {
                actor: 3,
                chosen: true,
            })
        },
        |f: &mut Vec<Combatant>| {
            f[1].engaged = Some(Engaged {
                actor: 0,
                chosen: true,
            })
        },
        |f: &mut Vec<Combatant>| f[0].health = 0,
    ] {
        let mut changed = fighters.clone();
        bad(&mut changed);
        assert!(Arena::restore(fixture(), 0, changed, None).is_none());
    }
    // Death clears it.
    fighters[1].engaged = None;
    fighters[0].health = 1;
    let mut arena = Arena::restore(fixture(), 0, fighters, None).unwrap();
    arena.fighters[0].swing_remaining = 5;
    arena.fighters[1].auras.clear();
    let mut killed = false;
    for _ in 0..600 {
        arena.step(&[ArenaCommand::Cast {
            actor: 1,
            spell: SpellId::attack(),
            target: Some(0),
        }]);
        if arena.fighters[0].health == 0 {
            killed = true;
            break;
        }
    }
    assert!(killed);
    assert_eq!(arena.fighters[0].engaged, None);
    // The fallen never swing, ready timer or not.
    let mut arena = duel(Class::TestMelee, 1_000);
    arena.fighters[0].health = 0;
    assert!(swing_ticks(&mut arena, 60).0.is_empty());

    // The hub: its players never swing, and a player's engagement is
    // refused; only pets swing there (ADR 0110 amended 2026-12-15).
    let mut hub = Arena::hub();
    assert!(hub.auto_attacks(), "pets swing in the hub");
    let player = hub.join().unwrap();
    let dummy = 0;
    let post = hub.fighters[dummy].position;
    hub.fighters[player] = Combatant::of_class(
        Class::TestMelee,
        Position {
            x: post.x,
            z: post.z + 1_000,
        },
        HALF_TURN,
    );
    let health = hub.fighters[dummy].health;
    for _ in 0..60 {
        hub.step(&[ArenaCommand::Cast {
            actor: player,
            spell: SpellId::named("rift_bolt"),
            target: Some(dummy),
        }]);
        assert_eq!(
            hub.fighters[player].engaged, None,
            "a cast engages no weapon"
        );
    }
    assert!(hub.fighters[dummy].health < health, "the casts land");
    let mut fighters = hub.fighters().to_vec();
    let slots = hub.slots().to_vec();
    assert!(valid_hub_roster(&slots, &fighters, hub.next_id()));
    fighters[0].engaged = Some(Engaged {
        actor: 1,
        chosen: true,
    });
    assert!(!valid_hub_roster(&slots, &fighters, hub.next_id()));
}

/// A fighter's own incapacitate is never broken by its own swings (ADR
/// 0099): a cast that applies a control damage breaks leaves the weapon
/// engaged with nobody, and a swing never picks an incapacitated enemy.
#[test]
fn a_fighter_s_own_incapacitate_survives_its_swings() {
    let s = attack_of(Class::TestMelee).swing_ticks;
    let sap = SpellId::named("test_melee_sap");
    assert!(sap.spell().applies_control(Control::Incapacitate));
    assert!(class_kit(Class::TestMelee).spells.contains(&sap));
    // Engaged (by its swings) with its only enemy in reach, it saps it.
    let mut arena = duel(Class::TestMelee, 1_000);
    assert_eq!(swings(&arena.step(&[])).len(), 1);
    assert_eq!(
        arena.fighters[0].engaged,
        Some(Engaged {
            actor: 1,
            chosen: false
        })
    );
    arena.fighters[0].gcd_remaining = 0;
    arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: sap,
        target: Some(1),
    }]);
    assert_eq!(arena.fighters[0].engaged, None);
    let incapacitated = |arena: &Arena| {
        arena.fighters[1]
            .auras
            .controls()
            .has(Control::Incapacitate)
    };
    assert!(incapacitated(&arena));
    // Its swings hold for as long as the sap lasts.
    let (at, events) = swing_ticks(&mut arena, 3 * s);
    assert!(at.is_empty(), "{at:?}");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::ControlBroken { .. }))
    );
    assert!(incapacitated(&arena));
}

// ---- The attack input (ADR 0125) -------------------------------------------

fn refusal(events: &[ArenaEvent], actor: usize) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { actor: who, reason } if who == actor => Some(reason),
        _ => None,
    })
}

/// A 2v2: the melee fixture in seat 0, its friend in seat 2 and two
/// enemies of the default class, all out of reach of each other.
fn attack_match() -> Arena {
    let mut arena = Arena::seated(
        fixture(),
        &[
            Class::TestMelee,
            Class::DEFAULT,
            Class::DEFAULT,
            Class::DEFAULT,
        ],
    )
    .unwrap();
    for (actor, x) in [0, 6_000, -6_000, 12_000].into_iter().enumerate() {
        arena.fighters[actor].position = Position { x, z: 0 };
    }
    arena
}

/// A weapon's attack input engages the target out of reach with no cast,
/// GCD or cost; the swings wait for reach, then go to it.
#[test]
fn a_weapons_attack_input_engages_and_its_swings_wait_for_reach() {
    assert_eq!(class_kit(Class::TestMelee).attack, Some(Attack::Weapon));
    let mut arena = attack_match();
    assert_eq!(arena.can_attack(0, 1), Ok(()));
    let before = arena.fighters[0].clone();
    let events = arena.step(&[ArenaCommand::Attack {
        actor: 0,
        target: 1,
    }]);
    assert_eq!(refusal(&events, 0), None);
    assert!(swings(&events).is_empty(), "out of reach");
    let after = &arena.fighters[0];
    assert_eq!(
        after.engaged,
        Some(Engaged {
            actor: 1,
            chosen: true
        })
    );
    assert_eq!(after.gcd_remaining, 0);
    assert_eq!(after.active_cast, None);
    assert_eq!(after.resources, before.resources);
    assert_eq!(after.cooldowns, before.cooldowns);
    // In reach, the swing goes to it.
    arena.fighters[1].position = Position { x: reach(), z: 0 };
    assert_eq!(
        swings(&arena.step(&[])),
        [(0, 1, attack_of(Class::TestMelee).damage)]
    );
}

/// What a weapon's attack input refuses, in the rules and the read-only
/// check alike: itself, a friend, the fallen, a unit outside the roster, a
/// fallen attacker, a match without swings, and the preparation phase.
#[test]
fn a_weapons_attack_input_refuses_what_it_may_not_engage() {
    let check = |arena: &mut Arena, actor: usize, target: usize, reason: Rejection| {
        assert_eq!(arena.can_attack(actor, target), Err(reason));
        let events = arena.step(&[ArenaCommand::Attack { actor, target }]);
        assert_eq!(refusal(&events, actor), Some(reason), "{target}");
        assert_eq!(arena.fighters[actor].engaged, None);
    };
    let mut arena = attack_match();
    check(&mut arena, 0, 0, Rejection::InvalidTarget);
    check(&mut arena, 0, 2, Rejection::InvalidTarget);
    check(&mut arena, 0, 9, Rejection::InvalidTarget);
    arena.fighters[1].health = 0;
    check(&mut arena, 0, 1, Rejection::InvalidTarget);
    let mut arena = attack_match();
    arena.fighters[0].health = 0;
    check(&mut arena, 0, 1, Rejection::InvalidActor);
    let mut arena = attack_match();
    arena.set_auto_attacks(false);
    check(&mut arena, 0, 1, Rejection::NoSwings);
    let mut arena = attack_match().with_preparation(30).unwrap();
    check(&mut arena, 0, 1, Rejection::Preparation);
    // An enemy hidden in stealth beyond detection is no target; an
    // untargetable one (held by an ally's Test Hold) is refused as such.
    let mut melee = Arena::seated(fixture(), &[Class::TestMelee; 4]).unwrap();
    for (actor, x) in [0, 20_000, -6_000, 12_000].into_iter().enumerate() {
        melee.fighters[actor].position = Position { x, z: 0 };
    }
    let mut hidden = melee.clone();
    let veil = hidden.step(&[ArenaCommand::Cast {
        actor: 1,
        spell: SpellId::named("test_veil"),
        target: Some(1),
    }]);
    assert_eq!(refusal(&veil, 1), None);
    assert!(crate::stealth::is_stealthed(&hidden.fighters[1].auras));
    check(&mut hidden, 0, 1, Rejection::InvalidTarget);
    let held = melee.step(&[ArenaCommand::Cast {
        actor: 2,
        spell: SpellId::named("test_hold"),
        target: Some(3),
    }]);
    assert_eq!(refusal(&held, 2), None);
    check(&mut melee, 0, 3, Rejection::Untargetable);
    // The hub: nobody swings there.
    let mut hub = Arena::hub();
    let player = hub.join().unwrap();
    let dummy = (0..hub.slots().len())
        .find(|&slot| hub.slots()[slot].occupant == Occupant::TrainingEnemy)
        .unwrap();
    let at = hub.fighters[player].position;
    hub.fighters[player] = Combatant::of_class(Class::TestMelee, at, 0);
    check(&mut hub, player, dummy, Rejection::NoSwings);
}

/// A caster's attack input is a cast of its basic spell: the same events
/// and state as pressing that spell.
#[test]
fn a_casters_attack_input_casts_its_basic_spell() {
    let Some(Attack::Spell(basic)) = class_kit(Class::DEFAULT).attack else {
        panic!("the default class attacks with a spell");
    };
    assert_eq!(basic, SpellId::attack());
    let mut attacked = attack_match();
    let mut cast = attacked.clone();
    for arena in [&mut attacked, &mut cast] {
        // Within the spell's range, out of the weapon's reach.
        arena.fighters[1].position = Position {
            x: attack_range().max(reach() + 1_000) - 500,
            z: 0,
        };
    }
    let a = attacked.step(&[ArenaCommand::Attack {
        actor: 1,
        target: 0,
    }]);
    let b = cast.step(&[ArenaCommand::Cast {
        actor: 1,
        spell: basic,
        target: Some(0),
    }]);
    assert_eq!(a, b);
    assert!(
        a.iter().any(|event| matches!(
            event,
            ArenaEvent::Hit {
                actor: 1,
                target: 0,
                ..
            }
        )),
        "{a:?}"
    );
    assert_eq!(attacked.state_hash(), cast.state_hash());
    assert_eq!(attacked.can_attack(1, 0), cast.can_cast(1, basic, Some(0)));
}

/// A weapon's attack input is no press for the held spell: a buffered
/// spell whose wait is over fires on a tick the attack input is sent, as
/// on a tick with no input.
#[test]
fn a_weapons_attack_input_does_not_hold_back_a_buffered_spell() {
    let mut arena = attack_match();
    arena.fighters[1].position = Position { x: 4_000, z: 0 };
    let pulse = SpellId::attack();
    assert!(arena.fighters[0].knows(pulse));
    arena.fighters[0].gcd_remaining = 2;
    let mut inputs = vec![ActorInput::default(); arena.fighters.len()];
    inputs[0].action = Some(CastAction::Cast {
        spell: pulse,
        target: Some(1),
    });
    inputs[0].cast_buffer_ticks = max_cast_buffer_ticks();
    let events = arena.advance(&inputs);
    assert_eq!(refusal(&events, 0), None);
    assert!(arena.fighters[0].buffered_cast.is_some(), "held");
    let mut fired = false;
    for _ in 0..max_cast_buffer_ticks() {
        let mut inputs = vec![ActorInput::default(); arena.fighters.len()];
        inputs[0].action = ActorInput::attack(3);
        let events = arena.advance(&inputs);
        assert_eq!(refusal(&events, 0), None);
        if events.iter().any(|event| {
            matches!(
                event,
                ArenaEvent::Hit { actor: 0, target: 1, source: Source::Spell(s), .. } if *s == pulse
            )
        }) {
            fired = true;
            break;
        }
    }
    assert!(fired, "the held Pulse fired under the attack input");
    assert_eq!(arena.fighters[0].buffered_cast, None);
    // That tick the spell, resolved after the attack input, engaged its own
    // target (ADR 0099); the next press engages 3 again.
    assert_eq!(arena.fighters[0].engaged.map(|e| e.actor), Some(1));
    let mut inputs = vec![ActorInput::default(); arena.fighters.len()];
    inputs[0].action = ActorInput::attack(3);
    arena.advance(&inputs);
    assert_eq!(
        arena.fighters[0].engaged,
        Some(Engaged {
            actor: 3,
            chosen: true
        })
    );
}

/// A proposed default (ADR 0125): a stunned fighter may still switch its
/// weapon's target with the attack input; its swings wait for the stun to
/// end, then go to the new target.
#[test]
fn a_stunned_weapon_may_switch_targets_and_its_swings_wait() {
    let mut arena = Arena::seated(fixture(), &[Class::TestMelee; 4]).unwrap();
    for (actor, x) in [0, reach(), -6_000, -reach()].into_iter().enumerate() {
        arena.fighters[actor].position = Position { x, z: 0 };
    }
    // Enemy 1 stuns 0 (its swing that tick may land before the stun).
    let bash = arena.step(&[ArenaCommand::Cast {
        actor: 1,
        spell: SpellId::named("test_bash"),
        target: Some(0),
    }]);
    assert_eq!(refusal(&bash, 1), None);
    assert!(
        arena.fighters[0]
            .auras
            .iter()
            .any(|aura| aura.spell == SpellId::named("test_bash"))
    );
    arena.fighters[0].swing_remaining = 0;
    let events = arena.step(&[ArenaCommand::Attack {
        actor: 0,
        target: 3,
    }]);
    assert_eq!(refusal(&events, 0), None);
    assert_eq!(arena.fighters[0].engaged.map(|e| e.actor), Some(3));
    let mut stunned = events;
    while arena.fighters[0]
        .auras
        .iter()
        .any(|aura| aura.spell == SpellId::named("test_bash"))
    {
        stunned.extend(arena.step(&[]));
    }
    assert!(
        !swings(&stunned).iter().any(|&(actor, ..)| actor == 0),
        "no swing while stunned"
    );
    let after: Vec<_> = (0..3).flat_map(|_| arena.step(&[])).collect();
    assert!(
        swings(&after)
            .iter()
            .any(|&(actor, target, _)| actor == 0 && target == 3),
        "{after:?}"
    );
}
