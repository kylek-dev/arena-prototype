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
//! - **Engaging:** a weapon swings only at the enemy its fighter is
//!   **engaged** with (`Combatant::engaged`), never at one it merely
//!   stands near (changed by the user, 2026-12-18). A player turns its auto
//!   attack on with the attack input (ADR 0125) or a hostile cast at its
//!   selected enemy. On, it follows the player's selection
//!   ([`ActorInput::selected`](crate::arena::ActorInput)) and goes off when
//!   the player selects nobody it may attack; selecting alone never turns
//!   it on. A summon's AI engages the enemy it chose. The weapon swings
//!   while that enemy is alive, in melee reach and in line of sight, and
//!   waits otherwise. A swing never hits a unit under a control damage
//!   breaks (an incapacitate), whoever cast it (changed by the user,
//!   2026-12-12): the swings pause until the control ends; a spell may
//!   still break the control on purpose.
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
//!   (no cleave) and never miss. They strike critically by the global
//!   chance and the attacker's build (ADR 0168). An immune
//!   target takes nothing (`Immune`), and a target's parry stance takes a
//!   swing from its front (`Parried`, ADR 0104).

use crate::data::{self, AutoAttackData, Weapon};
use crate::spells::DamageCategory;

pub const SWING_CATEGORIES: [DamageCategory; 1] = [DamageCategory::Physical];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoAttack {
    pub weapon: Weapon,
    pub swing_ticks: u32,
    pub damage: u32,
}

impl AutoAttack {
    pub fn from_data(attack: &AutoAttackData) -> Option<Self> {
        match attack.weapon {
            Weapon::None => None,
            weapon => Some(Self { weapon, swing_ticks: data::ticks(attack.swing_ms?), damage: attack.damage? }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Engaged { pub actor: usize, pub chosen: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub friendly: bool,
    pub alive: bool,
    pub distance_squared: u64,
    pub in_sight: bool,
    pub breakable: bool,
    pub untargetable: bool,
}

pub fn swing_reaches(target: Candidate, reach_mm: u32) -> bool {
    !target.friendly && target.alive && !target.untargetable && target.in_sight && !target.breakable
        && target.distance_squared <= u64::from(reach_mm).pow(2)
}

#[cfg(test)]
pub(crate) fn on(actor: usize) -> Option<Engaged> { Some(Engaged { actor, chosen: true }) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{CombatData, Source};
    const COMBAT: &str = include_str!("../tests/fixtures/combat-data-0.2/combat.toml");
    const PD: &str = include_str!("../tests/fixtures/combat-data-0.2/classes/plaguedoctor.toml");
    const TEST: &str = include_str!("../tests/fixtures/combat-data-0.2/classes/test.toml");
    fn fixture_with(weapon: &str) -> CombatData {
        let attack = if weapon.contains("\"none\"") { "attack = { spell = \"pulse\" }" } else { "attack = { weapon = true }" };
        let pd = PD.replacen("role = \"caster\"", "role = \"melee\"", 1)
            .replacen("attack = { spell = \"pulse\" }", attack, 1)
            .replacen("[auto_attack]\nweapon = \"none\"", weapon, 1);
        assert_ne!(pd, PD, "the edit applies");
        CombatData::from_sources(Source { path: "assets/data/combat.toml", text: COMBAT }, &[
            Source { path: "assets/data/classes/plaguedoctor.toml", text: &pd },
            Source { path: "assets/data/classes/test.toml", text: TEST },
        ]).unwrap()
    }
    fn attack_of(data: &CombatData) -> Option<AutoAttack> { AutoAttack::from_data(&data.class("plaguedoctor").unwrap().auto_attack) }
    #[test]
    fn swing_times_come_from_the_data_in_ticks() {
        let two = fixture_with("[auto_attack]\nweapon = \"two_handed\"\nswing_ms = 3_000\ndamage = 900");
        assert_eq!(attack_of(&two), Some(AutoAttack { weapon: Weapon::TwoHanded, swing_ticks: 3 * crate::TICKS_PER_SECOND as u32, damage: 900 }));
        let one = fixture_with("[auto_attack]\nweapon = \"one_handed\"\nswing_ms = 1_000\ndamage = 300");
        assert_eq!(attack_of(&one), Some(AutoAttack { weapon: Weapon::OneHanded, swing_ticks: crate::TICKS_PER_SECOND as u32, damage: 300 }));
        assert_eq!(attack_of(&fixture_with("[auto_attack]\nweapon = \"none\"")), None);
    }
    fn candidate(distance: u64) -> Candidate { Candidate { friendly: false, alive: true, distance_squared: distance * distance, in_sight: true, breakable: false, untargetable: false } }
    #[test]
    fn a_swing_reaches_a_living_enemy_in_reach_and_sight() {
        let reach = 2_000;
        assert!(swing_reaches(candidate(2_000), reach));
        assert!(!swing_reaches(candidate(2_001), reach));
        let near = candidate(100);
        for (why, waits) in [("a friend", Candidate { friendly: true, ..near }), ("the fallen", Candidate { alive: false, ..near }), ("out of sight", Candidate { in_sight: false, ..near }), ("under a control damage breaks", Candidate { breakable: true, ..near }), ("untargetable", Candidate { untargetable: true, ..near })] {
            assert!(!swing_reaches(waits, reach), "{why}");
        }
    }

        }
    }

    #[test]
    fn swing_uses_the_active_map_and_blocked_attempts_keep_the_timer_ready() {
        let mut layout = Layout {
            half_x: 5_000,
            half_z: 5_000,
            pillars: vec![Pillar { center: Position { x: 0, z: 0 }, half_x: 100, half_z: 100 }],
            rooms: Vec::new(),
        };
        let attacker = fighter(-1_000);
        let enemy = fighter(1_000);
        let mut auto = AutoAttackState::default();
        assert_eq!(auto.try_swing(0, &attacker, Some(&enemy), false, &layout), None);
        layout.pillars.clear();
        assert_eq!(auto.try_swing(0, &attacker, Some(&enemy), false, &layout), Some(SWING_DAMAGE));
    }

    #[test]
    fn a_swing_reaches_a_living_enemy_in_reach_and_sight() {
        let reach = 2_000;
        assert!(swing_reaches(candidate(2_000), reach));
        assert!(!swing_reaches(candidate(2_001), reach));
        let near = candidate(100);
        for (why, waits) in [
            ("a friend", Candidate { friendly: true, ..near }),
            ("the fallen", Candidate { alive: false, ..near }),
            ("out of sight", Candidate { in_sight: false, ..near }),
            ("under a control damage breaks", Candidate { breakable: true, ..near }),
            ("untargetable", Candidate { untargetable: true, ..near }),
        ] {
            assert!(!swing_reaches(waits, reach), "{why}");
        }
    }

    }
}
