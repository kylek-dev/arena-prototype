//! Behaviour tests for the Tidesinger's kit (Phase 3 step b,
//! docs/classes/tidesinger.md): one test per ability proving its main
//! effect, Cadence (30 at the start, draining 4 s after the last completed
//! spell), the signature Call and Response (a spell answering the other
//! school within the window is on the beat), the two schools (an interrupt
//! locks only one), and the decisions proposed 2026-12-14 (to confirm):
//! Shoalsleep Air's 6 s sleep after a 1.7 s cast, Breakwater Veil and
//! Drawn Ashore on allies only, Saltlash's 2 s slow, Rolling Breaker's
//! damage on its cast target only, Clearwater Rinse's three effects, and
//! cleanses that never lift a stun.
//!
//! As the other kits' tests do, a Tidesinger is seated by hand in a match
//! of the melee fixture, whose kit has the blows, casts, debuffs, roots
//! and stuns the tests need from an opponent. They run on the shipped data
//! and read every number from it (heals, damage, gains, costs, durations,
//! percentages, caps), so retuning the class keeps them true; only the
//! kit's design (what each ability does) is fixed here.

use super::*;
use crate::data::{GainTrigger, ticks};
use crate::map::fixture;
use crate::resources::GainRule;

const TIDESINGER: Class = Class::Tidesinger;
/// Where the Tidesinger stands, mid-floor of the fixture with open floor
/// 15 m around; it faces −Z (facing 0), so "in front" is toward −Z.
const AT: Position = Position { x: 0, z: 0 };
/// How far in front its enemies stand: beyond melee reach.
const FRONT: i32 = 8_000;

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
/// Tidesinger in seat 0 at `AT` facing −Z, auto attacks off. Its allies
/// (even actors) stand 4 m behind it, 2 m apart, and its enemies (odd
/// actors) `FRONT` in front, side by side 1.2 m apart and facing it.
fn duel(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    arena.fighters[0] = Combatant::of_class(TIDESINGER, AT, 0);
    for actor in 1..arena.fighters.len() {
        arena.fighters[actor].position = if actor % 2 == 1 {
            near([0, 1_200, -1_200][actor / 2], -FRONT)
        } else {
            near(2_000 * (actor as i32 / 2) - 3_000, 4_000)
        };
        arena.fighters[actor].facing = if actor % 2 == 1 { HALF_TURN } else { 0 };
    }
    place_all(&mut arena);
    arena
}

/// Forgets the old places, so lag compensation reads the new ones.
fn place_all(arena: &mut Arena) {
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

/// As [`cast`], refusals allowed. The Tidesinger is given the Cadence
/// `key` costs first (only its cost).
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
    if fighter.class == TIDESINGER && fighter.resource(Resource::Cadence) < cost(key) {
        fighter.set_resource(Resource::Cadence, cost(key));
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

/// Steps until nobody is being moved.
fn settle(arena: &mut Arena) {
    for _ in 0..crate::forced::MAX_MOTION_TICKS + 1 {
        if arena.fighters.iter().all(|f| f.motion.is_none()) {
            return;
        }
        arena.step(&[]);
    }
    panic!("still moving");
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

/// `(target, aura)` of each aura `key` took off.
fn dispelled(events: &[ArenaEvent], key: &str) -> Vec<(usize, SpellId)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Dispelled {
                target,
                spell: s,
                aura,
                ..
            } if s == spell(key) => Some((target, aura)),
            _ => None,
        })
        .collect()
}

/// Each unit `key` moved.
fn displaced(events: &[ArenaEvent], key: &str) -> Vec<usize> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Displaced {
                target, spell: s, ..
            } if s == spell(key) => Some(target),
            _ => None,
        })
        .collect()
}

fn cadence(arena: &Arena) -> u32 {
    arena.fighters[0].resource(Resource::Cadence)
}

fn set_cadence(arena: &mut Arena, value: u32) {
    arena.fighters[0].set_resource(Resource::Cadence, value);
}

/// What `key` costs of Cadence.
fn cost(key: &str) -> u32 {
    spell(key)
        .spell()
        .resource_costs
        .iter()
        .filter(|cost| cost.resource == Resource::Cadence)
        .map(|cost| cost.amount)
        .sum()
}

fn effects(key: &str) -> Vec<SpellEffect> {
    spell(key).spell().effects.clone()
}

/// The amount of `key`'s first direct damage effect (a branch's too).
fn damage(key: &str) -> u32 {
    fn find(effects: &[SpellEffect]) -> Option<u32> {
        effects.iter().find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            SpellEffect::Conditional { effects, .. } => find(effects),
            _ => None,
        })
    }
    find(&effects(key)).unwrap_or_else(|| panic!("{key} deals damage"))
}

/// The amount of `key`'s first heal.
fn heal(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} heals"))
}

/// The Cadence `key` grants by a plain effect.
fn gain(key: &str) -> u32 {
    effects(key)
        .iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: Resource::Cadence,
                amount,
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

fn movement(effect: &SpellEffect) -> Option<i16> {
    match effect {
        SpellEffect::MovementSpeed { percentage, .. } => Some(*percentage),
        _ => None,
    }
}

/// The ticks of `key`'s first slow or haste.
fn movement_ticks(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::MovementSpeed { duration_ticks, .. } => Some(*duration_ticks),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} changes speed"))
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

/// The distance of `key`'s first knockback or pull.
fn push_of(key: &str) -> u32 {
    effects(key)
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Knockback { distance_mm, .. } | SpellEffect::Pull { distance_mm, .. } => {
                Some(*distance_mm)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} moves its target"))
}

/// `amount` changed by `percent` (as the pipelines round: down).
fn scaled(amount: u32, percent: i32) -> u32 {
    crate::auras::rated(amount, percent)
}

fn holds(arena: &Arena, unit: usize, key: &str) -> bool {
    arena.fighters[unit]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key))
}

/// Puts `caster`'s aura of `key`'s effect `effect` on `unit` for `ticks`,
/// as that spell landing would.
fn lay(arena: &mut Arena, unit: usize, key: &str, effect: u8, caster: usize, ticks: u32) {
    arena.fighters[unit].auras.apply(Aura {
        spell: spell(key),
        effect,
        caster,
        remaining_ticks: ticks,
        amount: 0,
    });
}

fn gap(arena: &Arena, a: usize, b: usize) -> u32 {
    (arena.fighters[a]
        .position
        .distance_squared(arena.fighters[b].position) as f64)
        .sqrt()
        .round() as u32
}

/// The Tidesinger's gain rules with `trigger`, its passive's included.
fn rules(trigger: GainTrigger) -> Vec<&'static GainRule> {
    let kit = class_kit(TIDESINGER);
    kit.gains
        .iter()
        .filter(|rule| rule.trigger == trigger)
        .collect()
}

/// The pulse fixture's damage (the enemy's blow).
fn pulse() -> u32 {
    spell("pulse")
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap()
}

// ---- Cadence and Call and Response -----------------------------------------

/// Cadence starts each round at 30 and drains 10 a second once no spell
/// has completed for 4 s.
#[test]
fn cadence_starts_at_thirty_and_drains_four_seconds_after_the_last_spell() {
    let pool = class_kit(TIDESINGER).resource(Resource::Cadence).unwrap();
    assert_eq!((pool.start, pool.max), (30, 100));
    let mut arena = duel(1);
    assert_eq!(cadence(&arena), 30);
    set_cadence(&mut arena, 60);
    cast(&mut arena, 0, "nacre_mantle", 0);
    // Off the global cooldown: no beat, but still a completed spell.
    idle(&mut arena, ticks(3_500));
    assert_eq!(cadence(&arena), 60);
    idle(&mut arena, ticks(2_000));
    assert!(cadence(&arena) < 60);
    assert!(cadence(&arena) >= 60 - 20, "about 10 a second");
}

/// Call and Response: a spell completing within the window after one of
/// the other school is on the beat (+8); the same school twice, or too
/// late, is not; spells off the global cooldown neither trigger nor reset
/// it.
#[test]
fn a_spell_answering_the_other_school_in_time_is_on_the_beat() {
    let [beat] = rules(GainTrigger::OnBeat)[..] else {
        panic!("one beat rule");
    };
    let window = beat.window;
    assert_eq!(window, ticks(3_000));
    let mut arena = duel(1);
    set_cadence(&mut arena, 10);
    cast(&mut arena, 0, "lilting_rill", 0);
    let after_rill = cadence(&arena);
    assert_eq!(after_rill, 10 + gain("lilting_rill"));
    // Tide after Song: on the beat.
    cast(&mut arena, 0, "saltlash", 1);
    assert_eq!(cadence(&arena), after_rill + beat.amount);
    // Tide after Tide: not.
    cast(&mut arena, 0, "saltlash", 1);
    assert_eq!(cadence(&arena), after_rill + beat.amount);
    // An off-GCD Song spell neither triggers nor resets it.
    cast(&mut arena, 0, "flowing_stride", 0);
    assert_eq!(cadence(&arena), after_rill + beat.amount);
    let before = cadence(&arena);
    cast(&mut arena, 0, "lilting_rill", 0);
    assert_eq!(
        cadence(&arena),
        before + gain("lilting_rill") + beat.amount,
        "Song after Tide, the stride ignored"
    );
    // Too late: past the window.
    idle(&mut arena, window + 2);
    let before = cadence(&arena);
    cast(&mut arena, 0, "saltlash", 1);
    assert_eq!(cadence(&arena), before);
}

/// An interrupt breaks the beat as well as the cast.
#[test]
fn an_interrupt_breaks_the_beat() {
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -2_000);
    place_all(&mut arena);
    cast(&mut arena, 0, "lilting_rill", 0);
    cast(&mut arena, 0, "mounting_swell", 0);
    cast(&mut arena, 1, "quell", 0);
    assert!(arena.fighters[0].tempo.beat.is_none());
}

// ---- Healing & Throughput -------------------------------------------------

/// Lilting Rill: a heal over time on a friend that a recast refreshes,
/// building Cadence.
#[test]
fn lilting_rill_heals_over_time_refreshes_and_builds_cadence() {
    let (per, interval, count) = effects("lilting_rill")
        .iter()
        .find_map(|effect| match *effect {
            SpellEffect::HealOverTime {
                total_heal,
                duration_ticks,
                tick_interval_ticks,
            } => Some((
                total_heal / (duration_ticks / tick_interval_ticks),
                tick_interval_ticks,
                duration_ticks / tick_interval_ticks,
            )),
            _ => None,
        })
        .unwrap();
    assert_eq!(per * count, 4_500);
    let mut arena = duel(2);
    arena.fighters[2].health = 10_000;
    set_cadence(&mut arena, 0);
    cast(&mut arena, 0, "lilting_rill", 2);
    assert_eq!(cadence(&arena), gain("lilting_rill"));
    let events = idle(&mut arena, interval * 2);
    assert_eq!(heals(&events, "lilting_rill"), [(2, per), (2, per)]);
    cast(&mut arena, 0, "lilting_rill", 2);
    let auras = arena.fighters[2]
        .auras
        .iter()
        .filter(|aura| aura.spell == spell("lilting_rill"))
        .count();
    assert_eq!(auras, 1, "refreshed, not stacked");
}

/// Mounting Swell: a big heal after its cast, paid in Cadence.
#[test]
fn mounting_swell_heals_after_its_cast_for_cadence() {
    let mut arena = duel(2);
    arena.fighters[2].health = 10_000;
    set_cadence(&mut arena, 60);
    let events = cast_through(&mut arena, 0, "mounting_swell", 2);
    assert_eq!(
        heals(&events, "mounting_swell"),
        [(2, heal("mounting_swell"))]
    );
    assert_eq!(cadence(&arena), 60 - cost("mounting_swell"));
}

/// Brimwater: after its cast, the allies nearest the point heal, up to
/// its cap, herself included.
#[test]
fn brimwater_heals_up_to_three_allies_nearest_the_point() {
    let area = spell("brimwater").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 3);
    let mut arena = duel(3);
    for actor in [0, 2, 4] {
        arena.fighters[actor].health = 10_000;
    }
    arena.fighters[2].position = near(-2_000, 2_000);
    arena.fighters[4].position = near(2_000, 2_000);
    place_all(&mut arena);
    let mut events = cast_at(&mut arena, 0, "brimwater", near(0, 1_000));
    events.extend(idle(&mut arena, spell("brimwater").spell().cast_ticks + 1));
    let mut healed = heals(&events, "brimwater");
    healed.sort_unstable();
    let each = heal("brimwater");
    assert_eq!(healed, [(0, each), (2, each), (4, each)]);
}

/// Floodtide Canticle: a standing channel pulsing heals on the singer and
/// her two nearest allies; sung to the end, it cleanses one harmful effect
/// from each and builds 20 Cadence; cut short, neither.
#[test]
fn floodtide_canticle_pulses_heals_and_cleanses_only_when_sung_to_the_end() {
    let def = spell("floodtide_canticle").spell();
    let pulses = def.channel.as_ref().unwrap().pulses;
    assert_eq!(pulses, 8);
    let [full] = rules(GainTrigger::OnSpellCompleted)[..] else {
        panic!("one completion rule");
    };
    assert_eq!(full.amount, 20);
    let mut arena = duel(2);
    arena.fighters[2].health = 5_000;
    arena.fighters[0].health = 5_000;
    cast(&mut arena, 1, "test_hex", 2);
    set_cadence(&mut arena, 0);
    let mut events = cast(&mut arena, 0, "floodtide_canticle", 0);
    events.extend(idle(&mut arena, def.cast_ticks + 1));
    let each = heal("floodtide_canticle");
    for unit in [0, 2] {
        let got: Vec<u32> = heals(&events, "floodtide_canticle")
            .into_iter()
            .filter(|&(target, _)| target == unit)
            .map(|(_, amount)| amount)
            .collect();
        assert_eq!(got, vec![each; pulses as usize], "{unit}");
    }
    assert_eq!(
        dispelled(&events, "floodtide_canticle"),
        [(2, spell("test_hex"))]
    );
    assert!(cadence(&arena) >= full.amount);
    // Cut short by an interrupt: pulses stop, no cleanse, no Cadence.
    let mut arena = duel(2);
    arena.fighters[1].position = near(0, -2_000);
    place_all(&mut arena);
    cast(&mut arena, 1, "test_hex", 2);
    set_cadence(&mut arena, 0);
    let mut events = cast(&mut arena, 0, "floodtide_canticle", 0);
    events.extend(idle(&mut arena, def.cast_ticks / 2));
    events.extend(cast(&mut arena, 1, "quell", 0));
    events.extend(idle(&mut arena, def.cast_ticks));
    assert!(dispelled(&events, "floodtide_canticle").is_empty());
    assert!(holds(&arena, 2, "test_hex"));
    assert_eq!(cadence(&arena), 0);
    // It needs her to stand still.
    assert!(!def.can_cast_while_moving);
}

/// Floodtide Canticle reaches 3 allies at most: with four in its 12 m
/// (herself, two allies and an ally's summon), each pulse heals three.
#[test]
fn floodtide_canticle_heals_three_allies_at_most() {
    let def = spell("floodtide_canticle").spell();
    let area = def.area.as_ref().unwrap();
    assert_eq!(area.max_targets, 3);
    let mut arena = duel(3);
    let events = cast(&mut arena, 2, "test_raise", 2);
    let ghoul = events
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .expect("a ghoul rose");
    arena.fighters[ghoul].position = near(0, 3_000);
    place_all(&mut arena);
    for unit in [0, 2, 4, ghoul] {
        let max = arena.fighters[unit].max_health();
        arena.fighters[unit].health = max / 2;
    }
    let in_reach = [0, 2, 4, ghoul]
        .iter()
        .filter(|&&unit| gap(&arena, 0, unit) <= 12_000)
        .count();
    assert_eq!(in_reach, 4);
    cast(&mut arena, 0, "floodtide_canticle", 0);
    // Every pulse heals three different ones, the first with all four in
    // reach (the ghoul then walks off to fight).
    let mut pulses = 0;
    for _ in 0..=def.cast_ticks {
        let healed = heals(&idle(&mut arena, 1), "floodtide_canticle");
        if healed.is_empty() {
            continue;
        }
        if pulses == 0 {
            assert!(
                [0, 2, 4, ghoul]
                    .iter()
                    .all(|&unit| gap(&arena, 0, unit) <= 12_000)
            );
        }
        pulses += 1;
        let mut units: Vec<usize> = healed.iter().map(|&(unit, _)| unit).collect();
        units.sort_unstable();
        units.dedup();
        assert_eq!((healed.len(), units.len()), (3, 3), "{healed:?}");
    }
    assert!(pulses > 1);
}

/// Breakwater Veil: a shield on an ally, never herself; used up, it
/// speeds the ally.
#[test]
fn breakwater_veil_shields_an_ally_not_herself_and_speeds_it_when_broken() {
    let mut arena = duel(2);
    let events = try_cast(&mut arena, 0, "breakwater_veil", 0);
    assert_eq!(rejected(&events), Some(Rejection::InvalidTarget));
    cast(&mut arena, 0, "breakwater_veil", 2);
    let shield = effects("breakwater_veil")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Shield { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    assert_eq!(shield, 5_400);
    // A blow larger than the shield breaks it.
    let events = cast(&mut arena, 1, "test_strike", 2);
    let absorbed: u32 = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Absorbed {
                target: 2, amount, ..
            } => Some(amount),
            _ => None,
        })
        .sum();
    assert_eq!(absorbed, shield);
    idle(&mut arena, 1);
    let speed = arena.fighters[2].auras.iter().any(|aura| {
        aura.spell == spell("breakwater_veil")
            && matches!(
                aura.spec().map(|spec| spec.effect),
                Some(crate::auras::AuraEffect::MovementSpeed(percentage)) if percentage > 0
            )
    });
    assert!(speed, "{:?}", arena.fighters[2].auras);
}

/// Drawn Ashore: only on an ally below 30% (never herself), healing it,
/// then a wave carries it toward her.
#[test]
fn drawn_ashore_heals_and_pulls_an_ally_below_thirty_percent_only() {
    let mut arena = duel(2);
    arena.fighters[2].position = near(0, 14_000);
    place_all(&mut arena);
    let max = arena.fighters[2].max_health();
    arena.fighters[2].health = max * 40 / 100;
    let events = try_cast(&mut arena, 0, "drawn_ashore", 2);
    assert_eq!(
        rejected(&events),
        Some(Rejection::InvalidTarget),
        "above 30%"
    );
    arena.fighters[0].health = max * 10 / 100;
    let events = try_cast(&mut arena, 0, "drawn_ashore", 0);
    assert_eq!(
        rejected(&events),
        Some(Rejection::InvalidTarget),
        "never herself"
    );
    // Exactly 30% is not below it; one point under is.
    arena.fighters[0].health = max;
    arena.fighters[2].health = max * 30 / 100;
    let events = try_cast(&mut arena, 0, "drawn_ashore", 2);
    assert_eq!(
        rejected(&events),
        Some(Rejection::InvalidTarget),
        "exactly 30%"
    );
    arena.fighters[2].health = max * 30 / 100 - 1;
    let events = try_cast(&mut arena, 0, "drawn_ashore", 2);
    assert_eq!(rejected(&events), None, "just below 30%");
    settle(&mut arena);
    // Again from 20%, far off, to measure the carry.
    let mut arena = duel(2);
    arena.fighters[2].position = near(0, 14_000);
    place_all(&mut arena);
    arena.fighters[2].health = max * 20 / 100;
    let before = gap(&arena, 0, 2);
    let events = cast(&mut arena, 0, "drawn_ashore", 2);
    assert_eq!(heals(&events, "drawn_ashore"), [(2, heal("drawn_ashore"))]);
    settle(&mut arena);
    let after = gap(&arena, 0, 2);
    assert!(
        before - after >= push_of("drawn_ashore") - 50,
        "{before} → {after}"
    );
}

/// Saltlash: damage and a short slow on an enemy (2 s, decision 4).
#[test]
fn saltlash_damages_and_slows_for_two_seconds() {
    assert_eq!(movement_ticks("saltlash"), ticks(2_000));
    assert!(percent_of("saltlash", movement) < 0);
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "saltlash", 1);
    assert_eq!(hits(&events, "saltlash"), [(0, 1, damage("saltlash"))]);
    assert!(holds(&arena, 1, "saltlash"));
    idle(&mut arena, ticks(2_000) + 1);
    assert!(!holds(&arena, 1, "saltlash"));
}

// ---- Crowd Control & Disruption --------------------------------------------

/// Drowned Note: interrupts a cast, locks its school, off the GCD.
#[test]
fn drowned_note_interrupts_and_locks_the_school_off_the_global_cooldown() {
    let mut arena = duel(1);
    cast(&mut arena, 1, "rift_bolt", 0);
    let events = cast(&mut arena, 0, "drowned_note", 1);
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

/// Sunken Bell: a stun from 20 m.
#[test]
fn sunken_bell_stuns() {
    let (control, duration) = control_of("sunken_bell");
    assert_eq!(control, Control::Stun);
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "sunken_bell", 1);
    assert_eq!(
        controls(&events, "sunken_bell"),
        [(1, Control::Stun, duration)]
    );
}

/// Shoalsleep Air: a 1.7 s cast, then a 6 s incapacitate that damage
/// breaks (decision 1); it builds Cadence and has no cooldown.
#[test]
fn shoalsleep_air_sleeps_after_its_cast_until_damage_wakes_it() {
    let def = spell("shoalsleep_air").spell();
    assert_eq!(def.cast_ticks, ticks(1_700));
    assert_eq!(def.cooldown_ticks, 0);
    let (control, duration) = control_of("shoalsleep_air");
    assert_eq!((control, duration), (Control::Incapacitate, ticks(6_000)));
    let mut arena = duel(1);
    set_cadence(&mut arena, 0);
    let events = cast_through(&mut arena, 0, "shoalsleep_air", 1);
    assert_eq!(
        controls(&events, "shoalsleep_air"),
        [(1, Control::Incapacitate, duration)]
    );
    assert!(cadence(&arena) >= gain("shoalsleep_air"));
    cast(&mut arena, 0, "saltlash", 1);
    idle(&mut arena, 1);
    assert!(
        !arena.fighters[1]
            .auras
            .controls()
            .has(Control::Incapacitate)
    );
}

/// Saltmouth: a silence; the target's spells are refused.
#[test]
fn saltmouth_silences() {
    let (control, duration) = control_of("saltmouth");
    assert_eq!(control, Control::Silence);
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "saltmouth", 1);
    assert_eq!(controls(&events, "saltmouth"), [(1, control, duration)]);
    arena.fighters[1].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(1, spell("rift_bolt"), Some(0)),
        Err(Rejection::Silenced)
    );
}

/// Dragging Eddy: the three enemies nearest its centre are slowed while
/// inside and a moment after leaving; as it ends, those still inside are
/// dragged toward the centre.
#[test]
fn dragging_eddy_slows_the_three_nearest_and_drags_them_in_as_it_ends() {
    let def = spell("dragging_eddy").spell();
    let area = def.area.clone().unwrap();
    assert_eq!(area.max_targets, 3);
    let zone = area.zone.clone().unwrap();
    let mut arena = duel(3);
    let centre = near(0, -10_000);
    for (n, enemy) in [1, 3, 5].into_iter().enumerate() {
        arena.fighters[enemy].position = near(2_000 * (n as i32 - 1), -10_000 + 4_000);
    }
    place_all(&mut arena);
    cast_at(&mut arena, 0, "dragging_eddy", centre);
    idle(&mut arena, 2);
    for enemy in [1, 3, 5] {
        assert!(holds(&arena, enemy, "dragging_eddy"), "{enemy} slowed");
    }
    // One walks out: slowed a moment longer, then free.
    arena.fighters[5].position = near(15_000, -10_000);
    place_all(&mut arena);
    idle(&mut arena, 2);
    assert!(holds(&arena, 5, "dragging_eddy"), "it lingers");
    idle(&mut arena, ticks(1_000) + 1);
    assert!(!holds(&arena, 5, "dragging_eddy"));
    // The end: the two still inside are dragged toward the centre.
    let before: Vec<u32> = [1, 3]
        .iter()
        .map(|&enemy| {
            (arena.fighters[enemy].position.distance_squared(centre) as f64).sqrt() as u32
        })
        .collect();
    let events = idle(&mut arena, zone.duration_ticks);
    let mut moved = displaced(&events, "dragging_eddy");
    moved.sort_unstable();
    assert_eq!(moved, [1, 3]);
    settle(&mut arena);
    for (n, enemy) in [1, 3].into_iter().enumerate() {
        let after = (arena.fighters[enemy].position.distance_squared(centre) as f64).sqrt() as u32;
        assert!(
            after + 1_000 < before[n],
            "{enemy}: {} → {after}",
            before[n]
        );
    }
}

/// Spindrift Ring: the two nearest enemies within 8 m are thrown 8 m away;
/// a third is not moved.
#[test]
fn spindrift_ring_throws_the_two_nearest_enemies_away() {
    let area = spell("spindrift_ring").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 2);
    let distance = push_of("spindrift_ring");
    let mut arena = duel(3);
    arena.fighters[1].position = near(0, -2_000);
    arena.fighters[3].position = near(2_500, -2_000);
    arena.fighters[5].position = near(-4_000, -4_000);
    place_all(&mut arena);
    let events = cast(&mut arena, 0, "spindrift_ring", 0);
    let mut moved = displaced(&events, "spindrift_ring");
    moved.sort_unstable();
    assert_eq!(moved, [1, 3]);
    settle(&mut arena);
    for enemy in [1, 3] {
        assert!(gap(&arena, 0, enemy) > distance, "{enemy}");
    }
    assert_eq!(arena.fighters[5].position, near(-4_000, -4_000));
    assert!(hits(&events, "spindrift_ring").is_empty(), "no damage");
}

/// Rolling Breaker: after its cast, only the enemy it names takes damage
/// (decision 5), and up to three enemies in the line are pushed away.
#[test]
fn rolling_breaker_damages_its_target_only_and_pushes_the_line() {
    let area = spell("rolling_breaker").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 3);
    let mut arena = duel(2);
    // The target farther along the line, another enemy before it.
    arena.fighters[1].position = near(0, -12_000);
    arena.fighters[3].position = near(500, -5_000);
    place_all(&mut arena);
    let before = [gap(&arena, 0, 1), gap(&arena, 0, 3)];
    let events = cast_through(&mut arena, 0, "rolling_breaker", 1);
    assert_eq!(
        hits(&events, "rolling_breaker"),
        [(0, 1, damage("rolling_breaker"))]
    );
    let mut moved = displaced(&events, "rolling_breaker");
    moved.sort_unstable();
    assert_eq!(moved, [1, 3]);
    settle(&mut arena);
    assert!(gap(&arena, 0, 1) > before[0]);
    assert!(gap(&arena, 0, 3) > before[1]);
}

/// Her three peels share one Displacement diminishing returns per unit:
/// the second within the window moves half as far.
#[test]
fn her_peels_share_one_displacement_diminishing_returns() {
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -2_000);
    place_all(&mut arena);
    cast(&mut arena, 0, "spindrift_ring", 0);
    settle(&mut arena);
    let first = gap(&arena, 0, 1) - 2_000;
    arena.fighters[1].position = near(0, -8_000);
    place_all(&mut arena);
    cast_through(&mut arena, 0, "rolling_breaker", 1);
    settle(&mut arena);
    let second = gap(&arena, 0, 1) - 8_000;
    assert!(first >= push_of("spindrift_ring") - 50, "{first}");
    assert!(
        second <= push_of("rolling_breaker") / 2 + 50,
        "{second}: halved"
    );
}

// ---- Defensives & Anti-CC --------------------------------------------------

/// Sink Beneath: immune to damage and control, no casting, slower, and
/// Cadence neither rises nor drains while it lasts.
#[test]
fn sink_beneath_is_immune_cannot_cast_and_holds_its_cadence() {
    assert!(percent_of("sink_beneath", movement) < 0);
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -2_000);
    place_all(&mut arena);
    set_cadence(&mut arena, 50);
    cast(&mut arena, 0, "sink_beneath", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0, "off the GCD");
    idle(&mut arena, 1);
    let health = arena.fighters[0].health;
    let events = cast(&mut arena, 1, "pulse", 0);
    assert!(hits(&events, "pulse").is_empty());
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Immune { target: 0, .. }))
    );
    assert_eq!(arena.fighters[0].health, health);
    let events = cast(&mut arena, 1, "test_bash", 0);
    assert!(controls(&events, "test_bash").is_empty(), "no control");
    let events = try_cast(&mut arena, 0, "lilting_rill", 0);
    assert_eq!(rejected(&events), Some(Rejection::CannotAct));
    // The decay's wait set to run out now: while sunk, the decay stays
    // paused and nothing is gained, so Cadence holds.
    arena.fighters[0].tempo.holds = [0; crate::spells::MAX_RESOURCES];
    idle(&mut arena, ticks(3_000));
    assert!(holds(&arena, 0, "sink_beneath"), "still sunk");
    assert_eq!(cadence(&arena), 50);
    // Surfaced, it drains again.
    while holds(&arena, 0, "sink_beneath") {
        idle(&mut arena, 1);
    }
    idle(&mut arena, ticks(1_000));
    assert!(cadence(&arena) < 50, "{}", cadence(&arena));
}

/// Nacre Mantle: less damage taken, off the global cooldown.
#[test]
fn nacre_mantle_lowers_damage_taken() {
    let percent = percent_of("nacre_mantle", damage_taken);
    assert_eq!(percent, -30);
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -2_000);
    place_all(&mut arena);
    cast(&mut arena, 0, "nacre_mantle", 0);
    assert_eq!(arena.fighters[0].gcd_remaining, 0);
    idle(&mut arena, 1);
    let events = cast(&mut arena, 1, "pulse", 0);
    let taken: Vec<u32> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                target: 0, damage, ..
            } => Some(damage),
            _ => None,
        })
        .collect();
    assert_eq!(taken, [scaled(pulse(), percent)]);
}

/// Freshet: an instant self-heal off the global cooldown (3,000,
/// decision 2).
#[test]
fn freshet_heals_herself_off_the_global_cooldown() {
    assert_eq!(heal("freshet"), 3_000);
    let mut arena = duel(1);
    arena.fighters[0].health = 10_000;
    let events = cast(&mut arena, 0, "freshet", 0);
    assert_eq!(heals(&events, "freshet"), [(0, heal("freshet"))]);
    assert_eq!(arena.fighters[0].gcd_remaining, 0);
}

// ---- Mobility & Positioning ------------------------------------------------

/// Wavecrest Glide: a dash ahead while standing, off the global cooldown.
#[test]
fn wavecrest_glide_rides_a_wave_ahead() {
    let mut arena = duel(1);
    arena.fighters[1].position = near(14_000, 0);
    place_all(&mut arena);
    cast(&mut arena, 0, "wavecrest_glide", 0);
    settle(&mut arena);
    let moved = (arena.fighters[0].position.distance_squared(AT) as f64).sqrt() as u32;
    assert!(moved >= 11_500, "{moved}");
}

/// Flowing Stride: roots and slows off, immune to new ones, faster.
#[test]
fn flowing_stride_breaks_roots_and_slows_ignores_new_ones_and_quickens() {
    assert!(percent_of("flowing_stride", movement) > 0);
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_pin", 0);
    assert!(arena.fighters[0].auras.controls().has(Control::Root));
    cast(&mut arena, 0, "flowing_stride", 0);
    idle(&mut arena, 1);
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    assert!(!holds(&arena, 0, "test_pin"));
    let events = cast(&mut arena, 1, "test_pin", 0);
    assert!(controls(&events, "test_pin").is_empty(), "immune");
    assert!(holds(&arena, 0, "flowing_stride"));
}

// ---- Buffs, Debuffs & Team Utility -----------------------------------------

/// Clearwater Rinse: up to three harmful effects of any dispel type off a
/// friend (decision 6), each one healing it and building Cadence.
#[test]
fn clearwater_rinse_takes_three_effects_of_any_type_heals_and_builds_per_effect() {
    let (each_heal, each_gain) = effects("clearwater_rinse")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Cleanse { on_each, .. } => {
                let mut heal = 0;
                let mut gain = 0;
                for trigger in on_each {
                    for effect in &trigger.effects {
                        match effect {
                            SpellEffect::Heal { amount, .. } => heal += amount,
                            SpellEffect::GainResource { amount, .. } => gain += amount,
                            _ => {}
                        }
                    }
                }
                Some((heal, gain))
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(each_heal, 900);
    let mut arena = duel(2);
    arena.fighters[2].health = 10_000;
    for key in ["test_hex", "test_venom", "test_gash", "test_pin"] {
        cast(&mut arena, 1, key, 2);
    }
    set_cadence(&mut arena, 0);
    let health = arena.fighters[2].health;
    let events = cast(&mut arena, 0, "clearwater_rinse", 2);
    assert_eq!(dispelled(&events, "clearwater_rinse").len(), 3);
    // Test Gash's healing cut (not dispellable) stays and lowers them.
    let cut = effects("test_gash")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::HealingTaken { percentage, .. } => Some(i32::from(*percentage)),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        heals(&events, "clearwater_rinse"),
        vec![(2, scaled(each_heal, cut)); 3]
    );
    assert_eq!(cadence(&arena), 3 * each_gain);
    assert!(arena.fighters[2].health >= health);
}

/// Clearwater Rinse takes roots and slows, but never a stun (no cleanse of
/// hers lifts loss of control).
#[test]
fn clearwater_rinse_takes_roots_and_slows_but_never_a_stun() {
    let mut arena = duel(2);
    cast(&mut arena, 1, "test_pin", 2);
    lay(&mut arena, 2, "sunken_bell", 0, 1, 60);
    assert!(arena.fighters[2].auras.controls().has(Control::Stun));
    let events = cast(&mut arena, 0, "clearwater_rinse", 2);
    let mut taken = dispelled(&events, "clearwater_rinse");
    taken.sort_unstable();
    taken.dedup();
    assert_eq!(taken, [(2, spell("test_pin"))]);
    assert!(arena.fighters[2].auras.controls().has(Control::Stun));
    assert!(!arena.fighters[2].auras.controls().has(Control::Root));
}

/// Clearing Refrain: one harmful effect each off up to two allies near the
/// point, never a stun.
#[test]
fn clearing_refrain_takes_one_effect_from_each_of_two_allies() {
    let area = spell("clearing_refrain").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 2);
    let mut arena = duel(2);
    arena.fighters[2].position = near(-2_000, 2_000);
    place_all(&mut arena);
    for unit in [0, 2] {
        cast(&mut arena, 1, "test_hex", unit);
        cast(&mut arena, 1, "test_venom", unit);
    }
    lay(&mut arena, 2, "sunken_bell", 0, 1, 60);
    let events = cast_at(&mut arena, 0, "clearing_refrain", near(-1_000, 1_000));
    let taken = dispelled(&events, "clearing_refrain");
    let mut units: Vec<usize> = taken.iter().map(|&(unit, _)| unit).collect();
    units.sort_unstable();
    assert_eq!(units, [0, 2]);
    assert!(arena.fighters[2].auras.controls().has(Control::Stun));
}

/// Hollow of the Wave: a friend takes less damage and no knockback moves
/// it.
#[test]
fn hollow_of_the_wave_lowers_damage_and_refuses_knockbacks() {
    let percent = percent_of("hollow_of_the_wave", damage_taken);
    assert_eq!(percent, -30);
    let mut arena = duel(2);
    arena.fighters[1].position = near(-3_000, 3_000);
    place_all(&mut arena);
    cast(&mut arena, 0, "hollow_of_the_wave", 2);
    idle(&mut arena, 1);
    let events = cast(&mut arena, 1, "pulse", 2);
    let taken: Vec<u32> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                target: 2, damage, ..
            } => Some(damage),
            _ => None,
        })
        .collect();
    assert_eq!(taken, [scaled(pulse(), percent)]);
    let at = arena.fighters[2].position;
    let events = cast(&mut arena, 1, "test_shove", 1);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::DisplacementResisted { target: 2, .. }))
    );
    settle(&mut arena);
    assert_eq!(arena.fighters[2].position, at);
}

// ---- The kit ---------------------------------------------------------------

/// Every ability whose use the kit names (not the shared Break Free).
fn every_ability() -> Vec<SpellId> {
    let shared: Vec<SpellId> = crate::data::CombatData::embedded().shared().collect();
    class_kit(TIDESINGER)
        .spells
        .iter()
        .copied()
        .filter(|id| !shared.contains(id))
        .collect()
}

/// The kit's 22 abilities, no more.
#[test]
fn the_kit_holds_its_twenty_two_abilities() {
    assert_eq!(every_ability().len(), 22);
}

/// Two schools: an interrupt on a Tide cast locks Tide only, so her Song
/// heals stay castable, and the other way round.
#[test]
fn an_interrupt_locks_only_tide_or_song() {
    use crate::schools::School;
    let school = |id: SpellId| id.spell().school;
    let tide = Some(School::named("Tide"));
    let song = Some(School::named("Song"));
    assert!(
        every_ability()
            .iter()
            .all(|&id| school(id) == tide || school(id) == song)
    );
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -1_500);
    place_all(&mut arena);
    cast(&mut arena, 0, "mounting_swell", 0);
    cast(&mut arena, 1, "quell", 0);
    arena.fighters[0].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(0, spell("mounting_swell"), Some(0)),
        Err(Rejection::Silenced)
    );
    assert_eq!(arena.can_cast(0, spell("lilting_rill"), Some(0)), Ok(()));
    // Song locked: Tide stays.
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -1_500);
    place_all(&mut arena);
    cast(&mut arena, 0, "shoalsleep_air", 1);
    cast(&mut arena, 1, "quell", 0);
    arena.fighters[0].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(0, spell("lilting_rill"), Some(0)),
        Err(Rejection::Silenced)
    );
    assert_eq!(arena.can_cast(0, spell("saltlash"), Some(1)), Ok(()));
}

/// Every lasting effect of the kit is Magic, but Sink Beneath's, which
/// nothing may take.
#[test]
fn lasting_effects_are_magic_but_sink_beneath() {
    use crate::dispel::DispelType;
    for id in every_ability() {
        let def = id.spell();
        for (n, effect) in def.effects.iter().enumerate() {
            let lasts = matches!(
                effect,
                SpellEffect::MovementSpeed { .. }
                    | SpellEffect::DamageTaken { .. }
                    | SpellEffect::CrowdControl { .. }
                    | SpellEffect::Immunity { .. }
                    | SpellEffect::HealOverTime { .. }
                    | SpellEffect::Shield { .. }
                    | SpellEffect::ResourceRates { .. }
            );
            if !lasts {
                continue;
            }
            let dispel = def.dispels[n].expect("a lasting effect has a type");
            let wanted = if def.name == "Sink Beneath" {
                DispelType::Undispellable
            } else {
                DispelType::Magic
            };
            assert_eq!(dispel, wanted, "{}", def.name);
        }
    }
}
