//! Links and bonds in matches (ADR 0113, matrix rows M49–M54): the bond's
//! leash and break time, its move on a recast and its end with its caster,
//! redirects before and after reductions (to the caster, the companion and
//! guarding summons) under their cap, one hop, the even split, heal echo
//! and overheal with the health-cost exclusion, health swaps and their
//! clamps and capped gain, leech, the bond-partner target, gains that do
//! not count moved hits, and determinism. The melee fixture's link spells
//! are the subjects; amounts come from the data, so retuning keeps the
//! tests true.

use super::*;
use crate::links::{Transfer, percent_of, split};
use crate::map::fixture;

/// A `team_size` match of the melee fixture, everyone a little apart on
/// open floor (even actors one team, odd the other), facing +z.
fn fixture_match(team_size: usize) -> Arena {
    let classes = vec![Class::TestMelee; team_size * 2];
    let mut arena = Arena::seated(fixture(), &classes).unwrap();
    arena.set_auto_attacks(false);
    // Exact health in every test (ADR 0191 has its own).
    arena.health_permille = 0;
    for (actor, fighter) in arena.fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 45_000,
            z: -30_000 + actor as i32 * 1_200,
        };
        fighter.facing = HALF_TURN;
    }
    arena
}

/// Faces +z (0 faces −z).
const HALF_TURN: u16 = 32_768;

fn try_cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) -> Vec<ArenaEvent> {
    let spell = SpellId::named(spell);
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
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    events
}

fn idle(arena: &mut Arena, ticks: u32) -> Vec<ArenaEvent> {
    (0..ticks).flat_map(|_| arena.step(&[])).collect()
}

fn rejection(events: &[ArenaEvent]) -> Option<Rejection> {
    events.iter().find_map(|event| match *event {
        ArenaEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
}

fn place(arena: &mut Arena, actor: usize, z: i32) {
    arena.fighters[actor].position = Position { x: 45_000, z };
    arena.position_history.clear();
    arena.position_history.push(&arena.fighters);
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

/// The amount of `key`'s first `Damage` or `Heal`, from the data.
fn amount(key: &str) -> u32 {
    spell(key)
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::Damage { amount, .. } | SpellEffect::Heal { amount, .. } => Some(amount),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} deals or heals"))
}

/// `key`'s link rules, from the data.
fn link(key: &str) -> crate::links::Link {
    spell(key)
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match *effect {
            SpellEffect::Link { rules, .. } => Some(rules),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{key} links"))
}

fn redirect_percent(key: &str) -> u32 {
    u32::from(link(key).redirect.expect("a redirect").percent)
}

/// Damage `actor` dealt `target`, by any source.
fn dealt(events: &[ArenaEvent], actor: usize, target: usize) -> u32 {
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
        .sum()
}

fn healed(events: &[ArenaEvent], target: usize) -> u32 {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Healed {
                target: to, amount, ..
            } if to == target => Some(amount),
            _ => None,
        })
        .sum()
}

/// Every `Transferred` in `events`: `(actor, from, to, amount, kind)`.
fn moved(events: &[ArenaEvent]) -> Vec<(usize, usize, usize, u32, Transfer)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::Transferred {
                actor,
                from,
                to,
                amount,
                kind,
                ..
            } => Some((actor, from, to, amount, kind)),
            _ => None,
        })
        .collect()
}

fn holds(arena: &Arena, unit: usize, key: &str, caster: usize) -> bool {
    arena.fighters[unit]
        .auras
        .iter()
        .any(|aura| aura.spell == spell(key) && aura.caster == caster)
}

fn removed(events: &[ArenaEvent], key: &str) -> Vec<(usize, AuraRemoval)> {
    events
        .iter()
        .filter_map(|event| match *event {
            ArenaEvent::AuraRemoved {
                target,
                spell: from,
                reason,
                ..
            } if from == spell(key) => Some((target, reason)),
            _ => None,
        })
        .collect()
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

fn slot(resource: Resource) -> usize {
    class_kit(Class::TestMelee).slot(resource).unwrap()
}

fn held(arena: &Arena, actor: usize, resource: Resource) -> u32 {
    arena.fighters[actor].resources.as_slice()[slot(resource)]
}

/// A delayed curse's share of damage dealt before (ADR 0231) moves over a
/// bond like the rest, and no one's modifiers change it.
#[test]
fn a_bond_moves_a_delayed_curses_share_unchanged() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 1, "test_knell", 2);
    cast(&mut arena, 0, "test_kinbond", 2);
    for (bearer, key, amount) in [
        (2, "test_knell", 10_000),
        (2, "mark_of_ruin", 0),
        (0, "mark_of_ruin", 0),
    ] {
        arena.fighters[bearer].auras.apply(Aura {
            spell: spell(key),
            effect: 0,
            caster: 1,
            remaining_ticks: 1,
            amount,
        });
    }
    let events: Vec<_> = (0..3).flat_map(|_| arena.step(&[])).collect();
    let percent = redirect_percent("test_kinbond");
    let (own, share) = (percent_of(1_500, percent), percent_of(2_000, percent));
    // 20% more of its own damage on each; the share as it was.
    assert_eq!(dealt(&events, 1, 0), own * 6 / 5 + share);
    assert_eq!(dealt(&events, 1, 2), (1_500 - own) * 6 / 5 + 2_000 - share);
    assert_eq!(
        moved(&events),
        vec![(1, 2, 0, own + share, Transfer::Redirected)]
    );
}

#[test]
fn a_bond_moves_a_share_of_each_blow_to_its_caster_before_the_allys_reductions() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_kinbond", 2);
    assert!(holds(&arena, 2, "test_kinbond", 0));
    let pulse = amount("pulse");
    let part = percent_of(pulse, redirect_percent("test_kinbond"));
    assert!(part > 0);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(dealt(&events, 1, 2), pulse - part);
    assert_eq!(dealt(&events, 1, 0), part, "credited to the dealer");
    assert_eq!(moved(&events), vec![(1, 2, 0, part, Transfer::Redirected)]);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Transferred { link: Some(link), .. } if link == spell("test_kinbond")
    )));
    // The ally's reductions leave the moved part whole...
    cast(&mut arena, 2, "test_antidote", 2);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(dealt(&events, 1, 2), (pulse - part) / 2);
    assert_eq!(dealt(&events, 1, 0), part);
    // ... and the caster's own apply to it.
    cast(&mut arena, 0, "test_antidote", 0);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(dealt(&events, 1, 0), part / 2);
}

#[test]
fn a_bond_is_on_one_unit_and_moves_on_a_recast() {
    let mut arena = fixture_match(3);
    cast(&mut arena, 0, "test_kinbond", 2);
    let events = cast(&mut arena, 0, "test_kinbond", 4);
    assert_eq!(
        removed(&events, "test_kinbond"),
        vec![(2, AuraRemoval::Cancelled)]
    );
    assert!(!holds(&arena, 2, "test_kinbond", 0));
    assert!(holds(&arena, 4, "test_kinbond", 0));
    // Another caster's bond on the same unit stays.
    cast(&mut arena, 2, "test_kinbond", 4);
    assert!(holds(&arena, 4, "test_kinbond", 0) && holds(&arena, 4, "test_kinbond", 2));
    // A link that is no bond may lie on many.
    cast(&mut arena, 0, "test_shade_pact", 2);
    cast(&mut arena, 0, "test_shade_pact", 4);
    assert!(holds(&arena, 2, "test_shade_pact", 0) && holds(&arena, 4, "test_shade_pact", 0));
}

#[test]
fn a_bond_breaks_after_its_leash_time_apart_and_holds_when_its_ends_return() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_kinbond", 2);
    let (range, break_ticks) = link("test_kinbond").leash.expect("a leash");
    let near = -30_000 + range as i32 - 1_000;
    let far = -30_000 + range as i32 + 1_000;
    // Apart for less than the break time, back, then apart again: it holds.
    place(&mut arena, 2, far);
    idle(&mut arena, break_ticks - 1);
    place(&mut arena, 2, near);
    idle(&mut arena, 1);
    assert!(
        arena.fighters[2]
            .auras
            .iter()
            .any(|aura| aura.spell == spell("test_kinbond") && aura.amount == 0)
    );
    place(&mut arena, 2, far);
    let events = idle(&mut arena, break_ticks - 1);
    assert!(removed(&events, "test_kinbond").is_empty());
    assert!(holds(&arena, 2, "test_kinbond", 0));
    // The break time apart snaps it.
    let events = idle(&mut arena, 1);
    assert_eq!(
        removed(&events, "test_kinbond"),
        vec![(2, AuraRemoval::Broken)]
    );
    assert!(!holds(&arena, 2, "test_kinbond", 0));
}

#[test]
fn a_redirected_blow_can_fell_the_caster_and_the_bond_ends_with_it() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_kinbond", 2);
    arena.fighters[0].health = 100;
    let events = cast(&mut arena, 1, "pulse", 2);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Died {
            actor: 0,
            killer: Some(1),
            ..
        }
    )));
    assert_eq!(
        removed(&events, "test_kinbond"),
        vec![(2, AuraRemoval::Broken)]
    );
}

#[test]
fn blows_after_reductions_go_to_the_companion_and_guards_and_every_redirect_is_capped() {
    let mut arena = fixture_match(3);
    let hound = summoned(&cast(&mut arena, 0, "test_call_hound", 0))[0];
    let pulse = amount("pulse");
    let hound_taken = |part: u32| modified_damage(part, 0, test_hound_taken());
    // Stand Over: a share after the ally's reductions to the companion,
    // whose own reduction applies.
    cast(&mut arena, 0, "test_stand_over", 2);
    let part = percent_of(pulse, redirect_percent("test_stand_over"));
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(dealt(&events, 1, 2), pulse - part);
    assert_eq!(dealt(&events, 1, hound), hound_taken(part));
    assert_eq!(
        moved(&events),
        vec![(1, 2, hound, part, Transfer::Redirected)]
    );
    // With the ally's own reduction, the share is of what is left.
    cast(&mut arena, 2, "test_antidote", 2);
    let events = cast(&mut arena, 1, "pulse", 2);
    let struck = pulse / 2;
    let part = percent_of(struck, redirect_percent("test_stand_over"));
    assert_eq!(dealt(&events, 1, 2), struck - part);
    assert_eq!(dealt(&events, 1, hound), hound_taken(part));
    // Every redirect on one unit together moves at most the cap: the bond
    // (before), Shade Pact and Stand Over (after) in the order they
    // landed, the last cut to what is left.
    let mut arena = fixture_match(3);
    let hound = summoned(&cast(&mut arena, 0, "test_call_hound", 0))[0];
    cast(&mut arena, 0, "test_kinbond", 2);
    cast(&mut arena, 4, "test_shade_pact", 2);
    cast(&mut arena, 0, "test_stand_over", 2);
    let cap = crate::data::CombatData::embedded()
        .rules()
        .links
        .max_redirect_percent;
    let bond = redirect_percent("test_kinbond");
    let pact = redirect_percent("test_shade_pact");
    let over = redirect_percent("test_stand_over");
    assert!(bond + pact + over > cap, "the fixtures overrun the cap");
    let to_caster = percent_of(pulse, bond);
    let struck = pulse - to_caster;
    let to_pact = percent_of(struck, pact);
    let to_hound = percent_of(struck, cap - bond - pact);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(
        moved(&events),
        vec![
            (1, 2, 0, to_caster, Transfer::Redirected),
            (1, 2, 4, to_pact, Transfer::Redirected),
            (1, 2, hound, to_hound, Transfer::Redirected),
        ]
    );
    assert_eq!(dealt(&events, 1, 2), struck - to_pact - to_hound);
}

/// The Test Hound's own damage-taken percent, from the data.
fn test_hound_taken() -> i32 {
    crate::spells::SummonId::named("test_hound")
        .unwrap()
        .unit()
        .damage_taken_percent
}

#[test]
fn guarding_summons_take_their_share_split_evenly() {
    // The hound guarding an ally.
    let mut arena = fixture_match(2);
    let hound = summoned(&cast(&mut arena, 0, "test_call_hound", 0))[0];
    cast(&mut arena, 0, "test_send", 2);
    let guard = crate::spells::SummonId::named("test_hound")
        .unwrap()
        .unit()
        .guard
        .expect("the hound guards");
    let pulse = amount("pulse");
    let part = percent_of(pulse, u32::from(guard.percent));
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(
        moved(&events),
        vec![(1, 2, hound, part, Transfer::Redirected)]
    );
    assert_eq!(dealt(&events, 1, 2), pulse - part);
    assert_eq!(
        dealt(&events, 1, hound),
        modified_damage(part, 0, test_hound_taken())
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(*event, ArenaEvent::Transferred { link: None, .. }))
    );
    // Two ghouls guarding an ally split their share evenly.
    let mut arena = fixture_match(2);
    let ghouls: Vec<usize> = (0..2)
        .flat_map(|_| summoned(&cast(&mut arena, 0, "test_raise", 0)))
        .collect();
    cast(&mut arena, 0, "test_wardens", 2);
    let guard = crate::spells::SummonId::named("test_ghoul")
        .unwrap()
        .unit()
        .guard
        .expect("ghouls guard");
    let (each, _) = split(percent_of(pulse, u32::from(guard.percent)), 2);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(
        moved(&events),
        vec![
            (1, 2, ghouls[0], each, Transfer::Redirected),
            (1, 2, ghouls[1], each, Transfer::Redirected),
        ]
    );
    assert_eq!(dealt(&events, 1, 2), pulse - 2 * each);
}

#[test]
fn communion_splits_each_blow_evenly_and_receivers_reductions_shields_and_immunity_apply() {
    let mut arena = fixture_match(3);
    cast(&mut arena, 0, "test_communion", 0);
    for unit in [0, 2, 4] {
        assert!(holds(&arena, unit, "test_communion", 0), "{unit}");
    }
    let pulse = amount("pulse");
    let (each, left) = split(pulse, 3);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(
        moved(&events),
        vec![
            (1, 2, 0, each, Transfer::Shared),
            (1, 2, 4, each, Transfer::Shared),
        ]
    );
    assert_eq!(dealt(&events, 1, 2), each + left, "the remainder stays");
    assert_eq!(dealt(&events, 1, 0) + dealt(&events, 1, 4), 2 * each);
    // A share passes its receiver's reduction, shield and immunity.
    cast(&mut arena, 4, "test_antidote", 4);
    cast(&mut arena, 2, "test_ward", 0);
    let before = arena.fighters[0].health;
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(dealt(&events, 1, 4), each / 2);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Absorbed { target: 0, amount, .. } if amount == each
    )));
    assert_eq!(arena.fighters[0].health, before);
    cast(&mut arena, 4, "test_vanish", 4);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert!(events.iter().any(|event| matches!(
        *event,
        ArenaEvent::Immune {
            actor: 1,
            target: 4,
            ..
        }
    )));
    assert_eq!(dealt(&events, 1, 4), 0);
    // A member beyond the link's reach of the struck unit is left out.
    let reach = link("test_communion").reach_mm as i32;
    place(&mut arena, 4, -27_600 + reach + 1_000);
    let (each, left) = split(pulse, 2);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(moved(&events), vec![(1, 2, 0, each, Transfer::Shared)]);
    assert_eq!(dealt(&events, 1, 2), each + left);
}

#[test]
fn moved_damage_never_moves_again() {
    // The bond's share lands on the caster, and the struck unit's
    // communion split leaves the caster's part alone.
    let mut arena = fixture_match(3);
    cast(&mut arena, 0, "test_communion", 0);
    cast(&mut arena, 0, "test_kinbond", 2);
    let pulse = amount("pulse");
    let to_caster = percent_of(pulse, redirect_percent("test_kinbond"));
    let (each, left) = split(pulse - to_caster, 3);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(
        moved(&events),
        vec![
            (1, 2, 0, to_caster, Transfer::Redirected),
            (1, 2, 0, each, Transfer::Shared),
            (1, 2, 4, each, Transfer::Shared),
        ]
    );
    assert_eq!(dealt(&events, 1, 0), to_caster + each);
    assert_eq!(dealt(&events, 1, 4), each);
    assert_eq!(dealt(&events, 1, 2), each + left);
    assert_eq!(
        dealt(&events, 1, 0) + dealt(&events, 1, 2) + dealt(&events, 1, 4),
        pulse
    );
}

#[test]
fn the_casters_heals_echo_to_the_group_but_a_health_cost_heal_never_reaches_it() {
    let mut arena = fixture_match(3);
    cast(&mut arena, 0, "test_communion", 0);
    for unit in [0, 2, 4] {
        arena.fighters[unit].health = 15_000;
    }
    let succor = amount("test_succor");
    let echo = percent_of(succor, u32::from(link("test_communion").echo_percent));
    let events = cast(&mut arena, 0, "test_succor", 2);
    assert_eq!(healed(&events, 2), succor);
    assert_eq!(healed(&events, 0), echo);
    assert_eq!(healed(&events, 4), echo);
    assert_eq!(
        moved(&events),
        vec![
            (0, 2, 0, echo, Transfer::Echoed),
            (0, 2, 4, echo, Transfer::Echoed),
        ]
    );
    // Another member's heals do not echo.
    let events = cast(&mut arena, 2, "test_succor", 4);
    assert!(moved(&events).is_empty());
    assert_eq!(healed(&events, 0) + healed(&events, 2), 0);
    // A heal paid in health echoes to the others, never to its caster.
    let offering = amount("test_offering");
    let mut events = cast(&mut arena, 0, "test_offering", 2);
    events.extend(idle(&mut arena, 60));
    assert_eq!(healed(&events, 2), offering);
    assert_eq!(
        healed(&events, 4),
        percent_of(offering, u32::from(link("test_communion").echo_percent))
    );
    assert_eq!(healed(&events, 0), 0);
}

#[test]
fn healing_past_full_flows_across_a_bond_both_ways_but_not_back_to_a_health_cost() {
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_kinbond", 2);
    let max = arena.fighters[2].max_health();
    let succor = amount("test_succor");
    let room = 500;
    assert!(succor > room);
    arena.fighters[0].health = 10_000;
    arena.fighters[2].health = max - room;
    let events = cast(&mut arena, 0, "test_succor", 2);
    assert_eq!(healed(&events, 2), room);
    assert_eq!(healed(&events, 0), succor - room);
    assert_eq!(
        moved(&events),
        vec![(0, 2, 0, succor - room, Transfer::Overhealed)]
    );
    // Past full on the caster, it flows to the bonded ally.
    arena.fighters[0].health = arena.fighters[0].max_health() - room;
    arena.fighters[2].health = 10_000;
    let events = cast(&mut arena, 2, "test_succor", 0);
    assert_eq!(healed(&events, 2), succor - room);
    // The caster's heal paid in health never flows back to it.
    arena.fighters[0].health = 10_000;
    arena.fighters[2].health = max;
    let mut events = cast(&mut arena, 0, "test_offering", 2);
    events.extend(idle(&mut arena, 60));
    assert_eq!(healed(&events, 0), 0);
    assert!(moved(&events).is_empty());
}

#[test]
fn a_swap_trades_health_clamped_never_lethal_shields_stay_and_its_gain_is_capped() {
    let mut arena = fixture_match(2);
    arena.fighters[0].health = 25_000;
    arena.fighters[2].health = 10_000;
    cast(&mut arena, 2, "test_ward", 0);
    let shield = |arena: &Arena| {
        arena.fighters[0]
            .auras
            .iter()
            .find(|aura| aura.spell == spell("test_ward"))
            .map(|aura| aura.amount)
    };
    let ward = shield(&arena);
    assert!(ward.is_some());
    let events = cast(&mut arena, 0, "test_hearts", 2);
    assert_eq!(
        (arena.fighters[0].health, arena.fighters[2].health),
        (10_000, 25_000)
    );
    assert_eq!(moved(&events), vec![(0, 0, 2, 15_000, Transfer::Swapped)]);
    assert_eq!(shield(&arena), ward, "shields stay");
    // 1 Blood per 1% lost, at most 30 from one swap (the fixture's cap).
    let max = arena.fighters[0].max_health();
    assert!(15_000 * 100 / max > 30);
    assert_eq!(held(&arena, 0, Resource::Blood), 30);
    assert_eq!(held(&arena, 2, Resource::Blood), 0, "a gain is no loss");
    // A smaller loss gains its full share.
    let mut arena = fixture_match(2);
    arena.fighters[0].health = 13_000;
    arena.fighters[2].health = 10_000;
    cast(&mut arena, 0, "test_hearts", 2);
    assert_eq!(held(&arena, 0, Resource::Blood), 3_000 * 100 / max);
    // With a smaller pool, each side is clamped to its own maximum.
    let mut arena = fixture_match(2);
    let ghoul = summoned(&cast(&mut arena, 0, "test_raise", 0))[0];
    let ghoul_max = arena.fighters[ghoul].max_health();
    arena.fighters[0].health = 25_000;
    arena.fighters[ghoul].health = 1;
    cast(&mut arena, 0, "test_hearts", ghoul);
    assert_eq!(arena.fighters[ghoul].health, ghoul_max);
    assert_eq!(arena.fighters[0].health, 1, "never below 1");
}

#[test]
fn leech_heals_the_caster_for_its_share_of_the_damage_after_reductions() {
    let mut arena = fixture_match(1);
    let hook = amount("test_vein_hook");
    let percent = match spell("test_vein_hook").spell().leaf(0).leech_percent {
        0 => panic!("Test Vein Hook leeches"),
        percent => percent,
    };
    arena.fighters[0].health = 10_000;
    let events = cast(&mut arena, 0, "test_vein_hook", 1);
    assert_eq!(dealt(&events, 0, 1), hook);
    assert_eq!(healed(&events, 0), percent_of(hook, percent));
    cast(&mut arena, 1, "test_antidote", 1);
    let events = cast(&mut arena, 0, "test_vein_hook", 1);
    assert_eq!(healed(&events, 0), percent_of(hook / 2, percent));
}

#[test]
fn threadwalk_goes_to_the_bond_partner_within_its_range() {
    let mut arena = fixture_match(2);
    let events = try_cast(&mut arena, 0, "test_threadwalk", 0);
    assert_eq!(rejection(&events), Some(Rejection::NoBond));
    cast(&mut arena, 0, "test_kinbond", 2);
    let range = i32::from(spell("test_threadwalk").spell().range);
    place(&mut arena, 2, -30_000 + range - 5_000);
    // Whatever the cast names, it goes to the partner.
    cast(&mut arena, 0, "test_threadwalk", 1);
    let gap = arena.fighters[0]
        .position
        .distance_squared(arena.fighters[2].position)
        .unsigned_abs()
        .isqrt();
    assert!(gap < 5_000, "{gap}");
    place(&mut arena, 0, -30_000);
    place(&mut arena, 2, -30_000 + range + 2_000);
    let events = try_cast(&mut arena, 0, "test_threadwalk", 2);
    assert_eq!(rejection(&events), Some(Rejection::OutOfRange));
}

#[test]
fn a_moved_blow_is_no_hit_of_its_dealers_on_the_receiver() {
    // Test Burst grants Momentum per enemy it hits; the bond's share on
    // the caster, standing outside the burst, is no hit of its own.
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_kinbond", 2);
    place(&mut arena, 0, -27_600 - 15_000);
    let before = held(&arena, 1, Resource::Momentum);
    let events = cast(&mut arena, 1, "test_burst", 2);
    assert!(dealt(&events, 1, 0) > 0, "{events:?}");
    let gained = held(&arena, 1, Resource::Momentum) - before;
    let per_hit = class_kit(Class::TestMelee)
        .gains
        .iter()
        .find(|rule| {
            rule.slot == slot(Resource::Momentum) && rule.trigger == crate::data::GainTrigger::OnHit
        })
        .expect("an OnHit rule")
        .amount;
    assert_eq!(gained, per_hit);
}

#[test]
fn links_replay_identically_restore_and_hash() {
    let script = |arena: &mut Arena| {
        cast(arena, 0, "test_communion", 0);
        cast(arena, 0, "test_kinbond", 2);
        cast(arena, 1, "pulse", 2);
        cast(arena, 0, "test_succor", 2);
    };
    let run = || {
        let mut arena = fixture_match(3);
        script(&mut arena);
        idle(&mut arena, 30);
        arena
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    assert_eq!(a.state_hash(), b.state_hash());
    // Restored mid-leash, it plays on the same.
    let mut original = fixture_match(3);
    script(&mut original);
    place(&mut original, 2, 20_000);
    idle(&mut original, 10);
    let mut restored = Arena::restore(
        fixture(),
        original.tick(),
        original.fighters().to_vec(),
        None,
    )
    .expect("restores");
    restored.set_auto_attacks(false);
    assert_eq!(restored.state_hash(), original.state_hash());
    let ticks = link("test_kinbond").leash.unwrap().1;
    let ahead = idle(&mut original, ticks);
    let again = idle(&mut restored, ticks);
    assert_eq!(ahead, again);
    assert_eq!(restored.state_hash(), original.state_hash());
    // The leash count is hashed.
    let mut apart = fixture_match(2);
    cast(&mut apart, 0, "test_kinbond", 2);
    let plain = apart.state_hash();
    let slot = apart.fighters[2]
        .auras
        .iter()
        .position(|aura| aura.spell == spell("test_kinbond"))
        .unwrap();
    apart.fighters[2].auras.get_mut(slot).unwrap().amount = 1;
    assert_ne!(apart.state_hash(), plain);
}

#[test]
fn a_healing_reduction_on_the_healed_ally_does_not_shrink_its_echoes() {
    let mut arena = fixture_match(3);
    cast(&mut arena, 0, "test_communion", 0);
    for unit in [0, 2, 4] {
        arena.fighters[unit].health = 15_000;
    }
    cast(&mut arena, 1, "test_sear", 2);
    let reduction = arena.fighters[2].auras.healing_taken_percent();
    assert!(reduction < 0, "Test Sear reduces healing taken");
    let succor = amount("test_succor");
    let echo = percent_of(succor, u32::from(link("test_communion").echo_percent));
    let events = cast(&mut arena, 0, "test_succor", 2);
    assert_eq!(
        healed(&events, 2),
        crate::auras::modified_amount(succor, 0, reduction)
    );
    assert_eq!(healed(&events, 0), echo);
    assert_eq!(healed(&events, 4), echo);
    assert!(
        moved(&events)
            .iter()
            .all(|&(_, _, _, amount, kind)| kind == Transfer::Echoed && amount == echo)
    );
}

/// Test Brimming's never-lethal pulse put on `bearer` by `caster`.
fn brimming(arena: &mut Arena, bearer: usize, caster: usize) {
    let effect = spell("test_brimming")
        .spell()
        .leaves()
        .iter()
        .position(|effect| matches!(effect, SpellEffect::DamageOverTime { .. }))
        .expect("Test Brimming pulses") as u8;
    let interval =
        match crate::auras::aura_spec(spell("test_brimming"), effect).map(|spec| spec.effect) {
            Some(AuraEffect::DamageOverTime { interval, .. }) => interval,
            other => panic!("{other:?}"),
        };
    arena.fighters[bearer].auras.apply(Aura {
        spell: spell("test_brimming"),
        effect,
        caster,
        remaining_ticks: interval,
        amount: 0,
    });
}

#[test]
fn a_never_lethal_pulse_fells_no_receiver_and_ones_own_stays_its_own() {
    // An enemy's never-lethal pulse on the bonded ally: the caster's share
    // leaves it at 1.
    let mut arena = fixture_match(2);
    cast(&mut arena, 0, "test_kinbond", 2);
    arena.fighters[0].health = 10;
    brimming(&mut arena, 2, 1);
    let events = idle(&mut arena, 1);
    assert!(
        moved(&events)
            .iter()
            .any(|&(_, from, to, _, kind)| (from, to, kind) == (2, 0, Transfer::Redirected)),
        "{events:?}"
    );
    assert_eq!(arena.fighters[0].health, 1);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Died { .. }))
    );
    // A unit's own pulse on itself is neither redirected nor shared.
    let mut arena = fixture_match(3);
    cast(&mut arena, 0, "test_communion", 0);
    cast(&mut arena, 0, "test_kinbond", 2);
    brimming(&mut arena, 2, 2);
    let before = arena.fighters[2].health;
    let events = idle(&mut arena, 1);
    assert!(moved(&events).is_empty(), "{events:?}");
    assert!(dealt(&events, 2, 2) > 0);
    assert_eq!(arena.fighters[2].health, before - dealt(&events, 2, 2));
}

#[test]
fn a_guard_too_far_from_its_ally_takes_no_share() {
    let mut arena = fixture_match(2);
    let hound = summoned(&cast(&mut arena, 0, "test_call_hound", 0))[0];
    cast(&mut arena, 0, "test_send", 2);
    let range = crate::spells::SummonId::named("test_hound")
        .unwrap()
        .unit()
        .guard
        .expect("the hound guards")
        .range_mm as i32;
    let ally = arena.fighters[2].position.z;
    place(&mut arena, hound, ally + range + 5_000);
    let pulse = amount("pulse");
    let events = cast(&mut arena, 1, "pulse", 2);
    assert!(moved(&events).is_empty(), "{events:?}");
    assert_eq!(dealt(&events, 1, 2), pulse);
    // Back within range, it takes its share again.
    place(&mut arena, hound, ally + range - 1_000);
    let events = cast(&mut arena, 1, "pulse", 2);
    assert_eq!(moved(&events).len(), 1, "{events:?}");
}
