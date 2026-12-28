//! The Tidesinger's guide and data against its kit file
//! (`docs/classes/tidesinger.md`).

use super::*;

/// The Tidesinger's kit file (Phase 3a).
const TIDESINGER_KIT: &str = include_str!("../../../../../docs/classes/tidesinger.md");

/// The Tidesinger's data holds every ability and passive of its kit file
/// by name and nothing else (Phase 3 slice 1): an icon and a tooltip each,
/// no weapon blow; Saltlash is the attack; Tide and Song schools as the
/// kit file says, every damage effect Water; crowd control, slows and
/// buffs Magic, Sink Beneath None (proposed, to confirm); Breakwater Veil
/// and Drawn Ashore on allies only (decision 3); Rolling Breaker's damage
/// on its cast target only (decision 5); Spindrift Ring pushes 2, the area
/// heals and peels reach 3, Clearing Refrain 2; no cleanse lifts crowd
/// control but roots; Floodtide Canticle a standing channel that cleanses
/// and builds 20 Cadence on completion; Call and Response the passive.
/// Playable (its bots play the kit, ADR 0126), its guide checked in step
/// f. Names and shapes only, never numbers.
#[test]
fn the_tidesinger_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Tidesinger).unwrap();
    let (abilities, passives) = kit_file_names(TIDESINGER_KIT);
    assert_eq!(abilities.len(), 23, "{abilities:?}");
    assert!(abilities.contains(&"Break Free (shared)"));
    let own: Vec<&str> = file.abilities.iter().map(|a| a.name.as_str()).collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    assert_eq!(passives, ["Call and Response"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    assert_eq!(file.auto_attack.weapon, Weapon::None);
    assert_eq!(
        file.attack
            .as_ref()
            .and_then(|attack| attack.spell.as_deref()),
        Some("saltlash")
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
    let song = [
        "lilting_rill",
        "floodtide_canticle",
        "drowned_note",
        "sunken_bell",
        "shoalsleep_air",
        "flowing_stride",
        "clearwater_rinse",
        "clearing_refrain",
    ];
    for ability in &file.abilities {
        assert!(ability.icon_id.is_some(), "{}", ability.id);
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        assert!(!ability.weapon, "{}", ability.id);
        let school = if song.contains(&ability.id.as_str()) {
            "Song"
        } else {
            "Tide"
        };
        assert_eq!(ability.school, school, "{}", ability.id);
        for leaf in ability.leaves() {
            if let EffectData::Damage { categories, .. }
            | EffectData::DamageOverTime { categories, .. } = leaf
            {
                assert_eq!(
                    categories.to_vec(),
                    [DamageCategory::Water],
                    "{}",
                    ability.id
                );
            }
            if !leaf.lasts() {
                continue;
            }
            let wanted = if ability.id == "sink_beneath" {
                DispelType::Undispellable
            } else {
                DispelType::Magic
            };
            assert_eq!(
                leaf.own_dispel().or(ability.dispel),
                Some(wanted),
                "{}",
                ability.id
            );
        }
        // No cleanse of hers lifts crowd control but roots.
        let cleanses = ability.effects.iter().chain(
            ability
                .channel
                .iter()
                .flat_map(|channel| channel.on_complete.iter()),
        );
        for effect in cleanses {
            if let EffectData::Cleanse {
                include_control, ..
            } = effect
            {
                assert!(!include_control, "{}", ability.id);
            }
        }
    }
    // Allies only (decision 3; the save's own gate).
    for id in ["breakwater_veil", "drawn_ashore"] {
        assert_eq!(ability(id).target_type, TargetType::FriendlyNotSelf, "{id}");
    }
    // Rolling Breaker: its damage on the cast target alone (decision 5).
    assert!(
        ability("rolling_breaker")
            .effects
            .iter()
            .any(|effect| matches!(
                effect,
                EffectData::Conditional { condition, .. }
                    if matches!(condition, ConditionData::IsCastTarget)
            ))
    );
    // Area caps: the heals and peels 3, Spindrift Ring 2 (the kit's header
    // fixed), Clearing Refrain 2.
    for (id, cap) in [
        ("brimwater", 3),
        ("floodtide_canticle", 3),
        ("dragging_eddy", 3),
        ("rolling_breaker", 3),
        ("spindrift_ring", 2),
        ("clearing_refrain", 2),
    ] {
        assert_eq!(ability(id).area.as_ref().unwrap().max_targets, cap, "{id}");
    }
    // Floodtide Canticle: a standing channel that cleanses one effect each
    // on completion and builds Cadence then.
    let floodtide = ability("floodtide_canticle");
    assert!(!floodtide.cast_while_moving);
    assert!(floodtide.channel.as_ref().is_some_and(|channel| {
        channel
            .on_complete
            .iter()
            .any(|effect| matches!(effect, EffectData::Cleanse { max: Some(1), .. }))
    }));
    assert!(
        file.resources[0]
            .gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnSpellCompleted
                && gain.abilities == ["floodtide_canticle"])
    );
    // Sink Beneath: immune to damage and control, no casting, Cadence held.
    assert!(
        ability("sink_beneath")
            .effects
            .iter()
            .any(|effect| matches!(
                effect,
                EffectData::Immunity {
                    cannot_cast: true,
                    ..
                }
            ))
    );
    assert!(
        ability("sink_beneath")
            .effects
            .iter()
            .any(|effect| matches!(
                effect,
                EffectData::ResourceRates {
                    gain_percent: -100,
                    pause_decay: true,
                    ..
                }
            ))
    );
    // Call and Response: the beat.
    assert!(file.passives[0].effects.iter().any(|effect| matches!(
        effect,
        PassiveEffectData::ResourceGain { resource, gain }
            if resource == "Cadence" && gain.trigger == GainTrigger::OnBeat
    )));
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Tidesinger) && data.is_offered(Class::Tidesinger));
    assert!(file.guide.checked, "checked in step f");
}

/// The Tidesinger's guide (Phase 3 step f, ADR 0124) says what its data
/// does: Cadence's bounds and start, Lilting Rill's gain, the beat's window
/// and gain (Call and Response), the decay's pause and rate; Mounting
/// Swell's cost and Floodtide Canticle's channel; Nacre Mantle's reduction
/// and time, Sink Beneath's time, Clearwater Rinse's cooldown and count.
/// A retune that leaves one of its typed numbers stale fails here.
#[test]
fn the_tidesinger_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Tidesinger).unwrap();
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
    // Resource: Cadence's bounds and start, Lilting Rill's gain, the beat,
    // the decay.
    let cadence = &class.resources[0];
    assert_eq!(cadence.id, "Cadence");
    let rill = ability("lilting_rill")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::GainResource { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    let (beat, window) = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::ResourceGain { gain, .. } if gain.trigger == GainTrigger::OnBeat => {
                Some((gain.amount, gain.window_ms.unwrap()))
            }
            _ => None,
        })
        .unwrap();
    let decay = cadence.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::NoSpellCompleted);
    let after = seconds(decay.after_ms.unwrap());
    for phrase in [
        format!("Cadence 0–{}, {} at the start", cadence.max, cadence.start),
        format!("(Lilting Rill +{rill})"),
        format!(
            "a spell within {} s of one of the other school is on the beat, +{beat}",
            seconds(window)
        ),
        format!(
            "After {after} s with no spell completed it drops {} a second",
            decay.amount
        ),
    ] {
        contains(&guide.resource, &phrase);
    }
    // The burst: Mounting Swell's cost, Floodtide Canticle's channel.
    let swell = ability("mounting_swell");
    assert_eq!(swell.resource, "Cadence");
    let floodtide = ability("floodtide_canticle");
    assert!(floodtide.channel.is_some());
    let channel = seconds(floodtide.cast_time_ms);
    for phrase in [
        format!("Mounting Swell ({} Cadence)", swell.resource_cost),
        format!("Floodtide Canticle ({channel} s)"),
    ] {
        contains(&guide.burst, &phrase);
    }
    // The defensive trade: Nacre Mantle's reduction and time, Sink
    // Beneath's immunity, Clearwater Rinse's cooldown.
    let (nacre, nacre_ms) = ability("nacre_mantle")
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
    let sink = ability("sink_beneath")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Immunity { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    let rinse = ability("clearwater_rinse");
    let rinse_max = rinse
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Cleanse { max: Some(max), .. } => Some(*max),
            _ => None,
        })
        .unwrap();
    let every = seconds(rinse.cooldown_ms);
    for phrase in [
        format!("Nacre Mantle ({nacre}%, {} s)", seconds(nacre_ms)),
        format!("Sink Beneath (immune, {} s)", seconds(sink)),
        format!("Clearwater Rinse every {every} s"),
    ] {
        contains(&guide.defensive, &phrase);
    }
    // Strengths: the Rinse's count and cooldown; weaknesses: the channel.
    assert!(
        guide
            .strengths
            .iter()
            .any(|point| point.contains(&format!("up to {rinse_max} effects every {every} s"))),
        "{:?}",
        guide.strengths
    );
    assert!(
        guide
            .weaknesses
            .iter()
            .any(|point| point.contains(&format!("a {channel} s channel"))),
        "{:?}",
        guide.weaknesses
    );
}
