//! Spells: the rules' view of the abilities in the combat data files
//! (`assets/data`, ADR 0092). Every number comes from the data; this module
//! turns it into ticks and the [`Spell`] shape the rules resolve.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::area::{Area, Centre, Shape, half_angle_from_degrees};
use crate::classes::{Class, Resource};
use crate::data::{
    self, AreaData, CombatData, ConditionData, EffectData, Gcd, PassiveEffectData, ScaleData,
    ShapeData, TargetType,
};
pub use crate::formulas::calculate_gcd_ticks;

/// Most resources one class may define, and so one fighter may hold
/// (ADR 0094). Validation enforces it; the wire bounds its lists by it.
pub const MAX_RESOURCES: usize = 4;

/// Every spell and every class's kit, resolved from the combat data once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArenaKit {
    /// Every spell, in [`SpellId`] order.
    pub spells: Vec<Spell>,
    /// Every spell's id, in order (`0..spells.len()`).
    pub ids: Vec<SpellId>,
    /// The spell the attack input casts ([`ATTACK_SPELL`]), looked up once.
    pub attack: SpellId,
    /// One per class, in [`Class::ALL`] order ([`Self::class`]).
    pub classes: Vec<ClassKit>,
}

/// One class's numbers and kit (ADR 0095), resolved from its class file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassKit {
    pub class: Class,
    /// Whether a seat may play it; a class the data lacks is not playable
    /// and has no health, resources or spells.
    pub playable: bool,
    /// Health of a fighter of the class.
    pub max_health: u32,
    /// The class's resources in data order: a fighter's
    /// [`crate::arena::Resources`] hold one value per entry, in this order.
    pub resources: Vec<ResourceKit>,
    /// The spells a fighter of the class may cast, in kit order.
    pub spells: Vec<SpellId>,
    /// Its passive modifiers (ADR 0098), the included classes' first.
    pub passives: Passives,
    /// Its weapon swings (ADR 0099), or `None` for a class without a
    /// weapon (casters, healers, and classes the data lacks).
    pub auto_attack: Option<crate::auto_attacks::AutoAttack>,
}

/// A class's passive modifiers (ADR 0098), resolved from its `passives`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Passives {
    /// Every modifier, as [`SpellEffect`] passive variants
    /// (`IncreaseSpellDamage`, `IncreaseCategoryDamage`,
    /// `AllowCastingWhileMoving`, `ModifyGcd`), in data order.
    pub effects: Vec<SpellEffect>,
}
impl Passives {
    /// Percent added to `spell`'s damage of `categories` (its own bonus
    /// plus each category's; 0 without passives). In a match it joins the
    /// caster's damage-done auras, the total clamped to `modifier_limits`
    /// ([`crate::auras::Auras::damage_done_percent_plus`]).
    pub fn damage_bonus_percent(&self, spell: SpellId, categories: &[DamageCategory]) -> i32 {
        self.effects
            .iter()
            .map(|effect| match effect {
                SpellEffect::IncreaseSpellDamage {
                    spell: of,
                    percentage,
                } if *of == spell => i32::from(*percentage),
                SpellEffect::IncreaseCategoryDamage {
                    category,
                    percentage,
                } if categories.contains(category) => i32::from(*percentage),
                _ => 0,
            })
            .fold(0, i32::saturating_add)
    }

    /// `amount` of `spell`'s damage of `categories` after the passives alone
    /// (no auras), the bonus clamped to `modifier_limits`.
    pub fn damage(&self, spell: SpellId, categories: &[DamageCategory], amount: u32) -> u32 {
        crate::auras::modified_damage(
            amount,
            crate::auras::clamp_damage_percent(self.damage_bonus_percent(spell, categories)),
            0,
        )
    }

    /// Whether a passive lets `spell` be cast while moving.
    pub fn casts_while_moving(&self, spell: SpellId) -> bool {
        self.effects.iter().any(
            |effect| matches!(effect, SpellEffect::AllowCastingWhileMoving { spell: of } if *of == spell),
        )
    }

    /// The global cooldown in percent of normal (100 without a passive).
    pub fn gcd_percent(&self) -> u32 {
        self.effects
            .iter()
            .find_map(|effect| match effect {
                SpellEffect::ModifyGcd {
                    multiplier_percentage,
                } => Some(u32::from(*multiplier_percentage)),
                _ => None,
            })
            .unwrap_or(100)
    }
}

/// One of a class's resources, in the rules' units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceKit {
    pub resource: Resource,
    /// Most of it a fighter holds.
    pub max: u32,
    /// What a fresh fighter starts with.
    pub start: u32,
    /// Passive regeneration, if any.
    pub regen: Option<Regen>,
    /// Passive decay towards 0, if any.
    pub decay: Option<Regen>,
    /// Gained with each weapon swing that lands (its `OnSwing` gains,
    /// summed; 0 without; ADR 0099).
    pub on_swing: u32,
}

/// Passive resource change (regeneration or decay): `amount` on every tick
/// that is a multiple of `every_ticks`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Regen {
    pub every_ticks: u64,
    pub amount: u32,
}

/// Every spell and class kit from the embedded combat data.
pub fn kit() -> &'static ArenaKit {
    static KIT: OnceLock<ArenaKit> = OnceLock::new();
    KIT.get_or_init(|| ArenaKit::from_data(CombatData::embedded()))
}

/// `class`'s kit from the embedded combat data.
pub fn class_kit(class: Class) -> &'static ClassKit {
    kit().class(class)
}

/// Most of `resource` a fighter of `class` holds (0 if the class lacks it).
pub fn max_resource(class: Class, resource: Resource) -> u32 {
    class_kit(class).resource(resource).map_or(0, |kit| kit.max)
}

impl ArenaKit {
    /// Resolves every spell and class kit from validated `data`.
    pub fn from_data(data: &'static CombatData) -> Self {
        let rate = |rate: data::Rate| Regen {
            every_ticks: u64::from(data::ticks(rate.every_ms)),
            amount: rate.amount,
        };
        let classes = Class::ALL
            .into_iter()
            .map(|class| match data.class_of(class) {
                Some(file) => ClassKit {
                    class,
                    playable: file.playable,
                    max_health: file.health_pool,
                    resources: file
                        .resources
                        .iter()
                        .map(|resource| ResourceKit {
                            resource: resource.resource(),
                            max: resource.max,
                            start: resource.start,
                            regen: resource.regen.map(rate),
                            decay: resource.decay.map(rate),
                            on_swing: resource
                                .gains
                                .iter()
                                .filter(|gain| gain.trigger == data::GainTrigger::OnSwing)
                                .fold(0, |sum, gain| sum.saturating_add(gain.amount)),
                        })
                        .collect(),
                    spells: data.kit_of(class).to_vec(),
                    passives: passives_from_data(data, file),
                    auto_attack: crate::auto_attacks::AutoAttack::from_data(&file.auto_attack),
                },
                None => ClassKit {
                    class,
                    playable: false,
                    max_health: 0,
                    resources: Vec::new(),
                    spells: Vec::new(),
                    passives: Passives::default(),
                    auto_attack: None,
                },
            })
            .collect();
        Self {
            spells: data
                .spell_ids()
                .map(|id| spell_from_data(data, id))
                .collect(),
            ids: data.spell_ids().collect(),
            attack: data
                .spell_id(ATTACK_SPELL)
                .expect("the data loader requires the attack spell"),
            classes,
        }
    }

    /// `class`'s kit.
    pub fn class(&self, class: Class) -> &ClassKit {
        &self.classes[usize::from(class.index())]
    }
}

impl ClassKit {
    /// Where `resource` sits in a fighter's resources, if the class has it.
    pub fn slot(&self, resource: Resource) -> Option<usize> {
        self.resources
            .iter()
            .position(|kit| kit.resource == resource)
    }

    /// The class's definition of `resource`, if it has it.
    pub fn resource(&self, resource: Resource) -> Option<&ResourceKit> {
        self.resources.iter().find(|kit| kit.resource == resource)
    }

    /// Whether a fighter of the class may cast `spell`.
    pub fn knows(&self, spell: SpellId) -> bool {
        self.spells.contains(&spell)
    }
}

/// A class's passives from validated data: the included classes' first,
/// then its own (ADR 0098).
fn passives_from_data(data: &'static CombatData, file: &data::ClassData) -> Passives {
    let spell = |id: &str| data.spell_id(id).expect("validated ability id");
    let effects = file
        .includes
        .iter()
        .filter_map(|id| data.class(id))
        .chain(std::iter::once(file))
        .flat_map(|class| &class.passives)
        .flat_map(|passive| &passive.effects)
        .map(|effect| match effect {
            PassiveEffectData::SpellDamage { ability, percent } => {
                SpellEffect::IncreaseSpellDamage {
                    spell: spell(ability),
                    percentage: *percent as u16,
                }
            }
            PassiveEffectData::CategoryDamage { category, percent } => {
                SpellEffect::IncreaseCategoryDamage {
                    category: *category,
                    percentage: *percent as u16,
                }
            }
            PassiveEffectData::CastWhileMoving { ability } => {
                SpellEffect::AllowCastingWhileMoving {
                    spell: spell(ability),
                }
            }
            PassiveEffectData::GlobalCooldown { percent } => SpellEffect::ModifyGcd {
                multiplier_percentage: *percent as u16,
            },
        })
        .collect();
    Passives { effects }
}

/// Builds the rules' [`SpellCondition`] from a validated condition.
fn condition_from_data(data: &'static CombatData, condition: &ConditionData) -> SpellCondition {
    let spell = |id: &str| data.spell_id(id).expect("validated ability id");
    match condition {
        ConditionData::TargetHealthAbove { percent } => {
            SpellCondition::TargetHealthAbove(*percent as u8)
        }
        ConditionData::TargetHealthBelow { percent } => {
            SpellCondition::TargetHealthBelow(*percent as u8)
        }
        ConditionData::TargetHasAura { ability, own } => SpellCondition::TargetHasAura {
            spell: spell(ability),
            own: *own,
        },
        ConditionData::TargetLacksAura { ability, own } => SpellCondition::TargetLacksAura {
            spell: spell(ability),
            own: *own,
        },
        ConditionData::CasterHasAura { ability } => SpellCondition::CasterHasAura(spell(ability)),
        ConditionData::TargetStunned => SpellCondition::TargetIsStunned,
        ConditionData::TargetLostControl => SpellCondition::TargetLostControl,
        ConditionData::Any { conditions } => SpellCondition::Any(
            conditions
                .iter()
                .map(|inner| condition_from_data(data, inner))
                .collect(),
        ),
        ConditionData::All { conditions } => SpellCondition::All(
            conditions
                .iter()
                .map(|inner| condition_from_data(data, inner))
                .collect(),
        ),
    }
}

/// Builds the rules' [`Spell`] for `id` from validated data; its class is
/// the class whose file defines it.
fn spell_from_data(data: &'static CombatData, id: SpellId) -> Spell {
    let (class, ability) = data.ability(id);
    let class = Class::from_id(&class.id).expect("validated class id");
    let resource_costs = match Resource::from_name(&ability.resource) {
        Some(resource) => vec![ResourceAmount {
            resource,
            amount: ability.resource_cost,
        }],
        None => Vec::new(),
    };
    Spell {
        target: match ability.target_type {
            TargetType::Enemy => SpellTarget::Enemy,
            TargetType::Friendly => SpellTarget::Friendly,
            TargetType::FriendlyNotSelf => SpellTarget::FriendlyNotSelf,
            TargetType::SelfTarget => SpellTarget::SelfTarget,
            TargetType::Ground => SpellTarget::Ground,
        },
        resource_costs,
        cast_ticks: data::ticks(ability.cast_time_ms),
        cooldown_ticks: data::ticks(ability.cooldown_ms),
        gcd: match ability.gcd {
            Gcd::Normal => GcdType::Normal,
            Gcd::Off => GcdType::OffGcd,
            Gcd::Custom => GcdType::Custom(data::ticks(ability.gcd_ms.unwrap_or(0))),
        },
        range: ability.range_mm as u16,
        can_cast_while_moving: ability.cast_while_moving,
        weapon: ability.weapon,
        conditions: ability
            .conditions
            .iter()
            .map(|condition| condition_from_data(data, condition))
            .collect(),
        effects: ability
            .effects
            .iter()
            .map(|effect| effect_from_data(data, effect))
            .collect(),
        area: ability.area.as_ref().map(|area| Area {
            zone: area.zone.as_ref().map(|zone| {
                let first_leaf = ability.effects.iter().flat_map(EffectData::leaves).count();
                zone_from_data(data, area, zone, first_leaf)
            }),
            ..area_from_data(data, area)
        }),
        ..Spell::active(id, &ability.name, class)
    }
}

/// The rules' [`Area`] from a validated `area` (ADR 0100).
fn area_from_data(data: &'static CombatData, area: &AreaData) -> Area {
    let shape = match area.shape {
        ShapeData::AroundCaster { radius_mm } => Shape::Circle {
            centre: Centre::Caster,
            radius: radius_mm,
        },
        ShapeData::AroundTarget { radius_mm } => Shape::Circle {
            centre: Centre::Target,
            radius: radius_mm,
        },
        ShapeData::AtPoint { radius_mm } => Shape::Circle {
            centre: Centre::Point,
            radius: radius_mm,
        },
        ShapeData::Cone {
            radius_mm,
            angle_degrees,
            aim,
        } => Shape::Cone {
            radius: radius_mm,
            half_angle: half_angle_from_degrees(angle_degrees),
            aim,
        },
        ShapeData::Line {
            length_mm,
            width_mm,
            aim,
        } => Shape::Line {
            length: length_mm,
            width: width_mm,
            aim,
        },
        ShapeData::Chain { jump_radius_mm } => Shape::Chain {
            jump_radius: jump_radius_mm,
        },
    };
    Area {
        shape,
        affects: area.affects,
        // Validation keeps it within the roster size.
        max_targets: area.max_targets as u8,
        order: area.order,
        filters: area
            .filters
            .iter()
            .map(|filter| condition_from_data(data, filter))
            .collect(),
        delay_ticks: data::ticks(area.delay_ms),
        warn_ticks: data::ticks(area.warn_ms),
        zone: None,
    }
}

/// The rules' [`crate::zones::Zone`] from a validated `zone` (ADR 0102):
/// each rule's effects numbered after the ability's own leaves
/// (`first_leaf`), as [`Spell::leaves`] lists them.
fn zone_from_data(
    data: &'static CombatData,
    area: &AreaData,
    zone: &data::ZoneData,
    first_leaf: usize,
) -> crate::zones::Zone {
    let mut leaf = first_leaf;
    crate::zones::Zone {
        duration_ticks: data::ticks(zone.duration_ms),
        interval_ticks: data::ticks(zone.interval_ms),
        slots: zone.slots,
        rules: zone
            .rules
            .iter()
            .map(|rule| {
                let first_leaf = leaf;
                leaf += rule.effects.len();
                crate::zones::ZoneRule {
                    when: rule.when,
                    affects: rule.affects.unwrap_or(area.affects),
                    linger: rule.linger,
                    effects: rule
                        .effects
                        .iter()
                        .map(|effect| effect_from_data(data, effect))
                        .collect(),
                    first_leaf,
                }
            })
            .collect(),
    }
}

fn effect_from_data(data: &'static CombatData, effect: &EffectData) -> SpellEffect {
    use crate::data::ticks;
    let scale = |scale: &Option<ScaleData>| {
        scale.as_ref().map(|scale| AmountScale {
            per_aura: scale.per_aura,
            auras: scale
                .auras
                .iter()
                .map(|id| data.spell_id(id).expect("validated ability id"))
                .collect(),
            max: scale.max,
        })
    };
    match *effect {
        EffectData::Damage {
            amount,
            categories,
            scale: ref scaled,
        } => SpellEffect::Damage {
            amount,
            categories: categories.to_vec(),
            scale: scale(scaled),
        },
        EffectData::Heal {
            amount,
            scale: ref scaled,
        } => SpellEffect::Heal {
            amount,
            scale: scale(scaled),
        },
        EffectData::DamageOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
            categories,
        } => SpellEffect::DamageOverTime {
            // Validation keeps the total within `data::MAX_AMOUNT`.
            total_damage: amount * (duration_ms / tick_interval_ms),
            duration_ticks: ticks(duration_ms),
            tick_interval_ticks: ticks(tick_interval_ms),
            categories: categories.to_vec(),
        },
        EffectData::HealOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
        } => SpellEffect::HealOverTime {
            total_heal: amount * (duration_ms / tick_interval_ms),
            duration_ticks: ticks(duration_ms),
            tick_interval_ticks: ticks(tick_interval_ms),
        },
        EffectData::ApplyCC {
            category,
            duration_ms,
        } => SpellEffect::CrowdControl {
            control: category,
            duration_ticks: ticks(duration_ms),
        },
        EffectData::MovementSpeed {
            percent,
            duration_ms,
        } => SpellEffect::MovementSpeed {
            percentage: percent as i16,
            duration_ticks: ticks(duration_ms),
        },
        EffectData::DamageDone {
            percent,
            duration_ms,
        } => SpellEffect::DamageDone {
            percentage: percent as i16,
            duration_ticks: ticks(duration_ms),
        },
        EffectData::DamageTaken {
            percent,
            duration_ms,
        } => SpellEffect::DamageTaken {
            percentage: percent as i16,
            duration_ticks: ticks(duration_ms),
        },
        EffectData::Interrupt { lockout_ms } => SpellEffect::Interrupt {
            lockout_ticks: ticks(lockout_ms),
        },
        EffectData::Conditional {
            ref condition,
            ref then,
            ref otherwise,
        } => SpellEffect::Conditional {
            condition: condition_from_data(data, condition),
            effects: then
                .iter()
                .map(|inner| effect_from_data(data, inner))
                .collect(),
            otherwise: otherwise
                .iter()
                .map(|inner| effect_from_data(data, inner))
                .collect(),
        },
    }
}

/// The ability the `attack` input casts (`ActorInput::attack`): the arena
/// kit's original attack. Validation requires the data to define it.
pub const ATTACK_SPELL: &str = "pulse";

/// Most abilities the combat data may define in all, across every class
/// file: spell indices fit in a `u16`, and wire decoders bound their lists by
/// it before the data's own count (ADR 0093).
pub const MAX_SPELLS: usize = 1024;

/// A spell: its index in the combat data's spell list (ADR 0093). The data
/// assigns indices: class files in [`crate::data::CLASSES`] order, then each
/// file's abilities in the order written, from 0. The stable name of a spell
/// is its data id ([`Self::key`]); the index is what the rules' tables and
/// the wire use, and it is the same on every build that embeds the same data
/// (the data version names it).
///
/// The functions without a data argument read the embedded data
/// ([`CombatData::embedded`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpellId(u16);

impl SpellId {
    /// The spell at `index` in some data's spell list. Only the loader makes
    /// these unchecked; everything else goes through [`Self::from_index`] or
    /// a lookup by id.
    pub(crate) const fn new(index: u16) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// How many spells the embedded data defines.
    pub fn count() -> usize {
        CombatData::embedded().spell_count()
    }

    /// The spell the attack input casts ([`ATTACK_SPELL`]).
    pub fn attack() -> Self {
        kit().attack
    }

    /// Every spell of the embedded data, in index order.
    pub fn all() -> &'static [Self] {
        &kit().ids
    }

    /// The embedded spell at `index`, if there is one.
    pub fn from_index(index: usize) -> Option<Self> {
        (index < Self::count()).then_some(Self(index as u16))
    }

    /// The embedded spell with data id `key`, if there is one.
    pub fn from_key(key: &str) -> Option<Self> {
        CombatData::embedded().spell_id(key)
    }

    /// The embedded spell with data id `key`.
    ///
    /// # Panics
    ///
    /// If the embedded data defines no ability `key`: for code and tests that
    /// name a spell the shipped data must have.
    #[track_caller]
    pub fn named(key: &str) -> Self {
        Self::from_key(key).unwrap_or_else(|| panic!("the combat data defines no ability `{key}`"))
    }

    /// The ability's stable id in the combat data files.
    pub fn key(self) -> &'static str {
        &CombatData::embedded().ability(self).1.id
    }

    /// The visual the data gives its hits (`vfx`), if any. Presentation
    /// only: the rules never read it.
    pub fn vfx(self) -> Option<crate::data::Vfx> {
        CombatData::embedded().ability(self).1.vfx
    }

    /// This spell's rules, from the combat data.
    pub fn spell(self) -> &'static Spell {
        &kit().spells[self.index()]
    }

    /// Canonical rule definition for this spell in the shared arena kit.
    pub fn definition(self) -> Spell {
        self.spell().clone()
    }

    /// Whether this spell is a weapon blow (its data's `weapon` tag,
    /// ADR 0099): disarms stop weapon blows, silences stop every other
    /// spell.
    pub fn is_weapon_blow(self) -> bool {
        self.spell().is_weapon_blow()
    }

    /// Whether this spell is cast at a point on the floor (`Ground`,
    /// ADR 0101): a cast of it names a point and no unit.
    pub fn targets_ground(self) -> bool {
        self.spell().target == SpellTarget::Ground
    }

    /// The radius of the circle a ground spell reaches at its point, in mm
    /// (its `AtPoint` area); `None` for every other spell.
    pub fn ground_radius(self) -> Option<u32> {
        match self.spell().area.as_ref()?.shape {
            Shape::Circle {
                centre: Centre::Point,
                radius,
            } => Some(radius),
            _ => None,
        }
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
    /// A friend other than the caster (ADR 0100).
    FriendlyNotSelf,
    SelfTarget,
    /// A point on the floor the cast names (ADR 0101), not a unit.
    Ground,
    NoTarget, // Used by passives.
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

    // Strict: exactly the threshold fails.
    TargetHealthAbove(u8),
    TargetHealthBelow(u8),

    TargetIsStunned,
    /// Stunned, incapacitated or feared.
    TargetLostControl,

    // At least one condition must be true.
    Any(Vec<SpellCondition>),

    // Every condition must be true.
    All(Vec<SpellCondition>),
}

// Damage may belong to multiple categories.
// Damage from owned summons should include Pet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceAmount {
    pub resource: Resource,
    pub amount: u32,
}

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
        amount: u32,
    },

    ReduceResource {
        resource: Resource,
        amount: u32,
    },

    Interrupt {
        lockout_ticks: u32,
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
    pub health_cost: u32,

    pub cast_ticks: u32,
    pub cooldown_ticks: u32,

    // Separate from the spell's personal cooldown.
    pub gcd: GcdType,

    pub range: u16,
    /// The units the effects reach instead of the target alone (ADR 0100);
    /// `None` is single target.
    pub area: Option<Area>,

    // All conditions must pass unless Any is used.
    pub conditions: Vec<SpellCondition>,

    pub can_cast_while_moving: bool,
    /// A weapon blow (data `weapon`, ADR 0099): a disarm stops it, a
    /// silence does not; every other spell the other way round.
    pub weapon: bool,
    pub effects: Vec<SpellEffect>,
}

impl Spell {
    /// Every effect the spell may resolve, in order, with a `Conditional`'s
    /// branches in its place (`effects` before `otherwise`) and the
    /// `Conditional` itself left out. An aura's effect number indexes this.
    pub fn leaves(&self) -> Vec<&SpellEffect> {
        self.effects
            .iter()
            .flat_map(|effect| match effect {
                SpellEffect::Conditional {
                    effects, otherwise, ..
                } => effects.iter().chain(otherwise).collect::<Vec<_>>(),
                other => vec![other],
            })
            .chain(self.zone_rules().flat_map(|rule| &rule.effects))
            .collect()
    }

    /// The rules of the zone its area leaves, in order (ADR 0102; none
    /// without one). Their effects follow the spell's own in
    /// [`Self::leaves`].
    pub fn zone_rules(&self) -> impl Iterator<Item = &crate::zones::ZoneRule> {
        self.area
            .iter()
            .flat_map(|area| &area.zone)
            .flat_map(|zone| &zone.rules)
    }

    /// Whether some effect of the spell applies `control`.
    pub fn applies_control(&self, control: Control) -> bool {
        self.leaves().into_iter().any(
            |effect| matches!(effect, SpellEffect::CrowdControl { control: c, .. } if *c == control),
        )
    }

    /// Whether this is a weapon blow: its data says `weapon = true`
    /// (ADR 0099), whatever damage it deals.
    pub const fn is_weapon_blow(&self) -> bool {
        self.weapon
    }

    /// What the spell costs in `resource`.
    pub fn cost(&self, resource: Resource) -> u32 {
        self.resource_costs
            .iter()
            .filter(|cost| cost.resource == resource)
            .fold(0, |sum, cost| sum.saturating_add(cost.amount))
    }

    /// Most damage the spell's instant damage effects deal: a
    /// `Conditional` counts its larger branch, a scaled amount its cap.
    pub fn damage(&self) -> u32 {
        most(&self.effects, &|effect| match effect {
            SpellEffect::Damage { amount, scale, .. } => Some(capped(*amount, scale.as_ref())),
            _ => None,
        })
    }

    /// Most damage and healing the spell does in all, over time included
    /// (the action bar's tooltip number), as [`Self::damage`].
    pub fn power(&self) -> u32 {
        most(&self.effects, &|effect| match effect {
            SpellEffect::Damage { amount, scale, .. } | SpellEffect::Heal { amount, scale } => {
                Some(capped(*amount, scale.as_ref()))
            }
            SpellEffect::DamageOverTime { total_damage, .. } => Some(*total_damage),
            SpellEffect::HealOverTime { total_heal, .. } => Some(*total_heal),
            _ => None,
        })
    }

    /// Most healing of the spell's instant heal effects, as [`Self::damage`].
    pub fn heal(&self) -> u32 {
        most(&self.effects, &|effect| match effect {
            SpellEffect::Heal { amount, scale } => Some(capped(*amount, scale.as_ref())),
            _ => None,
        })
    }

    /// Lockout of the spell's interrupt, or 0 if it does not interrupt.
    pub fn interrupt_lockout_ticks(&self) -> u32 {
        self.effects
            .iter()
            .find_map(|effect| match effect {
                SpellEffect::Interrupt { lockout_ticks } => Some(*lockout_ticks),
                _ => None,
            })
            .unwrap_or(0)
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
            area: None,

            conditions: Vec::new(),

            can_cast_while_moving: false,
            weapon: false,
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

/// The largest total `pick` gives `effects`: summed in order, a
/// `Conditional` counting its larger branch (ADR 0098).
fn most(effects: &[SpellEffect], pick: &dyn Fn(&SpellEffect) -> Option<u32>) -> u32 {
    effects
        .iter()
        .map(|effect| match effect {
            SpellEffect::Conditional {
                effects, otherwise, ..
            } => most(effects, pick).max(most(otherwise, pick)),
            effect => pick(effect).unwrap_or(0),
        })
        .fold(0, u32::saturating_add)
}

/// An amount at its most: a scaled one's cap.
fn capped(amount: u32, scale: Option<&AmountScale>) -> u32 {
    scale.map_or(amount, |scale| scale.max.max(amount))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arena_spell_ids_round_trip_and_define_valid_kit() {
        assert_eq!(SpellId::all().len(), SpellId::count());
        for (idx, &spell_id) in SpellId::all().iter().enumerate() {
            assert_eq!(spell_id.index(), idx);
            assert_eq!(SpellId::from_index(idx), Some(spell_id));
            assert_eq!(SpellId::from_key(spell_id.key()), Some(spell_id));
            assert_eq!(SpellId::named(spell_id.key()), spell_id);
            let def = spell_id.definition();
            assert_eq!(def.id, spell_id);
            // The class whose file defines it.
            assert_eq!(
                Some(def.class),
                Class::from_id(&CombatData::embedded().ability(spell_id).0.id)
            );
            assert_eq!(def.spell_type, SpellType::Active);
            assert_eq!(def.range > 0, def.target != SpellTarget::SelfTarget);
            // Only a zone may do nothing as it lands (ADR 0102).
            assert!(
                !def.effects.is_empty()
                    || def.area.as_ref().is_some_and(|area| area.zone.is_some())
            );
        }
        assert_eq!(SpellId::from_index(SpellId::count()), None);
        assert_eq!(SpellId::from_key("no_such_spell"), None);
        assert!(SpellId::from_key(ATTACK_SPELL).is_some());

        let passive = Spell::passive(
            SpellId::named(ATTACK_SPELL),
            "Haste Passive",
            Class::DEFAULT,
            vec![SpellEffect::ModifyGcd {
                multiplier_percentage: 50,
            }],
        );
        assert_eq!(passive.spell_type, SpellType::Passive);
        assert_eq!(passive.target, SpellTarget::NoTarget);
        assert_eq!(passive.gcd, GcdType::OffGcd);
    }

    #[test]
    #[should_panic(expected = "defines no ability `no_such_spell`")]
    fn naming_a_spell_the_data_lacks_panics() {
        SpellId::named("no_such_spell");
    }
}
