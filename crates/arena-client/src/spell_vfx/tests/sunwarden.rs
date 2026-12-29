//! The Sunwarden's looks, swings and clips.
use arena_sim::arena::{Arena, ArenaEvent, Source};
use arena_sim::auras::Aura;
use arena_sim::classes::Class;
use arena_sim::data::CombatData;
use bevy::prelude::*;
use registry::{ClipName, EMBEDDED};

use crate::Practice;
use crate::spell_vfx::fx_data::{At, Emitter, Kind};
use crate::spell_vfx::tests::facing::none_turns;
use crate::spell_vfx::tests::{SHARED, applied, apply, frame, hit, not_brown, registry, spell};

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
        // Hammer and chain at an enemy play the strike; Radiant self arts and heals gesture;
        // the passives and the sprint play none.
        let parts = &look.parts;
        let at_enemy = ability.target_type == arena_sim::data::TargetType::Enemy;
        match id {
            "kindled_stride" | "sun_tithe" | "white_heat" => {
                assert_eq!(parts.clip, None, "{id}");
            }
            _ if ability.weapon => {
                assert_eq!(parts.clip, Some(ClipName::Attack), "{id}");
                // What it does shows on the one it lands on, or flies there
                // (ADR 0220): never an arc along the hammer's stroke.
                let shown = look.fx.as_ref().map_or(parts.projectile.is_some(), |fx| {
                    !fx.impact.is_empty() || fx.tows
                });
                assert!(shown && parts.swing.is_none(), "{id}");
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
    // Radiant arts are white heat and gold, molten ones ember.
    for id in ["kiln_flash", "scour", "burn_clean", "white_heat"] {
        assert_eq!(tint(id).0, "sand-8", "{id}");
    }
    assert!(tint("molten_vigil").0.starts_with("ember-"));
    // Molten Vigil: the molten glow about the hammer and arms, its tell.
    let vigil = look("molten_vigil").parts.aura.unwrap();
    assert!(vigil.motes >= 8 && (1.0..=1.4).contains(&vigil.height));
    // Kiln Flash swells through its cast and dazzles the eyes.
    let flash = look("kiln_flash").parts;
    assert!(flash.cast.unwrap().pulse_hz > 0.0);
    assert!(flash.aura.unwrap().height >= 1.6);
    // Slagskin burns the whole body to slag from the feet, black over fire,
    // with flames off it, and nothing else of the class does; it has an end
    // of its own.
    let burnt = look("slagskin");
    let slag = burnt.fx.as_ref().unwrap();
    let skin = slag.skin.unwrap();
    assert_eq!(skin.pattern, crate::spell_vfx::fx_data::SkinPattern::Slag);
    assert_eq!(skin.from, crate::spell_vfx::fx_data::SkinFrom::Feet);
    assert!(skin.color.max_element() < 0.05 && skin.edge.x > 4.0 * skin.edge.z);
    let flames = skin.flames.expect("flames off the body");
    assert!(flames.surge > 1.0, "it starts harder than it holds");
    assert!(!slag.aura_end.emit.is_empty());
    assert!(
        (0.4..=0.6).contains(&skin.spread),
        "covered by {}",
        skin.spread
    );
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

/// The new looks (ADR 0220), what each promises and where it shows it.
#[test]
fn the_sunwardens_hammer_and_chain_show_what_they_do_where_they_do_it() {
    let named = |list: &[u16]| -> Vec<Emitter> {
        list.iter()
            .map(|&at| registry().emitters()[usize::from(at)])
            .collect()
    };
    let fx = |id: &str| registry().look(spell(id)).fx.clone().expect("a new look");
    let chains = |list: &[u16]| -> Vec<Emitter> {
        let mut found = named(list);
        found.retain(|e| e.kind == Kind::Chain);
        found
    };
    // The chain is links, and the thrown ones run between the two bodies.
    for id in [
        "chain_haul",
        "chainvault",
        "rescue_chain",
        "chainbite",
        "shackle_wrap",
        "hobbling_chain",
    ] {
        let look = fx(id);
        assert!(look.tows && chains(&look.trail).len() == 1, "{id}");
        assert!(
            look.projectile.is_empty(),
            "{id}: one chain, not a shard too"
        );
    }
    // Three that move nobody are told apart by where they take hold: the
    // throat, and nothing stays; the weapon hand, and it is wound there; the
    // ankle, and the rest drags. What stays goes with an end of its own.
    for (id, to, stays) in [
        ("chainbite", At::Head, None),
        ("shackle_wrap", At::Palm, Some(At::Palm)),
        ("hobbling_chain", At::Feet, Some(At::Feet)),
    ] {
        let look = fx(id);
        assert_eq!(look.tows_to, to, "{id}");
        assert_eq!(look.aura.is_empty(), stays.is_none(), "{id}");
        assert_eq!(look.aura_end.emit.is_empty(), stays.is_none(), "{id}");
        assert!(
            named(&look.aura).iter().all(|e| Some(e.at) == stays),
            "{id}"
        );
    }
    // Chainsweep whips along the floor and catches the ankles.
    let sweep = registry()
        .look(spell("chainsweep"))
        .parts
        .projectile
        .unwrap();
    assert!(sweep.sweep.abs() >= 1.5 && sweep.max_flight_ms <= 300);
    assert!(!chains(&fx("chainsweep").projectile).is_empty());
    assert!(
        chains(&fx("chainsweep").impact)
            .iter()
            .any(|e| e.at == At::Feet && e.arc != 0.0)
    );
    // The root and the stun hold the feet, for as long as they last, and
    // let go with an end of their own; the stun holds the whole body still.
    for id in ["chain_haul", "anvilfall"] {
        let look = fx(id);
        assert!(!look.aura.is_empty(), "{id}");
        assert!(
            named(&look.aura).iter().all(|e| e.at == At::Feet),
            "{id} holds the feet"
        );
        assert!(!look.aura_end.emit.is_empty(), "{id}");
        assert_eq!(look.still, id == "anvilfall", "{id}");
    }
    // The armour's soft place, the slag and the guard lie on the body.
    for id in ["crucible_blow", "slagburn", "rescue_chain"] {
        let look = fx(id);
        assert!(
            named(&look.aura).iter().all(|e| e.at == At::Chest),
            "{id} is worn"
        );
        assert!(!look.aura_end.emit.is_empty(), "{id}");
    }
    assert_eq!(
        chains(&fx("rescue_chain").aura).len(),
        3,
        "crossed, and round"
    );
    // Slagburn flares at each pulse of the burn.
    let pulse = registry().look(spell("slagburn")).parts.impact.unwrap();
    assert!(pulse.periodic > 0.0);
    // Sundown goes down: it ends on the floor, and is the heaviest blow.
    let sundown = fx("sundown");
    assert!(
        named(&sundown.impact)
            .iter()
            .any(|e| e.at == At::Feet && e.delay > 0.2)
    );
    for id in ["anvil_blow", "searbrand", "crucible_blow", "chainsweep"] {
        assert!(sundown.impact_shake > fx(id).impact_shake, "{id}");
        assert!(sundown.hit_pause > fx(id).hit_pause, "{id}");
    }
}

/// Whether the thrown chain of `id` was drawn this frame.
fn chain_drawn(practice: &Practice, id: &str) -> bool {
    let trail = &registry().look(spell(id)).fx.as_ref().unwrap().trail;
    practice
        .vfx
        .fx
        .drawn_emitters()
        .any(|at| trail.contains(&at) && registry().emitters()[usize::from(at)].kind == Kind::Chain)
}

#[test]
fn a_chain_runs_between_two_seen_bodies_once_and_never_from_a_hidden_one() {
    let thrown = |practice: &mut Practice, id: &str, from: usize, to: usize| {
        apply(
            practice,
            vec![ArenaEvent::CastCompleted {
                actor: from,
                spell: spell(id),
                target: Some(to),
            }],
        );
    };
    // Two units are drawn, so the rescued one stands second here too.
    for (id, to) in [
        ("chain_haul", 1),
        ("chainvault", 1),
        ("rescue_chain", 1),
        ("chainbite", 1),
        ("shackle_wrap", 1),
        ("hobbling_chain", 1),
    ] {
        let mut practice = sunwardens(2);
        thrown(&mut practice, id, 0, to);
        assert_eq!(practice.vfx.tows.len(), 1, "{id}");
        assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
        // Drawn whether or not the unit gives way (a post does not).
        frame(&mut practice, 0.1, 0.1);
        assert!(chain_drawn(&practice, id), "{id}");
        assert_eq!(practice.vfx.tows.len(), 1, "{id}");
        frame(&mut practice, 3.0, 0.1);
        assert!(practice.vfx.tows.is_empty(), "{id}: it ends");
        // A hidden end: no chain, or it would show where that one is.
        for hidden in [0, to] {
            let mut practice = sunwardens(2);
            practice.hidden = (0..4).map(|unit| unit == hidden).collect();
            thrown(&mut practice, id, 0, to);
            assert!(practice.vfx.tows.is_empty(), "{id}: {hidden} hidden");
        }
        // One that hides while it is out takes it along.
        let mut practice = sunwardens(2);
        thrown(&mut practice, id, 0, to);
        practice.hidden = (0..4).map(|unit| unit == to).collect();
        frame(&mut practice, 0.1, 0.1);
        assert!(practice.vfx.tows.is_empty(), "{id}: gone with its unit");
    }
    // No other chain of the class is a tow.
    let mut practice = sunwardens(2);
    thrown(&mut practice, "chainsweep", 0, 1);
    assert!(practice.vfx.tows.is_empty());
}

#[test]
fn a_sunwarden_swing_and_hammer_blow_land_on_the_body_and_ask_the_strike_clip() {
    // No arc beside it for a swing: its wake follows the hammer's head.
    let mut practice = sunwardens(1);
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    assert!(practice.vfx.swings.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
    // Anvilfall: one landing and one clip for its blow and its stun, and no
    // arc in the air.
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
    assert!(practice.vfx.swings.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
    // A chain throw is no shard in the air: it takes hold at once.
    let mut practice = sunwardens(1);
    apply(
        &mut practice,
        vec![hit(0, 1, Source::Spell(spell("hobbling_chain")))],
    );
    assert!(practice.vfx.projectiles.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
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

#[test]
fn no_layer_of_the_sunwarden_turns_with_the_eye() {
    none_turns("sunwarden", &[]);
}

/// What burns is burnt into the body (ADR 0221), each in its own shape: the
/// blows' marks cool, what an aura holds keeps its heat.
#[test]
fn the_sunwardens_burns_are_in_the_body_and_cool_or_hold_as_the_rules_do() {
    use crate::spell_vfx::fx_data::{ARMOR, HAIR, HELMET, SkinPattern, Stamp};
    let fx = |id: &str| registry().look(spell(id)).fx.clone().expect("a new look");
    for (id, stamp) in [
        ("anvil_blow", Stamp::Face),
        ("searbrand", Stamp::Sun),
        ("sundown", Stamp::Sink),
    ] {
        let mark = fx(id).mark.expect("a mark");
        let burn = mark.wound.unwrap();
        assert_eq!((mark.pattern, burn.stamp), (SkinPattern::Burn, stamp));
        assert_eq!(burn.keeps, 0.0, "{id} cools");
        // Every burn lies on armor; the light that sinks through the whole
        // body also passes what is on the head.
        let head = HELMET | HAIR;
        assert_ne!(mark.regions & ARMOR, 0, "{id}");
        assert_eq!(mark.regions & head, if id == "sundown" { head } else { 0 });
    }
    for (id, stamp) in [("crucible_blow", Stamp::Melt), ("slagburn", Stamp::Spatter)] {
        let skin = fx(id).skin.expect("a skin for as long as it lasts");
        let burn = skin.wound.unwrap();
        assert_eq!((skin.pattern, burn.stamp), (SkinPattern::Burn, stamp));
        assert_eq!(burn.keeps, 1.0, "{id} stays hot");
        assert_eq!(skin.regions & (ARMOR | HELMET), ARMOR, "{id}");
    }
}
