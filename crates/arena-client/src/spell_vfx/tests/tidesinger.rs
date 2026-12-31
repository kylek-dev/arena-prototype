//! The Tidesinger's looks (ADR 0225), its cast footprints, its beat and clips.
use super::facing::none_turns;
use super::*;
use crate::ground_areas::{self, Footprint};
use crate::spell_vfx::effects::Of;
use arena_sim::arena::Position;
use arena_sim::resources::Beat;

const TIDESINGER: Class = Class::Tidesinger;

/// Tidesinger against Tidesinger, as practice holds a match.
fn tidesingers() -> Practice {
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.arena =
        Arena::seated(arena_map::colosseum().layout, &[TIDESINGER, TIDESINGER]).unwrap();
    practice
}

/// `practice`'s arena with `change` made to its fighters.
pub(super) fn changed(
    practice: &mut Practice,
    change: impl FnOnce(&mut [arena_sim::arena::Combatant]),
) {
    let mut fighters = practice.arena.fighters().to_vec();
    change(&mut fighters);
    practice.arena = Arena::restore(practice.arena.layout().clone(), 0, fighters, None).unwrap();
}

/// The Tidesinger's abilities.
fn looked() -> Vec<&'static arena_sim::data::AbilityData> {
    let class = CombatData::embedded().class("tidesinger").unwrap();
    class.abilities.iter().collect()
}

/// The swatches its looks may use: a foam-white, spray, sea-foam or
/// pearl-nacre core over the deep sea (cerulean), the slate swell or the
/// abyss; never a sky swatch (the Riftcaller's), the Necromancer's teal
/// glows (teal-2, -3), ember, gold or leaf.
fn sea_core(swatch: &str) -> bool {
    ["night-12", "stone-7", "teal-5", "arcane-6"].contains(&swatch)
}
fn sea_glow(swatch: &str) -> bool {
    ["cerulean-1", "stone-1", "teal-1"].contains(&swatch)
}

#[test]
fn every_tidesinger_ability_has_its_own_look_in_sea_colours_without_brown_or_sky() {
    let data = CombatData::embedded();
    let class = data.class("tidesinger").unwrap();
    let others: Vec<&str> = data
        .classes()
        .iter()
        .filter(|other| other.id != class.id)
        .flat_map(|other| other.abilities.iter())
        .filter_map(|ability| ability.vfx_id.as_deref())
        .collect();
    let mut seen = Vec::new();
    for ability in looked() {
        let id = ability.id.as_str();
        let look = registry().look(spell(id));
        assert!(!look.fallback, "{id} names its look");
        assert!(!SHARED.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!others.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!seen.contains(&look.id), "{id} shares {}", look.id);
        seen.push(look.id.clone());
        let tint = look.parts.tint.clone().unwrap();
        assert!(not_brown(&tint.core) && not_brown(&tint.glow), "{id}");
        assert!(
            sea_core(&tint.core) && sea_glow(&tint.glow),
            "{id}: {} {}",
            tint.core,
            tint.glow
        );
        // A caster: every spell gestures; the glide and the stride play
        // none (the run plays from the movement), nor does the melt into a
        // pool (no melt clip exists).
        let clip = look.parts.clip;
        match id {
            "wavecrest_glide" | "flowing_stride" | "sink_beneath" => {
                assert_eq!(clip, None, "{id}");
            }
            _ => assert_eq!(clip, Some(ClipName::Cast), "{id}"),
        }
    }
    assert_eq!(seen.len(), 22, "22 abilities");
    // It holds its weapon and never swings it: a caster.
    assert!(registry().swing(TIDESINGER).is_none());
    let held = registry().weapon(TIDESINGER);
    assert_eq!(held, Some("weapons/tidesinger-bell-staff.glb"));
    // The beat's own look: a wide flat ring of droplets in its colours,
    // apart from every ability's.
    let beat = registry().beat().unwrap();
    assert_eq!(beat.id, "on-the-beat");
    assert!(!seen.contains(&beat.id));
    let tint = beat.parts.tint.clone().unwrap();
    assert!(sea_core(&tint.core) && sea_glow(&tint.glow));
    let drawn = beat.fx.as_ref().unwrap();
    assert!(
        !drawn.aura.is_empty(),
        "wet stones for as long as it is open"
    );
    assert!(drawn.cast.is_empty() && drawn.impact.is_empty());
}

/// What lasts on a body or on the floor is told apart by what it is made of:
/// no two lasting looks of the class share their shapes, where these stand
/// and the pattern on the skin; and no other class draws sea water.
#[test]
fn the_tidesingers_marks_are_not_confused_with_each_other_or_another_classs() {
    let file = riftcaller::file();
    let mut seen: Vec<(String, String)> = Vec::new();
    for ability in looked() {
        let look = riftcaller::fx(&ability.id);
        let Some(aura) = &look.aura else {
            continue;
        };
        let mut made: Vec<String> = all(&file, &aura.emit)
            .iter()
            .map(|e| format!("{:?} {:?} {:?} {}", e.kind, e.mesh, e.at, e.sprite))
            .collect();
        made.sort();
        let skin = look.skin.as_ref();
        let mark = format!("{made:?} {:?}", skin.map(|s| (s.pattern, &s.regions)));
        if let Some((other, _)) = seen.iter().find(|(_, m)| *m == mark) {
            panic!("{} looks like {other}: {mark}", ability.id);
        }
        seen.push((ability.id.clone(), mark));
    }
    assert!(seen.len() >= 11, "{}", seen.len());
    for (name, e) in &file.emitters {
        let sea = name.starts_with("sea-");
        assert!(sea || e.paint != fx_data::Paint::Water, "{name}");
    }
}

/// Whether `id`'s emitter `e` is a shape painted as water.
fn water(e: &fx_data::EmitterFile, mesh: fx_data::ShapeName) -> bool {
    e.paint == fx_data::Paint::Water && e.mesh == Some(mesh)
}

/// Every emitter something is drawn of now.
fn shown(practice: &Practice) -> Vec<u16> {
    let fx = &practice.vfx.fx;
    let particles = fx.particles().map(|p| p.emitter());
    fx.drawn_emitters().chain(particles).collect()
}

/// The emitters of `names`.
fn all(file: &registry::File, names: &[String]) -> Vec<fx_data::EmitterFile> {
    names
        .iter()
        .map(|name| file.emitters[name].clone())
        .collect()
}

#[test]
fn the_tidesingers_signature_looks_have_the_parts_its_kit_file_describes() {
    use fx_data::ShapeName as Shape;
    use riftcaller::{emitters_of, fx};
    let file = riftcaller::file();
    // Sea water, foam, silt, salt and shell, and nothing else: no light of
    // magic, no brown, no other class's colours.
    for ability in looked() {
        let look = fx(&ability.id);
        for name in emitters_of(&look) {
            let e = &file.emitters[&name];
            assert!(name.starts_with("sea-"), "{}: {name}", ability.id);
            for colour in e.color.iter().chain([&e.hot]) {
                let own = [
                    "stone-",
                    "obsidian-",
                    "teal-",
                    "night-12",
                    "cerulean-",
                    "arcane-6",
                    "leaf-",
                    "sand-",
                    "white",
                    "core",
                    "glow",
                    "accent",
                ];
                // The rose in old mother-of-pearl, which its paint dulls.
                let rose = e.paint == fx_data::Paint::Nacre && colour == "ember-6";
                let known = rose || own.iter().any(|family| colour.starts_with(family));
                assert!(
                    known && not_brown(colour),
                    "{}: {name}: {colour}",
                    ability.id
                );
            }
        }
    }
    let impact = |id: &str| all(&file, &fx(id).impact.unwrap().emit);
    let aura = |id: &str| all(&file, &fx(id).aura.unwrap().emit);
    let has = |list: &[fx_data::EmitterFile], mesh| list.iter().any(|e| water(e, mesh));
    // The heals raise water by the ally, and wash down the skin: none
    // leaves a wound. Each has a shape of its own.
    assert!(has(&impact("mounting_swell"), Shape::Splash));
    assert!(has(&impact("brimwater"), Shape::Boil));
    assert!(has(&impact("freshet"), Shape::Lee));
    let rill = fx("lilting_rill").skin.unwrap();
    assert_eq!(rill.pattern, fx_data::SkinPattern::Runs);
    // The song's swells go out from the singer to each ally.
    let song = fx("floodtide_canticle").projectile.unwrap();
    assert!(has(&all(&file, &song.emit), Shape::Breaker));
    // Nothing that lasts closes round a body (the slowed shins in the eddy
    // aside).
    for ability in looked().into_iter().filter(|a| a.id != "dragging_eddy") {
        if let Some(worn) = fx(&ability.id).aura {
            let worn = all(&file, &worn.emit);
            assert!(!has(&worn, Shape::Splash) || ability.id == "sink_beneath");
            assert!(!has(&worn, Shape::Eddy), "{}", ability.id);
        }
    }
    for id in [
        "mounting_swell",
        "brimwater",
        "drawn_ashore",
        "freshet",
        "clearing_refrain",
    ] {
        let mark = fx(id).impact.unwrap().mark.unwrap();
        assert_eq!(mark.pattern, fx_data::SkinPattern::Burn, "{id}");
        assert_eq!(mark.wound.unwrap().stamp, fx_data::Stamp::Sink, "{id}");
    }
    // One breaker goes down Rolling Breaker's strip; the eddy turns for its
    // whole zone and not before; Brimwater rises while it is cast.
    let rolls = emitters_of(&fx("rolling_breaker"));
    assert!(has(&all(&file, &rolls), Shape::Breaker));
    let eddy = fx("dragging_eddy").ground.unwrap();
    assert!(has(&all(&file, &eddy.emit), Shape::Eddy) && eddy.phases[2] >= 1.0);
    assert!(fx("brimwater").ground.unwrap().phases[0] > 0.0);
    // Every peel and move leaves water behind the unit it moves.
    for id in [
        "spindrift_ring",
        "rolling_breaker",
        "dragging_eddy",
        "drawn_ashore",
        "wavecrest_glide",
    ] {
        assert!(fx(id).trail.is_some(), "{id}");
    }
    // The controls are told apart by their outline: the bell over the
    // head, which alone stops the body dead; the sleep's low fog; the
    // silence's salt on the face; the slows at the shins.
    let bell = fx("sunken_bell").aura.unwrap();
    assert!(
        bell.still
            && all(&file, &bell.emit)
                .iter()
                .any(|e| e.mesh == Some(Shape::Bell))
    );
    let sleep = aura("shoalsleep_air");
    assert!(
        sleep
            .iter()
            .all(|e| e.at != fx_data::At::Head && e.mesh != Some(Shape::Bell))
    );
    for (id, region) in [("saltmouth", "head"), ("saltlash", "shins")] {
        let skin = fx(id).skin.unwrap_or_else(|| panic!("{id} marks the body"));
        let named = format!("{:?}", skin.regions).to_lowercase();
        assert!(named.contains(region), "{id}: {named}");
    }
    // The defences: shell, banks of water, a wave over the head.
    let shells = aura("nacre_mantle");
    let pearl = |e: &fx_data::EmitterFile| e.paint == fx_data::Paint::Nacre;
    assert!(
        shells
            .iter()
            .any(|e| pearl(e) && e.mesh == Some(Shape::Valves))
    );
    assert!(has(&aura("breakwater_veil"), Shape::Lee));
    assert!(has(&aura("hollow_of_the_wave"), Shape::Curl));
    assert!(has(&aura("sink_beneath"), Shape::Pool) && fx("sink_beneath").skin.is_some());
    // What lasts comes to an end that is seen.
    for ability in looked() {
        let look = fx(&ability.id);
        let lies = look.ground.as_ref();
        assert!(
            look.aura.is_none() || look.aura_end.is_some(),
            "{}",
            ability.id
        );
        assert!(
            lies.is_none_or(|g| g.phases[2] == 0.0) || look.ground_end.is_some(),
            "{}",
            ability.id
        );
    }
}

/// Nothing of it turns with the camera (ADR 0221), nor shows only the half
/// of a shape that is away from the eye.
#[test]
fn no_part_of_the_tidesingers_looks_turns_with_the_camera() {
    none_turns("tidesinger", &[]);
    for (name, e) in riftcaller::file().emitters {
        assert!(!name.starts_with("sea-") || !e.far, "{name}");
    }
}

/// Clearing Refrain is cast at a point, so only what it took says whom it
/// reached: it rains on each of them, the singer too, and on nobody else.
#[test]
fn clearing_refrain_rains_on_each_one_it_cleansed() {
    let refrain = spell("clearing_refrain");
    assert!(events::rinses(refrain));
    for other in ["clearwater_rinse", "freshet", "brimwater", "mounting_swell"] {
        assert!(!events::rinses(spell(other)), "{other}");
    }
    let taken = |target| ArenaEvent::Dispelled {
        actor: 0,
        target,
        spell: refrain,
        aura_caster: 1,
        aura: spell("saltlash"),
    };
    let struck = |events: Vec<ArenaEvent>, hidden: bool| {
        let mut practice = tidesingers();
        if hidden {
            practice.hidden = vec![false, true];
        }
        apply(&mut practice, events);
        let mut at: Vec<_> = practice
            .vfx
            .impacts
            .iter()
            .filter(|i| i.of == Of::Spell(refrain))
            .map(|i| i.unit)
            .collect();
        at.sort_unstable();
        at.dedup();
        at
    };
    assert_eq!(struck(vec![taken(0), taken(1)], false), [0, 1]);
    assert_eq!(struck(vec![taken(0)], false), [0]);
    assert!(struck(vec![], false).is_empty());
    assert_eq!(struck(vec![taken(0), taken(1)], true), [0]);
}

/// The ground footprint of each timed cast with one, for every viewer:
/// Brimwater's circle at its point, Rolling Breaker's strip from the
/// caster toward its target (else along its facing); hostile when the
/// caster is on the other side; none for a hidden caster or a spell with
/// no such area.
#[test]
fn brimwater_and_rolling_breaker_show_their_footprints_while_cast() {
    let cast = |id: &str, target: Option<usize>, point: Option<Position>| ActiveCastState {
        spell: spell(id),
        target,
        point,
        remaining_ticks: spell(id).spell().cast_ticks / 2,
        total_ticks: spell(id).spell().cast_ticks,
    };
    let point = Position {
        x: 4_000,
        z: -3_000,
    };
    let mut practice = tidesingers();
    let (at0, at1) = {
        let fighters = practice.arena.fighters();
        (world(fighters[0].position), world(fighters[1].position))
    };
    changed(&mut practice, |fighters| {
        fighters[0].active_cast = Some(cast("brimwater", None, Some(point)));
        fighters[1].active_cast = Some(cast("rolling_breaker", Some(0), None));
        // Turned away from its target, so its facing differs from its aim.
        fighters[1].facing = fighters[1].facing.wrapping_add(u16::MAX / 4);
    });
    let all = |_: usize| true;
    let decals = ground_areas::casting(&practice.arena, all);
    assert_eq!(decals.len(), 2);
    // The player's own Brimwater: an ally's telegraph, 8 m about the point.
    assert_eq!(decals[0].at, world(point));
    assert_eq!(decals[0].footprint, Footprint::Circle { radius_mm: 8_000 });
    assert!(!decals[0].hostile);
    assert_eq!(decals[0].phase, Phase::Telegraph);
    // The enemy's Rolling Breaker: a hostile 18 m × 4 m strip from it
    // toward the player.
    let Footprint::Strip {
        length_mm,
        width_mm,
        along,
    } = decals[1].footprint
    else {
        panic!("{:?}", decals[1]);
    };
    assert_eq!((length_mm, width_mm), (18_000, 4_000));
    assert_eq!(decals[1].at, at1);
    assert!(along.distance((at0 - at1).normalize()) < 1e-4, "{along}");
    assert!(decals[1].hostile);
    // Brimwater's water stands in its ring while it is cast.
    frame(&mut practice, 0.01, 0.0);
    let brim = registry().look(spell("brimwater")).fx.clone().unwrap();
    let drawn: Vec<_> = practice.vfx.fx.drawn_emitters().collect();
    assert!(brim.ground.iter().any(|e| drawn.contains(e)));
    // A hidden caster shows nothing (the rules hold no cast for a fallen
    // one, nor a timed one of no ticks); nor does a timed cast without
    // such an area (Mounting Swell).
    let hidden = ground_areas::casting(&practice.arena, |actor| actor != 0);
    assert_eq!(hidden.len(), 1);
    // A target hidden from the viewer is not aimed at (its position may be
    // withheld): the strip runs along the caster's facing instead.
    let Footprint::Strip { along, .. } = hidden[0].footprint else {
        panic!("{hidden:?}");
    };
    let facing = Quat::from_rotation_y(crate::network::yaw(practice.arena.fighters()[1].facing))
        * Vec3::NEG_Z;
    assert!(
        along.distance(facing.with_y(0.0).normalize()) < 1e-4,
        "{along}"
    );
    assert!(along.distance((at0 - at1).normalize()) > 1e-2, "{along}");
    let mut plain = tidesingers();
    changed(&mut plain, |fighters| {
        fighters[0].active_cast = Some(cast("mounting_swell", Some(0), None));
    });
    assert!(ground_areas::casting(&plain.arena, all).is_empty());
    // A strip without a target to aim at runs along the caster's facing.
    let mut facing = tidesingers();
    changed(&mut facing, |fighters| {
        fighters[1].active_cast = Some(cast("rolling_breaker", None, None));
        fighters[1].facing = 0;
    });
    let decals = ground_areas::casting(&facing.arena, all);
    let Footprint::Strip { along, .. } = decals[0].footprint else {
        panic!("{decals:?}");
    };
    assert!(along.distance(Vec3::NEG_Z) < 1e-4, "{along}");
}

/// The breaker rears and runs down the strip that is shown, wherever its
/// caster faces, and down none that another spell showed.
#[test]
fn the_breaker_runs_down_the_strip_that_was_shown() {
    use crate::spell_vfx::effects::Flash;
    let breaker = spell("rolling_breaker");
    let mut practice = tidesingers();
    changed(&mut practice, |fighters| {
        fighters[1].active_cast = Some(ActiveCastState {
            spell: breaker,
            target: Some(0),
            point: None,
            remaining_ticks: 5,
            total_ticks: 45,
        });
        // Off to one side of the way it is drawn to face.
        fighters[0].position.x = fighters[1].position.x + 6_000;
        fighters[0].position.z = fighters[1].position.z + 4_000;
    });
    let along = ground_areas::aim(&practice.arena, 1, |_| true).unwrap();
    let ways = |practice: &Practice, id: &str| -> Vec<Vec3> {
        let drawn = practice.vfx.fx.queued(riftcaller::emitter(id));
        drawn.into_iter().map(|(_, forward, _)| forward).collect()
    };
    let level = |way: Vec3| way.with_y(0.0).normalize_or_zero();
    frame(&mut practice, 0.02, 1.0);
    let rears = ways(&practice, "sea-rb-rear");
    assert!(!rears.is_empty() && rears.iter().all(|w| level(*w).distance(along) < 1e-3));
    changed(&mut practice, |fighters| fighters[1].active_cast = None);
    let release = |practice: &mut Practice, now: f32| {
        practice.vfx.flashes = vec![Flash {
            unit: 1,
            spell: breaker,
            age: 0.0,
            began: None,
            palm: None,
        }];
        frame(practice, 0.02, now);
        let runs = ways(practice, "sea-rb-wave");
        assert_eq!(runs.len(), 1);
        level(runs[0])
    };
    assert!(release(&mut practice, 1.02).distance(along) < 1e-3);
    // Long after, it is no longer known: the way its caster faces.
    assert!(release(&mut practice, 9.0).distance(along) > 0.1);
}

/// Call and Response's beat: the ring of droplets under a standing
/// Tidesinger while her beat is open, for every viewer who sees her;
/// none without a beat, for a hidden unit or a fallen one.
#[test]
fn an_open_beat_draws_its_ring_of_droplets_under_the_singer() {
    let ring = registry().beat().unwrap().fx.clone().unwrap().aura;
    let drawn_with = |beat: Option<Beat>, hidden: bool, health: Option<u32>| {
        let mut practice = tidesingers();
        changed(&mut practice, |fighters| {
            fighters[0].tempo.beat = beat;
            if let Some(health) = health {
                fighters[0].health = health;
            }
        });
        if hidden {
            practice.hidden = vec![true, false];
        }
        let mut drawn = std::collections::BTreeSet::new();
        for step in 0..40 {
            frame(&mut practice, 0.02, step as f32 * 0.02);
            drawn.extend(shown(&practice));
        }
        ring.iter().filter(|e| drawn.contains(e)).count()
    };
    let open = Some(Beat {
        school: spell("lilting_rill").spell().school.unwrap(),
        ticks_left: 30,
    });
    assert_eq!(drawn_with(open, false, None), ring.len());
    assert_eq!(drawn_with(None, false, None), 0);
    assert_eq!(drawn_with(open, true, None), 0, "a hidden singer");
    assert_eq!(drawn_with(open, false, Some(0)), 0, "a fallen one");
}

/// Its pushes and pulls leave a ribbon behind each unit moved, in the
/// moving spell's look, from the state.
#[test]
fn the_tidesingers_pushes_pulls_and_glide_leave_ribbons() {
    use arena_sim::forced::{ForcedMotion, MotionGoal};
    for (id, kind) in [
        ("spindrift_ring", Displacement::Knockback),
        ("rolling_breaker", Displacement::Knockback),
        ("dragging_eddy", Displacement::Pull),
        ("drawn_ashore", Displacement::Pull),
        ("wavecrest_glide", Displacement::Dash),
    ] {
        let mut practice = tidesingers();
        changed(&mut practice, |fighters| {
            fighters[1].motion = Some(ForcedMotion {
                kind,
                spell: spell(id),
                goal: MotionGoal::Point(Position { x: 0, z: -12_000 }),
                step_mm: 200,
                remaining_ticks: 6,
                untargetable: false,
            });
        });
        let wake: Vec<u16> = registry().look(spell(id)).fx.clone().unwrap().trail;
        let left = |practice: &mut Practice| {
            let mut drawn = std::collections::BTreeSet::new();
            for step in 0..6 {
                frame(practice, 0.016, step as f32 * 0.016);
                drawn.extend(shown(practice));
            }
            wake.iter().any(|e| drawn.contains(e))
        };
        assert!(left(&mut practice), "{id}");
        // Hidden from the viewer: none.
        practice.hidden = vec![false, true];
        practice.vfx = Effects::default();
        assert!(!left(&mut practice), "{id}");
    }
}

#[test]
fn a_bad_tempo_entry_is_refused_naming_it() {
    let data = CombatData::embedded();
    let refused = |from: &str, to: &str| {
        assert_eq!(
            EMBEDDED.matches(from).count(),
            1,
            "{from:?} must occur once"
        );
        Registry::parse(&EMBEDDED.replacen(from, to, 1), data).expect_err("must be refused")
    };
    let mentions = |errors: &[String], parts: &[&str]| {
        assert!(
            errors.iter().any(|e| parts.iter().all(|p| e.contains(p))),
            "no error mentions all of {parts:?}: {errors:#?}"
        );
    };
    let errors = refused("beat = \"on-the-beat\"", "beat = \"undertow\"");
    mentions(&errors, &["tempo.beat", "undertow", "not a look"]);
    // A look without motes has nothing to draw there.
    let errors = refused("beat = \"on-the-beat\"", "beat = \"freshet\"");
    mentions(&errors, &["tempo.beat", "freshet", "aura"]);
    let errors = refused("[tempo]", "[tempo]\nbar = \"on-the-beat\"");
    mentions(&errors, &["bar"]);
    // Without the table, no beat is drawn.
    let file = EMBEDDED.replacen("[tempo]\nbeat = \"on-the-beat\"\n", "", 1);
    assert!(Registry::parse(&file, data).unwrap().beat().is_none());
}
