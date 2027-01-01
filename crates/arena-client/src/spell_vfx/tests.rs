use crate::spell_vfx::effects::SHAKES;
use crate::spell_vfx::frame_build::LANDED;
use arena_sim::arena::{Interrupter, Position, Source};
use arena_sim::spells::{SpellId, SpellType, SummonId};
use arena_sim::zones::Phase;
use bevy::prelude::*;

use super::*;
use crate::lightning::Zap;
use crate::spell_vfx::drawing::Batch;
use crate::spell_vfx::effects::{Cue, Impact, Of, Projectile, push_impact};
use crate::spell_vfx::events::{seed, unnamed_passive, zone_pulse};
use crate::spell_vfx::frame_build::build;
use crate::spell_vfx::frame_build::hand;
use crate::spell_vfx::fx::{Ctx, Fx, Run};
use crate::spell_vfx::fx_data::At;
use crate::spell_vfx::geometry::Geometry;
use crate::spell_vfx::registry::{Look, Registry};
use crate::{FighterVisual, Practice, world};
use arena_sim::{
    arena::{ActiveCastState, Arena, ArenaEvent, Displacement},
    auras::Aura,
    classes::Class,
    data::CombatData,
    forced::{ForcedMotion, MotionGoal},
    zones::{GroundArea, Stage},
};
use registry::{ClipName, EMBEDDED, NO_SCHOOL};

mod facing;
mod gladiator;
mod necromancer;
mod nightblade;
mod plaguedoctor;
mod sunwarden;

fn registry() -> &'static Registry {
    Registry::embedded()
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

/// A spell of the shipped data whose look has every part `wanted` asks
/// for, and no area (so a direct blow flies a projectile) nor a projectile
/// that flies back. Not a look of emitters, which draws nothing in its
/// first moment.
fn single_target(wanted: impl Fn(&Look) -> bool) -> SpellId {
    SpellId::all()
        .iter()
        .copied()
        .find(|&s| {
            let look = registry().look(s);
            s.spell().area.is_none()
                && look.fx.is_none()
                && !look.parts.projectile.is_some_and(|p| p.returns)
                && wanted(look)
        })
        .expect("the data has such a spell")
}

fn view() -> View {
    View {
        eye: Vec3::new(0.0, 5.0, 10.0),
        right: Vec3::X,
        up: Vec3::Y,
        ground: Default::default(),
    }
}

/// Two units drawn 6 m apart, facing each other.
fn drawn() -> Drawn {
    Drawn(
        vec![
            Some(GlobalTransform::from_xyz(0.0, 0.0, 0.0)),
            Some(GlobalTransform::from(
                Transform::from_xyz(0.0, 0.0, -6.0)
                    .with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
            )),
        ],
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    )
}

fn frame(practice: &mut Practice, dt: f32, now: f32) -> Geometry {
    let mut out = Geometry::default();
    build(
        practice,
        registry(),
        &mut drawn(),
        view(),
        (dt, now),
        &mut out,
    );
    out
}

fn hit(actor: usize, target: usize, source: Source) -> ArenaEvent {
    ArenaEvent::Hit {
        actor,
        target,
        damage: 7,
        source,
        critical: false,
    }
}

// --- the registry ---

#[test]
fn the_shipped_registry_resolves_every_spell_to_a_look_tinted_by_its_school_or_itself() {
    let data = CombatData::embedded();
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    for &s in SpellId::all() {
        let ability = data.ability(s);
        let look = registry().look(s);
        // Its own look, or its school's default.
        match ability.vfx_id.as_deref() {
            Some(id) => assert_eq!((look.id.as_str(), look.fallback), (id, false)),
            None => assert_eq!(
                (look.id.as_str(), look.fallback),
                (file.schools[&ability.school].fallback.as_str(), true),
                "{}",
                ability.id
            ),
        }
        // An old-form look as written; a new-form one (ADR 0130) as its
        // moments stand in for the old parts.
        match file.fx.get(&look.id) {
            Some(fx) => {
                assert!(!file.vfx.contains_key(&look.id), "{}", look.id);
                assert_eq!(look.parts, fx_data::parts_of(fx));
                assert!(look.fx.is_some(), "{}", look.id);
            }
            None => {
                assert_eq!(look.parts, file.vfx[&look.id]);
                assert!(look.fx.is_none(), "{}", look.id);
            }
        }
        // Both colours are palette swatches: the look's own tint (ADR
        // 0127), else its school's.
        let school = &file.schools[&ability.school];
        let (core, glow) = match &look.parts.tint {
            Some(tint) => (&tint.core, &tint.glow),
            None => (&school.core, &school.glow),
        };
        let linear = |id: &str| {
            let c = crate::palette::color(crate::palette::by_id(id).unwrap()).to_linear();
            Vec3::new(c.red, c.green, c.blue)
        };
        assert_eq!(look.core, linear(core));
        assert_eq!(look.glow, linear(glow));
    }
    // Both paths are exercised by the shipped data.
    assert!(SpellId::all().iter().any(|&s| registry().look(s).fallback));
    assert!(SpellId::all().iter().any(|&s| !registry().look(s).fallback));
}

#[test]
fn pulse_keeps_the_lightning_and_unnamed_spells_take_their_schools_default() {
    let pulse = registry().look(spell("pulse"));
    assert_eq!(pulse.id, "lightning");
    assert!(pulse.parts.beam.is_some() && pulse.parts.projectile.is_none());
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    // Break Free names no look: the schoolless default.
    let free = registry().look(spell("break_free"));
    assert!(free.fallback);
    assert_eq!(free.id, file.schools[NO_SCHOOL].fallback);
}

#[test]
fn every_school_and_none_has_an_entry_and_nothing_else_does() {
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    let data = CombatData::embedded();
    let mut wanted: Vec<&str> = data.rules().schools.iter().map(|s| s.id.as_str()).collect();
    wanted.push(NO_SCHOOL);
    wanted.sort_unstable();
    let have: Vec<&str> = file.schools.keys().map(String::as_str).collect();
    assert_eq!(have, wanted);
}

#[test]
fn a_bad_registry_is_refused_naming_each_problem() {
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
    // A swatch outside the palette.
    let errors = refused(
        "Rift = { core = \"sky-6\"",
        "Rift = { core = \"electric-blue\"",
    );
    mentions(&errors, &["schools.Rift.core", "electric-blue", "palette"]);
    // A school missing, and one the data does not have.
    let errors = refused("Song = {", "Chant = {");
    mentions(&errors, &["`Song`"]);
    mentions(&errors, &["schools.Chant", "not a school"]);
    // A default that is not a look.
    let errors = refused(
        "Blood = { core = \"ember-5\", glow = \"ember-2\", fallback = \"bolt\" }",
        "Blood = { core = \"ember-5\", glow = \"ember-2\", fallback = \"gore\" }",
    );
    mentions(&errors, &["schools.Blood.fallback", "gore"]);
    // An ability naming a look the registry lacks (Pulse's).
    let errors = refused("[vfx.lightning]", "[vfx.thunder]");
    mentions(&errors, &["pulse", "lightning", "not a look"]);
    // A badly formed id, numbers out of range, two hit parts, no parts.
    let errors = refused("[vfx.veil]", "[vfx.Veil_Look]");
    mentions(&errors, &["vfx.Veil_Look", "hyphens"]);
    let errors = refused(
        "impact = { shards = 6, size = 0.55",
        "impact = { shards = 60, size = 0.55",
    );
    mentions(&errors, &["vfx.bolt.impact.shards", "60"]);
    let errors = refused("ground = { points = 6,", "ground = { points = 2,");
    mentions(&errors, &["vfx.bolt.ground.points"]);
    let errors = refused("projectiles = 24", "projectiles = 0");
    mentions(&errors, &["limits.projectiles"]);
    let errors = refused(
        "beam = { shape = \"lightning\" }",
        "beam = { shape = \"lightning\" }\nprojectile = { shape = \"orb\", size = 0.1, speed = 9.0, max_flight_ms = 100, arc = 0.0, tail = 0.0, brightness = 1.0 }",
    );
    mentions(&errors, &["vfx.lightning", "both"]);
    let errors = refused(
        "[vfx.veil]\ncast = { size = 0.14, pulse_hz = 1.0, flash_ms = 220, brightness = 1.2 }",
        "[vfx.veil]",
    );
    mentions(&errors, &["vfx.veil", "no parts"]);
    // Unknown keys are refused, not ignored.
    let errors = refused("[vfx.veil]\n", "[vfx.veil]\nsparkle = true\n");
    mentions(&errors, &["sparkle"]);
    let errors = refused(
        "shape = \"orb\", size = 0.14",
        "shape = \"ring\", size = 0.14",
    );
    mentions(&errors, &["ring"]);
}

// --- events into effects ---

#[test]
fn a_direct_blow_flies_its_projectile_then_bursts_on_arrival() {
    let s = single_target(|look| look.parts.projectile.is_some() && look.parts.impact.is_some());
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(&mut practice, vec![hit(0, 1, Source::Spell(s))]);
    assert_eq!(practice.vfx.projectiles.len(), 1);
    assert!(
        practice.vfx.impacts.is_empty(),
        "the impact waits for the flight"
    );
    let part = registry().look(s).parts.projectile.unwrap();
    let out = frame(&mut practice, 0.0, 0.0);
    assert!(!out.is_empty());
    // The flight never outlasts its cap.
    let mut waited = 0.0;
    while !practice.vfx.projectiles.is_empty() {
        frame(&mut practice, 0.02, waited);
        waited += 0.02;
        assert!(waited <= part.max_flight_ms as f32 / 1000.0 + 0.05);
    }
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].unit, 1);
    let life = registry().look(s).parts.impact.unwrap().duration_ms as f32 / 1000.0;
    frame(&mut practice, life + 0.01, 1.0);
    assert!(practice.vfx.is_empty());
    assert!(
        frame(&mut practice, 0.02, 1.1).is_empty(),
        "nothing left to draw"
    );
}

#[test]
fn a_heal_draws_its_look_too_and_weapon_swings_draw_nothing() {
    let s = single_target(|look| look.parts.projectile.is_some());
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(
        &mut practice,
        vec![ArenaEvent::Healed {
            actor: 0,
            target: 1,
            amount: 3,
            source: Source::Spell(s),
            critical: false,
        }],
    );
    assert_eq!(practice.vfx.projectiles.len(), 1);
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(
        &mut practice,
        vec![
            hit(0, 1, Source::AutoAttack),
            hit(0, 1, Source::Environment),
        ],
    );
    assert!(practice.vfx.is_empty() && practice.zaps.is_empty());
}

/// An instant spell striking its own caster flashes on the hand and still
/// bursts on the caster: the flash is keyed apart from the blow.
#[test]
fn an_instant_spell_striking_its_own_caster_draws_its_impact() {
    let s = SpellId::all()
        .iter()
        .copied()
        .find(|&s| {
            let look = registry().look(s);
            s.spell().cast_ticks == 0 && look.parts.cast.is_some() && look.parts.impact.is_some()
        })
        .expect("the data has such a spell");
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(&mut practice, vec![hit(0, 0, Source::Spell(s))]);
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].unit, 0);
    assert!(practice.vfx.projectiles.is_empty());
}

#[test]
fn a_self_blow_or_an_area_blow_bursts_without_a_flight() {
    let s = single_target(|look| look.parts.projectile.is_some() && look.parts.impact.is_some());
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(&mut practice, vec![hit(1, 1, Source::Spell(s))]);
    assert!(practice.vfx.projectiles.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    let area = SpellId::all()
        .iter()
        .copied()
        .find(|&s| {
            s.spell().area.is_some() && s.spell().channel.is_none() && {
                let parts = &registry().look(s).parts;
                parts.projectile.is_some() && parts.impact.is_some()
            }
        })
        .expect("an area spell with a flying look");
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(&mut practice, vec![hit(0, 1, Source::Spell(area))]);
    assert!(practice.vfx.projectiles.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
}

/// A channel over an area sends each pulse from who channels it to everybody
/// it reaches; on themselves it lands at once.
#[test]
fn the_pulses_of_a_channel_over_an_area_fly_to_each_it_reaches() {
    let song = SpellId::named("floodtide_canticle");
    assert!(song.spell().area.is_some() && song.spell().channel.is_some());
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(&mut practice, vec![hit(0, 0, Source::Spell(song))]);
    assert!(practice.vfx.projectiles.is_empty());
    apply(&mut practice, vec![hit(0, 1, Source::Spell(song))]);
    assert_eq!(practice.vfx.projectiles.len(), 1);
}

#[test]
fn pulses_over_time_burst_smaller_only_when_the_look_asks() {
    let pulsing = SpellId::all()
        .iter()
        .copied()
        .find(|&s| {
            registry()
                .look(s)
                .parts
                .impact
                .is_some_and(|i| i.periodic > 0.0)
        })
        .expect("a look that bursts on pulses");
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(&mut practice, vec![hit(0, 1, Source::Periodic(pulsing))]);
    assert!(practice.vfx.projectiles.is_empty(), "a pulse never flies");
    let scale = registry().look(pulsing).parts.impact.unwrap().periodic;
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].scale, scale);
    assert!(scale < 1.0);
    let quiet = SpellId::all()
        .iter()
        .copied()
        .find(|&s| {
            registry()
                .look(s)
                .parts
                .impact
                .is_some_and(|i| i.periodic == 0.0)
        })
        .expect("a look that stays quiet on pulses");
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(&mut practice, vec![hit(0, 1, Source::Periodic(quiet))]);
    assert!(practice.vfx.is_empty() && practice.zaps.is_empty());
}

#[test]
fn effects_are_capped_dropping_the_oldest_without_growing() {
    let s = single_target(|look| look.parts.projectile.is_some());
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    let limit = registry().limits.projectiles;
    let capacity = practice.vfx.projectiles.capacity();
    assert!(capacity >= limit);
    for _ in 0..limit + 5 {
        // One blow a tick: the same spell landing twice in a tick draws once.
        practice.arena.step(&[]);
        apply(&mut practice, vec![hit(0, 1, Source::Spell(s))]);
    }
    assert_eq!(practice.vfx.projectiles.len(), limit);
    assert_eq!(
        practice.vfx.projectiles.capacity(),
        capacity,
        "no reallocation"
    );
    let pulse = spell("pulse");
    for _ in 0..registry().limits.lightning + 3 {
        apply(&mut practice, vec![hit(0, 1, Source::Spell(pulse))]);
    }
    assert_eq!(practice.zaps.len(), registry().limits.lightning);
}

#[test]
fn a_teleport_streaks_and_a_timed_move_leaves_it_to_the_trail() {
    let blink = SpellId::all()
        .iter()
        .copied()
        .find(|&s| registry().look(s).parts.trail.is_some())
        .expect("a look with a trail");
    let moved = |kind| ArenaEvent::Displaced {
        actor: 0,
        target: 0,
        spell: blink,
        kind,
        from: Position { x: 0, z: 0 },
        to: Position {
            x: 4_000,
            z: -2_000,
        },
    };
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(&mut practice, vec![moved(Displacement::Teleport)]);
    assert_eq!(practice.vfx.streaks.len(), 1);
    assert_eq!(practice.vfx.streaks[0].to, Vec3::new(4.0, 0.0, -2.0));
    let first = frame(&mut practice, 0.01, 0.0);
    let told = &practice.vfx.fx;
    assert!(
        !first.is_empty() || told.drawn_emitters().count() + told.particles().count() > 0,
        "the first or the second generation's"
    );
    let life = registry().look(blink).parts.trail.unwrap().duration_ms as f32 / 1000.0;
    frame(&mut practice, life, 0.5);
    assert!(practice.vfx.streaks.is_empty());
    // A timed move: no streak, its trail comes from the state. Its
    // mover's instant cast flashes (ADR 0127), nothing more.
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(&mut practice, vec![moved(Displacement::Knockback)]);
    assert!(practice.vfx.streaks.is_empty() && practice.vfx.trails.is_empty());
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.impacts.is_empty());
}

// --- hiding (ADR 0109, 0112) ---

#[test]
fn nothing_is_drawn_for_a_unit_hidden_from_this_player() {
    // A timed cast, so no hand flash on the shown caster outlives the blow.
    let s = SpellId::all()
        .iter()
        .copied()
        .find(|&s| {
            let look = registry().look(s);
            s.spell().area.is_none()
                && s.spell().cast_ticks > 0
                && look.parts.projectile.is_some()
                && look.parts.impact.is_some()
        })
        .expect("the data has such a spell");
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.hidden = vec![false, true];
    // A hidden caster's blow: no flight, no lightning that would show
    // where it stands; the struck player still sees the burst.
    apply(
        &mut practice,
        vec![
            hit(1, 0, Source::Spell(s)),
            hit(1, 0, Source::Spell(spell("pulse"))),
        ],
    );
    assert!(practice.vfx.projectiles.is_empty());
    assert!(practice.zaps.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].unit, 0);
    // A blow, a pulse or a teleport on the hidden unit: nothing at all.
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.hidden = vec![false, true];
    apply(
        &mut practice,
        vec![
            hit(0, 1, Source::Spell(s)),
            hit(0, 1, Source::Spell(spell("pulse"))),
            hit(0, 1, Source::Periodic(s)),
            ArenaEvent::Displaced {
                actor: 1,
                target: 1,
                spell: spell("test_blink"),
                kind: Displacement::Teleport,
                from: Position { x: 0, z: 0 },
                to: Position { x: 1_000, z: 0 },
            },
        ],
    );
    let vfx = &practice.vfx;
    assert!(vfx.projectiles.is_empty() && vfx.impacts.is_empty() && vfx.streaks.is_empty());
    assert!(practice.zaps.is_empty());
    // Only the player's own instant casts flash on the player's hand.
    assert!(vfx.flashes.iter().all(|flash| flash.unit == 0));
    // An effect under way stops when its unit slips into hiding.
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(&mut practice, vec![hit(0, 1, Source::Spell(s))]);
    practice.hidden = vec![false, true];
    assert!(frame(&mut practice, 0.01, 0.0).is_empty());
    assert!(practice.vfx.is_empty());
}

#[test]
fn a_hidden_units_cast_auras_and_moves_draw_nothing() {
    let mut practice = Practice {
        arena: busy_arena(),
        ..default()
    };
    assert!(
        !frame(&mut practice, 0.01, 0.0).is_empty(),
        "all shown: drawn"
    );
    let mut practice = Practice {
        arena: busy_arena(),
        hidden: vec![true, true],
        ..default()
    };
    // Only the ground glyph, which follows its ring (see below).
    let out = frame(&mut practice, 0.01, 0.0);
    assert!(
        out.positions
            .iter()
            .all(|p| (p[1] - GLYPH_LIFT).abs() < 1e-4)
    );
    assert!(practice.vfx.trails.is_empty());
}

// --- state into lasting parts ---

/// Fighter 0 casting Rift Bolt and holding a ground area; fighter 1 under
/// an aura and being knocked back. Both play the test melee fixture.
fn busy_arena() -> Arena {
    let seated = Arena::seated(
        arena_map::colosseum().layout,
        &[Class::TestMelee, Class::TestMelee],
    )
    .unwrap();
    let mut fighters = seated.fighters().to_vec();
    let bolt = spell("rift_bolt");
    fighters[0].active_cast = Some(ActiveCastState {
        spell: bolt,
        target: Some(1),
        point: None,
        remaining_ticks: bolt.spell().cast_ticks / 2,
        total_ticks: bolt.spell().cast_ticks,
    });
    fighters[0].areas = vec![GroundArea {
        spell: spell("test_ground_flare"),
        centre: Position {
            x: 3_000,
            z: -2_000,
        },
        aim: 0,
        stage: Stage::Telegraph,
        remaining_ticks: 25,
        holders: 0,
        entered: 0,
        anchor: None,
    }];
    let venom = spell("test_venom");
    fighters[1].auras = arena_sim::auras::Auras::from_list(&[Aura {
        spell: venom,
        effect: 0,
        caster: 0,
        remaining_ticks: 30,
        amount: 0,
    }])
    .unwrap();
    fighters[1].motion = Some(ForcedMotion {
        kind: Displacement::Knockback,
        spell: spell("test_shove"),
        goal: MotionGoal::Point(Position { x: 0, z: -9_000 }),
        step_mm: 200,
        remaining_ticks: 6,
        untargetable: false,
    });
    Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap()
}

#[test]
fn the_state_draws_cast_glow_aura_motes_a_ground_glyph_and_a_trail() {
    // The shipped looks of these fixture spells have the parts drawn.
    let parts = |key: &str| registry().look(spell(key)).parts.clone();
    assert!(parts("rift_bolt").cast.is_some());
    assert!(parts("test_venom").aura.is_some());
    assert!(parts("test_ground_flare").ground.is_some());
    assert!(parts("test_shove").trail.is_some());
    let mut practice = Practice {
        arena: busy_arena(),
        ..default()
    };
    let out = frame(&mut practice, 0.01, 0.0);
    let near = |point: Vec3, within: f32| {
        out.positions
            .iter()
            .any(|p| Vec3::from_array(*p).distance(point) < within)
    };
    let caster = drawn().0[0].unwrap();
    assert!(
        near(hand(&registry().body, &caster), 0.01),
        "a glow on the hand"
    );
    assert!(near(Vec3::new(3.0, GLYPH_LIFT, -2.0), 5.0), "a glyph");
    // Every glyph vertex lies flat just above the floor.
    assert!(
        out.positions
            .iter()
            .filter(|p| (p[1] - GLYPH_LIFT).abs() < 1e-4)
            .count()
            >= 6
    );
    assert_eq!(practice.vfx.trails.len(), 1, "a trail starts with the move");
    // Valid geometry: indices in range, finite non-negative colours.
    assert_eq!(out.positions.len(), out.colors.len());
    assert_eq!(out.indices.len() % 3, 0);
    assert!(
        out.indices
            .iter()
            .all(|&i| (i as usize) < out.positions.len())
    );
    assert!(
        out.colors
            .iter()
            .flatten()
            .all(|c| c.is_finite() && *c >= 0.0)
    );

    // The move ends: the trail fades out and goes.
    let mut fighters = practice.arena.fighters().to_vec();
    fighters[1].motion = None;
    let layout = practice.arena.layout().clone();
    practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
    frame(&mut practice, 0.01, 0.1);
    assert_eq!(practice.vfx.trails.len(), 1);
    let fade = parts("test_shove").trail.unwrap().duration_ms as f32 / 1000.0;
    frame(&mut practice, fade, 0.2);
    assert!(practice.vfx.trails.is_empty());
}

#[test]
fn auras_draw_at_most_the_cap_per_unit_and_never_for_passives() {
    let limits = registry().limits;
    let seated = Arena::seated(
        arena_map::colosseum().layout,
        &[Class::TestMelee, Class::TestMelee],
    )
    .unwrap();
    let mut fighters = seated.fighters().to_vec();
    // One aura of each of a few looks with motes.
    let with_motes: Vec<SpellId> = [
        "test_venom",
        "test_hex",
        "test_renew",
        "test_gash",
        "test_fever",
    ]
    .into_iter()
    .map(spell)
    .filter(|&s| registry().look(s).parts.aura.is_some())
    .collect();
    assert!(with_motes.len() > limits.auras_per_unit);
    let list: Vec<Aura> = with_motes
        .iter()
        .map(|&s| Aura {
            spell: s,
            effect: 0,
            caster: 0,
            remaining_ticks: 30,
            amount: 0,
        })
        .collect();
    fighters[1].auras = arena_sim::auras::Auras::from_list(&list).unwrap();
    let arena = Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap();
    let mut practice = Practice { arena, ..default() };
    let out = frame(&mut practice, 0.01, 0.0);
    // Each mote is one diamond of five vertices.
    let motes: u32 = with_motes
        .iter()
        .take(limits.auras_per_unit)
        .map(|&s| registry().look(s).parts.aura.unwrap().motes)
        .sum();
    assert_eq!(out.positions.len() as u32, motes * 5);
}

#[test]
fn what_holds_a_unit_is_drawn_whatever_else_it_already_bears() {
    let limits = registry().limits;
    let mut practice = nightblades();
    let laid = |id: &str| {
        let spell = spell(id);
        let held = |effect: &u8| arena_sim::auras::aura_spec(spell, *effect).is_some();
        Aura {
            spell,
            effect: (0..8).find(held).unwrap(),
            caster: 0,
            remaining_ticks: 60,
            // A finisher's bleed carries its pulse (ADR 0108).
            amount: u32::from(id == "hollow_rend"),
        }
    };
    // Worn down first, then stunned.
    let list = ["gloomscar", "hollow_rend", "crescent_toss", "hiltfall"].map(laid);
    assert!(list.len() > limits.auras_per_unit);
    let mut fighters = practice.arena.fighters().to_vec();
    fighters[1].auras = arena_sim::auras::Auras::from_list(&list).unwrap();
    practice.arena = Arena::restore(practice.arena.layout().clone(), 0, fighters, None).unwrap();
    frame(&mut practice, 0.2, 0.0);
    let registry = registry();
    let stun = registry.look(spell("hiltfall")).fx.clone().unwrap();
    let drawn: Vec<u16> = practice.vfx.fx.drawn_emitters().collect();
    assert!(
        stun.aura.iter().any(|emitter| drawn.contains(emitter)),
        "{drawn:?}"
    );
}

// --- the system ---

#[test]
fn a_blow_shows_the_batch_then_hides_it_when_every_effect_is_done() {
    use bevy::{ecs::system::RunSystemOnce, time::TimeUpdateStrategy};
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
        .init_asset::<Mesh>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Practice>()
        .init_resource::<crate::startup::State>()
        .init_resource::<crate::stature::Statures>()
        .init_resource::<super::palms::Palms>()
        .init_resource::<super::candles::Candles>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(50),
        ))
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
    let batch = world.query::<&Batch>().single(world).unwrap().0.clone();
    let shown = |app: &mut App| {
        let world = app.world_mut();
        *world
            .query_filtered::<&Visibility, With<Batch>>()
            .single(world)
            .unwrap()
    };
    let vertices = |app: &App| {
        app.world()
            .resource::<Assets<Mesh>>()
            .get(&batch)
            .unwrap()
            .count_vertices()
    };
    app.update();
    assert_eq!(
        shown(&mut app),
        Visibility::Hidden,
        "no spell, nothing drawn"
    );

    let s = single_target(|look| look.parts.projectile.is_some() && look.parts.impact.is_some());
    apply(
        &mut app.world_mut().resource_mut::<Practice>(),
        vec![hit(0, 1, Source::Spell(s))],
    );
    app.update();
    assert_eq!(shown(&mut app), Visibility::Visible);
    let one = vertices(&app);
    assert!(one > 0);
    // A second blow draws alongside the first.
    apply(
        &mut app.world_mut().resource_mut::<Practice>(),
        vec![hit(1, 0, Source::Spell(s))],
    );
    app.update();
    assert!(vertices(&app) > one);
    for _ in 0..40 {
        app.update();
    }
    assert_eq!(shown(&mut app), Visibility::Hidden);
    assert!(app.world().resource::<Practice>().vfx.is_empty());
}

#[test]
fn the_zap_cap_and_seed_still_come_from_the_lightning() {
    // The registry decides when; the lightning keeps its look and seed.
    let mut zaps = Vec::new();
    for tick in 0..(registry().limits.lightning as u64 + 2) {
        push_zap(&mut zaps, Zap::new(0, 1, tick));
    }
    assert_eq!(zaps.len(), registry().limits.lightning);
    assert_eq!(zaps[0], Zap::new(0, 1, 2), "the oldest went first");
}

fn apply(practice: &mut Practice, events: Vec<ArenaEvent>) {
    crate::apply_practice_events(practice, events);
}

// --- spells that neither damage nor heal (review of slice 2.3) ---

fn applied(actor: usize, target: usize, spell: SpellId) -> ArenaEvent {
    ArenaEvent::AuraApplied {
        actor,
        target,
        spell,
        effect: 0,
        duration_ticks: 90,
    }
}

#[test]
fn a_control_flies_and_bursts_once_however_many_events_it_sends() {
    // Clout: an instant control of the test class, no damage.
    let clout = spell("clout");
    assert!(registry().look(clout).parts.impact.is_some());
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(
        &mut practice,
        vec![
            ArenaEvent::ControlApplied {
                actor: 0,
                target: 1,
                spell: clout,
                control: arena_sim::spells::Control::Stun,
                duration_ticks: 60,
            },
            applied(0, 1, clout),
        ],
    );
    let drawn = practice.vfx.projectiles.len() + practice.vfx.impacts.len();
    assert_eq!(drawn, 1, "one blow for the control and its aura");
    // The instant cast flashes on the caster's hand, once.
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert_eq!(practice.vfx.flashes[0].unit, 0);
    assert!(!frame(&mut practice, 0.01, 0.0).is_empty());
    // Hidden caster: no flight and no flash; the struck player still sees
    // the burst. Hidden target: nothing.
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.hidden = vec![false, true];
    apply(&mut practice, vec![applied(1, 0, clout)]);
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.flashes.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.hidden = vec![false, true];
    apply(&mut practice, vec![applied(0, 1, clout)]);
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.impacts.is_empty());
    assert_eq!(practice.vfx.flashes.len(), 1, "the player's own flash");
}

#[test]
fn an_ally_buff_lands_from_the_caster_and_a_self_buff_flashes() {
    // Bulwark: an instant buff on a friendly target.
    let bulwark = spell("bulwark");
    let parts = registry().look(bulwark).parts.clone();
    assert!(parts.cast.is_some() && parts.aura.is_some() && parts.impact.is_some());
    // Practice 2v2: actors 0 and 2 are teammates.
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    apply(
        &mut practice,
        vec![ArenaEvent::AuraRefreshed {
            actor: 0,
            target: 2,
            spell: bulwark,
            effect: 0,
            duration_ticks: 90,
        }],
    );
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert_eq!(
        practice.vfx.projectiles.len() + practice.vfx.impacts.len(),
        1,
        "the buff lands on the ally"
    );
    // On oneself: the flash alone. On a hidden ally: the flash alone.
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    apply(&mut practice, vec![applied(0, 0, bulwark)]);
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.impacts.is_empty());
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    practice.hidden = vec![false, false, true, false];
    apply(&mut practice, vec![applied(0, 2, bulwark)]);
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.impacts.is_empty());
    // A hidden caster's self buff: nothing.
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    practice.hidden = vec![false, true, false, false];
    apply(&mut practice, vec![applied(1, 1, bulwark)]);
    assert!(practice.vfx.is_empty());
}

#[test]
fn an_interrupt_flies_at_the_unit_whose_cast_it_stopped() {
    let quell = spell("quell");
    let by = Interrupter {
        actor: 0,
        spell: quell,
        lockout_ticks: quell.spell().interrupt_lockout_ticks(),
    };
    let stopped = |by| ArenaEvent::CastInterrupted {
        actor: 1,
        spell: spell("rift_bolt"),
        reason: arena_sim::arena::InterruptReason::Interrupted,
        by: Some(by),
    };
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    // The rules also report Quell's completion; one flash either way.
    apply(
        &mut practice,
        vec![
            ArenaEvent::CastCompleted {
                actor: 0,
                spell: quell,
                target: Some(1),
            },
            stopped(by),
        ],
    );
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert_eq!(practice.vfx.projectiles.len(), 1);
    assert_eq!(practice.vfx.projectiles[0].target, 1);
    // A whiffed interrupt still flashes; moving cancels draw nothing.
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(
        &mut practice,
        vec![ArenaEvent::CastCompleted {
            actor: 0,
            spell: quell,
            target: Some(1),
        }],
    );
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert!(practice.vfx.projectiles.is_empty());
    // Hidden interrupter: the stopped player sees a burst, not where it
    // came from; hidden victim: only the player's own flash.
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.hidden = vec![false, true];
    apply(
        &mut practice,
        vec![ArenaEvent::CastInterrupted {
            actor: 0,
            spell: spell("rift_bolt"),
            reason: arena_sim::arena::InterruptReason::Interrupted,
            by: Some(Interrupter { actor: 1, ..by }),
        }],
    );
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.flashes.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.hidden = vec![false, true];
    apply(&mut practice, vec![stopped(by)]);
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.impacts.is_empty());
}

#[test]
fn passive_auras_and_timed_casts_do_not_flash() {
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    // Rift Bolt is a timed cast: its glow ran during the cast.
    apply(
        &mut practice,
        vec![ArenaEvent::CastCompleted {
            actor: 0,
            spell: spell("rift_bolt"),
            target: Some(1),
        }],
    );
    assert!(practice.vfx.flashes.is_empty());
    // A passive drawing its school's default (one naming a look of its
    // own draws it: the Sunwarden's tests below).
    if let Some(&passive) = SpellId::all()
        .iter()
        .find(|&&s| s.spell().spell_type == SpellType::Passive && registry().look(s).fallback)
    {
        apply(&mut practice, vec![applied(0, 1, passive)]);
        assert!(practice.vfx.is_empty());
    }
}

#[test]
fn many_arrivals_in_one_frame_all_burst() {
    let s = single_target(|look| look.parts.projectile.is_some() && look.parts.impact.is_some());
    let limits = registry().limits;
    let count = limits.projectiles.min(limits.impacts);
    assert!(count > 8);
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    for tick in 0..count {
        practice.vfx.projectiles.push(Projectile {
            actor: 0,
            target: 1,
            spell: s,
            seed: tick as u32,
            age: 0.0,
            flight: None,
            back: false,
            empty: false,
            palm: None,
            found: default(),
        });
    }
    let capacity = practice.vfx.arrived.capacity();
    frame(&mut practice, 10.0, 0.0);
    assert!(practice.vfx.projectiles.is_empty());
    assert_eq!(practice.vfx.impacts.len(), count);
    assert_eq!(
        practice.vfx.arrived.capacity(),
        capacity,
        "the buffer is reused"
    );
}

#[test]
fn ground_glyphs_follow_the_rings_whoever_owns_the_area() {
    // ground_areas draws every area the state holds (the server sends none
    // of a hidden unit); the glyph goes with its ring.
    let mut practice = Practice {
        arena: busy_arena(),
        hidden: vec![true, true],
        ..default()
    };
    let out = frame(&mut practice, 0.01, 0.0);
    let glyph = out
        .positions
        .iter()
        .filter(|p| (p[1] - GLYPH_LIFT).abs() < 1e-4)
        .count();
    let decals = crate::ground_areas::decals(&practice.arena).len();
    assert_eq!(decals, 1);
    let points = registry()
        .look(spell("test_ground_flare"))
        .parts
        .ground
        .unwrap()
        .points;
    assert_eq!(glyph as u32, points * 2 * 3);
    assert_eq!(
        out.positions.len(),
        glyph,
        "and nothing else of hidden units"
    );
}

// --- the Gladiator's looks, swings and clips (Phase 3 step e, ADR 0127) ---

const GLADIATOR: Class = Class::Gladiator;

/// Gladiator against Gladiator, as practice holds a match.
fn gladiators() -> Practice {
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.arena = Arena::seated(arena_map::colosseum().layout, &[GLADIATOR, GLADIATOR]).unwrap();
    practice
}

/// The looks every class shared before Phase 3 (ADR 0122).
const SHARED: [&str; 12] = [
    "bolt",
    "strike",
    "lightning",
    "heavy-bolt",
    "mend",
    "hex",
    "ward",
    "bind",
    "nova",
    "rush",
    "blink",
    "veil",
];

/// A swatch with no brown in it: the wood and ochre families, the darker
/// sands and the darkest golds are brown.
fn not_brown(swatch: &str) -> bool {
    !(swatch.starts_with("wood-")
        || swatch.starts_with("ochre-")
        || [
            "sand-1", "sand-2", "sand-3", "sand-4", "sand-5", "gold-1", "gold-2",
        ]
        .contains(&swatch))
}

#[test]
fn turning_arcs_are_capped_a_frame() {
    let mut practice = gladiators();
    let millwheel = spell("millwheel");
    let mut fighters = practice.arena.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        fighter.active_cast = Some(ActiveCastState {
            spell: millwheel,
            target: Some(1 - actor),
            point: None,
            remaining_ticks: 10,
            total_ticks: millwheel.spell().cast_ticks,
        });
    }
    let layout = practice.arena.layout().clone();
    practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
    // The whirl of blades itself, in place of the dust its look shows.
    let mut file: toml::Table = toml::from_str(EMBEDDED).unwrap();
    let table = |file: &mut toml::Table, key: &str, run: &dyn Fn(&mut toml::Table)| {
        run(file[key].as_table_mut().unwrap());
    };
    table(&mut file, "fx", &|fx| drop(fx.remove("millwheel")));
    table(&mut file, "emitters", &|all| {
        all.retain(|id, _| !id.starts_with("gm-"));
    });
    let arc = "swing = { arc = 220.0, radius = 1.9, width = 0.45, height = 1.0, tilt = 4.0, spin = -1.6, duration_ms = 300, brightness = 1.8 }";
    let arc: toml::Value = toml::from_str(arc).unwrap();
    table(&mut file, "vfx", &|vfx| {
        vfx.insert("millwheel".into(), arc.clone());
    });
    let text = toml::to_string(&file).unwrap();
    let whirling = Registry::parse(&text, CombatData::embedded()).unwrap();
    let mut limited = whirling.clone();
    limited.limits.swings = 1;
    let draw = |registry: &Registry, practice: &mut Practice| {
        let mut out = Geometry::default();
        build(
            practice,
            registry,
            &mut drawn(),
            view(),
            (0.01, 0.0),
            &mut out,
        );
        out.positions.len()
    };
    let both = draw(&whirling, &mut practice);
    let one = draw(&limited, &mut practice);
    assert!(one > 0 && one * 2 == both, "{one} of {both}");
}

// --- the Nightblade's looks, swings and clips (Phase 3 step e, ADR 0127) ---

const NIGHTBLADE: Class = Class::Nightblade;

/// Nightblade against Nightblade, as practice holds a match.
fn nightblades() -> Practice {
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.arena =
        Arena::seated(arena_map::colosseum().layout, &[NIGHTBLADE, NIGHTBLADE]).unwrap();
    practice
}

/// `practice`'s arena with `auras` (spell, effect, amount) on fighter 0.
fn bearing(mut practice: Practice, auras: &[(&str, u8, u32)]) -> Practice {
    let mut fighters = practice.arena.fighters().to_vec();
    let list: Vec<Aura> = auras
        .iter()
        .map(|&(id, effect, amount)| Aura {
            spell: spell(id),
            effect,
            caster: 0,
            remaining_ticks: 90,
            amount,
        })
        .collect();
    fighters[0].auras = arena_sim::auras::Auras::from_list(&list).unwrap();
    let layout = practice.arena.layout().clone();
    practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
    practice
}

/// The Riftcaller's lasting marks are drawn in the new form (ADR 0130):
/// painted sprites, shapes and particles, never another class's motes, so
/// none of them is among the marks [`marks_apart`] compares. Its marks
/// apart from each other: tests/riftcaller.rs.
#[test]
fn the_riftcallers_marks_are_not_confused_with_another_classs() {
    let class = CombatData::embedded().class("riftcaller").unwrap();
    assert!(marks(class).is_empty());
    let painted = class
        .abilities
        .iter()
        .filter(|a| {
            registry()
                .look(spell(&a.id))
                .fx
                .as_ref()
                .is_some_and(|m| !m.aura.is_empty())
        })
        .count();
    assert!(painted >= 14, "{painted}");
}

/// The lasting marks a class's abilities draw: each aura look's id, its
/// two swatches and its motes, an ability's `procs` look included
/// (Contaminated).
type Mark = (String, (String, String), registry::AuraPart);

fn marks(class: &arena_sim::data::ClassData) -> Vec<Mark> {
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    let school_tint = |school: &str| registry::Tint {
        core: file.schools[school].core.clone(),
        glow: file.schools[school].glow.clone(),
    };
    let mut marks = Vec::new();
    for ability in &class.abilities {
        let id = spell(&ability.id);
        let mut looks = vec![registry().look(id)];
        looks.extend(registry().proc_look(id));
        for look in looks {
            let Some(aura) = look.parts.aura else {
                continue;
            };
            // A new-form look (ADR 0130) draws no motes: its marks are
            // painted, told apart by their own test.
            if look.fallback || look.fx.is_some() {
                continue;
            }
            let tint = look
                .parts
                .tint
                .clone()
                .unwrap_or_else(|| school_tint(&ability.school));
            marks.push((look.id.clone(), (tint.core, tint.glow), aura));
        }
    }
    // Its units' motes too: a summon's body (the Ghoul's eyes), and a
    // companion's order signs and rings (the hound's, ADR 0111).
    for unit in &class.units {
        let Some(looks) = SummonId::named(&unit.id).and_then(|kind| registry().unit(kind)) else {
            continue;
        };
        let worn = [
            &looks.body,
            &looks.guard,
            &looks.harry,
            &looks.guard_sign,
            &looks.harry_sign,
        ];
        for look in worn.into_iter().flatten().filter(|look| look.fx.is_none()) {
            let (Some(aura), Some(tint)) = (look.parts.aura, look.parts.tint.clone()) else {
                continue;
            };
            marks.push((look.id.clone(), (tint.core, tint.glow), aura));
        }
    }
    marks
}

/// `class`'s lasting marks (its abilities' and procs' auras and its units'
/// motes; at least `least` of them) against every other
/// playable class's. Two motes look alike when both colours are near (each
/// sRGB distance under 90 of 255) and their motion differs in fewer than
/// two of count, radius, height, spin and bob; such a pair must not
/// involve `class`. Pairs among the other classes are left to their own
/// review (the Necromancer's step e, extended by the PlagueDoctor's).
fn marks_apart(class: &str, least: usize) {
    let data = CombatData::embedded();
    let near = |a: &str, b: &str| {
        let (a, b) = (
            crate::palette::by_id(a).unwrap().srgb(),
            crate::palette::by_id(b).unwrap().srgb(),
        );
        let d: f32 = a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum();
        d.sqrt() < 90.0 / 255.0
    };
    let ours = marks(data.class(class).unwrap());
    assert!(ours.len() >= least, "{class}: {}", ours.len());
    let mut compared = 0;
    for other in data
        .classes()
        .iter()
        .filter(|c| c.id != class && !c.fixture && !c.id.starts_with("test"))
    {
        for (theirs, (core, glow), b) in marks(other) {
            for (mine, (our_core, our_glow), a) in &ours {
                compared += 1;
                if !(near(our_core, &core) && near(our_glow, &glow)) {
                    continue;
                }
                let differs = [
                    a.motes.abs_diff(b.motes) >= 2,
                    (a.radius - b.radius).abs() >= 0.1,
                    (a.height - b.height).abs() >= 0.25,
                    (a.spin - b.spin).abs() >= 0.3,
                    (a.bob - b.bob).abs() >= 0.1,
                ]
                .iter()
                .filter(|d| **d)
                .count();
                assert!(differs >= 2, "{mine} looks like {}'s {theirs}", other.id);
            }
        }
    }
    assert!(compared > 100, "{class}: {compared}");
}

// --- the second generation's schema (ADR 0130) ---
mod fx_schema;

// --- its cinematic extensions (ADR 0132) ---
mod cinematic;

// --- openings and endings (ADR 0132) ---
mod edges;

// --- the Riftcaller (Phase 3 step e) ---
mod riftcaller;

// --- the Bloodbinder (Phase 3 step e) ---
mod bloodbinder;

// --- the Tidesinger (Phase 3 step e) ---
mod tidesinger;

// --- the Wildkeeper (Phase 3 step e) ---
mod wildkeeper;

fn cast(actor: usize, id: &str, target: Option<usize>) -> arena_sim::arena::ArenaCommand {
    arena_sim::arena::ArenaCommand::Cast {
        actor,
        spell: spell(id),
        target,
    }
}

/// Four units drawn where `arena` holds them.
fn drawn_at(arena: &Arena) -> Drawn {
    Drawn(
        arena
            .fighters()
            .iter()
            .map(|fighter| Some(GlobalTransform::from_translation(world(fighter.position))))
            .collect(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    )
}

fn motes_drawn(practice: &mut Practice) -> u32 {
    let mut drawn = drawn_at(&practice.arena);
    let mut out = Geometry::default();
    build(
        practice,
        registry(),
        &mut drawn,
        view(),
        (0.0, 0.0),
        &mut out,
    );
    out.positions.len() as u32
}
