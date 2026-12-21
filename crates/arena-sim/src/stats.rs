//! Stat points (ADR 0164): every player spreads the same number of points
//! over cast speed, critical strikes, defense and Ruin (damage dealt; ADR 0165).
//! A build is a sidegrade,
//! never power: the budget is the same for everyone and what a point is
//! worth is `[stats]` in `assets/data/combat.toml`.

use crate::data::{CombatData, CombatRules};
use serde::Deserialize;

/// Points put in each stat. The default, no points, plays by the rules as
/// they are without stats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatPoints {
    pub cast_speed: u8,
    pub crit: u8,
    pub defense: u8,
    /// More damage dealt (ADR 0165).
    pub ruin: u8,
}

impl StatPoints {
    pub const NONE: Self = Self {
        cast_speed: 0,
        crit: 0,
        defense: 0,
        ruin: 0,
    };

    /// The build of a player who chose none (`stats.default_build`).
    pub fn default_build() -> Self {
        CombatData::embedded().rules().stats.default_build
    }

    pub fn total(self) -> u32 {
        [self.cast_speed, self.crit, self.defense, self.ruin]
            .into_iter()
            .map(u32::from)
            .sum()
    }

    /// Within the budget. Points may be left unspent.
    pub fn is_valid(self) -> bool {
        self.is_valid_under(CombatData::embedded().rules())
    }

    pub fn is_valid_under(self, rules: &CombatRules) -> bool {
        self.total() <= rules.stats.points
    }

    /// How much faster casts and the global cooldown run, in permille.
    pub fn cast_speed_permille(self, rules: &CombatRules) -> u32 {
        u32::from(self.cast_speed) * rules.stats.cast_speed_permille
    }

    /// The haste, in whole percent, that shortens the global cooldown: the
    /// arena's own and the build's cast speed together.
    pub fn haste_percentage(self, rules: &CombatRules) -> u32 {
        // Whole percents are enough: haste counts in full `step_percent`s.
        crate::arena::ARENA_HASTE_PERCENTAGE + self.cast_speed_permille(rules) / 10
    }

    /// Chance of a critical strike added by the build, in permille.
    pub fn crit_permille(self, rules: &CombatRules) -> u32 {
        u32::from(self.crit) * rules.stats.crit_permille
    }

    /// How much less damage is taken, in permille.
    pub fn defense_permille(self, rules: &CombatRules) -> u32 {
        u32::from(self.defense) * rules.stats.defense_permille
    }

    /// How much more damage is dealt, in permille.
    pub fn ruin_permille(self, rules: &CombatRules) -> u32 {
        u32::from(self.ruin) * rules.stats.ruin_permille
    }
}
