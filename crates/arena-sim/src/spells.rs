//! Spells: the rules' view of the abilities in the combat data files
//! (`assets/data`, ADR 0092). Every number comes from the data; this module
//! turns it into ticks and the [`Spell`] shape the rules resolve.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::area::{Area, Centre, Shape, half_angle_from_degrees};
use crate::classes::{Class, Resource};
use crate::data::{
    self, AreaData, CombatData, ConditionData, EffectData, Gcd, ImmuneTo, MissingHealthData,
    PassiveEffectData, Recipient, ScaleData, ShapeData, ShieldScaleData, ShieldTriggerData,
    TargetType,
};
use crate::forced::{Pace, SelfGoal};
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
    /// The default class's basic spell (its `attack`, ADR 0125): the
    /// rules' shorthand attack ([`SpellId::attack`]), looked up once.
    pub attack: SpellId,
    /// One per class, in [`Class::ALL`] order ([`Self::class`]).
    pub classes: Vec<ClassKit>,
    /// The unit registry (ADR 0110), in [`SummonId`] order.
    pub units: Vec<UnitKit>,
    /// The anchor registry (ADR 0117), in
    /// [`crate::anchors::AnchorKind`] order.
    pub anchors: Vec<crate::anchors::AnchorKit>,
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
    /// What its attack input does (ADR 0125), or `None` for a class whose
    /// data does not say (one nobody may play yet).
    pub attack: Option<Attack>,
    /// Its gain rules (ADR 0108): its resources' `gains` in order, then
    /// its `ResourceGain` passives (the included classes' first).
    pub gains: Vec<crate::resources::GainRule>,
    /// Its `Threshold` passives (ADR 0108).
    pub thresholds: Vec<crate::resources::Threshold>,
    /// How long its beat lasts (its `OnBeat` rule's window, ticks); 0 for
    /// a class that keeps no beat (ADR 0108).
    pub beat_window: u32,
    /// The companion it always has (its `Companion` passive, ADR 0111).
    pub companion: Option<SummonId>,
    /// What more damage its ambushes deal, in percent (its `AmbushDamage`
    /// passives summed, ADR 0112); 0 without.
    pub ambush_percent: u32,
    /// Whether no parry takes its ambushes' weapon blows (its
    /// `AmbushUnparried` passive).
    pub ambush_unparried: bool,
    /// Its `TargetAurasDamage` passives (Virulent Load): more damage to a
    /// unit bearing its own auras of every listed spell.
    pub aura_damage: Vec<AuraDamage>,
    /// Its always-on procs (its `Proc` passives, ADR 0114): each passive
    /// ability's durationless `Proc` effects as `(spell, leaf)`.
    pub procs: Vec<(SpellId, u8)>,
}

/// A `TargetAurasDamage` passive (the PlagueDoctor's Virulent Load): the
/// class's spells deal `percent` more damage of `category` (any, without
/// one) to a unit bearing the fighter's own auras of every spell in
/// `auras`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuraDamage {
    pub auras: Vec<SpellId>,
    pub category: Option<DamageCategory>,
    pub percent: u32,
}

impl AuraDamage {
    /// The percent it adds to a blow of `categories` from `dealer` to a
    /// unit bearing `auras`: its own, or 0.
    pub fn percent_for(
        &self,
        categories: &[DamageCategory],
        dealer: usize,
        auras: &crate::auras::Auras,
    ) -> i32 {
        let fits = self
            .category
            .is_none_or(|category| categories.contains(&category));
        let bears = self
            .auras
            .iter()
            .all(|&spell| crate::conditions::has_aura(auras, spell, Some(dealer)));
        if fits && bears {
            i32::try_from(self.percent).unwrap_or(i32::MAX)
        } else {
            0
        }
    }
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

    /// Percent added to the healing a fighter of the class does with
    /// `health` of `max_health` (ADR 0103): each `IncreaseHealingDone`'s own
    /// percent and missing-health bonus. In a match it joins the healer's
    /// healing-done auras, the total clamped to `modifier_limits`.
    /// `companion_down`: its companion waits to regrow (ADR 0114).
    pub fn healing_bonus_percent(&self, health: u32, max_health: u32, companion_down: bool) -> i32 {
        self.effects
            .iter()
            .map(|effect| match effect {
                SpellEffect::IncreaseHealingDone {
                    companion_down: true,
                    ..
                } if !companion_down => 0,
                SpellEffect::IncreaseHealingDone {
                    percentage,
                    missing_health,
                    ..
                } => i32::from(*percentage).saturating_add(
                    missing_health.map_or(0, |bonus| bonus.percent(health, max_health)),
                ),
                _ => 0,
            })
            .fold(0, i32::saturating_add)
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
    /// Its regeneration out of combat (ADR 0191): `regen` unless the data
    /// says otherwise.
    pub regen_out_of_combat: Option<Regen>,
    /// Passive decay towards 0, if any.
    pub decay: Option<Regen>,
    /// What the decay waits for (ADR 0108).
    pub decay_when: data::DecayWhen,
    /// Ticks the decay waits after that (its `after_ms`, or for
    /// `OutOfCombat` the rules' `out_of_combat_ms`); 0 when it does not
    /// wait. A fighter's [`crate::resources::Tempo`] counts it down.
    pub decay_after: u32,
    /// Gained with each weapon swing (its `OnSwing` gains, summed; 0
    /// without; ADR 0099). The gain rules apply them (ADR 0108).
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
        let classes: Vec<ClassKit> = Class::ALL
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
                            regen_out_of_combat: resource
                                .regen_out_of_combat
                                .or(resource.regen)
                                .map(rate),
                            decay: resource.decay.map(|decay| {
                                rate(data::Rate {
                                    amount: decay.amount,
                                    every_ms: decay.every_ms,
                                })
                            }),
                            decay_when: resource
                                .decay
                                .map_or_else(Default::default, |decay| decay.when),
                            decay_after: resource.decay.map_or(0, |decay| match decay.when {
                                data::DecayWhen::Always => 0,
                                data::DecayWhen::OutOfCombat => {
                                    data::ticks(data.rules().resources.out_of_combat_ms)
                                }
                                _ => data::ticks(decay.after_ms.unwrap_or(0)),
                            }),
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
                    attack: file.attack.as_ref().and_then(|attack| {
                        if attack.weapon {
                            Some(Attack::Weapon)
                        } else {
                            attack
                                .spell
                                .as_deref()
                                .and_then(|id| data.spell_id(id))
                                .map(Attack::Spell)
                        }
                    }),
                    gains: gains_from_data(data, file),
                    thresholds: thresholds_from_data(data, file),
                    beat_window: gains_from_data(data, file)
                        .iter()
                        .map(|rule| rule.window)
                        .max()
                        .unwrap_or(0),
                    companion: passive_sources(data, file).find_map(|effect| match effect {
                        PassiveEffectData::Companion { unit } => Some(summon_of(data, unit)),
                        _ => None,
                    }),
                    ambush_percent: passive_sources(data, file)
                        .map(|effect| match effect {
                            PassiveEffectData::AmbushDamage { percent } => *percent,
                            _ => 0,
                        })
                        .fold(0, u32::saturating_add),
                    ambush_unparried: passive_sources(data, file)
                        .any(|effect| matches!(effect, PassiveEffectData::AmbushUnparried)),
                    aura_damage: passive_sources(data, file)
                        .filter_map(|effect| match effect {
                            PassiveEffectData::TargetAurasDamage {
                                auras,
                                percent,
                                category,
                            } => Some(AuraDamage {
                                auras: auras.iter().filter_map(|id| data.spell_id(id)).collect(),
                                category: *category,
                                percent: *percent,
                            }),
                            _ => None,
                        })
                        .collect(),
                    procs: passive_sources(data, file)
                        .filter_map(|effect| match effect {
                            PassiveEffectData::Proc { ability } => data.spell_id(ability),
                            _ => None,
                        })
                        .flat_map(|spell| {
                            let ability = data.ability(spell);
                            ability
                                .leaves()
                                .into_iter()
                                .enumerate()
                                .filter(|(_, effect)| {
                                    matches!(
                                        effect,
                                        EffectData::Proc {
                                            duration_ms: None,
                                            ..
                                        }
                                    )
                                })
                                .map(move |(leaf, _)| (spell, leaf as u8))
                                .collect::<Vec<_>>()
                        })
                        .collect(),
                },
                None => ClassKit {
                    class,
                    playable: false,
                    max_health: 0,
                    resources: Vec::new(),
                    spells: Vec::new(),
                    passives: Passives::default(),
                    auto_attack: None,
                    attack: None,
                    gains: Vec::new(),
                    thresholds: Vec::new(),
                    beat_window: 0,
                    companion: None,
                    ambush_percent: 0,
                    ambush_unparried: false,
                    aura_damage: Vec::new(),
                    procs: Vec::new(),
                },
            })
            .collect();
        Self {
            spells: data
                .spell_ids()
                .map(|id| spell_from_data(data, id))
                .collect(),
            ids: data.spell_ids().collect(),
            attack: match classes[usize::from(Class::DEFAULT.index())].attack {
                Some(Attack::Spell(spell)) => spell,
                _ => unreachable!("the data loader requires the default class's basic spell"),
            },
            classes,
            units: units_from_data(data),
            anchors: anchors_from_data(data),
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

/// The classes whose passives a class has, in order: its includes', then
/// its own (ADR 0098).
fn passive_sources<'a>(
    data: &'a CombatData,
    file: &'a data::ClassData,
) -> impl Iterator<Item = &'a data::PassiveEffectData> {
    file.includes
        .iter()
        .filter(|_| file.takes_included_passives())
        .filter_map(|id| data.class(id))
        .chain(std::iter::once(file))
        .flat_map(|class| &class.passives)
        .flat_map(|passive| &passive.effects)
}

/// A class's gain rules from validated data (ADR 0108): its resources'
/// `gains`, then its `ResourceGain` passives.
fn gains_from_data(
    data: &'static CombatData,
    file: &data::ClassData,
) -> Vec<crate::resources::GainRule> {
    let slot = |id: &str| {
        file.resources
            .iter()
            .position(|resource| resource.id == id)
            .expect("validated resource of the class")
    };
    let rule = |slot: usize, gain: &data::GainData| crate::resources::GainRule {
        slot,
        trigger: gain.trigger,
        amount: gain.amount,
        abilities: gain
            .abilities
            .iter()
            .map(|id| data.spell_id(id).expect("validated ability id"))
            .collect(),
        max_per_cast: gain.max_per_cast,
        every_percent: gain.every_percent,
        range: gain.range_mm,
        every_pulse: gain.every_pulse,
        window: gain.window_ms.map_or(0, data::ticks),
        while_aura: gain
            .while_aura
            .as_ref()
            .map(|id| data.spell_id(id).expect("validated ability id")),
        unless_aura: gain
            .unless_aura
            .as_ref()
            .map(|id| data.spell_id(id).expect("validated ability id")),
        caps: gain
            .caps
            .iter()
            .map(|cap| {
                (
                    data.spell_id(&cap.ability).expect("validated ability id"),
                    cap.max,
                )
            })
            .collect(),
        per_second: gain.per_second,
        from_aura: gain
            .from_aura
            .as_ref()
            .map(|id| data.spell_id(id).expect("validated ability id")),
    };
    let own = file
        .resources
        .iter()
        .enumerate()
        .flat_map(|(slot, resource)| resource.gains.iter().map(move |gain| (slot, gain)))
        .map(|(slot, gain)| rule(slot, gain));
    let passive = passive_sources(data, file).filter_map(|effect| match effect {
        PassiveEffectData::ResourceGain { resource, gain } => Some(rule(slot(resource), gain)),
        _ => None,
    });
    own.chain(passive).collect()
}

/// A class's `Threshold` passives from validated data (ADR 0108).
fn thresholds_from_data(
    data: &'static CombatData,
    file: &data::ClassData,
) -> Vec<crate::resources::Threshold> {
    passive_sources(data, file)
        .filter_map(|effect| match effect {
            PassiveEffectData::Threshold {
                resource,
                at_least,
                ability,
            } => Some(crate::resources::Threshold {
                slot: file
                    .resources
                    .iter()
                    .position(|held| held.id == *resource)
                    .expect("validated resource of the class"),
                at_least: *at_least,
                spell: data.spell_id(ability).expect("validated ability id"),
            }),
            _ => None,
        })
        .collect()
}

/// A class's passives from validated data: the included classes' first,
/// then its own (ADR 0098).
fn passives_from_data(data: &'static CombatData, file: &data::ClassData) -> Passives {
    let spell = |id: &str| data.spell_id(id).expect("validated ability id");
    let effects = file
        .includes
        .iter()
        .filter(|_| file.takes_included_passives())
        .filter_map(|id| data.class(id))
        .chain(std::iter::once(file))
        .flat_map(|class| &class.passives)
        .flat_map(|passive| &passive.effects)
        .filter_map(|effect| match effect {
            PassiveEffectData::SpellDamage { ability, percent } => {
                Some(SpellEffect::IncreaseSpellDamage {
                    spell: spell(ability),
                    percentage: *percent as u16,
                })
            }
            PassiveEffectData::CategoryDamage { category, percent } => {
                Some(SpellEffect::IncreaseCategoryDamage {
                    category: *category,
                    percentage: *percent as u16,
                })
            }
            PassiveEffectData::CastWhileMoving { ability } => {
                Some(SpellEffect::AllowCastingWhileMoving {
                    spell: spell(ability),
                })
            }
            PassiveEffectData::GlobalCooldown { percent } => Some(SpellEffect::ModifyGcd {
                multiplier_percentage: *percent as u16,
            }),
            PassiveEffectData::HealingDone {
                percent,
                missing_health,
                companion_down,
            } => Some(SpellEffect::IncreaseHealingDone {
                percentage: *percent as i16,
                missing_health: missing_health.map(MissingHealth::from_data),
                companion_down: *companion_down,
            }),
            // Resource passives are the kit's gain rules and thresholds
            // (ADR 0108).
            PassiveEffectData::ResourceGain { .. }
            | PassiveEffectData::Threshold { .. }
            | PassiveEffectData::Companion { .. }
            | PassiveEffectData::AmbushDamage { .. }
            | PassiveEffectData::AmbushUnparried
            | PassiveEffectData::TargetAurasDamage { .. }
            | PassiveEffectData::Proc { .. } => None,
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
        ConditionData::TargetSlowedOrRooted => SpellCondition::TargetSlowedOrRooted,
        ConditionData::CasterStealthed => SpellCondition::CasterStealthed,
        ConditionData::CasterBehind => SpellCondition::CasterBehind,
        ConditionData::Empowered => SpellCondition::Empowered,
        ConditionData::IsCastTarget => SpellCondition::IsCastTarget,
        ConditionData::CasterSummons {
            unit,
            at_least,
            at_most,
        } => SpellCondition::CasterSummons {
            summon: summon_of(data, unit),
            at_least: *at_least,
            at_most: at_most.unwrap_or(u32::MAX),
        },
        ConditionData::SummonWithin { unit, within_mm } => SpellCondition::SummonWithin {
            summon: summon_of(data, unit),
            within_mm: *within_mm,
        },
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
    let ability = data.ability(id);
    // A shared ability (ADR 0104) has no class of its own.
    let class = data
        .owner(id)
        .map(|class| Class::from_id(&class.id).expect("validated class id"));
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
            TargetType::EnemyOrFriendly => SpellTarget::EnemyOrFriendly,
            TargetType::EnemyOrFriendlyNotSelf => SpellTarget::EnemyOrFriendlyNotSelf,
            TargetType::SelfTarget => SpellTarget::SelfTarget,
            TargetType::Ground => SpellTarget::Ground,
            // The bond partner is a friend the arena names (ADR 0113).
            TargetType::BondPartner => SpellTarget::FriendlyNotSelf,
        },
        bond_partner: ability.target_type == TargetType::BondPartner,
        resource_costs,
        health_cost: ability.health_cost,
        heals_caster: ability.heals_caster,
        spend_all: ability.spend_all.as_ref().map(|spend| {
            (
                Resource::from_name(&spend.resource).expect("validated resource name"),
                spend.min,
            )
        }),
        spend_refund: ability
            .spend_all
            .as_ref()
            .and_then(|spend| spend.refund.as_ref())
            .map(|refund| SpendRefund {
                resource: Resource::from_name(&refund.resource).expect("validated resource name"),
                amount: refund.amount,
                per: refund.per,
                max: data
                    .owner(id)
                    .and_then(|class| {
                        class
                            .resources
                            .iter()
                            .find(|held| held.id == refund.resource)
                    })
                    .map_or(0, |held| held.max),
            }),
        spell_type: if ability.passive {
            SpellType::Passive
        } else {
            SpellType::Active
        },
        cast_ticks: data::ticks(ability.cast_time_ms),
        cooldown_ticks: data::ticks(ability.cooldown_ms),
        gcd: match ability.gcd {
            Gcd::Normal => GcdType::Normal,
            Gcd::Off => GcdType::OffGcd,
            Gcd::Custom => GcdType::Custom(data::ticks(ability.gcd_ms.unwrap_or(0))),
        },
        range: ability.range_mm as u16,
        min_range: ability.min_range_mm as u16,
        must_face: ability.must_face,
        can_cast_while_moving: ability.cast_while_moving,
        school: data.school_of(id),
        weapon: ability.weapon,
        usable_while: ability.usable_while.clone(),
        dispel: ability.dispel,
        dispels: ability
            .leaves()
            .iter()
            .map(|effect| effect.own_dispel().or(ability.dispel))
            .collect(),
        leaf_rules: ability
            .leaves()
            .iter()
            .map(|effect| {
                let own = effect.own_school().and_then(|key| data.school(key));
                LeafRules {
                    school: own.or(data.school_of(id)),
                    weapon: ability.weapon
                        && own.is_none_or(|school| data.rules().schools[school.index()].physical),
                    per_spent: effect.per_spent(),
                    steps: steps_of(effect.spent_steps()),
                    non_lethal: matches!(
                        effect,
                        EffectData::DamageOverTime {
                            non_lethal: true,
                            ..
                        }
                    ),
                    leech_percent: effect.leech_percent(),
                }
            })
            .collect(),
        conditions: ability
            .conditions
            .iter()
            .map(|condition| condition_from_data(data, condition))
            .collect(),
        summons: ability.summons.as_ref().map(|uses| SummonUse {
            summon: summon_of(data, &uses.unit),
            at_least: uses.at_least,
            consume: if uses.consume_all {
                u32::MAX
            } else {
                uses.consume
            },
            share: uses.share,
        }),
        relay: ability.relay.as_ref().map(|relay| Relay {
            summon: summon_of(data, &relay.unit),
            mode: relay.mode,
            range: relay.range_mm,
        }),
        keeps_stealth: ability.keeps_stealth,
        one_target: ability.one_target,
        instant_in_stealth: ability.instant_in_stealth,
        combat_cooldown_ticks: ability.combat_cooldown_ms.map(data::ticks),
        no_cancel: ability.no_cancel,
        toggle: ability.toggle.as_ref().map(|toggle| Toggle {
            after_ticks: data::ticks(toggle.after_ms),
            cooldown_ticks: data::ticks(toggle.cooldown_ms),
        }),
        charges: ability.charges.unwrap_or(0),
        shared_cooldown: ability
            .shared_cooldown
            .as_ref()
            .map_or((Vec::new(), 0), |shared| {
                (
                    shared
                        .abilities
                        .iter()
                        .map(|id| data.spell_id(id).expect("validated ability id"))
                        .collect(),
                    data::ticks(shared.ms),
                )
            }),
        refund_ticks: ability
            .refund_on_kill
            .map_or(0, |refund| data::ticks(refund.within_ms)),
        free_at_aura: ability
            .free_at_aura
            .as_ref()
            .map(|id| data.spell_id(id).expect("validated ability id")),
        effects: ability
            .effects
            .iter()
            .map(|effect| effect_from_data(data, effect))
            .collect(),
        anchor: ability
            .anchor
            .as_ref()
            .map(|rule| crate::anchors::AnchorUse {
                kind: anchor_of(data, &rule.kind),
                pick: rule.pick,
                within_mm: rule.within_mm,
                from: rule.from,
                consume: rule.consume,
                required: rule.required,
            }),
        spread: ability.spread.map(|spread| Spread {
            every_ticks: data::ticks(spread.every_ms),
            radius_mm: spread.radius_mm,
            max_hosts: spread.max_hosts,
            copy_max_ticks: spread.copy_max_ms.map(data::ticks),
        }),
        channel: ability.channel.as_ref().map(|channel| Channel {
            pulses: channel.pulses,
            move_percent: channel.move_percent.unwrap_or(100),
            follow: channel.follow,
            on_complete: channel
                .on_complete
                .iter()
                .map(|effect| effect_from_data(data, effect))
                .collect(),
        }),
        area: ability.area.as_ref().map(|area| Area {
            zone: area.zone.as_ref().map(|zone| {
                let first_leaf = ability.effects.iter().flat_map(EffectData::leaves).count();
                zone_from_data(data, area, zone, first_leaf)
            }),
            ..area_from_data(data, area)
        }),
        class,
        ..Spell::active(id, &ability.name, Class::DEFAULT)
    }
}

/// The rules' [`Area`] from a validated `area` (ADR 0100).
fn area_from_data(data: &'static CombatData, area: &AreaData) -> Area {
    let shape = match area.shape {
        ShapeData::AroundSummon {
            ref unit,
            radius_mm,
            consume,
        } => Shape::Circle {
            centre: Centre::Summon {
                kind: summon_of(data, unit),
                consume,
            },
            radius: radius_mm,
        },
        ShapeData::AroundCaster { radius_mm } => Shape::Circle {
            centre: Centre::Caster,
            radius: radius_mm,
        },
        ShapeData::AroundAnchors { radius_mm } => Shape::Circle {
            centre: Centre::Anchors,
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
        per_side: zone.per_side,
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
                    on_anchor: rule.on_anchor,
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

/// The rules' triggers from validated data (a dispel's `on_each`,
/// ADR 0105).
fn triggers_from_data(
    data: &'static CombatData,
    triggers: &[crate::data::ShieldTriggerData],
) -> Vec<ShieldTrigger> {
    triggers
        .iter()
        .map(|trigger| ShieldTrigger {
            to: trigger.to,
            effects: trigger
                .effects
                .iter()
                .map(|inner| effect_from_data(data, inner))
                .collect(),
        })
        .collect()
}

/// The unit a validated id names.
fn summon_of(data: &CombatData, id: &str) -> SummonId {
    SummonId(data.unit_index(id).expect("validated unit id") as u16)
}

/// The anchor registry from validated data (ADR 0117).
fn anchors_from_data(data: &'static CombatData) -> Vec<crate::anchors::AnchorKit> {
    data.anchors()
        .iter()
        .map(|anchor| crate::anchors::AnchorKit {
            id: &anchor.id,
            name: &anchor.name,
            lifetime_ticks: data::ticks(anchor.lifetime_ms).max(1),
            cap: anchor.cap,
            cap_raised_by: anchor
                .cap_raised_by
                .iter()
                .map(|raise| {
                    (
                        data.spell_id(&raise.ability).expect("validated ability id"),
                        raise.add,
                    )
                })
                .collect(),
            model: &anchor.model,
        })
        .collect()
}

/// The anchor kind a validated id names.
fn anchor_of(data: &CombatData, id: &str) -> crate::anchors::AnchorKind {
    crate::anchors::AnchorKind(data.anchor_index(id).expect("validated anchor id") as u8)
}

/// The unit registry from validated data (ADR 0110).
fn units_from_data(data: &'static CombatData) -> Vec<UnitKit> {
    let reference = u64::from(data.rules().summons.reference_health);
    data.units()
        .iter()
        .map(|unit| UnitKit {
            id: &unit.id,
            name: &unit.name,
            max_health: (reference * u64::from(unit.health_percent) / 100) as u32,
            damage_taken_percent: unit.damage_taken_percent,
            speed_percent: unit.speed_percent as i32,
            lifetime_ticks: data::ticks(unit.lifetime_ms),
            cap: unit.cap,
            cap_raised_by: unit
                .cap_raised_by
                .iter()
                .map(|raise| {
                    (
                        data.spell_id(&raise.ability).expect("validated ability id"),
                        raise.add,
                    )
                })
                .collect(),
            leash_mm: unit.leash_mm,
            follow_mm: unit.follow_mm,
            model: &unit.model,
            school: data.school(&unit.school),
            reach_mm: unit.attack.reach_mm,
            swing_ticks: data::ticks(unit.attack.swing_ms).max(1),
            damage: unit.attack.damage,
            categories: unit.attack.categories.to_vec(),
            companion: unit.companion.as_ref().map(|companion| CompanionKit {
                regrow_ticks: data::ticks(companion.regrow_ms).max(1),
                area_taken_percent: companion.area_taken_percent,
            }),
            untargetable: unit.untargetable,
            mirror: unit.mirror.as_ref().map(|mirror| MirrorKit {
                percent: mirror.percent,
                spells: mirror
                    .abilities
                    .iter()
                    .map(|id| data.spell_id(id).expect("validated ability id"))
                    .collect(),
                categories: mirror.categories.to_vec(),
            }),
            guard: unit.guard.map(|guard| crate::links::Guard {
                percent: guard.percent.min(100) as u8,
                stage: guard.stage,
                range_mm: guard.range_mm,
            }),
        })
        .collect()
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
            ..
        } => SpellEffect::Damage {
            amount,
            categories: categories.to_vec(),
            scale: scale(scaled),
        },
        EffectData::Heal {
            amount,
            scale: ref scaled,
            ..
        } => SpellEffect::Heal {
            amount,
            scale: scale(scaled),
        },
        EffectData::DamageOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
            categories,
            ..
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
            ..
        } => SpellEffect::HealOverTime {
            total_heal: amount * (duration_ms / tick_interval_ms),
            duration_ticks: ticks(duration_ms),
            tick_interval_ticks: ticks(tick_interval_ms),
        },
        EffectData::ApplyCC {
            category,
            duration_ms,
            after_move,
            ..
        } => SpellEffect::CrowdControl {
            control: category,
            duration_ticks: ticks(duration_ms),
            after_move,
            rules: data.rules().controls.resolve(effect),
        },
        EffectData::ApplyAura {
            ref ability,
            effect,
        } => SpellEffect::ApplyAura {
            spell: data.spell_id(ability).expect("validated ability id"),
            effect,
        },
        EffectData::MovementSpeed {
            percent,
            duration_ms,
            ..
        } => SpellEffect::MovementSpeed {
            percentage: percent as i16,
            duration_ticks: ticks(duration_ms),
        },
        EffectData::DamageDone {
            percent,
            duration_ms,
            category,
            except_caster,
            ref except_ability,
            ..
        } => SpellEffect::DamageDone {
            percentage: percent as i16,
            duration_ticks: ticks(duration_ms),
            filter: DamageFilter {
                category,
                except_caster,
                except_spell: except_ability
                    .as_ref()
                    .map(|id| data.spell_id(id).expect("validated ability id")),
            },
        },
        EffectData::DamageTaken {
            percent,
            duration_ms,
            category,
            except_caster,
            ..
        } => SpellEffect::DamageTaken {
            percentage: percent as i16,
            duration_ticks: ticks(duration_ms),
            filter: DamageFilter {
                category,
                except_caster,
                except_spell: None,
            },
        },
        EffectData::HealingDone {
            percent,
            duration_ms,
            missing_health,
            ..
        } => SpellEffect::HealingDone {
            percentage: percent as i16,
            duration_ticks: ticks(duration_ms),
            missing_health: missing_health.map(MissingHealth::from_data),
        },
        EffectData::HealingTaken {
            percent,
            duration_ms,
            spread_max_ms,
            ..
        } => SpellEffect::HealingTaken {
            percentage: percent as i16,
            duration_ticks: ticks(duration_ms),
            spread_max_ticks: spread_max_ms.map(ticks),
        },
        EffectData::Shield {
            amount,
            duration_ms,
            scale,
            stack,
            max_percent,
            ref on_depleted,
            ref on_removed,
            ..
        } => {
            let trigger = |trigger: &Option<ShieldTriggerData>| {
                trigger.as_ref().map(|trigger| ShieldTrigger {
                    to: trigger.to,
                    effects: trigger
                        .effects
                        .iter()
                        .map(|inner| effect_from_data(data, inner))
                        .collect(),
                })
            };
            SpellEffect::Shield {
                amount,
                duration_ticks: ticks(duration_ms),
                scale: scale.map(|scale| match scale {
                    ShieldScaleData::CasterMaxHealth { percent } => {
                        ShieldScale::CasterMaxHealth(percent)
                    }
                    ShieldScaleData::TargetMaxHealth { percent } => {
                        ShieldScale::TargetMaxHealth(percent)
                    }
                    ShieldScaleData::CasterMissingHealth { percent } => {
                        ShieldScale::CasterMissingHealth(percent)
                    }
                    ShieldScaleData::PerSummon {
                        percent_per,
                        max_percent,
                    } => ShieldScale::PerSummon {
                        percent_per,
                        max_percent,
                    },
                    ShieldScaleData::Trigger { percent } => ShieldScale::Trigger(percent),
                }),
                stack,
                max_percent,
                on_depleted: trigger(on_depleted),
                on_removed: trigger(on_removed),
            }
        }
        EffectData::Cleanse {
            max,
            ref types,
            ref categories,
            roots_and_slows,
            include_control,
            order,
            transfer_percent,
            include_healing_reduction,
            ref on_each,
            ..
        } => SpellEffect::Cleanse {
            rule: crate::dispel::CleanseRule {
                // Validation keeps these within `MAX_AURAS` and 100.
                max: max.map(|max| max as u8),
                types: types.iter().fold(0, |set, kind| set | kind.bit()),
                categories: categories
                    .iter()
                    .fold(0, |set, category| set | category.bit()),
                roots_and_slows,
                include_control,
                order,
                transfer_percent: transfer_percent.map(|percent| percent as u8),
                include_healing_reduction,
            },
            on_each: triggers_from_data(data, on_each),
        },
        EffectData::Purge {
            ref types,
            ref priority,
            max,
            order,
            ref on_each,
        } => {
            let mut tiers = [None; 3];
            // Validation names each tier at most once.
            for (slot, tier) in tiers.iter_mut().zip(priority) {
                *slot = Some(*tier);
            }
            SpellEffect::Purge {
                rule: crate::dispel::PurgeRule {
                    types: types.iter().fold(0, |set, kind| set | kind.bit()),
                    tiers,
                    max: max.map(|max| max as u8),
                    order,
                },
                on_each: triggers_from_data(data, on_each),
            }
        }
        EffectData::BreakShields => SpellEffect::BreakShields,
        EffectData::RefreshAura { ref ability } => SpellEffect::RefreshAura {
            spell: data.spell_id(ability).expect("validated ability id"),
        },
        EffectData::ConsumeAura {
            ref ability,
            percent,
        } => SpellEffect::ConsumeAura {
            spell: data.spell_id(ability).expect("validated ability id"),
            percent,
        },
        EffectData::GainResource {
            ref resource,
            amount,
        } => SpellEffect::GainResource {
            resource: Resource::from_name(resource).expect("validated resource name"),
            amount,
        },
        EffectData::ResourceRates {
            ref resource,
            duration_ms,
            gain_percent,
            regen_percent,
            pause_decay,
            ..
        } => SpellEffect::ResourceRates {
            rates: crate::resources::Rates {
                resource: Resource::from_name(resource).expect("validated resource name"),
                gain_percent: gain_percent as i16,
                regen_percent: regen_percent as i16,
                pause_decay,
            },
            duration_ticks: ticks(duration_ms),
        },
        EffectData::Interrupt { lockout_ms } => SpellEffect::Interrupt {
            lockout_ticks: ticks(lockout_ms),
        },
        EffectData::Immunity {
            duration_ms,
            ref to,
            category,
            untargetable,
            cannot_cast,
            cannot_move,
            pause_periodic,
            cancel_on_recast,
            ends_on_hostile,
            ..
        } => SpellEffect::Immunity {
            duration_ticks: ticks(duration_ms),
            immunity: crate::auras::Immunity {
                damage: to.contains(&ImmuneTo::Damage),
                categories: category.map_or(0, DamageCategory::bit),
                harmful: to.contains(&ImmuneTo::Harmful),
                control: to.contains(&ImmuneTo::Control),
                roots_and_slows: to.contains(&ImmuneTo::RootsAndSlows),
                displacement: to.contains(&ImmuneTo::Displacement),
                untargetable,
                cannot_cast,
                cannot_move,
                pause_periodic,
                cancel_on_recast,
                ends_on_hostile,
            },
        },
        EffectData::Parry {
            duration_ms,
            arc_degrees,
            ..
        } => SpellEffect::Parry {
            duration_ticks: ticks(duration_ms),
            half_angle: half_angle_from_degrees(arc_degrees),
        },
        EffectData::Stealth {
            duration_ms,
            combat_duration_ms,
            detection_mm,
            grace_ms,
            speed_percent,
            ..
        } => SpellEffect::Stealth {
            duration_ticks: duration_ms.map_or(crate::stealth::UNTIL_BROKEN_TICKS, ticks),
            combat_ticks: ticks(combat_duration_ms),
            rules: crate::stealth::Stealth {
                detection_mm,
                grace_ticks: ticks(grace_ms),
                speed_percent: speed_percent as i16,
            },
        },
        EffectData::Link {
            duration_ms,
            leash,
            one_per_caster,
            redirect,
            share,
            echo_percent,
            reach_mm,
            overheal,
            ..
        } => SpellEffect::Link {
            duration_ticks: duration_ms.map_or(crate::links::UNTIL_BROKEN_TICKS, ticks),
            rules: crate::links::Link {
                leash: leash.map(|leash| (leash.range_mm, ticks(leash.break_ms).max(1))),
                one_per_caster,
                redirect: redirect.map(|redirect| crate::links::Redirect {
                    percent: redirect.percent.min(100) as u8,
                    stage: redirect.stage,
                    to: redirect.to,
                }),
                share,
                echo_percent: echo_percent.min(100) as u8,
                reach_mm,
                overheal,
            },
        },
        EffectData::SwapHealth { mode } => SpellEffect::SwapHealth { mode },
        EffectData::Proc {
            duration_ms,
            on,
            to,
            range_mm,
            ref abilities,
            category,
            ref units,
            order,
            direct,
            ref while_aura,
            ref unless_aura,
            cooldown_ms,
            once_per_unit,
            ref effects,
            ..
        } => {
            let spell = |id: &String| data.spell_id(id).expect("validated ability id");
            SpellEffect::Proc {
                duration_ticks: duration_ms.map_or(0, ticks),
                rule: Box::new(crate::procs::ProcRule {
                    on,
                    to,
                    range_mm: range_mm.unwrap_or(0),
                    abilities: abilities.iter().map(spell).collect(),
                    category,
                    units: units.iter().map(|unit| summon_of(data, unit)).collect(),
                    order,
                    direct,
                    while_aura: while_aura.as_ref().map(spell),
                    unless_aura: unless_aura.as_ref().map(spell),
                    cooldown_ticks: cooldown_ms.map_or(0, ticks),
                    once_per_unit,
                    effects: effects
                        .iter()
                        .map(|inner| effect_from_data(data, inner))
                        .collect(),
                }),
            }
        }
        EffectData::ModifyAbilities {
            duration_ms,
            ref abilities,
            ref tags,
            ref resource,
            instant,
            amount_percent,
            cost_percent,
            cooldown_ms,
            splash,
            ref pay_health_in,
            spread,
            consume,
            ..
        } => {
            // Tags name every ability carrying one (ADR 0114).
            let mut named: Vec<SpellId> = abilities
                .iter()
                .map(|id| data.spell_id(id).expect("validated ability id"))
                .collect();
            for spell in data.spell_ids() {
                if data
                    .ability(spell)
                    .tags
                    .iter()
                    .any(|tag| tags.contains(tag))
                    && !named.contains(&spell)
                {
                    named.push(spell);
                }
            }
            SpellEffect::ModifyAbilities {
                duration_ticks: ticks(duration_ms),
                modify: crate::procs::Modify {
                    abilities: named,
                    all: abilities.is_empty() && tags.is_empty(),
                    resource: resource.as_deref().and_then(Resource::from_name),
                    instant,
                    amount_percent,
                    cost_percent,
                    cooldown_ticks: cooldown_ms.map(ticks),
                    splash: splash.map(|splash| crate::procs::Splash {
                        radius_mm: splash.radius_mm,
                        max_targets: splash.max_targets.min(u32::from(u8::MAX)) as u8,
                        percent: splash.percent,
                    }),
                    pay_health_in: pay_health_in.as_ref().and_then(|pay| {
                        Resource::from_name(&pay.resource)
                            .map(|resource| (resource, pay.per_percent))
                    }),
                    spread_every_ticks: spread.and_then(|spread| spread.every_ms).map(ticks),
                    spread_radius_mm: spread.and_then(|spread| spread.radius_mm),
                    consume,
                },
            }
        }
        EffectData::ReduceCooldown {
            ref abilities,
            by_ms,
            reset,
        } => SpellEffect::ReduceCooldown {
            spells: abilities
                .iter()
                .map(|id| data.spell_id(id).expect("validated ability id"))
                .collect(),
            by_ticks: ticks(by_ms),
            reset,
        },
        EffectData::RemoveControls {
            ref controls,
            slows,
        } => SpellEffect::RemoveControls {
            controls: controls.clone(),
            slows,
        },
        EffectData::RemovePeriodicDamage { category } => {
            SpellEffect::RemovePeriodicDamage { category }
        }
        EffectData::Knockback {
            distance_mm,
            from,
            speed_mm_per_s,
            duration_ms,
        } => SpellEffect::Knockback {
            distance_mm,
            from,
            pace: Pace::from_data(speed_mm_per_s, duration_ms),
        },
        EffectData::Pull {
            to,
            distance_mm,
            stop_mm,
            speed_mm_per_s,
            duration_ms,
        } => SpellEffect::Pull {
            to,
            distance_mm,
            stop_mm,
            pace: Pace::from_data(speed_mm_per_s, duration_ms),
        },
        EffectData::Charge {
            stop_mm,
            speed_mm_per_s,
            duration_ms,
            blocked_by_root,
        } => SpellEffect::SelfMove {
            kind: crate::arena::Displacement::Charge,
            goal: SelfGoal::Target { stop_mm },
            pace: Pace::from_data(speed_mm_per_s, duration_ms),
            untargetable: false,
            blocked_by_root,
            companion: false,
        },
        EffectData::Leap {
            to,
            distance_mm,
            standing,
            speed_mm_per_s,
            duration_ms,
            blocked_by_root,
            untargetable,
            stop_mm,
            by,
        } => SpellEffect::SelfMove {
            kind: crate::arena::Displacement::Leap,
            goal: match to {
                crate::forced::LeapTo::Point => SelfGoal::Point,
                crate::forced::LeapTo::Movement => SelfGoal::Movement {
                    distance_mm,
                    standing,
                },
                crate::forced::LeapTo::Target => SelfGoal::Target { stop_mm },
            },
            pace: Pace::from_data(speed_mm_per_s, duration_ms),
            untargetable,
            blocked_by_root,
            companion: by == data::Mover::Companion,
        },
        EffectData::Dash {
            distance_mm,
            standing,
            speed_mm_per_s,
            duration_ms,
            blocked_by_root,
            untargetable,
        } => SpellEffect::SelfMove {
            kind: crate::arena::Displacement::Dash,
            goal: SelfGoal::Movement {
                distance_mm,
                standing,
            },
            pace: Pace::from_data(speed_mm_per_s, duration_ms),
            untargetable,
            blocked_by_root,
            companion: false,
        },
        EffectData::Teleport {
            to,
            distance_mm,
            offset_mm,
            blocked_by_root,
        } => SpellEffect::Teleport {
            to,
            distance_mm,
            offset_mm,
            blocked_by_root,
        },
        EffectData::TeleportTarget { offset_mm, to } => {
            SpellEffect::TeleportTarget { offset_mm, to }
        }
        EffectData::OpenAnchor { ref anchor, at } => SpellEffect::OpenAnchor {
            kind: anchor_of(data, anchor),
            at,
        },
        EffectData::Swap {
            blocked_by_root,
            with,
        } => SpellEffect::Swap {
            blocked_by_root,
            companion: with == data::SwapWith::Companion,
        },
        EffectData::Summon {
            ref unit,
            count,
            at,
            ref cost,
            min_total,
        } => SpellEffect::Summon {
            summon: summon_of(data, unit),
            count,
            at,
            cost: cost.as_ref().map(|cost| ResourceAmount {
                resource: Resource::from_name(&cost.resource).expect("validated resource name"),
                amount: cost.amount,
            }),
            min_total,
        },
        EffectData::CommandSummons {
            ref unit,
            order,
            duration_ms,
            swing_percent,
            max,
            within_mm,
            mark,
        } => SpellEffect::CommandSummons {
            summon: summon_of(data, unit),
            order,
            duration_ticks: ticks(duration_ms),
            swing_percent,
            max,
            within_mm,
            mark,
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

/// What a class's attack input does (ADR 0125, the user's decision
/// 2026-12-13; `attack` in its class file): a class with a weapon engages
/// its target and swings at it (ADR 0099), a caster casts its basic spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attack {
    /// Engage the target: the weapon swings at it while it is in reach.
    Weapon,
    /// Cast this spell of the class's kit at the target.
    Spell(SpellId),
}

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

    /// The default class's basic spell (its `attack`, ADR 0125): the
    /// shorthand attack of scripts and tests. A fighter's own attack input
    /// is its class's ([`ClassKit::attack`]).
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
        &CombatData::embedded().ability(self).id
    }

    /// Its spell visual's registry key (`vfx_id`, ADR 0122), if the data
    /// names one. Presentation only: the rules never read it.
    pub fn vfx_id(self) -> Option<&'static str> {
        CombatData::embedded().ability(self).vfx_id.as_deref()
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

    /// Whether this spell's effects or auras may land from an area (ADR
    /// 0118): it has an area, or some area spell lands its aura
    /// (`ApplyAura`, Fume Flask's Sallow Fever). Its events on a hidden
    /// unit are withheld as an area spell's are (ADR 0112).
    pub fn lands_from_areas(self) -> bool {
        static TABLE: OnceLock<Vec<bool>> = OnceLock::new();
        let table = TABLE.get_or_init(|| {
            let mut table: Vec<bool> = SpellId::all()
                .iter()
                .map(|spell| spell.spell().area.is_some())
                .collect();
            for spell in SpellId::all() {
                let def = spell.spell();
                if def.area.is_none() {
                    continue;
                }
                for effect in def.leaves() {
                    if let SpellEffect::ApplyAura { spell: of, .. } = effect {
                        table[of.index()] = true;
                    }
                }
            }
            table
        });
        table.get(self.index()).copied().unwrap_or(false)
    }

    /// Whether this spell's teleport turns its caster to face its target
    /// (`Teleport` to `BehindTarget`, ADR 0106: Shadeslip). A client that
    /// sends its player's heading every tick adopts the turn, or its next
    /// input would turn the caster straight back.
    pub fn teleport_faces_target(self) -> bool {
        self.spell()
            .leaves()
            .into_iter()
            .any(|effect| matches!(effect, SpellEffect::Teleport { to, .. } if to.faces_target()))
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

/// A unit of the registry (ADR 0110): its place among every class file's
/// `[[units]]` ([`crate::data::CombatData::units`]), and its number on the
/// wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SummonId(pub u16);
impl SummonId {
    /// The unit with this data id, if the data defines one.
    pub fn named(id: &str) -> Option<Self> {
        CombatData::embedded()
            .unit_index(id)
            .map(|index| Self(index as u16))
    }

    /// How many units the data defines.
    pub fn count() -> usize {
        kit().units.len()
    }

    /// Its place in the registry.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// The unit numbered `index` on the wire, if the data defines one.
    pub fn from_index(index: u16) -> Option<Self> {
        (usize::from(index) < Self::count()).then_some(Self(index))
    }

    /// Its rules.
    pub fn unit(self) -> &'static UnitKit {
        &kit().units[self.index()]
    }
}

/// A unit of the registry in the rules' units (ADR 0110), from its
/// `[[units]]` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitKit {
    pub id: &'static str,
    pub name: &'static str,
    /// Its health pool: `health_percent` of `summons.reference_health`.
    pub max_health: u32,
    /// Damage it takes changed by this percent, before auras.
    pub damage_taken_percent: i32,
    /// Walking speed in percent of a fighter's, before auras.
    pub speed_percent: i32,
    /// Ticks from rising to dissolving.
    pub lifetime_ticks: u32,
    /// Most of it one owner has at once.
    pub cap: u32,
    /// `(ability, add)`: the cap is `add` higher while the owner bears an
    /// aura of `ability`.
    pub cap_raised_by: Vec<(SpellId, u32)>,
    pub leash_mm: u32,
    pub follow_mm: u32,
    /// Its visual id for the client.
    pub model: &'static str,
    /// The school its blows count as, `None` for `"None"`.
    pub school: Option<crate::schools::School>,
    /// How close it stands to swing.
    pub reach_mm: u32,
    /// Ticks between swings (at least 1).
    pub swing_ticks: u32,
    /// Damage of one swing before modifiers.
    pub damage: u32,
    pub categories: Vec<DamageCategory>,
    /// A persistent companion's rules (ADR 0111, M44).
    pub companion: Option<CompanionKit>,
    /// Enemies cannot target it (ADR 0111, M42).
    pub untargetable: bool,
    /// A mirror's rules (ADR 0111, M42).
    pub mirror: Option<MirrorKit>,
    /// Its share of blows on an ally it guards (ADR 0113, M50).
    pub guard: Option<crate::links::Guard>,
}

/// A companion's rules (ADR 0111, M44).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompanionKit {
    /// Ticks from its death until it regrows.
    pub regrow_ticks: u32,
    /// Damage it takes from areas changed by this percent, instead of its
    /// `damage_taken_percent`.
    pub area_taken_percent: i32,
}

/// A mirror's rules (ADR 0111, M42): `percent` of its owner's damage of
/// `spells` on the unit it stands by, as `categories`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorKit {
    pub percent: u32,
    pub spells: Vec<SpellId>,
    pub categories: Vec<DamageCategory>,
}

impl UnitKit {
    /// Whether it is a persistent companion (ADR 0111).
    pub const fn is_companion(&self) -> bool {
        self.companion.is_some()
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceAmount {
    pub resource: Resource,
    pub amount: u32,
}

/// A finisher's refund: `amount` of `resource` for every `per` spent,
/// rounded down, up to `max` (the resource's cap in the owner's kit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpendRefund {
    pub resource: Resource,
    pub amount: u32,
    pub per: u32,
    pub max: u32,
}

impl SpendRefund {
    /// What spending `spent` gives back, before the cap.
    pub fn of(&self, spent: u32) -> u32 {
        spent.saturating_mul(self.amount) / self.per
    }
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
    },

    /// Damage this unit deals changed by `percentage` (a modifier; raised
    /// is a buff, lowered a debuff), for the blows `filter` passes.
    DamageDone {
        percentage: i16,
        duration_ticks: u32,
        filter: DamageFilter,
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
    fn from_data(data: MissingHealthData) -> Self {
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
            | Self::CommandSummons {
                duration_ticks,
                mark: true,
                ..
            } => Some(*duration_ticks),
            // A passive ability's proc leaves no aura (ADR 0114).
            Self::Proc { duration_ticks, .. } if *duration_ticks > 0 => Some(*duration_ticks),
            _ => None,
        }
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
            Self::DamageOverTime { .. } | Self::CrowdControl { .. } => Polarity::Debuff,
            Self::HealOverTime { .. }
            | Self::Shield { .. }
            | Self::Immunity { .. }
            | Self::Parry { .. }
            | Self::Stealth { .. }
            | Self::Link { .. }
            | Self::ResourceRates { .. }
            | Self::Proc { .. }
            | Self::ModifyAbilities { .. }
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
            | Self::ModifyAbilities { .. } => EffectKind::Modifier,
            _ => return None,
        })
    }
}

/// The effects [`Spell::friendly_only`] judges among `effects`: each in
/// order, a conditional's branches in its place, a dispel's per-removal
/// triggers after it; a shield or a proc itself but not its triggers,
/// which answer blows and events of the round.
fn judged_effects<'a>(effects: &'a [SpellEffect], out: &mut Vec<&'a SpellEffect>) {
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
const fn harms(effect: &SpellEffect, self_only: bool) -> bool {
    match effect {
        SpellEffect::Damage { .. }
        | SpellEffect::DamageOverTime { .. }
        | SpellEffect::CrowdControl { .. }
        | SpellEffect::Interrupt { .. }
        | SpellEffect::Purge { .. }
        | SpellEffect::BreakShields
        | SpellEffect::ReduceResource { .. }
        | SpellEffect::Knockback { .. }
        | SpellEffect::Pull { .. } => true,
        other => !self_only && matches!(other.polarity(), Some(Polarity::Debuff)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spell {
    pub id: SpellId,
    pub name: &'static str,
    /// The class whose file defines it; `None` for a shared ability every
    /// playable class has (ADR 0104).
    pub class: Option<Class>,
    pub spell_type: SpellType,
    pub target: SpellTarget,

    pub resource_costs: Vec<ResourceAmount>,
    /// Paid in the caster's health on completion, never lethal (ADR 0108).
    pub health_cost: u32,
    /// Its heals reach its caster although it costs health (an exception
    /// to Lifeprice: Crimson Font, the user's request of 2026-12-21).
    pub heals_caster: bool,
    /// A finisher's spend (ADR 0108): all of the resource, at least the
    /// amount.
    pub spend_all: Option<(Resource, u32)>,
    /// What a finisher's spend gives back (the user's decision 2026-12-14).
    pub spend_refund: Option<SpendRefund>,

    pub cast_ticks: u32,
    pub cooldown_ticks: u32,

    // Separate from the spell's personal cooldown.
    pub gcd: GcdType,

    pub range: u16,
    /// The nearest a target or a ground point may be (ADR 0106); 0 is none.
    pub min_range: u16,
    /// The caster must face its target (ADR 0167).
    pub must_face: bool,
    /// The units the effects reach instead of the target alone (ADR 0100);
    /// `None` is single target.
    pub area: Option<Area>,

    // All conditions must pass unless Any is used.
    pub conditions: Vec<SpellCondition>,

    pub can_cast_while_moving: bool,
    /// Its spell school (data `school`, ADR 0107): an interrupt that stops
    /// a cast of it locks this school. `None` for a schoolless ability,
    /// which no lockout stops.
    pub school: Option<crate::schools::School>,
    /// A weapon blow (data `weapon`, ADR 0099): a disarm stops it, a
    /// silence does not; every other spell the other way round.
    pub weapon: bool,
    /// Crowd control, and its school's lockout, that do not stop it (data
    /// `usable_while`, ADR 0104, ADR 0107).
    pub usable_while: Vec<Hindrance>,
    /// The dispel type of the auras it leaves (data `dispel`, ADR 0105);
    /// `None` when the data names none (then every aura's effect names its
    /// own, or it leaves none; see `dispels`).
    pub dispel: Option<crate::dispel::DispelType>,
    /// The dispel type of each leaf's aura (ADR 0105): the effect's own
    /// `dispel`, else the ability's; by leaf index, as auras name effects.
    pub dispels: Vec<Option<crate::dispel::DispelType>>,
    /// Each leaf's own rules, by leaf index (ADR 0107, ADR 0108).
    pub leaf_rules: Vec<LeafRules>,
    /// What it needs or spends of the caster's summons (ADR 0110).
    pub summons: Option<SummonUse>,
    /// Resolves through the caster's companion (ADR 0111).
    pub relay: Option<Relay>,
    /// Using it never breaks its caster's stealth, nor does its damage
    /// (ADR 0112).
    pub keeps_stealth: bool,
    /// Its auras are on one unit at a time per caster (ADR 0118, M63:
    /// Bloodless Swoon): one landing ends the caster's others elsewhere.
    pub one_target: bool,
    /// Instant while its caster is stealthed (ADR 0112).
    pub instant_in_stealth: bool,
    /// Its cooldown when cast in combat (ADR 0112), if it differs.
    pub combat_cooldown_ticks: Option<u32>,
    /// Its bearer may never cancel its auras (data `no_cancel`, ADR 0146).
    pub no_cancel: bool,
    /// Pressed again in its own stealth, it ends it (data `toggle`, ADR
    /// 0146); `None` for an ability a press only casts.
    pub toggle: Option<Toggle>,
    /// Its target is the caster's bond partner, whatever the cast names
    /// (ADR 0113: Threadwalk).
    pub bond_partner: bool,
    /// Its uses held at once (ADR 0114); 0 for a plain cooldown. Each
    /// charge recharges over `cooldown_ticks`, one after another.
    pub charges: u32,
    /// Abilities whose cooldowns it starts as it is cast, and for how long
    /// at least (ADR 0114).
    pub shared_cooldown: (Vec<SpellId>, u32),
    /// Ticks after it lands within which its target's death refunds its
    /// resource cost (ADR 0114); 0 for none.
    pub refund_ticks: u32,
    /// One cast at a unit bearing the caster's aura of this spell ignores
    /// the cooldown, once per such aura (ADR 0114).
    pub free_at_aura: Option<SpellId>,
    /// A channel (ADR 0115): pulses over its cast time and an effect on
    /// completion; `None` for a plain cast.
    pub channel: Option<Channel>,
    /// How its debuffs spread (ADR 0116); `None` for a spell whose auras
    /// stay where they land.
    pub spread: Option<Spread>,
    /// What it does with its caster's anchors (ADR 0117), if anything.
    pub anchor: Option<crate::anchors::AnchorUse>,
    pub effects: Vec<SpellEffect>,
}

/// A strain's spreading (ADR 0116, M60), from data `spread`: every
/// `every_ticks` of the match clock each carrier of the caster's debuffs
/// of the spell copies them to the nearest enemy within `radius_mm` and in
/// its sight that bears none, while fewer than `max_hosts` enemies bear
/// them; a copy keeps the carrier's time left, at most `copy_max_ticks`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spread {
    pub every_ticks: u32,
    pub radius_mm: u32,
    pub max_hosts: u32,
    pub copy_max_ticks: Option<u32>,
}

/// What one leaf of a spell carries beside its effect (ADR 0107, ADR
/// 0108): its spell school (its own, else the spell's), whether it is a
/// weapon blow (the spell's, unless the leaf names a school that is not
/// physical), what a finisher adds per point spent (an amount) or by
/// steps (crowd control time), and whether its pulses spare the last
/// health.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeafRules {
    pub school: Option<crate::schools::School>,
    pub weapon: bool,
    pub per_spent: u32,
    /// A finisher's crowd control steps, `(at_least, add_ticks)`, in
    /// rising order; unused steps add nothing.
    pub steps: [(u32, u32); crate::data::MAX_SPENT_STEPS],
    pub non_lethal: bool,
    /// The percent of its damage that heals the caster (ADR 0113).
    pub leech_percent: u32,
}

impl LeafRules {
    /// Whether a finisher's crowd control grows by steps.
    pub fn has_steps(&self) -> bool {
        self.steps[0].1 > 0
    }

    /// Ticks a finisher's crowd control gains for `spent` points: the
    /// highest step reached (ADR 0108).
    pub fn step_ticks(&self, spent: u32) -> u32 {
        self.steps
            .iter()
            .filter(|&&(at_least, add)| add > 0 && at_least <= spent)
            .map(|&(_, add)| add)
            .max()
            .unwrap_or(0)
    }

    /// The most ticks its steps add.
    pub fn most_step_ticks(&self) -> u32 {
        self.steps.iter().map(|&(_, add)| add).max().unwrap_or(0)
    }
}

/// Validated steps as `(at_least, add_ticks)`, the rest unused.
fn steps_of(steps: &[crate::data::SpentStep]) -> [(u32, u32); crate::data::MAX_SPENT_STEPS] {
    let mut out = [(0, 0); crate::data::MAX_SPENT_STEPS];
    for (slot, step) in out.iter_mut().zip(steps) {
        *slot = (step.at_least, crate::data::ticks(step.add_ms));
    }
    out
}

impl Spell {
    /// The rules of leaf `effect` (the spell's own school and weapon tag
    /// for a leaf it does not describe).
    pub fn leaf(&self, effect: usize) -> LeafRules {
        self.leaf_rules.get(effect).copied().unwrap_or(LeafRules {
            school: self.school,
            weapon: self.weapon,
            ..LeafRules::default()
        })
    }

    /// The dispel type of the aura its leaf `effect` leaves (ADR 0105).
    pub fn dispel_of(&self, effect: u8) -> Option<crate::dispel::DispelType> {
        self.dispels.get(usize::from(effect)).copied().flatten()
    }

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
                other => other.with_triggers(),
            })
            .chain(self.zone_rules().flat_map(|rule| &rule.effects))
            .chain(
                self.channel
                    .iter()
                    .flat_map(|channel| &channel.on_complete)
                    .flat_map(|effect| match effect {
                        SpellEffect::Conditional {
                            effects, otherwise, ..
                        } => effects.iter().chain(otherwise).collect::<Vec<_>>(),
                        other => other.with_triggers(),
                    }),
            )
            .collect()
    }

    /// The leaf number of a channel's first `on_complete` effect (ADR
    /// 0115): after its own effects' leaves and its zone's.
    pub fn completion_leaf(&self) -> usize {
        let on_complete = self.channel.as_ref().map_or(0, |channel| {
            channel
                .on_complete
                .iter()
                .map(|effect| match effect {
                    SpellEffect::Conditional {
                        effects, otherwise, ..
                    } => effects.len() + otherwise.len(),
                    other => other.with_triggers().len(),
                })
                .sum()
        });
        self.leaves().len() - on_complete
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

    /// Whether any of its effects applies a control that takes control
    /// away and that damage can break (ADR 0118,
    /// [`crate::auras::AuraSpec::pauses_attacks`]).
    pub fn applies_breakable_control(&self) -> bool {
        self.leaves().into_iter().any(|effect| {
            matches!(effect, SpellEffect::CrowdControl { control, rules, .. }
                if control.loses_control() && rules.damage_breaks())
        })
    }

    /// Whether casting it is a hostile action (ADR 0104: one that ends an
    /// immunity with `ends_on_hostile`): it targets an enemy, or its area
    /// reaches enemies only (a `Both` area neither harms nor heals).
    pub fn is_hostile(&self) -> bool {
        self.is_hostile_at(false)
    }

    /// [`Self::is_hostile`] cast at a unit, `at_enemy` when that unit is an
    /// enemy: a two-sided spell (ADR 0106) is hostile on an enemy only.
    pub fn is_hostile_at(&self, at_enemy: bool) -> bool {
        (at_enemy && self.target.either_side()) || self.is_hostile_by_type()
    }

    fn is_hostile_by_type(&self) -> bool {
        self.target == SpellTarget::Enemy
            || self
                .area
                .as_ref()
                .is_some_and(|area| area.affects == crate::area::Side::Enemies)
    }

    /// Whether it may be cast in a round's preparation phase (ADR 0119,
    /// the user's decision 2026-12-12: only friendly spells, on the caster
    /// and its allies). It may not when it targets an enemy, when its area
    /// or a zone it leaves reaches enemies (a `Both` area included), when
    /// its debuffs spread, or when any effect it resolves (a conditional's
    /// branches, its zone's, a dispel's triggers and a channel's
    /// completion included) harms a unit: damage, damage over
    /// time, crowd control, an interrupt, a purge, a resource drain, a
    /// knockback or a pull, or an aura that is a debuff, unless the spell
    /// lands on its caster alone (a self-only spell's own slow, say). A
    /// proc's or a shield's triggers are not judged: they answer blows
    /// and events of the round.
    /// A spell that takes either side is judged at its target as it is
    /// cast ([`crate::arena::Rejection::Preparation`]).
    pub fn friendly_only(&self) -> bool {
        let reaches_enemies = |side: crate::area::Side| side != crate::area::Side::Allies;
        if self.is_hostile_by_type()
            || self.spread.is_some()
            || self
                .area
                .as_ref()
                .is_some_and(|area| reaches_enemies(area.affects))
            || self.zone_rules().any(|rule| reaches_enemies(rule.affects))
        {
            return false;
        }
        let self_only = self.target == SpellTarget::SelfTarget && self.area.is_none();
        let mut effects = Vec::new();
        judged_effects(&self.effects, &mut effects);
        for rule in self.zone_rules() {
            judged_effects(&rule.effects, &mut effects);
        }
        if let Some(channel) = &self.channel {
            judged_effects(&channel.on_complete, &mut effects);
        }
        !effects.into_iter().any(|effect| match effect {
            // Another ability's aura (ADR 0102) is judged as that one.
            SpellEffect::ApplyAura { spell, effect } => spell
                .spell()
                .leaves()
                .get(usize::from(*effect))
                .is_some_and(|aura| harms(aura, self_only)),
            other => harms(other, self_only),
        })
    }

    /// The effect that moves its caster (a charge, leap, dash, teleport or
    /// swap, ADR 0106), if any: at most one, acting once per cast.
    pub fn caster_move(&self) -> Option<&SpellEffect> {
        self.effects.iter().find(|effect| effect.moves_caster())
    }

    /// Whether a root stops casting it (ADR 0106): its move of the caster
    /// says `blocked_by_root`.
    pub fn blocked_by_root(&self) -> bool {
        self.caster_move().is_some_and(|effect| match *effect {
            SpellEffect::SelfMove {
                blocked_by_root, ..
            }
            | SpellEffect::Teleport {
                blocked_by_root, ..
            }
            | SpellEffect::Swap {
                blocked_by_root, ..
            } => blocked_by_root,
            _ => false,
        })
    }

    /// Whether it may move a unit as `kind` (ADR 0106): a `Displaced` of
    /// it is one of its moves.
    pub fn displaces(&self, kind: crate::arena::Displacement) -> bool {
        use crate::arena::Displacement;
        self.leaves().into_iter().any(|effect| match *effect {
            SpellEffect::Knockback { .. } => kind == Displacement::Knockback,
            SpellEffect::Pull { .. } => kind == Displacement::Pull,
            SpellEffect::SelfMove { kind: own, .. } => kind == own,
            SpellEffect::Teleport { .. }
            | SpellEffect::TeleportTarget { .. }
            | SpellEffect::Swap { .. } => kind == Displacement::Teleport,
            _ => false,
        })
    }

    /// Whether it raises summons of `kind` (ADR 0110): a `Summoned` of it
    /// names that kind.
    pub fn raises(&self, kind: SummonId) -> bool {
        self.leaves()
            .into_iter()
            .any(|effect| matches!(*effect, SpellEffect::Summon { summon, .. } if summon == kind))
    }

    /// Whether casting it again while its caster holds its immunity ends
    /// that immunity (`cancel_on_recast`, ADR 0104).
    pub fn cancels_on_recast(&self) -> bool {
        self.leaves().into_iter().any(|effect| {
            matches!(effect, SpellEffect::Immunity { immunity, .. } if immunity.cancel_on_recast)
        })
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
            class: Some(class),
            spell_type: SpellType::Active,
            target: SpellTarget::Enemy,

            resource_costs: Vec::new(),
            health_cost: 0,
            heals_caster: false,
            spend_all: None,
            spend_refund: None,

            cast_ticks: 0,
            cooldown_ticks: 0,

            gcd: GcdType::Normal,

            range: 0,
            min_range: 0,
            must_face: false,
            area: None,

            conditions: Vec::new(),
            summons: None,
            relay: None,
            keeps_stealth: false,
            one_target: false,
            instant_in_stealth: false,
            combat_cooldown_ticks: None,
            no_cancel: false,
            toggle: None,
            bond_partner: false,
            charges: 0,
            shared_cooldown: (Vec::new(), 0),
            refund_ticks: 0,
            free_at_aura: None,
            channel: None,
            spread: None,
            anchor: None,

            can_cast_while_moving: false,
            school: None,
            weapon: false,
            usable_while: Vec::new(),
            dispel: None,
            dispels: Vec::new(),
            leaf_rules: Vec::new(),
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
                def.class,
                CombatData::embedded()
                    .owner(spell_id)
                    .map(|class| Class::from_id(&class.id).unwrap())
            );
            // A passive ability is held by a threshold, never cast
            // (ADR 0108).
            // So is one holding a class's procs (ADR 0114).
            let passive = def.class.is_some_and(|class| {
                class_kit(class)
                    .thresholds
                    .iter()
                    .any(|held| held.spell == spell_id)
                    || class_kit(class)
                        .procs
                        .iter()
                        .any(|&(spell, _)| spell == spell_id)
            });
            assert_eq!(
                def.spell_type,
                if passive {
                    SpellType::Passive
                } else {
                    SpellType::Active
                }
            );
            // A `Self` ability with an `Always` relay reaches its companion
            // within its range (ADR 0111).
            let companion_range = def
                .relay
                .is_some_and(|relay| relay.mode == crate::data::RelayMode::Always);
            assert_eq!(
                def.range > 0,
                def.target != SpellTarget::SelfTarget || (companion_range && def.range > 0)
            );
            // Only a zone may do nothing as it lands (ADR 0102).
            assert!(
                !def.effects.is_empty()
                    || def.area.as_ref().is_some_and(|area| area.zone.is_some())
            );
        }
        assert_eq!(SpellId::from_index(SpellId::count()), None);
        assert_eq!(SpellId::from_key("no_such_spell"), None);
        assert_eq!(
            class_kit(Class::DEFAULT).attack,
            Some(Attack::Spell(SpellId::attack()))
        );

        let passive = Spell::passive(
            SpellId::attack(),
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
