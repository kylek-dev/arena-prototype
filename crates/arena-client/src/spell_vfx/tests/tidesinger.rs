//! The Tidesinger's looks, its cast footprints, its beat and clips (Phase 3
//! step e).
use super::*;
use crate::ground_areas::{self, Footprint};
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
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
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
    // Empty-handed and swingless: a caster with no weapon of its own.
    assert!(registry().swing(TIDESINGER).is_none());
    assert!(registry().weapon(TIDESINGER).is_none());
    assert!(!file.classes.contains_key("tidesinger"));
    // The beat's own look: a wide flat ring of droplets in its colours,
    // apart from every ability's.
    let beat = registry().beat().unwrap();
    assert_eq!(beat.id, "on-the-beat");
    assert!(!seen.contains(&beat.id));
    let tint = beat.parts.tint.clone().unwrap();
    assert!(sea_core(&tint.core) && sea_glow(&tint.glow));
    let ring = beat.parts.aura.unwrap();
    assert!(ring.height <= 0.05 && ring.radius >= 0.8 && ring.motes >= 6);
    assert!(beat.parts.cast.is_none() && beat.parts.impact.is_none());
}

/// The Tidesinger's lasting marks are told apart from every other playable
/// class's (the Necromancer's grave-teal and the Riftcaller's cold
/// white-blue above all). See [`marks_apart`].
#[test]
fn the_tidesingers_marks_are_not_confused_with_another_classs() {
    marks_apart("tidesinger", 11);
}

#[test]
fn the_tidesingers_signature_looks_have_the_parts_its_kit_file_describes() {
    let look = |id: &str| registry().look(spell(id)).clone();
    // Spindrift Ring: a ring of spray swept all round her through its 8 m.
    let ring = look("spindrift_ring").parts.swing.unwrap();
    assert!(ring.arc >= 360.0 && ring.radius >= 3.5 && ring.spin == 0.0);
    // Floodtide Canticle: a column of water turning for as long as she
    // sings, a burst on each ally every pulse.
    let column = look("floodtide_canticle").parts.swing.unwrap();
    assert!(column.spin > 0.0 && column.radius < 2.0);
    assert!(look("floodtide_canticle").parts.impact.is_some());
    // Every peel and move leaves water behind the unit it moves: the
    // knockbacks, the eddy's pull, the carried ally and the glide.
    for id in [
        "spindrift_ring",
        "rolling_breaker",
        "dragging_eddy",
        "drawn_ashore",
        "wavecrest_glide",
    ] {
        assert!(look(id).parts.trail.is_some(), "{id}");
    }
    // Drawn Ashore's wave and the glide's crest are the widest ribbons.
    let widest = look("drawn_ashore").parts.trail.unwrap().width;
    for ability in looked() {
        if let Some(trail) = look(&ability.id).parts.trail {
            assert!(trail.width <= widest, "{}", ability.id);
        }
    }
    // The whirlpool turns fastest of every glyph of the kit, lit for its
    // whole zone; Brimwater's glyph shows while it is cast.
    let eddy = look("dragging_eddy").parts.ground.unwrap();
    let brim = look("brimwater").parts.ground.unwrap();
    assert!(eddy.spin > brim.spin && eddy.phases[2] >= 1.0);
    assert!(brim.phases[0] >= 1.0);
    assert_ne!(eddy.points, brim.points);
    // The eddy's slow swirls the other way at the feet; Saltlash's slow
    // turns at the feet too, but slower, the stride's motes race.
    let (eddy, lash, stride) = (
        look("dragging_eddy").parts.aura.unwrap(),
        look("saltlash").parts.aura.unwrap(),
        look("flowing_stride").parts.aura.unwrap(),
    );
    assert!(eddy.spin < 0.0 && lash.spin > 0.0 && stride.spin > 1.5);
    for aura in [eddy, lash, stride] {
        assert!(aura.height <= 0.15);
    }
    // Sink Beneath: a still, flat pool of motes, the kit's widest at the
    // feet, and no clip.
    let pool = look("sink_beneath").parts.aura.unwrap();
    assert!(pool.height <= 0.05 && pool.spin.abs() <= 0.2 && pool.bob == 0.0);
    assert!(pool.motes > eddy.motes && pool.radius > eddy.radius);
    // The controls: the bell's still rings at the head, the sleep's dim
    // rocking motes above it, the silence's tight ring at the mouth.
    let (bell, sleep, mouth) = (
        look("sunken_bell").parts.aura.unwrap(),
        look("shoalsleep_air").parts.aura.unwrap(),
        look("saltmouth").parts.aura.unwrap(),
    );
    assert!(bell.spin == 0.0 && bell.height > 1.6);
    assert!(sleep.height > bell.height && sleep.brightness <= 1.0 && sleep.bob >= 0.3);
    assert!(mouth.radius < 0.2 && mouth.spin > 0.5);
    // The defences: Nacre Mantle's large pearl plates, the Veil's wall,
    // the Hollow's high curl.
    let (nacre, veil, hollow) = (
        look("nacre_mantle").parts.aura.unwrap(),
        look("breakwater_veil").parts.aura.unwrap(),
        look("hollow_of_the_wave").parts.aura.unwrap(),
    );
    assert_eq!(look("nacre_mantle").parts.tint.unwrap().core, "arcane-6");
    assert!(nacre.size > veil.size && nacre.size > hollow.size);
    assert!(hollow.bob > veil.bob && hollow.spin < 0.0);
    // Drowned Note is the fastest flight; Drawn Ashore's the widest burst.
    let note = look("drowned_note").parts.projectile.unwrap();
    let burst = look("drawn_ashore").parts.impact.unwrap().shards;
    for ability in looked() {
        let parts = look(&ability.id).parts;
        if let Some(flight) = parts.projectile {
            assert!(flight.speed <= note.speed, "{}", ability.id);
        }
        if let Some(impact) = parts.impact {
            assert!(impact.shards <= burst, "{}", ability.id);
        }
    }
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
    // Brimwater's glyph lies inside its ring at the glyph's height; the
    // strip draws no glyph of its own.
    let out = frame(&mut practice, 0.01, 0.0);
    let glyph = out
        .positions
        .iter()
        .filter(|p| (p[1] - GLYPH_LIFT).abs() < 1e-4)
        .count();
    let points = registry()
        .look(spell("brimwater"))
        .parts
        .ground
        .unwrap()
        .points;
    assert_eq!(glyph as u32, points * 2 * 3);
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

/// Call and Response's beat: the ring of droplets under a standing
/// Tidesinger while her beat is open, for every viewer who sees her;
/// none without a beat, for a hidden unit or a fallen one.
#[test]
fn an_open_beat_draws_its_ring_of_droplets_under_the_singer() {
    let ring = registry().beat().unwrap().parts.aura.unwrap().motes as usize;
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
        frame(&mut practice, 0.01, 0.0).positions.len()
    };
    let open = Some(Beat {
        school: spell("lilting_rill").spell().school.unwrap(),
        ticks_left: 30,
    });
    let without = drawn_with(None, false, None);
    let with = drawn_with(open, false, None);
    assert!(with > without, "{with} {without}");
    // Each mote a diamond of the same vertex count.
    assert_eq!((with - without) % ring, 0);
    assert_eq!(drawn_with(open, true, None), drawn_with(None, true, None));
    assert_eq!(
        drawn_with(open, false, Some(0)),
        drawn_with(None, false, Some(0))
    );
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
        frame(&mut practice, 0.016, 0.0);
        assert_eq!(practice.vfx.trails.len(), 1, "{id}");
        assert_eq!(practice.vfx.trails[0].spell, spell(id), "{id}");
        // Hidden from the viewer: none.
        practice.hidden = vec![false, true];
        practice.vfx.trails.clear();
        frame(&mut practice, 0.016, 0.0);
        assert!(practice.vfx.trails.is_empty(), "{id}");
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
