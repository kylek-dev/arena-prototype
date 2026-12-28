//! The Sunwarden's looks, swings and clips.
use arena_sim::arena::{Arena, ArenaEvent, Source};
use arena_sim::auras::Aura;
use arena_sim::classes::Class;
use arena_sim::data::CombatData;
use bevy::prelude::*;
use registry::{ClipName, EMBEDDED};

use crate::Practice;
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
