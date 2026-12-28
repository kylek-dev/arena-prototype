//! The Bloodbinder's guide and data against its kit file
//! (`docs/classes/bloodbinder.md`).

use super::*;

/// The Bloodbinder's kit file (Phase 3a).
const BLOODBINDER_KIT: &str = include_str!("../../../../../docs/classes/bloodbinder.md");

/// The Bloodbinder's data holds every ability and passive of its kit file
/// by name and nothing else (Phase 3 slice 1): an icon and a tooltip each,
/// no weapon blow; Vein Hook is the attack; its heals, wards, bonds and
/// cleanse are Lifeblood, its damage and control Blood, its defensives and
/// mobility schoolless (decision 3, proposed, to confirm); every damage
/// effect of the Blood category; crowd control Magic, bleeds Bleed, the
/// healing cut None, Kinbond Magic (decision 4), Ichor Carapace and
/// Communion None; Exchanged Hearts and Opened Artery on one cooldown
/// (decision 5); Congealing Pool roots each enemy once (decision 6); the
/// Lifeprice rules (1 Blood per 1% paid, 1 per 2% lost to enemies,
/// decision 1). Playable (its bots play the kit, ADR 0126), its guide
/// checked in step f. Names and shapes only, never numbers.
#[test]
fn the_bloodbinder_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Bloodbinder).unwrap();
    let (abilities, passives) = kit_file_names(BLOODBINDER_KIT);
    assert_eq!(abilities.len(), 24, "{abilities:?}");
    assert!(abilities.contains(&"Break Free (shared)"));
    // Its own abilities, not the hidden one of a passive (Arterial
    // Surge's proc, 2026-12-21).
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
    assert_eq!(passives, ["Lifeprice", "Bled Thin", "Arterial Surge"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    assert_eq!(file.auto_attack.weapon, Weapon::None);
    assert_eq!(
        file.attack
            .as_ref()
            .and_then(|attack| attack.spell.as_deref()),
        Some("vein_hook")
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
    let schoolless = [
        "ichor_carapace",
        "coagulant_skin",
        "threadwalk",
        "quickened_pulse",
    ];
    let rending = [
        "vein_hook",
        "bursting_vessels",
        "curdle",
        "heartseize",
        "bloodless_swoon",
        "vertigo_bloom",
        "leaden_veins",
        "congealing_pool",
        "thinned_blood",
        "arterial_surge",
    ];
    for ability in &file.abilities {
        // A passive's hidden ability shows its passive's icon.
        assert!(
            ability.passive || ability.icon_id.is_some(),
            "{}",
            ability.id
        );
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        assert!(!ability.weapon, "{}", ability.id);
        let school = if schoolless.contains(&ability.id.as_str()) {
            "None"
        } else if rending.contains(&ability.id.as_str()) {
            "Blood"
        } else {
            "Lifeblood"
        };
        assert_eq!(ability.school, school, "{}", ability.id);
        for leaf in ability.leaves() {
            if let EffectData::Damage { categories, .. }
            | EffectData::DamageOverTime { categories, .. } = leaf
            {
                assert_eq!(
                    categories.to_vec(),
                    [DamageCategory::Blood],
                    "{}",
                    ability.id
                );
            }
            if !leaf.lasts() {
                continue;
            }
            let wanted = match leaf {
                EffectData::HealingTaken { .. } => DispelType::Undispellable,
                EffectData::DamageOverTime { .. } => DispelType::Bleed,
                _ if ["ichor_carapace", "communion_of_blood", "arterial_surge"]
                    .contains(&ability.id.as_str()) =>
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
    }
    // Every crowd control Magic, Kinbond too (a purge ends the bond).
    for id in ["heartseize", "bloodless_swoon", "vertigo_bloom", "kinbond"] {
        assert_eq!(ability(id).dispel, Some(DispelType::Magic), "{id}");
    }
    // The saves share one cooldown.
    let shared = |id: &str| {
        ability(id)
            .shared_cooldown
            .as_ref()
            .map(|shared| shared.abilities.clone())
    };
    assert_eq!(
        shared("opened_artery"),
        Some(vec!["exchanged_hearts".into()])
    );
    assert_eq!(
        shared("exchanged_hearts"),
        Some(vec!["opened_artery".into()])
    );
    // Congealing Pool roots each enemy once a cast, 3 places.
    let pool = ability("congealing_pool").area.as_ref().unwrap();
    assert_eq!(pool.max_targets, 3);
    assert!(pool.zone.as_ref().is_some_and(|zone| {
        zone.rules
            .iter()
            .all(|rule| rule.when == crate::zones::Trigger::FirstEnter)
    }));
    // Area caps 3 (the kit text's "two" fixed).
    for id in ["crimson_font", "communion_of_blood", "vertigo_bloom"] {
        assert_eq!(ability(id).area.as_ref().unwrap().max_targets, 3, "{id}");
    }
    // Bloodless Swoon one target at a time, its own bleeds still break it.
    assert!(ability("bloodless_swoon").one_target);
    assert!(
        ability("bloodless_swoon")
            .effects
            .iter()
            .all(|effect| !matches!(
                effect,
                EffectData::ApplyCC {
                    cure_own_periodic: true,
                    ..
                }
            ))
    );
    // Kinbond: a bond with a leash, 20% before reductions, overheal.
    assert!(ability("kinbond").effects.iter().any(|effect| matches!(
        effect,
        EffectData::Link {
            one_per_caster: true,
            leash: Some(_),
            redirect: Some(_),
            overheal: true,
            ..
        }
    )));
    assert_eq!(ability("threadwalk").target_type, TargetType::BondPartner);
    // Health costs on the cheap spells only; none on the Blood spenders.
    for ability in &file.abilities {
        let pays_health = ability.health_cost > 0;
        let pays_blood = ability.resource != "None";
        assert!(!(pays_health && pays_blood), "{}", ability.id);
    }
    // Lifeprice: 1 Blood per 1% paid for its health-cost spells, 1 per 2%
    // lost to enemies, Exchanged Hearts at most 30.
    let gains: Vec<&GainData> = file
        .passives
        .iter()
        .flat_map(|passive| &passive.effects)
        .filter_map(|effect| match effect {
            PassiveEffectData::ResourceGain { resource, gain } if resource == "Blood" => Some(gain),
            _ => None,
        })
        .collect();
    let paid: Vec<&str> = file
        .abilities
        .iter()
        .filter(|ability| ability.health_cost > 0)
        .map(|ability| ability.id.as_str())
        .collect();
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnHealthLost
                && gain.every_percent == Some(1)
                && gain.abilities == paid)
    );
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnDamageTaken
                && gain.every_percent == Some(2)
                && gain.abilities.is_empty())
    );
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnHealthLost
                && gain.abilities == ["exchanged_hearts"]
                && gain.caps.iter().any(|cap| cap.max == 30))
    );
    assert!(file.resources[0].gains.is_empty());
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Bloodbinder) && data.is_offered(Class::Bloodbinder));
    assert!(file.guide.checked, "checked in step f");
}

/// The Bloodbinder's guide (Phase 3 step f, ADR 0124) says what its data
/// does: Blood's bounds, start, every gain (Lifeprice's two rates, Vein
/// Hook, a used-up Clotting Ward), its decay and the spenders' costs;
/// Kinbond's share and leash, Vein Hook's reach; Communion of Blood's time
/// and Opened Artery's threshold; Coagulant Skin's and Ichor Carapace's
/// reductions and times; Bled Thin's cap; and the Blood the counterplay
/// names. A retune that leaves one of its typed numbers stale fails here.
#[test]
fn the_bloodbinder_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Bloodbinder).unwrap();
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
    let cost = |id: &str| {
        let a = ability(id);
        assert_eq!(a.resource, "Blood", "{id}");
        a.resource_cost
    };
    // Resource: Blood's bounds and start, Lifeprice's rates, Vein Hook's
    // and Clotting Ward's gains, the decay, and the spenders' costs.
    let blood = &class.resources[0];
    assert_eq!(blood.id, "Blood");
    let rates: Vec<u32> = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .filter_map(|e| match e {
            PassiveEffectData::ResourceGain { gain, .. }
                if gain.trigger == GainTrigger::OnHealthLost
                    && gain.abilities.contains(&"vital_offering".to_owned())
                    || gain.trigger == GainTrigger::OnDamageTaken =>
            {
                assert_eq!(gain.amount, 1, "the guide says +1");
                gain.every_percent
            }
            _ => None,
        })
        .collect();
    let [paid, lost] = rates[..] else {
        panic!("{rates:?}")
    };
    let hook = ability("vein_hook")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::GainResource { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    let refund = ability("clotting_ward")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Shield {
                on_depleted: Some(trigger),
                ..
            } => trigger.effects.iter().find_map(|e| match e {
                EffectData::GainResource { amount, .. } => Some(*amount),
                _ => None,
            }),
            _ => None,
        })
        .unwrap();
    let decay = blood.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::NoGain);
    let after = seconds(decay.after_ms.unwrap());
    for phrase in [
        format!("Blood 0–{}, {} at the start", blood.max, blood.start),
        format!("+1 per {paid}% health paid, +1 per {lost}% lost to enemies"),
        format!("Vein Hook +{hook}, a used-up Clotting Ward +{refund}"),
        format!("−{} a second after {after} s without gain", decay.amount),
        format!(
            "Red Wellspring costs {}, Reclaim {}, Heartseize {}, Vessels {}",
            cost("red_wellspring"),
            cost("reclaim_the_spilled"),
            cost("heartseize"),
            cost("bursting_vessels")
        ),
    ] {
        contains(&guide.resource, &phrase);
    }
    // The opener: Kinbond's share, Vein Hook's and Thinned Blood's reach.
    let kinbond = ability("kinbond")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Link {
                redirect: Some(redirect),
                leash: Some(leash),
                ..
            } => Some((redirect.percent, *leash)),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        ability("vein_hook").range_mm,
        ability("thinned_blood").range_mm
    );
    for phrase in [
        format!("({}% of each blow moves to you)", kinbond.0),
        format!(
            "Vein Hook and Thinned Blood the kill target from {} m",
            metres(ability("vein_hook").range_mm)
        ),
    ] {
        contains(&guide.opener, &phrase);
    }
    // The burst: Red Wellspring's cost, Communion's time, Opened Artery's
    // threshold and the shared cooldown.
    let communion = ability("communion_of_blood")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Link {
                duration_ms: Some(ms),
                ..
            } => Some(*ms),
            _ => None,
        })
        .unwrap();
    let below = ability("opened_artery")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    assert!(ability("opened_artery").shared_cooldown.is_some());
    for phrase in [
        format!("Red Wellspring at {} Blood", cost("red_wellspring")),
        format!("Communion of Blood ({} s)", seconds(communion)),
        format!("Opened Artery below {below}% or Exchanged Hearts (one cooldown)"),
    ] {
        contains(&guide.burst, &phrase);
    }
    // The defensive trade: the two reductions and their times; Ichor
    // Carapace pays costs in Blood.
    let reduction = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::DamageTaken {
                    percent,
                    duration_ms,
                    ..
                } => Some((percent.unsigned_abs(), *duration_ms)),
                _ => None,
            })
            .unwrap()
    };
    let (skin, skin_ms) = reduction("coagulant_skin");
    // Blood Tithe (was Ichor Carapace) cuts no damage since 2026-12-21:
    // it pays costs in Blood.
    assert_eq!(ability("ichor_carapace").name, "Blood Tithe");
    let tithe_ms = ability("ichor_carapace")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ModifyAbilities {
                pay_health_in: Some(pay),
                duration_ms,
                ..
            } if pay.resource == "Blood" => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    assert!(
        !ability("ichor_carapace")
            .effects
            .iter()
            .any(|e| matches!(e, EffectData::DamageTaken { .. }))
    );
    for phrase in [
        format!(
            "Coagulant Skin ({skin}%, {} s, {} charges)",
            seconds(skin_ms),
            ability("coagulant_skin").charges.unwrap()
        ),
        format!("Blood Tithe ({} s, costs in Blood)", seconds(tithe_ms)),
    ] {
        contains(&guide.defensive, &phrase);
    }
    // The reset: the decay's pause.
    contains(&guide.reset, &format!("Blood decays after {after} s"));
    // Bled Thin's cap.
    let bled = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::HealingDone {
                missing_health: Some(missing),
                ..
            } => Some(missing.max_percent),
            _ => None,
        })
        .unwrap();
    assert!(
        guide
            .strengths
            .iter()
            .any(|point| point.contains(&format!("(Bled Thin, up to +{bled}% healing)"))),
        "{:?}",
        guide.strengths
    );
    // The counterplay: Kinbond's leash, Heartseize's and Reclaim's costs.
    for phrase in [
        format!(
            "over {} m apart for {} s",
            metres(kinbond.1.range_mm),
            seconds(kinbond.1.break_ms)
        ),
        format!(
            "Under {} Blood it has no stun, under {} no instant self-heal",
            cost("heartseize"),
            cost("reclaim_the_spilled")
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
