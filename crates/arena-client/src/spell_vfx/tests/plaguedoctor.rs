//! The PlagueDoctor's looks, its strains and clips.
use arena_sim::arena::{Arena, ArenaEvent, Position};
use arena_sim::classes::Class;
use arena_sim::data::CombatData;
use arena_sim::spells::SpellId;
use bevy::prelude::*;
use registry::{ClipName, EMBEDDED};

use crate::spell_vfx::effects::{Impact, Of};
use crate::spell_vfx::registry::Registry;
use crate::spell_vfx::tests::{
    SHARED, apply, cast, marks_apart, motes_drawn, not_brown, registry, spell,
};
use crate::{Practice, world};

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
