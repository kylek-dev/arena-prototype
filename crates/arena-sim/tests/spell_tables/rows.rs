//! One row of the table: an ability, its area, a class guide, a resource.

use super::*;

/// The icon an ability shows: its own `icon_id`, or for a passive's hidden
/// ability (`passive = true`) that names none, the icon of the passive that
/// bears it (its `Proc`, `Threshold` or `Levels` ability, or what its
/// proc gives): Sun Tithe's procs show
/// Sun Tithe.
pub(super) fn icon_of<'a>(
    owner: Option<&'a data::ClassData>,
    ability: &'a AbilityData,
) -> Option<&'a str> {
    ability.icon_id.as_deref().or_else(|| {
        if !ability.passive {
            return None;
        }
        let owner = owner?;
        // The buff a passive's proc gives is the passive's too (Restless
        // Soul, ADR 0231).
        let proc_gives = |id: &String| {
            owner
                .abilities
                .iter()
                .filter(|bearer| bearer.id == *id)
                .flat_map(|bearer| &bearer.effects)
                .any(|effect| {
                    matches!(effect, data::EffectData::Proc { effects, .. } if effects.iter().any(
                        |given| matches!(given, data::EffectData::ApplyAura { ability: of, .. } if *of == ability.id),
                    ))
                })
        };
        owner
            .passives
            .iter()
            .find(|passive| {
                passive.effects.iter().any(|effect| match effect {
                    data::PassiveEffectData::Proc { ability: id } => {
                        *id == ability.id || proc_gives(id)
                    }
                    data::PassiveEffectData::Threshold { ability: id, .. }
                    | data::PassiveEffectData::Levels { ability: id } => *id == ability.id,
                    _ => false,
                })
            })
            .and_then(|passive| passive.icon_id.as_deref())
    })
}

pub(super) fn row(
    index: usize,
    class: Option<&str>,
    ability: &AbilityData,
    icon: Option<&str>,
) -> String {
    let target = match ability.target_type {
        TargetType::Enemy => "Enemy",
        TargetType::Friendly => "Friendly",
        TargetType::FriendlyNotSelf => "FriendlyNotSelf",
        TargetType::EnemyOrFriendly => "EnemyOrFriendly",
        TargetType::EnemyOrFriendlyNotSelf => "EnemyOrFriendlyNotSelf",
        TargetType::SelfTarget => "Self",
        TargetType::Ground => "Ground",
        TargetType::BondPartner => "BondPartner",
    };
    // A ground spell's circle at its point (ADR 0101), for its tooltip and
    // the client's reticle.
    let ground_radius = match ability.area.as_ref().map(|area| &area.shape) {
        Some(data::ShapeData::AtPoint { radius_mm }) => radius_mm.to_string(),
        _ => "null".to_owned(),
    };
    let gcd = match ability.gcd {
        Gcd::Normal => "Normal",
        Gcd::Off => "Off",
        Gcd::Custom => "Custom",
    };
    let gcd_ms = ability
        .gcd_ms
        .map_or_else(|| "null".to_owned(), |ms| ms.to_string());
    let effects: Vec<_> = ability.effects.iter().map(effect).collect();
    let conditions: Vec<_> = ability.conditions.iter().map(condition).collect();
    // Health costs, spend-all finishers and passive abilities (ADR 0108),
    // written only when set.
    let mut resources = String::new();
    if ability.health_cost > 0 {
        let _ = writeln!(resources, "    healthCost: {},", ability.health_cost);
    }
    if let Some(spend) = &ability.spend_all {
        let refund = spend.refund.as_ref().map_or(String::new(), |refund| {
            format!(
                ", refund: {{ resource: {}, amount: {}, per: {} }}",
                quote(&refund.resource),
                refund.amount,
                refund.per
            )
        });
        let _ = writeln!(
            resources,
            "    spendAll: {{ resource: {}, min: {}{refund} }},",
            quote(&spend.resource),
            spend.min
        );
    }
    if ability.passive {
        resources.push_str("    passive: true,\n");
    }
    if let Some(uses) = &ability.summons {
        let consume = if uses.consume_all {
            "\"all\"".to_owned()
        } else {
            uses.consume.to_string()
        };
        let share = if uses.share { ", share: true" } else { "" };
        let _ = writeln!(
            resources,
            "    summons: {{ unit: {}, atLeast: {}, consume: {consume}{share} }},",
            quote(&uses.unit),
            uses.at_least
        );
    }
    // Stealth rules of the ability (ADR 0112), written only when set.
    if ability.keeps_stealth {
        resources.push_str("    keepsStealth: true,\n");
    }
    if ability.instant_in_stealth {
        resources.push_str("    instantInStealth: true,\n");
    }
    if let Some(ms) = ability.combat_cooldown_ms {
        let _ = writeln!(resources, "    combatCooldownMs: {ms},");
    }
    // Cancelling and toggles (ADR 0146), written only when set.
    if ability.no_cancel {
        resources.push_str("    noCancel: true,\n");
    }
    if let Some(toggle) = &ability.toggle {
        let _ = writeln!(
            resources,
            "    toggle: {{ afterMs: {}, cooldownMs: {}, icon: {} }},",
            toggle.after_ms,
            toggle.cooldown_ms,
            toggle.icon_id.as_deref().map_or("null".to_owned(), quote),
        );
    }
    // Tags, charges and cooldown rules (ADR 0114), written only when set.
    if !ability.tags.is_empty() {
        let _ = writeln!(resources, "    tags: {},", keys(&ability.tags));
    }
    if let Some(charges) = ability.charges {
        let _ = writeln!(resources, "    charges: {charges},");
    }
    if let Some(shared) = &ability.shared_cooldown {
        let _ = writeln!(
            resources,
            "    sharedCooldown: {{ abilities: {}, ms: {} }},",
            keys(&shared.abilities),
            shared.ms
        );
    }
    if let Some(refund) = ability.refund_on_kill {
        let _ = writeln!(
            resources,
            "    refundOnKill: {{ withinMs: {} }},",
            refund.within_ms
        );
    }
    if let Some(id) = &ability.free_at_aura {
        let _ = writeln!(resources, "    freeAtAura: {},", quote(id));
    }
    // A channel (ADR 0115): its pulses, its walking speed, whether its
    // pulses follow the caster, and its effects on completion.
    if let Some(channel) = &ability.channel {
        let on_complete: Vec<_> = channel.on_complete.iter().map(effect).collect();
        let _ = writeln!(
            resources,
            "    channel: {{ pulses: {}, movePercent: {}, follow: {}, onComplete: [{}] }},",
            channel.pulses,
            channel.move_percent.unwrap_or(100),
            channel.follow,
            on_complete.join(", ")
        );
    }
    // A spreading strain (ADR 0116): its pulse, reach, host cap and the
    // most time a copy keeps.
    if let Some(spread) = &ability.spread {
        let copy = spread
            .copy_max_ms
            .map_or_else(String::new, |ms| format!(", copyMaxMs: {ms}"));
        let _ = writeln!(
            resources,
            "    spread: {{ everyMs: {}, radiusMm: {}, maxHosts: {}{copy} }},",
            spread.every_ms, spread.radius_mm, spread.max_hosts
        );
    }
    // A renewal: how near its end, and what it gives the caster.
    if let Some(renew) = &ability.renew {
        let gives: Vec<_> = renew.effects.iter().map(effect).collect();
        let _ = writeln!(
            resources,
            "    renew: {{ withinMs: {}, effects: [{}] }},",
            renew.within_ms,
            gives.join(", ")
        );
    }
    // Further hits (ADR 0231).
    if let Some(rule) = &ability.on_spent {
        let _ = writeln!(
            resources,
            "    onSpent: {{ resource: {}, damage: {} }},",
            quote(&rule.resource),
            rule.damage
        );
    }
    if let Some(share) = &ability.zone_share {
        let _ = writeln!(
            resources,
            "    zoneShare: {{ zone: {}, percent: {}, maxTargets: {} }},",
            quote(&share.zone),
            share.percent,
            share.max_targets
        );
    }
    // The caster's ground anchors it uses (ADR 0117).
    if let Some(rule) = &ability.anchor {
        let _ = writeln!(
            resources,
            "    anchor: {{ kind: {}, pick: {}, withinMm: {}, from: {}, consume: {}, required: {} }},",
            quote(&rule.kind),
            quote(&format!("{:?}", rule.pick)),
            rule.within_mm,
            quote(&format!("{:?}", rule.from)),
            rule.consume,
            rule.required
        );
    }
    // Relayed through the caster's companion (ADR 0111).
    if let Some(relay) = &ability.relay {
        let range = if relay.range_mm > 0 {
            format!(", rangeMm: {}", relay.range_mm)
        } else {
            String::new()
        };
        let _ = writeln!(
            resources,
            "    relay: {{ unit: {}, mode: {}{range} }},",
            quote(&relay.unit),
            quote(&format!("{:?}", relay.mode))
        );
    }
    // Its area (ADR 0100, 0102): shape, side, cap, telegraph and zone, for
    // the tooltip (ADR 0121).
    if let Some(area) = &ability.area {
        let _ = writeln!(resources, "    area: {},", area_row(area));
    }
    // Its tooltip template (ADR 0121), filled by the page.
    if let Some(template) = &ability.tooltip {
        let _ = writeln!(resources, "    tooltip: {},", quote(template));
    }
    format!(
        "  {{\n    id: {},\n    index: {index},\n    name: {},\n    icon: {},\n    class: {},\n    target: \"{target}\",\n    resource: {},\n    cost: {},\n{resources}    castMs: {},\n    cooldownMs: {},\n    gcd: \"{gcd}\",\n    gcdMs: {gcd_ms},\n    rangeMm: {},\n    minRangeMm: {},\n    groundRadiusMm: {ground_radius},\n    castWhileMoving: {},\n    school: {},\n    weapon: {},\n    dispel: {},\n    usableWhile: [{}],\n    conditions: [{}],\n    effects: [\n{}\n    ],\n  }},\n",
        quote(&ability.id),
        quote(&ability.name),
        icon.map_or_else(|| "null".to_owned(), quote),
        class.map_or_else(|| "null".to_owned(), quote),
        quote(&ability.resource),
        ability.resource_cost,
        ability.cast_time_ms,
        ability.cooldown_ms,
        ability.range_mm,
        ability.min_range_mm,
        ability.cast_while_moving,
        // "None": a schoolless ability (ADR 0107), `null` here.
        if ability.school == data::NO_SCHOOL {
            "null".to_owned()
        } else {
            quote(&ability.school)
        },
        ability.weapon,
        ability
            .dispel
            .map_or_else(|| "null".to_owned(), |kind| quote(kind.name())),
        ability
            .usable_while
            .iter()
            .map(|hindrance| quote(&format!("{hindrance:?}")))
            .collect::<Vec<_>>()
            .join(", "),
        conditions.join(", "),
        effects
            .iter()
            .map(|e| format!("      {e},"))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// An area (ADR 0100): its shape's type and sizes, whose units, its cap,
/// a telegraph's delay, and a zone's time and its rules' effects (for
/// `{zone_percent}`, ADR 0121), as the tooltip reads them.
fn area_row(area: &data::AreaData) -> String {
    use data::ShapeData;
    let shape = match &area.shape {
        ShapeData::AroundCaster { radius_mm } => {
            format!("{{ type: \"AroundCaster\", radiusMm: {radius_mm} }}")
        }
        ShapeData::AroundTarget { radius_mm } => {
            format!("{{ type: \"AroundTarget\", radiusMm: {radius_mm} }}")
        }
        ShapeData::AtPoint { radius_mm } => {
            format!("{{ type: \"AtPoint\", radiusMm: {radius_mm} }}")
        }
        ShapeData::Cone {
            radius_mm,
            angle_degrees,
            aim,
        } => format!(
            "{{ type: \"Cone\", radiusMm: {radius_mm}, angleDegrees: {angle_degrees}, aim: \"{aim:?}\" }}"
        ),
        ShapeData::Line {
            length_mm,
            width_mm,
            aim,
        } => format!(
            "{{ type: \"Line\", lengthMm: {length_mm}, widthMm: {width_mm}, aim: \"{aim:?}\" }}"
        ),
        ShapeData::Chain { jump_radius_mm } => {
            format!("{{ type: \"Chain\", jumpRadiusMm: {jump_radius_mm} }}")
        }
        ShapeData::AroundSummon {
            unit, radius_mm, ..
        } => format!(
            "{{ type: \"AroundSummon\", unit: {}, radiusMm: {radius_mm} }}",
            quote(unit)
        ),
        ShapeData::AroundAnchors { radius_mm } => {
            format!("{{ type: \"AroundAnchors\", radiusMm: {radius_mm} }}")
        }
    };
    let delay = if area.delay_ms > 0 {
        format!(", delayMs: {}", area.delay_ms)
    } else {
        String::new()
    };
    let zone = area.zone.as_ref().map_or_else(String::new, |zone| {
        let effects: Vec<String> = zone
            .rules
            .iter()
            .flat_map(|rule| &rule.effects)
            .map(effect)
            .collect();
        let per_side = if zone.per_side { ", perSide: true" } else { "" };
        // How often its `Tick` rules act (the tooltip's `{zone_each}`).
        let every = if zone.interval_ms > 0 {
            format!(", zoneIntervalMs: {}", zone.interval_ms)
        } else {
            String::new()
        };
        if effects.is_empty() {
            format!(", zoneMs: {}{every}{per_side}", zone.duration_ms)
        } else {
            format!(
                ", zoneMs: {}{every}{per_side}, zoneEffects: [{}]",
                zone.duration_ms,
                effects.join(", ")
            )
        }
    });
    format!(
        "{{ shape: {shape}, affects: \"{:?}\", maxTargets: {}{delay}{zone} }}",
        area.affects, area.max_targets
    )
}

/// A class's guide (ADR 0124): its text parts, its lists of points and
/// whether it was checked against the kit.
pub(super) fn guide_row(guide: &data::GuideData) -> String {
    let mut out = String::from("    guide: {\n");
    for (name, text) in guide.texts() {
        let _ = writeln!(out, "      {name}: {},", quote(text));
    }
    for (name, points) in guide.lists() {
        let points: Vec<_> = points.iter().map(|point| quote(point)).collect();
        let _ = writeln!(out, "      {name}: [{}],", points.join(", "));
    }
    let _ = writeln!(out, "      checked: {},\n    }},", guide.checked);
    out
}

/// A resource: its id, maximum and start, and the gains an ability's aura
/// turns on (`while_aura` or `from_aura`, for `{aura_gain}`, ADR 0121), if
/// any.
pub(super) fn resource_row(indent: &str, resource: &data::ResourceData) -> String {
    let aura_gains: Vec<String> = resource
        .gains
        .iter()
        .flat_map(|gain| {
            // A rule may name both: each is a gain its aura turns on.
            let mut abilities: Vec<&String> =
                gain.while_aura.iter().chain(&gain.from_aura).collect();
            abilities.dedup();
            abilities.into_iter().map(move |ability| {
                format!("{{ ability: {}, amount: {} }}", quote(ability), gain.amount)
            })
        })
        .collect();
    let aura_gains = if aura_gains.is_empty() {
        String::new()
    } else {
        format!(", auraGains: [{}]", aura_gains.join(", "))
    };
    // Gains as a named ability is cast or strikes (`OnSpellCompleted`,
    // `OnHit`, for
    // `{cast_gain}`, ADR 0121): Score the Air's 10 Flux.
    let cast_gains: Vec<String> = resource
        .gains
        .iter()
        .filter(|gain| {
            matches!(
                gain.trigger,
                data::GainTrigger::OnSpellCompleted | data::GainTrigger::OnHit
            ) && gain.while_aura.is_none()
                && gain.unless_aura.is_none()
        })
        .flat_map(|gain| {
            gain.abilities.iter().map(move |ability| {
                format!("{{ ability: {}, amount: {} }}", quote(ability), gain.amount)
            })
        })
        .collect();
    let cast_gains = if cast_gains.is_empty() {
        String::new()
    } else {
        format!(", castGains: [{}]", cast_gains.join(", "))
    };
    // Gains as each pulse of a named ability's heal over time restores
    // health (`OnHealTick`, for `{tick_gain}`, ADR 0121): Seedbloom's 2
    // Life Essence.
    let tick_gains: Vec<String> = resource
        .gains
        .iter()
        .filter(|gain| {
            gain.trigger == data::GainTrigger::OnHealTick
                && gain.while_aura.is_none()
                && gain.unless_aura.is_none()
        })
        .flat_map(|gain| {
            gain.abilities.iter().map(move |ability| {
                format!("{{ ability: {}, amount: {} }}", quote(ability), gain.amount)
            })
        })
        .collect();
    let tick_gains = if tick_gains.is_empty() {
        String::new()
    } else {
        format!(", tickGains: [{}]", tick_gains.join(", "))
    };
    format!(
        "{indent}{{ id: {}, max: {}, start: {}{aura_gains}{cast_gains}{tick_gains} }},\n",
        quote(&resource.id),
        resource.max,
        resource.start
    )
}
