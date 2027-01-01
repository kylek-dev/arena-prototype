//! Dispels (ADR 0105): dispel types on auras, the ally cleanse (with its
//! debuff transfer) and the enemy purge.
//!
//! Every harmful aura has a **dispel type** in data (`dispel`): `Magic`,
//! `Poison`, `Curse`, `Bleed`, or `None`, which nothing dispels. The
//! ability names it for all its auras, and an effect may name its own.
//! Physical and martial effects are `None` or `Bleed` (the loader checks
//! it). A buff's ability names one too, `Magic` or `None`; a purge takes
//! buffs of its types.
//!
//! What one spell of one caster left on a unit is **one** buff or debuff
//! (the user's decision, 2026-12-31): a cleanse or purge that takes one of
//! its auras takes the others of the same dispel type with it, as a single
//! removal (one of its `max`, one draw, one `Dispelled`). A transfer moves
//! auras one by one.
//!
//! A [`CleanseRule`] takes harmful auras off a friend: those of its dispel
//! types, damage over time of its damage categories, and with
//! `roots_and_slows` roots and slows (whatever their type). Never one
//! typed `None`, and a bleed only when the cleanse names `Bleed`. Crowd
//! control follows its type like any aura (a Magic stun is cleansed),
//! unless the cleanse says `include_control = false`.
//! A [`PurgeRule`] takes buffs off an enemy, tier by tier (shields, heals
//! over time, any buff). Both take up to their `max` (all without one).
//! When they cannot take every aura they match (a purge: every aura of a
//! tier), they pick at random from the match's seeded rolls, the same on
//! every client and in replays (changed by the user, 2026-12-12: random
//! is better than newest first when a cleanse will not take everything);
//! the data may name `Newest` or `Oldest` instead. The order is the order
//! auras landed on the unit; a refresh keeps an aura's place (a recast
//! shield moves to the end, ADR 0103).
//!
//! These are pure functions of an aura list and a source of draws; the
//! arena decides when they run, rolls the draws and emits the events.

use serde::Deserialize;

use crate::auras::{Aura, AuraEffect, Auras};
use crate::spells::{Control, DamageCategory, Polarity, SpellEffect};

/// What kind of harm an aura is, for cleanses (data `dispel`, ADR 0105):
/// the four types the class kits name, and `None` for nothing dispels it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum DispelType {
    Magic,
    Poison,
    Curse,
    Bleed,
    /// Nothing dispels it: no cleanse, purge or transfer takes it.
    #[serde(rename = "None")]
    Undispellable,
}
impl DispelType {
    /// The types a cleanse may name, in data order.
    pub const DISPELLABLE: [Self; 4] = [Self::Magic, Self::Poison, Self::Curse, Self::Bleed];

    /// The type's bit in a set of types.
    pub const fn bit(self) -> u8 {
        1 << self as u8
    }

    /// The name the data and the page use.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Magic => "Magic",
            Self::Poison => "Poison",
            Self::Curse => "Curse",
            Self::Bleed => "Bleed",
            Self::Undispellable => "None",
        }
    }
}

/// Which auras a removal takes when it cannot take every one it matches
/// (ADR 0105): picked at random from the match's seeded rolls (the
/// default, the user's decision 2026-12-12), or the newest or the oldest
/// by when they landed on the unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum RemovalOrder {
    #[default]
    Random,
    Newest,
    Oldest,
}

/// One step of a purge's priority (ADR 0105): absorb shields, heals over
/// time, or any buff left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum PurgeTier {
    Shields,
    HealsOverTime,
    Buffs,
}
impl PurgeTier {
    /// Whether a buff with `effect` belongs to this tier.
    fn holds(self, effect: AuraEffect) -> bool {
        match self {
            Self::Shields => effect == AuraEffect::Shield,
            Self::HealsOverTime => matches!(effect, AuraEffect::HealOverTime { .. }),
            Self::Buffs => true,
        }
    }
}

/// The dispel type of `aura`, if its data names one: its effect's, else
/// its ability's.
pub fn dispel_type(aura: &Aura) -> Option<DispelType> {
    aura.spell.spell().dispel_of(aura.effect)
}

/// Whether a dispel takes `a` and `b` as one: both left by the same spell
/// of the same caster, both buffs or both debuffs, of one dispel type that
/// is not `None`.
fn taken_as_one(a: &Aura, b: &Aura) -> bool {
    let polarity = |aura: &Aura| aura.spec().map(|spec| spec.polarity);
    let kind = dispel_type(a);
    a.spell == b.spell
        && a.caster == b.caster
        && polarity(a) == polarity(b)
        && kind == dispel_type(b)
        && kind.is_some_and(|kind| kind != DispelType::Undispellable)
}

/// What one cleanse effect takes off a friend (ADR 0105).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CleanseRule {
    /// Most auras it takes; all it matches without.
    pub max: Option<u8>,
    /// The dispel types it takes (one bit per [`DispelType::bit`]).
    pub types: u8,
    /// Damage over time of these categories it takes too, whatever its
    /// type (one bit per [`DamageCategory::bit`]).
    pub categories: u16,
    /// Roots and slows it takes, whatever their type.
    pub roots_and_slows: bool,
    /// Whether it takes crowd control of its types (data
    /// `include_control`, default true); without, only roots, and only
    /// with `roots_and_slows`.
    pub include_control: bool,
    pub order: RemovalOrder,
    /// Moves what it takes onto the caster with this percent of the time
    /// left (Shoulder the Wound).
    pub transfer_percent: Option<u8>,
    /// A transfer that moves healing reductions too (data
    /// `include_healing_reduction`, decided 2026-12-12), whatever their
    /// type; without it a transfer leaves them. Never on a plain cleanse,
    /// which takes them by type (validation).
    pub include_healing_reduction: bool,
}
impl CleanseRule {
    /// Whether it takes `aura`: a debuff of a dispellable type (a bleed
    /// only when it names `Bleed`), matched by type, by its damage category
    /// (damage over time) or, for a root or a slow, by `roots_and_slows`;
    /// crowd control only with `include_control` (a root by
    /// `roots_and_slows` regardless).
    pub fn takes(&self, aura: &Aura) -> bool {
        let Some(spec) = aura.spec() else {
            return false;
        };
        if spec.polarity != Polarity::Debuff {
            return false;
        }
        // A transfer moves a healing reduction only when it names it, then
        // whatever its type (Shoulder the Wound).
        if self.transfer_percent.is_some()
            && matches!(spec.effect, AuraEffect::HealingTaken(change) if change < 0)
        {
            return self.include_healing_reduction;
        }
        let Some(kind) = dispel_type(aura).filter(|&kind| kind != DispelType::Undispellable) else {
            return false;
        };
        let typed = self.types & kind.bit() != 0;
        // Bleeds go only to a cleanse that names them.
        if kind == DispelType::Bleed && !typed {
            return false;
        }
        match spec.effect {
            AuraEffect::Control(Control::Root) => {
                self.roots_and_slows || (typed && self.include_control)
            }
            AuraEffect::Control(_) => typed && self.include_control,
            AuraEffect::MovementSpeed(change) if change < 0 => typed || self.roots_and_slows,
            AuraEffect::DamageOverTime { .. } => {
                typed || periodic_categories(aura) & self.categories != 0
            }
            _ => typed,
        }
    }

    /// The auras of `auras` it takes, in its order and up to its `max`,
    /// leaving out those `refused` picks (a transfer's receiver would
    /// refuse them). `draw(n)` is the match's `n`th random draw for this
    /// removal, used only when `max` leaves some behind. Of auras it takes
    /// as one (not in a transfer) only the first landed is listed; the
    /// others are its [`companions`](Self::companions).
    pub fn pick(
        &self,
        auras: &Auras,
        refused: impl Fn(&Aura) -> bool,
        draw: impl Fn(u8) -> u64,
    ) -> Vec<Aura> {
        let matched = auras
            .iter()
            .filter(|aura| self.takes(aura) && !refused(aura));
        let alone = self.transfer_percent.is_some();
        ordered(matched, alone, self.order, self.max, draw)
    }

    /// The other auras of `auras` that go with `taken`: what the same spell
    /// of the same caster left, of the same dispel type, even where the
    /// rule would not pick them alone. Never crowd control the rule leaves,
    /// and none in a transfer.
    pub fn companions(&self, taken: &Aura, auras: &Auras) -> Vec<Aura> {
        if self.transfer_percent.is_some() {
            return Vec::new();
        }
        let leaves = |aura: &Aura| {
            matches!(
                aura.spec().map(|spec| spec.effect),
                Some(AuraEffect::Control(_))
            ) && !self.include_control
                && !self.takes(aura)
        };
        companions(taken, auras, |aura| !leaves(aura))
    }
}

/// What one purge effect takes off an enemy (ADR 0105).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PurgeRule {
    /// The buff types it takes (one bit per [`DispelType::bit`]).
    pub types: u8,
    /// Its tiers in priority order (at most one of each).
    pub tiers: [Option<PurgeTier>; 3],
    /// Most auras it takes in all; all its tiers match without.
    pub max: Option<u8>,
    /// The order within a tier.
    pub order: RemovalOrder,
}
impl PurgeRule {
    /// The buffs of `auras` it takes: each tier in turn, in its order,
    /// until `max` are taken; only buffs of its types (`None` never). A
    /// tier it cannot take in full is picked from with `draw` (see
    /// [`CleanseRule::pick`]); draws run on across tiers. Of buffs it takes
    /// as one only the first is listed.
    pub fn pick(&self, auras: &Auras, draw: impl Fn(u8) -> u64) -> Vec<Aura> {
        let limit = self.max.map_or(usize::MAX, usize::from);
        let mut taken: Vec<Aura> = Vec::new();
        for tier in self.tiers.iter().flatten() {
            if taken.len() >= limit {
                break;
            }
            let left = (limit - taken.len()).min(usize::from(u8::MAX)) as u8;
            let matched: Vec<Aura> = auras
                .iter()
                .filter(|aura| {
                    purgeable(aura, self.types)
                        && !taken.iter().any(|held| taken_as_one(held, aura))
                })
                .filter(|aura| aura.spec().is_some_and(|spec| tier.holds(spec.effect)))
                .copied()
                .collect();
            let first = taken.len() as u8;
            taken.extend(ordered(
                matched.iter(),
                false,
                self.order,
                Some(left),
                |n| draw(first.saturating_add(n)),
            ));
        }
        taken
    }

    /// The other buffs that go with `taken`: what the same spell of the
    /// same caster left, of the same dispel type, whatever their tier.
    pub fn companions(&self, taken: &Aura, auras: &Auras) -> Vec<Aura> {
        companions(taken, auras, |_| true)
    }
}

/// The auras of `auras` taken as one with `taken` that `goes` allows,
/// without `taken` itself, in landing order.
fn companions(taken: &Aura, auras: &Auras, goes: impl Fn(&Aura) -> bool) -> Vec<Aura> {
    auras
        .iter()
        .filter(|aura| *aura != taken && taken_as_one(taken, aura) && goes(aura))
        .copied()
        .collect()
}

/// Whether a purge of `types` (bits) may take `aura`: a buff of one of
/// those types (`None` is never among them).
pub fn purgeable(aura: &Aura, types: u8) -> bool {
    aura.spec()
        .is_some_and(|spec| spec.polarity == Polarity::Buff)
        && dispel_type(aura)
            .is_some_and(|kind| kind != DispelType::Undispellable && types & kind.bit() != 0)
}

/// Ticks a moved aura keeps of `remaining`: `percent` of it, rounded down
/// (ADR 0105).
pub fn transferred_ticks(remaining: u32, percent: u8) -> u32 {
    (u64::from(remaining) * u64::from(percent) / 100) as u32
}

/// The damage categories of a damage-over-time aura, as a set.
fn periodic_categories(aura: &Aura) -> u16 {
    match aura.spell.spell().leaves().get(usize::from(aura.effect)) {
        Some(SpellEffect::DamageOverTime { categories, .. }) => categories
            .iter()
            .fold(0, |set, category: &DamageCategory| set | category.bit()),
        _ => 0,
    }
}

/// `auras` (in the order they landed) in `order`, at most `max`; unless
/// `alone`, auras taken as one count as one, at the first's place. A random
/// order with room for all of them takes them newest first; with less
/// room it picks `max` of them by a partial Fisher-Yates shuffle over
/// `draw(0)`, `draw(1)`…, in the order drawn.
fn ordered<'a>(
    auras: impl Iterator<Item = &'a Aura>,
    alone: bool,
    order: RemovalOrder,
    max: Option<u8>,
    draw: impl Fn(u8) -> u64,
) -> Vec<Aura> {
    let mut list: Vec<Aura> = Vec::new();
    for aura in auras {
        if alone || !list.iter().any(|held| taken_as_one(held, aura)) {
            list.push(*aura);
        }
    }
    let limit = max.map_or(usize::MAX, usize::from);
    match order {
        RemovalOrder::Oldest => {}
        RemovalOrder::Newest => list.reverse(),
        RemovalOrder::Random if limit >= list.len() => list.reverse(),
        RemovalOrder::Random => {
            for index in 0..limit {
                let left = (list.len() - index) as u64;
                let other = index + (draw(index as u8) % left) as usize;
                list.swap(index, other);
            }
        }
    }
    list.truncate(limit);
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spells::SpellId;

    fn aura(spell: &str, effect: u8, caster: usize) -> Aura {
        let spell = SpellId::named(spell);
        Aura {
            spell,
            effect,
            caster,
            remaining_ticks: 30,
            amount: u32::from(
                crate::auras::aura_spec(spell, effect).unwrap().effect == AuraEffect::Shield,
            ),
        }
    }

    /// Draws for rules that never need one (`Newest`, `Oldest`).
    fn no_draw(_: u8) -> u64 {
        unreachable!("an ordered removal draws nothing")
    }

    fn cleanse(types: &[DispelType]) -> CleanseRule {
        CleanseRule {
            max: None,
            types: types.iter().fold(0, |set, kind| set | kind.bit()),
            categories: 0,
            roots_and_slows: false,
            include_control: true,
            order: RemovalOrder::Newest,
            transfer_percent: None,
            include_healing_reduction: false,
        }
    }

    /// Debuffs of every kind: test_brand a Magic modifier, test_venom a
    /// Poison damage over time, test_bash a physical (`None`) stun, hush a
    /// Magic silence, slumber a Magic incapacitate, test_sear a healing
    /// reduction, test_pin a Magic root and slow, test_gash a bleed and a
    /// healing reduction.
    fn debuffs() -> Auras {
        Auras::from_list(&[
            aura("test_brand", 0, 1),
            aura("test_venom", 0, 1),
            aura("test_bash", 0, 1),
            aura("hush", 0, 1),
            aura("slumber", 0, 1),
            aura("test_sear", 0, 1),
            aura("test_pin", 0, 1),
            aura("test_pin", 1, 1),
            aura("test_gash", 0, 1),
            aura("test_gash", 1, 1),
        ])
        .unwrap()
    }

    #[test]
    fn a_cleanse_takes_its_types_newest_first_crowd_control_included() {
        let auras = debuffs();
        let magic = cleanse(&[DispelType::Magic]);
        // Magic crowd control is cleansed like any Magic effect.
        assert_eq!(
            magic.pick(&auras, |_| false, no_draw),
            [
                aura("test_pin", 0, 1),
                aura("slumber", 0, 1),
                aura("hush", 0, 1),
                aura("test_brand", 0, 1)
            ]
        );
        // The root's slow goes with it.
        assert_eq!(
            magic.companions(&aura("test_pin", 0, 1), &auras),
            [aura("test_pin", 1, 1)]
        );
        // Unless the cleanse leaves crowd control: a slow is no control.
        let gentle = CleanseRule {
            include_control: false,
            ..magic
        };
        assert_eq!(
            gentle.pick(&auras, |_| false, no_draw),
            [aura("test_pin", 1, 1), aura("test_brand", 0, 1)]
        );
        // The slow it takes does not drag the root along.
        assert!(
            gentle
                .companions(&aura("test_pin", 1, 1), &auras)
                .is_empty()
        );
        let one = CleanseRule {
            max: Some(1),
            order: RemovalOrder::Oldest,
            ..magic
        };
        assert_eq!(
            one.pick(&auras, |_| false, no_draw),
            [aura("test_brand", 0, 1)]
        );
        // Roots and slows by the switch, whatever their type (here Magic).
        let free = CleanseRule {
            roots_and_slows: true,
            include_control: false,
            ..cleanse(&[DispelType::Poison])
        };
        assert_eq!(
            free.pick(&auras, |_| false, no_draw),
            [aura("test_pin", 0, 1), aura("test_venom", 0, 1)]
        );
        // By damage category: the Poison damage over time only.
        let poison = CleanseRule {
            categories: DamageCategory::Poison.bit(),
            ..cleanse(&[])
        };
        assert_eq!(
            poison.pick(&auras, |_| false, no_draw),
            [aura("test_venom", 0, 1)]
        );
    }

    #[test]
    fn what_one_spell_left_of_one_type_goes_as_one() {
        // Slagburn: a Magic damage over time and a Magic healing reduction.
        let burn = |caster| [aura("slagburn", 0, caster), aura("slagburn", 1, caster)];
        let auras = Auras::from_list(&[burn(1), burn(3)].concat()).unwrap();
        let one = CleanseRule {
            max: Some(1),
            ..cleanse(&[DispelType::Magic])
        };
        let taken = one.pick(&auras, |_| false, no_draw);
        assert_eq!(taken, [aura("slagburn", 0, 3)], "one place of its `max`");
        assert_eq!(
            one.companions(&taken[0], &auras),
            [aura("slagburn", 1, 3)],
            "another caster's stays"
        );
        // A cleanse by damage category takes the whole debuff too.
        let burning = CleanseRule {
            categories: DamageCategory::Radiant.bit(),
            ..cleanse(&[])
        };
        assert!(!burning.takes(&aura("slagburn", 1, 1)));
        assert_eq!(
            burning.companions(&aura("slagburn", 0, 1), &auras),
            [aura("slagburn", 1, 1)]
        );
        // Another dispel type is another debuff: the bleed's `None`
        // healing reduction stays.
        let bleed = cleanse(&[DispelType::Bleed]);
        assert!(
            bleed
                .companions(&aura("test_gash", 0, 1), &debuffs())
                .is_empty()
        );
        // A transfer moves auras one by one, a healing reduction only when
        // it names it.
        let moves = CleanseRule {
            include_control: false,
            transfer_percent: Some(50),
            ..cleanse(&[DispelType::Magic])
        };
        let landed = [aura("slagburn", 0, 3), aura("slagburn", 0, 1)];
        assert_eq!(moves.pick(&auras, |_| false, no_draw), landed);
        assert!(moves.companions(&landed[0], &auras).is_empty());
        let names = CleanseRule {
            include_healing_reduction: true,
            ..moves
        };
        assert_eq!(names.pick(&auras, |_| false, no_draw).len(), 4);
        // A purge takes one buff with both its parts.
        let buffs = Auras::from_list(&[aura("unshackle", 1, 0), aura("unshackle", 2, 0)]).unwrap();
        let purge = PurgeRule {
            types: DispelType::Magic.bit(),
            tiers: [Some(PurgeTier::Buffs), None, None],
            max: None,
            order: RemovalOrder::Random,
        };
        let taken = purge.pick(&buffs, no_draw);
        assert_eq!(taken, [aura("unshackle", 1, 0)]);
        assert_eq!(
            purge.companions(&taken[0], &buffs),
            [aura("unshackle", 2, 0)]
        );
    }

    #[test]
    fn physical_effects_none_reductions_and_unnamed_bleeds_stay() {
        let auras = debuffs();
        // Every type but Bleed: never the physical stun, a `None` healing
        // reduction or the bleed.
        let any = cleanse(&[DispelType::Magic, DispelType::Poison, DispelType::Curse]);
        for (spell, effect) in [
            ("test_bash", 0),
            ("test_sear", 0),
            ("test_gash", 0),
            ("test_gash", 1),
            ("test_challenge", 0),
            ("wrench", 0),
            ("clout", 0),
        ] {
            assert!(!any.takes(&aura(spell, effect, 1)), "{spell} {effect}");
        }
        assert!(any.takes(&aura("test_nova", 0, 1)), "a Magic stun");
        assert!(
            any.takes(&aura("test_hex", 0, 1)),
            "a Magic damage over time"
        );
        // A Blood category cleanse names no bleed; one naming Bleed takes
        // the bleed but never its healing reduction.
        let blood = CleanseRule {
            categories: DamageCategory::Blood.bit(),
            roots_and_slows: true,
            ..cleanse(&[])
        };
        assert!(!blood.takes(&aura("test_gash", 0, 1)));
        let bleed = cleanse(&[DispelType::Bleed]);
        assert_eq!(
            bleed.pick(&auras, |_| false, no_draw),
            [aura("test_gash", 0, 1)]
        );
        // The effect's own type goes before its ability's.
        assert_eq!(
            dispel_type(&aura("test_gash", 1, 1)),
            Some(DispelType::Undispellable)
        );
        assert_eq!(
            dispel_type(&aura("test_gash", 0, 1)),
            Some(DispelType::Bleed)
        );
        // Never a buff.
        assert!(!any.takes(&aura("test_ward", 0, 1)));
    }

    #[test]
    fn a_transfer_without_control_moves_slows_and_halves_the_time() {
        let rule = CleanseRule {
            include_control: false,
            transfer_percent: Some(50),
            ..cleanse(&DispelType::DISPELLABLE)
        };
        assert!(!rule.takes(&aura("test_pin", 0, 1)), "a root is control");
        assert!(rule.takes(&aura("test_pin", 1, 1)), "a slow moves");
        assert!(rule.takes(&aura("test_gash", 0, 1)), "it names Bleed");
        assert!(!rule.takes(&aura("test_gash", 1, 1)), "healing reduction");
        assert!(!rule.takes(&aura("test_sear", 0, 1)), "healing reduction");
        // A transfer that names healing reduction moves it (Shoulder the
        // Wound); a plain cleanse never takes it, whatever it names.
        let shoulder = CleanseRule {
            include_healing_reduction: true,
            ..rule
        };
        assert!(shoulder.takes(&aura("test_gash", 1, 1)));
        assert!(shoulder.takes(&aura("test_sear", 0, 1)));
        let plain = CleanseRule {
            include_healing_reduction: true,
            transfer_percent: None,
            ..rule
        };
        assert!(!plain.takes(&aura("test_sear", 0, 1)));
        assert_eq!(transferred_ticks(31, 50), 15);
        assert_eq!(transferred_ticks(1, 50), 0);
        assert_eq!(transferred_ticks(u32::MAX, 100), u32::MAX);
    }

    #[test]
    fn a_purge_takes_tiers_in_priority_and_respects_none() {
        let auras = Auras::from_list(&[
            aura("test_renew", 0, 0),
            aura("test_ward", 0, 0),
            aura("test_bled_thin", 0, 0),
            aura("test_tithe_ward", 0, 0),
        ])
        .unwrap();
        let rule = PurgeRule {
            types: DispelType::Magic.bit(),
            tiers: [
                Some(PurgeTier::Shields),
                Some(PurgeTier::HealsOverTime),
                Some(PurgeTier::Buffs),
            ],
            max: Some(1),
            order: RemovalOrder::Newest,
        };
        assert_eq!(rule.pick(&auras, no_draw), [aura("test_tithe_ward", 0, 0)]);
        let three = PurgeRule {
            max: Some(3),
            ..rule
        };
        assert_eq!(
            three.pick(&auras, no_draw),
            [
                aura("test_tithe_ward", 0, 0),
                aura("test_ward", 0, 0),
                aura("test_renew", 0, 0)
            ]
        );
        let all = PurgeRule { max: None, ..rule };
        assert_eq!(all.pick(&auras, no_draw).len(), 4);
        let newest = PurgeRule {
            tiers: [Some(PurgeTier::Buffs), None, None],
            ..rule
        };
        assert_eq!(
            newest.pick(&auras, no_draw),
            [aura("test_tithe_ward", 0, 0)]
        );
        let oldest = PurgeRule {
            order: RemovalOrder::Oldest,
            ..newest
        };
        assert_eq!(oldest.pick(&auras, no_draw), [aura("test_renew", 0, 0)]);
        // A `None` buff (a parry stance, martial) stays.
        let stance = Auras::from_list(&[aura("test_guard", 0, 0)]).unwrap();
        assert!(all.pick(&stance, no_draw).is_empty());
        assert!(!purgeable(
            &aura("test_guard", 0, 0),
            DispelType::Magic.bit()
        ));
        assert!(purgeable(
            &aura("test_renew", 0, 0),
            DispelType::Magic.bit()
        ));
        // Debuffs are never purged.
        let debuffs = Auras::from_list(&[aura("test_brand", 0, 1)]).unwrap();
        assert!(all.pick(&debuffs, no_draw).is_empty());
    }

    #[test]
    fn a_removal_that_cannot_take_everything_picks_at_random() {
        let auras = debuffs();
        let magic = CleanseRule {
            max: Some(2),
            order: RemovalOrder::Random,
            ..cleanse(&[DispelType::Magic])
        };
        // Matched in landed order: brand, hush, slumber, pin (one debuff).
        let draws = |values: [u64; 2]| move |n: u8| values[usize::from(n)];
        assert_eq!(
            magic.pick(&auras, |_| false, draws([0, 0])),
            [aura("test_brand", 0, 1), aura("hush", 0, 1)]
        );
        // The first draw swaps the fourth to the front; the second then
        // swaps the third into second place.
        assert_eq!(
            magic.pick(&auras, |_| false, draws([3, 1])),
            [aura("test_pin", 0, 1), aura("slumber", 0, 1)]
        );
        // Room for everything: no draw, newest first as before.
        let all = CleanseRule {
            max: Some(5),
            ..magic
        };
        assert_eq!(
            all.pick(&auras, |_| false, no_draw),
            cleanse(&[DispelType::Magic]).pick(&auras, |_| false, no_draw)
        );
        // Random is the default when the data names no order.
        assert_eq!(RemovalOrder::default(), RemovalOrder::Random);
        // A purge keeps its tiers: only a tier it cannot take in full is
        // drawn from, and draws run on across tiers.
        let buffs = Auras::from_list(&[
            aura("test_renew", 0, 0),
            aura("test_ward", 0, 0),
            aura("test_bled_thin", 0, 0),
            aura("test_tithe_ward", 0, 0),
        ])
        .unwrap();
        let purge = PurgeRule {
            types: DispelType::Magic.bit(),
            tiers: [Some(PurgeTier::Shields), Some(PurgeTier::Buffs), None],
            max: Some(3),
            order: RemovalOrder::Random,
        };
        let seen = std::cell::RefCell::new(Vec::new());
        let taken = purge.pick(&buffs, |n| {
            seen.borrow_mut().push(n);
            1
        });
        // Both shields (no draw), then one of the two other buffs by the
        // third draw: 1 % 2 swaps the bled-thin buff to the front.
        assert_eq!(
            taken,
            [
                aura("test_tithe_ward", 0, 0),
                aura("test_ward", 0, 0),
                aura("test_bled_thin", 0, 0)
            ]
        );
        assert_eq!(*seen.borrow(), [2]);
    }
}
