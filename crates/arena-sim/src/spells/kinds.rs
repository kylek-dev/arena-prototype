//! The small kinds a spell is made of: target, category, control, scale,
//! condition, channel, relay, shield trigger.

use super::*;

/// A channel's rules (ADR 0115, M59): its effects act `pulses` times,
/// evenly over its cast time, the last as it ends; `on_complete` once
/// after them, only if it ran its full length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    pub pulses: u32,
    /// Its caster's walking speed while it lasts, in percent (100 without
    /// a slow); it walks at all only with `can_cast_while_moving`.
    pub move_percent: u32,
    /// Each pulse's area is centred on the caster where it stands then;
    /// `false`: where it stood as the channel began (the cast's point).
    pub follow: bool,
    pub on_complete: Vec<SpellEffect>,
}

impl Channel {
    /// Whether a pulse acts as `remaining` of `total` ticks are left: the
    /// tick where the count of pulses done grows (the last at 0 left).
    pub fn pulses_at(&self, remaining: u32, total: u32) -> bool {
        let total = u64::from(total.max(1));
        let elapsed = total.saturating_sub(u64::from(remaining));
        let pulses = u64::from(self.pulses);
        elapsed > 0 && elapsed * pulses / total > (elapsed - 1) * pulses / total
    }
}

/// An ability relayed through the caster's companion (ADR 0111, M45):
/// `summon` (a companion), always from it or as a fallback within `range`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relay {
    pub summon: SummonId,
    pub mode: crate::data::RelayMode,
    /// `Fallback`: how far from the companion the target may be.
    pub range: u32,
}

/// What a cast does with its caster's summons (ADR 0110): needs
/// `at_least` of `summon` alive, then consumes up to `consume` of them
/// (`u32::MAX`: every one); with `share`, its effects on the caster land on
/// each of them too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SummonUse {
    pub summon: SummonId,
    pub at_least: u32,
    pub consume: u32,
    pub share: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpellType {
    Active,
    Passive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpellTarget {
    Enemy,
    Friendly, // Includes the caster.
    /// A friend other than the caster (ADR 0100).
    FriendlyNotSelf,
    /// An enemy or a friend, the caster included (ADR 0106).
    EnemyOrFriendly,
    /// An enemy or a friend other than the caster (ADR 0106).
    EnemyOrFriendlyNotSelf,
    SelfTarget,
    /// A point on the floor the cast names (ADR 0101), not a unit.
    Ground,
    NoTarget, // Used by passives.
}

impl SpellTarget {
    /// Whether it takes a unit of either side (ADR 0106).
    pub const fn either_side(self) -> bool {
        matches!(self, Self::EnemyOrFriendly | Self::EnemyOrFriendlyNotSelf)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GcdType {
    Normal,
    OffGcd,
    Custom(u32), // Duration in ticks.
}

/// A cast gate or a `Conditional` effect's test (ADR 0098), resolved by
/// [`crate::conditions::holds`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpellCondition {
    /// The target bears an aura of `spell` (the caster's own, with `own`).
    TargetHasAura {
        spell: SpellId,
        own: bool,
    },
    /// The target bears no aura of `spell` (the caster's own, with `own`).
    TargetLacksAura {
        spell: SpellId,
        own: bool,
    },
    /// The caster bears an aura of this spell.
    CasterHasAura(SpellId),

    /// The caster holds `at_least` to `at_most` of a resource.
    CasterResource {
        resource: Resource,
        at_least: u32,
        at_most: u32,
    },

    // Strict: exactly the threshold fails.
    TargetHealthAbove(u8),
    TargetHealthBelow(u8),

    TargetIsStunned,
    /// Stunned, incapacitated or feared.
    TargetLostControl,
    /// Rooted or slowed (Chainsweep).
    TargetSlowedOrRooted,

    /// The caster has `at_least` to `at_most` living `summon`s (ADR 0110).
    CasterSummons {
        summon: SummonId,
        at_least: u32,
        at_most: u32,
    },
    /// One of the caster's living `summon`s stands within `within_mm` of
    /// the target (ADR 0110).
    SummonWithin {
        summon: SummonId,
        within_mm: u32,
    },

    /// The caster is stealthed (ADR 0112).
    CasterStealthed,
    /// The caster stands in the target's rear half (ADR 0112).
    CasterBehind,
    /// The caster bears a modifier of the spell being resolved (ADR 0114);
    /// only a `Conditional`'s own condition.
    Empowered,
    /// The unit an area weighs is the cast's target (ADR 0115); only in an
    /// area's filters, which the arena decides.
    IsCastTarget,
    /// The cast's target bears the caster's own aura of this spell (ADR
    /// 0231); only a `Conditional`'s own condition, which the arena decides.
    CastTargetHasAura(SpellId),

    // At least one condition must be true.
    Any(Vec<SpellCondition>),

    // Every condition must be true.
    All(Vec<SpellCondition>),
}

/// A damage category (TEMPLATE.md; ADR 0107 added Radiant, Arcane and
/// Water). Damage may belong to two; damage from owned summons should
/// include Pet. The rules name Physical (dispels, swings) and Pet (the pet
/// hook), and immunities and cleanses hold sets of them as bits, so the
/// list is closed here; the data names them, and the loader refuses any
/// other name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum DamageCategory {
    Physical,
    Shadow,
    Poison,
    Blood,
    Nature,
    Pet,
    Radiant,
    Arcane,
    Water,
}

impl DamageCategory {
    /// The category's bit in a set of categories (an immunity's,
    /// ADR 0104).
    pub const fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// What an ability is still usable through (data `usable_while`,
/// ADR 0104): a crowd control that stops casts (`Stun`, `Incapacitate`,
/// `Fear`, `Silence`), or `Lockout`: an interrupt's lock on any school, its
/// own included (ADR 0107; only an ability with a school names it). Break
/// Free has the four controls (silence proposed, pending the user's
/// review); it has no school, so no lockout stops it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum Hindrance {
    Stun,
    Incapacitate,
    Fear,
    Silence,
    Lockout,
}

impl Hindrance {
    /// The crowd control this is, if it is one.
    pub const fn control(self) -> Option<Control> {
        match self {
            Self::Stun => Some(Control::Stun),
            Self::Incapacitate => Some(Control::Incapacitate),
            Self::Fear => Some(Control::Fear),
            Self::Silence => Some(Control::Silence),
            Self::Lockout => None,
        }
    }
}

/// Crowd control (ADR 0064). Stun, incapacitate and fear take control of
/// the unit away: no walking, turning, jumping or casting (a feared unit
/// runs from whoever frightened it, and any damage breaks an incapacitate).
/// Silence stops spells but not weapon blows, root stops walking only, and
/// disarm stops weapon blows only.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum Control {
    Stun = 0,
    Incapacitate = 1,
    Fear = 2,
    Silence = 3,
    Root = 4,
    Disarm = 5,
}

impl Control {
    pub const ALL: [Self; 6] = [
        Self::Stun,
        Self::Incapacitate,
        Self::Fear,
        Self::Silence,
        Self::Root,
        Self::Disarm,
    ];

    /// Whether this control takes the unit out of its player's hands.
    pub const fn loses_control(self) -> bool {
        matches!(self, Self::Stun | Self::Incapacitate | Self::Fear)
    }
}

/// What a unit under a control does with its feet (ADR 0118): stands
/// still, runs from someone, or walks as it likes. Stun, incapacitate and
/// fear take control away and either hold the unit still or make it flee; a
/// root holds it still; silence and disarm leave it free.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum Motion {
    Still,
    Flee,
    Free,
}

/// Whom a fleeing unit runs from (ADR 0118): the control's caster, or the
/// companion its ability is relayed through (Bristling Howl's hound),
/// falling back to the caster while that companion is down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum FleeFrom {
    #[default]
    Caster,
    Companion,
}

/// When damage breaks a control (ADR 0118, the user's decision
/// 2026-12-12): never, on any blow, or once its bearer has taken `percent`
/// of its maximum health in blows struck after the first `grace_ticks`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Breaks {
    Never,
    AnyDamage,
    Threshold { percent: u8, grace_ticks: u32 },
}

/// How one control effect behaves (ADR 0118): its category's defaults
/// from `[controls]` in `combat.toml`, with the ability's overrides. The
/// category (the [`Control`]) still decides its diminishing returns and
/// what it stops (acting, spells, walking, weapon blows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlRules {
    pub motion: Motion,
    /// Whom a `Flee` runs from.
    pub flee_from: FleeFrom,
    pub breaks: Breaks,
    /// The share of its bearer's maximum health damage over time must
    /// strike to break it (0: a pulse counts as a blow; the user's
    /// decision 2026-12-21, `[controls]` `periodic_percent`).
    pub periodic_percent: u8,
    /// What the held unit is immune to while it is held (nothing by
    /// default).
    pub immunity: crate::auras::Immunity,
    /// Landing takes the caster's own strains off the unit (each damage
    /// over time of the caster's there, with the rest of its spell's
    /// auras), so they do not break the control (Slumber Phial).
    pub cure_own_periodic: bool,
    /// Its caster's own damage over time on the held unit waits while it
    /// lasts (ADR 0231).
    pub pause_own_periodic: bool,
}

impl ControlRules {
    /// Whether damage can break it (on any blow or past a threshold).
    pub const fn damage_breaks(&self) -> bool {
        !matches!(self.breaks, Breaks::Never)
    }
}

/// A stealth ability's toggle (ADR 0146, data `toggle`): pressed again
/// once its stealth has lasted `after_ticks`, it ends that stealth and
/// waits `cooldown_ticks` instead of its usual cooldown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Toggle {
    pub after_ticks: u32,
    pub cooldown_ticks: u32,
}

/// Whether a timed aura helps (a buff) or harms (a debuff) its bearer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Polarity {
    Buff,
    Debuff,
}

/// What an effect does, for grouping (ADR 0064): instant damage or healing,
/// periodic damage or healing, crowd control, movement, or a modifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EffectKind {
    Damage,
    DamageOverTime,
    Heal,
    HealOverTime,
    CrowdControl(Control),
    Movement,
    Modifier,
    Shield,
    /// An immunity or a parry (ADR 0104).
    Immunity,
}

/// A count-scaled amount (ADR 0098): the effect's `amount` plus `per_aura`
/// for each of `auras` that has the caster's aura on the target, at most
/// `max` in all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmountScale {
    pub per_aura: u32,
    pub auras: Vec<SpellId>,
    pub max: u32,
}

impl AmountScale {
    /// `base` with `count` counted auras.
    pub fn amount(&self, base: u32, count: u32) -> u32 {
        let scaled = u64::from(base) + u64::from(self.per_aura) * u64::from(count);
        scaled.min(u64::from(self.max)) as u32
    }
}

/// Which blows a damage modifier counts (ADR 0103): only those of
/// `category` (any without), with `except_caster` not those between the
/// bearer and the aura's caster (dealt to it, for `DamageDone`; taken from
/// it, for `DamageTaken`), and never a blow of `except_spell` (a
/// `DamageDone`'s `except_ability`: Seamrend leaving Fold Shut alone).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DamageFilter {
    pub category: Option<DamageCategory>,
    pub except_caster: bool,
    pub except_spell: Option<SpellId>,
}

impl DamageFilter {
    /// Whether a blow of `categories` (of `spell`, if a spell's) between
    /// the bearer and `other` (the unit it hits or that hits it) counts,
    /// for an aura `caster` applied.
    pub fn passes(
        self,
        (categories, spell): (&[DamageCategory], Option<SpellId>),
        other: usize,
        caster: usize,
    ) -> bool {
        self.category
            .is_none_or(|category| categories.contains(&category))
            && !(self.except_caster && other == caster)
            && (self.except_spell.is_none() || self.except_spell != spell)
    }
}

/// A bonus that grows with missing health (ADR 0103): `percent` for every
/// full `every_percent` of health missing, `max_percent` at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingHealth {
    pub every_percent: u32,
    pub percent: u32,
    pub max_percent: u32,
}

impl MissingHealth {
    pub(super) fn from_data(data: MissingHealthData) -> Self {
        Self {
            every_percent: data.every_percent,
            percent: data.percent,
            max_percent: data.max_percent,
        }
    }

    /// The bonus at `health` of `max_health`, in percent: whole percents of
    /// health missing (rounded down), in whole steps.
    pub fn percent(self, health: u32, max_health: u32) -> i32 {
        if max_health == 0 || self.every_percent == 0 {
            return 0;
        }
        let missing = u64::from(max_health.saturating_sub(health)) * 100 / u64::from(max_health);
        let bonus = (missing / u64::from(self.every_percent)) * u64::from(self.percent);
        bonus.min(u64::from(self.max_percent)) as i32
    }
}

/// What a shield's amount grows with (ADR 0103).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShieldScale {
    /// This percent of the caster's maximum health.
    CasterMaxHealth(u32),
    /// This percent of the target's maximum health.
    TargetMaxHealth(u32),
    /// This percent of the caster's missing health.
    CasterMissingHealth(u32),
    /// `percent_per` of the caster's maximum health for each summon the
    /// cast consumes, `max_percent` at most (summons come with slice 1.10;
    /// the count is 0 until then).
    PerSummon { percent_per: u32, max_percent: u32 },
    /// Percent of the amount of the event that fired its proc (ADR 0114).
    Trigger(u32),
}

impl ShieldScale {
    /// The amount added for a caster with `caster` (health, max health), a
    /// target with `target_max` max health and `summons` consumed.
    /// `trigger` is the amount of the event that fired its proc (0
    /// outside one).
    pub fn bonus(self, caster: (u32, u32), target_max: u32, summons: u32, trigger: u32) -> u32 {
        let percent_of =
            |value: u32, percent: u32| (u64::from(value) * u64::from(percent) / 100) as u32;
        match self {
            Self::Trigger(percent) => percent_of(trigger, percent),
            Self::CasterMaxHealth(percent) => percent_of(caster.1, percent),
            Self::TargetMaxHealth(percent) => percent_of(target_max, percent),
            Self::CasterMissingHealth(percent) => {
                percent_of(caster.1.saturating_sub(caster.0), percent)
            }
            Self::PerSummon {
                percent_per,
                max_percent,
            } => percent_of(
                caster.1,
                percent_per.saturating_mul(summons).min(max_percent),
            ),
        }
    }
}

/// Effects a shield fires on `to` when it is depleted or removed (ADR 0103).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShieldTrigger {
    pub to: Recipient,
    pub effects: Vec<SpellEffect>,
}
