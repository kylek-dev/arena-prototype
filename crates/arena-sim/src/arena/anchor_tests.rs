//! Ground anchors in matches (ADR 0117, M62): the melee fixture's Test
//! Tears opened by Test Score, capped (oldest replaced, Test Rend raising
//! the cap) and expiring; Test Step landing on the newest in reach (else
//! forward); Test Rift moving an enemy onto the newest near it under the
//! Displacement diminishing returns; Test Collapse flaring, then pulling
//! the nearest enemies to their nearest Tear; a fallen owner's Tears;
//! replays, restores and validation. Times, radii and caps come from the
//! data, so retuning keeps the tests true.

use super::*;
use crate::anchors::{Anchor, AnchorKind, Flare};
use crate::map::fixture;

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

fn tear() -> AnchorKind {
    AnchorKind::named("test_tear").expect("the fixture's anchor")
}

fn clear(arena: &mut Arena, actor: usize, spell: SpellId) {
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
}

fn try_cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let spell = SpellId::named(spell);
    clear(arena, actor, spell);
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target: Some(target),
    }])
}

fn cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let events = try_cast(arena, actor, spell, target);
    assert!(!rejected(&events), "{events:?}");
    events
}

/// `actor` opens a Test Tear at `(x, z)` with Test Score.
fn score(arena: &mut Arena, actor: usize, (x, z): (i32, i32)) -> Vec<ArenaEvent> {
    let spell = SpellId::named("test_score");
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

fn settle(arena: &mut Arena) {
    for _ in 0..crate::forced::MAX_MOTION_TICKS + 1 {
        if arena.fighters.iter().all(|f| f.motion.is_none()) {
            return;
        }
        arena.step(&[]);
    }
    panic!("still moving");
}

fn at(arena: &Arena, actor: usize) -> (i32, i32) {
    let position = arena.fighters[actor].position;
    (position.x, position.z)
}

fn near(a: (i32, i32), b: (i32, i32), tolerance: i32) -> bool {
    (a.0 - b.0).abs() <= tolerance && (a.1 - b.1).abs() <= tolerance
}

/// Where `actor`'s anchors stand, oldest first.
fn tears(arena: &Arena, actor: usize) -> Vec<(i32, i32)> {
    arena.fighters[actor]
        .anchors
        .iter()
        .map(|anchor| (anchor.centre.x, anchor.centre.z))
        .collect()
}

/// The anchor events: `(owner, place, change)`.
fn changes(events: &[ArenaEvent]) -> Vec<(usize, (i32, i32), AnchorChange)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Anchor {
                actor, at, change, ..
            } => Some((actor, (at.x, at.z), change)),
            _ => None,
        })
        .collect()
}

fn lifetime() -> u32 {
    tear().kit().lifetime_ticks
}

fn hits(events: &[ArenaEvent], spell: &str) -> Vec<usize> {
    let spell = SpellId::named(spell);
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit { target, source, .. } if source == Source::Spell(spell) => {
                Some(target)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn score_opens_a_tear_everyone_sees_until_it_expires() {
    let mut arena = fixture_match(1, &[(0, 0), (0, 20_000)]);
    let events = score(&mut arena, 0, (10_000, 0));
    let opened = SpellId::named("test_score");
    assert_eq!(
        changes(&events),
        [(0, (10_000, 0), AnchorChange::Opened(opened))]
    );
    assert_eq!(
        arena.fighters[0].anchors,
        [Anchor {
            kind: tear(),
            centre: Position { x: 10_000, z: 0 },
            remaining_ticks: lifetime(),
            flare: None,
        }]
    );
    // It lasts exactly its lifetime, counted from the next tick.
    assert!(changes(&idle(&mut arena, lifetime() - 1)).is_empty());
    assert_eq!(tears(&arena, 0), [(10_000, 0)]);
    let events = arena.step(&[]);
    assert_eq!(changes(&events), [(0, (10_000, 0), AnchorChange::Expired)]);
    assert!(arena.fighters[0].anchors.is_empty());
}

#[test]
fn the_cap_closes_the_oldest_and_an_aura_raises_it() {
    let cap = tear().kit().cap as usize;
    let mut arena = fixture_match(1, &[(0, 0), (0, 25_000)]);
    let spots: Vec<(i32, i32)> = (0..=cap as i32).map(|n| (5_000 * (n + 1), 0)).collect();
    for &spot in &spots[..cap] {
        score(&mut arena, 0, spot);
    }
    assert_eq!(tears(&arena, 0), spots[..cap]);
    // One more: the oldest closes as it is replaced.
    let events = score(&mut arena, 0, spots[cap]);
    let opened = SpellId::named("test_score");
    assert_eq!(
        changes(&events),
        [
            (0, spots[0], AnchorChange::Replaced),
            (0, spots[cap], AnchorChange::Opened(opened)),
        ]
    );
    assert_eq!(tears(&arena, 0), spots[1..]);
    // Under Test Rend the cap rises: one more is held.
    let raised = tear().kit().max_cap();
    assert!(raised > cap);
    cast(&mut arena, 0, "test_rend", 0);
    assert_eq!(tear().kit().cap_with(&arena.fighters[0].auras), raised);
    let events = score(&mut arena, 0, (-5_000, 0));
    assert_eq!(
        changes(&events),
        [(0, (-5_000, 0), AnchorChange::Opened(opened))]
    );
    assert_eq!(arena.fighters[0].anchors.len(), raised);
    // Test Rend's own modifier shortens Test Score's cooldown.
    let fresh = arena.fighters[0].cooldown_remaining(opened);
    assert!(
        fresh < SpellId::named("test_score").spell().cooldown_ticks,
        "{fresh}"
    );
}

#[test]
fn step_lands_on_the_newest_tear_in_reach_else_forward() {
    let reach = SpellId::named("test_step")
        .spell()
        .anchor
        .expect("an anchor rule")
        .within_mm as i32;
    let mut arena = fixture_match(1, &[(0, 0), (0, 40_000)]);
    // The older within reach, the newer beyond it.
    let older = (-10_000, 0);
    let newer = (30_000, 0);
    score(&mut arena, 0, older);
    arena.fighters[0].position = Position { x: 20_000, z: 0 };
    score(&mut arena, 0, newer);
    arena.fighters[0].position = Position {
        x: older.0 - reach + 1_000,
        z: 0,
    };
    let events = cast(&mut arena, 0, "test_step", 0);
    assert_eq!(at(&arena, 0), older);
    let step = SpellId::named("test_step");
    assert_eq!(changes(&events), [(0, older, AnchorChange::Consumed(step))]);
    assert_eq!(tears(&arena, 0), [newer]);
    // With none in reach: forward, nothing consumed.
    arena.fighters[0].position = Position {
        x: -30_000,
        z: -30_000,
    };
    arena.fighters[0].facing = HALF_TURN; // looks along +Z
    let events = cast(&mut arena, 0, "test_step", 0);
    assert!(changes(&events).is_empty());
    let forward = match step.spell().effects[0] {
        SpellEffect::Teleport { distance_mm, .. } => distance_mm as i32,
        _ => unreachable!(),
    };
    assert!(near(at(&arena, 0), (-30_000, -30_000 + forward), 5));
    assert_eq!(arena.fighters[0].anchors.len(), 1);
    // A rooted caster steps too, and is freed.
    arena.fighters[0].position = Position {
        x: 20_000,
        z: 10_000,
    };
    arena.fighters[0].auras.apply(Aura {
        spell: SpellId::named("test_rift"),
        effect: 1,
        caster: 1,
        remaining_ticks: 60,
        amount: 0,
    });
    assert!(arena.fighters[0].auras.controls().has(Control::Root));
    cast(&mut arena, 0, "test_step", 0);
    assert_eq!(at(&arena, 0), newer);
    assert!(!arena.fighters[0].auras.controls().has(Control::Root));
    assert!(arena.fighters[0].anchors.is_empty());
}

#[test]
fn rift_needs_a_tear_near_its_target_and_moves_it_there() {
    let rule = SpellId::named("test_rift").spell().anchor.expect("a rule");
    let within = rule.within_mm as i32;
    let mut arena = fixture_match(1, &[(0, 0), (10_000, 10_000)]);
    // A tear too far from the target: refused, nothing paid.
    score(&mut arena, 0, (-20_000, 0));
    let events = try_cast(&mut arena, 0, "test_rift", 1);
    assert!(events.contains(&ArenaEvent::Rejected {
        actor: 0,
        reason: Rejection::NoAnchor,
    }));
    assert_eq!(arena.fighters[0].gcd_remaining, 0);
    assert_eq!(
        arena.can_cast(0, SpellId::named("test_rift"), Some(1)),
        Err(Rejection::NoAnchor)
    );
    // One within reach of it: the target lands there, rooted, and the
    // tear closes; the far one stays.
    let spot = (10_000, 10_000 - within + 1_000);
    score(&mut arena, 0, spot);
    let events = cast(&mut arena, 0, "test_rift", 1);
    assert_eq!(at(&arena, 1), spot);
    assert!(arena.fighters[1].auras.controls().has(Control::Root));
    let rift = SpellId::named("test_rift");
    assert_eq!(changes(&events), [(0, spot, AnchorChange::Consumed(rift))]);
    assert_eq!(tears(&arena, 0), [(-20_000, 0)]);
}

#[test]
fn rift_halves_then_keeps_the_tear_under_diminishing_returns() {
    let mut arena = fixture_match(1, &[(0, 25_000), (21_000, 25_000)]);
    // The tear north of the pillar (21 m, 15 m), the target south of it.
    let tear_at = (21_000, 5_000);
    score(&mut arena, 0, tear_at);
    cast(&mut arena, 0, "test_rift", 1);
    assert_eq!(at(&arena, 1), tear_at);
    // The second within the window lands its share of the way, never
    // inside the pillar, and the tear still closes.
    arena.fighters[1].position = Position {
        x: 21_000,
        z: 25_000,
    };
    score(&mut arena, 0, tear_at);
    let events = cast(&mut arena, 0, "test_rift", 1);
    assert!(arena.layout().walkable(arena.fighters[1].position));
    assert_ne!(at(&arena, 1), tear_at);
    assert_ne!(at(&arena, 1), (21_000, 25_000));
    assert_eq!(changes(&events).len(), 1);
    assert!(arena.fighters[0].anchors.is_empty());
    // The third does not move it and keeps the tear.
    arena.fighters[1].position = Position {
        x: 21_000,
        z: 25_000,
    };
    score(&mut arena, 0, tear_at);
    let events = cast(&mut arena, 0, "test_rift", 1);
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::DisplacementResisted {
            reason: Resisted::Diminished,
            ..
        }
    )));
    assert_eq!(at(&arena, 1), (21_000, 25_000));
    assert!(changes(&events).is_empty());
    assert_eq!(tears(&arena, 0), [tear_at]);
}

#[test]
fn collapse_flares_then_pulls_the_nearest_enemies_to_their_nearest_tear() {
    let collapse = SpellId::named("test_collapse");
    let area = collapse.spell().area.clone().expect("an area");
    let delay = area.delay_ticks;
    assert_eq!(area.max_targets, 3);
    // Two tears 7 m apart; four enemies (three players and a summon): 1 m
    // from the first, 2 m from the second (5 m from the first), 3 m and
    // 4.5 m from the first.
    let first = (10_000, 0);
    let second = (17_000, 0);
    let mut arena = fixture_match(
        3,
        &[
            (0, 0),
            (11_000, 0),
            (0, -2_000),
            (15_000, 0),
            (0, 2_000),
            (10_000, 3_000),
        ],
    );
    cast(&mut arena, 1, "test_raise", 1);
    let ghoul = arena
        .fighters
        .iter()
        .position(|fighter| fighter.unit.is_some() && fighter.health > 0)
        .expect("a summon");
    arena.fighters[1].position = Position { x: 11_000, z: 0 };
    score(&mut arena, 0, first);
    score(&mut arena, 0, second);
    let events = cast(&mut arena, 0, "test_collapse", 0);
    assert!(hits(&events, "test_collapse").is_empty());
    // Both flare, seen by everyone, and cannot be found meanwhile.
    assert!(
        arena.fighters[0]
            .anchors
            .iter()
            .all(|anchor| anchor.flare.is_some_and(|flare| flare.spell == collapse))
    );
    let events = idle(&mut arena, delay - 1);
    assert!(hits(&events, "test_collapse").is_empty());
    assert_eq!(arena.fighters[0].anchors.len(), 2);
    // The summon walks to its owner meanwhile: back past the others.
    arena.fighters[ghoul].position = Position {
        x: 10_000,
        z: -4_800,
    };
    let events = arena.step(&[]);
    assert!(events.contains(&ArenaEvent::AreaResolved {
        actor: 0,
        spell: collapse,
    }));
    // The three nearest, each once; the fourth is past the cap.
    let mut hit = hits(&events, "test_collapse");
    hit.sort_unstable();
    assert_eq!(hit, [1, 3, 5]);
    assert_eq!(
        changes(&events),
        [
            (0, first, AnchorChange::Consumed(collapse)),
            (0, second, AnchorChange::Consumed(collapse)),
        ]
    );
    assert!(arena.fighters[0].anchors.is_empty());
    settle(&mut arena);
    // Each pulled to its own nearest tear.
    assert!(near(at(&arena, 1), first, 5), "{:?}", at(&arena, 1));
    assert!(near(at(&arena, 3), second, 5), "{:?}", at(&arena, 3));
    assert!(near(at(&arena, 5), first, 5), "{:?}", at(&arena, 5));
    assert!(!hits(&events, "test_collapse").contains(&ghoul));
}

#[test]
fn collapse_needs_sight_from_its_tear() {
    // A tear by the north-west face of the hexagonal pillar (21 m, 15 m),
    // an enemy by its north face: within the radius, round the corner.
    let tear_at = Position {
        x: 17_000,
        z: 11_800,
    };
    let enemy = Position {
        x: 20_500,
        z: 9_500,
    };
    let mut arena = fixture_match(1, &[(0, 11_800), (enemy.x, enemy.z)]);
    assert!(!arena.layout().line_of_sight(tear_at, enemy));
    score(&mut arena, 0, (tear_at.x, tear_at.z));
    cast(&mut arena, 0, "test_collapse", 0);
    let delay = SpellId::named("test_collapse")
        .spell()
        .area
        .as_ref()
        .unwrap()
        .delay_ticks;
    let events = idle(&mut arena, delay);
    assert!(hits(&events, "test_collapse").is_empty(), "{events:?}");
    assert!(arena.fighters[0].anchors.is_empty());
}

#[test]
fn a_fallen_owner_drops_its_idle_tears_but_its_flare_still_acts() {
    // Actor 4 stands, so the round goes on.
    let mut arena = fixture_match(
        3,
        &[
            (0, 0),
            (11_000, 0),
            (0, 5_000),
            (0, 30_000),
            (0, -5_000),
            (-5_000, 30_000),
        ],
    );
    score(&mut arena, 0, (10_000, 0));
    score(&mut arena, 2, (-10_000, 0));
    cast(&mut arena, 0, "test_collapse", 0);
    // Both owners fall (actor 4 of their team stands).
    for actor in [0, 2] {
        arena.fighters[actor].health = 0;
        arena.fighters[actor].auras = Auras::EMPTY;
    }
    let events = arena.step(&[]);
    assert_eq!(changes(&events), [(2, (-10_000, 0), AnchorChange::Dropped)]);
    assert_eq!(arena.fighters[0].anchors.len(), 1);
    let delay = SpellId::named("test_collapse")
        .spell()
        .area
        .as_ref()
        .unwrap()
        .delay_ticks;
    let events = idle(&mut arena, delay - 1);
    assert_eq!(hits(&events, "test_collapse"), [1]);
    assert!(arena.fighters[0].anchors.is_empty());
}

#[test]
fn anchors_replay_restore_and_validate_exactly() {
    let mut original = fixture_match(1, &[(0, 0), (12_000, 0)]);
    score(&mut original, 0, (10_000, 0));
    score(&mut original, 0, (10_000, 4_000));
    cast(&mut original, 0, "test_collapse", 0);
    original.step(&[]);
    assert!(original.fighters[0].anchors[0].flare.is_some());
    let mut restored = Arena::restore(
        original.layout().clone(),
        original.tick(),
        original.fighters().to_vec(),
        original.result(),
    )
    .unwrap();
    restored.set_auto_attacks(false);
    assert_eq!(restored.state_hash(), original.state_hash());
    for _ in 0..20 {
        assert_eq!(restored.step(&[]), original.step(&[]));
        assert_eq!(restored.state_hash(), original.state_hash());
    }
    // A hash sees a tear's every field.
    let mut base = fixture_match(1, &[(0, 0), (12_000, 0)]);
    score(&mut base, 0, (10_000, 0));
    let hash = base.state_hash();
    let mutations: [fn(&mut Anchor); 4] = [
        |a| a.centre.x += 1,
        |a| a.remaining_ticks -= 1,
        |a| {
            a.flare = Some(Flare {
                spell: SpellId::named("test_collapse"),
                remaining_ticks: 1,
            })
        },
        |a| a.flare = None,
    ];
    for (index, mutate) in mutations.iter().take(3).enumerate() {
        let mut changed = base.clone();
        mutate(&mut changed.fighters[0].anchors[0]);
        assert_ne!(changed.state_hash(), hash, "mutation {index}");
    }
    // What the rules could never hold is refused.
    let good = base.fighters[0].clone();
    assert!(good.is_valid(2));
    let delay = SpellId::named("test_collapse")
        .spell()
        .area
        .as_ref()
        .unwrap()
        .delay_ticks;
    let bad: [fn(&mut Combatant, u32); 6] = [
        |f, _| f.anchors[0].remaining_ticks = 0,
        |f, _| f.anchors[0].remaining_ticks = lifetime() + 1,
        |f, _| f.anchors[0].centre.x = crate::arena::MAX_GROUND_COORD + 1,
        |f, delay| {
            f.anchors[0].flare = Some(Flare {
                spell: SpellId::named("test_collapse"),
                remaining_ticks: delay + 1,
            })
        },
        |f, _| {
            f.anchors[0].flare = Some(Flare {
                spell: SpellId::named("test_score"),
                remaining_ticks: 1,
            })
        },
        |f, _| {
            let one = f.anchors[0];
            f.anchors = vec![one; crate::anchors::MAX_FIGHTER_ANCHORS + 1];
        },
    ];
    for (index, spoil) in bad.iter().enumerate() {
        let mut fighter = good.clone();
        spoil(&mut fighter, delay);
        assert!(!fighter.is_valid(2), "spoiled {index}");
    }
    // A summon holds none.
    let mut summon = Combatant::summoned(
        crate::spells::SummonId(0),
        0,
        Class::TestMelee,
        (Position { x: 0, z: 0 }, 0),
        0,
    );
    assert!(summon.is_valid(2));
    summon.anchors = good.anchors.clone();
    assert!(!summon.is_valid(2));
    // A class none of whose spells opens the kind holds none of it.
    let mut stranger = Arena::seated(fixture(), &[Class::Test, Class::Test])
        .unwrap()
        .fighters[0]
        .clone();
    assert!(stranger.is_valid(2));
    stranger.anchors = good.anchors.clone();
    assert!(!stranger.is_valid(2));
    // Anchors lie on open floor: one inside a pillar is refused on
    // restore (the layout's check).
    let mut fighters = base.fighters().to_vec();
    fighters[0].anchors[0].centre = Position {
        x: 21_000,
        z: 15_000,
    };
    assert!(fighters[0].is_valid(2));
    assert!(Arena::restore(base.layout().clone(), base.tick(), fighters.clone(), None).is_none());
    assert!(!base.clone().restore_in_place(base.tick(), &fighters, None));
}

#[test]
fn a_flaring_tear_neither_counts_toward_the_cap_nor_is_replaced() {
    let mut arena = fixture_match(1, &[(0, 0), (30_000, 30_000)]);
    let (first, second, third) = ((10_000, 0), (10_000, 4_000), (-10_000, 0));
    score(&mut arena, 0, first);
    score(&mut arena, 0, second);
    cast(&mut arena, 0, "test_collapse", 0);
    // Both flare; a third opens beside them and replaces neither.
    let events = score(&mut arena, 0, third);
    let score_id = SpellId::named("test_score");
    assert_eq!(
        changes(&events),
        [(0, third, AnchorChange::Opened(score_id))]
    );
    assert_eq!(tears(&arena, 0), [first, second, third]);
    assert!(arena.fighters[0].is_valid(2));
    // The flare ends: both close, the third stays.
    let events = idle(&mut arena, 20);
    let collapse = SpellId::named("test_collapse");
    assert_eq!(
        changes(&events),
        [
            (0, first, AnchorChange::Consumed(collapse)),
            (0, second, AnchorChange::Consumed(collapse)),
        ]
    );
    assert_eq!(tears(&arena, 0), [third]);
}

#[test]
fn a_raise_landing_the_same_tick_counts_toward_the_cap() {
    // Two Tears, then an opening while Test Rend's aura is queued this
    // tick (it lands in 4c, after the anchors): the cap is three.
    let arena = {
        let mut arena = fixture_match(1, &[(0, 0), (30_000, 30_000)]);
        score(&mut arena, 0, (10_000, 0));
        score(&mut arena, 0, (10_000, 4_000));
        arena
    };
    let open = |pending: &[(usize, crate::auras::Aura)]| {
        let mut fighters = arena.fighters.clone();
        let mut events = Vec::new();
        anchor_step::apply(
            &mut fighters,
            vec![anchor_step::Queued::Open {
                owner: 0,
                spell: SpellId::named("test_score"),
                kind: tear(),
                at: Position { x: -10_000, z: 0 },
            }],
            pending,
            &mut events,
        );
        fighters[0].anchors.len()
    };
    assert_eq!(open(&[]), 2, "the oldest replaced");
    let rend = crate::auras::Aura {
        spell: SpellId::named("test_rend"),
        effect: 0,
        caster: 0,
        remaining_ticks: 360,
        amount: 0,
    };
    assert_eq!(open(&[(0, rend)]), 3);
    // Another unit's raise does not count.
    assert_eq!(open(&[(1, rend)]), 2);
}

#[test]
fn an_anchor_serves_one_cast_per_tick() {
    // Commands give an actor one cast a tick, so the rule guards the
    // lookups themselves: an anchor an earlier cast took is passed over.
    let mut arena = fixture_match(1, &[(0, 0), (12_000, 0)]);
    let (older, newer) = ((10_000, 2_000), (10_000, -2_000));
    score(&mut arena, 0, older);
    score(&mut arena, 0, newer);
    let step = SpellId::named("test_step");
    let rift = SpellId::named("test_rift");
    let [a, b] = [arena.fighters[0].anchors[0], arena.fighters[0].anchors[1]];
    let fighters = &arena.fighters;
    assert_eq!(newest_anchor(fighters, 0, step, None, &[]), Some((0, b)));
    assert_eq!(
        newest_anchor(fighters, 0, rift, Some(1), &[(0, b)]),
        Some((0, a))
    );
    assert_eq!(
        newest_anchor(fighters, 0, step, None, &[(0, a), (0, b)]),
        None
    );
    // Another owner's taken anchor is not this one's.
    assert_eq!(
        newest_anchor(fighters, 0, step, None, &[(1, b)]),
        Some((0, b))
    );
    assert_eq!(
        anchor_refusal(fighters, 0, rift, Some(1), &[(0, a), (0, b)]),
        Some(Rejection::NoAnchor)
    );
    assert_eq!(anchor_refusal(fighters, 0, rift, Some(1), &[(0, b)]), None);
    // Test Step falls back to forward rather than refusing.
    assert_eq!(
        anchor_refusal(fighters, 0, step, None, &[(0, a), (0, b)]),
        None
    );
}

#[test]
fn rift_moves_a_rooted_target() {
    // Roots stop knockbacks and pulls, not teleports (ADR 0106).
    let mut arena = fixture_match(1, &[(0, 0), (10_000, 10_000)]);
    let spot = (10_000, 4_000);
    score(&mut arena, 0, spot);
    arena.fighters[1].auras.apply(Aura {
        spell: SpellId::named("test_rift"),
        effect: 1,
        caster: 0,
        remaining_ticks: 60,
        amount: 0,
    });
    assert!(arena.fighters[1].auras.controls().has(Control::Root));
    let events = cast(&mut arena, 0, "test_rift", 1);
    assert_eq!(at(&arena, 1), spot);
    assert_eq!(
        changes(&events),
        [(0, spot, AnchorChange::Consumed(SpellId::named("test_rift")))]
    );
}

#[test]
fn a_hub_player_leaving_drops_every_anchor() {
    let mut hub = Arena::hub();
    let actor = hub.join().unwrap();
    let at = hub.fighters[actor].position;
    let anchor = Anchor {
        kind: tear(),
        centre: at,
        remaining_ticks: 100,
        flare: None,
    };
    hub.fighters[actor].anchors = vec![
        anchor,
        Anchor {
            flare: Some(Flare {
                spell: SpellId::named("test_collapse"),
                remaining_ticks: 3,
            }),
            ..anchor
        },
    ];
    let events = hub.leave(actor).unwrap();
    assert_eq!(
        changes(&events),
        [
            (actor, (at.x, at.z), AnchorChange::Dropped),
            (actor, (at.x, at.z), AnchorChange::Dropped),
        ]
    );
    assert!(hub.fighters[actor].anchors.is_empty());
}
