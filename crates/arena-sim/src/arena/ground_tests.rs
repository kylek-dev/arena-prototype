//! Ground-point targeting in matches (ADR 0101): a ground spell is cast at
//! a point, refused out of range of it, off the open floor or out of sight
//! of it, rechecked when a timed one completes, and its circle at the point
//! picks units by the area rules of ADR 0100 (side, filters, nearest to the
//! point first, cap). A point never comes with a unit or on another spell.
//! Ranges and radii are read from the data, so retuning keeps them true.

use super::*;
use crate::area::Shape;
use crate::map::fixture;

/// A `team_size` match whose first `casters` fighters play the melee
/// fixture (the ground spells) and the rest the test class, auto attacks
/// off and everyone parked far from the middle of the floor.
fn arena(team_size: usize, casters: usize) -> Arena {
    let classes: Vec<Class> = (0..team_size * 2)
        .map(|actor| {
            if actor < casters {
                Class::TestMelee
            } else {
                Class::Test
            }
        })
        .collect();
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 3_000,
        };
    }
    arena
}

fn at(x: i32, z: i32) -> Position {
    Position { x, z }
}

fn put(arena: &mut Arena, actor: usize, x: i32, z: i32) {
    arena.fighters[actor].position = at(x, z);
}

/// Clears `actor`'s GCD, `spell`'s cooldown and every aura, so each cast
/// starts fresh.
fn ready(arena: &mut Arena, actor: usize, spell: SpellId) {
    for fighter in &mut arena.fighters {
        fighter.auras.clear();
    }
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
}

/// `actor` casts the ground `spell` at `point` now; this tick's events.
fn cast_at(arena: &mut Arena, actor: usize, spell: &str, point: Position) -> Vec<ArenaEvent> {
    let spell = SpellId::named(spell);
    ready(arena, actor, spell);
    arena.step(&[ArenaCommand::CastAt {
        actor,
        spell,
        point,
    }])
}

fn rejected(events: &[ArenaEvent]) -> Vec<Rejection> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Rejected { reason, .. } => Some(reason),
            _ => None,
        })
        .collect()
}

/// The targets of `spell`'s hits, in event order.
fn hit(events: &[ArenaEvent], spell: &str) -> Vec<usize> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                target,
                source: Source::Spell(of),
                ..
            } if of == spell => Some(target),
            _ => None,
        })
        .collect()
}

/// The targets of `spell`'s heals, in event order.
fn healed(events: &[ArenaEvent], spell: &str) -> Vec<usize> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                target,
                source: Source::Spell(of),
                ..
            } if of == spell => Some(target),
            _ => None,
        })
        .collect()
}

/// The units `spell`'s auras landed on, in event order.
fn aura_on(events: &[ArenaEvent], spell: &str) -> Vec<usize> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraApplied {
                target, spell: of, ..
            } if of == spell => Some(target),
            _ => None,
        })
        .collect()
}

/// The radius of `spell`'s circle at its point and its range, from the data.
fn radius(spell: &str) -> i32 {
    let spell = SpellId::named(spell);
    let radius = spell.ground_radius().expect("a ground spell");
    assert!(matches!(
        spell.spell().area.as_ref().unwrap().shape,
        Shape::Circle { .. }
    ));
    i32::try_from(radius).unwrap()
}

fn range(spell: &str) -> i32 {
    i32::from(SpellId::named(spell).spell().range)
}

#[test]
fn the_fixtures_are_ground_spells_of_the_melee_fixture_only() {
    for spell in ["test_ground_blast", "test_ground_mend", "test_ground_snare"] {
        let id = SpellId::named(spell);
        assert!(id.targets_ground(), "{spell}");
        assert!(id.ground_radius().is_some(), "{spell}");
        assert!(class_kit(Class::TestMelee).spells.contains(&id), "{spell}");
        assert!(!class_kit(Class::Test).spells.contains(&id), "{spell}");
    }
    assert!(!SpellId::named("test_burst").targets_ground());
    assert_eq!(SpellId::named("test_burst").ground_radius(), None);
}

#[test]
fn the_circle_at_the_point_reaches_enemies_nearest_the_point_first() {
    let mut arena = arena(3, 1);
    let r = radius("test_ground_blast");
    let point = at(10_000, 0);
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 1, 10_000 + r, 0); // exactly on the edge
    put(&mut arena, 3, 10_000, -r - 1); // a millimetre past it
    put(&mut arena, 5, 10_000, 1_000); // nearest the point
    put(&mut arena, 2, 10_000, 0); // an ally on the point is no enemy
    let events = cast_at(&mut arena, 0, "test_ground_blast", point);
    assert_eq!(rejected(&events), []);
    // Nearest the point first, not the caster: actor 5 is farther from the
    // caster than actor 1 is.
    assert_eq!(hit(&events, "test_ground_blast"), [5, 1]);
    // An instant ground cast names no unit.
    assert!(events.iter().all(|event| !matches!(
        event,
        ArenaEvent::CastCompleted {
            target: Some(_),
            ..
        }
    )));
    let max = SpellId::named("test_ground_blast")
        .spell()
        .area
        .as_ref()
        .unwrap()
        .max_targets;
    // Every enemy inside: at most the cap, the nearest first.
    put(&mut arena, 3, 10_000, -2_000);
    let events = cast_at(&mut arena, 0, "test_ground_blast", point);
    let hits = hit(&events, "test_ground_blast");
    assert!(hits.len() <= usize::from(max));
    assert_eq!(&hits[..], &[5, 3, 1][..usize::from(max).min(3)]);
}

#[test]
fn range_is_checked_from_the_caster_to_the_point() {
    let mut arena = arena(1, 1);
    let reach = range("test_ground_blast");
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 1, reach, 1_000);
    // At exactly the range the cast lands; a millimetre past it does not.
    let events = cast_at(&mut arena, 0, "test_ground_blast", at(reach, 0));
    assert_eq!(rejected(&events), []);
    assert_eq!(hit(&events, "test_ground_blast"), [1]);
    let events = cast_at(&mut arena, 0, "test_ground_blast", at(reach + 1, 0));
    assert_eq!(rejected(&events), [Rejection::OutOfRange]);
    assert_eq!(hit(&events, "test_ground_blast"), []);
    // The point is what is measured, not the enemy: an enemy within the
    // range is not reached by a point beyond it.
    put(&mut arena, 1, 1_000, 0);
    let events = cast_at(&mut arena, 0, "test_ground_blast", at(0, -reach - 1));
    assert_eq!(rejected(&events), [Rejection::OutOfRange]);
}

#[test]
fn a_point_off_the_open_floor_is_refused() {
    let mut arena = arena(1, 1);
    let layout = fixture();
    // Beyond the floor's east edge, within range.
    put(&mut arena, 0, layout.half_x - 2_000, 0);
    let events = cast_at(
        &mut arena,
        0,
        "test_ground_blast",
        at(layout.half_x + 1_000, 0),
    );
    assert_eq!(rejected(&events), [Rejection::InvalidPoint]);
    // Inside a pillar (the fixture's at (21, 15) m).
    put(&mut arena, 0, 21_000, 0);
    let events = cast_at(&mut arena, 0, "test_ground_blast", at(21_000, 15_000));
    assert_eq!(rejected(&events), [Rejection::InvalidPoint]);
    // Where a body could stand, it lands.
    let events = cast_at(&mut arena, 0, "test_ground_blast", at(21_000, 8_000));
    assert_eq!(rejected(&events), []);
    // Far off the map, out of range comes first.
    let events = cast_at(
        &mut arena,
        0,
        "test_ground_blast",
        at(MAX_GROUND_COORD, MAX_GROUND_COORD),
    );
    assert_eq!(rejected(&events), [Rejection::OutOfRange]);
}

#[test]
fn a_point_out_of_sight_of_the_caster_is_refused() {
    let mut arena = arena(1, 1);
    // The fixture's pillar at (21, 15) m, 9 m wide, stands between the
    // caster and the point.
    put(&mut arena, 0, 21_000, 0);
    let point = at(21_000, 25_000);
    assert!(range("test_ground_blast") >= 25_000);
    put(&mut arena, 1, 21_000, 25_000);
    let events = cast_at(&mut arena, 0, "test_ground_blast", point);
    assert_eq!(rejected(&events), [Rejection::LineOfSight]);
    assert_eq!(hit(&events, "test_ground_blast"), []);
    // From beside the pillar the same point is in sight.
    put(&mut arena, 0, 35_000, 25_000);
    let events = cast_at(&mut arena, 0, "test_ground_blast", point);
    assert_eq!(rejected(&events), []);
    assert_eq!(hit(&events, "test_ground_blast"), [1]);
}

#[test]
fn a_point_comes_only_with_a_ground_spell_and_never_with_a_unit() {
    let mut arena = arena(1, 1);
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 1, 5_000, 0);
    let ground = SpellId::named("test_ground_blast");
    // A ground spell without a point, or at a unit.
    for target in [None, Some(1)] {
        ready(&mut arena, 0, ground);
        let events = arena.step(&[ArenaCommand::Cast {
            actor: 0,
            spell: ground,
            target,
        }]);
        assert_eq!(rejected(&events), [Rejection::InvalidTarget], "{target:?}");
    }
    // A unit spell at a point.
    let burst = SpellId::named("test_burst");
    ready(&mut arena, 0, burst);
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: burst,
        point: at(5_000, 0),
    }]);
    assert_eq!(rejected(&events), [Rejection::InvalidTarget]);
    // A class without the spell: not in its kit.
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 1,
        spell: ground,
        point: at(5_000, 0),
    }]);
    assert_eq!(rejected(&events), [Rejection::NotInKit]);
    // The read-only check agrees with the rules.
    ready(&mut arena, 0, ground);
    assert_eq!(arena.can_cast_at(0, ground, at(5_000, 0)), Ok(()));
    assert_eq!(
        arena.can_cast(0, ground, None),
        Err(Rejection::InvalidTarget)
    );
    assert_eq!(
        arena.can_cast_at(0, ground, at(range("test_ground_blast") + 1, 0)),
        Err(Rejection::OutOfRange)
    );
    assert_eq!(
        arena.can_cast_at(0, burst, at(5_000, 0)),
        Err(Rejection::InvalidTarget)
    );
}

#[test]
fn filters_hold_at_the_point() {
    let mut arena = arena(3, 1);
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 1, 9_000, 0);
    put(&mut arena, 3, 11_000, 0);
    let brand = SpellId::named("test_brand");
    ready(&mut arena, 0, brand);
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: brand,
        target: Some(3),
    }]);
    assert_eq!(rejected(&events), []);
    // Keep the brand: the snare's filter reads it.
    let snare = SpellId::named("test_ground_snare");
    arena.fighters[0].gcd_remaining = 0;
    arena.fighters[0].cooldowns[snare.index()] = 0;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: snare,
        point: at(10_000, 0),
    }]);
    assert_eq!(rejected(&events), []);
    assert_eq!(aura_on(&events, "test_ground_snare"), [3]);
}

#[test]
fn a_timed_ground_cast_keeps_its_point_and_rechecks_it_on_completion() {
    let mut arena = arena(3, 1);
    let mend = SpellId::named("test_ground_mend");
    let point = at(10_000, 0);
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 2, 10_000, 1_000);
    put(&mut arena, 4, 10_000, -radius("test_ground_mend") - 1);
    for actor in [0, 2, 4] {
        arena.fighters[actor].health = 10_000;
    }
    let events = cast_at(&mut arena, 0, "test_ground_mend", point);
    assert_eq!(rejected(&events), []);
    let cast_ticks = mend.spell().cast_ticks;
    assert!(cast_ticks > 1);
    assert!(events.contains(&ArenaEvent::CastStarted {
        actor: 0,
        spell: mend,
        target: None,
        duration_ticks: cast_ticks,
    }));
    let active = arena.fighters[0].active_cast.unwrap();
    assert_eq!((active.target, active.point), (None, Some(point)));
    // A snapshot mid-cast restores to the same state.
    let restored = Arena::restore(
        fixture(),
        arena.tick(),
        arena.fighters.clone(),
        arena.result(),
    )
    .unwrap();
    assert_eq!(restored.state_hash(), arena.state_hash());
    let mut log = Vec::new();
    for _ in 0..cast_ticks {
        log.extend(arena.step(&[]));
    }
    assert!(log.contains(&ArenaEvent::CastCompleted {
        actor: 0,
        spell: mend,
        target: None,
    }));
    assert_eq!(healed(&log, "test_ground_mend"), [2]);
    // Out of range of the point by completion: interrupted, nothing healed.
    let events = cast_at(&mut arena, 0, "test_ground_mend", point);
    assert_eq!(rejected(&events), []);
    put(&mut arena, 0, 10_000 - range("test_ground_mend") - 1, 0);
    let mut log = Vec::new();
    for _ in 0..cast_ticks {
        log.extend(arena.step(&[]));
    }
    assert!(log.contains(&ArenaEvent::CastInterrupted {
        actor: 0,
        spell: mend,
        reason: InterruptReason::OutOfRange,
        by: None,
    }));
    assert_eq!(healed(&log, "test_ground_mend"), []);
    // A pillar between the caster and the point by completion: the same.
    let behind = at(21_000, 25_000);
    put(&mut arena, 0, 35_000, 25_000);
    let events = cast_at(&mut arena, 0, "test_ground_mend", behind);
    assert_eq!(rejected(&events), []);
    put(&mut arena, 0, 21_000, 0);
    let mut log = Vec::new();
    for _ in 0..cast_ticks {
        log.extend(arena.step(&[]));
    }
    assert!(log.contains(&ArenaEvent::CastInterrupted {
        actor: 0,
        spell: mend,
        reason: InterruptReason::LineOfSight,
        by: None,
    }));
}

#[test]
fn a_buffered_ground_cast_keeps_its_point() {
    let mut arena = arena(1, 1);
    let blast = SpellId::named("test_ground_blast");
    put(&mut arena, 0, 0, 0);
    put(&mut arena, 1, 10_000, 0);
    arena.fighters[0].gcd_remaining = 3;
    let mut inputs = [ActorInput::default(); 2];
    inputs[0] = ActorInput {
        action: Some(CastAction::CastAt {
            spell: blast,
            point: at(10_000, 0),
            turn: 0,
        }),
        cast_buffer_ticks: 10,
        ..ActorInput::default()
    };
    let events = arena.advance(&inputs);
    assert_eq!(rejected(&events), []);
    assert_eq!(
        arena.fighters[0].buffered_cast,
        Some(BufferedCast {
            spell: blast,
            target: None,
            point: Some(at(10_000, 0)),
            turn: 0,
        })
    );
    let mut log = Vec::new();
    for _ in 0..5 {
        log.extend(arena.step(&[]));
    }
    assert_eq!(hit(&log, "test_ground_blast"), [1]);
    assert_eq!(arena.fighters[0].buffered_cast, None);
}

#[test]
fn a_cast_holds_a_point_only_for_a_ground_spell() {
    let arena = arena(1, 1);
    let blast = SpellId::named("test_ground_blast");
    let valid = |active: Option<ActiveCastState>, buffered: Option<BufferedCast>| {
        let mut fighter = arena.fighters[0].clone();
        fighter.active_cast = active;
        fighter.buffered_cast = buffered;
        fighter.is_valid(2)
    };
    let mend = SpellId::named("test_ground_mend");
    let ticks = mend.spell().cast_ticks;
    let cast = |spell, target, point| ActiveCastState {
        spell,
        target,
        point,
        remaining_ticks: ticks,
        total_ticks: ticks,
    };
    assert!(valid(Some(cast(mend, None, Some(at(1, 2)))), None));
    assert!(!valid(Some(cast(mend, None, None)), None));
    assert!(!valid(Some(cast(mend, Some(1), Some(at(1, 2)))), None));
    assert!(!valid(
        Some(cast(mend, None, Some(at(MAX_GROUND_COORD + 1, 0)))),
        None
    ));
    let rift = SpellId::named("rift_bolt");
    let bolt = ActiveCastState {
        remaining_ticks: rift.spell().cast_ticks,
        total_ticks: rift.spell().cast_ticks,
        ..cast(rift, Some(1), None)
    };
    assert!(valid(Some(bolt), None));
    assert!(!valid(
        Some(ActiveCastState {
            point: Some(at(1, 2)),
            ..bolt
        }),
        None
    ));
    let held = |spell, target, point| {
        Some(BufferedCast {
            spell,
            target,
            point,
            turn: 0,
        })
    };
    assert!(valid(None, held(blast, None, Some(at(-5, 5)))));
    assert!(!valid(None, held(blast, None, None)));
    assert!(!valid(None, held(blast, None, Some(at(i32::MIN, 0)))));
    assert!(!valid(
        None,
        held(blast, None, Some(at(0, -MAX_GROUND_COORD - 1)))
    ));
    assert!(!valid(
        None,
        held(SpellId::named("pulse"), Some(1), Some(at(0, 0)))
    ));
}

#[test]
fn simultaneous_ground_casts_are_order_independent_and_replay_the_same() {
    let setup = || {
        let mut arena = arena(3, 2);
        put(&mut arena, 0, 0, 0);
        put(&mut arena, 1, 8_000, 0);
        put(&mut arena, 2, 9_000, 2_000);
        put(&mut arena, 3, 10_000, 1_000);
        put(&mut arena, 4, -1_000, 0);
        put(&mut arena, 5, 2_000, -2_000);
        arena
    };
    let casts = [
        (0, "test_ground_blast", at(9_000, 1_000)),
        (1, "test_ground_blast", at(1_000, -1_000)),
        (0, "test_ground_mend", at(0, 1_000)),
        (1, "test_ground_snare", at(5_000, 0)),
    ];
    let run = |reverse: bool| {
        let mut arena = setup();
        let mut log = Vec::new();
        for pair in casts.chunks(2) {
            let mut commands: Vec<ArenaCommand> = pair
                .iter()
                .map(|&(actor, spell, point)| ArenaCommand::CastAt {
                    actor,
                    spell: SpellId::named(spell),
                    point,
                })
                .collect();
            if reverse {
                commands.reverse();
            }
            log.extend(arena.step(&commands));
            // Wait out casts and the global cooldown.
            for _ in 0..120 {
                log.extend(arena.step(&[]));
            }
        }
        (log, arena.state_hash(), arena)
    };
    let (log, hash, first) = run(false);
    let (reversed_log, reversed_hash, second) = run(true);
    assert_eq!(log, reversed_log);
    assert_eq!(hash, reversed_hash);
    assert_eq!(first, second);
    assert_eq!(hit(&log, "test_ground_blast"), [3, 1, 0, 4]);
}
