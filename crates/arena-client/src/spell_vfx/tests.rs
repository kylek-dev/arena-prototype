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
/// for, and no area (so a direct blow flies a projectile) nor a projectile
/// that flies back.
fn single_target(wanted: impl Fn(&Look) -> bool) -> SpellId {
    SpellId::all()
        .iter()
        .copied()
        .find(|&s| {
            let look = registry().look(s);
            s.spell().area.is_none()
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
    assert!(!SHARED.contains(&arc.id.as_str()) && !arc.fx.as_ref().unwrap().wake.is_empty());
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
fn a_gladiator_swing_bursts_and_asks_the_strike_clip() {
    let mut practice = gladiators();
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    // No arc beside the body: its trace follows the blade (`blades`).
    assert!(practice.vfx.swings.is_empty() && practice.vfx.swung(0).is_some());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].of, Of::Weapon(GLADIATOR));
    let gesture = practice.vfx.gesture(0).unwrap();
    assert_eq!(gesture.clip, ClipName::Attack);
    assert!(practice.vfx.gesture(1).is_none());
    // A hidden swinger: no arc and no clip; the struck player still sees
    // the burst.
    let mut practice = gladiators();
    practice.hidden = vec![false, true];
    apply(&mut practice, vec![hit(1, 0, Source::AutoAttack)]);
    assert!(practice.vfx.swung(1).is_none() && practice.vfx.gesture(1).is_none());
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
    assert!(practice.vfx.swung(0).is_some(), "the swing that was turned");
    // Without a parry stance (another rule turned it), no glint.
    let mut practice = gladiators();
    apply(&mut practice, vec![parried]);
    assert!(practice.vfx.impacts.is_empty());
}

#[test]
fn a_slot_taken_by_someone_else_loses_its_effects_and_clip_and_no_others() {
    let mut practice = gladiators();
    let blows = vec![hit(0, 1, Source::AutoAttack), hit(1, 0, Source::AutoAttack)];
    apply(&mut practice, blows);
    let units = |practice: &Practice| {
        let mut units: Vec<usize> = practice.vfx.impacts.iter().map(|i| i.unit).collect();
        units.extend(practice.vfx.swings.iter().map(|s| s.unit));
        units.sort_unstable();
        units.dedup();
        units
    };
    assert_eq!(units(&practice), [0, 1]);
    assert!(practice.vfx.gesture(0).is_some() && practice.vfx.gesture(1).is_some());
    practice.vfx.forget(0);
    assert_eq!(units(&practice), [1]);
    assert!(practice.vfx.gesture(0).is_none() && practice.vfx.gesture(1).is_some());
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
    let cane = "weapon = \"weapons/plaguedoctor-vial-cane.glb\"\n";
    let errors = refused(cane, &format!("{cane}swing = \"gladiator-arc\"\n"));
    mentions(&errors, &["classes.plaguedoctor.swing", "no weapon swings"]);
    let errors = refused("swing = \"gladiator-arc\"", "swing = \"gladiator-whirl\"");
    mentions(&errors, &["classes.gladiator.swing", "gladiator-whirl"]);
    // A swing takes its colours from the weapon: none of its own.
    let arc = "[fx.gladiator-arc]\n";
    let errors = refused(
        arc,
        &format!("{arc}tint = {{ core = \"stone-7\", glow = \"gold-3\" }}\n"),
    );
    mentions(&errors, &["classes.gladiator.swing", "`tint`"]);
    // A staff may hang head up, but no weapon turns right round, and a wrist
    // goes only so far.
    let errors = refused("back = { tilt = 220.0,", "back = { tilt = 300.0,");
    mentions(&errors, &["weapons.tidesinger-bell-staff.back", "300"]);
    let errors = refused("wrist = 45.0, foot = 1.129", "wrist = 95.0, foot = 1.129");
    mentions(&errors, &["weapons.tidesinger-bell-staff.carry", "95"]);
    // Covered whole it is set into a map of its own.
    let staff = "[weapons.tidesinger-bell-staff]\n";
    let errors = refused(&format!("{staff}carved = true\n"), staff);
    mentions(
        &errors,
        &["weapons.tidesinger-bell-staff.glow.whole", "carved"],
    );
    let edge = "[emitters.sg-edge]\n";
    let at = EMBEDDED.find(edge).unwrap();
    let mut text = EMBEDDED.to_owned();
    let color = at + text[at..].find("[\"glow\"]").unwrap();
    text.replace_range(color..color + 8, "[\"night-12\"]");
    let errors = Registry::parse(&text, data).expect_err("must be refused");
    mentions(
        &errors,
        &["classes.nightblade.swing", "sg-edge", "night-12"],
    );
    let voidblade = "[weapons.moonlit-voidblade]\nswing = { core = \"arcane-6\"";
    let errors = refused(voidblade, &voidblade.replace("arcane-6", "arcane-99"));
    mentions(&errors, &["weapons.moonlit-voidblade.swing", "arcane-99"]);
    let errors = refused("[held]\n", "[held]\ndefault = \"props/greatsword.fbx\"\n");
    mentions(&errors, &["held.default", "props/greatsword.fbx"]);
    let pair = "weapon_left = \"weapons/moonlit-voidblade.glb\"";
    let errors = refused(pair, "weapon_left = \"moonlit-voidblade\"");
    mentions(
        &errors,
        &["classes.nightblade.weapon_left", "weapons/<name>.glb"],
    );
    let right = "[classes.nightblade]\nweapon = \"weapons/moonlit-voidblade.glb\"\n";
    let errors = refused(right, "[classes.nightblade]\n");
    mentions(&errors, &["classes.nightblade.weapon_left", "right hand"]);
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
    // A summoned unit's looks (the Necromancer's step e): the unit must be
    // one of the combat data's, name at least one look, and each look must
    // exist and have the part it draws. (Every unit swings: the combat
    // data refuses an `attack.swing_ms` of 0, so a unit's swing look
    // always has swings to draw.)
    let errors = refused("[units.ghoul]", "[units.ghast]");
    mentions(&errors, &["units.ghast", "not a unit of the combat data"]);
    let errors = refused(
        "[units.ghoul]\nswing = \"ghoul-claw\"\nrise = \"ghoul-rise\"\nbody = \"ghoul-eyes\"\n",
        "[units.ghoul]\n",
    );
    mentions(&errors, &["units.ghoul", "names none of"]);
    let errors = refused("rise = \"ghoul-rise\"", "rise = \"ghoul-eyes\"");
    mentions(
        &errors,
        &["units.ghoul.rise", "ghoul-eyes", "no `impact` part"],
    );
    let errors = refused("body = \"ghoul-eyes\"", "body = \"ghoul-claw\"");
    mentions(
        &errors,
        &["units.ghoul.body", "ghoul-claw", "no `aura` part"],
    );
    let errors = refused("swing = \"ghoul-claw\"", "swing = \"ghoul-eyes\"");
    mentions(
        &errors,
        &["units.ghoul.swing", "ghoul-eyes", "no `swing` part"],
    );
    let errors = refused("body = \"ghoul-eyes\"", "body = \"ghoul-glow\"");
    mentions(
        &errors,
        &["units.ghoul.body", "ghoul-glow", "not a look of `vfx`"],
    );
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

#[test]
fn every_nightblade_ability_has_its_own_look_in_palette_colours_without_brown() {
    let data = CombatData::embedded();
    let class = data.class("nightblade").unwrap();
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    // The looks other classes' abilities name.
    let others: Vec<&str> = data
        .classes()
        .iter()
        .filter(|other| other.id != class.id)
        .flat_map(|other| other.abilities.iter())
        .filter_map(|ability| ability.vfx_id.as_deref())
        .collect();
    let mut seen = Vec::new();
    for ability in &class.abilities {
        let id = ability.id.as_str();
        let look = registry().look(spell(id));
        assert!(!look.fallback, "{id} names its look");
        assert!(!SHARED.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!others.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!seen.contains(&look.id), "{id} shares {}", look.id);
        seen.push(look.id.clone());
        let tint = look.parts.tint.clone().unwrap_or(registry::Tint {
            core: file.schools[&ability.school].core.clone(),
            glow: file.schools[&ability.school].glow.clone(),
        });
        assert!(not_brown(&tint.core) && not_brown(&tint.glow), "{id}");
        // A blade at an enemy swings a dagger (ADR 0139, amended
        // 2026-12-20): swept in melee, thrown
        // from range; a self technique gestures, but the two moves that
        // keep running (no blink or sprint clip yet) play none.
        let parts = &look.parts;
        let at_enemy = ability.target_type == arena_sim::data::TargetType::Enemy;
        match id {
            "shadeslip" | "moonrun" => assert_eq!(parts.clip, None, "{id}"),
            _ if ability.weapon && at_enemy => {
                assert_eq!(parts.clip, Some(ClipName::DaggerSlash), "{id}");
                // They show what the blow does, on the one struck; the
                // blade itself leaves only its weapon's faint trace.
                assert!(parts.impact.is_some(), "{id}");
                assert_eq!(parts.swing.is_some(), id == "twilight_reel", "{id}");
            }
            _ if ability.target_type == arena_sim::data::TargetType::SelfTarget => {
                assert_eq!(parts.clip, Some(ClipName::Cast), "{id}");
            }
            _ => assert!(parts.clip.is_some(), "{id}"),
        }
    }
    assert_eq!(seen.len(), class.abilities.len());
    // Its weapon swings drag a wake of their own and play the strike.
    let blades = registry()
        .swing(NIGHTBLADE)
        .expect("the Nightblade's swings have a look");
    assert!(!SHARED.contains(&blades.id.as_str()));
    assert!(!blades.fx.as_ref().unwrap().wake.is_empty());
    assert_eq!(blades.parts.clip, Some(ClipName::DaggerSlash));
}

/// How many emitters of the second generation drew anything this frame.
fn drawn_effects(practice: &Practice) -> usize {
    practice.vfx.fx.drawn_emitters().count() + practice.vfx.fx.particle_count()
}

#[test]
fn what_a_blow_does_waits_for_the_blade_that_deals_it() {
    let spell = spell("hollow_rend");
    let mut practice = nightblades();
    practice.vfx.blades = vec![blades::Blade::default(); 2];
    practice.vfx.blades[0].until = 0.05;
    apply(&mut practice, vec![applied(0, 1, spell)]);
    frame(&mut practice, 0.01, 0.0);
    assert!(practice.vfx.unlanded(0, 1, spell));
    let waiting = |practice: &Practice| practice.vfx.impacts[0].age == 0.0;
    assert!(waiting(&practice));
    frame(&mut practice, 0.045, 0.05);
    assert!(waiting(&practice));
    frame(&mut practice, 0.01, 0.06);
    assert!(!practice.vfx.unlanded(0, 1, spell) && !waiting(&practice));
    // One laid again on a unit that bears it goes on meanwhile.
    let borne = [Some((spell, false)); super::edges::BORNE];
    practice.vfx.edges.bear(1, borne);
    practice.vfx.impacts[0].wait = Some(0.05);
    assert!(!practice.vfx.unlanded(0, 1, spell));
}

#[test]
fn a_dagger_stops_on_its_target_and_kicks_only_its_own_players_view() {
    let moments = registry().swing(NIGHTBLADE).unwrap().fx.as_ref().unwrap();
    let pause = moments.hit_pause;
    // It must be over before the next wind-up, 0.63 s later.
    assert!((0.03..=0.1).contains(&pause) && moments.impact_shake > 0.0);
    let held = |practice: &Practice| [0, 1].map(|actor| practice.vfx.holds(actor));
    // A blow whose blade is still on its way: the struck body stops at
    // once, the one that strikes when the blade has got there.
    let mut practice = nightblades();
    practice.vfx.blades = vec![blades::Blade::default(); 2];
    practice.vfx.blades[0].until = 0.05;
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    frame(&mut practice, 0.01, 0.0);
    assert_eq!(held(&practice), [false, true]);
    frame(&mut practice, 0.045, 0.05);
    assert!(!practice.vfx.holds(0));
    frame(&mut practice, 0.01, 0.06);
    assert!(practice.vfx.holds(0));
    frame(&mut practice, pause, 0.06 + pause);
    assert_eq!(held(&practice), [false, false]);
    assert_eq!(practice.vfx.shakes.len(), 1);
    // Wound up in time: both at once.
    let mut practice = nightblades();
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    frame(&mut practice, 0.01, 0.0);
    assert_eq!(held(&practice), [true, true]);
    // Somebody else's blow, and any seen by a spectator, leaves the view.
    let mut practice = nightblades();
    apply(&mut practice, vec![hit(1, 0, Source::AutoAttack)]);
    frame(&mut practice, 0.01, 0.0);
    assert!(practice.vfx.holds(1) && practice.vfx.shakes.is_empty());
    let mut practice = nightblades();
    practice.vfx.own = None;
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    frame(&mut practice, 0.01, 0.0);
    assert!(practice.vfx.shakes.is_empty());
}

#[test]
fn the_nightblades_signature_looks_have_the_parts_its_kit_file_describes() {
    use fx_data::{Align, At, Blend, Kind};
    use riftcaller::{emitters_of, fx};
    let file = riftcaller::file();
    let e = |id: &String| &file.emitters[id];
    let all = |id: &str| emitters_of(&fx(id));
    let data = CombatData::embedded().class("nightblade").unwrap();
    for ability in &data.abilities {
        let id = ability.id.as_str();
        let look = fx(id);
        // Its two matters and nothing of another class's: cold steel and
        // black ink lit violet along its edge, with the dusk's red for the
        // two killing blows. No glass panes, no fire, no brown, no wine.
        let red = ["quiet_severance", "dusk_verdict"].contains(&id);
        for name in emitters_of(&look) {
            let e = &file.emitters[&name];
            for colour in e.color.iter().chain([&e.hot]) {
                let own = ["night-", "obsidian-", "arcane-", "white", "core"];
                assert!(
                    own.iter().any(|family| colour.starts_with(family))
                        || (colour.starts_with("ember-") && (red || id == "crossed_blades"))
                        // The broken floor.
                        || (colour.starts_with("stone-") && id == "hiltfall"),
                    "{id}: {name}: {colour}"
                );
                assert!(not_brown(colour), "{id}: {name}: {colour}");
            }
            assert!(
                !["broken-pane", "seam-line", "ribbon-fire"].contains(&e.sprite.as_str()),
                "{id}: {name}: {}",
                e.sprite
            );
        }
        // An Umbral one is dark matter, not light: ink covers what is behind.
        if ability.school == "Umbral" {
            let tint = look.tint.clone().unwrap();
            assert!(
                tint.core.starts_with("arcane-") || tint.glow.starts_with("arcane-"),
                "{id}"
            );
            assert!(
                emitters_of(&look).iter().any(|name| {
                    let e = e(name);
                    e.blend == Blend::Alpha && e.color == ["obsidian-1"]
                }),
                "{id} has ink"
            );
        }
        // What is pressed all the time stays short and never shakes the view.
        if ["twinfang_cut", "crescent_toss", "gloomscar"].contains(&id) {
            let impact = look.impact.unwrap();
            assert!(impact.duration_ms <= 620 && impact.shake == 0.0, "{id}");
        }
    }
    let aura = |id: &str| fx(id).aura.unwrap().emit;
    // Moonless Hour: the dark moon over the head, its tell; Shroud the
    // Eyes round the head.
    // Hiltfall's hangs round the head too, over the floor it broke.
    for id in ["moonless_hour", "shroud_the_eyes"] {
        assert!(
            aura(id)
                .iter()
                .all(|n| matches!(e(n).at, At::Head | At::Hand)),
            "{id}"
        );
    }
    assert!(
        aura("moonless_hour")
            .iter()
            .any(|n| e(n).at == At::Head && e(n).offset[1] >= 0.8)
    );
    // The stun and the fear read apart: one over the head, one at the back.
    assert!(aura("nightburst").iter().any(|n| e(n).offset[2] < 0.0));
    // Twilight Reel goes all the way round; Nightburst goes out along the
    // floor to its 5 m: the mark (which fills about half its square) and
    // beyond it the flying dark, by its slowest tuft's speed, drag and life.
    assert!(fx("twilight_reel").swing.unwrap().emit.iter().any(|n| {
        let e = e(n);
        let turned = (e.spin[0] * e.life[0]).abs();
        e.align == Align::Ground
            && turned >= std::f32::consts::TAU
            && *e.size.last().unwrap() >= 6.0
    }));
    let out = fx("nightburst").swing.unwrap().emit;
    let floor = out.iter().map(e).find(|e| e.align == Align::Ground);
    assert!((10.0..=12.0).contains(floor.unwrap().size.last().unwrap()));
    let spikes = out.iter().map(e).find(|e| e.sprite == "ink").unwrap();
    let life = f32::midpoint(spikes.life[0], spikes.life[1]);
    let reach = |speed: f32| {
        spikes.radius
            + speed / spikes.drag * (1.0 - (-spikes.drag * life).exp())
            + spikes.size.last().unwrap() / 2.0
    };
    assert!(reach(spikes.speed[0]) > 4.0 && reach(spikes.speed[1]) > 5.0);
    // Crescent Toss flies back to the hand.
    assert!(fx("crescent_toss").projectile.unwrap().returns);
    // Pinned Shadows holds the feet.
    assert!(fx("pinned_shadows").projectile.is_some());
    assert!(aura("pinned_shadows").iter().all(|n| e(n).at == At::Feet));
    // Hiltfall stuns: stone hangs still round the head and at the end falls.
    // Hollow Rend is torn out toward its caster, along the blow. Neither
    // swipes.
    let still = aura("hiltfall");
    assert!(still.iter().all(|n| e(n).turn.abs() < 0.01));
    assert!(fx("hiltfall").aura.unwrap().still);
    let stones = still.iter().map(e).filter(|e| e.kind == Kind::Mesh);
    assert!(stones.clone().count() >= 5);
    assert!(stones.clone().all(|e| e.solid && e.at == At::Head));
    let fall = fx("hiltfall").aura_end.unwrap().emit;
    assert!(fall.iter().any(|n| e(n).gravity > 5.0));
    let torn = fx("hollow_rend").impact.unwrap().emit;
    assert!(torn.iter().any(|n| e(n).kind == fx_data::Kind::Ribbon));
    assert!(fx("hiltfall").swing.is_none() && fx("hollow_rend").swing.is_none());
    // Quiet Severance: one bright line, and red out of it; Dusk Verdict
    // falls from above on a red floor.
    let verdict = fx("dusk_verdict").impact.unwrap().emit;
    assert!(
        verdict
            .iter()
            .any(|n| e(n).sprite == "verdict" && e(n).offset[1] > 2.0)
    );
    let reds = |id: &str| {
        all(id)
            .iter()
            .filter(|n| e(n).color[0].starts_with("ember-") || e(n).hot.starts_with("ember-"))
            .count()
    };
    assert!(reds("quiet_severance") >= 1 && reds("dusk_verdict") > reds("quiet_severance"));
    // Shadeslip streaks; Pall of Night marks its circle and scales to it;
    // the Veil's smoke is faint, and leaving it draws nothing that would
    // show where its wearer went (ADR 0112).
    assert!(fx("shadeslip").trail.is_some());
    assert!(
        fx("pall_of_night")
            .ground
            .unwrap()
            .emit
            .iter()
            .all(|n| e(n).fit)
    );
    assert!(
        aura("draw_the_veil")
            .iter()
            .all(|n| e(n).alpha.iter().all(|a| *a <= 0.6))
    );
    assert!(fx("draw_the_veil").aura_end.is_none());
    // Light is for the killing blows alone: a dark class does not glow.
    for ability in &data.abilities {
        let lit = all(&ability.id).iter().any(|n| e(n).kind == Kind::Light);
        let killing = ["quiet_severance", "dusk_verdict"].contains(&ability.id.as_str());
        assert!(!lit || killing, "{}", ability.id);
    }
}

#[test]
fn a_crescent_flies_out_bursts_and_returns_to_the_hand() {
    let toss = spell("crescent_toss");
    let mut practice = nightblades();
    apply(&mut practice, vec![hit(0, 1, Source::Spell(toss))]);
    assert_eq!(practice.vfx.projectiles.len(), 1);
    assert!(!practice.vfx.projectiles[0].back);
    assert!(practice.vfx.impacts.is_empty(), "the burst waits");
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::DaggerSlash);
    frame(&mut practice, 0.01, 0.0);
    assert!(drawn_effects(&practice) > 0);
    // Arrived: the burst starts and the blade turns back.
    frame(&mut practice, 1.0, 0.1);
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.projectiles.len(), 1);
    assert!(practice.vfx.projectiles[0].back);
    frame(&mut practice, 0.01, 0.2);
    assert!(drawn_effects(&practice) > 0);
    // In the hand: gone, with no second burst.
    frame(&mut practice, 1.0, 0.3);
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.impacts.is_empty());
    // A thrower slipping into hiding on the way back: the blade is gone.
    let mut practice = nightblades();
    apply(&mut practice, vec![hit(0, 1, Source::Spell(toss))]);
    frame(&mut practice, 1.0, 0.1);
    assert!(practice.vfx.projectiles[0].back);
    practice.hidden = vec![true, false];
    frame(&mut practice, 0.01, 0.2);
    assert!(practice.vfx.projectiles.is_empty());
    // A hidden thrower: no flight and no clip; the struck one still sees
    // the burst.
    let mut practice = nightblades();
    practice.hidden = vec![true, false];
    apply(&mut practice, vec![hit(0, 1, Source::Spell(toss))]);
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.gesture(0).is_none());
    assert_eq!(practice.vfx.impacts.len(), 1);
}

#[test]
fn a_nightblade_swing_and_strike_ask_their_clips_and_burst() {
    // No arc beside her for a swing: its wake follows the blade (`blades`).
    let mut practice = nightblades();
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    assert!(practice.vfx.swings.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::DaggerSlash);
    // Hiltfall: one burst and one clip for its blow and its stun, no swipe.
    let mut practice = nightblades();
    let hiltfall = spell("hiltfall");
    apply(
        &mut practice,
        vec![
            ArenaEvent::ControlApplied {
                actor: 0,
                target: 1,
                spell: hiltfall,
                control: arena_sim::spells::Control::Stun,
                duration_ticks: 90,
            },
            applied(0, 1, hiltfall),
        ],
    );
    assert!(practice.vfx.swings.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::DaggerSlash);
    // Hollow Rend tells the Gloomscar it lays: that one bursts on its own
    // only, and shows on the body only once the wound is gone.
    let (rend, scar) = (spell("hollow_rend"), spell("gloomscar"));
    let mut practice = nightblades();
    apply(
        &mut practice,
        vec![applied(0, 1, rend), applied(0, 1, scar)],
    );
    assert_eq!(practice.vfx.impacts.len(), 1);
    let mut practice = nightblades();
    apply(&mut practice, vec![applied(0, 1, scar)]);
    assert_eq!(practice.vfx.impacts.len(), 1);
    let drawn = |auras: &[(&str, u8, u32)]| {
        let mut practice = bearing(nightblades(), auras);
        frame(&mut practice, 0.016, 1.0);
        let mut drawn: Vec<_> = practice.vfx.fx.drawn_emitters().collect();
        drawn.sort_unstable();
        drawn
    };
    let wound = ("hollow_rend", 0, 0);
    assert_eq!(drawn(&[wound]), drawn(&[wound, ("gloomscar", 0, 0)]));
    assert!(!drawn(&[("gloomscar", 0, 0)]).is_empty());
    // Twilight Reel: one spin however many enemies it strikes.
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    practice.arena = Arena::seated(arena_map::colosseum().layout, &[NIGHTBLADE; 4]).unwrap();
    let reel = spell("twilight_reel");
    apply(
        &mut practice,
        vec![
            hit(0, 1, Source::Spell(reel)),
            hit(0, 3, Source::Spell(reel)),
        ],
    );
    assert_eq!(practice.vfx.swings.len(), 1);
    assert_eq!(practice.vfx.impacts.len(), 2, "a burst on each, no flight");
}

#[test]
fn the_veil_and_what_keeps_it_draw_only_for_those_who_see_the_nightblade() {
    let veil = spell("draw_the_veil");
    // Drawing it: a glint and the cast gesture for those who see the
    // Nightblade (itself, an ally, an enemy within its few steps).
    let mut practice = nightblades();
    apply(&mut practice, vec![applied(0, 0, veil)]);
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Cast);
    // To an enemy it is hidden from: nothing at all.
    let mut practice = nightblades();
    practice.hidden = vec![true, false];
    apply(&mut practice, vec![applied(0, 0, veil)]);
    assert!(practice.vfx.is_empty() && practice.vfx.gesture(0).is_none());
    // Its smoke, Become the Dark's and Moonrun's motes: drawn while seen,
    // nothing while hidden.
    // (The Veil's aura holds the duration it was put on with.)
    let worn = [
        ("draw_the_veil", 0, 90),
        ("become_the_dark", 0, 0),
        ("moonrun", 2, 0),
    ];
    for (id, _, _) in worn {
        assert!(registry().look(spell(id)).parts.aura.is_some(), "{id}");
    }
    let mut practice = bearing(nightblades(), &worn);
    frame(&mut practice, 0.2, 0.0);
    assert!(drawn_effects(&practice) > 0);
    let mut practice = bearing(nightblades(), &worn);
    practice.hidden = vec![true, false];
    assert!(frame(&mut practice, 0.2, 0.0).is_empty());
    assert_eq!(drawn_effects(&practice), 0);
    // Shadeslip, which keeps the Veil: a streak and a glint, no clip; to
    // a viewer it is hidden from, nothing.
    let slip = |actor| ArenaEvent::Displaced {
        actor,
        target: actor,
        spell: spell("shadeslip"),
        kind: Displacement::Teleport,
        from: Position { x: 0, z: 0 },
        to: Position { x: 0, z: -7_500 },
    };
    let mut practice = nightblades();
    apply(&mut practice, vec![slip(0)]);
    assert_eq!(practice.vfx.streaks.len(), 1);
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert!(practice.vfx.gesture(0).is_none());
    let mut practice = nightblades();
    practice.hidden = vec![true, false];
    apply(&mut practice, vec![slip(0)]);
    assert!(practice.vfx.is_empty());
    // Shroud the Eyes from the Veil (instant, keeping it): the shrouded
    // enemy sees the burst on itself, never a flight, glint or gesture
    // from where the Nightblade stands.
    let shroud = spell("shroud_the_eyes");
    let mut practice = nightblades();
    practice.hidden = vec![true, false];
    apply(
        &mut practice,
        vec![
            ArenaEvent::ControlApplied {
                actor: 0,
                target: 1,
                spell: shroud,
                control: arena_sim::spells::Control::Incapacitate,
                duration_ticks: 180,
            },
            applied(0, 1, shroud),
        ],
    );
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.flashes.is_empty());
    assert!(practice.vfx.gesture(0).is_none());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].unit, 1);
}

#[test]
fn the_shades_copied_blows_draw_on_the_shade_only_where_it_is_seen() {
    // A real Umbral Double: two Nightblades in reach, the shade rising by
    // the target.
    let seated = Arena::seated(arena_map::colosseum().layout, &[NIGHTBLADE, NIGHTBLADE]).unwrap();
    let mut fighters = seated.fighters().to_vec();
    fighters[0].position = Position { x: 0, z: 0 };
    fighters[1].position = Position { x: 0, z: -1_500 };
    let layout = seated.layout().clone();
    let mut arena = Arena::restore(layout, 0, fighters, None).unwrap();
    arena.set_auto_attacks(false);
    arena.step(&[arena_sim::arena::ArenaCommand::Cast {
        actor: 0,
        spell: spell("umbral_double"),
        target: Some(1),
    }]);
    let shade = arena.fighters().len() - 1;
    assert!(arena.fighters()[shade].unit.is_some(), "the shade rose");
    let cut = spell("twinfang_cut");
    let with_shade = |hidden: Vec<bool>| {
        let mut practice = nightblades();
        practice.arena = arena.clone();
        practice.hidden = hidden;
        practice
    };
    // Seen: the copy bursts on the target and asks the shade's clip.
    let mut practice = with_shade(vec![false; shade + 1]);
    apply(&mut practice, vec![hit(shade, 1, Source::Spell(cut))]);
    assert!(practice.vfx.gesture(shade).is_some());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].unit, 1);
    // A shade hidden from the viewer: nothing on it; the struck unit
    // still bursts.
    let mut hidden = vec![false; shade + 1];
    hidden[shade] = true;
    let mut practice = with_shade(hidden);
    apply(&mut practice, vec![hit(shade, 1, Source::Spell(cut))]);
    assert!(practice.vfx.swings.is_empty() && practice.vfx.flashes.is_empty());
    assert!(practice.vfx.gesture(shade).is_none());
    assert_eq!(practice.vfx.impacts.len(), 1);
    // The shade never swings a weapon of its own.
    let mut practice = with_shade(vec![false; shade + 1]);
    apply(&mut practice, vec![hit(shade, 1, Source::AutoAttack)]);
    assert!(practice.vfx.is_empty());
}

#[test]
fn a_bad_projectile_is_refused() {
    let data = CombatData::embedded();
    let from = "shape = \"shard\"";
    let errors = Registry::parse(&EMBEDDED.replacen(from, "shape = \"boomerang\"", 1), data)
        .expect_err("must be refused");
    assert!(
        errors.iter().any(|e| e.contains("boomerang")),
        "{errors:#?}"
    );
    // The Nightblade's crescent (the Bloodbinder's Vein Hook returns too).
    let from = "max_flight_ms = 420, arc = 0.3, returns = true";
    assert_eq!(EMBEDDED.matches(from).count(), 1);
    let errors = Registry::parse(
        &EMBEDDED.replacen(from, "max_flight_ms = 420, arc = 0.3, returns = 1", 1),
        data,
    )
    .expect_err("must be refused");
    assert!(errors.iter().any(|e| e.contains("returns")), "{errors:#?}");
}

// --- the Sunwarden's looks, swings and clips (Phase 3 step e, ADR 0127) ---

const SUNWARDEN: Class = Class::Sunwarden;

/// Sunwardens seated `per_side` a side, as practice holds a match: actors
/// 0 and 2 are teammates in 2v2.
fn sunwardens(per_side: usize) -> Practice {
    let mut practice = Practice::new(&arena_map::colosseum(), per_side);
    practice.arena = Arena::seated(
        arena_map::colosseum().layout,
        &vec![SUNWARDEN; per_side * 2],
    )
    .unwrap();
    practice
}

#[test]
fn every_sunwarden_ability_and_passive_has_its_own_look_in_palette_colours_without_brown() {
    let data = CombatData::embedded();
    let class = data.class("sunwarden").unwrap();
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    let others: Vec<&str> = data
        .classes()
        .iter()
        .filter(|other| other.id != class.id)
        .flat_map(|other| other.abilities.iter())
        .filter_map(|ability| ability.vfx_id.as_deref())
        .collect();
    let mut seen = Vec::new();
    for ability in &class.abilities {
        let id = ability.id.as_str();
        let look = registry().look(spell(id));
        assert!(!look.fallback, "{id} names its look");
        assert!(!SHARED.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!others.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!seen.contains(&look.id), "{id} shares {}", look.id);
        seen.push(look.id.clone());
        let tint = look.parts.tint.clone().unwrap_or(registry::Tint {
            core: file.schools[&ability.school].core.clone(),
            glow: file.schools[&ability.school].glow.clone(),
        });
        assert!(not_brown(&tint.core) && not_brown(&tint.glow), "{id}");
        // Hammer and chain at an enemy play the strike: an arc in melee, a
        // thrown chain from range; Radiant self arts and heals gesture;
        // the passives and the sprint play none.
        let parts = &look.parts;
        let at_enemy = ability.target_type == arena_sim::data::TargetType::Enemy;
        match id {
            "kindled_stride" | "sun_tithe" | "white_heat" => {
                assert_eq!(parts.clip, None, "{id}");
            }
            _ if ability.weapon => {
                assert_eq!(parts.clip, Some(ClipName::Attack), "{id}");
                assert!(parts.swing.is_some() || parts.projectile.is_some(), "{id}");
            }
            _ if at_enemy => assert_eq!(parts.clip, Some(ClipName::Attack), "{id}"),
            _ => assert_eq!(parts.clip, Some(ClipName::Cast), "{id}"),
        }
        if ability.passive {
            // A passive's look never flashes: no hand glow nor arc.
            assert!(parts.cast.is_none() && parts.swing.is_none(), "{id}");
        }
    }
    assert_eq!(seen.len(), class.abilities.len());
    // Its weapon swings drag a wake of their own and play the strike.
    let hammer = registry()
        .swing(SUNWARDEN)
        .expect("the Sunwarden's swings have a look");
    assert!(!SHARED.contains(&hammer.id.as_str()) && !hammer.fx.as_ref().unwrap().wake.is_empty());
    assert_eq!(hammer.parts.clip, Some(ClipName::Attack));
}

#[test]
fn the_sunwardens_signature_looks_have_the_parts_its_kit_file_describes() {
    let look = |id: &str| registry().look(spell(id)).clone();
    let tint = |id: &str| look(id).parts.tint.map(|t| (t.core, t.glow)).unwrap();
    // The chain is cold iron with an orange edge; every chain throw flies.
    for id in [
        "chainbite",
        "shackle_wrap",
        "chain_haul",
        "chainvault",
        "hobbling_chain",
    ] {
        let (core, glow) = tint(id);
        assert!(core.starts_with("night-"), "{id}: {core}");
        assert!(glow.starts_with("ember-"), "{id}: {glow}");
        assert!(look(id).parts.projectile.is_some(), "{id}");
    }
    // Radiant arts are white heat and gold, molten ones ember.
    for id in [
        "searbrand",
        "kiln_flash",
        "scour",
        "burn_clean",
        "white_heat",
    ] {
        assert_eq!(tint(id).0, "sand-8", "{id}");
    }
    assert!(tint("molten_vigil").0.starts_with("ember-"));
    // Molten Vigil: the molten glow about the hammer and arms, its tell.
    let vigil = look("molten_vigil").parts.aura.unwrap();
    assert!(vigil.motes >= 8 && (1.0..=1.4).contains(&vigil.height));
    // Chainsweep whips low; Anvilfall and Sundown fall from overhead, and
    // Anvilfall's stun turns sparks over the head.
    let sweep = look("chainsweep").parts.swing.unwrap();
    assert!(sweep.height <= 0.5 && sweep.tilt.abs() < 10.0);
    assert!(look("anvilfall").parts.swing.unwrap().tilt >= 80.0);
    assert!(look("anvilfall").parts.aura.unwrap().height >= 1.8);
    let sundown = look("sundown").parts;
    assert!(sundown.swing.unwrap().tilt >= 80.0);
    for id in ["anvil_blow", "searbrand", "crucible_blow"] {
        assert!(
            sundown.impact.unwrap().shards > look(id).parts.impact.unwrap().shards,
            "{id}"
        );
    }
    // The pulls leave a ribbon; the root and the slow stay at the feet;
    // the disarm coils the weapon hand.
    for id in ["chain_haul", "chainvault", "rescue_chain"] {
        assert!(look(id).parts.trail.is_some(), "{id}");
    }
    assert!(look("chain_haul").parts.aura.unwrap().height <= 0.2);
    assert!(look("hobbling_chain").parts.aura.unwrap().height <= 0.2);
    let coil = look("shackle_wrap").parts.aura.unwrap();
    assert!((1.0..=1.5).contains(&coil.height) && coil.radius <= 0.3);
    // Kiln Flash swells through its cast and dazzles the eyes.
    let flash = look("kiln_flash").parts;
    assert!(flash.cast.unwrap().pulse_hz > 0.0);
    assert!(flash.aura.unwrap().height >= 1.6);
    // Slagskin burns the whole body to slag from the feet, black over fire,
    // with flames off it, and nothing else of the class does; it has an end
    // of its own. Slagburn ticks burst.
    let burnt = look("slagskin");
    let slag = burnt.fx.as_ref().unwrap();
    let skin = slag.skin.unwrap();
    assert_eq!(skin.pattern, super::fx_data::SkinPattern::Slag);
    assert_eq!(skin.from, super::fx_data::SkinFrom::Feet);
    assert!(skin.color.max_element() < 0.05 && skin.edge.x > 4.0 * skin.edge.z);
    let flames = skin.flames.expect("flames off the body");
    assert!(flames.surge > 1.0, "it starts harder than it holds");
    assert!(!slag.aura_end.emit.is_empty());
    assert!(
        (0.4..=0.6).contains(&skin.spread),
        "covered by {}",
        skin.spread
    );
    // Chainbite's snap and Shackle Wrap's coil fly told apart: thinner,
    // brighter and faster against heavier and darker.
    let (bite, wrap) = (
        look("chainbite").parts.projectile.unwrap(),
        look("shackle_wrap").parts.projectile.unwrap(),
    );
    assert_ne!(tint("chainbite"), tint("shackle_wrap"));
    assert!(bite.size < wrap.size && bite.speed > wrap.speed && bite.brightness > wrap.brightness);
    assert!(look("slagburn").parts.impact.unwrap().periodic > 0.0);
    // Kindled Stride's footprints and Hearthring's ring on the ground.
    assert!(look("kindled_stride").parts.aura.unwrap().height <= 0.1);
    assert!(look("hearthring").parts.ground.is_some());
    // Sun Tithe: a faint thin thread to the ally and motes on the bearer;
    // White Heat: the hammer head glowing white.
    let tithe = look("sun_tithe").parts;
    let thread = tithe.projectile.unwrap();
    assert!(thread.size <= 0.08 && thread.brightness <= 1.5);
    assert!(tithe.aura.is_some());
    let glow = look("white_heat").parts.aura.unwrap();
    assert!((1.2..=1.4).contains(&glow.height) && glow.radius <= 0.3);
}

#[test]
fn a_sunwarden_swing_and_hammer_blow_sweep_hot_iron_and_ask_the_strike_clip() {
    // No arc beside it for a swing: its wake follows the hammer's head.
    let mut practice = sunwardens(1);
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    assert!(practice.vfx.swings.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
    // Anvilfall: one chop and one clip for its blow and its stun.
    let mut practice = sunwardens(1);
    let anvilfall = spell("anvilfall");
    apply(
        &mut practice,
        vec![
            hit(0, 1, Source::Spell(anvilfall)),
            ArenaEvent::ControlApplied {
                actor: 0,
                target: 1,
                spell: anvilfall,
                control: arena_sim::spells::Control::Stun,
                duration_ticks: 90,
            },
            applied(0, 1, anvilfall),
        ],
    );
    assert_eq!(practice.vfx.swings.len(), 1);
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
    // A chain throw flies its shard and bursts on arrival.
    let mut practice = sunwardens(1);
    apply(
        &mut practice,
        vec![hit(0, 1, Source::Spell(spell("hobbling_chain")))],
    );
    assert_eq!(practice.vfx.projectiles.len(), 1);
    assert!(practice.vfx.impacts.is_empty(), "the burst waits");
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
    frame(&mut practice, 1.0, 0.1);
    assert_eq!(practice.vfx.impacts.len(), 1);
}

#[test]
fn sun_tithe_threads_to_the_shielded_ally_and_white_heat_glows_only_where_seen() {
    let tithe = spell("sun_tithe");
    // A tithe on an ally: a thread flies from the Sunwarden, with no flash
    // and no clip (a passive is never cast).
    let mut practice = sunwardens(2);
    apply(&mut practice, vec![applied(0, 2, tithe)]);
    assert_eq!(practice.vfx.projectiles.len(), 1);
    assert!(practice.vfx.flashes.is_empty() && practice.vfx.swings.is_empty());
    assert!(practice.vfx.gesture(0).is_none());
    // On the Sunwarden itself (no ally near): no flight and no flash.
    let mut practice = sunwardens(2);
    apply(&mut practice, vec![applied(0, 0, tithe)]);
    assert!(practice.vfx.is_empty());
    // A hidden Sunwarden: no thread; a hidden ally: nothing.
    let mut practice = sunwardens(2);
    practice.hidden = vec![true, false, false, false];
    apply(&mut practice, vec![applied(0, 2, tithe)]);
    assert!(practice.vfx.projectiles.is_empty());
    let mut practice = sunwardens(2);
    practice.hidden = vec![false, false, true, false];
    apply(&mut practice, vec![applied(0, 2, tithe)]);
    assert!(practice.vfx.is_empty());
    // Their auras draw motes: the tithe's shield and White Heat's glow
    // (passives naming a look), never on a hidden Sunwarden.
    for id in ["sun_tithe", "white_heat"] {
        let motes = registry().look(spell(id)).parts.aura.unwrap().motes;
        // The aura the passive lays (the tithe's is its proc's shield).
        // Only a shield holds an amount.
        let mut aura = (0..16)
            .map(|effect| Aura {
                spell: spell(id),
                effect,
                caster: 0,
                remaining_ticks: 1,
                amount: 0,
            })
            .find(|aura| aura.spec().is_some() && (id != "sun_tithe" || aura.is_shield()))
            .unwrap();
        if aura.is_shield() {
            aura.amount = 100;
        }
        let mut fighters = sunwardens(1).arena.fighters().to_vec();
        fighters[0].auras = arena_sim::auras::Auras::from_list(&[aura]).unwrap();
        let layout = arena_map::colosseum().layout;
        let mut practice = Practice {
            arena: Arena::restore(layout.clone(), 0, fighters.clone(), None).unwrap(),
            ..default()
        };
        let out = frame(&mut practice, 0.01, 0.0);
        assert_eq!(out.positions.len() as u32, motes * 5, "{id}");
        let mut practice = Practice {
            arena: Arena::restore(layout, 0, fighters, None).unwrap(),
            hidden: vec![true, false],
            ..default()
        };
        assert!(frame(&mut practice, 0.01, 0.0).is_empty(), "{id}");
    }
}

// --- the Necromancer's looks, its Ghouls and clips (Phase 3 step e) ---

const NECROMANCER: Class = Class::Necromancer;

/// Necromancer against Necromancer, as practice holds a match.
fn necromancers() -> Practice {
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.arena =
        Arena::seated(arena_map::colosseum().layout, &[NECROMANCER, NECROMANCER]).unwrap();
    practice
}

/// Two Necromancers 3 m apart, the first having cast Gravetide (two
/// Ghouls at its side, at no Soul cost), and that tick's events.
fn with_ghouls() -> (Arena, Vec<ArenaEvent>) {
    let seated = Arena::seated(arena_map::colosseum().layout, &[NECROMANCER, NECROMANCER]).unwrap();
    let mut fighters = seated.fighters().to_vec();
    fighters[0].position = Position { x: 0, z: 0 };
    fighters[1].position = Position { x: 0, z: -3_000 };
    let layout = seated.layout().clone();
    let mut arena = Arena::restore(layout, 0, fighters, None).unwrap();
    arena.set_auto_attacks(false);
    let events = arena.step(&[arena_sim::arena::ArenaCommand::Cast {
        actor: 0,
        spell: spell("gravetide"),
        target: None,
    }]);
    (arena, events)
}

/// The Ghouls standing in `arena`.
fn ghouls(arena: &Arena) -> Vec<usize> {
    arena
        .fighters()
        .iter()
        .enumerate()
        .filter(|(_, fighter)| fighter.unit.is_some() && fighter.health > 0)
        .map(|(actor, _)| actor)
        .collect()
}

#[test]
fn every_necromancer_ability_has_its_own_look_in_palette_colours_without_brown() {
    let data = CombatData::embedded();
    let class = data.class("necromancer").unwrap();
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    let others: Vec<&str> = data
        .classes()
        .iter()
        .filter(|other| other.id != class.id)
        .flat_map(|other| other.abilities.iter())
        .filter_map(|ability| ability.vfx_id.as_deref())
        .collect();
    let mut seen = Vec::new();
    for ability in class.abilities.iter().filter(|a| !a.passive) {
        let id = ability.id.as_str();
        let look = registry().look(spell(id));
        assert!(!look.fallback, "{id} names its look");
        assert!(!SHARED.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!others.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!seen.contains(&look.id), "{id} shares {}", look.id);
        seen.push(look.id.clone());
        let tint = look.parts.tint.clone().unwrap_or(registry::Tint {
            core: file.schools[&ability.school].core.clone(),
            glow: file.schools[&ability.school].glow.clone(),
        });
        assert!(not_brown(&tint.core) && not_brown(&tint.glow), "{id}");
        // A caster: every spell gestures; the scythe sweep strikes; the
        // dash and the sprint play none (the run plays from the movement).
        let clip = look.parts.clip;
        match id {
            "reapers_crescent" => assert_eq!(clip, Some(ClipName::Attack), "{id}"),
            "ashen_flight" | "funeral_march" => assert_eq!(clip, None, "{id}"),
            _ => assert_eq!(clip, Some(ClipName::Cast), "{id}"),
        }
    }
    assert_eq!(seen.len(), 21);
    // The Hollow Host's hidden ability names no look: its claw, rising and
    // eyes are the Ghoul's own, so its aura and procs draw nothing.
    let host = registry().look(spell("hollow_host"));
    assert!(host.fallback && unnamed_passive(registry(), spell("hollow_host")));
    // It holds its weapon and never swings it: a caster.
    assert!(registry().swing(NECROMANCER).is_none());
    let held = registry().weapon(NECROMANCER);
    assert_eq!(held, Some("weapons/necromancer-scythe.glb"));
    // The Ghoul's own looks, in palette colours, its claw a strike.
    let kind = SummonId::named("ghoul").unwrap();
    let ghoul = registry().unit(kind).unwrap();
    let claw = ghoul.swing.as_ref().unwrap();
    assert!(claw.parts.swing.is_some() && claw.parts.impact.is_some());
    assert_eq!(claw.parts.clip, Some(ClipName::Attack));
    assert!(ghoul.rise.as_ref().unwrap().parts.impact.is_some());
    assert!(ghoul.body.as_ref().unwrap().parts.aura.is_some());
    for id in ["ghoul-claw", "ghoul-rise", "ghoul-eyes"] {
        let tint = file.vfx[id].tint.clone().unwrap();
        assert!(not_brown(&tint.core) && not_brown(&tint.glow), "{id}");
        assert!(!seen.iter().any(|look| look == id), "{id}");
    }
}

#[test]
fn the_necromancers_signature_looks_have_the_parts_its_kit_file_describes() {
    let look = |id: &str| registry().look(spell(id)).clone();
    let tint = |id: &str| look(id).parts.tint.map(|t| (t.core, t.glow)).unwrap();
    // Shadow arts are bone over grave violet (greyer than the Nightblade's
    // violet); Necromancy is soul-light teal or bone over teal (ADR 0127,
    // its Necromancer section). Rend the Ward alone is the ward's gold.
    let class = CombatData::embedded().class("necromancer").unwrap();
    for ability in class.abilities.iter().filter(|a| !a.passive) {
        let id = ability.id.as_str();
        if id == "rend_the_ward" {
            continue;
        }
        let (core, glow) = tint(id);
        match ability.school.as_str() {
            "Shadow" => assert!(
                core.starts_with("obsidian-") && glow.starts_with("arcane-"),
                "{id}: {core} {glow}"
            ),
            "Necromancy" => assert!(
                core.starts_with("teal-")
                    || (core.starts_with("obsidian-") && glow.starts_with("teal-")),
                "{id}: {core} {glow}"
            ),
            school => panic!("{id}: {school}"),
        }
    }
    // Rend the Ward shows the pale gold of the ward it tears, shattering.
    assert_eq!(tint("rend_the_ward").0, "gold-6");
    assert!(look("rend_the_ward").parts.impact.unwrap().shards >= 14);
    // The bolts told apart: Requiem Spike the heavy one, Hush of the Grave
    // the thin, fast dart, Pallid Bolt between.
    let bolt = look("pallid_bolt").parts.projectile.unwrap();
    let spike = look("requiem_spike").parts.projectile.unwrap();
    let hush = look("hush_of_the_grave").parts.projectile.unwrap();
    assert!(spike.size > bolt.size && bolt.size > hush.size);
    assert!(hush.speed > bolt.speed && bolt.speed > spike.speed);
    assert!(
        look("requiem_spike").parts.impact.unwrap().shards
            > look("pallid_bolt").parts.impact.unwrap().shards
    );
    // Soulwither bursts on each pulse (the Souls it tears out).
    assert!(look("soulwither").parts.impact.unwrap().periodic > 0.0);
    // The scythe sweeps the cone; the wail rings wide at head height.
    let scythe = look("reapers_crescent").parts.swing.unwrap();
    assert!((80.0..=100.0).contains(&scythe.arc) && scythe.radius >= 3.0);
    let wail = look("choir_of_the_unburied").parts.swing.unwrap();
    assert!(wail.arc >= 360.0 && wail.radius >= 3.0 && wail.height >= 1.4);
    // Gravetide's ash crown over the head, drifting (told apart from the
    // Nightblade's still violet halo).
    let crown = look("gravetide").parts.aura.unwrap();
    let halo = look("moonless_hour").parts.aura.unwrap();
    assert!(crown.height >= 1.9 && crown.bob > halo.bob);
    assert_ne!(tint("gravetide"), tint("moonless_hour"));
    // The two fears about the head: a small slow candle against a wide,
    // loose ring of wailing faces turning backwards.
    let (candle, faces) = (
        look("dread_visitation").parts.aura.unwrap(),
        look("choir_of_the_unburied").parts.aura.unwrap(),
    );
    assert!(candle.height >= 1.7 && faces.height >= 1.7);
    assert!(faces.motes > candle.motes && faces.radius > candle.radius + 0.2);
    assert!(faces.spin < 0.0 && candle.spin > 0.0 && faces.bob > candle.bob);
    assert_ne!(tint("dread_visitation"), tint("choir_of_the_unburied"));
    // Soulwither's rising column against Hollow Brand's still ring, both
    // on the chest.
    let (wither, brand) = (
        look("soulwither").parts.aura.unwrap(),
        look("hollow_brand").parts.aura.unwrap(),
    );
    assert!(wither.bob >= brand.bob + 0.3 && wither.radius < brand.radius);
    // The hands and the slows hold the feet; the stun and the brand come
    // from no flight.
    for id in [
        "clutching_dead",
        "weight_of_years",
        "gravemire",
        "funeral_march",
    ] {
        assert!(look(id).parts.aura.unwrap().height <= 0.15, "{id}");
    }
    for id in ["clutching_dead", "hollow_brand"] {
        assert!(look(id).parts.projectile.is_none(), "{id}");
    }
    // Hollow Brand flares small when a claw starts it over.
    let brand = look("hollow_brand").parts.impact.unwrap();
    assert!(brand.periodic > 0.0 && brand.periodic < 0.5);
    // The ground areas: Gravemire's glyph brightest in its warning,
    // Carrion Bloom's on the swelling Ghoul's circle.
    for id in ["gravemire", "carrion_bloom"] {
        let ground = look(id).parts.ground.unwrap();
        assert!(ground.phases[1] > ground.phases[2], "{id}");
    }
    // The self defences: the phylactery's tight, bright shell against the
    // mantle's large, slow bone plates; the mantle draws a trail for the
    // Ghouls it eats.
    let (shell, plates) = (
        look("sealed_phylactery").parts.aura.unwrap(),
        look("ossuary_mantle").parts.aura.unwrap(),
    );
    assert!(shell.motes > plates.motes && shell.brightness > plates.brightness);
    assert!(plates.size > shell.size && plates.spin < shell.spin);
    assert!(look("ossuary_mantle").parts.trail.is_some());
    // The dash leaves a wide ash ribbon; the guards circle the ally.
    assert!(look("ashen_flight").parts.trail.unwrap().width >= 0.6);
    assert_eq!(look("grave_wardens").parts.aura.unwrap().motes, 2);
}

/// The Necromancer's lasting marks are told apart from every other
/// playable class's (review 2026-12-14: Soulwither read like the
/// Nightblade's Hollow Rend, Choir of the Unburied's fear like its
/// Hiltfall stun). See [`marks_apart`].
#[test]
fn the_necromancers_marks_are_not_confused_with_another_classs() {
    marks_apart("necromancer", 12);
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
        for look in worn.into_iter().flatten() {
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

#[test]
fn ghouls_rise_in_soul_light_and_their_eyes_glow_only_where_seen() {
    let (arena, events) = with_ghouls();
    let risen = ghouls(&arena);
    assert_eq!(risen.len(), 2, "Gravetide raised two");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, ArenaEvent::Summoned { .. }))
    );
    let kind = SummonId::named("ghoul").unwrap();
    let mut practice = necromancers();
    practice.arena = arena.clone();
    apply(&mut practice, events.clone());
    let rising: Vec<usize> = practice
        .vfx
        .impacts
        .iter()
        .filter(|impact| impact.of == Of::Rise(kind))
        .map(|impact| impact.unit)
        .collect();
    assert_eq!(rising, risen);
    // A Ghoul hidden from the viewer rises unseen.
    let mut practice = necromancers();
    practice.arena = arena.clone();
    let mut hidden = vec![false; arena.fighters().len()];
    hidden[risen[0]] = true;
    practice.hidden = hidden.clone();
    apply(&mut practice, events);
    assert!(
        practice
            .vfx
            .impacts
            .iter()
            .all(|impact| impact.unit != risen[0])
    );
    // Its eyes: the body look's motes on each standing Ghoul, beside the
    // Necromancer's own Gravetide crown, none on a hidden one.
    let eyes = registry().unit(kind).unwrap().body.as_ref().unwrap();
    let per_ghoul = eyes.parts.aura.unwrap().motes;
    let crown = registry()
        .look(spell("gravetide"))
        .parts
        .aura
        .unwrap()
        .motes;
    let mut drawn = Drawn(
        (0..arena.fighters().len())
            .map(|actor| Some(GlobalTransform::from_xyz(actor as f32, 0.0, 0.0)))
            .collect(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let motes_drawn = |practice: &mut Practice, drawn: &mut Drawn| {
        let mut out = Geometry::default();
        build(practice, registry(), drawn, view(), (0.0, 0.0), &mut out);
        out.positions.len() as u32
    };
    let mut practice = necromancers();
    practice.arena = arena.clone();
    let all = motes_drawn(&mut practice, &mut drawn);
    assert_eq!(all, (crown + 2 * per_ghoul) * 5);
    let mut practice = necromancers();
    practice.arena = arena;
    practice.hidden = hidden;
    let fewer = motes_drawn(&mut practice, &mut drawn);
    assert_eq!(fewer, (crown + per_ghoul) * 5);
}

#[test]
fn a_ghoul_claws_in_its_own_look_and_its_brand_refresh_draws_no_cast() {
    let (arena, _) = with_ghouls();
    let ghoul = ghouls(&arena)[0];
    let kind = SummonId::named("ghoul").unwrap();
    let practice_with = |hidden: Option<usize>| {
        let mut practice = necromancers();
        practice.arena = arena.clone();
        let mut list = vec![false; arena.fighters().len()];
        if let Some(actor) = hidden {
            list[actor] = true;
        }
        practice.hidden = list;
        practice
    };
    // The claw: a short arc on the Ghoul, a burst on the enemy, the strike
    // clip on the Ghoul; the Necromancer draws nothing.
    let mut practice = practice_with(None);
    apply(&mut practice, vec![hit(ghoul, 1, Source::AutoAttack)]);
    assert_eq!(practice.vfx.swings.len(), 1);
    assert_eq!(practice.vfx.swings[0].unit, ghoul);
    assert_eq!(practice.vfx.swings[0].of, Of::Claw(kind));
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].unit, 1);
    assert_eq!(practice.vfx.gesture(ghoul).unwrap().clip, ClipName::Attack);
    assert!(practice.vfx.gesture(0).is_none() && practice.vfx.flashes.is_empty());
    // A hidden Ghoul: nothing on it; its target still bursts.
    let mut practice = practice_with(Some(ghoul));
    apply(&mut practice, vec![hit(ghoul, 1, Source::AutoAttack)]);
    assert!(practice.vfx.swings.is_empty() && practice.vfx.gesture(ghoul).is_none());
    assert_eq!(practice.vfx.impacts.len(), 1);
    // The Hollow Host: the claw starts the Necromancer's Hollow Brand over.
    // No flash, flight or gesture on the Necromancer: the brand flares on
    // its bearer at its small `periodic` scale.
    let brand = spell("hollow_brand");
    let refreshed = ArenaEvent::AuraRefreshed {
        actor: 0,
        target: 1,
        spell: brand,
        effect: 0,
        duration_ticks: 300,
    };
    let mut practice = practice_with(None);
    apply(
        &mut practice,
        vec![hit(ghoul, 1, Source::AutoAttack), refreshed],
    );
    assert!(practice.vfx.flashes.is_empty() && practice.vfx.projectiles.is_empty());
    assert!(practice.vfx.gesture(0).is_none());
    let flare: Vec<&Impact> = practice
        .vfx
        .impacts
        .iter()
        .filter(|impact| impact.of == Of::Spell(brand))
        .collect();
    assert_eq!(flare.len(), 1);
    assert_eq!(flare[0].unit, 1);
    let periodic = registry().look(brand).parts.impact.unwrap().periodic;
    assert!((flare[0].scale - periodic).abs() < 1e-6);
    // The brand laid the same tick a claw lands (a first cast) still
    // draws as a cast.
    let mut practice = practice_with(None);
    apply(
        &mut practice,
        vec![hit(ghoul, 1, Source::AutoAttack), applied(0, 1, brand)],
    );
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Cast);
    // Without a claw the refresh is a recast's and draws as one.
    let mut practice = practice_with(None);
    apply(&mut practice, vec![refreshed]);
    assert_eq!(practice.vfx.flashes.len(), 1);
}

#[test]
fn ossuary_mantle_draws_each_ghoul_it_eats_flying_to_the_necromancer() {
    let (mut arena, _) = with_ghouls();
    let eaten = ghouls(&arena);
    let mut practice = necromancers();
    practice.arena = arena.clone();
    // A frame first, so where each Ghoul stands is known.
    frame(&mut practice, 0.01, 0.0);
    let events = arena.step(&[arena_sim::arena::ArenaCommand::Cast {
        actor: 0,
        spell: spell("ossuary_mantle"),
        target: None,
    }]);
    assert!(ghouls(&arena).is_empty(), "the mantle ate both");
    let consumed = events
        .iter()
        .filter(|e| {
            matches!(
                e,
                ArenaEvent::Despawned {
                    why: Despawn::Consumed,
                    ..
                }
            )
        })
        .count();
    assert_eq!(consumed, eaten.len());
    practice.arena = arena.clone();
    apply(&mut practice, events.clone());
    let mantle = spell("ossuary_mantle");
    assert_eq!(practice.vfx.streaks.len(), eaten.len());
    assert!(
        practice
            .vfx
            .streaks
            .iter()
            .all(|streak| streak.unit == 0 && streak.spell == mantle)
    );
    // A hidden Necromancer: no streak.
    let mut practice = necromancers();
    practice.arena = arena.clone();
    practice.hidden = vec![true; arena.fighters().len()];
    apply(&mut practice, events);
    assert!(practice.vfx.streaks.is_empty());
    // A Ghoul spent with no eating cast this tick (Carrion Bloom's burst,
    // at the end of its delay): no streak.
    let (arena, _) = with_ghouls();
    let ghoul = ghouls(&arena)[0];
    let mut practice = necromancers();
    practice.arena = arena;
    apply(
        &mut practice,
        vec![ArenaEvent::Despawned {
            actor: ghoul,
            why: Despawn::Consumed,
        }],
    );
    assert!(practice.vfx.streaks.is_empty());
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

// --- the PlagueDoctor's looks, its strains and clips (Phase 3 step e) ---

const PLAGUEDOCTOR: Class = Class::PlagueDoctor;

/// Two PlagueDoctors a side (actors 0 and 2 against 1 and 3), as practice
/// holds a 2v2: the first, at the centre, faces 1 at 3 m with 3 at 4 m
/// beside it, and its partner 2 stands at its side.
fn plague_arena() -> Arena {
    let seated = Arena::seated(
        arena_map::colosseum().layout,
        &[PLAGUEDOCTOR, PLAGUEDOCTOR, PLAGUEDOCTOR, PLAGUEDOCTOR],
    )
    .unwrap();
    let mut fighters = seated.fighters().to_vec();
    for (fighter, (x, z)) in
        fighters
            .iter_mut()
            .zip([(0, 0), (0, -3_000), (2_000, 0), (2_000, -4_000)])
    {
        fighter.position = Position { x, z };
    }
    fighters[0].set_resource(arena_sim::classes::Resource::Toxicity, 100);
    let layout = seated.layout().clone();
    let mut arena = Arena::restore(layout, 0, fighters, None).unwrap();
    arena.set_auto_attacks(false);
    arena
}

fn plague_practice(arena: &Arena) -> Practice {
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    practice.arena = arena.clone();
    practice
}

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

#[test]
fn every_plaguedoctor_ability_has_its_own_look_in_palette_colours_without_brown() {
    let data = CombatData::embedded();
    let class = data.class("plaguedoctor").unwrap();
    let others: Vec<&str> = data
        .classes()
        .iter()
        .filter(|other| other.id != class.id)
        .flat_map(|other| other.abilities.iter())
        .filter_map(|ability| ability.vfx_id.as_deref())
        .collect();
    let mut seen = Vec::new();
    for ability in class.abilities.iter().filter(|a| !a.passive) {
        let id = ability.id.as_str();
        let look = registry().look(spell(id));
        assert!(!look.fallback, "{id} names its look");
        assert!(!SHARED.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!others.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!seen.contains(&look.id), "{id} shares {}", look.id);
        seen.push(look.id.clone());
        let tint = look.parts.tint.clone().unwrap();
        assert!(not_brown(&tint.core) && not_brown(&tint.glow), "{id}");
        // Its own palette: none of the Necromancer's grave teal or bone,
        // none of the Nightblade's violet glow.
        for swatch in [&tint.core, &tint.glow] {
            assert!(
                !swatch.starts_with("teal-") && !swatch.starts_with("obsidian-"),
                "{id}: {swatch}"
            );
        }
        assert!(!tint.glow.starts_with("arcane-"), "{id}: {}", tint.glow);
        // A caster: every spell gestures; the censer leap plays none (the
        // run plays from the movement).
        let clip = look.parts.clip;
        match id {
            "censer_vault" => assert_eq!(clip, None, "{id}"),
            _ => assert_eq!(clip, Some(ClipName::Cast), "{id}"),
        }
    }
    assert_eq!(seen.len(), 21);
    // The passives lay no aura of their own (no hidden ability to name).
    assert_eq!(class.passives.len(), 2);
    // It holds its weapon and never swings it: a caster.
    assert!(registry().swing(PLAGUEDOCTOR).is_none());
    let held = registry().weapon(PLAGUEDOCTOR);
    assert_eq!(held, Some("weapons/plaguedoctor-vial-cane.glb"));
    // Contaminated, the Shroud's reaction, in its own look and colours.
    let contaminated = registry().proc_look(spell("quarantine_shroud")).unwrap();
    assert_eq!(contaminated.id, "contaminated");
    assert!(!seen.contains(&contaminated.id));
    let tint = contaminated.parts.tint.clone().unwrap();
    assert!(not_brown(&tint.core) && not_brown(&tint.glow));
    assert!(contaminated.parts.aura.is_some() && contaminated.parts.impact.is_some());
    // No other ability of the shipped data has a `procs` look.
    for other in SpellId::all() {
        if *other != spell("quarantine_shroud") {
            assert!(registry().proc_look(*other).is_none(), "{other:?}");
        }
    }
}

#[test]
fn the_plaguedoctors_signature_looks_have_the_parts_its_kit_file_describes() {
    let look = |id: &str| registry().look(spell(id)).clone();
    let tint = |id: &str| look(id).parts.tint.map(|t| (t.core, t.glow)).unwrap();
    // The two strains: each a lasting mark, a puff on each tick and a
    // thread for its jumps; Sallow Fever's mist drifts about the chest,
    // Wasting Ague's withers low about the legs, turning the other way.
    for id in ["toxic_dart", "wasting_ague"] {
        let parts = look(id).parts;
        assert!(parts.aura.is_some() && parts.trail.is_some(), "{id}");
        let periodic = parts.impact.unwrap().periodic;
        assert!(periodic > 0.0 && periodic < 0.5, "{id}");
        assert!(parts.trail.unwrap().width <= 0.1, "{id}: a thin thread");
    }
    let (fever, ague) = (
        look("toxic_dart").parts.aura.unwrap(),
        look("wasting_ague").parts.aura.unwrap(),
    );
    assert!(fever.height >= 1.0 && ague.height <= 0.8);
    assert!(fever.spin > 0.0 && ague.spin < 0.0 && fever.bob > ague.bob);
    assert_ne!(tint("toxic_dart"), tint("wasting_ague"));
    // Poison is green: every Alchemy damage spell's core or glow is.
    for id in ["toxic_dart", "caustic_rupture", "fume_flask", "mercy_dose"] {
        let (core, glow) = tint(id);
        assert!(
            core.starts_with("leaf-") || glow.starts_with("leaf-"),
            "{id}"
        );
    }
    // The needles told apart: Throat Needle the thinnest and fastest, Bile
    // Needle between, Caustic Rupture the heavy lobbed orb with the
    // kit's biggest burst.
    let throat = look("throat_needle").parts.projectile.unwrap();
    let bile = look("bile_needle").parts.projectile.unwrap();
    let rupture = look("caustic_rupture").parts.projectile.unwrap();
    assert!(throat.size < bile.size && bile.size < rupture.size);
    assert!(throat.speed > bile.speed && bile.speed > rupture.speed);
    let biggest = look("caustic_rupture").parts.impact.unwrap().shards;
    let class = CombatData::embedded().class("plaguedoctor").unwrap();
    for ability in class.abilities.iter().filter(|a| !a.passive) {
        if let Some(impact) = look(&ability.id).parts.impact {
            assert!(impact.shards <= biggest, "{}", ability.id);
        }
    }
    // The ground areas: the flask's cloud and the censer's smoke each draw
    // a glyph in their zone; the smoke's slow and the cloud's ticks flare.
    for id in ["fume_flask", "censer_vault"] {
        let parts = look(id).parts;
        assert!(parts.ground.unwrap().phases[2] > 0.0, "{id}");
        assert!(parts.impact.unwrap().periodic > 0.0, "{id}");
    }
    assert!(look("censer_vault").parts.trail.unwrap().width >= 0.6);
    // Resin Bloom's amber ring bursts low around the caster; Plague Bell's
    // toll sweeps wide at chest height and its halo stays over the head.
    let resin = look("resin_bloom").parts.swing.unwrap();
    assert!(resin.arc >= 360.0 && resin.height <= 0.3 && resin.radius >= 3.0);
    assert!(tint("resin_bloom").0.starts_with("gold-"), "amber resin");
    let toll = look("plague_bell").parts.swing.unwrap();
    assert!(toll.arc >= 360.0 && toll.radius >= 3.5 && toll.height >= 1.0);
    assert!(look("plague_bell").parts.aura.unwrap().height >= 1.9);
    // Choke Spores sweeps its 70° cone.
    let spores = look("choke_spores").parts.swing.unwrap();
    assert!((60.0..=80.0).contains(&spores.arc));
    // The controls mark different places: the stun locks the chest still,
    // the sleep bobs over the head, the silence turns quickly about it,
    // the root and the slows hold the feet.
    let stun = look("rigor_dart").parts.aura.unwrap();
    assert!(stun.spin == 0.0 && stun.bob == 0.0);
    let (sleep, silence) = (
        look("slumber_phial").parts.aura.unwrap(),
        look("choke_spores").parts.aura.unwrap(),
    );
    assert!(sleep.height >= 1.7 && silence.height >= 1.5);
    assert!(silence.spin > sleep.spin + 0.5);
    for id in [
        "resin_bloom",
        "numbroot_dart",
        "censer_vault",
        "quicksilver_tonic",
    ] {
        assert!(look(id).parts.aura.unwrap().height <= 0.2, "{id}");
    }
    // The Shroud's veil on the ally and Contaminated on whoever strikes it
    // are told apart by colour and motion.
    let veil = look("quarantine_shroud").parts.aura.unwrap();
    let contaminated = registry().proc_look(spell("quarantine_shroud")).unwrap();
    let taint = contaminated.parts.aura.unwrap();
    assert!(veil.motes > taint.motes + 4 && veil.bob > taint.bob + 0.3);
    assert!(veil.spin > 0.0 && taint.spin < 0.0);
    assert_ne!(
        contaminated.parts.tint.clone().map(|t| (t.core, t.glow)),
        Some(tint("quarantine_shroud"))
    );
}

/// The PlagueDoctor's lasting marks, Contaminated included, are told apart
/// from every other playable class's (see [`marks_apart`]).
#[test]
fn the_plaguedoctors_marks_are_not_confused_with_another_classs() {
    marks_apart("plaguedoctor", 14);
}

#[test]
fn a_catching_fever_jump_threads_from_the_carrier_with_no_cast() {
    // Toxic Dart on 1; Sallow Fever jumps at once to 3, beside it.
    let mut arena = plague_arena();
    let events = arena.step(&[cast(0, "toxic_dart", Some(1))]);
    let dart = spell("toxic_dart");
    assert!(events.contains(&ArenaEvent::Spread {
        actor: 0,
        from: 1,
        to: 3,
        spell: dart,
    }));
    let mut practice = plague_practice(&arena);
    apply(&mut practice, events.clone());
    // The dart flies once, at 1; the jump is a thread from 1 to 3 and a
    // small puff on 3, with no second flight or flash.
    assert_eq!(practice.vfx.projectiles.len(), 1);
    assert_eq!(practice.vfx.projectiles[0].target, 1);
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert_eq!(practice.vfx.streaks.len(), 1);
    let thread = practice.vfx.streaks[0];
    assert_eq!((thread.unit, thread.spell), (3, dart));
    assert_eq!(thread.from, world(arena.fighters()[1].position));
    assert_eq!(thread.to, world(arena.fighters()[3].position));
    let puffs: Vec<&Impact> = practice
        .vfx
        .impacts
        .iter()
        .filter(|impact| impact.unit == 3)
        .collect();
    assert_eq!(puffs.len(), 1);
    let periodic = registry().look(dart).parts.impact.unwrap().periodic;
    assert!((puffs[0].scale - periodic).abs() < 1e-6);
    // A hidden carrier or new host: no thread (and nothing on a hidden
    // host).
    for hidden in [1, 3] {
        let mut practice = plague_practice(&arena);
        practice.hidden = vec![false; 4];
        practice.hidden[hidden] = true;
        apply(&mut practice, events.clone());
        assert!(practice.vfx.streaks.is_empty(), "{hidden}");
        assert!(
            practice
                .vfx
                .impacts
                .iter()
                .all(|impact| impact.unit != hidden),
            "{hidden}"
        );
    }
    // The copy draws its mist on 3 as on 1.
    let mut practice = plague_practice(&arena);
    let motes = registry().look(dart).parts.aura.unwrap().motes;
    assert_eq!(motes_drawn(&mut practice), 2 * motes * 5);
}

#[test]
fn fume_flask_and_censer_smoke_flare_on_their_bearers_with_no_cast() {
    let dart = spell("toxic_dart");
    let mut arena = plague_arena();
    let thrown = arena.step(&[arena_sim::arena::ArenaCommand::CastAt {
        actor: 0,
        spell: spell("fume_flask"),
        point: Position { x: 0, z: -3_000 },
    }]);
    assert!(
        !thrown
            .iter()
            .any(|e| matches!(e, ArenaEvent::Rejected { .. }))
    );
    let entered = arena.step(&[]);
    // The cloud's Sallow Fever lands on 1 and 3 as they stand in it.
    let laid = entered
        .iter()
        .filter(|e| {
            matches!(e, ArenaEvent::AuraApplied { spell, actor: 0, .. }
                | ArenaEvent::AuraRefreshed { spell, actor: 0, .. } if *spell == dart)
        })
        .count();
    assert_eq!(laid, 2);
    let mut practice = plague_practice(&arena);
    apply(&mut practice, entered.clone());
    assert!(practice.vfx.flashes.is_empty() && practice.vfx.projectiles.is_empty());
    assert!(practice.vfx.gesture(0).is_none());
    assert_eq!(practice.vfx.impacts.len(), 2);
    // A Toxic Dart cast into the cloud (past the global cooldown) still
    // flies and flashes.
    let mut practice = plague_practice(&arena);
    let mut cast_in = arena.clone();
    for _ in 0..60 {
        cast_in.step(&[]);
    }
    let events = cast_in.step(&[cast(0, "toxic_dart", Some(1))]);
    assert!(events.iter().any(|e| matches!(
        e,
        ArenaEvent::Hit {
            actor: 0,
            target: 1,
            ..
        }
    )));
    practice.arena = cast_in;
    apply(&mut practice, events);
    assert!(practice.vfx.projectiles.iter().any(|p| p.target == 1));
    assert_eq!(practice.vfx.flashes.len(), 1);
    // The cloud's glyph is drawn where it landed.
    assert!(
        arena.fighters()[0]
            .areas
            .iter()
            .any(|area| area.spell == spell("fume_flask"))
    );
    // Censer Vault: the leap flashes its smoke (no clip); the smoke's slow
    // on 1, laid by its zone, flares without a flash.
    let mut arena = plague_arena();
    let leapt = arena.step(&[cast(0, "censer_vault", None)]);
    let mut practice = plague_practice(&arena);
    apply(&mut practice, leapt);
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert!(practice.vfx.gesture(0).is_none());
    let slowed = arena.step(&[]);
    let censer = spell("censer_vault");
    assert!(slowed.iter().any(|e| matches!(
        e,
        ArenaEvent::AuraApplied { actor: 0, target: 1, spell, .. } if *spell == censer
    )));
    let mut practice = plague_practice(&arena);
    apply(&mut practice, slowed);
    assert!(practice.vfx.flashes.is_empty() && practice.vfx.projectiles.is_empty());
    assert!(practice.vfx.impacts.iter().any(|impact| impact.unit == 1));
}

#[test]
fn contamination_marks_the_striker_in_its_own_look_with_no_cast() {
    let shroud = spell("quarantine_shroud");
    let mut arena = plague_arena();
    arena.step(&[cast(0, "quarantine_shroud", Some(2))]);
    // 1 strikes the shrouded ally and is Contaminated.
    let struck = arena.step(&[cast(1, "toxic_dart", Some(2))]);
    assert!(struck.iter().any(|e| matches!(
        e,
        ArenaEvent::AuraApplied { actor: 0, target: 1, spell, .. } if *spell == shroud
    )));
    let mut practice = plague_practice(&arena);
    apply(&mut practice, struck);
    // Nothing from the PlagueDoctor: no flash, clip or flight; a burst of
    // Contaminated on the striker.
    assert!(practice.vfx.gesture(0).is_none());
    assert!(practice.vfx.flashes.iter().all(|flash| flash.unit != 0));
    assert!(practice.vfx.projectiles.iter().all(|p| p.actor != 0));
    let taint: Vec<&Impact> = practice
        .vfx
        .impacts
        .iter()
        .filter(|impact| impact.of == Of::Proc(shroud))
        .collect();
    assert_eq!(taint.len(), 1);
    assert_eq!(taint[0].unit, 1);
    // The veil's motes on the ally, Contaminated's on the striker, each in
    // its own look; nothing on a hidden striker.
    let veil = registry().look(shroud).parts.aura.unwrap().motes;
    let contaminated = registry()
        .proc_look(shroud)
        .unwrap()
        .parts
        .aura
        .unwrap()
        .motes;
    let fever = registry()
        .look(spell("toxic_dart"))
        .parts
        .aura
        .unwrap()
        .motes;
    let mut practice = plague_practice(&arena);
    // The ally also carries 1's Sallow Fever.
    assert_eq!(
        motes_drawn(&mut practice),
        (veil + fever + contaminated) * 5
    );
    let mut practice = plague_practice(&arena);
    practice.hidden = vec![false, true, false, false];
    assert_eq!(motes_drawn(&mut practice), (veil + fever) * 5);
}

#[test]
fn a_bad_procs_entry_is_refused() {
    let refused = |from: &str, to: &str| {
        let text = EMBEDDED.replace(from, to);
        assert_ne!(text, EMBEDDED, "{from}");
        Registry::parse(&text, CombatData::embedded()).unwrap_err()
    };
    let mentions = |errors: &[String], words: &[&str]| {
        assert!(
            errors.iter().any(|e| words.iter().all(|w| e.contains(w))),
            "{errors:?}"
        );
    };
    let errors = refused(
        "quarantine_shroud = \"contaminated\"",
        "quarantine_shrud = \"contaminated\"",
    );
    mentions(&errors, &["procs.quarantine_shrud", "not an ability"]);
    let errors = refused(
        "quarantine_shroud = \"contaminated\"",
        "toxic_dart = \"contaminated\"",
    );
    mentions(&errors, &["procs.toxic_dart", "no proc reaching"]);
    let errors = refused(
        "quarantine_shroud = \"contaminated\"",
        "quarantine_shroud = \"contaminate\"",
    );
    mentions(&errors, &["procs.quarantine_shroud", "not a look of `vfx`"]);
    let errors = refused(
        "quarantine_shroud = \"contaminated\"",
        "quarantine_shroud = \"bile-needle\"",
    );
    mentions(&errors, &["procs.quarantine_shroud", "no `aura` part"]);
}
