//! Melee auto attacks (TEMPLATE.md "Auto attacks", ADR 0099): a class with
//! a weapon swings at an enemy in melee reach between its casts. The class
//! data gives the weapon, the time between swings, the damage of a swing
//! and the resources each swing grants (`OnSwing` gains); `combat.toml`
//! gives the melee reach. The arena plays them (`Arena::advance`, phase
//! 4s); this module holds the class's numbers in ticks and the choice of
//! target.
//!
//! The rules, in short (ADR 0099):
//!
//! - **Engaging:** automatic, with no attack toggle and no new input. Each
//!   fighter with a weapon keeps the enemy it is **engaged** with
//!   (`Combatant::engaged`): the last enemy it cast a spell at (*chosen*) or
//!   swung at. It swings at that enemy while it is alive, in melee reach and
//!   in line of sight. Otherwise it engages the nearest such enemy (ties to
//!   the lowest actor index) that is **not** under a control damage breaks
//!   (an incapacitate), so it never breaks its team's crowd control by
//!   itself. A swing never hits a unit under such a control, whoever cast
//!   it (changed by the user, 2026-12-12): an enemy it chose by casting at
//!   it stays engaged and its swings pause until the control ends; a spell
//!   may still break the control on purpose. This is the server's stand-in
//!   for "the selected enemy" until inputs carry a target. In a **hub
//!   world** a weapon never picks: it swings only at an enemy the player
//!   chose (the attack input, or a cast at it; ADR 0099 amended
//!   2026-12-18), so nobody hits a training enemy by walking past.
//! - **Timer:** one per fighter (`Combatant::swing_remaining`). It starts a
//!   round ready, so the first swing lands the tick an enemy comes within
//!   reach; a swing restarts it at the full swing time; it counts down every
//!   tick, also while no enemy is in reach, so stepping back into reach
//!   after a full swing time swings at once.
//! - **What stops a swing:** casting or channelling (a timed cast in
//!   progress after this tick's casts), a disarm, and lost control (stun,
//!   incapacitate, fear), and an immunity that keeps its bearer from
//!   acting or ends on a hostile action (ADR 0104). A silence, a root, an
//!   interrupt lockout and moving do not. The attacker's facing does not
//!   matter.
//! - **Targets:** an untargetable enemy (ADR 0104) is never swung at, and
//!   an engagement with one is dropped.
//! - **Damage:** the swing's amount with the attacker's damage-done and the
//!   target's damage-taken modifiers, like any hit; swings hit one target
//!   (no cleave), never miss and do not roll critical strikes. An immune
//!   target takes nothing (`Immune`), and a target's parry stance takes a
//!   swing from its front (`Parried`, ADR 0104).

use crate::data::{self, AutoAttackData, Weapon};
use crate::spells::DamageCategory;

/// The damage category of a swing, for modifiers limited to a category
/// (ADR 0103): weapons deal Physical damage.
pub const SWING_CATEGORIES: [DamageCategory; 1] = [DamageCategory::Physical];

/// A class's weapon swings, in the rules' units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoAttack {
    /// One-handed or two-handed.
    pub weapon: Weapon,
    /// Ticks from one swing to the next (at least 1).
    pub swing_ticks: u32,
    /// Damage of one swing before modifiers.
    pub damage: u32,
}

impl AutoAttack {
    /// The swings a validated class file gives, or `None` without a weapon.
    pub fn from_data(attack: &AutoAttackData) -> Option<Self> {
        match attack.weapon {
            Weapon::None => None,
            weapon => Some(Self {
                weapon,
                swing_ticks: data::ticks(attack.swing_ms?),
                damage: attack.damage?,
            }),
        }
    }
}

/// The enemy a fighter's weapon is engaged with (ADR 0099).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Engaged {
    /// Its actor index: an enemy of the fighter.
    pub actor: usize,
    /// The fighter cast a spell at it (rather than picking it by itself):
    /// swings stay on it, and pause while it is under a control they would
    /// break (the user's decision, 2026-12-12), resuming when it ends.
    pub chosen: bool,
}

/// Another fighter as a swing sees it, against the state before this
/// tick's damage.
// TODO(slice 1.11): skip the stealthed here once stealth exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub actor: usize,
    /// On the attacker's team (or the attacker itself).
    pub friendly: bool,
    /// Health above 0.
    pub alive: bool,
    /// Squared planar distance from the attacker, in square millimetres.
    pub distance_squared: u64,
    pub in_sight: bool,
    /// Under a control that damage breaks (an incapacitate).
    pub breakable: bool,
    /// An enemy that may not be targeted (ADR 0104): never swung at.
    pub untargetable: bool,
}

/// The fighter a swing hits and the engagement after it (ADR 0099): the
/// `engaged` enemy if it is a living enemy within `reach_mm` and in sight,
/// else the nearest such enemy under no breakable control, ties to the
/// lowest actor index; `None` when no enemy qualifies. A swing never hits
/// a unit under a control damage breaks, whoever cast it (changed by the
/// user, 2026-12-12): a chosen enemy under one pauses the swing (`None`,
/// the engagement kept, so swings resume when the control ends); one the
/// fighter picked by itself gives way to the nearest other.
pub fn swing_target(
    candidates: impl IntoIterator<Item = Candidate>,
    reach_mm: u32,
    engaged: Option<Engaged>,
) -> Option<Engaged> {
    let reach_squared = u64::from(reach_mm).pow(2);
    let mut nearest: Option<Candidate> = None;
    for candidate in candidates {
        if candidate.friendly
            || !candidate.alive
            || candidate.untargetable
            || !candidate.in_sight
            || candidate.distance_squared > reach_squared
        {
            continue;
        }
        if let Some(engaged) = engaged
            && engaged.actor == candidate.actor
        {
            if !candidate.breakable {
                return Some(engaged);
            }
            if engaged.chosen {
                return None;
            }
        }
        let key = |c: &Candidate| (c.distance_squared, c.actor);
        if !candidate.breakable && nearest.is_none_or(|best| key(&candidate) < key(&best)) {
            nearest = Some(candidate);
        }
    }
    nearest.map(|candidate| Engaged {
        actor: candidate.actor,
        chosen: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{CombatData, Source};

    const COMBAT: &str = include_str!("../tests/fixtures/combat-data-0.2/combat.toml");
    const PD: &str = include_str!("../tests/fixtures/combat-data-0.2/classes/plaguedoctor.toml");
    const TEST: &str = include_str!("../tests/fixtures/combat-data-0.2/classes/test.toml");

    /// The fixture with the PlagueDoctor given `weapon` (melee, so it may;
    /// with a weapon it attacks with it, ADR 0125; the default test class
    /// keeps its basic spell).
    fn fixture_with(weapon: &str) -> CombatData {
        let attack = if weapon.contains("\"none\"") {
            "attack = { spell = \"pulse\" }"
        } else {
            "attack = { weapon = true }"
        };
        let pd = PD
            .replacen("role = \"caster\"", "role = \"melee\"", 1)
            .replacen("attack = { spell = \"pulse\" }", attack, 1)
            .replacen("[auto_attack]\nweapon = \"none\"", weapon, 1);
        assert_ne!(pd, PD, "the edit applies");
        CombatData::from_sources(
            Source {
                path: "assets/data/combat.toml",
                text: COMBAT,
            },
            &[
                Source {
                    path: "assets/data/classes/plaguedoctor.toml",
                    text: &pd,
                },
                Source {
                    path: "assets/data/classes/test.toml",
                    text: TEST,
                },
            ],
        )
        .unwrap()
    }

    fn attack_of(data: &CombatData) -> Option<AutoAttack> {
        AutoAttack::from_data(&data.class("plaguedoctor").unwrap().auto_attack)
    }

    /// The template's two weapons (TEMPLATE.md "Auto attacks"), written in
    /// fixture data, in ticks: 3 s and 1 s at 30 ticks a second.
    #[test]
    fn swing_times_come_from_the_data_in_ticks() {
        let two =
            fixture_with("[auto_attack]\nweapon = \"two_handed\"\nswing_ms = 3_000\ndamage = 900");
        assert_eq!(
            attack_of(&two),
            Some(AutoAttack {
                weapon: Weapon::TwoHanded,
                swing_ticks: 3 * crate::TICKS_PER_SECOND as u32,
                damage: 900,
            })
        );
        let one =
            fixture_with("[auto_attack]\nweapon = \"one_handed\"\nswing_ms = 1_000\ndamage = 300");
        assert_eq!(
            attack_of(&one),
            Some(AutoAttack {
                weapon: Weapon::OneHanded,
                swing_ticks: crate::TICKS_PER_SECOND as u32,
                damage: 300,
            })
        );
        // The fixture's own PlagueDoctor has no weapon.
        let none = fixture_with("[auto_attack]\nweapon = \"none\"");
        assert_eq!(attack_of(&none), None);
    }

    fn candidate(actor: usize, distance: u64) -> Candidate {
        Candidate {
            actor,
            friendly: false,
            alive: true,
            distance_squared: distance * distance,
            in_sight: true,
            breakable: false,
            untargetable: false,
        }
    }

    /// The actor a swing with no engagement picks.
    fn pick(candidates: impl IntoIterator<Item = Candidate>, reach: u32) -> Option<usize> {
        swing_target(candidates, reach, None).map(|engaged| {
            assert!(!engaged.chosen, "picked, not chosen");
            engaged.actor
        })
    }

    #[test]
    fn swings_pick_the_nearest_living_enemy_in_reach_and_sight() {
        let reach = 2_000;
        assert_eq!(pick([], reach), None);
        // Within reach, the edge included; beyond it, nothing.
        assert_eq!(pick([candidate(1, 2_000)], reach), Some(1));
        assert_eq!(pick([candidate(1, 2_001)], reach), None);
        // The nearest wins; a tie goes to the lowest actor.
        assert_eq!(
            pick([candidate(3, 1_500), candidate(1, 900)], reach),
            Some(1)
        );
        assert_eq!(pick([candidate(5, 900), candidate(3, 900)], reach), Some(3));
        // Friends, the fallen and enemies out of sight are skipped.
        let skipped = [
            Candidate {
                friendly: true,
                ..candidate(2, 100)
            },
            Candidate {
                alive: false,
                ..candidate(3, 200)
            },
            Candidate {
                in_sight: false,
                ..candidate(5, 300)
            },
        ];
        assert_eq!(pick(skipped, reach), None);
        assert_eq!(
            pick(skipped.into_iter().chain([candidate(7, 1_999)]), reach),
            Some(7)
        );
        // An enemy under a control damage breaks is never picked: the next
        // nearest is, or none.
        let slumbering = Candidate {
            breakable: true,
            untargetable: false,
            ..candidate(1, 500)
        };
        assert_eq!(pick([slumbering], reach), None);
        assert_eq!(pick([slumbering, candidate(3, 1_500)], reach), Some(3));
    }

    /// The engaged enemy keeps the swings while it stays in reach; under a
    /// control a swing breaks, a chosen one pauses them and a picked one
    /// gives way.
    #[test]
    fn swings_stay_on_the_engaged_enemy() {
        let reach = 2_000;
        let on = |actor, chosen| Some(Engaged { actor, chosen });
        let near = candidate(1, 500);
        let far = candidate(3, 1_500);
        // Engaged with the farther enemy: it, not the nearer one.
        assert_eq!(swing_target([near, far], reach, on(3, false)), on(3, false));
        assert_eq!(swing_target([near, far], reach, on(3, true)), on(3, true));
        // Out of reach, fallen or out of sight: the nearest is picked
        // instead, and becomes the engagement.
        for gone in [
            candidate(3, 2_001),
            Candidate {
                alive: false,
                ..far
            },
            Candidate {
                in_sight: false,
                ..far
            },
        ] {
            assert_eq!(swing_target([near, gone], reach, on(3, true)), on(1, false));
        }
        // Under a breakable control from anyone: a chosen enemy pauses the
        // swings (nobody else is hit, the engagement is kept by the
        // caller), a picked one is left for another enemy, or for nobody.
        let slumbering = Candidate {
            breakable: true,
            untargetable: false,
            ..far
        };
        assert_eq!(swing_target([near, slumbering], reach, on(3, true)), None);
        assert_eq!(swing_target([slumbering, near], reach, on(3, true)), None);
        assert_eq!(
            swing_target([near, slumbering], reach, on(3, false)),
            on(1, false)
        );
        assert_eq!(swing_target([slumbering], reach, on(3, false)), None);
    }
}
