//! Procs, ability modifiers and the rules' memory of them (ADR 0114, slice
//! 1.13a of `planning/CLASS-KITS-PLAN.md`).
//!
//! - A **proc** ([`ProcRule`]) is an event trigger on an aura or a class
//!   passive: each event of its kind fires its effects once. The arena
//!   reads a tick's events once, after shields drain, and queues what the
//!   procs fire into the same tick; a proc's own effects never fire
//!   another proc that tick (they deal no damage and are read by no
//!   later scan), so a proc cannot trigger itself beyond one level.
//! - An **ability modifier** ([`Modify`]) is a buff that changes its
//!   bearer's own abilities while it lasts, applied as each cast is
//!   judged and resolved: instant casts, amounts, costs, cooldowns, a
//!   splash, health costs paid in a resource.
//! - The **ledger** ([`Ledger`]) is what the rules remember per fighter:
//!   internal cooldowns of procs, units a proc already fired on, free
//!   casts spent, refunds waiting on a kill, and what capped gain rules
//!   granted this second. It is hashed and checked, but never sent: no
//!   client shows it, and a concealed fighter's is empty (ADR 0109).

use crate::classes::Resource;
use crate::data::{PetOrder, ProcRecipient, ProcTrigger};
use crate::spells::{DamageCategory, MAX_RESOURCES, SpellEffect, SpellId, SummonId};

/// A proc's rules (ADR 0114), resolved from a `Proc` effect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcRule {
    pub on: ProcTrigger,
    pub to: ProcRecipient,
    /// `LowestHealthAlly`'s and `OnAllyLow`'s reach, millimetres.
    pub range_mm: u32,
    /// `OnAllyLow`'s share of health, percent.
    pub below_percent: u32,
    /// Only events of these spells; empty is any.
    pub abilities: Vec<SpellId>,
    /// Only blows of a spell dealing this category (a swing's are its
    /// weapon's or its kind's).
    pub category: Option<DamageCategory>,
    /// `OnPetHit`: only these summon kinds; empty is any.
    pub units: Vec<SummonId>,
    /// `OnPetHit`: only summons under this order.
    pub order: Option<PetOrder>,
    /// Not pulses of damage over time.
    pub direct: bool,
    pub while_aura: Option<SpellId>,
    pub unless_aura: Option<SpellId>,
    /// Internal cooldown per bearer, ticks (0: none).
    pub cooldown_ticks: u32,
    /// How often an event fires it, in percent.
    pub chance_percent: u8,
    /// Fires once per other unit for each aura.
    pub once_per_unit: bool,
    pub effects: Vec<SpellEffect>,
}

/// What a `ModifyAbilities` buff changes (ADR 0114).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modify {
    /// The abilities it changes (named, or carrying one of its tags);
    /// `all` when the data named neither.
    pub abilities: Vec<SpellId>,
    pub all: bool,
    /// Only costs in this resource change (`cost_percent`).
    pub resource: Option<Resource>,
    pub instant: bool,
    pub amount_percent: i32,
    pub cost_percent: i32,
    pub cooldown_ticks: Option<u32>,
    pub splash: Option<Splash>,
    /// Health costs paid in this resource, so much per 1% of the
    /// reference pool.
    pub pay_health_in: Option<(Resource, u32)>,
    /// A shorter spreading pulse and a longer reach for its abilities'
    /// strains (ADR 0116).
    pub spread_every_ticks: Option<u32>,
    pub spread_radius_mm: Option<u32>,
    /// Spent by its bearer's next completed cast of one of its abilities
    /// (the user's request of 2026-12-21).
    pub consume: bool,
    /// Its abilities neither wait for their cooldowns nor start them.
    pub no_cooldown: bool,
    /// Its abilities' cast gates need not hold.
    pub no_conditions: bool,
    /// A choice (ADR 0231): what each of its abilities gets, one entry an
    /// ability; `abilities` then names them all and the rest of this rule
    /// changes nothing by itself.
    pub each: Vec<Modify>,
}
impl Modify {
    /// A rule for `abilities` that changes nothing yet.
    pub const fn of(abilities: Vec<SpellId>) -> Self {
        Self {
            abilities,
            all: false,
            resource: None,
            instant: false,
            amount_percent: 0,
            cost_percent: 0,
            cooldown_ticks: None,
            splash: None,
            pay_health_in: None,
            spread_every_ticks: None,
            spread_radius_mm: None,
            consume: false,
            no_cooldown: false,
            no_conditions: false,
            each: Vec::new(),
        }
    }

    /// Whether it changes `spell`.
    pub fn covers(&self, spell: SpellId) -> bool {
        self.all || self.abilities.contains(&spell)
    }

    /// What it does to `spell`: itself, or its entry for that ability.
    fn change_of(&self, spell: SpellId) -> Option<&Self> {
        if !self.covers(spell) {
            return None;
        }
        if self.each.is_empty() {
            return Some(self);
        }
        self.each.iter().find(|entry| entry.covers(spell))
    }
}

/// A splash (ADR 0114): a cast's damage repeated on up to `max_targets`
/// enemies within `radius_mm` of its target, nearest first, at `percent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Splash {
    pub radius_mm: u32,
    pub max_targets: u8,
    pub percent: u32,
    /// Only enemies bearing the caster's own aura of this ability.
    pub bearing: Option<SpellId>,
}

/// The modifiers of `spell` among `auras` (ADR 0114), in aura order.
pub fn modifiers_of(
    auras: &crate::auras::Auras,
    spell: SpellId,
) -> impl Iterator<Item = &'static Modify> + '_ {
    auras
        .iter()
        .filter_map(move |aura| rule_of(aura)?.change_of(spell))
}

/// The modifier rule `aura` bears, if it is one: a counter's is its top
/// level's, once it is there (ADR 0231).
fn rule_of(aura: &crate::auras::Aura) -> Option<&'static Modify> {
    if let Some((levels, points)) = crate::levels::of(aura) {
        return levels.top.as_ref().filter(|_| points >= levels.most());
    }
    if aura.spec()?.effect != crate::auras::AuraEffect::Modify {
        return None;
    }
    match aura
        .spell
        .spell()
        .leaves()
        .get(usize::from(aura.effect))
        .copied()
    {
        Some(SpellEffect::ModifyAbilities { modify, .. }) => Some(modify),
        _ => None,
    }
}

/// Whether a bearer of `auras` casts `spell` free of its cooldown,
/// neither waiting for it nor starting it (`no_cooldown`): a `consume` buff
/// only if held since before a timed cast of `cast_ticks` began, as it is
/// then the one the cast spends.
pub fn skips_cooldown(auras: &crate::auras::Auras, spell: SpellId, cast_ticks: u32) -> bool {
    auras.iter().any(|aura| {
        rule_of(aura)
            .and_then(|rule| rule.change_of(spell))
            .is_some_and(|change| change.no_cooldown)
            && (!spent_by(aura, spell) || held_through(aura, cast_ticks))
    })
}

/// `spell` as a fighter bearing `auras` casts it (ADR 0114): its
/// definition with every modifier of it applied. Costs change by the
/// summed `cost_percent` of each resource (rounded down, at least 0), the
/// cooldown is the shortest replacement (not for a spell with charges,
/// whose charge maths keep its own), a health cost moves to the
/// first modifier's resource, and an `instant` one casts it at once.
pub fn modified(def: &mut crate::spells::Spell, auras: &crate::auras::Auras) {
    let spell = def.id;
    // A health cost moves to a resource first, so a cost change applies
    // to it too.
    if def.health_cost > 0
        && let Some((resource, per_percent)) =
            modifiers_of(auras, spell).find_map(|modify| modify.pay_health_in)
    {
        let pool = u64::from(
            crate::data::CombatData::embedded()
                .rules()
                .summons
                .reference_health,
        )
        .max(1);
        // Rounded up: a cost never becomes free.
        let amount = (u64::from(def.health_cost) * 100 * u64::from(per_percent))
            .div_ceil(pool)
            .min(u64::from(crate::data::MAX_AMOUNT)) as u32;
        def.health_cost = 0;
        match def
            .resource_costs
            .iter_mut()
            .find(|cost| cost.resource == resource)
        {
            Some(cost) => cost.amount = cost.amount.saturating_add(amount),
            None => def
                .resource_costs
                .push(crate::spells::ResourceAmount { resource, amount }),
        }
    }
    let mut percent: Vec<(Resource, i32)> = Vec::new();
    for modify in modifiers_of(auras, spell) {
        // A channel (ADR 0115) is never made instant: its length is its
        // pulses' time.
        if modify.instant && def.channel.is_none() {
            def.cast_ticks = 0;
        }
        if modify.no_conditions {
            def.conditions.clear();
        }
        // Not a spell with charges: they recharge by its own cooldown.
        if let Some(ticks) = modify.cooldown_ticks
            && def.charges == 0
        {
            def.cooldown_ticks = def.cooldown_ticks.min(ticks);
        }
        if modify.cost_percent == 0 {
            continue;
        }
        for cost in &def.resource_costs {
            if modify.resource.is_none_or(|only| only == cost.resource) {
                match percent
                    .iter_mut()
                    .find(|(resource, _)| *resource == cost.resource)
                {
                    Some((_, sum)) => *sum = sum.saturating_add(modify.cost_percent),
                    None => percent.push((cost.resource, modify.cost_percent)),
                }
            }
        }
    }
    for cost in &mut def.resource_costs {
        if let Some((_, change)) = percent
            .iter()
            .find(|(resource, _)| *resource == cost.resource)
        {
            cost.amount = scaled(cost.amount, (*change).clamp(-100, 100));
        }
    }
}

/// The summed `amount_percent` of `spell`'s modifiers among `auras`.
///
/// One the cast would spend counts only if held since before a timed cast
/// of `cast_ticks` began: a cast it came too late for leaves it unspent.
pub fn amount_percent(auras: &crate::auras::Auras, spell: SpellId, cast_ticks: u32) -> i32 {
    auras
        .iter()
        .filter(|aura| !spent_by(aura, spell) || held_through(aura, cast_ticks))
        .filter_map(|aura| rule_of(aura)?.change_of(spell))
        .map(|modify| modify.amount_percent)
        .fold(0, i32::saturating_add)
}

/// `spell`'s spreading (ADR 0116) as a caster bearing `auras` spreads it:
/// the shortest pulse and the longest reach of its own rule and its
/// modifiers. The host cap never changes.
pub fn spread(auras: &crate::auras::Auras, spell: SpellId) -> Option<crate::spells::Spread> {
    let mut spread = spell.spell().spread?;
    for modify in modifiers_of(auras, spell) {
        if let Some(ticks) = modify.spread_every_ticks {
            spread.every_ticks = spread.every_ticks.min(ticks);
        }
        if let Some(radius) = modify.spread_radius_mm {
            spread.radius_mm = spread.radius_mm.max(radius);
        }
    }
    Some(spread)
}

/// The first splash among `spell`'s modifiers.
pub fn splash(auras: &crate::auras::Auras, spell: SpellId) -> Option<Splash> {
    modifiers_of(auras, spell).find_map(|modify| modify.splash)
}

/// Whether `aura` is a modifier spent by a cast of `spell` (`consume`).
pub fn spent_by(aura: &crate::auras::Aura, spell: SpellId) -> bool {
    rule_of(aura).is_some_and(|modify| modify.consume && modify.covers(spell))
}

/// Whether a modifier names `spell` (its `Empowered` condition holds).
pub fn empowered(auras: &crate::auras::Auras, spell: SpellId) -> bool {
    modifiers_of(auras, spell).next().is_some()
}

/// Whether a modifier names `spell` that its bearer held through a timed
/// cast of `cast_ticks` (0: an instant cast, any modifier held): a
/// `consume` one landing mid-cast does not empower it (the user's report
/// of 2026-12-21).
pub fn empowered_through(auras: &crate::auras::Auras, spell: SpellId, cast_ticks: u32) -> bool {
    auras.iter().any(|aura| {
        rule_of(aura).is_some_and(|modify| modify.covers(spell))
            && (!spent_by(aura, spell) || held_through(aura, cast_ticks))
    })
}

/// Whether `aura` was held before a timed cast of `ticks` began (since it
/// landed or was last refreshed): its age, its longest time less what it
/// has left, is more than the cast took (one landing on the cast's own
/// first tick came after the cast started).
pub fn held_through(aura: &crate::auras::Aura, ticks: u32) -> bool {
    ticks == 0
        || aura
            .spec()
            .is_some_and(|spec| spec.longest_ticks.saturating_sub(aura.remaining_ticks) > ticks)
}

/// `amount` changed by `percent` (rounded down, at least 0).
pub fn scaled(amount: u32, percent: i32) -> u32 {
    if percent == 0 {
        return amount;
    }
    (i64::from(amount) * i64::from(100i32.saturating_add(percent)) / 100)
        .clamp(0, i64::from(crate::data::MAX_AMOUNT)) as u32
}

/// Most entries one fighter's ledger holds; a proc that would need
/// another does not fire.
pub const MAX_ENTRIES: usize = 32;

/// What one ledger entry remembers (ADR 0114).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A proc's internal cooldown: `spell`'s leaf `leaf` on its bearer,
    /// from the aura of `caster`.
    Cooldown,
    /// A `once_per_unit` proc fired on `other`, while its aura (of
    /// `caster`) has no more than `ticks` left: a refreshed aura has more,
    /// so it fires again.
    Unit,
    /// A free cast of `spell` spent at `other`, which bore the fighter's
    /// aura of the free cast's ability (`leaf` unused) with no more than
    /// `ticks` left.
    FreeCast,
    /// `amount` of the resource in slot `leaf` comes back if `other` dies
    /// within `ticks` (a kill refund of `spell`).
    Refund,
    /// `other` is the unit the fighter last cast its spreading `spell` at
    /// (ADR 0116), for as long as that aura could last: a direct cast at
    /// the host cap takes the strain off it.
    LastDirect,
    /// `other` has to bear the fighter's aura of gain rule `leaf` for
    /// `ticks` more before it grants again (ADR 0231, `OnBearing`): counted
    /// down by the resource step only while it does.
    Bearing,
    /// An enemy has to bear the fighter's aura for `ticks` more, without a
    /// gap, before gain `leaf` of its counter `spell` raises it (ADR 0231):
    /// counted down by the level step.
    Kept,
    /// Gain `leaf` of the fighter's counter `spell` waits for a spell
    /// `ticks` more (ADR 0231).
    Vent,
}

/// One thing the rules remember about a fighter (ADR 0114).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub mark: Mark,
    pub spell: SpellId,
    pub leaf: u8,
    pub caster: usize,
    pub other: usize,
    /// Ticks left; the entry goes at 0.
    pub ticks: u32,
    pub amount: u32,
}

/// What the rules remember about a fighter (ADR 0114): hashed, never in a
/// snapshot (its owner hears its spent free casts when it joins again).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    pub entries: Vec<Entry>,
    /// Per resource slot, what its capped gain rule granted in this second
    /// of the match clock.
    pub window: [u32; MAX_RESOURCES],
}
impl Ledger {
    /// Nothing remembered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.window == [0; MAX_RESOURCES]
    }

    /// Adds `entry` unless the ledger is full; whether it did.
    pub fn push(&mut self, entry: Entry) -> bool {
        if self.entries.len() >= MAX_ENTRIES || entry.ticks == 0 {
            return false;
        }
        self.entries.push(entry);
        true
    }

    /// Whether an entry like `pick` is held.
    pub fn holds(&self, pick: impl Fn(&Entry) -> bool) -> bool {
        self.entries.iter().any(pick)
    }

    /// One tick of countdown: entries at 0 go.
    pub fn count_down(&mut self) {
        for entry in &mut self.entries {
            if !matches!(entry.mark, Mark::Bearing | Mark::Kept) {
                entry.ticks = entry.ticks.saturating_sub(1);
            }
        }
        self.entries.retain(|entry| entry.ticks > 0);
    }

    /// Whether a fighter on a roster of `roster_len` could hold this: at
    /// most [`MAX_ENTRIES`], each with time left, its units on the roster,
    /// its spells known, no longer than the data's longest time.
    pub fn is_valid(&self, roster_len: usize) -> bool {
        let longest = crate::data::ticks(crate::data::MAX_TIME_MS);
        self.entries.len() <= MAX_ENTRIES
            && self.entries.iter().all(|entry| {
                entry.ticks > 0
                    && entry.ticks <= longest
                    && entry.caster < roster_len
                    && entry.other < roster_len
                    && entry.spell.index() < SpellId::count()
            })
            && self
                .window
                .iter()
                .all(|&granted| granted <= crate::data::MAX_AMOUNT)
    }

    /// Writes it into a state hash: nothing when empty, so fighters that
    /// remember nothing hash as before.
    pub fn write_hash(&self, write: &mut impl FnMut(&[u8])) {
        if self.is_empty() {
            return;
        }
        write(&[0x4C, self.entries.len() as u8]);
        for entry in &self.entries {
            write(&[entry.mark as u8, entry.leaf]);
            write(&(entry.spell.index() as u16).to_le_bytes());
            write(&(entry.caster as u32).to_le_bytes());
            write(&(entry.other as u32).to_le_bytes());
            write(&entry.ticks.to_le_bytes());
            write(&entry.amount.to_le_bytes());
        }
        for granted in &self.window {
            write(&granted.to_le_bytes());
        }
    }
}
