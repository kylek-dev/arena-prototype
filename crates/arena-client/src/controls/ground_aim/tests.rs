use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{Arena, Position};
use arena_sim::spells::SpellId;
use bevy::prelude::*;

use crate::controls::Input;
use crate::controls::ground_aim::{turn_wall, update_aim};
use crate::network::receive::Net;
use crate::practice::feedback::{INVALID_POINT_FEEDBACK, NO_POINT_FEEDBACK};
use crate::practice::{Practice, simulate};
use crate::publish::spells::{spell_status, write_spells_json};
use crate::publish::write_aiming_json;
use crate::test_rounds::ground_practice;

#[test]
fn ground_aiming_takes_the_key_the_click_and_escape() {
    let blast = SpellId::named("test_ground_blast");
    let player = ground_practice().arena.fighters()[0].position;
    let point = Position {
        x: player.x + 4_000,
        z: player.z,
    };
    let floor = |_: Vec2| Some(point);
    let hover = Some(Vec2::new(10.0, 20.0));
    // The key aims: nothing is cast yet, the reticle has its point.
    let mut practice = ground_practice();
    let mut input = Input {
        cast: Some(blast),
        ..default()
    };
    update_aim(&mut practice, &mut input, floor, hover);
    assert_eq!(practice.aim.spell(), Some(blast));
    assert_eq!((practice.cast, practice.cast_at), (None, None));
    assert_eq!(practice.aim_point, Some((point, true)));
    // A left click casts at the clicked point and is not a selection.
    let mut click = Input {
        click: Some(Vec2::new(5.0, 5.0)),
        ..default()
    };
    update_aim(&mut practice, &mut click, floor, hover);
    assert_eq!(practice.cast_at, Some((blast, point, 0)));
    assert_eq!(practice.aim.spell(), None);
    assert_eq!(click.click, None, "the click is taken");
    // The same key twice casts at the cursor.
    let mut practice = ground_practice();
    for _ in 0..2 {
        let mut input = Input {
            cast: Some(blast),
            ..default()
        };
        update_aim(&mut practice, &mut input, floor, hover);
    }
    assert_eq!(practice.cast_at, Some((blast, point, 0)));
    assert_eq!(practice.aim.spell(), None);
    // A right click or Escape ends aiming and does nothing else.
    for cancel in [
        Input {
            focus_click: Some(Vec2::ZERO),
            ..default()
        },
        Input {
            stop_cast: true,
            ..default()
        },
    ] {
        let mut practice = ground_practice();
        let mut press = Input {
            cast: Some(blast),
            ..default()
        };
        update_aim(&mut practice, &mut press, floor, hover);
        let mut cancel = cancel;
        update_aim(&mut practice, &mut cancel, floor, hover);
        assert_eq!(practice.aim.spell(), None);
        assert_eq!(practice.aim_point, None);
        assert_eq!(practice.cast_at, None);
        assert_eq!((cancel.focus_click, cancel.stop_cast), (None, false));
    }
    // Without aiming, clicks and Escape pass through untouched.
    let mut practice = ground_practice();
    let mut idle = Input {
        click: Some(Vec2::ZERO),
        focus_click: Some(Vec2::ZERO),
        stop_cast: true,
        ..default()
    };
    update_aim(&mut practice, &mut idle, floor, hover);
    assert!(idle.click.is_some() && idle.focus_click.is_some() && idle.stop_cast);
    // A unit spell's key ends aiming and casts as usual.
    let mut practice = ground_practice();
    let mut press = Input {
        cast: Some(blast),
        ..default()
    };
    update_aim(&mut practice, &mut press, floor, hover);
    // The melee fixture's attack key (ADR 0125) engages with its weapon:
    // no cast, aiming ended.
    let mut swing = Input {
        attack: true,
        ..default()
    };
    assert_eq!(practice.aim.spell(), Some(blast));
    update_aim(&mut practice, &mut swing, floor, hover);
    assert_eq!(practice.aim.spell(), None);
    assert!(practice.attack);
    assert_ne!(practice.cast, Some(SpellId::attack()));
    // A caster's attack key presses its basic spell.
    let mut caster = Practice {
        selected: Some(1),
        ..Practice::new(&arena_map::colosseum(), 1)
    };
    let mut pulse = Input {
        attack: true,
        ..default()
    };
    update_aim(&mut caster, &mut pulse, floor, hover);
    assert_eq!(caster.cast, Some(SpellId::attack()));
    assert!(!caster.attack);
}

#[test]
fn an_escape_sent_while_the_page_saw_the_aim_spares_the_cast_just_confirmed() {
    let blast = SpellId::named("test_ground_blast");
    let player = ground_practice().arena.fighters()[0].position;
    let point = Position {
        x: player.x + 4_000,
        z: player.z,
    };
    let floor = |_: Vec2| Some(point);
    let mut practice = ground_practice();
    for press in [
        Input {
            cast: Some(blast),
            ..default()
        },
        Input {
            click: Some(Vec2::ZERO),
            ..default()
        },
    ] {
        let mut press = press;
        update_aim(&mut practice, &mut press, floor, Some(Vec2::ZERO));
    }
    assert_eq!(practice.cast_at, Some((blast, point, 0)));
    // The page's Escape, sent while it still saw the aim, arrives next
    // frame: swallowed. One more frame on, Escape stops casts again.
    for swallowed in [true, false] {
        let mut escape = Input {
            stop_cast: true,
            ..default()
        };
        update_aim(&mut practice, &mut escape, floor, Some(Vec2::ZERO));
        assert_eq!(escape.stop_cast, !swallowed);
    }
    // Cancelling (not confirming) does not swallow the next Escape.
    let mut practice = ground_practice();
    for press in [
        Input {
            cast: Some(blast),
            ..default()
        },
        Input {
            focus_click: Some(Vec2::ZERO),
            ..default()
        },
    ] {
        let mut press = press;
        update_aim(&mut practice, &mut press, floor, Some(Vec2::ZERO));
    }
    let mut escape = Input {
        stop_cast: true,
        ..default()
    };
    update_aim(&mut practice, &mut escape, floor, Some(Vec2::ZERO));
    assert!(escape.stop_cast);
}

#[test]
fn a_finished_round_ends_aiming() {
    let blast = SpellId::named("test_ground_blast");
    let mut practice = ground_practice();
    practice.aim.press(blast, false);
    let mut fighters = practice.arena.fighters().to_vec();
    fighters[1].health = 0;
    practice.arena = Arena::restore(practice.arena.layout().clone(), 0, fighters, None).unwrap();
    practice.arena.advance(&[]);
    assert!(practice.arena.result().is_some());
    update_aim(&mut practice, &mut Input::default(), |_| None, None);
    assert_eq!(practice.aim.spell(), None);
}

#[test]
fn ground_aiming_needs_the_floor_and_colours_the_placement() {
    let blast = SpellId::named("test_ground_blast");
    let player = ground_practice().arena.fighters()[0].position;
    let far = Position {
        x: player.x,
        z: player.z + i32::from(blast.spell().range) + 1_000,
    };
    // Out of range: the reticle says so; the cast still goes to the
    // server, which names the refusal.
    let mut practice = ground_practice();
    let mut press = Input {
        cast: Some(blast),
        ..default()
    };
    update_aim(&mut practice, &mut press, |_| Some(far), Some(Vec2::ZERO));
    assert_eq!(practice.aim_point, Some((far, false)));
    // Inside a leap's minimum range too (ADR 0106); past it, placeable.
    // The action bar still calls it ready: the point is the reticle's.
    let vault = SpellId::named("test_vault");
    let min = i32::from(vault.spell().min_range);
    // Toward the middle of the arena, from the player's spawn.
    let inward = if player.z > 0 { -1 } else { 1 };
    for (z, placeable) in [(min - 1_000, false), (min + 1_000, true)] {
        let point = Position {
            x: player.x,
            z: player.z + inward * z,
        };
        let mut practice = ground_practice();
        let mut press = Input {
            cast: Some(vault),
            ..default()
        };
        update_aim(&mut practice, &mut press, |_| Some(point), Some(Vec2::ZERO));
        assert_eq!(practice.aim_point, Some((point, placeable)));
        assert_eq!(spell_status(&practice.arena, vault, None), "Ready");
    }
    // The cursor off the floor: told to aim at the ground, still aiming.
    let mut confirm = Input {
        cast: Some(blast),
        ..default()
    };
    update_aim(&mut practice, &mut confirm, |_| None, Some(Vec2::ZERO));
    assert_eq!(practice.cast_at, None);
    assert_eq!(practice.aim.spell(), Some(blast));
    assert_eq!(practice.feedback, NO_POINT_FEEDBACK);
    assert_eq!(practice.aim_point, None);
    // Quick casting: the key casts at the cursor without aiming.
    let mut practice = ground_practice();
    let near = Position {
        x: player.x,
        z: player.z + 2_000,
    };
    let mut quick = Input {
        cast: Some(blast),
        ground_at_cursor: true,
        ..default()
    };
    update_aim(&mut practice, &mut quick, |_| Some(near), Some(Vec2::ZERO));
    assert_eq!(practice.cast_at, Some((blast, near, 0)));
    assert_eq!(practice.aim.spell(), None);
    // A class without the spell stops aiming it.
    let mut practice = ground_practice();
    practice.aim.press(blast, false);
    practice.arena = Practice::new(&arena_map::colosseum(), 1).arena;
    update_aim(&mut practice, &mut Input::default(), |_| Some(near), None);
    assert_eq!(practice.aim.spell(), None);
}

#[test]
fn a_ground_cast_resolves_in_practice_and_its_refusals_are_named() {
    let mut app = App::new();
    app.insert_resource(ground_practice())
        .init_resource::<Net>()
        .add_systems(FixedUpdate, simulate);
    let blast = SpellId::named("test_ground_blast");
    let player = app.world().resource::<Practice>().arena.fighters()[0].position;
    // The action bar reads a ground spell as ready: only the point is
    // left to judge.
    let mut json = String::new();
    write_spells_json(
        &mut json,
        &app.world().resource::<Practice>().arena,
        None,
        TICKS_PER_SECOND as f64,
    );
    assert!(
        json.contains(r#""test_ground_blast":{"cooldown":0.000"#)
            && json.contains(r#""status":"Ready","cost":0,"range":30"#),
        "{json}"
    );
    // Beyond the spell's range: the rules refuse and the player is
    // told why.
    app.world_mut().resource_mut::<Practice>().cast_at = Some((
        blast,
        Position {
            x: player.x,
            z: player.z + 100_000,
        },
        0,
    ));
    app.world_mut().run_schedule(FixedUpdate);
    assert_eq!(app.world().resource::<Practice>().feedback, "Out of range");
    // Beside the player's spawn room, past its side wall: in range,
    // not open floor.
    let wall = Position {
        x: player.x + 6_000,
        z: player.z,
    };
    assert!(
        !app.world()
            .resource::<Practice>()
            .arena
            .layout()
            .walkable(wall)
    );
    app.world_mut().resource_mut::<Practice>().cast_at = Some((blast, wall, 0));
    let distance = player.distance_squared(wall);
    assert!(
        distance <= i64::from(blast.spell().range).pow(2),
        "{distance}"
    );
    app.world_mut().run_schedule(FixedUpdate);
    assert_eq!(
        app.world().resource::<Practice>().feedback,
        INVALID_POINT_FEEDBACK
    );
    // On the floor near the player: the cast lands and cools down.
    app.world_mut().resource_mut::<Practice>().cast_at = Some((
        blast,
        Position {
            x: player.x,
            z: player.z + 2_000,
        },
        0,
    ));
    for _ in 0..40 {
        app.world_mut().run_schedule(FixedUpdate);
    }
    let practice = app.world().resource::<Practice>();
    assert_eq!(practice.cast_at, None);
    assert!(practice.arena.fighters()[0].cooldown_remaining(blast) > 0);
    // The page hears what is aimed.
    let mut practice = ground_practice();
    let mut json = String::new();
    write_aiming_json(&mut json, &practice);
    assert_eq!(json, r#","aiming":null"#);
    practice.aim.press(blast, false);
    json.clear();
    write_aiming_json(&mut json, &practice);
    assert_eq!(
        json,
        r#","aiming":{"spell":"test_ground_blast","placeable":null}"#
    );
    practice.aim_point = Some((player, true));
    json.clear();
    write_aiming_json(&mut json, &practice);
    assert_eq!(
        json,
        r#","aiming":{"spell":"test_ground_blast","placeable":true}"#
    );
}

/// The wheel turns an aimed wall and does not zoom (ADR 0232); for any other
/// aim, and with none, it zooms as ever.
#[test]
fn the_wheel_turns_an_aimed_wall_and_otherwise_zooms() {
    let wall = SpellId::named("test_wall");
    let player = ground_practice().arena.fighters()[0].position;
    let point = Position {
        x: player.x,
        z: player.z + 2_000,
    };
    let floor = |_: Vec2| Some(point);
    let hover = Some(Vec2::new(10.0, 20.0));
    let press = |spell, quick| Input {
        cast: Some(spell),
        ground_at_cursor: quick,
        ..default()
    };
    let wheel = || Input {
        zoom: -200.0,
        wheel_notches: 2,
        ..default()
    };
    for aimed in [None, Some(SpellId::named("test_ground_blast"))] {
        let mut practice = ground_practice();
        if let Some(spell) = aimed {
            update_aim(&mut practice, &mut press(spell, false), floor, hover);
        }
        let mut input = wheel();
        turn_wall(&mut practice, &mut input);
        assert_eq!(input.zoom, -200.0, "{aimed:?}");
    }
    let mut practice = ground_practice();
    update_aim(&mut practice, &mut press(wall, false), floor, hover);
    let mut input = wheel();
    turn_wall(&mut practice, &mut input);
    assert_eq!(input.zoom, 0.0);
    // The same key casts it as turned, two notches: 30 degrees.
    update_aim(&mut practice, &mut press(wall, false), floor, hover);
    let turn = 65_536 / 12;
    assert_eq!(practice.cast_at, Some((wall, point, turn as u16)));
    // The next wheel zooms again, and the next aim is not turned.
    let mut input = wheel();
    turn_wall(&mut practice, &mut input);
    assert_eq!(input.zoom, -200.0);
    update_aim(&mut practice, &mut press(wall, false), floor, hover);
    let mut click = Input {
        click: Some(Vec2::ZERO),
        ..default()
    };
    update_aim(&mut practice, &mut click, floor, hover);
    assert_eq!(practice.cast_at, Some((wall, point, 0)));
    // Cast at the cursor at once: across the aim.
    let mut practice = ground_practice();
    update_aim(&mut practice, &mut press(wall, true), floor, hover);
    assert_eq!(practice.cast_at, Some((wall, point, 0)));
}
