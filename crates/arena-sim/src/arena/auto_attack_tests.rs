//! Behavioural tests for melee auto attacks (slice 1.2, ADR 0099). Every
//! roster melee class waits for its kit (`playable = false`), so these seat
//! the `test_melee` fixture class, and put a Gladiator (two-handed) in a
//! seat by hand where its weapon is wanted. Expected numbers come from the
//! data, so retuning keeps them true.

use super::*;
use crate::auto_attacks::AutoAttack;
use crate::auto_attacks::on;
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
/// yet) with its auto attack on at actor 1, the default test class,
/// `spacing` apart along +X.
fn duel(class: Class, spacing: i32) -> Arena {
    let mut arena = Arena::seated(fixture(), &[Class::TestMelee, Class::DEFAULT]).unwrap();
    arena.fighters[0] = Combatant::of_class(class, Position { x: 0, z: 0 }, 0);
    arena.fighters[0].engaged = on(1);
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
                ..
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

    // The one it is on at is beyond reach: the swings wait for it, and go
    // to no other in reach.
    let mut arena = melee_2v2([reach() + 1, 500]);
    arena.fighters[0].engaged = on(1);
    assert!(swing_ticks(&mut arena, 60).0.is_empty());
    assert_eq!(arena.fighters[0].engaged, on(1));
}

/// Moving does not stop swings: a fighter circling its enemy inside reach
/// keeps its cadence.
#[test]
fn swings_continue_while_moving() {
    let mut arena = duel(Class::TestMelee, 1_000);
    let (me, enemy) = (arena.fighters[0].position, arena.fighters[1].position);
    arena.fighters[0].facing = binary_atan2(
        i64::from(me.x) - i64::from(enemy.x),
        i64::from(me.z) - i64::from(enemy.z),
    );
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
    let chosen = on(1);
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
    arena.fighters[0].engaged = on(1);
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
    let run = |swinging: bool| {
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
        arena.fighters[0].engaged = on(1);
        arena.fighters[1].engaged = on(0);
        arena.set_auto_attacks(swinging);
        assert_eq!(arena.auto_attacks(), swinging);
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
/// teammate's slumber holds: the swings pause, on the other enemy too, and
/// the auto attack stays on (changed by the user, 2026-12-12).
#[test]
fn swings_pause_on_an_enemy_whose_control_they_break() {
    let s = attack_of(Class::TestMelee).swing_ticks;
    let mut arena = melee_2v2([500, 1_500]);
    arena.fighters[0].engaged = on(1);
    arena.fighters[1].auras.apply(Aura {
        spell: SpellId::named("slumber"),
        effect: 0,
        caster: 2,
        remaining_ticks: 3 * s,
        amount: 0,
    });
    let (at, _) = swing_ticks(&mut arena, 2 * s);
    assert!(at.is_empty(), "{at:?}");
    assert!(
        arena.fighters[1]
            .auras
            .controls()
            .has(Control::Incapacitate)
    );
    assert_eq!(arena.fighters[0].engaged, on(1));
}

/// Actor 0's input: `selected` and nothing else.
fn selecting(selected: Option<usize>) -> ActorInput {
    ActorInput {
        selected: Some(selected),
        ..ActorInput::default()
    }
}

/// A weapon never swings at an enemy its fighter only stands near, nor at
/// one it only selected: an attack input or a hostile cast turns the auto
/// attack on (the user's request of 2026-12-18).
#[test]
fn nobody_is_swung_at_until_the_player_attacks() {
    let damage = attack_of(Class::TestMelee).damage;
    for input in [ActorInput::default(), selecting(None), selecting(Some(1))] {
        let mut arena = melee_2v2([500, 1_500]);
        for _ in 0..60 {
            assert!(swings(&arena.advance(&[input])).is_empty(), "{input:?}");
        }
        assert_eq!(arena.fighters[0].engaged, None);
    }
    for action in [ActorInput::attack(3), ActorInput::pulse(3)] {
        let mut arena = melee_2v2([500, 1_500]);
        let events = arena.advance(&[ActorInput {
            action,
            ..selecting(Some(3))
        }]);
        assert_eq!(swings(&events), [(0, 3, damage)], "{action:?}");
        assert_eq!(arena.fighters[0].engaged, on(3));
    }
    // A friendly spell does not turn it on.
    let mut arena = melee_2v2([500, 1_500]);
    arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("mend"),
        target: Some(2),
    }]);
    assert_eq!(arena.fighters[0].engaged, None);
}

/// On, the auto attack hits the selected enemy alone: it moves with the
/// selection, ends when nobody or a friend is selected, and then stays off
/// though the enemy is selected again. A tick with no input changes
/// nothing.
#[test]
fn the_auto_attack_follows_the_selection_and_ends_without_one() {
    let s = attack_of(Class::TestMelee).swing_ticks;
    let run = |arena: &mut Arena, input: ActorInput| -> Vec<usize> {
        (0..2 * s)
            .flat_map(|_| swings(&arena.advance(&[input])))
            .map(|(_, target, _)| target)
            .collect()
    };
    let mut arena = melee_2v2([500, 1_500]);
    arena.fighters[0].engaged = on(1);
    assert_eq!(run(&mut arena, selecting(Some(1))), [1, 1]);
    assert_eq!(run(&mut arena, ActorInput::default()), [1, 1]);
    assert_eq!(run(&mut arena, selecting(Some(3))), [3, 3]);
    for none in [None, Some(2), Some(0), Some(9)] {
        arena.fighters[0].engaged = on(3);
        assert!(run(&mut arena, selecting(none)).is_empty(), "{none:?}");
        assert_eq!(arena.fighters[0].engaged, None);
        assert!(run(&mut arena, selecting(Some(3))).is_empty());
    }
}

/// It ends with its enemy: the one the player looks at next is not swung
/// at, nor the fallen one standing again.
#[test]
fn the_auto_attack_ends_as_its_enemy_falls() {
    let mut arena = melee_2v2([500, 1_500]);
    arena.fighters[0].engaged = on(1);
    arena.fighters[1].health = 1;
    let events = arena.advance(&[selecting(Some(1))]);
    assert_eq!(swings(&events).len(), 1);
    assert_eq!(arena.fighters[1].health, 0);
    assert_eq!(arena.fighters[0].engaged, None);
    for _ in 0..60 {
        assert!(swings(&arena.advance(&[selecting(Some(3))])).is_empty());
    }
}

/// Inputs folded into one tick leave the last selection standing: an attack
/// and then nobody selected is no attack.
#[test]
fn an_attack_folded_with_a_later_selection_follows_it() {
    for (selected, after) in [(None, None), (Some(3), on(3)), (Some(1), on(1))] {
        let mut arena = melee_2v2([500, 1_500]);
        let events = arena.advance(&[ActorInput {
            action: Some(CastAction::Attack { target: 1 }),
            ..selecting(selected)
        }]);
        assert_eq!(arena.fighters[0].engaged, after);
        assert!(
            swings(&events)
                .iter()
                .all(|&(_, target, _)| Some(target) == selected)
        );
    }
}

/// A press held in the buffer turns the auto attack on at once, so a spell
/// that fires on a tick with no input leaves it on.
#[test]
fn a_held_press_at_the_selected_enemy_turns_the_auto_attack_on() {
    let mut arena = melee_2v2([500, 1_500]);
    arena.fighters[0].gcd_remaining = 4;
    arena.advance(&[ActorInput {
        action: ActorInput::pulse(1),
        cast_buffer_ticks: 12,
        ..selecting(Some(1))
    }]);
    assert!(arena.fighters[0].buffered_cast.is_some());
    assert_eq!(arena.fighters[0].engaged, on(1));
    for _ in 0..6 {
        arena.advance(&[ActorInput::default()]);
    }
    assert!(arena.fighters[0].buffered_cast.is_none());
    assert_eq!(arena.fighters[0].engaged, on(1));
}

/// A spell held in the buffer may fire at an enemy after the player turned
/// to another, or to nobody: the swings do not go back with it.
#[test]
fn a_buffered_spell_does_not_turn_the_auto_attack_back() {
    for (later, after) in [
        (selecting(Some(3)), on(3)),
        (selecting(None), None),
        (ActorInput::default(), None),
    ] {
        let mut arena = melee_2v2([500, 1_500]);
        arena.fighters[0].gcd_remaining = 4;
        let events = arena.advance(&[ActorInput {
            action: ActorInput::pulse(1),
            cast_buffer_ticks: 12,
            ..selecting(Some(1))
        }]);
        assert_eq!(refusal(&events, 0), None);
        assert!(arena.fighters[0].buffered_cast.is_some());
        arena.fighters[0].engaged = after;
        let fired = (0..6).any(|_| {
            let events = arena.advance(&[later]);
            assert!(swings(&events).iter().all(|&(_, target, _)| target == 3));
            events
                .iter()
                .any(|event| matches!(event, ArenaEvent::CastCompleted { actor: 0, .. }))
        });
        assert!(fired, "the held spell fired");
        assert_eq!(arena.fighters[0].engaged, after);
    }
}

/// The engagement is authoritative state: hashed, restored and checked; it
/// goes with its fighter's death. A fallen fighter never swings. In the hub
/// a practice post is never engaged; a player's weapon there is tested in
/// `tests/hub_world.rs`.
#[test]
fn the_engagement_is_checked_and_the_fallen_never_swing() {
    let mut arena = duel(Class::TestMelee, 1_000);
    arena.fighters = Arena::seated(fixture(), &[Class::TestMelee, Class::DEFAULT])
        .unwrap()
        .fighters;
    arena.fighters[1].position = Position {
        x: arena.fighters[0].position.x + 1_000,
        z: arena.fighters[0].position.z,
    };
    arena.fighters[0].engaged = on(1);
    arena.step(&[]);
    assert_eq!(arena.fighters[0].engaged, on(1));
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

    let hub = Arena::hub();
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
/// 0099): a cast that applies a control damage breaks turns the auto attack
/// off, and it stays off.
#[test]
fn a_fighter_s_own_incapacitate_survives_its_swings() {
    let s = attack_of(Class::TestMelee).swing_ticks;
    let sap = SpellId::named("test_melee_sap");
    assert!(sap.spell().applies_control(Control::Incapacitate));
    assert!(class_kit(Class::TestMelee).spells.contains(&sap));
    // Swinging at its enemy, it saps it.
    let mut arena = duel(Class::TestMelee, 1_000);
    assert_eq!(swings(&arena.step(&[])).len(), 1);
    assert_eq!(arena.fighters[0].engaged, on(1));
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

/// Facing 0 looks along −Z and half a turn along +Z.
const HALF_TURN: u16 = 1 << 15;

/// Melee blows need their enemy in front (ADR 0167): a ready swing waits,
/// still engaged, while the fighter's back is turned, says so, and lands
/// the tick it turns round. Straight to the side still counts as in front.
#[test]
fn a_swing_waits_until_the_fighter_faces_its_enemy() {
    let mut arena = duel(Class::TestMelee, 0);
    arena.fighters[1].position = Position { x: 0, z: 1_500 };
    assert_eq!(arena.fighters[0].facing, 0);
    let (at, _) = swing_ticks(&mut arena, 60);
    assert!(at.is_empty(), "its back is turned");
    assert_eq!(arena.fighters[0].engaged, on(1));
    assert!(arena.swing_faces_away(0));
    let events = arena.step(&[ArenaCommand::Face {
        actor: 0,
        facing: HALF_TURN,
    }]);
    assert_eq!(swings(&events).len(), 1);
    assert!(!arena.swing_faces_away(0));
    // Beyond reach it is the distance that holds the swing.
    arena.fighters[0].swing_remaining = 0;
    arena.fighters[0].facing = 0;
    arena.fighters[1].position.z = reach() + 1;
    assert!(!arena.swing_faces_away(0));
    // The side line is in front.
    arena.fighters[1].position = Position { x: 1_500, z: 0 };
    assert_eq!(swings(&arena.step(&[])).len(), 1);
}

/// A melee ability at an enemy behind the caster is refused `NotFacing`,
/// costs nothing and works once it turns; a ranged spell needs no facing.
#[test]
fn a_melee_ability_needs_its_enemy_in_front() {
    let mut arena = duel(Class::TestMelee, 0);
    arena.set_auto_attacks(false);
    arena.fighters[1].position = Position { x: 0, z: 1_500 };
    let cleave = SpellId::named("test_cleave");
    assert!(cleave.spell().must_face);
    assert_eq!(
        arena.can_cast(0, cleave, Some(1)),
        Err(Rejection::NotFacing)
    );
    let press = |spell| ArenaCommand::Cast {
        actor: 0,
        spell,
        target: Some(1),
    };
    let events = arena.step(&[press(cleave)]);
    assert_eq!(refusal(&events, 0), Some(Rejection::NotFacing));
    assert_eq!(arena.fighters[0].gcd_remaining, 0);
    // Turning in the same tick is enough.
    let events = arena.step(&[
        ArenaCommand::Face {
            actor: 0,
            facing: HALF_TURN,
        },
        press(cleave),
    ]);
    assert_eq!(refusal(&events, 0), None);
    arena.fighters[0].facing = 0;
    arena.fighters[0].gcd_remaining = 0;
    let pulse = SpellId::named("pulse");
    assert!(!pulse.spell().must_face);
    assert_eq!(arena.can_cast(0, pulse, Some(1)), Ok(()));
}

/// An enemy that just ran past is still struck as the player saw it, in
/// front, within the bounded look back; without one it is refused.
#[test]
fn facing_is_judged_with_the_same_look_back_as_range() {
    let mut arena = duel(Class::TestMelee, 0);
    arena.set_auto_attacks(false);
    arena.fighters[1].position = Position { x: 0, z: -1_000 };
    arena.step(&[]);
    arena.step(&[]);
    arena.fighters[1].position = Position { x: 0, z: 1_000 };
    let strike = |rewind_ticks| {
        let mut arena = arena.clone();
        let mut inputs = [ActorInput::default(); 2];
        inputs[0] = ActorInput {
            action: Some(CastAction::Cast {
                spell: SpellId::named("test_cleave"),
                target: Some(1),
            }),
            rewind_ticks,
            ..ActorInput::default()
        };
        refusal(&arena.advance(&inputs), 0)
    };
    assert_eq!(strike(0), Some(Rejection::NotFacing));
    assert_eq!(strike(2), None);
}

/// A timed melee cast is stopped if the caster's back is turned as it ends.
#[test]
fn a_timed_melee_cast_ends_if_the_caster_turns_away() {
    let mut arena = duel(Class::TestMelee, 0);
    arena.set_auto_attacks(false);
    arena.fighters[1].position = Position { x: 0, z: -1_500 };
    let shroud = SpellId::named("test_shroud");
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: shroud,
        target: Some(1),
    }]);
    assert_eq!(refusal(&events, 0), None);
    arena.step(&[ArenaCommand::Face {
        actor: 0,
        facing: HALF_TURN,
    }]);
    let ended = (0..shroud.spell().cast_ticks).find_map(|_| {
        arena.step(&[]).into_iter().find_map(|event| match event {
            ArenaEvent::CastInterrupted {
                actor: 0, reason, ..
            } => Some(reason),
            _ => None,
        })
    });
    assert_eq!(ended, Some(InterruptReason::NotFacing));
}

/// Every roster ability in melee reach of an enemy must face it, and
/// Chainsweep, whose lash is a melee blow with its own distance.
#[test]
fn the_roster_s_melee_abilities_must_face() {
    let data = CombatData::embedded();
    let rules = data.rules();
    assert_eq!(rules.melee_arc_degrees, 180);
    let mut facing = 0;
    for ability in data.classes().iter().flat_map(|class| &class.abilities) {
        if ability.target_type == crate::data::TargetType::Enemy
            && ability.range_mm == rules.melee_reach_mm
        {
            assert!(ability.must_face, "{}", ability.id);
            facing += 1;
        }
    }
    assert!(facing > 20, "{facing}");
    assert!(SpellId::named("chainsweep").spell().must_face);
    assert!(!SpellId::named("crescent_toss").spell().must_face);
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
    // The hub, with swings off (a client's replay).
    let mut hub = Arena::hub();
    let player = hub.join().unwrap();
    let at = hub.fighters[player].position;
    hub.fighters[player] = Combatant::of_class(Class::TestMelee, at, 0);
    hub.set_auto_attacks(false);
    check(&mut hub, player, 0, Rejection::NoSwings);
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
    // The auto attack stays where the player put it since (ADR 0099).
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
