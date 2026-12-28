//! The Gladiator's guide and data against its kit file
//! (`docs/classes/gladiator.md`).

use super::*;

/// The Gladiator's guide (Phase 3 step f, ADR 0124) states the kit's
/// numbers as the data has them: the guide has no placeholders, so this
/// fails when a retune leaves its typed numbers stale (edit the guide).
#[test]
fn the_gladiator_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Gladiator).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| class.abilities.iter().find(|a| a.id == id).unwrap();
    let momentum = class.resources.iter().find(|r| r.id == "Momentum").unwrap();
    let rule =
        |pick: &dyn Fn(&GainData) -> bool| momentum.gains.iter().find(|g| pick(g)).unwrap().amount;
    let own_gain = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::GainResource { amount, .. } => Some(*amount),
                EffectData::Proc { effects, .. } => effects.iter().find_map(|inner| match inner {
                    EffectData::GainResource { amount, .. } => Some(*amount),
                    _ => None,
                }),
                _ => None,
            })
            .unwrap()
    };
    let control_landed = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::ResourceGain { gain, .. }
                if gain.trigger == GainTrigger::OnControlLanded =>
            {
                Some(gain.amount)
            }
            _ => None,
        })
        .unwrap();
    let grit = rule(&|g| g.while_aura.as_deref() == Some("grit"));
    let challenge = rule(&|g| g.from_aura.as_deref() == Some("champions_challenge"));
    assert_eq!(grit, challenge, "the guide gives one number for both");
    let roar_rate = ability("roar_of_the_stands")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ResourceRates { gain_percent, .. } => Some(*gain_percent),
            _ => None,
        })
        .unwrap();
    assert_eq!(roar_rate, 100, "the guide says Roar doubles gains");
    let decay = momentum.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::OutOfCombat);
    let idle_s = data.rules().resources.out_of_combat_ms / 1_000;
    for phrase in [
        format!("swings +{}", rule(&|g| g.trigger == GainTrigger::OnSwing)),
        format!("Sweeping Cut +{}", own_gain("sweeping_cut")),
        format!("Headlong +{}", own_gain("headlong")),
        format!(
            "weapon blows taken +{}",
            rule(&|g| g.trigger == GainTrigger::OnWeaponBlowTaken)
        ),
        format!("control landed +{control_landed}"),
        format!("parries +{}", own_gain("champions_guard")),
        format!("hits under Grit or Challenge +{grit}"),
        format!("Decays {} a second after {idle_s} s", decay.amount),
    ] {
        assert!(
            guide.resource.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.resource
        );
    }
    // Decapitate's windows, from its cast gate.
    let gate = |above: bool| {
        fn find(conditions: &[ConditionData], above: bool) -> Option<u32> {
            conditions.iter().find_map(|c| match c {
                ConditionData::TargetHealthAbove { percent } if above => Some(*percent),
                ConditionData::TargetHealthBelow { percent } if !above => Some(*percent),
                ConditionData::Any { conditions } | ConditionData::All { conditions } => {
                    find(conditions, above)
                }
                _ => None,
            })
        }
        find(&ability("decapitate").conditions, above).unwrap()
    };
    assert!(guide.opener.contains(&format!("above {}%", gate(true))));
    assert!(guide.burst.contains(&format!("below {}%", gate(false))));
    let duration = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(crate::tooltip::duration_ms)
            .unwrap()
            / 1_000
    };
    let counterplay = guide.counterplay.join(" | ");
    for phrase in [
        format!(
            "At {} Momentum a Crowd-Pleaser",
            ability("crowd_pleaser").resource_cost
        ),
        format!("for {} s", duration("roar_of_the_stands")),
        format!("wait {} s", duration("champions_guard")),
        format!("above {}%", gate(false)),
    ] {
        assert!(
            counterplay.contains(&phrase),
            "{phrase:?} in {counterplay:?}"
        );
    }
}

/// The Gladiator's kit file (Phase 3a): the abilities and passives named
/// under `## Abilities` and `## Passives` in docs/classes/gladiator.md
/// (each a `###` heading followed by its `**Category:**`).
const GLADIATOR_KIT: &str = include_str!("../../../../../docs/classes/gladiator.md");

/// The Gladiator's data holds every ability and passive of its kit file by
/// name and nothing else: no fixture leaks in, every ability is Martial
/// with an icon, a look and a tooltip, and it is playable (its bots play
/// the kit since Phase 3 step c, ADR 0126) with the shared Break Free
/// closing its kit and its guide still unchecked until step f. Names and
/// shapes only, never numbers (the data is tuned).
#[test]
fn the_gladiator_data_holds_its_kit_file() {
    let data = CombatData::embedded();
    let file = data.class_of(Class::Gladiator).unwrap();
    let (abilities, passives) = kit_file_names(GLADIATOR_KIT);
    assert_eq!(abilities.len(), 20, "{abilities:?}");
    assert_eq!(passives, ["Two-Handed Arc", "Spectacle"]);
    // Every kit ability but the shared Break Free (combat.toml) is the
    // class's own, in the kit file's order.
    let own: Vec<&str> = file.abilities.iter().map(|a| a.name.as_str()).collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    assert!(abilities.contains(&"Break Free (shared)"));
    assert_eq!(
        data.shared()
            .map(|spell| data.ability(spell).name.as_str())
            .collect::<Vec<_>>(),
        ["Break Free"]
    );
    // Spectacle is a passive of the class; Two-Handed Arc is its weapon
    // and the Momentum each swing grants.
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Spectacle"]);
    assert_eq!(file.auto_attack.weapon, Weapon::TwoHanded);
    assert!(
        file.resources
            .iter()
            .flat_map(|resource| &resource.gains)
            .any(|gain| gain.trigger == GainTrigger::OnSwing && gain.amount > 0)
    );
    // No fixture leaks in, and every ability carries its presentation.
    let fixture_ids: Vec<&str> = [Class::Test, Class::TestMelee]
        .into_iter()
        .flat_map(|class| &data.class_of(class).unwrap().abilities)
        .map(|ability| ability.id.as_str())
        .collect();
    for ability in &file.abilities {
        assert!(!ability.id.starts_with("test_"), "{}", ability.id);
        assert!(
            !fixture_ids.contains(&ability.id.as_str()),
            "{}",
            ability.id
        );
        assert_eq!(ability.school, "Martial", "{}", ability.id);
        assert!(ability.icon_id.is_some(), "{}", ability.id);
        assert!(ability.vfx_id.is_some(), "{}", ability.id);
        assert!(ability.tooltip.is_some(), "{}", ability.id);
    }
    // Its icons (step d): every passive, the weapon attack (Two-Handed
    // Arc) and the class emblem name one.
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    assert!(file.attack.as_ref().is_some_and(|a| a.icon_id.is_some()));
    assert!(file.emblem.is_some());
    // Playable and offered: its own kit closed by the shared Break Free,
    // the guide complete and checked against the kit (step f).
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Gladiator) && data.is_offered(Class::Gladiator));
    let kit = data.kit_of(Class::Gladiator);
    assert_eq!(kit.len(), file.abilities.len() + 1);
    assert_eq!(
        kit.last().map(|&spell| data.ability(spell).id.as_str()),
        Some("break_free")
    );
    assert!(file.guide.checked);
}
