//! Behaviour tests for the Sunwarden's kit (Phase 3 step b,
//! docs/classes/sunwarden.md): one test per ability proving its main
//! effect, the passives (Sun Tithe's shield on the lowest ally, White
//! Heat at its Zeal), Zeal's gains (the hammer's swings, Witness,
//! Slagskin's hits), and the kit's signature interactions as the user
//! decided them (2026-12-13): Molten Vigil raises every Zeal gain, makes
//! Sun Tithe's share larger and splashes every Searbrand; Kiln Flash
//! breaks on any damage, its own Slagburn's pulses too; Rescue Chain pulls
//! a stunned ally but not a rooted one; Chainvault is refused while
//! rooted; Slagskin counts every enemy hit, swings and pulses of damage
//! over time included; Witness counts health lost only, at most its cap a
//! second; Chainsweep gains more from a slowed or rooted target; Radiant
//! effects are Magic and weapon effects undispellable; a disarm stops
//! every chain and hammer ability and a silence every Radiant one.
//!
//! As the Nightblade's tests do, a Sunwarden is seated by hand in a match
//! of the melee fixture, whose kit has the blows, cleanses, purges and
//! controls the tests need from an opponent. They run on the shipped data
//! and read every number from it (damage, gains, costs, durations,
//! percentages, caps), so retuning the class keeps them true; only the
//! kit's design (what each ability does) is fixed here.

use super::*;
use crate::data::GainTrigger;
use crate::map::fixture;
use crate::resources::GainRule;
use crate::spells::{ShieldScale, SpellCondition, SpellTarget};

const SUNWARDEN: Class = Class::Sunwarden;
/// Where the Sunwarden stands, mid-floor of the fixture with open floor
/// 15 m around; it faces −Z (facing 0), so "in front" is toward −Z.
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

/// A `team_size` match (up to three a side) of the melee fixture with a
/// Sunwarden in seat 0 at `AT` facing −Z, auto attacks off. Its allies
/// (even actors) stand 4 m behind it, within Sun Tithe's and Witness's
/// reach, and its enemies (odd actors) 1.5 m in front, side by side,
/// within hammer reach and facing it.
fn duel(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    arena.fighters[0] = Combatant::of_class(SUNWARDEN, AT, 0);
    for actor in 1..arena.fighters.len() {
        arena.fighters[actor].position = if actor % 2 == 1 {
            near([0, 1_200, -1_200][actor / 2], -1_500)
        } else {
            near(1_000 * actor as i32, 4_000)
        };
        // Enemies face the Sunwarden (+Z).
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

/// As [`cast`], refusals allowed. A Zeal spender is given its cost first
/// (only its cost, below White Heat's threshold, so its damage is plain).
fn try_cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell(key).index()] = 0;
    if fighter.class == SUNWARDEN && fighter.resource(Resource::Zeal) < cost(key) {
        fighter.set_resource(Resource::Zeal, cost(key));
    }
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }])
}

/// Casts the ground ability `key` at `point`, as [`cast`].
fn cast_at(arena: &mut Arena, actor: usize, key: &str, point: Position) -> Vec<ArenaEvent> {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell(key).index()] = 0;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor,
        spell: spell(key),
        point,
    }]);
    assert_eq!(rejected(&events), None, "{key}: {events:?}");
    events
}

/// As [`cast`] for a timed cast, run until it completes.
fn cast_through(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let mut events = cast(arena, actor, key, target);
    events.extend(idle(arena, spell(key).spell().cast_ticks + 1));
    events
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

/// `(actor, target, damage)` of each direct hit of `key`.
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

/// `(actor, target, damage)` of each pulse of `key`'s damage over time.
fn pulses(events: &[ArenaEvent], key: &str) -> Vec<(usize, usize, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                source: Source::Periodic(s),
                ..
            } if s == spell(key) => Some((actor, target, damage)),
            _ => None,
        })
        .collect()
}

/// Every hit `target` took from `actor`, by any source.
fn taken(events: &[ArenaEvent], actor: usize, target: usize) -> Vec<u32> {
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

/// `(target, control, duration)` of each control `key` put on.
fn controls(events: &[ArenaEvent], key: &str) -> Vec<(usize, Control, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::ControlApplied {
                target,
                spell: s,
                control,
                duration_ticks,
                ..
            } if s == spell(key) => Some((target, control, duration_ticks)),
            _ => None,
        })
        .collect()
}

/// `(target, aura)` of each aura removed by a dispel in `events`.
fn dispelled(events: &[ArenaEvent]) -> Vec<(usize, SpellId)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Dispelled { target, aura, .. } => Some((target, aura)),
            _ => None,
        })
        .collect()
}

fn zeal(arena: &Arena) -> u32 {
    arena.fighters[0].resource(Resource::Zeal)
}

fn set_zeal(arena: &mut Arena, value: u32) {
    arena.fighters[0].set_resource(Resource::Zeal, value);
}

/// The Zeal `key` costs (0 for a builder).
fn cost(key: &str) -> u32 {
    spell(key)
        .spell()
        .resource_costs
        .iter()
        .filter(|cost| cost.resource == Resource::Zeal)
        .map(|cost| cost.amount)
        .sum()
}

/// `key`'s effects.
fn effects(key: &str) -> Vec<SpellEffect> {
    spell(key).spell().effects.clone()
}

/// The amount of `key`'s first direct damage effect.
fn damage(key: &str) -> u32 {
    damages(key)[0]
}

/// The amount of each of `key`'s direct damage effects, in order.
fn damages(key: &str) -> Vec<u32> {
    effects(key)
        .iter()
        .filter_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .collect()
}

fn zeal_in(list: &[SpellEffect]) -> u32 {
    list.iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: Resource::Zeal,
                amount,
                ..
            } => *amount,
            _ => 0,
        })
        .sum()
}

/// The Zeal `key` grants by a plain effect.
fn gain(key: &str) -> u32 {
    let gain = zeal_in(&effects(key));
    assert!(gain > 0, "{key} builds Zeal");
    gain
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

fn movement(effect: &SpellEffect) -> Option<i16> {
    match effect {
        SpellEffect::MovementSpeed { percentage, .. } => Some(*percentage),
        _ => None,
    }
}

/// The control `key` puts on and its base duration.
fn control_of(key: &str) -> (Control, u32) {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl {
                control,
                duration_ticks,
                ..
            } => Some((*control, *duration_ticks)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} controls"))
}

/// `amount` changed by `percent` (as the damage pipeline rounds: down).
fn scaled(amount: u32, percent: i32) -> u32 {
    crate::auras::rated(amount, percent)
}

/// The Sunwarden's one gain rule with `trigger`.
fn rule(trigger: GainTrigger) -> &'static GainRule {
    let found: Vec<&GainRule> = class_kit(SUNWARDEN)
        .gains
        .iter()
        .filter(|rule| rule.trigger == trigger)
        .collect();
    assert_eq!(found.len(), 1, "one {trigger:?} rule");
    found[0]
}

fn holds(arena: &Arena, unit: usize, key: &str) -> bool {
    arena.fighters[unit]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key))
}

/// What `unit`'s shields of `key` hold.
fn shield_of(arena: &Arena, unit: usize, key: &str) -> u32 {
    arena.fighters[unit]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell(key) && aura.is_shield())
        .map(|aura| aura.amount)
        .sum()
}

/// `unit`'s health in percent of its pool, as a number of health.
fn at_percent(arena: &Arena, unit: usize, percent: u32) -> u32 {
    arena.fighters[unit].max_health() * percent / 100
}

/// Straight-line distance between two units, millimetres.
fn gap(arena: &Arena, a: usize, b: usize) -> u32 {
    let d = arena.fighters[a]
        .position
        .distance_squared(arena.fighters[b].position);
    (d as f64).sqrt().round() as u32
}

/// A circle's radius, millimetres.
fn radius(shape: &crate::area::Shape) -> u32 {
    match *shape {
        crate::area::Shape::Circle { radius, .. } => radius,
        _ => panic!("a circle: {shape:?}"),
    }
}

/// Ticks of `key`'s movement and a little more.
const SETTLE: u32 = 30;

// ---- Zeal: the hammer, Witness and decay ---------------------------------

/// The hammer: the attack input engages it with no GCD; it swings every
/// swing time for its damage and each swing grants its Zeal.
#[test]
fn hammer_swings_engage_the_target_and_each_builds_zeal() {
    assert_eq!(class_kit(SUNWARDEN).attack, Some(Attack::Weapon));
    let swing = class_kit(SUNWARDEN).auto_attack.unwrap();
    let per_swing = class_kit(SUNWARDEN)
        .resource(Resource::Zeal)
        .unwrap()
        .on_swing;
    assert!(per_swing > 0);
    let mut arena = duel(1);
    // A caster opponent: no swings of its own.
    arena.fighters[1] = Combatant::of_class(Class::Test, near(0, -1_500), HALF_TURN);
    arena.set_auto_attacks(true);
    let mut events = arena.step(&[ArenaCommand::Attack {
        actor: 0,
        target: 1,
    }]);
    assert_eq!(rejected(&events), None);
    assert_eq!(arena.fighters[0].gcd_remaining, 0);
    events.extend(idle(&mut arena, swing.swing_ticks * 2));
    let swings: Vec<u32> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor: 0,
                damage,
                source: Source::AutoAttack,
                ..
            } => Some(damage),
            _ => None,
        })
        .collect();
    assert_eq!(swings, [swing.damage; 3]);
    assert_eq!(zeal(&arena), 3 * per_swing);
}

/// Zeal starts empty; after its wait with no gain it falls at its rate.
#[test]
fn zeal_starts_empty_and_decays_after_its_wait_without_gain() {
    let zeal_kit = class_kit(SUNWARDEN).resource(Resource::Zeal).unwrap();
    let decay = zeal_kit.decay.expect("Zeal decays");
    let mut arena = duel(1);
    assert_eq!(zeal(&arena), 0);
    cast(&mut arena, 0, "anvil_blow", 1);
    let gained = zeal(&arena);
    assert_eq!(gained, gain("anvil_blow"));
    idle(&mut arena, zeal_kit.decay_after - 1);
    assert_eq!(zeal(&arena), gained, "it waits");
    idle(&mut arena, decay.every_ticks as u32 + 1);
    assert!(zeal(&arena) < gained, "then falls");
}

/// Witness: Zeal for each share of an ally's health lost to enemies
/// within its reach, at most its cap a second; absorbed damage is no
/// health lost, and the Sunwarden's own wounds are not an ally's.
#[test]
fn witness_gains_zeal_for_health_allies_lose_nearby_capped_each_second() {
    let witness = rule(GainTrigger::OnAllyDamagedNearby);
    let cap = witness.per_second.expect("a cap a second");
    let every = witness.every_percent.expect("a share");
    let reach = witness.range.expect("a reach");
    let mut arena = duel(2);
    // The ally within the enemy's Pulse range and Witness's reach.
    arena.fighters[2].position = near(2_000, 1_000);
    assert!(gap(&arena, 0, 2) < reach);
    let max = arena.fighters[2].max_health();
    let pulse = damage("pulse");
    // Pulses on the ally, a tick apart within one second, until what they
    // took is worth more than the cap: Zeal stops at the cap.
    let mut uncapped = 0;
    let mut ticks = 0;
    while uncapped <= cap {
        let from = arena.fighters[2].health;
        cast(&mut arena, 1 + 2 * (ticks % 2), "pulse", 2);
        let lost = from - arena.fighters[2].health;
        assert_eq!(lost, pulse);
        uncapped += crate::resources::shares_lost(from, lost, max, every) * witness.amount;
        ticks += 1;
        assert_eq!(zeal(&arena), uncapped.min(cap));
    }
    assert!(ticks < TICKS_PER_SECOND as usize, "within one second");
    assert_eq!(zeal(&arena), cap);
    // Its own wounds are not an ally's.
    let before = zeal(&arena);
    idle(&mut arena, TICKS_PER_SECOND as u32);
    arena.fighters[1].gcd_remaining = 0;
    cast(&mut arena, 1, "pulse", 0);
    assert_eq!(zeal(&arena), before);
    // Health lost only: what a shield takes counts for nothing.
    let mut arena = duel(2);
    arena.fighters[2].position = near(2_000, 1_000);
    cast(&mut arena, 2, "test_ward", 2);
    let ward = shield_of(&arena, 2, "test_ward");
    let full = arena.fighters[2].health;
    cast(&mut arena, 1, "pulse", 2);
    let lost = pulse.saturating_sub(ward);
    assert_eq!(full - arena.fighters[2].health, lost);
    let shares = crate::resources::shares_lost(full, lost, max, every);
    assert!(shares * witness.amount < cap);
    assert_eq!(zeal(&arena), shares * witness.amount);
    // Out of reach, nothing.
    let mut arena = duel(2);
    arena.fighters[2].position = near(0, reach as i32 + 2_000);
    arena.fighters[1].position = near(0, reach as i32 + 6_000);
    cast(&mut arena, 1, "pulse", 2);
    assert_eq!(zeal(&arena), 0);
}

// ---- Builders ------------------------------------------------------------

/// Anvil Blow: a hammer blow that builds Zeal.
#[test]
fn anvil_blow_strikes_and_builds_zeal() {
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "anvil_blow", 1);
    assert_eq!(hits(&events, "anvil_blow"), [(0, 1, damage("anvil_blow"))]);
    assert_eq!(zeal(&arena), gain("anvil_blow"));
}

/// Chainsweep's branches: its Zeal on a free target, more on a slowed or a
/// rooted one.
fn sweep_gains() -> (u32, u32) {
    effects("chainsweep")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Conditional {
                condition: SpellCondition::TargetSlowedOrRooted,
                effects,
                otherwise,
            } => Some((zeal_in(effects), zeal_in(otherwise))),
            _ => None,
        })
        .expect("Chainsweep's gain turns on a slowed or rooted target")
}

/// Chainsweep: a chain blow from a few metres; more Zeal if the target is
/// slowed or rooted.
#[test]
fn chainsweep_builds_more_zeal_from_a_slowed_or_rooted_target() {
    let (snared, free) = sweep_gains();
    assert!(snared > free);
    let sweep = |prepare: &dyn Fn(&mut Arena)| {
        let mut arena = duel(2);
        prepare(&mut arena);
        set_zeal(&mut arena, 0);
        let events = cast(&mut arena, 0, "chainsweep", 1);
        assert_eq!(hits(&events, "chainsweep"), [(0, 1, damage("chainsweep"))]);
        zeal(&arena)
    };
    assert_eq!(sweep(&|_| {}), free);
    // Slowed by its own Hobbling Chain.
    assert_eq!(
        sweep(&|arena| {
            cast(arena, 0, "hobbling_chain", 1);
        }),
        snared
    );
    // Rooted by an ally (the fixture's root also slows; Kindled Stride
    // leaves it rooted only).
    assert_eq!(
        sweep(&|arena| {
            cast(arena, 2, "test_pin", 1);
        }),
        snared
    );
    // From its reach, not beyond.
    let mut arena = duel(1);
    let reach = spell("chainsweep").spell().range as i32;
    arena.fighters[1].position = near(0, -(reach - 200));
    cast(&mut arena, 0, "chainsweep", 1);
}

/// Hobbling Chain: a light chain blow from range that slows and builds a
/// little Zeal.
#[test]
fn hobbling_chain_strikes_from_range_slows_and_builds_zeal() {
    let slow = percent_of("hobbling_chain", movement);
    assert!(slow < 0);
    let mut arena = duel(1);
    let reach = spell("hobbling_chain").spell().range as i32;
    arena.fighters[1].position = near(0, -(reach - 500));
    let events = cast(&mut arena, 0, "hobbling_chain", 1);
    assert_eq!(
        hits(&events, "hobbling_chain"),
        [(0, 1, damage("hobbling_chain"))]
    );
    assert!(arena.fighters[1].auras.snared());
    assert_eq!(zeal(&arena), gain("hobbling_chain"));
}

// ---- Spenders and burst --------------------------------------------------

/// Searbrand: spends its Zeal on a Radiant strike.
#[test]
fn searbrand_spends_zeal_on_a_radiant_strike() {
    let mut arena = duel(1);
    set_zeal(&mut arena, cost("searbrand") + 5);
    let events = cast(&mut arena, 0, "searbrand", 1);
    assert_eq!(hits(&events, "searbrand"), [(0, 1, damage("searbrand"))]);
    assert_eq!(zeal(&arena), 5);
    // Without its Zeal, refused.
    set_zeal(&mut arena, cost("searbrand") - 1);
    arena.fighters[0].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(0, spell("searbrand"), Some(1)),
        Err(Rejection::NotEnoughResource)
    );
}

/// The `ResourceRates` of Molten Vigil.
fn vigil_rates() -> crate::resources::Rates {
    effects("molten_vigil")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::ResourceRates { rates, .. } => Some(*rates),
            _ => None,
        })
        .expect("Molten Vigil raises Zeal gains")
}

/// Molten Vigil: more Radiant damage, every Zeal gain raised (the user's
/// decision), Searbrand splashing on every cast, and no pause of Zeal's
/// decay (the proposed default).
#[test]
fn molten_vigil_raises_radiant_damage_every_zeal_gain_and_splashes_every_searbrand() {
    let raise = percent_of("molten_vigil", damage_done);
    let rates = vigil_rates();
    assert_eq!(rates.resource, Resource::Zeal);
    assert!(rates.gain_percent > 0);
    assert!(!rates.pause_decay, "the Vigil does not pause decay");
    let splash = effects("molten_vigil")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::ModifyAbilities { modify, .. } => modify.splash,
            _ => None,
        })
        .expect("a splash");
    let mut arena = duel(2);
    // Enemy 3 stands within the splash's reach of enemy 1.
    assert!(gap(&arena, 1, 3) <= splash.radius_mm);
    let events = cast(&mut arena, 0, "molten_vigil", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    assert!(hits(&events, "molten_vigil").is_empty());
    // Every Zeal gain raised: a builder's and a hammer blow's.
    set_zeal(&mut arena, 0);
    cast(&mut arena, 0, "anvil_blow", 1);
    let raised = scaled(gain("anvil_blow"), i32::from(rates.gain_percent));
    assert_eq!(zeal(&arena), raised);
    // Radiant damage raised; physical not.
    let events = cast(&mut arena, 0, "anvil_blow", 1);
    assert_eq!(hits(&events, "anvil_blow"), [(0, 1, damage("anvil_blow"))]);
    // Every Searbrand splashes.
    for _ in 0..2 {
        // Below White Heat, read at the tick's start.
        set_zeal(&mut arena, cost("searbrand"));
        idle(&mut arena, 1);
        let events = cast(&mut arena, 0, "searbrand", 1);
        let main = scaled(damage("searbrand"), raise);
        let struck = hits(&events, "searbrand");
        assert_eq!(struck[0], (0, 1, main), "{struck:?}");
        assert_eq!(struck.len(), 2, "one splash on enemy 3: {struck:?}");
        assert_eq!(struck[1].1, 3);
        assert!(struck[1].2 > 0);
    }
}

/// Molten Vigil raises the hammer's swing Zeal and Witness's too (every
/// Zeal gain, the user's decision), Witness after its cap a second.
#[test]
fn molten_vigil_raises_swing_and_witness_zeal() {
    let raise = i32::from(vigil_rates().gain_percent);
    let rated = |amount: u32| crate::auras::rated(amount, raise);
    // Swings, against a caster opponent with none of its own.
    let swing = class_kit(SUNWARDEN).auto_attack.unwrap();
    let per_swing = class_kit(SUNWARDEN)
        .resource(Resource::Zeal)
        .unwrap()
        .on_swing;
    let mut arena = duel(1);
    arena.fighters[1] = Combatant::of_class(Class::Test, near(0, -1_500), HALF_TURN);
    cast(&mut arena, 0, "molten_vigil", 0);
    set_zeal(&mut arena, 0);
    arena.set_auto_attacks(true);
    let mut events = arena.step(&[ArenaCommand::Attack {
        actor: 0,
        target: 1,
    }]);
    events.extend(idle(&mut arena, swing.swing_ticks * 2));
    let swings = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                ArenaEvent::Hit {
                    actor: 0,
                    source: Source::AutoAttack,
                    ..
                }
            )
        })
        .count() as u32;
    assert!(swings > 0);
    assert!(rated(per_swing) > per_swing);
    assert_eq!(zeal(&arena), swings * rated(per_swing));
    // Witness: each tick's gain, capped a second, then raised.
    let witness = rule(GainTrigger::OnAllyDamagedNearby);
    let cap = witness.per_second.unwrap();
    let every = witness.every_percent.unwrap();
    let mut arena = duel(2);
    arena.fighters[2].position = near(2_000, 1_000);
    cast(&mut arena, 0, "molten_vigil", 0);
    let max = arena.fighters[2].max_health();
    let (mut granted, mut expected, mut tick) = (0, 0, 0);
    while granted < cap {
        let from = arena.fighters[2].health;
        cast(&mut arena, 1 + 2 * (tick % 2), "pulse", 2);
        let lost = from - arena.fighters[2].health;
        let gain = (crate::resources::shares_lost(from, lost, max, every) * witness.amount)
            .min(cap - granted);
        granted += gain;
        expected += rated(gain);
        tick += 1;
        assert_eq!(zeal(&arena), expected);
    }
    assert!(expected > cap, "raised past the cap");
}

/// Crucible Blow: a physical and a Radiant hit, Zeal, and a Magic debuff
/// raising the damage its target takes from every source; not its own
/// Radiant hit (the proposed default).
#[test]
fn crucible_blow_strikes_twice_builds_zeal_and_opens_the_target() {
    let opened = percent_of("crucible_blow", damage_taken);
    assert!(opened > 0);
    let blows = damages("crucible_blow");
    assert_eq!(blows.len(), 2);
    let mut arena = duel(2);
    let events = cast(&mut arena, 0, "crucible_blow", 1);
    assert_eq!(
        hits(&events, "crucible_blow"),
        [(0, 1, blows[0]), (0, 1, blows[1])],
        "its own Radiant hit not raised"
    );
    assert_eq!(zeal(&arena), gain("crucible_blow"));
    // A physical blow and a Radiant one, each raised.
    let events = cast(&mut arena, 0, "anvil_blow", 1);
    assert_eq!(
        hits(&events, "anvil_blow"),
        [(0, 1, scaled(damage("anvil_blow"), opened))]
    );
    set_zeal(&mut arena, cost("searbrand"));
    idle(&mut arena, 1);
    let events = cast(&mut arena, 0, "searbrand", 1);
    assert_eq!(
        hits(&events, "searbrand"),
        [(0, 1, scaled(damage("searbrand"), opened))]
    );
    // A Magic debuff (its own Radiant school): a Magic cleanse takes it.
    let events = cast(&mut arena, 3, "test_rinse", 1);
    assert!(
        dispelled(&events).contains(&(1, spell("crucible_blow"))),
        "{events:?}"
    );
}

/// Sundown's threshold: its target must be below this percent.
fn sundown_below() -> u32 {
    spell("sundown")
        .spell()
        .conditions
        .iter()
        .find_map(|condition| match condition {
            SpellCondition::TargetHealthBelow(percent) => Some(u32::from(*percent)),
            _ => None,
        })
        .expect("Sundown's threshold")
}

/// Sundown: a heavy Radiant strike only on a target below its threshold.
#[test]
fn sundown_strikes_only_a_target_below_its_threshold() {
    let mut arena = duel(1);
    set_zeal(&mut arena, cost("sundown"));
    assert!(
        arena.can_cast(0, spell("sundown"), Some(1)).is_err(),
        "refused above its threshold"
    );
    arena.fighters[1].health = at_percent(&arena, 1, sundown_below()) - 1;
    let events = cast(&mut arena, 0, "sundown", 1);
    assert_eq!(hits(&events, "sundown"), [(0, 1, damage("sundown"))]);
    assert_eq!(zeal(&arena), 0);
}

// ---- Control and interrupt -----------------------------------------------

/// Chainbite: off the GCD from range, interrupts and locks out the school.
#[test]
fn chainbite_interrupts_from_range_and_locks_out_the_school() {
    let lockout = effects("chainbite")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Interrupt { lockout_ticks, .. } => Some(*lockout_ticks),
            _ => None,
        })
        .unwrap();
    let mut arena = duel(1);
    let reach = spell("chainbite").spell().range as i32;
    arena.fighters[1].position = near(0, -(reach - 500));
    cast(&mut arena, 1, "rift_bolt", 0);
    assert!(arena.fighters[1].active_cast.is_some());
    let events = cast(&mut arena, 0, "chainbite", 1);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::CastInterrupted {
            actor: 1,
            reason: InterruptReason::Interrupted,
            ..
        }
    )));
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    arena.fighters[1].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(1, spell("rift_bolt"), Some(0)),
        Err(Rejection::Silenced)
    );
    idle(&mut arena, lockout);
    arena.fighters[1].gcd_remaining = 0;
    assert_eq!(arena.can_cast(1, spell("rift_bolt"), Some(0)), Ok(()));
}

/// Anvilfall: a hammer blow and a stun.
#[test]
fn anvilfall_strikes_and_stuns() {
    let (control, ticks) = control_of("anvilfall");
    assert_eq!(control, Control::Stun);
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "anvilfall", 1);
    assert_eq!(hits(&events, "anvilfall"), [(0, 1, damage("anvilfall"))]);
    assert_eq!(controls(&events, "anvilfall"), [(1, Control::Stun, ticks)]);
    // Damage leaves the stun in place: its own blow's and the next ones.
    let mut events = cast(&mut arena, 0, "anvil_blow", 1);
    set_zeal(&mut arena, cost("searbrand"));
    events.extend(cast(&mut arena, 0, "searbrand", 1));
    assert!(!hits(&events, "searbrand").is_empty());
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::ControlBroken { target: 1, .. })),
        "{events:?}"
    );
    assert!(arena.fighters[1].auras.controls().has(Control::Stun));
}

/// Kiln Flash: a short cast incapacitating the nearest enemies around the
/// Sunwarden, up to its cap; damage breaks it, its own Slagburn's pulses
/// too (the user's decision), once they reach the incapacitate's
/// `periodic_percent` (not on the first, the user's decision 2026-12-21).
#[test]
fn kiln_flash_incapacitates_up_to_its_cap_and_any_damage_breaks_it_slagburn_too() {
    let (control, ticks) = control_of("kiln_flash");
    assert_eq!(control, Control::Incapacitate);
    let area = spell("kiln_flash").spell().area.clone().unwrap();
    let cap = area.max_targets as usize;
    // A match seats three a side at most: every enemy within the cap.
    let mut arena = duel(3);
    assert!(cap >= 3);
    // Slagburn on enemy 1 first, then the flash.
    cast(&mut arena, 0, "slagburn", 1);
    let events = cast_through(&mut arena, 0, "kiln_flash", 0);
    let flashed = controls(&events, "kiln_flash");
    assert_eq!(flashed.len(), 3, "{flashed:?}");
    assert!(flashed.iter().all(|&(_, c, t)| c == control && t == ticks));
    let (per_pulse, interval) = match arena.fighters[1]
        .auras
        .iter()
        .find(|aura| aura.spell == spell("slagburn"))
        .and_then(|aura| aura.spec())
        .map(|spec| spec.effect)
    {
        Some(crate::auras::AuraEffect::DamageOverTime {
            per_pulse,
            interval,
        }) => (per_pulse, interval),
        other => panic!("Slagburn burns: {other:?}"),
    };
    assert!(per_pulse > 0 && interval < ticks);
    let breaks =
        |events: &[ArenaEvent]| {
            events.iter().any(|event| matches!(
            *event,
            ArenaEvent::ControlBroken { target: 1, spell: s, .. } if s == spell("kiln_flash")
        ))
        };
    let events = idle(&mut arena, interval);
    assert!(!pulses(&events, "slagburn").is_empty());
    assert!(!breaks(&events), "one pulse does not break it");
    // The others stay held.
    let still = (1..arena.fighters.len())
        .filter(|unit| unit % 2 == 1)
        .filter(|&unit| holds(&arena, unit, "kiln_flash"))
        .count();
    assert_eq!(still, 3);
    // The pulses it takes to reach the share: they break it if they come
    // within the flash's time (Slagburn's alone do not, at 5%).
    let share = arena.fighters[1].max_health() * 5 / 100;
    let needed = share.div_ceil(per_pulse);
    let events = idle(&mut arena, ticks - interval - 1);
    assert_eq!(breaks(&events), needed * interval < ticks);
    // Beyond its radius, none.
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -(radius(&area.shape) as i32 + 500));
    let events = cast_through(&mut arena, 0, "kiln_flash", 0);
    assert!(controls(&events, "kiln_flash").is_empty());
}

/// Shackle Wrap: a disarm from range.
#[test]
fn shackle_wrap_disarms_from_range() {
    let (control, ticks) = control_of("shackle_wrap");
    assert_eq!(control, Control::Disarm);
    let mut arena = duel(1);
    let reach = spell("shackle_wrap").spell().range as i32;
    arena.fighters[1].position = near(0, -(reach - 500));
    let events = cast(&mut arena, 0, "shackle_wrap", 1);
    assert_eq!(
        controls(&events, "shackle_wrap"),
        [(1, Control::Disarm, ticks)]
    );
}

/// Chain Haul: an enemy from range pulled to the Sunwarden's front, then
/// rooted there.
#[test]
fn chain_haul_pulls_an_enemy_to_the_front_and_roots_it_after() {
    let stop = effects("chain_haul")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Pull { stop_mm, .. } => Some(*stop_mm),
            _ => None,
        })
        .expect("a pull");
    let (control, _) = control_of("chain_haul");
    assert_eq!(control, Control::Root);
    let mut arena = duel(1);
    let reach = spell("chain_haul").spell().range as i32;
    arena.fighters[1].position = near(0, -(reach - 1_000));
    let mut events = cast(&mut arena, 0, "chain_haul", 1);
    events.extend(idle(&mut arena, SETTLE));
    assert!(
        gap(&arena, 0, 1).abs_diff(stop) <= 100,
        "{}",
        gap(&arena, 0, 1)
    );
    assert!(arena.fighters[1].position.z < AT.z, "in front");
    assert_eq!(controls(&events, "chain_haul").len(), 1);
    assert!(arena.fighters[1].auras.snared(), "rooted after the pull");
}

// ---- Defensives ----------------------------------------------------------

/// Slagskin: off the GCD, much less damage taken, and every enemy hit
/// taken while it lasts grants Zeal: blows, swings, pulses of damage over
/// time and blows a shield takes whole (the user's decision).
#[test]
fn slagskin_lowers_damage_taken_and_every_enemy_hit_builds_zeal() {
    let lowered = percent_of("slagskin", damage_taken);
    assert!(lowered < 0);
    let per_hit = rule(GainTrigger::OnDamageTaken).amount;
    let mut arena = duel(1);
    cast(&mut arena, 0, "slagskin", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let events = cast(&mut arena, 1, "pulse", 0);
    assert_eq!(taken(&events, 1, 0), [scaled(damage("pulse"), lowered)]);
    assert_eq!(zeal(&arena), per_hit);
    // A damage over time's pulses and the enemy's swings, each one.
    set_zeal(&mut arena, 0);
    cast(&mut arena, 1, "test_venom", 0);
    arena.set_auto_attacks(true);
    let mut events = arena.step(&[ArenaCommand::Attack {
        actor: 1,
        target: 0,
    }]);
    events.extend(idle(&mut arena, 2 * TICKS_PER_SECOND as u32));
    let swings = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                ArenaEvent::Hit {
                    actor: 1,
                    target: 0,
                    source: Source::AutoAttack,
                    ..
                }
            )
        })
        .count() as u32;
    let ticks = pulses(&events, "test_venom").len() as u32;
    assert!(swings > 0 && ticks > 0);
    // The Sunwarden's hammer swings back on its own; each swing's Zeal.
    let own = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                ArenaEvent::Hit {
                    actor: 0,
                    source: Source::AutoAttack,
                    ..
                }
            )
        })
        .count() as u32;
    let on_swing = class_kit(SUNWARDEN)
        .resource(Resource::Zeal)
        .unwrap()
        .on_swing;
    assert_eq!(zeal(&arena), (swings + ticks) * per_hit + own * on_swing);
    // A blow its shield takes whole still counts.
    let mut arena = duel(1);
    cast(&mut arena, 0, "slagskin", 0);
    cast(&mut arena, 0, "tempered_hide", 0);
    let events = cast(&mut arena, 1, "pulse", 0);
    assert_eq!(taken(&events, 1, 0).iter().sum::<u32>(), 0, "{events:?}");
    assert_eq!(zeal(&arena), per_hit);
    // Without Slagskin, hits taken grant nothing.
    let mut arena = duel(1);
    cast(&mut arena, 1, "pulse", 0);
    assert_eq!(zeal(&arena), 0);
}

/// Tempered Hide: off the GCD, a shield of a share of its maximum health.
#[test]
fn tempered_hide_shields_a_share_of_max_health() {
    let percent = effects("tempered_hide")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Shield {
                scale: Some(ShieldScale::CasterMaxHealth(percent)),
                ..
            } => Some(*percent),
            _ => None,
        })
        .expect("a max-health shield");
    let mut arena = duel(1);
    cast(&mut arena, 0, "tempered_hide", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    assert_eq!(
        shield_of(&arena, 0, "tempered_hide"),
        arena.fighters[0].max_health() * percent / 100
    );
}

/// Ember Mend: a timed heal on itself or an ally for its Zeal.
#[test]
fn ember_mend_heals_itself_or_an_ally_after_its_cast() {
    let heal = effects("ember_mend")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    assert!(spell("ember_mend").spell().cast_ticks > 0);
    for target in [0, 2] {
        let mut arena = duel(2);
        arena.fighters[target].health = 10_000;
        let events = cast_through(&mut arena, 0, "ember_mend", target);
        let healed: Vec<u32> = events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::Healed {
                    target: to, amount, ..
                } if to == target => Some(amount),
                _ => None,
            })
            .collect();
        assert_eq!(healed, [heal], "{target}");
        assert_eq!(zeal(&arena), 0, "its Zeal spent");
    }
}

/// Chainvault: a charge to an enemy or an ally that builds Zeal; refused
/// while rooted (the user's decision).
#[test]
fn chainvault_charges_to_an_enemy_or_an_ally_and_is_refused_while_rooted() {
    let stop = effects("chainvault")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::SelfMove {
                goal: crate::forced::SelfGoal::Target { stop_mm },
                ..
            } => Some(*stop_mm),
            _ => None,
        })
        .expect("a charge");
    for target in [1, 2] {
        let mut arena = duel(2);
        arena.fighters[target].position = near(0, if target == 1 { -15_000 } else { 15_000 });
        cast(&mut arena, 0, "chainvault", target);
        idle(&mut arena, SETTLE);
        assert!(
            gap(&arena, 0, target).abs_diff(stop) <= 100,
            "{target}: {}",
            gap(&arena, 0, target)
        );
        assert_eq!(zeal(&arena), gain("chainvault"), "{target}");
    }
    // Rooted, refused.
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -15_000);
    cast(&mut arena, 1, "test_pin", 0);
    let events = try_cast(&mut arena, 0, "chainvault", 1);
    assert_eq!(rejected(&events), Some(Rejection::Rooted));
    // Never itself.
    assert_eq!(
        spell("chainvault").spell().target,
        SpellTarget::EnemyOrFriendlyNotSelf
    );
}

/// Kindled Stride: off the GCD, breaks roots and slows, ignores new ones
/// for a time, and quickens.
#[test]
fn kindled_stride_breaks_roots_and_slows_ignores_new_ones_and_quickens() {
    let faster = percent_of("kindled_stride", movement);
    assert!(faster > 0);
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_pin", 0);
    assert!(arena.fighters[0].auras.snared());
    cast(&mut arena, 0, "kindled_stride", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    assert!(!arena.fighters[0].auras.snared());
    cast(&mut arena, 1, "test_pin", 0);
    assert!(!arena.fighters[0].auras.snared(), "new ones ignored");
    assert!(holds(&arena, 0, "kindled_stride"));
}

// ---- Damage over time, purge and cleanse ---------------------------------

/// The healing `unit` receives from its own Mend.
fn mend(arena: &mut Arena, unit: usize) -> u32 {
    arena.fighters[unit].health = 10_000;
    let events = cast_through(arena, unit, "mend", unit);
    events
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Healed { target, amount, .. } if target == unit => Some(amount),
            _ => None,
        })
        .unwrap()
}

/// Slagburn: a Radiant burn for its time and a healing reduction; a Magic
/// cleanse takes the burn, never the reduction.
#[test]
fn slagburn_burns_lowers_healing_and_a_cleanse_takes_only_the_burn() {
    let (total, duration, interval) = effects("slagburn")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::DamageOverTime {
                total_damage,
                duration_ticks,
                tick_interval_ticks,
                ..
            } => Some((*total_damage, *duration_ticks, *tick_interval_ticks)),
            _ => None,
        })
        .expect("a burn");
    let lowered = percent_of("slagburn", |effect| match effect {
        SpellEffect::HealingTaken { percentage, .. } => Some(*percentage),
        _ => None,
    });
    let mut arena = duel(2);
    let full = mend(&mut arena, 1);
    let mut events = cast(&mut arena, 0, "slagburn", 1);
    events.extend(idle(&mut arena, duration + 1));
    let burned = pulses(&events, "slagburn");
    assert_eq!(burned.len() as u32, duration / interval);
    assert_eq!(burned.iter().map(|&(_, _, d)| d).sum::<u32>(), total);
    cast(&mut arena, 0, "slagburn", 1);
    assert_eq!(mend(&mut arena, 1), scaled(full, lowered));
    let events = cast(&mut arena, 3, "test_rinse", 1);
    assert!(dispelled(&events).contains(&(1, spell("slagburn"))));
    let left: Vec<_> = arena.fighters[1]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell("slagburn"))
        .filter_map(|aura| aura.spec().map(|spec| spec.effect))
        .collect();
    assert!(
        left.iter()
            .all(|effect| matches!(effect, crate::auras::AuraEffect::HealingTaken(_))),
        "the burn is gone: {left:?}"
    );
    assert!(holds(&arena, 1, "slagburn"), "the reduction stays");
}

/// Scour: purges one Magic effect, a shield first, then hits the bared
/// target (the proposed default order).
#[test]
fn scour_purges_a_shield_first_then_strikes() {
    let mut arena = duel(2);
    cast(&mut arena, 3, "test_ward", 1);
    assert!(shield_of(&arena, 1, "test_ward") > 0);
    let events = cast(&mut arena, 0, "scour", 1);
    assert_eq!(dispelled(&events), [(1, spell("test_ward"))]);
    assert_eq!(hits(&events, "scour"), [(0, 1, damage("scour"))]);
}

/// Burn Clean: removes one Bleed or Poison-like damage over time from
/// itself or an ally.
#[test]
fn burn_clean_takes_one_damage_over_time_from_itself_or_an_ally() {
    for target in [0, 2] {
        let mut arena = duel(2);
        cast(&mut arena, 1, "test_venom", target);
        cast(&mut arena, 1, "test_gash", target);
        let events = cast(&mut arena, 0, "burn_clean", target);
        let taken = dispelled(&events);
        assert_eq!(taken.len(), 1, "one only: {taken:?}");
        assert_eq!(taken[0].0, target);
        assert!([spell("test_venom"), spell("test_gash")].contains(&taken[0].1));
    }
}

// ---- Team protection -----------------------------------------------------

/// Rescue Chain: pulls an ally to the Sunwarden's side and lowers the
/// damage it takes; a stunned ally is pulled (the user's decision), a
/// rooted one is not.
#[test]
fn rescue_chain_pulls_an_ally_even_stunned_but_not_rooted() {
    let lowered = percent_of("rescue_chain", damage_taken);
    assert!(lowered < 0);
    let stop = effects("rescue_chain")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Pull { stop_mm, .. } => Some(*stop_mm),
            _ => None,
        })
        .expect("a pull");
    let mut arena = duel(2);
    arena.fighters[2].position = near(0, 15_000);
    cast(&mut arena, 1, "test_bash", 2);
    assert!(arena.fighters[2].auras.controls().has(Control::Stun));
    cast(&mut arena, 0, "rescue_chain", 2);
    idle(&mut arena, SETTLE);
    assert!(
        gap(&arena, 0, 2).abs_diff(stop) <= 100,
        "{}",
        gap(&arena, 0, 2)
    );
    assert!(holds(&arena, 2, "rescue_chain"));
    arena.fighters[1].position = near(0, 2_000);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(taken(&events, 1, 2), [scaled(damage("pulse"), lowered)]);
    // Rooted, it stays.
    let mut arena = duel(2);
    arena.fighters[2].position = near(0, 15_000);
    let from = arena.fighters[2].position;
    cast(&mut arena, 1, "test_pin", 2);
    let mut events = cast(&mut arena, 0, "rescue_chain", 2);
    events.extend(idle(&mut arena, SETTLE));
    assert_eq!(arena.fighters[2].position, from);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::DisplacementResisted { target: 2, .. })),
        "{events:?}"
    );
}

/// Hearthring: a ring at a point lowering the damage allies inside take,
/// up to its cap, the Sunwarden included, lingering a moment after they
/// leave.
#[test]
fn hearthring_lowers_the_damage_allies_inside_take_up_to_its_cap() {
    let zone = spell("hearthring").spell().area.clone().unwrap();
    let cap = zone.max_targets as usize;
    let lowered = zone
        .zone
        .as_ref()
        .unwrap()
        .rules
        .iter()
        .flat_map(|rule| rule.effects.iter())
        .find_map(damage_taken)
        .map(i32::from)
        .expect("the ring lowers damage taken");
    // A match seats three a side at most: every ally within the cap.
    assert!(cap >= 3);
    let mut arena = duel(3);
    // Allies 0 and 2 inside the ring; ally 4 outside it.
    let point = near(0, 2_000);
    arena.fighters[2].position = near(1_000, 3_000);
    arena.fighters[4].position = near(0, 2_000 + radius(&zone.shape) as i32 + 1_000);
    cast_at(&mut arena, 0, "hearthring", point);
    idle(&mut arena, 2);
    let inside: Vec<usize> = (0..arena.fighters.len())
        .filter(|unit| unit % 2 == 0)
        .filter(|&unit| holds(&arena, unit, "hearthring"))
        .collect();
    assert_eq!(inside, [0, 2]);
    let ally = *inside.iter().find(|&&unit| unit != 0).unwrap();
    arena.fighters[1].position = near(0, 0);
    let events = cast(&mut arena, 1, "pulse", ally);
    assert_eq!(taken(&events, 1, ally), [scaled(damage("pulse"), lowered)]);
    // Gone from the ring, it lingers a moment, then ends.
    arena.fighters[ally].position = near(0, 14_000);
    idle(&mut arena, 1);
    assert!(holds(&arena, ally, "hearthring"), "it lingers");
    idle(&mut arena, TICKS_PER_SECOND as u32);
    assert!(!holds(&arena, ally, "hearthring"));
}

// ---- Passives ------------------------------------------------------------

/// The `percent` of each of Sun Tithe's `Trigger` shields: `(plain, in
/// Molten Vigil)`, and its cap in percent of the bearer's health.
fn tithe() -> (u32, u32, u32) {
    let mut plain = None;
    let mut vigil = None;
    let mut cap = None;
    for effect in effects("sun_tithe") {
        let SpellEffect::Proc { rule, .. } = effect else {
            continue;
        };
        let (percent, max) = rule
            .effects
            .iter()
            .find_map(|effect| match *effect {
                SpellEffect::Shield {
                    scale: Some(ShieldScale::Trigger(percent)),
                    max_percent,
                    ..
                } => Some((percent, max_percent)),
                _ => None,
            })
            .expect("a Trigger shield");
        cap = max;
        if rule.while_aura == Some(spell("molten_vigil")) {
            vigil = Some(percent);
        } else {
            assert_eq!(rule.unless_aura, Some(spell("molten_vigil")));
            plain = Some(percent);
        }
    }
    (plain.unwrap(), vigil.unwrap(), cap.expect("a cap"))
}

/// Sun Tithe: each Radiant blow shields the lowest-health ally within its
/// reach for a share of the blow, never the Sunwarden, not even with no
/// ally in reach (the user's decision 2026-12-14: allies only, so in 1v1
/// it shields no one); physical blows tithe nothing.
#[test]
fn sun_tithe_shields_the_lowest_ally_in_reach_and_never_the_sunwarden() {
    let (plain, _, _) = tithe();
    let mut arena = duel(3);
    // Ally 2 hurt more than ally 4; the Sunwarden most of all.
    arena.fighters[2].health = at_percent(&arena, 2, 50);
    arena.fighters[4].health = at_percent(&arena, 4, 80);
    arena.fighters[0].health = at_percent(&arena, 0, 20);
    let events = cast(&mut arena, 0, "searbrand", 1);
    let hit = hits(&events, "searbrand")[0].2;
    assert_eq!(shield_of(&arena, 2, "sun_tithe"), hit * plain / 100);
    assert_eq!(shield_of(&arena, 4, "sun_tithe"), 0);
    assert_eq!(shield_of(&arena, 0, "sun_tithe"), 0);
    // A physical blow tithes nothing.
    let before = shield_of(&arena, 2, "sun_tithe");
    cast(&mut arena, 0, "anvil_blow", 1);
    assert_eq!(shield_of(&arena, 2, "sun_tithe"), before);
    // A Slagburn pulse is a Radiant blow too.
    let mut arena = duel(2);
    arena.fighters[2].health = at_percent(&arena, 2, 50);
    cast(&mut arena, 0, "slagburn", 1);
    idle(&mut arena, slagburn_interval() + 1);
    assert!(shield_of(&arena, 2, "sun_tithe") > 0);
    // With no ally in reach, no one: not itself.
    let mut arena = duel(2);
    arena.fighters[2].position = near(0, 20_000);
    let events = cast(&mut arena, 0, "searbrand", 1);
    assert!(hits(&events, "searbrand")[0].2 > 0);
    assert_eq!(shield_of(&arena, 0, "sun_tithe"), 0);
    assert_eq!(shield_of(&arena, 2, "sun_tithe"), 0);
    // Nor in a duel, with no ally at all.
    let mut arena = duel(1);
    cast(&mut arena, 0, "searbrand", 1);
    assert_eq!(shield_of(&arena, 0, "sun_tithe"), 0);
}

/// Ticks between Slagburn's pulses.
fn slagburn_interval() -> u32 {
    effects("slagburn")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::DamageOverTime {
                tick_interval_ticks,
                ..
            } => Some(*tick_interval_ticks),
            _ => None,
        })
        .expect("a burn")
}

/// Sun Tithe in Molten Vigil takes its larger share; its shields add up to
/// their cap.
#[test]
fn sun_tithe_takes_its_larger_share_in_molten_vigil_and_stacks_to_its_cap() {
    let (plain, vigil, cap) = tithe();
    assert!(vigil > plain);
    let mut arena = duel(2);
    arena.fighters[2].health = at_percent(&arena, 2, 50);
    cast(&mut arena, 0, "molten_vigil", 0);
    let events = cast(&mut arena, 0, "searbrand", 1);
    // The splash on enemy 3 is a Radiant blow too: each tithes.
    let struck = hits(&events, "searbrand");
    assert_eq!(struck.len(), 2);
    let one: u32 = struck.iter().map(|&(_, _, hit)| hit * vigil / 100).sum();
    assert_eq!(shield_of(&arena, 2, "sun_tithe"), one);
    let most = arena.fighters[2].max_health() * cap / 100;
    let mut casts = 1;
    while shield_of(&arena, 2, "sun_tithe") < most && casts < 20 {
        cast(&mut arena, 0, "searbrand", 1);
        casts += 1;
    }
    assert!(casts > 1 && casts < 20);
    assert_eq!(
        shield_of(&arena, 2, "sun_tithe"),
        most,
        "stacked to its cap"
    );
}

/// White Heat: from its Zeal threshold up the Sunwarden deals more Radiant
/// damage; below it, none.
#[test]
fn white_heat_raises_radiant_damage_from_its_zeal_threshold() {
    let threshold = class_kit(SUNWARDEN)
        .thresholds
        .iter()
        .find(|threshold| threshold.spell == spell("white_heat"))
        .expect("White Heat's threshold");
    let raise = percent_of("white_heat", damage_done);
    let brand = |zeal_at: u32| {
        let mut arena = duel(1);
        set_zeal(&mut arena, zeal_at);
        idle(&mut arena, 1);
        let heated = holds(&arena, 0, "white_heat");
        let events = cast(&mut arena, 0, "searbrand", 1);
        (heated, hits(&events, "searbrand")[0].2)
    };
    assert_eq!(
        brand(threshold.at_least),
        (true, scaled(damage("searbrand"), raise))
    );
    assert_eq!(brand(threshold.at_least - 1), (false, damage("searbrand")));
}

// ---- The user's rules across the kit -------------------------------------

/// Every ability whose use the kit names (not the shared Break Free, not
/// the passives' hidden abilities). `(key, target)` for each, for a duel of
/// two: enemies 1 and 3, ally 2.
fn every_ability() -> Vec<(SpellId, Option<usize>)> {
    let shared: Vec<SpellId> = crate::data::CombatData::embedded().shared().collect();
    class_kit(SUNWARDEN)
        .spells
        .iter()
        .filter(|id| !shared.contains(id))
        .filter(|id| id.spell().spell_type != crate::spells::SpellType::Passive)
        .map(|&id| {
            let target = match id.spell().target {
                SpellTarget::SelfTarget | SpellTarget::Friendly => Some(0),
                SpellTarget::FriendlyNotSelf => Some(2),
                SpellTarget::Ground => None,
                _ => Some(1),
            };
            (id, target)
        })
        .collect()
}

/// The kit's 22 abilities, no more.
#[test]
fn the_kit_holds_its_twenty_two_abilities() {
    assert_eq!(every_ability().len(), 22);
}

/// Every weapon blow (hammer and chain) is in the Weapon school and every
/// other ability in the Radiant one; a disarm stops each Weapon ability
/// and no Radiant one, a silence each Radiant one and no Weapon one (the
/// proposed default).
#[test]
fn disarm_stops_every_chain_and_hammer_ability_and_silence_every_radiant_one() {
    let ready = |hindrance: &str| {
        let mut arena = duel(2);
        // A caster opponent with the hindrances, 1.5 m away.
        arena.fighters[1] = Combatant::of_class(Class::Test, near(0, -1_500), HALF_TURN);
        cast(&mut arena, 1, hindrance, 0);
        set_zeal(&mut arena, 100);
        arena.fighters[1].health = at_percent(&arena, 1, sundown_below()) - 1;
        arena.fighters[0].gcd_remaining = 0;
        arena
    };
    let mut weapon = 0;
    let mut radiant = 0;
    for (hindrance, stops) in [
        ("wrench", Rejection::Disarmed),
        ("hush", Rejection::Silenced),
    ] {
        let arena = ready(hindrance);
        for (id, target) in every_ability() {
            let def = id.spell();
            let blade = def.school == Some(crate::schools::School::named("Weapon"));
            assert_eq!(blade, def.weapon, "{}", def.name);
            if !blade {
                assert_eq!(
                    def.school,
                    Some(crate::schools::School::named("Radiant")),
                    "{}",
                    def.name
                );
            }
            let refused = match target {
                Some(target) => arena.can_cast(0, id, Some(target)),
                None => arena.can_cast_at(0, id, AT),
            };
            let stopped = match stops {
                Rejection::Disarmed => blade,
                _ => !blade,
            };
            if stopped {
                assert_eq!(refused, Err(stops), "{hindrance}: {}", def.name);
            } else {
                assert_eq!(refused, Ok(()), "{hindrance}: {}", def.name);
            }
            if stops == Rejection::Disarmed {
                if blade {
                    weapon += 1;
                } else {
                    radiant += 1;
                }
            }
        }
    }
    assert!(weapon > 0 && radiant > 0);
}

/// The user's decision: Radiant effects are Magic, weapon effects
/// undispellable. Every lasting effect a Radiant ability leaves is Magic
/// but Slagburn's healing reduction (no healing reduction is ever
/// dispellable) and White Heat (a passive's); every one a weapon ability
/// leaves is undispellable but Crucible Blow's Radiant debuff; Sun Tithe's
/// shields are Magic. An enemy's purge takes Slagskin.
#[test]
fn radiant_effects_are_magic_and_weapon_effects_undispellable() {
    use crate::dispel::DispelType;
    let healing_reduction = |id: SpellId, leaf: u8| {
        matches!(
            crate::auras::aura_spec(id, leaf).map(|spec| spec.effect),
            Some(crate::auras::AuraEffect::HealingTaken(_))
        )
    };
    let mut checked = 0;
    for &id in &class_kit(SUNWARDEN).spells {
        let def = id.spell();
        let radiant = def.school == Some(crate::schools::School::named("Radiant"));
        for leaf in 0..def.leaves().len() as u8 {
            let Some(_) = crate::auras::aura_spec(id, leaf) else {
                continue;
            };
            let expected = match id {
                _ if id == spell("white_heat") => DispelType::Undispellable,
                _ if id == spell("sun_tithe") => {
                    match crate::auras::aura_spec(id, leaf).unwrap().effect {
                        crate::auras::AuraEffect::Shield => DispelType::Magic,
                        _ => DispelType::Undispellable,
                    }
                }
                _ if id == spell("crucible_blow") => DispelType::Magic,
                _ if healing_reduction(id, leaf) => DispelType::Undispellable,
                _ if radiant => DispelType::Magic,
                _ => DispelType::Undispellable,
            };
            assert_eq!(
                def.dispel_of(leaf),
                Some(expected),
                "{} leaf {leaf}",
                def.name
            );
            checked += 1;
        }
    }
    assert!(checked > 10, "{checked}");
    let mut arena = duel(1);
    cast(&mut arena, 0, "slagskin", 0);
    let events = cast(&mut arena, 1, "test_lye", 0);
    assert_eq!(dispelled(&events), [(0, spell("slagskin"))]);
}
