//! The Plague Doctor's guide against its data.

use super::*;

/// The PlagueDoctor's guide (Phase 3 step f, ADR 0124) says what its data
/// does: both resources' bounds, Mana's regeneration, the free basic
/// spell, every Toxicity gain and its drain, the strains' spreading, the
/// burst's stun, bell, half-cost Rupture and execute, the defensives'
/// numbers, the reset's slow and heal, and the windows the counterplay
/// names. A retune that leaves one of its typed numbers stale fails here.
#[test]
fn the_plaguedoctor_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::PlagueDoctor).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let has = |text: &str, phrase: &str| {
        assert!(text.contains(phrase), "{phrase:?} in {text:?}");
    };
    let seconds = |ms: u32| {
        assert_eq!(ms % 1_000, 0, "{ms} ms is whole seconds in the guide");
        ms / 1_000
    };
    let resource = |id: &str| class.resources.iter().find(|r| r.id == id).unwrap();
    let (mana, toxicity) = (resource("Mana"), resource("Toxicity"));
    // Mana: bounds, a full start, its regeneration a second; Bile Needle
    // free.
    assert_eq!(mana.start, mana.max, "the guide says full at the start");
    let per_second =
        |rate: Option<Rate>| rate.map(|r| f64::from(r.amount) * 1_000.0 / f64::from(r.every_ms));
    let fighting = per_second(mana.regen).unwrap();
    let rested = per_second(mana.regen_out_of_combat).unwrap();
    has(
        &guide.resource,
        &format!(
            "Mana 0–{}, starts full, +{fighting} a second in combat, +{rested} out of it",
            mana.max
        ),
    );
    assert_eq!(ability("bile_needle").resource_cost, 0);
    has(&guide.resource, "Bile Needle is free");
    // Toxicity: the builders' own gains, the strain tick and jump rules,
    // the drain.
    let gain = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::GainResource {
                    resource, amount, ..
                } if resource == "Toxicity" => Some(*amount),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id}: Toxicity"))
    };
    let tick = toxicity
        .gains
        .iter()
        .find(|g| g.trigger == GainTrigger::OnDotTick)
        .unwrap();
    assert_eq!(tick.abilities, ["toxic_dart", "wasting_ague"]);
    let jump = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::ResourceGain { resource, gain }
                if resource == "Toxicity" && gain.trigger == GainTrigger::OnStrainJump =>
            {
                Some(gain)
            }
            _ => None,
        })
        .unwrap();
    let decay = toxicity.decay.unwrap();
    assert_eq!(decay.when, DecayWhen::NoDamageDealt);
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    for phrase in [
        format!("Toxicity 0–{}", toxicity.max),
        format!("Bile Needle +{}", gain("bile_needle")),
        format!("Toxic Dart +{}", gain("toxic_dart")),
        format!("strain tick +{}", tick.amount),
        format!("jump +{}", jump.amount),
        format!(
            "{} s without your damage −{} a second",
            seconds(decay.after_ms.unwrap()),
            decay.amount
        ),
    ] {
        has(&guide.resource, &phrase);
    }
    // The opener: both strains spread alike, as the guide says.
    let spread = ability("toxic_dart").spread.unwrap();
    let ague = ability("wasting_ague").spread.unwrap();
    assert_eq!(
        (spread.every_ms, spread.radius_mm, spread.max_hosts),
        (ague.every_ms, ague.radius_mm, ague.max_hosts)
    );
    has(
        &guide.opener,
        &format!(
            "within {} m of a carrier catch the strains every {} s, each on at most {} enemies at once",
            spread.radius_mm / 1_000,
            seconds(spread.every_ms),
            spread.max_hosts
        ),
    );
    // The burst: the bell's cooldown, time, damage and faster spreading,
    // the stun, Caustic Rupture's cost under the bell, the execute.
    let bell = ability("plague_bell");
    assert_eq!(bell.cooldown_ms, 120_000, "the guide says 2 minutes");
    let mut boost = None;
    let mut faster = None;
    let mut cut = None;
    for effect in &bell.effects {
        match effect {
            EffectData::DamageDone {
                percent,
                duration_ms,
                ..
            } => boost = Some((*percent, *duration_ms)),
            EffectData::ModifyAbilities {
                spread: Some(spread),
                ..
            } => faster = Some(*spread),
            EffectData::ModifyAbilities {
                resource: Some(resource),
                cost_percent,
                ..
            } if resource == "Toxicity" => cut = Some(*cost_percent),
            _ => {}
        }
    }
    let (percent, lasts) = boost.unwrap();
    let faster = faster.unwrap();
    assert_eq!(faster.every_ms, Some(1_000), "the guide says every second");
    let rupture = ability("caustic_rupture");
    assert_eq!(rupture.resource, "Toxicity");
    // Halved costs round down (the kit's proposed default).
    let under_bell = rupture.resource_cost * (100 - cut.unwrap().unsigned_abs()) / 100;
    let stun = ability("rigor_dart")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ApplyCC { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    let below = ability("mercy_dose")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    for phrase in [
        "Every 2 minutes".to_owned(),
        format!("Rigor Dart the kill target ({} s stun)", seconds(stun)),
        format!(
            "Plague Bell ({} s, +{percent}% damage, jumps every second within {} m)",
            seconds(lasts),
            faster.radius_mm.unwrap() / 1_000
        ),
        format!("Caustic Rupture at {under_bell} Toxicity"),
        format!("Mercy Dose under {below}%"),
    ] {
        has(&guide.burst, &phrase);
    }
    // The defensive trade: Mithridate's reduction and time, the Shroud's
    // Contamination.
    let mithridate = ability("mithridate")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::DamageTaken {
                percent,
                duration_ms,
                ..
            } => Some((*percent, *duration_ms)),
            _ => None,
        })
        .unwrap();
    let contaminated = ability("quarantine_shroud")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Proc { effects, .. } => effects.iter().find_map(|e| match e {
                EffectData::DamageDone { percent, .. } => Some(*percent),
                _ => None,
            }),
            _ => None,
        })
        .unwrap();
    for phrase in [
        format!(
            "{}% less damage for {} s",
            mithridate.0.unsigned_abs(),
            seconds(mithridate.1)
        ),
        format!("its strikers deal {}% less", contaminated.unsigned_abs()),
    ] {
        has(&guide.defensive, &phrase);
    }
    // The reset: Numbroot Dart's slow, Theriac's share of the pool.
    let slow = ability("numbroot_dart")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::MovementSpeed { percent, .. } => Some(*percent),
            _ => None,
        })
        .unwrap();
    let heal = ability("theriac")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    assert_eq!(heal * 100 % class.health_pool, 0);
    for phrase in [
        format!("Numbroot Dart ({}% slow)", slow.unsigned_abs()),
        format!(
            "Theriac ({}% of your health)",
            heal * 100 / class.health_pool
        ),
    ] {
        has(&guide.reset, &phrase);
    }
    // The counterplay: the spreading reach, the bell's window, the
    // school that holds the damage and the self-heal.
    assert_eq!(rupture.school, "Alchemy");
    assert_eq!(ability("theriac").school, "Alchemy");
    for phrase in [
        format!("more than {} m apart", spread.radius_mm / 1_000),
        format!("break sight for {} s", seconds(lasts)),
        "an Alchemy lockout stops its damage and self-heal".to_owned(),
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
