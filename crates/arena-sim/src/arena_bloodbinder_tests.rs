//! Behaviour tests for the Bloodbinder's kit (Phase 3 step b,
//! docs/classes/bloodbinder.md): one test per ability proving its main
//! effect, the passives (Lifeprice's Blood from health paid and lost, and
//! its rule that a health-cost heal never lands on its caster; Bled Thin's
//! healing growing with missing health), Blood (20 at the start, fading
//! 8 s after the last gain), the signature bonds (Kinbond moving a share
//! of every blow and overhealing, Communion of Blood splitting blows and
//! echoing heals, Exchanged Hearts swapping health) and the decisions
//! proposed 2026-12-14 (to confirm): enemy damage gives half the Blood
//! health costs do, the split schools, Kinbond purgeable, the saves'
//! shared cooldown, Congealing Pool rooting each enemy once a cast, and
//! health costs that are not damage.
//!
//! As the other kits' tests do, a Bloodbinder is seated by hand in a
//! match of the melee fixture, whose kit has the blows, casts, heals,
//! controls, purges and debuffs the tests need from the others. They run
//! on the shipped data and read every number from it, so retuning the
//! class keeps them true; only the kit's design is fixed here.

use super::*;
use crate::data::ticks;
use crate::links::{Transfer, percent_of, split};
use crate::map::fixture;
use crate::resources::shares_lost;

const BLOODBINDER: Class = Class::Bloodbinder;
/// Where the Bloodbinder stands, mid-floor of the fixture with open floor
/// 15 m around; it faces −Z (facing 0).
const AT: Position = Position { x: 0, z: 0 };
/// How far in front its enemies stand.
const FRONT: i32 = 5_000;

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
/// Bloodbinder in seat 0 at `AT` facing −Z, auto attacks off. Its allies
/// (even actors) stand 3 m behind it, 2 m apart, and its enemies (odd
/// actors) `FRONT` in front, 1.2 m apart, facing it.
fn duel(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    // Exact health in every test (ADR 0191 has its own).
    arena.health_permille = 0;
    arena.fighters[0] = Combatant::of_class(BLOODBINDER, AT, 0);
    for actor in 1..arena.fighters.len() {
        arena.fighters[actor].position = if actor % 2 == 1 {
            near([0, 1_200, -1_200][actor / 2], -FRONT)
        } else {
            near(2_000 * (actor as i32 / 2) - 3_000, 3_000)
        };
        arena.fighters[actor].facing = if actor % 2 == 1 { HALF_TURN } else { 0 };
    }
    arena
}

/// Moves `actor` to `at` (and forgets the old places, so lag
/// compensation reads the new one).
fn place(arena: &mut Arena, actor: usize, at: Position) {
    arena.fighters[actor].position = at;
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
}

/// Clears `actor`'s GCD and `key`'s cooldown and casts it at `target`
/// this tick; this tick's events, refusing any rejection.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let events = try_cast(arena, actor, key, target);
    assert_eq!(rejected(&events), None, "{key}: {events:?}");
    events
}

/// As [`cast`], refusals allowed. A Bloodbinder is given the Blood `key`
/// costs first (only its cost).
fn try_cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    ready(arena, actor, key);
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }])
}

fn ready(arena: &mut Arena, actor: usize, key: &str) {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell(key).index()] = 0;
    if fighter.class == BLOODBINDER && fighter.resource(Resource::Blood) < blood_cost(key) {
        fighter.set_resource(Resource::Blood, blood_cost(key));
    }
}

/// Casts the ground ability `key` at `point`, as [`cast`].
fn cast_at(arena: &mut Arena, actor: usize, key: &str, point: Position) -> Vec<ArenaEvent> {
    ready(arena, actor, key);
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

/// `(target, amount)` of each heal of `key`, direct or periodic.
fn heals(events: &[ArenaEvent], key: &str) -> Vec<(usize, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                target,
                amount,
                source: Source::Spell(s) | Source::Periodic(s),
                ..
            } if s == spell(key) => Some((target, amount)),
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

/// `(from, to, amount, kind)` of each moved part.
fn moved(events: &[ArenaEvent]) -> Vec<(usize, usize, u32, Transfer)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Transferred {
                from,
                to,
                amount,
                kind,
                ..
            } => Some((from, to, amount, kind)),
            _ => None,
        })
        .collect()
}

fn blood(arena: &Arena) -> u32 {
    arena.fighters[0].resource(Resource::Blood)
}

fn set_blood(arena: &mut Arena, value: u32) {
    arena.fighters[0].set_resource(Resource::Blood, value);
}

/// What `key` costs of Blood.
fn blood_cost(key: &str) -> u32 {
    spell(key)
        .spell()
        .resource_costs
        .iter()
        .filter(|cost| cost.resource == Resource::Blood)
        .map(|cost| cost.amount)
        .sum()
}

fn effects(key: &str) -> Vec<SpellEffect> {
    spell(key).spell().effects.clone()
}

/// The amount of `key`'s first direct damage effect (a `Conditional`'s
/// plain branch for one that holds it: Vein Hook's).
fn damage(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            SpellEffect::Conditional { otherwise, .. } => {
                otherwise.iter().find_map(|effect| match effect {
                    SpellEffect::Damage { amount, .. } => Some(*amount),
                    _ => None,
                })
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} deals damage"))
}

/// The amount of `key`'s first heal (of its zone's rules for a zone).
fn heal(key: &str) -> u32 {
    let def = spell(key).spell();
    let zone = def
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
        .map(|zone| zone.rules.iter().flat_map(|rule| rule.effects.clone()))
        .into_iter()
        .flatten();
    def.effects
        .iter()
        .cloned()
        .chain(zone)
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(amount),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} heals"))
}

/// The Blood `key` grants by a plain effect.
fn blood_of(key: &str) -> u32 {
    effects(key)
        .iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: Resource::Blood,
                amount,
            } => *amount,
            _ => 0,
        })
        .sum()
}

/// The percentage of `key`'s first effect of the given kind.
fn percent_of_kind(key: &str, kind: fn(&SpellEffect) -> Option<i16>) -> i32 {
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

fn movement(effect: &SpellEffect) -> Option<i16> {
    match effect {
        SpellEffect::MovementSpeed { percentage, .. } => Some(*percentage),
        _ => None,
    }
}

fn healing_taken(effect: &SpellEffect) -> Option<i16> {
    match effect {
        SpellEffect::HealingTaken { percentage, .. } => Some(*percentage),
        _ => None,
    }
}

/// The control `key` puts on and its base duration (its first, of its
/// zone's rules for a zone).
fn control_of(key: &str) -> (Control, u32) {
    let def = spell(key).spell();
    let zone = def
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
        .map(|zone| zone.rules.iter().flat_map(|rule| rule.effects.clone()))
        .into_iter()
        .flatten();
    def.effects
        .iter()
        .cloned()
        .chain(zone)
        .find_map(|effect| match effect {
            SpellEffect::CrowdControl {
                control,
                duration_ticks,
                ..
            } => Some((control, duration_ticks)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} controls"))
}

/// `(per pulse, interval, pulses)` of `key`'s damage over time.
fn dot(key: &str) -> (u32, u32, u32) {
    effects(key)
        .iter()
        .find_map(|effect| match *effect {
            SpellEffect::DamageOverTime {
                total_damage,
                duration_ticks,
                tick_interval_ticks,
                ..
            } => {
                let count = duration_ticks / tick_interval_ticks;
                Some((total_damage / count, tick_interval_ticks, count))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} bleeds"))
}

/// `amount` changed by `percent` (as the pipelines round: down).
fn scaled(amount: u32, percent: i32) -> u32 {
    crate::auras::rated(amount, percent)
}

/// Bled Thin's bonus at `health` of the Bloodbinder's pool, percent.
fn bled_thin(health: u32) -> i32 {
    let kit = class_kit(BLOODBINDER);
    let max = crate::arena::max_health(BLOODBINDER);
    let missing = (u64::from(max - health) * 100 / u64::from(max)) as i32;
    let rule = crate::data::CombatData::embedded()
        .class_of(BLOODBINDER)
        .unwrap()
        .passives
        .iter()
        .flat_map(|passive| &passive.effects)
        .find_map(|effect| match effect {
            crate::data::PassiveEffectData::HealingDone {
                missing_health: Some(rule),
                ..
            } => Some(*rule),
            _ => None,
        })
        .expect("Bled Thin");
    let _ = kit;
    (missing / rule.every_percent as i32 * rule.percent as i32).min(rule.max_percent as i32)
}

fn holds(arena: &Arena, unit: usize, key: &str) -> bool {
    arena.fighters[unit]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key))
}

/// The most ticks left on `unit`'s auras of `key`.
fn left(arena: &Arena, unit: usize, key: &str) -> u32 {
    arena.fighters[unit]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell(key))
        .map(|aura| aura.remaining_ticks)
        .max()
        .unwrap_or(0)
}

/// Straight-line distance between two points, millimetres.
fn gap(a: Position, b: Position) -> u32 {
    (a.distance_squared(b) as f64).sqrt().round() as u32
}

fn max(arena: &Arena, unit: usize) -> u32 {
    arena.fighters[unit].max_health()
}

/// Blood for `lost` health from `from` at 1 per `every` percent.
fn blood_for(arena: &Arena, from: u32, lost: u32, every: u32) -> u32 {
    shares_lost(from, lost, max(arena, 0), every)
}

// ---- Resources and passives ----------------------------------------------

/// Blood starts each round at 20 and fades only once 8 s pass with none
/// gained.
#[test]
fn blood_starts_at_twenty_and_fades_eight_seconds_after_the_last_gain() {
    let kit = class_kit(BLOODBINDER);
    let pool = kit.resource(Resource::Blood).unwrap();
    assert_eq!((pool.start, pool.max), (20, 100));
    let mut arena = duel(1);
    assert_eq!(blood(&arena), 20);
    set_blood(&mut arena, 50);
    cast_through(&mut arena, 0, "vein_hook", 1);
    let after = blood(&arena);
    idle(&mut arena, ticks(7_000));
    assert_eq!(blood(&arena), after);
    idle(&mut arena, ticks(2_500));
    assert!(blood(&arena) < after);
}

/// Lifeprice: health paid for a spell gives 1 Blood per 1% of the pool;
/// health lost to an enemy blow 1 per 2% (decision 1, proposed).
#[test]
fn lifeprice_gives_blood_for_health_paid_and_half_as_much_for_enemy_blows() {
    let mut arena = duel(1);
    set_blood(&mut arena, 0);
    let cost = spell("quickened_pulse").spell().health_cost;
    assert!(cost > 0);
    let from = arena.fighters[0].health;
    cast(&mut arena, 0, "quickened_pulse", 0);
    assert_eq!(arena.fighters[0].health, from - cost);
    assert_eq!(blood(&arena), blood_for(&arena, from, cost, 1));
    set_blood(&mut arena, 0);
    let from = arena.fighters[0].health;
    let events = cast(&mut arena, 1, "test_strike", 0);
    let [(_, _, taken)] = hits(&events, "test_strike")[..] else {
        panic!("{events:?}");
    };
    assert_eq!(blood(&arena), blood_for(&arena, from, taken, 2));
    assert!(blood(&arena) < blood_for(&arena, from, taken, 1));
}

/// Health costs are not damage: absorbs and reductions never lower them,
/// damage-taken increases never raise them, and paying one never breaks
/// a control on the Bloodbinder (a root that damage breaks past a
/// threshold holds through a 20% cost).
#[test]
fn health_costs_are_not_damage() {
    let mut arena = duel(2);
    cast(&mut arena, 1, "test_brand", 0);
    cast(&mut arena, 0, "coagulant_skin", 0);
    let cost = spell("clotting_ward").spell().health_cost;
    assert!(cost > 0);
    let from = arena.fighters[0].health;
    let events = cast(&mut arena, 0, "clotting_ward", 2);
    assert_eq!(arena.fighters[0].health, from - cost);
    assert!(!events.iter().any(|event| matches!(
        event,
        ArenaEvent::Hit { target: 0, .. } | ArenaEvent::Absorbed { target: 0, .. }
    )));
    // A root on it, then Opened Artery's 18% cost (past a root's 15%): the
    // root holds.
    cast(&mut arena, 1, "test_pin", 0);
    assert!(arena.fighters[0].auras.controls().has(Control::Root));
    arena.fighters[2].health = max(&arena, 2) / 5;
    let cost = spell("opened_artery").spell().health_cost;
    assert!(u64::from(cost) * 100 >= u64::from(max(&arena, 0)) * 15);
    let events = cast(&mut arena, 0, "opened_artery", 2);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::ControlBroken { target: 0, .. }))
    );
    idle(&mut arena, 2);
    assert!(arena.fighters[0].auras.controls().has(Control::Root));
}

/// Bled Thin: healing done grows 1% for every 4% of its health missing,
/// up to the cap.
#[test]
fn bled_thin_raises_healing_with_missing_health_up_to_its_cap() {
    let wellspring = heal("red_wellspring");
    for share in [100, 60, 10] {
        let mut arena = duel(2);
        let health = max(&arena, 0) * share / 100;
        arena.fighters[0].health = health;
        arena.fighters[2].health = 1_000;
        let events = cast_through(&mut arena, 0, "red_wellspring", 2);
        assert_eq!(
            heals(&events, "red_wellspring"),
            [(2, scaled(wellspring, bled_thin(health)))],
            "{share}%"
        );
    }
    assert_eq!(bled_thin(3_000), 20, "capped");
}

/// Lifeprice: a heal of a spell with a health cost never lands on its
/// caster, unless the ability `heals_caster`: Crimson Font gives its
/// caster a place and heals it (the user's request of 2026-12-21).
#[test]
fn lifeprice_health_cost_heals_never_land_on_their_caster() {
    let mut arena = duel(3);
    for unit in [0, 2, 4] {
        arena.fighters[unit].health = max(&arena, unit) / 2;
    }
    let events = cast(&mut arena, 0, "communion_of_blood", 0);
    let mut healed: Vec<usize> = heals(&events, "communion_of_blood")
        .iter()
        .map(|&(unit, _)| unit)
        .collect();
    healed.sort();
    assert_eq!(healed, [2, 4]);
    // Crimson Font under all three: each holds a place and heals, the
    // Bloodbinder too.
    let mut arena = duel(3);
    for unit in [0, 2, 4] {
        arena.fighters[unit].health = max(&arena, unit) / 2;
    }
    let point = near(0, 1_500);
    cast_at(&mut arena, 0, "crimson_font", point);
    let events = idle(&mut arena, ticks(3_000));
    let area = arena.fighters[0].areas[0];
    assert!(area.holds(0), "a place for the caster");
    assert!(area.holds(2) && area.holds(4));
    assert!(
        heals(&events, "crimson_font")
            .iter()
            .any(|&(unit, _)| unit == 0)
    );
    assert!(
        heals(&events, "crimson_font")
            .iter()
            .any(|&(unit, _)| unit == 2)
    );
}

// ---- Healing & Throughput --------------------------------------------------

/// Vital Offering: a timed heal on an ally paid in health, never on
/// itself.
#[test]
fn vital_offering_trades_health_for_an_ally_s_heal() {
    let mut arena = duel(2);
    ready(&mut arena, 0, "vital_offering");
    assert_eq!(
        arena.can_cast(0, spell("vital_offering"), Some(0)),
        Err(Rejection::InvalidTarget)
    );
    set_blood(&mut arena, 0);
    arena.fighters[2].health = 1_000;
    let from = arena.fighters[0].health;
    let cost = spell("vital_offering").spell().health_cost;
    let events = cast_through(&mut arena, 0, "vital_offering", 2);
    assert_eq!(arena.fighters[0].health, from - cost);
    let [(2, healed)] = heals(&events, "vital_offering")[..] else {
        panic!("{events:?}");
    };
    let base = heal("vital_offering");
    assert!(
        healed == scaled(base, bled_thin(from)) || healed == scaled(base, bled_thin(from - cost)),
        "{healed}"
    );
    assert_eq!(blood(&arena), blood_for(&arena, from, cost, 1));
}

/// Crimson Font: a pool healing up to three allies inside every second.
#[test]
fn crimson_font_heals_allies_standing_in_it_each_second() {
    let area = spell("crimson_font").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 3);
    let mut arena = duel(3);
    for unit in [2, 4] {
        arena.fighters[unit].health = max(&arena, unit) / 2;
    }
    let point = arena.fighters[2].position;
    cast_at(&mut arena, 0, "crimson_font", point);
    let events = idle(&mut arena, ticks(3_000));
    let on_two: Vec<u32> = heals(&events, "crimson_font")
        .iter()
        .filter(|&&(unit, _)| unit == 2)
        .map(|&(_, amount)| amount)
        .collect();
    assert!(on_two.len() >= 2, "{on_two:?}");
    let base = heal("crimson_font");
    let full = scaled(base, bled_thin(arena.fighters[0].health));
    assert!(
        on_two
            .iter()
            .all(|&amount| amount >= base && amount <= full.max(base) + base / 10)
    );
}

/// Red Wellspring: a timed Blood-cost heal, itself included.
#[test]
fn red_wellspring_spends_blood_on_a_big_heal_itself_included() {
    let mut arena = duel(1);
    arena.fighters[0].health = max(&arena, 0) - heal("red_wellspring") * 2;
    let health = arena.fighters[0].health;
    set_blood(&mut arena, blood_cost("red_wellspring"));
    let events = cast_through(&mut arena, 0, "red_wellspring", 0);
    assert_eq!(
        heals(&events, "red_wellspring"),
        [(0, scaled(heal("red_wellspring"), bled_thin(health)))]
    );
    assert!(blood(&arena) < blood_cost("red_wellspring"));
}

/// Communion of Blood: every blow on a linked unit is split evenly among
/// them, and the Bloodbinder's Blood-cost heal on one echoes to the
/// others, itself included, while a health-cost heal does not echo back
/// to it.
#[test]
fn communion_of_blood_splits_blows_and_echoes_heals() {
    let mut arena = duel(3);
    cast(&mut arena, 0, "communion_of_blood", 0);
    for unit in [0, 2, 4] {
        assert!(holds(&arena, unit, "communion_of_blood"), "{unit}");
    }
    let before: Vec<u32> = arena.fighters.iter().map(|f| f.health).collect();
    let events = cast(&mut arena, 1, "test_strike", 2);
    let (each, _) = split(damage("test_strike"), 3);
    let mut shared: Vec<(usize, u32)> = moved(&events)
        .iter()
        .filter(|&&(from, _, _, kind)| from == 2 && kind == Transfer::Shared)
        .map(|&(_, to, amount, _)| (to, amount))
        .collect();
    shared.sort();
    assert_eq!(shared, [(0, each), (4, each)]);
    for unit in [0, 4] {
        assert_eq!(arena.fighters[unit].health, before[unit] - each, "{unit}");
    }
    // Red Wellspring on one echoes to the other two, the Bloodbinder too.
    arena.fighters[0].health = max(&arena, 0) / 2;
    let health = arena.fighters[0].health;
    let echo = |events: &[ArenaEvent]| {
        let mut to: Vec<usize> = moved(events)
            .iter()
            .filter(|&&(_, _, _, kind)| kind == Transfer::Echoed)
            .map(|&(_, to, _, _)| to)
            .collect();
        to.sort();
        to
    };
    let events = cast_through(&mut arena, 0, "red_wellspring", 2);
    assert_eq!(echo(&events), [0, 4]);
    let echoed = moved(&events)
        .iter()
        .find(|&&(_, to, _, kind)| to == 4 && kind == Transfer::Echoed)
        .map(|&(_, _, amount, _)| amount)
        .unwrap();
    let percent = match effects("communion_of_blood")
        .iter()
        .find(|effect| matches!(effect, SpellEffect::Link { .. }))
        .unwrap()
    {
        SpellEffect::Link { rules, .. } => u32::from(rules.echo_percent),
        _ => unreachable!(),
    };
    assert_eq!(
        echoed,
        scaled(
            percent_of(heal("red_wellspring"), percent),
            bled_thin(health)
        )
    );
    // Vital Offering (a health cost) echoes to the ally, never back to it.
    let events = cast_through(&mut arena, 0, "vital_offering", 2);
    assert_eq!(echo(&events), [4]);
}

/// Clotting Ward on the Bloodbinder itself (the user's request of
/// 2026-12-21): it shields its caster as it does an ally.
#[test]
fn clotting_ward_shields_its_caster_too() {
    let mut arena = duel(2);
    assert!(arena.can_cast(0, spell("clotting_ward"), Some(0)).is_ok());
    cast(&mut arena, 0, "clotting_ward", 0);
    let held: u32 = arena.fighters[0]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell("clotting_ward") && aura.is_shield())
        .map(|aura| aura.amount)
        .sum();
    assert_eq!(held, max(&arena, 0) / 5);
}

/// Opened Artery (the user's request of 2026-12-21): heals 50% more
/// (15,750, was 10,500) and costs 10% less health (5,400, was 6,000).
#[test]
fn opened_artery_heals_half_again_for_a_tenth_less_health() {
    assert_eq!(heal("opened_artery"), 10_500 * 3 / 2);
    assert_eq!(spell("opened_artery").spell().health_cost, 6_000 * 9 / 10);
}

/// Clotting Ward: a shield on an ally that gives Blood back when used up.
#[test]
fn clotting_ward_shields_an_ally_and_refunds_blood_when_used_up() {
    let mut arena = duel(2);
    cast(&mut arena, 0, "clotting_ward", 2);
    let held: u32 = arena.fighters[2]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell("clotting_ward") && aura.is_shield())
        .map(|aura| aura.amount)
        .sum();
    assert_eq!(held, max(&arena, 2) / 5);
    set_blood(&mut arena, 0);
    cast(&mut arena, 1, "test_strike", 2);
    assert!(!holds(&arena, 2, "clotting_ward"), "used up");
    let refund = match &effects("clotting_ward")[0] {
        SpellEffect::Shield { on_depleted, .. } => on_depleted
            .as_ref()
            .and_then(|trigger| {
                trigger.effects.iter().find_map(|effect| match effect {
                    SpellEffect::GainResource {
                        resource: Resource::Blood,
                        amount,
                    } => Some(*amount),
                    _ => None,
                })
            })
            .expect("a refund"),
        other => panic!("a shield: {other:?}"),
    };
    assert_eq!(blood(&arena), refund);
}

/// Opened Artery: off the global cooldown, only on an ally strictly
/// below 30%, a large heal at once; it starts Exchanged Hearts' cooldown
/// (decision 5, proposed).
#[test]
fn opened_artery_saves_an_ally_below_thirty_percent_and_shares_a_cooldown() {
    let mut arena = duel(2);
    arena.fighters[2].health = max(&arena, 2) * 30 / 100;
    ready(&mut arena, 0, "opened_artery");
    assert_eq!(
        arena.can_cast(0, spell("opened_artery"), Some(2)),
        Err(Rejection::InvalidTarget),
        "exactly 30% is not below"
    );
    arena.fighters[2].health -= 1;
    let from = arena.fighters[0].health;
    let events = cast(&mut arena, 0, "opened_artery", 2);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let [(2, healed)] = heals(&events, "opened_artery")[..] else {
        panic!("{events:?}");
    };
    assert!(healed >= heal("opened_artery"));
    assert_eq!(
        arena.fighters[0].health,
        from - spell("opened_artery").spell().health_cost
    );
    assert!(arena.fighters[0].cooldown_remaining(spell("exchanged_hearts")) > 0);
}

/// Vein Hook: the attack input's basic spell, a timed hit healing the
/// Bloodbinder for half of what it deals, and Blood.
#[test]
fn vein_hook_is_the_attack_and_leeches_half_its_damage() {
    assert_eq!(
        class_kit(BLOODBINDER).attack,
        Some(Attack::Spell(spell("vein_hook")))
    );
    let mut arena = duel(1);
    arena.fighters[0].health = max(&arena, 0) / 2;
    let health = arena.fighters[0].health;
    set_blood(&mut arena, 0);
    let events = cast_through(&mut arena, 0, "vein_hook", 1);
    assert_eq!(hits(&events, "vein_hook"), [(0, 1, damage("vein_hook"))]);
    let [(0, healed)] = heals(&events, "vein_hook")[..] else {
        panic!("{events:?}");
    };
    assert_eq!(healed, scaled(damage("vein_hook") / 2, bled_thin(health)));
    assert_eq!(blood(&arena), blood_of("vein_hook"));
}

/// Vein Hook hits 40% harder than its 1,800 (the user's request of
/// 2026-12-21).
#[test]
fn vein_hook_hits_forty_percent_harder() {
    assert_eq!(damage("vein_hook"), 1_800 * 140 / 100);
}

/// Arterial Surge (the user's requests of 2026-12-21): every 10 s of the
/// world's clock, not a cooldown from its use, the next Vein Hook is
/// instant and heals three times as much; that cast spends it. Spent late
/// in a beat, the next comes moments later.
#[test]
fn arterial_surge_makes_the_next_vein_hook_instant_and_heal_thrice() {
    let surge = spell("arterial_surge");
    let hook = spell("vein_hook");
    let beat = u64::from(10 * crate::TICKS_PER_SECOND as u32);
    let surged = |arena: &Arena| arena.fighters[0].auras.iter().any(|a| a.spell == surge);
    let mut arena = duel(1);
    arena.fighters[0].health = max(&arena, 0) / 2;
    // The clock readies it, whatever the Bloodbinder does: step until it
    // lands (within one beat).
    let until_surged = |arena: &mut Arena| -> u64 {
        for _ in 0..=beat + 1 {
            if surged(arena) {
                return arena.tick();
            }
            assert!(
                arena.fighters[0].spell(hook).cast_ticks > 0,
                "timed until then"
            );
            idle(arena, 1);
        }
        panic!("no surge within a beat");
    };
    let first = until_surged(&mut arena);
    assert_eq!(arena.fighters[0].spell(hook).cast_ticks, 0, "instant");
    // Spent 8 s into the beat: the surged hook, at once, three times the
    // heal.
    idle(&mut arena, 8 * crate::TICKS_PER_SECOND as u32);
    assert!(surged(&arena), "held until used");
    let health = arena.fighters[0].health;
    let events = cast(&mut arena, 0, "vein_hook", 1);
    assert_eq!(hits(&events, "vein_hook"), [(0, 1, damage("vein_hook"))]);
    let [(0, healed)] = heals(&events, "vein_hook")[..] else {
        panic!("{events:?}");
    };
    assert_eq!(
        healed,
        scaled(damage("vein_hook") * 3 / 2, bled_thin(health)),
        "three times half"
    );
    assert!(events.iter().any(|e| matches!(
        e,
        ArenaEvent::AuraRemoved { spell, reason: AuraRemoval::Consumed, .. } if *spell == surge
    )));
    assert!(!surged(&arena), "spent");
    let spent = arena.tick();
    // The next beat readies it again about 2 s later: on the clock, not
    // 10 s after it was used.
    let second = until_surged(&mut arena);
    assert_eq!(second - first, beat, "on the world's beat");
    assert!(second - spent < 3 * u64::from(crate::TICKS_PER_SECOND as u32));
}

/// A beat landing on the very tick a surged Vein Hook is cast gives a new
/// surge, which that cast does not spend (the cast spends only the one it
/// held as the tick began).
#[test]
fn a_beat_on_the_casts_own_tick_keeps_its_new_surge() {
    let surge = spell("arterial_surge");
    let beat = u64::from(10 * crate::TICKS_PER_SECOND as u32);
    let surged = |arena: &Arena| arena.fighters[0].auras.iter().any(|a| a.spell == surge);
    let mut arena = duel(1);
    while !surged(&arena) {
        idle(&mut arena, 1);
    }
    // A cast on each tick around the next beat, the beat's own included.
    let next = (arena.tick() / beat + 1) * beat;
    let wait = (next - arena.tick() - 3) as u32;
    idle(&mut arena, wait);
    for offset in 0..6 {
        let mut tried = arena.clone();
        idle(&mut tried, offset);
        assert!(surged(&tried), "offset {offset}: held before the cast");
        let at = tried.tick();
        cast(&mut tried, 0, "vein_hook", 1);
        idle(&mut tried, 6);
        // A cast up to the beat's own tick leaves the beat's surge held; one
        // after it spends that surge.
        assert_eq!(surged(&tried), at <= next, "offset {offset} at tick {at}");
    }
}

/// A surge landing while a timed Vein Hook is under way (the user's report
/// of 2026-12-21) is not spent by it, nor does it empower it: that hook
/// heals its usual half, and the surge waits for the next one.
#[test]
fn a_surge_landing_mid_cast_is_kept_for_the_next_hook() {
    let surge = spell("arterial_surge");
    let beat = u64::from(10 * crate::TICKS_PER_SECOND as u32);
    let took = spell("vein_hook").spell().cast_ticks;
    assert!(took > 1, "Vein Hook is timed");
    let surged = |arena: &Arena| arena.fighters[0].auras.iter().any(|a| a.spell == surge);
    let mut arena = duel(1);
    arena.fighters[0].health = max(&arena, 0) / 2;
    // Starts from just before the cast would end at the beat to the
    // beat's own tick: the beat lands before, during or as it starts.
    let first = beat - u64::from(took) - 2;
    let wait = (first - arena.tick()) as u32;
    idle(&mut arena, wait);
    for start in first..=beat {
        let mut tried = arena.clone();
        idle(&mut tried, (start - first) as u32);
        assert!(!surged(&tried), "start {start}: no surge yet");
        let health = tried.fighters[0].health;
        let events = cast_through(&mut tried, 0, "vein_hook", 1);
        let [(0, healed)] = heals(&events, "vein_hook")[..] else {
            panic!("start {start}: {events:?}");
        };
        assert_eq!(
            healed,
            scaled(damage("vein_hook") / 2, bled_thin(health)),
            "start {start}: its usual half"
        );
        // Past the beat, whenever the cast ended.
        let past = (beat + 2).saturating_sub(tried.tick()) as u32;
        idle(&mut tried, past);
        assert!(surged(&tried), "start {start}: the surge is kept");
    }
}

/// Bursting Vessels: an instant hit and a bleed (Bleed).
#[test]
fn bursting_vessels_hits_then_bleeds() {
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "bursting_vessels", 1);
    assert_eq!(
        hits(&events, "bursting_vessels"),
        [(0, 1, damage("bursting_vessels"))]
    );
    let (per_pulse, interval, count) = dot("bursting_vessels");
    let events = idle(&mut arena, interval * count + 1);
    let pulses = events
        .iter()
        .filter(|event| {
            matches!(event,
            ArenaEvent::Hit { target: 1, damage, source: Source::Periodic(s), .. }
                if *s == spell("bursting_vessels") && *damage == per_pulse)
        })
        .count() as u32;
    assert_eq!(pulses, count);
    assert_eq!(
        spell("bursting_vessels").spell().dispel,
        Some(crate::dispel::DispelType::Bleed)
    );
}

// ---- Crowd Control & Disruption --------------------------------------------

/// Curdle: off the global cooldown, it stops a cast and locks its school.
#[test]
fn curdle_interrupts_off_the_gcd_and_locks_out() {
    let mut arena = duel(1);
    cast(&mut arena, 1, "rift_bolt", 0);
    let events = cast(&mut arena, 0, "curdle", 1);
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
}

/// Heartseize: a Blood-cost stun (3 s, proposed), Magic.
#[test]
fn heartseize_stuns_for_blood() {
    let (control, duration) = control_of("heartseize");
    assert_eq!((control, duration), (Control::Stun, ticks(3_000)));
    let mut arena = duel(1);
    set_blood(&mut arena, blood_cost("heartseize"));
    let events = cast(&mut arena, 0, "heartseize", 1);
    assert_eq!(
        controls(&events, "heartseize"),
        [(1, Control::Stun, duration)]
    );
    assert_eq!(blood(&arena), 0);
}

/// Bloodless Swoon: a 6 s incapacitate (the user's request of
/// 2026-12-21) on one target at a time. A bleed's first pulse does not
/// wake it (damage over time breaks it only past the incapacitate's
/// `periodic_percent`), its own bleeds' pulses do in time.
#[test]
fn bloodless_swoon_holds_one_target_and_bleeds_break_it_past_their_share() {
    let (control, duration) = control_of("bloodless_swoon");
    assert_eq!((control, duration), (Control::Incapacitate, ticks(6_000)));
    let mut arena = duel(2);
    let events = cast_through(&mut arena, 0, "bloodless_swoon", 1);
    assert_eq!(
        controls(&events, "bloodless_swoon"),
        [(1, Control::Incapacitate, duration)]
    );
    cast_through(&mut arena, 0, "bloodless_swoon", 3);
    assert!(!holds(&arena, 1, "bloodless_swoon"), "one at a time");
    assert!(holds(&arena, 3, "bloodless_swoon"));
    // Its own Thinned Blood: the first pulse leaves it asleep; pulses
    // reaching 5% of its health (the default share) wake it.
    cast(&mut arena, 0, "thinned_blood", 3);
    let (per_tick, interval, _) = dot("thinned_blood");
    idle(&mut arena, interval + 1);
    assert!(
        holds(&arena, 3, "bloodless_swoon"),
        "one pulse does not wake it"
    );
    let share = max(&arena, 3) * 5 / 100;
    let pulses = share.div_ceil(per_tick);
    assert!(u64::from(pulses) * u64::from(interval) < u64::from(duration));
    idle(&mut arena, interval * (pulses - 1) + 1);
    assert!(!holds(&arena, 3, "bloodless_swoon"));
}

/// Vertigo Bloom: up to three enemies within reach incapacitated, each
/// under its own diminishing returns shared with Bloodless Swoon.
#[test]
fn vertigo_bloom_incapacitates_up_to_three_near_enemies() {
    let area = spell("vertigo_bloom").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 3);
    let (control, duration) = control_of("vertigo_bloom");
    assert_eq!(control, Control::Incapacitate);
    let mut arena = duel(3);
    let events = cast(&mut arena, 0, "vertigo_bloom", 0);
    let mut held = controls(&events, "vertigo_bloom");
    held.sort();
    assert_eq!(
        held,
        [
            (1, Control::Incapacitate, duration),
            (3, Control::Incapacitate, duration),
            (5, Control::Incapacitate, duration)
        ]
    );
    // The next incapacitate on one of them is shortened.
    let mut arena = duel(1);
    cast(&mut arena, 0, "vertigo_bloom", 0);
    let (_, swoon) = control_of("bloodless_swoon");
    let events = cast_through(&mut arena, 0, "bloodless_swoon", 1);
    let [(1, Control::Incapacitate, shortened)] = controls(&events, "bloodless_swoon")[..] else {
        panic!("{events:?}");
    };
    assert!(shortened < swoon, "{shortened} < {swoon}");
}

/// Leaden Veins: a slow paid in health, on a cooldown.
#[test]
fn leaden_veins_slows_on_a_cooldown() {
    assert_eq!(percent_of_kind("leaden_veins", movement), -50);
    assert!(spell("leaden_veins").spell().cooldown_ticks > 0);
    let mut arena = duel(1);
    cast(&mut arena, 0, "leaden_veins", 1);
    assert!(holds(&arena, 1, "leaden_veins"));
    assert!(arena.fighters[1].auras.snared());
}

/// Congealing Pool: after its warning, it roots the enemies inside and
/// those who walk in, each once a cast (decision 6, proposed).
#[test]
fn congealing_pool_roots_each_enemy_once_a_cast() {
    let (control, _) = control_of("congealing_pool");
    assert_eq!(control, Control::Root);
    let area = spell("congealing_pool").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 3);
    let mut arena = duel(2);
    let point = arena.fighters[1].position;
    place(&mut arena, 3, near(15_000, -FRONT));
    let events = cast_at(&mut arena, 0, "congealing_pool", point);
    assert!(
        controls(&events, "congealing_pool").is_empty(),
        "a warning first"
    );
    let events = idle(&mut arena, area.delay_ticks + 1);
    assert_eq!(
        controls(&events, "congealing_pool")
            .iter()
            .map(|&(unit, control, _)| (unit, control))
            .collect::<Vec<_>>(),
        [(1, Control::Root)]
    );
    // A second enemy walks in: rooted too.
    place(&mut arena, 3, point);
    let events = idle(&mut arena, 2);
    assert_eq!(
        controls(&events, "congealing_pool")
            .iter()
            .map(|&(unit, _, _)| unit)
            .collect::<Vec<_>>(),
        [3]
    );
    // The first, freed, walks out and back: not rooted again.
    cast(&mut arena, 1, "test_unchain", 1);
    place(&mut arena, 1, near(15_000, -FRONT));
    idle(&mut arena, 2);
    place(&mut arena, 1, point);
    let events = idle(&mut arena, 2);
    assert!(
        controls(&events, "congealing_pool").is_empty(),
        "{events:?}"
    );
}

// ---- Defensives & Anti-CC --------------------------------------------------

/// Blood Tithe (`ichor_carapace`, was Ichor Carapace): off the global
/// cooldown, on a cooldown of its own, health costs paid in Blood (1 per
/// 1%), and no damage reduction (the user's request of 2026-12-21).
#[test]
fn blood_tithe_pays_health_costs_in_blood_and_cuts_no_damage() {
    assert_eq!(spell("ichor_carapace").spell().name, "Blood Tithe");
    assert!(
        effects("ichor_carapace")
            .iter()
            .all(|e| damage_taken(e).is_none())
    );
    assert!(spell("ichor_carapace").spell().cooldown_ticks > 0);
    assert!(spell("ichor_carapace").spell().shared_cooldown.0.is_empty());
    let mut arena = duel(1);
    cast(&mut arena, 0, "ichor_carapace", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let events = cast(&mut arena, 1, "test_strike", 0);
    assert_eq!(
        hits(&events, "test_strike"),
        [(1, 0, damage("test_strike"))],
        "no reduction"
    );
    set_blood(&mut arena, 50);
    let health = arena.fighters[0].health;
    let cost = spell("curdle").spell().health_cost;
    let reference = crate::data::CombatData::embedded()
        .rules()
        .summons
        .reference_health;
    let in_blood = (u64::from(cost) * 100).div_ceil(u64::from(reference)) as u32;
    let fighter = &mut arena.fighters[0];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell("curdle").index()] = 0;
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: spell("curdle"),
        target: Some(1),
    }]);
    assert_eq!(rejected(&events), None);
    assert_eq!(arena.fighters[0].health, health, "no health paid");
    assert_eq!(blood(&arena), 50 - in_blood);
}

/// Coagulant Skin: off the global cooldown, less damage taken (Magic).
#[test]
fn coagulant_skin_cuts_damage_taken() {
    let reduction = percent_of_kind("coagulant_skin", damage_taken);
    let mut arena = duel(1);
    cast(&mut arena, 0, "coagulant_skin", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let events = cast(&mut arena, 1, "test_strike", 0);
    assert_eq!(
        hits(&events, "test_strike"),
        [(1, 0, scaled(damage("test_strike"), reduction))]
    );
}

/// Coagulant Skin holds two charges (the user's request of 2026-12-21):
/// two casts back to back, then it waits.
#[test]
fn coagulant_skin_has_two_charges() {
    let skin = spell("coagulant_skin");
    assert_eq!(skin.spell().charges, 2);
    let mut arena = duel(1);
    for _ in 0..2 {
        assert_eq!(arena.can_cast(0, skin, Some(0)), Ok(()));
        let events = arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: skin,
            target: Some(0),
        }]);
        assert_eq!(rejected(&events), None, "{events:?}");
    }
    assert!(arena.can_cast(0, skin, Some(0)).is_err(), "both spent");
}

/// Crowd control costs Blood only, never health (the user's request of
/// 2026-12-21): every ability that lays a control or a slow.
#[test]
fn crowd_control_costs_blood_and_no_health() {
    for key in [
        "heartseize",
        "bloodless_swoon",
        "vertigo_bloom",
        "leaden_veins",
        "congealing_pool",
    ] {
        let def = spell(key).spell();
        assert_eq!(def.health_cost, 0, "{key}");
        assert!(blood_cost(key) > 0, "{key}");
    }
    let mut arena = duel(1);
    set_blood(&mut arena, 50);
    let health = arena.fighters[0].health;
    cast(&mut arena, 0, "leaden_veins", 1);
    assert_eq!(arena.fighters[0].health, health, "no health paid");
    assert_eq!(blood(&arena), 50 - blood_cost("leaden_veins"));
}

/// Reclaim the Spilled: an instant self-heal for Blood.
#[test]
fn reclaim_the_spilled_heals_itself_for_blood() {
    let mut arena = duel(1);
    arena.fighters[0].health = max(&arena, 0) / 2;
    let health = arena.fighters[0].health;
    set_blood(&mut arena, blood_cost("reclaim_the_spilled"));
    let events = cast(&mut arena, 0, "reclaim_the_spilled", 0);
    assert_eq!(
        heals(&events, "reclaim_the_spilled"),
        [(0, scaled(heal("reclaim_the_spilled"), bled_thin(health)))]
    );
    assert_eq!(blood(&arena), 0);
}

// ---- Mobility & Positioning ------------------------------------------------

/// Threadwalk: refused without a bond; with Kinbond out, it lands beside
/// the partner.
#[test]
fn threadwalk_travels_to_the_kinbond_partner() {
    let mut arena = duel(2);
    place(&mut arena, 2, near(-20_000, 5_000));
    ready(&mut arena, 0, "threadwalk");
    assert_eq!(
        arena.can_cast(0, spell("threadwalk"), Some(2)),
        Err(Rejection::NoBond)
    );
    place(&mut arena, 2, near(-8_000, 5_000));
    cast(&mut arena, 0, "kinbond", 2);
    place(&mut arena, 2, near(-20_000, 5_000));
    cast(&mut arena, 0, "threadwalk", 2);
    idle(&mut arena, 2);
    let landed = gap(arena.fighters[0].position, arena.fighters[2].position);
    assert!(landed <= 2_000, "{landed}");
}

/// Quickened Pulse: roots and slows off, immune to new ones, faster.
#[test]
fn quickened_pulse_frees_quickens_and_wards_off_roots_and_slows() {
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_pin", 0);
    assert!(arena.fighters[0].auras.snared());
    cast(&mut arena, 0, "quickened_pulse", 0);
    idle(&mut arena, 1);
    assert!(!arena.fighters[0].auras.snared());
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    cast(&mut arena, 1, "test_sweep", 0);
    assert!(!arena.fighters[0].auras.snared(), "immune");
    assert!(percent_of_kind("quickened_pulse", movement) > 0);
}

// ---- Buffs, Debuffs & Team Utility -----------------------------------------

/// Thinned Blood: a bleed (Bleed) and a healing cut (None) that a
/// bleed cleanse leaves.
#[test]
fn thinned_blood_bleeds_and_cuts_healing() {
    let cut = percent_of_kind("thinned_blood", healing_taken);
    assert!(cut < 0);
    let mut arena = duel(1);
    cast(&mut arena, 0, "thinned_blood", 1);
    arena.fighters[1].health = max(&arena, 1) / 2;
    let events = cast_through(&mut arena, 1, "mend", 1);
    let healed: u32 = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                target: 1,
                amount,
                source: Source::Spell(s),
                ..
            } if s == spell("mend") => Some(amount),
            _ => None,
        })
        .sum();
    assert_eq!(healed, scaled(9_000, cut));
    let (per_pulse, interval, _) = dot("thinned_blood");
    let events = idle(&mut arena, interval + 1);
    assert!(events.iter().any(|event| matches!(event,
        ArenaEvent::Hit { target: 1, damage, source: Source::Periodic(s), .. }
            if *s == spell("thinned_blood") && *damage == per_pulse)));
}

/// Shoulder the Wound: two harmful non-control effects, a healing cut
/// among them, move from the ally onto the Bloodbinder at half time;
/// crowd control stays.
#[test]
fn shoulder_the_wound_moves_harm_onto_itself_at_half_time() {
    let mut arena = duel(2);
    cast(&mut arena, 1, "test_hex", 2);
    cast(&mut arena, 1, "test_sear", 2);
    cast(&mut arena, 1, "test_bash", 2);
    let hex = left(&arena, 2, "test_hex");
    let events = cast(&mut arena, 0, "shoulder_the_wound", 2);
    assert!(!holds(&arena, 2, "test_hex") && !holds(&arena, 2, "test_sear"));
    assert!(holds(&arena, 0, "test_hex") && holds(&arena, 0, "test_sear"));
    assert!(holds(&arena, 2, "test_bash"), "crowd control stays");
    assert!(left(&arena, 0, "test_hex") <= hex / 2 + 1, "{events:?}");
}

/// Kinbond: a fifth of every blow on the ally moves to the Bloodbinder
/// before the ally's reductions (giving Blood at the enemy rate),
/// overhealing flows across, a recast moves it, and a purge ends it
/// (decision 4, proposed: Magic).
#[test]
fn kinbond_moves_damage_and_overhealing_and_a_purge_ends_it() {
    let mut arena = duel(3);
    cast(&mut arena, 0, "kinbond", 2);
    assert_eq!(crate::links::bond_partner(&arena.fighters, 0), Some(2));
    cast(&mut arena, 2, "test_guard", 2);
    set_blood(&mut arena, 0);
    let from = arena.fighters[0].health;
    let events = cast(&mut arena, 1, "test_strike", 2);
    let redirect = match &effects("kinbond")[0] {
        SpellEffect::Link { rules, .. } => rules.redirect.map(|r| u32::from(r.percent)).unwrap(),
        other => panic!("{other:?}"),
    };
    let part = percent_of(damage("test_strike"), redirect);
    assert_eq!(
        moved(&events),
        [(2, 0, part, Transfer::Redirected)],
        "before the ally's guard"
    );
    assert_eq!(arena.fighters[0].health, from - part);
    assert_eq!(blood(&arena), blood_for(&arena, from, part, 2));
    // Overhealing on the ally flows to the hurt Bloodbinder.
    arena.fighters[2].health = max(&arena, 2) - 100;
    let events = cast_through(&mut arena, 2, "mend", 2);
    assert!(
        moved(&events)
            .iter()
            .any(|&(from, to, _, kind)| from == 2 && to == 0 && kind == Transfer::Overhealed)
    );
    // A recast on another ally moves it.
    cast(&mut arena, 0, "kinbond", 4);
    assert!(!holds(&arena, 2, "kinbond") && holds(&arena, 4, "kinbond"));
    // A Magic purge takes it.
    cast(&mut arena, 1, "test_pare", 4);
    assert!(!holds(&arena, 4, "kinbond"));
    assert_eq!(crate::links::bond_partner(&arena.fighters, 0), None);
}

/// Exchanged Hearts: off the global cooldown, the Bloodbinder and an ally
/// swap health; the Bloodbinder's loss gives Blood, at most 30; it starts
/// Opened Artery's cooldown (decision 5, proposed).
#[test]
fn exchanged_hearts_swaps_health_for_capped_blood_and_shares_a_cooldown() {
    let mut arena = duel(2);
    let low = max(&arena, 2) / 10;
    arena.fighters[2].health = low;
    set_blood(&mut arena, 0);
    let high = arena.fighters[0].health;
    cast(&mut arena, 0, "exchanged_hearts", 2);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    idle(&mut arena, 1);
    assert_eq!(arena.fighters[0].health, low);
    assert_eq!(arena.fighters[2].health, high);
    assert_eq!(blood(&arena), 30, "capped");
    assert!(arena.fighters[0].cooldown_remaining(spell("opened_artery")) > 0);
}

/// Break Free closes the kit.
#[test]
fn break_free_closes_the_kit() {
    let kit = class_kit(BLOODBINDER);
    assert_eq!(kit.spells.last(), Some(&spell("break_free")));
    // 23 abilities, Arterial Surge's hidden proc (2026-12-21) and Break
    // Free.
    assert_eq!(kit.spells.len(), 25);
}

/// The kit's two schools (decision 3, proposed): an interrupt on Red
/// Wellspring locks the heals and leaves the damage and control.
#[test]
fn an_interrupt_locks_only_half_the_kit() {
    let mut arena = duel(2);
    arena.fighters[0].health = max(&arena, 0) / 2;
    cast(&mut arena, 0, "red_wellspring", 0);
    cast(&mut arena, 1, "quell", 0);
    for (key, target) in [
        ("vital_offering", 2),
        ("reclaim_the_spilled", 0),
        ("red_wellspring", 0),
    ] {
        ready(&mut arena, 0, key);
        assert_eq!(
            arena.can_cast(0, spell(key), Some(target)),
            Err(Rejection::Silenced),
            "{key}"
        );
    }
    for key in ["vein_hook", "heartseize", "coagulant_skin"] {
        ready(&mut arena, 0, key);
        let target = if key == "coagulant_skin" { 0 } else { 1 };
        assert_eq!(arena.can_cast(0, spell(key), Some(target)), Ok(()), "{key}");
    }
}

/// Curdle, the interrupt, costs nothing: no health, no Blood, off the
/// global cooldown (every interrupt, the user's request of 2026-12-21).
#[test]
fn curdle_costs_nothing() {
    let curdle = spell("curdle").spell();
    assert_eq!(curdle.health_cost, 0);
    assert!(curdle.resource_costs.is_empty());
    let mut arena = duel(1);
    let (health, blood_before) = (arena.fighters[0].health, blood(&arena));
    cast(&mut arena, 0, "curdle", 1);
    assert_eq!(arena.fighters[0].health, health);
    assert!(blood(&arena) <= blood_before);
}
