use crate::TICKS_PER_SECOND;
use crate::classes::{Class, Resource};
pub use crate::formulas::{BASE_GCD_MS, calculate_gcd_ticks};

/// Default arena fighter class and resource used by the shared arena kit.
pub const ARENA_CLASS: Class = Class::PlagueDoctor;
pub const ARENA_RESOURCE: Resource = Resource::Mana;
pub const MAX_RESOURCE: u16 = 100;
/// Passive resource regeneration: +1 every 3 ticks (10/s at 30 Hz).
pub const RESOURCE_REGEN_INTERVAL: u64 = 3;
pub const RESOURCE_REGEN_AMOUNT: u16 = 1;

pub const PULSE_DAMAGE: u16 = 25;
pub const PULSE_RANGE: u16 = 6_000;
pub const PULSE_COOLDOWN_TICKS: u32 = TICKS_PER_SECOND as u32;
pub const PULSE_COST: u16 = 10;

pub const RIFT_BOLT_DAMAGE: u16 = 40;
pub const RIFT_BOLT_RANGE: u16 = 12_000;
pub const RIFT_BOLT_CAST_TICKS: u32 = (TICKS_PER_SECOND as u32 * 3) / 2;
pub const RIFT_BOLT_COOLDOWN_TICKS: u32 = 2 * TICKS_PER_SECOND as u32;
pub const RIFT_BOLT_COST: u16 = 35;

pub const QUELL_RANGE: u16 = 8_000;
pub const QUELL_COOLDOWN_TICKS: u32 = 6 * TICKS_PER_SECOND as u32;
pub const QUELL_COST: u16 = 15;
pub const INTERRUPT_LOCKOUT_TICKS: u32 = 2 * TICKS_PER_SECOND as u32;

pub const MEND_HEAL: u16 = 30;
pub const MEND_RANGE: u16 = 12_000;
pub const MEND_CAST_TICKS: u32 = (TICKS_PER_SECOND as u32 * 3) / 2;
pub const MEND_COOLDOWN_TICKS: u32 = 3 * TICKS_PER_SECOND as u32;
pub const MEND_COST: u16 = 40;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpellId {
    /// Instant ranged burst; backwards-compatible with the original Pulse attack.
    Pulse = 0,
    /// Stationary 1.5 s cast dealing heavy ranged damage.
    RiftBolt = 1,
    /// Off-GCD instant interrupt that locks out casting on a successful interrupt.
    Quell = 2,
    /// Stationary 1.5 s friendly/self heal.
    Mend = 3,
    // Test spells for the Effects system (ADR 0064): one per kind of effect.
    /// Instant melee weapon blow (Physical), so disarms have something to stop.
    HaftStrike = 4,
    /// Damage over time (Poison): a debuff.
    Blight = 5,
    /// Healing over time on a friend or oneself: a buff.
    Wellspring = 6,
    /// Stun: a debuff.
    Clout = 7,
    /// Incapacitate (any damage breaks it): a debuff, 1.5 s cast.
    Slumber = 8,
    /// Fear (the target runs from the caster): a debuff, 1.5 s cast.
    Dread = 9,
    /// Silence (no spells, weapon blows still allowed): a debuff.
    Hush = 10,
    /// Root (no walking): a debuff.
    Thornbind = 11,
    /// Disarm (no weapon blows): a debuff.
    Wrench = 12,
    /// Movement slowed by half: a debuff.
    Hobble = 13,
    /// Movement quickened: a buff on oneself.
    Quicken = 14,
    /// Damage done raised: a buff on oneself (a modifier).
    Fervor = 15,
    /// Damage taken raised: a debuff (a modifier).
    MarkOfRuin = 16,
    /// Damage taken lowered: a buff on a friend or oneself (a modifier).
    Bulwark = 17,
}

impl SpellId {
    pub const COUNT: usize = 18;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Pulse,
        Self::RiftBolt,
        Self::Quell,
        Self::Mend,
        Self::HaftStrike,
        Self::Blight,
        Self::Wellspring,
        Self::Clout,
        Self::Slumber,
        Self::Dread,
        Self::Hush,
        Self::Thornbind,
        Self::Wrench,
        Self::Hobble,
        Self::Quicken,
        Self::Fervor,
        Self::MarkOfRuin,
        Self::Bulwark,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        if index < Self::COUNT {
            Some(Self::ALL[index])
        } else {
            None
        }
    }

    /// Canonical rule definition for this spell in the shared arena kit.
    pub fn definition(self) -> Spell {
        match self {
            Self::Pulse => Spell {
                id: Self::Pulse,
                name: "Pulse",
                class: ARENA_CLASS,
                spell_type: SpellType::Active,
                target: SpellTarget::Enemy,
                resource_costs: vec![ResourceAmount {
                    resource: ARENA_RESOURCE,
                    amount: PULSE_COST,
                }],
                health_cost: 0,
                cast_ticks: 0,
                cooldown_ticks: PULSE_COOLDOWN_TICKS,
                gcd: GcdType::Normal,
                range: PULSE_RANGE,
                area_radius: 0,
                conditions: Vec::new(),
                can_cast_while_moving: true,
                effects: vec![SpellEffect::Damage {
                    amount: PULSE_DAMAGE,
                    categories: vec![DamageCategory::Shadow],
                }],
            },
            Self::RiftBolt => Spell {
                id: Self::RiftBolt,
                name: "Rift Bolt",
                class: ARENA_CLASS,
                spell_type: SpellType::Active,
                target: SpellTarget::Enemy,
                resource_costs: vec![ResourceAmount {
                    resource: ARENA_RESOURCE,
                    amount: RIFT_BOLT_COST,
                }],
                health_cost: 0,
                cast_ticks: RIFT_BOLT_CAST_TICKS,
                cooldown_ticks: RIFT_BOLT_COOLDOWN_TICKS,
                gcd: GcdType::Normal,
                range: RIFT_BOLT_RANGE,
                area_radius: 0,
                conditions: Vec::new(),
                can_cast_while_moving: false,
                effects: vec![SpellEffect::Damage {
                    amount: RIFT_BOLT_DAMAGE,
                    categories: vec![DamageCategory::Shadow],
                }],
            },
            Self::Quell => Spell {
                id: Self::Quell,
                name: "Quell",
                class: ARENA_CLASS,
                spell_type: SpellType::Active,
                target: SpellTarget::Enemy,
                resource_costs: vec![ResourceAmount {
                    resource: ARENA_RESOURCE,
                    amount: QUELL_COST,
                }],
                health_cost: 0,
                cast_ticks: 0,
                cooldown_ticks: QUELL_COOLDOWN_TICKS,
                gcd: GcdType::OffGcd,
                range: QUELL_RANGE,
                area_radius: 0,
                conditions: Vec::new(),
                can_cast_while_moving: true,
                effects: vec![SpellEffect::Interrupt {
                    lockout_ticks: INTERRUPT_LOCKOUT_TICKS,
                }],
            },
            Self::Mend => Spell {
                id: Self::Mend,
                name: "Mend",
                class: ARENA_CLASS,
                spell_type: SpellType::Active,
                target: SpellTarget::Friendly,
                resource_costs: vec![ResourceAmount {
                    resource: ARENA_RESOURCE,
                    amount: MEND_COST,
                }],
                health_cost: 0,
                cast_ticks: MEND_CAST_TICKS,
                cooldown_ticks: MEND_COOLDOWN_TICKS,
                gcd: GcdType::Normal,
                range: MEND_RANGE,
                area_radius: 0,
                conditions: Vec::new(),
                can_cast_while_moving: false,
                effects: vec![SpellEffect::Heal { amount: MEND_HEAL }],
            },
            Self::HaftStrike => test_spell(
                self,
                "Haft Strike",
                SpellTarget::Enemy,
                (5, 0, 0, 5_000),
                vec![SpellEffect::Damage {
                    amount: 12,
                    categories: vec![DamageCategory::Physical],
                }],
            ),
            Self::Blight => test_spell(
                self,
                "Blight",
                SpellTarget::Enemy,
                (15, 0, 0, 12_000),
                vec![SpellEffect::DamageOverTime {
                    total_damage: 30,
                    duration_ticks: seconds(6),
                    tick_interval_ticks: seconds(1),
                    categories: vec![DamageCategory::Poison],
                }],
            ),
            Self::Wellspring => test_spell(
                self,
                "Wellspring",
                SpellTarget::Friendly,
                (20, 0, 0, 12_000),
                vec![SpellEffect::HealOverTime {
                    total_heal: 30,
                    duration_ticks: seconds(6),
                    tick_interval_ticks: seconds(1),
                }],
            ),
            Self::Clout => test_spell(
                self,
                "Clout",
                SpellTarget::Enemy,
                (15, 0, seconds(10), 6_000),
                vec![control(Control::Stun, seconds(2))],
            ),
            Self::Slumber => test_spell(
                self,
                "Slumber",
                SpellTarget::Enemy,
                (20, seconds(3) / 2, seconds(12), 12_000),
                vec![control(Control::Incapacitate, seconds(6))],
            ),
            Self::Dread => test_spell(
                self,
                "Dread",
                SpellTarget::Enemy,
                (20, seconds(3) / 2, seconds(12), 12_000),
                vec![control(Control::Fear, seconds(4))],
            ),
            Self::Hush => test_spell(
                self,
                "Hush",
                SpellTarget::Enemy,
                (15, 0, seconds(12), 12_000),
                vec![control(Control::Silence, seconds(3))],
            ),
            Self::Thornbind => test_spell(
                self,
                "Thornbind",
                SpellTarget::Enemy,
                (10, 0, seconds(8), 12_000),
                vec![control(Control::Root, seconds(4))],
            ),
            Self::Wrench => test_spell(
                self,
                "Wrench",
                SpellTarget::Enemy,
                (10, 0, seconds(15), 6_000),
                vec![control(Control::Disarm, seconds(5))],
            ),
            Self::Hobble => test_spell(
                self,
                "Hobble",
                SpellTarget::Enemy,
                (10, 0, 0, 12_000),
                vec![SpellEffect::MovementSpeed {
                    percentage: -50,
                    duration_ticks: seconds(6),
                }],
            ),
            Self::Quicken => test_spell(
                self,
                "Quicken",
                SpellTarget::SelfTarget,
                (10, 0, seconds(12), 0),
                vec![SpellEffect::MovementSpeed {
                    percentage: 40,
                    duration_ticks: seconds(6),
                }],
            ),
            Self::Fervor => test_spell(
                self,
                "Fervor",
                SpellTarget::SelfTarget,
                (10, 0, seconds(20), 0),
                vec![SpellEffect::DamageDone {
                    percentage: 25,
                    duration_ticks: seconds(10),
                }],
            ),
            Self::MarkOfRuin => test_spell(
                self,
                "Mark of Ruin",
                SpellTarget::Enemy,
                (10, 0, seconds(10), 12_000),
                vec![SpellEffect::DamageTaken {
                    percentage: 20,
                    duration_ticks: seconds(8),
                }],
            ),
            Self::Bulwark => test_spell(
                self,
                "Bulwark",
                SpellTarget::Friendly,
                (15, 0, seconds(20), 12_000),
                vec![SpellEffect::DamageTaken {
                    percentage: -30,
                    duration_ticks: seconds(6),
                }],
            ),
        }
    }

    /// Whether this spell is a weapon blow (it deals Physical damage):
    /// disarms stop weapon blows, silences stop every other spell.
    pub fn uses_weapon(self) -> bool {
        // Read from a table built once, so crowd control checks never
        // allocate a definition.
        static WEAPON: std::sync::OnceLock<[bool; SpellId::COUNT]> = std::sync::OnceLock::new();
        WEAPON.get_or_init(|| Self::ALL.map(|spell| spell.definition().uses_weapon()))[self.index()]
    }
}

const fn seconds(seconds: u32) -> u32 {
    seconds * TICKS_PER_SECOND as u32
}

const fn control(control: Control, duration_ticks: u32) -> SpellEffect {
    SpellEffect::CrowdControl {
        control,
        duration_ticks,
    }
}

/// A test spell of the shared kit (ADR 0064): `(cost, cast_ticks,
/// cooldown_ticks, range)`, on the normal GCD, cast standing still when it
/// has a cast time.
fn test_spell(
    id: SpellId,
    name: &'static str,
    target: SpellTarget,
    (cost, cast_ticks, cooldown_ticks, range): (u16, u32, u32, u16),
    effects: Vec<SpellEffect>,
) -> Spell {
    Spell {
        target,
        resource_costs: vec![ResourceAmount {
            resource: ARENA_RESOURCE,
            amount: cost,
        }],
        cast_ticks,
        cooldown_ticks,
        range,
        can_cast_while_moving: cast_ticks == 0,
        effects,
        ..Spell::active(id, name, ARENA_CLASS)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SummonId {
    // Add summon IDs here when creating summons.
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
    SelfTarget,
    NoTarget, // Used by passives.
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GcdType {
    Normal,
    OffGcd,
    Custom(u32), // Duration in ticks.
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpellCondition {
    TargetHasEffect(SpellId),
    TargetDoesNotHaveEffect(SpellId),
    CasterHasEffect(SpellId),

    TargetHealthAbove(u8),
    TargetHealthBelow(u8),

    TargetIsStunned,

    // At least one condition must be true.
    Any(Vec<SpellCondition>),

    // Every condition must be true.
    All(Vec<SpellCondition>),
}

// Damage may belong to multiple categories.
// Damage from owned summons should include Pet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DamageCategory {
    Physical,
    Shadow,
    Poison,
    Blood,
    Nature,
    Pet,
}

/// Crowd control (ADR 0064). Stun, incapacitate and fear take control of
/// the unit away: no walking, turning, jumping or casting (a feared unit
/// runs from whoever frightened it, and any damage breaks an incapacitate).
/// Silence stops spells but not weapon blows, root stops walking only, and
/// disarm stops weapon blows only.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceAmount {
    pub resource: Resource,
    pub amount: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpellEffect {
    Damage {
        amount: u16,
        categories: Vec<DamageCategory>,
    },

    Heal {
        amount: u16,
    },

    DamageOverTime {
        total_damage: u16,
        duration_ticks: u32,
        tick_interval_ticks: u32,
        categories: Vec<DamageCategory>,
    },

    /// Pulses `total_heal / (duration_ticks / tick_interval_ticks)` healing
    /// every `tick_interval_ticks` (a buff).
    HealOverTime {
        total_heal: u16,
        duration_ticks: u32,
        tick_interval_ticks: u32,
    },

    /// Crowd control for `duration_ticks` (a debuff).
    CrowdControl {
        control: Control,
        duration_ticks: u32,
    },

    /// Movement speed changed by `percentage` (negative slows: a debuff;
    /// positive quickens: a buff).
    MovementSpeed {
        percentage: i16,
        duration_ticks: u32,
    },

    /// Damage this unit deals changed by `percentage` (a modifier; raised
    /// is a buff, lowered a debuff).
    DamageDone {
        percentage: i16,
        duration_ticks: u32,
    },

    /// Damage this unit takes changed by `percentage` (a modifier; raised
    /// is a debuff, lowered a buff).
    DamageTaken {
        percentage: i16,
        duration_ticks: u32,
    },

    Summon {
        summon: SummonId,
        count: u8,
        duration_ticks: u32,
    },

    GainResource {
        resource: Resource,
        amount: u16,
    },

    ReduceResource {
        resource: Resource,
        amount: u16,
    },

    Interrupt {
        lockout_ticks: u32,
    },

    // Applies effects only when a condition is true.
    Conditional {
        condition: SpellCondition,
        effects: Vec<SpellEffect>,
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

    RemoveTargetHealthRestriction {
        spell: SpellId,
    },

    IncreaseSummonCount {
        spell: SpellId,
        amount: u8,
    },

    ChanceToReplaceSummon {
        spell: SpellId,
        original: SummonId,
        replacement: SummonId,
        chance_percentage: u8,
    },

    AddDamageOverTime {
        spell: SpellId,
        percentage: u16,
        duration_ticks: Option<u32>,
        tick_interval_ticks: u32,
    },

    BecomeAoE {
        spell: SpellId,
        radius: u16,
    },

    AllowCastingWhileMoving {
        spell: SpellId,
    },

    // Hidden passives can modify a class's GCD.
    ModifyGcd {
        multiplier_percentage: u16,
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
            | Self::DamageTaken { duration_ticks, .. } => Some(*duration_ticks),
            _ => None,
        }
    }

    /// Whether the aura this effect leaves is a buff or a debuff (`None`
    /// for an effect without an aura).
    pub const fn polarity(&self) -> Option<Polarity> {
        Some(match self {
            Self::DamageOverTime { .. } | Self::CrowdControl { .. } => Polarity::Debuff,
            Self::HealOverTime { .. } => Polarity::Buff,
            Self::MovementSpeed { percentage, .. } | Self::DamageDone { percentage, .. } => {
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
            Self::DamageDone { .. } | Self::DamageTaken { .. } => EffectKind::Modifier,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spell {
    pub id: SpellId,
    pub name: &'static str,
    pub class: Class,
    pub spell_type: SpellType,
    pub target: SpellTarget,

    pub resource_costs: Vec<ResourceAmount>,
    pub health_cost: u16,

    pub cast_ticks: u32,
    pub cooldown_ticks: u32,

    // Separate from the spell's personal cooldown.
    pub gcd: GcdType,

    pub range: u16,
    pub area_radius: u16, // Zero means single target.

    // All conditions must pass unless Any is used.
    pub conditions: Vec<SpellCondition>,

    pub can_cast_while_moving: bool,
    pub effects: Vec<SpellEffect>,
}

impl Spell {
    /// Whether this is a weapon blow: it deals Physical damage.
    pub fn uses_weapon(&self) -> bool {
        self.effects.iter().any(|effect| match effect {
            SpellEffect::Damage { categories, .. }
            | SpellEffect::DamageOverTime { categories, .. } => {
                categories.contains(&DamageCategory::Physical)
            }
            _ => false,
        })
    }

    pub fn active(id: SpellId, name: &'static str, class: Class) -> Self {
        Self {
            id,
            name,
            class,
            spell_type: SpellType::Active,
            target: SpellTarget::Enemy,

            resource_costs: Vec::new(),
            health_cost: 0,

            cast_ticks: 0,
            cooldown_ticks: 0,

            gcd: GcdType::Normal,

            range: 0,
            area_radius: 0,

            conditions: Vec::new(),

            can_cast_while_moving: false,
            effects: Vec::new(),
        }
    }

    pub fn passive(
        id: SpellId,
        name: &'static str,
        class: Class,
        effects: Vec<SpellEffect>,
    ) -> Self {
        Self {
            spell_type: SpellType::Passive,
            target: SpellTarget::NoTarget,
            gcd: GcdType::OffGcd,
            effects,
            ..Self::active(id, name, class)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arena_spell_ids_round_trip_and_define_valid_kit() {
        for (idx, spell_id) in SpellId::ALL.into_iter().enumerate() {
            assert_eq!(spell_id.index(), idx);
            assert_eq!(SpellId::from_index(idx), Some(spell_id));
            let def = spell_id.definition();
            assert_eq!(def.id, spell_id);
            assert_eq!(def.class, ARENA_CLASS);
            assert_eq!(def.spell_type, SpellType::Active);
            assert_eq!(def.range > 0, def.target != SpellTarget::SelfTarget);
            assert!(!def.effects.is_empty());
        }
        assert_eq!(SpellId::from_index(SpellId::COUNT), None);

        let passive = Spell::passive(
            SpellId::Pulse,
            "Haste Passive",
            ARENA_CLASS,
            vec![SpellEffect::ModifyGcd {
                multiplier_percentage: 50,
            }],
        );
        assert_eq!(passive.spell_type, SpellType::Passive);
        assert_eq!(passive.target, SpellTarget::NoTarget);
        assert_eq!(passive.gcd, GcdType::OffGcd);
    }
}
