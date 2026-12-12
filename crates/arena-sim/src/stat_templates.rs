pub use crate::formulas::{damage_after_resilience, resilience_percentage, resilience_proc_chance};
use crate::specs::Specialisation;

/// Crit, mastery and haste of a template add up to this (100 less the 30%
/// resilience the templates were made with). Stat templates are compile-time
/// values; they move to data with the class kits, and until then retuning
/// resilience in `assets/data/combat.toml` does not change this budget.
pub const SECONDARY_STAT_BUDGET: u8 = 70;

// Every player of the same spec gets the same template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatTemplate {
    crit: u8,
    mastery: u8,
    haste: u8,
}

impl StatTemplate {
    pub const fn new(crit: u8, mastery: u8, haste: u8) -> Self {
        let total = crit as u16 + mastery as u16 + haste as u16;

        assert!(
            total == SECONDARY_STAT_BUDGET as u16,
            "Stats must add up to 70"
        );

        Self {
            crit,
            mastery,
            haste,
        }
    }

    pub const fn crit(self) -> u8 {
        self.crit
    }

    pub const fn mastery(self) -> u8 {
        self.mastery
    }

    pub const fn haste(self) -> u8 {
        self.haste
    }

    pub fn resilience(self) -> u8 {
        resilience_percentage()
    }
}

// The arguments are crit, mastery, and haste, in that order.
const STARTER_TEMPLATE: StatTemplate = StatTemplate::new(24, 23, 23);

impl Specialisation {
    pub const fn stat_template(self) -> StatTemplate {
        match self {
            Self::Summoner => STARTER_TEMPLATE,
            Self::Lich => STARTER_TEMPLATE,
            Self::Toxicologist => STARTER_TEMPLATE,
            Self::PlagueSurgeon => STARTER_TEMPLATE,
            Self::Pestilent => STARTER_TEMPLATE,
            Self::Berserker => STARTER_TEMPLATE,
            Self::Duelist => STARTER_TEMPLATE,
            Self::Champion => STARTER_TEMPLATE,
            Self::Assassin => STARTER_TEMPLATE,
            Self::DarkRanger => STARTER_TEMPLATE,
            Self::Hemomancer => STARTER_TEMPLATE,
            Self::BloodHealer => STARTER_TEMPLATE,
            Self::Beastmaster => STARTER_TEMPLATE,
            Self::NatureGuardian => STARTER_TEMPLATE,
        }
    }
}
