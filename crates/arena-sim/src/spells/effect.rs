//! What a spell does: [`SpellEffect`].

use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpellEffect {
    Damage {
        amount: u32,
        categories: Vec<DamageCategory>,
        /// Count scaling of `amount`, if any (ADR 0098).
        scale: Option<AmountScale>,
    },

    Heal {
        amount: u32,
        /// Count scaling of `amount`, if any (ADR 0098).
        scale: Option<AmountScale>,
    },

    DamageOverTime {
        total_damage: u32,
        duration_ticks: u32,
        tick_interval_ticks: u32,
        categories: Vec<DamageCategory>,
    },

    /// Pulses `total_heal / (duration_ticks / tick_interval_ticks)` healing
    /// every `tick_interval_ticks` (a buff).
    HealOverTime {
        total_heal: u32,
        duration_ticks: u32,
        tick_interval_ticks: u32,
    },

    /// Crowd control for `duration_ticks` (a debuff).
    CrowdControl {
        control: Control,
        duration_ticks: u32,
        /// Timed from the end of the move the same cast starts on its
        /// bearer (data `after_move`, ADR 0106): the move's ticks are added
        /// when it starts.
        after_move: bool,
        /// How it behaves (ADR 0118).
        rules: ControlRules,
    },

    /// Lands the aura `spell`'s effect number `effect` leaves, as if
    /// `spell` had put it on (ADR 0118: Fume Flask's zone giving Toxic
    /// Dart's Sallow Fever; amended, Hollow Rend's own Gloomscar): the
    /// same aura, refreshed by either.
    ApplyAura {
        spell: SpellId,
        effect: u8,
    },

    /// Movement speed changed by `percentage` (negative slows: a debuff;
    /// positive quickens: a buff).
    MovementSpeed {
        percentage: i16,
        duration_ticks: u32,
        /// Only for steps within this half angle of straight away from its
        /// caster (ADR 0231).
        fleeing: Option<u16>,
    },

    /// Damage this unit deals changed by `percentage` (a modifier; raised
    /// is a buff, lowered a debuff), for the blows `filter` passes.
    DamageDone {
        percentage: i16,
        duration_ticks: u32,
        filter: DamageFilter,
    },

    /// One pulse of the caster's damage over time of `spell` on the target,
    /// at once (ADR 0231).
    TickAura {
        spell: SpellId,
    },

    /// A stance (ADR 0231): on until its ability is cast again.
    Stance {
        /// Whose icon is shown while it is off.
        rest: Option<SpellId>,
    },

    /// A counter that grows with play (ADR 0231): a passive's, held by the
    /// arena's level step.
    Levels {
        duration_ticks: u32,
        rules: Box<crate::levels::Levels>,
    },

    /// A mark (ADR 0231): nothing while it lasts; as its time runs out,
    /// `amount` plus `percent` of the damage its caster dealt its bearer
    /// while it lasted (the aura's own `amount` counts it), if either is
    /// set. A dispel gives its caster `on_dispel` instead.
    Mark {
        duration_ticks: u32,
        amount: u32,
        percent: u32,
        categories: Vec<DamageCategory>,
        on_dispel: Vec<SpellEffect>,
    },

    /// Damage this unit takes changed by `percentage` (a modifier; raised
    /// is a debuff, lowered a buff), for the blows `filter` passes.
    DamageTaken {
        percentage: i16,
        duration_ticks: u32,
        filter: DamageFilter,
    },

    /// Healing this unit does changed by `percentage` plus a bonus that
    /// grows with its missing health (ADR 0103; raised is a buff).
    HealingDone {
        percentage: i16,
        duration_ticks: u32,
        missing_health: Option<MissingHealth>,
    },

    /// Healing this unit receives changed by `percentage` (ADR 0103;
    /// lowered, healing reduction, is a debuff). A copy spread to another
    /// unit (slice 1.13) lasts at most `spread_max_ticks`.
    HealingTaken {
        percentage: i16,
        duration_ticks: u32,
        spread_max_ticks: Option<u32>,
    },

    /// An absorb shield (ADR 0103, a buff): `amount` plus `scale`, drained
    /// by damage before health; `on_depleted` fires when damage drains it,
    /// `on_removed` when an effect strips it; its trigger effects follow it
    /// in [`Spell::leaves`].
    Shield {
        amount: u32,
        duration_ticks: u32,
        scale: Option<ShieldScale>,
        /// `Add` tops the caster's shield up; `Replace` starts it over.
        stack: crate::data::ShieldStack,
        /// The most it holds, in percent of the bearer's maximum health.
        max_percent: Option<u32>,
        on_depleted: Option<ShieldTrigger>,
        on_removed: Option<ShieldTrigger>,
    },

    /// Takes harmful auras off a friend by `rule` (ADR 0105), firing
    /// `on_each` once per aura taken; with a transfer, moves them onto the
    /// caster. Its trigger effects follow it in [`Spell::leaves`].
    Cleanse {
        rule: crate::dispel::CleanseRule,
        on_each: Vec<ShieldTrigger>,
    },

    /// Takes buffs off an enemy by `rule` (ADR 0105: absorb shields, heals
    /// over time, other buffs, in its priority), firing `on_each` once per
    /// aura taken. Its trigger effects follow it in [`Spell::leaves`].
    Purge {
        rule: crate::dispel::PurgeRule,
        on_each: Vec<ShieldTrigger>,
    },

    /// Breaks every absorb shield on an enemy, whatever its dispel type
    /// (not a dispel; harmful immunity refuses it, ADR 0104/0105). A broken
    /// shield fires its `on_removed`.
    BreakShields,

    /// Starts the caster's auras of `spell` on the target over at their
    /// full duration (ADR 0103).
    RefreshAura {
        spell: SpellId,
    },

    /// Takes the caster's auras of `spell` off the target and deals the
    /// damage their pulses had left at once, at `percent` of it (ADR 0116,
    /// M61); nothing without them.
    ConsumeAura {
        spell: SpellId,
        percent: u32,
    },

    /// Raises `count` of `summon` (ADR 0110) where `at` says, each paid
    /// for with `cost` (one not paid for does not rise); with an area, at
    /// least `min_total` in all when it picks anyone.
    Summon {
        summon: SummonId,
        count: u32,
        at: crate::data::SummonAt,
        cost: Option<ResourceAmount>,
        min_total: u32,
    },

    /// Orders the caster's `summon`s (ADR 0110): attack or guard the
    /// target for `duration_ticks`, swinging `swing_percent` faster, at
    /// most `max` of them (every one without).
    CommandSummons {
        summon: SummonId,
        order: crate::data::OrderKind,
        /// 0: until another order replaces it (a companion's, ADR 0111).
        duration_ticks: u32,
        swing_percent: u32,
        max: Option<u32>,
        /// Only units within this of the target take it (ADR 0111).
        within_mm: Option<u32>,
        /// A `Guard` order's mark on the guarded ally: an aura for
        /// `duration_ticks`; the order ends once it goes.
        mark: bool,
    },

    GainResource {
        resource: Resource,
        amount: u32,
    },

    /// The bearer's gains of `resource` change by `gain_percent`, its
    /// regeneration by `regen_percent`, and with `pause_decay` it does not
    /// decay, while the aura lasts (ADR 0108, a buff).
    ResourceRates {
        rates: crate::resources::Rates,
        duration_ticks: u32,
    },

    ReduceResource {
        resource: Resource,
        amount: u32,
    },

    Interrupt {
        lockout_ticks: u32,
    },

    /// An immunity for `duration_ticks` (ADR 0104, a buff).
    Immunity {
        duration_ticks: u32,
        immunity: crate::auras::Immunity,
    },

    /// A parry stance for `duration_ticks` (ADR 0104, a buff): enemy weapon
    /// blows from within `half_angle` of the bearer's facing deal nothing.
    Parry {
        duration_ticks: u32,
        half_angle: u16,
    },

    /// Stealth (ADR 0112, a buff on the caster): `duration_ticks` drawn out
    /// of combat, `combat_ticks` in combat, and its rules.
    Stealth {
        duration_ticks: u32,
        combat_ticks: u32,
        rules: crate::stealth::Stealth,
    },

    /// A link (ADR 0113): a buff from the caster on the target for
    /// `duration_ticks` (the longest round when it lasts until broken).
    Link {
        duration_ticks: u32,
        rules: crate::links::Link,
    },

    /// The caster and its target swap health (ADR 0113).
    SwapHealth {
        mode: crate::data::SwapMode,
    },

    /// Removes the target's crowd control of `controls` and, with `slows`,
    /// its slows (ADR 0104).
    RemoveControls {
        controls: Vec<Control>,
        slows: bool,
    },

    /// Removes the target's damage over time, all or only `category`'s
    /// (ADR 0104).
    RemovePeriodicDamage {
        category: Option<DamageCategory>,
    },

    /// Pushes the unit away (ADR 0106): a timed move of `distance_mm`.
    Knockback {
        distance_mm: u32,
        from: crate::forced::KnockFrom,
        pace: crate::forced::Pace,
    },

    /// Draws the unit toward the caster, a point in front of it or the
    /// area's centre (ADR 0106), at most `distance_mm`, `stop_mm` short.
    Pull {
        to: crate::forced::PullTo,
        distance_mm: u32,
        stop_mm: u32,
        pace: crate::forced::Pace,
    },

    /// Moves the caster (ADR 0106): a charge, leap or dash (`kind`), a
    /// timed move toward `goal`.
    SelfMove {
        kind: crate::arena::Displacement,
        goal: crate::forced::SelfGoal,
        pace: crate::forced::Pace,
        untargetable: bool,
        blocked_by_root: bool,
        /// The caster's companion moves instead (ADR 0111: the ability's
        /// `relay` unit), from where it stands.
        companion: bool,
    },

    /// Teleports the caster at once (ADR 0106), onto the floor there.
    Teleport {
        to: crate::forced::TeleportTo,
        distance_mm: u32,
        offset_mm: u32,
        blocked_by_root: bool,
    },

    /// Teleports the target at once to `offset_mm` in front of the caster
    /// (ADR 0106), or to the anchor its spell finds (ADR 0117).
    TeleportTarget {
        offset_mm: u32,
        to: crate::forced::TargetTo,
    },

    /// Opens one of the caster's anchors of `kind` (ADR 0117) at the
    /// cast's point, the caster or the target, once per cast.
    OpenAnchor {
        kind: crate::anchors::AnchorKind,
        at: crate::anchors::AnchorAt,
    },

    /// Raises a wall across the caster's aim at the cast's point (ADR
    /// 0232), once per cast.
    RaiseWall(crate::walls::WallRule),

    /// The caster and its target (or with `companion`, its companion:
    /// the ability's `relay` unit, ADR 0111) swap places (ADR 0106).
    Swap {
        blocked_by_root: bool,
        companion: bool,
    },

    /// `effects` when `condition` holds as the spell resolves, else
    /// `otherwise` (ADR 0098). Branches hold no `Conditional`.
    Conditional {
        condition: SpellCondition,
        effects: Vec<SpellEffect>,
        otherwise: Vec<SpellEffect>,
    },

    // Passive spell modifications.
    IncreaseSpellDamage {
        spell: SpellId,
        percentage: u16,
    },

    IncreaseCategoryDamage {
        category: DamageCategory,
        percentage: u16,
    },

    AllowCastingWhileMoving {
        spell: SpellId,
    },

    // Hidden passives can modify a class's GCD.
    ModifyGcd {
        multiplier_percentage: u16,
    },

    /// A passive change to healing done (ADR 0103), with `companion_down`
    /// only while the fighter's companion waits to regrow (ADR 0114).
    IncreaseHealingDone {
        percentage: i16,
        missing_health: Option<MissingHealth>,
        companion_down: bool,
    },

    /// An event trigger (ADR 0114, M55): an aura for `duration_ticks`, or
    /// with 0 a passive ability's always-on proc. Its effects follow it
    /// among its spell's leaves.
    Proc {
        duration_ticks: u32,
        rule: Box<crate::procs::ProcRule>,
    },
    /// A buff changing its bearer's abilities (ADR 0114, M56–M58).
    ModifyAbilities {
        duration_ticks: u32,
        modify: crate::procs::Modify,
    },
    /// Shortens (`by_ticks`) or ends (`reset`) cooldowns of `spells` of the
    /// unit it reaches (ADR 0114, M58).
    ReduceCooldown {
        spells: Vec<SpellId>,
        by_ticks: u32,
        reset: bool,
    },
}

impl SpellEffect {
    /// How long the aura this effect leaves lasts, or `None` for an effect
    /// that resolves at once (or a passive).
    pub const fn aura_duration(&self) -> Option<u32> {
        match self {
            Self::DamageOverTime { duration_ticks, .. }
            | Self::HealOverTime { duration_ticks, .. }
            | Self::CrowdControl { duration_ticks, .. }
            | Self::MovementSpeed { duration_ticks, .. }
            | Self::DamageDone { duration_ticks, .. }
            | Self::DamageTaken { duration_ticks, .. }
            | Self::HealingDone { duration_ticks, .. }
            | Self::HealingTaken { duration_ticks, .. }
            | Self::Shield { duration_ticks, .. }
            | Self::Immunity { duration_ticks, .. }
            | Self::Parry { duration_ticks, .. }
            | Self::Stealth { duration_ticks, .. }
            | Self::Link { duration_ticks, .. }
            | Self::ResourceRates { duration_ticks, .. }
            | Self::ModifyAbilities { duration_ticks, .. }
            | Self::Mark { duration_ticks, .. }
            | Self::Levels { duration_ticks, .. }
            | Self::CommandSummons {
                duration_ticks,
                mark: true,
                ..
            } => Some(*duration_ticks),
            Self::Stance { .. } => Some(crate::links::UNTIL_BROKEN_TICKS),
            // A passive ability's proc leaves no aura (ADR 0114).
            Self::Proc { duration_ticks, .. } if *duration_ticks > 0 => Some(*duration_ticks),
            _ => None,
        }
    }

    /// Whether a renewal extends the aura this effect leaves: never crowd
    /// control (it would dodge diminishing returns), a shield, or a rule
    /// that counts its own time.
    pub const fn renews(&self) -> bool {
        matches!(
            self,
            Self::DamageOverTime { .. }
                | Self::HealOverTime { .. }
                | Self::MovementSpeed { .. }
                | Self::DamageDone { .. }
                | Self::DamageTaken { .. }
                | Self::HealingDone { .. }
                | Self::HealingTaken { .. }
        )
    }

    /// Whether this effect moves its caster (ADR 0106): it acts once per
    /// cast, never per unit an area picks.
    pub const fn moves_caster(&self) -> bool {
        matches!(
            self,
            Self::SelfMove { .. } | Self::Teleport { .. } | Self::Swap { .. }
        )
    }

    /// This effect, then, for a shield, its trigger effects (`on_depleted`
    /// before `on_removed`): its place among a spell's leaves (ADR 0103).
    pub fn with_triggers(&self) -> Vec<&SpellEffect> {
        match self {
            Self::Shield {
                on_depleted,
                on_removed,
                ..
            } => std::iter::once(self)
                .chain(
                    on_depleted
                        .iter()
                        .chain(on_removed)
                        .flat_map(|trigger| &trigger.effects),
                )
                .collect(),
            // A dispel's per-removal effects follow it (ADR 0105).
            Self::Cleanse { on_each, .. } | Self::Purge { on_each, .. } => std::iter::once(self)
                .chain(on_each.iter().flat_map(|trigger| &trigger.effects))
                .collect(),
            // A proc's effects follow it (ADR 0114).
            Self::Proc { rule, .. } => std::iter::once(self).chain(&rule.effects).collect(),
            other => vec![other],
        }
    }

    /// Whether the aura this effect leaves is a buff or a debuff (`None`
    /// for an effect without an aura).
    pub const fn polarity(&self) -> Option<Polarity> {
        Some(match self {
            Self::DamageOverTime { .. } | Self::CrowdControl { .. } | Self::Mark { .. } => {
                Polarity::Debuff
            }
            Self::HealOverTime { .. }
            | Self::Shield { .. }
            | Self::Immunity { .. }
            | Self::Parry { .. }
            | Self::Stealth { .. }
            | Self::Link { .. }
            | Self::ResourceRates { .. }
            | Self::Proc { .. }
            | Self::ModifyAbilities { .. }
            | Self::Stance { .. }
            | Self::Levels { .. }
            | Self::CommandSummons { mark: true, .. } => Polarity::Buff,
            Self::MovementSpeed { percentage, .. }
            | Self::DamageDone { percentage, .. }
            | Self::HealingDone { percentage, .. }
            | Self::HealingTaken { percentage, .. } => {
                if *percentage >= 0 {
                    Polarity::Buff
                } else {
                    Polarity::Debuff
                }
            }
            Self::DamageTaken { percentage, .. } => {
                if *percentage > 0 {
                    Polarity::Debuff
                } else {
                    Polarity::Buff
                }
            }
            _ => return None,
        })
    }

    /// The kind of effect this is, for the ones the arena resolves.
    pub const fn kind(&self) -> Option<EffectKind> {
        Some(match self {
            Self::Damage { .. } => EffectKind::Damage,
            Self::DamageOverTime { .. } => EffectKind::DamageOverTime,
            Self::Heal { .. } => EffectKind::Heal,
            Self::HealOverTime { .. } => EffectKind::HealOverTime,
            Self::CrowdControl { control, .. } => EffectKind::CrowdControl(*control),
            Self::MovementSpeed { .. } => EffectKind::Movement,
            Self::DamageDone { .. }
            | Self::DamageTaken { .. }
            | Self::HealingDone { .. }
            | Self::HealingTaken { .. } => EffectKind::Modifier,
            Self::Shield { .. } => EffectKind::Shield,
            Self::Immunity { .. } | Self::Parry { .. } => EffectKind::Immunity,
            Self::ResourceRates { .. }
            | Self::Stealth { .. }
            | Self::Link { .. }
            | Self::Proc { .. }
            | Self::ModifyAbilities { .. }
            | Self::Stance { .. }
            | Self::Levels { .. }
            | Self::Mark { .. } => EffectKind::Modifier,
            _ => return None,
        })
    }
}

/// The effects [`Spell::friendly_only`] judges among `effects`: each in
/// order, a conditional's branches in its place, a dispel's per-removal
/// triggers after it; a shield or a proc itself but not its triggers,
/// which answer blows and events of the round.
pub(super) fn judged_effects<'a>(effects: &'a [SpellEffect], out: &mut Vec<&'a SpellEffect>) {
    for effect in effects {
        match effect {
            SpellEffect::Conditional {
                effects, otherwise, ..
            } => {
                judged_effects(effects, out);
                judged_effects(otherwise, out);
            }
            SpellEffect::Proc { .. } | SpellEffect::Shield { .. } => out.push(effect),
            other => out.extend(other.with_triggers()),
        }
    }
}

/// Whether `effect` harms the unit it lands on (ADR 0119): damage, damage
/// over time, crowd control, an interrupt, a purge or a shield break, a
/// resource drain, a knockback or a pull, or a debuff (not counted when
/// `self_only`: it lands on the caster alone).
pub(super) const fn harms(effect: &SpellEffect, self_only: bool) -> bool {
    match effect {
        SpellEffect::Damage { .. }
        | SpellEffect::DamageOverTime { .. }
        | SpellEffect::TickAura { .. }
        | SpellEffect::CrowdControl { .. }
        | SpellEffect::Interrupt { .. }
        | SpellEffect::Purge { .. }
        | SpellEffect::BreakShields
        | SpellEffect::ReduceResource { .. }
        | SpellEffect::Knockback { .. }
        | SpellEffect::Pull { .. }
        // A wall stands in everyone's way (ADR 0232).
        | SpellEffect::RaiseWall(_) => true,
        other => !self_only && matches!(other.polarity(), Some(Polarity::Debuff)),
    }
}
