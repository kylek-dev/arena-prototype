//! Behaviour tests for the Riftcaller's kit (Phase 3 step b,
//! docs/classes/riftcaller.md): one test per ability proving its main
//! effect, the passives (Restless Space's Flux for enemies moved, at most
//! its cap a use; Brimming's stronger spenders and small self-damage from
//! 80 Flux), Flux's gains and fading, and the kit's signature
//! interactions as proposed (2026-12-14, to confirm): Tears capped at 2,
//! 3 under Seamrend; Seamrend's Arcane bonus leaving Fold Shut alone and
//! halving every Flux cost; Brimming raising only Sundering Lance and Seam
//! Collapse; Misplace under the Displacement diminishing returns; Bent
//! Haven taking 3 allies and 3 enemies at a time (a cap a side); one
//! interrupt locking only half the kit (Arcane or Rift); the damage-taken
//! modifiers adding up (Bent Haven, Warp Mantle and Crossing Seam: 75%
//! less at most); every lasting effect Magic but Unravelled and
//! Interstice's own slow.
//!
//! As the other kits' tests do, a Riftcaller is seated by hand in a match
//! of the melee fixture, whose kit has the blows, casts, shields and
//! interrupts the tests need from an opponent. They run on the shipped
//! data and read every number from it (damage, gains, costs, durations,
//! percentages, caps), so retuning the class keeps them true; only the
//! kit's design (what each ability does) is fixed here.

use super::*;
use crate::anchors::AnchorKind;
use crate::data::GainTrigger;
use crate::map::fixture;
use crate::resources::GainRule;
use crate::spells::SpellTarget;

const RIFTCALLER: Class = Class::Riftcaller;
/// Where the Riftcaller stands, mid-floor of the fixture with open floor
/// 15 m around; it faces −Z (facing 0), so "in front" is toward −Z.
const AT: Position = Position { x: 0, z: 0 };
/// How far in front its enemies stand: beyond melee reach.
const FRONT: i32 = 8_000;

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

fn tear() -> AnchorKind {
    AnchorKind::named("tear").unwrap()
}

/// `AT` moved by `(dx, dz)` millimetres.
fn near(dx: i32, dz: i32) -> Position {
    Position {
        x: AT.x + dx,
        z: AT.z + dz,
    }
}

/// A `team_size` match (up to three a side) of the melee fixture with a
/// Riftcaller in seat 0 at `AT` facing −Z, auto attacks off. Its allies
/// (even actors) stand 4 m behind it and its enemies (odd actors) `FRONT`
/// in front, side by side 1.2 m apart and facing it.
fn duel(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    // Exact health in every test (ADR 0191 has its own).
    arena.health_permille = 0;
    arena.fighters[0] = Combatant::of_class(RIFTCALLER, AT, 0);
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

/// As [`cast`], refusals allowed. The Riftcaller is given the Flux `key`
/// costs first (only its cost).
fn try_cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell(key).index()] = 0;
    if fighter.class == RIFTCALLER && fighter.resource(Resource::Flux) < cost(key) {
        fighter.set_resource(Resource::Flux, cost(key));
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

/// A Tear at `point` by Score the Air.
fn score(arena: &mut Arena, point: Position) -> Vec<ArenaEvent> {
    cast_at(arena, 0, "score_the_air", point)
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

/// What `actor` dealt `target` in `events`, hit by hit.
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

/// The anchor events: `(owner, place, change)`.
fn changes(events: &[ArenaEvent]) -> Vec<(usize, Position, AnchorChange)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Anchor {
                actor, at, change, ..
            } => Some((actor, at, change)),
            _ => None,
        })
        .collect()
}

fn flux(arena: &Arena) -> u32 {
    arena.fighters[0].resource(Resource::Flux)
}

fn set_flux(arena: &mut Arena, value: u32) {
    arena.fighters[0].set_resource(Resource::Flux, value);
}

/// What `key` costs in Flux.
fn cost(key: &str) -> u32 {
    spell(key)
        .spell()
        .resource_costs
        .iter()
        .filter(|cost| cost.resource == Resource::Flux)
        .map(|cost| cost.amount)
        .sum()
}

fn effects(key: &str) -> Vec<SpellEffect> {
    spell(key).spell().effects.clone()
}

/// The amount of `key`'s first direct damage effect, or of its zone's.
fn damage(key: &str) -> u32 {
    let zone = spell(key)
        .spell()
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
        .map(|zone| {
            zone.rules
                .iter()
                .flat_map(|rule| rule.effects.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    effects(key)
        .iter()
        .chain(&zone)
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} deals damage"))
}

/// The Flux `key` grants by a plain effect.
fn gain(key: &str) -> u32 {
    effects(key)
        .iter()
        .map(|effect| match effect {
            SpellEffect::GainResource {
                resource: Resource::Flux,
                amount,
            } => *amount,
            _ => 0,
        })
        .sum()
}

/// The percentage of `key`'s first effect of the given kind, among its
/// own effects and its zone's.
fn percent_of(key: &str, kind: fn(&SpellEffect) -> Option<i16>) -> i32 {
    let zone: Vec<SpellEffect> = spell(key)
        .spell()
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
        .map(|zone| {
            zone.rules
                .iter()
                .flat_map(|rule| rule.effects.clone())
                .collect()
        })
        .unwrap_or_default();
    i32::from(
        effects(key)
            .iter()
            .chain(&zone)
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

/// `amount` changed by `percent` (as the damage pipeline rounds).
fn scaled(amount: u32, percent: i32) -> u32 {
    crate::auras::rated(amount, percent)
}

fn holds(arena: &Arena, unit: usize, key: &str) -> bool {
    arena.fighters[unit]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key))
}

/// Straight-line distance between two units, millimetres.
fn gap(arena: &Arena, a: usize, b: usize) -> u32 {
    let d = arena.fighters[a]
        .position
        .distance_squared(arena.fighters[b].position);
    (d as f64).sqrt().round() as u32
}

/// Health at `percent` of `unit`'s pool.
fn at_percent(arena: &Arena, unit: usize, percent: u32) -> u32 {
    arena.fighters[unit].max_health() * percent / 100
}

/// The Riftcaller's gain rules of Flux with `trigger`.
fn rules(trigger: GainTrigger) -> Vec<&'static GainRule> {
    let kit = class_kit(RIFTCALLER);
    let slot = kit.slot(Resource::Flux).unwrap();
    kit.gains
        .iter()
        .filter(|rule| rule.slot == slot && rule.trigger == trigger)
        .collect()
}

/// Fold Shut's health threshold, percent.
fn fold_below() -> u32 {
    spell("fold_shut")
        .spell()
        .conditions
        .iter()
        .find_map(|condition| match *condition {
            crate::spells::SpellCondition::TargetHealthBelow(percent) => Some(u32::from(percent)),
            _ => None,
        })
        .expect("Fold Shut's threshold")
}

// ---- Flux ------------------------------------------------------------------

/// Rift Bolt: an Arcane strike after its cast, building Flux.
#[test]
fn rift_bolt_strikes_after_its_cast_and_builds_flux() {
    let mut arena = duel(1);
    assert_eq!(flux(&arena), 0, "Flux starts empty");
    assert!(gain("riftcaller_rift_bolt") > 0);
    let events = cast_through(&mut arena, 0, "riftcaller_rift_bolt", 1);
    assert_eq!(
        hits(&events, "riftcaller_rift_bolt"),
        [(0, 1, damage("riftcaller_rift_bolt"))]
    );
    assert_eq!(flux(&arena), gain("riftcaller_rift_bolt"));
    // It is the class's attack input.
    assert_eq!(
        class_kit(RIFTCALLER).attack,
        Some(crate::spells::Attack::Spell(spell("riftcaller_rift_bolt")))
    );
}

/// Flux waits after its last gain, then fades.
#[test]
fn flux_fades_after_its_wait_without_gain() {
    let kit = class_kit(RIFTCALLER).resource(Resource::Flux).unwrap();
    let decay = kit.decay.expect("Flux fades");
    let mut arena = duel(1);
    cast_through(&mut arena, 0, "riftcaller_rift_bolt", 1);
    let gained = flux(&arena);
    idle(&mut arena, kit.decay_after - 1);
    assert_eq!(flux(&arena), gained, "it waits");
    idle(&mut arena, decay.every_ticks as u32 + 1);
    assert!(flux(&arena) < gained, "then fades");
}

/// Score the Air: a Tear where it is cast, everyone sees it, and Flux as
/// it is cast; two at a time, the oldest replaced.
#[test]
fn score_the_air_opens_a_tear_and_builds_flux() {
    let [rule] = rules(GainTrigger::OnSpellCompleted)[..] else {
        panic!("one completion rule");
    };
    assert!(rule.abilities.contains(&spell("score_the_air")));
    let mut arena = duel(1);
    let first = near(5_000, -5_000);
    let events = score(&mut arena, first);
    assert_eq!(
        changes(&events),
        [(0, first, AnchorChange::Opened(spell("score_the_air")))]
    );
    assert_eq!(flux(&arena), rule.amount);
    let cap = tear().kit().cap as usize;
    assert_eq!(cap, 2);
    for n in 1..=cap as i32 {
        score(&mut arena, near(-5_000 * n, -5_000));
    }
    assert_eq!(arena.fighters[0].anchors.len(), cap);
    assert!(
        arena.fighters[0]
            .anchors
            .iter()
            .all(|anchor| anchor.centre != first),
        "the oldest replaced"
    );
}

/// Sundering Lance: a heavy Arcane strike for Flux that leaves Unravelled
/// (less healing taken), which no dispel takes.
#[test]
fn sundering_lance_strikes_and_unravels_healing() {
    let mut arena = duel(1);
    let events = cast_through(&mut arena, 0, "sundering_lance", 1);
    assert_eq!(
        hits(&events, "sundering_lance"),
        [(0, 1, damage("sundering_lance"))]
    );
    assert_eq!(flux(&arena), 0, "it spent its cost");
    assert!(holds(&arena, 1, "sundering_lance"));
    assert!(percent_of("sundering_lance", healing_taken) < 0);
    assert_eq!(
        spell("sundering_lance").spell().dispel,
        Some(crate::dispel::DispelType::Undispellable)
    );
}

/// Seam Collapse: every Tear flares, then strikes and pulls the enemies
/// near it into it and closes; Restless Space pays for each moved.
#[test]
fn seam_collapse_flares_then_strikes_pulls_and_builds_flux() {
    let area = spell("seam_collapse").spell().area.clone().unwrap();
    let mut arena = duel(2);
    let place = near(0, -10_000);
    score(&mut arena, place);
    // Both enemies 2 m from the Tear.
    arena.fighters[1].position = near(2_000, -10_000);
    arena.fighters[3].position = near(-2_000, -10_000);
    set_flux(&mut arena, cost("seam_collapse"));
    let events = cast(&mut arena, 0, "seam_collapse", 0);
    assert!(hits(&events, "seam_collapse").is_empty(), "it flares first");
    assert_eq!(flux(&arena), 0);
    let mut events = idle(&mut arena, area.delay_ticks);
    let mut hit: Vec<usize> = hits(&events, "seam_collapse")
        .iter()
        .map(|&(_, target, _)| target)
        .collect();
    hit.sort_unstable();
    assert_eq!(hit, [1, 3]);
    assert!(
        hits(&events, "seam_collapse")
            .iter()
            .all(|&(_, _, amount)| amount == damage("seam_collapse"))
    );
    settle(&mut arena);
    events.extend(idle(&mut arena, 1));
    assert!(changes(&events).contains(&(0, place, AnchorChange::Consumed(spell("seam_collapse")))));
    for enemy in [1, 3] {
        let at = arena.fighters[enemy].position;
        assert!(
            at.distance_squared(place) < 500_i64.pow(2),
            "{enemy}: {at:?}"
        );
    }
    let [restless] = rules(GainTrigger::OnUnitMoved)[..] else {
        panic!("one moved rule");
    };
    assert_eq!(flux(&arena), 2 * restless.amount, "two enemies moved");
}

/// Ashfall Breach: a burning zone striking the enemies inside every
/// interval for its duration.
#[test]
fn ashfall_breach_burns_the_enemies_inside_each_interval() {
    let area = spell("ashfall_breach").spell().area.clone().unwrap();
    let zone = area.zone.clone().unwrap();
    let mut arena = duel(2);
    // Enemy 3 outside the zone.
    arena.fighters[3].position = near(0, 6_000);
    let point = arena.fighters[1].position;
    let mut events = cast_at(&mut arena, 0, "ashfall_breach", point);
    events.extend(idle(&mut arena, zone.duration_ticks + 1));
    let pulses = zone.duration_ticks / zone.interval_ticks;
    assert_eq!(pulses, 4);
    assert_eq!(
        taken(&events, 0, 1),
        vec![damage("ashfall_breach"); pulses as usize]
    );
    assert!(taken(&events, 0, 3).is_empty());
    assert_eq!(area.max_targets, 3);
}

/// Fold Shut: refused above its threshold; below it an Arcane strike, its
/// Flux paid back when the target dies just after.
#[test]
fn fold_shut_strikes_only_below_its_threshold_and_refunds_a_kill() {
    let mut arena = duel(1);
    set_flux(&mut arena, cost("fold_shut"));
    assert!(
        arena.can_cast(0, spell("fold_shut"), Some(1)).is_err(),
        "refused above its threshold"
    );
    arena.fighters[1].health = at_percent(&arena, 1, fold_below()) - 1;
    let events = cast_through(&mut arena, 0, "fold_shut", 1);
    assert_eq!(hits(&events, "fold_shut"), [(0, 1, damage("fold_shut"))]);
    assert_eq!(flux(&arena), 0);
    // A kill within the window refunds its Flux.
    let mut arena = duel(1);
    arena.fighters[1].health = 1;
    cast_through(&mut arena, 0, "fold_shut", 1);
    idle(&mut arena, 2);
    assert_eq!(arena.fighters[1].health, 0);
    assert_eq!(flux(&arena), cost("fold_shut"));
}

// ---- Control ---------------------------------------------------------------

/// Unthread: interrupts a cast, off the global cooldown, and
/// locks out its school.
#[test]
fn unthread_interrupts_and_locks_out_the_school() {
    let mut arena = duel(1);
    cast(&mut arena, 1, "rift_bolt", 0);
    assert!(arena.fighters[1].active_cast.is_some());
    let events = cast(&mut arena, 0, "unthread", 1);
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

/// Pocket Fold: a stun from range that damage does not break.
#[test]
fn pocket_fold_stuns_and_damage_does_not_break_it() {
    let (control, duration) = control_of("pocket_fold");
    assert_eq!(control, Control::Stun);
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "pocket_fold", 1);
    assert_eq!(
        controls(&events, "pocket_fold"),
        [(1, Control::Stun, duration)]
    );
    cast_through(&mut arena, 0, "riftcaller_rift_bolt", 1);
    assert!(arena.fighters[1].auras.controls().has(Control::Stun));
}

/// Elsewhere: a long incapacitate after its cast that any damage breaks.
#[test]
fn elsewhere_incapacitates_until_damage_breaks_it() {
    let (control, duration) = control_of("elsewhere");
    assert_eq!(control, Control::Incapacitate);
    let mut arena = duel(1);
    let events = cast_through(&mut arena, 0, "elsewhere", 1);
    assert_eq!(
        controls(&events, "elsewhere"),
        [(1, Control::Incapacitate, duration)]
    );
    cast_through(&mut arena, 0, "riftcaller_rift_bolt", 1);
    assert!(
        !arena.fighters[1]
            .auras
            .controls()
            .has(Control::Incapacitate)
    );
}

/// Soundless Rift: a silence from range; the target's spells are refused.
#[test]
fn soundless_rift_silences() {
    let (control, duration) = control_of("soundless_rift");
    let mut arena = duel(1);
    let events = cast(&mut arena, 0, "soundless_rift", 1);
    assert_eq!(
        controls(&events, "soundless_rift"),
        [(1, control, duration)]
    );
    arena.fighters[1].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(1, spell("rift_bolt"), Some(0)),
        Err(Rejection::Silenced)
    );
}

/// Stretched Mile: a long slow from range.
#[test]
fn stretched_mile_slows() {
    assert!(percent_of("stretched_mile", movement) < 0);
    let mut arena = duel(1);
    cast(&mut arena, 0, "stretched_mile", 1);
    assert!(holds(&arena, 1, "stretched_mile"));
}

/// Repulse Seam: throws the enemies around it back and slows them, up to
/// its cap; Restless Space pays for each moved, at most its cap a use.
#[test]
fn repulse_seam_throws_back_slows_and_builds_flux_up_to_the_cap() {
    let area = spell("repulse_seam").spell().area.clone().unwrap();
    let distance = effects("repulse_seam")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Knockback { distance_mm, .. } => Some(*distance_mm),
            _ => None,
        })
        .unwrap();
    let mut arena = duel(3);
    for (n, enemy) in [1, 3, 5].into_iter().enumerate() {
        arena.fighters[enemy].position = near(1_500 * (n as i32 - 1), -2_000);
    }
    cast(&mut arena, 0, "repulse_seam", 0);
    settle(&mut arena);
    for enemy in [1, 3, 5] {
        assert!(gap(&arena, 0, enemy) > distance, "{enemy}");
        assert!(holds(&arena, enemy, "repulse_seam"), "{enemy} slowed");
    }
    assert_eq!(area.max_targets, 3);
    let [restless] = rules(GainTrigger::OnUnitMoved)[..] else {
        panic!("one moved rule");
    };
    let cap = restless.max_per_cast.expect("a cap a use");
    assert_eq!(flux(&arena), (3 * restless.amount).min(cap));
    assert_eq!(cap, 24);
    assert_eq!(
        restless.abilities,
        ["repulse_seam", "seam_collapse", "misplace"].map(spell)
    );
}

/// Every instant cast that goes off says so, even one that reaches nobody
/// or finds nothing to take: the only sign of it (rules 53).
#[test]
fn an_instant_cast_that_does_nothing_still_says_it_went_off() {
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -15_000);
    for (id, target) in [("repulse_seam", 0), ("pare_away", 1)] {
        let events = cast(&mut arena, 0, id, target);
        let said = |event: &&ArenaEvent| matches!(**event, ArenaEvent::CastCompleted { actor: 0, spell: done, .. } if done == spell(id));
        assert_eq!(events.iter().filter(said).count(), 1, "{id}: {events:?}");
        assert_eq!(flux(&arena), 0, "{id}");
    }
}

/// Misplace: moves its target onto the bot's newest Tear near it, roots
/// it there and closes the Tear; a second within the diminishing returns
/// window moves it only part of the way.
#[test]
fn misplace_moves_the_target_onto_a_tear_and_roots_it_under_diminishing_returns() {
    let mut arena = duel(1);
    let place = near(10_000, -10_000);
    score(&mut arena, place);
    let events = cast(&mut arena, 0, "misplace", 1);
    assert_eq!(arena.fighters[1].position, place);
    assert!(arena.fighters[1].auras.controls().has(Control::Root));
    assert!(changes(&events).contains(&(0, place, AnchorChange::Consumed(spell("misplace")))));
    // Again at once: diminished, part of the way.
    let from = near(0, -FRONT);
    arena.fighters[1].position = from;
    arena.fighters[1]
        .auras
        .remove_where(|aura| aura.spell == spell("misplace"));
    score(&mut arena, place);
    cast(&mut arena, 0, "misplace", 1);
    let landed = arena.fighters[1].position;
    assert_ne!(landed, place);
    assert_ne!(landed, from);
    // A third: it does not move and the Tear stays open.
    arena.fighters[1].position = from;
    arena.fighters[1]
        .auras
        .remove_where(|aura| aura.spell == spell("misplace"));
    score(&mut arena, place);
    let events = cast(&mut arena, 0, "misplace", 1);
    assert_eq!(arena.fighters[1].position, from);
    assert!(
        !changes(&events)
            .iter()
            .any(|&(_, _, change)| matches!(change, AnchorChange::Consumed(_))),
        "{events:?}"
    );
    assert!(arena.fighters[0].anchors.iter().any(|a| a.centre == place));
}

// ---- Defence ---------------------------------------------------------------

/// Interstice: immune to damage and control, untargetable and unable to
/// cast, its own slow undispellable; recast to end it.
#[test]
fn interstice_shuts_the_riftcaller_away_and_recasting_ends_it() {
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -1_500);
    cast(&mut arena, 0, "interstice", 0);
    assert_eq!(
        arena.can_cast(1, spell("pulse"), Some(0)),
        Err(Rejection::Untargetable)
    );
    let events = try_cast(&mut arena, 0, "riftcaller_rift_bolt", 1);
    assert!(rejected(&events).is_some(), "it cannot cast");
    let slow = effects("interstice")
        .iter()
        .position(|effect| movement(effect).is_some_and(|percent| percent < 0))
        .unwrap();
    assert_eq!(
        spell("interstice").spell().dispels[slow],
        Some(crate::dispel::DispelType::Undispellable)
    );
    // Recast: over.
    cast(&mut arena, 0, "interstice", 0);
    assert_eq!(arena.can_cast(1, spell("pulse"), Some(0)), Ok(()));
}

/// Warp Mantle: less damage taken for its duration, off the GCD.
#[test]
fn warp_mantle_lowers_damage_taken() {
    let lowered = percent_of("warp_mantle", damage_taken);
    assert!(lowered < 0);
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -1_500);
    cast(&mut arena, 0, "warp_mantle", 0);
    let events = cast(&mut arena, 1, "pulse", 0);
    let pulse = spell("pulse")
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    assert_eq!(taken(&events, 1, 0), [scaled(pulse, lowered)]);
}

/// Reknit: a heal at once and a heal over time, for Flux.
#[test]
fn reknit_heals_at_once_and_over_time() {
    let (heal, total) =
        effects("reknit")
            .iter()
            .fold((0, 0), |(heal, total), effect| match effect {
                SpellEffect::Heal { amount, .. } => (heal + amount, total),
                SpellEffect::HealOverTime { total_heal, .. } => (heal, total + total_heal),
                _ => (heal, total),
            });
    assert!(heal > 0 && total > 0);
    let mut arena = duel(1);
    arena.fighters[0].health = 10_000;
    cast(&mut arena, 0, "reknit", 0);
    assert_eq!(arena.fighters[0].health, 10_000 + heal);
    assert_eq!(flux(&arena), 0);
    idle(&mut arena, 5 * TICKS_PER_SECOND as u32);
    assert_eq!(arena.fighters[0].health, 10_000 + heal + total);
}

/// Stepthrough: to the newest Tear in reach (closing it), else forward;
/// it breaks a root, off the GCD.
#[test]
fn stepthrough_steps_to_a_tear_else_forward_and_breaks_roots() {
    let mut arena = duel(1);
    let place = near(-8_000, 6_000);
    score(&mut arena, place);
    arena.fighters[0].auras.apply(Aura {
        spell: spell("misplace"),
        effect: 1,
        caster: 1,
        remaining_ticks: 60,
        amount: 0,
    });
    assert!(arena.fighters[0].auras.controls().has(Control::Root));
    let events = cast(&mut arena, 0, "stepthrough", 0);
    assert_eq!(arena.fighters[0].position, place);
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    assert!(changes(&events).contains(&(0, place, AnchorChange::Consumed(spell("stepthrough")))));
    // No Tear: forward (−Z) its distance.
    let forward = effects("stepthrough")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Teleport { distance_mm, .. } => Some(*distance_mm as i32),
            _ => None,
        })
        .unwrap();
    arena.fighters[0].position = AT;
    arena.fighters[0].facing = 0;
    cast(&mut arena, 0, "stepthrough", 0);
    let at = arena.fighters[0].position;
    assert!(at.x.abs() <= 5 && (at.z + forward).abs() <= 5, "{at:?}");
}

/// Frictionless: breaks roots and slows, ignores new ones and quickens.
#[test]
fn frictionless_breaks_roots_and_slows_ignores_new_ones_and_quickens() {
    assert!(percent_of("frictionless", movement) > 0);
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -1_500);
    cast(&mut arena, 1, "test_sweep", 0);
    assert!(holds(&arena, 0, "test_sweep"));
    cast(&mut arena, 0, "frictionless", 0);
    assert!(!holds(&arena, 0, "test_sweep"));
    // A new slow is ignored.
    let events = try_cast(&mut arena, 1, "test_sweep", 0);
    assert!(!holds(&arena, 0, "test_sweep"), "{events:?}");
    assert!(holds(&arena, 0, "frictionless"));
}

// ---- Utility ---------------------------------------------------------------

/// Pare Away: takes a Magic shield, for Flux.
#[test]
fn pare_away_takes_a_magic_shield() {
    let mut arena = duel(1);
    cast(&mut arena, 1, "test_ward", 1);
    let events = cast(&mut arena, 0, "pare_away", 1);
    let taken: Vec<(usize, SpellId)> = events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Dispelled { target, aura, .. } => Some((target, aura)),
            _ => None,
        })
        .collect();
    assert_eq!(taken, [(1, spell("test_ward"))]);
    assert_eq!(flux(&arena), 0);
}

/// Pare Away without a shield: one Magic buff, never one no purge takes
/// (the Gladiator's Grit, undispellable), however the draw falls.
#[test]
fn pare_away_takes_a_magic_buff_and_leaves_the_rest() {
    for seed in 0..8u64 {
        let mut arena = duel(1);
        arena.set_seed(seed);
        for key in ["grit", "warp_mantle"] {
            arena.fighters[1].auras.apply(Aura {
                spell: spell(key),
                effect: 0,
                caster: 1,
                remaining_ticks: 150,
                amount: 0,
            });
        }
        let events = cast(&mut arena, 0, "pare_away", 1);
        let taken: Vec<SpellId> = events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::Dispelled { aura, .. } => Some(aura),
                _ => None,
            })
            .collect();
        assert_eq!(taken, [spell("warp_mantle")], "seed {seed}");
        assert!(holds(&arena, 1, "grit"));
    }
}

/// Crossing Seam: swaps places with an ally and lowers its damage taken.
#[test]
fn crossing_seam_swaps_with_an_ally_and_guards_it() {
    assert!(percent_of("crossing_seam", damage_taken) < 0);
    let mut arena = duel(2);
    let (mine, theirs) = (arena.fighters[0].position, arena.fighters[2].position);
    cast(&mut arena, 0, "crossing_seam", 2);
    assert_eq!(arena.fighters[0].position, theirs);
    assert_eq!(arena.fighters[2].position, mine);
    assert!(holds(&arena, 2, "crossing_seam"));
    assert_eq!(
        spell("crossing_seam").spell().target,
        SpellTarget::FriendlyNotSelf
    );
}

/// Bent Haven: allies inside take less damage and enemies inside are
/// slowed, 3 of each at a time (a cap a side, proposed).
#[test]
fn bent_haven_guards_three_allies_and_slows_three_enemies_at_once() {
    let area = spell("bent_haven").spell().area.clone().unwrap();
    assert_eq!(area.max_targets, 3);
    assert!(area.zone.as_ref().is_some_and(|zone| zone.per_side));
    assert!(percent_of("bent_haven", damage_taken) < 0);
    assert!(percent_of("bent_haven", movement) < 0);
    let mut arena = duel(3);
    // All six inside: one cap for everyone would leave three out.
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = near(600 * actor as i32 - 1_500, -1_000);
    }
    cast_at(&mut arena, 0, "bent_haven", near(0, -1_000));
    idle(&mut arena, 2);
    let inside: Vec<usize> = (0..6)
        .filter(|&unit| holds(&arena, unit, "bent_haven"))
        .collect();
    assert_eq!(inside, [0, 1, 2, 3, 4, 5]);
    // A fourth enemy (a summon) inside too: three of the four enemies at
    // most, every ally still.
    let mut arena = duel(3);
    let raised = cast(&mut arena, 1, "test_raise", 1)
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .expect("a summon");
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = near(500 * actor as i32 - 1_500, -1_000);
    }
    cast_at(&mut arena, 0, "bent_haven", near(0, -1_000));
    idle(&mut arena, 2);
    let held = |side: usize| {
        (0..arena.fighters.len())
            .filter(|&unit| {
                let enemy = unit % 2 == 1 || unit == raised;
                (if side == 0 { !enemy } else { enemy }) && holds(&arena, unit, "bent_haven")
            })
            .count()
    };
    assert_eq!((held(0), held(1)), (3, 3));
}

/// A cap a side with `FirstIn` slots: those already holding keep theirs,
/// each side's free slots go to its first others, and one side's newcomers
/// never take the other's; one cap for all without the split.
#[test]
fn a_cap_a_side_keeps_first_in_slots_on_each_side() {
    use crate::zones::SlotOrder;
    let ally = |unit: usize| unit.is_multiple_of(2);
    // Allies 0, 2, 4, 6 and enemies 1, 3, 5, 7 inside, nearest first as
    // listed; 4 and 3 held a slot before.
    let inside = [6, 7, 0, 1, 2, 4, 5, 3];
    let held = |unit: usize| unit == 4 || unit == 3;
    let mut picked = super::zone_step::pick_holders(SlotOrder::FirstIn, &inside, 2, held, ally);
    picked.sort_unstable();
    assert_eq!(picked, [3, 4, 6, 7]);
    let mut nearest = super::zone_step::pick_holders(SlotOrder::Nearest, &inside, 2, held, ally);
    nearest.sort_unstable();
    assert_eq!(nearest, [0, 1, 6, 7]);
    let one_cap = super::zone_step::pick_holders(SlotOrder::FirstIn, &inside, 2, held, |_| false);
    assert_eq!(one_cap, [4, 3]);
}

/// A restored Bent Haven may not hold more than its cap of one side, even
/// within its total of twice the cap: four enemies (a summon the fourth)
/// are refused, three of them with three allies are not.
#[test]
fn a_restored_zone_holds_at_most_its_cap_a_side() {
    let mut arena = duel(3);
    let raised = cast(&mut arena, 1, "test_raise", 1)
        .iter()
        .find_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .expect("a summon");
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = near(500 * actor as i32 - 1_500, -1_000);
    }
    cast_at(&mut arena, 0, "bent_haven", near(0, -1_000));
    idle(&mut arena, 2);
    let layout = arena.layout().clone();
    let mut fighters = arena.fighters().to_vec();
    assert_eq!(fighters[0].areas[0].holders.count_ones(), 6);
    assert!(Arena::restore(layout.clone(), arena.tick(), fighters.clone(), None).is_some());
    fighters[0].areas[0].holders = (1 << 1) | (1 << 3) | (1 << 5) | (1 << raised);
    assert!(Arena::restore(layout, arena.tick(), fighters, None).is_none());
}

// ---- Burst -----------------------------------------------------------------

/// Seamrend: more Arcane damage (not Fold Shut's), Flux costs halved,
/// Score the Air's cooldown shortened and one more Tear held.
#[test]
fn seamrend_raises_arcane_damage_not_fold_shuts_halves_costs_and_holds_a_third_tear() {
    let raised = percent_of("seamrend", damage_done);
    assert!(raised > 0);
    let mut arena = duel(1);
    cast(&mut arena, 0, "seamrend", 0);
    let events = cast_through(&mut arena, 0, "riftcaller_rift_bolt", 1);
    assert_eq!(
        hits(&events, "riftcaller_rift_bolt"),
        [(0, 1, scaled(damage("riftcaller_rift_bolt"), raised))]
    );
    // Fold Shut is left alone.
    arena.fighters[1].health = at_percent(&arena, 1, fold_below()) - 1;
    set_flux(&mut arena, 100);
    let before = flux(&arena);
    let events = cast_through(&mut arena, 0, "fold_shut", 1);
    assert_eq!(hits(&events, "fold_shut"), [(0, 1, damage("fold_shut"))]);
    // Half the Flux.
    assert_eq!(before - flux(&arena), cost("fold_shut") / 2);
    // A third Tear.
    assert_eq!(tear().kit().cap_with(&arena.fighters[0].auras), 3);
    for n in 0..3 {
        score(&mut arena, near(3_000 * n, 5_000));
    }
    assert_eq!(arena.fighters[0].anchors.len(), 3);
    assert!(
        arena.fighters[0].cooldown_remaining(spell("score_the_air"))
            < spell("score_the_air").spell().cooldown_ticks
    );
}

/// Brimming: from 80 Flux, Sundering Lance and Seam Collapse hit harder
/// (Fold Shut does not) and the Riftcaller takes a little Arcane damage a
/// second that never kills.
#[test]
fn brimming_raises_the_spenders_and_burns_without_killing() {
    let amount = effects("brimming")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::ModifyAbilities { modify, .. } => Some(modify.amount_percent),
            _ => None,
        })
        .unwrap();
    let mut arena = duel(1);
    set_flux(&mut arena, 100);
    idle(&mut arena, 1);
    assert!(holds(&arena, 0, "brimming"));
    let events = cast_through(&mut arena, 0, "sundering_lance", 1);
    assert_eq!(
        hits(&events, "sundering_lance"),
        [(0, 1, scaled(damage("sundering_lance"), amount))]
    );
    set_flux(&mut arena, 100);
    idle(&mut arena, 1);
    arena.fighters[1].health = at_percent(&arena, 1, fold_below()) - 1;
    let events = cast_through(&mut arena, 0, "fold_shut", 1);
    assert_eq!(hits(&events, "fold_shut"), [(0, 1, damage("fold_shut"))]);
    // Its burn: Arcane damage to itself each second, never below 1 health.
    set_flux(&mut arena, 100);
    let events = idle(&mut arena, 2 * TICKS_PER_SECOND as u32 + 1);
    assert!(!pulses(&events, "brimming").is_empty());
    assert!(
        pulses(&events, "brimming")
            .iter()
            .all(|&(by, to, _)| by == 0 && to == 0)
    );
    set_flux(&mut arena, 100);
    arena.fighters[0].health = 1;
    idle(&mut arena, 3 * TICKS_PER_SECOND as u32);
    assert_eq!(arena.fighters[0].health, 1);
    // Below 80: gone.
    set_flux(&mut arena, 0);
    idle(&mut arena, TICKS_PER_SECOND as u32 + 1);
    assert!(!holds(&arena, 0, "brimming"));
}

/// Seamrend and Brimming both raise one Sundering Lance: Brimming's 15%
/// on the ability, then Seamrend's 20% on the Arcane blow.
#[test]
fn seamrend_and_brimming_both_raise_one_lance() {
    let brim = effects("brimming")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::ModifyAbilities { modify, .. } => Some(modify.amount_percent),
            _ => None,
        })
        .unwrap();
    let rend = percent_of("seamrend", damage_done);
    let mut arena = duel(1);
    cast(&mut arena, 0, "seamrend", 0);
    set_flux(&mut arena, 100);
    idle(&mut arena, 1);
    assert!(holds(&arena, 0, "brimming") && holds(&arena, 0, "seamrend"));
    let events = cast_through(&mut arena, 0, "sundering_lance", 1);
    assert_eq!(
        hits(&events, "sundering_lance"),
        [(0, 1, scaled(scaled(damage("sundering_lance"), brim), rend))]
    );
}

/// Brimming's burn is the Riftcaller's own damage: Seamrend does not raise
/// it, and it neither breaks nor wears down the controls on it (the rule
/// for every unit, proposed).
#[test]
fn brimming_burns_the_same_in_seamrend_and_breaks_no_control() {
    let per_tick = effects("brimming")
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::DamageOverTime { total_damage, .. } => Some(*total_damage),
            _ => None,
        })
        .unwrap();
    let mut arena = duel(1);
    cast(&mut arena, 0, "seamrend", 0);
    arena.fighters[1].position = near(0, -1_500);
    cast(&mut arena, 1, "test_melee_sap", 0);
    assert!(
        arena.fighters[0]
            .auras
            .controls()
            .has(Control::Incapacitate)
    );
    set_flux(&mut arena, 100);
    let events = idle(&mut arena, 2 * TICKS_PER_SECOND as u32 + 1);
    let burns = pulses(&events, "brimming");
    assert!(!burns.is_empty());
    assert!(
        burns.iter().all(|&hit| hit == (0, 0, per_tick)),
        "{burns:?}"
    );
    assert!(
        arena.fighters[0]
            .auras
            .controls()
            .has(Control::Incapacitate)
    );
}

// ---- The kit ---------------------------------------------------------------

/// Every ability whose use the kit names (not the shared Break Free, not
/// Brimming's hidden ability).
fn every_ability() -> Vec<SpellId> {
    let shared: Vec<SpellId> = crate::data::CombatData::embedded().shared().collect();
    class_kit(RIFTCALLER)
        .spells
        .iter()
        .copied()
        .filter(|id| !shared.contains(id))
        .filter(|id| id.spell().spell_type != crate::spells::SpellType::Passive)
        .collect()
}

/// The kit's 22 abilities, no more.
#[test]
fn the_kit_holds_its_twenty_two_abilities() {
    assert_eq!(every_ability().len(), 22);
}

/// One interrupt locks only half the kit: an Arcane cast interrupted
/// leaves every Rift ability usable, and the other way round.
#[test]
fn an_interrupt_locks_only_arcane_or_rift() {
    use crate::schools::School;
    let school = |id: SpellId| id.spell().school;
    let arcane = Some(School::named("Arcane"));
    let rift = Some(School::named("Rift"));
    assert!(
        every_ability()
            .iter()
            .all(|&id| school(id) == arcane || school(id) == rift)
    );
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -1_500);
    cast(&mut arena, 0, "riftcaller_rift_bolt", 1);
    cast(&mut arena, 1, "quell", 0);
    arena.fighters[0].gcd_remaining = 0;
    assert_eq!(
        arena.can_cast(0, spell("riftcaller_rift_bolt"), Some(1)),
        Err(Rejection::Silenced)
    );
    arena.fighters[0].gcd_remaining = 0;
    assert_eq!(arena.can_cast(0, spell("stretched_mile"), Some(1)), Ok(()));
}

/// The damage-taken modifiers add up: Bent Haven, Warp Mantle and
/// Crossing Seam together lower damage taken by their sum (75% with the
/// proposed numbers), under the engine's limit. Crossing Seam guards only
/// another unit, so this needs two Riftcallers: one alone reaches 50% on
/// itself (Haven and Mantle) and 45% on an ally (Haven and Seam).
#[test]
fn damage_taken_modifiers_add_up() {
    let sum = percent_of("bent_haven", damage_taken)
        + percent_of("warp_mantle", damage_taken)
        + percent_of("crossing_seam", damage_taken);
    assert_eq!(sum, -75);
    let mut arena = duel(1);
    arena.fighters[1].position = near(0, -1_500);
    // The Haven at its feet and its Mantle; Crossing Seam's guard as an
    // ally's cast would leave it.
    cast_at(&mut arena, 0, "bent_haven", AT);
    cast(&mut arena, 0, "warp_mantle", 0);
    idle(&mut arena, 2);
    arena.fighters[0].auras.apply(Aura {
        spell: spell("crossing_seam"),
        effect: effects("crossing_seam")
            .iter()
            .position(|effect| damage_taken(effect).is_some())
            .unwrap() as u8,
        caster: 2,
        remaining_ticks: 60,
        amount: 0,
    });
    let pulse = spell("pulse")
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    let events = cast(&mut arena, 1, "pulse", 0);
    assert_eq!(taken(&events, 1, 0), [scaled(pulse, sum)]);
}

/// Every lasting effect of the kit is Magic, but Unravelled (a healing
/// reduction) and Interstice's own slow, which no dispel takes.
#[test]
fn lasting_effects_are_magic_but_unravelled_and_the_interstice_slow() {
    use crate::dispel::DispelType;
    for id in every_ability() {
        let def = id.spell();
        for (n, effect) in def.effects.iter().enumerate() {
            let lasts = matches!(
                effect,
                SpellEffect::MovementSpeed { .. }
                    | SpellEffect::DamageDone { .. }
                    | SpellEffect::DamageTaken { .. }
                    | SpellEffect::HealingTaken { .. }
                    | SpellEffect::CrowdControl { .. }
                    | SpellEffect::Immunity { .. }
                    | SpellEffect::HealOverTime { .. }
                    | SpellEffect::ModifyAbilities { .. }
            );
            if !lasts {
                continue;
            }
            let dispel = def.dispels[n].expect("a lasting effect has a type");
            let wanted = match (def.name, effect) {
                (_, SpellEffect::HealingTaken { .. }) => DispelType::Undispellable,
                ("Interstice", SpellEffect::MovementSpeed { .. }) => DispelType::Undispellable,
                _ => DispelType::Magic,
            };
            assert_eq!(dispel, wanted, "{}", def.name);
        }
    }
}
