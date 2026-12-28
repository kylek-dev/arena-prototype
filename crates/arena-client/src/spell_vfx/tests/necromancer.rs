//! The Necromancer's looks, its Ghouls and clips.
use arena_sim::arena::{Arena, ArenaEvent, Despawn, Position, Source};
use arena_sim::classes::Class;
use arena_sim::data::CombatData;
use arena_sim::spells::SummonId;
use bevy::prelude::*;
use registry::{ClipName, EMBEDDED};

use crate::Practice;
use crate::spell_vfx::drawing::Drawn;
use crate::spell_vfx::effects::{Impact, Of};
use crate::spell_vfx::events::unnamed_passive;
use crate::spell_vfx::frame_build::build;
use crate::spell_vfx::geometry::Geometry;
use crate::spell_vfx::tests::{
    SHARED, applied, apply, frame, hit, marks_apart, not_brown, registry, spell, view,
};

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
