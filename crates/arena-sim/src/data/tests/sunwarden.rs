//! The Sunwarden's guide and data against its kit file
//! (`docs/classes/sunwarden.md`).

use super::*;

const SUNWARDEN_KIT: &str = include_str!("../../../../../docs/classes/sunwarden.md");

/// The Sunwarden's guide (ADR 0124, step f) against its data: every Zeal
/// gain its Resource line lists, the decay, the opener's Zeal, the burst's
/// thresholds and its counterplay's numbers, all typed, so a retune that
/// leaves one stale fails here. Burn Clean's tooltip names its categories
/// in words, checked too.
#[test]
fn the_sunwarden_guide_matches_its_data() {
    use crate::dispel::DispelType;
    use crate::spells::DamageCategory;
    let data = CombatData::embedded();
    let class = data.class_of(Class::Sunwarden).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    // A builder's own Zeal (its `GainResource`).
    let gain = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::GainResource {
                    resource, amount, ..
                } if resource == "Zeal" => Some(*amount),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id}: Zeal"))
    };
    // Chainsweep's two branches: on a snared target (`then`) and not.
    let (snared, plain) = ability("chainsweep")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Conditional {
                condition: ConditionData::TargetSlowedOrRooted,
                then,
                otherwise,
            } => {
                let zeal = |branch: &[EffectData]| {
                    branch.iter().find_map(|e| match e {
                        EffectData::GainResource { amount, .. } => Some(*amount),
                        _ => None,
                    })
                };
                Some((zeal(then).unwrap(), zeal(otherwise).unwrap()))
            }
            _ => None,
        })
        .unwrap();
    let zeal = class.resources.iter().find(|r| r.id == "Zeal").unwrap();
    let rule = |trigger: GainTrigger| {
        zeal.gains
            .iter()
            .find(|g| g.trigger == trigger)
            .unwrap_or_else(|| panic!("{trigger:?}"))
    };
    let swing = rule(GainTrigger::OnSwing).amount;
    let witness = rule(GainTrigger::OnAllyDamagedNearby);
    let slag = rule(GainTrigger::OnDamageTaken);
    assert_eq!(slag.while_aura.as_deref(), Some("slagskin"));
    let vigil = ability("molten_vigil")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ResourceRates { gain_percent, .. } => Some(*gain_percent),
            _ => None,
        })
        .unwrap();
    let decay = zeal.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::NoGain, "with no gain");
    for phrase in [
        format!("swings +{swing}"),
        format!("Anvil Blow +{}", gain("anvil_blow")),
        format!("Chainsweep +{plain} (+{snared} if snared)"),
        format!("Crucible Blow +{}", gain("crucible_blow")),
        format!("Chainvault +{}", gain("chainvault")),
        format!("Hobbling Chain +{}", gain("hobbling_chain")),
        format!(
            "+{} per {}% health a near ally loses",
            witness.amount,
            witness.every_percent.unwrap()
        ),
        format!("+{} a hit in Slagskin", slag.amount),
        format!("Vigil +{vigil}%"),
        format!(
            "Decays {} a second after {} s",
            decay.amount,
            decay.after_ms.unwrap() / 1_000
        ),
    ] {
        assert!(
            guide.resource.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.resource
        );
    }
    // The opener: Chainvault, Anvil Blow and Hobbling Chain reach a
    // Searbrand's Zeal.
    let searbrand = ability("searbrand").resource_cost;
    assert!(
        guide.opener.contains(&format!("reach {searbrand} Zeal")),
        "{:?}",
        guide.opener
    );
    assert!(gain("chainvault") + gain("anvil_blow") + gain("hobbling_chain") >= searbrand);
    // The burst: White Heat's Zeal and Sundown's window.
    let white_heat = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::Threshold {
                at_least, ability, ..
            } if ability == "white_heat" => Some(*at_least),
            _ => None,
        })
        .unwrap();
    let below = ability("sundown")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    // White Heat's tooltip reads its Zeal from the data.
    let tooltip = ability("white_heat").tooltip.as_deref().unwrap();
    assert!(tooltip.contains("At {threshold} or more"), "{tooltip:?}");
    for phrase in [
        format!("above {white_heat} for White Heat"),
        format!("Sundown below {below}%"),
    ] {
        assert!(
            guide.burst.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.burst
        );
    }
    // Kiln Flash: its cap ("up to three"), cast and reach; the Vigil's
    // splash radius.
    let kiln = ability("kiln_flash");
    let area = kiln.area.as_ref().unwrap();
    assert_eq!(area.max_targets, 3, "the guide says up to three");
    assert!(
        guide
            .defensive
            .contains("Kiln Flash on up to three attackers")
    );
    let ShapeData::AroundCaster { radius_mm } = area.shape else {
        panic!("Kiln Flash is around the caster");
    };
    let splash = ability("molten_vigil")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ModifyAbilities {
                splash: Some(splash),
                ..
            } => Some(splash.radius_mm),
            _ => None,
        })
        .unwrap();
    let seconds = |ms: u32| format!("{}", f64::from(ms) / 1_000.0);
    for phrase in [
        format!("{white_heat}+ Zeal"),
        format!("the {} m splash", splash / 1_000),
        format!("Kiln Flash's {} s cast", seconds(kiln.cast_time_ms)),
        format!("step out of {} m", radius_mm / 1_000),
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
    // Burn Clean's tooltip names what it takes in words.
    let cleanse = ability("burn_clean")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Cleanse {
                types, categories, ..
            } => Some((types.clone(), categories.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(cleanse.0, [DispelType::Bleed]);
    assert_eq!(
        cleanse.1,
        [
            DamageCategory::Poison,
            DamageCategory::Blood,
            DamageCategory::Shadow,
            DamageCategory::Nature
        ]
    );
    assert!(
        ability("burn_clean")
            .tooltip
            .as_deref()
            .unwrap()
            .contains("one Poison, Blood, Shadow or Nature damage over time or one bleed")
    );
}

/// The Sunwarden's data holds every ability and passive of its kit file by
/// name and nothing else (Phase 3 step a), and carries the user's
/// decisions for it (2026-12-13) as shapes: every hammer and chain ability
/// a weapon blow in the Weapon school and every other one a Radiant spell;
/// every lasting Radiant effect Magic and every weapon one undispellable
/// (Crucible Blow's Radiant debuff, Slagburn's healing reduction and the
/// passives' hidden abilities aside); Molten Vigil raising every Zeal gain
/// and splashing Searbrand; Chainvault blocked by roots; Rescue Chain a
/// pull roots stop; Slagskin's Zeal from every enemy hit while it lasts;
/// Sun Tithe's shield on the lowest ally in reach, larger in the Vigil;
/// Chainsweep's gain turning on a slowed or rooted target. Its passives'
/// abilities (`passive = true`) are no kit-file abilities. Playable since
/// its bots play the kit (step c). Names and shapes only, never numbers.
#[test]
fn the_sunwarden_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Sunwarden).unwrap();
    let (abilities, passives) = kit_file_names(SUNWARDEN_KIT);
    assert_eq!(abilities.len(), 23, "{abilities:?}");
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
    assert_eq!(passives, ["Sun Tithe", "White Heat"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    let hidden: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| a.passive)
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(hidden, passives, "each passive's hidden ability");
    assert_eq!(file.auto_attack.weapon, Weapon::TwoHanded);
    assert!(file.attack.as_ref().is_some_and(|attack| attack.weapon));
    assert!(file.emblem.is_some());
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    let fixture_ids: Vec<&str> = [Class::Test, Class::TestMelee]
        .into_iter()
        .flat_map(|class| &data.class_of(class).unwrap().abilities)
        .map(|ability| ability.id.as_str())
        .collect();
    let ability = |id: &str| {
        file.abilities
            .iter()
            .find(|ability| ability.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    for ability in &file.abilities {
        assert!(
            !fixture_ids.contains(&ability.id.as_str()),
            "{}",
            ability.id
        );
        // A passive's hidden ability names no icon: it shows its passive's
        // (the loader requires none of it).
        assert_eq!(
            ability.icon_id.is_some(),
            !ability.passive,
            "{}",
            ability.id
        );
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        match ability.school.as_str() {
            "Weapon" => assert!(ability.weapon, "{}", ability.id),
            "Radiant" => assert!(!ability.weapon, "{}", ability.id),
            other => panic!("{}: school {other}", ability.id),
        }
        // Radiant effects Magic, weapon effects `None`.
        for leaf in ability.leaves() {
            if !leaf.lasts() || ability.passive {
                continue;
            }
            let dispel = leaf.own_dispel().or(ability.dispel);
            let healing_reduction = matches!(leaf, EffectData::HealingTaken { .. });
            let expected = if healing_reduction {
                DispelType::Undispellable
            } else if ability.school == "Radiant" || ability.id == "crucible_blow" {
                DispelType::Magic
            } else {
                DispelType::Undispellable
            };
            // Crucible Blow's blow itself leaves nothing; its debuff is
            // Radiant (its own school) and Magic.
            assert_eq!(dispel, Some(expected), "{}", ability.id);
        }
    }
    // Molten Vigil: every Zeal gain raised, Searbrand splashing.
    let vigil = ability("molten_vigil");
    assert!(vigil.effects.iter().any(|effect| matches!(
        effect,
        EffectData::ResourceRates { resource, gain_percent, .. }
            if resource == "Zeal" && *gain_percent > 0
    )));
    assert!(vigil.effects.iter().any(|effect| matches!(
        effect,
        EffectData::ModifyAbilities { abilities, splash: Some(_), .. }
            if abilities.iter().any(|a| a == "searbrand")
    )));
    // Chainvault: a charge roots stop; Rescue Chain a pull to the caster.
    assert!(ability("chainvault").effects.iter().any(|effect| matches!(
        effect,
        EffectData::Charge {
            blocked_by_root: true,
            ..
        }
    )));
    assert!(
        ability("rescue_chain")
            .effects
            .iter()
            .any(|effect| matches!(effect, EffectData::Pull { .. }))
    );
    // Chainsweep's gain turns on a slowed or rooted target.
    assert!(ability("chainsweep").effects.iter().any(|effect| matches!(
        effect,
        EffectData::Conditional {
            condition: ConditionData::TargetSlowedOrRooted,
            ..
        }
    )));
    // Slagskin's Zeal: every hit taken while it lasts.
    assert!(file.resources.iter().flat_map(|r| &r.gains).any(|gain| {
        gain.trigger == GainTrigger::OnDamageTaken && gain.while_aura.as_deref() == Some("slagskin")
    }));
    // Playable and offered: its own kit closed by the shared Break Free,
    // the guide complete and checked against the data (step f).
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Sunwarden) && data.is_offered(Class::Sunwarden));
    assert!(file.guide.checked);
}
