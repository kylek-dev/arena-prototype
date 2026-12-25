//! Behaviour tests for the PlagueDoctor's kit (Phase 3 step b,
//! docs/classes/plaguedoctor.md): one test per ability proving its main
//! effect, the passives (Catching Fever's spreading strains and the
//! Toxicity of each jump, Virulent Load's Poison damage against a target
//! bearing both strains, ticks included), the resources (Mana's 2 a
//! second, Toxicity from builders, strain ticks and Fume Flask, fading 6 s
//! after the last damage dealt) and the decisions proposed 2026-12-14 (to
//! confirm): cleansing Wasting Ague's damage over time leaves its healing
//! cut, Plague Bell halves Toxicity costs rounding down, Rigor Dart stuns
//! 3 s, Theriac heals 3,000, spread copies of Wasting Ague last 5 s at
//! most, and the kit's dispel types.
//!
//! As the other kits' tests do, a PlagueDoctor is seated by hand in a
//! match of the melee fixture, whose kit has the blows, casts, shields,
//! heals, controls and cleanses the tests need from an opponent. They run
//! on the shipped data and read every number from it, so retuning the
//! class keeps them true; only the kit's design is fixed here.

use super::*;
use crate::data::ticks;
use crate::map::fixture;

const PLAGUEDOCTOR: Class = Class::PlagueDoctor;
/// Where the PlagueDoctor stands, mid-floor of the fixture with open floor
/// 15 m around; it faces −Z (facing 0), so "in front" is toward −Z.
const AT: Position = Position { x: 0, z: 0 };
/// How far in front its enemies stand: inside Choke Spores' cone.
const FRONT: i32 = 6_000;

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
/// PlagueDoctor in seat 0 at `AT` facing −Z, auto attacks off. Its allies
/// (even actors) stand 4 m behind it and its enemies (odd actors) `FRONT`
/// in front, side by side 1.2 m apart (within a strain's reach of each
/// other) and facing it.
fn duel(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    // Exact health in every test (ADR 0191 has its own).
    arena.health_permille = 0;
    arena.fighters[0] = Combatant::of_class(PLAGUEDOCTOR, AT, 0);
    for actor in 1..arena.fighters.len() {
        arena.fighters[actor].position = if actor % 2 == 1 {
            near([0, 1_200, -1_200][actor / 2], -FRONT)
        } else {
            near(1_000 * actor as i32, 4_000)
        };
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

/// As [`cast`], refusals allowed. A PlagueDoctor is given what `key`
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
    if fighter.class == PLAGUEDOCTOR {
        for resource in [Resource::Mana, Resource::Toxicity] {
            if fighter.resource(resource) < cost(key, resource) {
                fighter.set_resource(resource, cost(key, resource));
            }
        }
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

/// `(from, to)` of each jump of `key` in `events`.
fn jumps(events: &[ArenaEvent], key: &str) -> Vec<(usize, usize)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Spread {
                from, to, spell: s, ..
            } if s == spell(key) => Some((from, to)),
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

fn resource(arena: &Arena, resource: Resource) -> u32 {
    arena.fighters[0].resource(resource)
}

fn set(arena: &mut Arena, resource: Resource, value: u32) {
    arena.fighters[0].set_resource(resource, value);
}

/// What `key` costs of `resource`.
fn cost(key: &str, resource: Resource) -> u32 {
    spell(key)
        .spell()
        .resource_costs
        .iter()
        .filter(|cost| cost.resource == resource)
        .map(|cost| cost.amount)
        .sum()
}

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

/// The Toxicity `key` grants by a plain effect.
fn toxicity_of(key: &str) -> u32 {
    let gain: u32 = effects(key)
        .iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: Resource::Toxicity,
                amount,
            } => *amount,
            _ => 0,
        })
        .sum();
    assert!(gain > 0, "{key} builds Toxicity");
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

fn healing_taken(effect: &SpellEffect) -> Option<i16> {
    match effect {
        SpellEffect::HealingTaken { percentage, .. } => Some(*percentage),
        _ => None,
    }
}

/// The control `key` puts on and its base duration (its first).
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
        .unwrap_or_else(|| panic!("{key} rots"))
}

/// `amount` changed by `percent` (as the damage pipeline rounds: down).
fn scaled(amount: u32, percent: i32) -> u32 {
    crate::auras::rated(amount, percent)
}

/// Virulent Load's bonus, percent.
fn virulent() -> i32 {
    let kit = class_kit(PLAGUEDOCTOR);
    assert_eq!(kit.aura_damage.len(), 1, "Virulent Load");
    kit.aura_damage[0].percent as i32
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

/// What `unit` is healed by its own Mend now (from half health).
fn mended(arena: &mut Arena, unit: usize) -> u32 {
    arena.fighters[unit].health = arena.fighters[unit].max_health() / 2;
    let before = arena.fighters[unit].health;
    cast_through(arena, unit, "mend", unit);
    arena.fighters[unit].health - before
}

/// Ticks of a move and a little more.
const SETTLE: u32 = 30;

// ---- Resources -----------------------------------------------------------

/// Mana starts full and comes back slowly in combat, faster out of it;
/// Toxicity starts empty and fades only once 6 s pass with no damage dealt.
#[test]
fn mana_returns_faster_out_of_combat_and_toxicity_fades_six_seconds_after_the_last_blow() {
    let kit = class_kit(PLAGUEDOCTOR);
    let mana = kit.resource(Resource::Mana).unwrap();
    let toxicity = kit.resource(Resource::Toxicity).unwrap();
    assert_eq!((mana.start, mana.max), (100, 100));
    assert_eq!(toxicity.start, 0);
    let mut arena = duel(1);
    assert_eq!(resource(&arena, Resource::Toxicity), 0);
    let over = |rate: Option<crate::spells::Regen>, time: u32| {
        let rate = rate.unwrap();
        time / rate.every_ticks as u32 * rate.amount
    };
    set(&mut arena, Resource::Mana, 10);
    idle(&mut arena, ticks(5_000));
    let rested = resource(&arena, Resource::Mana) - 10;
    assert!(rested.abs_diff(over(mana.regen_out_of_combat, ticks(5_000))) <= 1);
    cast_through(&mut arena, 0, "bile_needle", 1);
    set(&mut arena, Resource::Mana, 10);
    idle(&mut arena, ticks(5_000));
    let fighting = resource(&arena, Resource::Mana) - 10;
    assert!(fighting.abs_diff(over(mana.regen, ticks(5_000))) <= 1);
    assert!(fighting < rested, "{fighting} {rested}");
    // A blow, then 5 s: nothing fades; 2.5 s more: it fades.
    cast_through(&mut arena, 0, "bile_needle", 1);
    set(&mut arena, Resource::Toxicity, 50);
    idle(&mut arena, ticks(5_000));
    assert_eq!(resource(&arena, Resource::Toxicity), 50);
    idle(&mut arena, ticks(2_500));
    assert!(resource(&arena, Resource::Toxicity) < 50);
}

// ---- Damage & Burst --------------------------------------------------------

/// Bile Needle: the attack input's basic spell, a timed Poison bolt that
/// builds Toxicity as it lands.
#[test]
fn bile_needle_is_the_attack_a_timed_poison_bolt_building_toxicity() {
    assert_eq!(
        class_kit(PLAGUEDOCTOR).attack,
        Some(Attack::Spell(spell("bile_needle")))
    );
    let def = spell("bile_needle").spell();
    assert!(def.cast_ticks > 0);
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "bile_needle", 1);
    assert!(hits(&events, "bile_needle").is_empty(), "a timed cast");
    let events = idle(&mut arena, def.cast_ticks + 1);
    assert_eq!(
        hits(&events, "bile_needle"),
        [(0, 1, damage("bile_needle"))]
    );
    assert_eq!(
        resource(&arena, Resource::Toxicity),
        toxicity_of("bile_needle")
    );
    let mut arena = duel(1);
    let events = arena.step(&[ArenaCommand::Attack {
        actor: 0,
        target: 1,
    }]);
    assert_eq!(rejected(&events), None);
    assert_eq!(
        arena.fighters[0].active_cast.map(|cast| cast.spell),
        Some(spell("bile_needle"))
    );
}

/// Toxic Dart: a Poison hit and damage over time, Toxicity as it lands
/// and 1 more on each pulse.
#[test]
fn toxic_dart_hits_rots_and_builds_toxicity_on_every_pulse() {
    let (per_pulse, interval, count) = dot("toxic_dart");
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "toxic_dart", 1);
    assert_eq!(hits(&events, "toxic_dart"), [(0, 1, damage("toxic_dart"))]);
    assert_eq!(
        resource(&arena, Resource::Toxicity),
        toxicity_of("toxic_dart")
    );
    let events = idle(&mut arena, interval * count + 1);
    assert_eq!(
        pulses(&events, "toxic_dart"),
        vec![(0, 1, per_pulse); count as usize]
    );
    assert_eq!(
        resource(&arena, Resource::Toxicity),
        toxicity_of("toxic_dart") + count
    );
}

/// Catching Fever: both strains jump on the match clock to the nearest
/// enemy within 5 m without them, never farther; each jump gives 5
/// Toxicity and each strain pulse 1.
#[test]
fn catching_fever_spreads_both_strains_to_near_enemies_for_toxicity() {
    let rule = spell("toxic_dart").spell().spread.unwrap();
    assert_eq!(rule.max_hosts, 3);
    let mut arena = duel(3);
    // The third enemy stands beyond the reach of either carrier.
    arena.fighters[5].position = near(-1_200 - rule.radius_mm as i32 - 3_000, -FRONT);
    // Off the match clock's pulse (tick 0 is one).
    idle(&mut arena, 1);
    cast(&mut arena, 0, "toxic_dart", 1);
    cast(&mut arena, 0, "wasting_ague", 1);
    let start = resource(&arena, Resource::Toxicity);
    let events = idle(&mut arena, rule.every_ticks + 1);
    assert_eq!(jumps(&events, "toxic_dart"), [(1, 3)]);
    assert_eq!(jumps(&events, "wasting_ague"), [(1, 3)]);
    assert!(holds(&arena, 3, "toxic_dart") && holds(&arena, 3, "wasting_ague"));
    assert!(!holds(&arena, 5, "toxic_dart"));
    let ticked =
        (pulses(&events, "toxic_dart").len() + pulses(&events, "wasting_ague").len()) as u32;
    assert_eq!(resource(&arena, Resource::Toxicity), start + 2 * 5 + ticked);
    // No farther, a pulse later either.
    let events = idle(&mut arena, rule.every_ticks);
    assert!(jumps(&events, "toxic_dart").is_empty());
    assert!(!holds(&arena, 5, "toxic_dart"));
}

/// Virulent Load: the PlagueDoctor's Poison damage is raised against a
/// target bearing both its strains, its strains' pulses included; not with
/// one, not its Nature damage, not on another's strains.
#[test]
fn virulent_load_raises_poison_damage_on_a_target_with_both_strains_ticks_included() {
    let bonus = virulent();
    assert!(bonus > 0);
    let plain = damage("bile_needle");
    let mut arena = duel(1);
    cast(&mut arena, 0, "toxic_dart", 1);
    let events = cast_through(&mut arena, 0, "bile_needle", 1);
    assert_eq!(hits(&events, "bile_needle"), [(0, 1, plain)], "one strain");
    cast(&mut arena, 0, "wasting_ague", 1);
    let events = cast_through(&mut arena, 0, "bile_needle", 1);
    assert_eq!(hits(&events, "bile_needle"), [(0, 1, scaled(plain, bonus))]);
    // Its pulses: Toxic Dart's (Poison) raised, Wasting Ague's (Nature) not.
    let (dart, dart_every, _) = dot("toxic_dart");
    let (ague, _, _) = dot("wasting_ague");
    let events = idle(&mut arena, dart_every + 1);
    let darts = pulses(&events, "toxic_dart");
    assert!(!darts.is_empty());
    assert!(
        darts.iter().all(|&(_, _, d)| d == scaled(dart, bonus)),
        "{darts:?}"
    );
    let agues = pulses(&events, "wasting_ague");
    assert!(!agues.is_empty());
    assert!(agues.iter().all(|&(_, _, d)| d == ague), "{agues:?}");
    // Another PlagueDoctor's strains do not count.
    let mut arena = duel(2);
    let place = arena.fighters[2].position;
    arena.fighters[2] = Combatant::of_class(PLAGUEDOCTOR, place, 0);
    cast(&mut arena, 2, "toxic_dart", 1);
    cast(&mut arena, 2, "wasting_ague", 1);
    let events = cast_through(&mut arena, 0, "bile_needle", 1);
    assert_eq!(hits(&events, "bile_needle"), [(0, 1, plain)]);
}

/// Caustic Rupture: a timed Toxicity spender that bursts the target's
/// Toxic Dart (consumed) for half again its damage left.
#[test]
fn caustic_rupture_spends_toxicity_and_bursts_toxic_dart() {
    let spend = cost("caustic_rupture", Resource::Toxicity);
    let mut arena = duel(1);
    set(&mut arena, Resource::Toxicity, spend);
    let events = cast_through(&mut arena, 0, "caustic_rupture", 1);
    assert_eq!(
        hits(&events, "caustic_rupture"),
        [(0, 1, damage("caustic_rupture"))]
    );
    assert_eq!(resource(&arena, Resource::Toxicity), 0);
    cast(&mut arena, 0, "toxic_dart", 1);
    set(&mut arena, Resource::Toxicity, spend);
    let events = cast_through(&mut arena, 0, "caustic_rupture", 1);
    let total: u32 = hits(&events, "caustic_rupture")
        .iter()
        .map(|&(_, _, d)| d)
        .sum();
    let (per_pulse, _, count) = dot("toxic_dart");
    assert!(total > damage("caustic_rupture"), "{total}");
    assert!(
        total <= damage("caustic_rupture") + per_pulse * count * 3 / 2,
        "{total}"
    );
    assert!(!holds(&arena, 1, "toxic_dart"), "consumed");
}

/// Plague Bell: off the GCD, Poison and Nature damage raised, strains
/// jumping every second and farther, Toxicity costs halved rounding down.
#[test]
fn plague_bell_raises_damage_quickens_the_strains_and_halves_toxicity_costs() {
    let raise = percent_of("plague_bell", damage_done);
    let rule = spell("toxic_dart").spell().spread.unwrap();
    let mut arena = duel(2);
    // The second enemy beyond 5 m of the first, within 8 m.
    arena.fighters[3].position = near(rule.radius_mm as i32 + 2_000, -FRONT);
    idle(&mut arena, 1);
    cast(&mut arena, 0, "toxic_dart", 1);
    let events = cast(&mut arena, 0, "plague_bell", 0);
    assert_eq!(rejected(&events), None);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let events = idle(&mut arena, ticks(1_000) + 1);
    assert_eq!(jumps(&events, "toxic_dart"), [(1, 3)]);
    let events = cast_through(&mut arena, 0, "bile_needle", 1);
    assert_eq!(
        hits(&events, "bile_needle"),
        [(0, 1, scaled(damage("bile_needle"), raise))]
    );
    // Halved, rounding down: Fume Flask's 25 costs 12.
    let full = cost("fume_flask", Resource::Toxicity);
    assert_eq!(full, 25);
    arena.fighters[0].gcd_remaining = 0;
    set(&mut arena, Resource::Toxicity, full / 2);
    let at = arena.fighters[1].position;
    assert_eq!(arena.can_cast_at(0, spell("fume_flask"), at), Ok(()));
    set(&mut arena, Resource::Toxicity, full / 2 - 1);
    assert!(arena.can_cast_at(0, spell("fume_flask"), at).is_err());
    set(
        &mut arena,
        Resource::Toxicity,
        cost("caustic_rupture", Resource::Toxicity) / 2,
    );
    assert_eq!(arena.can_cast(0, spell("caustic_rupture"), Some(1)), Ok(()));
}

/// Fume Flask: a Toxicity-paid cloud whose enemies take Poison and Toxic
/// Dart's damage over time; each pulse gives 1 Toxicity an enemy, 3 at
/// most.
#[test]
fn fume_flask_poisons_up_to_three_and_gives_toxicity_each_pulse() {
    let area = spell("fume_flask").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 3);
    let mut arena = duel(3);
    let spot = near(0, -FRONT);
    cast_at(&mut arena, 0, "fume_flask", spot);
    assert_eq!(resource(&arena, Resource::Toxicity), 0, "paid");
    let events = idle(&mut arena, ticks(1_000) + 1);
    for enemy in [1, 3, 5] {
        assert!(holds(&arena, enemy, "toxic_dart"), "{enemy}");
    }
    // The cloud's pulses (whichever way its hits are sourced).
    let mut struck: Vec<(usize, usize, u32)> = hits(&events, "fume_flask");
    struck.extend(pulses(&events, "fume_flask"));
    let mut targets: Vec<usize> = struck.iter().map(|&(_, target, _)| target).collect();
    targets.sort_unstable();
    targets.dedup();
    assert_eq!(targets, [1, 3, 5], "{struck:?}");
    let cloud = match &spell("fume_flask").spell().area.clone().unwrap().zone {
        Some(zone) => zone
            .rules
            .iter()
            .flat_map(|rule| rule.effects.iter())
            .find_map(|effect| match effect {
                SpellEffect::Damage { amount, .. } => Some(*amount),
                _ => None,
            })
            .unwrap(),
        None => panic!("a cloud"),
    };
    assert!(struck.iter().all(|&(_, _, d)| d == cloud), "{struck:?}");
    // A Toxicity for each enemy struck a pulse (three at most), and one
    // for each pulse of the Toxic Dart it left.
    let ticked = pulses(&events, "toxic_dart").len() as u32;
    assert_eq!(
        resource(&arena, Resource::Toxicity),
        struck.len() as u32 + ticked
    );
}

/// Mercy Dose: only below 30% health; 900 more for each of the
/// PlagueDoctor's strains on the target, to its cap.
#[test]
fn mercy_dose_executes_below_thirty_percent_harder_for_each_strain() {
    let (base, per, max) = match &effects("mercy_dose")[0] {
        SpellEffect::Damage {
            amount,
            scale: Some(scale),
            ..
        } => (*amount, scale.per_aura, scale.max),
        other => panic!("a scaled blow: {other:?}"),
    };
    let mut arena = duel(1);
    ready(&mut arena, 0, "mercy_dose");
    assert!(arena.can_cast(0, spell("mercy_dose"), Some(1)).is_err());
    let low = arena.fighters[1].max_health() * 29 / 100;
    assert!(
        low > damage("toxic_dart") + scaled(max, virulent()),
        "survives the blows"
    );
    arena.fighters[1].health = low;
    let events = cast(&mut arena, 0, "mercy_dose", 1);
    assert_eq!(hits(&events, "mercy_dose"), [(0, 1, base)]);
    cast(&mut arena, 0, "toxic_dart", 1);
    arena.fighters[1].health = low;
    let events = cast(&mut arena, 0, "mercy_dose", 1);
    assert_eq!(hits(&events, "mercy_dose"), [(0, 1, base + per)]);
    cast(&mut arena, 0, "wasting_ague", 1);
    arena.fighters[1].health = low;
    let events = cast(&mut arena, 0, "mercy_dose", 1);
    assert_eq!(
        hits(&events, "mercy_dose"),
        [(0, 1, scaled((base + 2 * per).min(max), virulent()))]
    );
}

// ---- Control -----------------------------------------------------------------

/// Throat Needle: off the GCD, interrupts a cast and locks its school out.
#[test]
fn throat_needle_interrupts_off_the_gcd_and_locks_out() {
    let lockout = effects("throat_needle")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Interrupt { lockout_ticks, .. } => Some(*lockout_ticks),
            _ => None,
        })
        .unwrap();
    let mut arena = duel(1);
    cast(&mut arena, 1, "rift_bolt", 0);
    assert!(arena.fighters[1].active_cast.is_some());
    let events = cast(&mut arena, 0, "throat_needle", 1);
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

/// Rigor Dart: a 3 s stun (decision 3, proposed).
#[test]
fn rigor_dart_stuns_three_seconds() {
    assert_eq!(control_of("rigor_dart"), (Control::Stun, ticks(3_000)));
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "rigor_dart", 1);
    assert_eq!(
        controls(&events, "rigor_dart"),
        [(1, Control::Stun, ticks(3_000))]
    );
}

/// Slumber Phial: a timed incapacitate that cures the PlagueDoctor's own
/// damage over time on the target first, so its strains do not wake it.
#[test]
fn slumber_phial_incapacitates_and_cures_its_own_strains() {
    let (control, duration) = control_of("slumber_phial");
    assert_eq!(control, Control::Incapacitate);
    let mut arena = duel(1);
    cast(&mut arena, 0, "toxic_dart", 1);
    cast(&mut arena, 0, "wasting_ague", 1);
    let events = cast_through(&mut arena, 0, "slumber_phial", 1);
    assert_eq!(
        controls(&events, "slumber_phial"),
        [(1, Control::Incapacitate, duration)]
    );
    assert!(!holds(&arena, 1, "toxic_dart"));
    // No damage over time of its own is left to wake the target.
    let (_, interval, _) = dot("wasting_ague");
    idle(&mut arena, interval * 2);
    assert!(
        arena.fighters[1]
            .auras
            .controls()
            .has(Control::Incapacitate)
    );
}

/// Choke Spores: a cone in front silencing up to three enemies.
#[test]
fn choke_spores_silence_the_enemies_in_front() {
    let area = spell("choke_spores").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 3);
    let (control, duration) = control_of("choke_spores");
    assert_eq!(control, Control::Silence);
    let mut arena = duel(3);
    let events = cast(&mut arena, 0, "choke_spores", 0);
    let mut silenced = controls(&events, "choke_spores");
    silenced.sort();
    assert_eq!(
        silenced,
        [
            (1, Control::Silence, duration),
            (3, Control::Silence, duration),
            (5, Control::Silence, duration)
        ]
    );
    arena.fighters[1].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(1, spell("rift_bolt"), Some(0)),
        Err(Rejection::Silenced)
    );
    // Behind it, nobody.
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, FRONT);
    let events = cast(&mut arena, 0, "choke_spores", 0);
    assert!(controls(&events, "choke_spores").is_empty());
}

/// Numbroot Dart: a little Nature damage and a slow.
#[test]
fn numbroot_dart_hits_and_slows() {
    let slow = percent_of("numbroot_dart", movement);
    assert!(slow < 0);
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "numbroot_dart", 1);
    assert_eq!(
        hits(&events, "numbroot_dart"),
        [(0, 1, damage("numbroot_dart"))]
    );
    assert_eq!(arena.fighters[1].auras.speed_percent(), 100 + slow);
}

/// Resin Bloom: roots up to three enemies around the PlagueDoctor, and
/// damage does not break it.
#[test]
fn resin_bloom_roots_the_enemies_around_unbroken_by_damage() {
    let (control, _) = control_of("resin_bloom");
    assert_eq!(control, Control::Root);
    let mut arena = duel(3);
    for (enemy, dx) in [(1, 0), (3, 1_200), (5, -1_200)] {
        arena.fighters[enemy].position = near(dx, -4_000);
    }
    let events = cast(&mut arena, 0, "resin_bloom", 0);
    assert_eq!(controls(&events, "resin_bloom").len(), 3);
    cast(&mut arena, 0, "toxic_dart", 1);
    cast(&mut arena, 2, "test_strike", 1);
    assert!(arena.fighters[1].auras.controls().has(Control::Root));
}

// ---- Defence -----------------------------------------------------------------

/// Mithridate: off the GCD, removes damage over time, then Poison damage
/// is not taken and all other damage halved.
#[test]
fn mithridate_cures_damage_over_time_and_wards_off_poison() {
    let cut = percent_of("mithridate", damage_taken);
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_venom", 0);
    assert!(holds(&arena, 0, "test_venom"));
    cast(&mut arena, 0, "mithridate", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    assert!(!holds(&arena, 0, "test_venom"));
    cast(&mut arena, 1, "test_venom", 0);
    let events = idle(&mut arena, SETTLE * 2);
    assert!(pulses(&events, "test_venom").is_empty());
    let events = cast(&mut arena, 1, "test_strike", 0);
    assert_eq!(
        hits(&events, "test_strike"),
        [(1, 0, scaled(damage("test_strike"), cut))]
    );
}

/// Waxed Coat: off the GCD, a shield of 15% of the PlagueDoctor's health.
#[test]
fn waxed_coat_shields_a_share_of_max_health() {
    let mut arena = duel(1);
    cast(&mut arena, 0, "waxed_coat", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    let held: u32 = arena.fighters[0]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell("waxed_coat") && aura.is_shield())
        .map(|aura| aura.amount)
        .sum();
    assert_eq!(held, arena.fighters[0].max_health() * 15 / 100);
}

/// Theriac: a timed self-heal of 3,000 (decision 6, proposed).
#[test]
fn theriac_heals_three_thousand() {
    let heal = effects("theriac")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    assert_eq!(heal, 3_000);
    assert!(spell("theriac").spell().cast_ticks > 0);
    let mut arena = duel(1);
    arena.fighters[0].health -= heal + 1_000;
    let before = arena.fighters[0].health;
    cast_through(&mut arena, 0, "theriac", 0);
    assert_eq!(arena.fighters[0].health, before + heal);
}

/// Quarantine Shroud: on a teammate only; each enemy that strikes it with
/// a direct hit is weakened once (damage over time contaminates nobody).
#[test]
fn quarantine_shroud_weakens_each_enemy_striking_the_ally_once() {
    let weaker = match &effects("quarantine_shroud")[0] {
        SpellEffect::Proc { rule, .. } => rule
            .effects
            .iter()
            .find_map(damage_done)
            .map(i32::from)
            .expect("a weakening"),
        other => panic!("a proc: {other:?}"),
    };
    assert!(weaker < 0);
    let mut arena = duel(2);
    ready(&mut arena, 0, "quarantine_shroud");
    assert!(
        arena
            .can_cast(0, spell("quarantine_shroud"), Some(0))
            .is_err()
    );
    cast(&mut arena, 0, "quarantine_shroud", 2);
    let applied = |events: &[ArenaEvent], unit: usize| {
        events
            .iter()
            .filter(|event| {
                matches!(event,
                ArenaEvent::AuraApplied { target, spell: s, .. }
                    if *target == unit && *s == spell("quarantine_shroud"))
            })
            .count()
    };
    // Only direct hits: the pulses of an enemy's damage over time
    // contaminate nobody.
    let mut events = cast(&mut arena, 3, "test_venom", 2);
    events.extend(idle(&mut arena, SETTLE * 2));
    assert!(
        pulses(&events, "test_venom")
            .iter()
            .any(|&(_, target, _)| target == 2)
    );
    assert_eq!(applied(&events, 3), 0, "a pulse is no direct hit");
    let events = cast(&mut arena, 1, "test_strike", 2);
    assert_eq!(applied(&events, 1), 1);
    let events = cast(&mut arena, 3, "test_strike", 2);
    assert_eq!(applied(&events, 3), 1);
    let events = cast(&mut arena, 1, "test_strike", 2);
    assert_eq!(applied(&events, 1), 0, "once a unit");
    assert_eq!(
        hits(&events, "test_strike"),
        [(1, 2, scaled(damage("test_strike"), weaker))]
    );
}

// ---- Mobility ----------------------------------------------------------------

/// Censer Vault: off the GCD, a leap backward standing still, leaving
/// smoke at take-off (not at the landing) that slows the enemies in it.
#[test]
fn censer_vault_leaps_back_and_leaves_slowing_smoke() {
    let slow = match &spell("censer_vault").spell().area.clone().unwrap().zone {
        Some(zone) => zone
            .rules
            .iter()
            .flat_map(|rule| rule.effects.iter())
            .find_map(movement)
            .map(i32::from)
            .unwrap(),
        None => panic!("a smoke zone"),
    };
    let mut arena = duel(2);
    // One enemy beside the take-off point, one at the landing point.
    arena.fighters[1].position = near(0, -2_000);
    arena.fighters[3].position = near(0, 12_000);
    let start = arena.fighters[0].position;
    let events = cast(&mut arena, 0, "censer_vault", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    // The smoke is laid where the leap starts: the zone's centre is the
    // take-off point, and it stays there as the PlagueDoctor flies.
    let smoke: Vec<Position> = arena.fighters[0]
        .areas
        .iter()
        .filter(|area| area.spell == spell("censer_vault"))
        .map(|area| area.centre)
        .collect();
    assert_eq!(smoke, [start], "{events:?}");
    idle(&mut arena, SETTLE);
    let now = arena.fighters[0].position;
    assert!(
        arena.fighters[0]
            .areas
            .iter()
            .filter(|area| area.spell == spell("censer_vault"))
            .all(|area| area.centre == start),
        "the smoke does not follow"
    );
    assert!(now.z > start.z, "backward: {now:?}");
    assert!(
        gap(start, now).abs_diff(12_000) <= 500,
        "{}",
        gap(start, now)
    );
    assert_eq!(arena.fighters[1].auras.speed_percent(), 100 + slow);
    // Nothing at the landing point.
    assert_eq!(arena.fighters[3].auras.speed_percent(), 100);
}

/// Quicksilver Tonic: off the GCD, frees roots and slows, quickens and
/// wards off new ones.
#[test]
fn quicksilver_tonic_frees_quickens_and_wards_off_roots_and_slows() {
    let quicker = percent_of("quicksilver_tonic", movement);
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_pin", 0);
    assert!(arena.fighters[0].auras.controls().has(Control::Root));
    cast(&mut arena, 0, "quicksilver_tonic", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    assert_eq!(arena.fighters[0].auras.speed_percent(), 100 + quicker);
    cast(&mut arena, 1, "test_pin", 0);
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    assert_eq!(arena.fighters[0].auras.speed_percent(), 100 + quicker);
}

// ---- Utility -----------------------------------------------------------------

/// Wasting Ague: less healing received and Nature damage over time; a
/// spread copy lasts 5 s at most; cleansing its damage over time leaves
/// the healing cut (decision 1, proposed).
#[test]
fn wasting_ague_cuts_healing_spreads_short_and_a_cleanse_leaves_the_cut() {
    let cut = percent_of("wasting_ague", healing_taken);
    assert!(cut < 0);
    let mut arena = duel(1);
    let full = mended(&mut arena, 1);
    cast(&mut arena, 0, "wasting_ague", 1);
    assert_eq!(mended(&mut arena, 1), scaled(full, cut));
    // A cleanse of its Nature damage over time leaves the cut.
    let events = cast(&mut arena, 1, "test_salts", 1);
    assert!(!dispelled(&events).is_empty());
    let (_, interval, _) = dot("wasting_ague");
    let events = idle(&mut arena, interval + 1);
    assert!(pulses(&events, "wasting_ague").is_empty());
    assert!(holds(&arena, 1, "wasting_ague"), "the cut stays");
    assert_eq!(mended(&mut arena, 1), scaled(full, cut));
    // A copy lasts 5 s at most.
    let rule = spell("wasting_ague").spell().spread.unwrap();
    let mut arena = duel(2);
    idle(&mut arena, 1);
    cast(&mut arena, 0, "wasting_ague", 1);
    let events = idle(&mut arena, rule.every_ticks + 1);
    assert_eq!(jumps(&events, "wasting_ague"), [(1, 3)]);
    assert!(holds(&arena, 3, "wasting_ague"));
    assert!(left(&arena, 3, "wasting_ague") <= ticks(5_000));
    assert!(left(&arena, 1, "wasting_ague") > ticks(5_000));
}

/// Lye Wash: purges one Magic buff, absorb shields first, then heals over
/// time, and hits.
#[test]
fn lye_wash_purges_a_shield_first_then_a_heal_over_time() {
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_renew", 1);
    cast(&mut arena, 1, "test_ward", 1);
    let events = cast(&mut arena, 0, "lye_wash", 1);
    assert_eq!(dispelled(&events), [(1, spell("test_ward"))]);
    assert_eq!(hits(&events, "lye_wash").len(), 1);
    let events = cast(&mut arena, 0, "lye_wash", 1);
    assert_eq!(dispelled(&events), [(1, spell("test_renew"))]);
    let events = cast(&mut arena, 0, "lye_wash", 1);
    assert!(dispelled(&events).is_empty());
}

/// Purging Salts: on itself or an ally, takes Poison and Nature damage
/// over time and one root or slow.
#[test]
fn purging_salts_take_poison_and_one_root_or_slow() {
    for unit in [0, 2] {
        let mut arena = duel(2);
        cast(&mut arena, 1, "test_venom", unit);
        cast(&mut arena, 1, "test_pin", unit);
        let events = cast(&mut arena, 0, "purging_salts", unit);
        assert!(!holds(&arena, unit, "test_venom"), "{unit}");
        let pins = dispelled(&events)
            .iter()
            .filter(|&&(_, aura)| aura == spell("test_pin"))
            .count();
        assert_eq!(pins, 1, "{unit}: {events:?}");
    }
}

// ---- Dispels -------------------------------------------------------------------

/// The kit's dispel types: the strains Poison (Wasting Ague's healing cut
/// undispellable), crowd control and buffs Magic, Mithridate
/// undispellable.
#[test]
fn strains_are_poison_control_and_buffs_magic_and_the_healing_cut_undispellable() {
    use crate::dispel::DispelType;
    let mut checked = 0;
    for &id in &class_kit(PLAGUEDOCTOR).spells {
        let def = id.spell();
        if def.spell_type == crate::spells::SpellType::Passive
            || crate::data::CombatData::embedded().owner(id).is_none()
        {
            continue;
        }
        for leaf in 0..def.leaves().len() as u8 {
            if crate::auras::aura_spec(id, leaf).is_none() {
                continue;
            }
            let expected = match id.key() {
                "wasting_ague" if leaf == 0 => DispelType::Undispellable,
                "toxic_dart" | "wasting_ague" => DispelType::Poison,
                "mithridate" => DispelType::Undispellable,
                "plague_bell" | "rigor_dart" | "slumber_phial" | "choke_spores"
                | "numbroot_dart" | "resin_bloom" | "waxed_coat" | "censer_vault"
                | "quicksilver_tonic" | "quarantine_shroud" => DispelType::Magic,
                other => panic!("{other} leaf {leaf} leaves an aura"),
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
    assert!(checked >= 12, "{checked}");
}
