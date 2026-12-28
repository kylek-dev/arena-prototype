//! The Riftcaller's guide and data against its kit file
//! (`docs/classes/riftcaller.md`).

use super::*;

/// The Riftcaller's kit file (Phase 3a).
const RIFTCALLER_KIT: &str = include_str!("../../../../../docs/classes/riftcaller.md");

/// The Riftcaller's data holds every ability and passive of its kit file
/// by name and nothing else: Arcane or Rift, an icon and a tooltip each,
/// no weapon blow; Rift Bolt is the attack (its id keeping the test kit's
/// `rift_bolt` free); every lasting effect Magic but Unravelled (a healing
/// reduction) and Interstice's own slow; Tears capped at 2, 3 under
/// Seamrend; Bent Haven capped a side; Seamrend's bonus leaving Fold Shut
/// alone; Restless Space and Score the Air's Flux. Playable (its bots play
/// the kit, ADR 0126), its guide checked in step f. Names and shapes only,
/// never numbers (the data is tuned).
#[test]
fn the_riftcaller_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Riftcaller).unwrap();
    let (abilities, passives) = kit_file_names(RIFTCALLER_KIT);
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
    assert_eq!(passives, ["Restless Space", "Brimming"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    let hidden: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| a.passive)
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(hidden, ["Brimming"], "Brimming's auras");
    assert_eq!(file.auto_attack.weapon, Weapon::None);
    assert_eq!(
        file.attack
            .as_ref()
            .and_then(|attack| attack.spell.as_deref()),
        Some("riftcaller_rift_bolt")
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
            ["Arcane", "Rift"].contains(&ability.school.as_str()),
            "{}: {}",
            ability.id,
            ability.school
        );
        if ability.passive {
            continue;
        }
        // Every Rift and Arcane effect is Magic (proposed, to confirm),
        // Seamrend included; Unravelled is a healing reduction.
        for leaf in ability.leaves() {
            if !leaf.lasts() {
                continue;
            }
            let wanted = match leaf {
                EffectData::HealingTaken { percent, .. } if *percent < 0 => {
                    DispelType::Undispellable
                }
                EffectData::MovementSpeed { percent, .. }
                    if *percent < 0 && ability.id == "interstice" =>
                {
                    DispelType::Undispellable
                }
                _ => DispelType::Magic,
            };
            assert_eq!(
                leaf.own_dispel().or(ability.dispel),
                Some(wanted),
                "{}",
                ability.id
            );
        }
        // Every damage effect is Arcane.
        for leaf in ability.leaves() {
            if let EffectData::Damage { categories, .. } = leaf {
                assert_eq!(
                    categories.to_vec(),
                    [DamageCategory::Arcane],
                    "{}",
                    ability.id
                );
            }
        }
    }
    // Tears: two at a time, three under Seamrend; Score the Air opens them,
    // Seam Collapse, Misplace and Stepthrough use them.
    let tear = file
        .anchors
        .iter()
        .find(|anchor| anchor.id == "tear")
        .unwrap();
    assert_eq!(tear.cap, 2);
    assert!(
        tear.cap_raised_by
            .iter()
            .any(|raise| raise.ability == "seamrend" && raise.add == 1)
    );
    for id in ["seam_collapse", "misplace", "stepthrough"] {
        assert_eq!(
            ability(id).anchor.as_ref().map(|rule| rule.kind.as_str()),
            Some("tear"),
            "{id}"
        );
    }
    assert!(
        ability("score_the_air")
            .effects
            .iter()
            .any(|effect| matches!(effect, EffectData::OpenAnchor { .. }))
    );
    // Seamrend leaves Fold Shut alone; Brimming raises only the two
    // spenders (proposed, to confirm).
    assert!(ability("seamrend").effects.iter().any(|effect| matches!(
        effect,
        EffectData::DamageDone { except_ability: Some(id), .. } if id == "fold_shut"
    )));
    assert!(ability("brimming").effects.iter().any(|effect| matches!(
        effect,
        EffectData::ModifyAbilities { abilities, .. }
            if abilities == &["sundering_lance", "seam_collapse"]
    )));
    // Bent Haven: 3 allies and 3 enemies at a time.
    let haven = ability("bent_haven").area.as_ref().unwrap();
    assert_eq!(haven.max_targets, 3);
    assert!(haven.zone.as_ref().is_some_and(|zone| zone.per_side));
    // Area caps 3.
    for id in ["seam_collapse", "ashfall_breach", "repulse_seam"] {
        assert_eq!(ability(id).area.as_ref().unwrap().max_targets, 3, "{id}");
    }
    // Restless Space: 8 Flux an enemy moved by the three movers, at most
    // 24 a use; Score the Air's Flux as it is cast.
    let gains: Vec<&GainData> = file
        .passives
        .iter()
        .flat_map(|passive| &passive.effects)
        .filter_map(|effect| match effect {
            PassiveEffectData::ResourceGain { resource, gain } if resource == "Flux" => Some(gain),
            _ => None,
        })
        .collect();
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnUnitMoved
                && gain.abilities == ["repulse_seam", "seam_collapse", "misplace"]
                && gain.max_per_cast == Some(24))
    );
    assert!(
        file.resources[0]
            .gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnSpellCompleted
                && gain.abilities == ["score_the_air"])
    );
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Riftcaller) && data.is_offered(Class::Riftcaller));
    assert!(file.guide.checked, "checked in step f");
}

/// The Riftcaller's guide (Phase 3 step f, ADR 0124) says what its data
/// does: every Flux gain, the drain and the spenders' costs; a Tear's
/// lifetime and cap, and Misplace's reach to one; Seamrend's cooldown,
/// time, cap and cost change; Fold Shut's threshold; the defensive trade's
/// area, distances and Interstice's time; Ashfall Breach's cooldown; and
/// the windows the counterplay names. A retune that leaves one of its
/// typed numbers stale fails here.
#[test]
fn the_riftcaller_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Riftcaller).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let seconds = |ms: u32| format!("{}", f64::from(ms) / 1_000.0);
    let metres = |mm: u32| format!("{}", f64::from(mm) / 1_000.0);
    let contains = |text: &str, phrase: &str| {
        assert!(text.contains(phrase), "{phrase:?} in {text:?}");
    };
    // Resource: Rift Bolt's own gain, Score the Air's as it is cast,
    // Restless Space's per enemy moved by its three movers, the drain, and
    // what each spender costs.
    let flux = &class.resources[0];
    assert_eq!(flux.id, "Flux");
    let bolt = ability("riftcaller_rift_bolt")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::GainResource { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    let cast = flux
        .gains
        .iter()
        .find(|g| g.trigger == GainTrigger::OnSpellCompleted && g.abilities == ["score_the_air"])
        .unwrap()
        .amount;
    let moved = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::ResourceGain { gain, .. }
                if gain.trigger == GainTrigger::OnUnitMoved =>
            {
                Some(gain)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(
        moved.abilities,
        ["repulse_seam", "seam_collapse", "misplace"],
        "the guide names the three movers"
    );
    let decay = flux.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::NoGain);
    let cost = |id: &str| {
        let a = ability(id);
        assert_eq!(a.resource, "Flux", "{id}");
        a.resource_cost
    };
    assert_eq!(cost("sundering_lance"), cost("reknit"));
    assert_eq!(cost("seam_collapse"), cost("fold_shut"));
    for phrase in [
        format!("Flux 0–{}", flux.max),
        format!("Rift Bolt +{bolt}"),
        format!("Score the Air +{cast}"),
        format!(
            "+{} an enemy Repulse Seam, Seam Collapse or Misplace moves",
            moved.amount
        ),
        format!(
            "−{} a second after {} s without gain",
            decay.amount,
            seconds(decay.after_ms.unwrap())
        ),
        format!(
            "Sundering Lance and Reknit cost {}",
            cost("sundering_lance")
        ),
        format!("Seam Collapse and Fold Shut {}", cost("fold_shut")),
        format!("Pare Away {}", cost("pare_away")),
    ] {
        contains(&guide.resource, &phrase);
    }
    // The opener: a Tear's life and cap, Rift Bolt's reach.
    let tear = class.anchors.iter().find(|a| a.id == "tear").unwrap();
    contains(
        &guide.opener,
        &format!(
            "a Tear hangs {} s, {} at a time",
            seconds(tear.lifetime_ms),
            tear.cap
        ),
    );
    contains(
        &guide.opener,
        &format!(
            "Rift Bolt from {} m",
            metres(ability("riftcaller_rift_bolt").range_mm)
        ),
    );
    // The burst: Seamrend's cooldown, time, raised cap and halved costs;
    // Misplace's reach to a Tear; Fold Shut's threshold.
    let seamrend = ability("seamrend");
    assert_eq!(seamrend.cooldown_ms, 120_000, "the guide says 2 minutes");
    let window = seamrend
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::DamageDone { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    let raised: u32 = tear
        .cap_raised_by
        .iter()
        .filter(|r| r.ability == "seamrend")
        .map(|r| r.add)
        .sum();
    assert!(
        seamrend.effects.iter().any(|e| matches!(
            e,
            EffectData::ModifyAbilities { cost_percent: -50, resource: Some(r), .. } if r == "Flux"
        )),
        "the guide says half-cost Flux"
    );
    let below = ability("fold_shut")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    for phrase in [
        "Every 2 minutes".to_owned(),
        format!(
            "Misplace the healer onto a Tear within {} m",
            metres(ability("misplace").anchor.as_ref().unwrap().within_mm)
        ),
        format!(
            "Seamrend ({} s, {} Tears, half-cost Flux)",
            seconds(window),
            tear.cap + raised
        ),
        format!("Fold Shut below {below}%"),
    ] {
        contains(&guide.burst, &phrase);
    }
    // The defensive trade: Repulse Seam's cap, radius and throw;
    // Stepthrough's reach and fallback; Interstice's time.
    let repulse = ability("repulse_seam");
    let area = repulse.area.as_ref().unwrap();
    let radius = crate::tooltip::radius_mm(&area.shape).unwrap();
    let thrown = repulse
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Knockback { distance_mm, .. } => Some(*distance_mm),
            _ => None,
        })
        .unwrap();
    let step = ability("stepthrough");
    let forward = step
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Teleport { distance_mm, .. } => Some(*distance_mm),
            _ => None,
        })
        .unwrap();
    let immune = ability("interstice")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Immunity { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    for phrase in [
        format!(
            "Repulse Seam when melee commit ({} within {} m, thrown {} m)",
            area.max_targets,
            metres(radius),
            metres(thrown)
        ),
        format!(
            "Stepthrough to the escape Tear (within {} m, else {} m on)",
            metres(step.anchor.as_ref().unwrap().within_mm),
            metres(forward)
        ),
        format!("Interstice ({} s)", seconds(immune)),
    ] {
        contains(&guide.defensive, &phrase);
    }
    // The reset: Ashfall Breach's cooldown.
    contains(
        &guide.reset,
        &format!(
            "Ashfall Breach (every {} s)",
            seconds(ability("ashfall_breach").cooldown_ms)
        ),
    );
    // The counterplay: Seam Collapse's flare and radius, Brimming's
    // threshold, Fold Shut's and Seam Collapse's schools, and the
    // Displacement diminishing returns.
    let collapse = ability("seam_collapse").area.as_ref().unwrap();
    let brimming = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::Threshold {
                resource, at_least, ..
            } if resource == "Flux" => Some(*at_least),
            _ => None,
        })
        .unwrap();
    let dr = &data.rules().diminishing_returns;
    assert_eq!(dr.steps_percent.get(1), Some(&50), "the guide says half");
    for phrase in [
        format!(
            "Seam Collapse flares for {} s: step out of {} m",
            seconds(collapse.delay_ms),
            metres(crate::tooltip::radius_mm(&collapse.shape).unwrap())
        ),
        format!("Brimming crackles at {brimming}+ Flux"),
        format!(
            "the next within {} s is half as far",
            seconds(dr.reset_window_ms)
        ),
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
