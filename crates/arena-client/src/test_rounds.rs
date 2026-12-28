//! Rounds and casts the tests of several modules start from.
use arena_sim::arena::{Arena, Position};
use arena_sim::spells::SpellId;
use bevy::prelude::*;

use crate::controls::Input;
use crate::controls::ground_aim::update_aim;
use crate::network::receive::Net;
use crate::practice::{Practice, simulate};

/// The default class's basic spell (its attack input, ADR 0125).
pub(crate) const PULSE: &str = "pulse";

/// A practice round whose player plays the melee fixture, which has
/// the ground spells (ADR 0101).
pub(crate) fn ground_practice() -> Practice {
    Practice {
        arena: Arena::seated(
            arena_map::colosseum().layout,
            &[
                arena_sim::classes::Class::TestMelee,
                arena_sim::classes::Class::Test,
            ],
        )
        .unwrap(),
        ..default()
    }
}

/// A 2v2 practice (actors 0 and 2 the player's side) with enemy 3
/// moved close (in range) in front of the player and enemy 1 left far away.
pub(crate) fn rites_practice() -> Practice {
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    let mut fighters = practice.arena.fighters().to_vec();
    let (player, far) = (fighters[0].position, fighters[1].position);
    fighters[3].position = Position {
        x: player.x + (far.x - player.x) / 20,
        z: player.z + (far.z - player.z) / 20,
    };
    practice.arena = Arena::restore(practice.arena.layout().clone(), 1, fighters, None).unwrap();
    practice.selected = Some(1);
    practice
}

pub(crate) fn cast_once(practice: Practice, spell: &str, named: Option<usize>) -> App {
    let mut app = App::new();
    app.insert_resource(practice)
        .init_resource::<Net>()
        .add_systems(FixedUpdate, simulate);
    let mut input = Input {
        cast: Some(SpellId::named(spell)),
        cast_target: named,
        ..default()
    };
    update_aim(
        &mut app.world_mut().resource_mut::<Practice>(),
        &mut input,
        |_| None,
        None,
    );
    app.world_mut().run_schedule(FixedUpdate);
    app
}
