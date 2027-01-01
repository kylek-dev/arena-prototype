//! Movement abilities in matches (ADR 0106): knockbacks and pulls as timed
//! moves stopped by walls and pillars, the Displacement diminishing
//! returns (half as far, then not at all), displacement immunity, charges,
//! leaps and dashes (untargetable in flight, roots), teleports (to a point,
//! forward, behind a target, an enemy to a point) and swaps; moves block
//! the unit's own walking and interrupt casts that need it still; command
//! order, restores and hashes mid-move. The melee fixture's movement
//! spells are the subjects; distances come from the data, so retuning
//! keeps the tests true.

use super::*;
use crate::area::{behind, in_front};
use crate::data::CombatData;
use crate::diminishing::DrKind;
use crate::forced::{Pace, distance};
use crate::map::fixture;
use crate::spells::SpellTarget;

/// Faces +Z (looks along (0, 1)).
const SOUTH: u16 = HALF_TURN;
/// Faces +X (looks along (1, 0)).
const EAST: u16 = 0xC000;

/// A `team_size` match of the melee fixture, auto attacks off, everyone
/// standing at `spots` in actor order (the rest left at their spawns).
fn fixture_match(team_size: usize, spots: &[(i32, i32)]) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    for (fighter, &(x, z)) in arena.fighters.iter_mut().zip(spots) {
        fighter.position = Position { x, z };
        fighter.facing = 0;
    }
    arena
}

fn clear(arena: &mut Arena, actor: usize, spell: SpellId) {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
}

/// `actor` casts `spell` at `target` now, its GCD and cooldown cleared;
/// this tick's events (rejections included).
fn try_cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let spell = SpellId::named(spell);
    clear(arena, actor, spell);
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target: Some(target),
    }])
}

/// As [`try_cast`], refusing any rejection.
fn cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let events = try_cast(arena, actor, spell, target);
    assert!(!rejected(&events), "{events:?}");
    events
}

/// `actor` casts ground `spell` at `(x, z)`, refusing any rejection.
fn cast_at(arena: &mut Arena, actor: usize, spell: &str, (x, z): (i32, i32)) -> Vec<ArenaEvent> {
    let spell = SpellId::named(spell);
    clear(arena, actor, spell);
    let events = arena.step(&[ArenaCommand::CastAt {
        actor,
        spell,
        point: Position { x, z },
    }]);
    assert!(!rejected(&events), "{events:?}");
    events
}

fn rejected(events: &[ArenaEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, ArenaEvent::Rejected { .. }))
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

/// Steps until nobody is under a timed move (at most 3 s).
fn settle(arena: &mut Arena) -> Vec<ArenaEvent> {
    let mut events = Vec::new();
    for _ in 0..crate::forced::MAX_MOTION_TICKS + 1 {
        if arena
            .fighters
            .iter()
            .all(|fighter| fighter.motion.is_none())
        {
            break;
        }
        events.extend(arena.step(&[]));
    }
    assert!(
        arena
            .fighters
            .iter()
            .all(|fighter| fighter.motion.is_none())
    );
    events
}

fn at(arena: &Arena, actor: usize) -> (i32, i32) {
    let position = arena.fighters[actor].position;
    (position.x, position.z)
}

fn near(a: (i32, i32), b: (i32, i32), tolerance: i32) -> bool {
    (a.0 - b.0).abs() <= tolerance && (a.1 - b.1).abs() <= tolerance
}

fn displaced(events: &[ArenaEvent]) -> Vec<(usize, usize, Displacement, Position, Position)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Displaced {
                actor,
                target,
                kind,
                from,
                to,
                ..
            } => Some((actor, target, kind, from, to)),
            _ => None,
        })
        .collect()
}

fn resisted(events: &[ArenaEvent]) -> Vec<(usize, usize, Resisted)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::DisplacementResisted {
                actor,
                target,
                reason,
                ..
            } => Some((actor, target, reason)),
            _ => None,
        })
        .collect()
}

/// The data's distance of `spell`'s first effect (a knockback's or a
/// pull's `distance_mm`, a teleport's `offset_mm` or `distance_mm`).
fn reach(spell: &str) -> i32 {
    let leaves = SpellId::named(spell).spell().leaves();
    let value = leaves
        .iter()
        .find_map(|effect| match **effect {
            SpellEffect::Knockback { distance_mm, .. } | SpellEffect::Pull { distance_mm, .. } => {
                Some(distance_mm)
            }
            SpellEffect::TeleportTarget { offset_mm, .. } => Some(offset_mm),
            SpellEffect::Teleport {
                distance_mm,
                offset_mm,
                ..
            } => Some(distance_mm.max(offset_mm)),
            SpellEffect::SelfMove {
                goal: crate::forced::SelfGoal::Movement { distance_mm, .. },
                ..
            } => Some(distance_mm),
            _ => None,
        })
        .expect("a movement fixture");
    value as i32
}

fn stop(spell: &str) -> i32 {
    SpellId::named(spell)
        .spell()
        .leaves()
        .iter()
        .find_map(|effect| match **effect {
            SpellEffect::Pull { stop_mm, .. } => Some(stop_mm),
            SpellEffect::SelfMove {
                goal: crate::forced::SelfGoal::Target { stop_mm },
                ..
            } => Some(stop_mm),
            _ => None,
        })
        .expect("a pull or a charge") as i32
}

/// The Displacement step `n` (0-based) as a share of `full`, rounded up.
fn diminished(full: i32, n: usize) -> i32 {
    let steps = CombatData::embedded()
        .rules()
        .diminishing_returns
        .of(DrKind::Displacement)
        .0;
    let step = steps[n.min(steps.len() - 1)] as i64;
    (i64::from(full) * step).div_euclid(100) as i32 + i32::from((i64::from(full) * step) % 100 != 0)
}

#[test]
fn a_knockback_moves_its_distance_over_time_away_from_the_caster() {
    let push = reach("test_shove");
    let mut arena = fixture_match(1, &[(0, 0), (3_000, 0)]);
    let events = cast(&mut arena, 0, "test_shove", 0);
    assert_eq!(
        displaced(&events),
        [(
            0,
            1,
            Displacement::Knockback,
            Position { x: 3_000, z: 0 },
            Position {
                x: 3_000 + push,
                z: 0
            }
        )]
    );
    // A timed move, not a snap: it lands on the following ticks.
    assert_eq!(at(&arena, 1), (3_000, 0));
    let motion = arena.fighters[1].motion.expect("moving");
    arena.step(&[]);
    assert_eq!(at(&arena, 1).0, 3_000 + motion.step_mm as i32);
    settle(&mut arena);
    assert_eq!(at(&arena, 1), (3_000 + push, 0));
    // The caster's side is never pushed.
    assert_eq!(at(&arena, 0), (0, 0));
}

#[test]
fn walls_and_pillars_stop_every_kind_of_move() {
    let edge = 54_000 - BODY_RADIUS;
    // A knockback into the east wall.
    let mut arena = fixture_match(1, &[(47_000, 0), (50_000, 0)]);
    cast(&mut arena, 0, "test_shove", 0);
    settle(&mut arena);
    assert_eq!(at(&arena, 1), (edge, 0));
    // A knockback into a pillar (centre (21 m, 15 m)) stops at its face.
    let mut arena = fixture_match(1, &[(9_000, 15_000), (12_000, 15_000)]);
    cast(&mut arena, 0, "test_shove", 0);
    settle(&mut arena);
    let (x, _) = at(&arena, 1);
    assert!((12_000..16_500).contains(&x), "{x}");
    assert!(arena.layout().walkable(arena.fighters[1].position));
    // A pull toward a point inside a pillar's footprint stops at its face:
    // the caster stands south of the pillar (z 10.5–19.5 m) facing it.
    let mut arena = fixture_match(1, &[(21_000, 21_500), (21_000, 35_000)]);
    cast(&mut arena, 0, "test_haul", 1);
    settle(&mut arena);
    let (_, z) = at(&arena, 1);
    assert!((19_500..21_500).contains(&z), "{z}");
    assert!(arena.layout().walkable(arena.fighters[1].position));
    // A dash into the east wall.
    let mut arena = fixture_match(1, &[(48_000, 0), (0, 20_000)]);
    arena.fighters[0].facing = EAST;
    cast(&mut arena, 0, "test_ashen", 0);
    settle(&mut arena);
    assert_eq!(at(&arena, 0), (edge, 0));
    // A teleport forward into the wall lands inside the floor.
    let mut arena = fixture_match(1, &[(50_000, 0), (0, 20_000)]);
    arena.fighters[0].facing = EAST;
    cast(&mut arena, 0, "test_step", 0);
    assert_eq!(at(&arena, 0), (edge, 0));
    // Behind a target standing against the wall: as far as the wall lets.
    let mut arena = fixture_match(1, &[(40_000, 0), (53_000, 0)]);
    arena.fighters[1].facing = 0x4000; // looks along (-1, 0), its back to the wall
    cast(&mut arena, 0, "test_shadestep", 1);
    assert!(arena.layout().walkable(arena.fighters[0].position));
    assert!(at(&arena, 0).0 <= edge);
    // An enemy teleported to a point beyond the wall lands inside.
    let mut arena = fixture_match(1, &[(52_000, 0), (40_000, 5_000)]);
    arena.fighters[0].facing = EAST;
    cast(&mut arena, 0, "test_misplace", 1);
    assert_eq!(at(&arena, 1), (edge, 0));
}

#[test]
fn displacement_diminishes_by_half_then_refuses_and_its_window_resets() {
    let push = reach("test_shove");
    let mut arena = fixture_match(1, &[(0, 0), (2_000, 0)]);
    let mut expected_x = 2_000;
    for n in 0..2 {
        // Back in reach each time.
        arena.fighters[1].position = Position { x: 2_000, z: 0 };
        let events = cast(&mut arena, 0, "test_shove", 0);
        assert_eq!(displaced(&events).len(), 1, "{events:?}");
        settle(&mut arena);
        expected_x = 2_000 + diminished(push, n);
        assert_eq!(at(&arena, 1), (expected_x, 0));
        assert_eq!(
            arena.fighters[1]
                .diminishing
                .entry(DrKind::Displacement)
                .applications,
            n as u8 + 1
        );
    }
    assert!(expected_x < 2_000 + push);
    // The third is refused and moves nothing.
    arena.fighters[1].position = Position { x: 2_000, z: 0 };
    let events = cast(&mut arena, 0, "test_shove", 0);
    assert!(displaced(&events).is_empty());
    assert_eq!(resisted(&events), [(0, 1, Resisted::Diminished)]);
    settle(&mut arena);
    assert_eq!(at(&arena, 1), (2_000, 0));
    // A pull and an enemy teleport share the kind: refused as well.
    arena.fighters[0].facing = SOUTH;
    arena.fighters[1].position = Position { x: 0, z: 10_000 };
    let events = cast(&mut arena, 0, "test_haul", 1);
    assert_eq!(resisted(&events), [(0, 1, Resisted::Diminished)]);
    let events = cast(&mut arena, 0, "test_misplace", 1);
    assert_eq!(resisted(&events), [(0, 1, Resisted::Diminished)]);
    assert_eq!(at(&arena, 1), (0, 10_000));
    // After the window, a full one again.
    let window = crate::data::ticks(
        CombatData::embedded()
            .rules()
            .diminishing_returns
            .of(DrKind::Displacement)
            .1,
    );
    idle(&mut arena, window);
    arena.fighters[1].position = Position { x: 2_000, z: 0 };
    cast(&mut arena, 0, "test_shove", 0);
    settle(&mut arena);
    assert_eq!(at(&arena, 1), (2_000 + push, 0));
}

#[test]
fn a_diminished_enemy_teleport_lands_its_share_of_the_way() {
    let offset = reach("test_misplace");
    let mut arena = fixture_match(1, &[(0, 0), (0, 20_000)]);
    arena.fighters[0].facing = SOUTH;
    let events = cast(&mut arena, 0, "test_misplace", 1);
    assert_eq!(displaced(&events)[0].2, Displacement::Teleport);
    // Instant: there now.
    assert!(near(at(&arena, 1), (0, offset), 5), "{:?}", at(&arena, 1));
    // The second within the window: its share of the way from where it
    // stands.
    arena.fighters[1].position = Position { x: 0, z: 20_000 };
    cast(&mut arena, 0, "test_misplace", 1);
    let full = 20_000 - offset;
    let landed = 20_000 - diminished(full, 1);
    assert!(near(at(&arena, 1), (0, landed), 5), "{:?}", at(&arena, 1));
}

#[test]
fn displacement_immunity_refuses_enemy_moves_without_counting_them() {
    let mut arena = fixture_match(2, &[(0, 0), (2_000, 0), (0, 5_000), (2_000, 5_000)]);
    // Actor 3 shelters its ally 1.
    cast(&mut arena, 3, "test_hollow", 1);
    let events = cast(&mut arena, 0, "test_shove", 0);
    assert_eq!(resisted(&events), [(0, 1, Resisted::Immune)]);
    assert!(displaced(&events).iter().all(|moved| moved.1 != 1));
    settle(&mut arena);
    assert_eq!(at(&arena, 1), (2_000, 0));
    assert_eq!(
        arena.fighters[1]
            .diminishing
            .entry(DrKind::Displacement)
            .applications,
        0
    );
    // Its friends still move it: a friend's pull is no displacement.
    arena.fighters[3].facing = 0;
    let events = cast(&mut arena, 3, "test_rescue", 1);
    assert!(resisted(&events).is_empty());
    assert_eq!(displaced(&events).len(), 1);
    // Crowd control immunity refuses moves too.
    let mut arena = fixture_match(1, &[(0, 0), (2_000, 0)]);
    cast(&mut arena, 1, "test_seal", 1);
    let events = cast(&mut arena, 0, "test_shove", 0);
    assert_eq!(resisted(&events), [(0, 1, Resisted::Immune)]);
}

#[test]
fn a_pull_brings_the_target_to_its_point_through_a_root() {
    let stop_at = stop("test_haul");
    let mut arena = fixture_match(1, &[(0, 0), (0, 15_000)]);
    arena.fighters[0].facing = SOUTH;
    let events = cast(&mut arena, 0, "test_haul", 1);
    assert_eq!(displaced(&events)[0].2, Displacement::Pull);
    // Rooted from the cast; the root does not stop the forced move.
    assert!(arena.fighters[1].auras.controls().has(Control::Root));
    let ticks = match SpellId::named("test_haul").spell().effects[0] {
        SpellEffect::Pull {
            pace: Pace::Ticks(ticks),
            ..
        } => ticks,
        _ => panic!("a pull over a time"),
    };
    idle(&mut arena, ticks);
    assert!(near(at(&arena, 1), (0, stop_at), 3), "{:?}", at(&arena, 1));
    assert!(arena.fighters[1].motion.is_none());
}

#[test]
fn a_root_after_a_pull_lasts_its_full_time_from_the_landing() {
    let spell = SpellId::named("test_haul");
    let (ticks, root) = match spell.spell().effects[..] {
        [
            SpellEffect::Pull {
                pace: Pace::Ticks(ticks),
                ..
            },
            SpellEffect::CrowdControl {
                control: Control::Root,
                duration_ticks,
                after_move: true,
                ..
            },
        ] => (ticks, duration_ticks),
        _ => panic!("a timed pull, then a root from its landing"),
    };
    let root_left = |arena: &Arena| {
        arena.fighters[1]
            .auras
            .iter()
            .find(|aura| aura.spell == spell)
            .map(|aura| aura.remaining_ticks)
    };
    let mut arena = fixture_match(1, &[(0, 0), (0, 15_000)]);
    arena.fighters[0].facing = SOUTH;
    cast(&mut arena, 0, "test_haul", 1);
    // Rooted at once (a root does not stop the pull), for the pull's time
    // and then its own (less the tick of the cast, as every aura): a state
    // the rules hold, and the wire accepts.
    assert_eq!(root_left(&arena), Some(root + ticks - 1));
    assert!(arena.fighters[1].auras.is_valid(arena.fighters.len()));
    idle(&mut arena, ticks);
    // Landed: as much root left as a root cast on this tick would have.
    assert!(arena.fighters[1].motion.is_none());
    assert_eq!(root_left(&arena), Some(root - 1));
    // Then it holds as long as that root would: the full second.
    let mut held = 0;
    while arena.fighters[1].auras.controls().has(Control::Root) {
        idle(&mut arena, 1);
        held += 1;
        assert!(held <= root);
    }
    // A root cast plainly holds as many ticks past its time left after
    // the cast tick as this one held past its time left at the landing.
    let mut plain = fixture_match(1, &[(0, 0), (0, 15_000)]);
    cast(&mut plain, 0, "test_pin", 1);
    let pin = plain.fighters[1]
        .auras
        .iter()
        .find(|aura| aura.spell == SpellId::named("test_pin"))
        .map(|aura| aura.remaining_ticks)
        .unwrap();
    let mut plain_held = 0;
    while plain.fighters[1].auras.controls().has(Control::Root) {
        idle(&mut plain, 1);
        plain_held += 1;
    }
    assert_eq!(held - (root - 1), plain_held - pin);
    // A pull the target resists leaves the root its own time.
    let mut arena = fixture_match(1, &[(0, 0), (0, 15_000)]);
    arena.fighters[0].facing = SOUTH;
    cast(&mut arena, 1, "test_hollow", 1);
    cast(&mut arena, 0, "test_haul", 1);
    assert!(arena.fighters[1].motion.is_none());
    assert_eq!(root_left(&arena), Some(root - 1));
}

/// A root stops knockbacks and pulls, an enemy's or a friend's (the
/// user's decision, 2026-12-12): refused as `Rooted`, counting no
/// diminishing returns; teleports and swaps still move a rooted unit.
#[test]
fn a_root_refuses_knockbacks_and_pulls_but_not_teleports_or_swaps() {
    let mut arena = fixture_match(2, &[(0, 0), (2_000, 0), (0, 12_000), (30_000, 9_000)]);
    let rooted =
        |arena: &Arena, actor: usize| arena.fighters[actor].auras.controls().has(Control::Root);
    let dr = |arena: &Arena, actor: usize| {
        arena.fighters[actor]
            .diminishing
            .entry(DrKind::Displacement)
            .applications
    };
    cast(&mut arena, 2, "test_pin", 1);
    assert!(rooted(&arena, 1));
    // An enemy's knockback: refused, nothing moves, no DR.
    let events = cast(&mut arena, 0, "test_shove", 0);
    assert_eq!(resisted(&events), [(0, 1, Resisted::Rooted)]);
    assert!(displaced(&events).is_empty());
    assert!(arena.fighters[1].motion.is_none());
    assert_eq!(at(&arena, 1), (2_000, 0));
    assert_eq!(dr(&arena, 1), 0);
    // An enemy's pull: refused; the cast's own root (from the landing)
    // lands with its own time (halved here by root DR from the pin), never
    // held through a move, as when a pull is resisted.
    let haul = SpellId::named("test_haul");
    let root = match haul.spell().effects[1] {
        SpellEffect::CrowdControl {
            control: Control::Root,
            duration_ticks,
            ..
        } => duration_ticks,
        _ => panic!("the haul roots"),
    };
    let second_root = |full: u32| {
        let rules = CombatData::embedded().rules();
        let mut dr = crate::diminishing::Diminishing::EMPTY;
        dr.apply(DrKind::Root, full, rules);
        dr.apply(DrKind::Root, full, rules)
            .expect("a second root lands")
    };
    arena.fighters[0].facing = EAST;
    arena.fighters[1].position = Position { x: 12_000, z: 0 };
    let events = cast(&mut arena, 0, "test_haul", 1);
    assert_eq!(resisted(&events), [(0, 1, Resisted::Rooted)]);
    assert!(arena.fighters[1].motion.is_none());
    assert_eq!(at(&arena, 1), (12_000, 0));
    assert_eq!(dr(&arena, 1), 0);
    assert_eq!(
        arena.fighters[1]
            .auras
            .iter()
            .find(|aura| aura.spell == haul)
            .map(|aura| aura.remaining_ticks),
        Some(second_root(root) - 1)
    );
    // An enemy's teleport still moves it (and counts DR as before).
    let events = cast(&mut arena, 0, "test_misplace", 1);
    assert!(resisted(&events).is_empty());
    assert_eq!(displaced(&events).len(), 1);
    assert_eq!(displaced(&events)[0].2, Displacement::Teleport);
    assert_eq!(dr(&arena, 1), 1);
    // A friend's pull on a rooted friend is refused too; a swap is not.
    cast(&mut arena, 1, "test_pin", 2);
    assert!(rooted(&arena, 2));
    let events = cast(&mut arena, 0, "test_rescue", 2);
    assert_eq!(resisted(&events), [(0, 2, Resisted::Rooted)]);
    assert!(arena.fighters[2].motion.is_none());
    let events = cast(&mut arena, 0, "test_crossing", 2);
    assert!(resisted(&events).is_empty());
    assert_eq!(displaced(&events).len(), 2);
    assert_eq!(at(&arena, 2), (0, 0));
}

#[test]
fn a_friendly_pull_counts_no_diminishing_returns() {
    let stop_at = stop("test_rescue");
    let mut arena = fixture_match(2, &[(0, 0), (30_000, 0), (0, 12_000), (30_000, 9_000)]);
    for _ in 0..3 {
        arena.fighters[2].position = Position { x: 0, z: 12_000 };
        let events = cast(&mut arena, 0, "test_rescue", 2);
        assert_eq!(displaced(&events).len(), 1);
        settle(&mut arena);
        assert!(near(at(&arena, 2), (0, stop_at), 3), "{:?}", at(&arena, 2));
    }
    assert!(arena.fighters[2].diminishing.is_empty());
}

#[test]
fn a_ground_pull_draws_the_enemies_near_the_point_to_it() {
    let mut arena = fixture_match(2, &[(0, 0), (3_000, 10_000), (0, -5_000), (-4_000, 10_000)]);
    let events = cast_at(&mut arena, 0, "test_vortex", (0, 10_000));
    let moved: Vec<usize> = displaced(&events).iter().map(|moved| moved.1).collect();
    assert_eq!(moved, [1, 3]);
    settle(&mut arena);
    assert_eq!(at(&arena, 1), (0, 10_000));
    assert_eq!(at(&arena, 3), (0, 10_000));
    // The caster and its ally stay.
    assert_eq!(at(&arena, 0), (0, 0));
    assert_eq!(at(&arena, 2), (0, -5_000));
}

#[test]
fn a_charge_follows_its_target_and_a_root_refuses_it() {
    let stop_at = stop("test_rush");
    let mut arena = fixture_match(1, &[(0, 0), (0, 20_000)]);
    let events = cast(&mut arena, 0, "test_rush", 1);
    assert_eq!(displaced(&events)[0].2, Displacement::Charge);
    // The target walks east meanwhile; the charge follows.
    for _ in 0..crate::forced::MAX_MOTION_TICKS {
        if arena.fighters[0].motion.is_none() {
            break;
        }
        arena.step(&[ArenaCommand::Move {
            actor: 1,
            x: 1_000,
            z: 0,
        }]);
    }
    assert!(arena.fighters[0].motion.is_none());
    // Short of it by its stop, and the step the target walked after.
    let gap = distance(arena.fighters[0].position, arena.fighters[1].position) as i32;
    assert!(
        (stop_at..=stop_at + MOVE_PER_TICK + 5).contains(&gap),
        "{gap}"
    );
    // Rooted, it is refused.
    let mut arena = fixture_match(1, &[(0, 0), (0, 20_000)]);
    cast(&mut arena, 1, "test_pin", 0);
    assert!(arena.fighters[0].auras.controls().has(Control::Root));
    let events = try_cast(&mut arena, 0, "test_rush", 1);
    assert!(events.contains(&ArenaEvent::Rejected {
        actor: 0,
        reason: Rejection::Rooted
    }));
    // A charge whose target falls ends where it is.
    let mut arena = fixture_match(1, &[(0, 0), (0, 20_000)]);
    cast(&mut arena, 0, "test_rush", 1);
    arena.step(&[]);
    arena.fighters[1].health = 0;
    arena.fighters[1].auras.clear();
    arena.fighters[1].diminishing.clear();
    let before = at(&arena, 0);
    arena.step(&[]);
    assert!(arena.fighters[0].motion.is_none());
    assert_eq!(at(&arena, 0), before);
}

#[test]
fn a_minimum_range_refuses_targets_and_points_too_close() {
    let refused = |events: &[ArenaEvent]| {
        events.contains(&ArenaEvent::Rejected {
            actor: 0,
            reason: Rejection::TooClose,
        })
    };
    let rush = SpellId::named("test_rush");
    let vault = SpellId::named("test_vault");
    let min_rush = i32::from(rush.spell().min_range);
    let min_vault = i32::from(vault.spell().min_range);
    assert!(min_rush > 0 && min_vault > 0);
    // A target inside the minimum is refused; at the minimum it is not.
    let mut arena = fixture_match(1, &[(0, 0), (0, min_rush - 1)]);
    assert_eq!(arena.can_cast(0, rush, Some(1)), Err(Rejection::TooClose));
    assert!(refused(&try_cast(&mut arena, 0, "test_rush", 1)));
    assert!(arena.fighters[0].motion.is_none());
    let mut arena = fixture_match(1, &[(0, 0), (0, min_rush)]);
    cast(&mut arena, 0, "test_rush", 1);
    // A ground point too: the reticle reads `can_cast_at`.
    let arena = fixture_match(1, &[(0, 0), (30_000, 30_000)]);
    let near_point = Position {
        x: 0,
        z: min_vault - 1,
    };
    assert_eq!(
        arena.can_cast_at(0, vault, near_point),
        Err(Rejection::TooClose)
    );
    assert_eq!(
        arena.can_cast_at(0, vault, Position { x: 0, z: min_vault }),
        Ok(())
    );
    let mut arena = fixture_match(1, &[(0, 0), (30_000, 30_000)]);
    clear(&mut arena, 0, vault);
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: vault,
        point: near_point,
    }]);
    assert!(refused(&events));
    // Out of range still reads as out of range.
    assert_eq!(
        arena.can_cast_at(0, vault, Position { x: 0, z: 40_000 }),
        Err(Rejection::OutOfRange)
    );
}

#[test]
fn a_leap_lands_on_its_point_and_blocks_walking_on_the_way() {
    let mut arena = fixture_match(1, &[(0, 0), (30_000, 30_000)]);
    let events = cast_at(&mut arena, 0, "test_vault", (6_000, 8_000));
    assert_eq!(displaced(&events)[0].2, Displacement::Leap);
    // Walking input is ignored in flight: the path is the leap's alone.
    let mut twin = arena.clone();
    for _ in 0..30 {
        arena.step(&[ArenaCommand::Move {
            actor: 0,
            x: -1_000,
            z: 0,
        }]);
        twin.step(&[]);
        if twin.fighters[0].motion.is_none() {
            break;
        }
        assert_eq!(arena.fighters[0].position, twin.fighters[0].position);
    }
    settle(&mut twin);
    assert_eq!(at(&twin, 0), (6_000, 8_000));
    // A charge or leap is refused while a move still carries the caster.
    let mut arena = fixture_match(1, &[(0, 0), (30_000, 30_000)]);
    cast_at(&mut arena, 0, "test_vault", (0, 15_000));
    let spell = SpellId::named("test_vault");
    clear(&mut arena, 0, spell);
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell,
        point: Position { x: 0, z: -5_000 },
    }]);
    assert!(events.contains(&ArenaEvent::Rejected {
        actor: 0,
        reason: Rejection::Moving
    }));
}

#[test]
fn a_dash_goes_the_walking_way_untargetable_and_frees_roots() {
    let length = reach("test_ashen");
    // Standing still: along its facing (0 looks toward −Z).
    let mut arena = fixture_match(1, &[(0, 0), (3_000, 0)]);
    let events = cast(&mut arena, 0, "test_ashen", 0);
    assert_eq!(displaced(&events)[0].2, Displacement::Dash);
    // Untargetable in flight.
    let events = try_cast(&mut arena, 1, "pulse", 0);
    assert!(events.contains(&ArenaEvent::Rejected {
        actor: 1,
        reason: Rejection::Untargetable
    }));
    settle(&mut arena);
    assert!(near(at(&arena, 0), (0, -length), 3), "{:?}", at(&arena, 0));
    assert!(!arena.fighters[0].untargetable());
    // Walking east as it casts: east.
    let mut arena = fixture_match(1, &[(0, 0), (0, -30_000)]);
    let spell = SpellId::named("test_ashen");
    arena.step(&[
        ArenaCommand::Cast {
            actor: 0,
            spell,
            target: Some(0),
        },
        ArenaCommand::Move {
            actor: 0,
            x: 1_000,
            z: 0,
        },
    ]);
    settle(&mut arena);
    let walked = MOVE_PER_TICK;
    assert!(
        near(at(&arena, 0), (walked + length, 0), 3),
        "{:?}",
        at(&arena, 0)
    );
    // Usable while rooted, and it frees the root.
    let mut arena = fixture_match(1, &[(0, 0), (0, 10_000)]);
    cast(&mut arena, 1, "test_pin", 0);
    assert!(arena.fighters[0].auras.controls().has(Control::Root));
    cast(&mut arena, 0, "test_ashen", 0);
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    settle(&mut arena);
    assert!(at(&arena, 0).1 < -length / 2);
}

#[test]
fn teleports_land_at_once_on_open_floor() {
    // To a point.
    let mut arena = fixture_match(1, &[(0, 0), (30_000, 30_000)]);
    let events = cast_at(&mut arena, 0, "test_blink", (5_000, 7_000));
    assert_eq!(displaced(&events)[0].2, Displacement::Teleport);
    assert_eq!(at(&arena, 0), (5_000, 7_000));
    // Forward, and through a root.
    let forward = reach("test_step");
    let mut arena = fixture_match(1, &[(0, 0), (0, 10_000)]);
    cast(&mut arena, 1, "test_pin", 0);
    arena.fighters[0].facing = EAST;
    cast(&mut arena, 0, "test_step", 0);
    assert!(near(at(&arena, 0), (forward, 0), 3), "{:?}", at(&arena, 0));
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
}

#[test]
fn behind_the_target_facing_it() {
    let offset = reach("test_shadestep");
    // The target looks toward −Z (at the caster); behind it is +Z.
    let mut arena = fixture_match(1, &[(0, 0), (0, 10_000)]);
    arena.fighters[0].facing = 0x2000;
    cast(&mut arena, 0, "test_shadestep", 1);
    assert!(
        near(at(&arena, 0), (0, 10_000 + offset), 3),
        "{:?}",
        at(&arena, 0)
    );
    let (me, it) = (&arena.fighters[0], &arena.fighters[1]);
    assert!(behind(it.position, it.facing, me.position));
    assert!(in_front(me.position, me.facing, it.position));
    assert!(crate::area::in_arc(
        me.position,
        me.facing,
        it.position,
        0x0200
    ));
}

/// Every spell in the data that teleports or swaps anyone, with its class
/// and what is cast first, if anything. A new one is named here, or
/// `every_teleport_and_swap_leaves_whoever_it_moved_on_the_ground` fails.
const TELEPORTS: &[(Class, &str, Option<&str>)] = &[
    (Class::Nightblade, "shadeslip", None),
    (Class::Riftcaller, "misplace", Some("score_the_air")),
    (Class::Riftcaller, "stepthrough", Some("score_the_air")),
    (Class::Riftcaller, "stepthrough", None),
    (Class::Riftcaller, "crossing_seam", None),
    (Class::Wildkeeper, "sink_to_the_roots", None),
    (Class::Wildkeeper, "trade_ground", None),
    (Class::Bloodbinder, "threadwalk", Some("kinbond")),
    (Class::TestMelee, "test_blink", None),
    (Class::TestMelee, "test_step", Some("test_score")),
    (Class::TestMelee, "test_step", None),
    (Class::TestMelee, "test_shadestep", None),
    (Class::TestMelee, "test_misplace", None),
    (Class::TestMelee, "test_crossing", None),
    (Class::TestMelee, "test_trade", Some("test_call_hound")),
    (Class::TestMelee, "test_rise", Some("test_call_hound")),
    (Class::TestMelee, "test_threadwalk", Some("test_kinbond")),
    (Class::TestMelee, "test_rally", Some("test_call_hound")),
    (Class::TestMelee, "test_rift", Some("test_score")),
];

/// Unit 0, of `class`, casts `key` at whoever or wherever it is for: its
/// enemy (1), its ally (2), itself, or the open floor ahead.
fn cast_where_it_goes(arena: &mut Arena, key: &str) -> Vec<ArenaEvent> {
    let spell = SpellId::named(key);
    let full: Vec<u32> = arena.fighters[0]
        .class_kit()
        .resources
        .iter()
        .map(|resource| resource.max)
        .collect();
    for (value, max) in arena.fighters[0]
        .resources
        .as_mut_slice()
        .iter_mut()
        .zip(full)
    {
        *value = max;
    }
    match spell.spell().target {
        SpellTarget::Ground => cast_at(arena, 0, key, (40_000, 0)),
        SpellTarget::Enemy | SpellTarget::EnemyOrFriendlyNotSelf => cast(arena, 0, key, 1),
        SpellTarget::SelfTarget => cast(arena, 0, key, 0),
        _ => cast(arena, 0, key, 2),
    }
}

/// The user, 2026-12-18: "Teleports drop you mid air, you should stay on
/// the ground, like we fixed for shadeslip." With everyone in mid-jump,
/// whoever a teleport or a swap moves, caster, target, ally or companion,
/// stands on the floor where it lands: no height, no rise or fall, no
/// momentum, free to jump on the next tick. Whoever it leaves alone jumps on.
#[test]
fn every_teleport_and_swap_leaves_whoever_it_moved_on_the_ground() {
    for class in Class::ALL {
        for &spell in &class_kit(class).spells {
            let moves = spell.spell().leaves().iter().any(|effect| {
                matches!(
                    effect,
                    SpellEffect::Teleport { .. }
                        | SpellEffect::TeleportTarget { .. }
                        | SpellEffect::Swap { .. }
                )
            });
            assert!(
                !moves || TELEPORTS.iter().any(|(_, key, _)| spell.key() == *key),
                "{} is not tested here",
                spell.key()
            );
        }
    }
    for &(class, key, first) in TELEPORTS {
        let mut classes = [Class::TestMelee; 4];
        classes[0] = class;
        let mut arena = Arena::seated(fixture(), &classes).unwrap();
        arena.set_auto_attacks(false);
        for (actor, (x, z)) in [(45_000, 0), (45_000, 9_000), (48_000, -6_000), (30_000, 0)]
            .into_iter()
            .enumerate()
        {
            arena.fighters[actor].position = Position { x, z };
            arena.fighters[actor].facing = 0;
        }
        for unit in 4..arena.fighters.len() {
            arena.fighters[unit].position = Position {
                x: 42_000,
                z: -3_000,
            };
        }
        if let Some(first) = first {
            cast_where_it_goes(&mut arena, first);
        }
        let (mut moved, mut landings) = (Vec::new(), 0);
        // Up to a proc's end (Sink to the Roots, Test Rally).
        for tick in 0..(11 * crate::TICKS_PER_SECOND) {
            for fighter in &mut arena.fighters {
                fighter.height = 1_000;
                fighter.vertical_velocity = 60;
                fighter.momentum = Position { x: 50, z: 0 };
            }
            let events = if tick == 0 {
                cast_where_it_goes(&mut arena, key)
            } else {
                arena.step(&[])
            };
            moved.clear();
            moved.extend(events.iter().filter_map(|event| match *event {
                ArenaEvent::Displaced {
                    target,
                    kind: Displacement::Teleport,
                    ..
                } => Some(target),
                _ => None,
            }));
            if !moved.is_empty() {
                landings += 1;
                break;
            }
        }
        assert_eq!(landings, 1, "{key} moved nobody");
        let swap = SpellId::named(key)
            .spell()
            .leaves()
            .iter()
            .any(|effect| matches!(effect, SpellEffect::Swap { .. }));
        assert_eq!(moved.len(), if swap { 2 } else { 1 }, "{key}");
        for (actor, fighter) in arena.fighters.iter().enumerate() {
            if moved.contains(&actor) {
                assert_eq!(fighter.height, 0, "{key}: unit {actor} hangs in the air");
                assert_eq!(fighter.vertical_velocity, 0, "{key}: unit {actor}");
                assert_eq!(fighter.momentum, Position { x: 0, z: 0 }, "{key}");
                assert!(!fighter.motion().airborne());
            } else {
                assert!(fighter.height > 1_000, "{key}: unit {actor} jumps on");
            }
        }
        let jumps: Vec<ArenaCommand> = moved
            .iter()
            .filter(|&&actor| arena.fighters[actor].unit.is_none())
            .map(|&actor| ArenaCommand::Jump { actor })
            .collect();
        let events = arena.step(&jumps);
        // (A unit the spell also roots may still jump on the spot.)
        for jump in &jumps {
            let ArenaCommand::Jump { actor } = *jump else {
                unreachable!()
            };
            assert!(
                events.contains(&ArenaEvent::Jumped { actor }),
                "{key}: {events:?}"
            );
        }
    }
}

/// A jump pressed on the teleport's own tick, from the ground, is kept
/// (ADR 0106): whoever was moved rises from its landing, as a jump from
/// there would, and lands again; nobody appears in the air. For the
/// caster, a moved target and both units of a swap.
#[test]
fn a_jump_pressed_with_a_teleport_from_the_ground_rises_from_the_landing() {
    use crate::arena::{GRAVITY, JUMP_SPEED};
    for (key, target, moved) in [
        ("test_step", 0, &[0][..]),
        ("test_misplace", 1, &[1]),
        ("test_crossing", 2, &[0, 2]),
    ] {
        let spots = [(45_000, 0), (45_000, 9_000), (48_000, -6_000), (30_000, 0)];
        let land = |jump: bool| {
            let mut arena = fixture_match(2, &spots);
            let spell = SpellId::named(key);
            clear(&mut arena, 0, spell);
            let mut commands = vec![ArenaCommand::Cast {
                actor: 0,
                spell,
                target: Some(target),
            }];
            if jump {
                commands.extend(moved.iter().map(|&actor| ArenaCommand::Jump { actor }));
            }
            let events = arena.step(&commands);
            assert!(!rejected(&events), "{key}: {events:?}");
            assert_eq!(displaced(&events).len(), moved.len(), "{key}");
            for &actor in moved {
                assert_eq!(events.contains(&ArenaEvent::Jumped { actor }), jump);
            }
            arena
        };
        let (still, mut arena) = (land(false), land(true));
        for &actor in moved {
            let (stood, jumped) = (&still.fighters[actor], &arena.fighters[actor]);
            assert_eq!((stood.height, stood.vertical_velocity), (0, 0), "{key}");
            assert_eq!(jumped.position, stood.position, "{key}: the same landing");
            assert_eq!(
                (jumped.height, jumped.vertical_velocity),
                (JUMP_SPEED, JUMP_SPEED - GRAVITY),
                "{key}: the first tick of a jump from the floor there"
            );
        }
        idle(&mut arena, 60);
        for &actor in moved {
            assert_eq!(arena.fighters[actor].height, 0, "{key}");
            assert_eq!(
                arena.fighters[actor].position, still.fighters[actor].position,
                "{key}: straight up and down"
            );
        }
    }
}

/// A second teleport of an enemy within the diminishing window lands it
/// part of the way (ADR 0106), on the ground there too; the third, which
/// does not move it, leaves its jump alone.
#[test]
fn a_diminished_teleport_lands_on_the_ground_and_a_refused_one_changes_nothing() {
    let (mut arena, _) = misplaced_once();
    let fly = |arena: &mut Arena| {
        let fighter = &mut arena.fighters[1];
        fighter.position = Position { x: 0, z: 20_000 };
        fighter.height = 1_000;
        fighter.vertical_velocity = 60;
    };
    fly(&mut arena);
    cast(&mut arena, 0, "test_misplace", 1);
    assert_ne!(at(&arena, 1), (0, 20_000));
    assert_eq!(arena.fighters[1].height, 0);
    assert_eq!(arena.fighters[1].vertical_velocity, 0);
    fly(&mut arena);
    cast(&mut arena, 0, "test_misplace", 1);
    assert_eq!(at(&arena, 1), (0, 20_000));
    assert!(arena.fighters[1].height > 1_000);
}

#[test]
fn behind_a_target_with_its_back_to_a_wall_lands_beside_it_never_on_it() {
    let offset = reach("test_shadestep");
    // The target looks toward −Z with the north wall just behind it (away
    // from the north room, which opens at x = 0).
    let wall = 42_000 - BODY_RADIUS;
    let target = (30_000, wall - 300);
    let mut arena = fixture_match(1, &[(30_000, 30_000), target]);
    cast(&mut arena, 0, "test_shadestep", 1);
    let (me, it) = (&arena.fighters[0], &arena.fighters[1]);
    let gap = distance(me.position, it.position) as i32;
    assert!(gap >= 2 * BODY_RADIUS, "overlapping: {gap}");
    assert!(
        near(at(&arena, 0), (30_000 - offset, target.1), 3)
            || near(at(&arena, 0), (30_000 + offset, target.1), 3),
        "{:?}",
        at(&arena, 0)
    );
    assert!(arena.layout.walkable(me.position));
    // Still facing the target.
    assert!(crate::area::in_arc(
        me.position,
        me.facing,
        it.position,
        0x0200
    ));
}

#[test]
fn two_sided_spells_take_an_enemy_or_a_friend() {
    let mut arena = fixture_match(2, &[(0, 0), (0, 12_000), (-10_000, 0), (30_000, 30_000)]);
    // Behind a friend, facing it: no diminishing returns, nothing hostile.
    cast(&mut arena, 0, "test_shadestep", 2);
    let (me, friend) = (&arena.fighters[0], &arena.fighters[2]);
    assert!(behind(friend.position, friend.facing, me.position));
    assert!(arena.fighters.iter().all(|f| f.diminishing.is_empty()));
    // Behind an enemy too.
    cast(&mut arena, 0, "test_shadestep", 1);
    let (me, enemy) = (&arena.fighters[0], &arena.fighters[1]);
    assert!(behind(enemy.position, enemy.facing, me.position));
    // Never oneself.
    let events = try_cast(&mut arena, 0, "test_shadestep", 0);
    assert!(events.contains(&ArenaEvent::Rejected {
        actor: 0,
        reason: Rejection::InvalidTarget
    }));
    // A charge either way: to the friend, then to the enemy.
    let stop_at = stop("test_chainvault");
    for target in [2, 1] {
        let mut arena = fixture_match(2, &[(0, 0), (0, 15_000), (-15_000, 0), (30_000, 30_000)]);
        let events = cast(&mut arena, 0, "test_chainvault", target);
        assert_eq!(displaced(&events)[0].2, Displacement::Charge);
        settle(&mut arena);
        let gap = distance(arena.fighters[0].position, arena.fighters[target].position) as i32;
        assert!(
            (stop_at - 5..=stop_at + 5).contains(&gap),
            "{target}: {gap}"
        );
    }
    // Hostile at an enemy only (ADR 0104's ends-on-hostile immunities).
    let spell = SpellId::named("test_chainvault").spell();
    assert!(spell.is_hostile_at(true));
    assert!(!spell.is_hostile_at(false));
    assert!(!spell.is_hostile());
}

/// A thin block (blocks hide nothing from sight) from `(x0, z0)` to
/// `(x1, z1)` on the arena's floor.
fn add_block(arena: &mut Arena, (x0, z0): (i32, i32), (x1, z1): (i32, i32)) {
    arena
        .layout
        .blocks
        .push(crate::map::Block::tall(crate::map::Rect {
            min: Position { x: x0, z: z0 },
            max: Position { x: x1, z: z1 },
        }));
}

/// Unit 0 (facing +Z) teleports unit 1 from (0, 20 m) to the point in
/// front of it, puts it back, and returns where the diminished second one
/// aims: its share of the way.
fn misplaced_once() -> (Arena, i32) {
    let offset = reach("test_misplace");
    let mut arena = fixture_match(1, &[(0, 0), (0, 20_000)]);
    arena.fighters[0].facing = SOUTH;
    cast(&mut arena, 0, "test_misplace", 1);
    assert!(near(at(&arena, 1), (0, offset), 5));
    arena.fighters[1].position = Position { x: 0, z: 20_000 };
    (arena, 20_000 - diminished(20_000 - offset, 1))
}

#[test]
fn a_diminished_teleport_never_lands_inside_walls_around_its_share() {
    // The share is open floor inside a closed box: walked to from either
    // end, the landing stops at the box's outside face (from the start,
    // on a tie), as a building's wall would stop it.
    let (mut arena, share) = misplaced_once();
    let (south, north) = (share - 2_500, share + 2_500);
    add_block(&mut arena, (-3_000, south), (3_000, south + 650));
    add_block(&mut arena, (-3_000, north - 650), (3_000, north));
    add_block(&mut arena, (-3_000, south), (-2_350, north));
    add_block(&mut arena, (2_350, south), (3_000, north));
    assert!(arena.layout.walkable(Position { x: 0, z: share }));
    cast(&mut arena, 0, "test_misplace", 1);
    let landed = at(&arena, 1);
    assert!(near(landed, (0, north + BODY_RADIUS), 5), "{landed:?}");
}

#[test]
fn a_diminished_teleport_still_diminishes_when_its_full_landing_is_boxed_in() {
    // A block just past the full landing cuts the way back at once; the
    // share is still reached, walked from the start.
    let (mut arena, share) = misplaced_once();
    let offset = reach("test_misplace");
    add_block(&mut arena, (-3_000, offset + 500), (3_000, offset + 1_150));
    cast(&mut arena, 0, "test_misplace", 1);
    let landed = at(&arena, 1);
    assert!(near(landed, (0, share), 5), "{landed:?}");
}

#[test]
fn a_training_enemy_is_never_displaced_and_nothing_says_it_was() {
    let mut world = Arena::hub();
    let player = world.join().unwrap();
    let dummy = (0..world.slots().len())
        .find(|&slot| world.slots()[slot].occupant == Occupant::TrainingEnemy)
        .unwrap();
    let post = world.fighters[dummy].position;
    let spot = [(0, 6_000), (0, -6_000), (6_000, 0), (-6_000, 0)]
        .into_iter()
        .map(|(x, z)| Position {
            x: post.x + x,
            z: post.z + z,
        })
        .find(|&spot| world.layout.walkable(spot) && world.layout.line_of_sight(spot, post))
        .expect("open floor near the post");
    world.fighters[player] = Combatant::of_class(Class::TestMelee, spot, 0);
    for spell in ["test_haul", "test_misplace"] {
        let events = try_cast(&mut world, player, spell, dummy);
        assert!(displaced(&events).is_empty(), "{spell}: {events:?}");
        assert!(resisted(&events).is_empty(), "{spell}");
        assert_eq!(world.fighters[dummy].position, post, "{spell}");
        assert!(world.fighters[dummy].motion.is_none());
    }
}

#[test]
fn a_swap_trades_places() {
    let mut arena = fixture_match(2, &[(0, 0), (30_000, 0), (8_000, 3_000), (30_000, 5_000)]);
    let events = cast(&mut arena, 0, "test_crossing", 2);
    assert_eq!(displaced(&events).len(), 2);
    assert_eq!(at(&arena, 0), (8_000, 3_000));
    assert_eq!(at(&arena, 2), (0, 0));
}

#[test]
fn a_forced_move_interrupts_a_cast_that_needs_stillness() {
    let mut arena = fixture_match(1, &[(0, 0), (3_000, 0)]);
    cast(&mut arena, 1, "rift_bolt", 0);
    assert!(arena.fighters[1].active_cast.is_some());
    cast(&mut arena, 0, "test_shove", 0);
    let events = arena.step(&[]);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::CastInterrupted {
            actor: 1,
            reason: InterruptReason::Moved,
            ..
        }
    )));
}

#[test]
fn moves_never_depend_on_command_order() {
    let setup = || {
        let mut arena = fixture_match(2, &[(0, 0), (2_500, 0), (5_000, 0), (0, 10_000)]);
        arena.fighters[2].facing = 0x4000;
        arena
    };
    let shove = SpellId::named("test_shove");
    let haul = SpellId::named("test_haul");
    let commands = [
        ArenaCommand::Cast {
            actor: 0,
            spell: shove,
            target: Some(0),
        },
        ArenaCommand::Cast {
            actor: 2,
            spell: haul,
            target: Some(1),
        },
        ArenaCommand::Cast {
            actor: 1,
            spell: SpellId::named("test_misplace"),
            target: Some(0),
        },
    ];
    let mut forward = setup();
    let mut backward = setup();
    let mut reversed = commands;
    reversed.reverse();
    let a = forward.step(&commands);
    let b = backward.step(&reversed);
    assert_eq!(a, b);
    for _ in 0..40 {
        assert_eq!(forward.step(&[]), backward.step(&[]));
        assert_eq!(forward.state_hash(), backward.state_hash());
    }
}

#[test]
fn a_restore_mid_move_continues_exactly_and_the_move_is_hashed() {
    let mut arena = fixture_match(1, &[(0, 0), (3_000, 0)]);
    cast(&mut arena, 0, "test_shove", 0);
    arena.step(&[]);
    assert!(arena.fighters[1].motion.is_some());
    let mut restored =
        Arena::restore(fixture(), arena.tick(), arena.fighters.clone(), None).unwrap();
    restored.set_auto_attacks(false);
    assert_eq!(restored.state_hash(), arena.state_hash());
    for _ in 0..30 {
        let events = arena.step(&[]);
        assert_eq!(restored.step(&[]), events);
        assert_eq!(restored.state_hash(), arena.state_hash());
    }
    // An invalid move is refused by a restore.
    let mut fighters = arena.fighters.clone();
    fighters[0].motion = Some(ForcedMotion {
        kind: Displacement::Knockback,
        spell: SpellId::named("test_shove"),
        goal: MotionGoal::Unit {
            actor: 1,
            stop_mm: 0,
        },
        step_mm: 100,
        remaining_ticks: 3,
        untargetable: false,
    });
    assert!(Arena::restore(fixture(), arena.tick(), fighters.clone(), None).is_none());
    fighters[0].motion = Some(ForcedMotion {
        kind: Displacement::Charge,
        spell: SpellId::named("test_rush"),
        goal: MotionGoal::Unit {
            actor: 1,
            stop_mm: 0,
        },
        step_mm: crate::forced::MAX_MOTION_STEP_MM + 1,
        remaining_ticks: 3,
        untargetable: false,
    });
    assert!(Arena::restore(fixture(), arena.tick(), fighters, None).is_none());
}

#[test]
fn every_movement_fixture_belongs_to_the_melee_fixture_only() {
    let kit = class_kit(Class::TestMelee);
    for id in [
        "test_shove",
        "test_haul",
        "test_rescue",
        "test_vortex",
        "test_rush",
        "test_vault",
        "test_ashen",
        "test_blink",
        "test_step",
        "test_shadestep",
        "test_misplace",
        "test_crossing",
        "test_hollow",
    ] {
        let spell = SpellId::named(id);
        assert!(kit.knows(spell), "{id}");
        assert!(!class_kit(Class::Test).knows(spell), "{id}");
    }
}

#[test]
fn a_unit_moved_into_or_out_of_a_zone_enters_or_leaves_it() {
    let mire = SpellId::named("test_ground_mire");
    let has_mire = |arena: &Arena| {
        arena.fighters[1]
            .auras
            .iter()
            .any(|aura| aura.spell == mire)
    };
    let mut arena = fixture_match(1, &[(0, 0), (0, 3_000)]);
    cast_at(&mut arena, 0, "test_ground_mire", (0, 12_000));
    // The telegraph becomes a zone.
    idle(&mut arena, 30);
    assert!(!has_mire(&arena));
    // Knocked into it: inside, so its inside rule reaches the unit.
    cast(&mut arena, 0, "test_shove", 0);
    settle(&mut arena);
    idle(&mut arena, 2);
    assert!(has_mire(&arena), "{:?}", at(&arena, 1));
    // Pulled out of it: its inside rule no longer reaches it.
    arena.fighters[0].facing = SOUTH;
    cast(&mut arena, 0, "test_haul", 1);
    settle(&mut arena);
    idle(&mut arena, 45);
    assert!(!has_mire(&arena), "{:?}", at(&arena, 1));
}

#[test]
fn a_root_landing_mid_charge_stops_it_but_not_a_dash_that_frees_roots() {
    let mut arena = fixture_match(1, &[(0, 0), (0, 25_000)]);
    cast(&mut arena, 0, "test_rush", 1);
    idle(&mut arena, 3);
    assert!(arena.fighters[0].motion.is_some());
    cast(&mut arena, 1, "test_pin", 0);
    let stopped = at(&arena, 0);
    idle(&mut arena, 5);
    assert!(arena.fighters[0].motion.is_none());
    assert_eq!(at(&arena, 0), stopped);
    // A pull carries a rooted unit on.
    let mut arena = fixture_match(1, &[(0, 0), (0, 20_000)]);
    arena.fighters[0].facing = SOUTH;
    cast(&mut arena, 0, "test_haul", 1);
    assert!(arena.fighters[1].auras.controls().has(Control::Root));
    arena.step(&[]);
    assert!(arena.fighters[1].motion.is_some());
}

#[test]
fn a_zone_ending_pulls_those_still_inside_toward_its_centre() {
    let mut arena = fixture_match(1, &[(0, 0), (4_000, 12_000)]);
    cast_at(&mut arena, 0, "test_ground_eddy", (0, 12_000));
    let mut pulled = Vec::new();
    for _ in 0..crate::data::ticks(4_000) {
        pulled.extend(displaced(&arena.step(&[])));
    }
    assert_eq!(
        pulled,
        [(
            0,
            1,
            Displacement::Pull,
            Position {
                x: 4_000,
                z: 12_000
            },
            Position {
                x: 1_000,
                z: 12_000
            }
        )]
    );
    settle(&mut arena);
    assert_eq!(at(&arena, 1), (1_000, 12_000));
}

/// How far actor 0, looking `facing`, gets in one tick along `axes`, with
/// `turn` sent in the same tick.
fn stepped(facing: u16, axes: (i16, i16), turn: Option<u16>) -> i32 {
    let mut arena = fixture_match(1, &[(0, 0), (8_000, 8_000)]);
    arena.fighters[0].facing = facing;
    let input = ActorInput {
        movement: Some(Axes {
            x: axes.0,
            z: axes.1,
        }),
        facing: turn,
        ..ActorInput::default()
    };
    arena.advance(&[input]);
    let at = arena.fighters[0].position;
    at.x.abs().max(at.z.abs())
}

/// Walking backwards is slower, straight and at a slant; ahead and to the
/// side are not (ADR 0174).
#[test]
fn a_step_backwards_is_slower_and_a_strafe_is_not() {
    let rules = CombatData::embedded().rules();
    let back = MOVE_PER_TICK * rules.backward_percent as i32 / 100;
    assert!(back < MOVE_PER_TICK);
    for (facing, ahead) in [(0, (0, -1)), (SOUTH, (0, 1)), (EAST, (1, 0))] {
        let (x, z) = (ahead.0 * 1000, ahead.1 * 1000);
        assert_eq!(stepped(facing, (x, z), None), MOVE_PER_TICK);
        assert_eq!(stepped(facing, (-x, -z), None), back);
        assert_eq!(stepped(facing, (-z, x), None), MOVE_PER_TICK);
        assert_eq!(stepped(facing, (z, -x), None), MOVE_PER_TICK);
        // Both keys at once, back and to a side.
        let slant = stepped(facing, (z - x, -x - z), None);
        assert!((slant - back * 707 / 1000).abs() <= 1, "{slant}");
        // And ahead and to a side.
        let slant = stepped(facing, (x + z, z - x), None);
        assert!((slant - MOVE_PER_TICK * 707 / 1000).abs() <= 1, "{slant}");
    }
}

/// The heading sent with a step settles it, so neither turning round as it
/// runs costs a slow tick nor turning back as it steps saves one.
#[test]
fn the_heading_sent_with_a_step_says_whether_it_is_backwards() {
    let back = stepped(0, (0, 1000), None);
    assert_eq!(stepped(0, (0, 1000), Some(SOUTH)), MOVE_PER_TICK);
    assert_eq!(stepped(SOUTH, (0, 1000), Some(0)), back);
}

/// The backwards pace is a share of whatever speed it has.
#[test]
fn the_backwards_pace_is_a_share_of_its_speed() {
    let mut arena = fixture_match(1, &[(0, 0), (8_000, 8_000)]);
    let rules = CombatData::embedded().rules();
    let fighter = &mut arena.fighters[0];
    fighter.facing = 0;
    let (ahead, back) = (Axes { x: 0, z: -1000 }, Axes { x: 0, z: 1000 });
    assert_eq!(fighter.pace_percent(ahead, 0), 100);
    assert_eq!(fighter.pace_percent(Axes { x: 0, z: 0 }, 0), 100);
    assert_eq!(
        fighter.pace_percent(back, 0),
        fighter.speed_percent() * rules.backward_percent as i32 / 100
    );
}
