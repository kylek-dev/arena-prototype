//! The companion, relays and the mirror (ADR 0111): a persistent
//! companion that regrows, its orders and leash, abilities relayed from its
//! position, its moves, areas centred on a unit, the shade that repeats its
//! owner's blows, and the Ghoul that holds without clawing. The melee
//! fixture's companion spells are the subjects; amounts come from the data.

use super::*;
use crate::map::fixture;
use crate::spells::SummonId;
use crate::summons::{Order, UNTIL_REPLACED};

/// A match of the melee fixture, `team_size` a side, standing in a line a
/// little apart (even actors one team, odd the other).
fn fixture_match(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
    }
    arena
}

fn try_cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let spell = SpellId::named(spell);
    turn_to(arena, actor, target);
    let fighter = &mut arena.fighters[actor];
    fighter.gcd_remaining = 0;
    fighter.cooldowns[spell.index()] = 0;
    arena.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target: Some(target),
    }])
}

fn cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let events = try_cast(arena, actor, spell, target);
    assert!(rejection(&events).is_none(), "{events:?}");
    events
}

fn rejection(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn hound_kind() -> SummonId {
    SummonId::named("test_hound").unwrap()
}

fn shade_kind() -> SummonId {
    SummonId::named("test_shade").unwrap()
}

fn ghoul_kind() -> SummonId {
    SummonId::named("test_ghoul").unwrap()
}

fn summoned(events: &[ArenaEvent]) -> Vec<usize> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Summoned { unit, .. } => Some(unit),
            _ => None,
        })
        .collect()
}

fn despawned(events: &[ArenaEvent]) -> Vec<(usize, Despawn)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Despawned { actor, why } => Some((actor, why)),
            _ => None,
        })
        .collect()
}

fn hits(events: &[ArenaEvent], from: usize, to: usize) -> Vec<u32> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Hit {
                actor,
                target,
                damage,
                ..
            } if actor == from && target == to => Some(damage),
            _ => None,
        })
        .collect()
}

fn heals(events: &[ArenaEvent], to: usize) -> u32 {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed { target, amount, .. } if target == to => Some(amount),
            _ => None,
        })
        .sum()
}

/// Raises `owner`'s Test Hound, returning its actor.
fn call_hound(arena: &mut Arena, owner: usize) -> usize {
    let raised = summoned(&cast(arena, owner, "test_call_hound", owner));
    assert_eq!(raised.len(), 1);
    raised[0]
}

fn place(arena: &mut Arena, actor: usize, x: i32, z: i32) {
    arena.fighters[actor].position = Position { x, z };
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
}

fn gap(arena: &Arena, a: usize, b: usize) -> u64 {
    arena.fighters[a]
        .position
        .distance_squared(arena.fighters[b].position)
        .unsigned_abs()
        .isqrt()
}

#[test]
fn a_companion_has_the_full_pool_and_no_lifetime_and_never_keeps_a_team_in() {
    let mut arena = fixture_match(1);
    let hound = call_hound(&mut arena, 0);
    let def = hound_kind().unit();
    assert!(def.is_companion());
    let rules = crate::data::CombatData::embedded().rules();
    assert_eq!(def.max_health, rules.summons.reference_health);
    assert_eq!(arena.fighters[hound].health, def.max_health);
    // Long past any summon's lifetime, it stands.
    let events = idle(&mut arena, 30 * 60);
    assert!(despawned(&events).is_empty());
    assert_eq!(companion_of(&arena.fighters, 0, hound_kind()), Some(hound));
    // Its owner falls: it goes too, and the round is the other team's.
    arena.fighters[0].health = 1;
    let events = cast(&mut arena, 1, "test_cleave", 0);
    assert!(despawned(&events).contains(&(hound, Despawn::OwnerDied)));
    assert_eq!(arena.result(), Some(RoundResult::Won { team: 1 }));
    // Gone with its owner, it never regrows.
    let unit = arena.fighters[hound].unit.unwrap();
    assert!(!unit.awaits_regrowth(arena.fighters[hound].health));
}

#[test]
fn a_killed_companion_holds_its_place_and_regrows_beside_its_owner() {
    let mut arena = fixture_match(1);
    let hound = call_hound(&mut arena, 0);
    arena.fighters[hound].health = 1;
    let events = cast(&mut arena, 1, "test_cleave", hound);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Died { actor, .. } if actor == hound
    )));
    assert!(despawned(&events).is_empty(), "a killed companion waits");
    let died_at = arena.tick();
    let unit = arena.fighters[hound].unit.unwrap();
    assert!(unit.awaits_regrowth(0));
    assert!(valid_fighters(&arena.fighters));
    // Its place is held: a Ghoul rises elsewhere.
    let ghoul = summoned(&cast(&mut arena, 0, "test_raise", 0));
    assert_ne!(ghoul, vec![hound]);
    // The owner walks off; the hound regrows beside it after its time.
    place(&mut arena, 0, 30_000, 0);
    let regrow = hound_kind().unit().companion.unwrap().regrow_ticks;
    let mut events = Vec::new();
    for _ in 0..regrow + 2 {
        if !events.is_empty() {
            break;
        }
        events = arena
            .step(&[])
            .into_iter()
            .filter(|event| matches!(event, ArenaEvent::Regrown { .. }))
            .collect();
    }
    assert_eq!(
        events,
        vec![ArenaEvent::Regrown {
            actor: 0,
            unit: hound
        }]
    );
    assert_eq!(arena.tick(), died_at + u64::from(regrow));
    let fighter = &arena.fighters[hound];
    assert_eq!(fighter.health, hound_kind().unit().max_health);
    assert_eq!(fighter.unit.unwrap().order, Order::Free);
    assert!(gap(&arena, 0, hound) <= 2 * BODY_RADIUS as u64 + 1);
}

#[test]
fn a_new_companion_replaces_one_waiting_and_that_one_never_regrows() {
    let mut arena = fixture_match(1);
    let first = call_hound(&mut arena, 0);
    arena.fighters[first].health = 1;
    cast(&mut arena, 1, "test_cleave", first);
    let second = call_hound(&mut arena, 0);
    assert!(
        !arena.fighters[first]
            .unit
            .unwrap()
            .awaits_regrowth(arena.fighters[first].health)
            || first == second
    );
    let regrow = hound_kind().unit().companion.unwrap().regrow_ticks;
    let events = idle(&mut arena, regrow + 2);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Regrown { .. }))
    );
    assert_eq!(companion_of(&arena.fighters, 0, hound_kind()), Some(second));
}

#[test]
fn a_companion_takes_less_and_least_from_areas() {
    let mut arena = fixture_match(1);
    let hound = call_hound(&mut arena, 0);
    place(&mut arena, hound, 45_000, -27_000);
    let cleave = hits(&cast(&mut arena, 1, "test_cleave", hound), 1, hound);
    let burst = hits(&cast(&mut arena, 1, "test_burst", hound), 1, hound);
    // 1,800 less 30%; 1,500 less 50%.
    assert_eq!(cleave, vec![1_260]);
    assert_eq!(burst, vec![750]);
}

#[test]
fn send_the_hound_harries_an_enemy_guards_an_ally_and_heels_on_the_caster() {
    let mut arena = fixture_match(2);
    let hound = call_hound(&mut arena, 0);
    let order = |arena: &Arena| {
        let unit = arena.fighters[hound].unit.unwrap();
        (unit.order, unit.order_until)
    };
    cast(&mut arena, 0, "test_send", 1);
    assert_eq!(order(&arena), (Order::Attack { target: 1 }, UNTIL_REPLACED));
    cast(&mut arena, 0, "test_send", 2);
    assert_eq!(order(&arena), (Order::Guard { ally: 2 }, UNTIL_REPLACED));
    cast(&mut arena, 0, "test_send", 0);
    assert_eq!(order(&arena), (Order::Free, 0));
    // Harrying ends once its target is past the leash from the owner.
    cast(&mut arena, 0, "test_send", 1);
    place(&mut arena, 1, 45_000, 15_000);
    arena.step(&[]);
    assert_eq!(order(&arena), (Order::Free, 0));
}

#[test]
fn a_heeling_companion_follows_and_bites_an_enemy_engaged_with_its_owner() {
    let mut arena = fixture_match(1);
    arena.set_auto_attacks(true);
    let hound = call_hound(&mut arena, 0);
    // The owner fights enemy 1 in weapon reach: the hound joins in.
    place(&mut arena, 1, 45_000, -28_500);
    arena.fighters[1].engaged = crate::auto_attacks::on(0);
    cast(&mut arena, 0, "test_cleave", 1);
    let events = idle(&mut arena, 120);
    assert!(!hits(&events, hound, 1).is_empty(), "the hound bit");
    // The owner walks far off with no one near: the hound follows.
    place(&mut arena, 1, 10_000, 30_000);
    place(&mut arena, 0, 45_000, 0);
    idle(&mut arena, 300);
    let follow = u64::from(hound_kind().unit().follow_mm);
    assert!(
        gap(&arena, 0, hound) <= follow + 2 * BODY_RADIUS as u64,
        "{}",
        gap(&arena, 0, hound)
    );
}

#[test]
fn an_always_relay_needs_its_companion_in_control_and_measures_from_it() {
    let mut arena = fixture_match(1);
    // No hound: refused.
    let events = try_cast(&mut arena, 0, "test_bowl", 1);
    assert_eq!(rejection(&events), Some(Rejection::NoCompanion));
    let hound = call_hound(&mut arena, 0);
    // The enemy far from the caster but near the hound.
    place(&mut arena, 0, 45_000, -30_000);
    place(&mut arena, hound, 45_000, 6_000);
    place(&mut arena, 1, 45_000, 15_000);
    assert_eq!(
        relay_via(
            &arena.fighters,
            &arena.layout,
            0,
            1,
            SpellId::named("test_bowl")
        ),
        Some(hound)
    );
    let events = cast(&mut arena, 0, "test_bowl", 1);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::ControlApplied {
            target: 1,
            control: Control::Stun,
            ..
        }
    )));
    // The hound leaps to it, not the caster.
    idle(&mut arena, 5);
    assert!(
        gap(&arena, hound, 1) <= 1_000 + 2 * BODY_RADIUS as u64,
        "{}",
        gap(&arena, hound, 1)
    );
    assert_eq!(
        arena.fighters[0].position,
        Position {
            x: 45_000,
            z: -30_000
        }
    );
    // A stunned hound carries nothing.
    idle(&mut arena, 90);
    cast(&mut arena, 1, "test_bash", hound);
    let events = try_cast(&mut arena, 0, "test_bowl", 1);
    assert_eq!(rejection(&events), Some(Rejection::NoCompanion));
}

#[test]
fn a_fallback_relay_reaches_past_the_casters_range_and_sight_through_the_companion() {
    let mut arena = fixture_match(2);
    let spell = SpellId::named("test_relay_mend");
    // Ally 2 out of the caster's 30 m.
    place(&mut arena, 2, 45_000, 15_000);
    arena.fighters[2].health -= 5_000;
    let events = try_cast(&mut arena, 0, "test_relay_mend", 2);
    assert_eq!(rejection(&events), Some(Rejection::OutOfRange));
    let hound = call_hound(&mut arena, 0);
    // Guarding the ally, it stays by it through the cast.
    place(&mut arena, 2, 45_000, 5_000);
    cast(&mut arena, 0, "test_send", 2);
    place(&mut arena, 2, 45_000, 15_000);
    place(&mut arena, hound, 45_000, 13_000);
    assert_eq!(
        relay_via(&arena.fighters, &arena.layout, 0, 2, spell),
        Some(hound)
    );
    cast(&mut arena, 0, "test_relay_mend", 2);
    let events = idle(&mut arena, 35);
    assert_eq!(heals(&events, 2), 3_000);
    // In the caster's own range the heal does not go through the hound.
    place(&mut arena, 2, 45_000, -20_000);
    assert_eq!(relay_via(&arena.fighters, &arena.layout, 0, 2, spell), None);
    // Out of the hound's 15 m too: refused.
    place(&mut arena, 2, 45_000, 25_000);
    place(&mut arena, hound, 45_000, 0);
    let events = try_cast(&mut arena, 0, "test_relay_mend", 2);
    assert_eq!(rejection(&events), Some(Rejection::OutOfRange));
}

#[test]
fn a_relayed_ring_moves_with_the_companion_and_never_picks_it() {
    let mut arena = fixture_match(2);
    let hound = call_hound(&mut arena, 0);
    // Ally 2 by the hound, guarding it, far from the caster.
    cast(&mut arena, 0, "test_send", 2);
    place(&mut arena, 0, 45_000, -30_000);
    place(&mut arena, hound, 45_000, 10_000);
    place(&mut arena, 2, 45_000, 12_000);
    for actor in [0, 2, hound] {
        arena.fighters[actor].health -= 3_000;
    }
    cast(&mut arena, 0, "test_oath", 0);
    let area = arena.fighters[0].areas[0];
    assert_eq!(area.anchor, Some(hound));
    let events = idle(&mut arena, 40);
    assert!(heals(&events, 2) > 0);
    assert_eq!(heals(&events, hound), 0, "the ring never picks its anchor");
    assert_eq!(heals(&events, 0), 0, "the caster is 40 m off");
    // It follows the hound.
    place(&mut arena, hound, 45_000, 0);
    arena.step(&[]);
    assert_eq!(
        arena.fighters[0].areas[0].centre,
        arena.fighters[hound].position
    );
    // The hound falling mid-ring: it carries on around the caster, who
    // it now heals.
    arena.fighters[hound].health = 0;
    let events = idle(&mut arena, 40);
    let area = arena.fighters[0].areas[0];
    assert_eq!(area.anchor, Some(0));
    assert_eq!(area.centre, arena.fighters[0].position);
    assert!(heals(&events, 0) > 0);
    // With the hound down it falls back to the caster.
    let mut other = fixture_match(1);
    cast(&mut other, 0, "test_oath", 0);
    assert_eq!(other.fighters[0].areas[0].anchor, None);
    assert_eq!(
        other.fighters[0].areas[0].centre,
        other.fighters[0].position
    );
}

#[test]
fn trade_ground_swaps_with_the_companion_in_range_and_rising_lands_beside_it() {
    let mut arena = fixture_match(1);
    let hound = call_hound(&mut arena, 0);
    place(&mut arena, hound, 45_000, 0);
    let me = arena.fighters[0].position;
    cast(&mut arena, 0, "test_trade", 0);
    // The hound heeled a step toward its owner as they traded.
    assert!(
        arena.fighters[0].position.z > -1_000,
        "{:?}",
        arena.fighters[0].position
    );
    assert!(
        arena.fighters[hound]
            .position
            .distance_squared(me)
            .unsigned_abs()
            <= 1_000u64.pow(2),
        "{:?}",
        arena.fighters[hound].position
    );
    // Past 40 m: refused.
    place(&mut arena, 0, 45_000, -30_000);
    place(&mut arena, hound, 45_000, 15_000);
    let events = try_cast(&mut arena, 0, "test_trade", 0);
    assert_eq!(rejection(&events), Some(Rejection::OutOfRange));
    // Rising lands the caster beside its hound.
    cast(&mut arena, 0, "test_rise", 0);
    assert!(gap(&arena, 0, hound) <= 1_000 + 2 * BODY_RADIUS as u64);
    // With no hound, nothing happens.
    let mut alone = fixture_match(1);
    let at = alone.fighters[0].position;
    cast(&mut alone, 0, "test_rise", 0);
    assert_eq!(alone.fighters[0].position, at);
}

#[test]
fn gnaw_away_takes_a_shield_from_an_enemy_by_the_companion() {
    let mut arena = fixture_match(1);
    let hound = call_hound(&mut arena, 0);
    cast(&mut arena, 1, "test_ward", 1);
    assert!(
        !arena.fighters[1]
            .auras
            .shields_in_order(crate::data::ConsumeOrder::Oldest)
            .is_empty()
    );
    place(&mut arena, 0, 45_000, -30_000);
    place(&mut arena, hound, 45_000, 10_000);
    place(&mut arena, 1, 45_000, 14_000);
    let events = cast(&mut arena, 0, "test_gnaw", 1);
    assert!(
        events.iter().any(|event| matches!(
            *event,
            ArenaEvent::Dispelled {
                actor: 0,
                target: 1,
                ..
            }
        )),
        "{events:?}"
    );
    assert!(
        arena.fighters[1]
            .auras
            .shields_in_order(crate::data::ConsumeOrder::Oldest)
            .is_empty()
    );
}

#[test]
fn the_shade_repeats_its_owners_listed_blows_on_its_target_and_cannot_be_targeted() {
    let mut arena = fixture_match(1);
    arena.set_auto_attacks(true);
    place(&mut arena, 1, 45_000, -28_500);
    let events = cast(&mut arena, 0, "test_umbral", 1);
    let shade = summoned(&events)[0];
    assert_eq!(arena.fighters[shade].unit.unwrap().kind, shade_kind());
    assert_eq!(
        arena.fighters[shade].unit.unwrap().order,
        Order::Attack { target: 1 }
    );
    // Untargetable: an enemy's cast at it is refused.
    let events = try_cast(&mut arena, 1, "test_cleave", shade);
    assert!(rejection(&events).is_some());
    // Test Cleave's 1,800 is repeated at 40%, as the shade's.
    let events = cast(&mut arena, 0, "test_cleave", 1);
    let blow = hits(&events, 0, 1);
    assert_eq!(blow.len(), 1);
    assert_eq!(hits(&events, shade, 1), vec![blow[0] * 40 / 100]);
    // Another ability is not repeated, and it never swings itself.
    let events = cast(&mut arena, 0, "test_burst", 1);
    let events: Vec<_> = events.into_iter().chain(idle(&mut arena, 60)).collect();
    assert!(hits(&events, shade, 1).is_empty());
    // It fades once its target is past its leash from the owner.
    place(&mut arena, 1, 45_000, 0);
    let events = arena.step(&[]);
    assert!(despawned(&events).contains(&(shade, Despawn::Expired)));
}

/// The shade's copies are its own damage categories (ADR 0111, amended:
/// Umbral Double's Shadow), not the repeated blow's: with the target's
/// ally taking part of each blow on it (a Shade Pact) and 20% more Shadow
/// damage, the part of the owner's Physical Test Cleave moved to the ally
/// lands as it was moved, the shade's Shadow part 20% higher.
#[test]
fn the_shade_copies_as_its_own_damage_categories() {
    let mut arena = fixture_match(2);
    let shade = summoned(&cast(&mut arena, 0, "test_umbral", 1))[0];
    // Unit 3 takes part of each blow on its ally 1, and more Shadow damage.
    cast(&mut arena, 3, "test_shade_pact", 1);
    cast(&mut arena, 0, "test_challenge", 3);
    let events = cast(&mut arena, 0, "test_cleave", 1);
    let moved = |dealer: usize| {
        events
            .iter()
            .find_map(|event| match *event {
                ArenaEvent::Transferred {
                    actor,
                    to: 3,
                    amount,
                    ..
                } if actor == dealer => Some(amount),
                _ => None,
            })
            .expect("a part moved to the ally")
    };
    // The owner's Physical part lands as moved.
    assert_eq!(hits(&events, 0, 3), vec![moved(0)]);
    // The shade's Shadow part takes the ally's Shadow vulnerability.
    let shadow = hits(&events, shade, 3);
    assert_eq!(shadow.len(), 1);
    assert!(shadow[0] > moved(shade), "{events:?}");
    let raised = crate::auras::aura_spec(SpellId::named("test_challenge"), 1)
        .map(|spec| match spec.effect {
            crate::auras::AuraEffect::DamageTaken(percent, _) => i32::from(percent),
            _ => panic!("a damage-taken modifier"),
        })
        .unwrap();
    assert_eq!(
        shadow[0],
        crate::auras::modified_damage(moved(shade), 0, raised)
    );
}

/// An area's copy is on the unit its cast names only (the user's decision
/// 4: Twilight Reel's main target): Test Reel cast at the shade's target
/// is repeated there; cast at its neighbour, the splash on the shade's
/// target is not.
#[test]
fn the_shade_repeats_an_areas_blow_on_the_cast_target_only() {
    let mut arena = fixture_match(2);
    let shade = summoned(&cast(&mut arena, 0, "test_umbral", 1))[0];
    // 1 and 3 stand 2.4 m apart, within Test Reel's 3 m.
    let events = cast(&mut arena, 0, "test_reel", 1);
    let main = hits(&events, 0, 1);
    assert_eq!(main.len(), 1);
    assert_eq!(hits(&events, 0, 3).len(), 1);
    assert_eq!(hits(&events, shade, 1), vec![main[0] * 40 / 100]);
    assert!(hits(&events, shade, 3).is_empty());
    // Cast at 3: 1 takes the splash, the shade repeats nothing.
    let events = cast(&mut arena, 0, "test_reel", 3);
    assert_eq!(hits(&events, 0, 1).len(), 1);
    assert!(hits(&events, shade, 1).is_empty(), "{events:?}");
}

/// A target immune to the shade's categories refuses its copy (`Immune`,
/// nothing dealt) while the owner's blow of another category lands.
#[test]
fn an_immunity_to_the_shades_categories_refuses_its_copy() {
    let mut arena = fixture_match(1);
    let shade = summoned(&cast(&mut arena, 0, "test_umbral", 1))[0];
    cast(&mut arena, 1, "test_shadow_ward", 1);
    let events = cast(&mut arena, 0, "test_cleave", 1);
    assert_eq!(hits(&events, 0, 1).len(), 1);
    assert!(hits(&events, shade, 1).is_empty());
    assert!(
        events.iter().any(|event| matches!(
            event,
            ArenaEvent::Immune { actor, target: 1, .. } if *actor == shade
        )),
        "{events:?}"
    );
}

#[test]
fn carrion_bloom_bursts_around_the_nearest_ghoul_and_spends_it() {
    let mut arena = fixture_match(2);
    // No ghoul: refused.
    let events = try_cast(&mut arena, 0, "test_bloom", 1);
    assert_eq!(rejection(&events), Some(Rejection::NoSummons));
    let ghoul = summoned(&cast(&mut arena, 0, "test_raise", 0))[0];
    let far = summoned(&cast(&mut arena, 0, "test_raise", 0))[0];
    // The owner beside its ghoul, which stays at heel.
    place(&mut arena, 0, 45_000, -2_000);
    place(&mut arena, ghoul, 45_000, 0);
    place(&mut arena, far, 45_000, -29_000);
    place(&mut arena, 1, 45_000, 2_000);
    place(&mut arena, 3, 45_000, 3_000);
    let events = cast(&mut arena, 0, "test_bloom", 1);
    assert!(despawned(&events).is_empty(), "it swells first");
    assert_eq!(arena.fighters[0].areas[0].anchor, Some(ghoul));
    let events = idle(&mut arena, 20);
    assert_eq!(hits(&events, 0, 1), vec![3_000], "{events:?}");
    assert_eq!(hits(&events, 0, 3), vec![3_000]);
    assert!(despawned(&events).contains(&(ghoul, Despawn::Consumed)));
    assert!(arena.fighters[far].health > 0);
    // A ghoul that falls while it swells bursts for nothing.
    let mut arena = fixture_match(1);
    let ghoul = summoned(&cast(&mut arena, 0, "test_raise", 0))[0];
    cast(&mut arena, 0, "test_bloom", 1);
    arena.fighters[ghoul].health = 1;
    cast(&mut arena, 1, "test_cleave", ghoul);
    let events = idle(&mut arena, 20);
    assert!(hits(&events, 0, 1).is_empty());
    assert!(arena.fighters[0].areas.is_empty());
}

#[test]
fn clutching_dead_holds_with_the_nearest_ghoul_which_does_not_claw() {
    let mut arena = fixture_match(1);
    arena.set_auto_attacks(true);
    let ghoul = summoned(&cast(&mut arena, 0, "test_raise", 0))[0];
    place(&mut arena, ghoul, 45_000, -27_000);
    place(&mut arena, 1, 45_000, -25_000);
    place(&mut arena, 0, 45_000, -40_000);
    cast(&mut arena, 0, "test_clutch", 1);
    let unit = arena.fighters[ghoul].unit.unwrap();
    assert_eq!(unit.order, Order::Hold { target: 1 });
    assert_eq!(arena.fighters[ghoul].unit.unwrap().kind, ghoul_kind());
    let events = idle(&mut arena, 100);
    assert!(
        hits(&events, ghoul, 1).is_empty(),
        "it holds, it does not claw"
    );
    // After the hold it claws again.
    let events = idle(&mut arena, 90);
    assert!(!hits(&events, ghoul, 1).is_empty());
}

#[test]
fn restores_and_hashes_cover_companions_waiting_and_anchored_areas() {
    let mut arena = fixture_match(2);
    let hound = call_hound(&mut arena, 0);
    cast(&mut arena, 0, "test_oath", 0);
    let other = call_hound(&mut arena, 1);
    arena.fighters[other].health = 1;
    cast(&mut arena, 0, "test_cleave", other);
    assert!(arena.fighters[other].unit.unwrap().awaits_regrowth(0));
    let mut restored = Arena::restore(fixture(), arena.tick(), arena.fighters.clone(), None)
        .unwrap()
        .with_seed(arena.seed());
    restored.set_auto_attacks(false);
    assert_eq!(restored.state_hash(), arena.state_hash());
    let regrow = hound_kind().unit().companion.unwrap().regrow_ticks;
    for _ in 0..regrow + 2 {
        let events = arena.step(&[]);
        assert_eq!(restored.step(&[]), events);
        assert_eq!(restored.state_hash(), arena.state_hash());
    }
    assert!(arena.fighters[other].health > 0);
    // Waiting differs from gone in the hash.
    let mut a = arena.clone();
    let mut b = arena.clone();
    a.fighters[hound].health = 0;
    b.fighters[hound].health = 0;
    a.fighters[hound].unit.as_mut().unwrap().expires += 30;
    assert_ne!(a.state_hash(), b.state_hash());
}

#[test]
fn carrion_bloom_measures_its_range_to_the_ghoul_not_the_target() {
    let mut arena = fixture_match(1);
    let ghoul = summoned(&cast(&mut arena, 0, "test_raise", 0))[0];
    // The enemy 45 m off, past the 40 m range; the ghoul 38 m off, 2 m
    // from it.
    place(&mut arena, 0, 45_000, -30_000);
    place(&mut arena, ghoul, 45_000, 8_000);
    place(&mut arena, 1, 45_000, 15_000);
    assert!(
        arena
            .check_cast(0, SpellId::named("test_bloom"), Some(1), None)
            .is_ok()
    );
    cast(&mut arena, 0, "test_bloom", 1);
    assert_eq!(arena.fighters[0].areas[0].anchor, Some(ghoul));
    // The ghoul past 40 m from the caster: refused for want of one.
    let mut far = fixture_match(1);
    let ghoul = summoned(&cast(&mut far, 0, "test_raise", 0))[0];
    place(&mut far, 0, 45_000, -30_000);
    place(&mut far, ghoul, 45_000, 12_000);
    place(&mut far, 1, 45_000, 14_000);
    let events = try_cast(&mut far, 0, "test_bloom", 1);
    assert_eq!(rejection(&events), Some(Rejection::NoSummons));
}

#[test]
fn a_fallback_relay_not_used_keeps_the_lag_compensated_check() {
    let mut arena = fixture_match(2);
    let hound = call_hound(&mut arena, 0);
    // The hound far from ally 2, so the heal would not go through it.
    place(&mut arena, hound, 10_000, -30_000);
    place(&mut arena, 0, 45_000, -30_000);
    // Ally 2 was at 29.5 m four ticks ago and is at 30.5 m now.
    arena.fighters[2].position = Position { x: 45_000, z: -500 };
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
    arena.fighters[2].position = Position { x: 45_000, z: 500 };
    for _ in 0..3 {
        arena.position_history.push(&arena.fighters);
    }
    arena.fighters[2].health -= 5_000;
    let spell = SpellId::named("test_relay_mend");
    assert_eq!(relay_via(&arena.fighters, &arena.layout, 0, 2, spell), None);
    let mut inputs = vec![ActorInput::default(); arena.fighters.len()];
    let action = Some(CastAction::Cast {
        spell,
        target: Some(2),
    });
    let mut present = arena.clone();
    inputs[0] = ActorInput {
        action,
        rewind_ticks: 0,
        ..ActorInput::default()
    };
    let events = present.advance(&inputs);
    assert_eq!(rejection(&events), Some(Rejection::OutOfRange));
    inputs[0].rewind_ticks = 4;
    let events = arena.advance(&inputs);
    assert!(rejection(&events).is_none(), "{events:?}");
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::CastStarted {
            actor: 0,
            target: Some(2),
            ..
        }
    )));
}

#[test]
fn companions_rise_as_the_round_starts_on_their_owners_parity() {
    // Only the class named has a companion: a 1v1 where only seat 1 does
    // needs a pad in place 2 (a gone summon of seat 0's team), the hound
    // in place 3; one where only seat 0 does takes place 2.
    for (classes, owner, place) in [
        ([Class::Test, Class::TestMelee], 1, 3),
        ([Class::TestMelee, Class::Test], 0, 2),
    ] {
        let mut arena = Arena::seated(fixture(), &classes).unwrap();
        arena.raise_companions_by(|class| (class == Class::TestMelee).then(hound_kind));
        assert_eq!(arena.fighters.len(), place + 1);
        assert_eq!(
            companion_of(&arena.fighters, owner, hound_kind()),
            Some(place)
        );
        let unit = arena.fighters[place].unit.unwrap();
        assert_eq!(unit.born, unit.expires, "no lifetime");
        assert_eq!(arena.fighters[place].health, hound_kind().unit().max_health);
        assert!(gap(&arena, owner, place) <= 2 * BODY_RADIUS as u64 + 1);
        if place == 3 {
            let pad = &arena.fighters[2];
            assert_eq!(pad.health, 0);
            assert!(!pad.unit.unwrap().awaits_regrowth(0));
        }
        assert!(valid_match_roster(&arena.fighters));
        assert!(valid_fighters(&arena.fighters));
        // It plays on like any summon: the restored arena matches.
        let mut restored = Arena::restore(fixture(), arena.tick(), arena.fighters.clone(), None)
            .unwrap()
            .with_seed(arena.seed());
        assert_eq!(restored.state_hash(), arena.state_hash());
        for _ in 0..30 {
            assert_eq!(restored.step(&[]), arena.step(&[]));
        }
        assert_eq!(restored.state_hash(), arena.state_hash());
    }
}

#[test]
fn a_timed_cast_through_the_companion_fails_when_it_falls_mid_cast() {
    // The fixture's Always relays are instant; a timed one is set going
    // directly (its checks at completion are the subject).
    let spell = SpellId::named("test_gnaw");
    let start = |arena: &mut Arena| {
        arena.fighters[0].active_cast = Some(ActiveCastState {
            spell,
            target: Some(1),
            point: None,
            remaining_ticks: 1,
            total_ticks: 10,
        });
    };
    let mut arena = fixture_match(1);
    let hound = call_hound(&mut arena, 0);
    place(&mut arena, hound, 45_000, -27_000);
    let mut standing = arena.clone();
    start(&mut standing);
    let events = standing.step(&[]);
    assert!(
        events.iter().any(|event| matches!(
            *event,
            ArenaEvent::CastCompleted { actor: 0, spell: done, .. } if done == spell
        )),
        "{events:?}"
    );
    // The hound gone before the cast completes: it fails, out of reach.
    arena.fighters[hound].health = 0;
    start(&mut arena);
    let events = arena.step(&[]);
    assert!(
        events.contains(&ArenaEvent::CastInterrupted {
            actor: 0,
            spell,
            reason: InterruptReason::OutOfRange,
            by: None,
        }),
        "{events:?}"
    );
}

#[test]
fn guarding_a_fallen_ally_returns_the_companion_to_heel() {
    let mut arena = fixture_match(2);
    let hound = call_hound(&mut arena, 0);
    cast(&mut arena, 0, "test_send", 2);
    assert_eq!(
        arena.fighters[hound].unit.unwrap().order,
        Order::Guard { ally: 2 }
    );
    arena.fighters[2].health = 0;
    arena.step(&[]);
    let unit = arena.fighters[hound].unit.unwrap();
    assert_eq!(unit.order, Order::Free);
    assert_eq!(unit.order_until, 0);
    assert!(unit.is_valid(arena.fighters.len()));
}

#[test]
fn the_shade_is_untargetable_by_its_own_side_and_its_areas_too() {
    let mut arena = fixture_match(1);
    place(&mut arena, 1, 45_000, -28_500);
    let shade = summoned(&cast(&mut arena, 0, "test_umbral", 1))[0];
    arena.fighters[shade].health -= 1;
    arena.fighters[0].health -= 3_000;
    // The owner's heal at it is refused.
    let events = try_cast(&mut arena, 0, "test_relay_mend", shade);
    assert_eq!(rejection(&events), Some(Rejection::Untargetable));
    // The owner's ring heals the owner beside it, never the shade.
    place(&mut arena, shade, 45_000, -29_500);
    cast(&mut arena, 0, "test_oath", 0);
    let events = idle(&mut arena, 40);
    assert!(heals(&events, 0) > 0);
    assert_eq!(heals(&events, shade), 0);
}

/// [`sees_for`], what bots read before they aim: a Fallback relay sees
/// from the companion when the caster's sight is blocked, a plain spell
/// from the caster, and an area around a summon (Carrion Bloom) always.
#[test]
fn sight_for_a_spell_is_read_as_the_server_reads_it() {
    let mut arena = fixture_match(2);
    let hound = call_hound(&mut arena, 0);
    let mut layout = arena.layout.clone();
    layout.pillars = vec![crate::map::Pillar {
        center: Position { x: 45_000, z: 0 },
        half_x: 2_000,
        half_z: 2_000,
    }];
    place(&mut arena, 0, 45_000, -10_000);
    place(&mut arena, 2, 45_000, 10_000);
    place(&mut arena, hound, 52_000, 8_000);
    let sees = |arena: &Arena, layout: &crate::map::Layout, spell: &str| {
        sees_for(&arena.fighters, layout, 0, 2, SpellId::named(spell))
    };
    assert!(
        sees(&arena, &layout, "test_relay_mend"),
        "through the hound"
    );
    assert!(!sees(&arena, &layout, "mend"), "the caster's own sight");
    assert!(
        sees(&arena, &layout, "carrion_bloom"),
        "the summon's to reach"
    );
    // The hound behind the pillar too: nothing sees the ally.
    place(&mut arena, hound, 45_000, -12_000);
    assert!(!sees(&arena, &layout, "test_relay_mend"));
    // Without the pillar the caster sees it itself.
    layout.pillars.clear();
    assert!(sees(&arena, &layout, "mend"));
}
