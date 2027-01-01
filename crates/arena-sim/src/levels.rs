//! Counters that grow with play (ADR 0231): a buff with levels that events
//! of the match raise and lower, each level changing what its bearer does.
//!
//! The level sits in the aura's `amount` as points, `per_level` of them a
//! level, so clients read it from the snapshot. What the gains wait for
//! (an aura kept long enough, a spell in time) sits in the fighter's
//! [`crate::procs::Ledger`]. The arena counts once a tick, last of all
//! (`Arena::count_levels`).

use crate::auras::{AuraEffect, Auras};
use crate::classes::Resource;
use crate::procs::Modify;
use crate::spells::{SpellEffect, SpellId};

/// A counter's rules, resolved from a `Levels` effect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Levels {
    pub max: u32,
    /// Points a level takes.
    pub per_level: u32,
    /// Percent by level, the first level's first; empty changes nothing.
    pub cast_speed: Vec<u32>,
    pub damage_done: Vec<u32>,
    pub shields: Vec<u32>,
    /// What abilities get at the highest level (`Modify::each`).
    pub top: Option<Modify>,
    pub gain: Vec<Gain>,
    pub lose: Vec<Loss>,
}

/// What raises a counter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gain {
    /// A level for every `every_ticks` in which some enemy always bore one
    /// of the fighter's auras of `abilities`.
    Kept {
        abilities: Vec<SpellId>,
        every_ticks: u32,
    },
    /// A level for completing one of `abilities`, which must take some of
    /// `resource`, within `within_ticks` of it rising to `at_least`, once
    /// for each rise.
    Vented {
        resource: Resource,
        at_least: u32,
        within_ticks: u32,
        abilities: Vec<SpellId>,
    },
    /// A point for each completed cast of one of `abilities`.
    Used { abilities: Vec<SpellId> },
}

/// What lowers a counter, at most once a tick each, by `levels`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loss {
    pub on: LossEvent,
    pub levels: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LossEvent {
    /// The fighter's aura of one of `abilities` ran out of time on an
    /// enemy; with `last`, only if no enemy bears one any more.
    RanOut { abilities: Vec<SpellId>, last: bool },
    /// An enemy interrupted the fighter's cast.
    Interrupted,
    /// `resource` rose to `at_least`.
    Reached { resource: Resource, at_least: u32 },
}

impl Levels {
    /// Most points it holds.
    pub const fn most(&self) -> u32 {
        self.max.saturating_mul(self.per_level)
    }

    /// The level `points` make.
    pub const fn level(&self, points: u32) -> u32 {
        points
            / if self.per_level == 0 {
                1
            } else {
                self.per_level
            }
    }

    /// `points` after losing `levels`: whole levels, and what was begun of
    /// the next goes first.
    pub const fn after_loss(&self, points: u32, levels: u32) -> u32 {
        self.level(points).saturating_sub(levels) * self.per_level
    }
}

/// The counter `aura` is, with its points, if it is one.
pub fn of(aura: &crate::auras::Aura) -> Option<(&'static Levels, u32)> {
    if aura.spec()?.effect != AuraEffect::Levels {
        return None;
    }
    rules_of(aura.spell).map(|rules| (rules, aura.amount))
}

/// `spell`'s counter: a `Levels` is its ability's only effect.
pub fn rules_of(spell: SpellId) -> Option<&'static Levels> {
    match spell.spell().effects.first() {
        Some(SpellEffect::Levels { rules, .. }) => Some(rules),
        _ => None,
    }
}

/// What the counters among `auras` add by their levels, summed over
/// `percents`.
fn sum(auras: &Auras, percents: impl Fn(&'static Levels) -> &'static [u32]) -> u32 {
    auras
        .iter()
        .filter_map(of)
        .filter_map(|(rules, points)| {
            let index = rules.level(points).checked_sub(1)?;
            percents(rules).get(index as usize).copied()
        })
        .fold(0, u32::saturating_add)
}

/// Cast speed the bearer of `auras` has from its levels, in percent.
pub fn cast_speed_percent(auras: &Auras) -> u32 {
    sum(auras, |rules| &rules.cast_speed)
}

/// What more damage it deals, in percent.
pub fn damage_done_percent(auras: &Auras) -> i32 {
    sum(auras, |rules| &rules.damage_done) as i32
}

/// What more its shields hold, in percent.
pub fn shield_percent(auras: &Auras) -> i32 {
    sum(auras, |rules| &rules.shields) as i32
}

/// The most cast speed the counters of a class of `kit` give, in percent:
/// how short a cast a valid state of it may hold.
pub fn most_cast_speed_percent(kit: &crate::spells::ClassKit) -> u32 {
    kit.levels
        .iter()
        .filter_map(|&spell| rules_of(spell)?.cast_speed.iter().max().copied())
        .fold(0, u32::saturating_add)
}
