//! The Necromancer's looks and clips, and those made for spells and Ghouls
//! it has no more since its redesign (ADR 0231), which the melee fixture
//! wears: they are kept to be used again.
use arena_sim::arena::{Arena, ArenaEvent, AuraRemoval, Combatant, Despawn, Position, Source};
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
use crate::spell_vfx::tests::riftcaller::{self, emitters_of, fx};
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

/// The look `id` of the visuals data, whether or not a spell names it.
fn kept(id: &str) -> fx_data::FxLook {
    riftcaller::file().fx[id].clone()
}

/// A melee fixture and a Necromancer 3 m apart, the first having raised two
/// Test Ghouls at its side, and the events that raised them.
fn with_ghouls() -> (Arena, Vec<ArenaEvent>) {
    let seats = [Class::TestMelee, NECROMANCER];
    let seated = Arena::seated(arena_map::colosseum().layout, &seats).unwrap();
    let mut fighters = seated.fighters().to_vec();
    fighters[0].position = Position { x: 0, z: 0 };
    fighters[1].position = Position { x: 0, z: -3_000 };
    let layout = seated.layout().clone();
    let mut arena = Arena::restore(layout, 0, fighters, None).unwrap();
    arena.set_auto_attacks(false);
    let raise = arena_sim::arena::ArenaCommand::Cast {
        actor: 0,
        spell: spell("test_raise"),
        target: None,
    };
    let mut events = arena.step(&[raise]);
    while !arena.fighters()[0].cooldowns.iter().all(|&left| left == 0) {
        arena.step(&[]);
    }
    events.extend(arena.step(&[raise]));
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
        .filter(|other| other.id != class.id && !other.fixture)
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
        // dash plays none (the run plays from the movement), nor
        // does the phylactery: it is off the global cooldown, in the midst of
        // another cast.
        let clip = look.parts.clip;
        match id {
            "reap" => assert_eq!(clip, Some(ClipName::Attack), "{id}"),
            "ashen_flight" | "sealed_phylactery" => {
                assert_eq!(clip, None, "{id}")
            }
            _ => assert_eq!(clip, Some(ClipName::Cast), "{id}"),
        }
    }
    assert_eq!(seen.len(), 18);
    // Its counter, proc and buff name no look: they draw nothing.
    for id in ["dirge", "restless_souls", "restless_soul"] {
        assert!(registry().look(spell(id)).fallback, "{id}");
        assert!(unnamed_passive(registry(), spell(id)), "{id}");
    }
    // It holds its weapon and never swings it: a caster.
    assert!(registry().swing(NECROMANCER).is_none());
    let held = registry().weapon(NECROMANCER);
    assert_eq!(held, Some("weapons/necromancer-scythe.glb"));
    // The Ghoul's own looks, in palette colours, its claw a strike.
    let kind = SummonId::named("test_ghoul").unwrap();
    let ghoul = registry().unit(kind).unwrap();
    let claw = ghoul.swing.as_ref().unwrap();
    assert!(claw.fx.is_some() && claw.parts.impact.is_some());
    assert_eq!(claw.parts.clip, Some(ClipName::Attack));
    assert!(ghoul.rise.as_ref().unwrap().parts.impact.is_some());
    assert!(ghoul.body.as_ref().unwrap().parts.aura.is_some());
    for id in ["ghoul-claw", "ghoul-rise", "ghoul-shed"] {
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
    // From here on by look, not by spell: the kept ones too.
    let aura = |id: &str| of(&kept(id).aura.unwrap().emit);
    let impact = |id: &str| of(&kept(id).impact.unwrap().emit);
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
    // nothing of slime green, ink violet or blood (the ward's own pieces,
    // the candle flames and the light of Coldstare's eye apart).
    for ability in class.abilities.iter().filter(|a| !a.passive) {
        let id = ability.id.as_str();
        for name in emitters_of(&fx(id)) {
            let e = &file.emitters[&name];
            for colour in e.color.iter().chain([&e.hot]) {
                let grave = ["obsidian-", "sand-", "white", "core"]
                    .iter()
                    .any(|family| colour.starts_with(family));
                // The candles of Sealed Phylactery burn, and Coldstare's eye
                // is ice blue.
                let flame = id == "sealed_phylactery" && colour.starts_with("gold-")
                    || id == "coldstare" && colour.starts_with("sky-");
                assert!(
                    (grave || flame) && not_brown(colour) || id == "rend_the_ward",
                    "{id}: {name}: {colour}"
                );
            }
        }
    }
    // Rend the Ward shows the pale gold of the ward it tears, shattering.
    assert_eq!(tint("rend_the_ward").0, "gold-6");
    assert!(bits("rend-the-ward") >= 14);
    // The bolts told apart: Requiem Spike is the heavy one, a nail with
    // cloth behind it; Pallid Bolt is small and has none. Hush of the Grave
    // flies no more: its hand is at the mouth at once.
    let (bolt, spike) = (
        look("pallid_bolt").parts.projectile.unwrap(),
        look("requiem_spike").parts.projectile.unwrap(),
    );
    assert!(bolt.speed > spike.speed);
    let largest = |id: &str| {
        of(&kept(id).projectile.unwrap().emit)
            .iter()
            .flat_map(|e| e.size.clone())
            .fold(0.0_f32, f32::max)
    };
    assert!(largest("requiem-spike") > 1.2 * largest("pallid-bolt"));
    assert!(bits("requiem-spike") > 2 * bits("pallid-bolt"));
    assert!(kept("hush-of-the-grave").projectile.is_none());
    let caught = kept("hush-of-the-grave").impact.unwrap().more.unwrap();
    assert_eq!(caught.when, fx_data::When::Interrupted);
    // Soulwither shows each pulse.
    assert!(look("soulwither").parts.impact.unwrap().periodic > 0.0);
    // The scythe opens the floor ahead of the Necromancer only; the wail
    // goes out all round.
    let swing = |id: &str| of(&kept(id).swing.unwrap().emit);
    let ahead = |e: &fx_data::EmitterFile| e.direction == fx_data::Direction::Forward;
    assert!(swing("reapers-crescent").iter().any(ahead));
    assert!(!swing("choir-of-the-unburied").iter().any(ahead));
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
    assert!(shapes("dread-visitation").contains(&fx_data::ShapeName::Shroud));
    assert_eq!(
        shapes("choir-of-the-unburied"),
        [fx_data::ShapeName::Clutch]
    );
    // The hands and the slow hold the feet.
    for id in ["clutching-dead", "gravemire", "weight-of-years"] {
        assert!(aura(id).iter().any(|e| e.at == fx_data::At::Feet), "{id}");
    }
    assert!(shapes("clutching-dead").contains(&fx_data::ShapeName::Grasp));
    assert!(kept("clutching-dead").aura.unwrap().still);
    let clay = kept("weight-of-years").skin.unwrap();
    assert!(clay.regions.iter().any(|r| r == "legs") && !clay.regions.iter().any(|r| r == "chest"));
    // The stun and the brand come from no flight.
    for id in ["clutching-dead", "hollow-brand"] {
        assert!(kept(id).projectile.is_none(), "{id}");
    }
    // Hollow Brand flares small when a claw starts it over.
    let brand = kept("hollow-brand").impact.unwrap();
    assert!(brand.periodic > 0.0 && brand.periodic < 0.5);
    // The ground areas say most in their warning, end by themselves, and
    // Gravemire opens as it begins to hold.
    for id in ["gravemire", "carrion-bloom"] {
        let ground = kept(id).ground.unwrap();
        assert!(ground.phases[1] > ground.phases[2], "{id}");
        assert!(kept(id).ground_end.is_some(), "{id}");
    }
    assert!(kept("gravemire").ground_open.is_some());
    // Its floor is one field as wide as its area, not a scatter of pits.
    let field = of(&kept("gravemire").ground.unwrap().emit)
        .into_iter()
        .find(|e| e.mesh == Some(fx_data::ShapeName::Mire))
        .unwrap();
    assert!(field.fit && field.size == [1.0]);
    // The looks kept from before the redesign are bone standing off the body.
    for (id, shape) in [
        ("ossuary-mantle", fx_data::ShapeName::Mantle),
        ("grave-wardens", fx_data::ShapeName::Ribs),
        ("gravetide", fx_data::ShapeName::Crown),
    ] {
        assert!(shapes(id).contains(&shape), "{id}");
    }
    assert!(kept("ossuary-mantle").trail.is_some());
    // Its caster goes on casting inside the seal.
    assert!(!kept("sealed-phylactery").aura.unwrap().still);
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
    assert!(lasting >= 9, "{lasting}");
}

/// The user, 2027-01-01: no big bones on or around a body. Only the nail of
/// Requiem Spike, the splinter of Pallid Bolt and the dead hands stay, all
/// three approved.
#[test]
fn no_spell_of_the_necromancer_shows_big_bones() {
    use fx_data::ShapeName::{Bone, Casket, Mantle, Ribs};
    let class = CombatData::embedded().class("necromancer").unwrap();
    let file = riftcaller::file();
    for ability in class.abilities.iter().filter(|a| !a.passive) {
        for name in emitters_of(&fx(&ability.id)) {
            let e = &file.emitters[&name];
            let bone = matches!(e.mesh, Some(Bone | Casket | Mantle | Ribs));
            let size = e.size.iter().copied().fold(0.0, f32::max);
            assert!(!bone || size <= 0.3, "{}: {name} {size}", ability.id);
        }
    }
}

/// The user, 2027-01-01: no stance changes how the Necromancer looks. The
/// one taken stands over the head as a solid emblem for a moment, and the
/// two are two pictures, each with light of its own colour about it.
#[test]
fn a_stance_is_an_emblem_over_the_head_and_never_worn() {
    use fx_data::ShapeName::{EmblemEye, EmblemShield};
    let file = riftcaller::file();
    let (cold, bone) = (fx("coldstare"), kept("boneplate"));
    assert_eq!(cold.off.as_deref(), Some("boneplate"));
    for (look, shape, light) in [(&cold, EmblemEye, "sky-"), (&bone, EmblemShield, "gold-")] {
        assert!(look.aura.is_none() && look.skin.is_none() && look.aura_end.is_none());
        let impact = look.impact.as_ref().unwrap();
        assert!(impact.duration_ms <= 1_400);
        let of = |name: &String| &file.emitters[name];
        assert!(impact.emit.iter().all(|e| of(e).at == fx_data::At::Head));
        let meshes: Vec<_> = (impact.emit.iter().map(of))
            .filter(|e| e.paint == fx_data::Paint::Picture)
            .collect();
        assert!(!meshes.is_empty());
        for e in meshes {
            assert_eq!(e.mesh, Some(shape));
        }
        let lit = (impact.emit.iter().map(of)).find(|e| e.kind == fx_data::Kind::Light);
        assert!(lit.unwrap().color.iter().all(|c| c.starts_with(light)));
    }
}

/// What `events` show of a stance on `actor` in `practice`: the bursts
/// drawn and the clip asked.
fn emblems(practice: &mut Practice, events: Vec<ArenaEvent>) -> Vec<(usize, Of)> {
    practice.vfx.impacts.clear();
    apply(practice, events);
    let burst = |impact: &Impact| (impact.unit, impact.of);
    practice.vfx.impacts.iter().map(burst).collect()
}

/// `actor`'s Coldstare taken off for `reason`.
fn bared(actor: usize, reason: AuraRemoval) -> ArenaEvent {
    ArenaEvent::AuraRemoved {
        actor,
        target: actor,
        spell: spell("coldstare"),
        effect: 0,
        reason,
    }
}

/// The same spell swaps both ways: the look is that of the stance taken,
/// on anyone the viewer sees. Casts of the rules, not made-up events.
#[test]
fn a_swap_shows_the_stance_it_takes_each_way() {
    let cold = spell("coldstare");
    for actor in [0, 1] {
        let mut practice = necromancers();
        let swap = arena_sim::arena::ArenaCommand::Cast {
            actor,
            spell: cold,
            target: None,
        };
        for of in [Of::Spell(cold), Of::Off(cold)] {
            let events = practice.arena.step(&[swap]);
            assert_eq!(emblems(&mut practice, events), [(actor, of)]);
            for _ in 0..6 * arena_sim::TICKS_PER_SECOND {
                practice.arena.step(&[]);
            }
        }
    }
    assert_eq!(registry().look_of(Of::Off(cold)).unwrap().id, "boneplate");
}

/// No stance is taken by a death, a round's start or a buff that ends some
/// other way, and a hidden Necromancer's swap stays hidden.
#[test]
fn only_a_swap_the_viewer_sees_shows_an_emblem() {
    let mut practice = necromancers();
    for reason in [
        AuraRemoval::Expired,
        AuraRemoval::Cancelled,
        AuraRemoval::Replaced,
    ] {
        assert!(emblems(&mut practice, vec![bared(1, reason)]).is_empty());
    }
    let cleared = ArenaEvent::AuraCleared {
        actor: 1,
        target: 1,
        spell: spell("coldstare"),
        effect: 0,
        remaining_ticks: 1,
        concealed_from: 0,
    };
    assert!(emblems(&mut practice, vec![cleared]).is_empty());
    practice.hidden = vec![false, true];
    let swapped = bared(1, AuraRemoval::Consumed);
    assert!(emblems(&mut practice, vec![swapped]).is_empty());
    let taken = applied(1, 1, spell("coldstare"));
    assert!(emblems(&mut practice, vec![taken]).is_empty());
}

/// The arm goes up for a swap, but never out of another cast.
#[test]
fn a_swap_leaves_another_casts_gesture_alone() {
    let cold = spell("coldstare");
    let clip = |practice: &Practice| practice.vfx.gesture(0).map(|asked| asked.clip);
    let mut idle = necromancers();
    apply(&mut idle, vec![applied(0, 0, cold)]);
    assert_eq!(clip(&idle), Some(ClipName::Cast));

    // In the middle of Pallid Bolt's cast.
    let mut casting = necromancers();
    let mut fighters = casting.arena.fighters().to_vec();
    fighters[0].position = Position { x: 0, z: 0 };
    fighters[1].position = Position { x: 0, z: -8_000 };
    let layout = casting.arena.layout().clone();
    casting.arena = Arena::restore(layout, 0, fighters, None).unwrap();
    let bolt = arena_sim::arena::ArenaCommand::Cast {
        actor: 0,
        spell: spell("pallid_bolt"),
        target: Some(1),
    };
    let begun = casting.arena.step(&[bolt]);
    assert!(casting.arena.fighters()[0].active_cast.is_some());
    apply(&mut casting, begun);
    let before = casting.vfx.gesture(0);
    let shown = emblems(&mut casting, vec![applied(0, 0, cold)]);
    assert_eq!(shown, [(0, Of::Spell(cold))], "the emblem still shows");
    assert_eq!(casting.vfx.gesture(0), before);

    // Just after another spell's gesture.
    let mut after = necromancers();
    apply(&mut after, vec![applied(0, 1, spell("knell"))]);
    let before = after.vfx.gesture(0);
    assert!(before.is_some());
    apply(&mut after, vec![applied(0, 0, cold)]);
    assert_eq!(after.vfx.gesture(0), before);
}

/// Marrow Shard's second hit, Soulwither's own pulse, is seen as the splinter
/// lands and bursts, and only when there was one: the pulse draws nothing of
/// its own before that, and one due by itself the same tick still does.
#[test]
fn marrow_shard_shows_its_second_hit_only_when_soulwither_answers() {
    let (shard, wither) = (spell("marrow_shard"), spell("soulwither"));
    let more = registry().look(shard).fx.as_ref().unwrap().more_when;
    assert_eq!(more, Some(fx_data::When::Echoed));
    let blow = hit(0, 1, Source::Spell(shard));
    let pulse = hit(0, 1, Source::Periodic(wither));
    for (events, echoed, pulses) in [
        (vec![blow], false, 0),
        (vec![blow, pulse], true, 0),
        (vec![blow, pulse, pulse], true, 1),
        (vec![pulse, blow], false, 1),
    ] {
        let mut practice = necromancers();
        apply(&mut practice, events);
        assert_eq!(practice.vfx.projectiles.len(), 1);
        let impacts = &practice.vfx.impacts;
        assert_eq!(impacts.len(), pulses);
        assert!(impacts.iter().all(|impact| impact.of == Of::Spell(wither)));
        // It lands.
        for _ in 0..12 {
            frame(&mut practice, 0.05, 0.0);
        }
        let landed = practice
            .vfx
            .impacts
            .iter()
            .find(|i| i.of == Of::Spell(shard));
        assert_eq!(landed.unwrap().found.has(fx_data::When::Echoed), echoed);
    }
}

/// Knell tolls only as its time ends, not as it is laid, and its crust comes
/// on with the damage its caster deals.
#[test]
fn knell_tolls_at_its_end_and_not_as_it_is_laid() {
    let knell = spell("knell");
    let look = fx("knell");
    assert!(look.skin.unwrap().charge.is_some());
    assert_eq!(
        look.impact.unwrap().more.unwrap().when,
        fx_data::When::Tolled
    );
    for (event, tolled) in [
        (applied(0, 1, knell), false),
        (hit(0, 1, Source::Periodic(knell)), true),
    ] {
        let mut practice = necromancers();
        apply(&mut practice, vec![event]);
        assert_eq!(practice.vfx.impacts.len(), 1);
        let found = practice.vfx.impacts[0].found;
        assert_eq!(found.has(fx_data::When::Tolled), tolled);
    }
}

/// Sealed Phylactery stands candles on both shoulders while it holds, with
/// no number of seconds in its look: they burn by the aura's own time.
#[test]
fn sealed_phylactery_is_candles_on_both_shoulders() {
    let file = riftcaller::file();
    let look = fx("sealed_phylactery");
    let candles = look.candles.as_ref().unwrap();
    assert!(look.skin.is_none());
    assert_eq!((candles.left.len(), candles.right.len()), (3, 3));
    let at = |list: &[String], at: fx_data::At| list.iter().any(|e| file.emitters[e].at == at);
    for list in [&look.aura.unwrap().emit, &look.aura_end.unwrap().emit] {
        assert!(at(list, fx_data::At::Candle) && at(list, fx_data::At::Wick));
    }
}

/// An `off` that is no look, and candles too far off the shoulder, are
/// refused by name.
#[test]
fn bad_stance_and_candle_entries_are_refused() {
    let refused = |from: &str, to: &str, words: &[&str]| {
        assert_eq!(EMBEDDED.matches(from).count(), 1, "{from}");
        let text = EMBEDDED.replacen(from, to, 1);
        let errors = registry::Registry::parse(&text, CombatData::embedded()).unwrap_err();
        let named = |e: &String| words.iter().all(|word| e.contains(word));
        assert!(errors.iter().any(named), "{words:?}: {errors:#?}");
    };
    refused(
        "off = \"boneplate\"",
        "off = \"bonepl\"",
        &["bonepl", "off"],
    );
    refused("[[-0.03, -0.03, 0.27", "[[-0.6, -0.03, 0.27", &["candles"]);
}

/// The Ghoul of Unleash the Starved does the hurting: nothing strikes the
/// target at the cast, every pulse bites, and a spent Soul bites harder.
#[test]
fn the_ghoul_bites_with_each_pulse_and_each_spent_soul() {
    let starved = spell("unleash_the_starved");
    let kind = SummonId::named("test_ghoul").unwrap();
    assert_eq!(registry().look(starved).brings, Some(kind));
    assert!(registry().brought_by(NECROMANCER).any(|of| of == kind));
    let mut practice = necromancers();
    apply(&mut practice, vec![applied(0, 1, starved)]);
    assert!(practice.vfx.impacts.is_empty() && practice.vfx.bites.is_empty());
    assert_eq!(practice.vfx.flashes.len(), 1);
    apply(
        &mut practice,
        vec![
            hit(0, 1, Source::Periodic(starved)),
            hit(0, 1, Source::Spell(starved)),
        ],
    );
    assert_eq!(practice.vfx.bites, [(0, 1, starved); 2]);
    let scales: Vec<f32> = practice.vfx.impacts.iter().map(|i| i.scale).collect();
    assert_eq!(scales.len(), 2);
    assert!(scales[0] > 0.0 && scales[0] < scales[1]);
}

/// The user, 2026-12-28: no new effect turns with the camera (ADR 0221).
#[test]
fn no_layer_of_the_necromancer_turns_with_the_eye() {
    none_turns("necromancer", &[]);
}

/// Carrion Bloom's burst is the end of its area, and the area spends the
/// Ghoul it is on: that is an end, while a Ghoul killed first takes the
/// area with it and nothing bursts.
#[test]
fn a_ghoul_spent_by_its_own_area_bursts_and_a_killed_one_does_not() {
    let bloom = spell("test_bloom");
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
fn ghouls_rise_and_shed_soil_only_where_seen() {
    let (arena, events) = with_ghouls();
    let risen = ghouls(&arena);
    assert_eq!(risen.len(), 2, "two raised");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, ArenaEvent::Summoned { .. }))
    );
    let kind = SummonId::named("test_ghoul").unwrap();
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
    // Soil drops off each standing Ghoul, and off no hidden one.
    let shed_by = |hidden: Vec<bool>| {
        let mut practice = necromancers();
        practice.arena = arena.clone();
        practice.hidden = hidden;
        for frame in 0..60 {
            let mut drawn = Drawn(
                (0..arena.fighters().len())
                    .map(|actor| Some(GlobalTransform::from_xyz(actor as f32, 0.0, 0.0)))
                    .collect(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            );
            let time = (1.0 / 30.0, frame as f32 / 30.0);
            let mut out = Geometry::default();
            build(
                &mut practice,
                registry(),
                &mut drawn,
                view(),
                time,
                &mut out,
            );
        }
        risen
            .iter()
            .map(|&ghoul| {
                let all = practice.vfx.fx.particle_count();
                practice.vfx.fx.forget(ghoul);
                all > practice.vfx.fx.particle_count()
            })
            .collect::<Vec<bool>>()
    };
    assert_eq!(shed_by(Vec::new()), [true, true]);
    assert_eq!(shed_by(hidden), [false, true]);
}

#[test]
fn a_ghoul_claws_in_its_own_look_and_its_brand_refresh_draws_no_cast() {
    let (arena, _) = with_ghouls();
    let ghoul = ghouls(&arena)[0];
    let kind = SummonId::named("test_ghoul").unwrap();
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
    // A claw that starts its owner's brand over (as Hollow Brand's did; Knell
    // wears its look): no flash, flight or gesture on the owner; the brand
    // flares on its bearer at its small `periodic` scale.
    let brand = spell("knell");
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
        spell: spell("test_ossuary"),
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
    let mantle = spell("test_ossuary");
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
