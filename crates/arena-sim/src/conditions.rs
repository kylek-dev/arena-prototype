//! Spell conditions (ADR 0098): the cast gates in an ability's `conditions`
//! and the tests of its `Conditional` effects, read against the caster and
//! the target as they stand (`docs/ABILITIES.md` §5).
//!
//! A cast gate is checked when a cast starts and again when a timed cast
//! completes; a `Conditional` effect is decided when the spell resolves,
//! against the same pre-damage state every effect of that tick sees, so
//! simultaneous casts never see each other.

use std::collections::BTreeMap;

use crate::arena::Combatant;
use crate::auras::Auras;
use crate::classes::Resource;
use crate::spells::{Control, SpellCondition, SpellId, SummonId};

/// The resources a condition reads: a fighter's, or those a cast is
/// judged with.
#[derive(Clone, Copy, Debug)]
pub enum ResourcesView<'a> {
    /// Not known: every `CasterResource` reads 0.
    None,
    Fighter(&'a Combatant),
    Map(&'a BTreeMap<Resource, u32>),
}
impl ResourcesView<'_> {
    fn get(self, resource: Resource) -> u32 {
        match self {
            Self::None => 0,
            Self::Fighter(fighter) => fighter.resource(resource),
            Self::Map(map) => map.get(&resource).copied().unwrap_or(0),
        }
    }
}

/// What a condition may read of one unit.
#[derive(Clone, Copy, Debug)]
pub struct UnitView<'a> {
    pub id: usize,
    pub health: u32,
    pub max_health: u32,
    pub auras: &'a Auras,
    pub resources: ResourcesView<'a>,
}

/// Whether `condition` holds for `caster` acting on `target` (the caster
/// itself for a `Self` ability; `None` for a spell without a target, where
/// every target condition fails).
pub fn holds(
    condition: &SpellCondition,
    caster: UnitView<'_>,
    target: Option<UnitView<'_>>,
) -> bool {
    holds_in(condition, caster, target, None)
}

/// [`holds`], with every fighter as the tick began for the summon
/// conditions (ADR 0110), which fail without them (a cast gate: the data
/// refuses them there).
pub fn holds_in(
    condition: &SpellCondition,
    caster: UnitView<'_>,
    target: Option<UnitView<'_>>,
    roster: Option<&[Combatant]>,
) -> bool {
    // The caster's living summons of `summon`.
    let owned = |summon: SummonId| {
        roster.into_iter().flatten().filter(move |fighter| {
            fighter.health > 0
                && fighter
                    .unit
                    .is_some_and(|unit| unit.owner == caster.id && unit.kind == summon)
        })
    };
    match condition {
        // The arena decides it with the spell being resolved (ADR 0114).
        SpellCondition::Empowered => false,
        // The arena decides it with the cast's target (ADR 0115).
        SpellCondition::IsCastTarget | SpellCondition::CastTargetHasAura(_) => false,
        SpellCondition::CasterSummons {
            summon,
            at_least,
            at_most,
        } => (*at_least as usize..=*at_most as usize).contains(&owned(*summon).count()),
        SpellCondition::SummonWithin { summon, within_mm } => {
            let Some(at) = target.and_then(|target| roster?.get(target.id)) else {
                return false;
            };
            let reach = i64::from(*within_mm).pow(2);
            owned(*summon).any(|unit| unit.position.distance_squared(at.position) <= reach)
        }
        SpellCondition::TargetHasAura { spell, own } => {
            target.is_some_and(|target| has_aura(target.auras, *spell, own.then_some(caster.id)))
        }
        SpellCondition::TargetLacksAura { spell, own } => {
            target.is_some_and(|target| !has_aura(target.auras, *spell, own.then_some(caster.id)))
        }
        SpellCondition::CasterHasAura(spell) => has_aura(caster.auras, *spell, None),
        SpellCondition::CasterResource {
            resource,
            at_least,
            at_most,
        } => (*at_least..=*at_most).contains(&caster.resources.get(*resource)),
        // Strict comparisons without rounding the health percentage.
        SpellCondition::TargetHealthAbove(percent) => target.is_some_and(|target| {
            u64::from(target.health) * 100 > u64::from(target.max_health) * u64::from(*percent)
        }),
        SpellCondition::TargetHealthBelow(percent) => target.is_some_and(|target| {
            u64::from(target.health) * 100 < u64::from(target.max_health) * u64::from(*percent)
        }),
        SpellCondition::TargetIsStunned => {
            target.is_some_and(|target| target.auras.controls().has(Control::Stun))
        }
        SpellCondition::TargetLostControl => {
            target.is_some_and(|target| target.auras.controls().lost_control())
        }
        SpellCondition::TargetSlowedOrRooted => target.is_some_and(|target| target.auras.snared()),
        SpellCondition::CasterStealthed => crate::stealth::is_stealthed(caster.auras),
        // Behind the target (ADR 0112): in its rear half, by where both
        // stand and where it faces as the tick began.
        SpellCondition::CasterBehind => {
            let (Some(me), Some(them)) = (
                roster.and_then(|roster| roster.get(caster.id)),
                target.and_then(|target| roster?.get(target.id)),
            ) else {
                return false;
            };
            target.is_some_and(|target| target.id != caster.id)
                && crate::area::behind(them.position, them.facing, me.position)
        }
        SpellCondition::Any(conditions) => conditions
            .iter()
            .any(|condition| holds_in(condition, caster, target, roster)),
        SpellCondition::All(conditions) => conditions
            .iter()
            .all(|condition| holds_in(condition, caster, target, roster)),
    }
}

/// Whether `auras` hold an aura of `spell` (from `caster` only, if given).
pub fn has_aura(auras: &Auras, spell: SpellId, caster: Option<usize>) -> bool {
    auras
        .iter()
        .any(|aura| aura.spell == spell && caster.is_none_or(|caster| aura.caster == caster))
}

/// How many of `spells` have an aura from `caster` among `auras`: each
/// spell counts once, however many of its effects it left.
pub fn count_own_auras(auras: &Auras, spells: &[SpellId], caster: usize) -> u32 {
    spells
        .iter()
        .filter(|&&spell| has_aura(auras, spell, Some(caster)))
        .count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auras::Aura;

    fn aura(spell: &str, caster: usize) -> Aura {
        Aura {
            spell: SpellId::named(spell),
            effect: 0,
            caster,
            remaining_ticks: 10,
            amount: 0,
        }
    }

    #[test]
    fn conditions_read_auras_health_and_control() {
        let none = Auras::EMPTY;
        let marked = Auras::from_list(&[aura("blight", 0), aura("clout", 3)]).unwrap();
        let caster = UnitView {
            id: 0,
            health: 100,
            max_health: 100,
            auras: &none,
            resources: ResourcesView::None,
        };
        let target = UnitView {
            id: 1,
            health: 81,
            max_health: 100,
            auras: &marked,
            resources: ResourcesView::None,
        };
        let blight = SpellId::named("blight");
        let clout = SpellId::named("clout");
        let check = |condition: SpellCondition| holds(&condition, caster, Some(target));
        assert!(check(SpellCondition::TargetHasAura {
            spell: blight,
            own: true
        }));
        assert!(!check(SpellCondition::TargetHasAura {
            spell: clout,
            own: true
        }));
        assert!(check(SpellCondition::TargetHasAura {
            spell: clout,
            own: false
        }));
        assert!(check(SpellCondition::TargetLacksAura {
            spell: clout,
            own: true
        }));
        assert!(!check(SpellCondition::CasterHasAura(blight)));
        assert!(check(SpellCondition::TargetHealthAbove(80)));
        assert!(!check(SpellCondition::TargetHealthAbove(81)), "strict");
        assert!(check(SpellCondition::TargetIsStunned));
        assert!(check(SpellCondition::TargetLostControl));
        assert!(check(SpellCondition::Any(vec![
            SpellCondition::TargetHealthBelow(20),
            SpellCondition::TargetHealthAbove(80),
        ])));
        assert!(!check(SpellCondition::All(vec![
            SpellCondition::TargetHealthBelow(20),
            SpellCondition::TargetHealthAbove(80),
        ])));
        assert!(!holds(&SpellCondition::TargetIsStunned, caster, None));
        assert_eq!(count_own_auras(&marked, &[blight, clout], 0), 1);
        assert_eq!(count_own_auras(&marked, &[blight, clout], 3), 1);
        assert_eq!(count_own_auras(&none, &[blight, clout], 0), 0);
    }

    /// Chainsweep's condition (Sunwarden step a): a root or a slow holds,
    /// a quickening or another control does not.
    #[test]
    fn slowed_or_rooted_reads_roots_and_slows_only() {
        let none = Auras::EMPTY;
        let caster = UnitView {
            id: 0,
            health: 100,
            max_health: 100,
            auras: &none,
            resources: ResourcesView::None,
        };
        let check = |keys: &[&str]| {
            let list: Vec<Aura> = keys.iter().map(|key| aura(key, 0)).collect();
            let auras = Auras::from_list(&list).unwrap();
            let target = UnitView {
                id: 1,
                health: 100,
                max_health: 100,
                auras: &auras,
                resources: ResourcesView::None,
            };
            holds(&SpellCondition::TargetSlowedOrRooted, caster, Some(target))
        };
        assert!(!check(&[]));
        assert!(check(&["thornbind"]), "a root");
        assert!(check(&["hobble"]), "a slow");
        assert!(!check(&["quicken"]), "a quickening");
        assert!(!check(&["clout", "hush"]), "a stun and a silence");
        assert!(check(&["quicken", "hobble"]));
        assert!(!holds(&SpellCondition::TargetSlowedOrRooted, caster, None));
    }
}
