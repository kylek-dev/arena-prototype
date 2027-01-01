//! Checks of an ability's effects, procs and triggers.

use super::*;

/// Checks one effect's values and that `side` may take it: with an area
/// the effects reach the units it picks, so its side (or a zone rule's,
/// ADR 0102) decides; without one (`None`), the target type (ADR 0100).
pub(super) fn validate_effect(
    effect: &EffectData,
    ability: &AbilityData,
    side: Option<Side>,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let harmful = |errors: &mut Vec<String>, kind: &str| match side {
        Some(Side::Enemies) => {}
        Some(_) => errors.push(format!("{at}: {kind} needs `area.affects = \"Enemies\"`")),
        None if ability.target_type != TargetType::Enemy => {
            errors.push(format!("{at}: {kind} needs `target_type = \"Enemy\"`"));
        }
        None => {}
    };
    let helpful = |errors: &mut Vec<String>, kind: &str| match side {
        Some(Side::Allies) => {}
        Some(_) => errors.push(format!("{at}: {kind} needs `area.affects = \"Allies\"`")),
        None if ability.target_type == TargetType::Enemy => {
            errors.push(format!("{at}: {kind} cannot target an `Enemy`"));
        }
        None if either_side(ability.target_type) => errors.push(format!(
            "{at}: {kind} cannot be on an ability that targets an enemy or a friend"
        )),
        None => {}
    };
    // A finisher's effect may get its whole amount from `per_spent`
    // (ADR 0108); `validate_resource_rules` checks that one of them gives.
    // So may a pulse that is a share of health.
    let shares =
        matches!(effect, EffectData::DamageOverTime { health_percent, .. } if *health_percent > 0);
    let least = u32::from(effect.per_spent() == 0 && !shares);
    let over_time = |amount: u32, duration_ms: u32, tick_ms: u32, errors: &mut Vec<String>| {
        check_range(amount, least, MAX_AMOUNT, at, "amount", errors);
        check_time(duration_ms, true, at, "duration_ms", errors);
        check_time(tick_ms, true, at, "tick_interval_ms", errors);
        if tick_ms > 0 && !duration_ms.is_multiple_of(tick_ms) {
            errors.push(format!(
                "{at}: `duration_ms` {duration_ms} is not a whole number of `tick_interval_ms` {tick_ms}"
            ));
        } else if tick_ms > 0
            && u64::from(amount) * u64::from(duration_ms / tick_ms) > u64::from(MAX_AMOUNT)
        {
            errors.push(format!(
                "{at}: `amount` × ticks is more than {MAX_AMOUNT} in all"
            ));
        }
    };
    // A percent must not be 0 and must lie within the aura limits in
    // `combat.toml`, so one effect alone is never clamped.
    let percent = |value: i32, (min, max): (i32, i32), errors: &mut Vec<String>| {
        if value == 0 || !(min..=max).contains(&value) {
            errors.push(format!(
                "{at}: `percent` is {value}, must be {min} to {max} and not 0"
            ));
        }
    };
    let limits = rules.map(|rules| &rules.modifier_limits);
    let speed_range = limits.map_or((-100, 1_000), |limits| {
        (
            limits.min_speed_percent - 100,
            limits.max_speed_percent - 100,
        )
    });
    let damage_range = limits.map_or((-100, 1_000), |limits| {
        (limits.min_damage_percent, limits.max_damage_percent)
    });
    let healing_range = limits.map_or((-100, 1_000), |limits| {
        (limits.min_healing_percent, limits.max_healing_percent)
    });
    match *effect {
        // Checked with the unit registry (`validate_units`, ADR 0110).
        EffectData::Summon { .. } | EffectData::CommandSummons { .. } => {}
        // Checked with the anchor registry (`validate_anchors`, ADR 0117).
        EffectData::OpenAnchor { .. } => {}
        EffectData::RaiseWall {
            width_mm,
            min_width_mm,
            thickness_mm,
            height_mm,
            rise_ms,
            duration_ms,
            crumble_ms,
            health,
            blocks_walking,
            blocks_sight,
        } => {
            use crate::walls;
            let own = ability
                .effects
                .iter()
                .filter(|own| matches!(own, EffectData::RaiseWall { .. }));
            if own.clone().count() != 1 || !own.into_iter().any(|own| std::ptr::eq(own, effect)) {
                errors.push(format!(
                    "{at}: `RaiseWall` goes once, among the ability's own `effects`"
                ));
            }
            if ability.target_type != TargetType::Ground
                || ability.cast_time_ms != 0
                || ability.channel.is_some()
            {
                errors.push(format!(
                    "{at}: `RaiseWall` is for an instant `Ground` ability (its place is judged once)"
                ));
            }
            check_range(
                width_mm,
                1_000,
                walls::MAX_WALL_WIDTH_MM,
                at,
                "width_mm",
                errors,
            );
            check_range(
                min_width_mm,
                1_000,
                width_mm.max(1_000),
                at,
                "min_width_mm",
                errors,
            );
            check_range(
                thickness_mm,
                100,
                walls::MAX_WALL_THICKNESS_MM,
                at,
                "thickness_mm",
                errors,
            );
            check_range(
                height_mm,
                walls::MIN_WALL_HEIGHT_MM,
                walls::MAX_WALL_HEIGHT_MM,
                at,
                "height_mm",
                errors,
            );
            check_time(rise_ms, true, at, "rise_ms", errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
            check_time(crumble_ms, health > 0, at, "crumble_ms", errors);
            check_range(health, 0, MAX_AMOUNT, at, "health", errors);
            if !blocks_walking && !blocks_sight {
                errors.push(format!("{at}: a `RaiseWall` blocks walking, sight or both"));
            }
            // One at a time a caster: the next is never ready before the
            // last is gone.
            let life = rise_ms.saturating_add(duration_ms);
            if ability.cooldown_ms <= life {
                errors.push(format!(
                    "{at}: `cooldown_ms` {} must be longer than the wall's {life} ms",
                    ability.cooldown_ms
                ));
            }
        }
        // Checked with every ability (`validate_references`, ADR 0118).
        EffectData::ApplyAura { .. } => {}
        EffectData::Damage {
            amount,
            leech_percent,
            ..
        } => {
            harmful(errors, "Damage");
            // Leech (ADR 0113): a share of the blow heals the caster.
            // Up to 300: Vein Hook's Arterial Surge heals 150% of what
            // it deals (the user's request of 2026-12-21).
            check_range(
                leech_percent,
                0,
                MAX_LEECH_PERCENT,
                at,
                "leech_percent",
                errors,
            );
            check_range(amount, least, MAX_AMOUNT, at, "amount", errors);
        }
        EffectData::Heal { amount, .. } => {
            helpful(errors, "Heal");
            check_range(amount, least, MAX_AMOUNT, at, "amount", errors);
        }
        EffectData::DamageOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
            non_lethal,
            health_percent,
            ..
        } => {
            check_range(health_percent, 0, 100, at, "health_percent", errors);
            if health_percent > 0 && (!ability.passive || amount > 0) {
                errors.push(format!(
                    "{at}: `health_percent` is for a `passive` ability's `DamageOverTime`, with `amount = 0`"
                ));
            }
            // A passive ability's damage over time is its own fighter's
            // (Brimming, ADR 0108), and never kills it.
            if ability.passive {
                if !non_lethal {
                    errors.push(format!(
                        "{at}: a `passive` ability's `DamageOverTime` hurts its own fighter: it must be `non_lethal`"
                    ));
                }
            } else {
                harmful(errors, "DamageOverTime");
            }
            over_time(amount, duration_ms, tick_interval_ms, errors);
        }
        EffectData::HealOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
            ..
        } => {
            helpful(errors, "HealOverTime");
            over_time(amount, duration_ms, tick_interval_ms, errors);
        }
        EffectData::ApplyCC {
            category,
            duration_ms,
            after_move,
            motion,
            flee_from,
            breaks,
            ref immune,
            ..
        } => {
            harmful(errors, "ApplyCC");
            check_time(duration_ms, true, at, "duration_ms", errors);
            // Its behaviour (ADR 0118), with the category's default motion
            // where the rules are known.
            let resolved = motion
                .or_else(|| rules.map(|rules| rules.controls.of(category).motion))
                .unwrap_or(crate::spells::Motion::Flee);
            check_control_behaviour(
                category,
                ControlOverrides {
                    motion,
                    flee_from,
                    breaks,
                    immune: immune.as_ref(),
                },
                resolved,
                at,
                errors,
            );
            // A grace shorter than the control: one as long would never
            // count a blow.
            let grace =
                match breaks.or_else(|| rules.map(|rules| rules.controls.of(category).breaks)) {
                    Some(BreaksData::Threshold { grace_ms, .. }) => Some(grace_ms),
                    _ => None,
                };
            if let Some(grace_ms) = grace
                && grace_ms >= duration_ms
            {
                errors.push(format!(
                    "{at}: its threshold's grace ({grace_ms} ms{}) must be shorter than `duration_ms` {duration_ms}",
                    if breaks.is_some() { "" } else { ", the category's default" }
                ));
            }
            if flee_from == Some(crate::spells::FleeFrom::Companion) && ability.relay.is_none() {
                errors.push(format!(
                    "{at}: `flee_from = \"Companion\"` needs a `relay` (the companion it resolves through)"
                ));
            }
            // Timed from a landing (ADR 0106): the ability moves the unit.
            let moves_target = ability.effects.iter().any(|effect| {
                matches!(
                    effect,
                    EffectData::Knockback { .. } | EffectData::Pull { .. }
                )
            });
            if after_move && !moves_target {
                errors.push(format!(
                    "{at}: `after_move` needs a `Knockback` or `Pull` in the same ability"
                ));
            }
        }
        EffectData::MovementSpeed {
            percent: value,
            duration_ms,
            fleeing_degrees,
            ..
        } => {
            if let Some(degrees) = fleeing_degrees {
                check_range(degrees, 1, 359, at, "fleeing_degrees", errors);
                if value >= 0 {
                    errors.push(format!("{at}: `fleeing_degrees` is for a slow"));
                }
            }
            // In an area a slow, like the debuffs below, is harmful: it
            // reaches enemies only (ADR 0100). A single-target one keeps
            // its target type.
            if value < 0 && side.is_some() {
                harmful(errors, "A slow (negative `MovementSpeed`)");
            }
            percent(value, speed_range, errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
        }
        EffectData::DamageDone {
            percent: value,
            duration_ms,
            ..
        } => {
            if value < 0 && side.is_some() {
                harmful(errors, "Less damage done (negative `DamageDone`)");
            }
            percent(value, damage_range, errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
        }
        EffectData::DamageTaken {
            percent: value,
            duration_ms,
            ..
        } => {
            if value > 0 && side.is_some() {
                harmful(errors, "More damage taken (positive `DamageTaken`)");
            }
            percent(value, damage_range, errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
        }
        EffectData::HealingDone {
            percent: value,
            duration_ms,
            ref missing_health,
            ..
        } => {
            if value < 0 && side.is_some() {
                harmful(errors, "Less healing done (negative `HealingDone`)");
            }
            validate_healing_done(value, missing_health.as_ref(), rules, at, errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
        }
        EffectData::HealingTaken {
            percent: value,
            duration_ms,
            spread_max_ms,
            ..
        } => {
            if value < 0 && side.is_some() {
                harmful(errors, "Healing reduction (negative `HealingTaken`)");
            }
            percent(value, healing_range, errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
            if let Some(spread) = spread_max_ms {
                check_time(spread, true, at, "spread_max_ms", errors);
                if spread > duration_ms {
                    errors.push(format!(
                        "{at}: `spread_max_ms` {spread} is longer than `duration_ms` {duration_ms}"
                    ));
                }
            }
        }
        EffectData::Shield {
            amount,
            duration_ms,
            scale,
            max_percent,
            ..
        } => {
            helpful(errors, "Shield");
            if let Some(max_percent) = max_percent {
                check_range(max_percent, 1, 1_000, at, "max_percent", errors);
            }
            check_time(duration_ms, true, at, "duration_ms", errors);
            check_range(
                amount,
                u32::from(scale.is_none()),
                MAX_AMOUNT,
                at,
                "amount",
                errors,
            );
            match scale {
                None => {}
                Some(
                    ShieldScaleData::CasterMaxHealth { percent: value }
                    | ShieldScaleData::TargetMaxHealth { percent: value }
                    | ShieldScaleData::CasterMissingHealth { percent: value },
                ) => check_range(value, 1, 100, at, "scale.percent", errors),
                // Only in a proc (`validate_proc`, ADR 0114).
                Some(ShieldScaleData::Trigger { percent: value }) => {
                    check_range(value, 1, 100, at, "scale.percent", errors)
                }
                Some(ShieldScaleData::PerSummon {
                    percent_per,
                    max_percent,
                }) => {
                    check_range(percent_per, 1, 100, at, "scale.percent_per", errors);
                    check_range(
                        max_percent,
                        percent_per,
                        1_000,
                        at,
                        "scale.max_percent",
                        errors,
                    );
                }
            }
        }
        EffectData::Cleanse {
            max,
            ref types,
            ref categories,
            roots_and_slows,
            include_control,
            transfer_percent,
            include_healing_reduction,
            ..
        } => {
            helpful(errors, "Cleanse");
            // Healing reduction is never dispelled: only a transfer moves it.
            if include_healing_reduction && transfer_percent.is_none() {
                errors.push(format!(
                    "{at}: `include_healing_reduction` is only for a transfer (`transfer_percent`): a healing reduction is never dispelled"
                ));
            }
            if let Some(max) = max {
                check_range(max, 1, crate::auras::MAX_AURAS as u32, at, "max", errors);
            }
            if types.is_empty() && categories.is_empty() && !roots_and_slows {
                errors.push(format!(
                    "{at}: a `Cleanse` needs `types`, `categories` or `roots_and_slows = true`"
                ));
            }
            if types.contains(&crate::dispel::DispelType::Undispellable) {
                errors.push(format!(
                    "{at}: `types` cannot name `None`: nothing dispels it"
                ));
            }
            for (index, kind) in types.iter().enumerate() {
                if types[..index].contains(kind) {
                    errors.push(format!("{at}: `types` names `{}` twice", kind.name()));
                }
            }
            for (index, category) in categories.iter().enumerate() {
                if categories[..index].contains(category) {
                    errors.push(format!("{at}: `categories` names `{category:?}` twice"));
                }
            }
            if let Some(percent) = transfer_percent {
                check_range(percent, 1, 100, at, "transfer_percent", errors);
                // It moves auras from a friend to the caster.
                if ability.target_type != TargetType::FriendlyNotSelf || ability.area.is_some() {
                    errors.push(format!(
                        "{at}: `transfer_percent` is for a `FriendlyNotSelf` ability without an area (it moves auras from the friend onto the caster)"
                    ));
                }
                // A transfer never moves crowd control (ADR 0105).
                if include_control || roots_and_slows {
                    errors.push(format!(
                        "{at}: a transfer never moves crowd control: `transfer_percent` needs `include_control = false` and no `roots_and_slows`"
                    ));
                }
            }
        }
        EffectData::BreakShields => harmful(errors, "BreakShields"),
        EffectData::Purge {
            ref types,
            ref priority,
            max,
            ..
        } => {
            harmful(errors, "Purge");
            // A buff is `Magic` or `None`, so a purge names `Magic`.
            if types.is_empty() {
                errors.push(format!(
                    "{at}: `types` is empty: a purge names the buff types it takes (`Magic`)"
                ));
            }
            for (index, kind) in types.iter().enumerate() {
                if *kind != crate::dispel::DispelType::Magic {
                    errors.push(format!(
                        "{at}: `types` cannot name `{}`: a buff is `Magic` or `None`, so a purge takes `Magic`",
                        kind.name()
                    ));
                } else if types[..index].contains(kind) {
                    errors.push(format!("{at}: `types` names `{}` twice", kind.name()));
                }
            }
            if let Some(max) = max {
                check_range(max, 1, crate::auras::MAX_AURAS as u32, at, "max", errors);
            }
            if priority.is_empty() {
                errors.push(format!(
                    "{at}: `priority` is empty: list `Shields`, `HealsOverTime` or `Buffs` in the order taken"
                ));
            }
            for (index, tier) in priority.iter().enumerate() {
                if priority[..index].contains(tier) {
                    errors.push(format!("{at}: `priority` names `{tier:?}` twice"));
                }
            }
        }
        // Its ability is checked by `validate_references`.
        EffectData::RefreshAura { .. } => {}
        // ADR 0116: the remaining damage of an enemy's aura, at once; its
        // ability is checked by `validate_references`.
        EffectData::ConsumeAura { percent, .. } => {
            harmful(errors, "ConsumeAura");
            check_range(percent, 1, MAX_CONSUME_PERCENT, at, "percent", errors);
        }
        // Its ability is checked by `validate_references`.
        EffectData::TickAura { .. } => harmful(errors, "TickAura"),
        EffectData::Stance => {
            if ability.target_type != TargetType::SelfTarget || ability.area.is_some() {
                errors.push(format!(
                    "{at}: a `Stance` needs a `Self` ability without an area"
                ));
            }
            if ability.passive || ability.channel.is_some() {
                errors.push(format!("{at}: a `Stance` is put on by a cast"));
            }
        }
        EffectData::Levels {
            duration_ms,
            max,
            per_level,
            ref cast_speed_percent,
            ref damage_done_percent,
            ref shield_percent,
            ref top,
            ref gain,
            ref lose,
        } => {
            if !ability.passive || ability.effects.len() != 1 {
                errors.push(format!(
                    "{at}: a `Levels` is the only effect of a `passive` ability"
                ));
            }
            if let Some(ms) = duration_ms {
                check_time(ms, true, at, "duration_ms", errors);
            }
            check_range(max, 1, MAX_LEVELS, at, "max", errors);
            check_range(per_level, 1, MAX_LEVEL_USES, at, "per_level", errors);
            for (field, percents) in [
                ("cast_speed_percent", cast_speed_percent),
                ("damage_done_percent", damage_done_percent),
                ("shield_percent", shield_percent),
            ] {
                if !percents.is_empty() && percents.len() as u32 != max {
                    errors.push(format!(
                        "{at}: `{field}` has {} numbers, must have one for each of {max} levels",
                        percents.len()
                    ));
                }
                for &percent in percents {
                    check_range(percent, 0, 100, at, field, errors);
                }
            }
            if top.is_empty()
                && [cast_speed_percent, damage_done_percent, shield_percent]
                    .iter()
                    .all(|percents| percents.iter().all(|&percent| percent == 0))
            {
                errors.push(format!(
                    "{at}: changes nothing: give `cast_speed_percent`, `damage_done_percent`, `shield_percent` or `top`"
                ));
            }
            validate_changes(top, rules, at, errors);
            if gain.is_empty() {
                errors.push(format!("{at}: `gain` is empty"));
            }
            for gain in gain {
                let abilities = match gain {
                    LevelGainData::Kept {
                        abilities,
                        every_ms,
                    } => {
                        check_time(*every_ms, true, at, "every_ms", errors);
                        abilities
                    }
                    LevelGainData::Vented {
                        within_ms,
                        abilities,
                        ..
                    } => {
                        check_time(*within_ms, true, at, "within_ms", errors);
                        abilities
                    }
                    LevelGainData::Used { abilities } => abilities,
                };
                if abilities.is_empty() {
                    errors.push(format!("{at}: a `gain` names its `abilities`"));
                }
            }
            for loss in lose {
                let (LevelLossData::RanOut { levels, .. }
                | LevelLossData::Interrupted { levels }
                | LevelLossData::Reached { levels, .. }) = loss;
                check_range(*levels, 1, max, at, "levels", errors);
                if matches!(loss, LevelLossData::RanOut { abilities, .. } if abilities.is_empty()) {
                    errors.push(format!("{at}: a `RanOut` names its `abilities`"));
                }
            }
        }
        EffectData::Mark {
            duration_ms,
            amount,
            percent,
            ref categories,
            ref on_dispel,
            dispel: _,
        } => {
            harmful(errors, "Mark");
            check_time(duration_ms, true, at, "duration_ms", errors);
            check_range(amount, 0, MAX_AMOUNT, at, "amount", errors);
            check_range(percent, 0, 100, at, "percent", errors);
            if (amount > 0 || percent > 0) != categories.is_some() {
                errors.push(format!(
                    "{at}: a `Mark` that deals damage as it ends names its `categories`, and only then"
                ));
            }
            check_rewards(on_dispel, at, "on_dispel", errors);
        }
        // ADR 0114: its nested effects and its fit with the ability are
        // checked by `validate_proc`.
        EffectData::Proc {
            duration_ms,
            range_mm,
            cooldown_ms,
            ..
        } => {
            if let Some(ms) = duration_ms {
                helpful(errors, "Proc");
                check_time(ms, true, at, "duration_ms", errors);
            }
            if let Some(range) = range_mm {
                check_range(range, 1, MAX_RANGE_MM, at, "range_mm", errors);
            }
            if let Some(ms) = cooldown_ms {
                check_time(ms, true, at, "cooldown_ms", errors);
            }
        }
        EffectData::ModifyAbilities {
            duration_ms,
            ref abilities,
            ref tags,
            ref resource,
            amount_percent,
            cost_percent,
            cooldown_ms,
            ref splash,
            ref pay_health_in,
            spread,
            consume,
            ref each,
            ..
        } => {
            helpful(errors, "ModifyAbilities");
            if !each.is_empty() {
                if !abilities.is_empty() || !tags.is_empty() || modifies_directly(effect) {
                    errors.push(format!(
                        "{at}: `each` names every ability and change itself: no `abilities`, `tags` or change beside it"
                    ));
                }
                validate_changes(each, rules, at, errors);
            }
            // A buff spent by any cast at all would vanish with the next
            // ability its bearer used.
            if consume && abilities.is_empty() && tags.is_empty() && each.is_empty() {
                errors.push(format!(
                    "{at}: a `consume` modifier names its `abilities` or `tags` (or `each`)"
                ));
            }
            // ADR 0116: a faster or wider spread.
            if let Some(spread) = spread {
                if spread.every_ms.is_none() && spread.radius_mm.is_none() {
                    errors.push(format!(
                        "{at}: `spread` changes nothing: give `every_ms` or `radius_mm`"
                    ));
                }
                if let Some(ms) = spread.every_ms {
                    check_time(ms, true, at, "spread.every_ms", errors);
                }
                if let Some(radius) = spread.radius_mm {
                    check_range(radius, 1, MAX_RANGE_MM, at, "spread.radius_mm", errors);
                }
            }
            check_time(duration_ms, true, at, "duration_ms", errors);
            if amount_percent != 0 {
                percent(amount_percent, damage_range, errors);
            }
            if cost_percent != 0 && !(-100..=100).contains(&cost_percent) {
                errors.push(format!(
                    "{at}: `cost_percent` is {cost_percent}, must be -100 to 100"
                ));
            }
            if resource.is_some() && cost_percent == 0 {
                errors.push(format!("{at}: `resource` is only for `cost_percent`"));
            }
            if let Some(resource) = resource
                && Resource::from_name(resource).is_none()
            {
                errors.push(format!("{at}: `resource` `{resource}` is not a resource"));
            }
            if let Some(ms) = cooldown_ms {
                check_time(ms, false, at, "cooldown_ms", errors);
            }
            if let Some(splash) = splash {
                validate_splash(splash, at, errors);
            }
            if let Some(pay) = pay_health_in {
                if Resource::from_name(&pay.resource).is_none() {
                    errors.push(format!(
                        "{at}: `pay_health_in.resource` `{}` is not a resource",
                        pay.resource
                    ));
                }
                check_range(
                    pay.per_percent,
                    1,
                    100,
                    at,
                    "pay_health_in.per_percent",
                    errors,
                );
            }
            // One naming abilities or tags may only turn on their
            // `Empowered` branches; the cross-file check sees them.
            if !modifies_directly(effect)
                && !ability_empowers(ability)
                && abilities.is_empty()
                && each.is_empty()
                && tags.is_empty()
            {
                errors.push(format!(
                    "{at}: a `ModifyAbilities` changes nothing: give `instant`, `amount_percent`, `cost_percent`, `cooldown_ms`, `splash`, `pay_health_in` or `spread`, or name abilities with an `Empowered` condition"
                ));
            }
        }
        EffectData::ReduceCooldown {
            ref abilities,
            by_ms,
            reset,
        } => {
            if abilities.is_empty() {
                errors.push(format!("{at}: `abilities` is empty"));
            }
            match (by_ms, reset) {
                (0, false) => errors.push(format!(
                    "{at}: a `ReduceCooldown` needs `by_ms` or `reset = true`"
                )),
                (ms, false) => check_time(ms, true, at, "by_ms", errors),
                (0, true) => {}
                (_, true) => errors.push(format!("{at}: give `by_ms` or `reset`, not both")),
            }
        }
        EffectData::GainResource { amount, .. } => {
            check_range(amount, 1, MAX_AMOUNT, at, "amount", errors);
        }
        EffectData::ResourceRates {
            ref resource,
            duration_ms,
            gain_percent,
            regen_percent,
            pause_decay,
            min_held,
            ..
        } => {
            helpful(errors, "ResourceRates");
            check_range(min_held, 0, MAX_AMOUNT, at, "min_held", errors);
            check_time(duration_ms, true, at, "duration_ms", errors);
            if Resource::from_name(resource).is_none() {
                errors.push(format!("{at}: `resource` `{resource}` is not a resource"));
            }
            let (min, max) = rules.map_or((-100, 1_000), |rules| {
                (
                    rules.resources.min_rate_percent,
                    rules.resources.max_rate_percent,
                )
            });
            for (field, value) in [
                ("gain_percent", gain_percent),
                ("regen_percent", regen_percent),
            ] {
                if !(min..=max).contains(&value) {
                    errors.push(format!(
                        "{at}: `{field}` is {value}, must be {min} to {max}"
                    ));
                }
            }
            if gain_percent == 0 && regen_percent == 0 && !pause_decay && min_held == 0 {
                errors.push(format!(
                    "{at}: a `ResourceRates` changes nothing: give `gain_percent`, `regen_percent`, `pause_decay` or `min_held`"
                ));
            }
        }
        EffectData::Interrupt { lockout_ms } => {
            harmful(errors, "Interrupt");
            check_time(lockout_ms, true, at, "lockout_ms", errors);
        }
        // Its condition and branches are checked by `validate_ability`.
        EffectData::Conditional { .. } => {}
        EffectData::Immunity {
            duration_ms,
            ref to,
            category,
            untargetable,
            cancel_on_recast,
            ..
        } => {
            helpful(errors, "Immunity");
            check_time(duration_ms, true, at, "duration_ms", errors);
            for (index, kind) in to.iter().enumerate() {
                if to[..index].contains(kind) {
                    errors.push(format!("{at}: `to` names `{kind:?}` twice"));
                }
            }
            if category.is_some() && to.contains(&ImmuneTo::Damage) {
                errors.push(format!(
                    "{at}: `category` narrows damage immunity; with `Damage` in `to` it is immune to all damage already"
                ));
            }
            // The other rules come with an immunity, never alone.
            if to.is_empty() && category.is_none() && !untargetable {
                errors.push(format!(
                    "{at}: an `Immunity` needs `to`, a `category` or `untargetable`"
                ));
            }
            if cancel_on_recast
                && (ability.target_type != TargetType::SelfTarget || ability.area.is_some())
            {
                errors.push(format!(
                    "{at}: `cancel_on_recast` is for a `Self` ability without an area (its caster recasts it to end it)"
                ));
            }
        }
        EffectData::Parry {
            duration_ms,
            arc_degrees,
            ..
        } => {
            helpful(errors, "Parry");
            check_time(duration_ms, true, at, "duration_ms", errors);
            check_range(arc_degrees, 1, 180, at, "arc_degrees", errors);
        }
        EffectData::Link {
            duration_ms,
            leash,
            one_per_caster,
            redirect,
            share,
            echo_percent,
            reach_mm,
            overheal,
            ..
        } => {
            // A link helps (ADR 0113): on a friend, oneself or allies.
            helpful(errors, "Link");
            if let Some(duration_ms) = duration_ms {
                check_time(duration_ms, true, at, "duration_ms", errors);
            } else if leash.is_none() && !one_per_caster {
                errors.push(format!(
                    "{at}: a `Link` without `duration_ms` lasts until broken: give it a `leash` or `one_per_caster`"
                ));
            }
            if let Some(leash) = leash {
                check_range(
                    leash.range_mm,
                    1,
                    MAX_RANGE_MM,
                    at,
                    "leash.range_mm",
                    errors,
                );
                check_time(leash.break_ms, true, at, "leash.break_ms", errors);
            }
            if one_per_caster
                && (ability.area.is_some()
                    || !matches!(
                        ability.target_type,
                        TargetType::Friendly | TargetType::FriendlyNotSelf
                    ))
            {
                errors.push(format!(
                    "{at}: a `one_per_caster` link is on one friend: `target_type` `Friendly` or `FriendlyNotSelf`, without an area"
                ));
            }
            if let Some(redirect) = redirect {
                check_range(redirect.percent, 1, 100, at, "redirect.percent", errors);
                if redirect.to == RedirectTo::Caster
                    && ability.target_type == TargetType::SelfTarget
                {
                    errors.push(format!(
                        "{at}: a redirect to the `Caster` needs a target other than the caster"
                    ));
                }
            }
            check_range(echo_percent, 0, 100, at, "echo_percent", errors);
            if share || echo_percent > 0 {
                check_range(reach_mm, 1, MAX_RANGE_MM, at, "reach_mm", errors);
            } else if reach_mm != 0 {
                errors.push(format!(
                    "{at}: `reach_mm` is only for a link that shares damage or echoes heals"
                ));
            }
            if redirect.is_none() && !share && echo_percent == 0 && !overheal {
                errors.push(format!(
                    "{at}: a `Link` does nothing: give it a `redirect`, `share`, `echo_percent` or `overheal`"
                ));
            }
        }
        EffectData::SwapHealth { .. } => {
            // Two units trade health (ADR 0113): the caster and one other.
            if ability.area.is_some()
                || !matches!(
                    ability.target_type,
                    TargetType::FriendlyNotSelf | TargetType::BondPartner
                )
            {
                errors.push(format!(
                    "{at}: a `SwapHealth` trades with one friend other than the caster: `target_type` `FriendlyNotSelf` or `BondPartner`, without an area"
                ));
            }
        }
        EffectData::Stealth {
            duration_ms,
            combat_duration_ms,
            detection_mm,
            grace_ms,
            speed_percent,
            ..
        } => {
            // Stealth hides its caster (ADR 0112): one `Self` ability
            // without an area puts it on.
            if ability.target_type != TargetType::SelfTarget || ability.area.is_some() {
                errors.push(format!(
                    "{at}: `Stealth` is for a `Self` ability without an area"
                ));
            }
            if let Some(duration_ms) = duration_ms {
                check_time(duration_ms, true, at, "duration_ms", errors);
            }
            check_time(combat_duration_ms, true, at, "combat_duration_ms", errors);
            check_range(detection_mm, 1, MAX_RANGE_MM, at, "detection_mm", errors);
            check_time(grace_ms, false, at, "grace_ms", errors);
            if combat_duration_ms > duration_ms.unwrap_or(MAX_TIME_MS) {
                errors.push(format!(
                    "{at}: `combat_duration_ms` is longer than `duration_ms`"
                ));
            }
            if !(-90..=0).contains(&speed_percent) {
                errors.push(format!(
                    "{at}: `speed_percent` {speed_percent} must be from -90 to 0 (stealth slows or keeps the pace)"
                ));
            }
        }
        EffectData::RemoveControls {
            ref controls,
            slows,
        } => {
            helpful(errors, "RemoveControls");
            if controls.is_empty() && !slows {
                errors.push(format!(
                    "{at}: `RemoveControls` needs `controls` or `slows = true`"
                ));
            }
            for (index, control) in controls.iter().enumerate() {
                if controls[..index].contains(control) {
                    errors.push(format!("{at}: `controls` names `{control:?}` twice"));
                }
            }
        }
        EffectData::RemovePeriodicDamage { .. } => helpful(errors, "RemovePeriodicDamage"),
        EffectData::Knockback {
            distance_mm,
            from,
            speed_mm_per_s,
            duration_ms,
        } => {
            harmful(errors, "Knockback");
            validate_moved(
                ability,
                from == crate::forced::KnockFrom::Centre,
                "Knockback",
                at,
                errors,
            );
            check_range(distance_mm, 1, MAX_RANGE_MM, at, "distance_mm", errors);
            validate_pace(speed_mm_per_s, duration_ms, distance_mm, at, errors);
        }
        EffectData::Pull {
            to,
            distance_mm,
            stop_mm,
            speed_mm_per_s,
            duration_ms,
        } => {
            validate_moved(
                ability,
                to == crate::forced::PullTo::Centre,
                "Pull",
                at,
                errors,
            );
            check_range(distance_mm, 1, MAX_RANGE_MM, at, "distance_mm", errors);
            check_range(stop_mm, 0, MAX_RANGE_MM, at, "stop_mm", errors);
            validate_pace(speed_mm_per_s, duration_ms, distance_mm, at, errors);
        }
        EffectData::Charge {
            stop_mm,
            speed_mm_per_s,
            duration_ms,
            ..
        } => {
            if !targets_unit(ability.target_type) {
                errors.push(format!(
                    "{at}: a `Charge` rushes to its target: `target_type` must name a unit"
                ));
            }
            check_range(stop_mm, 0, MAX_RANGE_MM, at, "stop_mm", errors);
            validate_pace(speed_mm_per_s, duration_ms, ability.range_mm, at, errors);
        }
        EffectData::Leap {
            to,
            distance_mm,
            speed_mm_per_s,
            duration_ms,
            stop_mm,
            by,
            ..
        } => {
            use crate::forced::LeapTo;
            if by == Mover::Companion && ability.relay.is_none() {
                errors.push(format!(
                    "{at}: a companion's `Leap` (`by = \"Companion\"`) needs the ability's `relay` (its companion)"
                ));
            }
            if to != LeapTo::Target && stop_mm != 0 {
                errors.push(format!("{at}: `stop_mm` is for a `Leap` to the `Target`"));
            }
            let longest = match to {
                LeapTo::Target => {
                    if !targets_unit(ability.target_type) {
                        errors.push(format!(
                            "{at}: a `Leap` to the `Target` needs a unit target"
                        ));
                    }
                    check_range(stop_mm, 0, MAX_RANGE_MM, at, "stop_mm", errors);
                    if distance_mm != 0 {
                        errors.push(format!(
                            "{at}: `distance_mm` is for a `Leap` in the `Movement` direction"
                        ));
                    }
                    // A companion leaps from where it stands: up to its
                    // reach and the ability's range together.
                    ability.range_mm.saturating_mul(2).min(MAX_RANGE_MM)
                }
                LeapTo::Point => {
                    if ability.target_type != TargetType::Ground {
                        errors.push(format!("{at}: a `Leap` to a `Point` is a `Ground` ability"));
                    }
                    if distance_mm != 0 {
                        errors.push(format!(
                            "{at}: `distance_mm` is for a `Leap` in the `Movement` direction"
                        ));
                    }
                    ability.range_mm
                }
                LeapTo::Movement => {
                    if ability.target_type != TargetType::SelfTarget {
                        errors.push(format!(
                            "{at}: a `Leap` in the `Movement` direction is a `Self` ability"
                        ));
                    }
                    check_range(distance_mm, 1, MAX_RANGE_MM, at, "distance_mm", errors);
                    distance_mm
                }
            };
            validate_pace(speed_mm_per_s, duration_ms, longest, at, errors);
        }
        EffectData::Dash {
            distance_mm,
            speed_mm_per_s,
            duration_ms,
            ..
        } => {
            if ability.target_type != TargetType::SelfTarget {
                errors.push(format!("{at}: a `Dash` is a `Self` ability"));
            }
            check_range(distance_mm, 1, MAX_RANGE_MM, at, "distance_mm", errors);
            validate_pace(speed_mm_per_s, duration_ms, distance_mm, at, errors);
        }
        EffectData::Teleport {
            to,
            distance_mm,
            offset_mm,
            ..
        } => {
            use crate::forced::TeleportTo;
            let (target_ok, wants, distance, offset) = match to {
                TeleportTo::Point => (
                    ability.target_type == TargetType::Ground,
                    "a `Ground` ability",
                    false,
                    false,
                ),
                TeleportTo::Forward => (
                    ability.target_type == TargetType::SelfTarget,
                    "a `Self` ability",
                    true,
                    false,
                ),
                TeleportTo::BehindTarget | TeleportTo::BesideTarget => (
                    targets_unit(ability.target_type),
                    "an ability with a unit target (`Enemy`, `Friendly`, `FriendlyNotSelf` or either side)",
                    false,
                    true,
                ),
                // Beside the caster's companion (ADR 0111).
                TeleportTo::Companion => (
                    ability.target_type == TargetType::SelfTarget && ability.relay.is_some(),
                    "a `Self` ability with a `relay` (its companion)",
                    false,
                    true,
                ),
                // To the newest anchor found, or forward without one (ADR
                // 0117); the rule is checked with the anchors.
                TeleportTo::Anchor => (
                    ability.target_type == TargetType::SelfTarget,
                    "a `Self` ability",
                    false,
                    false,
                ),
            };
            if !target_ok {
                errors.push(format!("{at}: a `Teleport` to `{to:?}` is {wants}"));
            }
            if to == TeleportTo::Anchor {
                check_range(distance_mm, 0, MAX_RANGE_MM, at, "distance_mm", errors);
            } else if distance {
                check_range(distance_mm, 1, MAX_RANGE_MM, at, "distance_mm", errors);
            } else if distance_mm != 0 {
                errors.push(format!(
                    "{at}: `distance_mm` is only for a `Teleport` `Forward`"
                ));
            }
            if offset {
                check_range(offset_mm, 0, MAX_RANGE_MM, at, "offset_mm", errors);
            } else if offset_mm != 0 {
                errors.push(format!(
                    "{at}: `offset_mm` is only for a `Teleport` behind or beside the target"
                ));
            }
        }
        EffectData::TeleportTarget { offset_mm, to } => {
            if to == crate::forced::TargetTo::Anchor && offset_mm != 0 {
                errors.push(format!(
                    "{at}: `offset_mm` is for a `TeleportTarget` in front of the caster"
                ));
            }
            if !matches!(
                ability.target_type,
                TargetType::Enemy
                    | TargetType::FriendlyNotSelf
                    | TargetType::EnemyOrFriendlyNotSelf
            ) || ability.area.is_some()
            {
                errors.push(format!(
                    "{at}: a `TeleportTarget` moves its target: `target_type` `Enemy`, `FriendlyNotSelf` or `EnemyOrFriendlyNotSelf`, without an area"
                ));
            }
            check_range(offset_mm, 0, MAX_RANGE_MM, at, "offset_mm", errors);
        }
        EffectData::Swap {
            with: SwapWith::Companion,
            ..
        } => {
            if ability.target_type != TargetType::SelfTarget
                || ability.relay.is_none()
                || ability.area.is_some()
            {
                errors.push(format!(
                    "{at}: a `Swap` with the companion is a `Self` ability with a `relay` (its companion), without an area"
                ));
            }
        }
        EffectData::Swap { .. } => {
            if !matches!(
                ability.target_type,
                TargetType::Enemy
                    | TargetType::FriendlyNotSelf
                    | TargetType::EnemyOrFriendlyNotSelf
            ) || ability.area.is_some()
            {
                errors.push(format!(
                    "{at}: a `Swap` trades places with its target: `target_type` `Enemy`, `FriendlyNotSelf` or `EnemyOrFriendlyNotSelf`, without an area"
                ));
            }
        }
    }
}

/// Checks who a knockback or pull moves (ADR 0106): units its area picks,
/// or its unit target, never its caster; one from or to the `Centre` needs
/// an area to have one.
fn validate_moved(
    ability: &AbilityData,
    centre: bool,
    name: &str,
    at: &str,
    errors: &mut Vec<String>,
) {
    if ability.area.is_none() && !targets_unit(ability.target_type) {
        errors.push(format!(
            "{at}: a `{name}` moves the units its area picks or its unit target, never its caster"
        ));
    }
    if centre && ability.area.is_none() {
        errors.push(format!("{at}: a `{name}` at the `Centre` needs an `area`"));
    }
}

/// Whether an ability of `target` names a unit other than (or besides) its
/// caster.
pub(super) const fn targets_unit(target: TargetType) -> bool {
    matches!(
        target,
        TargetType::Enemy
            | TargetType::Friendly
            | TargetType::FriendlyNotSelf
            | TargetType::EnemyOrFriendly
            | TargetType::EnemyOrFriendlyNotSelf
            | TargetType::BondPartner
    )
}

/// Whether an ability of `target` takes a unit of either side (ADR 0106).
pub(super) const fn either_side(target: TargetType) -> bool {
    matches!(
        target,
        TargetType::EnemyOrFriendly | TargetType::EnemyOrFriendlyNotSelf
    )
}

/// Checks a timed move's pace (ADR 0106): exactly one of `speed_mm_per_s`
/// (within the engine's fastest) and `duration_ms` (whole ticks, at most
/// `forced::MAX_MOTION_MS`), so that a path up to `longest` mm takes at
/// most `MAX_MOTION_MS` and goes no faster than the fastest move.
fn validate_pace(
    speed_mm_per_s: Option<u32>,
    duration_ms: Option<u32>,
    longest: u32,
    at: &str,
    errors: &mut Vec<String>,
) {
    use crate::forced::{MAX_MOTION_MS, MAX_MOTION_SPEED_MM_PER_S};
    match (speed_mm_per_s, duration_ms) {
        (Some(speed), None) => {
            check_range(
                speed,
                1_000,
                MAX_MOTION_SPEED_MM_PER_S,
                at,
                "speed_mm_per_s",
                errors,
            );
            if speed > 0 && u64::from(longest) * 1_000 > u64::from(speed) * u64::from(MAX_MOTION_MS)
            {
                errors.push(format!(
                    "{at}: {longest} mm at `speed_mm_per_s` {speed} takes longer than {MAX_MOTION_MS} ms (a move is a moment)"
                ));
            }
        }
        (None, Some(ms)) => {
            check_time(ms, true, at, "duration_ms", errors);
            check_range(ms, 1, MAX_MOTION_MS, at, "duration_ms", errors);
            if ms > 0
                && u64::from(longest) * 1_000 > u64::from(MAX_MOTION_SPEED_MM_PER_S) * u64::from(ms)
            {
                errors.push(format!(
                    "{at}: {longest} mm in `duration_ms` {ms} is faster than {MAX_MOTION_SPEED_MM_PER_S} mm/s"
                ));
            }
        }
        _ => errors.push(format!(
            "{at}: a timed move needs exactly one of `speed_mm_per_s` and `duration_ms`"
        )),
    }
}

/// Checks a healing-done modifier (ADR 0103): `percent` within the
/// healing limits (0 only with a missing-health bonus), and the bonus's
/// step, size and cap.
pub(super) fn validate_healing_done(
    percent: i32,
    missing_health: Option<&MissingHealthData>,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let (min, max) = rules.map_or((-100, 1_000), |rules| {
        (
            rules.modifier_limits.min_healing_percent,
            rules.modifier_limits.max_healing_percent,
        )
    });
    if (percent == 0 && missing_health.is_none()) || !(min..=max).contains(&percent) {
        errors.push(format!(
            "{at}: `percent` is {percent}, must be {min} to {max} and not 0 without `missing_health`"
        ));
    }
    if let Some(bonus) = missing_health {
        let max = max.max(1) as u32;
        check_range(
            bonus.every_percent,
            1,
            99,
            at,
            "missing_health.every_percent",
            errors,
        );
        check_range(bonus.percent, 1, max, at, "missing_health.percent", errors);
        check_range(
            bonus.max_percent,
            bonus.percent,
            max,
            at,
            "missing_health.max_percent",
            errors,
        );
    }
}

/// Whether an ability is physical or martial for dispels (ADR 0105,
/// ADR 0107): a weapon blow (`weapon = true`), one of a `physical` school
/// of `rules` (Martial, Weapon, Blade), or one dealing `Physical` damage
/// (direct or over time).
pub fn is_martial(ability: &AbilityData, rules: Option<&CombatRules>) -> bool {
    ability.weapon
        || rules.is_some_and(|rules| {
            rules
                .schools
                .iter()
                .any(|school| school.physical && school.id == ability.school)
        })
        || ability.leaves().iter().any(|effect| match effect {
            EffectData::Damage { categories, .. }
            | EffectData::DamageOverTime { categories, .. } => {
                categories.to_vec().contains(&DamageCategory::Physical)
            }
            _ => false,
        })
}

/// Whether one effect of an ability is physical or martial for dispels
/// (ADR 0105, ADR 0107). An effect in a school of its own (decided
/// 2026-12-12) is when that school is `physical` or it deals `Physical`
/// damage; every other effect is when the ability is ([`is_martial`]).
pub fn is_martial_effect(
    ability: &AbilityData,
    effect: &EffectData,
    rules: Option<&CombatRules>,
) -> bool {
    let Some(school) = effect.own_school() else {
        return is_martial(ability, rules);
    };
    rules.is_some_and(|rules| {
        rules
            .schools
            .iter()
            .any(|known| known.physical && known.id == school)
    }) || match effect {
        EffectData::Damage { categories, .. } | EffectData::DamageOverTime { categories, .. } => {
            categories.to_vec().contains(&DamageCategory::Physical)
        }
        _ => false,
    }
}

/// Checks the dispel types of an ability's auras (ADR 0105): every debuff
/// has one (its effect's `dispel`, else the ability's); a physical or
/// martial ability's auras are `None` or `Bleed`; a healing reduction is
/// `None`.
pub(super) fn validate_dispel_types(
    ability: &AbilityData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    use crate::dispel::DispelType;
    // Each effect is judged by its own school (ADR 0107): the ability's
    // type binds every effect that inherits it.
    let not_martial = |martial: bool, kind: DispelType, at: &str, errors: &mut Vec<String>| {
        if martial && !matches!(kind, DispelType::Undispellable | DispelType::Bleed) {
            errors.push(format!(
                "{at}: a physical or martial ability's effects are never dispellable: `dispel` is `None` or `Bleed`, not `{}`",
                kind.name()
            ));
        }
    };
    let mut missing = false;
    for (index, effect) in ability.leaves().into_iter().enumerate() {
        let at = format!("{at} leaf {}", index + 1);
        let martial = is_martial_effect(ability, effect, rules);
        match effect.own_dispel() {
            Some(kind) => not_martial(martial, kind, &at, errors),
            None => {
                if let Some(kind) = ability.dispel {
                    not_martial(martial, kind, &at, errors);
                }
            }
        }
        if !effect.lasts() {
            continue;
        }
        match effect.own_dispel().or(ability.dispel) {
            None => missing = true,
            Some(kind) if effect.reduces_healing() && kind != DispelType::Undispellable => {
                errors.push(format!(
                    "{at}: a healing reduction is never dispellable: its `dispel` is `None`, not `{}` (name `dispel = \"None\"` on the effect when the ability's type is another)",
                    kind.name()
                ));
            }
            Some(kind)
                if !effect.leaves_debuff()
                    && !matches!(kind, DispelType::Magic | DispelType::Undispellable) =>
            {
                errors.push(format!(
                    "{at}: a buff's `dispel` is `Magic` or `None`, not `{}` (name it on the effect when the ability's type is another)",
                    kind.name()
                ));
            }
            Some(_) => {}
        }
    }
    if missing {
        errors.push(format!(
            "{at}: `dispel` is missing: every aura names its dispel type (`Magic`, `Poison`, `Curse` or `Bleed` for a debuff, `Magic` for a buff, or `None` when nothing dispels it), on the ability or on the effect"
        ));
    }
}

/// Checks a dispel's `on_each` trigger (ADR 0105): at least one effect,
/// each a `Heal` without a scale or a `GainResource` (to the `Caster`,
/// naming a resource of the class), fired once per aura taken.
pub(super) fn validate_each(
    class: Option<&ClassData>,
    ability: &AbilityData,
    trigger: &ShieldTriggerData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let mut fit = true;
    for (index, effect) in trigger.effects.iter().enumerate() {
        if !matches!(
            effect,
            EffectData::Heal { scale: None, .. } | EffectData::GainResource { .. }
        ) {
            errors.push(format!(
                "{at} effect {}: an `on_each` holds a `Heal` (without `scale`) or a `GainResource`",
                index + 1
            ));
            fit = false;
        }
        // The bearer may be of another class: a gain goes to the caster.
        if matches!(effect, EffectData::GainResource { .. }) && trigger.to == Recipient::Bearer {
            errors.push(format!(
                "{at} effect {}: an `on_each` `GainResource` goes to the dispel's `Caster`, not the unit it dispelled",
                index + 1
            ));
            fit = false;
        }
    }
    if fit {
        validate_trigger(class, ability, trigger, rules, at, errors);
    }
}

/// Most levels a counter has, and most uses a level takes (ADR 0231).
/// What an aura icon's corner shows (`MAX_AURA_LEVEL` in
/// `web/src/domain/units/auras.ts`).
const MAX_LEVELS: u32 = 9;
const MAX_LEVEL_USES: u32 = 20;

/// Checks a splash's reach, count and share.
fn validate_splash(splash: &SplashData, at: &str, errors: &mut Vec<String>) {
    check_range(
        splash.radius_mm,
        1,
        MAX_RANGE_MM,
        at,
        "splash.radius_mm",
        errors,
    );
    check_range(
        splash.max_targets,
        1,
        MAX_UNIT_CAP,
        at,
        "splash.max_targets",
        errors,
    );
    check_range(splash.percent, 1, 100, at, "splash.percent", errors);
}

/// Checks a choice's entries: each ability once, each changed, within the
/// limits of a plain modifier (the abilities themselves are checked in
/// [`validate_references`]).
pub(super) fn validate_changes(
    each: &[AbilityChangeData],
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    for (index, change) in each.iter().enumerate() {
        let at = format!("{at} change of `{}`", change.ability);
        if each[..index]
            .iter()
            .any(|other| other.ability == change.ability)
        {
            errors.push(format!("{at}: named twice"));
        }
        if !change.changes() {
            errors.push(format!(
                "{at}: changes nothing: give `instant`, `amount_percent`, `cost_percent`, `no_cooldown`, `no_conditions` or `splash`"
            ));
        }
        let most = rules.map_or(1_000, |rules| rules.modifier_limits.max_damage_percent);
        if !(-100..=most).contains(&change.amount_percent) {
            errors.push(format!("{at}: `amount_percent` must be -100 to {most}"));
        }
        if !(-100..=100).contains(&change.cost_percent) {
            errors.push(format!("{at}: `cost_percent` must be -100 to 100"));
        }
        if let Some(splash) = &change.splash {
            validate_splash(splash, &at, errors);
        }
    }
}

/// Whether a `ModifyAbilities` changes its abilities by itself (ADR 0114),
/// beyond turning on their `Empowered` branches.
pub(super) fn modifies_directly(effect: &EffectData) -> bool {
    matches!(
        *effect,
        EffectData::ModifyAbilities {
            instant,
            amount_percent,
            cost_percent,
            cooldown_ms,
            ref splash,
            ref pay_health_in,
            ref spread,
            ..
        } if instant
            || amount_percent != 0
            || cost_percent != 0
            || cooldown_ms.is_some()
            || splash.is_some()
            || pay_health_in.is_some()
            || spread.is_some()
    )
}

/// Whether one of the ability's `Conditional`s tests `Empowered` (ADR
/// 0114): a modifier naming the ability then changes it.
pub(super) fn ability_empowers(ability: &AbilityData) -> bool {
    ability.effects.iter().any(|effect| {
        matches!(
            effect,
            EffectData::Conditional {
                condition: ConditionData::Empowered,
                ..
            }
        )
    })
}

/// Checks a `Proc` (ADR 0114, M55) against its ability: what its trigger
/// allows of `to`, its filters and its effects.
pub(super) fn validate_proc(
    ability: &AbilityData,
    proc: &EffectData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let EffectData::Proc {
        duration_ms,
        on,
        to,
        range_mm,
        below_percent,
        ref abilities,
        category,
        ref units,
        order,
        direct,
        ref while_aura,
        ref unless_aura,
        cooldown_ms: proc_cooldown,
        chance_percent,
        once_per_unit,
        ref effects,
        ..
    } = *proc
    else {
        return;
    };
    use ProcTrigger as T;
    if ability.passive == duration_ms.is_some() {
        errors.push(format!(
            "{at}: a `Proc` has `duration_ms` on an ability that is cast, and none on a `passive` one"
        ));
    }
    if effects.is_empty() {
        errors.push(format!("{at}: `effects` is empty"));
    }
    check_range(chance_percent, 1, 100, at, "chance_percent", errors);
    if on == T::OnExpire && chance_percent < 100 {
        errors.push(format!(
            "{at}: `OnExpire` always fires (no `chance_percent`)"
        ));
    }
    // How far the lowest-health ally may be, or (Sink to the Roots) how
    // far the companion an aura's end teleports beside.
    let companion_teleport = on == T::OnExpire
        && effects.iter().any(|effect| {
            matches!(
                effect,
                EffectData::Teleport {
                    to: crate::forced::TeleportTo::Companion,
                    ..
                }
            )
        });
    let lowest = matches!(
        to,
        ProcRecipient::LowestHealthAlly | ProcRecipient::LowestHealthAllyNotSelf
    );
    if (lowest || companion_teleport || on == T::OnAllyLow) != range_mm.is_some() {
        errors.push(format!(
            "{at}: `range_mm` goes with `to = \"LowestHealthAlly\"` or `\"LowestHealthAllyNotSelf\"`, `OnAllyLow` or an `OnExpire` teleport to the companion (how far it may be), and each needs it"
        ));
    }
    if range_mm == Some(0) {
        errors.push(format!("{at}: `range_mm` must be above 0"));
    }
    if (on == T::OnAllyLow) != below_percent.is_some() {
        errors.push(format!(
            "{at}: `below_percent` goes with `OnAllyLow`, which needs it"
        ));
    }
    if let Some(percent) = below_percent {
        check_range(percent, 1, 100, at, "below_percent", errors);
    }
    if on == T::OnExpire {
        if duration_ms.is_none() {
            errors.push(format!("{at}: `OnExpire` needs an aura (`duration_ms`)"));
        }
        if to != ProcRecipient::Bearer || once_per_unit {
            errors.push(format!("{at}: `OnExpire` fires once, on its `Bearer`"));
        }
    }
    if on == T::OnBeat
        && (duration_ms.is_some()
            || to != ProcRecipient::Bearer
            || once_per_unit
            || !matches!(proc_cooldown, Some(ms) if ms > 0))
    {
        errors.push(format!(
            "{at}: `OnBeat` is a passive's, fires on its `Bearer`, and needs `cooldown_ms` (its beat)"
        ));
    }
    if once_per_unit && duration_ms.is_none() {
        errors.push(format!(
            "{at}: `once_per_unit` counts per aura: it needs `duration_ms`"
        ));
    }
    if (!units.is_empty() || order.is_some()) && on != T::OnPetHit {
        errors.push(format!("{at}: `units` and `order` are for `OnPetHit`"));
    }
    let blows = matches!(on, T::OnHitTaken | T::OnDamageDealt | T::OnPetHit);
    if (category.is_some() || direct) && !blows {
        errors.push(format!(
            "{at}: `category` and `direct` are for `OnHitTaken`, `OnDamageDealt` and `OnPetHit`"
        ));
    }
    if !abilities.is_empty() && matches!(on, T::OnPetHit | T::OnExpire | T::OnBeat | T::OnAllyLow) {
        errors.push(format!("{at}: `abilities` does not filter `{on:?}`"));
    }
    if while_aura.is_some() && while_aura == unless_aura {
        errors.push(format!(
            "{at}: `while_aura` and `unless_aura` name the same ability: it never fires"
        ));
    }
    // Who the effects reach: the bearer is a friend (a proc is a buff),
    // the other unit an enemy (for `OnExpire` the bearer).
    let side = match to {
        ProcRecipient::Other if !matches!(on, T::OnExpire | T::OnAllyLow) => Side::Enemies,
        _ => Side::Allies,
    };
    for (index, effect) in effects.iter().enumerate() {
        let at = format!("{at} proc effect {}", index + 1);
        let fits = match effect {
            // An aura's end lands heals, gains, buffs and a teleport only.
            EffectData::RefreshAura { .. } | EffectData::ReduceCooldown { .. }
                if on == T::OnExpire =>
            {
                false
            }
            EffectData::Heal { .. }
            | EffectData::GainResource { .. }
            | EffectData::RefreshAura { .. }
            | EffectData::ReduceCooldown { .. } => true,
            // No damage, direct or over time.
            EffectData::DamageOverTime { .. } => false,
            // Another ability's aura (checked in `validate_references`);
            // an aura's end lands its own effects only.
            EffectData::ApplyAura { .. } => on != T::OnExpire,
            // An aura's end lands at once, without the shield step.
            EffectData::Shield { .. } if on == T::OnExpire => false,
            EffectData::Shield { scale, .. } => {
                if matches!(scale, Some(ShieldScaleData::Trigger { .. })) && !blows {
                    errors.push(format!(
                        "{at}: a `Trigger` shield needs a proc on blows (`OnHitTaken`, `OnDamageDealt` or `OnPetHit`)"
                    ));
                }
                true
            }
            EffectData::Teleport { to, .. } => {
                on == T::OnExpire && *to == crate::forced::TeleportTo::Companion
            }
            // A modifier spent by the next cast (the user's request of
            // 2026-12-21: Arterial Surge's Vein Hook): it changes casts
            // from the next tick on and fires nothing, so the one-level
            // guard holds. Not one that cuts running cooldowns as it
            // lands.
            EffectData::ModifyAbilities {
                consume: true,
                cooldown_ms: None,
                ..
            } if on != T::OnExpire && to == ProcRecipient::Bearer => true,
            EffectData::Proc { .. }
            | EffectData::ModifyAbilities { .. }
            | EffectData::Link { .. }
            | EffectData::Stealth { .. } => false,
            other => other.lasts(),
        };
        if !fits {
            errors.push(format!(
                "{at}: a proc fires auras, `Heal`, `GainResource`, `RefreshAura` or `ReduceCooldown` (on `OnExpire` heals, gains, buffs and a `Teleport` to the companion only); no damage (direct or over time), moves, procs or ability modifiers"
            ));
            continue;
        }
        if matches!(effect, EffectData::Teleport { .. }) {
            continue;
        }
        validate_effect(effect, ability, Some(side), rules, &at, errors);
    }
}

/// Checks a shield trigger (ADR 0103): at least one effect, each helpful
/// (its recipient is the caster or the shield's bearer, both friendly), a
/// resource gain naming a resource of the class.
pub(super) fn validate_trigger(
    class: Option<&ClassData>,
    ability: &AbilityData,
    trigger: &ShieldTriggerData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    if trigger.effects.is_empty() {
        errors.push(format!("{at}: `effects` is empty"));
    }
    for (index, effect) in trigger.effects.iter().enumerate() {
        let at = format!("{at} effect {}", index + 1);
        match effect {
            EffectData::Heal { .. }
            | EffectData::HealOverTime { .. }
            | EffectData::GainResource { .. } => {}
            EffectData::MovementSpeed { percent, .. }
            | EffectData::DamageDone { percent, .. }
            | EffectData::HealingDone { percent, .. }
            | EffectData::HealingTaken { percent, .. }
                if *percent > 0 => {}
            EffectData::DamageTaken { percent, .. } if *percent < 0 => {}
            _ => {
                errors.push(format!(
                    "{at}: a shield trigger holds helpful effects (`Heal`, `HealOverTime`, `GainResource` or a buff)"
                ));
                continue;
            }
        }
        // The bearer may be of another class: a gain goes to the caster.
        if matches!(effect, EffectData::GainResource { .. }) && trigger.to == Recipient::Bearer {
            errors.push(format!(
                "{at}: a `GainResource` goes to the shield's `Caster`, not its `Bearer`"
            ));
            continue;
        }
        if let EffectData::GainResource { resource, .. } = effect {
            match class {
                Some(class) if !class.resources.iter().any(|held| held.id == *resource) => {
                    errors.push(format!(
                        "{at}: `resource` `{resource}` is not a resource of class `{}`",
                        class.id
                    ));
                }
                Some(_) => {}
                None => errors.push(format!(
                    "{at}: a shared ability has no class, so no resource to gain"
                )),
            }
        }
        validate_effect(effect, ability, Some(Side::Allies), rules, &at, errors);
    }
}
