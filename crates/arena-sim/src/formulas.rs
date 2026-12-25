//! Combat formulas. Their numbers are the global rules in
//! `assets/data/combat.toml` ([`crate::data::CombatRules`]).

use crate::TICKS_PER_SECOND;
use crate::data::{CombatData, CombatRules};

fn rules() -> &'static CombatRules { CombatData::embedded().rules() }

pub fn resilience_percentage() -> u8 { rules().resilience.reduction_percent }
pub fn resilience_proc_chance() -> u8 { rules().resilience.proc_chance_percent }

pub fn calculate_crit_damage(damage: u32, crit_percentage: u8, roll: u8) -> u32 {
    crit_damage(rules(), damage, u32::from(crit_percentage), roll)
}
pub fn crit_damage(rules: &CombatRules, damage: u32, chance_percent: u32, roll: u8) -> u32 {
    if u32::from(roll) >= chance_percent.min(100) { return damage; }
    critical_damage(rules, damage)
}
pub fn critical_damage(rules: &CombatRules, damage: u32) -> u32 {
    let critical_damage = u64::from(damage) * u64::from(rules.crit.damage_percent) / 100;
    critical_damage.min(u64::from(u32::MAX)) as u32
}
pub fn hastened_ticks(ticks: u32, permille: u32) -> u32 {
    (u64::from(ticks) * 1_000).div_ceil(1_000 + u64::from(permille)) as u32
}
pub fn defended_damage(damage: u32, permille: u32) -> u32 {
    (u64::from(damage) * u64::from(1_000 - permille.min(1_000)) / 1_000) as u32
}
pub fn ruinous_damage(damage: u32, permille: u32) -> u32 {
    (u64::from(damage) * u64::from(1_000 + permille) / 1_000).min(u64::from(u32::MAX)) as u32
}
pub fn calculate_gcd_ticks(haste_percentage: u32, gcd_multiplier_percentage: u32) -> u32 {
    gcd_ticks(rules(), haste_percentage, gcd_multiplier_percentage)
}
pub fn gcd_ticks(rules: &CombatRules, haste_percentage: u32, gcd_multiplier_percentage: u32) -> u32 {
    let haste_steps = haste_percentage / rules.haste.step_percent;
    let reduction_ms = haste_steps.saturating_mul(rules.haste.step_ms);
    let gcd_ms = rules.gcd_ms.saturating_sub(reduction_ms);
    let scaled_ms = u64::from(gcd_ms) * u64::from(gcd_multiplier_percentage) / 100;

    // Round up to the next simulation tick.
    (scaled_ms * TICKS_PER_SECOND).div_ceil(1_000) as u32
}

/// Duration of a crowd control after prior applications within the DR window.
pub fn cc_duration_ticks(rules: &CombatRules, base_ticks: u32, prior_applications: u8) -> u32 {
    let steps = &rules.diminishing_returns.steps_percent;
    let step = steps[usize::from(prior_applications).min(steps.len() - 1)];
    (u64::from(base_ticks) * u64::from(step)).div_ceil(100) as u32
}

pub fn damage_after_buffs(damage: u32, damage_done_bonus: u16, damage_taken_reduction: u8) -> u32 {
    let outgoing_multiplier = 100 + u64::from(damage_done_bonus);
    let incoming_multiplier = 100 - u64::from(damage_taken_reduction.min(100));
    let adjusted_damage = u64::from(damage) * outgoing_multiplier * incoming_multiplier / 10_000;

    adjusted_damage.min(u64::from(u32::MAX)) as u32
}

pub fn damage_after_resilience(damage: u32, chance_roll: u8, reduction_roll: u8) -> u32 {
    resilient_damage(rules(), damage, chance_roll, reduction_roll)
}

pub fn resilient_damage(rules: &CombatRules, damage: u32, chance_roll: u8, reduction_roll: u8) -> u32 {
    if chance_roll >= rules.resilience.proc_chance_percent { return damage; }
    let reduction = reduction_roll.min(rules.resilience.reduction_percent);
    let prevented_damage = u64::from(damage) * u64::from(reduction) / 100;
    damage - prevented_damage as u32
}
