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
    /// Index of the effect among `spell`'s leaves ([`crate::spells::Spell::leaves`]:
    /// its effects, with a `Conditional`'s branches in its place).
    pub effect: u8,
    /// The actor who applied it.
    pub caster: usize,
    /// Ticks left after this one (`0..=duration`); see the module notes.
    pub remaining_ticks: u32,
    /// What a shield still absorbs (ADR 0103); for damage over time a
    /// finisher scaled, each pulse (ADR 0108); 0 for every other aura.
    pub amount: u32,
}

fn spec_effect(aura: &Aura) -> Option<AuraEffect> {
    aura.spec().map(|spec| spec.effect)
}
impl Aura {
    /// Whether this is an absorb shield (ADR 0103).
    pub fn is_shield(&self) -> bool {
        self.spec()
            .is_some_and(|spec| spec.effect == AuraEffect::Shield)
    }

    /// The rules for this aura's effect, if its spell has such an effect.
    pub fn spec(&self) -> Option<AuraSpec> {
        aura_spec(self.spell, self.effect)
    }

    /// The pulses a damage over time has left after this tick (ADR 0116):
    /// it pulses on each later tick whose `remaining_ticks` is a multiple
    /// of its interval, down to 0; this tick's pulse (phase 4p) is past.
    /// 0 for any other aura.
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

    /// The damage a damage over time has left after this tick, before
    /// modifiers (ADR 0116): its pulses left times its pulse (a finisher's
    /// own amount, ADR 0108). 0 for any other aura.
    pub fn remaining_damage(&self) -> u32 {
        let per_pulse = match spec_effect(self) {
            Some(AuraEffect::DamageOverTime { per_pulse, .. }) => {
                if self.amount > 0 {
                    self.amount
                } else {
                    per_pulse
                }
            }
            _ => return 0,
        };
        per_pulse.saturating_mul(self.remaining_pulses())
    }
}

/// What an aura does each tick, resolved from its spell's definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuraEffect {
    /// Damage every `interval` ticks.
    DamageOverTime {
        per_pulse: u32,
        interval: u32,
    },
    /// Healing every `interval` ticks.
    HealOverTime {
        per_pulse: u32,
        interval: u32,
    },
    Control(Control),
    /// Movement speed change in percent.
    MovementSpeed(i16),
    /// Damage dealt change in percent, for the blows the filter passes.
    DamageDone(i16, DamageFilter),
    /// Damage taken change in percent, for the blows the filter passes.
    DamageTaken(i16, DamageFilter),
    /// Healing done change in percent, plus a missing-health bonus
    /// (ADR 0103).
    HealingDone(i16, Option<MissingHealth>),
    /// Healing received change in percent (ADR 0103): negative is healing
    /// reduction.
    HealingTaken(i16),
    /// An absorb shield (ADR 0103): what it holds is the aura's `amount`.
    Shield,
    /// An immunity and the rules it brings (ADR 0104).
    Immunity(Immunity),
    /// A parry stance (ADR 0104): enemy weapon blows from within
    /// `half_angle` of the bearer's facing deal no damage.
    Parry {
        half_angle: u16,
    },
    /// Resource gain and regeneration modifiers and a decay pause (ADR
    /// 0108).
    ResourceRates(crate::resources::Rates),
    /// Stealth (ADR 0112): its `amount` is the duration it was put on with,
    /// so its age is `amount - remaining_ticks`.
    Stealth(crate::stealth::Stealth),
    /// A link (ADR 0113): its `amount` is the ticks its leashed ends have
    /// been apart (0 without a leash).
    Link(crate::links::Link),
    /// An event trigger (ADR 0114): its rules are its spell's leaf.
    Proc,
    /// A modifier of its bearer's abilities (ADR 0114): its rules are its
    /// spell's leaf.
    Modify,
    /// A mark (ADR 0231): `amount` plus `percent` of what its caster dealt
    /// its bearer meanwhile (the aura's `amount`) lands as it runs out.
    Mark {
        amount: u32,
        percent: u32,
    },
    /// A stance (ADR 0231), on until cast again.
    Stance,
    /// A counter (ADR 0231): its `amount` is its points; its rules are its
    /// spell's ([`crate::levels`]).
    Levels,
    /// A guard order's mark on the ally its caster's summons guard: the
    /// order ends once it goes.
    Guarded,
}

/// What a unit is immune to and what else holds while it is (ADR 0104):
/// one `Immunity` aura's rules, or every such aura's together
/// ([`Auras::immunity`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Immunity {
    /// Every blow deals nothing.
    pub damage: bool,
    /// Blows of these damage categories deal nothing (one bit per
    /// [`DamageCategory::bit`]).
    pub categories: u16,
    /// Every new harmful effect from an enemy is refused: its debuffs
    /// (crowd control and slows included), interrupts and shield strips.
    pub harmful: bool,
    /// Crowd control of every kind is refused.
    pub control: bool,
    /// Roots and slows are refused.
    pub roots_and_slows: bool,
    /// Interrupts and silences are refused (ADR 0231).
    pub interrupts_and_silences: bool,
    /// Knockbacks, pulls, teleports and swaps from enemies are refused
    /// (ADR 0106).
    pub displacement: bool,
    /// Enemies cannot target the unit, and their areas pass it by.
    pub untargetable: bool,
    /// The unit cannot cast (a recast that cancels excepted) or swing.
    pub cannot_cast: bool,
    /// The unit cannot walk or jump.
    pub cannot_move: bool,
    /// Damage over time on the unit neither pulses nor runs down.
    pub pause_periodic: bool,
    /// Its caster casting its spell again ends it.
    pub cancel_on_recast: bool,
    /// A hostile ability the unit casts ends it; its weapon does not swing.
    pub ends_on_hostile: bool,
}
impl Immunity {
    /// Both sets of rules at once.
    pub const fn union(self, other: Self) -> Self {
        Self {
            damage: self.damage || other.damage,
            categories: self.categories | other.categories,
            harmful: self.harmful || other.harmful,
            control: self.control || other.control,
            roots_and_slows: self.roots_and_slows || other.roots_and_slows,
            interrupts_and_silences: self.interrupts_and_silences || other.interrupts_and_silences,
            displacement: self.displacement || other.displacement,
            untargetable: self.untargetable || other.untargetable,
            cannot_cast: self.cannot_cast || other.cannot_cast,
            cannot_move: self.cannot_move || other.cannot_move,
            pause_periodic: self.pause_periodic || other.pause_periodic,
            cancel_on_recast: self.cancel_on_recast || other.cancel_on_recast,
            ends_on_hostile: self.ends_on_hostile || other.ends_on_hostile,
        }
    }

    /// Whether a blow of `categories` deals nothing: all damage, or one of
    /// its categories is one the unit is immune to.
    pub fn refuses_damage(self, categories: &[DamageCategory]) -> bool {
        self.damage
            || categories
                .iter()
                .any(|category| self.categories & category.bit() != 0)
    }

    /// Whether an enemy's aura `spec` is refused: a debuff under `harmful`,
    /// crowd control under `control`, a root or a slow under
    /// `roots_and_slows`, a silence under `interrupts_and_silences`. Buffs
    /// always land.
    pub fn refuses(self, spec: AuraSpec) -> bool {
        if spec.polarity != Polarity::Debuff {
            return false;
        }
        self.harmful
            || match spec.effect {
                AuraEffect::Control(control) => {
                    self.control
                        || (self.roots_and_slows && control == Control::Root)
                        || (self.interrupts_and_silences && control == Control::Silence)
                }
                AuraEffect::MovementSpeed(change) => self.roots_and_slows && change < 0,
                _ => false,
            }
    }

    /// Whether an enemy's interrupt of the unit's cast is refused.
    pub const fn refuses_interrupts(self) -> bool {
        self.harmful || self.interrupts_and_silences
    }

    /// Whether an enemy's knockback, pull, teleport or swap is refused (ADR
    /// 0106): displacement immunity, and immunity to crowd control or to
    /// every harmful effect, both of which take moves in.
    pub const fn refuses_displacement(self) -> bool {
        self.displacement || self.control || self.harmful
    }

    /// Whether the unit stops its own swings (ADR 0104): it cannot act, or
    /// a hostile action would end its immunity.
    pub const fn stops_swings(self) -> bool {
        self.cannot_cast || self.ends_on_hostile
    }
}

/// An aura effect's rules: what it does, how long it lasts, and whether it
/// is a buff or a debuff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuraSpec {
    pub effect: AuraEffect,
    pub duration_ticks: u32,
    /// The most time the aura may have left: its duration, plus the
    /// longest move for crowd control timed from a landing (ADR 0106).
    pub longest_ticks: u32,
    pub polarity: Polarity,
    /// A control's behaviour (ADR 0118); `None` for any other aura.
    pub hold: Option<ControlRules>,
    /// A slow for steps away from its caster only, within this half angle
    /// (ADR 0231).
    pub fleeing: Option<u16>,
}
impl AuraSpec {
    /// Whether damage can break this aura: a control that breaks on any
    /// blow or past a threshold ([`ControlRules::damage_breaks`]).
    pub const fn damage_breaks(&self) -> bool {
        match self.hold {
            Some(rules) => rules.damage_breaks(),
            None => false,
        }
    }

    /// Whether swings pause on its bearer and pets leave it alone (ADR
    /// 0099 as changed by the user 2026-12-12, ADR 0110, ADR 0118): a
    /// control that takes control away and that damage may break. A root
    /// that breaks past a threshold leaves its bearer able to fight back,
    /// so blows on it go on.
    pub const fn pauses_attacks(&self) -> bool {
        matches!(self.effect, AuraEffect::Control(control) if control.loses_control())
            && self.damage_breaks()
    }
}

/// The mark on a threshold control's `amount` while its grace lasts (ADR
/// 0118): the rest of the amount is the `remaining_ticks` at which the
/// grace ends. Past it the amount is the damage counted so far.
pub const GRACE_MARK: u32 = 1 << 31;

/// The `amount` a control with `rules` lands with when it lasts
/// `remaining_ticks` (ADR 0118): a threshold with a grace marks when the
/// grace ends; every other control holds 0.
pub const fn landing_amount(rules: ControlRules, remaining_ticks: u32) -> u32 {
    match rules.breaks {
        Breaks::Threshold { grace_ticks, .. } if grace_ticks > 0 => {
            GRACE_MARK | remaining_ticks.saturating_sub(grace_ticks)
        }
        _ => 0,
    }
}

/// What `direct` damage and `periodic` damage (over time) struck on its
/// bearer do to a control `aura` with `rules` (ADR 0118), for a bearer of
/// `max_health`: `None` when it breaks, else the aura's new `amount` (a
/// threshold's count, unchanged in its grace). With a `periodic_percent`
/// (the user's decision 2026-12-21) pulses count toward their own share
/// instead of breaking as blows.
pub fn struck_control(
    aura: &Aura,
    rules: ControlRules,
    direct: u32,
    periodic: u32,
    max_health: u32,
) -> Option<u32> {
    let pulse_share = rules.periodic_percent;
    match rules.breaks {
        Breaks::Never => Some(aura.amount),
        Breaks::AnyDamage if pulse_share == 0 || direct > 0 => None,
        // Only pulses struck: counted toward their share.
        Breaks::AnyDamage => {
            let counted = aura.amount.saturating_add(periodic);
            (counted < threshold(pulse_share, max_health))
                .then_some(counted.min(crate::data::MAX_AMOUNT))
        }
        Breaks::Threshold { percent, .. } => {
            // A pulse weighs `percent / pulse_share` of a blow.
            let damage = if pulse_share == 0 {
                direct.saturating_add(periodic)
            } else {
                let weighted = u64::from(periodic) * u64::from(percent) / u64::from(pulse_share);
                direct.saturating_add(u32::try_from(weighted).unwrap_or(u32::MAX))
            };
            let counted = if aura.amount & GRACE_MARK != 0 {
                if aura.remaining_ticks > aura.amount & !GRACE_MARK {
                    return Some(aura.amount);
                }
                0
            } else {
                aura.amount
            };
            let threshold = threshold(percent, max_health);
            let counted = counted.saturating_add(damage);
            (counted < threshold).then_some(counted.min(crate::data::MAX_AMOUNT))
        }
    }
}

/// The damage that breaks a threshold control of `percent` on a unit of
/// `max_health`: at least 1 (ADR 0118).
fn threshold(percent: u8, max_health: u32) -> u32 {
    ((u64::from(max_health) * u64::from(percent) / 100).max(1)) as u32
}

type SpecTable = Vec<[Option<AuraSpec>; MAX_SPELL_EFFECTS]>;

/// The aura `spell`'s effect number `effect` leaves, if any. Read from a
/// table built once from the spell definitions, so ticking auras never
/// allocates.
pub fn aura_spec(spell: SpellId, effect: u8) -> Option<AuraSpec> {
    static TABLE: OnceLock<SpecTable> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut table = vec![[None; MAX_SPELL_EFFECTS]; SpellId::count()];
        for &spell in SpellId::all() {
            // Effects number by the spell's leaves: a `Conditional`'s
            // branch effects take its place (ADR 0098).
            let def = spell.spell();
            for (index, effect) in def.leaves().into_iter().enumerate() {
                let mut spec = spec_of(effect);
                // A finisher's crowd control may last longer by its
                // highest step (ADR 0108).
                if let Some(spec) = &mut spec
                    && matches!(effect, SpellEffect::CrowdControl { .. })
                    && def.spend_all.is_some()
                {
                    spec.longest_ticks = spec
                        .longest_ticks
                        .saturating_add(def.leaf(index).most_step_ticks());
                }
                // A renewed aura keeps what it had left beside its full
                // duration.
                if let (Some(spec), Some(renew)) = (&mut spec, &def.renew)
                    && effect.renews()
                {
                    spec.longest_ticks = spec.longest_ticks.saturating_add(renew.within_ticks);
                }
                table[spell.index()][index] = spec;
            }
        }
        table
    });
    *table.get(spell.index())?.get(usize::from(effect))?
}

/// Whether the unit bearing `spell`'s aura from effect `effect` may cancel
/// it (ADR 0146): a buff, whoever cast it, but never a link (its two ends
/// hold each other), a guard order's mark (its caster's order), the aura of
/// a passive (its passive would put it straight back), or one of an
/// ability whose data says `no_cancel`. A stealth is a buff: cancelling it
/// leaves stealth.
pub fn cancellable(spell: SpellId, effect: u8) -> bool {
    let def = spell.spell();
    def.spell_type != crate::spells::SpellType::Passive
        && !def.no_cancel
        && aura_spec(spell, effect).is_some_and(|spec| {
            spec.polarity == Polarity::Buff
                && !matches!(spec.effect, AuraEffect::Link(_) | AuraEffect::Guarded)
        })
}

/// The aura an effect leaves, if it leaves one with valid timing.
pub fn spec_of(effect: &SpellEffect) -> Option<AuraSpec> {
    let duration_ticks = effect.aura_duration().filter(|&ticks| ticks > 0)?;
    let polarity = effect.polarity()?;
    let longest_ticks = match *effect {
        SpellEffect::CrowdControl {
            after_move: true, ..
        } => duration_ticks + crate::forced::MAX_MOTION_TICKS,
        _ => duration_ticks,
    };
    let hold = match *effect {
        SpellEffect::CrowdControl { rules, .. } => Some(rules),
        _ => None,
    };
    let fleeing = match *effect {
        SpellEffect::MovementSpeed { fleeing, .. } => fleeing,
        _ => None,
    };
    let pulse = |total: u32, interval: u32| {
        (interval > 0 && duration_ticks.is_multiple_of(interval))
            .then(|| total / (duration_ticks / interval))
    };
    let effect = match *effect {
        SpellEffect::DamageOverTime {
            total_damage,
            tick_interval_ticks,
            ..
        } => AuraEffect::DamageOverTime {
            per_pulse: pulse(total_damage, tick_interval_ticks)?,
            interval: tick_interval_ticks,
        },
        SpellEffect::HealOverTime {
            total_heal,
            tick_interval_ticks,
            ..
        } => AuraEffect::HealOverTime {
            per_pulse: pulse(total_heal, tick_interval_ticks)?,
            interval: tick_interval_ticks,
        },
        SpellEffect::CrowdControl { control, .. } => AuraEffect::Control(control),
        SpellEffect::MovementSpeed { percentage, .. } => AuraEffect::MovementSpeed(percentage),
        SpellEffect::DamageDone {
            percentage, filter, ..
        } => AuraEffect::DamageDone(percentage, filter),
        SpellEffect::DamageTaken {
            percentage, filter, ..
        } => AuraEffect::DamageTaken(percentage, filter),
        SpellEffect::HealingDone {
            percentage,
            missing_health,
            ..
        } => AuraEffect::HealingDone(percentage, missing_health),
        SpellEffect::HealingTaken { percentage, .. } => AuraEffect::HealingTaken(percentage),
        SpellEffect::Shield { .. } => AuraEffect::Shield,
        SpellEffect::Immunity { immunity, .. } => AuraEffect::Immunity(immunity),
        SpellEffect::Parry { half_angle, .. } => AuraEffect::Parry { half_angle },
        SpellEffect::ResourceRates { rates, .. } => AuraEffect::ResourceRates(rates),
        SpellEffect::Stealth { rules, .. } => AuraEffect::Stealth(rules),
        SpellEffect::Link { rules, .. } => AuraEffect::Link(rules),
        SpellEffect::Proc { .. } => AuraEffect::Proc,
        SpellEffect::ModifyAbilities { .. } => AuraEffect::Modify,
        SpellEffect::Mark {
            amount, percent, ..
        } => AuraEffect::Mark { amount, percent },
        SpellEffect::Stance { .. } => AuraEffect::Stance,
        SpellEffect::Levels { .. } => AuraEffect::Levels,
        SpellEffect::CommandSummons { mark: true, .. } => AuraEffect::Guarded,
        _ => return None,
    };
    Some(AuraSpec {
        effect,
        duration_ticks,
        longest_ticks,
        polarity,
        hold,
        fleeing,
    })
}

/// The crowd control a fighter is under, as a set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Controls(u8);
impl Controls {
    pub const NONE: Self = Self(0);

    pub const fn has(self, control: Control) -> bool {
        self.0 & (1 << control as u8) != 0
    }

    const fn with(self, control: Control) -> Self {
        Self(self.0 | (1 << control as u8))
    }

    /// These controls and `control`.
    pub const fn with_control(self, control: Control) -> Self {
        self.with(control)
    }

    /// These controls but `control`.
    pub const fn without(self, control: Control) -> Self {
        Self(self.0 & !(1 << control as u8))
    }

    /// These controls but those `spell` is usable while (its data's
    /// `usable_while`, ADR 0104): the ones that stop it.
    pub fn against(self, spell: SpellId) -> Self {
        spell
            .spell()
            .usable_while
            .iter()
            .filter_map(|hindrance| hindrance.control())
            .fold(self, |controls, control| controls.without(control))
    }

    /// Stunned, incapacitated or feared: no walking, turning, jumping or
    /// casting.
    pub const fn lost_control(self) -> bool {
        self.has(Control::Stun) || self.has(Control::Incapacitate) || self.has(Control::Fear)
    }

    /// Whether walking is stopped (control lost or rooted). A feared unit
    /// still runs, but not by its player's hand.
    pub const fn cannot_walk(self) -> bool {
        self.lost_control() || self.has(Control::Root)
    }

    /// Whether `spell` is blocked: everything while control is lost, spells
    /// under a silence, weapon blows (the data's `weapon` tag, ADR 0099)
    /// under a disarm.
    pub fn blocks(self, spell: SpellId) -> bool {
        self.lost_control()
            || if spell.is_weapon_blow() {
                self.has(Control::Disarm)
            } else {
                self.has(Control::Silence)
            }
    }

    /// Whether auto attacks are stopped (ADR 0099): swings are weapon
    /// blows, so a disarm stops them and a silence does not, and a fighter
    /// that has lost control does not swing.
    pub const fn blocks_swings(self) -> bool {
        self.lost_control() || self.has(Control::Disarm)
    }
}

/// What landing an aura did ([`Auras::apply`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landed {
    /// A new aura in a free slot.
    Added,
    /// The same caster's aura from the same spell effect, started over.
    Refreshed,
    /// A new aura that took the slot of this one, the one with the least
    /// time left, because every slot was full.
    Replaced(Aura),
}

/// A fighter's auras, packed at the front in the order they landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Auras {
    slots: [Option<Aura>; MAX_AURAS],
}
impl Default for Auras {
    fn default() -> Self {
        Self::EMPTY
    }
}
impl Auras {
    pub const EMPTY: Self = Self {
        slots: [None; MAX_AURAS],
    };

    /// Auras packed from a list, in order. `None` when there are more than
    /// [`MAX_AURAS`].
    pub fn from_list(list: &[Aura]) -> Option<Self> {
        if list.len() > MAX_AURAS {
            return None;
        }
        let mut auras = Self::EMPTY;
        for (slot, aura) in auras.slots.iter_mut().zip(list) {
            *slot = Some(*aura);
        }
        Some(auras)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Aura> {
        self.slots.iter().map_while(Option::as_ref)
    }

    pub fn len(&self) -> usize {
        self.iter().count()
    }

    pub fn is_empty(&self) -> bool {
        self.slots[0].is_none()
    }

    pub fn clear(&mut self) {
        *self = Self::EMPTY;
    }

    /// Lands `aura`: refreshes this caster's aura from the same spell effect,
    /// or adds it, replacing the aura with the least time left (the first of
    /// equals) when every slot is taken. Says which it did.
    pub fn apply(&mut self, aura: Aura) -> Landed {
        let len = self.len();
        if let Some(same) = self.slots[..len].iter_mut().flatten().find(|held| {
            held.spell == aura.spell && held.effect == aura.effect && held.caster == aura.caster
        }) {
            *same = aura;
            return Landed::Refreshed;
        }
        if len < MAX_AURAS {
            self.slots[len] = Some(aura);
            return Landed::Added;
        }
        let shortest = (0..MAX_AURAS)
            .min_by_key(|&index| self.slots[index].map_or(0, |held| held.remaining_ticks))
            .unwrap_or(0);
        let replaced = self.slots[shortest].expect("every slot is taken");
        self.remove_at(shortest);
        self.slots[MAX_AURAS - 1] = Some(aura);
        Landed::Replaced(replaced)
    }

    /// The time left of the aura `aura` would refresh (the same spell
    /// effect of the same caster), if it is held.
    pub fn held_ticks(&self, aura: &Aura) -> Option<u32> {
        self.iter()
            .find(|held| {
                held.spell == aura.spell && held.effect == aura.effect && held.caster == aura.caster
            })
            .map(|held| held.remaining_ticks)
    }

    /// Starts `caster`'s aura from `spell`'s effect number `effect` over at
    /// `remaining_ticks` if it is held with at most `at_most` ticks left,
    /// quietly (a zone keeping its inside aura from running out, ADR
    /// 0102). Says whether it was held.
    pub fn top_up(
        &mut self,
        spell: SpellId,
        effect: u8,
        caster: usize,
        remaining_ticks: u32,
        at_most: u32,
    ) -> bool {
        match self
            .slots
            .iter_mut()
            .flatten()
            .find(|held| held.spell == spell && held.effect == effect && held.caster == caster)
        {
            Some(held) => {
                if held.remaining_ticks <= at_most {
                    held.remaining_ticks = remaining_ticks;
                }
                true
            }
            None => false,
        }
    }

    /// Starts every aura `pick` chooses over at its full duration, in
    /// place (ADR 0103), crowd control excepted (it would dodge
    /// diminishing returns), handing each to `refreshed`.
    pub fn refresh(&mut self, pick: impl Fn(&Aura) -> bool, mut refreshed: impl FnMut(&Aura)) {
        for aura in self.slots.iter_mut().flatten() {
            let Some(spec) = aura.spec() else {
                continue;
            };
            if pick(aura) && !matches!(spec.effect, AuraEffect::Control(_)) {
                aura.remaining_ticks = spec.duration_ticks;
                refreshed(aura);
            }
        }
    }

    /// Removes every aura `remove` picks, keeping the rest packed in order.
    pub fn remove_where(&mut self, mut remove: impl FnMut(&Aura) -> bool) {
        let mut kept = Self::EMPTY;
        let mut next = 0;
        for aura in self.iter() {
            if !remove(aura) {
                kept.slots[next] = Some(*aura);
                next += 1;
            }
        }
        *self = kept;
    }

    fn remove_at(&mut self, index: usize) {
        self.slots.copy_within(index + 1.., index);
        self.slots[MAX_AURAS - 1] = None;
    }

    /// Renames every caster through `map`, as a client renumbering seats
    /// does (a permutation keeps the auras valid).
    pub fn remap_casters(&mut self, mut map: impl FnMut(usize) -> usize) {
        for aura in self.slots.iter_mut().flatten() {
            aura.caster = map(aura.caster);
        }
    }

    /// End-of-tick decay: an aura at `0` expires, the rest lose a tick.
    /// Returns the auras that expired, in order.
    pub fn decay(&mut self) -> Self {
        self.decay_except(|_| false)
    }

    /// End-of-tick decay of every aura but those `frozen` picks (damage
    /// over time an immunity pauses, ADR 0104), which keep their time.
    /// Returns the auras that expired, in order.
    pub fn decay_except(&mut self, frozen: impl Fn(&Aura) -> bool) -> Self {
        let mut expired = Self::EMPTY;
        let mut count = 0;
        self.remove_where(|aura| {
            let done = aura.remaining_ticks == 0 && !frozen(aura);
            if done {
                expired.slots[count] = Some(*aura);
                count += 1;
            }
            done
        });
        for aura in self.slots.iter_mut().flatten() {
            if !frozen(aura) {
                aura.remaining_ticks -= 1;
            }
        }
        expired
    }

    /// Whether `aura`, one of these, neither pulses nor counts down now:
    /// damage over time under an immunity that pauses it (ADR 0104), or
    /// damage its caster's own control on this bearer waits for
    /// (`pause_own_periodic`, ADR 0231), a mark's end included.
    pub fn pauses(&self, aura: &Aura) -> bool {
        let periodic = match spec_effect(aura) {
            Some(AuraEffect::DamageOverTime { .. }) => true,
            Some(AuraEffect::Mark { amount, percent }) if amount > 0 || percent > 0 => false,
            _ => return false,
        };
        (periodic && self.immunity().pause_periodic)
            || self.iter().any(|held| {
                held.caster == aura.caster
                    && held
                        .spec()
                        .and_then(|spec| spec.hold)
                        .is_some_and(|rules| rules.pause_own_periodic)
            })
    }

    /// Every immunity these auras hold, together (ADR 0104); nothing
    /// without one.
    pub fn immunity(&self) -> Immunity {
        self.iter()
            .filter_map(|aura| {
                let spec = aura.spec()?;
                match spec.effect {
                    AuraEffect::Immunity(immunity) => Some(immunity),
                    // A control may make its held unit immune (ADR 0118).
                    AuraEffect::Control(_) => spec.hold.map(|rules| rules.immunity),
                    _ => None,
                }
            })
            .fold(Immunity::default(), Immunity::union)
    }

    /// The widest parry these auras hold, as a half angle either side of
    /// the facing (ADR 0104); `None` without a parry.
    pub fn parry_half_angle(&self) -> Option<u16> {
        self.iter()
            .filter_map(|aura| match aura.spec()?.effect {
                AuraEffect::Parry { half_angle } => Some(half_angle),
                _ => None,
            })
            .max()
    }

    /// The crowd control these auras impose.
    pub fn controls(&self) -> Controls {
        self.iter()
            .filter_map(|aura| match aura.spec()?.effect {
                AuraEffect::Control(control) => Some(control),
                _ => None,
            })
            .fold(Controls::NONE, Controls::with)
    }

    /// Whether this fighter is rooted or slowed: a root, or a slow (a
    /// negative `MovementSpeed` aura). Stealth's slower walk is no slow
    /// (ADR 0112). Chainsweep's condition (ADR 0098 as amended).
    pub fn snared(&self) -> bool {
        self.controls().has(Control::Root)
            || self.iter().any(|aura| {
                aura.spec().is_some_and(
                    |spec| matches!(spec.effect, AuraEffect::MovementSpeed(change) if change < 0),
                )
            })
    }

    /// Who frightened this fighter (the caster of the first control still
    /// on it that makes it flee), if anyone.
    pub fn fear_source(&self) -> Option<usize> {
        self.flight().map(|aura| aura.caster)
    }

    /// The first control on this fighter that makes it flee (ADR 0118),
    /// if any: its caster, and its rules say from whom.
    pub fn flight(&self) -> Option<&Aura> {
        self.iter().find(|aura| {
            aura.spec()
                .and_then(|spec| spec.hold)
                .is_some_and(|rules| rules.motion == Motion::Flee)
        })
    }

    /// Whether a control holds this fighter still (ADR 0118): a stun, a
    /// root, or any control whose motion is `Still`. A held unit does not
    /// flee.
    pub fn held_still(&self) -> bool {
        self.iter().any(|aura| {
            aura.spec()
                .and_then(|spec| spec.hold)
                .is_some_and(|rules| rules.motion == Motion::Still)
        })
    }

    /// Walking speed in percent of normal: the strongest quickening plus the
    /// strongest slow, within the speed limits in combat data.
    pub fn speed_percent(&self) -> i32 {
        self.speed_percent_when(|_, _| false)
    }

    /// [`Self::speed_percent`] for a step that `flees(caster, half_angle)`:
    /// a slow for steps away from its caster counts only then.
    pub fn speed_percent_when(&self, flees: impl Fn(usize, u16) -> bool) -> i32 {
        let (mut fastest, mut slowest) = (0i32, 0i32);
        for aura in self.iter() {
            let Some(spec) = aura.spec() else { continue };
            if spec
                .fleeing
                .is_some_and(|half_angle| !flees(aura.caster, half_angle))
            {
                continue;
            }
            // Stealth slows like a slow (ADR 0112).
            let change = match spec.effect {
                AuraEffect::MovementSpeed(change) => change,
                AuraEffect::Stealth(stealth) => stealth.speed_percent,
                _ => continue,
            };
            fastest = fastest.max(i32::from(change));
            slowest = slowest.min(i32::from(change));
        }
        let limits = limits();
        (100 + fastest + slowest).clamp(limits.min_speed_percent, limits.max_speed_percent)
    }

    /// The summed damage-done modifier in percent, clamped, for any blow
    /// (unfiltered and filtered modifiers alike; a test helper).
    pub fn damage_done_percent(&self) -> i32 {
        self.damage_done_percent_plus(0)
    }

    /// The summed damage-done modifier plus `extra` (a caster's passive
    /// bonus, ADR 0098), the total clamped to `modifier_limits`, counting
    /// every modifier whatever its filter.
    pub fn damage_done_percent_plus(&self, extra: i32) -> i32 {
        clamp_damage_percent(
            self.modifier_sum(|_, effect| match effect {
                AuraEffect::DamageDone(change, _) => Some(change),
                _ => None,
            })
            .saturating_add(extra),
        )
    }

    /// The damage-done modifier of the bearer's `blow` plus `extra` (its
    /// passives), clamped (ADR 0103): only the modifiers whose filter
    /// passes the blow (its categories, and the unit it hits).
    pub fn damage_done_percent_for(&self, blow: Blow, extra: i32) -> i32 {
        clamp_damage_percent(
            self.modifier_sum(|aura, effect| match effect {
                AuraEffect::DamageDone(change, filter)
                    if filter.passes((blow.categories, blow.spell), blow.taker, aura.caster) =>
                {
                    Some(change)
                }
                _ => None,
            })
            .saturating_add(extra),
        )
    }

    /// The summed damage-taken modifier in percent, clamped, for any blow
    /// (a test helper).
    pub fn damage_taken_percent(&self) -> i32 {
        clamp_damage_percent(self.modifier_sum(|_, effect| match effect {
            AuraEffect::DamageTaken(change, _) => Some(change),
            _ => None,
        }))
    }

    /// The damage-taken modifier of the bearer's `blow`, clamped (ADR
    /// 0103): only the modifiers whose filter passes the blow (its
    /// categories, and the unit that deals it).
    pub fn damage_taken_percent_for(&self, blow: Blow) -> i32 {
        self.damage_taken_percent_for_plus(blow, 0)
    }

    /// [`Self::damage_taken_percent_for`] plus `extra` (a summon's own
    /// damage taken, ADR 0110), the total clamped.
    pub fn damage_taken_percent_for_plus(&self, blow: Blow, extra: i32) -> i32 {
        clamp_damage_percent(
            self.modifier_sum(|aura, effect| match effect {
                AuraEffect::DamageTaken(change, filter)
                    if filter.passes((blow.categories, blow.spell), blow.dealer, aura.caster) =>
                {
                    Some(change)
                }
                _ => None,
            })
            .saturating_add(extra),
        )
    }

    /// The healing-done modifier of a bearer with `health` of `max_health`
    /// plus `extra` (its passives), summed and clamped to `modifier_limits`
    /// (ADR 0103).
    pub fn healing_done_percent(&self, health: u32, max_health: u32, extra: i32) -> i32 {
        let sum = self
            .iter()
            .filter_map(|aura| match aura.spec()?.effect {
                AuraEffect::HealingDone(change, bonus) => Some(
                    i32::from(change)
                        .saturating_add(bonus.map_or(0, |bonus| bonus.percent(health, max_health))),
                ),
                _ => None,
            })
            .fold(extra, i32::saturating_add);
        clamp_healing_percent(sum)
    }

    /// Whether the bearer is under a control damage breaks, from anyone
    /// (an incapacitate today): swings pause on it and pets leave it alone
    /// (ADR 0099, changed by the user 2026-12-12; ADR 0110).
    pub fn under_breakable_control(&self) -> bool {
        self.iter()
            .any(|aura| aura.spec().is_some_and(|spec| spec.pauses_attacks()))
    }

    /// The `ResourceRates` auras on `resource` (ADR 0108).
    fn rates(
        &self,
        resource: crate::classes::Resource,
    ) -> impl Iterator<Item = crate::resources::Rates> + '_ {
        self.iter().filter_map(move |aura| match spec_effect(aura) {
            Some(AuraEffect::ResourceRates(rates)) if rates.resource == resource => Some(rates),
            _ => None,
        })
    }

    /// The summed gain modifier on `resource`, in percent, clamped to
    /// `resources.min_rate_percent` and `max_rate_percent` (ADR 0108).
    pub fn gain_percent(&self, resource: crate::classes::Resource) -> i32 {
        clamp_rate(
            self.rates(resource)
                .map(|rates| i32::from(rates.gain_percent))
                .sum(),
        )
    }

    /// The summed regeneration modifier on `resource`, clamped as
    /// [`Self::gain_percent`].
    pub fn regen_percent(&self, resource: crate::classes::Resource) -> i32 {
        clamp_rate(
            self.rates(resource)
                .map(|rates| i32::from(rates.regen_percent))
                .sum(),
        )
    }

    /// Whether an aura pauses `resource`'s decay (ADR 0108).
    pub fn decay_paused(&self, resource: crate::classes::Resource) -> bool {
        self.rates(resource).any(|rates| rates.pause_decay)
    }

    /// What `resource` keeps when a cost or decay takes `held` to `left`:
    /// never below the highest `min_held` of its auras, unless it held less
    /// already (ADR 0231).
    pub fn kept(&self, resource: crate::classes::Resource, held: u32, left: u32) -> u32 {
        let floor = self.rates(resource).map(|rates| rates.min_held).max();
        left.max(held.min(floor.unwrap_or(0)))
    }

    /// The healing-taken modifier (ADR 0103): every increase and every
    /// reduction summed, like damage taken, then clamped to the healing
    /// limits (changed by the user, 2026-12-12: they all stack).
    pub fn healing_taken_percent(&self) -> i32 {
        clamp_healing_percent(self.modifier_sum(|_, effect| match effect {
            AuraEffect::HealingTaken(change) => Some(change),
            _ => None,
        }))
    }

    fn modifier_sum(&self, pick: impl Fn(&Aura, AuraEffect) -> Option<i16>) -> i32 {
        self.iter()
            .filter_map(|aura| pick(aura, aura.spec()?.effect))
            .map(i32::from)
            .sum::<i32>()
    }

    /// What this unit's shields hold in all (ADR 0103).
    pub fn absorb_total(&self) -> u32 {
        self.iter()
            .filter(|aura| aura.is_shield())
            .fold(0, |sum, aura| sum.saturating_add(aura.amount))
    }

    /// The slots of this unit's shields in the order a blow drains them
    /// (ADR 0103, `order`); ties go to the shield that landed first.
    pub fn shields_in_order(&self, order: ConsumeOrder) -> Vec<usize> {
        let mut slots: Vec<usize> = (0..self.len())
            .filter(|&slot| self.slots[slot].is_some_and(|aura| aura.is_shield()))
            .collect();
        let held = |slot: usize| self.slots[slot].expect("a held slot");
        match order {
            ConsumeOrder::Oldest => {}
            ConsumeOrder::Newest => slots.reverse(),
            ConsumeOrder::Smallest => slots.sort_by_key(|&slot| held(slot).amount),
            ConsumeOrder::SoonestToExpire => {
                slots.sort_by_key(|&slot| held(slot).remaining_ticks);
            }
        }
        slots
    }

    /// The aura in `slot`, if one is held there.
    pub fn get(&self, slot: usize) -> Option<&Aura> {
        self.slots.get(slot)?.as_ref()
    }

    /// The aura in `slot` to change in place (a shield draining).
    pub fn get_mut(&mut self, slot: usize) -> Option<&mut Aura> {
        self.slots.get_mut(slot)?.as_mut()
    }

    /// Whether each threshold control's count (ADR 0118) stays below what
    /// breaks it on a bearer of `max_health`: the rules break it as the
    /// count reaches its threshold, so none at or past it is ever held.
    pub fn thresholds_hold(&self, max_health: u32) -> bool {
        self.iter().all(|aura| {
            match aura.spec().and_then(|spec| spec.hold) {
                Some(ControlRules {
                    breaks: Breaks::Threshold { percent, .. },
                    ..
                }) if aura.amount & GRACE_MARK == 0 => aura.amount < threshold(percent, max_health),
                // Pulses counted toward an `AnyDamage` control's share.
                Some(ControlRules {
                    breaks: Breaks::AnyDamage,
                    periodic_percent,
                    ..
                }) if periodic_percent > 0 => aura.amount < threshold(periodic_percent, max_health),
                _ => true,
            }
        })
    }

    /// Adds `damage` its bearer took from `dealer` (absorbed or not) to what
    /// that caster's marks on it remember (ADR 0231).
    pub fn count_dealt(&mut self, dealer: usize, damage: u32) {
        for aura in self.slots.iter_mut().flatten() {
            if aura.caster == dealer
                && matches!(spec_effect(aura), Some(AuraEffect::Mark { percent, .. }) if percent > 0)
            {
                aura.amount = aura
                    .amount
                    .saturating_add(damage)
                    .min(crate::data::MAX_AMOUNT);
            }
        }
    }

    /// Whether these auras are ones the rules could hold: packed, each a real
    /// aura effect with time no longer than its duration, cast by an actor
    /// on the roster, with no two from one caster's same spell effect.
    pub fn is_valid(&self, roster_len: usize) -> bool {
        let len = self.len();
        if self.slots[len..].iter().any(Option::is_some) {
            return false;
        }
        let held = &self.slots[..len];
        held.iter().flatten().enumerate().all(|(index, aura)| {
            aura.spec()
                .is_some_and(|spec| aura.remaining_ticks <= spec.longest_ticks)
                // A shield holds something (a drained one is gone), within
                // the data's amounts; damage over time a finisher scaled
                // or an ambush raised holds its pulse (ADR 0108, ADR 0112);
                // no other aura holds an amount.
                && match spec_effect(aura) {
                    Some(AuraEffect::Shield) => (1..=crate::data::MAX_AMOUNT).contains(&aura.amount),
                    Some(AuraEffect::DamageOverTime { .. }) => {
                        aura.amount <= crate::data::MAX_AMOUNT
                    }
                    // A mark that counts its caster's damage (ADR 0231).
                    Some(AuraEffect::Mark { percent, .. }) if percent > 0 => {
                        aura.amount <= crate::data::MAX_AMOUNT
                    }
                    // A counter holds its points (ADR 0231).
                    Some(AuraEffect::Levels) => crate::levels::of(aura)
                        .is_some_and(|(rules, points)| (1..=rules.most()).contains(&points)),
                    // Stealth holds the duration it was put on with (ADR
                    // 0112), at least what it has left.
                    Some(AuraEffect::Stealth(_)) => {
                        aura.spec()
                            .is_some_and(|spec| (1..=spec.longest_ticks).contains(&aura.amount))
                            && aura.remaining_ticks <= aura.amount
                    }
                    // A leashed link counts the ticks its ends have been
                    // apart, less than its break time (ADR 0113).
                    Some(AuraEffect::Link(link)) => {
                        aura.amount < link.leash.map_or(1, |(_, ticks)| ticks.max(1))
                    }
                    // A threshold control marks its grace's end or counts
                    // the damage it has taken (ADR 0118).
                    // Only a control with a grace marks one. (The count
                    // stays below the bearer's threshold:
                    // `thresholds_hold`.)
                    Some(AuraEffect::Control(_)) => match aura.spec().and_then(|spec| spec.hold) {
                        Some(ControlRules {
                            breaks: Breaks::Threshold { grace_ticks, .. },
                            ..
                        }) => {
                            if aura.amount & GRACE_MARK != 0 {
                                grace_ticks > 0
                                    && aura.spec().is_some_and(|spec| {
                                        aura.amount & !GRACE_MARK <= spec.longest_ticks
                                    })
                            } else {
                                aura.amount <= crate::data::MAX_AMOUNT
                            }
                        }
                        // One damage breaks counts pulses toward their
                        // share (the user's decision 2026-12-21).
                        Some(ControlRules {
                            breaks: Breaks::AnyDamage,
                            periodic_percent,
                            ..
                        }) if periodic_percent > 0 => aura.amount <= crate::data::MAX_AMOUNT,
                        _ => aura.amount == 0,
                    },
                    _ => aura.amount == 0,
                }
                && aura.caster < roster_len
                && !held[..index].iter().flatten().any(|earlier| {
                    earlier.spell == aura.spell
                        && earlier.effect == aura.effect
                        && earlier.caster == aura.caster
                })
        })
    }
}

/// One blow as a damage modifier sees it (ADR 0103): its categories, who
/// deals it and who takes it.
#[derive(Clone, Copy, Debug)]
pub struct Blow<'a> {
    pub categories: &'a [DamageCategory],
    pub dealer: usize,
    pub taker: usize,
    /// The spell whose blow it is (a swing's is none).
    pub spell: Option<crate::spells::SpellId>,
}

/// A summed damage modifier clamped to `modifier_limits`.
pub fn clamp_damage_percent(percent: i32) -> i32 {
    percent.clamp(limits().min_damage_percent, limits().max_damage_percent)
}

/// A resource rate modifier clamped to `resources` (ADR 0108).
pub fn clamp_rate(percent: i32) -> i32 {
    let rules = &crate::data::CombatData::embedded().rules().resources;
    percent.clamp(rules.min_rate_percent, rules.max_rate_percent)
}

/// `amount` changed by `percent` (at least -100), rounded down (ADR 0108).
pub fn rated(amount: u32, percent: i32) -> u32 {
    let scaled = i64::from(amount) * i64::from(100 + percent.max(-100)) / 100;
    u32::try_from(scaled).unwrap_or(u32::MAX)
}

/// A healing modifier clamped to `modifier_limits` (ADR 0103).
pub fn clamp_healing_percent(percent: i32) -> i32 {
    percent.clamp(limits().min_healing_percent, limits().max_healing_percent)
}

/// `amount` after the dealer's and the taker's modifiers (percent): damage
/// done and taken, or healing done and taken (ADR 0103).
pub fn modified_amount(amount: u32, done_percent: i32, taken_percent: i32) -> u32 {
    modified_damage(amount, done_percent, taken_percent)
}

/// `amount` after the dealer's and the taker's damage modifiers (percent).
pub fn modified_damage(amount: u32, done_percent: i32, taken_percent: i32) -> u32 {
    // Fits an i64: amount < 2^32 and each factor is at most a few thousand.
    let scaled =
        i64::from(amount) * i64::from(100 + done_percent) * i64::from(100 + taken_percent) / 10_000;
    scaled.clamp(0, i64::from(u32::MAX)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aura(spell: SpellId, caster: usize, remaining_ticks: u32) -> Aura {
        Aura {
            spell,
            effect: 0,
            caster,
            remaining_ticks,
            amount: 0,
        }
    }

    #[test]
    fn every_test_spell_effect_with_a_duration_has_an_aura_spec() {
        for &spell in SpellId::all() {
            let def = spell.definition();
            assert!(def.leaves().len() <= MAX_SPELL_EFFECTS, "{spell:?}");
            for (index, effect) in def.leaves().into_iter().enumerate() {
                assert_eq!(
                    aura_spec(spell, index as u8).is_some(),
                    effect.aura_duration().is_some(),
                    "{spell:?} effect {index}"
                );
            }
        }
        let blight = aura_spec(SpellId::named("blight"), 0).unwrap();
        assert_eq!(blight.polarity, Polarity::Debuff);
        let SpellEffect::DamageOverTime {
            total_damage,
            duration_ticks,
            tick_interval_ticks,
            ..
        } = SpellId::named("blight").spell().effects[0]
        else {
            panic!("blight is damage over time");
        };
        assert_eq!(
            blight.effect,
            AuraEffect::DamageOverTime {
                per_pulse: total_damage / (duration_ticks / tick_interval_ticks),
                interval: tick_interval_ticks
            }
        );
        assert_eq!(
            aura_spec(SpellId::named("wellspring"), 0).unwrap().polarity,
            Polarity::Buff
        );
        assert_eq!(
            aura_spec(SpellId::named("quicken"), 0).unwrap().polarity,
            Polarity::Buff
        );
        assert_eq!(
            aura_spec(SpellId::named("hobble"), 0).unwrap().polarity,
            Polarity::Debuff
        );
        assert_eq!(
            aura_spec(SpellId::named("fervor"), 0).unwrap().polarity,
            Polarity::Buff
        );
        assert_eq!(
            aura_spec(SpellId::named("mark_of_ruin"), 0)
                .unwrap()
                .polarity,
            Polarity::Debuff
        );
        assert_eq!(
            aura_spec(SpellId::named("bulwark"), 0).unwrap().polarity,
            Polarity::Buff
        );
        assert_eq!(aura_spec(SpellId::named("pulse"), 0), None);
        assert_eq!(aura_spec(SpellId::named("blight"), 9), None);
    }

    #[test]
    fn one_casters_same_effect_refreshes_and_a_full_set_drops_the_shortest() {
        let mut auras = Auras::EMPTY;
        auras.apply(aura(SpellId::named("blight"), 1, 50));
        auras.apply(aura(SpellId::named("blight"), 3, 40));
        auras.apply(aura(SpellId::named("blight"), 1, 180));
        assert_eq!(auras.len(), 2, "the same caster's Blight refreshes");
        assert_eq!(auras.iter().next().unwrap().remaining_ticks, 180);

        let mut full = Auras::EMPTY;
        for caster in 0..MAX_AURAS {
            full.apply(aura(SpellId::named("blight"), caster, 100 + caster as u32));
        }
        assert_eq!(full.len(), MAX_AURAS);
        full.apply(aura(SpellId::named("hobble"), 0, 5));
        assert_eq!(full.len(), MAX_AURAS);
        assert!(
            full.iter()
                .all(|held| held.caster != 0 || held.spell == SpellId::named("hobble"))
        );
        assert!(full.is_valid(MAX_AURAS));
    }

    #[test]
    fn decay_expires_at_zero_and_keeps_the_rest_packed() {
        let mut auras = Auras::from_list(&[
            aura(SpellId::named("blight"), 0, 0),
            aura(SpellId::named("hobble"), 0, 2),
        ])
        .unwrap();
        auras.decay();
        assert_eq!(auras.len(), 1);
        assert_eq!(auras.iter().next().unwrap().remaining_ticks, 1);
        auras.decay();
        auras.decay();
        assert!(auras.is_empty());
    }

    #[test]
    fn controls_speed_and_modifiers_combine() {
        let auras = Auras::from_list(&[
            aura(SpellId::named("hush"), 1, 10),
            aura(SpellId::named("thornbind"), 1, 10),
            aura(SpellId::named("hobble"), 1, 10),
            aura(SpellId::named("quicken"), 0, 10),
            aura(SpellId::named("mark_of_ruin"), 1, 10),
            aura(SpellId::named("bulwark"), 0, 10),
        ])
        .unwrap();
        let controls = auras.controls();
        assert!(controls.has(Control::Silence) && controls.has(Control::Root));
        assert!(!controls.lost_control());
        assert!(controls.cannot_walk());
        assert!(
            controls.blocks(SpellId::named("pulse")),
            "silence stops spells"
        );
        assert!(
            !controls.blocks(SpellId::named("haft_strike")),
            "but not weapon blows"
        );
        assert!(!controls.blocks_swings(), "nor swings (ADR 0099)");
        assert_eq!(auras.speed_percent(), 90, "+40 and −50");
        assert_eq!(auras.damage_taken_percent(), -10, "+20 and −30");
        assert_eq!(auras.damage_done_percent(), 0);

        let disarmed = Auras::from_list(&[aura(SpellId::named("wrench"), 1, 10)]).unwrap();
        assert!(disarmed.controls().blocks(SpellId::named("haft_strike")));
        assert!(!disarmed.controls().blocks(SpellId::named("pulse")));
        assert!(disarmed.controls().blocks_swings());

        let stunned = Auras::from_list(&[aura(SpellId::named("clout"), 1, 10)]).unwrap();
        assert!(stunned.controls().lost_control());
        assert!(stunned.controls().blocks(SpellId::named("pulse")));
        assert!(stunned.controls().blocks(SpellId::named("haft_strike")));
        assert!(stunned.controls().blocks_swings());

        let feared = Auras::from_list(&[aura(SpellId::named("dread"), 3, 10)]).unwrap();
        assert_eq!(feared.fear_source(), Some(3));
        assert!(feared.controls().blocks_swings());
        let slumbering = Auras::from_list(&[aura(SpellId::named("slumber"), 1, 10)]).unwrap();
        assert!(slumbering.controls().blocks_swings());
        // An incapacitate breaks on any damage and a fear past a threshold
        // (ADR 0118), so their bearers are never swung at (ADR 0099); a
        // stun never breaks, and a disarm takes no control away.
        assert!(slumbering.under_breakable_control());
        assert!(feared.under_breakable_control());
        for other in [&disarmed, &stunned] {
            assert!(!other.under_breakable_control());
        }
        // A root may break past a threshold but leaves its bearer able to
        // fight back: blows on it go on.
        let rooted = Auras::from_list(&[aura(SpellId::named("thornbind"), 1, 10)]).unwrap();
        assert!(rooted.controls().has(Control::Root));
        assert!(!rooted.under_breakable_control());
        assert_eq!(stunned.fear_source(), None);
        assert_eq!(modified_damage(100, 25, 20), 150);
        assert_eq!(modified_damage(100, 0, -30), 70);
        assert_eq!(modified_damage(u32::MAX, 200, 200), u32::MAX);
        assert_eq!(modified_damage(3_000, 25, 20), 4_500);
        assert_eq!(modified_damage(u32::MAX, -90, 0), u32::MAX / 10);
    }

    #[test]
    fn validation_rejects_gaps_overlong_timers_strangers_and_duplicates() {
        let good = Auras::from_list(&[aura(SpellId::named("blight"), 1, 180)]).unwrap();
        assert!(good.is_valid(2));
        assert!(!good.is_valid(1), "caster off the roster");
        assert!(
            !Auras::from_list(&[aura(SpellId::named("blight"), 1, 181)])
                .unwrap()
                .is_valid(2)
        );
        assert!(
            !Auras::from_list(&[aura(SpellId::named("pulse"), 1, 1)])
                .unwrap()
                .is_valid(2)
        );
        let twice = Auras::from_list(&[
            aura(SpellId::named("blight"), 1, 5),
            aura(SpellId::named("blight"), 1, 6),
        ])
        .unwrap();
        assert!(!twice.is_valid(2));
        let mut gap = Auras::EMPTY;
        gap.slots[1] = Some(aura(SpellId::named("blight"), 1, 5));
        assert!(!gap.is_valid(2));
        assert!(Auras::from_list(&[aura(SpellId::named("blight"), 0, 1); MAX_AURAS + 1]).is_none());
    }
}
