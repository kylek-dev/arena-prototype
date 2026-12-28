//! The Wildkeeper's guide and data against its kit file
//! (`docs/classes/wildkeeper.md`).

use super::*;

/// The Wildkeeper's guide (Phase 3 step f, ADR 0124) says what its data
/// does: Life Essence's bounds, start and regeneration, Seedbloom's pulse
/// gain, Briarcut's and each bite's; Heartwood Mend's cast and Stand
/// Over's gate; Mossguard's reduction and time, Sink to the Roots' time
/// and the peels' caps; Pack Oath's cap and ring. A retune that leaves one
/// of its typed numbers stale fails here.
#[test]
fn the_wildkeeper_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Wildkeeper).unwrap();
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
    let contains = |text: &str, phrase: &str| {
        assert!(text.contains(phrase), "{phrase:?} in {text:?}");
    };
    // Resource: Life Essence's bounds, start and regeneration, the gains.
    let essence = &class.resources[0];
    assert_eq!(essence.id, "LifeEssence");
    let regen = essence.regen.unwrap();
    let rested = essence.regen_out_of_combat.unwrap();
    assert_eq!(1_000 % rested.every_ms, 0, "the guide says a second");
    let gain = |trigger: GainTrigger| {
        essence
            .gains
            .iter()
            .find(|gain| gain.trigger == trigger)
            .unwrap()
    };
    let pulse = gain(GainTrigger::OnHealTick);
    assert_eq!(pulse.abilities, ["seedbloom"]);
    let bite = gain(GainTrigger::OnPetHit).amount;
    let briarcut = ability("briarcut")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::GainResource { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    for phrase in [
        format!(
            "Life Essence 0–{}, {} at the start, +{} every {} s in combat, +{} a second out of it",
            essence.max,
            essence.start,
            regen.amount,
            seconds(regen.every_ms),
            rested.amount * (1_000 / rested.every_ms)
        ),
        format!("Seedbloom pulses that heal +{}", pulse.amount),
        format!("Briarcut +{briarcut}"),
        format!("each hound bite +{bite}"),
    ] {
        contains(&guide.resource, &phrase);
    }
    // The burst: Heartwood Mend's cast, Stand Over's gate.
    let mend = seconds(ability("heartwood_mend").cast_time_ms);
    let below = ability("stand_over")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    for phrase in [
        format!("Heartwood Mend ({mend} s)"),
        format!("Stand Over below {below}%"),
    ] {
        contains(&guide.burst, &phrase);
    }
    // The defensive trade: Mossguard, Sink to the Roots, the peels' caps.
    let (moss, moss_ms) = ability("mossguard")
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
        .unwrap();
    let sink = ability("sink_to_the_roots")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Immunity { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    let cap = |id: &str| ability(id).area.as_ref().unwrap().max_targets;
    assert_eq!(cap("bristling_howl"), cap("heaving_roots"));
    for phrase in [
        format!("Mossguard ({moss}%, {} s)", seconds(moss_ms)),
        format!("Sink to the Roots ({} s)", seconds(sink)),
        format!(
            "Bristling Howl and Heaving Roots each peel up to {}",
            cap("heaving_roots")
        ),
    ] {
        contains(&guide.defensive, &phrase);
    }
    // Pack Oath's cap and ring, Heartwood Mend's cast in the counterplay.
    let oath = ability("pack_oath").area.as_ref().unwrap();
    let ring = crate::tooltip::radius_mm(&oath.shape).unwrap() / 1_000;
    let said = |points: &[String], phrase: &str| {
        assert!(
            points.iter().any(|point| point.contains(phrase)),
            "{phrase:?} in {points:?}"
        );
    };
    said(
        &guide.counterplay,
        &format!(
            "Pack Oath heals {} inside the hound's {ring} m ring",
            oath.max_targets
        ),
    );
    said(
        &guide.counterplay,
        &format!("Interrupt Heartwood Mend's {mend} s cast"),
    );
    said(
        &guide.strengths,
        &format!("a group heal for {}", oath.max_targets),
    );
}

/// The Wildkeeper's kit file (Phase 3a).
const WILDKEEPER_KIT: &str = include_str!("../../../../../docs/classes/wildkeeper.md");

/// The Wildkeeper's data holds every ability and passive of its kit file
/// by name and nothing else: Nature or Beast (the hound commands), an icon
/// and a tooltip each, no weapon blow; Briarcut is the attack; the hound is
/// a companion raised by The Rootbound Hound with Harry's bite its passive
/// ability; Through the Hound holds no modifier (its rule is the relays on
/// the four single-target heals); the hound commands are usable while
/// silenced; the hound's effects, Sink to the Roots and Stand Over are
/// undispellable and every other lasting Nature effect is Magic (decided
/// 2026-12-14, proposed). Playable (its bots play the kit, ADR 0126), its
/// guide checked in step f. Names and shapes only, never numbers.
#[test]
fn the_wildkeeper_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Wildkeeper).unwrap();
    let (abilities, passives) = kit_file_names(WILDKEEPER_KIT);
    assert_eq!(abilities.len(), 22, "{abilities:?}");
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
    assert_eq!(passives, ["The Rootbound Hound", "Through the Hound"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    let hidden: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| a.passive)
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(hidden, ["Harry"], "Harry's slowing bite");
    assert!(
        file.passives[1].kit_rule && file.passives[1].effects.is_empty(),
        "Through the Hound"
    );
    assert_eq!(file.auto_attack.weapon, Weapon::None);
    assert_eq!(
        file.attack
            .as_ref()
            .and_then(|attack| attack.spell.as_deref()),
        Some("briarcut")
    );
    assert_eq!(file.units.len(), 1);
    assert!(file.units[0].companion.is_some() && file.units[0].guard.is_some());
    assert!(file.emblem.is_some());
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    let undispellable = [
        "stand_over",
        "bowl_over",
        "bristling_howl",
        "send_the_hound",
        "sink_to_the_roots",
        "harry_bite",
    ];
    let commands = [
        "sharp_bark",
        "bowl_over",
        "bristling_howl",
        "send_the_hound",
        "gnaw_away",
    ];
    for ability in &file.abilities {
        assert_eq!(
            ability.icon_id.is_some(),
            !ability.passive,
            "{}",
            ability.id
        );
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        assert!(!ability.weapon, "{}", ability.id);
        let command = commands.contains(&ability.id.as_str());
        let school = if command || ability.id == "harry_bite" {
            "Beast"
        } else {
            "Nature"
        };
        assert_eq!(ability.school, school, "{}", ability.id);
        if command {
            assert!(
                ability
                    .usable_while
                    .iter()
                    .any(|c| format!("{c:?}") == "Silence"),
                "{}",
                ability.id
            );
        }
        if ability.leaves().iter().any(|leaf| leaf.lasts()) {
            let wanted = if undispellable.contains(&ability.id.as_str()) {
                DispelType::Undispellable
            } else {
                DispelType::Magic
            };
            assert_eq!(ability.dispel, Some(wanted), "{}", ability.id);
        }
    }
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Wildkeeper) && data.is_offered(Class::Wildkeeper));
    assert!(file.guide.checked, "checked in step f");
}
