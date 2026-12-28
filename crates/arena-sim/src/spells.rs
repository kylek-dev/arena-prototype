//! Spells: the rules' view of the abilities in the combat data files
//! (`assets/data`, ADR 0092). Every number comes from the data; this module
//! turns it into ticks and the [`Spell`] shape the rules resolve.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::area::{Area, Centre, Shape, half_angle_from_degrees};
use crate::classes::{Class, Resource};
use crate::data::{
    self, AreaData, CombatData, ConditionData, EffectData, Gcd, ImmuneTo, MissingHealthData,
    PassiveEffectData, Recipient, ScaleData, ShapeData, ShieldScaleData, ShieldTriggerData,
    TargetType,
};
use crate::forced::{Pace, SelfGoal};
pub use crate::formulas::calculate_gcd_ticks;

mod kit;
pub use kit::*;
mod from_data;
use from_data::*;
mod ids;
pub use ids::*;
mod kinds;
pub use kinds::*;
mod effect;
pub use effect::*;
mod spell;
pub use spell::*;

/// Most resources one class may define, and so one fighter may hold
/// (ADR 0094). Validation enforces it; the wire bounds its lists by it.
pub const MAX_RESOURCES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceAmount {
    pub resource: Resource,
    pub amount: u32,
}

/// A finisher's refund: `amount` of `resource` for every `per` spent,
/// rounded down, up to `max` (the resource's cap in the owner's kit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpendRefund {
    pub resource: Resource,
    pub amount: u32,
    pub per: u32,
    pub max: u32,
}

impl SpendRefund {
    /// What spending `spent` gives back, before the cap.
    pub fn of(&self, spent: u32) -> u32 {
        spent.saturating_mul(self.amount) / self.per
    }
}

#[cfg(test)]
mod tests;
