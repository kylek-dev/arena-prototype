//! Checks of units and anchors.

use super::*;

/// Where each spell index's ability is defined, by class (`None` shared)
/// and position, as the data's checks see it.
type SpellSources<'a> = (
    &'a [AbilityData],
    &'a [(Option<usize>, usize)],
    &'a BTreeMap<String, SpellId>,
);

/// Checks every class file's anchor kinds and what abilities do with them
/// (ADR 0117): each kind's numbers and the abilities raising its cap, each
/// `OpenAnchor` (once per ability, among its own effects, a point only for
/// a `Ground` ability, a target only for one cast at a unit), each
/// `anchor` rule (a known kind, an instant ability, `Target` only for one
/// cast at a unit, `All` only for an area around the anchors), and each
/// teleport to an anchor or area around anchors (only with a rule).
pub(super) fn validate_anchors(
    classes: &[(&str, ClassData)],
    (shared, spells, keys): SpellSources<'_>,
    errors: &mut Vec<String>,
) {
    use crate::anchors::{
        AnchorAt, AnchorFrom, AnchorPick, MAX_ANCHOR_LIFETIME_MS, MAX_FIGHTER_ANCHORS,
    };
    let ability_of = |id: &str| {
        keys.get(id).map(|spell| match spells[spell.index()] {
            (Some(class), ability) => &classes[class].1.abilities[ability],
            (None, ability) => &shared[ability],
        })
    };
    let most = MAX_FIGHTER_ANCHORS as u32;
    let mut ids: Vec<&str> = Vec::new();
    for (path, class) in classes {
        for anchor in &class.anchors {
            let at = format!("{path}: class `{}` anchor `{}`", class.id, anchor.id);
            let named = |text: &str| {
                !text.is_empty()
                    && text
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            };
            if !named(&anchor.id) {
                errors.push(format!(
                    "{at}: `id` must be lowercase letters, digits and `_`"
                ));
            }
            if ids.contains(&anchor.id.as_str()) {
                errors.push(format!("{at}: `id` is used by another anchor"));
            }
            ids.push(&anchor.id);
            if anchor.name.trim().is_empty() {
                errors.push(format!("{at}: `name` is empty"));
            }
            if !named(&anchor.model) {
                errors.push(format!(
                    "{at}: `model` must be lowercase letters, digits and `_`"
                ));
            }
            check_time(anchor.lifetime_ms, true, &at, "lifetime_ms", errors);
            check_range(
                anchor.lifetime_ms,
                1,
                MAX_ANCHOR_LIFETIME_MS,
                &at,
                "lifetime_ms",
                errors,
            );
            check_range(anchor.cap, 1, most, &at, "cap", errors);
            let raised = anchor
                .cap_raised_by
                .iter()
                .fold(anchor.cap, |sum, raise| sum.saturating_add(raise.add));
            if raised > most {
                errors.push(format!(
                    "{at}: `cap` with every `cap_raised_by` is {raised}, more than {most} (`MAX_FIGHTER_ANCHORS`)"
                ));
            }
            for raise in &anchor.cap_raised_by {
                check_range(raise.add, 1, most, &at, "cap_raised_by.add", errors);
                match ability_of(&raise.ability) {
                    None => errors.push(format!(
                        "{at}: `cap_raised_by` names `{}`, which no class file defines",
                        raise.ability
                    )),
                    Some(ability) if !ability.leaves_aura() => errors.push(format!(
                        "{at}: `cap_raised_by` names `{}`, which leaves no aura",
                        raise.ability
                    )),
                    Some(_) => {}
                }
            }
        }
    }
    let known = |id: &str| {
        classes
            .iter()
            .any(|(_, class)| class.anchors.iter().any(|anchor| anchor.id == id))
    };
    let abilities = classes
        .iter()
        .flat_map(|(path, class)| {
            class.abilities.iter().map(move |ability| {
                (
                    format!("{path}: class `{}` ability `{}`", class.id, ability.id),
                    ability,
                )
            })
        })
        .chain(
            shared
                .iter()
                .map(|ability| (format!("shared ability `{}`", ability.id), ability)),
        );
    for (at, ability) in abilities {
        let leaves = ability.leaves();
        let opens = |effect: &EffectData| matches!(effect, EffectData::OpenAnchor { .. });
        let nested = leaves.iter().filter(|effect| opens(effect)).count();
        let own = ability
            .effects
            .iter()
            .filter(|effect| opens(effect))
            .count();
        if nested > own {
            errors.push(format!(
                "{at}: an `OpenAnchor` is one of the ability's own `effects` (not in a branch, trigger, zone or channel)"
            ));
        }
        if own > 1 {
            errors.push(format!("{at}: at most one `OpenAnchor` per ability"));
        }
        for effect in &leaves {
            if let EffectData::OpenAnchor { anchor, at: place } = effect {
                if !known(anchor) {
                    errors.push(format!(
                        "{at}: `OpenAnchor` names `{anchor}`, which no class file's `[[anchors]]` defines"
                    ));
                }
                match place {
                    AnchorAt::Point if ability.target_type != TargetType::Ground => errors.push(
                        format!("{at}: an `OpenAnchor` at the `Point` is for a `Ground` ability"),
                    ),
                    AnchorAt::Target if !targets_unit(ability.target_type) => errors.push(format!(
                        "{at}: an `OpenAnchor` at the `Target` is for an ability cast at a unit"
                    )),
                    _ => {}
                }
            }
        }
        let to_anchor = leaves.iter().any(|effect| {
            matches!(
                effect,
                EffectData::Teleport {
                    to: crate::forced::TeleportTo::Anchor,
                    ..
                } | EffectData::TeleportTarget {
                    to: crate::forced::TargetTo::Anchor,
                    ..
                }
            )
        });
        let around = ability
            .area
            .as_ref()
            .is_some_and(|area| matches!(area.shape, ShapeData::AroundAnchors { .. }));
        let Some(rule) = &ability.anchor else {
            if to_anchor || around {
                errors.push(format!(
                    "{at}: a teleport to an anchor or an area `AroundAnchors` needs an `anchor` rule"
                ));
            }
            continue;
        };
        let at = format!("{at} `anchor`");
        if !known(&rule.kind) {
            errors.push(format!(
                "{at}: `kind` `{}` is no class file's `[[anchors]]`",
                rule.kind
            ));
        }
        check_range(rule.within_mm, 0, MAX_RANGE_MM, &at, "within_mm", errors);
        if ability.cast_time_ms != 0 || ability.channel.is_some() || ability.passive {
            errors.push(format!(
                "{at}: an ability using anchors is an instant cast (it finds them as it is cast)"
            ));
        }
        if rule.from == AnchorFrom::Target && !targets_unit(ability.target_type) {
            errors.push(format!(
                "{at}: `from = \"Target\"` is for an ability cast at a unit"
            ));
        }
        if rule.pick == AnchorPick::All && !around {
            errors.push(format!(
                "{at}: `pick = \"All\"` is for an area `AroundAnchors` (a teleport lands on one)"
            ));
        }
        if !to_anchor && !around {
            errors.push(format!(
                "{at}: the ability uses no anchor: a `Teleport` or `TeleportTarget` `to = \"Anchor\"`, or an area `AroundAnchors`"
            ));
        }
        if let Some(area) = &ability.area
            && around
        {
            if area.delay_ms > 0 && !rule.consume {
                errors.push(format!(
                    "{at}: anchors that flare (an area `AroundAnchors` with a `delay_ms`) close as it acts: `consume = true`"
                ));
            }
            if area.zone.is_some() {
                errors.push(format!("{at}: an area `AroundAnchors` leaves no zone"));
            }
            if area.order != Order::Nearest {
                errors.push(format!(
                    "{at}: an area `AroundAnchors` takes the units nearest an anchor first: `order` must be `Nearest`"
                ));
            }
        }
    }
}

/// Checks every class file's units and what abilities do with them (ADR
/// 0110): each unit's numbers and the ability ids and school it names, and
/// each `Summon`, `CommandSummons` and `summons` use's unit and shape.
pub(super) fn validate_units(
    classes: &[(&str, ClassData)],
    (shared, spells, keys): SpellSources<'_>,
    rules: Option<&CombatRules>,
    errors: &mut Vec<String>,
) {
    let ability_of = |id: &str| {
        keys.get(id).map(|spell| match spells[spell.index()] {
            (Some(class), ability) => &classes[class].1.abilities[ability],
            (None, ability) => &shared[ability],
        })
    };
    let mut ids: Vec<&str> = Vec::new();
    for (path, class) in classes {
        for unit in &class.units {
            let at = format!("{path}: class `{}` unit `{}`", class.id, unit.id);
            if unit.id.is_empty()
                || !unit
                    .id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            {
                errors.push(format!(
                    "{at}: `id` must be lowercase letters, digits and `_`"
                ));
            }
            if ids.contains(&unit.id.as_str()) {
                errors.push(format!("{at}: `id` is used by another unit"));
            }
            ids.push(&unit.id);
            if unit.name.trim().is_empty() {
                errors.push(format!("{at}: `name` is empty"));
            }
            if unit.model.is_empty()
                || !unit
                    .model
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            {
                errors.push(format!(
                    "{at}: `model` must be lowercase letters, digits and `_`"
                ));
            }
            check_range(unit.health_percent, 1, 100, &at, "health_percent", errors);
            if let Some(rules) = rules {
                let limits = &rules.modifier_limits;
                if !(limits.min_damage_percent..=limits.max_damage_percent)
                    .contains(&unit.damage_taken_percent)
                {
                    errors.push(format!(
                        "{at}: `damage_taken_percent` {} is outside `modifier_limits` ({} to {})",
                        unit.damage_taken_percent,
                        limits.min_damage_percent,
                        limits.max_damage_percent
                    ));
                }
                let school = &unit.school;
                if school != NO_SCHOOL && !rules.schools.iter().any(|known| &known.id == school) {
                    errors.push(format!(
                        "{at}: `school` `{school}` is not one of `combat.toml`'s schools"
                    ));
                }
            }
            check_range(unit.speed_percent, 1, 300, &at, "speed_percent", errors);
            // A companion lasts until it is killed, one per owner, and
            // regrows (ADR 0111).
            if let Some(companion) = &unit.companion {
                if unit.lifetime_ms != 0 || unit.cap != 1 || !unit.cap_raised_by.is_empty() {
                    errors.push(format!(
                        "{at}: a `companion` has no lifetime (`lifetime_ms = 0`), a `cap` of 1 and no `cap_raised_by`"
                    ));
                }
                if unit.untargetable || unit.mirror.is_some() {
                    errors.push(format!(
                        "{at}: a `companion` is neither `untargetable` nor a `mirror`"
                    ));
                }
                check_time(
                    companion.regrow_ms,
                    true,
                    &at,
                    "companion.regrow_ms",
                    errors,
                );
                check_range(
                    companion.regrow_ms,
                    1,
                    MAX_TIME_MS,
                    &at,
                    "companion.regrow_ms",
                    errors,
                );
                if let Some(rules) = rules {
                    let limits = &rules.modifier_limits;
                    if !(limits.min_damage_percent..=limits.max_damage_percent)
                        .contains(&companion.area_taken_percent)
                    {
                        errors.push(format!(
                            "{at}: `companion.area_taken_percent` {} is outside `modifier_limits`",
                            companion.area_taken_percent
                        ));
                    }
                }
            } else {
                check_time(unit.lifetime_ms, true, &at, "lifetime_ms", errors);
            }
            if let Some(mirror) = &unit.mirror {
                check_range(mirror.percent, 1, 100, &at, "mirror.percent", errors);
                if mirror.abilities.is_empty() {
                    errors.push(format!("{at}: a `mirror` names the abilities it repeats"));
                }
                for id in &mirror.abilities {
                    match ability_of(id) {
                        None => errors.push(format!(
                            "{at}: `mirror.abilities` names `{id}`, which no class file defines"
                        )),
                        Some(ability)
                            if !ability
                                .leaves()
                                .iter()
                                .any(|effect| matches!(effect, EffectData::Damage { .. })) =>
                        {
                            errors.push(format!(
                                "{at}: `mirror.abilities` names `{id}`, which deals no direct damage"
                            ))
                        }
                        Some(_) => {}
                    }
                }
            }
            // A guard's share (ADR 0113); a mirror guards nobody.
            if let Some(guard) = unit.guard {
                check_range(guard.percent, 1, 100, &at, "guard.percent", errors);
                check_range(
                    guard.range_mm,
                    1,
                    MAX_RANGE_MM,
                    &at,
                    "guard.range_mm",
                    errors,
                );
                if unit.mirror.is_some() || unit.untargetable {
                    errors.push(format!(
                        "{at}: an untargetable unit or a mirror takes no `guard` share"
                    ));
                }
            }
            check_range(unit.cap, 1, MAX_UNIT_CAP, &at, "cap", errors);
            let raised = unit
                .cap_raised_by
                .iter()
                .fold(unit.cap, |sum, raise| sum.saturating_add(raise.add));
            if raised > MAX_UNIT_CAP {
                errors.push(format!(
                    "{at}: `cap` with every `cap_raised_by` is {raised}, more than {MAX_UNIT_CAP}"
                ));
            }
            for raise in &unit.cap_raised_by {
                check_range(raise.add, 1, MAX_UNIT_CAP, &at, "cap_raised_by.add", errors);
                match ability_of(&raise.ability) {
                    None => errors.push(format!(
                        "{at}: `cap_raised_by` names `{}`, which no class file defines",
                        raise.ability
                    )),
                    Some(ability) if !ability.leaves_aura() => errors.push(format!(
                        "{at}: `cap_raised_by` names `{}`, which leaves no aura",
                        raise.ability
                    )),
                    Some(_) => {}
                }
            }
            check_range(unit.leash_mm, 1, MAX_RANGE_MM, &at, "leash_mm", errors);
            check_range(unit.follow_mm, 0, unit.leash_mm, &at, "follow_mm", errors);
            let attack = &unit.attack;
            check_range(
                attack.reach_mm,
                1,
                MAX_RANGE_MM,
                &at,
                "attack.reach_mm",
                errors,
            );
            check_time(attack.swing_ms, true, &at, "attack.swing_ms", errors);
            check_range(attack.damage, 1, MAX_AMOUNT, &at, "attack.damage", errors);
        }
    }
    let known = |id: &str| {
        classes
            .iter()
            .any(|(_, class)| class.units.iter().any(|u| u.id == id))
    };
    let units_by_id = |id: &str| {
        classes
            .iter()
            .flat_map(|(_, class)| &class.units)
            .find(|unit| unit.id == id)
    };
    // A `Companion` passive names a companion, one per class (ADR 0111).
    for (path, class) in classes {
        let named: Vec<&String> = class
            .passives
            .iter()
            .flat_map(|passive| &passive.effects)
            .filter_map(|effect| match effect {
                PassiveEffectData::Companion { unit } => Some(unit),
                _ => None,
            })
            .collect();
        let at = format!("{path}: class `{}`", class.id);
        if named.len() > 1 {
            errors.push(format!("{at}: at most one `Companion` passive"));
        }
        for unit in named {
            match units_by_id(unit) {
                None => errors.push(format!(
                    "{at}: `Companion` names unit `{unit}`, which no class file defines"
                )),
                Some(def) if def.companion.is_none() => errors.push(format!(
                    "{at}: `Companion` names `{unit}`, which is not a `companion`"
                )),
                Some(_) => {}
            }
        }
    }
    let every = classes
        .iter()
        .flat_map(|(path, class)| {
            class.abilities.iter().map(move |ability| {
                (
                    format!("{path}: class `{}` ability `{}`", class.id, ability.id),
                    Some(class),
                    ability,
                )
            })
        })
        .chain(
            shared
                .iter()
                .map(|ability| (format!("shared ability `{}`", ability.id), None, ability)),
        );
    for (at, class, ability) in every {
        let unit_named = |id: &str, field: &str, errors: &mut Vec<String>| {
            if !known(id) {
                errors.push(format!(
                    "{at}: `{field}` names unit `{id}`, which no class file defines"
                ));
            }
        };
        // A relay goes through a companion (ADR 0111).
        if let Some(relay) = &ability.relay {
            match units_by_id(&relay.unit) {
                None => unit_named(&relay.unit, "relay.unit", errors),
                Some(unit) if unit.companion.is_none() => errors.push(format!(
                    "{at}: `relay.unit` `{}` is not a `companion`",
                    relay.unit
                )),
                Some(_) => {}
            }
            match relay.mode {
                RelayMode::Always => {
                    if relay.range_mm != 0 {
                        errors.push(format!(
                            "{at}: `relay.range_mm` is for `mode = \"Fallback\"`; an `Always` relay reaches the ability's `range_mm` from the companion"
                        ));
                    }
                }
                RelayMode::Fallback => {
                    if targets_unit(ability.target_type) {
                        check_range(
                            relay.range_mm,
                            1,
                            ability.range_mm.max(1),
                            &at,
                            "relay.range_mm",
                            errors,
                        );
                    } else if relay.range_mm != 0 {
                        errors.push(format!(
                            "{at}: `relay.range_mm` is for an ability with a unit target"
                        ));
                    }
                }
            }
            if ability.target_type == TargetType::Ground {
                errors.push(format!("{at}: a `Ground` ability is not relayed"));
            }
        }
        if let Some(AreaData {
            shape: ShapeData::AroundSummon { unit, .. },
            ..
        }) = &ability.area
        {
            unit_named(unit, "area.shape.unit", errors);
            if ability.cast_time_ms > 0 {
                errors.push(format!(
                    "{at}: an area around a summon picks it as it is cast: the ability is instant"
                ));
            }
        }
        if let Some(uses) = &ability.summons {
            unit_named(&uses.unit, "summons.unit", errors);
            check_range(
                uses.at_least,
                0,
                MAX_UNIT_CAP,
                &at,
                "summons.at_least",
                errors,
            );
            check_range(
                uses.consume,
                0,
                MAX_UNIT_CAP,
                &at,
                "summons.consume",
                errors,
            );
            if uses.consume > 0 && uses.consume_all {
                errors.push(format!(
                    "{at}: `summons` takes `consume` or `consume_all`, not both"
                ));
            }
            if uses.at_least == 0 && uses.consume == 0 && !uses.consume_all && !uses.share {
                errors.push(format!(
                    "{at}: `summons` needs `at_least`, `consume`, `consume_all` or `share`"
                ));
            }
            if uses.share
                && (ability.target_type != TargetType::SelfTarget || ability.area.is_some())
            {
                errors.push(format!(
                    "{at}: `summons.share` shares effects on the caster: only on a `Self` ability without an area"
                ));
            }
            if ability.passive {
                errors.push(format!("{at}: a passive ability uses no summons"));
            }
            // Its summons are counted and spent as it is cast.
            if ability.cast_time_ms > 0 {
                errors.push(format!("{at}: an ability that uses summons is instant"));
            }
        }
        // Summon conditions read the roster, which a cast gate does not
        // see; a `Conditional` and an area's filters do.
        let mut gated = Vec::new();
        for condition in &ability.conditions {
            condition_units(condition, &mut gated);
        }
        if !gated.is_empty() {
            errors.push(format!(
                "{at}: `CasterSummons` and `SummonWithin` are not cast gates: test them in a `Conditional` effect or an area's `filters`"
            ));
        }
        if ability.conditions.iter().any(reads_places) {
            errors.push(format!(
                "{at}: `CasterBehind` is not a cast gate: test it in a `Conditional` effect"
            ));
        }
        let mut named = Vec::new();
        for condition in ability.area.iter().flat_map(|area| &area.filters) {
            condition_units(condition, &mut named);
        }
        for effect in &ability.effects {
            if let EffectData::Conditional { condition, .. } = effect {
                condition_units(condition, &mut named);
            }
        }
        for id in named.into_iter().chain(gated) {
            unit_named(id, "unit", errors);
        }
        // A proc's summon kinds (ADR 0114).
        for effect in &ability.effects {
            if let EffectData::Proc { units, .. } = effect {
                for id in units {
                    unit_named(id, "units", errors);
                }
            }
        }
        for (index, effect) in ability.leaves().into_iter().enumerate() {
            let at = format!("{at} effect {}", index + 1);
            match effect {
                EffectData::Summon {
                    unit,
                    count,
                    at: place,
                    cost,
                    min_total,
                } => {
                    unit_named(unit, "unit", errors);
                    check_range(*count, 1, MAX_UNIT_CAP, &at, "count", errors);
                    if let Some(cost) = cost {
                        match class.and_then(|class| {
                            class.resources.iter().find(|held| held.id == cost.resource)
                        }) {
                            Some(held) => {
                                check_range(cost.amount, 1, held.max, &at, "cost.amount", errors)
                            }
                            None => errors.push(format!(
                                "{at}: `cost.resource` `{}` is not a resource of its class",
                                cost.resource
                            )),
                        }
                    }
                    if *min_total > 0 {
                        check_range(*min_total, 1, MAX_UNIT_CAP, &at, "min_total", errors);
                        if *place != SummonAt::Target || ability.area.is_none() {
                            errors.push(format!(
                                "{at}: `min_total` counts the units an area picks: only with `at = \"Target\"` and an `area`"
                            ));
                        }
                    }
                    let fits = match place {
                        SummonAt::Caster => true,
                        SummonAt::Target => {
                            ability.area.is_some() || targets_unit(ability.target_type)
                        }
                        SummonAt::Point => ability.target_type == TargetType::Ground,
                    };
                    if !fits {
                        errors.push(format!(
                            "{at}: a `Summon` `at = \"{place:?}\"` needs a unit target or an area (`Target`) or a `Ground` ability (`Point`)"
                        ));
                    }
                    if ability
                        .area
                        .as_ref()
                        .is_some_and(|area| area.zone.is_some())
                        || ability.area.as_ref().is_some_and(|area| area.delay_ms > 0)
                    {
                        errors.push(format!(
                            "{at}: a `Summon` resolves as the cast lands: not in a telegraph or zone"
                        ));
                    }
                }
                EffectData::CommandSummons {
                    unit,
                    order,
                    duration_ms,
                    swing_percent,
                    max,
                    within_mm,
                    mark,
                } => {
                    unit_named(unit, "unit", errors);
                    if *mark && (*order != OrderKind::Guard || *duration_ms == 0) {
                        errors.push(format!(
                            "{at}: a `CommandSummons` `mark` is a timed `Guard` order's: `order = \"Guard\"` with a positive `duration_ms`"
                        ));
                    }
                    let fits = match order {
                        OrderKind::Attack | OrderKind::Hold => {
                            ability.target_type == TargetType::Enemy
                        }
                        OrderKind::Guard => matches!(
                            ability.target_type,
                            TargetType::Friendly | TargetType::FriendlyNotSelf
                        ),
                        OrderKind::ByTarget => ability.target_type == TargetType::EnemyOrFriendly,
                    } && ability.area.is_none();
                    if !fits {
                        errors.push(format!(
                            "{at}: a `CommandSummons` `{order:?}` names its unit target without an area (`Attack` and `Hold`: `Enemy`; `Guard`: `Friendly` or `FriendlyNotSelf`; `ByTarget`: `EnemyOrFriendly`)"
                        ));
                    }
                    // Only a companion's order may last until replaced
                    // (ADR 0111).
                    let companion = units_by_id(unit).is_some_and(|def| def.companion.is_some());
                    if *duration_ms == 0 {
                        if !companion {
                            errors.push(format!(
                                "{at}: only a companion's order lasts until replaced: `duration_ms` must be positive"
                            ));
                        }
                    } else {
                        check_time(*duration_ms, true, &at, "duration_ms", errors);
                    }
                    if *order == OrderKind::ByTarget && !companion {
                        errors.push(format!(
                            "{at}: `ByTarget` orders a companion (Harry, Guard or Heel)"
                        ));
                    }
                    if let Some(within) = within_mm {
                        check_range(*within, 1, MAX_RANGE_MM, &at, "within_mm", errors);
                    }
                    check_range(*swing_percent, 0, 300, &at, "swing_percent", errors);
                    if let Some(max) = max {
                        check_range(*max, 1, MAX_UNIT_CAP, &at, "max", errors);
                    }
                }
                _ => {}
            }
        }
    }
}
