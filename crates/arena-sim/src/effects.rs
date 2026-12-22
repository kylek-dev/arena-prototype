//! Health and resource arithmetic the rules share. Spells resolve in
//! `arena.rs` (all of a tick's effects land together), so there is no
//! per-spell resolver here (the old `apply_spell_effects` was removed in
//! slice 1.1, ADR 0098).

// Returns the amount of HP actually removed.
pub fn apply_damage(health: &mut u32, amount: u32) -> u32 {
    if amount >= *health {
        let actual_damage = *health;
        *health = 0;
        return actual_damage;
    }

    *health -= amount;
    amount
}

// Returns the amount of HP actually restored.
pub fn apply_heal(health: &mut u32, max_health: u32, amount: u32) -> u32 {
    // Normal healing cannot revive a dead unit.
    if *health == 0 || *health >= max_health {
        return 0;
    }

    let missing_health = max_health - *health;

    if amount >= missing_health {
        *health = max_health;
        return missing_health;
    }

    *health += amount;
    amount
}

pub fn gain_resource(current: &mut u32, maximum: u32, amount: u32) -> u32 {
    let gained = amount.min(maximum.saturating_sub(*current));
    *current += gained;
    gained
}

#[cfg(test)]
mod tests {
    use super::gain_resource;

    #[test]
    fn resource_gains_stop_at_capacity_and_report_the_actual_gain() {
        let mut current = 95;
        assert_eq!(gain_resource(&mut current, 100, 20), 5);
        assert_eq!(current, 100);
        assert_eq!(gain_resource(&mut current, 100, u32::MAX), 0);
        assert_eq!(current, 100);
    }
}
