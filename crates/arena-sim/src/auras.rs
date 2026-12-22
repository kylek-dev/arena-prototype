//! Timed auras on a fighter (ADR 0064): buffs and debuffs.
//!
//! An *effect* is what a spell does (damage, healing, damage or healing over
//! time, crowd control, movement, a modifier). Effects that last leave an
//! *aura* on their target: a **buff** when it helps the bearer, a **debuff**
//! when it harms them. An aura names its spell and the effect's index in that
//! spell's definition, so the definition stays the one source of its numbers,
//! plus who applied it and how many ticks it has left.
//!
//! Each fighter holds at most [`MAX_AURAS`] in a fixed array (no allocation,
//! and `Combatant` stays `Copy`), packed at the front in the order they were
//! applied. One caster's aura from one spell effect is refreshed, not
//! stacked; a full array replaces the aura with the least time left.
//!
//! Timing: an aura lands in the combat phase of tick `t` with
//! `remaining_ticks` equal to its duration `D`, and decays by one at the end
//! of every tick. One that reads `0` at the end of a tick expires, so it acts
//! on the `D` ticks after the one it landed on. Periodic effects pulse in the
//! combat phase whenever `remaining_ticks` is a multiple of their interval,
//! which gives `D / interval` pulses, the last on the aura's final tick.

use std::sync::OnceLock;

use crate::data::ConsumeOrder;
use crate::spells::{
    Breaks, Control, ControlRules, DamageCategory, DamageFilter, MissingHealth, Motion, Polarity,
    SpellEffect, SpellId,
};

/// Most auras one fighter carries at once.
pub const MAX_AURAS: usize = 16;
/// Most effects one spell may list, its zone rules' counted (an aura's
/// effect index is below this; ADR 0102 raised it from 4).
pub const MAX_SPELL_EFFECTS: usize = 8;

/// Where summed auras clamp: `modifier_limits` in `assets/data/combat.toml`.
fn limits() -> &'static crate::data::ModifierLimits {
    &crate::data::CombatData::embedded().rules().modifier_limits
}

/// A timed aura on a fighter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aura {
    pub spell: SpellId,
    /// Index of the effect among `spell`'s leaves.
    pub effect: u8,
    /// The actor who applied it.
    pub caster: usize,
    /// Ticks left after this one (`0..=duration`).
    pub remaining_ticks: u32,
    /// What a shield still absorbs; for damage over time a finisher-scaled pulse; 0 otherwise.
    pub amount: u32,
}

fn spec_effect(aura: &Aura) -> Option<AuraEffect> {
    aura.spec().map(|spec| spec.effect)
}

impl Aura {
    pub fn is_shield(&self) -> bool {
        self.spec().is_some_and(|spec| spec.effect == AuraEffect::Shield)
    }

    pub fn spec(&self) -> Option<AuraSpec> {
        aura_spec(self.spell, self.effect)
    }

    pub fn remaining_pulses(&self) -> u32 {
        match spec_effect(self) {
            Some(AuraEffect::DamageOverTime { interval, .. })
                if interval > 0 && self.remaining_ticks > 0 =>
            {
                (self.remaining_ticks - 1) / interval + 1
            }
            _ => 0,
        }
    }

    pub fn remaining_damage(&self) -> u32 {
        let per_pulse = match spec_effect(self) {
            Some(AuraEffect::DamageOverTime { per_pulse, .. }) => {
                if self.amount > 0 { self.amount } else { per_pulse }
            }
            _ => return 0,
        };
        per_pulse.saturating_mul(self.remaining_pulses())
    }
}

/// What an aura does each tick, resolved from its spell's definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuraEffect {
    DamageOverTime { per_pulse: u32, interval: u32 },
    HealOverTime { per_pulse: u32, interval: u32 },
    Control(Control),
    MovementSpeed(i16),
    DamageDone(i16, DamageFilter),
    DamageTaken(i16, DamageFilter),
    HealingDone(i16, Option<MissingHealth>),
    HealingTaken(i16),
    Shield,
    Immunity(Immunity),
    Parry { half_angle: u16 },
    ResourceRates(crate::resources::Rates),
    Stealth(crate::stealth::Stealth),
    Link(crate::links::Link),
    Proc,
    Modify,
    Guarded,
}

/// What a unit is immune to and what else holds while it is (ADR 0104).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Immunity {
    pub damage: bool,
    pub categories: u16,
    pub harmful: bool,
    pub control: bool,
    pub roots_and_slows: bool,
    pub displacement: bool,
    pub untargetable: bool,
    pub cannot_cast: bool,
    pub cannot_move: bool,
    pub pause_periodic: bool,
    pub cancel_on_recast: bool,
    pub ends_on_hostile: bool,
}

impl Immunity {
    pub const fn union(self, other: Self) -> Self {
        Self {
            damage: self.damage || other.damage,
            categories: self.categories | other.categories,
            harmful: self.harmful || other.harmful,
            control: self.control || other.control,
            roots_and_slows: self.roots_and_slows || other.roots_and_slows,
            displacement: self.displacement || other.displacement,
            untargetable: self.untargetable || other.untargetable,
            cannot_cast: self.cannot_cast || other.cannot_cast,
            cannot_move: self.cannot_move || other.cannot_move,
            pause_periodic: self.pause_periodic || other.pause_periodic,
            cancel_on_recast: self.cancel_on_recast || other.cancel_on_recast,
            ends_on_hostile: self.ends_on_hostile || other.ends_on_hostile,
        }
    }

    pub fn refuses_damage(self, categories: &[DamageCategory]) -> bool {
        self.damage || categories.iter().any(|category| self.categories & category.bit() != 0)
    }

    pub fn refuses(self, spec: AuraSpec) -> bool {
        if spec.polarity != Polarity::Debuff { return false; }
        self.harmful || match spec.effect {
            AuraEffect::Control(control) => self.control || (self.roots_and_slows && control == Control::Root),
            AuraEffect::MovementSpeed(change) => self.roots_and_slows && change < 0,
            _ => false,
        }
    }

    pub const fn refuses_displacement(self) -> bool { self.displacement || self.control || self.harmful }
    pub const fn stops_swings(self) -> bool { self.cannot_cast || self.ends_on_hostile }
}

/// An aura effect's rules: what it does, how long it lasts, and whether it is a buff or debuff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuraSpec {
    pub effect: AuraEffect,
    pub duration_ticks: u32,
    pub longest_ticks: u32,
    pub polarity: Polarity,
    pub hold: Option<ControlRules>,
}

impl AuraSpec {
    pub const fn damage_breaks(&self) -> bool {
        match self.hold { Some(rules) => rules.damage_breaks(), None => false }
    }
    pub const fn pauses_attacks(&self) -> bool {
        matches!(self.effect, AuraEffect::Control(control) if control.loses_control()) && self.damage_breaks()
    }
}

pub const GRACE_MARK: u32 = 1 << 31;

pub const fn landing_amount(rules: ControlRules, remaining_ticks: u32) -> u32 {
    match rules.breaks {
        Breaks::Threshold { grace_ticks, .. } if grace_ticks > 0 => GRACE_MARK | remaining_ticks.saturating_sub(grace_ticks),
        _ => 0,
    }
}

pub fn struck_control(aura: &Aura, rules: ControlRules, direct: u32, periodic: u32, max_health: u32) -> Option<u32> {
    let pulse_share = rules.periodic_percent;
    match rules.breaks {
        Breaks::Never => Some(aura.amount),
        Breaks::AnyDamage if pulse_share == 0 || direct > 0 => None,
        Breaks::AnyDamage => {
            let counted = aura.amount.saturating_add(periodic);
            (counted < threshold(pulse_share, max_health)).then_some(counted.min(crate::data::MAX_AMOUNT))
        }
        Breaks::Threshold { percent, .. } => {
            let damage = if pulse_share == 0 { direct.saturating_add(periodic) } else {
                let weighted = u64::from(periodic) * u64::from(percent) / u64::from(pulse_share);
                direct.saturating_add(u32::try_from(weighted).unwrap_or(u32::MAX))
            };
            let counted = if aura.amount & GRACE_MARK != 0 {
                if aura.remaining_ticks > aura.amount & !GRACE_MARK { return Some(aura.amount); }
                0
            } else { aura.amount };
            let counted = counted.saturating_add(damage);
            (counted < threshold(percent, max_health)).then_some(counted.min(crate::data::MAX_AMOUNT))
        }
    }
}

fn threshold(percent: u8, max_health: u32) -> u32 {
    ((u64::from(max_health) * u64::from(percent) / 100).max(1)) as u32
}

type SpecTable = Vec<[Option<AuraSpec>; MAX_SPELL_EFFECTS]>;

pub fn aura_spec(spell: SpellId, effect: u8) -> Option<AuraSpec> {
    static TABLE: OnceLock<SpecTable> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut table = vec![[None; MAX_SPELL_EFFECTS]; SpellId::count()];
        for &spell in SpellId::all() {
            let def = spell.spell();
            for (index, effect) in def.leaves().into_iter().enumerate() {
                let mut spec = spec_of(effect);
                if let Some(spec) = &mut spec
                    && matches!(effect, SpellEffect::CrowdControl { .. })
                    && def.spend_all.is_some()
                {
                    spec.longest_ticks = spec.longest_ticks.saturating_add(def.leaf(index).most_step_ticks());
                }
                table[spell.index()][index] = spec;
            }
        }
        table
    });
    *table.get(spell.index())?.get(usize::from(effect))?
}

pub fn cancellable(spell: SpellId, effect: u8) -> bool {
    let def = spell.spell();
    def.spell_type != crate::spells::SpellType::Passive && !def.no_cancel
        && aura_spec(spell, effect).is_some_and(|spec| spec.polarity == Polarity::Buff && !matches!(spec.effect, AuraEffect::Link(_) | AuraEffect::Guarded))
}

pub fn spec_of(effect: &SpellEffect) -> Option<AuraSpec> {
    let duration_ticks = effect.aura_duration().filter(|&ticks| ticks > 0)?;
    let polarity = effect.polarity()?;
    let longest_ticks = match *effect {
        SpellEffect::CrowdControl { after_move: true, .. } => duration_ticks + crate::forced::MAX_MOTION_TICKS,
        _ => duration_ticks,
    };
    let hold = match *effect { SpellEffect::CrowdControl { rules, .. } => Some(rules), _ => None };
    let pulse = |total: u32, interval: u32| (interval > 0 && duration_ticks.is_multiple_of(interval)).then(|| total / (duration_ticks / interval));
    let effect = match *effect {
        SpellEffect::DamageOverTime { total_damage, tick_interval_ticks, .. } => AuraEffect::DamageOverTime { per_pulse: pulse(total_damage, tick_interval_ticks)?, interval: tick_interval_ticks },
        SpellEffect::HealOverTime { total_heal, tick_interval_ticks, .. } => AuraEffect::HealOverTime { per_pulse: pulse(total_heal, tick_interval_ticks)?, interval: tick_interval_ticks },
        SpellEffect::CrowdControl { control, .. } => AuraEffect::Control(control),
        SpellEffect::MovementSpeed { percentage, .. } => AuraEffect::MovementSpeed(percentage),
        SpellEffect::DamageDone { percentage, filter, .. } => AuraEffect::DamageDone(percentage, filter),
        SpellEffect::DamageTaken { percentage, filter, .. } => AuraEffect::DamageTaken(percentage, filter),
        SpellEffect::HealingDone { percentage, missing_health, .. } => AuraEffect::HealingDone(percentage, missing_health),
        SpellEffect::HealingTaken { percentage, .. } => AuraEffect::HealingTaken(percentage),
        SpellEffect::Shield { .. } => AuraEffect::Shield,
        SpellEffect::Immunity { immunity, .. } => AuraEffect::Immunity(immunity),
        SpellEffect::Parry { half_angle, .. } => AuraEffect::Parry { half_angle },
        SpellEffect::ResourceRates { rates, .. } => AuraEffect::ResourceRates(rates),
        SpellEffect::Stealth { rules, .. } => AuraEffect::Stealth(rules),
        SpellEffect::Link { rules, .. } => AuraEffect::Link(rules),
        SpellEffect::Proc { .. } => AuraEffect::Proc,
        SpellEffect::ModifyAbilities { .. } => AuraEffect::Modify,
        SpellEffect::CommandSummons { mark: true, .. } => AuraEffect::Guarded,
        _ => return None,
    };
    Some(AuraSpec { effect, duration_ticks, longest_ticks, polarity, hold })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Controls(u8);
impl Controls {
    pub const NONE: Self = Self(0);
    pub const fn has(self, control: Control) -> bool { self.0 & (1 << control as u8) != 0 }
    const fn with(self, control: Control) -> Self { Self(self.0 | (1 << control as u8)) }
    pub const fn with_control(self, control: Control) -> Self { self.with(control) }
    pub const fn without(self, control: Control) -> Self { Self(self.0 & !(1 << control as u8)) }
    pub fn against(self, spell: SpellId) -> Self {
        spell.spell().usable_while.iter().filter_map(|hindrance| hindrance.control()).fold(self, |controls, control| controls.without(control))
    }
    pub const fn lost_control(self) -> bool { self.has(Control::Stun) || self.has(Control::Incapacitate) || self.has(Control::Fear) }
    pub const fn cannot_walk(self) -> bool { self.lost_control() || self.has(Control::Root) }
    pub fn blocks(self, spell: SpellId) -> bool {
        self.lost_control() || if spell.is_weapon_blow() { self.has(Control::Disarm) } else { self.has(Control::Silence) }
    }
    pub const fn blocks_swings(self) -> bool { self.lost_control() || self.has(Control::Disarm) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landed { Added, Refreshed, Replaced(Aura) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Auras { slots: [Option<Aura>; MAX_AURAS] }
impl Default for Auras { fn default() -> Self { Self::EMPTY } }
impl Auras {
    pub const EMPTY: Self = Self { slots: [None; MAX_AURAS] };
    pub fn from_list(list: &[Aura]) -> Option<Self> {
        if list.len() > MAX_AURAS { return None; }
        let mut auras = Self::EMPTY;
        for (slot, aura) in auras.slots.iter_mut().zip(list) { *slot = Some(*aura); }
        Some(auras)
    }
    pub fn iter(&self) -> impl Iterator<Item = &Aura> { self.slots.iter().map_while(Option::as_ref) }
    pub fn len(&self) -> usize { self.iter().count() }
    pub fn is_empty(&self) -> bool { self.slots[0].is_none() }
    pub fn clear(&mut self) { *self = Self::EMPTY; }
    pub fn apply(&mut self, aura: Aura) -> Landed {
        let len = self.len();
        if let Some(same) = self.slots[..len].iter_mut().flatten().find(|held| held.spell == aura.spell && held.effect == aura.effect && held.caster == aura.caster) {
            *same = aura; return Landed::Refreshed;
        }
        if len < MAX_AURAS { self.slots[len] = Some(aura); return Landed::Added; }
        let shortest = (0..MAX_AURAS).min_by_key(|&index| self.slots[index].map_or(0, |held| held.remaining_ticks)).unwrap_or(0);
        let replaced = self.slots[shortest].expect("every slot is taken");
        self.remove_at(shortest); self.slots[MAX_AURAS - 1] = Some(aura); Landed::Replaced(replaced)
    }
    pub fn top_up(&mut self, spell: SpellId, effect: u8, caster: usize, remaining_ticks: u32, at_most: u32) -> bool {
        match self.slots.iter_mut().flatten().find(|held| held.spell == spell && held.effect == effect && held.caster == caster) {
            Some(held) => { if held.remaining_ticks <= at_most { held.remaining_ticks = remaining_ticks; } true }
            None => false,
        }
    }
    pub fn refresh(&mut self, pick: impl Fn(&Aura) -> bool, mut refreshed: impl FnMut(&Aura)) {
        for aura in self.slots.iter_mut().flatten() {
            let Some(spec) = aura.spec() else { continue; };
            if pick(aura) && !matches!(spec.effect, AuraEffect::Control(_)) { aura.remaining_ticks = spec.duration_ticks; refreshed(aura); }
        }
    }
    pub fn remove_where(&mut self, mut remove: impl FnMut(&Aura) -> bool) {
        let mut kept = Self::EMPTY; let mut next = 0;
        for aura in self.iter() { if !remove(aura) { kept.slots[next] = Some(*aura); next += 1; } }
        *self = kept;
    }
    fn remove_at(&mut self, index: usize) { self.slots.copy_within(index + 1.., index); self.slots[MAX_AURAS - 1] = None; }
    pub fn remap_casters(&mut self, mut map: impl FnMut(usize) -> usize) { for aura in self.slots.iter_mut().flatten() { aura.caster = map(aura.caster); } }
    pub fn decay(&mut self) -> Self { self.decay_except(|_| false) }
    pub fn decay_except(&mut self, frozen: impl Fn(&Aura) -> bool) -> Self {
        let mut expired = Self::EMPTY; let mut count = 0;
        self.remove_where(|aura| { let done = aura.remaining_ticks == 0 && !frozen(aura); if done { expired.slots[count] = Some(*aura); count += 1; } done });
        for aura in self.slots.iter_mut().flatten() { if !frozen(aura) { aura.remaining_ticks -= 1; } }
        expired
    }
    pub fn immunity(&self) -> Immunity {
        self.iter().filter_map(|aura| { let spec = aura.spec()?; match spec.effect { AuraEffect::Immunity(immunity) => Some(immunity), AuraEffect::Control(_) => spec.hold.map(|rules| rules.immunity), _ => None } }).fold(Immunity::default(), Immunity::union)
    }
    pub fn parry_half_angle(&self) -> Option<u16> { self.iter().filter_map(|aura| match aura.spec()?.effect { AuraEffect::Parry { half_angle } => Some(half_angle), _ => None }).max() }
    pub fn controls(&self) -> Controls { self.iter().filter_map(|aura| match aura.spec()?.effect { AuraEffect::Control(control) => Some(control), _ => None }).fold(Controls::NONE, Controls::with) }
    pub fn snared(&self) -> bool { self.controls().has(Control::Root) || self.iter().any(|aura| aura.spec().is_some_and(|spec| matches!(spec.effect, AuraEffect::MovementSpeed(change) if change < 0))) }
    pub fn fear_source(&self) -> Option<usize> { self.flight().map(|aura| aura.caster) }
    pub fn flight(&self) -> Option<&Aura> { self.iter().find(|aura| aura.spec().and_then(|spec| spec.hold).is_some_and(|rules| rules.motion == Motion::Flee)) }
    pub fn held_still(&self) -> bool { self.iter().any(|aura| aura.spec().and_then(|spec| spec.hold).is_some_and(|rules| rules.motion == Motion::Still)) }
    pub fn speed_percent(&self) -> i32 {
        let (mut fastest, mut slowest) = (0i32, 0i32);
        for aura in self.iter() {
            let change = match aura.spec().map(|spec| spec.effect) { Some(AuraEffect::MovementSpeed(change)) => change, Some(AuraEffect::Stealth(stealth)) => stealth.speed_percent, _ => continue };
            fastest = fastest.max(i32::from(change)); slowest = slowest.min(i32::from(change));
        }
        let limits = limits(); (100 + fastest + slowest).clamp(limits.min_speed_percent, limits.max_speed_percent)
    }
    pub fn damage_done_percent(&self) -> i32 { self.damage_done_percent_plus(0) }
    pub fn damage_done_percent_plus(&self, extra: i32) -> i32 { clamp_damage_percent(self.modifier_sum(|_, effect| match effect { AuraEffect::DamageDone(change, _) => Some(change), _ => None }).saturating_add(extra)) }
    pub fn damage_done_percent_for(&self, blow: Blow, extra: i32) -> i32 {
        clamp_damage_percent(self.modifier_sum(|aura, effect| match effect { AuraEffect::DamageDone(change, filter) if filter.passes((blow.categories, blow.spell), blow.taker, aura.caster) => Some(change), _ => None }).saturating_add(extra))
    }
    pub fn damage_taken_percent(&self) -> i32 { clamp_damage_percent(self.modifier_sum(|_, effect| match effect { AuraEffect::DamageTaken(change, _) => Some(change), _ => None })) }
    pub fn damage_taken_percent_for(&self, blow: Blow) -> i32 { self.damage_taken_percent_for_plus(blow, 0) }
    pub fn damage_taken_percent_for_plus(&self, blow: Blow, extra: i32) -> i32 {
        clamp_damage_percent(self.modifier_sum(|aura, effect| match effect { AuraEffect::DamageTaken(change, filter) if filter.passes((blow.categories, blow.spell), blow.dealer, aura.caster) => Some(change), _ => None }).saturating_add(extra))
    }
    pub fn healing_done_percent(&self, health: u32, max_health: u32, extra: i32) -> i32 {
        let sum = self.iter().filter_map(|aura| match aura.spec()?.effect { AuraEffect::HealingDone(change, bonus) => Some(i32::from(change).saturating_add(bonus.map_or(0, |bonus| bonus.percent(health, max_health)))), _ => None }).fold(extra, i32::saturating_add);
        clamp_healing_percent(sum)
    }
    pub fn under_breakable_control(&self) -> bool { self.iter().any(|aura| aura.spec().is_some_and(|spec| spec.pauses_attacks())) }
    fn rates(&self, resource: crate::classes::Resource) -> impl Iterator<Item = crate::resources::Rates> + '_ { self.iter().filter_map(move |aura| match spec_effect(aura) { Some(AuraEffect::ResourceRates(rates)) if rates.resource == resource => Some(rates), _ => None }) }
    pub fn gain_percent(&self, resource: crate::classes::Resource) -> i32 { clamp_rate(self.rates(resource).map(|rates| i32::from(rates.gain_percent)).sum()) }
    pub fn regen_percent(&self, resource: crate::classes::Resource) -> i32 { clamp_rate(self.rates(resource).map(|rates| i32::from(rates.regen_percent)).sum()) }
    pub fn decay_paused(&self, resource: crate::classes::Resource) -> bool { self.rates(resource).any(|rates| rates.pause_decay) }
    pub fn healing_taken_percent(&self) -> i32 { clamp_healing_percent(self.modifier_sum(|_, effect| match effect { AuraEffect::HealingTaken(change) => Some(change), _ => None })) }
    fn modifier_sum(&self, pick: impl Fn(&Aura, AuraEffect) -> Option<i16>) -> i32 { self.iter().filter_map(|aura| pick(aura, aura.spec()?.effect)).map(i32::from).sum::<i32>() }
    pub fn absorb_total(&self) -> u32 { self.iter().filter(|aura| aura.is_shield()).fold(0, |sum, aura| sum.saturating_add(aura.amount)) }
    pub fn shields_in_order(&self, order: ConsumeOrder) -> Vec<usize> {
        let mut slots: Vec<usize> = (0..self.len()).filter(|&slot| self.slots[slot].is_some_and(|aura| aura.is_shield())).collect();
        let held = |slot: usize| self.slots[slot].expect("a held slot");
        match order { ConsumeOrder::Oldest => {}, ConsumeOrder::Newest => slots.reverse(), ConsumeOrder::Smallest => slots.sort_by_key(|&slot| held(slot).amount), ConsumeOrder::SoonestToExpire => slots.sort_by_key(|&slot| held(slot).remaining_ticks) }
        slots
    }
    pub fn get(&self, slot: usize) -> Option<&Aura> { self.slots.get(slot)?.as_ref() }
    pub fn get_mut(&mut self, slot: usize) -> Option<&mut Aura> { self.slots.get_mut(slot)?.as_mut() }
    pub fn thresholds_hold(&self, max_health: u32) -> bool {
        self.iter().all(|aura| match aura.spec().and_then(|spec| spec.hold) {
            Some(ControlRules { breaks: Breaks::Threshold { percent, .. }, .. }) if aura.amount & GRACE_MARK == 0 => aura.amount < threshold(percent, max_health),
            Some(ControlRules { breaks: Breaks::AnyDamage, periodic_percent, .. }) if periodic_percent > 0 => aura.amount < threshold(periodic_percent, max_health),
            _ => true,
        })
    }
    pub fn is_valid(&self, roster_len: usize) -> bool {
        let len = self.len();
        if self.slots[len..].iter().any(Option::is_some) { return false; }
        let held = &self.slots[..len];
        held.iter().flatten().enumerate().all(|(index, aura)| {
            aura.spec().is_some_and(|spec| aura.remaining_ticks <= spec.longest_ticks)
                && match spec_effect(aura) {
                    Some(AuraEffect::Shield) => (1..=crate::data::MAX_AMOUNT).contains(&aura.amount),
                    Some(AuraEffect::DamageOverTime { .. }) => aura.amount <= crate::data::MAX_AMOUNT,
                    Some(AuraEffect::Stealth(_)) => aura.spec().is_some_and(|spec| (1..=spec.longest_ticks).contains(&aura.amount)) && aura.remaining_ticks <= aura.amount,
                    Some(AuraEffect::Link(link)) => aura.amount < link.leash.map_or(1, |(_, ticks)| ticks.max(1)),
                    Some(AuraEffect::Control(_)) => match aura.spec().and_then(|spec| spec.hold) {
                        Some(ControlRules { breaks: Breaks::Threshold { grace_ticks, .. }, .. }) => if aura.amount & GRACE_MARK != 0 { grace_ticks > 0 && aura.spec().is_some_and(|spec| aura.amount & !GRACE_MARK <= spec.longest_ticks) } else { aura.amount <= crate::data::MAX_AMOUNT },
                        Some(ControlRules { breaks: Breaks::AnyDamage, periodic_percent, .. }) if periodic_percent > 0 => aura.amount <= crate::data::MAX_AMOUNT,
                        _ => aura.amount == 0,
                    },
                    _ => aura.amount == 0,
                }
                && aura.caster < roster_len
                && !held[..index].iter().flatten().any(|earlier| earlier.spell == aura.spell && earlier.effect == aura.effect && earlier.caster == aura.caster)
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Blow<'a> { pub categories: &'a [DamageCategory], pub dealer: usize, pub taker: usize, pub spell: Option<SpellId> }

pub fn clamp_damage_percent(percent: i32) -> i32 { percent.clamp(limits().min_damage_percent, limits().max_damage_percent) }
pub fn clamp_rate(percent: i32) -> i32 { let rules = &crate::data::CombatData::embedded().rules().resources; percent.clamp(rules.min_rate_percent, rules.max_rate_percent) }
pub fn rated(amount: u32, percent: i32) -> u32 { let scaled = i64::from(amount) * i64::from(100 + percent.max(-100)) / 100; u32::try_from(scaled).unwrap_or(u32::MAX) }
pub fn clamp_healing_percent(percent: i32) -> i32 { percent.clamp(limits().min_healing_percent, limits().max_healing_percent) }
pub fn modified_amount(amount: u32, done_percent: i32, taken_percent: i32) -> u32 { modified_damage(amount, done_percent, taken_percent) }
pub fn modified_damage(amount: u32, done_percent: i32, taken_percent: i32) -> u32 {
    let scaled = i64::from(amount) * i64::from(100 + done_percent) * i64::from(100 + taken_percent) / 10_000;
    scaled.clamp(0, i64::from(u32::MAX)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    fn aura(spell: SpellId, caster: usize, remaining_ticks: u32) -> Aura { Aura { spell, effect: 0, caster, remaining_ticks, amount: 0 } }

    #[test]
    fn every_test_spell_effect_with_a_duration_has_an_aura_spec() {
        for &spell in SpellId::all() {
            let def = spell.definition();
            assert!(def.leaves().len() <= MAX_SPELL_EFFECTS, "{spell:?}");
            for (index, effect) in def.leaves().into_iter().enumerate() {
                assert_eq!(aura_spec(spell, index as u8).is_some(), effect.aura_duration().is_some(), "{spell:?} effect {index}");
            }
        }
        assert_eq!(aura_spec(SpellId::named("pulse"), 0), None);
        assert_eq!(aura_spec(SpellId::named("blight"), 9), None);
    }

    #[test]
    fn one_casters_same_effect_refreshes_and_a_full_set_drops_the_shortest() {
        let mut auras = Auras::EMPTY;
        auras.apply(aura(SpellId::named("blight"), 1, 50));
        auras.apply(aura(SpellId::named("blight"), 3, 40));
        auras.apply(aura(SpellId::named("blight"), 1, 180));
        assert_eq!(auras.len(), 2);
        assert_eq!(auras.iter().next().unwrap().remaining_ticks, 180);
        let mut full = Auras::EMPTY;
        for caster in 0..MAX_AURAS { full.apply(aura(SpellId::named("blight"), caster, 100 + caster as u32)); }
        full.apply(aura(SpellId::named("hobble"), 0, 5));
        assert!(full.is_valid(MAX_AURAS));
    }

    #[test]
    fn decay_expires_at_zero_and_keeps_the_rest_packed() {
        let mut auras = Auras::from_list(&[aura(SpellId::named("blight"), 0, 0), aura(SpellId::named("hobble"), 0, 2)]).unwrap();
        auras.decay(); assert_eq!(auras.len(), 1); auras.decay(); auras.decay(); assert!(auras.is_empty());
    }

    #[test]
    fn validation_rejects_gaps_overlong_timers_strangers_and_duplicates() {
        let good = Auras::from_list(&[aura(SpellId::named("blight"), 1, 180)]).unwrap();
        assert!(good.is_valid(2));
        assert!(!good.is_valid(1));
        assert!(!Auras::from_list(&[aura(SpellId::named("blight"), 1, 181)]).unwrap().is_valid(2));
        assert!(!Auras::from_list(&[aura(SpellId::named("pulse"), 1, 1)]).unwrap().is_valid(2));
        let twice = Auras::from_list(&[aura(SpellId::named("blight"), 1, 5), aura(SpellId::named("blight"), 1, 6)]).unwrap();
        assert!(!twice.is_valid(2));
        let mut gap = Auras::EMPTY; gap.slots[1] = Some(aura(SpellId::named("blight"), 1, 5)); assert!(!gap.is_valid(2));
    }
}

    }
}
