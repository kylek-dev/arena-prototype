//! The Necromancer's guide and data against its kit file
//! (`docs/classes/necromancer.md`).

use super::*;

const NECROMANCER_KIT: &str = include_str!("../../../../../docs/classes/necromancer.md");

/// The Necromancer's data holds every ability and passive of its kit file
/// by name and nothing else (Phase 3 step a), in the kit file's order, and
/// carries the user's decisions for it (2026-12-14) as shapes: every
/// ability a spell of the Shadow or Necromancy school; the curses Curse,
/// the crowd control and buffs Magic, Sealed Phylactery and Hollow Brand
/// undispellable; Clutching Dead's stun longer with a Ghoul near; Unleash
/// the Starved needing a Ghoul; the Ghoul a melee-reach unit whose cap
/// Gravetide raises; Soulwither's Souls on every second pulse, every pulse
/// under Gravetide; Rend the Ward's Soul for what it takes; the area
/// control caps 3. Its passive's ability (`passive = true`) is no kit-file
/// ability. Playable since its bots play the kit (step c), the guide
/// unchecked (step f). Names and shapes only, never numbers.
#[test]
fn the_necromancer_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Necromancer).unwrap();
    let (abilities, passives) = kit_file_names(NECROMANCER_KIT);
    assert_eq!(abilities.len(), 22, "{abilities:?}");
    assert!(abilities.contains(&"Break Free (shared)"));
    let own: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| !a.passive)
        .map(|a| a.name.as_str())
        .collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    assert_eq!(passives, ["Ledger of Souls", "The Hollow Host"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    let hidden: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| a.passive)
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(hidden, ["The Hollow Host"], "the Hollow Host's proc");
    assert_eq!(file.auto_attack.weapon, Weapon::None);
    assert_eq!(
        file.attack
            .as_ref()
            .and_then(|attack| attack.spell.as_deref()),
        Some("pallid_bolt")
    );
    assert!(file.emblem.is_some());
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    let ability = |id: &str| {
        file.abilities
            .iter()
            .find(|ability| ability.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    for ability in &file.abilities {
        assert_eq!(
            ability.icon_id.is_some(),
            !ability.passive,
            "{}",
            ability.id
        );
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        assert!(!ability.weapon, "{}", ability.id);
        assert!(
            ["Shadow", "Necromancy"].contains(&ability.school.as_str()),
            "{}: {}",
            ability.id,
            ability.school
        );
        if ability.passive {
            continue;
        }
        let wanted = match ability.id.as_str() {
            "soulwither" | "weight_of_years" | "unleash_the_starved" => DispelType::Curse,
            "clutching_dead"
            | "dread_visitation"
            | "choir_of_the_unburied"
            | "gravemire"
            | "gravetide"
            | "ossuary_mantle"
            | "funeral_march"
            | "grave_wardens" => DispelType::Magic,
            _ => DispelType::Undispellable,
        };
        for leaf in ability.leaves() {
            if leaf.lasts() {
                assert_eq!(
                    leaf.own_dispel().or(ability.dispel),
                    Some(wanted),
                    "{}",
                    ability.id
                );
            }
        }
    }
    // Clutching Dead: longer with a Ghoul within reach of the target.
    assert!(
        ability("clutching_dead")
            .effects
            .iter()
            .any(|effect| matches!(
                effect,
                EffectData::Conditional {
                    condition: ConditionData::SummonWithin { .. },
                    ..
                }
            ))
    );
    // Unleash the Starved needs a Ghoul; Ossuary Mantle and Carrion Bloom
    // spend them; Funeral March shares itself with them.
    let uses = |id: &str| {
        ability(id)
            .summons
            .clone()
            .unwrap_or_else(|| panic!("{id}"))
    };
    assert!(uses("unleash_the_starved").at_least >= 1);
    assert!(uses("ossuary_mantle").consume == 3);
    assert!(uses("funeral_march").share);
    // The Ghoul: melee reach, its cap raised by Gravetide.
    let ghoul = file.units.iter().find(|unit| unit.id == "ghoul").unwrap();
    assert!(
        ghoul
            .cap_raised_by
            .iter()
            .any(|raise| raise.ability == "gravetide")
    );
    // Ledger of Souls: Soulwither's every second pulse, every pulse under
    // Gravetide, and Rend the Ward's takes.
    let gains: Vec<&GainData> = file
        .passives
        .iter()
        .flat_map(|passive| &passive.effects)
        .filter_map(|effect| match effect {
            PassiveEffectData::ResourceGain { resource, gain } if resource == "Souls" => Some(gain),
            _ => None,
        })
        .collect();
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnDotTick
                && gain.every_pulse == Some(2)
                && gain.unless_aura.as_deref() == Some("gravetide"))
    );
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnDotTick
                && gain.every_pulse.is_none()
                && gain.while_aura.as_deref() == Some("gravetide"))
    );
    assert!(
        gains.iter().any(
            |gain| gain.trigger == GainTrigger::OnDispel && gain.abilities == ["rend_the_ward"]
        )
    );
    // Area control caps 3 (the leftover "two" fixed in the kit text).
    for id in ["choir_of_the_unburied", "gravemire"] {
        assert_eq!(ability(id).area.as_ref().unwrap().max_targets, 3, "{id}");
    }
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Necromancer) && data.is_offered(Class::Necromancer));
    assert!(file.guide.checked, "checked in step f");
}

/// The Necromancer's guide (Phase 3 step f, ADR 0124) says what its data
/// does: every Suffering and Soul gain, the decay, the Ghouls Reaper's
/// Crescent and Gravetide raise and what they cost, the cap Gravetide
/// raises, the Ghouls Ossuary Mantle eats and Grave Wardens sends, the
/// stun Clutching Dead lengthens, Stitch the Vessel's Souls and the
/// windows the counterplay names. A retune that leaves one of its typed
/// numbers stale fails here.
#[test]
fn the_necromancer_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Necromancer).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    // An ability's own Suffering (its `GainResource`).
    let gain = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::GainResource {
                    resource, amount, ..
                } if resource == "Suffering" => Some(*amount),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id}: Suffering"))
    };
    // The passives' gain rules.
    let rules: Vec<(&str, &GainData)> = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .filter_map(|e| match e {
            PassiveEffectData::ResourceGain { resource, gain } => Some((resource.as_str(), gain)),
            _ => None,
        })
        .collect();
    let rule = |resource: &str, trigger: GainTrigger| {
        rules
            .iter()
            .find(|(r, g)| *r == resource && g.trigger == trigger && g.while_aura.is_none())
            .map(|(_, g)| *g)
            .unwrap_or_else(|| panic!("{resource} {trigger:?}"))
    };
    let claw = rule("Suffering", GainTrigger::OnPetHit).amount;
    let killed = rule("Suffering", GainTrigger::OnPetDeath).amount;
    let pulse = rule("Souls", GainTrigger::OnDotTick);
    assert_eq!(pulse.abilities, ["soulwither"]);
    let rend = rule("Souls", GainTrigger::OnDispel);
    assert_eq!(rend.abilities, ["rend_the_ward"]);
    let resource = |id: &str| class.resources.iter().find(|r| r.id == id).unwrap();
    let (suffering, souls) = (resource("Suffering"), resource("Souls"));
    let decay = suffering.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::OutOfCombat);
    for phrase in [
        format!("Suffering 0–{}", suffering.max),
        format!("Pallid Bolt +{}", gain("pallid_bolt")),
        format!("Soulwither +{}", gain("soulwither")),
        format!("Ghoul claw +{claw}"),
        format!("Ghoul killed +{killed}"),
        format!("Carrion Bloom +{} a hit", gain("carrion_bloom")),
        format!("out of combat −{} a second", decay.amount),
        format!("Souls 0–{}, {} at the start", souls.max, souls.start),
        format!(
            "every {}nd Soulwither pulse +{}",
            pulse.every_pulse.unwrap(),
            pulse.amount
        ),
        format!("Rend the Ward +{}", rend.amount),
    ] {
        assert!(
            guide.resource.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.resource
        );
    }
    assert_eq!(pulse.every_pulse, Some(2), "the guide's \"2nd\"");
    // Reaper's Crescent: at least two Ghouls, at most its area's cap, a
    // Soul each.
    let crescent = ability("reapers_crescent");
    let (least, cost) = crescent
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Summon {
                min_total,
                cost: Some(cost),
                ..
            } => Some((*min_total, cost.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(cost.resource, "Souls");
    let most = crescent.area.as_ref().unwrap().max_targets;
    assert!(
        guide.opener.contains(&format!(
            "for {least} or {most} Ghouls ({} Soul each)",
            cost.amount
        )),
        "{:?}",
        guide.opener
    );
    // Gravetide: the Ghouls it raises, the cap it lifts, every 2 minutes;
    // Clutching Dead's stun beside a Ghoul.
    let gravetide = ability("gravetide");
    let raised = gravetide
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Summon { count, .. } => Some(*count),
            _ => None,
        })
        .unwrap();
    let ghoul = class.units.iter().find(|u| u.id == "ghoul").unwrap();
    let lift: u32 = ghoul
        .cap_raised_by
        .iter()
        .filter(|raise| raise.ability == "gravetide")
        .map(|raise| raise.add)
        .sum();
    assert_eq!(gravetide.cooldown_ms, 120_000, "the guide says 2 minutes");
    let held = ability("clutching_dead")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Conditional {
                condition: ConditionData::SummonWithin { .. },
                then,
                ..
            } => then.iter().find_map(|e| match e {
                EffectData::ApplyCC { duration_ms, .. } => Some(*duration_ms),
                _ => None,
            }),
            _ => None,
        })
        .unwrap();
    let seconds = |ms: u32| format!("{}", f64::from(ms) / 1_000.0);
    for phrase in [
        "Every 2 minutes".to_owned(),
        format!("Gravetide (+{raised} Ghouls, up to {})", ghoul.cap + lift),
        format!("Clutching Dead ({} s beside a Ghoul)", seconds(held)),
    ] {
        assert!(
            guide.burst.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.burst
        );
    }
    // The defensive trade: the Ghouls Mantle eats and Wardens sends, and
    // the Choir's cap.
    let eaten = ability("ossuary_mantle").summons.as_ref().unwrap().consume;
    let wardens = ability("grave_wardens")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::CommandSummons { max, .. } => *max,
            _ => None,
        })
        .unwrap();
    assert_eq!(
        ability("choir_of_the_unburied")
            .area
            .as_ref()
            .unwrap()
            .max_targets,
        3,
        "the guide says up to three"
    );
    for phrase in [
        format!("eats up to {eaten} Ghouls"),
        format!("sends {wardens} Ghouls"),
        "fears up to three melee".to_owned(),
    ] {
        assert!(
            guide.defensive.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.defensive
        );
    }
    // The reset: Stitch the Vessel's Souls.
    let stitch = ability("stitch_the_vessel");
    assert_eq!(stitch.resource, "Souls");
    assert!(
        guide.reset.contains(&format!(
            "Stitch the Vessel with {} Souls",
            stitch.resource_cost
        )),
        "{:?}",
        guide.reset
    );
    // The counterplay: Gravetide's crown and the Crescent's cooldown, and
    // Stitch's school.
    let crown = gravetide
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::DamageDone { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    assert_eq!(stitch.school, "Necromancy");
    for phrase in [
        format!("break sight for {} s", crown / 1_000),
        format!(
            "in the {} s after Reaper's Crescent",
            crescent.cooldown_ms / 1_000
        ),
        "lock out Necromancy".to_owned(),
    ] {
        assert!(
            guide
                .counterplay
                .iter()
                .any(|point| point.contains(&phrase)),
            "{phrase:?} in {:?}",
            guide.counterplay
        );
    }
}
