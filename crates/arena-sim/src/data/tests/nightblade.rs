//! The Nightblade's guide and data against its kit file
//! (`docs/classes/nightblade.md`).

use super::*;

/// The Nightblade's kit file (Phase 3a).
const NIGHTBLADE_KIT: &str = include_str!("../../../../../docs/classes/nightblade.md");

/// The Nightblade's data holds every ability and passive of its kit file
/// by name and nothing else (Phase 3 step a), and carries the user's
/// decisions for it (2026-12-13) as shapes: every Blade ability a weapon
/// blow and every Umbral one a spell (7), no buff purgeable (6), Shroud the
/// Eyes on one target (5), the shade repeating only direct hits (4), Hollow
/// Rend putting on the real Gloomscar (3), Moonless Hour doubling only the
/// builders' own Dread (2) and the ambush's Dread for builders and Dusk
/// Verdict only (1). Playable since its bots play the kit (step c, ADR
/// 0126). Names and shapes only, never numbers (the data is tuned).
#[test]
fn the_nightblade_data_holds_its_kit_file() {
    let data = CombatData::embedded();
    let file = data.class_of(Class::Nightblade).unwrap();
    let (abilities, passives) = kit_file_names(NIGHTBLADE_KIT);
    assert_eq!(abilities.len(), 23, "{abilities:?}");
    assert!(abilities.contains(&"Break Free (shared)"));
    let own: Vec<&str> = file.abilities.iter().map(|a| a.name.as_str()).collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    // From the Dark is a passive of the class; Paired Blades is its weapon
    // (`auto_attack` and the Energy `OnSwing` gain), as the Gladiator's
    // Two-Handed Arc.
    assert_eq!(passives, ["From the Dark", "Paired Blades"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["From the Dark"]);
    assert_eq!(file.auto_attack.weapon, Weapon::OneHanded);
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
        assert!(ability.icon_id.is_some(), "{}", ability.id);
        assert!(ability.vfx_id.is_some(), "{}", ability.id);
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        // (7) Blade is a weapon blow, Umbral a spell.
        match ability.school.as_str() {
            "Blade" => assert!(ability.weapon, "{}", ability.id),
            "Umbral" => assert!(!ability.weapon, "{}", ability.id),
            other => panic!("{}: school {other}", ability.id),
        }
        // (6) Every buff it leaves is `None`.
        for leaf in ability.leaves() {
            if leaf.lasts() && !leaf.leaves_debuff() {
                let dispel = leaf.own_dispel().or(ability.dispel);
                assert_eq!(
                    dispel,
                    Some(crate::dispel::DispelType::Undispellable),
                    "{}",
                    ability.id
                );
            }
        }
    }
    // (5) One target at a time.
    assert!(ability("shroud_the_eyes").one_target);
    // (4) The shade repeats the direct hits only.
    let shade = file
        .units
        .iter()
        .find_map(|unit| unit.mirror.as_ref())
        .expect("Umbral Double's shade");
    assert_eq!(
        shade.abilities,
        [
            "twinfang_cut",
            "crescent_toss",
            "twilight_reel",
            "quiet_severance"
        ]
    );
    // (3) Hollow Rend puts on Gloomscar itself.
    assert!(ability("hollow_rend").effects.iter().any(|effect| matches!(
        effect,
        EffectData::ApplyAura { ability, .. } if ability == "gloomscar"
    )));
    // (2) Moonless Hour changes no Dread gain itself: each builder's own
    // gain turns on its aura.
    assert!(
        !ability("moonless_hour")
            .leaves()
            .iter()
            .any(|leaf| matches!(
                leaf,
                EffectData::ResourceRates { resource, .. } if resource == "Dread"
            ))
    );
    for builder in ["twinfang_cut", "crescent_toss"] {
        assert!(
            ability(builder).effects.iter().any(|effect| matches!(
                effect,
                EffectData::Conditional {
                    condition: ConditionData::CasterHasAura { ability },
                    ..
                } if ability == "moonless_hour"
            )),
            "{builder}"
        );
    }
    // (1) The ambush's Dread: builders and Dusk Verdict, no finisher.
    let ambush = file
        .passives
        .iter()
        .flat_map(|passive| &passive.effects)
        .find_map(|effect| match effect {
            PassiveEffectData::ResourceGain { gain, .. }
                if gain.trigger == GainTrigger::OnAmbush =>
            {
                Some(&gain.abilities)
            }
            _ => None,
        })
        .expect("From the Dark's ambush Dread");
    assert_eq!(*ambush, ["twinfang_cut", "crescent_toss", "dusk_verdict"]);
    assert!(ambush.iter().all(|id| ability(id).spend_all.is_none()));
    // Playable and offered: its own kit closed by the shared Break Free,
    // the guide complete and checked against the kit (step f).
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Nightblade) && data.is_offered(Class::Nightblade));
    let kit = data.kit_of(Class::Nightblade);
    assert_eq!(kit.len(), file.abilities.len() + 1);
    assert_eq!(
        kit.last().map(|&spell| data.ability(spell).id.as_str()),
        Some("break_free")
    );
    assert!(file.guide.checked);
    // Every ability states its numbers through a template (step f).
    for ability in &file.abilities {
        assert!(ability.tooltip.is_some(), "{}", ability.id);
    }
}

/// The Nightblade's guide (Phase 3 step f, ADR 0124) states the kit's
/// numbers as the data has them: the guide has no placeholders, so this
/// fails when a retune leaves its typed numbers stale (edit the guide).
/// Also the names Umbral Double's tooltip types: the abilities its shade
/// repeats.
#[test]
fn the_nightblade_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Nightblade).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let resource = |id: &str| class.resources.iter().find(|r| r.id == id).unwrap();
    // A builder's Dread: its `Conditional` on Moonless Hour, doubled under
    // it (`then`) and plain otherwise (`else`).
    let builder = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::Conditional {
                    condition: ConditionData::CasterHasAura { ability },
                    then,
                    otherwise,
                } if ability == "moonless_hour" => {
                    let gain = |branch: &[EffectData]| {
                        branch.iter().find_map(|e| match e {
                            EffectData::GainResource {
                                resource, amount, ..
                            } if resource == "Dread" => Some(*amount),
                            _ => None,
                        })
                    };
                    Some((gain(then).unwrap(), gain(otherwise).unwrap()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id}: Dread on Moonless Hour"))
    };
    let (twinfang_moonless, twinfang) = builder("twinfang_cut");
    let (toss_moonless, toss) = builder("crescent_toss");
    assert_eq!(twinfang_moonless, 2 * twinfang, "the guide says doubled");
    assert_eq!(toss_moonless, 2 * toss, "the guide says doubled");
    // The area hits: Dread for each enemy struck, the same for both.
    let area_gain = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::GainResource { amount, .. } => Some(*amount),
                _ => None,
            })
            .unwrap()
    };
    let area = area_gain("twilight_reel");
    assert_eq!(area, area_gain("nightburst"), "one number for both");
    // From the Dark's two Dread rules.
    let passive_gain = |trigger: GainTrigger| {
        class
            .passives
            .iter()
            .flat_map(|p| &p.effects)
            .find_map(|e| match e {
                PassiveEffectData::ResourceGain { gain, .. } if gain.trigger == trigger => {
                    Some(gain)
                }
                _ => None,
            })
            .unwrap()
    };
    let ambush = passive_gain(GainTrigger::OnAmbush);
    // "builder ambush": no finisher's ambush builds Dread (decision 1).
    assert!(
        ambush
            .abilities
            .iter()
            .all(|id| ability(id).spend_all.is_none())
    );
    let behind = passive_gain(GainTrigger::OnSpellFromBehind).amount;
    let energy = resource("Energy");
    let regen = energy.regen.unwrap();
    assert_eq!(regen.every_ms, 1_000, "the guide says a second");
    let swing = energy
        .gains
        .iter()
        .find(|g| g.trigger == GainTrigger::OnSwing)
        .unwrap()
        .amount;
    let dread = resource("Dread");
    let decay = dread.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(
        decay.when,
        DecayWhen::NoDamageDealt,
        "not hitting: dealing no damage"
    );
    let finishers = [
        "quiet_severance",
        "hollow_rend",
        "hiltfall",
        "feast_of_fear",
    ];
    let first = ability("quiet_severance").spend_all.as_ref().unwrap();
    let min = first.min;
    // Every finisher gives back the same Energy (the user's decision
    // 2026-12-14).
    let refund = first.refund.clone().expect("finishers refund Energy");
    assert_eq!(refund.resource, "Energy");
    for id in finishers {
        let spend = ability(id).spend_all.as_ref().unwrap();
        assert_eq!((spend.resource.as_str(), spend.min), ("Dread", min), "{id}");
        assert_eq!(spend.refund.as_ref(), Some(&refund), "{id}");
    }
    for phrase in [
        format!(
            "Energy +{} a second, +{swing} a swing, +{} per {} Dread spent",
            regen.amount, refund.amount, refund.per
        ),
        format!("Twinfang Cut +{twinfang}"),
        format!("Crescent Toss +{toss}"),
        format!("area hits +{area} each"),
        format!("builder ambush +{}", ambush.amount),
        format!("from behind +{behind}"),
        format!("Finishers spend all ({min}+)"),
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
    // The opener: an ambush by Twinfang Cut from behind, then Hiltfall's
    // stun at that Dread.
    let opener_dread = ambush.amount + twinfang + behind;
    let hiltfall = ability("hiltfall")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ApplyCC {
                duration_ms,
                per_spent_steps,
                ..
            } => Some((*duration_ms, per_spent_steps.clone())),
            _ => None,
        })
        .unwrap();
    let stun_ms = hiltfall.0
        + hiltfall
            .1
            .iter()
            .filter(|step| step.at_least <= opener_dread)
            .map(|step| step.add_ms)
            .max()
            .unwrap_or(0);
    assert!(
        guide
            .opener
            .contains(&format!("Twinfang Cut for {opener_dread} Dread")),
        "{:?}",
        guide.opener
    );
    assert!(
        guide
            .opener
            .contains(&format!("Hiltfall stuns for {} s", stun_ms / 1_000)),
        "{:?}",
        guide.opener
    );
    // Dusk Verdict's window, Nightburst's cap and the first stun step.
    let below = ability("dusk_verdict")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    assert!(
        guide
            .burst
            .contains(&format!("Dusk Verdict below {below}%"))
    );
    let cap = ability("nightburst").area.as_ref().unwrap().max_targets;
    assert!(guide.reset.contains(&format!("up to {cap} nearby enemies")));
    let counterplay = guide.counterplay.join(" | ");
    let first_step = hiltfall.1.first().unwrap().at_least;
    assert!(
        counterplay.contains(&format!("At {first_step}+ Dread")),
        "{counterplay:?}"
    );
    // Umbral Double's tooltip names the abilities its shade repeats.
    let shade = class.units.iter().find(|u| u.id == "umbral_shade").unwrap();
    let tooltip = ability("umbral_double").tooltip.as_deref().unwrap();
    for id in &shade.mirror.as_ref().unwrap().abilities {
        assert!(tooltip.contains(&ability(id).name), "{id} in {tooltip:?}");
    }
}
