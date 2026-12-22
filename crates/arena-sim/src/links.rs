//! Links and bonds (ADR 0113, slice 1.12; matrix rows M49–M54).
//!
//! A *link* is a helpful aura (`Link` effect) a caster puts on a unit. Its
//! parts move damage and healing between units:
//!
//! - **Redirect** (M50): a share of every blow on the bearer goes to the
//!   link's caster or the caster's companion, taken before the bearer's
//!   damage-taken modifiers and shields (`BeforeReductions`, Kinbond) or
//!   after them (`AfterReductions`); the receiver's own modifiers,
//!   immunity and shields apply to its share. A unit guarding an ally
//!   (`[[units]] guard`) takes a share of each blow on it the same way,
//!   split evenly among its owner's guards of its kind.
//! - **Share** (M51): a blow on any unit bearing the caster's link of an
//!   ability is split evenly across every living bearer of it within the
//!   link's reach of the struck unit, after the struck unit's own
//!   reductions; each other share then goes through its receiver's
//!   modifiers, immunity and shields. The remainder of the division stays
//!   on the struck unit, so the split is deterministic.
//! - **Echo** (M52): the caster's heals on one bearer heal every other
//!   bearer within reach for a share of the amount.
//! - **Overheal** (M52): healing past full on the bearer flows to the
//!   caster, and past full on the caster to the bearer.
//!
//! Moved damage and healing are never moved again (one hop), and a heal
//! from a spell with a health cost never reaches its own caster through a
//! link (Lifeprice). A *bond* is a link with `one_per_caster` (a cast on
//! another unit moves it) and a leash: it breaks once its two ends stay
//! farther apart than the leash for its break time, or when its caster
//! falls; its aura's `amount` counts the ticks they have been apart.
//!
//! Health swaps (M53) and leech (M54) live in the arena's combat phase;
//! the bond partner (`BondPartner` targets, Threadwalk) is
//! [`bond_partner`].

use crate::arena::Combatant;
use crate::auras::{Aura, AuraEffect};
use crate::data::{RedirectStage, RedirectTo};
use crate::spells::SpellId;

/// "Until broken": a link without a duration lasts the longest round,
/// cast at the start of the longest preparation phase (ADR 0119:
/// Kinbond before the round).
pub const UNTIL_BROKEN_TICKS: u32 =
    (crate::arena::MAX_ROUND_TICKS + crate::arena::MAX_PREPARATION_TICKS) as u32;

/// A link aura's rules (from its `Link` effect).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Link {
    /// `(range_mm, break_ticks)`: it breaks once its ends stay farther
    /// apart than `range_mm` for `break_ticks`.
    pub leash: Option<(u32, u32)>,
    /// The caster's link of this ability is on one unit at a time.
    pub one_per_caster: bool,
    pub redirect: Option<Redirect>,
    pub share: bool,
    /// Percent of the caster's heals on one bearer that heals the others.
    pub echo_percent: u8,
    /// How near the other bearers stand for `share` and `echo_percent`.
    pub reach_mm: u32,
    pub overheal: bool,
}

/// A link's redirect: `percent` of each blow on its bearer to `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Redirect {
    pub percent: u8,
    pub stage: RedirectStage,
    pub to: RedirectTo,
}

/// A unit's guard share (`[[units]] guard`): `percent` of each blow on the
/// ally it guards, split among its owner's guards of its kind within
/// `range_mm` of the ally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guard {
    pub percent: u8,
    pub stage: RedirectStage,
    pub range_mm: u32,
}

/// What moved a blow or a heal (ADR 0113), on the wire with the
/// `Transferred` event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Transfer {
    /// A redirect or a guard's share of a blow.
    Redirected,
    /// A shared blow's even split.
    Shared,
    /// A heal's echo to another linked unit.
    Echoed,
    /// Healing past full that flowed across a bond.
    Overhealed,
    /// Health a swap moved (`from` lost, `to` gained `amount`).
    Swapped,
}

/// The link rules of `aura`, if it is a link.
pub fn link_of(aura: &Aura) -> Option<Link> {
    match aura.spec()?.effect {
        AuraEffect::Link(link) => Some(link),
        _ => None,
    }
}

/// Whether `spell`'s aura from effect `effect` is a link.
pub fn is_link_aura(spell: SpellId, effect: u8) -> bool {
    crate::auras::aura_spec(spell, effect)
        .is_some_and(|spec| matches!(spec.effect, AuraEffect::Link(_)))
}

/// One redirect of a blow on a unit: `percent` of it, at `stage`, split
/// evenly among `receivers`, by the link of `link` (a unit's guard has
/// none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moving {
    pub receivers: Vec<usize>,
    pub percent: u32,
    pub stage: RedirectStage,
    pub link: Option<SpellId>,
}

/// The living companion of `owner` other than `not`, if any.
fn companion(fighters: &[Combatant], owner: usize, not: usize) -> Option<usize> {
    fighters.iter().enumerate().find_map(|(index, fighter)| {
        let unit = fighter.unit?;
        (index != not
            && unit.owner == owner
            && fighter.health > 0
            && unit.kind.unit().is_companion())
        .then_some(index)
    })
}

/// Every redirect of a blow on `taker` (ADR 0113), by the state before
/// this tick's damage: its links' redirects in aura order, then its guards
/// grouped by owner and kind in roster order. Each moves at most what is
/// left of `max_percent` of the blow; one with no living receiver moves
/// nothing.
pub fn redirects(fighters: &[Combatant], taker: usize, tick: u64, max_percent: u32) -> Vec<Moving> {
    let mut out = Vec::new();
    let mut left = max_percent.min(100);
    let Some(bearer) = fighters.get(taker) else {
        return out;
    };
    for aura in bearer.auras.iter() {
        let Some(Link {
            redirect: Some(redirect),
            ..
        }) = link_of(aura)
        else {
            continue;
        };
        let receiver = match redirect.to {
            RedirectTo::Caster => fighters
                .get(aura.caster)
                .is_some_and(|caster| caster.health > 0 && aura.caster != taker)
                .then_some(aura.caster),
            RedirectTo::Companion => companion(fighters, aura.caster, taker),
        };
        let percent = u32::from(redirect.percent).min(left);
        if let Some(receiver) = receiver
            && percent > 0
        {
            left -= percent;
            out.push(Moving {
                receivers: vec![receiver],
                percent,
                stage: redirect.stage,
                link: Some(aura.spell),
            });
        }
    }
    // Guards: each owner's living units of one kind ordered to guard the
    // taker, within their range of it, share that kind's percent.
    let at = bearer.position;
    let mut groups: Vec<(usize, crate::spells::SummonId, Vec<usize>)> = Vec::new();
    for (index, fighter) in fighters.iter().enumerate() {
        let Some(unit) = fighter.unit else {
            continue;
        };
        let near = |guard: Guard| {
            fighter.position.distance_squared(at) <= i64::from(guard.range_mm).pow(2)
        };
        if fighter.health == 0
            || index == taker
            || !unit.kind.unit().guard.is_some_and(near)
            || unit.order_at(tick) != (crate::summons::Order::Guard { ally: taker })
        {
            continue;
        }
        match groups
            .iter_mut()
            .find(|(owner, kind, _)| *owner == unit.owner && *kind == unit.kind)
        {
            Some((_, _, guards)) => guards.push(index),
            None => groups.push((unit.owner, unit.kind, vec![index])),
        }
    }
    for (_, kind, guards) in groups {
        let Some(guard) = kind.unit().guard else {
            continue;
        };
        let percent = u32::from(guard.percent).min(left);
        if percent > 0 {
            left -= percent;
            out.push(Moving {
                receivers: guards,
                percent,
                stage: guard.stage,
                link: None,
            });
        }
    }
    out
}

/// The units a blow on `taker` is shared with (ADR 0113, M51): every other
/// living bearer of the first sharing link `taker` bears (the same
/// caster's link of the same ability) within its reach of `taker`, in
/// roster order, with the link's spell. `None` without one.
pub fn share_group(fighters: &[Combatant], taker: usize) -> Option<(SpellId, Vec<usize>)> {
    let bearer = fighters.get(taker)?;
    let (aura, link) = bearer.auras.iter().find_map(|aura| {
        link_of(aura)
            .filter(|link| link.share)
            .map(|link| (*aura, link))
    })?;
    let members = bonded_with(fighters, taker, aura, link.reach_mm);
    (!members.is_empty()).then_some((aura.spell, members))
}

/// Every other living unit bearing `aura`'s caster's link of its spell and
/// effect within `reach_mm` of `unit`, in roster order.
fn bonded_with(fighters: &[Combatant], unit: usize, aura: Aura, reach_mm: u32) -> Vec<usize> {
    let at = fighters[unit].position;
    let reach = i64::from(reach_mm);
    fighters
        .iter()
        .enumerate()
        .filter(|&(index, fighter)| {
            index != unit
                && fighter.health > 0
                && fighter.position.distance_squared(at) <= reach * reach
                && fighter.auras.iter().any(|held| {
                    held.caster == aura.caster
                        && held.spell == aura.spell
                        && held.effect == aura.effect
                })
        })
        .map(|(index, _)| index)
        .collect()
}

/// Where `healer`'s heal on `target` echoes (ADR 0113, M52): the echo's
/// percent, its link's spell and every other living bearer of `healer`'s
/// echoing link that `target` bears, within its reach of `target`.
pub fn echo_group(
    fighters: &[Combatant],
    healer: usize,
    target: usize,
) -> Option<(u32, SpellId, Vec<usize>)> {
    let bearer = fighters.get(target)?;
    let (aura, link) = bearer.auras.iter().find_map(|aura| {
        link_of(aura)
            .filter(|link| aura.caster == healer && link.echo_percent > 0)
            .map(|link| (*aura, link))
    })?;
    let members = bonded_with(fighters, target, aura, link.reach_mm);
    (!members.is_empty()).then_some((u32::from(link.echo_percent), aura.spell, members))
}

/// Where healing past full on `unit` flows (ADR 0113, M52): the caster of
/// the first overheal link `unit` bears, else the first unit bearing an
/// overheal link `unit` cast, if living and not `unit`; with that link's
/// spell.
pub fn overheal_partner(fighters: &[Combatant], unit: usize) -> Option<(usize, SpellId)> {
    let alive = |index: usize| index != unit && fighters.get(index).is_some_and(|f| f.health > 0);
    if let Some(aura) = fighters
        .get(unit)?
        .auras
        .iter()
        .find(|aura| link_of(aura).is_some_and(|link| link.overheal))
    {
        return alive(aura.caster).then_some((aura.caster, aura.spell));
    }
    fighters.iter().enumerate().find_map(|(index, fighter)| {
        let aura = fighter
            .auras
            .iter()
            .find(|aura| aura.caster == unit && link_of(aura).is_some_and(|link| link.overheal))?;
        alive(index).then_some((index, aura.spell))
    })
}

/// `caster`'s bond partner (ADR 0113: Threadwalk's target): the first
/// living unit other than `caster` bearing its `one_per_caster` link.
pub fn bond_partner(fighters: &[Combatant], caster: usize) -> Option<usize> {
    fighters.iter().enumerate().find_map(|(index, fighter)| {
        (index != caster
            && fighter.health > 0
            && fighter.auras.iter().any(|aura| {
                aura.caster == caster && link_of(aura).is_some_and(|link| link.one_per_caster)
            }))
        .then_some(index)
    })
}

/// `amount` split into `parts` even shares, rounding down: `(each, left)`
/// where `left` (less than `parts`) stays with the first holder.
pub const fn split(amount: u32, parts: u32) -> (u32, u32) {
    if parts == 0 {
        return (0, amount);
    }
    (amount / parts, amount % parts)
}

/// `percent` of `amount`, rounding down.
pub const fn percent_of(amount: u32, percent: u32) -> u32 {
    (amount as u64 * percent as u64 / 100) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_round_down_and_keep_the_remainder_whole() {
        assert_eq!(split(1_000, 3), (333, 1));
        assert_eq!(split(2, 3), (0, 2));
        assert_eq!(split(9, 1), (9, 0));
        assert_eq!(split(7, 0), (0, 7));
        assert_eq!(percent_of(u32::MAX, 100), u32::MAX);
        assert_eq!(percent_of(2_401, 20), 480);
    }
}
