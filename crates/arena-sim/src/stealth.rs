//! Stealth (ADR 0112, slice 1.11; matrix rows M47 and M48).
//!
//! A `Stealth` aura hides its bearer from enemies farther than its
//! detection radius: they cannot target it, their casts at it fail, their
//! weapons and summons leave it alone, and the server sends them nothing of
//! where it is. Enemies within the radius see it (as a shadow) and may target
//! it; its teammates always see it. Areas still reach it.
//!
//! It lasts its duration drawn out of combat (until broken, by default)
//! and a shorter one drawn in combat, and breaks when its bearer uses a
//! hostile ability (one with `keeps_stealth` excepted), deals damage
//! (its damage over time excepted), or takes an enemy's damage once its grace has
//! passed. The aura's `amount` holds the duration it was put on with, so
//! its age is `amount - remaining_ticks`.
//!
//! The instant hostile ability that breaks it is an *ambush*: the class's
//! `AmbushDamage` passive raises its damage and `OnAmbush` gain rules grant
//! resources.

use crate::arena::{Combatant, Position};
use crate::auras::{Aura, AuraEffect, Auras};
use crate::spells::SpellId;

/// "Until broken": a stealth drawn out of combat without a `duration_ms`
/// lasts the longest round, drawn at the start of the longest preparation
/// phase (ADR 0119).
pub const UNTIL_BROKEN_TICKS: u32 =
    (crate::arena::MAX_ROUND_TICKS + crate::arena::MAX_PREPARATION_TICKS) as u32;

/// A stealth aura's rules (from its `Stealth` effect).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stealth {
    /// Enemies within this (centre to centre, on the ground plane) see the
    /// bearer.
    pub detection_mm: u32,
    /// Damage taken this soon after it was put on does not break it.
    pub grace_ticks: u32,
    /// The bearer's movement change in percent (negative slows).
    pub speed_percent: i16,
}

/// The stealth aura `auras` hold and its rules, if any (the first, should
/// there be two).
pub fn stealth(auras: &Auras) -> Option<(Aura, Stealth)> {
    auras.iter().find_map(|aura| match aura.spec()?.effect {
        AuraEffect::Stealth(rules) => Some((*aura, rules)),
        _ => None,
    })
}

/// Whether `spell`'s aura from effect `effect` is a stealth.
pub fn is_stealth_aura(spell: SpellId, effect: u8) -> bool {
    crate::auras::aura_spec(spell, effect)
        .is_some_and(|spec| matches!(spec.effect, AuraEffect::Stealth(_)))
}

/// Whether `auras` hold a stealth aura.
pub fn is_stealthed(auras: &Auras) -> bool {
    stealth(auras).is_some()
}

/// The detection radius of a unit with `auras`, if it is stealthed.
pub fn detection_mm(auras: &Auras) -> Option<u32> {
    stealth(auras).map(|(_, rules)| rules.detection_mm)
}

/// Whether a unit at `at` with `auras` is hidden from an enemy at `from`:
/// stealthed, and farther than its detection radius. The edge sees.
pub fn hidden_at(from: Position, at: Position, auras: &Auras) -> bool {
    detection_mm(auras)
        .is_some_and(|radius| from.distance_squared(at).unsigned_abs() > u64::from(radius).pow(2))
}

/// Whether `unit` is hidden from `observer`, an enemy of it.
pub fn hidden_from(observer: &Combatant, unit: &Combatant) -> bool {
    hidden_at(observer.position, unit.position, &unit.auras)
}

/// Whether the bearer is still in its grace, as `auras` stand: damage
/// taken now does not break its stealth. `false` without one.
pub fn in_grace(auras: &Auras) -> bool {
    stealth(auras).is_some_and(|(aura, rules)| {
        aura.amount.saturating_sub(aura.remaining_ticks) < rules.grace_ticks
    })
}

/// Whether `auras`' stealth was put on no earlier than the tick a cast
/// `elapsed_ticks` into its cast time (as phase 4a sees it, before this
/// tick's countdown) started: the veil dropped every enemy's aim at the
/// bearer then, so that cast fails as it would complete, however near its
/// caster stands (ADR 0112). A cast started after the veil landed, by an
/// enemy within the detection radius, goes through.
pub fn veiled_since(auras: &Auras, elapsed_ticks: u32) -> bool {
    stealth(auras).is_some_and(|(aura, _)| {
        aura.amount.saturating_sub(aura.remaining_ticks) <= elapsed_ticks.saturating_add(1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_beyond_detection_and_grace_counts_from_the_landing() {
        let veil = SpellId::named("test_veil");
        let Some(spec) = (0..8).find_map(|effect| crate::auras::aura_spec(veil, effect)) else {
            panic!("the melee fixture has a stealth ability");
        };
        let AuraEffect::Stealth(rules) = spec.effect else {
            panic!("its aura is stealth");
        };
        let effect = (0..8)
            .find(|&effect| crate::auras::aura_spec(veil, effect).is_some())
            .unwrap();
        let aura = |amount: u32, remaining_ticks: u32| Aura {
            spell: veil,
            effect,
            caster: 0,
            remaining_ticks,
            amount,
        };
        let held = Auras::from_list(&[aura(100, 100)]).unwrap();
        let at = Position { x: 0, z: 0 };
        let edge = Position {
            x: rules.detection_mm as i32,
            z: 0,
        };
        let beyond = Position {
            x: rules.detection_mm as i32 + 1,
            z: 0,
        };
        assert!(!hidden_at(edge, at, &held), "the edge sees");
        assert!(hidden_at(beyond, at, &held));
        assert!(!hidden_at(beyond, at, &Auras::EMPTY), "not stealthed");
        assert!(in_grace(&held));
        let aged = Auras::from_list(&[aura(100, 100 - rules.grace_ticks)]).unwrap();
        assert!(!in_grace(&aged));
        assert!(!in_grace(&Auras::EMPTY));
    }
}
