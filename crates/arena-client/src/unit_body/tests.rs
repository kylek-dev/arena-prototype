use super::*;
use arena_sim::arena::Position;

const LENGTHS: [f32; CLIPS.len()] = [4.0, 5.5, 1.07, 1.5, 1.5, 1.5, 1.5, 0.5, 1.15, 1.15, 1.05];

fn ghoul() -> (SummonId, &'static UnitModel) {
    let kind = SummonId::named("test_ghoul").unwrap();
    (kind, Registry::embedded().unit_model(kind).unwrap())
}

fn share(pose: &Pose, clip: usize) -> f32 {
    pose[clip].1
}

/// Steps `moves` for `seconds` at 60 frames a second.
fn play(moves: &mut Moves, seconds: f32, frame: impl Fn(f32) -> Frame) -> Pose {
    let look = ghoul().1;
    let mut pose = [(0.0, 0.0); NODES];
    for i in 0..(seconds * 60.0).round() as usize {
        let frame = Frame {
            dt: 1.0 / 60.0,
            ..frame(i as f32 / 60.0)
        };
        pose = moves.step(look, &LENGTHS, frame);
    }
    pose
}

const STANDING: Frame = Frame {
    dt: 0.0,
    speed: 0.0,
    stood: 60.0,
    blow: false,
    due: None,
    hurt: false,
    fallen: None,
};

#[test]
fn it_stands_walks_when_slowed_and_runs_at_its_pace() {
    let mut moves = Moves::new(0);
    let pose = play(&mut moves, 1.0, |_| STANDING);
    assert!(share(&pose, IDLE) > 0.95);
    let at = |speed| Frame { speed, ..STANDING };
    let pose = play(&mut moves, 1.0, |_| at(7.2));
    assert!(share(&pose, RUN) > 0.95);
    let pose = play(&mut moves, 1.0, |_| at(0.8));
    assert!(share(&pose, WALK) > 0.95);
}

/// The rules swing every 45 ticks: the claw is out at that moment, whatever
/// hand it is, and the hands take turns.
#[test]
fn a_blow_reaches_as_the_rules_swing() {
    let look = ghoul().1;
    let mut moves = Moves::new(0);
    let mut strikes = Vec::new();
    for blow in 0..8 {
        play(&mut moves, 1.5, |t| Frame {
            blow: blow > 0 && t == 0.0,
            due: Some((1.5 - t, 1.5)),
            ..STANDING
        });
        let struck = moves.blow.expect("it is striking");
        assert!((struck.time - look.strike).abs() < 0.03, "{struck:?}");
        strikes.push(struck.strike);
    }
    let turns = strikes.windows(2).all(|two| two[0] % 2 != two[1] % 2);
    assert!(turns, "{strikes:?}");
    assert!((0..STRIKES).all(|one| strikes.contains(&one)), "both ways");
}

/// Six called together stand, run, rise and strike each in its own way, and
/// every blow is out as the rules swing.
#[test]
fn six_at_once_are_not_in_step() {
    let strike = ghoul().1.strike;
    let six = |seconds: f32, frame: &dyn Fn(f32) -> Frame| -> Vec<(Moves, Pose)> {
        (4..10)
            .map(|actor| {
                let mut moves = Moves::new(actor);
                let pose = play(&mut moves, seconds, frame);
                (moves, pose)
            })
            .collect()
    };
    // Their speeds differ too, so two may pass each other: never many at once.
    let apart = |poses: &[(Moves, Pose)], clip: usize, round: f32| {
        let mut close = 0;
        for (i, (_, one)) in poses.iter().enumerate() {
            for (_, other) in &poses[i + 1..] {
                let by = (one[clip].0 - other[clip].0).abs() / round;
                close += usize::from(by.min(1.0 - by) < 0.05);
            }
        }
        assert!(close <= 3, "{clip}: {close} of 15 pairs in step");
    };
    apart(&six(2.0, &|_| STANDING), IDLE, LENGTHS[IDLE]);
    let running = |_| Frame {
        speed: 7.2,
        ..STANDING
    };
    apart(&six(2.0, &running), RUN, LENGTHS[RUN]);
    let rising = six(0.6, &|t| Frame {
        stood: t,
        ..STANDING
    });
    for clip in [RISE, RISE + 1] {
        let of = rising.iter().filter(|(_, pose)| share(pose, clip) > 0.9);
        assert_eq!(of.count(), 3, "half rise on each arm");
    }
    let due = |t| Frame {
        due: Some((1.5 - t, 1.5)),
        ..STANDING
    };
    let winding: Vec<_> = (six(1.2, &due).iter())
        .filter_map(|(moves, _)| moves.blow)
        .collect();
    assert!(winding.iter().any(|blow| blow.strike != winding[0].strike));
    for (moves, _) in six(1.5, &due) {
        assert!((moves.blow.unwrap().time - strike).abs() < 0.03);
    }
}

/// While a body climbs out, what is drawn of its unit is there with it; soon
/// after it is where the rules have it.
#[test]
fn the_place_of_one_that_climbs_out_goes_with_its_body() {
    let (kind, _) = ghoul();
    let class = arena_sim::classes::Class::from_id("necromancer").unwrap();
    let mut app = App::new();
    app.init_resource::<Time<Fixed>>()
        .add_systems(Update, climb);
    let mut practice = Practice::default();
    let mut fighters = practice.arena.fighters().to_vec();
    let actor = fighters.len();
    let unit = Combatant::summoned(kind, actor % 2, class, (Position { x: 0, z: 0 }, 0), 0);
    let of = who(&unit).unwrap();
    fighters.push(unit);
    assert!(practice.arena.restore_in_place(0, &fighters, None));
    app.insert_resource(practice);
    let visual = (app.world_mut())
        .spawn((FighterVisual(actor), Transform::default()))
        .id();
    app.world_mut().spawn(UnitBody {
        actor,
        who: of,
        player: None,
        moves: Moves::new(actor),
        at: None,
        rose: None,
        health: 1,
        swung: None,
        tick: 0,
    });
    let mut drawn = |tick: u64, at: f32| {
        let mut practice = app.world_mut().resource_mut::<Practice>();
        assert!(practice.arena.restore_in_place(tick, &fighters, None));
        *app.world_mut().get_mut::<Transform>(visual).unwrap() = Transform::from_xyz(at, 0.0, 0.0);
        app.update();
        app.world().get::<Transform>(visual).unwrap().translation.x
    };
    assert_eq!(drawn(0, 1.0), 1.0);
    assert_eq!(drawn(9, 3.0), 1.0, "it still climbs");
    let between = drawn(20, 5.0);
    assert!(between > 1.0 && between < 5.0, "{between}");
    assert_eq!(drawn(30, 7.0), 7.0);
}

#[test]
fn a_blow_that_comes_unforeseen_still_shows_and_one_out_of_reach_does_not() {
    let look = ghoul().1;
    let mut moves = Moves::new(0);
    let landed = |t| Frame {
        blow: t == 0.0,
        ..STANDING
    };
    play(&mut moves, 0.1, landed);
    assert!(
        moves
            .blow
            .is_some_and(|blow| blow.landed && blow.time > look.strike)
    );
    let mut moves = Moves::new(0);
    let near = |_| Frame {
        due: Some((look.strike * 0.5, 1.5)),
        ..STANDING
    };
    play(&mut moves, 0.1, near);
    assert!(moves.blow.is_some());
    play(&mut moves, 0.3, |_| STANDING);
    assert!(moves.blow.is_none() && moves.struck.iter().all(|(_, share)| *share == 0.0));
}

#[test]
fn a_blow_on_the_run_leaves_the_legs_to_the_run() {
    let mut moves = Moves::new(0);
    let running = |_| Frame {
        speed: 7.2,
        ..STANDING
    };
    play(&mut moves, 1.0, running);
    let pose = play(&mut moves, 0.2, |t| Frame {
        blow: t == 0.0,
        ..running(t)
    });
    let all = |from: usize| {
        (from..from + STRIKES)
            .map(|clip| share(&pose, clip))
            .sum::<f32>()
    };
    let upper = all(UPPER);
    assert!(upper > 0.95, "{pose:?}");
    assert!(all(STRIKE) < 0.01);
    assert!(share(&pose, RUN) > 0.0, "the legs have only the run");
}

#[test]
fn it_rises_once_and_falls_when_it_is_gone() {
    let mut moves = Moves::new(0);
    let pose = play(&mut moves, 0.5, |t| Frame {
        stood: t,
        ..STANDING
    });
    let into = pose[RISE].0;
    assert!(
        share(&pose, RISE) > 0.99 && into > 0.3 && into < 0.55,
        "{into}"
    );
    let pose = play(&mut moves, 0.1, |_| STANDING);
    assert_eq!(share(&pose, RISE), 0.0);
    let pose = play(&mut moves, 0.5, |t| Frame {
        fallen: Some(t),
        ..STANDING
    });
    assert!(share(&pose, DEATH) > 0.99);
}

/// The blow a unit's timer promises is the one the rules strike.
#[test]
fn the_next_blow_is_the_timer_the_rules_keep() {
    use arena_sim::{arena::Engaged, classes::Class};
    let (kind, _) = ghoul();
    let class = Class::from_id("necromancer").unwrap();
    let mut roster = Practice::default().arena.fighters()[..2].to_vec();
    let mut unit = Combatant::summoned(kind, 0, class, (Position { x: 0, z: 0 }, 0), 0);
    unit.engaged = Some(Engaged {
        actor: 1,
        chosen: false,
    });
    roster[1].position = Position { x: 1_500, z: 0 };
    roster.push(unit);
    let (left, every) = next_blow(&roster, 2, Some(100), (115, 0.0)).unwrap();
    assert!((every - 1.5).abs() < 1e-6 && (left - 1.0).abs() < 1e-6);
    assert_eq!(next_blow(&roster, 2, None, (115, 0.0)), None, "none yet");
    roster[1].position.x = 9_000;
    assert_eq!(next_blow(&roster, 2, Some(100), (115, 0.0)), None);
}

/// The shipped file has the clips and bones its data names, in one mesh of a
/// size six at once can bear.
#[test]
fn the_shipped_models_have_what_their_data_names() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    for index in 0..SummonId::count() {
        let kind = SummonId(index as u16);
        let Some(look) = Registry::embedded().unit_model(kind) else {
            continue;
        };
        let file = std::fs::read(root.join(&look.file)).unwrap();
        let size = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
        let doc: serde_json::Value = serde_json::from_slice(&file[20..20 + size]).unwrap();
        let names = |of: &str| -> Vec<String> {
            let all = doc[of].as_array().unwrap();
            let name = |one: &serde_json::Value| one["name"].as_str().unwrap_or("").to_owned();
            all.iter().map(name).collect()
        };
        let clips = names("animations");
        for clip in ["Idle", "Run", "Strike"] {
            assert!(
                clips.iter().any(|name| name == clip),
                "{}: {clip}",
                look.file
            );
        }
        for clip in &clips {
            assert!(
                CLIPS.contains(&clip.as_str()),
                "{}: {clip} never plays",
                look.file
            );
        }
        let nodes = names("nodes");
        for leg in &look.legs {
            assert!(nodes.contains(leg), "{}: no bone {leg}", look.file);
        }
        let triangles: u64 = (doc["meshes"].as_array().unwrap().iter())
            .flat_map(|mesh| mesh["primitives"].as_array().unwrap())
            .map(|part| part["indices"].as_u64().unwrap() as usize)
            .map(|indices| doc["accessors"][indices]["count"].as_u64().unwrap() / 3)
            .sum();
        assert!(triangles <= 12_500, "{}: {triangles} triangles", look.file);
        for image in doc["images"].as_array().unwrap() {
            let file = root.join(&look.file);
            let uri = image["uri"].as_str().expect("beside the model");
            assert!(file.parent().unwrap().join(uri).is_file(), "{uri}");
        }
    }
}

/// A place's plain figure and any player's kit are away while a unit's own body stands there, and
/// a body whose unit is gone stays, out of the roster, and then goes.
#[test]
fn a_fallen_units_body_stays_a_while_in_a_place_of_its_own() {
    let (kind, _) = ghoul();
    let class = arena_sim::classes::Class::from_id("necromancer").unwrap();
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<UnitModels>()
        .add_systems(Update, (clear, dress).chain());
    let mut practice = Practice::default();
    let mut fighters = practice.arena.fighters().to_vec();
    let place = fighters.len();
    let unit = Combatant::summoned(kind, place % 2, class, (Position { x: 0, z: 0 }, 0), 0);
    let of = who(&unit).unwrap();
    fighters.push(unit);
    assert!(practice.arena.restore_in_place(0, &fighters, None));
    // A practice roster names a look for more places than have a player.
    let worn = |actor| {
        crate::appearance::wears_a_kit(&crate::appearance::Desired::default(), &practice, actor)
    };
    assert!(worn(0) && !worn(place));
    app.insert_resource(practice);
    let kit = app
        .world_mut()
        .spawn(KitInstance::new_for(
            place,
            "characters/kits/human-male.glb",
        ))
        .id();
    let plain = app
        .world_mut()
        .spawn((FallbackActor(place), Visibility::Inherited))
        .id();
    let body = app
        .world_mut()
        .spawn((FighterBody(place), Transform::default()))
        .id();
    let own = app
        .world_mut()
        .spawn((
            ChildOf(body),
            Transform::default(),
            InheritedVisibility::VISIBLE,
            UnitBody {
                actor: place,
                who: of,
                player: Some(body),
                moves: Moves::new(place),
                at: None,
                rose: None,
                health: 1,
                swung: None,
                tick: 0,
            },
        ))
        .id();
    app.update();
    let seen = |app: &App| *app.world().get::<Visibility>(plain).unwrap();
    assert_eq!(seen(&app), Visibility::Hidden);
    assert!(app.world().get_entity(kit).is_err(), "no player's body");
    assert!(app.world().get::<Fallen>(own).is_none());
    fighters[place].health = 0;
    let mut practice = app.world_mut().resource_mut::<Practice>();
    assert!(practice.arena.restore_in_place(1, &fighters, None));
    app.update();
    assert!(app.world().get::<Fallen>(own).is_some());
    assert!(app.world().get::<ChildOf>(own).is_none());
    assert_eq!(seen(&app), Visibility::Hidden, "nobody stands there");
    // Of one that burst nothing is left.
    let mut whole = app.world_mut().get_mut::<UnitBody>(own).unwrap();
    (whole.tick, whole.at) = (1, None);
    app.world_mut().entity_mut(own).remove::<Fallen>();
    let mut practice = app.world_mut().resource_mut::<Practice>();
    let consumed = arena_sim::arena::Despawn::Consumed;
    crate::spell_vfx::on_despawned(&mut practice, place, consumed);
    assert_eq!(practice.vfx.eaten(place), Some((1, true)));
    app.update();
    assert!(app.world().get_entity(own).is_err());
}
