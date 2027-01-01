//! The Necromancer's guide and data against its kit file
//! (`docs/classes/necromancer.md`), the class redesign's (ADR 0231).

use super::*;

const NECROMANCER_KIT: &str = include_str!("../../../../../docs/classes/necromancer.md");

fn necromancer(data: &CombatData) -> &ClassData {
    data.class_of(Class::Necromancer).unwrap()
}

fn of<'a>(file: &'a ClassData, id: &str) -> &'a AbilityData {
    file.abilities
        .iter()
        .find(|ability| ability.id == id)
        .unwrap_or_else(|| panic!("{id}"))
}

/// The Necromancer's data holds every ability and passive of its kit file
/// by name and nothing else, in the kit file's order, and carries the
/// user's decisions for it as shapes: 18 spells of the Shadow or Necromancy
/// school; no unit, so nobody can target its Ghoul; curses Curse, fears and
/// the shield Magic, the rest undispellable or None; the two fears waiting
/// for the full 8 s. Its three counters and buffs (`passive = true`) are no
/// kit-file abilities. Names and shapes only, never numbers.
#[test]
fn the_necromancer_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = necromancer(data);
    let (abilities, passives) = kit_file_names(NECROMANCER_KIT);
    assert_eq!(abilities.len(), 19, "{abilities:?}");
    assert!(abilities.contains(&"Break Free (shared)"));
    let named = |passive: bool| -> Vec<&str> {
        file.abilities
            .iter()
            .filter(|a| a.passive == passive)
            .map(|a| a.name.as_str())
            .collect()
    };
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(named(false), expected);
    assert_eq!(passives, ["Ledger of Souls", "The Dirge", "Restless Soul"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    assert_eq!(
        named(true),
        ["Boneplate", "The Dirge", "Restless Soul", "Restless Soul"],
        "the resting stance, the counter, the proc and its buff"
    );
    assert!(file.units.is_empty(), "no pets");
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
    for ability in &file.abilities {
        assert_eq!(
            ability.icon_id.is_some(),
            // The resting stance stands among a unit's buffs.
            !ability.passive || ability.id == "boneplate",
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
            "soulwither" | "knell" | "burden" => DispelType::Curse,
            "inflict_dread" | "choir_of_the_unburied" | "wall_of_flesh" => DispelType::Magic,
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
    // Area control caps 3.
    for id in ["choir_of_the_unburied", "gravemire"] {
        assert_eq!(of(file, id).area.as_ref().unwrap().max_targets, 3, "{id}");
    }
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Necromancer) && data.is_offered(Class::Necromancer));
    assert!(file.guide.checked);
}

/// What the Necromancer's tooltips and guide type as plain numbers, against
/// its data: a retune that leaves one stale fails here.
#[test]
fn the_necromancer_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = necromancer(data);
    let guide = &class.guide;
    let says = |id: &str, phrase: String| {
        let tooltip = of(class, id).tooltip.as_deref().unwrap();
        assert!(tooltip.contains(&phrase), "{id}: {phrase:?} in {tooltip:?}");
    };
    let guides = |text: &str, phrase: String| {
        assert!(text.contains(&phrase), "{phrase:?} in {text:?}");
    };
    let seconds = |ms: u32| format!("{}", f64::from(ms) / 1_000.0);

    // Souls: how many, from what.
    let souls = &class.resources[0];
    assert!(souls.decay.is_none());
    let torn = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::ResourceGain { gain, .. }
                if gain.trigger == GainTrigger::OnBearing =>
            {
                Some(gain)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(torn.abilities, ["soulwither"]);
    let every = seconds(torn.every_ms.unwrap());
    says(
        "soulwither",
        format!("tears out a Soul every {every} seconds"),
    );
    let renew = of(class, "soulwither").renew.as_ref().unwrap();
    let within = seconds(renew.within_ms);
    says(
        "soulwither",
        format!("Renew it in its last {within} seconds to lose no time and gain 1 Soul"),
    );
    guides(
        &guide.resource,
        format!("Souls 0–{}, {} at the start", souls.max, souls.start),
    );
    guides(&guide.resource, format!("loses one to you every {every} s"));
    guides(
        &guide.resource,
        format!("Renewing Soulwither in its last {within} s"),
    );
    let one_soul = |effects: &[EffectData]| matches!(effects, [EffectData::GainResource { resource, amount: 1, .. }] if resource == "Souls");
    assert!(one_soul(&renew.effects));
    let [
        EffectData::Mark {
            duration_ms,
            on_dispel,
            ..
        },
    ] = &of(class, "knell").effects[..]
    else {
        panic!("Knell is one mark");
    };
    assert!(one_soul(on_dispel), "its tooltip and the guide say 1 Soul");
    guides(
        &guide.opener,
        format!("Fill Knell's {} s", seconds(*duration_ms)),
    );
    assert!(
        guide.counterplay.iter().any(
            |point| point.contains(&format!("before its {} s are over", seconds(*duration_ms)))
        )
    );

    // Soul Spike in Gravemire, the Ghoul's further bite.
    let share = of(class, "soul_spike").zone_share.as_ref().unwrap();
    assert_eq!(share.zone, "gravemire");
    says(
        "soul_spike",
        format!("everyone else in it takes {}% of the damage", share.percent),
    );
    let bite = of(class, "unleash_the_starved").on_spent.as_ref().unwrap();
    says(
        "unleash_the_starved",
        format!("bite again for {}", bite.damage),
    );

    // Coldstare's two shares.
    let power = |taken: bool| {
        class
            .passives
            .iter()
            .flat_map(|p| &p.effects)
            .find_map(|e| match e {
                PassiveEffectData::ResourcePower {
                    every: 1,
                    damage_done,
                    damage_taken,
                    ..
                } if taken == (*damage_taken != 0) => {
                    Some(if taken { -damage_taken } else { *damage_done })
                }
                _ => None,
            })
            .unwrap()
    };
    says(
        "coldstare",
        format!(
            "each Soul you hold means {}% less damage taken",
            power(true)
        ),
    );
    says(
        "coldstare",
        format!(
            "each Soul you hold means {}% more damage dealt",
            power(false)
        ),
    );
    guides(
        &guide.defensive,
        format!("each one is {}% less damage taken", power(true)),
    );

    // Ossuary.
    let [
        EffectData::RaiseWall {
            width_mm,
            rise_ms,
            duration_ms,
            health,
            blocks_walking: true,
            blocks_sight: true,
            ..
        },
    ] = of(class, "ossuary").effects[..]
    else {
        panic!("Ossuary raises one wall");
    };
    let health = format!("{},{:03} damage", health / 1_000, health % 1_000);
    says("ossuary", format!("{} m wide", width_mm / 1_000));
    says("ossuary", format!("{} seconds to rise", seconds(rise_ms)));
    says(
        "ossuary",
        format!("stands for {} seconds", seconds(duration_ms)),
    );
    says("ossuary", format!("breaks after {health}"));
    assert!(
        guide
            .counterplay
            .iter()
            .any(|point| point.contains(&health))
    );

    // The Dirge and Restless Soul, as their own tooltips say them.
    let [
        EffectData::Levels {
            max,
            cast_speed_percent,
            ..
        },
    ] = &of(class, "dirge").effects[..]
    else {
        panic!("the Dirge counts");
    };
    says(
        "dirge",
        format!("casts {}% faster. With {max}", cast_speed_percent[0]),
    );
    let [EffectData::Proc { chance_percent, .. }] = of(class, "restless_souls").effects[..] else {
        panic!("Restless Soul is a proc");
    };
    let [EffectData::ModifyAbilities { duration_ms, .. }] = of(class, "restless_soul").effects[..]
    else {
        panic!("its buff changes abilities");
    };
    says(
        "restless_souls",
        format!(
            "a {chance_percent}% chance that a Soul breaks loose for {} seconds",
            seconds(duration_ms)
        ),
    );

    // The burst comes every cooldown of the Ghoul and the Phylactery.
    for id in ["unleash_the_starved", "sealed_phylactery"] {
        guides(
            &guide.burst,
            format!("Every {} s", of(class, id).cooldown_ms / 1_000),
        );
    }
}
