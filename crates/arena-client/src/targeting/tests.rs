use arena_sim::arena::{Arena, ArenaCommand, ArenaEvent};
use arena_sim::classes::Class;
use arena_sim::spells::SpellId;
use bevy::prelude::*;

use crate::controls::Input;
use crate::controls::ground_aim::update_aim;
use crate::fighters::MAX_ACTORS;
use crate::network;
use crate::practice::Practice;
use crate::publish::spells::spell_status;
use crate::publish::units::write_summons_json;
use crate::targeting::{
    actor_present, resolve_cast_target, resolve_explicit_target, unit_tags, update_selection,
    update_world_clicks,
};
use crate::test_rounds::{PULSE, cast_once, ground_practice, rites_practice};

#[test]
fn self_buffs_are_ready_and_cast_on_oneself_with_any_target_or_none() {
    let mut practice = Arena::practice(arena_map::colosseum().layout, 1).unwrap();
    for spell in [SpellId::named("quicken"), SpellId::named("fervor")] {
        for selected in [None, Some(0), Some(1)] {
            assert_eq!(resolve_cast_target(&practice, spell, selected), Some(0));
            assert_eq!(
                spell_status(&practice, spell, selected),
                "Ready",
                "{spell:?}"
            );
        }
    }
    let target = resolve_cast_target(&practice, SpellId::named("quicken"), Some(1));
    let events = practice.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("quicken"),
        target,
    }]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    assert!(
        practice.fighters()[0]
            .auras
            .iter()
            .any(|aura| aura.spell == SpellId::named("quicken"))
    );
}

#[test]
fn mend_goes_to_friends_by_team_and_otherwise_to_oneself() {
    // A match: even actors are friends.
    let practice = Arena::practice(arena_map::colosseum().layout, 3).unwrap();
    assert_eq!(
        resolve_cast_target(&practice, SpellId::named("mend"), Some(2)),
        Some(2)
    );
    assert_eq!(
        resolve_cast_target(&practice, SpellId::named("mend"), Some(1)),
        Some(0)
    );
    assert_eq!(
        resolve_cast_target(&practice, SpellId::named(PULSE), Some(1)),
        Some(1)
    );
    // A hub world: other players at odd locals are friends too, and a
    // training enemy at an even one is not.
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    // A player between, so the other lands at an odd local index.
    world.join().unwrap();
    let other = world.join().unwrap();
    let order = network::world_order(me, world.fighters().len());
    let slots: Vec<_> = order.iter().map(|&slot| world.slots()[slot]).collect();
    let fighters: Vec<_> = order
        .iter()
        .map(|&slot| world.fighters()[slot].clone())
        .collect();
    let local = Arena::restore_hub(0, slots, fighters, world.next_id()).unwrap();
    let friend = order.iter().position(|&slot| slot == other).unwrap();
    assert_eq!(friend % 2, 1, "an odd local index");
    assert_eq!(
        resolve_cast_target(&local, SpellId::named("mend"), Some(friend)),
        Some(friend)
    );
    assert_eq!(
        resolve_cast_target(&local, SpellId::named("mend"), Some(2)),
        Some(0)
    );
}

#[test]
fn hub_worlds_tag_units_by_team_and_hide_vacant_slots() {
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    let other = world.join().unwrap();
    let gone = world.join().unwrap();
    world.leave(gone).unwrap();
    // Local order puts this player first; the rest by slot.
    let order = network::world_order(me, world.fighters().len());
    let slots: Vec<_> = order.iter().map(|&slot| world.slots()[slot]).collect();
    let fighters: Vec<_> = order
        .iter()
        .map(|&slot| world.fighters()[slot].clone())
        .collect();
    let local = Arena::restore_hub(0, slots, fighters, world.next_id()).unwrap();
    let tags = unit_tags(&local);
    assert_eq!(tags[0], "Player");
    // Training enemies are the opponents; healing dummies (ADR 0075
    // amended) and other players the team.
    assert_eq!(
        &tags[1..9],
        &[
            "Opponent1",
            "Opponent2",
            "Opponent3",
            "Opponent4",
            "Team1",
            "Team2",
            "Team3",
            "Team4"
        ]
    );
    let at = |slot: usize| order.iter().position(|&s| s == slot).unwrap();
    assert_eq!(tags[at(other)], "Team5");
    assert_eq!(tags[at(gone)], "", "a vacant slot has no tag");
    assert!(!actor_present(&local, at(gone)));
    assert!(actor_present(&local, at(other)));
}

#[test]
fn a_hub_worlds_pets_are_tagged_and_listed_by_their_slot() {
    // A Wildkeeper's hound rises beside it at the next tick (ADR 0110
    // amended 2026-12-15).
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    world.change_class(me, Class::Wildkeeper).unwrap();
    world.advance(&[]);
    let pet = (0..world.fighters().len())
        .find(|&slot| {
            world.fighters()[slot]
                .unit
                .is_some_and(|unit| unit.owner == me)
        })
        .expect("the hound rose");
    let order = network::world_order(me, world.fighters().len());
    let slots: Vec<_> = order.iter().map(|&slot| world.slots()[slot]).collect();
    let fighters: Vec<_> = order
        .iter()
        .map(|&slot| {
            // As `receive_world` remaps it: a fresh hound has no order
            // or focus, only its owner.
            let mut fighter = world.fighters()[slot].clone();
            if let Some(unit) = fighter.unit.as_mut() {
                unit.owner = order.iter().position(|&s| s == unit.owner).unwrap();
            }
            fighter
        })
        .collect();
    let local = Arena::restore_hub(0, slots, fighters, world.next_id()).unwrap();
    let at = order.iter().position(|&slot| slot == pet).unwrap();
    let tags = unit_tags(&local);
    assert_eq!(tags[at], format!("Summon{at}"));
    let mut json = String::new();
    write_summons_json(&mut json, &local, &tags);
    assert!(
        json.contains(&format!(r#""actor":{at},"tag":"Summon{at}""#)),
        "{json}"
    );
    assert!(
        json.contains(r#""owner":0"#),
        "owned by the local player: {json}"
    );
}

#[test]
fn right_model_click_focus_is_independent_of_target_and_misses_or_reset_do_nothing() {
    let mut practice = Practice {
        selected: Some(1),
        ..default()
    };
    let mut input = Input {
        focus_click: Some(Vec2::ZERO),
        ..default()
    };
    for unit in [0, 1] {
        assert_eq!(
            update_world_clicks(&mut practice, &input, |_| Some(unit)),
            Some(unit)
        );
        assert_eq!(practice.selected, Some(1));
    }
    assert_eq!(update_world_clicks(&mut practice, &input, |_| None), None);
    assert_eq!(practice.selected, Some(1));
    input.reset = true;
    assert_eq!(
        update_world_clicks(&mut practice, &input, |_| Some(0)),
        None
    );
    input.reset = false;
    input.focus_click = None;
    input.click = Some(Vec2::ZERO);
    assert_eq!(
        update_world_clicks(&mut practice, &input, |_| Some(0)),
        None
    );
    assert_eq!(practice.selected, Some(0));
    update_world_clicks(&mut practice, &input, |_| None);
    assert_eq!(practice.selected, None);
}

#[test]
fn frame_selection_supports_self_without_authorizing_self_damage() {
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    update_selection(
        &mut practice,
        &Input {
            select_player: true,
            ..default()
        },
    );
    assert_eq!(practice.selected, Some(0));
    assert_eq!(
        practice.arena.can_attack(0, 0),
        Err(arena_sim::arena::Rejection::InvalidTarget)
    );
    let before = practice.arena.fighters().to_vec();
    assert!(matches!(
        practice.arena.step(&[ArenaCommand::Attack {
            actor: 0,
            target: 0
        }])[0],
        ArenaEvent::Rejected {
            actor: 0,
            reason: arena_sim::arena::Rejection::InvalidTarget
        }
    ));
    assert_eq!(practice.arena.fighters(), before);
    update_selection(
        &mut practice,
        &Input {
            select: true,
            ..default()
        },
    );
    assert_eq!(practice.selected, Some(1));
    update_selection(
        &mut practice,
        &Input {
            select: true,
            select_player: true,
            clear: true,
            ..default()
        },
    );
    assert_eq!(practice.selected, None);
}

#[test]
fn a_named_cast_goes_at_its_unit_but_self_bond_and_ground_spells_aim_as_usual() {
    let practice = rites_practice();
    let arena = &practice.arena;
    let named = |spell: &str, actor| resolve_explicit_target(arena, SpellId::named(spell), actor);
    assert_eq!(named(PULSE, 3), Some(3));
    assert_eq!(named("mend", 2), Some(2));
    // A friendly spell at an enemy is sent as named: the rules refuse it.
    assert_eq!(named("mend", 1), Some(1));
    assert_eq!(named("quicken", 1), Some(0));
    assert_eq!(named("test_ground_blast", 1), None);
}

#[test]
fn a_named_enemy_spell_overrides_the_selection_and_keeps_it() {
    let app = cast_once(rites_practice(), "rift_bolt", Some(3));
    let practice = app.world().resource::<Practice>();
    let cast = practice.arena.fighters()[0].active_cast.expect("casting");
    assert_eq!(cast.target, Some(3));
    assert_eq!(practice.selected, Some(1));
    assert_eq!(practice.cast_target, None, "drained with the cast");
    // A unit that is not there: the rules refuse the cast, nothing breaks.
    let app = cast_once(rites_practice(), PULSE, Some(MAX_ACTORS - 1));
    let practice = app.world().resource::<Practice>();
    assert_eq!(practice.arena.fighters()[0].active_cast, None);
    assert_eq!(practice.selected, Some(1));
}

#[test]
fn a_named_friendly_spell_overrides_the_selection_and_a_plain_one_aims_as_before() {
    let app = cast_once(rites_practice(), "mend", Some(2));
    let practice = app.world().resource::<Practice>();
    assert_eq!(
        practice.arena.fighters()[0]
            .active_cast
            .map(|cast| cast.target),
        Some(Some(2))
    );
    assert_eq!(practice.selected, Some(1));
    // No field 26 (an older shell): an enemy selected, mend goes to
    // the player as it always has.
    let app = cast_once(rites_practice(), "mend", None);
    let practice = app.world().resource::<Practice>();
    assert_eq!(
        practice.arena.fighters()[0]
            .active_cast
            .map(|cast| cast.target),
        Some(Some(0))
    );
    assert_eq!(practice.selected, Some(1));
}

#[test]
fn the_attack_input_and_a_ground_spell_never_take_the_named_unit() {
    let mut practice = rites_practice();
    let mut input = Input {
        attack: true,
        cast_target: Some(3),
        ..default()
    };
    update_aim(&mut practice, &mut input, |_| None, None);
    assert_eq!(practice.cast_target, None);
    let mut practice = ground_practice();
    let blast = SpellId::named("test_ground_blast");
    let mut input = Input {
        cast: Some(blast),
        cast_target: Some(1),
        ..default()
    };
    update_aim(&mut practice, &mut input, |_| None, None);
    assert_eq!(practice.aim.spell(), Some(blast));
    assert_eq!((practice.cast, practice.cast_target), (None, None));
}
