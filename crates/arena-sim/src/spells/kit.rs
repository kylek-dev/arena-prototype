//! Kits resolved from the data once: every class's, unit's and mirror's.

use super::*;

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
    /// Its `ResourcePower` passives (ADR 0231).
    pub powers: Vec<crate::resources::Power>,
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
    /// Its counters (its `Levels` passives, ADR 0231).
    pub levels: Vec<SpellId>,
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
                    powers: powers_from_data(data, file),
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
                    levels: passive_sources(data, file)
                        .filter_map(|effect| match effect {
                            PassiveEffectData::Levels { ability } => data.spell_id(ability),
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
                    powers: Vec::new(),
                    beat_window: 0,
                    companion: None,
                    ambush_percent: 0,
                    ambush_unparried: false,
                    aura_damage: Vec::new(),
                    procs: Vec::new(),
                    levels: Vec::new(),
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
pub(super) fn passive_sources<'a>(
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
