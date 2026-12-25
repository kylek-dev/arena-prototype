//! Behaviour tests for the Gladiator's kit (Phase 3 step b,
//! docs/classes/gladiator.md): one test per ability proving its main
//! effect, the passives (Two-Handed Arc's swings, Spectacle, the Momentum
//! gains and decay) and the kit's signature interactions (Millwheel
//! catching marked enemies, Champion's Guard parries building Momentum,
//! Decapitate's two windows, Roar of the Stands empowering Vaulting
//! Strike, Guardbreaker breaking every shield and purging one buff).
//!
//! The class is not playable yet (step c), so, as the melee tests do, a
//! Gladiator is seated by hand in a match of the melee fixture, whose kit
//! has the weapons, shields, buffs and controls the tests need from an
//! opponent. They run on the shipped data and read every number from it
//! (damage, costs, gains, durations, percentages), so retuning the class
//! keeps them true; only the kit's design (what each ability does) is
//! fixed here.

use super::*;
use crate::data::GainTrigger;
use crate::map::fixture;
use crate::resources::GainRule;
use crate::spells::SpellCondition;

const GLADIATOR: Class = Class::Gladiator;
/// Where the Gladiator stands, mid-floor of the fixture with open floor
/// 15 m around; it faces −Z
/// (facing 0), so "in front" is toward −Z.
const AT: Position = Position { x: 0, z: 0 };

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

/// `AT` moved by `(dx, dz)` millimetres.
fn near(dx: i32, dz: i32) -> Position {
    Position {
        x: AT.x + dx,
        z: AT.z + dz,
    }
}

/// A `team_size` match of the melee fixture with a Gladiator in seat 0 at
/// `AT` facing −Z, auto attacks off. Its allies (even actors) stand well
/// behind it and its enemies (odd actors) 1.5 m in front, side by side,
/// within melee reach.
fn duel(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    // Exact health in every test (ADR 0191 has its own).
    arena.health_permille = 0;
    arena.fighters[0] = Combatant::of_class(GLADIATOR, AT, 0);
    for actor in 1..arena.fighters.len() {
        arena.fighters[actor].position = if actor % 2 == 1 {
            near([0, 1_200, -1_200][actor / 2], -1_500)
        } else {
            near(1_500 * actor as i32, 12_000)
        };
        // Enemies face the Gladiator (+Z).
        arena.fighters[actor].facing = if actor % 2 == 1 { HALF_TURN } else { 0 };
    }
    arena
}

/// Clears `actor`'s GCD and `key`'s cooldown and casts it at `target`
/// this tick; this tick's events, refusing any rejection.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let events = try_cast(arena, actor, key, target);
    assert_eq!(rejected(&events), None, "{key}: {events:?}");
    events
}

fn try_cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell(key).index()] = 0;
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }])
}

fn rejected(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

/// `(actor, target, damage)` of each hit of `key`.
fn hits(events: &[ArenaEvent], key: &str) -> Vec<(usize, usize, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                source: Source::Spell(s),
                ..
            } if s == spell(key) => Some((actor, target, damage)),
            _ => None,
        })
        .collect()
}

/// `(actor, target, damage)` of each weapon swing.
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

fn momentum(arena: &Arena) -> u32 {
    arena.fighters[0].resource(Resource::Momentum)
}

fn set_momentum(arena: &mut Arena, value: u32) {
    arena.fighters[0].set_resource(Resource::Momentum, value);
}

/// The Momentum `key` costs.
fn cost(key: &str) -> u32 {
    spell(key)
        .spell()
        .resource_costs
        .iter()
        .find(|cost| cost.resource == Resource::Momentum)
        .map_or(0, |cost| cost.amount)
}

/// `key`'s effects.
fn effects(key: &str) -> Vec<SpellEffect> {
    spell(key).spell().effects.clone()
}

/// The amount of `key`'s first direct damage effect.
fn damage(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} deals damage"))
}

/// The damage of each branch of `key`'s conditional blow: `(then, else)`.
fn branches(key: &str) -> (u32, u32) {
    let first = |list: &[SpellEffect]| {
        list.iter()
            .find_map(|effect| match effect {
                SpellEffect::Damage { amount, .. } => Some(*amount),
                _ => None,
            })
            .unwrap_or(0)
    };
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Conditional {
                effects, otherwise, ..
            } => Some((first(effects), first(otherwise))),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} has a conditional blow"))
}

/// The Momentum `key` grants by its own effect.
fn grants(key: &str) -> u32 {
    effects(key)
        .iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: Resource::Momentum,
                amount,
                ..
            } => *amount,
            _ => 0,
        })
        .sum()
}

/// The percentage of `key`'s first effect of the given kind.
fn percent_of(key: &str, kind: fn(&SpellEffect) -> Option<i16>) -> i32 {
    i32::from(
        effects(key)
            .iter()
            .find_map(kind)
            .unwrap_or_else(|| panic!("{key} has the modifier")),
    )
}

fn damage_taken(effect: &SpellEffect) -> Option<i16> {
    match effect {
        SpellEffect::DamageTaken { percentage, .. } => Some(*percentage),
        _ => None,
    }
}

fn damage_done(effect: &SpellEffect) -> Option<i16> {
    match effect {
        SpellEffect::DamageDone { percentage, .. } => Some(*percentage),
        _ => None,
    }
}

/// `amount` changed by `percent` (as the damage pipeline rounds: down).
fn scaled(amount: u32, percent: i32) -> u32 {
    (i64::from(amount) * i64::from(100 + percent) / 100) as u32
}

/// The Gladiator's gain rules with `trigger`.
fn rules(trigger: GainTrigger) -> Vec<&'static GainRule> {
    class_kit(GLADIATOR)
        .gains
        .iter()
        .filter(|rule| rule.trigger == trigger)
        .collect()
}

/// The amount of the Gladiator's one gain rule with `trigger` (and, when
/// given, for ability `key`).
fn gain(trigger: GainTrigger, key: Option<&str>) -> u32 {
    let found: Vec<_> = rules(trigger)
        .into_iter()
        .filter(|rule| key.is_none_or(|key| rule.abilities.contains(&spell(key))))
        .collect();
    assert_eq!(found.len(), 1, "one {trigger:?} rule for {key:?}");
    found[0].amount
}

fn holds(arena: &Arena, unit: usize, key: &str) -> bool {
    arena.fighters[unit]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key))
}

// ---- The attack input and Two-Handed Arc ---------------------------------

/// The attack input (ADR 0125) engages the Gladiator's greatsword with the
/// chosen enemy, with no cast and no GCD, and its swings go there rather
/// than to a nearer enemy.
#[test]
fn the_attack_input_engages_the_greatsword() {
    assert_eq!(class_kit(GLADIATOR).attack, Some(Attack::Weapon));
    let mut arena = duel(2);
    arena.set_auto_attacks(true);
    let reach = crate::data::CombatData::embedded().rules().melee_reach_mm as i32;
    arena.fighters[1].position = near(0, -reach);
    arena.fighters[3].position = near(0, -500);
    // Enemy 3, nearer, would be picked; the attack input chooses 1.
    let events = arena.step(&[ArenaCommand::Attack {
        actor: 0,
        target: 1,
    }]);
    assert_eq!(rejected(&events), None);
    assert!(!events.iter().any(|event| matches!(
        event,
        ArenaEvent::CastStarted { actor: 0, .. } | ArenaEvent::CastCompleted { actor: 0, .. }
    )));
    assert_eq!(arena.fighters[0].gcd_remaining, 0);
    let swing = class_kit(GLADIATOR).auto_attack.unwrap();
    assert_eq!(
        swings(&events)
            .into_iter()
            .filter(|&(actor, ..)| actor == 0)
            .collect::<Vec<_>>(),
        [(0, 1, swing.damage)]
    );
    assert_eq!(
        arena.fighters[0].engaged,
        Some(Engaged {
            actor: 1,
            chosen: true
        })
    );
}

/// Two-Handed Arc: a swing every swing time for its damage, at one enemy,
/// each granting the swing's Momentum.
#[test]
fn two_handed_arc_swings_slowly_and_builds_momentum() {
    let swing = class_kit(GLADIATOR).auto_attack.unwrap();
    let per_swing = gain(GainTrigger::OnSwing, None);
    let mut arena = duel(1);
    // A caster opponent: no swings of its own to take.
    arena.fighters[1] = Combatant::of_class(Class::Test, near(0, -1_500), HALF_TURN);
    arena.set_auto_attacks(true);
    arena.fighters[0].engaged = crate::auto_attacks::on(1);
    let events = idle(&mut arena, swing.swing_ticks * 2 + 1);
    let mine: Vec<_> = swings(&events)
        .into_iter()
        .filter(|&(actor, ..)| actor == 0)
        .collect();
    assert_eq!(mine, [(0, 1, swing.damage); 3]);
    assert_eq!(momentum(&arena), 3 * per_swing);
}

/// Momentum from enemy blows: +3 for each enemy swing and weapon ability
/// that strikes, nothing for a spell.
#[test]
fn enemy_weapon_blows_build_momentum_and_spells_do_not() {
    let struck = gain(GainTrigger::OnSwingTaken, None);
    let blow = gain(GainTrigger::OnWeaponBlowTaken, None);
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_cleave", 0);
    assert_eq!(momentum(&arena), blow);
    cast(&mut arena, 1, "pulse", 0);
    assert_eq!(momentum(&arena), blow, "Pulse is no weapon blow");
    // The enemy's swing; the Gladiator does not attack back.
    arena.set_auto_attacks(true);
    arena.fighters[1].engaged = crate::auto_attacks::on(0);
    let events = idle(&mut arena, 5);
    let taken = swings(&events)
        .iter()
        .filter(|&&(actor, target, _)| actor == 1 && target == 0)
        .count() as u32;
    assert_eq!(taken, 1, "{events:?}");
    assert_eq!(momentum(&arena), blow + struck);
}

/// Momentum decays only out of combat: nothing for the out-of-combat wait
/// after the last blow, then its amount every interval.
#[test]
fn momentum_decays_only_out_of_combat() {
    let kit =
        &class_kit(GLADIATOR).resources[class_kit(GLADIATOR).slot(Resource::Momentum).unwrap()];
    let decay = kit.decay.expect("Momentum decays");
    assert_eq!(kit.decay_when, crate::data::DecayWhen::OutOfCombat);
    let mut arena = duel(1);
    cast(&mut arena, 0, "sweeping_cut", 1);
    let start = 4 * decay.amount;
    set_momentum(&mut arena, start);
    idle(&mut arena, kit.decay_after - 1);
    assert_eq!(momentum(&arena), start, "still in combat");
    idle(&mut arena, 1 + decay.every_ticks as u32 * 2);
    let lost = start - momentum(&arena);
    assert!(
        (decay.amount..=decay.amount * 3).contains(&lost),
        "lost {lost} of {start}"
    );
    // A blow puts it back in combat: the decay waits again.
    cast(&mut arena, 0, "sweeping_cut", 1);
    let after = momentum(&arena);
    idle(&mut arena, kit.decay_after - 1);
    assert_eq!(momentum(&arena), after);
}

// ---- Damage & Burst -------------------------------------------------------

#[test]
fn sweeping_cut_strikes_and_builds_momentum() {
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "sweeping_cut", 1);
    assert_eq!(
        hits(&events, "sweeping_cut"),
        [(0, 1, damage("sweeping_cut"))]
    );
    assert_eq!(momentum(&arena), grants("sweeping_cut"));
    assert!(grants("sweeping_cut") > 0);
}

/// Crowd-Pleaser spends its Momentum and hits harder against a stunned
/// target (Skull Ringer first).
#[test]
fn crowd_pleaser_spends_and_hits_harder_on_a_stunned_target() {
    let (stunned, plain) = branches("crowd_pleaser");
    assert!(stunned > plain);
    let mut arena = duel(1);
    set_momentum(&mut arena, cost("crowd_pleaser") - 1);
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "crowd_pleaser", 1)),
        Some(Rejection::NotEnoughResource)
    );
    set_momentum(&mut arena, 100);
    let events = cast(&mut arena, 0, "crowd_pleaser", 1);
    assert_eq!(hits(&events, "crowd_pleaser"), [(0, 1, plain)]);
    assert_eq!(momentum(&arena), 100 - cost("crowd_pleaser"));
    cast(&mut arena, 0, "skull_ringer", 1);
    set_momentum(&mut arena, 100);
    let events = cast(&mut arena, 0, "crowd_pleaser", 1);
    assert_eq!(hits(&events, "crowd_pleaser"), [(0, 1, stunned)]);
}

/// Roar of the Stands, off the GCD: more damage done and Momentum gains
/// raised for its duration.
#[test]
fn roar_of_the_stands_raises_damage_and_momentum_gains() {
    let mut arena = duel(1);
    cast(&mut arena, 0, "roar_of_the_stands", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let gain_percent = effects("roar_of_the_stands")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::ResourceRates { rates, .. } if rates.resource == Resource::Momentum => {
                Some(i32::from(rates.gain_percent))
            }
            _ => None,
        })
        .expect("Roar raises Momentum gains");
    let events = cast(&mut arena, 0, "sweeping_cut", 1);
    assert_eq!(
        hits(&events, "sweeping_cut"),
        [(
            0,
            1,
            scaled(
                damage("sweeping_cut"),
                percent_of("roar_of_the_stands", damage_done)
            )
        )]
    );
    assert_eq!(
        momentum(&arena),
        scaled(grants("sweeping_cut"), gain_percent)
    );
}

/// Millwheel's signature: a channel whose pulses strike the target and the
/// enemies carrying the Gladiator's Heel Cutter, never an unmarked enemy
/// beside them.
#[test]
fn millwheel_strikes_the_target_and_marked_enemies_only() {
    let pulses = spell("millwheel").spell().channel.as_ref().unwrap().pulses;
    let mut arena = duel(3);
    arena.fighters[1].position = near(0, -1_500);
    arena.fighters[3].position = near(1_500, 0);
    arena.fighters[5].position = near(-1_500, 0);
    set_momentum(&mut arena, 100);
    cast(&mut arena, 0, "heel_cutter", 3);
    cast(&mut arena, 0, "millwheel", 1);
    let events = idle(&mut arena, spell("millwheel").spell().cast_ticks + 2);
    let struck = |unit: usize| {
        hits(&events, "millwheel")
            .iter()
            .filter(|&&(actor, target, amount)| {
                actor == 0 && target == unit && amount == damage("millwheel")
            })
            .count() as u32
    };
    assert_eq!(struck(1), pulses, "the target");
    assert_eq!(struck(3), pulses, "marked by Heel Cutter");
    assert_eq!(struck(5), 0, "unmarked");
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::CastCompleted { actor: 0, spell: s, .. } if *s == spell("millwheel")
    )));
}

/// `key`'s health windows from its cast conditions: `(above, below)`, the
/// percentages its target must be above or below.
fn windows(key: &str) -> (u32, u32) {
    fn scan(conditions: &[SpellCondition], found: &mut (Option<u32>, Option<u32>)) {
        for condition in conditions {
            match condition {
                SpellCondition::TargetHealthAbove(percent) => found.0 = Some(u32::from(*percent)),
                SpellCondition::TargetHealthBelow(percent) => found.1 = Some(u32::from(*percent)),
                SpellCondition::Any(inner) | SpellCondition::All(inner) => scan(inner, found),
                _ => {}
            }
        }
    }
    let mut found = (None, None);
    scan(&spell(key).spell().conditions, &mut found);
    (
        found.0.expect("an upper window"),
        found.1.expect("a lower window"),
    )
}

/// Decapitate's bookends, at its windows read from its conditions:
/// refused at each threshold (strict) and between them; above the upper
/// one it deals its opener damage, below the lower one its finisher.
#[test]
fn decapitate_works_only_near_full_health_or_nearly_beaten() {
    let (opener, finisher) = branches("decapitate");
    let (above, below) = windows("decapitate");
    assert!(below < above);
    // The blow's own condition is the upper window.
    assert!(effects("decapitate").iter().any(|effect| matches!(
        effect,
        SpellEffect::Conditional { condition: SpellCondition::TargetHealthAbove(p), .. }
            if u32::from(*p) == above
    )));
    let pool = max_health(Class::TestMelee);
    let at = |percent: u32| pool * percent / 100;
    let mut arena = duel(1);
    let refused = |arena: &mut Arena, health: u32| {
        arena.fighters[1].health = health;
        set_momentum(arena, 100);
        assert!(
            rejected(&try_cast(arena, 0, "decapitate", 1)).is_some(),
            "at {health}"
        );
        assert_eq!(momentum(arena), 100, "a refused cast costs nothing");
    };
    refused(&mut arena, at(above));
    refused(&mut arena, (at(above) + at(below)) / 2);
    refused(&mut arena, at(below));
    // Above: the opener.
    arena.fighters[1].health = at(above) + 1;
    set_momentum(&mut arena, 100);
    let events = cast(&mut arena, 0, "decapitate", 1);
    assert_eq!(hits(&events, "decapitate"), [(0, 1, opener)]);
    // Below: the finisher, which kills what it out-hits.
    let low = at(below) - 1;
    arena.fighters[1].health = low;
    set_momentum(&mut arena, 100);
    let events = cast(&mut arena, 0, "decapitate", 1);
    let dealt = hits(&events, "decapitate");
    assert_eq!(dealt.len(), 1);
    assert_eq!(dealt[0].2, finisher.min(low));
    assert_eq!(arena.fighters[1].health, low.saturating_sub(finisher));
}

// ---- Crowd Control & Disruption --------------------------------------------

/// Pommel Crack interrupts a cast and locks its school; Spectacle grants
/// Momentum for the stopped cast only.
#[test]
fn pommel_crack_interrupts_and_the_crowd_cheers() {
    let cheer = gain(GainTrigger::OnInterrupt, Some("pommel_crack"));
    let mut arena = duel(1);
    cast(&mut arena, 1, "rift_bolt", 0);
    assert!(arena.fighters[1].active_cast.is_some());
    let events = cast(&mut arena, 0, "pommel_crack", 1);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::CastInterrupted {
            actor: 1,
            reason: InterruptReason::Interrupted,
            ..
        }
    )));
    assert_eq!(
        hits(&events, "pommel_crack"),
        [(0, 1, damage("pommel_crack"))]
    );
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    assert!(arena.can_cast(1, spell("rift_bolt"), Some(0)).is_err());
    assert_eq!(momentum(&arena), cheer);
    // Nothing to stop: no cheer.
    let mut arena = duel(1);
    cast(&mut arena, 0, "pommel_crack", 1);
    assert_eq!(momentum(&arena), 0);
}

/// Skull Ringer: its blow and a stun damage does not break; Spectacle pays
/// back part of its cost.
#[test]
fn skull_ringer_stuns_and_the_crowd_cheers() {
    let cheer = gain(GainTrigger::OnControlLanded, Some("skull_ringer"));
    let mut arena = duel(1);
    set_momentum(&mut arena, 50);
    let events = cast(&mut arena, 0, "skull_ringer", 1);
    assert_eq!(
        hits(&events, "skull_ringer"),
        [(0, 1, damage("skull_ringer"))]
    );
    let duration = effects("skull_ringer")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl {
                control: Control::Stun,
                duration_ticks,
                ..
            } => Some(*duration_ticks),
            _ => None,
        })
        .unwrap();
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::ControlApplied { actor: 0, target: 1, control: Control::Stun, duration_ticks, .. }
            if *duration_ticks == duration
    )));
    assert_eq!(momentum(&arena), 50 - cost("skull_ringer") + cheer);
    cast(&mut arena, 0, "sweeping_cut", 1);
    assert!(holds(&arena, 1, "skull_ringer"), "damage does not break it");
}

/// Fistful of Sand: a blind that any damage breaks; Spectacle cheers when
/// it lands and not when diminishing returns make the enemy immune.
#[test]
fn fistful_of_sand_blinds_until_struck_and_cheers_only_when_it_lands() {
    let cheer = gain(GainTrigger::OnControlLanded, Some("fistful_of_sand"));
    let mut arena = duel(1);
    // From beyond melee reach, within its own range.
    arena.fighters[1].position = near(0, -4_500);
    let events = cast(&mut arena, 0, "fistful_of_sand", 1);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::ControlApplied {
            actor: 0,
            target: 1,
            control: Control::Incapacitate,
            ..
        }
    )));
    assert_eq!(momentum(&arena), cheer);
    arena.fighters[1].position = near(0, -1_500);
    let events = cast(&mut arena, 0, "sweeping_cut", 1);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::ControlBroken {
            target: 1,
            control: Control::Incapacitate,
            ..
        }
    )));
    // Again and again until diminishing returns refuse it: that one cheers
    // nothing.
    let mut immune = false;
    for _ in 0..8 {
        let before = momentum(&arena);
        let events = cast(&mut arena, 0, "fistful_of_sand", 1);
        let resisted = events
            .iter()
            .any(|event| matches!(event, ArenaEvent::ControlResisted { target: 1, .. }));
        if resisted {
            assert_eq!(momentum(&arena), before, "an immune enemy is no show");
            immune = true;
            break;
        }
        assert_eq!(momentum(&arena), before + cheer);
        cast(&mut arena, 0, "pommel_crack", 1);
        set_momentum(&mut arena, 0);
    }
    assert!(immune, "diminishing returns refuse the blind in the end");
}

/// Heel Cutter: its blow and a slow on the target.
#[test]
fn heel_cutter_slows() {
    let slow = effects("heel_cutter")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::MovementSpeed { percentage, .. } => Some(i32::from(*percentage)),
            _ => None,
        })
        .unwrap();
    assert!(slow < 0);
    let mut arena = duel(1);
    set_momentum(&mut arena, cost("heel_cutter"));
    let events = cast(&mut arena, 0, "heel_cutter", 1);
    assert_eq!(
        hits(&events, "heel_cutter"),
        [(0, 1, damage("heel_cutter"))]
    );
    assert_eq!(arena.fighters[1].speed_percent(), 100 + slow);
    assert_eq!(momentum(&arena), 0);
}

/// Broadside: the enemies in its frontal cone are knocked straight back
/// and no damage is dealt; one behind is not; Spectacle cheers once for
/// the cast, not per enemy.
#[test]
fn broadside_knocks_back_the_enemies_in_front_and_cheers_once() {
    let cheer = gain(GainTrigger::OnUnitMoved, Some("broadside"));
    let distance = effects("broadside")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Knockback { distance_mm, .. } => Some(*distance_mm as i64),
            _ => None,
        })
        .unwrap();
    let mut arena = duel(3);
    arena.fighters[1].position = near(0, -1_500);
    arena.fighters[3].position = near(1_000, -1_500);
    arena.fighters[5].position = near(0, 1_500);
    let before: Vec<i64> = [1, 3, 5]
        .map(|unit| arena.fighters[unit].position.distance_squared(AT))
        .into_iter()
        .collect();
    let events = cast(&mut arena, 0, "broadside", 0);
    let mut all = events.clone();
    all.extend(idle(&mut arena, 30));
    let moved: Vec<usize> = all
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Displaced {
                actor: 0, target, ..
            } => Some(target),
            _ => None,
        })
        .collect();
    assert_eq!(moved, [1, 3]);
    assert!(
        !all.iter()
            .any(|event| matches!(event, ArenaEvent::Hit { actor: 0, .. }))
    );
    for (index, unit) in [1, 3].into_iter().enumerate() {
        let far = (arena.fighters[unit].position.distance_squared(AT) as f64).sqrt() as i64;
        let was = (before[index] as f64).sqrt() as i64;
        assert!(
            far - was > distance * 9 / 10,
            "{unit} moved {} of {distance}",
            far - was
        );
    }
    assert_eq!(arena.fighters[5].position, near(0, 1_500), "behind");
    assert_eq!(momentum(&arena), cheer);
}

// ---- Defensives -------------------------------------------------------------

/// Champion's Guard's signature: enemy weapon blows from the front are
/// parried, each parry building Momentum; a swing from behind still lands,
/// lowered like every other damage taken.
#[test]
fn champions_guard_parries_the_front_and_each_parry_builds_momentum() {
    let parry = effects("champions_guard")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Proc { rule, .. } => rule.effects.iter().find_map(|inner| match inner {
                SpellEffect::GainResource {
                    resource: Resource::Momentum,
                    amount,
                    ..
                } => Some(*amount),
                _ => None,
            }),
            _ => None,
        })
        .expect("a parry builds Momentum");
    let lowered = percent_of("champions_guard", damage_taken);
    let mut arena = duel(2);
    arena.fighters[1].position = near(0, -1_500);
    arena.fighters[3].position = near(0, 1_500);
    arena.fighters[3].facing = 0;
    cast(&mut arena, 0, "champions_guard", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    // Only the enemies attack.
    arena.set_auto_attacks(true);
    for enemy in [1, 3] {
        arena.fighters[enemy].engaged = crate::auto_attacks::on(0);
    }
    let events = idle(&mut arena, 5);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::Parried {
            actor: 1,
            target: 0,
            source: Source::AutoAttack
        }
    )));
    let swing = class_kit(Class::TestMelee).auto_attack.unwrap().damage;
    assert_eq!(
        swings(&events)
            .into_iter()
            .filter(|&(_, target, _)| target == 0)
            .collect::<Vec<_>>(),
        [(3, 0, scaled(swing, lowered))],
        "only the swing from behind lands, lowered"
    );
    // A weapon ability from the front is parried too.
    arena.set_auto_attacks(false);
    let events = cast(&mut arena, 1, "test_cleave", 0);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::Parried {
            actor: 1,
            target: 0,
            ..
        }
    )));
    assert_eq!(
        momentum(&arena),
        2 * parry + gain(GainTrigger::OnSwingTaken, None)
    );
}

/// Grit: damage taken lowered, and each hit taken under it builds Momentum.
#[test]
fn grit_lowers_damage_taken_and_hits_build_momentum() {
    let extra = rules(GainTrigger::OnDamageTaken)
        .into_iter()
        .find(|rule| rule.while_aura == Some(spell("grit")))
        .expect("Grit's rule")
        .amount;
    let pulse = SpellId::attack().spell().damage();
    let mut arena = duel(1);
    let events = cast(&mut arena, 1, "pulse", 0);
    assert_eq!(hits(&events, "pulse"), [(1, 0, pulse)]);
    assert_eq!(momentum(&arena), 0);
    cast(&mut arena, 0, "grit", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let events = cast(&mut arena, 1, "pulse", 0);
    assert_eq!(
        hits(&events, "pulse"),
        [(1, 0, scaled(pulse, percent_of("grit", damage_taken)))]
    );
    assert_eq!(momentum(&arena), extra);
}

/// Victor's Draught: a heal at once and more over time, for its Momentum.
#[test]
fn victors_draught_heals_at_once_and_over_time() {
    let (heal, total, duration) =
        effects("victors_draught")
            .iter()
            .fold((0, 0, 0), |(heal, total, duration), effect| match effect {
                SpellEffect::Heal { amount, .. } => (*amount, total, duration),
                SpellEffect::HealOverTime {
                    total_heal,
                    duration_ticks,
                    ..
                } => (heal, *total_heal, *duration_ticks),
                _ => (heal, total, duration),
            });
    assert!(heal > 0 && total > 0);
    let mut arena = duel(1);
    arena.fighters[0].health = 5_000;
    set_momentum(&mut arena, cost("victors_draught"));
    let mut events = cast(&mut arena, 0, "victors_draught", 0);
    assert_eq!(arena.fighters[0].health, 5_000 + heal);
    events.extend(idle(&mut arena, duration + 2));
    let healed: u32 = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                actor: 0,
                target: 0,
                amount,
                ..
            } => Some(amount),
            _ => None,
        })
        .sum();
    assert_eq!(healed, heal + total);
    assert_eq!(arena.fighters[0].health, 5_000 + heal + total);
    assert_eq!(momentum(&arena), 0);
}

// ---- Mobility ---------------------------------------------------------------

/// Headlong: a rush to an enemy between its minimum and maximum range that
/// stops in front of it and builds Momentum; refused too close or rooted.
#[test]
fn headlong_rushes_to_the_enemy_and_builds_momentum() {
    let def = spell("headlong").spell();
    let stop = effects("headlong")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::SelfMove {
                goal: crate::forced::SelfGoal::Target { stop_mm },
                ..
            } => Some(i64::from(*stop_mm)),
            _ => None,
        })
        .expect("Headlong charges");
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -(i32::from(def.min_range) - 1_000));
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "headlong", 1)),
        Some(Rejection::TooClose)
    );
    let far = near(0, -(i32::from(def.min_range) + 4_000));
    arena.fighters[1].position = far;
    cast(&mut arena, 0, "headlong", 1);
    assert_eq!(momentum(&arena), grants("headlong"));
    idle(&mut arena, 60);
    let gap = (arena.fighters[0].position.distance_squared(far) as f64).sqrt() as i64;
    assert!(
        (gap - stop).abs() <= 300,
        "stopped {gap} mm away, not {stop}"
    );
    // Rooted: refused.
    let mut arena = duel(1);
    arena.fighters[1].position = far;
    cast(&mut arena, 1, "test_pin", 0);
    assert_eq!(
        rejected(&try_cast(&mut arena, 0, "headlong", 1)),
        Some(Rejection::Rooted)
    );
}

/// Vaulting Strike's signature: a leap to a ground point that builds no
/// Momentum and deals nothing, unless Roar of the Stands empowers it: then
/// its landing strikes the enemies around the point.
#[test]
fn vaulting_strike_leaps_and_strikes_only_during_roar() {
    let def = spell("vaulting_strike").spell();
    let point = near(0, -(i32::from(def.min_range) + 2_000));
    let leap = |roar: bool| {
        let mut arena = duel(3);
        arena.fighters[1].position = Position {
            x: point.x + 1_000,
            z: point.z,
        };
        arena.fighters[3].position = Position {
            x: point.x - 1_000,
            z: point.z,
        };
        arena.fighters[5].position = Position {
            x: point.x,
            z: point.z - 6_000,
        };
        if roar {
            cast(&mut arena, 0, "roar_of_the_stands", 0);
        }
        arena.fighters[0].gcd_remaining = 0;
        let mut events = arena.step(&[ArenaCommand::CastAt {
            actor: 0,
            spell: spell("vaulting_strike"),
            point,
        }]);
        assert_eq!(rejected(&events), None, "{events:?}");
        events.extend(idle(&mut arena, 40));
        let landed = (arena.fighters[0].position.distance_squared(point) as f64).sqrt();
        assert!(landed < 600.0, "landed {landed} mm from the point");
        assert_eq!(momentum(&arena), 0, "it builds no Momentum");
        let mut struck = hits(&events, "vaulting_strike");
        struck.sort();
        struck
    };
    assert_eq!(leap(false), [], "no damage outside Roar");
    let (empowered, _) = branches("vaulting_strike");
    let dealt = scaled(empowered, percent_of("roar_of_the_stands", damage_done));
    assert_eq!(leap(true), [(0, 1, dealt), (0, 3, dealt)]);
}

/// Unchained: roots and slows off, immune to new ones for a while, and
/// faster.
#[test]
fn unchained_breaks_roots_and_slows_and_ignores_new_ones() {
    let faster = effects("unchained")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::MovementSpeed { percentage, .. } => Some(i32::from(*percentage)),
            _ => None,
        })
        .unwrap();
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_pin", 0);
    assert!(holds(&arena, 0, "test_pin"));
    cast(&mut arena, 0, "unchained", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    assert!(!holds(&arena, 0, "test_pin"));
    assert_eq!(arena.fighters[0].speed_percent(), 100 + faster);
    let events = cast(&mut arena, 1, "test_pin", 0);
    assert!(!holds(&arena, 0, "test_pin"), "{events:?}");
}

// ---- Buffs, Debuffs & Team Utility -----------------------------------------

/// Serrated Draw: its blow, and the healing its target receives lowered.
#[test]
fn serrated_draw_lowers_the_healing_its_target_receives() {
    let lowered = percent_of("serrated_draw", |effect| match effect {
        SpellEffect::HealingTaken { percentage, .. } => Some(*percentage),
        _ => None,
    });
    let mend = |arena: &mut Arena| {
        arena.fighters[1].health = 10_000;
        let mut events = cast(arena, 1, "mend", 1);
        events.extend(idle(arena, spell("mend").spell().cast_ticks + 1));
        events
            .iter()
            .find_map(|event| match *event {
                ArenaEvent::Healed {
                    target: 1, amount, ..
                } => Some(amount),
                _ => None,
            })
            .unwrap()
    };
    let mut arena = duel(1);
    let full = mend(&mut arena);
    set_momentum(&mut arena, cost("serrated_draw"));
    let events = cast(&mut arena, 0, "serrated_draw", 1);
    assert_eq!(
        hits(&events, "serrated_draw"),
        [(0, 1, damage("serrated_draw"))]
    );
    assert_eq!(mend(&mut arena), scaled(full, lowered));
}

/// Guardbreaker's signature: every absorb shield on the target breaks,
/// whatever its dispel type, one Magic buff drawn from the seed is purged,
/// and the blow then lands on health in full.
#[test]
fn guardbreaker_breaks_every_shield_and_purges_one_buff() {
    let buffs = [spell("test_renew"), spell("test_bled_thin")];
    let mut drawn = std::collections::BTreeSet::new();
    for seed in 0..16 {
        let mut arena = duel(2).with_seed(seed);
        cast(&mut arena, 3, "test_renew", 1);
        cast(&mut arena, 3, "test_iron_ward", 1);
        cast(&mut arena, 1, "test_bled_thin", 1);
        cast(&mut arena, 1, "test_ward", 1);
        let health = arena.fighters[1].health;
        set_momentum(&mut arena, cost("guardbreaker"));
        let events = cast(&mut arena, 0, "guardbreaker", 1);
        let mut broken: Vec<SpellId> = events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::AuraRemoved {
                    target: 1,
                    spell,
                    reason: AuraRemoval::Broken,
                    ..
                } => Some(spell),
                _ => None,
            })
            .collect();
        broken.sort();
        let mut shields = vec![spell("test_iron_ward"), spell("test_ward")];
        shields.sort();
        assert_eq!(broken, shields, "seed {seed}");
        let purged: Vec<SpellId> = events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::Dispelled {
                    actor: 0,
                    target: 1,
                    aura,
                    ..
                } => Some(aura),
                _ => None,
            })
            .collect();
        assert_eq!(purged.len(), 1, "seed {seed}: {purged:?}");
        assert!(buffs.contains(&purged[0]));
        let kept = buffs.iter().find(|&&buff| buff != purged[0]).unwrap();
        assert!(
            arena.fighters[1]
                .auras
                .iter()
                .any(|aura| aura.spell == *kept)
        );
        drawn.insert(purged[0]);
        assert_eq!(
            hits(&events, "guardbreaker"),
            [(0, 1, damage("guardbreaker"))]
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, ArenaEvent::Absorbed { .. })),
            "nothing left to absorb it"
        );
        assert!(arena.fighters[1].health <= health - damage("guardbreaker"));
    }
    assert_eq!(drawn.len(), 2, "over seeds either buff goes");
}

/// Champion's Challenge: the challenged enemy deals less damage to
/// everyone but the Gladiator, and each of its hits on the Gladiator
/// builds Momentum.
#[test]
fn champions_challenge_peels_and_its_hits_on_the_gladiator_build_momentum() {
    let from = rules(GainTrigger::OnDamageTaken)
        .into_iter()
        .find(|rule| rule.from_aura == Some(spell("champions_challenge")))
        .expect("the challenge's rule")
        .amount;
    let pulse = SpellId::attack().spell().damage();
    let mut arena = duel(2);
    // The ally stands within Pulse's range of the enemy.
    arena.fighters[2].position = near(3_000, 0);
    cast(&mut arena, 0, "champions_challenge", 1);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(
        hits(&events, "pulse"),
        [(
            1,
            2,
            scaled(pulse, percent_of("champions_challenge", damage_done))
        )]
    );
    let events = cast(&mut arena, 1, "pulse", 0);
    assert_eq!(hits(&events, "pulse"), [(1, 0, pulse)]);
    assert_eq!(momentum(&arena), from);
}

/// Until it is playable (step c) a match refuses the Gladiator; a kit
/// trial (the headless scenario's seating) takes it.
#[test]
fn a_kit_trial_seats_the_gladiator_before_a_match_may() {
    let classes = [GLADIATOR, Class::Test];
    assert_eq!(
        Arena::seated(fixture(), &classes).is_some(),
        class_kit(GLADIATOR).playable
    );
    let arena = Arena::trial(fixture(), &classes).expect("a trial seats any kit");
    assert_eq!(arena.fighters[0].class, GLADIATOR);
    assert!(Arena::trial(fixture(), &[GLADIATOR]).is_none(), "two teams");
}
