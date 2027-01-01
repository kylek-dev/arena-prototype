//! Checks of conditions, and what a condition reads.

use super::*;

/// Deepest level of a condition: `Any` and `All` nest at most three levels
/// deep, with plain conditions at the fourth.
const MAX_CONDITION_DEPTH: usize = 4;

/// Checks one condition's own values (its ability ids are checked in
/// [`validate_references`]).
/// [`validate_condition`] for an area's filter, where `IsCastTarget` may
/// stand (ADR 0115).
pub(super) fn validate_filter(
    condition: &ConditionData,
    at: &str,
    depth: usize,
    errors: &mut Vec<String>,
) {
    match condition {
        ConditionData::IsCastTarget => {}
        ConditionData::Any { conditions } | ConditionData::All { conditions }
            if depth < MAX_CONDITION_DEPTH && !conditions.is_empty() =>
        {
            for (index, inner) in conditions.iter().enumerate() {
                validate_filter(inner, &format!("{at}.{}", index + 1), depth + 1, errors);
            }
        }
        _ => validate_condition(condition, at, depth, errors),
    }
}

/// Whether a condition names the cast's target (ADR 0115), in any part of
/// an `Any` or `All`.
pub(crate) fn names_cast_target(condition: &ConditionData) -> bool {
    match condition {
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            conditions.iter().any(names_cast_target)
        }
        ConditionData::IsCastTarget => true,
        _ => false,
    }
}

pub(super) fn validate_condition(
    condition: &ConditionData,
    at: &str,
    depth: usize,
    errors: &mut Vec<String>,
) {
    match condition {
        ConditionData::TargetHealthAbove { percent }
        | ConditionData::TargetHealthBelow { percent } => {
            check_range(*percent, 1, 99, at, "percent", errors)
        }
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            if conditions.is_empty() {
                errors.push(format!("{at}: `conditions` is empty"));
            }
            if depth >= MAX_CONDITION_DEPTH {
                errors.push(format!(
                    "{at}: `Any` and `All` nest more than {} levels deep",
                    MAX_CONDITION_DEPTH - 1
                ));
                return;
            }
            for (index, inner) in conditions.iter().enumerate() {
                validate_condition(inner, &format!("{at}.{}", index + 1), depth + 1, errors);
            }
        }
        ConditionData::CasterSummons {
            at_least, at_most, ..
        } => {
            check_range(*at_least, 0, MAX_UNIT_CAP, at, "at_least", errors);
            match at_most {
                Some(most) => check_range(*most, *at_least, MAX_UNIT_CAP, at, "at_most", errors),
                None if *at_least == 0 => errors.push(format!(
                    "{at}: `CasterSummons` needs `at_least` or `at_most`"
                )),
                None => {}
            }
        }
        ConditionData::CasterResource {
            at_least, at_most, ..
        } => match at_most {
            Some(most) => check_range(*most, *at_least, MAX_AMOUNT, at, "at_most", errors),
            None => check_range(*at_least, 1, MAX_AMOUNT, at, "at_least", errors),
        },
        ConditionData::SummonWithin { within_mm, .. } => {
            check_range(*within_mm, 1, MAX_RANGE_MM, at, "within_mm", errors)
        }
        // Only as a `Conditional`'s own condition, where the ability being
        // resolved is known (`validate_ability`, ADR 0114).
        ConditionData::Empowered => errors.push(format!(
            "{at}: `Empowered` is only a `Conditional`'s own condition"
        )),
        ConditionData::IsCastTarget => errors.push(format!(
            "{at}: `IsCastTarget` is only in an area's `filters`"
        )),
        ConditionData::CastTargetHasAura { .. } => errors.push(format!(
            "{at}: `CastTargetHasAura` is only a `Conditional`'s own condition"
        )),
        ConditionData::TargetHasAura { .. }
        | ConditionData::TargetLacksAura { .. }
        | ConditionData::CasterHasAura { .. }
        | ConditionData::TargetStunned
        | ConditionData::TargetLostControl
        | ConditionData::TargetSlowedOrRooted
        | ConditionData::CasterStealthed
        | ConditionData::CasterBehind => {}
    }
}

/// Whether a condition reads where units stand and face (ADR 0112:
/// `CasterBehind`), which a cast gate does not see.
pub(super) fn reads_places(condition: &ConditionData) -> bool {
    match condition {
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            conditions.iter().any(reads_places)
        }
        ConditionData::CasterBehind => true,
        _ => false,
    }
}

/// Every unit id a condition names (ADR 0110).
pub(super) fn condition_units<'a>(condition: &'a ConditionData, out: &mut Vec<&'a String>) {
    match condition {
        ConditionData::CasterSummons { unit, .. } | ConditionData::SummonWithin { unit, .. } => {
            out.push(unit)
        }
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            for inner in conditions {
                condition_units(inner, out);
            }
        }
        _ => {}
    }
}

/// Whether a condition tests the spell's target (any part of an `Any` or
/// `All`), which a `Ground` cast does not have (ADR 0101).
pub(super) fn reads_target(condition: &ConditionData) -> bool {
    match condition {
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            conditions.iter().any(reads_target)
        }
        ConditionData::CasterHasAura { .. }
        | ConditionData::CasterResource { .. }
        | ConditionData::CasterSummons { .. }
        | ConditionData::CasterStealthed
        | ConditionData::Empowered => false,
        ConditionData::SummonWithin { .. }
        | ConditionData::CasterBehind
        | ConditionData::TargetHealthAbove { .. }
        | ConditionData::TargetHealthBelow { .. }
        | ConditionData::TargetHasAura { .. }
        | ConditionData::TargetLacksAura { .. }
        | ConditionData::TargetStunned
        | ConditionData::TargetLostControl
        | ConditionData::TargetSlowedOrRooted
        | ConditionData::CastTargetHasAura { .. }
        | ConditionData::IsCastTarget => true,
    }
}

/// Every resource a condition names.
pub(super) fn condition_resources<'a>(condition: &'a ConditionData, out: &mut Vec<&'a String>) {
    match condition {
        ConditionData::CasterResource { resource, .. } => out.push(resource),
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            for inner in conditions {
                condition_resources(inner, out);
            }
        }
        _ => {}
    }
}

/// Every ability id a condition names.
pub(super) fn condition_abilities<'a>(condition: &'a ConditionData, out: &mut Vec<&'a String>) {
    match condition {
        ConditionData::TargetHasAura { ability, .. }
        | ConditionData::TargetLacksAura { ability, .. }
        | ConditionData::CastTargetHasAura { ability }
        | ConditionData::CasterHasAura { ability } => out.push(ability),
        ConditionData::Any { conditions } | ConditionData::All { conditions } => {
            for inner in conditions {
                condition_abilities(inner, out);
            }
        }
        _ => {}
    }
}
