//! Behavioural tests for effects, buffs and debuffs in the arena rules
//! (ADR 0064): one test spell per kind of effect.

use super::*;
use crate::auras::AuraEffect;
use crate::map::fixture;
use crate::spells::{Control, Polarity, max_resource};

/// A 1v1 (or larger) with fighters `spacing` apart along +X, everyone's
/// pool full and nothing on cooldown.
fn duel(team_size: usize, spacing: i32) -> Arena {
    let mut arena = Arena::practice(fixture(), team_size).unwrap();
    // Exact health in every test (ADR 0191 has its own).
    arena.health_permille = 0;
    for (index, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: index as i32 * spacing,
            z: 0,
        };
    }
    arena
}

fn cast(arena: &mut Arena, actor: usize, spell: SpellId, target: Option<usize>) -> Vec<ArenaEvent> {
    arena.fighters[actor].gcd_remaining = 0;
    arena.fighters[actor].set_resource(
        crate::classes::Resource::Mana,
        max_resource(
            crate::classes::Class::DEFAULT,
            crate::classes::Resource::Mana,
        ),
    );
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target,
    }])
}

/// Steps `ticks` idle ticks, returning every event.
fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn hits_on(events: &[ArenaEvent], target: usize) -> Vec<u32> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                target: hit,
                damage,
                ..
            } if hit == target => Some(damage),
            _ => None,
        })
        .collect()
}

fn aura_of(arena: &Arena, actor: usize, spell: SpellId) -> Option<Aura> {
    arena.fighters()[actor]
        .auras
        .iter()
        .find(|aura| aura.spell == spell)
        .copied()
}

/// The per-pulse amount and pulse count of `spell`'s first effect, an
/// over-time aura, from the data.
fn pulses(spell: &str) -> (u32, u32) {
    let spec = crate::auras::aura_spec(SpellId::named(spell), 0).unwrap();
    match spec.effect {
        AuraEffect::DamageOverTime {
            per_pulse,
            interval,
        }
        | AuraEffect::HealOverTime {
            per_pulse,
            interval,
        } => (per_pulse, spec.duration_ticks / interval),
        other => panic!("{spell} pulses nothing: {other:?}"),
    }
}

/// The damage-done or damage-taken percent `spell` applies, from the data.
fn modifier_percent(spell: &str) -> i32 {
    match SpellId::named(spell).spell().effects[0] {
        SpellEffect::DamageDone { percentage, .. }
        | SpellEffect::DamageTaken { percentage, .. } => i32::from(percentage),
        ref other => panic!("{spell} modifies no damage: {other:?}"),
    }
}

fn seconds(seconds: u32) -> u32 {
    seconds * TICKS_PER_SECOND as u32
}

#[test]
fn damage_over_time_pulses_its_whole_total_then_expires() {
    let mut arena = duel(1, 5_000);
    let events = cast(&mut arena, 0, SpellId::named("blight"), Some(1));
    assert!(hits_on(&events, 1).is_empty(), "nothing lands at once");
    let aura = aura_of(&arena, 1, SpellId::named("blight")).expect("a debuff on the target");
    // The duration and pulse count come from the data, so retuning Blight
    // keeps this test true.
    let duration = aura.spec().unwrap().duration_ticks;
    assert_eq!(aura.caster, 0);
    assert_eq!(aura.remaining_ticks, duration - 1);
    assert_eq!(aura.spec().unwrap().polarity, Polarity::Debuff);

    let events = idle(&mut arena, duration);
    let (per_pulse, count) = pulses("blight");
    assert!(count > 1, "Blight pulses more than once");
    assert_eq!(
        hits_on(&events, 1),
        vec![per_pulse; count as usize],
        "one pulse per interval"
    );
    assert!(events.iter().all(|event| match event {
        ArenaEvent::Hit { actor, .. } => *actor == 0,
        _ => true,
    }));
    assert_eq!(
        arena.fighters()[1].health,
        max_health(crate::classes::Class::DEFAULT) - per_pulse * count
    );
    assert_eq!(
        aura_of(&arena, 1, SpellId::named("blight")),
        None,
        "expired"
    );
    assert!(hits_on(&idle(&mut arena, seconds(2)), 1).is_empty());
}

#[test]
fn healing_over_time_restores_its_total_on_a_friend() {
    let mut arena = duel(2, 3_000);
    let start = max_health(crate::classes::Class::DEFAULT) * 40 / 100;
    arena.fighters[2].health = start;
    let (per_pulse, count) = pulses("wellspring");
    assert!(
        start + per_pulse * count < max_health(crate::classes::Class::DEFAULT),
        "nothing is clamped"
    );
    cast(&mut arena, 0, SpellId::named("wellspring"), Some(2));
    assert_eq!(
        aura_of(&arena, 2, SpellId::named("wellspring"))
            .unwrap()
            .spec()
            .unwrap()
            .polarity,
        Polarity::Buff
    );
    let events = idle(&mut arena, seconds(6));
    let healed: u32 = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                actor: 0,
                target: 2,
                amount,
                ..
            } => Some(amount),
            _ => None,
        })
        .sum();
    assert_eq!(healed, per_pulse * count);
    assert_eq!(arena.fighters()[2].health, start + per_pulse * count);
    // Not on an enemy.
    assert_eq!(
        cast(&mut arena, 0, SpellId::named("wellspring"), Some(1)),
        vec![ArenaEvent::Rejected {
            actor: 0,
            reason: Rejection::InvalidTarget
        }]
    );
}

#[test]
fn a_stun_stops_walking_turning_jumping_and_casting_until_it_ends() {
    let mut arena = duel(1, 5_000);
    arena.fighters[1].facing = 7;
    cast(&mut arena, 0, SpellId::named("clout"), Some(1));
    assert!(arena.fighters()[1].auras.controls().has(Control::Stun));
    let before = arena.fighters()[1].position;
    let events = arena.step(&[
        ArenaCommand::Move {
            actor: 1,
            x: 1000,
            z: 0,
        },
        ArenaCommand::Face {
            actor: 1,
            facing: 99,
        },
        ArenaCommand::Jump { actor: 1 },
    ]);
    assert_eq!(arena.fighters()[1].position, before, "walking ignored");
    assert_eq!(arena.fighters()[1].facing, 7, "turning ignored");
    assert_eq!(
        events,
        vec![ArenaEvent::Rejected {
            actor: 1,
            reason: Rejection::Stunned
        }]
    );
    assert_eq!(
        cast(&mut arena, 1, SpellId::named("pulse"), Some(0)),
        vec![ArenaEvent::Rejected {
            actor: 1,
            reason: Rejection::Stunned
        }]
    );
    assert_eq!(
        arena.can_cast(1, SpellId::named("pulse"), Some(0)),
        Err(Rejection::Stunned)
    );

    // Two seconds from the tick it landed, the target acts again.
    let landed = seconds(2) - 1;
    idle(&mut arena, landed - 2);
    assert!(arena.fighters()[1].auras.controls().lost_control());
    idle(&mut arena, 1);
    assert!(!arena.fighters()[1].auras.controls().lost_control());
    arena.step(&[ArenaCommand::Move {
        actor: 1,
        x: 1000,
        z: 0,
    }]);
    assert_eq!(arena.fighters()[1].position.x, before.x + MOVE_PER_TICK);
}

#[test]
fn a_stun_interrupts_a_cast_in_progress() {
    let mut arena = duel(1, 5_000);
    cast(&mut arena, 1, SpellId::named("rift_bolt"), Some(0));
    assert!(arena.fighters()[1].is_casting());
    cast(&mut arena, 0, SpellId::named("clout"), Some(1));
    let events = idle(&mut arena, 1);
    assert!(events.contains(&ArenaEvent::CastInterrupted {
        actor: 1,
        spell: SpellId::named("rift_bolt"),
        reason: InterruptReason::Stunned,
        by: None,
    }));
    assert!(!arena.fighters()[1].is_casting());
}

#[test]
fn any_damage_breaks_an_incapacitate_but_not_a_stun() {
    let mut arena = duel(1, 5_000);
    cast(&mut arena, 0, SpellId::named("slumber"), Some(1));
    idle(&mut arena, seconds(3) / 2);
    let incapacitated = aura_of(&arena, 1, SpellId::named("slumber")).expect("incapacitated");
    assert_eq!(
        incapacitated.spec().unwrap().effect,
        AuraEffect::Control(Control::Incapacitate)
    );
    assert!(arena.fighters()[1].auras.controls().lost_control());
    idle(&mut arena, seconds(1));
    assert!(
        aura_of(&arena, 1, SpellId::named("slumber")).is_some(),
        "lasts unhurt"
    );
    cast(&mut arena, 0, SpellId::named("pulse"), Some(1));
    assert_eq!(
        aura_of(&arena, 1, SpellId::named("slumber")),
        None,
        "damage broke it"
    );

    // A damage-over-time pulse breaks it too.
    let mut arena = duel(1, 5_000);
    cast(&mut arena, 0, SpellId::named("blight"), Some(1));
    cast(&mut arena, 0, SpellId::named("slumber"), Some(1));
    idle(&mut arena, seconds(3) / 2);
    assert!(aura_of(&arena, 1, SpellId::named("slumber")).is_some());
    idle(&mut arena, seconds(1));
    assert_eq!(aura_of(&arena, 1, SpellId::named("slumber")), None);

    // A stun survives damage.
    let mut arena = duel(1, 5_000);
    cast(&mut arena, 0, SpellId::named("clout"), Some(1));
    cast(&mut arena, 0, SpellId::named("pulse"), Some(1));
    assert!(aura_of(&arena, 1, SpellId::named("clout")).is_some());
}

#[test]
fn a_feared_fighter_runs_from_the_fearer_and_cannot_act() {
    let mut arena = duel(1, 5_000);
    cast(&mut arena, 0, SpellId::named("dread"), Some(1));
    idle(&mut arena, seconds(3) / 2);
    assert_eq!(arena.fighters()[1].auras.fear_source(), Some(0));
    let before = arena.fighters()[1].position;
    let events = arena.step(&[ArenaCommand::Move {
        actor: 1,
        x: -1000,
        z: 0,
    }]);
    let after = arena.fighters()[1].position;
    assert_eq!(after.x, before.x + MOVE_PER_TICK, "runs away along +X");
    assert_eq!(after.z, before.z);
    // Running toward +X faces a quarter turn clockwise from −Z.
    assert_eq!(arena.fighters()[1].facing, 49_152);
    assert!(events.contains(&ArenaEvent::Moved { actor: 1 }));
    assert_eq!(
        cast(&mut arena, 1, SpellId::named("mend"), Some(1)),
        vec![
            ArenaEvent::Moved { actor: 1 },
            ArenaEvent::Rejected {
                actor: 1,
                reason: Rejection::Stunned
            }
        ]
    );
    idle(&mut arena, seconds(4));
    assert_eq!(arena.fighters()[1].auras.fear_source(), None);
    let stopped = arena.fighters()[1].position;
    idle(&mut arena, 2);
    assert_eq!(arena.fighters()[1].position, stopped, "stops when it ends");
}

#[test]
fn a_silence_stops_spells_but_not_weapon_blows_and_breaks_casts() {
    let mut arena = duel(1, 4_000);
    cast(&mut arena, 1, SpellId::named("rift_bolt"), Some(0));
    cast(&mut arena, 0, SpellId::named("hush"), Some(1));
    let events = idle(&mut arena, 1);
    assert!(events.contains(&ArenaEvent::CastInterrupted {
        actor: 1,
        spell: SpellId::named("rift_bolt"),
        reason: InterruptReason::Silenced,
        by: None,
    }));
    assert_eq!(
        cast(&mut arena, 1, SpellId::named("pulse"), Some(0)),
        vec![ArenaEvent::Rejected {
            actor: 1,
            reason: Rejection::Silenced
        }]
    );
    let events = cast(&mut arena, 1, SpellId::named("haft_strike"), Some(0));
    assert_eq!(
        hits_on(&events, 0),
        vec![SpellId::named("haft_strike").spell().damage()]
    );
    // Walking is untouched.
    let before = arena.fighters()[1].position;
    arena.step(&[ArenaCommand::Move {
        actor: 1,
        x: 0,
        z: 1000,
    }]);
    assert_ne!(arena.fighters()[1].position, before);
}

#[test]
fn a_root_stops_walking_only() {
    let mut arena = duel(1, 5_000);
    cast(&mut arena, 0, SpellId::named("thornbind"), Some(1));
    let before = arena.fighters()[1].position;
    let events = arena.step(&[
        ArenaCommand::Move {
            actor: 1,
            x: 1000,
            z: 0,
        },
        ArenaCommand::Face {
            actor: 1,
            facing: 123,
        },
        ArenaCommand::Jump { actor: 1 },
    ]);
    assert_eq!(events, vec![ArenaEvent::Jumped { actor: 1 }]);
    assert_eq!(arena.fighters()[1].facing, 123);
    assert_eq!(arena.fighters()[1].position, before, "jumps in place");
    assert_eq!(arena.fighters()[1].momentum, Position { x: 0, z: 0 });
    idle(&mut arena, 40);
    let events = cast(&mut arena, 1, SpellId::named("pulse"), Some(0));
    assert_eq!(
        hits_on(&events, 0),
        vec![SpellId::named("pulse").spell().damage()]
    );
}

#[test]
fn a_disarm_stops_weapon_blows_only() {
    let mut arena = duel(1, 4_000);
    cast(&mut arena, 0, SpellId::named("wrench"), Some(1));
    assert_eq!(
        cast(&mut arena, 1, SpellId::named("haft_strike"), Some(0)),
        vec![ArenaEvent::Rejected {
            actor: 1,
            reason: Rejection::Disarmed
        }]
    );
    assert_eq!(
        arena.can_cast(1, SpellId::named("haft_strike"), Some(0)),
        Err(Rejection::Disarmed)
    );
    let events = cast(&mut arena, 1, SpellId::named("pulse"), Some(0));
    assert_eq!(
        hits_on(&events, 0),
        vec![SpellId::named("pulse").spell().damage()]
    );
}

#[test]
fn movement_effects_slow_and_quicken_walking() {
    let walk = |arena: &mut Arena| {
        let before = arena.fighters()[1].position.x;
        arena.step(&[ArenaCommand::Move {
            actor: 1,
            x: 1000,
            z: 0,
        }]);
        arena.fighters()[1].position.x - before
    };
    let mut arena = duel(1, 5_000);
    cast(&mut arena, 0, SpellId::named("hobble"), Some(1));
    assert_eq!(walk(&mut arena), MOVE_PER_TICK / 2);

    let mut arena = duel(1, 5_000);
    cast(&mut arena, 1, SpellId::named("quicken"), None);
    let quickened = aura_of(&arena, 1, SpellId::named("quicken")).unwrap();
    assert_eq!(quickened.caster, 1, "a self buff");
    assert_eq!(quickened.spec().unwrap().polarity, Polarity::Buff);
    assert_eq!(walk(&mut arena), MOVE_PER_TICK * 140 / 100);

    // Both at once: +40 and −50.
    cast(&mut arena, 0, SpellId::named("hobble"), Some(1));
    assert_eq!(walk(&mut arena), MOVE_PER_TICK * 90 / 100);
}

#[test]
fn modifiers_change_damage_done_and_taken() {
    let pulse = |arena: &mut Arena| hits_on(&cast(arena, 0, SpellId::named("pulse"), Some(1)), 1);
    let damage = SpellId::named("pulse").spell().damage();
    let scaled = |percent: i32| (i64::from(damage) * i64::from(100 + percent) / 100) as u32;
    let mut arena = duel(1, 4_000);
    cast(&mut arena, 0, SpellId::named("fervor"), None);
    assert_eq!(
        pulse(&mut arena),
        vec![scaled(modifier_percent("fervor"))],
        "more damage done"
    );

    let mut arena = duel(1, 4_000);
    cast(&mut arena, 0, SpellId::named("mark_of_ruin"), Some(1));
    assert_eq!(
        pulse(&mut arena),
        vec![scaled(modifier_percent("mark_of_ruin"))],
        "more damage taken"
    );

    let mut arena = duel(2, 3_000);
    cast(&mut arena, 3, SpellId::named("bulwark"), Some(1));
    assert_eq!(
        pulse(&mut arena),
        vec![scaled(modifier_percent("bulwark"))],
        "less damage taken"
    );
    assert!(modifier_percent("bulwark") < 0 && modifier_percent("fervor") > 0);

    // Over-time damage is modified too.
    let mut arena = duel(1, 4_000);
    cast(&mut arena, 0, SpellId::named("mark_of_ruin"), Some(1));
    cast(&mut arena, 0, SpellId::named("blight"), Some(1));
    let (per_pulse, _) = pulses("blight");
    assert_eq!(
        hits_on(&idle(&mut arena, seconds(1)), 1),
        vec![modified_damage(
            per_pulse,
            0,
            modifier_percent("mark_of_ruin")
        )]
    );
}

#[test]
fn the_fallen_lose_their_auras_and_restores_check_them() {
    let mut arena = duel(1, 4_000);
    cast(&mut arena, 0, SpellId::named("blight"), Some(1));
    cast(&mut arena, 0, SpellId::named("hobble"), Some(1));
    arena.fighters[1].health = 1;
    idle(&mut arena, seconds(1));
    assert_eq!(arena.fighters()[1].health, 0);
    assert!(arena.fighters()[1].auras.is_empty());

    // A restored fighter's auras must be ones the rules could hold.
    let mut fighters = duel(1, 4_000).fighters.clone();
    fighters[1].auras = Auras::from_list(&[Aura {
        spell: SpellId::named("clout"),
        effect: 0,
        caster: 0,
        remaining_ticks: seconds(2),
        amount: 0,
    }])
    .unwrap();
    assert!(Arena::restore(fixture(), 5, fighters.clone(), None).is_some());
    fighters[1].auras = Auras::from_list(&[Aura {
        spell: SpellId::named("clout"),
        effect: 0,
        caster: 2,
        remaining_ticks: 1,
        amount: 0,
    }])
    .unwrap();
    assert!(Arena::restore(fixture(), 5, fighters.clone(), None).is_none());
    fighters[1].auras = Auras::from_list(&[Aura {
        spell: SpellId::named("clout"),
        effect: 0,
        caster: 0,
        remaining_ticks: seconds(2) + 1,
        amount: 0,
    }])
    .unwrap();
    assert!(Arena::restore(fixture(), 5, fighters.clone(), None).is_none());
    fighters[1].auras = Auras::from_list(&[Aura {
        spell: SpellId::named("clout"),
        effect: 0,
        caster: 0,
        remaining_ticks: 1,
        amount: 0,
    }])
    .unwrap();
    fighters[1].health = 0;
    assert!(Arena::restore(fixture(), 5, fighters, None).is_none());
}

#[test]
fn effects_replay_identically() {
    let script = |arena: &mut Arena| {
        let mut hashes = Vec::new();
        for spell in [
            SpellId::named("blight"),
            SpellId::named("hobble"),
            SpellId::named("mark_of_ruin"),
            SpellId::named("dread"),
        ] {
            cast(arena, 0, spell, Some(1));
            for _ in 0..20 {
                arena.step(&[ArenaCommand::Move {
                    actor: 1,
                    x: 300,
                    z: -700,
                }]);
                hashes.push(arena.state_hash());
            }
        }
        hashes
    };
    let mut first = duel(1, 6_000);
    let mut second = first.clone();
    assert_eq!(script(&mut first), script(&mut second));
    assert_eq!(first, second);
}

#[test]
fn a_hub_world_clears_a_leavers_auras_and_feared_training_enemies_stand_still() {
    let mut world = Arena::hub();
    let player = world.join().unwrap();
    let dummy = world
        .slots()
        .iter()
        .position(|slot| slot.occupant == Occupant::TrainingEnemy)
        .unwrap();
    // Stand the player beside the dummy so every spell reaches.
    world.fighters[player].position = Position {
        x: world.fighters[dummy].position.x + 3_000,
        z: world.fighters[dummy].position.z,
    };
    world
        .position_history
        .reset_actor(player, world.fighters[player].position);
    let post = world.slots()[dummy];
    cast(&mut world, player, SpellId::named("dread"), Some(dummy));
    idle(&mut world, seconds(3) / 2 + 1);
    // The fear lands, but a training enemy never runs (ADR 0075).
    assert_eq!(world.fighters()[dummy].auras.fear_source(), Some(player));
    assert_eq!(world.fighters()[dummy].position, post.home);
    assert_eq!(world.fighters()[dummy].momentum, Position { x: 0, z: 0 });
    assert_eq!(world.fighters()[dummy].facing, post.home_facing);
    assert!(valid_hub_roster(
        world.slots(),
        world.fighters(),
        world.next_id()
    ));
    cast(&mut world, player, SpellId::named("quicken"), None);
    world.leave(player).unwrap();
    assert!(
        world.fighters()[dummy].auras.is_empty(),
        "the leaver's fear went with them"
    );
    assert!(valid_hub_roster(
        world.slots(),
        world.fighters(),
        world.next_id()
    ));
}

#[test]
fn binary_atan2_tracks_the_float_angle() {
    for step in 0..720 {
        let radians = f64::from(step) * std::f64::consts::TAU / 720.0;
        let (y, x) = (
            (radians.sin() * 100_000.0).round() as i64,
            (radians.cos() * 100_000.0).round() as i64,
        );
        let expected = (radians / std::f64::consts::TAU * 65_536.0).round() as i64;
        let got = i64::from(binary_atan2(y, x));
        let error = (got - expected).rem_euclid(65_536);
        let error = error.min(65_536 - error);
        assert!(error <= 64, "step {step}: {got} vs {expected}");
    }
    assert_eq!(binary_atan2(0, 0), 0);
}

#[test]
fn a_stun_root_or_incapacitate_holds_a_feared_fighter_in_place() {
    for holder in [
        SpellId::named("clout"),
        SpellId::named("thornbind"),
        SpellId::named("slumber"),
    ] {
        let mut arena = duel(1, 5_000);
        arena.fighters[1].auras = Auras::from_list(&[
            Aura {
                spell: SpellId::named("dread"),
                effect: 0,
                caster: 0,
                remaining_ticks: 100,
                amount: 0,
            },
            Aura {
                spell: holder,
                effect: 0,
                caster: 0,
                remaining_ticks: 50,
                amount: 0,
            },
        ])
        .unwrap();
        let before = arena.fighters()[1].position;
        idle(&mut arena, 3);
        assert_eq!(arena.fighters()[1].position, before, "{holder:?}");
    }
}

#[test]
fn a_hub_roster_refuses_auras_from_a_vacant_slot_and_a_block_drops_them() {
    let mut world = Arena::hub();
    let a = world.join().unwrap();
    let b = world.join().unwrap();
    world.fighters[b].position = world.fighters[a].position;
    cast(&mut world, a, SpellId::named("wellspring"), Some(b));
    assert_eq!(world.fighters()[b].auras.len(), 1);
    let mut slots = world.slots().to_vec();
    let mut fighters = world.fighters().to_vec();
    slots[a] = Slot::VACANT;
    fighters[a] = vacant_fighter();
    assert!(!valid_hub_roster(&slots, &fighters, world.next_id()));
    world.drop_aims(a, b);
    assert!(world.fighters()[b].auras.is_empty());
}

#[test]
fn nothing_moves_a_training_enemy_off_its_post() {
    // Whatever displaces a training enemy (a knockback, grip or charge the
    // rules may gain later, played here by hand), the tick ends with it back
    // on its post: on the ground, still, facing as placed (ADR 0075).
    let mut world = Arena::hub();
    let player = world.join().unwrap();
    let dummies: Vec<usize> = (0..world.slots().len())
        .filter(|&slot| world.slots()[slot].occupant == Occupant::TrainingEnemy)
        .collect();
    assert_eq!(dummies.len(), 4);
    for &dummy in &dummies {
        let fighter = &mut world.fighters[dummy];
        fighter.position.x += 2_500;
        fighter.position.z -= 1_000;
        fighter.height = 800;
        fighter.vertical_velocity = 40;
        fighter.momentum = Position { x: 120, z: -60 };
        fighter.facing = fighter.facing.wrapping_add(9_000);
    }
    // Their inputs are refused, as before: they never act.
    let mut inputs = vec![ActorInput::default(); world.fighters().len()];
    for &dummy in &dummies {
        inputs[dummy].movement = Some(Axes { x: 127, z: 0 });
        inputs[dummy].jump = true;
    }
    world.advance(&inputs);
    for &dummy in &dummies {
        let slot = world.slots()[dummy];
        let fighter = world.fighters()[dummy].clone();
        assert_eq!(fighter.motion(), crate::motion::Motion::standing(slot.home));
        assert_eq!(fighter.facing, slot.home_facing);
    }
    assert!(valid_hub_roster(
        world.slots(),
        world.fighters(),
        world.next_id()
    ));
    // A roster with a training enemy off its post is not a hub world's.
    let mut fighters = world.fighters().to_vec();
    fighters[dummies[0]].position.x += 1;
    assert!(!valid_hub_roster(world.slots(), &fighters, world.next_id()));
    let mut fighters = world.fighters().to_vec();
    fighters[dummies[0]].facing = fighters[dummies[0]].facing.wrapping_add(1);
    assert!(!valid_hub_roster(world.slots(), &fighters, world.next_id()));
    // Players still move.
    let before = world.fighters()[player].position;
    let mut inputs = vec![ActorInput::default(); world.fighters().len()];
    inputs[player].movement = Some(Axes { x: 127, z: 0 });
    world.advance(&inputs);
    assert_ne!(world.fighters()[player].position, before);
}

/// A fighter holds every resource of its class (ADR 0094), each starting,
/// regenerating and decaying by its own numbers from the data.
#[test]
fn every_resource_of_the_class_ticks_by_its_own_rates() {
    let resources = &crate::spells::class_kit(crate::classes::Class::DEFAULT).resources;
    assert!(!resources.is_empty() && resources.len() <= MAX_RESOURCES);
    let mut arena = duel(2, 5_000);
    let fresh = &arena.fighters()[0];
    assert_eq!(fresh.resources.len(), resources.len());
    for kit in resources {
        assert_eq!(
            fresh.resource(kit.resource),
            kit.start,
            "{:?}",
            kit.resource
        );
    }
    // Start every resource halfway, then idle one second: each moves by its
    // own regeneration and decay (regeneration first, clamped at the
    // maximum, then decay, stopping at 0) on the ticks they fall due.
    for kit in resources {
        arena.fighters[0].set_resource(kit.resource, kit.max / 2);
    }
    let from = arena.tick();
    idle(&mut arena, seconds(1));
    let due = |rate: Option<crate::spells::Regen>, tick: u64| {
        rate.filter(|rate| tick.is_multiple_of(rate.every_ticks))
            .map_or(0, |rate| rate.amount)
    };
    for kit in resources {
        let mut expected = kit.max / 2;
        for tick in from + 1..=arena.tick() {
            expected = (expected + due(kit.regen, tick)).min(kit.max);
            expected = expected.saturating_sub(due(kit.decay, tick));
        }
        assert_eq!(
            arena.fighters()[0].resource(kit.resource),
            expected,
            "{:?}",
            kit.resource
        );
    }
    // A resource the class lacks reads 0 and cannot be set.
    let missing = crate::classes::Resource::ALL
        .into_iter()
        .find(|resource| {
            crate::spells::class_kit(crate::classes::Class::DEFAULT)
                .slot(*resource)
                .is_none()
        })
        .unwrap();
    arena.fighters[0].set_resource(missing, 5);
    assert_eq!(arena.fighters()[0].resource(missing), 0);
    // The fallen regenerate nothing (fighter 2 falls; its teammate fights on).
    arena.fighters[2].health = 0;
    arena.fighters[2].set_resource(crate::classes::Resource::Mana, 0);
    idle(&mut arena, seconds(1));
    assert_eq!(arena.result(), None);
    assert_eq!(
        arena.fighters()[2].resource(crate::classes::Resource::Mana),
        0
    );
}

/// Restoring checks the resource list: one value per resource of the class,
/// each within its maximum.
#[test]
fn restore_refuses_a_wrong_resource_list() {
    let arena = duel(1, 5_000);
    let good = arena.fighters().to_vec();
    assert!(Arena::restore(fixture(), 0, good.clone(), None).is_some());
    let count = crate::spells::class_kit(crate::classes::Class::DEFAULT)
        .resources
        .len();
    let maxima: Vec<u32> = crate::spells::class_kit(crate::classes::Class::DEFAULT)
        .resources
        .iter()
        .map(|kit| kit.max)
        .collect();
    let mut over = maxima.clone();
    over[count - 1] += 1;
    let short = &maxima[..count - 1];
    let mut long = maxima.clone();
    long.push(0);
    for values in [over.as_slice(), short, long.as_slice()] {
        let Some(resources) = Resources::from_slice(values) else {
            assert!(values.len() > MAX_RESOURCES);
            continue;
        };
        let mut fighters = good.clone();
        fighters[0].resources = resources;
        assert!(
            Arena::restore(fixture(), 0, fighters, None).is_none(),
            "{values:?}"
        );
    }
    assert!(Resources::from_slice(&[0; MAX_RESOURCES + 1]).is_none());
    let full = Resources::from_slice(&maxima).unwrap();
    let mut fighters = good;
    fighters[0].resources = full;
    assert!(Arena::restore(fixture(), 0, fighters, None).is_some());
}

/// Health at scale in a match: a heal past the maximum clamps and reports
/// only what it restored, and damage never takes health below 0.
#[test]
fn heals_clamp_at_the_pool_and_damage_stops_at_zero() {
    let mut arena = duel(2, 3_000);
    let mend = SpellId::named("mend");
    arena.fighters[2].health = max_health(crate::classes::Class::DEFAULT) - 1;
    cast(&mut arena, 0, mend, Some(2));
    let mut healed = Vec::new();
    for _ in 0..mend.spell().cast_ticks {
        healed.extend(arena.step(&[]).into_iter().filter_map(|event| match event {
            ArenaEvent::Healed {
                target: 2, amount, ..
            } => Some(amount),
            _ => None,
        }));
    }
    assert!(mend.spell().heal() > 1);
    assert_eq!(healed, vec![1], "only the missing point");
    assert_eq!(
        arena.fighters()[2].health,
        max_health(crate::classes::Class::DEFAULT)
    );

    let mut arena = duel(1, 4_000);
    arena.fighters[1].health = 1;
    let events = cast(&mut arena, 0, SpellId::named("pulse"), Some(1));
    assert!(!hits_on(&events, 1).is_empty());
    assert_eq!(arena.fighters()[1].health, 0);
}

/// Each fighter casts only its own class's kit (ADR 0095): a PlagueDoctor
/// is refused a test-class spell, by the rules and by the read-only check,
/// whether pressed or held for the buffer, and nothing about it changes.
/// (Since its own kit replaced the shared one, Pulse is the test class's
/// too: it presses Numbroot Dart, an instant of its own.)
#[test]
fn a_fighter_cannot_cast_another_class_s_spell() {
    use crate::classes::Class;
    let mut arena = Arena::seated(fixture(), &[Class::PlagueDoctor, Class::Test]).unwrap();
    arena.fighters[0].position = Position { x: 0, z: 0 };
    arena.fighters[1].position = Position { x: 3_000, z: 0 };
    let blight = SpellId::named("blight");
    let pulse = SpellId::named("numbroot_dart");
    assert!(!arena.fighters()[0].knows(blight));
    assert!(!arena.fighters()[0].knows(SpellId::named("pulse")));
    assert!(arena.fighters()[1].knows(blight));
    assert_eq!(arena.can_cast(0, blight, Some(1)), Err(Rejection::NotInKit));
    assert_eq!(arena.can_cast(1, blight, Some(0)), Ok(()));
    let before = arena.fighters()[0].clone();
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: blight,
        target: Some(1),
    }]);
    assert_eq!(
        events,
        [ArenaEvent::Rejected {
            actor: 0,
            reason: Rejection::NotInKit
        }]
    );
    assert_eq!(arena.fighters()[0].resources, before.resources);
    assert!(aura_of(&arena, 1, blight).is_none());
    // Under the GCD with a buffer, it is refused rather than held.
    assert!(
        cast(&mut arena, 0, pulse, Some(1))
            .iter()
            .any(|event| matches!(event, ArenaEvent::Hit { actor: 0, .. }))
    );
    assert!(arena.fighters()[0].gcd_remaining > 0);
    let mut inputs = [ActorInput::default(), ActorInput::default()];
    inputs[0].action = Some(CastAction::Cast {
        spell: blight,
        target: Some(1),
    });
    inputs[0].cast_buffer_ticks = max_cast_buffer_ticks();
    arena.fighters[0].gcd_remaining = 2;
    let events = arena.advance(&inputs);
    assert!(events.contains(&ArenaEvent::Rejected {
        actor: 0,
        reason: Rejection::NotInKit
    }));
    assert_eq!(arena.fighters()[0].buffered_cast, None);
    // The test fighter's kit has it.
    let events = cast(&mut arena, 1, blight, Some(0));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    assert!(aura_of(&arena, 0, blight).is_some());
}

/// A match takes a playable class per seat (ADR 0095); each fighter gets
/// its class's health and resources, and an unseatable class is refused.
#[test]
fn seated_matches_take_a_playable_class_per_seat() {
    use crate::classes::Class;
    use crate::spells::class_kit;
    assert_eq!(
        Arena::seated(fixture(), &[Class::DEFAULT; 2]),
        Arena::practice(fixture(), 1)
    );
    let arena = Arena::seated(
        fixture(),
        &[
            Class::PlagueDoctor,
            Class::Test,
            Class::Test,
            Class::PlagueDoctor,
        ],
    )
    .unwrap();
    for (fighter, class) in arena.fighters().iter().zip([
        Class::PlagueDoctor,
        Class::Test,
        Class::Test,
        Class::PlagueDoctor,
    ]) {
        let kit = class_kit(class);
        assert_eq!(fighter.class, class);
        assert_eq!(fighter.health, kit.max_health);
        assert_eq!(fighter.kit(), kit.spells.as_slice());
        let start: Vec<u32> = kit.resources.iter().map(|r| r.start).collect();
        assert_eq!(fighter.resources.as_slice(), start.as_slice());
    }
    for classes in [
        &[Class::Test][..],
        &[Class::Test; 3][..],
        &[][..],
        &[Class::Test; 8][..],
    ] {
        assert_eq!(Arena::seated(fixture(), classes), None, "{classes:?}");
    }
    // Restoring would refuse a fighter of a class nobody may play; every
    // roster class is playable since the Wildkeeper, the Bloodbinder and
    // the Tidesinger, so the shipped data has none to try.
}
