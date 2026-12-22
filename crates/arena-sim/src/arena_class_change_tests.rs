//! A hub world's player changing class (ADR 0128, the user's request
//! 2026-12-13): the fighter starts over as the new class where it stands,
//! with nothing of the old kit left on it or on others, a fallen player
//! stands up at once and later stands up again as the class it plays;
//! matches, training enemies, unplayable classes and the class already
//! played change nothing.

use super::*;
use crate::spells::max_resource;

/// A hub world with two players side by side.
fn two_players() -> (Arena, usize, usize) {
    let mut world = Arena::hub();
    let a = world.join().unwrap();
    let b = world.join().unwrap();
    world.fighters[b].position = world.fighters[a].position;
    (world, a, b)
}

fn cast(world: &mut Arena, actor: usize, spell: SpellId, target: Option<usize>) {
    world.fighters[actor].gcd_remaining = 0;
    world.fighters[actor]
        .set_resource(Resource::Mana, max_resource(Class::DEFAULT, Resource::Mana));
    world.step(&[ArenaCommand::Cast {
        actor,
        spell,
        target,
    }]);
}

#[test]
fn a_hub_player_starts_over_as_the_new_class_and_their_old_auras_end() {
    let (mut world, a, b) = two_players();
    // The old kit leaves a buff on the other player and cooldowns, and
    // the player is hurt.
    cast(&mut world, a, SpellId::named("wellspring"), Some(b));
    assert_eq!(world.fighters()[b].auras.len(), 1);
    world.fighters[a].cooldowns[0] = 90;
    world.fighters[a].gcd_remaining = 10;
    world.fighters[a].health /= 2;
    world.fighters[a].facing = 12_345;
    let at = world.fighters()[a].position;

    let events = world
        .change_class(a, Class::Gladiator)
        .expect("a player may change");
    assert!(events.is_empty(), "no anchors to drop: {events:?}");
    let fighter = &world.fighters()[a];
    assert_eq!(fighter.class, Class::Gladiator);
    assert_eq!(fighter.health, max_health(Class::Gladiator));
    assert_eq!(fighter.resources, Resources::start(Class::Gladiator));
    assert!(fighter.cooldowns.iter().all(|&left| left == 0));
    assert_eq!(fighter.gcd_remaining, 0);
    assert!(fighter.auras.is_empty());
    assert_eq!((fighter.position, fighter.facing), (at, 12_345));
    // Nothing the old class cast lingers on others.
    assert!(world.fighters()[b].auras.is_empty());
    // The world is still one the rules restore, and it plays on.
    assert!(valid_hub_roster(
        world.slots(),
        world.fighters(),
        world.next_id()
    ));
    world.step(&[]);
    assert_eq!(world.fighters()[a].class, Class::Gladiator);

    // Back to the default class: a fresh fighter again.
    world.fighters[a].health = 1;
    assert!(world.change_class(a, Class::DEFAULT).is_some());
    assert_eq!(world.fighters()[a].health, max_health(Class::DEFAULT));
}

#[test]
fn a_fallen_player_stands_up_at_once_and_later_as_the_class_they_play() {
    let (mut world, a, _) = two_players();
    world.fighters[a].health = 0;
    world.slots[a].respawn_at = Some(world.tick() + 1_000);
    world.change_class(a, Class::Gladiator).unwrap();
    assert_eq!(world.slots()[a].respawn_at, None);
    assert_eq!(world.fighters()[a].health, max_health(Class::Gladiator));

    // Falling again, they stand up at home as a Gladiator, not the
    // default class.
    world.fighters[a].health = 0;
    world.slots[a].respawn_at = Some(world.tick() + 1);
    world.step(&[]);
    world.step(&[]);
    assert_eq!(world.slots()[a].respawn_at, None);
    let fighter = &world.fighters()[a];
    assert_eq!(fighter.class, Class::Gladiator);
    assert_eq!(fighter.health, max_health(Class::Gladiator));
    assert_eq!(fighter.position, world.slots()[a].home);
}

#[test]
fn only_a_hub_player_changes_and_only_to_another_playable_class() {
    let (mut world, a, _) = two_players();
    let before = world.clone();
    // The class already played, a class no seat may play, a training
    // enemy, a vacant or missing slot: nothing changes.
    assert!(world.change_class(a, Class::DEFAULT).is_none());
    if let Some(unplayable) = Class::ALL
        .into_iter()
        .find(|&class| !class_kit(class).playable)
    {
        assert!(world.change_class(a, unplayable).is_none());
    }
    let dummy = (0..world.slots().len())
        .find(|&slot| world.slots()[slot].occupant == Occupant::TrainingEnemy)
        .unwrap();
    assert!(world.change_class(dummy, Class::Gladiator).is_none());
    assert!(
        world
            .change_class(world.fighters().len(), Class::Gladiator)
            .is_none()
    );
    world.leave(a).unwrap();
    let vacant = world.clone();
    assert!(world.change_class(a, Class::Gladiator).is_none());
    assert_eq!(world, vacant);
    assert_ne!(world, before);

    // A match never changes a class: it plays the classes it was seated
    // with.
    let mut arena = Arena::practice(crate::map::fixture(), 1).unwrap();
    let seated = arena.clone();
    assert!(arena.change_class(0, Class::Gladiator).is_none());
    assert_eq!(arena, seated);
}

#[test]
fn a_swap_drops_anchors_and_zones_and_others_forget_the_player_in_theirs() {
    use crate::anchors::{Anchor, AnchorKind};
    use crate::zones::Stage;
    let mut world = Arena::hub();
    let a = world.join().unwrap();
    let b = world.join().unwrap();
    let at = world.fighters[a].position;
    let zone = |holders: u64| GroundArea {
        spell: SpellId::named("test_ground_mire"),
        centre: at,
        aim: 0,
        stage: Stage::Zone,
        remaining_ticks: 30,
        holders,
        entered: holders,
        anchor: None,
    };
    // A's own anchor and zone (holding B), and B's zone holding A.
    world.fighters[a].anchors = vec![Anchor {
        kind: AnchorKind::named("test_tear").expect("the fixture's anchor"),
        centre: at,
        remaining_ticks: 100,
        flare: None,
    }];
    world.fighters[a].areas.push(zone(1 << b));
    world.fighters[b].areas.push(zone(1 << a));

    let events = world.change_class(a, Class::Gladiator).unwrap();
    assert!(
        events.iter().any(|event| matches!(
            event,
            ArenaEvent::Anchor { actor, change: AnchorChange::Dropped, .. } if *actor == a
        )),
        "{events:?}"
    );
    assert!(world.fighters()[a].anchors.is_empty());
    assert!(world.fighters()[a].areas.is_empty());
    // B's zone no longer counts A as inside, so the new class starts clean.
    let theirs = &world.fighters()[b].areas[0];
    assert_eq!((theirs.holders, theirs.entered), (0, 0));
}
