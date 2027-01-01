//! Openings and endings (ADR 0132, [`super::super::edges`]): when they play
//! and, above all, when they must not.
use super::riftcaller::riftcallers;
use super::*;
use arena_sim::arena::Combatant;

const NONE: [(&str, SpellId); 0] = [];

fn aura(id: &str, caster: usize, remaining_ticks: u32) -> Aura {
    Aura {
        spell: spell(id),
        effect: 0,
        caster,
        remaining_ticks,
        amount: 0,
    }
}

fn zone(id: &str, at: (i32, i32), remaining_ticks: u32) -> GroundArea {
    GroundArea {
        spell: spell(id),
        centre: Position { x: at.0, z: at.1 },
        aim: 0,
        stage: Stage::Zone,
        remaining_ticks,
        holders: 0,
        entered: 0,
        anchor: None,
    }
}

/// `practice` with its state at `tick`, its fighters changed by `change`.
fn at(practice: &mut Practice, tick: u64, change: impl FnOnce(&mut Vec<Combatant>)) {
    let mut fighters = practice.arena.fighters().to_vec();
    change(&mut fighters);
    let (layout, preparation) = (
        practice.arena.layout().clone(),
        practice.arena.preparation_ticks(),
    );
    practice.arena = Arena::restore(layout, tick, fighters, None)
        .unwrap()
        .with_preparation(preparation)
        .unwrap();
}

fn bear(fighter: &mut Combatant, auras: &[Aura]) {
    fighter.auras = arena_sim::auras::Auras::from_list(auras).unwrap();
}

/// Draws a frame and says which openings and endings are under way.
fn step(practice: &mut Practice) -> Vec<(&'static str, SpellId)> {
    frame(practice, 0.02, practice.arena.tick() as f32 / 30.0);
    practice.vfx.edges.playing()
}

/// Warp Mantle on unit 0 and Bent Haven about the middle, both drawn.
fn warded() -> Practice {
    let mut practice = riftcallers();
    at(&mut practice, 100, |fighters| {
        bear(&mut fighters[0], &[aura("warp_mantle", 0, 60)]);
        fighters[0].areas = vec![zone("bent_haven", (0, 0), 60)];
    });
    // What stood before the first frame did not open.
    assert_eq!(step(&mut practice), NONE);
    practice
}

/// Both gone, on the next tick.
fn strip(practice: &mut Practice) {
    let tick = practice.arena.tick() + 1;
    at(practice, tick, |fighters| {
        bear(&mut fighters[0], &[]);
        fighters[0].areas.clear();
    });
}

fn drawn_now(practice: &Practice, id: &str) -> bool {
    let index = riftcaller::emitter(id);
    practice.vfx.fx.drawn_emitters().any(|drawn| drawn == index)
}

#[test]
fn an_ending_plays_once_as_the_lasting_look_stops() {
    let mut practice = warded();
    assert!(drawn_now(&practice, "wm-blade-a") && drawn_now(&practice, "bh-panes"));
    strip(&mut practice);
    assert_eq!(
        step(&mut practice),
        [
            ("aura_end", spell("warp_mantle")),
            ("ground_end", spell("bent_haven"))
        ]
    );
    // The ward and the dome are gone that very frame; only pieces are left.
    for gone in ["wm-blade-a", "bh-panes", "bh-slabs"] {
        assert!(!drawn_now(&practice, gone), "{gone}");
    }
    assert!(drawn_now(&practice, "wm-snap-a") && drawn_now(&practice, "bh-break"));
    // Once, and all of it out of the air soon after.
    for _ in 0..63 {
        frame(&mut practice, 0.02, 4.0);
    }
    assert_eq!(practice.vfx.edges.playing(), NONE);
    let fallen = riftcaller::emitter("wm-fall");
    assert!(practice.vfx.fx.particles().all(|p| p.emitter() != fallen));
}

#[test]
fn a_dispel_and_a_recast_elsewhere_end_it_where_it_was() {
    // Dispelled by Pare Away, in the rules.
    let mut practice = warded();
    let mut near = practice.arena.fighters().to_vec();
    near[0].position = Position { x: 0, z: 0 };
    near[1].position = Position { x: 0, z: -6_000 };
    near[0].areas.clear();
    near[1].resources.as_mut_slice()[0] = 50;
    let layout = practice.arena.layout().clone();
    practice.arena = Arena::restore(layout, 100, near, None).unwrap();
    practice.arena.set_auto_attacks(false);
    practice.vfx = Effects::default();
    assert_eq!(step(&mut practice), NONE);
    let events = practice.arena.step(&[cast(1, "pare_away", Some(0))]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, ArenaEvent::Dispelled { target: 0, .. })),
        "{events:?}"
    );
    assert_eq!(step(&mut practice), [("aura_end", spell("warp_mantle"))]);
    // Laid again elsewhere: the first spot ends, the second opens.
    let mut practice = warded();
    at(&mut practice, 101, |fighters| {
        fighters[0].areas = vec![zone("bent_haven", (9_000, 0), 180)];
    });
    assert_eq!(
        step(&mut practice),
        [
            ("ground_end", spell("bent_haven")),
            ("ground_open", spell("bent_haven"))
        ]
    );
}

#[test]
fn what_is_refreshed_or_laid_again_never_stopped() {
    let mut practice = warded();
    at(&mut practice, 101, |fighters| {
        // Refreshed by another caster; the zone laid again on the spot.
        bear(&mut fighters[0], &[aura("warp_mantle", 1, 240)]);
        fighters[0].areas = vec![zone("bent_haven", (0, 0), 180)];
    });
    assert_eq!(step(&mut practice), NONE);
}

#[test]
fn a_death_breaks_nothing() {
    // The bearer's and the owner's own.
    let mut practice = warded();
    at(&mut practice, 101, |fighters| {
        bear(&mut fighters[0], &[]);
        fighters[0].areas.clear();
        fighters[0].health = 0;
    });
    assert_eq!(step(&mut practice), NONE);
    // That of the unit an area is on.
    let mut practice = warded();
    let on = |fighters: &mut Vec<Combatant>| {
        fighters[0].areas = vec![GroundArea {
            anchor: Some(1),
            ..zone("bent_haven", (0, -6_000), 60)
        }];
    };
    at(&mut practice, 101, on);
    practice.vfx.edges.rebase();
    assert_eq!(step(&mut practice), NONE);
    at(&mut practice, 102, |fighters| {
        fighters[0].areas.clear();
        fighters[1].health = 0;
    });
    assert_eq!(step(&mut practice), NONE);
}

#[test]
fn a_round_a_world_or_a_slots_new_holder_starts_from_nothing() {
    // A round started over: an earlier tick.
    let mut practice = warded();
    at(&mut practice, 3, |fighters| {
        bear(&mut fighters[0], &[]);
        fighters[0].areas.clear();
    });
    assert_eq!(step(&mut practice), NONE);
    // Another world or match.
    let mut practice = warded();
    strip(&mut practice);
    practice.vfx = Effects::default();
    assert_eq!(step(&mut practice), NONE);
    // Someone else in the slot; and what was breaking there goes too.
    let mut practice = warded();
    strip(&mut practice);
    practice.vfx.forget(0);
    assert_eq!(step(&mut practice), NONE);
    let mut practice = warded();
    strip(&mut practice);
    assert_eq!(step(&mut practice).len(), 2);
    practice.vfx.forget(0);
    assert_eq!(practice.vfx.edges.playing(), NONE);
    // Another class in it: its kit went, nothing ended.
    let mut practice = warded();
    strip(&mut practice);
    let mut fighters = practice.arena.fighters().to_vec();
    let other = Arena::seated(practice.arena.layout().clone(), &[GLADIATOR, GLADIATOR]).unwrap();
    fighters[0] = other.fighters()[0].clone();
    practice.arena = Arena::restore(practice.arena.layout().clone(), 101, fighters, None).unwrap();
    assert_eq!(step(&mut practice), NONE);
}

/// The gates opening takes every short aura at once (ADR 0119).
#[test]
fn the_round_starting_breaks_no_ward() {
    let mut practice = riftcallers();
    practice.arena = practice.arena.clone().with_preparation(102).unwrap();
    at(&mut practice, 101, |fighters| {
        bear(&mut fighters[0], &[aura("warp_mantle", 0, 200)]);
    });
    assert_eq!(step(&mut practice), NONE);
    practice.arena.step(&[]);
    assert!(!practice.arena.preparing());
    assert!(practice.arena.fighters()[0].auras.iter().next().is_none());
    assert_eq!(step(&mut practice), NONE);
}

#[test]
fn what_changed_while_the_tab_was_away_is_past() {
    // The state jumped on.
    let mut practice = warded();
    at(&mut practice, 115, |fighters| {
        bear(&mut fighters[0], &[]);
        fighters[0].areas = vec![zone("bent_haven", (9_000, 0), 60)];
    });
    assert_eq!(step(&mut practice), NONE);
    // A frame short of that is play.
    let mut practice = warded();
    at(&mut practice, 114, |fighters| bear(&mut fighters[0], &[]));
    assert_eq!(step(&mut practice).len(), 1);
    // A long frame forgets what stood, whatever the tick, in `draw`.
    use bevy::{ecs::system::RunSystemOnce, time::TimeUpdateStrategy};
    for (wait, plays) in [(20, 2), (600, 0)] {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(warded())
            .init_resource::<crate::startup::State>()
            .init_resource::<crate::stature::Statures>()
            .init_resource::<crate::spell_vfx::palms::Palms>()
            .init_resource::<crate::spell_vfx::candles::Candles>()
            .add_systems(Update, draw);
        let world = app.world_mut();
        world
            .run_system_once(
                |mut commands: Commands,
                 mut meshes: ResMut<Assets<Mesh>>,
                 mut materials: ResMut<Assets<StandardMaterial>>| {
                    spawn(&mut commands, &mut meshes, &mut materials)
                },
            )
            .unwrap();
        world.spawn((
            Camera3d::default(),
            GlobalTransform::from_xyz(0.0, 5.0, 10.0),
        ));
        for (index, at) in drawn().0.into_iter().enumerate() {
            world.spawn((FighterVisual(index), at.unwrap()));
        }
        let pass = |ms: u64, app: &mut App| {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(ms),
            ));
            app.update();
        };
        pass(20, &mut app);
        pass(20, &mut app);
        strip(&mut app.world_mut().resource_mut::<Practice>());
        pass(wait, &mut app);
        let playing = app.world().resource::<Practice>().vfx.edges.playing();
        assert_eq!(playing.len(), plays, "after {wait} ms");
    }
}

/// Until the first snapshot of a connection is drawn, and on that frame,
/// nothing has an edge; the frames after it are play again.
#[test]
fn a_reconnect_notes_what_stands_and_goes_on() {
    let mut practice = warded();
    practice.vfx.edges.settle(true);
    assert_eq!(step(&mut practice), NONE);
    strip(&mut practice);
    practice.vfx.edges.settle(false);
    assert_eq!(step(&mut practice), NONE);
    at(&mut practice, 102, |fighters| {
        fighters[0].areas = vec![zone("bent_haven", (0, 0), 180)];
    });
    practice.vfx.edges.settle(false);
    assert_eq!(step(&mut practice), [("ground_open", spell("bent_haven"))]);
}

#[test]
fn hiding_ends_nothing_then_or_later() {
    let pieces = |practice: &Practice| {
        practice
            .vfx
            .fx
            .particles()
            .filter(|p| p.unit() == Some(0))
            .count()
    };
    // Slips away with its ward, which ends while it is gone.
    let mut practice = warded();
    practice.hidden = vec![true, false];
    at(&mut practice, 101, |fighters| bear(&mut fighters[0], &[]));
    assert_eq!(step(&mut practice), NONE);
    assert_eq!(pieces(&practice), 0);
    at(&mut practice, 102, |_| {});
    assert_eq!(step(&mut practice), NONE);
    // Back without it: nothing then either.
    practice.hidden = vec![false, false];
    at(&mut practice, 103, |_| {});
    assert_eq!(step(&mut practice), NONE);
    // An ending under way goes with its unit, pieces and all, for good.
    let mut practice = warded();
    at(&mut practice, 101, |fighters| bear(&mut fighters[0], &[]));
    assert_eq!(step(&mut practice).len(), 1);
    assert!(pieces(&practice) > 0);
    practice.hidden = vec![true, false];
    assert_eq!(step(&mut practice), NONE);
    assert_eq!(pieces(&practice), 0);
    practice.hidden = vec![false, false];
    assert_eq!(step(&mut practice), NONE);
    assert_eq!(pieces(&practice), 0);
    // An area is seen by all, a hidden owner's too: it breaks where it lay
    // and says nothing of its owner.
    let mut practice = warded();
    practice.hidden = vec![true, false];
    at(&mut practice, 101, |fighters| fighters[0].areas.clear());
    assert_eq!(step(&mut practice), [("ground_end", spell("bent_haven"))]);
    assert_eq!(pieces(&practice), 0);
}

/// Bent Haven lays its 1 s mark on those inside again every tick. With an
/// ending on that mark, a whole dome in the rules plays it once a unit,
/// as it walks out or as the dome ends, at any frame rate.
#[test]
fn a_zones_mark_ends_once_as_its_bearer_leaves() {
    let haven = spell("bent_haven");
    let marks = "\"bh-held-flecks\"] }";
    assert_eq!(EMBEDDED.matches(marks).count(), 1);
    let text = EMBEDDED.replacen(
        marks,
        &format!("{marks}\naura_end = {{ emit = [\"wm-fall\"], duration_ms = 35 }}"),
        1,
    );
    let registry = Registry::parse(&text, CombatData::embedded()).unwrap();
    for every in [1, 2, 5] {
        let mut practice = riftcallers();
        at(&mut practice, 100, |fighters| {
            fighters[0].position = Position { x: 0, z: 0 };
            fighters[1].position = Position { x: 0, z: -3_000 };
        });
        practice.arena.set_auto_attacks(false);
        let mut ends = [Vec::new(), Vec::new()];
        let mut opened = 0;
        for tick in 0..230u64 {
            let mut commands = Vec::new();
            if tick == 10 {
                commands.push(arena_sim::arena::ArenaCommand::CastAt {
                    actor: 0,
                    spell: haven,
                    point: Position { x: 0, z: -1_500 },
                });
            }
            practice.arena.step(&commands);
            if tick == 90 {
                // The enemy is out of it.
                let next = practice.arena.tick();
                at(&mut practice, next, |fighters| {
                    fighters[1].position = Position { x: 0, z: -12_000 };
                });
                practice.arena.set_auto_attacks(false);
            }
            if tick % every != 0 {
                continue;
            }
            let held = |practice: &Practice, actor: usize| {
                practice.arena.fighters()[actor]
                    .auras
                    .iter()
                    .any(|aura| aura.spell == haven)
            };
            build(
                &mut practice,
                &registry,
                &mut drawn(),
                view(),
                (0.0301, tick as f32 / 30.0),
                &mut Geometry::default(),
            );
            let births = practice.vfx.edges.started(0.0301);
            for (kind, unit) in births {
                match kind {
                    "aura_end" => {
                        assert!(!held(&practice, unit), "unit {unit} still bears it");
                        ends[unit].push(tick);
                    }
                    "ground_open" => opened += 1,
                    _ => {}
                }
            }
        }
        assert_eq!(opened, 1);
        assert_eq!((ends[0].len(), ends[1].len()), (1, 1), "{ends:?}");
        assert!(ends[1][0] >= 90 && ends[1][0] < ends[0][0], "{ends:?}");
        assert!(ends[0][0] >= 190, "{ends:?}");
    }
}

/// While it opens, the opening stands in for the lasting look, and hands
/// over to exactly what it became.
#[test]
fn an_opening_hands_over_to_the_look_it_opens() {
    let mut practice = riftcallers();
    at(&mut practice, 100, |_| {});
    assert_eq!(step(&mut practice), NONE);
    at(&mut practice, 101, |fighters| {
        fighters[0].areas = vec![zone("bent_haven", (0, 0), 180)];
    });
    assert_eq!(step(&mut practice), [("ground_open", spell("bent_haven"))]);
    assert!(drawn_now(&practice, "bh-knit") && !drawn_now(&practice, "bh-panes"));
    // Its ring lies on the true edge from the first frame.
    assert!(drawn_now(&practice, "bh-open-crack"));
    // One or the other in every frame, never neither (a blink) nor both.
    for n in 0..22 {
        frame(&mut practice, 0.02, 4.0);
        let (opens, stands) = (
            drawn_now(&practice, "bh-knit"),
            drawn_now(&practice, "bh-panes"),
        );
        assert!(opens != stands, "frame {n}: {opens} {stands}");
    }
    assert_eq!(practice.vfx.edges.playing(), NONE);
    assert!(drawn_now(&practice, "bh-panes") && !drawn_now(&practice, "bh-knit"));
    // One ended before it was open never finishes opening.
    let mut practice = riftcallers();
    assert_eq!(step(&mut practice), NONE);
    at(&mut practice, 1, |fighters| {
        fighters[0].areas = vec![zone("bent_haven", (0, 0), 180)];
    });
    assert_eq!(step(&mut practice).len(), 1);
    at(&mut practice, 2, |fighters| fighters[0].areas.clear());
    assert_eq!(step(&mut practice), [("ground_end", spell("bent_haven"))]);
}

/// What breaks or knits up is the standing piece itself: the same shape in
/// the same place, so nothing jumps as one gives way to the other.
#[test]
fn every_broken_plate_is_the_one_that_stood() {
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    let mut pairs: Vec<(String, String)> = [
        ("bh-knit", "bh-panes"),
        ("bh-heave", "bh-slabs"),
        ("bh-break", "bh-panes"),
        ("bh-break-slabs", "bh-slabs"),
    ]
    .map(|(new, old)| (new.into(), old.into()))
    .to_vec();
    for n in ["one", "two", "three", "four", "five", "six"] {
        pairs.push((format!("is-snap-{n}"), format!("is-plate-{n}")));
    }
    for n in ["a", "b", "c"] {
        pairs.push((format!("wm-snap-{n}"), format!("wm-blade-{n}")));
    }
    for (new, old) in pairs {
        let (a, b) = (&file.emitters[&new], &file.emitters[&old]);
        assert_eq!(
            (a.mesh, &a.sprite, a.orient, a.at, a.offset, a.scale, a.fit),
            (b.mesh, &b.sprite, b.orient, b.at, b.offset, b.scale, b.fit),
            "{new}"
        );
        assert_eq!(
            (a.tilt, a.turn, a.phase, a.uv_tile),
            (b.tilt, b.turn, b.phase, b.uv_tile),
            "{new}"
        );
        let worn = b.dissolve.first().copied().unwrap_or(0.0);
        let at_join = if new.starts_with("bh-knit") || new == "bh-heave" {
            a.dissolve.last()
        } else {
            a.dissolve.first()
        };
        assert_eq!(at_join.copied(), Some(worn), "{new}");
    }
}

#[test]
fn a_bad_opening_or_ending_is_refused() {
    let refused = |from: &str, to: &str| {
        assert_eq!(EMBEDDED.matches(from).count(), 1, "{from:?}");
        Registry::parse(&EMBEDDED.replacen(from, to, 1), CombatData::embedded())
            .expect_err("must be refused")
            .join("\n")
    };
    let end = "\"wm-snap-light\"], duration_ms = 280 }";
    let errors = refused(end, "\"wm-snap-light\"], duration_ms = 1300 }");
    assert!(
        errors.contains("`fx.warp-mantle.aura_end.duration_ms` 1300"),
        "{errors}"
    );
    let errors = refused(end, "\"wm-snap-light\"], duration_ms = 280, shake = 1.0 }");
    assert!(errors.contains("shake"), "{errors}");
    let errors = refused(end, "\"wm-snap-light\", \"no-such\"], duration_ms = 280 }");
    assert!(errors.contains("aura_end.emit` `no-such`"), "{errors}");
    // An edge of something the look does not have.
    let errors = refused(
        end,
        &format!("{end}\nground_end = {{ emit = [\"wm-fall\"], duration_ms = 90 }}"),
    );
    assert!(
        errors.contains("`ground`, which the look does not have"),
        "{errors}"
    );
    // Pieces hanging about past the cap, as if something still stood.
    let errors = refused(
        "[emitters.wm-fall]\n",
        "[emitters.wm-fall]\nemit_ms = 900\nrate = 20\n",
    );
    assert!(errors.contains("`wm-fall` is seen for"), "{errors}");
}
