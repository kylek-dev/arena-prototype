//! The Necromancer's looks, its Ghouls and clips.
use arena_sim::arena::{Arena, ArenaEvent, Combatant, Despawn, Position, Source};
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
use crate::spell_vfx::fx_data;
use crate::spell_vfx::geometry::Geometry;
use crate::spell_vfx::tests::facing::none_turns;
use crate::spell_vfx::tests::riftcaller::{self, emitter, emitters_of, fx};
use crate::spell_vfx::tests::{
    SHARED, applied, apply, frame, hit, marks, not_brown, registry, spell, view,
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
        // dash and the sprint play none (the run plays from the movement), nor
        // does the phylactery: its bearer stands still as it was, and a cast
        // would freeze with an arm out through the bones.
        let clip = look.parts.clip;
        match id {
            "reapers_crescent" => assert_eq!(clip, Some(ClipName::Attack), "{id}"),
            "ashen_flight" | "funeral_march" | "sealed_phylactery" => {
                assert_eq!(clip, None, "{id}")
            }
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
    assert!(claw.fx.is_some() && claw.parts.impact.is_some());
    assert_eq!(claw.parts.clip, Some(ClipName::Attack));
    assert!(ghoul.rise.as_ref().unwrap().parts.impact.is_some());
    assert!(ghoul.body.as_ref().unwrap().parts.aura.is_some());
    for id in ["ghoul-claw", "ghoul-rise", "ghoul-eyes"] {
        let tint = file.fx[id].tint.clone().unwrap();
        assert!(not_brown(&tint.core) && not_brown(&tint.glow), "{id}");
        assert!(!seen.iter().any(|look| look == id), "{id}");
    }
}

#[test]
fn the_necromancers_signature_looks_have_the_parts_its_kit_file_describes() {
    let look = |id: &str| registry().look(spell(id)).clone();
    let tint = |id: &str| look(id).parts.tint.map(|t| (t.core, t.glow)).unwrap();
    let file = riftcaller::file();
    let of = |list: &[String]| -> Vec<fx_data::EmitterFile> {
        list.iter()
            .map(|name| file.emitters[name].clone())
            .collect()
    };
    let aura = |id: &str| of(&fx(id).aura.unwrap().emit);
    let impact = |id: &str| of(&fx(id).impact.unwrap().emit);
    let bits = |id: &str| impact(id).iter().map(|e| e.burst).sum::<u32>();
    // Shadow arts are bone over grave violet (greyer than the Nightblade's
    // violet); Necromancy is bone over teal (ADR 0127, its Necromancer
    // section). Rend the Ward alone is the ward's gold.
    let class = CombatData::embedded().class("necromancer").unwrap();
    for ability in class.abilities.iter().filter(|a| !a.passive) {
        let id = ability.id.as_str();
        if id == "rend_the_ward" {
            continue;
        }
        let (core, glow) = tint(id);
        let family = match ability.school.as_str() {
            "Shadow" => "arcane-",
            "Necromancy" => "teal-",
            school => panic!("{id}: {school}"),
        };
        assert!(
            core.starts_with("obsidian-") && glow.starts_with(family),
            "{id}: {core} {glow}"
        );
    }
    // All of it is grave matter: bone, soil, ash, cloth and tallow light,
    // nothing of slime green, ink violet or blood (the ward's own pieces
    // apart).
    for ability in class.abilities.iter().filter(|a| !a.passive) {
        let id = ability.id.as_str();
        for name in emitters_of(&fx(id)) {
            let e = &file.emitters[&name];
            for colour in e.color.iter().chain([&e.hot]) {
                let grave = ["obsidian-", "sand-", "white", "core"]
                    .iter()
                    .any(|family| colour.starts_with(family));
                assert!(
                    grave && not_brown(colour) || id == "rend_the_ward",
                    "{id}: {name}: {colour}"
                );
            }
        }
    }
    // Rend the Ward shows the pale gold of the ward it tears, shattering.
    assert_eq!(tint("rend_the_ward").0, "gold-6");
    assert!(bits("rend_the_ward") >= 14);
    // The bolts told apart: Requiem Spike is the heavy one, a nail with
    // cloth behind it; Pallid Bolt is small and has none. Hush of the Grave
    // flies no more: its hand is at the mouth at once.
    let (bolt, spike) = (
        look("pallid_bolt").parts.projectile.unwrap(),
        look("requiem_spike").parts.projectile.unwrap(),
    );
    assert!(bolt.speed > spike.speed);
    let largest = |id: &str| {
        of(&fx(id).projectile.unwrap().emit)
            .iter()
            .flat_map(|e| e.size.clone())
            .fold(0.0_f32, f32::max)
    };
    assert!(largest("requiem_spike") > 1.5 * largest("pallid_bolt"));
    assert!(bits("requiem_spike") > 2 * bits("pallid_bolt"));
    assert!(look("hush_of_the_grave").parts.projectile.is_none());
    let caught = fx("hush_of_the_grave").impact.unwrap().more.unwrap();
    assert_eq!(caught.when, fx_data::When::Interrupted);
    // Soulwither shows each pulse.
    assert!(look("soulwither").parts.impact.unwrap().periodic > 0.0);
    // The scythe opens the floor ahead of the Necromancer only; the wail
    // goes out all round.
    let swing = |id: &str| of(&fx(id).swing.unwrap().emit);
    let ahead = |e: &fx_data::EmitterFile| e.direction == fx_data::Direction::Forward;
    assert!(swing("reapers_crescent").iter().any(ahead));
    assert!(!swing("choir_of_the_unburied").iter().any(ahead));
    // Gravetide's crown stands over the head.
    assert!(
        aura("gravetide")
            .iter()
            .any(|e| e.kind == fx_data::Kind::Mesh && e.at == fx_data::At::Head)
    );
    // Its two fears are two shapes about the head: a shroud drawn over it,
    // and hands that hold it.
    let shapes = |id: &str| -> Vec<fx_data::ShapeName> {
        let head = |e: &fx_data::EmitterFile| e.kind == fx_data::Kind::Mesh;
        aura(id)
            .iter()
            .filter(|e| head(e))
            .filter_map(|e| e.mesh)
            .collect()
    };
    assert!(shapes("dread_visitation").contains(&fx_data::ShapeName::Shroud));
    assert_eq!(
        shapes("choir_of_the_unburied"),
        [fx_data::ShapeName::Clutch]
    );
    // The hands and the slow hold the feet.
    for id in ["clutching_dead", "gravemire", "weight_of_years"] {
        assert!(aura(id).iter().any(|e| e.at == fx_data::At::Feet), "{id}");
    }
    assert!(shapes("clutching_dead").contains(&fx_data::ShapeName::Grasp));
    assert!(fx("clutching_dead").aura.unwrap().still);
    let clay = fx("weight_of_years").skin.unwrap();
    assert!(clay.regions.iter().any(|r| r == "legs") && !clay.regions.iter().any(|r| r == "chest"));
    // The stun and the brand come from no flight.
    for id in ["clutching_dead", "hollow_brand"] {
        assert!(look(id).parts.projectile.is_none(), "{id}");
    }
    // Hollow Brand flares small when a claw starts it over.
    let brand = look("hollow_brand").parts.impact.unwrap();
    assert!(brand.periodic > 0.0 && brand.periodic < 0.5);
    // The ground areas say most in their warning, end by themselves, and
    // Gravemire opens as it begins to hold.
    for id in ["gravemire", "carrion_bloom"] {
        let ground = fx(id).ground.unwrap();
        assert!(ground.phases[1] > ground.phases[2], "{id}");
        assert!(fx(id).ground_end.is_some(), "{id}");
    }
    assert!(fx("gravemire").ground_open.is_some());
    // Its floor is one field as wide as its area, not a scatter of pits.
    let field = of(&fx("gravemire").ground.unwrap().emit)
        .into_iter()
        .find(|e| e.mesh == Some(fx_data::ShapeName::Mire))
        .unwrap();
    assert!(field.fit && field.size == [1.0]);
    // The self defences are bone standing off the body: staves shut round
    // the phylactery, unmoving, and ribs and plates worn as a mantle, which
    // draws a trail for the Ghouls it eats. None paints the skin: a skin
    // draws every part of its bearer twice (ADR 0226, what it costs).
    for (id, shape) in [
        ("sealed_phylactery", fx_data::ShapeName::Casket),
        ("ossuary_mantle", fx_data::ShapeName::Mantle),
        ("grave_wardens", fx_data::ShapeName::Ribs),
        ("gravetide", fx_data::ShapeName::Crown),
    ] {
        assert!(shapes(id).contains(&shape), "{id}");
        assert!(fx(id).skin.is_none(), "{id}");
    }
    assert!(fx("sealed_phylactery").aura.unwrap().still);
    assert!(look("ossuary_mantle").parts.trail.is_some());
    // The dash leaves ash along its way.
    assert!(look("ashen_flight").parts.trail.is_some());
}

/// The Necromancer's lasting marks are told apart (review 2026-12-14:
/// Soulwither read like the Nightblade's Hollow Rend, Choir of the
/// Unburied's fear like its Hiltfall stun). They are painted, not motes:
/// no two are the same matter on the same part of the body, and each says
/// when it ends.
#[test]
fn the_necromancers_marks_are_not_confused_with_another() {
    let class = CombatData::embedded().class("necromancer").unwrap();
    assert!(marks(class).is_empty(), "no mark is motes");
    let mut worn: Vec<(String, String)> = Vec::new();
    let mut lasting = 0;
    for ability in class.abilities.iter().filter(|a| !a.passive) {
        let look = fx(&ability.id);
        let Some(aura) = &look.aura else {
            continue;
        };
        lasting += 1;
        assert!(look.aura_end.is_some(), "{} ends", ability.id);
        let file = riftcaller::file();
        let mut meshes: Vec<String> = aura
            .emit
            .iter()
            .filter_map(|name| {
                let e = &file.emitters[name];
                e.mesh.map(|mesh| format!("{mesh:?} at {:?}", e.at))
            })
            .collect();
        meshes.sort();
        meshes.dedup();
        let skin = look.skin.as_ref().map(|skin| {
            let mut regions = skin.regions.clone();
            regions.sort();
            format!("{:?} {} {regions:?}", skin.pattern, skin.color)
        });
        assert!(
            skin.is_some() || !meshes.is_empty(),
            "{}: only dust in the air",
            ability.id
        );
        let mark = format!("{skin:?} {meshes:?}");
        for (theirs, other) in &worn {
            assert_ne!(other, &mark, "{} looks like {theirs}", ability.id);
        }
        worn.push((ability.id.clone(), mark));
    }
    assert!(lasting >= 12, "{lasting}");
}

/// The user, 2026-12-28: no new effect turns with the camera (ADR 0221).
#[test]
fn no_layer_of_the_necromancer_turns_with_the_eye() {
    none_turns("necromancer", &[]);
}

/// Gravemire roots, then slows, with one look: the dead hold the shins only
/// while the root does, and the clay stays on the feet for both.
#[test]
fn the_hands_of_gravemire_let_go_when_its_root_does() {
    let mire = spell("gravemire");
    let hand = emitter("nm-hold-0");
    let drawn = |effect: u8| {
        let mut practice = necromancers();
        let mut fighters = practice.arena.fighters().to_vec();
        let worn = arena_sim::auras::Aura {
            spell: mire,
            effect,
            caster: 0,
            remaining_ticks: 30,
            amount: 0,
        };
        fighters[1].auras = arena_sim::auras::Auras::from_list(&[worn]).unwrap();
        let layout = practice.arena.layout().clone();
        practice.arena = Arena::restore(layout, 2, fighters, None).unwrap();
        frame(&mut practice, 0.02, 1.0);
        practice.vfx.fx.drawn_emitters().any(|drawn| drawn == hand)
    };
    let effect = |roots: bool| {
        (0..8)
            .find(|e| {
                arena_sim::auras::aura_spec(mire, *e).is_some_and(|aura| {
                    matches!(aura.effect, arena_sim::auras::AuraEffect::Control(_)) == roots
                })
            })
            .unwrap()
    };
    assert!(drawn(effect(true)), "the root");
    assert!(!drawn(effect(false)), "the slow");
    let clay = fx("gravemire").skin.unwrap();
    assert!(clay.regions.iter().any(|r| r == "feet"), "clay for both");
}

/// Carrion Bloom's burst is the end of its area, and the area spends the
/// Ghoul it is on: that is an end, while a Ghoul killed first takes the
/// area with it and nothing bursts.
#[test]
fn a_ghoul_spent_by_its_own_area_bursts_and_a_killed_one_does_not() {
    let bloom = spell("carrion_bloom");
    let ends = |spent: bool| {
        let (arena, _) = with_ghouls();
        let ghoul = ghouls(&arena)[0];
        let mut practice = necromancers();
        let at = |practice: &mut Practice, tick: u64, change: &dyn Fn(&mut Vec<Combatant>)| {
            let mut fighters = practice.arena.fighters().to_vec();
            change(&mut fighters);
            let layout = practice.arena.layout().clone();
            practice.arena = Arena::restore(layout, tick, fighters, None).unwrap();
            frame(practice, 0.02, tick as f32 / 30.0);
        };
        practice.arena = arena;
        frame(&mut practice, 0.02, 0.0);
        at(&mut practice, 2, &|fighters| {
            let centre = fighters[ghoul].position;
            fighters[0].areas = vec![arena_sim::zones::GroundArea {
                spell: bloom,
                centre,
                aim: 0,
                stage: arena_sim::zones::Stage::Telegraph,
                remaining_ticks: 1,
                holders: 0,
                entered: 0,
                anchor: Some(ghoul),
            }];
        });
        if spent {
            let why = Despawn::Consumed;
            apply(
                &mut practice,
                vec![ArenaEvent::Despawned { actor: ghoul, why }],
            );
        }
        at(&mut practice, 3, &|fighters| {
            fighters[0].areas.clear();
            fighters[ghoul].health = 0;
        });
        practice.vfx.edges.playing()
    };
    assert_eq!(ends(true), [("ground_end", bloom)]);
    assert_eq!(ends(false), []);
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
    // Its body's look is on each standing Ghoul, and not on a hidden one.
    let worn = file_emitter_on_body(kind);
    let count = |practice: &mut Practice| {
        let mut drawn = Drawn(
            (0..arena.fighters().len())
                .map(|actor| Some(GlobalTransform::from_xyz(actor as f32, 0.0, 0.0)))
                .collect(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        );
        let mut out = Geometry::default();
        build(
            practice,
            registry(),
            &mut drawn,
            view(),
            (0.0, 0.0),
            &mut out,
        );
        let of_body = |drawn: &u16| *drawn == worn;
        practice.vfx.fx.drawn_emitters().filter(of_body).count()
    };
    let mut practice = necromancers();
    practice.arena = arena.clone();
    assert_eq!(count(&mut practice), 2);
    let mut practice = necromancers();
    practice.arena = arena.clone();
    practice.hidden = hidden;
    assert_eq!(count(&mut practice), 1);
}

/// The first thing of real shape a summon's body wears.
fn file_emitter_on_body(kind: SummonId) -> u16 {
    let look = &registry().unit(kind).unwrap().body.as_ref().unwrap().id;
    let file = riftcaller::file();
    let worn = file.fx[look].aura.as_ref().unwrap();
    let mesh = |name: &&String| file.emitters[*name].kind == fx_data::Kind::Mesh;
    emitter(worn.emit.iter().find(mesh).unwrap())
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
