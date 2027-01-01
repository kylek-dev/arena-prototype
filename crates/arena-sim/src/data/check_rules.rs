//! Checks of the shared rules of `combat.toml`.

use super::*;

/// An `ApplyCC`'s overrides of its category's behaviour (ADR 0118), or a
/// category's defaults.
#[derive(Clone, Copy)]
pub(super) struct ControlOverrides<'a> {
    pub(super) motion: Option<crate::spells::Motion>,
    pub(super) flee_from: Option<crate::spells::FleeFrom>,
    pub(super) breaks: Option<BreaksData>,
    pub(super) immune: Option<&'a HeldImmunityData>,
}

/// Checks one control behaviour (ADR 0118): stun, incapacitate and fear
/// hold still or flee, a root holds still, silence and disarm leave the
/// unit free; whom it flees from only for a flight; a threshold of 1–100
/// percent; a held immunity that is immune to something. `motion` is the
/// behaviour's motion once the category's default is applied.
pub(super) fn check_control_behaviour(
    control: Control,
    overrides: ControlOverrides<'_>,
    motion: crate::spells::Motion,
    at: &str,
    errors: &mut Vec<String>,
) {
    use crate::spells::Motion;
    let allowed: &[Motion] = match control {
        Control::Stun | Control::Incapacitate | Control::Fear => &[Motion::Still, Motion::Flee],
        Control::Root => &[Motion::Still],
        Control::Silence | Control::Disarm => &[Motion::Free],
    };
    if let Some(motion) = overrides.motion
        && !allowed.contains(&motion)
    {
        errors.push(format!(
            "{at}: `motion` `{motion:?}` is not for a {control:?} (it may be {allowed:?})"
        ));
    }
    if overrides.flee_from.is_some() && motion != Motion::Flee {
        errors.push(format!("{at}: `flee_from` is only for `motion = \"Flee\"`"));
    }
    if let Some(BreaksData::Threshold { percent, grace_ms }) = overrides.breaks {
        check_range(percent, 1, 100, at, "breaks.percent", errors);
        check_time(grace_ms, false, at, "breaks.grace_ms", errors);
    }
    if let Some(immune) = overrides.immune {
        for (index, kind) in immune.to.iter().enumerate() {
            if immune.to[..index].contains(kind) {
                errors.push(format!("{at}: `immune.to` names `{kind:?}` twice"));
            }
        }
        if immune.category.is_some() && immune.to.contains(&ImmuneTo::Damage) {
            errors.push(format!(
                "{at}: `immune.category` narrows damage immunity; with `Damage` in `to` it is immune to all damage already"
            ));
        }
        if immune.to.is_empty() && immune.category.is_none() && !immune.untargetable {
            errors.push(format!(
                "{at}: `immune` needs `to`, a `category` or `untargetable`"
            ));
        }
    }
}

pub(super) fn validate_rules(rules: &CombatRules, path: &str, errors: &mut Vec<String>) {
    // The haste formula rounds the GCD up to whole ticks, so any length works.
    check_range(rules.gcd_ms, 1, 10_000, path, "gcd_ms", errors);
    check_range(
        rules.melee_reach_mm,
        1,
        i32::MAX as u32,
        path,
        "melee_reach_mm",
        errors,
    );
    check_range(
        rules.melee_arc_degrees,
        1,
        180,
        path,
        "melee_arc_degrees",
        errors,
    );
    for (field, value, most) in [
        ("backward_percent", rules.backward_percent, 100),
        ("backward_arc_degrees", rules.backward_arc_degrees, 180),
    ] {
        check_range(value, 1, most, path, field, errors);
    }
    check_time(rules.cast_buffer_ms, false, path, "cast_buffer_ms", errors);
    check_range(
        rules.haste.step_percent,
        1,
        100,
        path,
        "haste.step_percent",
        errors,
    );
    check_range(
        rules.haste.step_ms,
        0,
        rules.gcd_ms,
        path,
        "haste.step_ms",
        errors,
    );
    let limits = &rules.modifier_limits;
    for (field, value, min, max) in [
        (
            "modifier_limits.min_speed_percent",
            limits.min_speed_percent,
            0,
            100,
        ),
        (
            "modifier_limits.max_speed_percent",
            limits.max_speed_percent,
            100,
            1_000,
        ),
        (
            "modifier_limits.min_damage_percent",
            limits.min_damage_percent,
            -100,
            0,
        ),
        (
            "modifier_limits.max_damage_percent",
            limits.max_damage_percent,
            0,
            1_000,
        ),
        (
            "modifier_limits.min_healing_percent",
            limits.min_healing_percent,
            -100,
            0,
        ),
        (
            "modifier_limits.max_healing_percent",
            limits.max_healing_percent,
            0,
            1_000,
        ),
    ] {
        if !(min..=max).contains(&value) {
            errors.push(format!(
                "{path}: `{field}` is {value}, must be {min} to {max}"
            ));
        }
    }
    if ticks(rules.cast_buffer_ms) > u32::from(u8::MAX) {
        errors.push(format!(
            "{path}: `cast_buffer_ms` {} ms is more than {} ticks",
            rules.cast_buffer_ms,
            u8::MAX
        ));
    }
    check_range(
        rules.crit.damage_percent,
        100,
        1_000,
        path,
        "crit.damage_percent",
        errors,
    );
    check_range(
        rules.crit.chance_percent,
        0,
        100,
        path,
        "crit.chance_percent",
        errors,
    );
    let stats = &rules.stats;
    // A build is one byte a stat on the wire.
    check_range(stats.points, 0, 255, path, "stats.points", errors);
    for (field, per_point, most) in [
        (
            "stats.cast_speed_permille",
            stats.cast_speed_permille,
            1_000,
        ),
        ("stats.crit_permille", stats.crit_permille, 1_000),
        // Every point in defense still leaves some damage.
        ("stats.defense_permille", stats.defense_permille, 900),
        ("stats.ruin_permille", stats.ruin_permille, 1_000),
    ] {
        let all = per_point.saturating_mul(stats.points);
        if all > most {
            errors.push(format!(
                "{path}: `{field}` is {per_point}: every point in it gives {all}, more than {most}"
            ));
        }
    }
    if !stats.default_build.is_valid_under(rules) {
        errors.push(format!(
            "{path}: `stats.default_build` spends {} of {} points",
            stats.default_build.total(),
            stats.points
        ));
    }
    check_range(
        u32::from(rules.resilience.reduction_percent),
        0,
        100,
        path,
        "resilience.reduction_percent",
        errors,
    );
    check_range(
        u32::from(rules.resilience.proc_chance_percent),
        0,
        100,
        path,
        "resilience.proc_chance_percent",
        errors,
    );
    let dr = &rules.diminishing_returns;
    let own = dr.displacement.as_ref();
    for (field, steps, window) in
        std::iter::once(("diminishing_returns", &dr.steps_percent, dr.reset_window_ms)).chain(
            own.map(|own| {
                (
                    "diminishing_returns.displacement",
                    &own.steps_percent,
                    own.reset_window_ms,
                )
            }),
        )
    {
        if steps.is_empty() || steps.iter().any(|&step| step > 100) {
            errors.push(format!(
                "{path}: `{field}.steps_percent` must list percentages from 0 to 100"
            ));
        } else if steps.windows(2).any(|pair| pair[1] > pair[0]) || steps.last() != Some(&0) {
            errors.push(format!(
                "{path}: `{field}.steps_percent` must never rise and must end at 0"
            ));
        }
        let name = format!("{field}.reset_window_ms");
        check_time(window, true, path, &name, errors);
        if steps.len() > usize::from(u8::MAX) {
            errors.push(format!(
                "{path}: `{field}.steps_percent` lists more than {} steps",
                u8::MAX
            ));
        }
    }
    for control in Control::ALL {
        if dr.kinds.of(control) == DrKind::Displacement {
            errors.push(format!(
                "{path}: `diminishing_returns.kinds`: {control:?} cannot count as Displacement (knockbacks, pulls and teleports only)"
            ));
        }
        let defaults = rules.controls.of(control);
        if defaults.periodic_percent > 100 {
            errors.push(format!(
                "{path}: `controls.{}.periodic_percent` {} is above 100",
                format!("{control:?}").to_lowercase(),
                defaults.periodic_percent
            ));
        }
        check_control_behaviour(
            control,
            ControlOverrides {
                motion: Some(defaults.motion),
                flee_from: None,
                breaks: Some(defaults.breaks),
                immune: defaults.immune.as_ref(),
            },
            defaults.motion,
            &format!(
                "{path}: `controls.{}`",
                format!("{control:?}").to_lowercase()
            ),
            errors,
        );
    }
    check_time(
        rules.area_caps.min_damage_cooldown_ms,
        false,
        path,
        "area_caps.min_damage_cooldown_ms",
        errors,
    );
    check_range(
        rules.shields.max_absorb_percent,
        1,
        1_000,
        path,
        "shields.max_absorb_percent",
        errors,
    );
    check_range(
        rules.links.max_redirect_percent,
        1,
        100,
        path,
        "links.max_redirect_percent",
        errors,
    );
    // The preparation phase (ADR 0119): whole ticks, at most a minute.
    check_time(
        rules.round.preparation_ms,
        false,
        path,
        "round.preparation_ms",
        errors,
    );
    check_range(
        rules.round.preparation_ms,
        0,
        MAX_PREPARATION_MS,
        path,
        "round.preparation_ms",
        errors,
    );
    check_time(
        rules.round.preparation_carry_min_ms,
        false,
        path,
        "round.preparation_carry_min_ms",
        errors,
    );
    check_range(
        rules.round.preparation_carry_min_ms,
        0,
        MAX_CARRY_MIN_MS,
        path,
        "round.preparation_carry_min_ms",
        errors,
    );
    for (field, cap) in [
        ("area_caps.damage", rules.area_caps.damage),
        ("area_caps.crowd_control", rules.area_caps.crowd_control),
        ("area_caps.heal", rules.area_caps.heal),
    ] {
        check_range(
            u32::from(cap),
            1,
            crate::arena::MAX_ROSTER as u32,
            path,
            field,
            errors,
        );
    }
    check_wait(
        rules.hub.healing_dummy_reset_ms,
        path,
        "hub.healing_dummy_reset_ms",
        errors,
    );
    check_wait(
        rules.hub.tank_dummy_swing_ms,
        path,
        "hub.tank_dummy_swing_ms",
        errors,
    );
    check_range(
        rules.hub.tank_dummy_damage,
        1,
        MAX_TANK_DUMMY_DAMAGE,
        path,
        "hub.tank_dummy_damage",
        errors,
    );
    check_range(
        rules.hub.tank_dummy_reach_mm,
        1,
        MAX_TANK_DUMMY_REACH_MM,
        path,
        "hub.tank_dummy_reach_mm",
        errors,
    );
    validate_schools(&rules.schools, path, errors);
    let resources = &rules.resources;
    check_wait(
        resources.out_of_combat_ms,
        path,
        "resources.out_of_combat_ms",
        errors,
    );
    if !(-100..=0).contains(&resources.min_rate_percent) {
        errors.push(format!(
            "{path}: `resources.min_rate_percent` is {}, must be -100 to 0",
            resources.min_rate_percent
        ));
    }
    if !(0..=1_000).contains(&resources.max_rate_percent) {
        errors.push(format!(
            "{path}: `resources.max_rate_percent` is {}, must be 0 to 1000",
            resources.max_rate_percent
        ));
    }
    let health = &rules.health_regen;
    if *health != HealthRegenRules::default() {
        for (percent, field) in [
            (health.match_permille, "health_regen.match_permille"),
            (health.world_permille, "health_regen.world_permille"),
        ] {
            if percent > 100 {
                errors.push(format!("{path}: `{field}` is {percent}, must be 0 to 100"));
            }
        }
        check_time(health.every_ms, true, path, "health_regen.every_ms", errors);
        if health.every_ms > 1_000 {
            errors.push(format!(
                "{path}: `health_regen.every_ms` {} ms is longer than 1000 ms",
                health.every_ms
            ));
        }
    }
    let summons = &rules.summons;
    check_range(
        summons.reference_health,
        1,
        MAX_AMOUNT,
        path,
        "summons.reference_health",
        errors,
    );
    check_range(
        summons.max_per_team,
        0,
        MAX_SUMMONS_PER_TEAM,
        path,
        "summons.max_per_team",
        errors,
    );
}

/// Most `summons.max_per_team` may be (ADR 0110): a match's six players
/// and two teams of summons fill a match's roster
/// (`arena::MAX_MATCH_ROSTER`, 44), the most a match snapshot carries.
pub const MAX_SUMMONS_PER_TEAM: u32 = 19;
/// Most of one unit an owner may have (`cap` plus every `cap_raised_by`).
pub const MAX_UNIT_CAP: u32 = 12;

/// What an ability's `school` says when it has none (ADR 0107).
pub const NO_SCHOOL: &str = "None";

/// Checks the school list (ADR 0107): at least one, at most
/// [`crate::schools::MAX_SCHOOLS`], each a capitalised word used once and
/// never "None".
fn validate_schools(schools: &[SchoolData], path: &str, errors: &mut Vec<String>) {
    if schools.is_empty() {
        errors.push(format!("{path}: `schools` is empty"));
    }
    if schools.len() > crate::schools::MAX_SCHOOLS {
        errors.push(format!(
            "{path}: `schools` lists {}, at most {} are allowed",
            schools.len(),
            crate::schools::MAX_SCHOOLS
        ));
    }
    for (index, school) in schools.iter().enumerate() {
        let word = school
            .id
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase())
            && school.id.chars().all(|c| c.is_ascii_alphabetic());
        if !word || school.id == NO_SCHOOL {
            errors.push(format!(
                "{path}: school `{}`: `id` must be one capitalised word, not \"{NO_SCHOOL}\"",
                school.id
            ));
        }
        if schools[..index].iter().any(|other| other.id == school.id) {
            errors.push(format!(
                "{path}: school `{}`: `id` is used twice",
                school.id
            ));
        }
    }
}

/// Checks an ability's resource rules (ADR 0108) and its effects'
/// schools (ADR 0107): a health cost below the class's pool, a finisher's
/// spend, what `per_spent` needs, a passive ability's shape, and that a
/// school no interrupt locks is not named with `usable_while = ["Lockout"]`.
pub(super) fn validate_resource_rules(
    class: Option<&ClassData>,
    ability: &AbilityData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    // Every interrupt is free and off the global cooldown, in every class
    // (the user's request of 2026-12-21).
    if ability
        .leaves()
        .iter()
        .any(|effect| matches!(effect, EffectData::Interrupt { .. }))
        && (ability.resource_cost > 0
            || ability.health_cost > 0
            || ability.spend_all.is_some()
            || ability.gcd != Gcd::Off)
    {
        errors.push(format!(
            "{at}: an interrupt costs nothing (no `resource_cost`, `health_cost` or \
             `spend_all`) and is off the global cooldown (`gcd = \"Off\"`)"
        ));
    }
    if ability.heals_caster && ability.health_cost == 0 {
        errors.push(format!(
            "{at}: `heals_caster` is for an ability with a `health_cost`"
        ));
    }
    if ability.health_cost > 0 {
        match class {
            Some(class) => check_range(
                ability.health_cost,
                1,
                class.health_pool.saturating_sub(1).max(1),
                at,
                "health_cost",
                errors,
            ),
            None => errors.push(format!(
                "{at}: a shared ability costs nothing: no `health_cost`"
            )),
        }
    }
    if let Some(spend) = &ability.spend_all {
        match class.and_then(|class| {
            class
                .resources
                .iter()
                .find(|held| held.id == spend.resource)
        }) {
            Some(held) => check_range(spend.min, 1, held.max, at, "spend_all.min", errors),
            None => errors.push(format!(
                "{at}: `spend_all.resource` `{}` is not a resource of its class",
                spend.resource
            )),
        }
        if spend.resource == ability.resource {
            errors.push(format!(
                "{at}: `spend_all` spends all of `{}`, so `resource` names another (or `None`)",
                spend.resource
            ));
        }
        if let Some(refund) = &spend.refund {
            match class.and_then(|class| {
                class
                    .resources
                    .iter()
                    .find(|held| held.id == refund.resource)
            }) {
                Some(held) => {
                    check_range(
                        refund.amount,
                        1,
                        held.max,
                        at,
                        "spend_all.refund.amount",
                        errors,
                    );
                }
                None => errors.push(format!(
                    "{at}: `spend_all.refund.resource` `{}` is not a resource of its class",
                    refund.resource
                )),
            }
            if refund.resource == spend.resource {
                errors.push(format!(
                    "{at}: `spend_all.refund` gives back `{}`, the resource it spends all of",
                    refund.resource
                ));
            }
            check_range(
                refund.per,
                1,
                u32::from(u16::MAX),
                at,
                "spend_all.refund.per",
                errors,
            );
        }
    }
    for leaf in ability.leaves() {
        let per_spent = leaf.per_spent();
        if per_spent > 0 && ability.spend_all.is_none() {
            errors.push(format!("{at}: `per_spent` needs a finisher (`spend_all`)"));
        }
        if per_spent > MAX_AMOUNT / 1_000 {
            errors.push(format!(
                "{at}: `per_spent` {per_spent} is more than {} per point",
                MAX_AMOUNT / 1_000
            ));
        }
        let zero = match *leaf {
            EffectData::DamageOverTime {
                health_percent: 1..,
                ..
            } => false,
            EffectData::Damage { amount, .. }
            | EffectData::Heal { amount, .. }
            | EffectData::DamageOverTime { amount, .. } => amount == 0,
            _ => false,
        };
        if zero && per_spent == 0 {
            errors.push(format!("{at}: `amount` is 0 without `per_spent`"));
        }
        validate_spent_steps(class, ability, leaf.spent_steps(), at, errors);
        if let Some(key) = leaf.own_school()
            && let Some(rules) = rules
            && !rules.schools.iter().any(|school| school.id == key)
        {
            errors.push(format!(
                "{at}: effect `school` `{key}` is not a school of combat.toml"
            ));
        }
    }
    if let Some(rules) = rules
        && ability.usable_while.contains(&Hindrance::Lockout)
        && rules
            .schools
            .iter()
            .any(|school| school.id == ability.school && !school.lockable)
    {
        errors.push(format!(
            "{at}: `usable_while` names `Lockout`, but no interrupt locks school `{}`",
            ability.school
        ));
    }
    if ability.passive {
        // A proc's own effects fire elsewhere (ADR 0114).
        let lasting = ability
            .effects
            .iter()
            .flat_map(|effect| match effect {
                EffectData::Proc { .. } => vec![effect],
                other => other.leaves(),
            })
            .all(|effect| {
                effect.lasts() && !effect.leaves_debuff()
                    || matches!(
                        effect,
                        EffectData::DamageOverTime { .. } | EffectData::Proc { .. }
                    )
            });
        if ability.target_type != TargetType::SelfTarget
            || ability.cast_time_ms != 0
            || ability.cooldown_ms != 0
            || ability.gcd != Gcd::Off
            || ability.resource != "None"
            || ability.health_cost != 0
            || ability.spend_all.is_some()
            || ability.area.is_some()
            || !ability.conditions.is_empty()
            || !lasting
        {
            errors.push(format!(
                "{at}: a `passive` ability is `Self`, instant, `gcd = \"Off\"`, free, without cooldown, area or conditions, and only leaves auras"
            ));
        }
    }
}
