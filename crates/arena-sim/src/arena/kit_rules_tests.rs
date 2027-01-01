//! The rules the class redesign's kits are written with (ADR 0231), each
//! on its `test_melee` fixtures; amounts and times come from the data.

use super::*;
use crate::data::ticks;
use crate::map::fixture;

/// A `team_size` match of the melee fixture in a line 1.2 m apart (even
/// actors one team, odd the other), auto attacks and critical strikes off.
fn arena_of(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
        fighter.facing = if actor % 2 == 0 { 32_768 } else { 0 };
    }
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
    arena
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

/// Casts with the GCD cleared, the cooldown as it stands.
fn press(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    arena.fighters[actor].gcd_remaining = 0;
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell: spell(key),
        target: Some(target),
    }])
}

/// Casts with the GCD and the cooldown cleared; it must not be refused.
fn cast(arena: &mut Arena, actor: usize, key: &str, target: usize) -> Vec<ArenaEvent> {
    arena.fighters[actor].cooldowns[spell(key).index()] = 0;
    let events = press(arena, actor, key, target);
    assert_eq!(refusal(&events), None, "{key}: {events:?}");
    events
}

fn refusal(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn aura(arena: &Arena, bearer: usize, key: &str, caster: usize) -> Option<Aura> {
    arena.fighters[bearer]
        .auras
        .iter()
        .find(|aura| aura.spell == spell(key) && aura.caster == caster)
        .copied()
}

fn held(arena: &Arena, actor: usize, resource: Resource) -> u32 {
    arena.fighters[actor].resource(resource)
}

fn set(arena: &mut Arena, actor: usize, resource: Resource, value: u32) {
    let slot = arena.fighters[actor].class_kit().slot(resource).unwrap();
    arena.fighters[actor].resources.as_mut_slice()[slot] = value;
}

/// The arena restored from its state steps and hashes as it does.
fn replays(arena: &Arena, ticks: u32) {
    let mut a = arena.clone();
    let mut b = Arena::restore(fixture(), a.tick(), a.fighters.clone(), None)
        .expect("a state the rules reach is valid");
    b.set_auto_attacks(false);
    assert_eq!(a.state_hash(), b.state_hash());
    for _ in 0..ticks {
        assert_eq!(a.step(&[]), b.step(&[]));
        assert_eq!(a.state_hash(), b.state_hash());
    }
}

// Renewal.

#[test]
fn a_recast_in_the_last_seconds_adds_the_full_duration_and_rewards_once() {
    let mut arena = arena_of(1);
    cast(&mut arena, 0, "test_wither", 1);
    let full = ticks(12_000);
    let within = ticks(3_000);
    // One tick early: the recast only starts over.
    while aura(&arena, 1, "test_wither", 0).unwrap().remaining_ticks > within + 1 {
        idle(&mut arena, 1);
    }
    let mut early = arena.clone();
    cast(&mut early, 0, "test_wither", 1);
    assert_eq!(
        aura(&early, 1, "test_wither", 0).unwrap().remaining_ticks,
        full - 1
    );
    assert_eq!(held(&early, 0, Resource::Momentum), 0);
    assert!(aura(&early, 0, "test_kindled", 0).is_none());
    // In the window: what is left is kept, and the caster is rewarded.
    idle(&mut arena, 1);
    cast(&mut arena, 0, "test_wither", 1);
    assert_eq!(
        aura(&arena, 1, "test_wither", 0).unwrap().remaining_ticks,
        full + within - 1
    );
    assert_eq!(held(&arena, 0, Resource::Momentum), 5);
    assert!(aura(&arena, 0, "test_kindled", 0).is_some());
    replays(&arena, 60);
    // Again at once: no second reward, and no time beyond a full one.
    cast(&mut arena, 0, "test_wither", 1);
    assert_eq!(
        aura(&arena, 1, "test_wither", 0).unwrap().remaining_ticks,
        full - 1
    );
    assert_eq!(held(&arena, 0, Resource::Momentum), 5);
}

#[test]
fn a_renewed_damage_over_time_loses_no_pulse() {
    let mut arena = arena_of(1);
    let pulses = |events: &[ArenaEvent]| {
        events
            .iter()
            .filter(|event| {
                matches!(event, ArenaEvent::Hit { source: Source::Periodic(of), .. } if *of == spell("test_wither"))
            })
            .count()
    };
    let mut events = cast(&mut arena, 0, "test_wither", 1);
    events.extend(idle(&mut arena, ticks(10_000)));
    events.extend(cast(&mut arena, 0, "test_wither", 1));
    events.extend(idle(&mut arena, ticks(14_000) + 5));
    assert_eq!(pulses(&events), 12, "two full durations");
    assert!(aura(&arena, 1, "test_wither", 0).is_none());
}

#[test]
fn only_the_casters_own_aura_renews_and_a_refused_recast_gives_nothing() {
    let mut arena = arena_of(2);
    cast(&mut arena, 0, "test_wither", 1);
    idle(&mut arena, ticks(10_000));
    // A friend's cast lands its own aura.
    cast(&mut arena, 2, "test_wither", 1);
    assert_eq!(held(&arena, 2, Resource::Momentum), 0);
    assert!(aura(&arena, 2, "test_kindled", 2).is_none());
    // The target immune to harmful effects: nothing renewed.
    cast(&mut arena, 1, "test_seal", 1);
    let before = aura(&arena, 1, "test_wither", 0).unwrap().remaining_ticks;
    cast(&mut arena, 0, "test_wither", 1);
    assert!(aura(&arena, 1, "test_wither", 0).is_none_or(|held| held.remaining_ticks <= before));
    assert_eq!(held(&arena, 0, Resource::Momentum), 0);
}

// A proc with a choice.

/// What `key`'s hits on `target` dealt.
fn dealt(events: &[ArenaEvent], key: &str, target: usize) -> Vec<u32> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                target: unit,
                damage,
                source: Source::Spell(of) | Source::Periodic(of),
                ..
            } if of == spell(key) && unit == target => Some(damage),
            _ => None,
        })
        .collect()
}

#[test]
fn a_choice_changes_each_ability_its_own_way_and_any_one_spends_it() {
    let mut arena = arena_of(1);
    // Without it: a cast time, a requirement, a cost.
    assert!(refusal(&press(&mut arena, 0, "test_omen_brand", 1)).is_some());
    assert!(refusal(&press(&mut arena, 0, "test_omen_tithe", 1)).is_some());
    cast(&mut arena, 0, "test_omen_gift", 0);
    idle(&mut arena, 1);
    assert!(aura(&arena, 0, "test_omen", 0).is_some());

    // An instant bolt of double damage.
    let mut bolt = arena.clone();
    let events = cast(&mut bolt, 0, "test_omen_bolt", 1);
    assert_eq!(dealt(&events, "test_omen_bolt", 1), [2_000]);
    assert!(aura(&bolt, 0, "test_omen", 0).is_none(), "spent");
    cast(&mut bolt, 0, "test_omen_bolt", 1);
    assert!(bolt.fighters[0].active_cast.is_some(), "a cast again");
    // The rest of the choice is gone with it.
    idle(&mut bolt, ticks(2_000) + 2);
    assert!(refusal(&press(&mut bolt, 0, "test_omen_brand", 1)).is_some());

    // The brand without its requirement, during its own cooldown, which
    // runs on as it was.
    let mut brand = arena.clone();
    brand.fighters[0].cooldowns[spell("test_omen_brand").index()] = 100;
    let events = press(&mut brand, 0, "test_omen_brand", 1);
    assert_eq!(dealt(&events, "test_omen_brand", 1), [500]);
    assert_eq!(
        brand.fighters[0].cooldowns[spell("test_omen_brand").index()],
        99
    );
    assert!(aura(&brand, 0, "test_omen", 0).is_none());
    set(&mut brand, 0, Resource::Momentum, 60);
    assert!(refusal(&press(&mut brand, 0, "test_omen_brand", 1)).is_some());

    // The tithe free.
    let events = cast(&mut arena, 0, "test_omen_tithe", 1);
    assert_eq!(dealt(&events, "test_omen_tithe", 1), [1_000]);
    assert!(aura(&arena, 0, "test_omen", 0).is_none());
    replays(&arena, 30);
}

#[test]
fn a_choices_brand_starts_no_cooldown() {
    let mut arena = arena_of(1);
    cast(&mut arena, 0, "test_omen_gift", 0);
    idle(&mut arena, 1);
    press(&mut arena, 0, "test_omen_brand", 1);
    assert_eq!(
        arena.fighters[0].cooldowns[spell("test_omen_brand").index()],
        0
    );
    // So it follows at once by its own rules, which start one.
    set(&mut arena, 0, Resource::Momentum, 60);
    assert_eq!(refusal(&press(&mut arena, 0, "test_omen_brand", 1)), None);
    assert_eq!(held(&arena, 0, Resource::Momentum), 60, "spends none");
    assert_eq!(
        arena.fighters[0].cooldowns[spell("test_omen_brand").index()],
        ticks(8_000) - 1
    );
}

#[test]
fn a_cast_begun_before_the_choice_neither_gains_from_it_nor_spends_it() {
    let mut arena = arena_of(1);
    cast(&mut arena, 0, "test_omen_bolt", 1);
    idle(&mut arena, 5);
    let omen = Aura {
        spell: spell("test_omen"),
        effect: 0,
        caster: 0,
        remaining_ticks: ticks(8_000),
        amount: 0,
    };
    arena.fighters[0].auras.apply(omen);
    let events = idle(&mut arena, ticks(2_000));
    assert_eq!(dealt(&events, "test_omen_bolt", 1), [1_000]);
    assert!(aura(&arena, 0, "test_omen", 0).is_some());
}

#[test]
fn an_effect_reads_the_resource_held_before_its_cast_paid() {
    let mut arena = arena_of(1);
    for (held, damage) in [(79, 1_000), (80, 1_500), (100, 1_500)] {
        set(&mut arena, 0, Resource::Momentum, held);
        let events = cast(&mut arena, 0, "test_omen_tithe", 1);
        assert_eq!(dealt(&events, "test_omen_tithe", 1), [damage], "{held}");
    }
}

#[test]
fn a_procs_chance_is_rolled_from_the_match_and_replays() {
    let given = |seed: u64| {
        let mut arena = arena_of(1);
        arena.set_seed(seed);
        cast(&mut arena, 0, "test_omens", 0);
        let mut count = 0;
        for _ in 0..4 {
            let mut events = cast(&mut arena, 0, "test_wither", 1);
            events.extend(idle(&mut arena, ticks(12_000) + 2));
            count += events
                .iter()
                .filter(|event| {
                    matches!(event, ArenaEvent::AuraApplied { spell: of, .. } | ArenaEvent::AuraRefreshed { spell: of, .. } if *of == spell("test_omen"))
                })
                .count();
        }
        count
    };
    let counts: Vec<_> = (1..=8).map(given).collect();
    assert_eq!(counts, (1..=8).map(given).collect::<Vec<_>>());
    let all: usize = counts.iter().sum();
    // 8 matches of 24 pulses, half of them expected.
    assert!((70..=122).contains(&all), "{counts:?}");
}

// A mark used up by the next blow.

#[test]
fn the_next_blow_uses_up_the_mark_and_gains_what_its_own_data_says() {
    let mut arena = arena_of(1);
    let events = cast(&mut arena, 0, "test_scald_blow", 1);
    assert_eq!(dealt(&events, "test_scald_blow", 1), [1_000], "no mark");
    cast(&mut arena, 0, "test_scald", 1);
    assert!(aura(&arena, 1, "test_scald", 0).is_some());
    let events = cast(&mut arena, 0, "test_scald_blow", 1);
    assert_eq!(dealt(&events, "test_scald_blow", 1), [2_200]);
    assert!(aura(&arena, 1, "test_scald", 0).is_none());
    assert!(events.iter().any(|event| matches!(
        event,
        ArenaEvent::AuraRemoved { spell: of, reason: AuraRemoval::Consumed, .. } if *of == spell("test_scald")
    )));
    let events = cast(&mut arena, 0, "test_scald_blow", 1);
    assert_eq!(
        dealt(&events, "test_scald_blow", 1),
        [1_000],
        "one blow only"
    );
    // Unused it fades, dealing nothing.
    cast(&mut arena, 0, "test_scald", 1);
    let events = idle(&mut arena, ticks(6_000));
    assert!(dealt(&events, "test_scald", 1).is_empty());
    assert!(aura(&arena, 1, "test_scald", 0).is_none());
}

#[test]
fn only_its_casters_blow_uses_a_mark_and_an_area_gains_only_on_the_marked() {
    let mut arena = arena_of(2);
    cast(&mut arena, 0, "test_scald", 1);
    arena.fighters[2].facing = 0;
    let events = cast(&mut arena, 2, "test_scald_blow", 1);
    assert_eq!(
        dealt(&events, "test_scald_blow", 1),
        [1_000],
        "a friend's mark"
    );
    assert!(aura(&arena, 1, "test_scald", 0).is_some());
    let events = cast(&mut arena, 0, "test_scald_sweep", 0);
    assert_eq!(dealt(&events, "test_scald_sweep", 1), [3_400]);
    assert_eq!(dealt(&events, "test_scald_sweep", 3), [1_900]);
    assert!(aura(&arena, 1, "test_scald", 0).is_none());
}

#[test]
fn a_blow_that_does_not_land_leaves_the_mark() {
    // Parried.
    let mut arena = arena_of(1);
    cast(&mut arena, 0, "test_scald", 1);
    cast(&mut arena, 1, "test_guard", 1);
    let events = cast(&mut arena, 0, "test_scald_blow", 1);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Parried { .. })),
        "{events:?}"
    );
    assert!(aura(&arena, 1, "test_scald", 0).is_some());
    // Immune.
    let mut arena = arena_of(1);
    cast(&mut arena, 0, "test_scald", 1);
    cast(&mut arena, 1, "test_seal", 1);
    cast(&mut arena, 0, "test_scald_blow", 1);
    assert!(aura(&arena, 1, "test_scald", 0).is_some());
}

// A delayed curse.

#[test]
fn a_delayed_curse_deals_its_damage_and_a_share_of_its_casters() {
    let mut arena = arena_of(2);
    cast(&mut arena, 0, "test_strike", 1);
    cast(&mut arena, 0, "test_knell", 1);
    cast(&mut arena, 0, "test_strike", 1);
    cast(&mut arena, 2, "test_strike", 1);
    // Its caster's 7,500 since it landed; not the blow before, not the
    // friend's.
    assert_eq!(aura(&arena, 1, "test_knell", 0).unwrap().amount, 7_500);
    replays(&arena, ticks(8_000) + 5);
    let mut events = Vec::new();
    while aura(&arena, 1, "test_knell", 0).is_some() {
        assert!(
            dealt(&events, "test_knell", 1).is_empty(),
            "only as it ends"
        );
        events.extend(arena.step(&[]));
    }
    assert_eq!(dealt(&events, "test_knell", 1), [1_500 + 1_500]);
    // Alone it deals its base.
    cast(&mut arena, 1, "test_knell", 0);
    let events = idle(&mut arena, ticks(8_000) + 2);
    assert_eq!(dealt(&events, "test_knell", 0), [1_500]);
}

#[test]
fn a_delayed_curse_counts_damage_over_time_and_what_shields_took() {
    let mut arena = arena_of(1);
    cast(&mut arena, 0, "test_knell", 1);
    cast(&mut arena, 0, "test_wither", 1);
    idle(&mut arena, ticks(2_000));
    assert_eq!(aura(&arena, 1, "test_knell", 0).unwrap().amount, 400);
    arena.fighters[1].auras.apply(Aura {
        spell: spell("test_ward"),
        effect: 0,
        caster: 1,
        remaining_ticks: 100,
        amount: 7_000,
    });
    cast(&mut arena, 0, "test_strike", 1);
    assert_eq!(aura(&arena, 1, "test_knell", 0).unwrap().amount, 7_900);
}

/// Puts `key`'s first effect on `bearer` by `caster`, as if just cast.
fn put(arena: &mut Arena, bearer: usize, key: &str, caster: usize, amount: u32) {
    arena.fighters[bearer].auras.apply(Aura {
        spell: spell(key),
        effect: 0,
        caster,
        remaining_ticks: 30,
        amount,
    });
}

/// The share is of damage dealt: what raised or lowered that damage as it
/// was dealt does so once, and nothing held as the curse ends does again.
#[test]
fn a_delayed_curses_share_takes_no_modifier_a_second_time() {
    let ends = |modify: &dyn Fn(&mut Arena)| {
        let mut arena = arena_of(1);
        cast(&mut arena, 0, "test_knell", 1);
        cast(&mut arena, 0, "test_strike", 1);
        idle(&mut arena, ticks(7_000));
        arena.fighters[1].health = 30_000;
        modify(&mut arena);
        replays(&arena, 60);
        let events = idle(&mut arena, ticks(1_000) + 2);
        (dealt(&events, "test_knell", 1), arena.fighters[1].health)
    };
    // 1,500 of its own and 20% of 7,500.
    assert_eq!(ends(&|_| {}), (vec![1_500 + 1_500], 27_000));
    // +25% dealt, then +20% taken: only its own damage grows.
    let fervor = |arena: &mut Arena| put(arena, 0, "fervor", 0, 0);
    assert_eq!(ends(&fervor).0, [1_875 + 1_500]);
    let ruin = |arena: &mut Arena| put(arena, 1, "mark_of_ruin", 0, 0);
    assert_eq!(ends(&ruin).0, [1_800 + 1_500]);
    // A shield takes its part of both.
    let ward = |arena: &mut Arena| put(arena, 1, "test_ward", 1, 2_000);
    assert_eq!(ends(&ward), (vec![1_000], 29_000));
    // An immunity refuses all of it.
    let seal = |arena: &mut Arena| put(arena, 1, "test_seal", 1, 0);
    assert_eq!(ends(&seal), (Vec::new(), 30_000));
}

/// A modifier held while the damage was dealt is in the share, once.
#[test]
fn a_delayed_curse_counts_the_damage_as_it_was_dealt() {
    let mut arena = arena_of(1);
    cast(&mut arena, 0, "test_knell", 1);
    put(&mut arena, 1, "mark_of_ruin", 0, 0);
    cast(&mut arena, 0, "test_strike", 1);
    assert_eq!(aura(&arena, 1, "test_knell", 0).unwrap().amount, 9_000);
    let events = idle(&mut arena, ticks(8_000) + 2);
    assert_eq!(dealt(&events, "test_knell", 1), [1_500 + 1_800]);
}

#[test]
fn a_dispelled_curse_pays_its_caster_and_deals_nothing() {
    let mut arena = arena_of(2);
    cast(&mut arena, 0, "test_knell", 1);
    cast(&mut arena, 0, "test_strike", 1);
    // Onto the friend who takes it even by a dispel that carries effects.
    cast(&mut arena, 3, "test_shoulder", 1);
    assert!(aura(&arena, 1, "test_knell", 0).is_none());
    assert!(aura(&arena, 3, "test_knell", 0).is_none());
    assert_eq!(held(&arena, 0, Resource::Momentum), 5);
    let events = idle(&mut arena, ticks(8_000) + 2);
    assert!(dealt(&events, "test_knell", 1).is_empty());
    // Run out undispelled it pays nothing.
    set(&mut arena, 0, Resource::Momentum, 0);
    cast(&mut arena, 0, "test_knell", 1);
    idle(&mut arena, ticks(8_000) + 2);
    assert_eq!(held(&arena, 0, Resource::Momentum), 0);
}

// Values that follow a resource.

#[test]
fn in_its_stance_a_held_resource_raises_damage_dealt_or_lowers_damage_taken() {
    let mut arena = arena_of(1);
    let strike = |arena: &mut Arena, from: usize, to: usize| {
        let events = cast(arena, from, "test_strike", to);
        arena.fighters[to].health = 30_000;
        dealt(&events, "test_strike", to)[0]
    };
    set(&mut arena, 0, Resource::Momentum, 69);
    assert_eq!(strike(&mut arena, 0, 1), 7_500, "no stance");
    cast(&mut arena, 0, "test_coldeye", 0);
    assert_eq!(held(&arena, 0, Resource::Momentum), 59);
    // Five whole tens.
    assert_eq!(strike(&mut arena, 0, 1), 7_500 * 115 / 100);
    assert_eq!(strike(&mut arena, 1, 0), 7_500, "only what it deals");
    replays(&arena, 30);
    // It lasts past any timer, until cast again, for its cost again.
    idle(&mut arena, ticks(60_000));
    assert!(aura(&arena, 0, "test_coldeye", 0).is_some());
    set(&mut arena, 0, Resource::Momentum, 59);
    cast(&mut arena, 0, "test_coldeye", 0);
    assert!(aura(&arena, 0, "test_coldeye", 0).is_none());
    assert_eq!(held(&arena, 0, Resource::Momentum), 49);
    assert_eq!(strike(&mut arena, 0, 1), 7_500);
    // The other stance guards, and only its own fighter.
    cast(&mut arena, 0, "test_boneward", 0);
    assert_eq!(strike(&mut arena, 1, 0), 7_500 * 88 / 100);
    assert_eq!(strike(&mut arena, 0, 1), 7_500);
    // Nothing held, nothing changed.
    set(&mut arena, 0, Resource::Momentum, 9);
    assert_eq!(strike(&mut arena, 1, 0), 7_500);
}

#[test]
fn above_a_threshold_a_share_of_health_burns_each_second() {
    let mut arena = arena_of(1);
    let burn = |arena: &mut Arena| {
        let events = idle(arena, ticks(5_000));
        dealt(&events, "test_scorch", 0)
    };
    set(&mut arena, 0, Resource::Energy, 80);
    assert!(burn(&mut arena).is_empty());
    set(&mut arena, 0, Resource::Energy, 81);
    let burns = burn(&mut arena);
    assert!((4..=5).contains(&burns.len()), "{burns:?}");
    assert!(burns.iter().all(|&damage| damage == 300), "{burns:?}");
    // Never the last health (which then mends out of combat).
    arena.fighters[0].health = 200;
    let lowest = (0..ticks(2_000))
        .map(|_| {
            idle(&mut arena, 1);
            arena.fighters[0].health
        })
        .min();
    assert_eq!(lowest, Some(1));
    replays(&arena, 60);
    set(&mut arena, 0, Resource::Energy, 41);
    assert!(burn(&mut arena).len() <= 1);
}

#[test]
fn a_resource_held_up_by_an_aura_never_falls_below_it() {
    let mut arena = arena_of(1);
    set(&mut arena, 0, Resource::Energy, 100);
    cast(&mut arena, 0, "test_vigil", 0);
    idle(&mut arena, 2);
    assert!(aura(&arena, 0, "test_scorch", 0).is_none(), "no burn");
    cast(&mut arena, 0, "test_vent", 1);
    assert_eq!(held(&arena, 0, Resource::Energy), 80);
    cast(&mut arena, 0, "test_vent", 1);
    assert_eq!(held(&arena, 0, Resource::Energy), 80);
    // One holding less loses nothing, and still needs the cost.
    set(&mut arena, 0, Resource::Energy, 45);
    cast(&mut arena, 0, "test_vent", 1);
    assert_eq!(held(&arena, 0, Resource::Energy), 45);
    set(&mut arena, 0, Resource::Energy, 39);
    assert!(refusal(&press(&mut arena, 0, "test_vent", 1)).is_some());
    idle(&mut arena, ticks(12_000));
    set(&mut arena, 0, Resource::Energy, 100);
    cast(&mut arena, 0, "test_vent", 1);
    assert_eq!(held(&arena, 0, Resource::Energy), 60);
}

// Damage raised by each of the caster's auras.

#[test]
fn each_of_the_casters_named_auras_raises_the_damage_by_a_percent() {
    let mut arena = arena_of(2);
    let spike = |arena: &mut Arena| {
        let events = cast(arena, 0, "test_spike", 1);
        dealt(&events, "test_spike", 1)[0]
    };
    assert_eq!(spike(&mut arena), 1_000);
    cast(&mut arena, 2, "test_rot", 1);
    assert_eq!(spike(&mut arena), 1_000, "a friend's curse");
    cast(&mut arena, 0, "test_wither", 1);
    assert_eq!(spike(&mut arena), 1_250);
    cast(&mut arena, 0, "test_rot", 1);
    cast(&mut arena, 0, "test_knell", 1);
    assert_eq!(spike(&mut arena), 1_750);
}

// An extra pulse.

#[test]
fn an_extra_pulse_strikes_at_once_and_leaves_the_aura_its_time() {
    let mut arena = arena_of(2);
    let events = cast(&mut arena, 0, "test_shard", 1);
    assert!(dealt(&events, "test_wither", 1).is_empty(), "no aura");
    cast(&mut arena, 2, "test_wither", 1);
    let events = cast(&mut arena, 0, "test_shard", 1);
    assert!(dealt(&events, "test_wither", 1).is_empty(), "a friend's");
    cast(&mut arena, 0, "test_wither", 1);
    idle(&mut arena, 10);
    let before = aura(&arena, 1, "test_wither", 0).unwrap().remaining_ticks;
    let events = cast(&mut arena, 0, "test_shard", 1);
    assert_eq!(dealt(&events, "test_shard", 1), [500]);
    assert_eq!(dealt(&events, "test_wither", 1), [400]);
    assert_eq!(
        aura(&arena, 1, "test_wither", 0).unwrap().remaining_ticks,
        before - 1
    );
    replays(&arena, 60);
}

// A gain from each enemy bearing an aura.

#[test]
fn each_enemy_bearing_the_aura_gives_on_its_own_clock_which_waits_without_it() {
    let mut arena = arena_of(2);
    let momentum = |arena: &Arena| held(arena, 0, Resource::Momentum);
    cast(&mut arena, 0, "test_rot", 1);
    idle(&mut arena, ticks(2_000) - 1);
    cast(&mut arena, 0, "test_rot", 3);
    idle(&mut arena, ticks(6_000) - 1);
    assert_eq!(momentum(&arena), 0);
    idle(&mut arena, 1);
    assert_eq!(momentum(&arena), 3, "the first enemy's 8 s");
    idle(&mut arena, ticks(2_000) - 1);
    assert_eq!(momentum(&arena), 3);
    idle(&mut arena, 1);
    assert_eq!(momentum(&arena), 6, "the second's");
    replays(&arena, ticks(10_000));

    // Casting it again neither resets nor hurries a clock; a gap stops it.
    let mut arena = arena_of(1);
    cast(&mut arena, 0, "test_rot", 1);
    idle(&mut arena, ticks(5_000) - 1);
    cast(&mut arena, 0, "test_rot", 1);
    idle(&mut arena, ticks(1_000) - 1);
    arena.fighters[1].auras.clear();
    idle(&mut arena, ticks(4_000));
    assert_eq!(held(&arena, 0, Resource::Momentum), 0);
    cast(&mut arena, 0, "test_rot", 1);
    idle(&mut arena, ticks(2_000) - 1);
    assert_eq!(held(&arena, 0, Resource::Momentum), 0);
    idle(&mut arena, 1);
    assert_eq!(held(&arena, 0, Resource::Momentum), 3, "6 s and 2 s");
}

#[test]
fn a_fallen_enemys_clock_is_forgotten() {
    let mut arena = arena_of(2);
    cast(&mut arena, 0, "test_rot", 1);
    idle(&mut arena, 5);
    assert!(!arena.fighters[0].ledger.is_empty());
    arena.fighters[1].health = 1;
    cast(&mut arena, 0, "test_strike", 1);
    idle(&mut arena, 1);
    assert!(arena.fighters[0].ledger.is_empty());
}

// A fear the caster's own curses cannot break.

#[test]
fn the_casters_own_curses_wait_while_its_own_fear_holds_the_unit() {
    let mut arena = arena_of(2);
    cast(&mut arena, 0, "test_wither", 1);
    cast(&mut arena, 0, "test_knell", 1);
    cast(&mut arena, 2, "test_wither", 1);
    cast(&mut arena, 0, "test_dread", 1);
    let left = |arena: &Arena, key: &str, caster: usize| {
        aura(arena, 1, key, caster).unwrap().remaining_ticks
    };
    let mine = (
        left(&arena, "test_wither", 0),
        left(&arena, "test_knell", 0),
    );
    let friends = left(&arena, "test_wither", 2);
    let fear = |arena: &Arena| aura(arena, 1, "test_dread", 0).is_some();
    let mut held_for = 0;
    let mut hits = Vec::new();
    while fear(&arena) && held_for < 400 {
        hits.extend(arena.step(&[]));
        held_for += 1;
        if fear(&arena) {
            assert_eq!(
                (
                    left(&arena, "test_wither", 0),
                    left(&arena, "test_knell", 0)
                ),
                mine
            );
        }
    }
    assert!(held_for > ticks(5_000), "the fear lasts: {held_for}");
    assert!(
        left(&arena, "test_wither", 2) < friends,
        "a friend's goes on"
    );
    assert!(!hits.iter().any(|event| matches!(
        event,
        ArenaEvent::Hit {
            actor: 0,
            source: Source::Periodic(_),
            ..
        }
    )));
    replays(&arena, 30);
    // Then they go on, no pulse lost.
    let events = idle(&mut arena, ticks(12_000) + 2);
    let pulses = events
        .iter()
        .filter(|event| matches!(event, ArenaEvent::Hit { actor: 0, source: Source::Periodic(of), .. } if *of == spell("test_wither")))
        .count();
    assert_eq!(pulses, 6);
}

#[test]
fn a_waiting_curse_gives_no_extra_pulse() {
    let mut arena = arena_of(1);
    cast(&mut arena, 0, "test_wither", 1);
    cast(&mut arena, 0, "test_dread", 1);
    let events = cast(&mut arena, 0, "test_shard", 1);
    assert!(dealt(&events, "test_wither", 1).is_empty());
}

// Counters that grow with play.

/// The points of `actor`'s counter `key`.
fn points(arena: &Arena, actor: usize, key: &str) -> u32 {
    aura(arena, actor, key, actor).map_or(0, |aura| aura.amount)
}

/// Keeps `actor`'s Test Rot on `target` for `ticks` by casting it again.
fn keep_rot(arena: &mut Arena, actor: usize, target: usize, ticks: u32) {
    for tick in 0..ticks {
        if tick % 90 == 0 {
            cast(arena, actor, "test_rot", target);
        } else {
            idle(arena, 1);
        }
        arena.fighters[target].health = arena.fighters[target].max_health();
    }
}

#[test]
fn an_aura_kept_without_a_gap_raises_a_counter_up_to_its_top() {
    let mut arena = arena_of(1);
    let every = ticks(4_000);
    keep_rot(&mut arena, 0, 1, every);
    assert_eq!(points(&arena, 0, "test_dirge"), 0);
    idle(&mut arena, 1);
    assert_eq!(points(&arena, 0, "test_dirge"), 1);
    replays(&arena, 200);
    let plain = arena_of(1).fighters[0].cast_ticks(spell("test_pallor"));
    assert_eq!(plain, 60);
    assert_eq!(arena.fighters[0].cast_ticks(spell("test_pallor")), 58);
    keep_rot(&mut arena, 0, 1, every * 7);
    assert_eq!(points(&arena, 0, "test_dirge"), 5, "never above its top");
    assert_eq!(arena.fighters[0].cast_ticks(spell("test_pallor")), 50);
    // A cast begun at that speed is a state the rules accept.
    cast(&mut arena, 0, "test_pallor", 1);
    replays(&arena, 60);
    // It shows as one aura and no one can cancel or dispel it.
    let shown = arena.fighters[0].auras.iter();
    assert_eq!(
        shown
            .filter(|aura| aura.spell == spell("test_dirge"))
            .count(),
        1
    );
    assert!(!crate::auras::cancellable(spell("test_dirge"), 0));
}

#[test]
fn a_gap_starts_the_wait_over_and_running_out_costs_a_level() {
    let mut arena = arena_of(2);
    keep_rot(&mut arena, 0, 1, ticks(8_000) + 1);
    assert_eq!(points(&arena, 0, "test_dirge"), 2);
    // Running out on one enemy while another bears it costs nothing.
    cast(&mut arena, 0, "test_rot", 3);
    while aura(&arena, 1, "test_rot", 0).is_some() {
        idle(&mut arena, 1);
    }
    let mut risen = points(&arena, 0, "test_dirge");
    assert!(aura(&arena, 3, "test_rot", 0).is_some());
    assert!(risen >= 3);
    while aura(&arena, 3, "test_rot", 0).is_some() {
        risen = points(&arena, 0, "test_dirge");
        idle(&mut arena, 1);
    }
    assert_eq!(points(&arena, 0, "test_dirge"), risen - 1);
    // The wait begins anew, and a friend's aura does not count.
    cast(&mut arena, 2, "test_rot", 1);
    idle(&mut arena, ticks(5_000));
    assert_eq!(points(&arena, 0, "test_dirge"), risen - 1);
    cast(&mut arena, 0, "test_rot", 1);
    idle(&mut arena, ticks(4_000) - 1);
    assert_eq!(points(&arena, 0, "test_dirge"), risen - 1);
    idle(&mut arena, 1);
    assert_eq!(points(&arena, 0, "test_dirge"), risen);
}

#[test]
fn an_interrupt_costs_a_level_and_a_cancelled_cast_none() {
    let mut arena = arena_of(1);
    keep_rot(&mut arena, 0, 1, ticks(4_000) + 1);
    cast(&mut arena, 0, "test_pallor", 1);
    arena.step(&[ArenaCommand::CancelCast { actor: 0 }]);
    assert_eq!(points(&arena, 0, "test_dirge"), 1);
    cast(&mut arena, 0, "test_pallor", 1);
    let events = cast(&mut arena, 1, "test_kick", 0);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::CastInterrupted { actor: 0, .. }))
    );
    // Its last level gone, so is the buff.
    assert!(aura(&arena, 0, "test_dirge", 0).is_none());
    assert!(events.iter().any(|event| matches!(event,
        ArenaEvent::AuraRemoved { spell: of, reason: AuraRemoval::Consumed, .. }
            if *of == spell("test_dirge"))));
}

#[test]
fn at_the_top_a_spell_also_hits_a_second_enemy_that_bears_the_curse() {
    let mut arena = arena_of(3);
    let bolt = |arena: &mut Arena| {
        let mut events = cast(arena, 0, "test_pallor", 1);
        events.extend(idle(arena, 62));
        [1, 3, 5].map(|unit| dealt(&events, "test_pallor", unit).len())
    };
    keep_rot(&mut arena, 0, 1, ticks(16_000) + 1);
    cast(&mut arena, 0, "test_rot", 5);
    assert_eq!(points(&arena, 0, "test_dirge"), 4);
    assert_eq!(bolt(&mut arena), [1, 0, 0]);
    keep_rot(&mut arena, 0, 1, ticks(4_000));
    assert_eq!(points(&arena, 0, "test_dirge"), 5);
    cast(&mut arena, 0, "test_rot", 5);
    // Enemy 3 stands nearer but bears nothing.
    assert_eq!(bolt(&mut arena), [1, 0, 1]);
}

#[test]
fn venting_in_time_tempers_once_for_each_rise() {
    let mut arena = arena_of(1);
    let energy = |arena: &mut Arena, value| set(arena, 0, Resource::Energy, value);
    // No rise, no level: it was never at 81.
    energy(&mut arena, 70);
    cast(&mut arena, 0, "test_vent", 1);
    assert_eq!(points(&arena, 0, "test_temper"), 0);
    // 75 to 85, then vented in time; venting on gives no more.
    energy(&mut arena, 75);
    cast(&mut arena, 0, "test_stoke", 0);
    idle(&mut arena, 30);
    replays(&arena, 200);
    cast(&mut arena, 0, "test_vent", 1);
    assert_eq!(points(&arena, 0, "test_temper"), 1);
    energy(&mut arena, 60);
    cast(&mut arena, 0, "test_vent", 1);
    assert_eq!(points(&arena, 0, "test_temper"), 1);
    // Too late.
    energy(&mut arena, 75);
    cast(&mut arena, 0, "test_stoke", 0);
    idle(&mut arena, ticks(5_000));
    cast(&mut arena, 0, "test_vent", 1);
    assert_eq!(points(&arena, 0, "test_temper"), 1);
    // Blows and shields are 5% stronger a level.
    let events = cast(&mut arena, 0, "test_shard", 1);
    assert_eq!(dealt(&events, "test_shard", 1), [525]);
    cast(&mut arena, 0, "test_scute", 0);
    assert_eq!(aura(&arena, 0, "test_scute", 0).unwrap().amount, 1_050);
    // Two more, then a full bar costs two, once.
    for _ in 0..2 {
        energy(&mut arena, 75);
        cast(&mut arena, 0, "test_stoke", 0);
        cast(&mut arena, 0, "test_vent", 1);
    }
    assert_eq!(points(&arena, 0, "test_temper"), 3);
    energy(&mut arena, 95);
    cast(&mut arena, 0, "test_stoke", 0);
    assert_eq!(points(&arena, 0, "test_temper"), 1);
    cast(&mut arena, 0, "test_stoke", 0);
    assert_eq!(points(&arena, 0, "test_temper"), 1, "it was full already");
}

#[test]
fn uses_make_stages_that_all_go_after_a_pause() {
    let mut arena = arena_of(1);
    let cut = |arena: &mut Arena| {
        arena.fighters[1].health = arena.fighters[1].max_health();
        dealt(&cast(arena, 0, "test_cut", 1), "test_cut", 1)[0]
    };
    for _ in 0..5 {
        assert_eq!(cut(&mut arena), 1_000);
    }
    assert_eq!(points(&arena, 0, "test_gloam"), 5);
    for _ in 0..5 {
        assert_eq!(cut(&mut arena), 1_100);
    }
    for _ in 0..5 {
        assert_eq!(cut(&mut arena), 1_200);
    }
    assert_eq!(cut(&mut arena), 1_500);
    assert_eq!(points(&arena, 0, "test_gloam"), 15, "no use above the top");
    replays(&arena, 60);
    // A cut in time keeps it all; 20 s without one loses it all.
    idle(&mut arena, ticks(20_000) - 62);
    cut(&mut arena);
    idle(&mut arena, ticks(20_000) - 1);
    assert_eq!(points(&arena, 0, "test_gloam"), 15);
    idle(&mut arena, 1);
    assert!(aura(&arena, 0, "test_gloam", 0).is_none());
    assert_eq!(cut(&mut arena), 1_000);
}

#[test]
fn counters_end_with_their_bearer_and_wait_for_no_one_dead() {
    let mut arena = arena_of(2);
    cast(&mut arena, 0, "test_rot", 1);
    idle(&mut arena, ticks(3_000));
    // The bearer falls: a gap, but no loss.
    arena.fighters[1].health = 1;
    cast(&mut arena, 0, "test_cut", 1);
    assert_eq!(arena.fighters[1].health, 0);
    idle(&mut arena, ticks(2_000));
    assert_eq!(points(&arena, 0, "test_dirge"), 0);
    assert_eq!(points(&arena, 0, "test_gloam"), 1);
    arena.fighters[0].health = 1;
    cast(&mut arena, 3, "test_cut", 0);
    assert!(arena.fighters[0].auras.is_empty());
    assert!(arena.fighters[0].ledger.is_empty());
    idle(&mut arena, 2);
    assert!(arena.fighters[0].auras.is_empty());
}

// When an ally is in danger.

#[test]
fn an_ally_falling_low_near_the_bearer_fires_its_proc_once_in_its_wait() {
    let mut arena = arena_of(3);
    let percent = |arena: &mut Arena, unit: usize, percent: u32, over: u32| {
        arena.fighters[unit].health = arena.fighters[unit].max_health() * percent / 100 + over;
    };
    cast(&mut arena, 0, "test_lookout", 0);
    // From 35% and a little to below it; the watcher's own fall is not an
    // ally's, nor is an enemy's.
    for unit in 0..3 {
        percent(&mut arena, unit, 35, 500);
    }
    cast(&mut arena, 1, "test_cut", 0);
    cast(&mut arena, 2, "test_cut", 1);
    assert_eq!(held(&arena, 0, Resource::Momentum), 0);
    cast(&mut arena, 1, "test_cut", 2);
    assert_eq!(held(&arena, 0, Resource::Momentum), 7);
    replays(&arena, 60);
    // Struck again below it, and another ally within the wait: nothing.
    percent(&mut arena, 4, 35, 500);
    cast(&mut arena, 1, "test_cut", 2);
    cast(&mut arena, 1, "test_cut", 4);
    assert_eq!(held(&arena, 0, Resource::Momentum), 7);
    // After the wait, but out of reach, or killed outright: nothing.
    idle(&mut arena, ticks(20_000));
    set(&mut arena, 0, Resource::Momentum, 0);
    let near = arena.fighters[2].position;
    arena.fighters[2].position.x -= 15_000;
    percent(&mut arena, 2, 35, 500);
    cast(&mut arena, 1, "test_cut", 2);
    arena.fighters[2].position = near;
    percent(&mut arena, 4, 35, 0);
    arena.fighters[4].health = 900;
    cast(&mut arena, 1, "test_cut", 4);
    assert_eq!(arena.fighters[4].health, 0);
    assert_eq!(held(&arena, 0, Resource::Momentum), 0);
    // And once more in reach.
    percent(&mut arena, 2, 35, 500);
    cast(&mut arena, 1, "test_cut", 2);
    assert_eq!(held(&arena, 0, Resource::Momentum), 7);
}

#[test]
fn a_proc_for_a_low_ally_may_help_that_ally() {
    let mut arena = arena_of(2);
    cast(&mut arena, 0, "test_lookout", 0);
    arena.fighters[2].health = arena.fighters[2].max_health() / 5 + 500;
    cast(&mut arena, 1, "test_cut", 2);
    assert!(aura(&arena, 2, "test_lookout", 0).is_some());
    assert!(
        aura(&arena, 1, "test_lookout", 0).is_none(),
        "nothing for who struck it"
    );
}

// A slow on running away.

/// How far `actor` goes in one tick along `(x, z)`, looking that way.
fn stride(arena: &Arena, actor: usize, x: i16, z: i16, facing: u16) -> i64 {
    let mut arena = arena.clone();
    let from = arena.fighters[actor].position;
    arena.step(&[
        ArenaCommand::Face { actor, facing },
        ArenaCommand::Move { actor, x, z },
    ]);
    from.distance_squared(arena.fighters[actor].position)
        .isqrt()
}

#[test]
fn a_slow_on_running_away_holds_only_steps_away_from_its_caster() {
    let mut arena = arena_of(1);
    // Enemy 1 stands on the +z side of its caster.
    arena.fighters[1].position.z += 5_000;
    let (away, toward, side) = ((0, 1_000, 32_768), (0, -1_000, 0), (1_000, 0, 49_152));
    let go = |arena: &Arena, (x, z, facing)| stride(arena, 1, x, z, facing);
    let full = go(&arena, away);
    cast(&mut arena, 0, "test_tether", 1);
    let slowed = i64::from(MOVE_PER_TICK) * 60 / 100;
    assert!((go(&arena, away) - slowed).abs() <= 1);
    assert_eq!(go(&arena, toward), full);
    assert_eq!(go(&arena, side), full);
    // Inside and outside of the 120 degrees: 50 and 70 off straight away.
    assert!(go(&arena, (766, 643, 32_768)) < full - 10);
    assert!((go(&arena, (940, 342, 32_768)) - full).abs() <= 1);
    // Backing away is backward and away: both hold.
    let backward = i64::from(crate::data::CombatData::embedded().rules().backward_percent);
    assert!((go(&arena, (0, 1_000, 0)) - slowed * backward / 100).abs() <= 1);
    // The caster passes to the other side: now the other way is away.
    arena.fighters[0].position.z += 10_000;
    assert_eq!(go(&arena, away), full);
    assert!((go(&arena, toward) - slowed).abs() <= 1);
    // It is a slow for what asks or frees.
    assert!(arena.fighters[1].auras.snared());
    replays(&arena, 30);
    // Its caster is not slowed.
    assert_eq!(stride(&arena, 0, 0, 1_000, 32_768), full);
}

// Hits that other hits add.

#[test]
fn what_is_spent_on_the_bearer_of_an_aura_makes_it_hit_again() {
    let mut arena = arena_of(2);
    set(&mut arena, 0, Resource::Momentum, 100);
    // Nothing without the aura, or on someone else.
    let events = cast(&mut arena, 0, "test_pike", 1);
    assert!(dealt(&events, "test_maw", 1).is_empty());
    cast(&mut arena, 0, "test_maw", 1);
    let events = cast(&mut arena, 0, "test_pike", 3);
    assert!(dealt(&events, "test_maw", 1).is_empty());
    assert!(dealt(&events, "test_maw", 3).is_empty());
    // Two points, 900 each, in one blow; a free spell adds nothing.
    let events = cast(&mut arena, 0, "test_pike", 1);
    assert_eq!(dealt(&events, "test_maw", 1), [1_800]);
    let events = cast(&mut arena, 0, "test_cut", 1);
    assert!(dealt(&events, "test_maw", 1).is_empty());
    // An ally's spending is not the caster's.
    set(&mut arena, 2, Resource::Momentum, 50);
    let events = cast(&mut arena, 2, "test_pike", 1);
    assert!(dealt(&events, "test_maw", 1).is_empty());
    // A finisher counts all it spent: more than the 30,000 left to lose.
    set(&mut arena, 0, Resource::Momentum, 43);
    arena.fighters[1].health = arena.fighters[1].max_health();
    let events = cast(&mut arena, 0, "test_sever", 1);
    assert_eq!(dealt(&events, "test_maw", 1).len(), 1);
    assert_eq!(arena.fighters[1].health, 0);
    // Nobody can buy a bite with a refused cast.
    let mut arena = arena_of(1);
    cast(&mut arena, 0, "test_maw", 1);
    let events = press(&mut arena, 0, "test_pike", 1);
    assert!(refusal(&events).is_some());
    assert!(dealt(&events, "test_maw", 1).is_empty());
}

#[test]
fn a_hit_in_the_casters_zone_reaches_the_others_there_for_a_share() {
    let mut arena = arena_of(3);
    // Enemies 1 and 3 stand in it, 5 far off, and friends beside them.
    arena.fighters[5].position.x -= 12_000;
    let point = arena.fighters[3].position;
    let pike = |arena: &mut Arena, target: usize| {
        set(arena, 0, Resource::Momentum, 10);
        let events = cast(arena, 0, "test_pike", target);
        [1, 2, 3, 5].map(|unit| dealt(&events, "test_pike", unit))
    };
    assert_eq!(pike(&mut arena, 1), [vec![1_000], vec![], vec![], vec![]]);
    arena.fighters[0].gcd_remaining = 0;
    let events = arena.step(&[ArenaCommand::CastAt {
        actor: 0,
        spell: spell("test_mire"),
        point,
    }]);
    assert_eq!(refusal(&events), None);
    idle(&mut arena, 2);
    assert_eq!(
        pike(&mut arena, 1),
        [vec![1_000], vec![], vec![500], vec![]]
    );
    // Damage only: the wound is the target's alone.
    assert!(aura(&arena, 1, "test_pike", 0).is_some());
    assert!(aura(&arena, 3, "test_pike", 0).is_none());
    replays(&arena, 20);
    // At someone outside it nothing is shared; nor in a friend's zone.
    assert_eq!(pike(&mut arena, 5), [vec![], vec![], vec![], vec![1_000]]);
    set(&mut arena, 2, Resource::Momentum, 10);
    let events = cast(&mut arena, 2, "test_pike", 1);
    assert!(dealt(&events, "test_pike", 3).is_empty());
    // It ends with the zone.
    idle(&mut arena, ticks(6_000));
    assert_eq!(pike(&mut arena, 1), [vec![1_000], vec![], vec![], vec![]]);
}
