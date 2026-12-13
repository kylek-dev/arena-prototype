use super::*;
use crate::lightning::Zap;
use arena_sim::{
    arena::{ActiveCastState, Arena, ArenaEvent, Displacement},
    auras::Aura,
    classes::Class,
    data::CombatData,
    forced::{ForcedMotion, MotionGoal},
    zones::{GroundArea, Stage},
};
use registry::{ClipName, EMBEDDED, NO_SCHOOL};

fn registry() -> &'static Registry {
    Registry::embedded()
}

fn spell(key: &str) -> SpellId {
    SpellId::named(key)
}

/// A spell of the shipped data whose look has every part `wanted` asks
/// for, and no area (so a direct blow flies a projectile).
fn single_target(wanted: impl Fn(&Look) -> bool) -> SpellId {
    SpellId::all()
        .iter()
        .copied()
        .find(|&s| s.spell().area.is_none() && wanted(registry().look(s)))
        .expect("the data has such a spell")
}

fn view() -> View {
    View {
        eye: Vec3::new(0.0, 5.0, 10.0),
        right: Vec3::X,
        up: Vec3::Y,
    }
}

/// Two units drawn 6 m apart, facing each other.
fn drawn() -> Drawn {
    Drawn(vec![
        Some(GlobalTransform::from_xyz(0.0, 0.0, 0.0)),
        Some(GlobalTransform::from(
            Transform::from_xyz(0.0, 0.0, -6.0)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
        )),
    ])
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
        assert_eq!(look.parts, file.vfx[&look.id]);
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
            s.spell().area.is_some() && {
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
    assert!(!frame(&mut practice, 0.01, 0.0).is_empty());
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
    assert!(near(hand(registry(), &caster), 0.01), "a glow on the hand");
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
    if let Some(&passive) = SpellId::all()
        .iter()
        .find(|s| s.spell().spell_type == SpellType::Passive)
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
fn every_gladiator_ability_has_its_own_look_in_palette_colours_without_brown() {
    let data = CombatData::embedded();
    let class = data.class("gladiator").unwrap();
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    let mut seen = Vec::new();
    for ability in &class.abilities {
        let look = registry().look(spell(&ability.id));
        assert!(!look.fallback, "{} names its look", ability.id);
        assert!(
            !SHARED.contains(&look.id.as_str()),
            "{}: {}",
            ability.id,
            look.id
        );
        assert!(
            !seen.contains(&look.id),
            "{} shares {}",
            ability.id,
            look.id
        );
        seen.push(look.id.clone());
        let tint = look.parts.tint.clone().unwrap_or(registry::Tint {
            core: file.schools[&ability.school].core.clone(),
            glow: file.schools[&ability.school].glow.clone(),
        });
        assert!(
            not_brown(&tint.core) && not_brown(&tint.glow),
            "{}",
            ability.id
        );
        // A weapon strike sweeps the blade and plays the strike, a channel
        // turns it (the cast clip plays anyway), the rest gesture.
        let parts = &look.parts;
        if ability.weapon && ability.cast_time_ms == 0 {
            assert!(parts.swing.is_some(), "{}", ability.id);
            assert_eq!(parts.clip, Some(ClipName::Attack), "{}", ability.id);
        } else if ability.weapon {
            assert!(
                parts.swing.is_some_and(|swing| swing.spin != 0.0),
                "{}",
                ability.id
            );
        } else if ability.target_type == arena_sim::data::TargetType::SelfTarget {
            assert_eq!(parts.clip, Some(ClipName::Cast), "{}", ability.id);
        }
    }
    assert_eq!(seen.len(), class.abilities.len());
    // The weapon swings draw the class's own look too.
    let arc = registry()
        .swing(GLADIATOR)
        .expect("the Gladiator's swings have a look");
    assert!(!SHARED.contains(&arc.id.as_str()) && arc.parts.swing.is_some());
    assert_eq!(arc.parts.clip, Some(ClipName::Attack));
    // Classes without weapon swings have no swing look.
    assert!(registry().swing(Class::PlagueDoctor).is_none());
}

#[test]
fn the_gladiators_signature_looks_have_the_parts_its_kit_file_describes() {
    let look = |id: &str| registry().look(spell(id)).clone();
    let tint = |id: &str| look(id).parts.tint.map(|t| (t.core, t.glow));
    // Roar of the Stands: a gold dust aura, wide and many-moted.
    let roar = look("roar_of_the_stands");
    let dust = roar.parts.aura.unwrap();
    assert!(dust.motes >= 8 && dust.radius >= 0.8);
    assert!(tint("roar_of_the_stands").unwrap().0.starts_with("gold-"));
    // Crowd-Pleaser chops from overhead; Sweeping Cut sweeps level.
    assert!(look("crowd_pleaser").parts.swing.unwrap().tilt >= 60.0);
    assert!(look("sweeping_cut").parts.swing.unwrap().tilt.abs() <= 20.0);
    // Decapitate: the heaviest strike, edged in crimson.
    let decapitate = look("decapitate").parts.impact.unwrap();
    assert!(decapitate.size >= look("sweeping_cut").parts.impact.unwrap().size);
    assert!(tint("decapitate").unwrap().1.starts_with("ember-"));
    // Millwheel turns for its channel.
    assert!(look("millwheel").parts.swing.unwrap().spin != 0.0);
    // Broadside: a wide swat, a trail behind each enemy it throws.
    let broadside = look("broadside").parts;
    assert!(broadside.swing.unwrap().radius >= 2.0 && broadside.trail.is_some());
    // Headlong and Vaulting Strike: trails; the vault's landing circle and
    // its empowered blow.
    assert!(look("headlong").parts.trail.is_some());
    let vault = look("vaulting_strike").parts;
    assert!(vault.trail.is_some() && vault.ground.is_some() && vault.impact.is_some());
    // Guardbreaker shatters: the most shards.
    assert!(look("guardbreaker").parts.impact.unwrap().shards >= 12);
    // Champion's Guard: glints before the chest and a glint on each parry.
    let guard = look("champions_guard").parts;
    assert!(guard.aura.is_some() && guard.impact.is_some());
    // Fistful of Sand: a pale sand toss and grit about the eyes.
    let sand = look("fistful_of_sand").parts;
    assert!(sand.projectile.is_some() && sand.aura.unwrap().height >= 1.6);
    assert!(tint("fistful_of_sand").unwrap().0.starts_with("sand-"));
    // The bleeds are crimson.
    for bleed in ["heel_cutter", "serrated_draw"] {
        let (core, glow) = tint(bleed).unwrap();
        assert!(
            core.starts_with("ember-") && glow.starts_with("ember-"),
            "{bleed}"
        );
        assert!(look(bleed).parts.aura.is_some(), "{bleed}");
    }
    // Heel Cutter cuts low.
    assert!(look("heel_cutter").parts.swing.unwrap().height <= 0.5);
}

#[test]
fn a_gladiator_swing_sweeps_its_arc_bursts_and_asks_the_strike_clip() {
    let mut practice = gladiators();
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    assert_eq!(practice.vfx.swings.len(), 1);
    assert_eq!(practice.vfx.swings[0].of, Of::Weapon(GLADIATOR));
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].of, Of::Weapon(GLADIATOR));
    let gesture = practice.vfx.gesture(0).unwrap();
    assert_eq!(gesture.clip, ClipName::Attack);
    assert!(practice.vfx.gesture(1).is_none());
    // Swept once, then gone.
    assert!(!frame(&mut practice, 0.01, 0.0).is_empty());
    let life = registry()
        .swing(GLADIATOR)
        .unwrap()
        .parts
        .swing
        .unwrap()
        .duration_ms as f32
        / 1000.0;
    frame(&mut practice, life, 0.5);
    assert!(practice.vfx.swings.is_empty());
    // A hidden swinger: no arc and no clip; the struck player still sees
    // the burst.
    let mut practice = gladiators();
    practice.hidden = vec![false, true];
    apply(&mut practice, vec![hit(1, 0, Source::AutoAttack)]);
    assert!(practice.vfx.swings.is_empty() && practice.vfx.gesture(1).is_none());
    assert_eq!(practice.vfx.impacts.len(), 1);
}

#[test]
fn a_gladiator_strike_sweeps_and_asks_its_clip_once_however_many_events() {
    let mut practice = gladiators();
    let cut = spell("serrated_draw");
    apply(
        &mut practice,
        vec![hit(0, 1, Source::Spell(cut)), applied(0, 1, cut)],
    );
    assert_eq!(
        practice.vfx.swings.len(),
        1,
        "one sweep for the blow and its aura"
    );
    assert_eq!(practice.vfx.swings[0].of, Of::Spell(cut));
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
    assert!(!frame(&mut practice, 0.01, 0.0).is_empty());
    // A shout: the hand glow, its motes and the cast gesture.
    let mut practice = gladiators();
    let roar = spell("roar_of_the_stands");
    apply(&mut practice, vec![applied(0, 0, roar)]);
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert!(practice.vfx.swings.is_empty());
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Cast);
}

#[test]
fn a_move_that_neither_hits_nor_lays_an_aura_still_shows_its_cast() {
    // Broadside knocks up to three enemies back and deals no damage: one
    // sweep and one clip however many it throws.
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    practice.arena = Arena::seated(
        arena_map::colosseum().layout,
        &[GLADIATOR, GLADIATOR, GLADIATOR, GLADIATOR],
    )
    .unwrap();
    let broadside = spell("broadside");
    let thrown = |target| ArenaEvent::Displaced {
        actor: 0,
        target,
        spell: broadside,
        kind: Displacement::Knockback,
        from: Position { x: 0, z: 0 },
        to: Position { x: 0, z: -5_000 },
    };
    apply(&mut practice, vec![thrown(1), thrown(3)]);
    assert_eq!(practice.vfx.swings.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
    // Headlong's charge: its flash on the Gladiator, no clip (the run
    // plays from the movement).
    let mut practice = gladiators();
    let headlong = spell("headlong");
    apply(
        &mut practice,
        vec![ArenaEvent::Displaced {
            actor: 0,
            target: 0,
            spell: headlong,
            kind: Displacement::Charge,
            from: Position { x: 0, z: 0 },
            to: Position { x: 0, z: -9_000 },
        }],
    );
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert!(practice.vfx.gesture(0).is_none());
    // A hidden mover shows nothing.
    let mut practice = gladiators();
    practice.hidden = vec![false, true];
    apply(
        &mut practice,
        vec![ArenaEvent::Displaced {
            actor: 1,
            target: 0,
            spell: broadside,
            kind: Displacement::Knockback,
            from: Position { x: 0, z: 0 },
            to: Position { x: 0, z: 5_000 },
        }],
    );
    assert!(practice.vfx.swings.is_empty() && practice.vfx.gesture(1).is_none());
}

#[test]
fn millwheel_turns_its_arc_while_the_channel_lasts() {
    let mut practice = gladiators();
    let millwheel = spell("millwheel");
    let mut fighters = practice.arena.fighters().to_vec();
    fighters[0].active_cast = Some(ActiveCastState {
        spell: millwheel,
        target: Some(1),
        point: None,
        remaining_ticks: millwheel.spell().cast_ticks / 2,
        total_ticks: millwheel.spell().cast_ticks,
    });
    let layout = practice.arena.layout().clone();
    practice.arena = Arena::restore(layout.clone(), 0, fighters.clone(), None).unwrap();
    assert!(!frame(&mut practice, 0.01, 0.0).is_empty());
    assert!(
        practice.vfx.swings.is_empty(),
        "drawn from the state, not kept"
    );
    // Hidden, or no longer channelling: nothing.
    practice.hidden = vec![true, false];
    assert!(frame(&mut practice, 0.01, 0.1).is_empty());
    fighters[0].active_cast = None;
    let mut practice = gladiators();
    practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
    assert!(frame(&mut practice, 0.01, 0.2).is_empty());
}

#[test]
fn a_parry_glints_on_the_parrier_under_its_guard_and_shows_the_turned_swing() {
    let mut practice = gladiators();
    let guard = spell("champions_guard");
    let mut fighters = practice.arena.fighters().to_vec();
    fighters[1].auras = arena_sim::auras::Auras::from_list(&[Aura {
        spell: guard,
        effect: 0,
        caster: 1,
        remaining_ticks: 90,
        amount: 0,
    }])
    .unwrap();
    let layout = practice.arena.layout().clone();
    practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
    let parried = ArenaEvent::Parried {
        actor: 0,
        target: 1,
        source: Source::AutoAttack,
    };
    apply(&mut practice, vec![parried]);
    assert_eq!(
        practice.vfx.impacts.len(),
        1,
        "the glint, no burst on a turned blow"
    );
    assert_eq!(practice.vfx.impacts[0].unit, 1);
    assert_eq!(practice.vfx.impacts[0].of, Of::Spell(guard));
    assert_eq!(practice.vfx.swings.len(), 1, "the swing that was turned");
    // Without a parry stance (another rule turned it), no glint.
    let mut practice = gladiators();
    apply(&mut practice, vec![parried]);
    assert!(practice.vfx.impacts.is_empty());
}

#[test]
fn clips_asked_in_a_replaced_world_are_forgotten() {
    let mut practice = gladiators();
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    assert!(practice.vfx.gesture(0).is_some());
    practice.vfx.forget_gestures();
    assert!(practice.vfx.gesture(0).is_none() && practice.vfx.gesture(1).is_none());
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
    let mut limited = registry().clone();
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
    let both = draw(registry(), &mut practice);
    let one = draw(&limited, &mut practice);
    assert!(one > 0 && one * 2 == both, "{one} of {both}");
}

#[test]
fn a_bad_weapon_swing_or_tint_entry_is_refused() {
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
    let errors = refused("[classes.gladiator]", "[classes.gladiatrix]");
    mentions(&errors, &["classes.gladiatrix", "not a class"]);
    let errors = refused("[classes.gladiator]", "[classes.plaguedoctor]");
    mentions(&errors, &["classes.plaguedoctor.swing", "no weapon swings"]);
    let errors = refused("swing = \"gladiator-arc\"", "swing = \"gladiator-whirl\"");
    mentions(&errors, &["classes.gladiator.swing", "gladiator-whirl"]);
    let errors = refused("[held]\n", "[held]\ndefault = \"props/greatsword.fbx\"\n");
    mentions(&errors, &["held.default", "props/greatsword.fbx"]);
    let errors = refused(
        "tint = { core = \"gold-6\", glow = \"leaf-4\" }",
        "tint = { core = \"gold-6\", glow = \"lime\" }",
    );
    mentions(&errors, &["vfx.victors-draught.tint.glow", "lime"]);
    let errors = refused("arc = 220.0,", "arc = 720.0,");
    mentions(&errors, &["vfx.millwheel.swing.arc"]);
    let errors = refused("spin = -1.6,", "spin = -16.0,");
    mentions(&errors, &["vfx.millwheel.swing.spin"]);
    let errors = refused("swings = 16", "swings = 0");
    mentions(&errors, &["limits.swings"]);
    // A tint or a clip alone draws nothing: no look.
    let errors = refused(
        "[vfx.veil]\ncast = { size = 0.14, pulse_hz = 1.0, flash_ms = 220, brightness = 1.2 }",
        "[vfx.veil]\nclip = \"cast\"",
    );
    mentions(&errors, &["vfx.veil", "no parts"]);
    let errors = refused(
        "clip = \"attack\"\nswing = { arc = 70.0",
        "clip = \"lunge\"\nswing = { arc = 70.0",
    );
    mentions(&errors, &["lunge"]);
}
