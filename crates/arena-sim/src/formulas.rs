//! Combat formulas. Their numbers are the global rules in
//! `assets/data/combat.toml` ([`crate::data::CombatRules`]).

use crate::TICKS_PER_SECOND;
use crate::data::{CombatData, CombatRules};

fn rules() -> &'static CombatRules {
    CombatData::embedded().rules()
}

/// Most damage one resilience proc prevents, in percent.
pub fn resilience_percentage() -> u8 {
    rules().resilience.reduction_percent
}

/// Chance in percent that resilience reduces a hit.
pub fn resilience_proc_chance() -> u8 {
    rules().resilience.proc_chance_percent
}

// The match supplies a roll from 0 to 99.
pub fn calculate_crit_damage(damage: u32, crit_percentage: u8, roll: u8) -> u32 {
    crit_damage(rules(), damage, u32::from(crit_percentage), roll)
}

/// [`calculate_crit_damage`] under the given rules: `damage` strikes
/// critically when `roll` (0 to 99) is below `chance_percent`.
pub fn crit_damage(rules: &CombatRules, damage: u32, chance_percent: u32, roll: u8) -> u32 {
    if u32::from(roll) >= chance_percent.min(100) {
        return damage;
    }
    critical_damage(rules, damage)
}

/// What a critical strike of `damage` deals (`crit.damage_percent`).
pub fn critical_damage(rules: &CombatRules, damage: u32) -> u32 {
    let critical_damage = u64::from(damage) * u64::from(rules.crit.damage_percent) / 100;
    critical_damage.min(u64::from(u32::MAX)) as u32
}

/// A cast of `ticks` started `permille` faster (ADR 0168): rounded up to
/// whole ticks, so a timed cast keeps at least one; an instant one stays
/// instant.
pub fn hastened_ticks(ticks: u32, permille: u32) -> u32 {
    (u64::from(ticks) * 1_000).div_ceil(1_000 + u64::from(permille)) as u32
}

/// `damage` after `permille` of defense (ADR 0168), rounded down like
/// every damage modifier.
pub fn defended_damage(damage: u32, permille: u32) -> u32 {
    (u64::from(damage) * u64::from(1_000 - permille.min(1_000)) / 1_000) as u32
}

/// `damage` after `permille` of Ruin (ADR 0165), rounded down like every
/// damage modifier.
pub fn ruinous_damage(damage: u32, permille: u32) -> u32 {
    let damage = u64::from(damage) * u64::from(1_000 + permille) / 1_000;
    damage.min(u64::from(u32::MAX)) as u32
}

// Every full `haste.step_percent` of haste removes `haste.step_ms` (5% and
// 50 ms in combat.toml). Use 100 for normal GCD or 50 for half.
pub fn calculate_gcd_ticks(haste_percentage: u32, gcd_multiplier_percentage: u32) -> u32 {
    gcd_ticks(rules(), haste_percentage, gcd_multiplier_percentage)
}

/// [`calculate_gcd_ticks`] under the given rules.
pub fn gcd_ticks(
    rules: &CombatRules,
    haste_percentage: u32,
    gcd_multiplier_percentage: u32,
) -> u32 {
    let haste_steps = haste_percentage / rules.haste.step_percent;
    let reduction_ms = haste_steps.saturating_mul(rules.haste.step_ms);
    let gcd_ms = rules.gcd_ms.saturating_sub(reduction_ms);
    let scaled_ms = u64::from(gcd_ms) * u64::from(gcd_multiplier_percentage) / 100;

    // Round up to the next simulation tick.
    (scaled_ms * TICKS_PER_SECOND).div_ceil(1_000) as u32
}

/// Duration of a crowd control of `base_ticks` after `prior_applications`
/// landed applications of its DR kind on the target within the window
/// (`crate::diminishing`, ADR 0098). A result of 0 means it does not land.
/// The steps are `diminishing_returns.steps_percent`; later applications use
/// the last step. Partial ticks round up. The same steps scale displacement
/// distances, unless `diminishing_returns.displacement` gives them others.
pub fn cc_duration_ticks(rules: &CombatRules, base_ticks: u32, prior_applications: u8) -> u32 {
    let steps = &rules.diminishing_returns.steps_percent;
    let step = steps[usize::from(prior_applications).min(steps.len() - 1)];
    diminished(base_ticks, step)
}

/// `full` (ticks or millimetres) at a diminishing-returns step of `percent`,
/// rounded up.
pub fn diminished(full: u32, percent: u32) -> u32 {
    (u64::from(full) * u64::from(percent)).div_ceil(100) as u32
}

pub fn damage_after_buffs(damage: u32, damage_done_bonus: u16, damage_taken_reduction: u8) -> u32 {
    let outgoing_multiplier = 100 + u64::from(damage_done_bonus);
    let incoming_multiplier = 100 - u64::from(damage_taken_reduction.min(100));
    let adjusted_damage = u64::from(damage) * outgoing_multiplier * incoming_multiplier / 10_000;

    adjusted_damage.min(u64::from(u32::MAX)) as u32
}

// The match supplies a chance roll from 0 to 99 and a reduction roll from 1 to 30.
pub fn damage_after_resilience(damage: u32, chance_roll: u8, reduction_roll: u8) -> u32 {
    resilient_damage(rules(), damage, chance_roll, reduction_roll)
}

/// [`damage_after_resilience`] under the given rules.
pub fn resilient_damage(
    rules: &CombatRules,
    damage: u32,
    chance_roll: u8,
    reduction_roll: u8,
) -> u32 {
    if chance_roll >= rules.resilience.proc_chance_percent {
        return damage;
    }

    let reduction = reduction_roll.min(rules.resilience.reduction_percent);
    let prevented_damage = u64::from(damage) * u64::from(reduction) / 100;

    damage - prevented_damage as u32
}
