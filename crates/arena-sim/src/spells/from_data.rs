//! The combat data turned into the rules' shapes: ticks, effects, areas,
//! conditions, passives.

use super::*;

/// A class's gain rules from validated data (ADR 0108): its resources'
/// `gains`, then its `ResourceGain` passives.
pub(super) fn gains_from_data(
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
        every_ticks: gain.every_ms.map_or(0, data::ticks),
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
pub(super) fn thresholds_from_data(
    data: &'static CombatData,
    file: &data::ClassData,
) -> Vec<crate::resources::Threshold> {
    passive_sources(data, file)
        .filter_map(|effect| match effect {
            PassiveEffectData::Threshold {
                resource,
                at_least,
                ability,
                unless_aura,
            } => Some(crate::resources::Threshold {
                unless_aura: unless_aura.as_deref().and_then(|id| data.spell_id(id)),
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

/// A class's `ResourcePower` passives from validated data (ADR 0231).
pub(super) fn powers_from_data(
    data: &'static CombatData,
    file: &data::ClassData,
) -> Vec<crate::resources::Power> {
    let spell = |id: &Option<String>| id.as_deref().and_then(|id| data.spell_id(id));
    passive_sources(data, file)
        .filter_map(|effect| match effect {
            PassiveEffectData::ResourcePower {
                resource,
                every,
                damage_done,
                damage_taken,
                while_aura,
                unless_aura,
            } => Some(crate::resources::Power {
                slot: file
                    .resources
                    .iter()
                    .position(|held| held.id == *resource)
                    .expect("validated resource of the class"),
                every: *every,
                done: *damage_done,
                taken: *damage_taken,
                while_aura: spell(while_aura),
                unless_aura: spell(unless_aura),
            }),
            _ => None,
        })
        .collect()
}

/// A class's passives from validated data: the included classes' first,
/// then its own (ADR 0098).
pub(super) fn passives_from_data(data: &'static CombatData, file: &data::ClassData) -> Passives {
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
            | PassiveEffectData::ResourcePower { .. }
            | PassiveEffectData::Companion { .. }
            | PassiveEffectData::AmbushDamage { .. }
            | PassiveEffectData::AmbushUnparried
            | PassiveEffectData::TargetAurasDamage { .. }
            | PassiveEffectData::Levels { .. }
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
        ConditionData::CasterResource {
            resource,
            at_least,
            at_most,
        } => SpellCondition::CasterResource {
            resource: Resource::from_name(resource).expect("validated resource name"),
            at_least: *at_least,
            at_most: at_most.unwrap_or(u32::MAX),
        },
        ConditionData::TargetStunned => SpellCondition::TargetIsStunned,
        ConditionData::TargetLostControl => SpellCondition::TargetLostControl,
        ConditionData::TargetSlowedOrRooted => SpellCondition::TargetSlowedOrRooted,
        ConditionData::CasterStealthed => SpellCondition::CasterStealthed,
        ConditionData::CasterBehind => SpellCondition::CasterBehind,
        ConditionData::Empowered => SpellCondition::Empowered,
        ConditionData::IsCastTarget => SpellCondition::IsCastTarget,
        ConditionData::CastTargetHasAura { ability } => {
            SpellCondition::CastTargetHasAura(spell(ability))
        }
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
pub(super) fn spell_from_data(data: &'static CombatData, id: SpellId) -> Spell {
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
                    health_percent: match effect {
                        EffectData::DamageOverTime { health_percent, .. } => *health_percent,
                        _ => 0,
                    },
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
        on_spent: ability.on_spent.as_ref().map(|rule| OnSpent {
            resource: Resource::from_name(&rule.resource).expect("validated resource"),
            effects: vec![SpellEffect::Damage {
                amount: rule.damage,
                categories: rule.categories.to_vec(),
                scale: None,
            }],
        }),
        zone_share: ability.zone_share.as_ref().map(|share| ZoneShare {
            zone: data.spell_id(&share.zone).expect("validated ability id"),
            percent: share.percent,
            max_targets: share.max_targets.min(u32::from(u8::MAX)) as u8,
        }),
        renew: ability.renew.as_ref().map(|renew| Renew {
            within_ticks: data::ticks(renew.within_ms),
            effects: renew
                .effects
                .iter()
                .map(|effect| effect_from_data(data, effect))
                .collect(),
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
pub(super) fn summon_of(data: &CombatData, id: &str) -> SummonId {
    SummonId(data.unit_index(id).expect("validated unit id") as u16)
}

/// The anchor registry from validated data (ADR 0117).
pub(super) fn anchors_from_data(data: &'static CombatData) -> Vec<crate::anchors::AnchorKit> {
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
pub(super) fn units_from_data(data: &'static CombatData) -> Vec<UnitKit> {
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

/// The rules' splash from validated data.
fn splash_from_data(data: &'static CombatData, splash: &data::SplashData) -> crate::procs::Splash {
    crate::procs::Splash {
        radius_mm: splash.radius_mm,
        max_targets: splash.max_targets.min(u32::from(u8::MAX)) as u8,
        percent: splash.percent,
        bearing: splash
            .bearing
            .as_ref()
            .map(|id| data.spell_id(id).expect("validated ability id")),
    }
}

/// A choice's entries from validated data (`each`), each a rule of its one
/// ability.
fn changes_from_data(
    data: &'static CombatData,
    each: &[data::AbilityChangeData],
    consume: bool,
) -> Vec<crate::procs::Modify> {
    each.iter()
        .map(|change| crate::procs::Modify {
            instant: change.instant,
            amount_percent: change.amount_percent,
            cost_percent: change.cost_percent,
            no_cooldown: change.no_cooldown,
            no_conditions: change.no_conditions,
            splash: change
                .splash
                .as_ref()
                .map(|splash| splash_from_data(data, splash)),
            consume,
            ..crate::procs::Modify::of(vec![
                data.spell_id(&change.ability)
                    .expect("validated ability id"),
            ])
        })
        .collect()
}

/// A counter's rules from validated data (ADR 0231).
fn levels_from_data(
    data: &'static CombatData,
    (max, per_level): (u32, u32),
    (cast_speed, damage_done, shields): (&[u32], &[u32], &[u32]),
    top: &[data::AbilityChangeData],
    (gain, lose): (&[data::LevelGainData], &[data::LevelLossData]),
) -> crate::levels::Levels {
    use crate::data::{LevelGainData as G, LevelLossData as L, ticks};
    use crate::levels::{Gain, Loss, LossEvent};
    let spells = |ids: &[String]| -> Vec<SpellId> {
        ids.iter()
            .map(|id| data.spell_id(id).expect("validated ability id"))
            .collect()
    };
    let resource = |id: &str| Resource::from_name(id).expect("validated resource");
    let each = changes_from_data(data, top, false);
    crate::levels::Levels {
        max,
        per_level,
        cast_speed: cast_speed.to_vec(),
        damage_done: damage_done.to_vec(),
        shields: shields.to_vec(),
        top: (!each.is_empty()).then(|| {
            let named = each
                .iter()
                .flat_map(|entry| entry.abilities.clone())
                .collect();
            crate::procs::Modify {
                each,
                ..crate::procs::Modify::of(named)
            }
        }),
        gain: gain
            .iter()
            .map(|gain| match gain {
                G::Kept {
                    abilities,
                    every_ms,
                } => Gain::Kept {
                    abilities: spells(abilities),
                    every_ticks: ticks(*every_ms),
                },
                G::Vented {
                    resource: id,
                    at_least,
                    within_ms,
                    abilities,
                } => Gain::Vented {
                    resource: resource(id),
                    at_least: *at_least,
                    within_ticks: ticks(*within_ms),
                    abilities: spells(abilities),
                },
                G::Used { abilities } => Gain::Used {
                    abilities: spells(abilities),
                },
            })
            .collect(),
        lose: lose
            .iter()
            .map(|loss| match loss {
                L::RanOut {
                    abilities,
                    last,
                    levels,
                } => Loss {
                    on: LossEvent::RanOut {
                        abilities: spells(abilities),
                        last: *last,
                    },
                    levels: *levels,
                },
                L::Interrupted { levels } => Loss {
                    on: LossEvent::Interrupted,
                    levels: *levels,
                },
                L::Reached {
                    resource: id,
                    at_least,
                    levels,
                } => Loss {
                    on: LossEvent::Reached {
                        resource: resource(id),
                        at_least: *at_least,
                    },
                    levels: *levels,
                },
            })
            .collect(),
    }
}

fn effect_from_data(data: &'static CombatData, effect: &EffectData) -> SpellEffect {
    use crate::data::ticks;
    let scale = |scale: &Option<ScaleData>, amount: u32| {
        scale.as_ref().map(|scale| {
            let (per_aura, max) = scale.resolve(amount);
            AmountScale {
                per_aura,
                auras: scale
                    .auras
                    .iter()
                    .map(|id| data.spell_id(id).expect("validated ability id"))
                    .collect(),
                max,
            }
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
            scale: scale(scaled, amount),
        },
        EffectData::Heal {
            amount,
            scale: ref scaled,
            ..
        } => SpellEffect::Heal {
            amount,
            scale: scale(scaled, amount),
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
            fleeing_degrees,
            ..
        } => SpellEffect::MovementSpeed {
            percentage: percent as i16,
            duration_ticks: ticks(duration_ms),
            fleeing: fleeing_degrees.map(crate::area::half_angle_from_degrees),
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
        EffectData::TickAura { ref ability } => SpellEffect::TickAura {
            spell: data.spell_id(ability).expect("validated ability id"),
        },
        EffectData::Stance => SpellEffect::Stance,
        EffectData::Levels {
            duration_ms,
            max,
            per_level,
            ref cast_speed_percent,
            ref damage_done_percent,
            ref shield_percent,
            ref top,
            ref gain,
            ref lose,
        } => SpellEffect::Levels {
            duration_ticks: duration_ms.map_or(crate::links::UNTIL_BROKEN_TICKS, ticks),
            rules: Box::new(levels_from_data(
                data,
                (max, per_level),
                (cast_speed_percent, damage_done_percent, shield_percent),
                top,
                (gain, lose),
            )),
        },
        EffectData::Mark {
            duration_ms,
            amount,
            percent,
            ref categories,
            ref on_dispel,
            ..
        } => SpellEffect::Mark {
            duration_ticks: ticks(duration_ms),
            amount,
            percent,
            categories: categories.map_or(Vec::new(), |categories| categories.to_vec()),
            on_dispel: on_dispel
                .iter()
                .map(|effect| effect_from_data(data, effect))
                .collect(),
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
            min_held,
            ..
        } => SpellEffect::ResourceRates {
            rates: crate::resources::Rates {
                resource: Resource::from_name(resource).expect("validated resource name"),
                gain_percent: gain_percent as i16,
                regen_percent: regen_percent as i16,
                min_held,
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
                interrupts_and_silences: to.contains(&ImmuneTo::InterruptsAndSilences),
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
            below_percent,
            ref abilities,
            category,
            ref units,
            order,
            direct,
            ref while_aura,
            ref unless_aura,
            cooldown_ms,
            chance_percent,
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
                    below_percent: below_percent.unwrap_or(0),
                    abilities: abilities.iter().map(spell).collect(),
                    category,
                    units: units.iter().map(|unit| summon_of(data, unit)).collect(),
                    order,
                    direct,
                    while_aura: while_aura.as_ref().map(spell),
                    unless_aura: unless_aura.as_ref().map(spell),
                    cooldown_ticks: cooldown_ms.map_or(0, ticks),
                    chance_percent: chance_percent.min(100) as u8,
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
            ref splash,
            ref pay_health_in,
            spread,
            consume,
            ref each,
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
            let each = changes_from_data(data, each, consume);
            named.extend(each.iter().flat_map(|entry| &entry.abilities));
            SpellEffect::ModifyAbilities {
                duration_ticks: ticks(duration_ms),
                modify: crate::procs::Modify {
                    abilities: named,
                    all: abilities.is_empty() && tags.is_empty() && each.is_empty(),
                    resource: resource.as_deref().and_then(Resource::from_name),
                    instant,
                    amount_percent,
                    cost_percent,
                    cooldown_ticks: cooldown_ms.map(ticks),
                    splash: splash.as_ref().map(|splash| splash_from_data(data, splash)),
                    pay_health_in: pay_health_in.as_ref().and_then(|pay| {
                        Resource::from_name(&pay.resource)
                            .map(|resource| (resource, pay.per_percent))
                    }),
                    spread_every_ticks: spread.and_then(|spread| spread.every_ms).map(ticks),
                    spread_radius_mm: spread.and_then(|spread| spread.radius_mm),
                    consume,
                    no_cooldown: false,
                    no_conditions: false,
                    each,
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
        EffectData::RaiseWall {
            width_mm,
            min_width_mm,
            thickness_mm,
            height_mm,
            rise_ms,
            duration_ms,
            crumble_ms,
            health,
            blocks_walking,
            blocks_sight,
        } => SpellEffect::RaiseWall(crate::walls::WallRule {
            width: width_mm,
            min_width: min_width_mm,
            thickness: thickness_mm,
            height: height_mm,
            rise_ticks: data::ticks(rise_ms),
            stand_ticks: data::ticks(duration_ms),
            crumble_ticks: data::ticks(crumble_ms),
            health,
            blocks_walking,
            blocks_sight,
        }),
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
