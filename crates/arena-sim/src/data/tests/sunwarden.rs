//! The Sunwarden's guide and data against its kit file
//! (`docs/classes/sunwarden.md`).

use super::*;

const SUNWARDEN_KIT: &str = include_str!("../../../../../docs/classes/sunwarden.md");

fn file() -> &'static ClassData {
    CombatData::embedded().class_of(Class::Sunwarden).unwrap()
}

fn ability(id: &str) -> &'static AbilityData {
    file()
        .abilities
        .iter()
        .find(|ability| ability.id == id)
        .unwrap_or_else(|| panic!("{id}"))
}

/// The Sunwarden's guide (ADR 0124) against its data: every number typed in
/// it, so a retune that leaves one stale fails here.
#[test]
fn the_sunwarden_guide_matches_its_data() {
    let guide = &file().guide;
    assert!(guide.checked);
    let heat = &file().resources[0];
    let gain = |id: &str| {
        heat.gains
            .iter()
            .find(|gain| gain.abilities.iter().any(|of| of == id))
            .unwrap_or_else(|| panic!("{id}: Heat"))
            .amount
    };
    let swing = heat
        .gains
        .iter()
        .find(|gain| gain.trigger == GainTrigger::OnSwing)
        .unwrap()
        .amount;
    let effects = || file().passives.iter().flat_map(|passive| &passive.effects);
    let (every, more) = effects()
        .find_map(|effect| match effect {
            PassiveEffectData::ResourcePower {
                every, damage_done, ..
            } => Some((*every, *damage_done)),
            _ => None,
        })
        .unwrap();
    let burns = effects()
        .find_map(|effect| match effect {
            PassiveEffectData::Threshold { at_least, .. } => Some(*at_least - 1),
            _ => None,
        })
        .unwrap();
    let needs = ability("searbrand")
        .conditions
        .iter()
        .find_map(|condition| match condition {
            ConditionData::CasterResource { at_least, .. } => Some(*at_least - 1),
            _ => None,
        })
        .unwrap();
    let below = ability("sundown")
        .effects
        .iter()
        .find_map(|effect| match effect {
            EffectData::Conditional {
                condition: ConditionData::TargetHealthBelow { percent },
                ..
            } => Some(*percent),
            _ => None,
        })
        .unwrap();
    let (held, lasts) = ability("molten_vigil")
        .effects
        .iter()
        .find_map(|effect| match effect {
            EffectData::ResourceRates {
                min_held,
                duration_ms,
                ..
            } => Some((*min_held, *duration_ms / 1_000)),
            _ => None,
        })
        .unwrap();
    let least = ability("anvilfall").spend_all.as_ref().unwrap().min;
    let renew = ability("slagburn").renew.as_ref().unwrap().within_ms / 1_000;
    assert_eq!(gain("anvil_blow"), gain("thrown_hammer"));
    for (line, phrases) in [
        (
            &guide.resource,
            vec![
                format!("swings +{swing}"),
                format!("Anvil Blow and Thrown Hammer +{}", gain("anvil_blow")),
                format!("Chainsweep +{}", gain("chainsweep")),
                format!("Crucible Blow +{}", gain("crucible_blow")),
                format!("Slagburn +{} a second", gain("slagburn")),
                format!("Every {every} Heat is {more}% more damage"),
                format!("Above {burns} you burn"),
            ],
        ),
        (&guide.opener, vec![format!("above {needs} Heat")]),
        (
            &guide.burst,
            vec![
                format!("at {held} Heat for {lasts} seconds"),
                format!("Sundown hits hardest below {below}% health"),
            ],
        ),
        (
            &guide.defensive,
            vec![
                format!("more above {burns} Heat"),
                format!("for {least} Heat or more"),
            ],
        ),
        (&guide.reset, vec![format!("its last {renew} seconds")]),
    ] {
        for phrase in phrases {
            assert!(line.contains(&phrase), "{phrase:?} in {line:?}");
        }
    }
    assert!(
        guide
            .weaknesses
            .iter()
            .any(|point| point.contains(&format!("above {burns} Heat")))
    );
}

/// The data holds every ability and passive of the kit file by name, in its
/// order, and nothing else; hammer and chain are weapon blows of the Weapon
/// school and everything else is a Radiant spell.
#[test]
fn the_sunwarden_data_holds_its_kit_file() {
    let data = CombatData::embedded();
    let (abilities, passives) = kit_file_names(SUNWARDEN_KIT);
    assert_eq!(abilities.len(), 15, "{abilities:?}");
    assert_eq!(abilities.last(), Some(&"Break Free (shared)"));
    let own: Vec<&str> = file()
        .abilities
        .iter()
        .filter(|a| !a.passive)
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(own, abilities[..14]);
    let names: Vec<&str> = file().passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    assert_eq!(passives, ["Heat", "Tempering", "White Heat"]);
    let hidden: Vec<&str> = file()
        .abilities
        .iter()
        .filter(|a| a.passive)
        .map(|a| a.id.as_str())
        .collect();
    assert_eq!(
        hidden,
        ["overheat", "tempering", "white_heat_flare", "white_heat"]
    );
    assert_eq!(file().auto_attack.weapon, Weapon::TwoHanded);
    assert!(file().attack.as_ref().is_some_and(|attack| attack.weapon));
    assert!(file().emblem.is_some());
    assert!(file().passives.iter().all(|p| p.icon_id.is_some()));
    let mut icons = Vec::new();
    for ability in &file().abilities {
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        assert_eq!(
            ability.icon_id.is_some(),
            !ability.passive,
            "{}",
            ability.id
        );
        icons.extend(ability.icon_id.as_deref());
        assert_eq!(
            (ability.school.as_str(), ability.weapon),
            if ability.weapon {
                ("Weapon", true)
            } else {
                ("Radiant", false)
            },
            "{}",
            ability.id
        );
    }
    icons.sort_unstable();
    icons.dedup();
    assert_eq!(icons.len(), 14, "no two spells share an icon");
    assert!(file().playable && !file().fixture);
    assert!(data.is_playable(Class::Sunwarden) && data.is_offered(Class::Sunwarden));
}
